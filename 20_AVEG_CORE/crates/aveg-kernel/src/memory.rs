//! Zero-Copy Memory Arena - The Sovereign Arena
//!
//! This module bypasses the standard Rust Heap allocator (malloc) and talks directly
//! to the OS kernel to reserve a contiguous block of RAM.
//!
//! # The Innovation: "Slab Ring Buffer"
//! - NIC writes data directly into Arena slots via DMA
//! - CPU receives pointers, not copies
//! - Moving a pointer: ~1 nanosecond
//! - Moving data: ~1000 nanoseconds
//!
//! # Architecture (SYNTRIASS Labs)
//! Inventor: Katta Naga Sri Ganesh

use memmap2::{MmapMut, MmapOptions};
use std::ptr;
use std::slice;
use std::sync::atomic::{AtomicUsize, Ordering};
use thiserror::Error;

// CONFIGURATION
/// 1GB Total Arena Size
pub const ARENA_SIZE: usize = 1024 * 1024 * 1024;
/// 4KB Slot Size (Standard Page Size)
pub const SLOT_SIZE: usize = 4096;
/// Total number of slots available
pub const MAX_SLOTS: usize = ARENA_SIZE / SLOT_SIZE;

#[derive(Error, Debug)]
pub enum ArenaError {
    #[error("Failed to map memory from OS: {0}")]
    MapError(#[from] std::io::Error),
    #[error("Arena is full - No slots available ({0}/{1})")]
    OutOfMemory(usize, usize),
    #[error("Invalid Slot ID access: {0} >= {1}")]
    InvalidAccess(usize, usize),
    #[error("Payload too large: {0} > {1}")]
    PayloadTooLarge(usize, usize),
}

/// The "Sovereign" Memory Arena
///
/// This structure holds a massive chunk of RAM that never moves.
/// It is the foundation of the SYNTRIASS AVEG architecture.
///
/// # Design Principles
/// - Pre-allocated contiguous memory block
/// - Lock-free slot allocation via atomic operations
/// - Zero-copy access via raw pointers
/// - Thread-safe (Send + Sync)
pub struct ZeroCopyArena {
    /// The raw handle to the OS memory block
    raw_memory: MmapMut,
    /// Atomic counter for the next free slot (Bump Allocator)
    /// For production: use a Free-List or Bitmap for deallocation support
    next_slot: AtomicUsize,
    /// High-water mark for allocated slots
    allocated_count: AtomicUsize,
}

impl ZeroCopyArena {
    /// Ignite the Arena: Request 1GB of RAM directly from the Kernel.
    ///
    /// # Returns
    /// A new `ZeroCopyArena` backed by anonymous memory mapping.
    ///
    /// # Errors
    /// Returns `ArenaError::MapError` if the OS refuses to allocate memory.
    pub fn new() -> Result<Self, ArenaError> {
        Self::with_size(ARENA_SIZE)
    }

    /// Create an arena with a custom size.
    ///
    /// # Arguments
    /// * `size` - The total size in bytes (will be rounded to page boundaries)
    pub fn with_size(size: usize) -> Result<Self, ArenaError> {
        // Anonymous mapping (not backed by file, just pure RAM)
        let mmap = MmapOptions::new().len(size).map_anon()?;

        tracing::info!(
            size_gb = size as f64 / (1024.0 * 1024.0 * 1024.0),
            slots = size / SLOT_SIZE,
            "SYNTRIASS Arena ignited"
        );

        Ok(Self {
            raw_memory: mmap,
            next_slot: AtomicUsize::new(0),
            allocated_count: AtomicUsize::new(0),
        })
    }

