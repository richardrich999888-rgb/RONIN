// Copyright 2024 Katta Naga Sri Ganesh, SYNTRIASS Labs Private Limited
// SPDX-License-Identifier: Apache-2.0
//
// Content-Addressed Cache for AXIOM
//
// This module provides a concurrent, content-addressed cache for
// storing computed expression results. The cache is keyed by
// ContentHash, ensuring that semantically equivalent expressions
// share cached results.

use dashmap::DashMap;
use parking_lot::RwLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use crate::hash::ContentHash;
use crate::value::Value;
use crate::error::Result;

/// Statistics for cache operations
#[derive(Debug, Default)]
pub struct CacheStats {
    pub hits: AtomicU64,
    pub misses: AtomicU64,
    pub inserts: AtomicU64,
    pub evictions: AtomicU64,
}

impl CacheStats {
    /// Get the hit rate as a percentage
    pub fn hit_rate(&self) -> f64 {
        let hits = self.hits.load(Ordering::Relaxed) as f64;
        let misses = self.misses.load(Ordering::Relaxed) as f64;
        let total = hits + misses;
        if total == 0.0 {
            0.0
        } else {
            hits / total * 100.0
        }
    }

    /// Reset all statistics
    pub fn reset(&self) {
        self.hits.store(0, Ordering::Relaxed);
        self.misses.store(0, Ordering::Relaxed);
        self.inserts.store(0, Ordering::Relaxed);
        self.evictions.store(0, Ordering::Relaxed);
    }
}

/// Configuration for the cache
#[derive(Debug, Clone)]
pub struct CacheConfig {
    /// Maximum number of entries in the cache
    pub max_entries: usize,
    /// Whether to collect statistics
    pub collect_stats: bool,
}

impl Default for CacheConfig {
    fn default() -> Self {
        CacheConfig {
            max_entries: 100_000,
            collect_stats: true,
        }
    }
}

/// Entry in the cache
#[derive(Debug, Clone)]
struct CacheEntry {
    value: Value,
    /// Approximate size in bytes
    size: usize,
    /// Access count for LRU approximation
    access_count: u64,
}

/// Persistent storage backend trait
pub trait PersistentStore: Send + Sync {
    /// Get a value by hash
    fn get(&self, hash: &ContentHash) -> Result<Option<Value>>;
    
    /// Store a value by hash
    fn put(&self, hash: &ContentHash, value: &Value) -> Result<()>;
    
    /// Check if a hash exists
    fn contains(&self, hash: &ContentHash) -> Result<bool>;
    
    /// Delete a value by hash
    fn delete(&self, hash: &ContentHash) -> Result<()>;
}

/// Content-addressed cache with tiered storage
///
/// The cache supports:
/// - L1: In-memory concurrent cache (DashMap)
/// - L2: Optional persistent storage (trait-based)
///
/// Cache keys are ContentHash values, ensuring that semantically
/// equivalent expressions (after normalization) share cache entries.
pub struct Cache {
    /// In-memory cache (L1)
    memory: DashMap<ContentHash, CacheEntry>,
    /// Optional persistent storage (L2)
    persistent: Option<Arc<dyn PersistentStore>>,
    /// Configuration
    config: CacheConfig,
    /// Statistics
    stats: Arc<CacheStats>,
    /// Global access counter for LRU
    access_counter: AtomicU64,
}

impl Cache {
    /// Create a new cache with default configuration
    pub fn new() -> Self {
        Cache::with_config(CacheConfig::default())
    }

    /// Create a new cache with custom configuration
    pub fn with_config(config: CacheConfig) -> Self {
        Cache {
            memory: DashMap::with_capacity(config.max_entries),
            persistent: None,
            config,
            stats: Arc::new(CacheStats::default()),
            access_counter: AtomicU64::new(0),
        }
    }

    /// Create a cache with persistent storage
    pub fn with_persistent_store(config: CacheConfig, store: Arc<dyn PersistentStore>) -> Self {
        Cache {
            memory: DashMap::with_capacity(config.max_entries),
            persistent: Some(store),
            config,
            stats: Arc::new(CacheStats::default()),
            access_counter: AtomicU64::new(0),
        }
    }

    /// Get a value from the cache
    pub fn get(&self, hash: &ContentHash) -> Option<Value> {
        // Try L1 (memory) first
        if let Some(mut entry) = self.memory.get_mut(hash) {
            entry.access_count = self.access_counter.fetch_add(1, Ordering::Relaxed);
            if self.config.collect_stats {
                self.stats.hits.fetch_add(1, Ordering::Relaxed);
            }
            return Some(entry.value.clone());
        }

        // Try L2 (persistent) if available
        if let Some(ref store) = self.persistent {
            if let Ok(Some(value)) = store.get(hash) {
                // Promote to L1
                self.insert_internal(hash.clone(), value.clone());
                if self.config.collect_stats {
                    self.stats.hits.fetch_add(1, Ordering::Relaxed);
                }
                return Some(value);
            }
        }

        if self.config.collect_stats {
            self.stats.misses.fetch_add(1, Ordering::Relaxed);
        }
        None
    }

    /// Insert a value into the cache
    pub fn insert(&self, hash: ContentHash, value: Value) {
        self.insert_internal(hash.clone(), value.clone());
        
        // Write-through to persistent storage
        if let Some(ref store) = self.persistent {
            let _ = store.put(&hash, &value);
        }
    }

