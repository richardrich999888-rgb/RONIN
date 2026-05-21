use stateweave_core::{State, WasmRuntime};

#[test]
fn test_wasm_runtime_initialization() {
    let runtime = WasmRuntime::new();
    assert!(runtime.is_ok(), "Runtime should initialize successfully");
}

#[test]
fn test_load_wasm_module() {
    let runtime = WasmRuntime::new().unwrap();
    
    // Load the test module
    let wasm_bytes = include_bytes!("wasm_modules/test_module.wasm");
    let module = runtime.load_module(wasm_bytes);
    
    assert!(module.is_ok(), "Should load valid WASM module");
}

#[test]
fn test_execute_wasm_function() {
    let runtime = WasmRuntime::new().unwrap();
    let wasm_bytes = include_bytes!("wasm_modules/test_module.wasm");
    let module = runtime.load_module(wasm_bytes).unwrap();

    // Create initial state
    let state = State::new();

    // Execute the apply_operation function
    let result = runtime.execute_function(&module, "apply_operation", state);
    
    assert!(result.is_ok(), "WASM execution should succeed");
    
    let final_state = result.unwrap();
    
    // Verify counter was incremented
    use stateweave_core::Value;
    assert_eq!(
        final_state.get("counter"),
        Some(&Value::Integer(1)),
        "Counter should be incremented to 1"
    );
}

#[test]
fn test_wasm_state_persistence() {
    let runtime = WasmRuntime::new().unwrap();
    let wasm_bytes = include_bytes!("wasm_modules/test_module.wasm");
    let module = runtime.load_module(wasm_bytes).unwrap();

    // Start with counter = 5
    let mut state = State::new();
    use stateweave_core::Value;
    state.data.insert("counter".to_string(), Value::Integer(5));

    // Execute operation (should increment to 6)
    let result = runtime.execute_function(&module, "apply_operation", state).unwrap();
    
    assert_eq!(
        result.get("counter"),
        Some(&Value::Integer(6)),
        "Counter should increment from 5 to 6"
    );
}

#[test]
fn test_multiple_executions() {
    let runtime = WasmRuntime::new().unwrap();
    let wasm_bytes = include_bytes!("wasm_modules/test_module.wasm");
    let module = runtime.load_module(wasm_bytes).unwrap();

    let mut state = State::new();

    // Execute 10 times
    for i in 0..10 {
        state = runtime
            .execute_function(&module, "apply_operation", state)
            .unwrap();
        
        use stateweave_core::Value;
        assert_eq!(
            state.get("counter"),
            Some(&Value::Integer(i + 1)),
            "Counter should be at {}", i + 1
        );
    }
}

#[test]
fn test_gas_metering() {
    let runtime = WasmRuntime::new().unwrap();
    let wasm_bytes = include_bytes!("wasm_modules/test_module.wasm");
    let module = runtime.load_module(wasm_bytes).unwrap();

    let state = State::new();

    // This should complete within gas limits
    let result = runtime.execute_function(&module, "apply_operation", state);
    assert!(result.is_ok(), "Should execute within gas limits");
}

#[test]
fn test_decrement_operation() {
    let runtime = WasmRuntime::new().unwrap();
    let wasm_bytes = include_bytes!("wasm_modules/test_module.wasm");
    let module = runtime.load_module(wasm_bytes).unwrap();

    let mut state = State::new();
    use stateweave_core::Value;
    state.data.insert("counter".to_string(), Value::Integer(10));

    let result = runtime
        .execute_function(&module, "decrement_counter", state)
        .unwrap();
    
    assert_eq!(result.get("counter"), Some(&Value::Integer(9)));
}

#[test]
fn test_add_counters() {
    let runtime = WasmRuntime::new().unwrap();
    let wasm_bytes = include_bytes!("wasm_modules/test_module.wasm");
    let module = runtime.load_module(wasm_bytes).unwrap();

    let mut state = State::new();
    use stateweave_core::Value;
    state.data.insert("counter_a".to_string(), Value::Integer(15));
    state.data.insert("counter_b".to_string(), Value::Integer(27));

    let result = runtime
        .execute_function(&module, "add_counters", state)
        .unwrap();
    
    assert_eq!(result.get("sum"), Some(&Value::Integer(42)));
}
