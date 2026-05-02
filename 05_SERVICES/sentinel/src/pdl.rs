use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyDoc {
    pub name: String,
    pub scope: String,
    pub allow_rules: Vec<AllowRule>,
    pub deny_rules: Vec<DenyRule>,
    pub warn_rules: Vec<WarnRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllowRule {
    pub api_prefixes: Vec<String>,
    pub max_records_per_window: Option<u64>,
    pub window_secs: Option<u64>,
    pub allowed_networks: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DenyRule {
    pub api_prefixes: Vec<String>,
    pub denied_networks: Vec<String>,
    pub data_patterns: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WarnRule {
    pub max_calls_per_window: Option<u64>,
    pub window_secs: Option<u64>,
    pub cosine_drift_threshold: Option<f64>,
}

/// Parse a PDL source string into a PolicyDoc.
/// Returns Err if the source is syntactically invalid.
/// The parser is intentionally simple — it does keyword matching on lines.
pub fn parse(source: &str) -> Result<PolicyDoc, String> {
    // Extract policy name
    let name = source
        .lines()
        .find(|l| l.trim().starts_with("policy "))
        .and_then(|l| l.trim().strip_prefix("policy "))
        .and_then(|s| s.split_whitespace().next())
        .unwrap_or("unnamed")
        .to_owned();

    // Extract scope
    let scope = source
        .lines()
        .find(|l| l.trim().starts_with("scope:"))
        .and_then(|l| l.trim().strip_prefix("scope:"))
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();

    // Reject Turing-complete constructs
    for keyword in &[
        "loop",
        "while",
        "for ",
        "fn ",
        "function",
        "def ",
        "recursive",
    ] {
        if source.contains(keyword) {
            return Err(format!(
                "PDL does not support '{}' (not Turing-complete)",
                keyword
            ));
        }
    }

    // Parse allow/deny/warn rules
    let mut allow_rules = Vec::new();
    let mut deny_rules = Vec::new();
    let mut warn_rules = Vec::new();

    let mut in_allow = false;
    let mut in_deny = false;
    let mut in_warn = false;

    let mut current_allow = AllowRule {
        api_prefixes: vec![],
        max_records_per_window: None,
        window_secs: None,
        allowed_networks: vec![],
    };
    let mut current_deny = DenyRule {
        api_prefixes: vec![],
        denied_networks: vec![],
        data_patterns: vec![],
    };
    let mut current_warn = WarnRule {
        max_calls_per_window: None,
        window_secs: None,
        cosine_drift_threshold: None,
    };

    for line in source.lines() {
        let trimmed = line.trim();

        if trimmed == "allow {" {
            in_allow = true;
            in_deny = false;
            in_warn = false;
            continue;
        }
        if trimmed == "deny {" {
            in_deny = true;
            in_allow = false;
            in_warn = false;
            continue;
        }
        if trimmed == "warn {" {
            in_warn = true;
            in_allow = false;
            in_deny = false;
            continue;
        }
        if trimmed == "}" {
            if in_allow {
                allow_rules.push(current_allow.clone());
                current_allow = AllowRule {
                    api_prefixes: vec![],
                    max_records_per_window: None,
                    window_secs: None,
                    allowed_networks: vec![],
                };
            }
            if in_deny {
                deny_rules.push(current_deny.clone());
                current_deny = DenyRule {
                    api_prefixes: vec![],
                    denied_networks: vec![],
                    data_patterns: vec![],
                };
            }
            if in_warn {
                warn_rules.push(current_warn.clone());
                current_warn = WarnRule {
                    max_calls_per_window: None,
                    window_secs: None,
                    cosine_drift_threshold: None,
                };
            }
            in_allow = false;
            in_deny = false;
            in_warn = false;
            continue;
        }

        if in_allow {
            if trimmed.starts_with("api_calls:") {
                if let Some(start) = trimmed.find('[') {
                    if let Some(end) = trimmed.find(']') {
                        let items = &trimmed[start + 1..end];
                        for item in items.split(',') {
                            let item = item.trim().trim_matches('"');
                            if !item.is_empty() {
                                current_allow.api_prefixes.push(item.to_owned());
                            }
                        }
                    }
                }
            }
            if trimmed.starts_with("data_volume:") {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if parts.len() >= 3 {
                    if let Ok(n) = parts[2].parse::<u64>() {
                        current_allow.max_records_per_window = Some(n);
                    }
                }
                if let Some(pos) = parts.iter().position(|&p| p == "per") {
                    if let Some(secs) = parts
                        .get(pos + 1)
                        .and_then(|s| s.parse::<u64>().ok())
                    {
                        current_allow.window_secs = Some(secs);
                    }
                }
            }
        }

        if in_deny {
            if trimmed.starts_with("api_calls:") {
                if let Some(start) = trimmed.find('[') {
                    if let Some(end) = trimmed.find(']') {
                        let items = &trimmed[start + 1..end];
                        for item in items.split(',') {
                            let item = item.trim().trim_matches('"');
                            if !item.is_empty() {
                                current_deny.api_prefixes.push(item.to_owned());
                            }
                        }
                    }
                }
            }
            if trimmed.starts_with("data_patterns:") {
                if let Some(start) = trimmed.find('[') {
                    if let Some(end) = trimmed.find(']') {
                        let items = &trimmed[start + 1..end];
                        for item in items.split(',') {
                            let item = item.trim().trim_matches('"');
                            if !item.is_empty() {
                                current_deny.data_patterns.push(item.to_owned());
                            }
                        }
                    }
                }
            }
        }

        if in_warn {
            if trimmed.starts_with("api_call_rate:") {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if let Some(pos) = parts.iter().position(|&p| p == "max") {
                    if let Some(n) = parts
                        .get(pos + 1)
                        .and_then(|s| s.parse::<u64>().ok())
                    {
                        current_warn.max_calls_per_window = Some(n);
                    }
                }
                if let Some(pos) = parts.iter().position(|&p| p == "per") {
                    if let Some(secs) = parts
                        .get(pos + 1)
                        .and_then(|s| s.parse::<u64>().ok())
                    {
                        current_warn.window_secs = Some(secs);
                    }
                }
            }
            if trimmed.starts_with("unusual_access_pattern:") {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if let Some(pos) = parts.iter().position(|&p| p == ">") {
                    if let Some(t) = parts
                        .get(pos + 1)
                        .and_then(|s| s.parse::<f64>().ok())
                    {
                        current_warn.cosine_drift_threshold = Some(t);
                    }
                }
            }
        }
    }

    Ok(PolicyDoc {
        name,
        scope,
        allow_rules,
        deny_rules,
        warn_rules,
    })
}
