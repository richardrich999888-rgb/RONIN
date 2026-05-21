//! SpinLang Abstract Syntax Tree
//!
//! Defines the AST nodes for SpinLang programs.

/// Phase resolution of the lattice
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Spin2,
    Spin4,
    Spin8,
    Spin16,
    Spin256,
}

impl Resolution {
    pub fn phases(&self) -> u16 {
        match self {
            Resolution::Spin2 => 2,
            Resolution::Spin4 => 4,
            Resolution::Spin8 => 8,
            Resolution::Spin16 => 16,
            Resolution::Spin256 => 256,
        }
    }
}

impl Default for Resolution {
    fn default() -> Self {
        Resolution::Spin16
    }
}

/// Configuration block for a lattice
#[derive(Debug, Clone, Default)]
pub struct Config {
    pub resolution: Resolution,
    pub alignment: f64,
    pub evolution_rate: f64,
    pub coupling: f64,
    pub max_ticks: u64,
}

/// Type of cell
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellType {
    Input,
    Output,
    Internal,
}

/// Initial state for a cell
#[derive(Debug, Clone)]
pub struct CellInit {
    pub phase: u16,
    pub amplitude: u16,
}

/// A cell declaration
#[derive(Debug, Clone)]
pub struct CellDecl {
    pub name: String,
    pub cell_type: CellType,
    pub init: Option<CellInit>,
}

/// Wire connection type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireType {
    Bidirectional, // <->
    Forward,       // ->
    Backward,      // <-
}

/// A wire declaration
#[derive(Debug, Clone)]
pub struct WireDecl {
    pub from: String,
    pub to: String,
    pub wire_type: WireType,
}

/// A constraint expression
#[derive(Debug, Clone)]
pub enum ConstraintExpr {
    /// cell.phase = expr
    PhaseAssign { cell: String, value: PhaseExpr },
    /// cell.amplitude = expr
    AmplitudeAssign { cell: String, value: u16 },
    /// align(cell1, cell2)
    Align { cell1: String, cell2: String },
}

/// Phase expression
#[derive(Debug, Clone)]
pub enum PhaseExpr {
    Literal(u16),
    Constant(String), // e.g., "INCREMENT_PHASE"
    Add(Box<PhaseExpr>, Box<PhaseExpr>),
    Sub(Box<PhaseExpr>, Box<PhaseExpr>),
}

/// A constraint block
#[derive(Debug, Clone)]
pub struct ConstraintBlock {
    pub constraints: Vec<ConstraintExpr>,
}

/// An instance declaration (for sub-lattices)
#[derive(Debug, Clone)]
pub struct InstanceDecl {
    pub name: String,
    pub lattice_type: String,
}

/// A complete lattice definition
#[derive(Debug, Clone)]
pub struct LatticeDefinition {
    pub name: String,
    pub config: Config,
    pub cells: Vec<CellDecl>,
    pub wires: Vec<WireDecl>,
    pub constraints: Vec<ConstraintBlock>,
    pub instances: Vec<InstanceDecl>,
}

impl LatticeDefinition {
    pub fn new(name: String) -> Self {
        Self {
            name,
            config: Config::default(),
            cells: Vec::new(),
            wires: Vec::new(),
            constraints: Vec::new(),
            instances: Vec::new(),
        }
    }
}

/// A complete SpinLang program
#[derive(Debug, Clone)]
pub struct Program {
    pub lattices: Vec<LatticeDefinition>,
}

impl Program {
    pub fn new() -> Self {
        Self {
            lattices: Vec::new(),
        }
    }
    
    pub fn add_lattice(&mut self, lattice: LatticeDefinition) {
        self.lattices.push(lattice);
    }
}

impl Default for Program {
    fn default() -> Self {
        Self::new()
    }
}

/// Phase constants from SPIN-16
pub mod phase_constants {
    pub const IDENTITY_PHASE: u16 = 0;
    pub const INCREMENT_PHASE: u16 = 1;
    pub const DECREMENT_PHASE: u16 = 2;
    pub const NEGATE_PHASE: u16 = 3;
    pub const MESH_PHASE: u16 = 4;
    pub const SPLIT_PHASE: u16 = 5;
    pub const AMPLIFY_PHASE: u16 = 6;
    pub const ATTENUATE_PHASE: u16 = 7;
    pub const CONJUGATE_PHASE: u16 = 8;
    pub const PROJECT_PHASE: u16 = 9;
    pub const COMPARE_PHASE: u16 = 10;
    pub const THRESHOLD_PHASE: u16 = 11;
    pub const ENTANGLE_PHASE: u16 = 12;
    pub const COLLAPSE_PHASE: u16 = 13;
    pub const STORE_PHASE: u16 = 14;
    pub const HALT_PHASE: u16 = 15;
    
    /// Convert phase constant name to value
    pub fn from_name(name: &str) -> Option<u16> {
        match name {
            "IDENTITY_PHASE" => Some(IDENTITY_PHASE),
            "INCREMENT_PHASE" => Some(INCREMENT_PHASE),
            "DECREMENT_PHASE" => Some(DECREMENT_PHASE),
            "NEGATE_PHASE" => Some(NEGATE_PHASE),
            "MESH_PHASE" => Some(MESH_PHASE),
            "SPLIT_PHASE" => Some(SPLIT_PHASE),
            "AMPLIFY_PHASE" => Some(AMPLIFY_PHASE),
            "ATTENUATE_PHASE" => Some(ATTENUATE_PHASE),
            "CONJUGATE_PHASE" => Some(CONJUGATE_PHASE),
            "PROJECT_PHASE" => Some(PROJECT_PHASE),
            "COMPARE_PHASE" => Some(COMPARE_PHASE),
            "THRESHOLD_PHASE" => Some(THRESHOLD_PHASE),
            "ENTANGLE_PHASE" => Some(ENTANGLE_PHASE),
            "COLLAPSE_PHASE" => Some(COLLAPSE_PHASE),
            "STORE_PHASE" => Some(STORE_PHASE),
            "HALT_PHASE" => Some(HALT_PHASE),
            _ => None,
        }
    }
}
