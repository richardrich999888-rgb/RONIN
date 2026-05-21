# SPIN PATENT FAMILY B
## Sequential Logic Without Global Clocks

**Patent Application Number:** [PROVISIONAL]  
**Filing Date:** January 29, 2026  
**Applicant:** VANIAN TECHNOLOGIES PRIVATE LIMITED  
**Inventors:** [To be listed]

---

## TITLE OF INVENTION

**PHASE-ALIGNED SEQUENTIAL COMPUTATION WITHOUT GLOBAL CLOCK SIGNALS**

---

## ABSTRACT

A system and method for sequential computation wherein state transitions are triggered by phase alignment rather than clock signal edges. Sequential elements including registers, flip-flops, counters, and finite state machines operate based on phase crossing detection between a reference phase and an input phase. The system eliminates the need for global clock distribution networks, reduces clock-related power consumption, and enables asynchronous yet deterministic operation.

---

## TECHNICAL FIELD

The present invention relates to digital logic systems and sequential computation. More particularly, the invention relates to methods and apparatus for implementing sequential logic elements without requiring global clock signals.

---

## BACKGROUND OF THE INVENTION

### Prior Art Limitations

All conventional digital sequential logic relies on clock signals:

1. **Synchronous systems**: A global clock signal synchronizes all state transitions. State is captured at clock edges (rising or falling).

2. **Asynchronous systems**: Handshaking protocols replace clocks but introduce complexity and potential for metastability.

3. **Clock distribution**: Global clock networks consume significant power (up to 40% of dynamic power in modern processors) and introduce skew challenges.

### Problem Statement

There exists a need for sequential logic that:
- Operates without global clock distribution
- Maintains deterministic behavior
- Reduces power consumption
- Eliminates clock skew issues
- Enables natural asynchronous operation

---

## SUMMARY OF THE INVENTION

The present invention provides phase-aligned sequential logic comprising:

1. **Phase Register Cell**: A storage element that captures input when a phase value crosses a reference boundary.

2. **Phase Flip-Flop**: A D-type flip-flop implementation where D→Q transition occurs on phase alignment, not clock edge.

3. **Phase Counter**: A counter that increments using rotational phase overflow rather than binary carry chains.

4. **Phase State Machine**: A finite state machine where states are encoded as phase regions and transitions occur via phase evolution.

The key innovation is that **temporal ordering is achieved through phase precedence**, not clock signals.

---

## DETAILED DESCRIPTION

### Phase-Based Clock Edge Detection

In the present invention, a "clock event" is detected when a phase value crosses a reference boundary:

```
clock_event(phase_prev, phase_curr, reference) ≡
    (phase_prev < reference ≤ phase_curr) OR
    (phase_prev > reference ≥ phase_curr)  // wraparound case
```

This provides the temporal ordering properties of a clock without requiring a global clock signal.

### Phase Register Cell

A Phase Register Cell comprises:
- An input phase connection
- A reference phase value
- An output phase value (stored state)
- A capture mechanism triggered by phase crossing

```
struct PhaseRegisterCell {
    reference: Phase
    input: Phase
    output: Phase
    
    function tick():
        if crossed_reference(input, reference):
            output = input
}
```

### Phase D Flip-Flop

The Phase D Flip-Flop captures data when the "clock" phase aligns with a reference:

```
struct PhaseDFlipFlop {
    D: Phase      // data input
    CLK: Phase    // clock phase
    Q: Phase      // output
    reference: Phase = HALF  // 180° reference
    
    function evolve():
        if CLK.is_aligned(reference, 1):
            Q = D
}
```

### Phase Counter

The Phase Counter uses rotational overflow:

```
struct PhaseCounter {
    count: Phase
    CLK: Phase
    max_count: Phase
    
    function tick():
        if clock_event(CLK):
            count = (count + 1) % max_count
}
```

Key property: **No carry chain** is required. The phase wraps naturally.

### Phase Finite State Machine

States are encoded as phase regions:

