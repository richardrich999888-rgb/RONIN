#![cfg(feature = "python")]
//! SPIN Python Bindings
//!
//! Provides the bridge between Rust core and Python SDK using PyO3.

use pyo3::prelude::*;
use crate::spinvq::SpinVQIndex;

#[pyclass]
pub struct PySpinVQ {
    inner: SpinVQIndex,
}

#[pymethods]
impl PySpinVQ {
    #[new]
    pub fn new() -> Self {
        Self {
            inner: SpinVQIndex::new_compressed(),
        }
    }

    pub fn add(&mut self, vector: Vec<f32>) {
        self.inner.add(&vector);
    }

    pub fn search(&self, query: Vec<f32>, k: usize) -> PyResult<Vec<usize>> {
        Ok(self.inner.search_hierarchical(&query, k, 10))
    }

    pub fn compression_ratio(&self) -> f32 {
        self.inner.compression_ratio()
    }

    pub fn memory_usage_mb(&self) -> f32 {
        (self.inner.memory_bytes() as f32) / (1024.0 * 1024.0)
    }
}

/// The SPIN Python module
#[pymodule]
fn spin_sdk(_py: Python, m: &PyModule) -> PyResult<()> {
    m.add_class::<PySpinVQ>()?;
    Ok(())
}
