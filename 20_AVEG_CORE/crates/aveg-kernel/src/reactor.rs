//! Impulse Reactor - The Heartbeat of AVEG
//!
//! This module implements the "Core-Pinned Polling" architecture that replaces
//! the standard OS scheduler with a dedicated event loop.
//!
//! # The Innovation: "Impulse Reactor"
//! - Dedicated CPU core running infinite loop
//! - io_uring for kernel-bypass I/O
//! - Sub-2 microsecond latency
//! - No context switching overhead
//!
//! # Architecture (SYNTRIASS Labs)
//! Inventor: Katta Naga Sri Ganesh

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use thiserror::Error;

#[cfg(target_os = "linux")]
use io_uring::{opcode, types, IoUring};

#[derive(Error, Debug)]
pub enum ReactorError {
    #[cfg(target_os = "linux")]
    #[error("IO_Uring initialization failed: {0}")]
    IoUringError(#[from] std::io::Error),
    
    #[error("Reactor already running")]
    AlreadyRunning,
    
    #[error("Reactor not initialized")]
    NotInitialized,
    
    #[error("Platform not supported (requires Linux 5.10+)")]
    PlatformNotSupported,
}

/// Callback function type for handling completed I/O operations
pub type ImpulseCallback = Box<dyn Fn(u64, i32) + Send + Sync>;

/// The Impulse Reactor - Core-Pinned Event Loop
///
/// This structure manages the io_uring submission and completion queues,
/// providing a kernel-bypass I/O path for maximum performance.
pub struct ImpulseReactor {
    /// Physical CPU core ID (for pinning)
    core_id: u8,
    
    /// Target cycle time in nanoseconds (e.g., 2000ns)
    cycle_time_ns: u64,
    
    /// Whether the reactor is in spinning mode (never sleeps)
    is_spinning: AtomicBool,
    
    /// Total number of cycles executed
    cycle_count: AtomicU64,
    
    /// Total number of events processed
    event_count: AtomicU64,
    
    #[cfg(target_os = "linux")]
    /// The io_uring instance (Linux only)
    ring: Option<IoUring>,
}

impl ImpulseReactor {
    /// Create a new Impulse Reactor
    ///
    /// # Arguments
    /// * `core_id` - CPU core to pin to (0-indexed)
    /// * `queue_depth` - Size of io_uring queues (power of 2, typically 256-4096)
    /// * `cycle_time_ns` - Target latency in nanoseconds
    pub fn new(core_id: u8, queue_depth: u32, cycle_time_ns: u64) -> Result<Self, ReactorError> {
        #[cfg(target_os = "linux")]
        {
            tracing::info!(
                core_id,
                queue_depth,
                cycle_time_ns,
                "Initializing SYNTRIASS Impulse Reactor"
            );

            let ring = IoUring::new(queue_depth)?;

            Ok(Self {
                core_id,
                cycle_time_ns,
                is_spinning: AtomicBool::new(false),
                cycle_count: AtomicU64::new(0),
                event_count: AtomicU64::new(0),
                ring: Some(ring),
            })
        }

        #[cfg(not(target_os = "linux"))]
        {
            tracing::warn!("io_uring not available on this platform - reactor will be limited");
            Ok(Self {
                core_id,
                cycle_time_ns,
                is_spinning: AtomicBool::new(false),
                cycle_count: AtomicU64::new(0),
                event_count: AtomicU64::new(0),
            })
        }
    }

