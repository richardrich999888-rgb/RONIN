//! Round-Robin Task Scheduler
//!
//! Provides fair scheduling of tasks over the AVEG reactor.
//!
//! # Architecture (SYNTRIASS Labs)
//! Inventor: Katta Naga Sri Ganesh

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum SchedulerError {
    #[error("Task queue is full")]
    QueueFull,
    
    #[error("No tasks available")]
    NoTasks,
    
    #[error("Task execution failed: {0}")]
    ExecutionFailed(String),
}

/// A task that can be scheduled
pub trait Task: Send {
    /// Execute the task
    fn execute(&mut self) -> Result<(), Box<dyn std::error::Error>>;
    
    /// Get task priority (lower = higher priority)
    fn priority(&self) -> u8 {
        128 // Default medium priority
    }
    
    /// Get task ID for tracking
    fn id(&self) -> u64;
}

/// Round-Robin Scheduler
///
/// Provides fair scheduling of tasks without starvation.
/// Tasks are executed in FIFO order within their priority level.
pub struct RoundRobinScheduler {
    /// Task queue
    queue: Arc<Mutex<VecDeque<Box<dyn Task>>>>,
    
    /// Maximum queue size
    max_queue_size: usize,
    
    /// Total tasks scheduled
    total_scheduled: u64,
    
    /// Total tasks executed
    total_executed: u64,
}

impl RoundRobinScheduler {
    /// Create a new scheduler
    ///
    /// # Arguments
    /// * `max_queue_size` - Maximum number of tasks in queue
    pub fn new(max_queue_size: usize) -> Self {
        tracing::info!(max_queue_size, "Initializing Round-Robin Scheduler");
        
        Self {
            queue: Arc::new(Mutex::new(VecDeque::with_capacity(max_queue_size))),
            max_queue_size,
            total_scheduled: 0,
            total_executed: 0,
        }
    }

    /// Schedule a task for execution
    ///
    /// # Arguments
    /// * `task` - The task to schedule
    ///
    /// # Errors
    /// Returns `SchedulerError::QueueFull` if the queue is at capacity
    pub fn schedule(&mut self, task: Box<dyn Task>) -> Result<(), SchedulerError> {
        let mut queue = self.queue.lock().unwrap();
        
        if queue.len() >= self.max_queue_size {
            return Err(SchedulerError::QueueFull);
        }
        
        tracing::debug!(task_id = task.id(), "Scheduling task");
        queue.push_back(task);
        self.total_scheduled += 1;
        
        Ok(())
    }

    /// Execute the next task in the queue
    ///
    /// # Returns
    /// `Ok(true)` if a task was executed, `Ok(false)` if queue was empty
    pub fn execute_next(&mut self) -> Result<bool, SchedulerError> {
        let mut task = {
            let mut queue = self.queue.lock().unwrap();
            queue.pop_front()
        };
        
        match task {
            Some(ref mut t) => {
                let task_id = t.id();
                tracing::trace!(task_id, "Executing task");
                
                t.execute()
                    .map_err(|e| SchedulerError::ExecutionFailed(e.to_string()))?;
                
                self.total_executed += 1;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// Execute all pending tasks
    ///
    /// # Returns
    /// The number of tasks executed
    pub fn execute_all(&mut self) -> Result<usize, SchedulerError> {
        let mut count = 0;
        
        while self.execute_next()? {
            count += 1;
        }
        
        Ok(count)
    }

    /// Get the number of pending tasks
    pub fn pending_count(&self) -> usize {
        self.queue.lock().unwrap().len()
    }

    /// Get scheduler statistics
    pub fn stats(&self) -> SchedulerStats {
        SchedulerStats {
            total_scheduled: self.total_scheduled,
            total_executed: self.total_executed,
            pending: self.pending_count(),
            max_queue_size: self.max_queue_size,
        }
    }
}

/// Scheduler statistics
#[derive(Debug, Clone)]
pub struct SchedulerStats {
    pub total_scheduled: u64,
    pub total_executed: u64,
    pub pending: usize,
    pub max_queue_size: usize,
}

impl SchedulerStats {
    /// Calculate queue utilization (0.0 to 1.0)
    pub fn utilization(&self) -> f64 {
        self.pending as f64 / self.max_queue_size as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyTask {
        id: u64,
        executed: Arc<Mutex<bool>>,
    }

    impl Task for DummyTask {
        fn execute(&mut self) -> Result<(), Box<dyn std::error::Error>> {
            *self.executed.lock().unwrap() = true;
            Ok(())
        }

        fn id(&self) -> u64 {
            self.id
        }
    }

    #[test]
    fn test_scheduler_basic() {
        let mut scheduler = RoundRobinScheduler::new(10);
        
        let executed = Arc::new(Mutex::new(false));
        let task = Box::new(DummyTask {
            id: 1,
            executed: executed.clone(),
        });
        
        scheduler.schedule(task).unwrap();
        assert_eq!(scheduler.pending_count(), 1);
        
        let result = scheduler.execute_next().unwrap();
        assert!(result);
        assert_eq!(scheduler.pending_count(), 0);
        assert!(*executed.lock().unwrap());
    }

    #[test]
    fn test_scheduler_queue_full() {
        let mut scheduler = RoundRobinScheduler::new(2);
        
        for i in 0..2 {
            let task = Box::new(DummyTask {
                id: i,
                executed: Arc::new(Mutex::new(false)),
            });
            scheduler.schedule(task).unwrap();
        }
        
        let task = Box::new(DummyTask {
            id: 3,
            executed: Arc::new(Mutex::new(false)),
        });
        
        let result = scheduler.schedule(task);
        assert!(matches!(result, Err(SchedulerError::QueueFull)));
    }

    #[test]
    fn test_scheduler_execute_all() {
        let mut scheduler = RoundRobinScheduler::new(10);
        let executed_flags: Vec<Arc<Mutex<bool>>> = (0..5)
            .map(|_| Arc::new(Mutex::new(false)))
            .collect();
        for (i, flag) in executed_flags.iter().enumerate() {
            let task = Box::new(DummyTask {
                id: i as u64,
                executed: Arc::clone(flag),
            });
            scheduler.schedule(task).unwrap();
        }
        let count = scheduler.execute_all().unwrap();
        assert_eq!(count, 5);
        assert_eq!(scheduler.pending_count(), 0);
        for flag in &executed_flags {
            assert!(*flag.lock().unwrap());
        }
    }

    #[test]
    fn test_scheduler_stats_utilization() {
        let mut scheduler = RoundRobinScheduler::new(4);
        let stats_empty = scheduler.stats();
        assert_eq!(stats_empty.pending, 0);
        assert_eq!(stats_empty.utilization(), 0.0);
        let task = Box::new(DummyTask {
            id: 1,
            executed: Arc::new(Mutex::new(false)),
        });
        scheduler.schedule(task).unwrap();
        let stats_one = scheduler.stats();
        assert_eq!(stats_one.pending, 1);
        assert_eq!(stats_one.utilization(), 0.25);
    }
}