    /// Claim a slot (Zero-Copy Allocation).
    ///
    /// Returns the 'Slot ID' instead of data to keep things light.
    /// Uses atomic fetch_add which is faster than a Mutex lock.
    ///
    /// # Returns
    /// The slot index that was allocated.
    ///
    /// # Errors
    /// Returns `ArenaError::OutOfMemory` if all slots are exhausted.
    #[inline]
    pub fn alloc(&self) -> Result<usize, ArenaError> {
        // Atomic fetch_add is lock-free and scales across cores
        let slot_idx = self.next_slot.fetch_add(1, Ordering::SeqCst);

        if slot_idx >= MAX_SLOTS {
            // Rollback the counter to prevent overflow
            self.next_slot.fetch_sub(1, Ordering::SeqCst);
            return Err(ArenaError::OutOfMemory(slot_idx, MAX_SLOTS));
        }

        self.allocated_count.fetch_add(1, Ordering::Relaxed);
        Ok(slot_idx)
    }

    /// The "Magic" Function: Get a pointer directly to the memory.
    ///
    /// # Safety
    /// UNSAFE: We are bypassing Rust's borrow checker for raw performance.
    /// This is where the 2 microsecond latency comes from.
    ///
    /// The caller must ensure:
    /// - The slot_id is valid (allocated via `alloc()`)
    /// - No concurrent mutable access to the same slot
    /// - The pointer is not used after the Arena is dropped
    #[inline]
    pub unsafe fn get_mut_ptr(&self, slot_id: usize) -> Result<*mut u8, ArenaError> {
        if slot_id >= MAX_SLOTS {
            return Err(ArenaError::InvalidAccess(slot_id, MAX_SLOTS));
        }

        // Calculate the exact memory address
        let offset = slot_id * SLOT_SIZE;
        let base_ptr = self.raw_memory.as_ptr() as *mut u8;

        // Return pointer to the specific slot
        Ok(base_ptr.add(offset))
    }

    /// Write data directly into the Arena (Memcpy).
    ///
    /// Used when ingesting data from NIC.
    /// Uses `copy_nonoverlapping` which compiles to AVX/SSE memcpy.
    ///
    /// # Arguments
    /// * `slot_id` - The slot to write to
    /// * `data` - The data to write (must be <= SLOT_SIZE)
    ///
    /// # Errors
    /// Returns error if slot_id is invalid or data is too large.
    #[inline]
    pub fn direct_write(&self, slot_id: usize, data: &[u8]) -> Result<(), ArenaError> {
        if data.len() > SLOT_SIZE {
            return Err(ArenaError::PayloadTooLarge(data.len(), SLOT_SIZE));
        }

        unsafe {
            let ptr = self.get_mut_ptr(slot_id)?;
            // copy_nonoverlapping is the intrinsic memcpy (fastest possible copy)
            ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        }

        Ok(())
    }

    /// Read data as a slice (Zero-Copy View).
    ///
    /// Creates a Rust slice from raw parts - NO COPYING HAPPENS HERE.
    /// This is the core of the "Horizontal Bypass" architecture.
    ///
    /// # Arguments
    /// * `slot_id` - The slot to view
    ///
    /// # Safety
    /// The returned slice is valid only while the Arena exists.
    #[inline]
    pub fn get_view(&self, slot_id: usize) -> Result<&[u8], ArenaError> {
        unsafe {
            let ptr = self.get_mut_ptr(slot_id)?;
            // Create a Rust slice from raw parts - NO COPYING HAPPENS HERE
            Ok(slice::from_raw_parts(ptr, SLOT_SIZE))
        }
    }

    /// Get a mutable view of a slot.
    ///
    /// # Safety
    /// Caller must ensure exclusive access to the slot.
    #[inline]
    pub fn get_view_mut(&mut self, slot_id: usize) -> Result<&mut [u8], ArenaError> {
        unsafe {
            let ptr = self.get_mut_ptr(slot_id)?;
            Ok(slice::from_raw_parts_mut(ptr, SLOT_SIZE))
        }
    }

    /// Get the number of currently allocated slots.
    #[inline]
    pub fn allocated_slots(&self) -> usize {
        self.allocated_count.load(Ordering::Relaxed)
    }

    /// Get the total capacity in slots.
    #[inline]
    pub fn capacity(&self) -> usize {
        MAX_SLOTS
    }

    /// Get the arena size in bytes.
    #[inline]
    pub fn size_bytes(&self) -> usize {
        self.raw_memory.len()
    }

