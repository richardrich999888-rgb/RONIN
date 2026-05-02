use std::collections::HashMap;
use crate::compiler::{BytecodePackage, Instruction};
use crate::types::{AgentAction, EnforcementVerdict};

/// VM execution result.
#[derive(Debug, Clone)]
pub struct VmResult {
    pub verdict: EnforcementVerdict,
    pub reason: Option<String>,
    pub cycles: u32,
}

/// Returns true if the instruction at `idx` matches the given action.
/// Looks at the instruction immediately before `idx` to determine match type.
fn prev_instr_matches(
    instructions: &[Instruction],
    idx: usize,
    action: &AgentAction,
    counters: &HashMap<String, u64>,
) -> bool {
    if idx == 0 {
        return false;
    }
    match &instructions[idx - 1] {
        Instruction::PrefixMatch { prefix } => {
            let clean = prefix.trim_end_matches('*');
            // Strip HTTP method from prefix if present (e.g. "GET /api/foo")
            let resource_part = if let Some(idx) = clean.find(' ') {
                &clean[idx + 1..]
            } else {
                clean
            };
            action.resource.starts_with(resource_part)
        }
        Instruction::RegexMatch { pattern } => {
            // Simple substring match (no full regex engine dependency)
            let clean = pattern
                .trim_start_matches("regex(")
                .trim_end_matches(')');
            action.resource.contains(clean) || action.action_type.contains(clean)
        }
        Instruction::IncrCounter { .. } | Instruction::RateCheck { .. } => true,
        _ => false,
    }
}

/// Execute bytecode against an agent action. Bounded execution guaranteed.
pub fn evaluate(
    bytecode: &BytecodePackage,
    action: &AgentAction,
    counters: &mut HashMap<String, u64>,
) -> VmResult {
    let mut cycles: u32 = 0;
    const MAX_CYCLES: u32 = 100_000;
    let instructions = &bytecode.instructions;

    for (idx, instr) in instructions.iter().enumerate() {
        cycles += 1;
        if cycles > MAX_CYCLES {
            return VmResult {
                verdict: EnforcementVerdict::Deny,
                reason: Some("bytecode execution exceeded cycle budget".to_owned()),
                cycles,
            };
        }

        match instr {
            Instruction::LoadField(_) | Instruction::LoadConst(_) => {
                // Setup instructions — consumed by the next matching instruction
            }

            Instruction::PrefixMatch { .. } | Instruction::RegexMatch { .. } => {
                // Condition instructions — evaluated when the following Emit runs
            }

            Instruction::EmitDeny { reason } => {
                if prev_instr_matches(instructions, idx, action, counters) {
                    return VmResult {
                        verdict: EnforcementVerdict::Deny,
                        reason: Some(reason.clone()),
                        cycles,
                    };
                }
            }

            Instruction::EmitAllow => {
                if prev_instr_matches(instructions, idx, action, counters) {
                    return VmResult {
                        verdict: EnforcementVerdict::Allow,
                        reason: None,
                        cycles,
                    };
                }
            }

            Instruction::EmitWarn { reason } => {
                // Look back for the most recent RateCheck to determine if rate exceeded
                let rate_exceeded = instructions[..idx]
                    .iter()
                    .rev()
                    .find_map(|i| {
                        if let Instruction::RateCheck { max, .. } = i {
                            let count = counters.get("api_calls").copied().unwrap_or(0);
                            Some(count > *max)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(false);

                if rate_exceeded {
                    return VmResult {
                        verdict: EnforcementVerdict::Warn,
                        reason: Some(reason.clone()),
                        cycles,
                    };
                }
            }

            Instruction::IncrCounter { key } => {
                *counters.entry(key.clone()).or_insert(0) += 1;
            }

            Instruction::RateCheck { .. } => {
                // Evaluated by EmitWarn
            }

            Instruction::SetContains { set } => {
                // Future opcode — evaluate membership
                let _ = set;
            }

            Instruction::And | Instruction::Or | Instruction::Not => {
                // Boolean combinators — reserved for future use
            }

            Instruction::JumpIf { target } => {
                // Reserved — bounded by MAX_CYCLES regardless
                let _ = target;
            }
        }
    }

    // Fell through all instructions without a verdict — default DENY (fail-closed).
    // SECURITY: Defense-grade default. Any action not explicitly permitted by a
    // compiled policy rule is blocked. This prevents unevaluated actions from
    // executing in high-stakes environments (orbital, financial, sovereign).
    VmResult {
        verdict: EnforcementVerdict::Deny,
        reason: Some("no policy rule matched — default deny (fail-closed)".to_owned()),
        cycles,
    }
}