```
State encoding:
    IDLE    = [0, 64)      // 0° to 90°
    ACTIVE  = [64, 128)    // 90° to 180°
    PENDING = [128, 192)   // 180° to 270°
    DONE    = [192, 256)   // 270° to 360°

Transitions:
    IDLE → ACTIVE:    when input.phase ∈ transition_region
    ACTIVE → PENDING: via phase evolution
    ...
```

### Key Differentiators from Prior Art

| Aspect | Prior Art | Present Invention |
|--------|-----------|-------------------|
| Timing signal | Clock edge | Phase crossing |
| State encoding | Binary | Phase regions |
| Carry propagation | Chain | Wraparound |
| Power | Clock tree 40% | Zero clock power |
| Skew | Problematic | Not applicable |

---

## CLAIMS

### Independent Claims

**Claim 1.** A sequential logic system comprising:
- a plurality of phase register cells, each cell configured to store a phase state;
- a reference phase value associated with each cell;
- a capture mechanism configured to update the stored phase state when an input phase value crosses the reference phase value;
wherein state transitions are triggered by phase alignment rather than clock signal edges.

**Claim 2.** A method for sequential computation comprising:
- representing state as phase values in a circular phase space;
- detecting state transition events when a phase value crosses a reference boundary;
- updating stored state upon transition event detection;
wherein no global clock signal is distributed or used.

**Claim 3.** A finite state machine comprising:
- a phase state variable encoding current state as a phase value;
- state regions defined as contiguous ranges of phase values;
- transition rules based on phase evolution and alignment;
wherein state transitions occur via natural phase evolution without clock-triggered state updates.

**Claim 4.** A digital counter comprising:
- a count value represented as a phase value;
- an increment mechanism that advances the phase value;
- overflow handling via natural phase wraparound;
wherein no binary carry chain is required.

### Dependent Claims

**Claim 5.** The system of Claim 1, wherein the reference phase value is configurable per cell, enabling different cells to trigger on different phase relationships.

**Claim 6.** The system of Claim 1, wherein phase crossing detection includes wraparound detection such that transition from phase N-1 to phase 0 is correctly recognized.

**Claim 7.** The method of Claim 2, wherein multiple sequential elements operate with different reference phases, creating a natural pipeline without explicit pipeline registers.

**Claim 8.** The finite state machine of Claim 3, wherein transitions between non-adjacent states occur through intermediate phase values, preventing invalid state transitions.

**Claim 9.** The counter of Claim 4, wherein the count resolution is determined by the phase resolution N, providing N distinct count values without additional circuitry.

**Claim 10.** The system of Claim 1, implemented in hardware without any clock generation, distribution, or gating circuitry.

**Claim 11.** The method of Claim 2, wherein deterministic ordering of operations is achieved through phase precedence rules rather than temporal clock ordering.

**Claim 12.** A flip-flop circuit comprising:
- a data input port receiving an input phase;
- a clock input port receiving a clock phase;
- a reference phase value;
- an output port providing a stored phase;
wherein the output is updated when the clock phase aligns with the reference phase.

---

## DRAWINGS

### Figure 1: Phase Register Cell Block Diagram
[Description of block diagram showing input, reference, comparator, and output]

### Figure 2: Phase Crossing Detection
[Description of waveform showing phase values crossing reference with capture events marked]

### Figure 3: State Machine Phase Encoding
[Description of circular diagram showing state regions as arcs]

### Figure 4: Counter Without Carry Chain
[Description of phase-based counter showing natural wraparound]

---

## INDUSTRIAL APPLICABILITY

The invention is applicable to:
- Low-power digital systems
- Globally asynchronous locally synchronous (GALS) architectures
- Clock-domain crossing elimination
- Distributed computing systems without clock synchronization
- Space and defense applications requiring radiation-hardened clockless operation

---

## ABSTRACT OF THE DISCLOSURE

A sequential logic system operates using phase alignment rather than clock signals. Register cells capture state when phase values cross reference boundaries. Finite state machines encode states as phase regions with transitions via phase evolution. Counters use rotational wraparound instead of carry chains. The invention eliminates clock distribution networks and associated power consumption while maintaining deterministic operation.
