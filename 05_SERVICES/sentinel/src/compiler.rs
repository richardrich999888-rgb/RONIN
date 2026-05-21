use sha2::{Digest, Sha256};
use crate::pdl::PolicyDoc;

/// Compiled bytecode instruction.
#[derive(Debug, Clone, PartialEq)]
pub enum Instruction {
    LoadField(String),
    LoadConst(String),
    PrefixMatch { prefix: String },
    RegexMatch { pattern: String },
    SetContains { set: Vec<String> },
    RateCheck { max: u64, window_secs: u64 },
    EmitAllow,
    EmitDeny { reason: String },
    EmitWarn { reason: String },
    And,
    Or,
    Not,
    JumpIf { target: usize },
    IncrCounter { key: String },
}

#[derive(Debug, Clone)]
pub struct BytecodePackage {
    pub instructions: Vec<Instruction>,
    pub policy_hash: String,
}

/// Compile a PolicyDoc to a BytecodePackage.
/// Deterministic: same PolicyDoc → same bytecode → same hash.
pub fn compile(policy: &PolicyDoc) -> BytecodePackage {
    let mut instructions = Vec::new();

    // Deny rules first (fail-fast)
    for deny in &policy.deny_rules {
        for prefix in &deny.api_prefixes {
            instructions.push(Instruction::LoadField("resource".to_owned()));
            instructions.push(Instruction::PrefixMatch {
                prefix: prefix.clone(),
            });
            instructions.push(Instruction::EmitDeny {
                reason: format!("denied api: {}", prefix),
            });
        }
        for pattern in &deny.data_patterns {
            instructions.push(Instruction::LoadField("data_pattern".to_owned()));
            instructions.push(Instruction::RegexMatch {
                pattern: pattern.clone(),
            });
            instructions.push(Instruction::EmitDeny {
                reason: format!("denied data pattern: {}", pattern),
            });
        }
    }

    // Warn rules
    for warn in &policy.warn_rules {
        if let (Some(max), Some(window)) = (warn.max_calls_per_window, warn.window_secs) {
            instructions.push(Instruction::IncrCounter {
                key: "api_calls".to_owned(),
            });
            instructions.push(Instruction::RateCheck {
                max,
                window_secs: window,
            });
            instructions.push(Instruction::EmitWarn {
                reason: format!("api call rate limit: {} per {}s", max, window),
            });
        }
    }

    // Allow rules
    for allow in &policy.allow_rules {
        for prefix in &allow.api_prefixes {
            instructions.push(Instruction::LoadField("resource".to_owned()));
            instructions.push(Instruction::PrefixMatch {
                prefix: prefix.clone(),
            });
            instructions.push(Instruction::EmitAllow);
        }
    }

    // Default deny if nothing matched
    instructions.push(Instruction::EmitDeny {
        reason: "no matching allow rule".to_owned(),
    });

    // Compute deterministic hash over instruction sequence
    let repr = format!("{:?}", instructions);
    let hash = hex::encode(Sha256::digest(repr.as_bytes()));

    BytecodePackage {
        instructions,
        policy_hash: hash,
    }
}
