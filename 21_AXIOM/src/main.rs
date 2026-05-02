// Copyright 2024 Katta Naga Sri Ganesh, SYNTRIASS Labs Private Limited
// SPDX-License-Identifier: Apache-2.0

use axiom::{Runtime, Expr, Value};
use std::io::{self, Read};
use std::env;
use serde::{Serialize, Deserialize};

#[derive(Debug, Serialize, Deserialize)]
struct AxiomRequest {
    command: String,
    expression: Option<Expr>,
}

#[derive(Debug, Serialize, Deserialize)]
struct AxiomResponse {
    status: String,
    result: Option<Value>,
    error: Option<String>,
}

fn main() {
    let args: Vec<String> = env::args().collect();
    
    // Simple command line interface
    if args.len() > 1 {
        match args[1].as_str() {
            "--version" => {
                println!("AXIOM CLI v{}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "execute" => {
                if args.len() < 3 {
                    eprintln!("Usage: axiom execute '<json_expr>'");
                    std::process::exit(1);
                }
                execute_json(&args[2]);
                return;
            }
            _ => {
                eprintln!("Unknown command: {}", args[1]);
                std::process::exit(1);
            }
        }
    }

    // Default to JSON-RPC over stdin
    process_stdin();
}

fn execute_json(json_str: &str) {
    let runtime = Runtime::new();
    match serde_json::from_str::<Expr>(json_str) {
        Ok(expr) => {
            match runtime.execute(expr) {
                Ok(value) => {
                    println!("{}", serde_json::to_string(&value).unwrap());
                }
                Err(e) => {
                    eprintln!("Execution error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        Err(e) => {
            eprintln!("JSON parse error: {}", e);
            std::process::exit(1);
        }
    }
}

fn process_stdin() {
    let mut buffer = String::new();
    if let Err(e) = io::stdin().read_to_string(&mut buffer) {
        eprintln!("Failed to read stdin: {}", e);
        std::process::exit(1);
    }

    let runtime = Runtime::new();
    let response = match serde_json::from_str::<AxiomRequest>(&buffer) {
        Ok(req) => {
            match req.command.as_str() {
                "execute" => {
                    if let Some(expr) = req.expression {
                        match runtime.execute(expr) {
                            Ok(val) => AxiomResponse {
                                status: "ok".to_string(),
                                result: Some(val),
                                error: None,
                            },
                            Err(e) => AxiomResponse {
                                status: "error".to_string(),
                                result: None,
                                error: Some(format!("Execution failed: {}", e)),
                            },
                        }
                    } else {
                        AxiomResponse {
                            status: "error".to_string(),
                            result: None,
                            error: Some("Missing expression".to_string()),
                        }
                    }
                }
                _ => AxiomResponse {
                    status: "error".to_string(),
                    result: None,
                    error: Some(format!("Unknown command: {}", req.command)),
                },
            }
        }
        Err(e) => AxiomResponse {
            status: "error".to_string(),
            result: None,
            error: Some(format!("Request parse error: {}", e)),
        },
    };

    println!("{}", serde_json::to_string(&response).unwrap());
}
