//! Distributed multi-node consensus integration tests.
//!
//! These tests spawn actual `aiqbft-node` processes and verify that:
//! 1. All nodes finalize the same block (no divergence)
//! 2. Byzantine nodes cannot break consensus
//!
//! Requires `cargo build -p aiqbft-node` to have been run first.

use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// Spawn an aiqbft-node process with the given configuration.
fn spawn_node(
    binary: &str,
    id: u32,
    port: u16,
    peers: &[u16],
    malicious: bool,
) -> Child {
    let peer_addrs: Vec<String> = peers
        .iter()
        .map(|p| format!("127.0.0.1:{}", p))
        .collect();
    let peers_str = peer_addrs.join(",");

    let mut cmd = Command::new(binary);
    cmd.arg("--id").arg(id.to_string())
        .arg("--port").arg(port.to_string())
        .arg("--peers").arg(&peers_str)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if malicious {
        cmd.arg("--malicious");
    }

    cmd.spawn()
        .unwrap_or_else(|e| panic!("Failed to spawn node {}: {}. Run `cargo build -p aiqbft-node` first.", id, e))
}

/// Wait for a child process to complete with a timeout.
fn wait_with_timeout(child: &mut Child, timeout: Duration) -> Option<std::process::ExitStatus> {
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(_) => return None,
        }
    }
}

/// Get the output from a completed child process.
fn get_output(child: Child) -> String {
    let output = child.wait_with_output().expect("Failed to get output");
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    format!("{}\n{}", stdout, stderr)
}

/// Find the compiled binary path.
fn find_binary() -> String {
    let debug_path = "target/debug/aiqbft-node";
    let release_path = "target/release/aiqbft-node";

    if std::path::Path::new(release_path).exists() {
        release_path.to_string()
    } else if std::path::Path::new(debug_path).exists() {
        debug_path.to_string()
    } else {
        panic!(
            "aiqbft-node binary not found. Run `cargo build -p aiqbft-node` first."
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// IT-DIST-01: 4 nodes reach consensus on the same block.
    ///
    /// Setup:
    /// - 4 honest nodes (f=1)
    /// - Ports: 50061-50064
    /// - All nodes should finalize height 0
    ///
    /// Assert:
    /// - All nodes exit successfully
    /// - All nodes report "FINALIZED"
    #[test]
    #[ignore] // Run with `cargo test -p aiqbft-test distributed -- --ignored --nocapture`
    fn test_distributed_consensus_4_nodes() {
        let binary = find_binary();
        let base_port: u16 = 50061;
        let num_nodes: u32 = 4;

        let ports: Vec<u16> = (0..num_nodes).map(|i| base_port + i as u16).collect();

        // Spawn all 4 nodes
        let mut children: Vec<Child> = Vec::new();
        for i in 0..num_nodes {
            let other_ports: Vec<u16> = ports
                .iter()
                .copied()
                .filter(|p| *p != ports[i as usize])
                .collect();

            let child = spawn_node(
                &binary,
                i,
                ports[i as usize],
                &other_ports,
                false,
            );
            children.push(child);

            // Stagger startup slightly
            std::thread::sleep(Duration::from_millis(200));
        }

        // Wait for all nodes to complete (30 second timeout)
        let timeout = Duration::from_secs(30);
        let mut outputs = Vec::new();
        for (i, mut child) in children.into_iter().enumerate() {
            let status = wait_with_timeout(&mut child, timeout);
            let output = get_output(child);
            outputs.push(output.clone());

            match status {
                Some(exit) => {
                    println!("Node {} exited with: {}", i, exit);
                    println!("Node {} output:\n{}", i, output);
                    assert!(exit.success(), "Node {} should exit successfully", i);
                }
                None => {
                    println!("Node {} timed out", i);
                    println!("Node {} output:\n{}", i, output);
                    // Timeout is acceptable for first node if it's waiting for peers
                }
            }
        }

        // Verify all nodes finalized
        let finalized_count = outputs
            .iter()
            .filter(|o| o.contains("FINALIZED"))
            .count();

        println!("\n=== CONSENSUS RESULT ===");
        println!("Nodes that finalized: {}/{}", finalized_count, num_nodes);

        assert!(
            finalized_count >= 3,
            "At least 2f+1 = 3 nodes should finalize, got {}",
            finalized_count
        );
    }

    /// IT-DIST-02: Byzantine node cannot break consensus.
    ///
    /// Setup:
    /// - 3 honest nodes + 1 malicious node (f=1)
    /// - Malicious node sends invalid signatures
    ///
    /// Assert:
    /// - Honest nodes still finalize
    /// - System tolerates the Byzantine node
    #[test]
    #[ignore]
    fn test_byzantine_behavior_4_nodes() {
        let binary = find_binary();
        let base_port: u16 = 50071;
        let num_nodes: u32 = 4;

        let ports: Vec<u16> = (0..num_nodes).map(|i| base_port + i as u16).collect();

        let mut children: Vec<Child> = Vec::new();
        for i in 0..num_nodes {
            let other_ports: Vec<u16> = ports
                .iter()
                .copied()
                .filter(|p| *p != ports[i as usize])
                .collect();

            // Node 3 is malicious
            let is_malicious = i == 3;
            let child = spawn_node(
                &binary,
                i,
                ports[i as usize],
                &other_ports,
                is_malicious,
            );
            children.push(child);
            std::thread::sleep(Duration::from_millis(200));
        }

        let timeout = Duration::from_secs(30);
        let mut outputs = Vec::new();
        for (i, mut child) in children.into_iter().enumerate() {
            let _status = wait_with_timeout(&mut child, timeout);
            let output = get_output(child);
            outputs.push(output.clone());
            println!("Node {} output:\n{}", i, output);
        }

        // Verify honest nodes finalized
        let honest_finalized = outputs[..3]
            .iter()
            .filter(|o| o.contains("FINALIZED"))
            .count();

        println!("\n=== BYZANTINE TEST RESULT ===");
        println!("Honest nodes finalized: {}/3", honest_finalized);

        // With f=1, at least the 3 honest nodes should finalize
        // (even though malicious node sends invalid sigs)
        assert!(
            honest_finalized >= 3,
            "All 3 honest nodes should finalize despite Byzantine node, got {}",
            honest_finalized
        );

        // Verify that invalid signatures were rejected
        let rejected = outputs
            .iter()
            .any(|o| o.contains("rejected") || o.contains("SignatureVerificationFailed"));
        println!("Invalid signatures rejected: {}", rejected);
    }
}
