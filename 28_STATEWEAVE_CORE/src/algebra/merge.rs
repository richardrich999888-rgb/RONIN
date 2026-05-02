use super::operation::{Operation, OperationPayload};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// State representation
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Value {
    Integer(i64),
    String(String),
    Set(HashSet<String>),
}

/// State is a key-value map with operation history
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct State {
    pub data: HashMap<String, Value>,
    pub operations: Vec<Operation>,
    #[serde(default)]
    applied_ids: HashSet<[u8; 32]>, // Tracks applied operation IDs for idempotence
}

impl State {
    pub fn new() -> Self {
        Self {
            data: HashMap::new(),
            operations: Vec::new(),
            applied_ids: HashSet::new(),
        }
    }

    /// Apply a single operation to the state (idempotent)
    pub fn apply_operation(&mut self, op: &Operation) {
        // Skip if already applied (idempotence)
        if self.applied_ids.contains(&op.id) {
            return;
        }
        self.applied_ids.insert(op.id);
        
        match &op.payload {
            OperationPayload::Set { key, value } => {
                self.data.insert(key.clone(), Value::Integer(*value));
            }
            OperationPayload::Increment { key, delta } => {
                let current = self
                    .data
                    .get(key)
                    .and_then(|v| match v {
                        Value::Integer(i) => Some(*i),
                        _ => None,
                    })
                    .unwrap_or(0);
                self.data
                    .insert(key.clone(), Value::Integer(current + delta));
            }
            OperationPayload::Decrement { key, delta } => {
                let current = self
                    .data
                    .get(key)
                    .and_then(|v| match v {
                        Value::Integer(i) => Some(*i),
                        _ => None,
                    })
                    .unwrap_or(0);
                self.data
                    .insert(key.clone(), Value::Integer(current - delta));
            }
            OperationPayload::AddToSet { key, item } => {
                let mut set = self
                    .data
                    .get(key)
                    .and_then(|v| match v {
                        Value::Set(s) => Some(s.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                set.insert(item.clone());
                self.data.insert(key.clone(), Value::Set(set));
            }
            OperationPayload::RemoveFromSet { key, item } => {
                if let Some(Value::Set(set)) = self.data.get_mut(key) {
                    set.remove(item);
                }
            }
        }

        self.operations.push(op.clone());
    }

    /// Get value by key
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.data.get(key)
    }
}

/// Merge two states using algebraic properties
pub fn merge(state1: &State, state2: &State) -> State {
    // Union all operations
    let mut all_ops: Vec<Operation> = state1
        .operations
        .iter()
        .chain(state2.operations.iter())
        .cloned()
        .collect();

    // Remove duplicates (by operation ID)
    all_ops.sort_by(|a, b| a.id.cmp(&b.id));
    all_ops.dedup_by(|a, b| a.id == b.id);

    // Sort by causal order (deterministic)
    all_ops.sort_by(|a, b| a.causal_order(b));

    // Apply all operations to fresh state
    let mut merged_state = State::new();
    for op in all_ops {
        merged_state.apply_operation(&op);
    }

    merged_state
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::algebra::operation::{OperationPayload, Timestamp};
    use ed25519_dalek::SigningKey;
    use rand::rngs::OsRng;

    #[test]
    fn test_apply_increment() {
        let mut state = State::new();
        let mut csprng = OsRng;
        let signing_key = SigningKey::generate(&mut csprng);

        let op = Operation::new(
            OperationPayload::Increment {
                key: "counter".to_string(),
                delta: 5,
            },
            Timestamp::new(1, 1000),
            &signing_key,
        )
        .unwrap();

        state.apply_operation(&op);

        assert_eq!(state.get("counter"), Some(&Value::Integer(5)));
    }

    #[test]
    fn test_merge_commutativity() {
        let mut csprng = OsRng;
        let signing_key = SigningKey::generate(&mut csprng);

        let op1 = Operation::new(
            OperationPayload::Increment {
                key: "x".to_string(),
                delta: 10,
            },
            Timestamp::new(1, 1000),
            &signing_key,
        )
        .unwrap();

        let op2 = Operation::new(
            OperationPayload::Increment {
                key: "x".to_string(),
                delta: 20,
            },
            Timestamp::new(2, 2000),
            &signing_key,
        )
        .unwrap();

        let mut state_a = State::new();
        state_a.apply_operation(&op1);

        let mut state_b = State::new();
        state_b.apply_operation(&op2);

        // merge(A, B) should equal merge(B, A)
        let merged_ab = merge(&state_a, &state_b);
        let merged_ba = merge(&state_b, &state_a);

        assert_eq!(merged_ab.data, merged_ba.data);
        assert_eq!(merged_ab.get("x"), Some(&Value::Integer(30)));
    }

    #[test]
    fn test_merge_associativity() {
        let mut csprng = OsRng;
        let signing_key = SigningKey::generate(&mut csprng);

        let op1 = Operation::new(
            OperationPayload::Increment {
                key: "y".to_string(),
                delta: 1,
            },
            Timestamp::new(1, 1000),
            &signing_key,
        )
        .unwrap();

        let op2 = Operation::new(
            OperationPayload::Increment {
                key: "y".to_string(),
                delta: 2,
            },
            Timestamp::new(2, 2000),
            &signing_key,
        )
        .unwrap();

        let op3 = Operation::new(
            OperationPayload::Increment {
                key: "y".to_string(),
                delta: 3,
            },
            Timestamp::new(3, 3000),
            &signing_key,
        )
        .unwrap();

        let mut state_a = State::new();
        state_a.apply_operation(&op1);

        let mut state_b = State::new();
        state_b.apply_operation(&op2);

        let mut state_c = State::new();
        state_c.apply_operation(&op3);

        // merge(merge(A, B), C) should equal merge(A, merge(B, C))
        let merged_ab_c = merge(&merge(&state_a, &state_b), &state_c);
        let merged_a_bc = merge(&state_a, &merge(&state_b, &state_c));

        assert_eq!(merged_ab_c.data, merged_a_bc.data);
        assert_eq!(merged_ab_c.get("y"), Some(&Value::Integer(6)));
    }

    #[test]
    fn test_merge_idempotence() {
        let mut csprng = OsRng;
        let signing_key = SigningKey::generate(&mut csprng);

        let op = Operation::new(
            OperationPayload::Set {
                key: "z".to_string(),
                value: 42,
            },
            Timestamp::new(1, 1000),
            &signing_key,
        )
        .unwrap();

        let mut state = State::new();
        state.apply_operation(&op);

        // merge(A, A) should equal A
        let merged = merge(&state, &state);

        assert_eq!(merged.data, state.data);
        assert_eq!(merged.operations.len(), state.operations.len());
    }
}
