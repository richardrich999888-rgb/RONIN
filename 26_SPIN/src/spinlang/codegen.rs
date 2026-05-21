//! SpinLang Code Generator
//!
//! Generates SpinLattice structures from parsed SpinLang AST.

use super::ast::*;
use crate::spin_state::SpinState;
use crate::lattice::SpinLattice;
use std::collections::HashMap;

/// Error during code generation
#[derive(Debug)]
pub struct CodeGenError {
    pub message: String,
}

impl std::fmt::Display for CodeGenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Code generation error: {}", self.message)
    }
}

impl std::error::Error for CodeGenError {}

type CodeGenResult<T> = Result<T, CodeGenError>;

/// Generated lattice with metadata
pub struct GeneratedLattice {
    pub lattice: SpinLattice,
    pub cell_map: HashMap<String, usize>,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub resolution: Resolution,
}

impl GeneratedLattice {
    /// Set an input cell's state by name
    pub fn set_input(&mut self, name: &str, phase: u16, amplitude: u16) -> CodeGenResult<()> {
        let idx = self.cell_map.get(name)
            .ok_or_else(|| CodeGenError { message: format!("Unknown cell: {}", name) })?;
        
        let n = self.resolution.phases();
        self.lattice.cells[*idx].state = SpinState::new(phase % n, amplitude, n, n);
        Ok(())
    }
    
    /// Get an output cell's state by name
    pub fn get_output(&self, name: &str) -> CodeGenResult<SpinState> {
        let idx = self.cell_map.get(name)
            .ok_or_else(|| CodeGenError { message: format!("Unknown cell: {}", name) })?;
        
        Ok(self.lattice.cells[*idx].state.clone())
    }
}

/// Lattice generator
pub struct LatticeGenerator {
    resolution: Resolution,
}

impl LatticeGenerator {
    pub fn new() -> Self {
        Self {
            resolution: Resolution::Spin16,
        }
    }
    
    /// Generate a lattice from a lattice definition
    pub fn generate(&mut self, def: &LatticeDefinition) -> CodeGenResult<GeneratedLattice> {
        self.resolution = def.config.resolution;
        let n = self.resolution.phases();
        
        let mut lattice = SpinLattice::new();
        let mut cell_map = HashMap::new();
        let mut inputs = Vec::new();
        let mut outputs = Vec::new();
        
        // Create cells
        for cell_decl in &def.cells {
            let (phase, amplitude) = if let Some(init) = &cell_decl.init {
                (init.phase, init.amplitude)
            } else {
                (0, n) // Default: phase 0, max amplitude
            };
            
            let state = SpinState::new(phase % n, amplitude, n, n);
            let idx = lattice.add_cell(state);
            cell_map.insert(cell_decl.name.clone(), idx);
            
            match cell_decl.cell_type {
                CellType::Input => inputs.push(cell_decl.name.clone()),
                CellType::Output => outputs.push(cell_decl.name.clone()),
                CellType::Internal => {}
            }
        }
        
        // Create wires (connections)
        for wire_decl in &def.wires {
            let from_idx = cell_map.get(&wire_decl.from)
                .ok_or_else(|| CodeGenError { 
                    message: format!("Unknown cell in wire: {}", wire_decl.from) 
                })?;
            let to_idx = cell_map.get(&wire_decl.to)
                .ok_or_else(|| CodeGenError { 
                    message: format!("Unknown cell in wire: {}", wire_decl.to) 
                })?;
            
            match wire_decl.wire_type {
                WireType::Bidirectional => {
                    lattice.connect(*from_idx, *to_idx);
                }
                WireType::Forward => {
                    // One-way: from -> to (add to from's neighbors only)
                    lattice.cells[*from_idx].add_neighbor(*to_idx);
                }
                WireType::Backward => {
                    // One-way: to -> from
                    lattice.cells[*to_idx].add_neighbor(*from_idx);
                }
            }
        }
        
        // Apply constraints (set initial values)
        for constraint_block in &def.constraints {
            for constraint in &constraint_block.constraints {
                match constraint {
                    ConstraintExpr::PhaseAssign { cell, value } => {
                        let idx = cell_map.get(cell)
                            .ok_or_else(|| CodeGenError { 
                                message: format!("Unknown cell in constraint: {}", cell) 
                            })?;
                        
                        let phase = self.evaluate_phase_expr(value)?;
                        lattice.cells[*idx].state.phase = phase % n;
                    }
                    ConstraintExpr::AmplitudeAssign { cell, value } => {
                        let idx = cell_map.get(cell)
                            .ok_or_else(|| CodeGenError { 
                                message: format!("Unknown cell in constraint: {}", cell) 
                            })?;
                        
                        lattice.cells[*idx].state.amplitude = *value;
                    }
                    ConstraintExpr::Align { cell1, cell2 } => {
                        let idx1 = cell_map.get(cell1)
                            .ok_or_else(|| CodeGenError { 
                                message: format!("Unknown cell in constraint: {}", cell1) 
                            })?;
                        let idx2 = cell_map.get(cell2)
                            .ok_or_else(|| CodeGenError { 
                                message: format!("Unknown cell in constraint: {}", cell2) 
                            })?;
                        
                        // Set same phase for aligned cells
                        let phase = lattice.cells[*idx1].state.phase;
                        lattice.cells[*idx2].state.phase = phase;
                    }
                }
            }
        }
        
        Ok(GeneratedLattice {
            lattice,
            cell_map,
            inputs,
            outputs,
            resolution: self.resolution,
        })
    }
    
