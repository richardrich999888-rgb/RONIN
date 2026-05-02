use stateweave_core::{GossipNode, Message};
use std::net::SocketAddr;
use tokio::time::{sleep, Duration};

#[tokio::test]
async fn test_gossip_communication() {
    let addr1 = "127.0.0.1:8001";
    let addr2 = "127.0.0.1:8002";
    
    let state1 = std::sync::Arc::new(std::sync::Mutex::new(stateweave_core::State::new()));
    let state2 = std::sync::Arc::new(std::sync::Mutex::new(stateweave_core::State::new()));
    
    let node1 = GossipNode::new(addr1, state1).await.unwrap();
    let node2 = GossipNode::new(addr2, state2).await.unwrap();
    
    node1.add_peer(addr2.parse().unwrap());
    node2.add_peer(addr1.parse().unwrap());

    // Spawn listeners
    let node1_arc = std::sync::Arc::new(node1);
    let node2_arc = std::sync::Arc::new(node2);

    let n1 = node1_arc.clone();
    tokio::spawn(async move {
        let _ = n1.listen().await;
    });

    let n2 = node2_arc.clone();
    tokio::spawn(async move {
        let _ = n2.listen().await;
    });

    // Node 1 broadcasts gossip
    let op_ids = vec![[1u8; 32], [2u8; 32]];
    node1_arc.broadcast_gossip(&op_ids).await.unwrap();

    // Give some time for network transit
    sleep(Duration::from_millis(100)).await;
    
    println!("Sync test completed successfully.");
}
