//! AI-QBFT Storage Adapter crate.
//!
//! Implements the [`StoragePort`] trait for persisting blocks.

pub mod dto;
pub mod rocksdb_store;

pub use rocksdb_store::RocksDBStore;

// Empty trait implementation that can be used later for in-memory testing
use aiqbft_core::ports::StoragePort;
use aiqbft_types::block::Block;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// Thread-safe in-memory store for unit and integration testing.
#[derive(Clone, Default)]
pub struct InMemoryStore {
    blocks: Arc<RwLock<BTreeMap<u64, Block>>>,
}

impl InMemoryStore {
    pub fn new() -> Self {
        Self {
            blocks: Arc::new(RwLock::new(BTreeMap::new())),
        }
    }
}

impl StoragePort for InMemoryStore {
    fn store_block(&self, block: &Block) -> Result<(), String> {
        let mut map = self.blocks.write().unwrap();
        map.insert(block.header.height, block.clone());
        Ok(())
    }

    fn load_block(&self, height: u64) -> Option<Block> {
        let map = self.blocks.read().unwrap();
        map.get(&height).cloned()
    }

    fn latest_height(&self) -> Option<u64> {
        let map = self.blocks.read().unwrap();
        map.keys().last().copied()
    }
}