    fn evaluate_phase_expr(&self, expr: &PhaseExpr) -> CodeGenResult<u16> {
        match expr {
            PhaseExpr::Literal(n) => Ok(*n),
            PhaseExpr::Constant(name) => {
                phase_constants::from_name(name)
                    .ok_or_else(|| CodeGenError { 
                        message: format!("Unknown phase constant: {}", name) 
                    })
            }
            PhaseExpr::Add(left, right) => {
                let l = self.evaluate_phase_expr(left)?;
                let r = self.evaluate_phase_expr(right)?;
                Ok(l.wrapping_add(r))
            }
            PhaseExpr::Sub(left, right) => {
                let l = self.evaluate_phase_expr(left)?;
                let r = self.evaluate_phase_expr(right)?;
                Ok(l.wrapping_sub(r))
            }
        }
    }
}

impl Default for LatticeGenerator {
    fn default() -> Self {
        Self::new()
    }
}

/// Convenience function to compile SpinLang source to a lattice
pub fn compile(source: &str) -> CodeGenResult<Vec<GeneratedLattice>> {
    use super::parser::Parser;
    
    let mut parser = Parser::new(source);
    let program = parser.parse()
        .map_err(|e| CodeGenError { message: e.to_string() })?;
    
    let mut generator = LatticeGenerator::new();
    let mut lattices = Vec::new();
    
    for def in &program.lattices {
        lattices.push(generator.generate(def)?);
    }
    
    Ok(lattices)
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_compile_simple_lattice() {
        let source = r#"
            lattice Test {
                config { resolution: SPIN16; }
                cell A: input;
                cell B: input;
                cell Out: output;
                wire A <-> Out;
                wire B <-> Out;
            }
        "#;
        
        let lattices = compile(source).unwrap();
        assert_eq!(lattices.len(), 1);
        
        let gen = &lattices[0];
        assert_eq!(gen.inputs.len(), 2);
        assert_eq!(gen.outputs.len(), 1);
        assert_eq!(gen.lattice.cells.len(), 3);
    }
    
    #[test]
    fn test_compile_with_init() {
        let source = r#"
            lattice Gate {
                config { resolution: SPIN16; }
                cell gate: internal = { phase: 6, amplitude: 16 };
            }
        "#;
        
        let lattices = compile(source).unwrap();
        let gen = &lattices[0];
        
        let gate_idx = gen.cell_map.get("gate").unwrap();
        assert_eq!(gen.lattice.cells[*gate_idx].state.phase, 6);
        assert_eq!(gen.lattice.cells[*gate_idx].state.amplitude, 16);
    }
    
    #[test]
    fn test_wire_connections() {
        let source = r#"
            lattice Net {
                cell A: input;
                cell B: internal;
                cell C: output;
                wire A <-> B;
                wire B -> C;
            }
        "#;
        
        let lattices = compile(source).unwrap();
        let gen = &lattices[0];
        
        // Check bidirectional connection A <-> B
        let a_idx = *gen.cell_map.get("A").unwrap();
        let b_idx = *gen.cell_map.get("B").unwrap();
        assert!(gen.lattice.cells[a_idx].neighbors.contains(&b_idx));
        assert!(gen.lattice.cells[b_idx].neighbors.contains(&a_idx));
        
        // Check unidirectional B -> C
        let c_idx = *gen.cell_map.get("C").unwrap();
        assert!(gen.lattice.cells[b_idx].neighbors.contains(&c_idx));
    }
    
    #[test]
    fn test_set_input() {
        let source = r#"
            lattice Test {
                cell A: input;
                cell B: output;
                wire A <-> B;
            }
        "#;
        
        let mut lattices = compile(source).unwrap();
        let gen = &mut lattices[0];
        
        gen.set_input("A", 5, 16).unwrap();
        
        let a_idx = *gen.cell_map.get("A").unwrap();
        assert_eq!(gen.lattice.cells[a_idx].state.phase, 5);
    }
}
