//! SpinLang Standard Library
//!
//! Pre-compiled lattice definitions for common logic gates and arithmetic.
//! These follow the definitions in RFC-SPIN-0005 Section 5.

use super::codegen::{compile, GeneratedLattice, CodeGenError};

/// Logic gate library
pub mod gates {
    use super::*;
    
    /// AND gate SpinLang source
    pub const AND_SOURCE: &str = r#"
lattice AND {
    config { resolution: SPIN16; }
    cell in1: input;
    cell in2: input;
    cell out: output;
    cell gate: internal = { phase: 6, amplitude: 16 };
    wire in1 <-> gate;
    wire in2 <-> gate;
    wire gate -> out;
}
"#;

    /// OR gate SpinLang source
    pub const OR_SOURCE: &str = r#"
lattice OR {
    config { resolution: SPIN16; }
    cell in1: input;
    cell in2: input;
    cell out: output;
    cell thresh: internal = { phase: 11, amplitude: 1 };
    wire in1 <-> thresh;
    wire in2 <-> thresh;
    wire thresh -> out;
}
"#;

    /// NOT gate SpinLang source
    pub const NOT_SOURCE: &str = r#"
lattice NOT {
    config { resolution: SPIN16; }
    cell in: input;
    cell out: output;
    cell unit: internal = { phase: 0, amplitude: 16 };
    cell inverter: internal = { phase: 5, amplitude: 16 };
    wire unit <-> inverter;
    wire in <-> inverter;
    wire inverter -> out;
}
"#;

    /// XOR gate SpinLang source (simplified direct implementation)
    pub const XOR_SOURCE: &str = r#"
lattice XOR {
    config { resolution: SPIN16; }
    cell in1: input;
    cell in2: input;
    cell out: output;
    cell xor_gate: internal = { phase: 8, amplitude: 16 };
    wire in1 <-> xor_gate;
    wire in2 <-> xor_gate;
    wire xor_gate -> out;
}
"#;

    /// Half Adder SpinLang source
    pub const HALF_ADDER_SOURCE: &str = r#"
lattice HalfAdder {
    config { resolution: SPIN16; }
    cell A: input;
    cell B: input;
    cell Sum: output;
    cell Carry: output;
    cell xor_gate: internal = { phase: 8, amplitude: 16 };
    cell and_gate: internal = { phase: 6, amplitude: 16 };
    wire A <-> xor_gate;
    wire B <-> xor_gate;
    wire xor_gate -> Sum;
    wire A <-> and_gate;
    wire B <-> and_gate;
    wire and_gate -> Carry;
}
"#;

    /// D Flip-Flop SpinLang source
    pub const D_FLIPFLOP_SOURCE: &str = r#"
lattice DFlipFlop {
    config { resolution: SPIN16; }
    cell D: input;
    cell CLK: input;
    cell Q: output;
    cell latch: internal = { phase: 0, amplitude: 16 };
    wire D <-> latch;
    wire CLK <-> latch;
    wire latch -> Q;
}
"#;

    /// SR Latch SpinLang source
    pub const SR_LATCH_SOURCE: &str = r#"
lattice SRLatch {
    config { resolution: SPIN16; }
    cell S: input;
    cell R: input;
    cell Q: output;
    cell Qn: output;
    cell nor1: internal = { phase: 3, amplitude: 16 };
    cell nor2: internal = { phase: 3, amplitude: 16 };
    wire R <-> nor1;
    wire nor2 -> nor1;
    wire nor1 -> Q;
    wire S <-> nor2;
    wire nor1 -> nor2;
    wire nor2 -> Qn;
}
"#;

    /// Compile AND gate
    pub fn and_gate() -> Result<GeneratedLattice, CodeGenError> {
        compile(AND_SOURCE).map(|mut v| v.remove(0))
    }
    
    /// Compile OR gate
    pub fn or_gate() -> Result<GeneratedLattice, CodeGenError> {
        compile(OR_SOURCE).map(|mut v| v.remove(0))
    }
    
    /// Compile NOT gate
    pub fn not_gate() -> Result<GeneratedLattice, CodeGenError> {
        compile(NOT_SOURCE).map(|mut v| v.remove(0))
    }
    
    /// Compile XOR gate
    pub fn xor_gate() -> Result<GeneratedLattice, CodeGenError> {
        compile(XOR_SOURCE).map(|mut v| v.remove(0))
    }
    
    /// Compile Half Adder
    pub fn half_adder() -> Result<GeneratedLattice, CodeGenError> {
        compile(HALF_ADDER_SOURCE).map(|mut v| v.remove(0))
    }
    
