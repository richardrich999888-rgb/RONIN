//! SPIN WebAssembly Interface (Raw C-Style)
//! 
//! Exposes the real SPIN Rust engine to Cloudflare Workers without wasm-bindgen dependency.

use crate::spin_state::SpinState;
use crate::lattice::SpinLattice;
use crate::spinvq::SpinVQIndex;

static mut LATTICE: Option<SpinLattice> = None;
static mut INDEX: Option<SpinVQIndex> = None;

#[no_mangle]
pub extern "C" fn init_engine() {
    unsafe {
        LATTICE = Some(SpinLattice::new());
        INDEX = Some(SpinVQIndex::new_compressed());
    }
}

#[no_mangle]
pub extern "C" fn add_cell(phase: u16, amplitude: u16) -> usize {
    unsafe {
        if let Some(ref mut l) = LATTICE {
            l.add_cell(SpinState::new(phase, amplitude, 256, 256))
        } else {
            0
        }
    }
}

#[no_mangle]
pub extern "C" fn tick() {
    unsafe {
        if let Some(ref mut l) = LATTICE {
            crate::engine::tick(l);
        }
    }
}

#[no_mangle]
pub extern "C" fn get_phase(cell_id: usize) -> u16 {
    unsafe {
        if let Some(ref l) = LATTICE {
            if cell_id < l.cells.len() {
                l.cells[cell_id].state.phase
            } else {
                0
            }
        } else {
            0
        }
    }
}

#[no_mangle]
pub extern "C" fn get_compliance_status() -> bool {
    crate::invariants::certify_spin_compliance().compliant
}