    fn insert_internal(&self, hash: ContentHash, value: Value) {
        // Estimate size (rough approximation)
        let size = self.estimate_size(&value);
        
        let entry = CacheEntry {
            value,
            size,
            access_count: self.access_counter.fetch_add(1, Ordering::Relaxed),
        };

        // Check if we need to evict
        if self.memory.len() >= self.config.max_entries {
            self.evict_one();
        }

        self.memory.insert(hash, entry);
        
        if self.config.collect_stats {
            self.stats.inserts.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Simple eviction - remove the entry with lowest access count
    fn evict_one(&self) {
        // Find entry with lowest access count
        let mut min_key = None;
        let mut min_access = u64::MAX;
        
        for entry in self.memory.iter() {
            if entry.access_count < min_access {
                min_access = entry.access_count;
                min_key = Some(entry.key().clone());
            }
        }

        if let Some(key) = min_key {
            self.memory.remove(&key);
            if self.config.collect_stats {
                self.stats.evictions.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    fn estimate_size(&self, value: &Value) -> usize {
        match value {
            Value::Null => 1,
            Value::Bool(_) => 1,
            Value::Int(_) => 8,
            Value::Float(_) => 8,
            Value::String(s) => s.len(),
            Value::Bytes(b) => b.len(),
            Value::Array(arr) => arr.iter().map(|v| self.estimate_size(v)).sum(),
            Value::Object(obj) => obj.iter()
                .map(|(k, v)| k.len() + self.estimate_size(v))
                .sum(),
        }
    }

    /// Check if a hash exists in the cache
    pub fn contains(&self, hash: &ContentHash) -> bool {
        if self.memory.contains_key(hash) {
            return true;
        }
        
        if let Some(ref store) = self.persistent {
            if let Ok(exists) = store.contains(hash) {
                return exists;
            }
        }
        
        false
    }

    /// Remove a value from the cache
    pub fn remove(&self, hash: &ContentHash) {
        self.memory.remove(hash);
        
        if let Some(ref store) = self.persistent {
            let _ = store.delete(hash);
        }
    }

    /// Clear the entire cache
    pub fn clear(&self) {
        self.memory.clear();
        self.stats.reset();
    }

    /// Get cache statistics
    pub fn stats(&self) -> Arc<CacheStats> {
        Arc::clone(&self.stats)
    }

    /// Get current cache size
    pub fn len(&self) -> usize {
        self.memory.len()
    }

    /// Check if cache is empty
    pub fn is_empty(&self) -> bool {
        self.memory.is_empty()
    }

    /// Get or compute a value
    ///
    /// If the hash exists in cache, return it. Otherwise, compute
    /// the value using the provided closure and cache it.
    pub fn get_or_compute<F>(&self, hash: ContentHash, compute: F) -> Value
    where
        F: FnOnce() -> Value,
    {
        if let Some(value) = self.get(&hash) {
            return value;
        }

        let value = compute();
        self.insert(hash, value.clone());
        value
    }
}

impl Default for Cache {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for Cache {
    fn clone(&self) -> Self {
        // Create a new cache with same config but fresh data
        let new_cache = Cache::with_config(self.config.clone());
        
        // Copy all entries
        for entry in self.memory.iter() {
            new_cache.memory.insert(entry.key().clone(), entry.value().clone());
        }
        
        new_cache
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_insert_get() {
        let cache = Cache::new();
        let hash = ContentHash::from_bytes(b"test");
        let value = Value::int(42);

        cache.insert(hash.clone(), value.clone());
        
        let retrieved = cache.get(&hash);
        assert_eq!(retrieved, Some(value));
    }

    #[test]
    fn test_cache_miss() {
        let cache = Cache::new();
        let hash = ContentHash::from_bytes(b"nonexistent");
        
        assert_eq!(cache.get(&hash), None);
    }

    #[test]
    fn test_cache_stats() {
        let cache = Cache::new();
        let hash = ContentHash::from_bytes(b"test");
        let value = Value::int(42);

        // Miss
        cache.get(&hash);
        assert_eq!(cache.stats.misses.load(Ordering::Relaxed), 1);

        // Insert
        cache.insert(hash.clone(), value);
        assert_eq!(cache.stats.inserts.load(Ordering::Relaxed), 1);

        // Hit
        cache.get(&hash);
        assert_eq!(cache.stats.hits.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn test_cache_eviction() {
        let config = CacheConfig {
            max_entries: 2,
            collect_stats: true,
        };
        let cache = Cache::with_config(config);

        cache.insert(ContentHash::from_bytes(b"1"), Value::int(1));
        cache.insert(ContentHash::from_bytes(b"2"), Value::int(2));
        cache.insert(ContentHash::from_bytes(b"3"), Value::int(3));

        // One entry should have been evicted
        assert!(cache.len() <= 2);
    }

    #[test]
    fn test_get_or_compute() {
        let cache = Cache::new();
        let hash = ContentHash::from_bytes(b"computed");
        
        let mut computed = false;
        let value = cache.get_or_compute(hash.clone(), || {
            computed = true;
            Value::int(42)
        });
        
        assert!(computed);
        assert_eq!(value, Value::int(42));

        // Second call should not recompute
        computed = false;
        let value2 = cache.get_or_compute(hash, || {
            computed = true;
            Value::int(99)
        });
        
        assert!(!computed);
        assert_eq!(value2, Value::int(42));
    }

    #[test]
    fn test_hit_rate() {
        let cache = Cache::new();
        let hash = ContentHash::from_bytes(b"test");
        
        // 1 miss
        cache.get(&hash);
        
        cache.insert(hash.clone(), Value::int(42));
        
        // 3 hits
        cache.get(&hash);
        cache.get(&hash);
        cache.get(&hash);

        // Hit rate should be 75%
        assert!((cache.stats().hit_rate() - 75.0).abs() < 0.01);
    }
}
