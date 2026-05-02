use crate::algebra::{Operation, State};
use crate::runtime::host_functions::{define_host_functions, HostState};
use anyhow::{Context, Result};
use wasmtime::*;

/// StateWeave WASM Runtime
pub struct WasmRuntime {
    engine: Engine,
}

impl WasmRuntime {
    /// Create new runtime with gas metering enabled
    pub fn new() -> Result<Self> {
        let mut config = Config::new();
        
        // Enable gas metering (prevent infinite loops)
        config.consume_fuel(true);
        
        // Enable WASM features
        config.wasm_simd(false); // Disable SIMD for determinism
        config.wasm_relaxed_simd(false); // Disable relaxed SIMD for determinism
        config.wasm_threads(false); // Disable threads for determinism
        config.wasm_reference_types(true);
        config.wasm_bulk_memory(true);

        let engine = Engine::new(&config)?;
        
        Ok(Self { engine })
    }

    /// Load WASM module from bytes
    pub fn load_module(&self, wasm_bytes: &[u8]) -> Result<Module> {
        Module::from_binary(&self.engine, wasm_bytes)
            .context("Failed to load WASM module")
    }

    /// Execute a WASM function with given state
    pub fn execute_function(
        &self,
        module: &Module,
        function_name: &str,
        state: State,
    ) -> Result<State> {
        // Create linker and define host functions
        let mut linker = Linker::new(&self.engine);
        define_host_functions(&mut linker)?;

        // Create host state
        let host_state = HostState::new(state);

        // Create store with gas limit
        let mut store = Store::new(&self.engine, host_state);
        store.set_fuel(10_000_000)?; // 10M instructions max

        // Instantiate module
        let instance = linker
            .instantiate(&mut store, module)
            .context("Failed to instantiate WASM module")?;

        // Get the function to call
        let func = instance
            .get_typed_func::<(), ()>(&mut store, function_name)
            .context(format!("Function '{}' not found in module", function_name))?;

        // Execute the function
        func.call(&mut store, ())
            .context("WASM function execution failed")?;

        // Extract final state
        let final_state = {
            let host_state = store.data();
            let state_guard = host_state.state.lock().unwrap();
            state_guard.clone()
        };

        // Check remaining fuel
        let remaining_fuel = store.get_fuel()?;
        println!("Fuel consumed: {} instructions", 10_000_000 - remaining_fuel);

        Ok(final_state)
    }

    /// Execute an operation using WASM module
    pub fn execute_operation(
        &self,
        module: &Module,
        _operation: &Operation,
        state: State,
    ) -> Result<State> {
        // For now, we execute a generic "apply_operation" function
        // In production, this would serialize the operation and pass it to WASM
        self.execute_function(module, "apply_operation", state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_runtime_creation() {
        let runtime = WasmRuntime::new();
        assert!(runtime.is_ok());
    }

    #[test]
    fn test_load_invalid_module() {
        let runtime = WasmRuntime::new().unwrap();
        let invalid_wasm = vec![0x00, 0x01, 0x02]; // Not valid WASM
        
        let result = runtime.load_module(&invalid_wasm);
        assert!(result.is_err());
    }
}