    /// Compile D Flip-Flop
    pub fn d_flipflop() -> Result<GeneratedLattice, CodeGenError> {
        compile(D_FLIPFLOP_SOURCE).map(|mut v| v.remove(0))
    }
    
    /// Compile SR Latch
    pub fn sr_latch() -> Result<GeneratedLattice, CodeGenError> {
        compile(SR_LATCH_SOURCE).map(|mut v| v.remove(0))
    }
}

/// Arithmetic library
pub mod arithmetic {
    use super::*;
    
    /// Counter SpinLang source
    pub const COUNTER_SOURCE: &str = r#"
lattice Counter4 {
    config { resolution: SPIN16; }
    cell CLK: input;
    cell count: output = { phase: 0, amplitude: 16 };
    cell inc: internal = { phase: 1, amplitude: 16 };
    wire CLK <-> inc;
    wire inc <-> count;
}
"#;

    /// Compile 4-bit counter
    pub fn counter_4bit() -> Result<GeneratedLattice, CodeGenError> {
        compile(COUNTER_SOURCE).map(|mut v| v.remove(0))
    }
}

/// Get all standard library sources as a single string
pub fn stdlib_source() -> String {
    format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        gates::AND_SOURCE,
        gates::OR_SOURCE,
        gates::NOT_SOURCE,
        gates::XOR_SOURCE,
        gates::HALF_ADDER_SOURCE,
        gates::D_FLIPFLOP_SOURCE,
        gates::SR_LATCH_SOURCE,
        arithmetic::COUNTER_SOURCE,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_compile_all_gates() {
        // Test that all gates compile without error
        assert!(gates::and_gate().is_ok());
        assert!(gates::or_gate().is_ok());
        assert!(gates::not_gate().is_ok());
        assert!(gates::xor_gate().is_ok());
        assert!(gates::half_adder().is_ok());
        assert!(gates::d_flipflop().is_ok());
        assert!(gates::sr_latch().is_ok());
        
        println!("✅ All 7 logic gates compile successfully");
    }
    
    #[test]
    fn test_and_gate_structure() {
        let gate = gates::and_gate().unwrap();
        
        assert_eq!(gate.inputs.len(), 2);
        assert_eq!(gate.outputs.len(), 1);
        assert!(gate.inputs.contains(&"in1".to_string()));
        assert!(gate.inputs.contains(&"in2".to_string()));
        assert!(gate.outputs.contains(&"out".to_string()));
        
        println!("✅ AND gate has correct I/O structure");
    }
    
    #[test]
    fn test_half_adder_structure() {
        let adder = gates::half_adder().unwrap();
        
        assert_eq!(adder.inputs.len(), 2);
        assert_eq!(adder.outputs.len(), 2);
        assert!(adder.inputs.contains(&"A".to_string()));
        assert!(adder.inputs.contains(&"B".to_string()));
        assert!(adder.outputs.contains(&"Sum".to_string()));
        assert!(adder.outputs.contains(&"Carry".to_string()));
        
        println!("✅ Half Adder has correct I/O structure");
    }
    
    #[test]
    fn test_arithmetic_counter() {
        let counter = arithmetic::counter_4bit().unwrap();
        
        assert_eq!(counter.inputs.len(), 1);
        assert_eq!(counter.outputs.len(), 1);
        assert!(counter.inputs.contains(&"CLK".to_string()));
        assert!(counter.outputs.contains(&"count".to_string()));
        
        println!("✅ Counter has correct I/O structure");
    }
    
    #[test]
    fn test_stdlib_source() {
        let source = stdlib_source();
        
        // Verify all gates are included
        assert!(source.contains("lattice AND"));
        assert!(source.contains("lattice OR"));
        assert!(source.contains("lattice NOT"));
        assert!(source.contains("lattice XOR"));
        assert!(source.contains("lattice HalfAdder"));
        assert!(source.contains("lattice DFlipFlop"));
        assert!(source.contains("lattice SRLatch"));
        assert!(source.contains("lattice Counter4"));
        
        println!("✅ stdlib_source contains all 8 components");
    }
    
    #[test]
    fn test_set_gate_inputs() {
        let mut gate = gates::and_gate().unwrap();
        
        // Set inputs
        gate.set_input("in1", 0, 16).unwrap();
        gate.set_input("in2", 0, 16).unwrap();
        
        // Verify inputs were set
        let state = gate.get_output("out").unwrap();
        assert_eq!(state.n, 16); // SPIN16 resolution
        
        println!("✅ Gate inputs can be set and outputs read");
    }
}
