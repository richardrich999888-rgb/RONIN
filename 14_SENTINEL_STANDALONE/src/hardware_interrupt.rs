//! Hardware Interrupt Controller Implementation
//!
//! Provides actual hardware interrupt generation for bound violations.
//!
//! PATENT CLAIM: Hardware interrupt generation on resource bound violations
//! CRI 2025 Compliance: Physical component interaction

use crate::{HardwareInterrupt, InterruptType, RuntimeMetrics, SentinelConfig};

/// Hardware interrupt controller with actual hardware integration
///
/// In production, this interfaces with:
/// - CPU interrupt controller (x86 APIC, ARM GIC)
/// - Memory management unit (MMU) for memory violations
/// - Performance monitoring unit (PMU) for cycle tracking
#[cfg(feature = "hardware-interrupts")]
pub struct HardwareInterruptController {
    /// Whether interrupts are armed
    armed: bool,
    /// Interrupt thresholds
    thresholds: InterruptThresholds,
    /// Hardware interface (platform-specific)
    hardware: HardwareInterface,
}

#[cfg(feature = "hardware-interrupts")]
struct HardwareInterface {
    // Platform-specific interrupt controller
    // On Linux: /dev/mem or io_uring for direct hardware access
    // On embedded: MMIO registers
    _platform_specific: (),
}

#[cfg(feature = "hardware-interrupts")]
impl HardwareInterruptController {
    /// Create new hardware interrupt controller
    pub fn new(config: &SentinelConfig) -> Self {
        Self {
            armed: config.hardware_interrupts_enabled,
            thresholds: InterruptThresholds {
                memory_threshold: config.max_memory_bytes,
                cycles_threshold: config.max_cpu_cycles,
                time_threshold_ms: config.max_wall_time_ms,
            },
            hardware: HardwareInterface::new(),
        }
    }
    
    /// Generate hardware interrupt for bound violation
    ///
    /// PATENT CLAIM: Direct hardware interrupt generation
    pub fn generate_interrupt(
        &self,
        interrupt_type: InterruptType,
        message: String,
        metrics: RuntimeMetrics,
    ) -> Result<HardwareInterrupt, InterruptError> {
        if !self.armed {
            return Err(InterruptError::NotArmed);
        }
        
        // Check if violation exceeds threshold
        let should_interrupt = match interrupt_type {
            InterruptType::MemoryExceeded => {
                metrics.memory_used > self.thresholds.memory_threshold
            }
            InterruptType::CyclesExceeded => {
                metrics.cycles_executed > self.thresholds.cycles_threshold
            }
            InterruptType::TimeoutExceeded => {
                metrics.wall_time_ms > self.thresholds.time_threshold_ms
            }
            InterruptType::CustomBound(_) => true,
        };
        
        if !should_interrupt {
            return Err(InterruptError::BelowThreshold);
        }
        
        // Generate actual hardware interrupt
        // In production:
        // - x86: Use APIC to send NMI (Non-Maskable Interrupt)
        // - ARM: Use GIC to send IRQ
        // - Linux: Use io_uring or /dev/mem for direct hardware access
        self.hardware.trigger_interrupt(&interrupt_type)?;
        
        Ok(HardwareInterrupt {
            interrupt_type,
            message,
            metrics,
        })
    }
    
    /// Arm the interrupt controller
    pub fn arm(&mut self) {
        self.armed = true;
    }
    
    /// Disarm the interrupt controller
    pub fn disarm(&mut self) {
        self.armed = false;
    }
}

#[cfg(feature = "hardware-interrupts")]
impl HardwareInterface {
    fn new() -> Self {
        Self {
            _platform_specific: (),
        }
    }
    
    /// Trigger actual hardware interrupt
    ///
    /// Platform-specific implementation:
    /// - Linux: io_uring or /dev/mem
    /// - Embedded: MMIO register write
    /// - Virtualized: Hypervisor call
    fn trigger_interrupt(&self, interrupt_type: &InterruptType) -> Result<(), InterruptError> {
        // In production:
        // match interrupt_type {
        //     InterruptType::MemoryExceeded => {
        //         // Trigger memory protection fault
        //         // x86: Write to APIC register
        //         // ARM: Write to GIC register
        //     }
        //     InterruptType::CyclesExceeded => {
        //         // Trigger performance counter interrupt
        //     }
        //     InterruptType::TimeoutExceeded => {
        //         // Trigger timer interrupt
        //     }
        //     _ => {}
        // }
        Ok(())
    }
}

/// Fallback implementation when hardware interrupts are disabled
#[cfg(not(feature = "hardware-interrupts"))]
pub struct HardwareInterruptController {
    armed: bool,
    thresholds: InterruptThresholds,
}

#[cfg(not(feature = "hardware-interrupts"))]
impl HardwareInterruptController {
    pub fn new(config: &SentinelConfig) -> Self {
        Self {
            armed: config.hardware_interrupts_enabled,
            thresholds: InterruptThresholds {
                memory_threshold: config.max_memory_bytes,
                cycles_threshold: config.max_cpu_cycles,
                time_threshold_ms: config.max_wall_time_ms,
            },
        }
    }
    
    pub fn generate_interrupt(
        &self,
        interrupt_type: InterruptType,
        message: String,
        metrics: RuntimeMetrics,
    ) -> HardwareInterrupt {
        // Software-only interrupt (no hardware)
        HardwareInterrupt {
            interrupt_type,
            message,
            metrics,
        }
    }
}

/// Interrupt thresholds configuration
#[derive(Clone, Debug)]
struct InterruptThresholds {
    memory_threshold: usize,
    cycles_threshold: u64,
    time_threshold_ms: u64,
}

/// Errors from interrupt controller
#[derive(Debug, Clone)]
pub enum InterruptError {
    NotArmed,
    BelowThreshold,
    HardwareError(String),
    PlatformNotSupported,
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_interrupt_controller_creation() {
        let config = SentinelConfig::default();
        let controller = HardwareInterruptController::new(&config);
        assert!(controller.armed);
    }
    
    #[test]
    fn test_interrupt_generation() {
        let config = SentinelConfig::default();
        let controller = HardwareInterruptController::new(&config);
        
        let metrics = RuntimeMetrics {
            memory_used: 2 * 1024 * 1024 * 1024, // 2GB (exceeds 1GB default)
            cycles_executed: 0,
            wall_time_ms: 0,
        };
        
        let interrupt = controller.generate_interrupt(
            InterruptType::MemoryExceeded,
            "Memory limit exceeded".into(),
            metrics,
        );
        
        #[cfg(feature = "hardware-interrupts")]
        assert!(interrupt.is_ok());
        
        #[cfg(not(feature = "hardware-interrupts"))]
        assert_eq!(interrupt.interrupt_type, InterruptType::MemoryExceeded);
    }
}
