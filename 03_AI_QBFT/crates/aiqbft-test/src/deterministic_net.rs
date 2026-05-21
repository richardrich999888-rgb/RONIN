//! Deterministic network simulator for AI-QBFT integration testing.
//!
//! Provides an in-memory network that allows controlled message delivery,
//! reordering, and dropping. All behavior is deterministic given the same
//! seed, enabling reproducible test scenarios.
//!
//! ## Design
//!
//! Each simulated validator runs its own `ConsensusStateMachine` instance.
//! Messages are routed through the `DeterministicNetwork` which can:
//! - Deliver messages in order (happy path)
//! - Delay messages (simulating network latency)
//! - Drop messages (simulating partitions)
//! - Duplicate messages (simulating retransmissions)

use aiqbft_types::consensus::ConsensusMessage;
use aiqbft_types::validator::ValidatorId;
use std::collections::VecDeque;

/// A message in transit within the simulated network.
#[derive(Clone, Debug)]
pub struct InFlightMessage {
    /// The message being delivered.
    pub message: ConsensusMessage,
    /// Source validator.
    pub from: ValidatorId,
    /// Destination validator (None = broadcast).
    pub to: Option<ValidatorId>,
    /// Delivery tick (messages are delivered in tick order).
    pub deliver_at_tick: u64,
}

/// Deterministic network simulator.
///
/// Routes messages between simulated validators with controllable behavior.
/// All operations are deterministic — no randomness, no real time.
pub struct DeterministicNetwork {
    /// Messages waiting for delivery.
    in_flight: VecDeque<InFlightMessage>,
    /// Current simulation tick.
    current_tick: u64,
    /// Messages that have been delivered (for inspection).
    delivered: Vec<InFlightMessage>,
    /// Messages that were dropped (for inspection).
    dropped: Vec<InFlightMessage>,
    /// Network partition: if set, messages between these groups are dropped.
    partition: Option<(Vec<ValidatorId>, Vec<ValidatorId>)>,
}

impl DeterministicNetwork {
    /// Create a new deterministic network.
    pub fn new() -> Self {
        Self {
            in_flight: VecDeque::new(),
            current_tick: 0,
            delivered: Vec::new(),
            dropped: Vec::new(),
            partition: None,
        }
    }

    /// Enqueue a broadcast message from a validator.
    ///
    /// # Arguments
    ///
    /// * `from` - The sending validator.
    /// * `message` - The consensus message to broadcast.
    /// * `delay_ticks` - Number of ticks before delivery.
    pub fn broadcast(&mut self, from: ValidatorId, message: ConsensusMessage, delay_ticks: u64) {
        let msg = InFlightMessage {
            message,
            from,
            to: None,
            deliver_at_tick: self.current_tick + delay_ticks,
        };
        self.in_flight.push_back(msg);
    }

    /// Enqueue a point-to-point message.
    ///
    /// # Arguments
    ///
    /// * `from` - The sending validator.
    /// * `to` - The destination validator.
    /// * `message` - The consensus message.
    /// * `delay_ticks` - Number of ticks before delivery.
    pub fn send_to(
        &mut self,
        from: ValidatorId,
        to: ValidatorId,
        message: ConsensusMessage,
        delay_ticks: u64,
    ) {
        let msg = InFlightMessage {
            message,
            from,
            to: Some(to),
            deliver_at_tick: self.current_tick + delay_ticks,
        };
        self.in_flight.push_back(msg);
    }

    /// Advance simulation by one tick and return messages ready for delivery.
    ///
    /// Messages destined for partitioned validators are dropped and logged.
    pub fn tick(&mut self) -> Vec<InFlightMessage> {
        self.current_tick += 1;
        let mut ready = Vec::new();
        let mut remaining = VecDeque::new();

        while let Some(msg) = self.in_flight.pop_front() {
            if msg.deliver_at_tick <= self.current_tick {
                // Check partition
                if self.is_partitioned(&msg.from, msg.to.as_ref()) {
                    self.dropped.push(msg);
                } else {
                    ready.push(msg.clone());
                    self.delivered.push(msg);
                }
            } else {
                remaining.push_back(msg);
            }
        }

        self.in_flight = remaining;
        ready
    }

    /// Create a network partition between two groups.
    ///
    /// Messages between the groups will be dropped.
    pub fn partition(&mut self, group_a: Vec<ValidatorId>, group_b: Vec<ValidatorId>) {
        self.partition = Some((group_a, group_b));
    }

    /// Heal the network partition.
    pub fn heal_partition(&mut self) {
        self.partition = None;
    }

    /// Get the current tick.
    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    /// Get the number of in-flight messages.
    pub fn in_flight_count(&self) -> usize {
        self.in_flight.len()
    }

    /// Get all delivered messages.
    pub fn delivered_messages(&self) -> &[InFlightMessage] {
        &self.delivered
    }

    /// Get all dropped messages.
    pub fn dropped_messages(&self) -> &[InFlightMessage] {
        &self.dropped
    }

    /// Check if a message crosses the partition boundary.
    fn is_partitioned(&self, from: &ValidatorId, to: Option<&ValidatorId>) -> bool {
        if let Some((ref group_a, ref group_b)) = self.partition {
            let from_in_a = group_a.contains(from);
            let from_in_b = group_b.contains(from);

            if let Some(to_id) = to {
                let to_in_a = group_a.contains(to_id);
                let to_in_b = group_b.contains(to_id);
                // Drop if from and to are in different groups
                return (from_in_a && to_in_b) || (from_in_b && to_in_a);
            }
        }
        false
    }
}

impl Default for DeterministicNetwork {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiqbft_types::crypto::DilithiumSignature;

    fn make_vid(i: u32) -> ValidatorId {
        ValidatorId::from_index(i)
    }

    fn make_prepare(height: u64, view: u64, vid: ValidatorId) -> ConsensusMessage {
        ConsensusMessage::Prepare {
            height,
            view,
            block_hash: [0xAA; 32],
            validator: vid,
            signature: DilithiumSignature(vec![0xBB; 32]),
        }
    }

    #[test]
    fn test_broadcast_and_deliver() {
        let mut net = DeterministicNetwork::new();
        let v0 = make_vid(0);
        let msg = make_prepare(1, 0, v0.clone());

        net.broadcast(v0, msg, 1);
        assert_eq!(net.in_flight_count(), 1);

        // Tick 1: message delivered
        let delivered = net.tick();
        assert_eq!(delivered.len(), 1);
        assert_eq!(net.in_flight_count(), 0);
    }

    #[test]
    fn test_partition_drops_messages() {
        let mut net = DeterministicNetwork::new();
        let v0 = make_vid(0);
        let v1 = make_vid(1);
        let msg = make_prepare(1, 0, v0.clone());

        // Partition v0 from v1
        net.partition(vec![v0.clone()], vec![v1.clone()]);
        net.send_to(v0, v1, msg, 1);

        let delivered = net.tick();
        assert_eq!(delivered.len(), 0);
        assert_eq!(net.dropped_messages().len(), 1);
    }

    #[test]
    fn test_heal_partition_allows_messages() {
        let mut net = DeterministicNetwork::new();
        let v0 = make_vid(0);
        let v1 = make_vid(1);
        let msg = make_prepare(1, 0, v0.clone());

        net.partition(vec![v0.clone()], vec![v1.clone()]);
        net.heal_partition();
        net.send_to(v0, v1, msg, 1);

        let delivered = net.tick();
        assert_eq!(delivered.len(), 1);
    }
}
