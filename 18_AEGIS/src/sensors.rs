//! Physical Sensor Array Interface
//!
//! Provides interface to physical sensors for containment verification.
//!
//! PATENT CLAIM: Physical sensor verification of containment integrity
//! CRI 2025 Compliance: Physical component interaction

/// Individual sensor reading
#[derive(Clone, Debug)]
pub struct SensorReading {
    pub sensor_id: String,
    pub value: f64,
    pub unit: String,
    pub timestamp: u64,
    pub is_anomalous: bool,
}
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;

/// Physical sensor array with hardware integration
///
/// In production, interfaces with:
/// - Temperature sensors
/// - Pressure sensors
/// - Motion sensors
/// - Network activity sensors
/// - Power consumption sensors
pub struct PhysicalSensorArray {
    /// Whether sensors are enabled
    pub(crate) enabled: bool,
    /// Last sensor readings
    pub(crate) readings: Arc<Mutex<HashMap<String, SensorReading>>>,
    /// Hardware sensor drivers
    drivers: Vec<Box<dyn SensorDriver>>,
}

/// Trait for sensor drivers
pub trait SensorDriver: Send + Sync {
    /// Read current sensor value
    fn read(&self) -> Result<f64, SensorError>;
    
    /// Get sensor ID
    fn sensor_id(&self) -> &str;
    
    /// Get sensor unit
    fn unit(&self) -> &str;
    
    /// Check if sensor is healthy
    fn is_healthy(&self) -> bool;
}

/// Temperature sensor driver
pub struct TemperatureSensor {
    sensor_id: String,
    // In production: I2C/SPI interface to actual sensor
    _hardware_interface: (),
}

impl TemperatureSensor {
    pub fn new(sensor_id: String) -> Self {
        Self {
            sensor_id,
            _hardware_interface: (),
        }
    }
}

impl SensorDriver for TemperatureSensor {
    fn read(&self) -> Result<f64, SensorError> {
        // In production: read from I2C/SPI sensor
        // For now: return placeholder
        Ok(25.0) // 25°C
    }
    
    fn sensor_id(&self) -> &str {
        &self.sensor_id
    }
    
    fn unit(&self) -> &str {
        "°C"
    }
    
    fn is_healthy(&self) -> bool {
        true
    }
}

/// Pressure sensor driver
pub struct PressureSensor {
    sensor_id: String,
    _hardware_interface: (),
}

impl PressureSensor {
    pub fn new(sensor_id: String) -> Self {
        Self {
            sensor_id,
            _hardware_interface: (),
        }
    }
}

impl SensorDriver for PressureSensor {
    fn read(&self) -> Result<f64, SensorError> {
        // In production: read from pressure sensor
        Ok(1013.25) // Standard atmospheric pressure (hPa)
    }
    
    fn sensor_id(&self) -> &str {
        &self.sensor_id
    }
    
    fn unit(&self) -> &str {
        "hPa"
    }
    
    fn is_healthy(&self) -> bool {
        true
    }
}

/// Motion sensor driver (detects physical movement)
pub struct MotionSensor {
    sensor_id: String,
    _hardware_interface: (),
}

impl MotionSensor {
    pub fn new(sensor_id: String) -> Self {
        Self {
            sensor_id,
            _hardware_interface: (),
        }
    }
}

impl SensorDriver for MotionSensor {
    fn read(&self) -> Result<f64, SensorError> {
        // In production: read from accelerometer/gyroscope
        // Returns motion magnitude
        Ok(0.0) // No motion
    }
    
    fn sensor_id(&self) -> &str {
        &self.sensor_id
    }
    
    fn unit(&self) -> &str {
        "g"
    }
    
    fn is_healthy(&self) -> bool {
        true
    }
}

/// Network activity sensor (detects network I/O)
pub struct NetworkActivitySensor {
    sensor_id: String,
    _hardware_interface: (),
}

impl NetworkActivitySensor {
    pub fn new(sensor_id: String) -> Self {
        Self {
            sensor_id,
            _hardware_interface: (),
        }
    }
}

