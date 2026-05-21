//! SpinLang Parser
//!
//! A parser for the SpinLang DSL (RFC-SPIN-0005).
//! SpinLang is a domain-specific language for expressing SPIN lattice computations.
//!
//! Grammar overview:
//! - program := lattice_def+
//! - lattice_def := 'lattice' IDENTIFIER '{' config_block? cell_decl* wire_decl* constraint_block* '}'

pub mod lexer;
pub mod ast;
pub mod parser;
pub mod codegen;
pub mod stdlib;

pub use lexer::{Lexer, Token, TokenKind};
pub use ast::*;
pub use parser::Parser;
pub use codegen::{LatticeGenerator, compile, GeneratedLattice};
