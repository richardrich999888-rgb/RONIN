use std::fs;

use clap::Parser;
use kairon_kts_verify::{verify_kts_response_value, VerifyOptions};

#[derive(Debug, Parser)]
#[command(name = "kairon-verify", about = "Verify a KAIRON KTS v1 response")]
struct Args {
    /// Path to response JSON file.
    response_path: String,

    /// Optional Chrono base URL override, e.g. http://localhost:8084
    #[arg(long)]
    chrono_url: Option<String>,

    /// Disable audit chain verification against Chrono.
    #[arg(long, default_value_t = false)]
    no_audit: bool,

    /// Timeout seconds for outbound verification HTTP calls.
    #[arg(long, default_value_t = 10)]
    timeout_secs: u64,
}

fn main() {
    let args = Args::parse();

    let raw = match fs::read_to_string(&args.response_path) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("INVALID");
            eprintln!("- [FAIL] io: cannot read {}: {}", args.response_path, e);
            std::process::exit(2);
        }
    };

    let value: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("INVALID");
            eprintln!("- [FAIL] json: malformed JSON: {}", e);
            std::process::exit(2);
        }
    };

    let opts = VerifyOptions {
        chrono_base_url: args.chrono_url,
        check_audit_chain: !args.no_audit,
        replay: None,
        timeout_secs: args.timeout_secs,
    };

    let report = verify_kts_response_value(&value, &opts);
    if report.valid {
        println!("VALID");
    } else {
        println!("INVALID");
    }
    for c in report.checks {
        let mark = if c.valid { "OK" } else { "FAIL" };
        println!("- [{}] {}: {}", mark, c.check, c.detail);
    }

    if report.valid {
        std::process::exit(0);
    } else {
        std::process::exit(2);
    }
}
