//! gRPC Server implementation for receiving network messages.
//!
//! Exposes a `Consensus` service per `consensus.proto` and feeds incoming
//! messages into a `tokio::mpsc::Sender` connected to the core state machine.

use crate::dto::consensus_msg_from_proto;
use crate::grpc::consensus_server::Consensus;
use crate::grpc::{ConsensusMessageProto, PushResponseProto};
use aiqbft_types::consensus::ConsensusMessage;
use tokio::sync::mpsc;
use tonic::{Request, Response, Status};

pub struct GrpcServerHandler {
    /// Channel to send valid decoded domain messages back to the node loop.
    pub message_tx: mpsc::Sender<ConsensusMessage>,
}

impl GrpcServerHandler {
    pub fn new(message_tx: mpsc::Sender<ConsensusMessage>) -> Self {
        Self { message_tx }
    }
}

#[tonic::async_trait]
impl Consensus for GrpcServerHandler {
    async fn push_message(
        &self,
        request: Request<ConsensusMessageProto>,
    ) -> Result<Response<PushResponseProto>, Status> {
        let proto_msg = request.into_inner();

        // 1. Decode Proto to Domain DTO
        let msg = match consensus_msg_from_proto(&proto_msg) {
            Ok(m) => m,
            Err(e) => {
                return Ok(Response::new(PushResponseProto {
                    success: false,
                    error_message: format!("Decoding error: {}", e),
                }));
            }
        };

        // 2. Queue into the channel for the core state machine to process.
        // If the channel is full or closed, fail gracefully.
        match self.message_tx.send(msg).await {
            Ok(_) => Ok(Response::new(PushResponseProto {
                success: true,
                error_message: String::new(),
            })),
            Err(e) => Ok(Response::new(PushResponseProto {
                success: false,
                error_message: format!("Node processing queue error: {}", e),
            })),
        }
    }
}
