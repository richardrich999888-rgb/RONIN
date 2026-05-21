pub mod aiqbft {
    pub mod vaic {
        tonic::include_proto!("aiqbft.vaic");
    }
    pub mod consensus {
        tonic::include_proto!("aiqbft.consensus");
    }
    pub mod ai {
        tonic::include_proto!("aiqbft.ai");
    }
}

pub mod grpc {
    pub use super::aiqbft::vaic::*;
    pub use super::aiqbft::consensus::*;
    pub use super::aiqbft::ai::*;
}

pub mod dto;
pub mod network;
pub mod server;

pub use network::GrpcNetwork;
pub use server::GrpcServerHandler;