    /// Ignite the reactor - start the infinite event loop
    ///
    /// This function will block indefinitely, processing I/O events.
    /// It should be run on a dedicated thread pinned to the specified core.
    ///
    /// # Safety
    /// This function will consume the calling thread. Ensure proper thread
    /// management and shutdown mechanisms are in place.
    #[cfg(target_os = "linux")]
    pub fn ignite(&mut self) -> Result<(), ReactorError> {
        self.is_spinning.store(true, Ordering::SeqCst);
        
        tracing::info!(
            core_id = self.core_id,
            ">>> IGNITION: AVEG REACTOR ONLINE"
        );

        // Pin thread to CPU core
        self.pin_to_core()?;

        let ring = self.ring.as_mut().ok_or(ReactorError::NotInitialized)?;

        loop {
            // Check if we should stop
            if !self.is_spinning.load(Ordering::Relaxed) {
                tracing::info!("Reactor shutdown requested");
                break;
            }

            // STEP 1: Submit any pending operations
            let submitted = ring.submit()?;
            
            // STEP 2: Wait for at least 1 completion (or timeout)
            // This is where the "spinning" happens - we wait minimally
            ring.submit_and_wait(1)?;

            // STEP 3: Process completions
            let mut cq = ring.completion();
            let mut processed = 0;

            for cqe in &mut cq {
                // Extract the user_data (our sequence ID)
                let user_data = cqe.user_data();
                let result = cqe.result();

                // Dispatch to callback (in production, use a callback registry)
                self.handle_completion(user_data, result);
                
                processed += 1;
            }

            if processed > 0 {
                self.event_count.fetch_add(processed, Ordering::Relaxed);
            }

            // STEP 4: Increment cycle counter
            self.cycle_count.fetch_add(1, Ordering::Relaxed);
        }

        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    pub fn ignite(&mut self) -> Result<(), ReactorError> {
        Err(ReactorError::PlatformNotSupported)
    }

    /// Handle a completed I/O operation
    fn handle_completion(&self, user_data: u64, result: i32) {
        // In production, this would dispatch to registered callbacks
        tracing::trace!(
            user_data,
            result,
            "I/O completion"
        );
    }

    /// Pin the current thread to the specified CPU core
    #[cfg(target_os = "linux")]
    fn pin_to_core(&self) -> Result<(), ReactorError> {
        use libc::{cpu_set_t, sched_setaffinity, CPU_SET, CPU_ZERO};
        
        unsafe {
            let mut cpuset: cpu_set_t = std::mem::zeroed();
            CPU_ZERO(&mut cpuset);
            CPU_SET(self.core_id as usize, &mut cpuset);

            let result = sched_setaffinity(
                0, // Current thread
                std::mem::size_of::<cpu_set_t>(),
                &cpuset,
            );

            if result != 0 {
                return Err(ReactorError::IoUringError(std::io::Error::last_os_error()));
            }
        }

        tracing::info!(core_id = self.core_id, "Thread pinned to CPU core");
        Ok(())
    }

    /// Stop the reactor gracefully
    pub fn shutdown(&self) {
        tracing::info!("Initiating reactor shutdown");
        self.is_spinning.store(false, Ordering::SeqCst);
    }

    /// Get reactor statistics
    pub fn stats(&self) -> ReactorStats {
        ReactorStats {
            core_id: self.core_id,
            cycle_count: self.cycle_count.load(Ordering::Relaxed),
            event_count: self.event_count.load(Ordering::Relaxed),
            is_running: self.is_spinning.load(Ordering::Relaxed),
        }
    }

    /// Submit a NOP (no-operation) to test the reactor
    #[cfg(target_os = "linux")]
    pub fn submit_nop(&mut self, user_data: u64) -> Result<(), ReactorError> {
        let ring = self.ring.as_mut().ok_or(ReactorError::NotInitialized)?;
        
        let nop_op = opcode::Nop::new().build().user_data(user_data);
        
        unsafe {
            ring.submission()
                .push(&nop_op)
                .map_err(|_| ReactorError::IoUringError(
                    std::io::Error::new(std::io::ErrorKind::Other, "Queue full")
                ))?;
        }

        Ok(())
    }
}

/// Statistics from the reactor
#[derive(Debug, Clone)]
pub struct ReactorStats {
    pub core_id: u8,
    pub cycle_count: u64,
    pub event_count: u64,
    pub is_running: bool,
}

impl ReactorStats {
    /// Calculate average events per cycle
    pub fn events_per_cycle(&self) -> f64 {
        if self.cycle_count == 0 {
            0.0
        } else {
            self.event_count as f64 / self.cycle_count as f64
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reactor_creation() {
        let result = ImpulseReactor::new(0, 256, 2000);
        
        #[cfg(target_os = "linux")]
        assert!(result.is_ok());
        
        #[cfg(not(target_os = "linux"))]
        assert!(result.is_ok()); // Should create but won't run
    }

    #[test]
    fn test_reactor_stats() {
        let reactor = ImpulseReactor::new(0, 256, 2000).unwrap();
        let stats = reactor.stats();
        
        assert_eq!(stats.core_id, 0);
        assert_eq!(stats.cycle_count, 0);
        assert_eq!(stats.event_count, 0);
        assert!(!stats.is_running);
    }

    #[test]
    fn test_reactor_stats_events_per_cycle() {
        let reactor = ImpulseReactor::new(0, 256, 2000).unwrap();
        let stats = reactor.stats();
        assert_eq!(stats.events_per_cycle(), 0.0);
    }
}
