# FORM 2
# THE PATENTS ACT 1970 (39 of 1970)
# &
# THE PATENTS RULES, 2003
# COMPLETE SPECIFICATION
# (See section 10 and rule 13)

## 1. TITLE OF THE INVENTION
**"A CONSENSUS-FREE DISTRIBUTED STATE SYNCHRONIZATION METHOD VIA LOCAL PHASE COHERENCE"**

## 2. APPLICANT(S)
- **Name:** VANIAN TECHNOLOGIES PRIVATE LIMITED
- **Nationality:** Indian
- **Address:** [REDACTED - Registered Office, India]

## 3. PREAMBLE TO THE DESCRIPTION
The following specification particularly describes the invention and the manner in which it is to be performed.

## 4. DESCRIPTION

### FIELD OF THE INVENTION
The present invention relates to distributed systems and multi-agent coordination. It introduces a method for synchronizing state across multiple independent lattices without the need for global consensus protocols (e.g., Raft, Paxos).

### BACKGROUND OF THE INVENTION
Traditional distributed databases and AI swarms rely on leader-based or voting-based consensus to agree on state. These are "chatty" protocols that suffer from high latency, network bottlenecks, and split-brain scenarios in edge computing environments.

### OBJECTS OF THE INVENTION
The primary object of this invention is to allow distributed nodes to achieve state alignment using **Local Coherence Predicates**, enabling massive scalability across wide-area networks with minimal communication overhead.

### SUMMARY OF THE INVENTION
The invention replaces message-based voting with **Angular Distance Filtering**. Each node in the distributed system maintains a SPIN-lattice. To sync, a node broadcasts a `LatticeUpdate` (Cell ID + Phase). Receiving nodes apply a **Coherence Threshold (τ)**. If the remote phase is within $\tau$ of the local phase, the update is accepted and the local phase is incrementally adjusted (converged). If it is outside $\tau$, it is rejected as an incoherent or Byzantine update.

### DETAILED DESCRIPTION OF THE INVENTION
As implemented in the `bridge.rs` module:
1.  **Metric Space:** The system defines a metric based on the circular phase distance.
2.  **Convergence Logic:** Upon acceptance, the local phase moves toward the remote phase by a factor determined by the **Convergence Rate**.
3.  **Byzantine Resistance:** Updates that are "out of phase" with the local consensus are automatically ignored, providing native resistance to faulty or malicious nodes without a global vote.

### CLAIMS
1.  A method for distributed state synchronization comprising:
    a) Receiving a remote state update containing at least one rotational phase value;
    b) Calculating an angular distance between a local phase value and the received remote phase value;
    c) Accepting the update only if said angular distance is below a predefined coherence threshold;
    d) Adjusting the local phase value toward the remote phase value upon acceptance.
2.  The method as claimed in claim 1, wherein the adjustment follows a shortest-path algorithm around a circular phase-space.
3.  The method as claimed in claim 1, applied to a multi-lattice bridge for cross-region AI state coordination.

## 5. ABSTRACT
Disclosed is a method for "Consensus-Free" synchronization between distributed SPIN lattices. By using local coherence predicates based on angular distances, the system eliminates the overhead of traditional consensus protocols, allowing AI swarms and edge clusters to maintain a globally coherent state through local phase-alignment events.

---
**Signed:**
[Authorized Signatory]
**Date:** 2026-01-29