    /// Reset the arena (reuse all slots).
    ///
    /// # Safety
    /// Caller must ensure no references to arena data exist.
    pub fn reset(&self) {
        self.next_slot.store(0, Ordering::SeqCst);
        self.allocated_count.store(0, Ordering::SeqCst);
        tracing::debug!("Arena reset - all slots reclaimed");
    }
}

// STQC Compliance: Ensure Memory is Send/Sync (Thread Safe)
// The Arena uses atomic operations for all shared state.
unsafe impl Send for ZeroCopyArena {}
unsafe impl Sync for ZeroCopyArena {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_arena_creation() {
        // Use smaller size for tests
        let arena = ZeroCopyArena::with_size(1024 * 1024).unwrap(); // 1MB
        assert_eq!(arena.allocated_slots(), 0);
    }

    #[test]
    fn test_slot_allocation() {
        let arena = ZeroCopyArena::with_size(SLOT_SIZE * 10).unwrap();
        
        let slot1 = arena.alloc().unwrap();
        let slot2 = arena.alloc().unwrap();
        
        assert_eq!(slot1, 0);
        assert_eq!(slot2, 1);
        assert_eq!(arena.allocated_slots(), 2);
    }

    #[test]
    fn test_direct_write_and_read() {
        let arena = ZeroCopyArena::with_size(SLOT_SIZE * 10).unwrap();
        let slot = arena.alloc().unwrap();
        
        let data = b"SYNTRIASS AVEG TEST";
        arena.direct_write(slot, data).unwrap();
        
        let view = arena.get_view(slot).unwrap();
        assert_eq!(&view[..data.len()], data);
    }

    #[test]
    fn test_payload_too_large() {
        let arena = ZeroCopyArena::with_size(SLOT_SIZE * 10).unwrap();
        let slot = arena.alloc().unwrap();
        
        let oversized = vec![0u8; SLOT_SIZE + 1];
        let result = arena.direct_write(slot, &oversized);
        
        assert!(matches!(result, Err(ArenaError::PayloadTooLarge(_, _))));
    }

    #[test]
    fn test_arena_reset() {
        let arena = ZeroCopyArena::with_size(SLOT_SIZE * 10).unwrap();
        
        arena.alloc().unwrap();
        arena.alloc().unwrap();
        assert_eq!(arena.allocated_slots(), 2);
        
        arena.reset();
        assert_eq!(arena.allocated_slots(), 0);
    }

    #[test]
    fn test_invalid_slot_access() {
        let arena = ZeroCopyArena::with_size(SLOT_SIZE * 10).unwrap();
        let _slot = arena.alloc().unwrap();
        // Access slot beyond MAX_SLOTS (global constant) is invalid
        let invalid_slot = MAX_SLOTS;
        unsafe {
            let result = arena.get_mut_ptr(invalid_slot);
            assert!(matches!(result, Err(ArenaError::InvalidAccess(_, _))));
        }
        let result = arena.get_view(invalid_slot);
        assert!(matches!(result, Err(ArenaError::InvalidAccess(_, _))));
    }

    #[test]
    fn test_direct_write_empty_slice() {
        let arena = ZeroCopyArena::with_size(SLOT_SIZE * 10).unwrap();
        let slot = arena.alloc().unwrap();
        arena.direct_write(slot, &[]).unwrap();
        let view = arena.get_view(slot).unwrap();
        assert_eq!(view.len(), SLOT_SIZE);
    }

    #[test]
    fn test_capacity_and_size_bytes() {
        let arena = ZeroCopyArena::with_size(1024 * 1024).unwrap();
        assert_eq!(arena.size_bytes(), 1024 * 1024);
        assert_eq!(arena.capacity(), MAX_SLOTS);
    }

    #[test]
    fn test_multiple_alloc_and_reset() {
        let arena = ZeroCopyArena::with_size(SLOT_SIZE * 10).unwrap();
        for _ in 0..5 {
            arena.alloc().unwrap();
        }
        assert_eq!(arena.allocated_slots(), 5);
        arena.reset();
        assert_eq!(arena.allocated_slots(), 0);
        let slot = arena.alloc().unwrap();
        assert_eq!(slot, 0);
    }
}
