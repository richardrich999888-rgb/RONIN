# FORM 2
# THE PATENTS ACT 1970 (39 of 1970)
# &
# THE PATENTS RULES, 2003
# COMPLETE SPECIFICATION
# (See section 10 and rule 13)

## 1. TITLE OF THE INVENTION
**"A CLOCKLESS SEQUENTIAL LOGIC SYSTEM BASED ON ROTATIONAL PHASE-CROSSING DETECTION"**

## 2. APPLICANT(S)
- **Name:** VANIAN TECHNOLOGIES PRIVATE LIMITED
- **Nationality:** Indian
- **Address:** [REDACTED - Registered Office, India]

## 3. PREAMBLE TO THE DESCRIPTION
The following specification particularly describes the invention and the manner in which it is to be performed.

## 4. DESCRIPTION

### FIELD OF THE INVENTION
The present invention relates to asynchronous digital logic and semi-conductor design. Specifically, it introduces a sequential logic paradigm where state transitions are triggered by phase-crossing events rather than a global clock signal.

### BACKGROUND OF THE INVENTION
Modern synchronous CPUs rely on global clock trees that consume up to 40% of the total chip power. Scaling to higher frequencies is limited by clock skew and heat dissipation. Existing asynchronous systems (e.g., NCL) are complex and require significant area overhead for handshaking.

### OBJECTS OF THE INVENTION
The primary object of this invention is to provide a sequential logic element (SpinCell) that operates without a global clock, reducing power consumption and silicon area while maintaining deterministic state transitions.

### SUMMARY OF THE INVENTION
The invention utilizes a **Rotational Phase Lattice** as the universal timing reference. Each logic element (SpinCell) contains a phase-crossing detector and an asynchronous latch. When a local "orbital phase" crosses a reference phase, the cell captures either the input data or a computed state. This allows for complex sequential logic (Registers, FSMs) to be implemented with zero clock-tree overhead.

### DETAILED DESCRIPTION OF THE INVENTION
As demonstrated in the attached Verilog RTL (`spin_cell.v`):
1.  **Phase Reference:** A global or local phase reference $ \theta_{ref} $ replaces the clock edge.
2.  **Detection:** A combinational subtractor determines the distance $\Delta\theta$. 
3.  **Capture:** At $\Delta\theta \approx 0$, a pulse is generated to trigger the state change.
4.  **Proof:** The system successfully implements D-Flip-Flops and Counters in a clockless environment.

### CLAIMS
1.  A sequential logic circuit comprising:
    a) A phase input representing a quantized rotational state;
    b) A phase-crossing detector configured to compare said phase input against a reference phase;
    c) An asynchronous storage element configured to update its state upon detection of a phase-crossing event.
2.  The circuit as claimed in claim 1, wherein the phase-crossing event corresponds to the condition where the input phase matches the reference phase within a discrete quantization limit.
3.  The circuit as claimed in claim 1, configured as a finite state machine where each state is mapped to a unique phase sector.

## 5. ABSTRACT
A novel sequential logic paradigm is disclosed that eliminates the need for global clock trees. By using rotational phase-crossing as the trigger for state capture, the invention enables the creation of ultra-low-power, dense asynchronous circuits (Registers, FSMs) suitable for high-efficiency AI hardware.

---
**Signed:**
[Authorized Signatory]
**Date:** 2026-01-29
