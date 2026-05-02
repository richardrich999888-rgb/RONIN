//! Device Abstraction Layer
//!
//! This module provides trait definitions for userspace device drivers
//! (NVMe, NIC) that bypass the kernel for maximum performance.
//!
//! # Architecture (SYNTRIASS Labs)
//! Inventor: Katta Naga Sri Ganesh

use thiserror::Error;

#[derive(Error, Debug)]
pub enum DeviceError {
    #[error("Device not found: {0}")]
    NotFound(String),
    
    #[error("Device initialization failed: {0}")]
    InitFailed(String),
    
    #[error("I/O operation failed: {0}")]
    IoError(String),
    
    #[error("DMA mapping failed")]
    DmaError,
}

/// Trait for devices that support Direct Memory Access (DMA)
///
/// This allows hardware to write directly into the Arena without CPU involvement.
pub trait DmaCapable {
    /// Map a memory region for DMA access
    ///
    /// # Arguments
    /// * `physical_addr` - Physical memory address to map
    /// * `size` - Size of the region in bytes
    ///
    /// # Returns
    /// A handle that can be used to reference this mapping
    fn map_dma_region(&mut self, physical_addr: u64, size: usize) -> Result<DmaHandle, DeviceError>;
    
    /// Unmap a previously mapped DMA region
    fn unmap_dma_region(&mut self, handle: DmaHandle) -> Result<(), DeviceError>;
    
    /// Get the device's DMA capabilities
    fn dma_capabilities(&self) -> DmaCapabilities;
}

/// Handle to a DMA-mapped memory region
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaHandle(pub u64);

/// DMA capabilities of a device
#[derive(Debug, Clone)]
pub struct DmaCapabilities {
    /// Maximum transfer size in bytes
    pub max_transfer_size: usize,
    
    /// Required alignment for DMA buffers
    pub alignment: usize,
    
    /// Whether the device supports scatter-gather DMA
    pub scatter_gather: bool,
}

/// Trait for Network Interface Cards (NICs)
pub trait NetworkDevice: DmaCapable {
    /// Get the MAC address of the device
    fn mac_address(&self) -> [u8; 6];
    
    /// Receive a packet directly into the Arena
    ///
    /// # Arguments
    /// * `slot_ptr` - Pointer to Arena slot where packet should be written
    /// * `max_size` - Maximum packet size
    ///
    /// # Returns
    /// The actual number of bytes received
    fn receive_packet(&mut self, slot_ptr: *mut u8, max_size: usize) -> Result<usize, DeviceError>;
    
    /// Transmit a packet from the Arena
    ///
    /// # Arguments
    /// * `slot_ptr` - Pointer to Arena slot containing packet data
    /// * `size` - Size of the packet in bytes
    fn transmit_packet(&mut self, slot_ptr: *const u8, size: usize) -> Result<(), DeviceError>;
    
    /// Get link status
    fn link_status(&self) -> LinkStatus;
}

/// Network link status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkStatus {
    Up { speed_mbps: u32 },
    Down,
}

/// Trait for NVMe storage devices
pub trait StorageDevice: DmaCapable {
    /// Read data directly into the Arena
    ///
    /// # Arguments
    /// * `lba` - Logical Block Address to read from
    /// * `slot_ptr` - Pointer to Arena slot where data should be written
    /// * `block_count` - Number of blocks to read
    fn read_blocks(&mut self, lba: u64, slot_ptr: *mut u8, block_count: u32) -> Result<(), DeviceError>;
    
    /// Write data from the Arena
    ///
    /// # Arguments
    /// * `lba` - Logical Block Address to write to
    /// * `slot_ptr` - Pointer to Arena slot containing data
    /// * `block_count` - Number of blocks to write
    fn write_blocks(&mut self, lba: u64, slot_ptr: *const u8, block_count: u32) -> Result<(), DeviceError>;
    
    /// Get device capacity in blocks
    fn capacity_blocks(&self) -> u64;
    
    /// Get block size in bytes
    fn block_size(&self) -> u32;
}

/// Placeholder implementation for future hardware integration
pub struct PlaceholderNic {
    mac: [u8; 6],
}

impl PlaceholderNic {
    pub fn new() -> Self {
        Self {
            mac: [0x02, 0x00, 0x00, 0x00, 0x00, 0x01], // Locally administered MAC
        }
    }
}

impl DmaCapable for PlaceholderNic {
    fn map_dma_region(&mut self, _physical_addr: u64, _size: usize) -> Result<DmaHandle, DeviceError> {
        Ok(DmaHandle(0))
    }
    
    fn unmap_dma_region(&mut self, _handle: DmaHandle) -> Result<(), DeviceError> {
        Ok(())
    }
    
    fn dma_capabilities(&self) -> DmaCapabilities {
        DmaCapabilities {
            max_transfer_size: 9000, // Jumbo frames
            alignment: 64,
            scatter_gather: true,
        }
    }
}

impl NetworkDevice for PlaceholderNic {
    fn mac_address(&self) -> [u8; 6] {
        self.mac
    }
    
    fn receive_packet(&mut self, _slot_ptr: *mut u8, _max_size: usize) -> Result<usize, DeviceError> {
        // Placeholder: would interface with actual NIC hardware
        Err(DeviceError::IoError("Not implemented".to_string()))
    }
    
    fn transmit_packet(&mut self, _slot_ptr: *const u8, _size: usize) -> Result<(), DeviceError> {
        // Placeholder: would interface with actual NIC hardware
        Err(DeviceError::IoError("Not implemented".to_string()))
    }
    
    fn link_status(&self) -> LinkStatus {
        LinkStatus::Up { speed_mbps: 10000 } // 10 Gbps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_placeholder_nic() {
        let nic = PlaceholderNic::new();
        let mac = nic.mac_address();
        assert_eq!(mac[0], 0x02);
        
        let status = nic.link_status();
        assert!(matches!(status, LinkStatus::Up { .. }));
    }
}
