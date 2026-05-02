use crate::algebra::{State, Value};
use anyhow::Result;
use std::sync::{Arc, Mutex};
use wasmtime::*;

/// Host state shared with WASM
pub struct HostState {
    pub state: Arc<Mutex<State>>,
}

impl HostState {
    pub fn new(state: State) -> Self {
        Self {
            state: Arc::new(Mutex::new(state)),
        }
    }
}

/// Define host functions that WASM can call
pub fn define_host_functions(linker: &mut Linker<HostState>) -> Result<()> {
    // state_get(key_ptr, key_len) -> value (i64)
    linker.func_wrap(
        "env",
        "state_get",
        |mut caller: Caller<'_, HostState>, key_ptr: i32, key_len: i32| -> i32 {
            // Read key string from WASM memory
            let memory = match caller.get_export("memory") {
                Some(Extern::Memory(mem)) => mem,
                _ => return -1, // Error: no memory export
            };

            let key = match read_string_from_memory(&caller, &memory, key_ptr as usize, key_len as usize) {
                Ok(k) => k,
                Err(_) => return -1,
            };

            // Get value from state
            let host_state = caller.data();
            let state = host_state.state.lock().unwrap();
            
            match state.get(&key) {
                Some(Value::Integer(val)) => *val as i32,
                _ => 0, // Return 0 if key doesn't exist or wrong type
            }
        },
    )?;

    // state_set(key_ptr, key_len, value)
    linker.func_wrap(
        "env",
        "state_set",
        |mut caller: Caller<'_, HostState>, key_ptr: i32, key_len: i32, value: i32| {
            // Read key string from WASM memory
            let memory = match caller.get_export("memory") {
                Some(Extern::Memory(mem)) => mem,
                _ => return,
            };

            let key = match read_string_from_memory(&caller, &memory, key_ptr as usize, key_len as usize) {
                Ok(k) => k,
                Err(_) => return,
            };

            // Set value in state
            let host_state = caller.data_mut();
            let mut state = host_state.state.lock().unwrap();
            state.data.insert(key, Value::Integer(value as i64));
        },
    )?;

    // log(msg_ptr, msg_len) - for debugging
    linker.func_wrap(
        "env",
        "log",
        |mut caller: Caller<'_, HostState>, msg_ptr: i32, msg_len: i32| {
            let memory = match caller.get_export("memory") {
                Some(Extern::Memory(mem)) => mem,
                _ => return,
            };

            if let Ok(msg) = read_string_from_memory(&caller, &memory, msg_ptr as usize, msg_len as usize) {
                println!("[WASM LOG] {}", msg);
            }
        },
    )?;

    Ok(())
}

/// Helper: Read string from WASM linear memory
fn read_string_from_memory(
    caller: &Caller<'_, HostState>,
    memory: &Memory,
    ptr: usize,
    len: usize,
) -> Result<String> {
    let data = memory.data(caller);
    
    if ptr + len > data.len() {
        return Err(anyhow::anyhow!("Memory access out of bounds"));
    }

    let bytes = &data[ptr..ptr + len];
    String::from_utf8(bytes.to_vec()).map_err(|e| anyhow::anyhow!("Invalid UTF-8: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::algebra::State;

    #[test]
    fn test_host_state_creation() {
        let state = State::new();
        let host_state = HostState::new(state);
        
        // Verify we can lock and access state
        let locked = host_state.state.lock().unwrap();
        assert_eq!(locked.data.len(), 0);
    }
}