impl SensorDriver for NetworkActivitySensor {
    fn read(&self) -> Result<f64, SensorError> {
        // In production: read from network interface statistics
        // Returns bytes per second
        Ok(0.0) // No network activity
    }
    
    fn sensor_id(&self) -> &str {
        &self.sensor_id
    }
    
    fn unit(&self) -> &str {
        "bytes/s"
    }
    
    fn is_healthy(&self) -> bool {
        true
    }
}

impl PhysicalSensorArray {
    /// Create new sensor array
    pub fn new(enabled: bool) -> Self {
        let mut drivers: Vec<Box<dyn SensorDriver>> = Vec::new();
        
        if enabled {
            // Initialize default sensors
            drivers.push(Box::new(TemperatureSensor::new("temp_001".into())));
            drivers.push(Box::new(PressureSensor::new("pressure_001".into())));
            drivers.push(Box::new(MotionSensor::new("motion_001".into())));
            drivers.push(Box::new(NetworkActivitySensor::new("network_001".into())));
        }
        
        Self {
            enabled,
            readings: Arc::new(Mutex::new(HashMap::new())),
            drivers,
        }
    }
    
    /// Read all sensors
    pub fn read_all(&self) -> Result<HashMap<String, SensorReading>, SensorError> {
        if !self.enabled {
            return Ok(HashMap::new());
        }
        
        let mut readings = HashMap::new();
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        for driver in &self.drivers {
            match driver.read() {
                Ok(value) => {
                    let reading = SensorReading {
                        sensor_id: driver.sensor_id().to_string(),
                        value,
                        unit: driver.unit().to_string(),
                        timestamp,
                        is_anomalous: self.check_anomaly(driver.sensor_id(), value),
                    };
                    readings.insert(driver.sensor_id().to_string(), reading.clone());
                    
                    // Update cached readings
                    let mut cached = self.readings.lock().unwrap();
                    cached.insert(driver.sensor_id().to_string(), reading);
                }
                Err(e) => {
                    return Err(e);
                }
            }
        }
        
        Ok(readings)
    }
    
    /// Check if sensor reading is anomalous
    fn check_anomaly(&self, sensor_id: &str, value: f64) -> bool {
        // In production: compare against expected ranges
        // For now: simple threshold checks
        match sensor_id {
            id if id.starts_with("temp_") => {
                value < -50.0 || value > 100.0 // Temperature anomaly
            }
            id if id.starts_with("pressure_") => {
                value < 800.0 || value > 1200.0 // Pressure anomaly
            }
            id if id.starts_with("motion_") => {
                value > 1.0 // Significant motion detected
            }
            id if id.starts_with("network_") => {
                value > 1_000_000.0 // High network activity (1MB/s)
            }
            _ => false,
        }
    }
    
    /// Get last reading for a sensor
    pub fn get_reading(&self, sensor_id: &str) -> Option<SensorReading> {
        let readings = self.readings.lock().unwrap();
        readings.get(sensor_id).cloned()
    }
    
    /// Check if all sensors are healthy
    pub fn all_healthy(&self) -> bool {
        self.drivers.iter().all(|d| d.is_healthy())
    }
}

/// Sensor errors
#[derive(Debug, Clone)]
pub enum SensorError {
    ReadFailed(String),
    SensorNotFound,
    HardwareError(String),
    Timeout,
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_sensor_array_creation() {
        let array = PhysicalSensorArray::new(true);
        assert!(array.enabled);
    }
    
    #[test]
    fn test_sensor_readings() {
        let array = PhysicalSensorArray::new(true);
        let readings = array.read_all().unwrap();
        assert!(!readings.is_empty());
    }
    
    #[test]
    fn test_temperature_sensor() {
        let sensor = TemperatureSensor::new("test_temp".into());
        let value = sensor.read().unwrap();
        assert!(value >= -50.0 && value <= 100.0);
    }
}
