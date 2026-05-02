//! RocksDB storage adapter for AI-QBFT.
//!
//! Implements the [`StoragePort`] trait using embedded RocksDB.
//! This persists finalized blocks ensuring consensus state survives node restarts.

use aiqbft_core::ports::StoragePort;
use aiqbft_types::block::Block;
use rocksdb::{ColumnFamilyDescriptor, IteratorMode, Options, DB};
use std::path::Path;

use crate::dto::BlockDto;

/// RocksDB adapter implementing `StoragePort`.
pub struct RocksDBStore {
    db: DB,
}

impl RocksDBStore {
    /// Open or create a RocksDB store at the given path.
    ///
    /// Creates three column families:
    /// - `blocks`: Keyed by 8-byte big-endian height.
    /// - `state`: Keyed by 32-byte state roots.
    /// - `consensus_log`: Audit log of transitions.
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let cf_opts = Options::default();
        let cf_blocks = ColumnFamilyDescriptor::new("blocks", cf_opts.clone());
        let cf_state = ColumnFamilyDescriptor::new("state", cf_opts.clone());
        let cf_log = ColumnFamilyDescriptor::new("consensus_log", cf_opts);

        let mut db_opts = Options::default();
        db_opts.create_if_missing(true);
        db_opts.create_missing_column_families(true);

        let db = DB::open_cf_descriptors(&db_opts, path, vec![cf_blocks, cf_state, cf_log])
            .map_err(|e| format!("RocksDB open failed: {}", e))?;

        Ok(Self { db })
    }
}

impl StoragePort for RocksDBStore {
    fn store_block(&self, block: &Block) -> Result<(), String> {
        let cf = self.db.cf_handle("blocks").ok_or("Missing blocks CF")?;

        let dto = BlockDto::from_domain(block);
        let json =
            serde_json::to_string(&dto).map_err(|e| format!("JSON serialization error: {}", e))?;

        // Key is height. Big-endian ensures strictly ordered iteration.
        let key = block.header.height.to_be_bytes();
        self.db
            .put_cf(cf, key, json)
            .map_err(|e| format!("RocksDB write error: {}", e))
    }

    fn load_block(&self, height: u64) -> Option<Block> {
        let cf = self.db.cf_handle("blocks")?;
        let key = height.to_be_bytes();

        // Return None if error getting or value not found
        let val = self.db.get_cf(cf, key).ok().flatten()?;

        let json_str = String::from_utf8(val).ok()?;
        let dto: BlockDto = serde_json::from_str(&json_str).ok()?;

        Some(dto.into_domain())
    }

    fn latest_height(&self) -> Option<u64> {
        let cf = self.db.cf_handle("blocks")?;
        let mut iter = self.db.iterator_cf(cf, IteratorMode::End);

        // Read the very last key in the column family (which will be the highest height)
        if let Some(Ok((key, _))) = iter.next() {
            if key.len() == 8 {
                let mut bytes = [0u8; 8];
                bytes.copy_from_slice(&key);
                return Some(u64::from_be_bytes(bytes));
            }
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiqbft_types::block::{BlockHeader, Transaction};
    use aiqbft_types::consensus::CommitCertificate;
    use aiqbft_types::crypto::{DilithiumSignature, VrfProof};
    use aiqbft_types::mode::ConsensusMode;
    use aiqbft_types::vaic::{VerifiableAIInfluenceCertificate, ZeroKnowledgeBiometricProof};
    use aiqbft_types::validator::ValidatorId;
    use tempfile::TempDir;

    fn make_test_block(height: u64) -> Block {
        Block {
            header: BlockHeader {
                height,
                round: 1,
                view: 0,
                parent_hash: [0u8; 32],
                state_root: [0xaa; 32],
                transactions_root: [0xbb; 32],
                timestamp: 123456789,
                proposer: ValidatorId(vec![1, 2, 3]),
                vaic: VerifiableAIInfluenceCertificate {
                    round: 1,
                    view: 0,
                    epoch: 0,
                    committee_root: [0xcc; 32],
                    reputation_root: [0xdd; 32],
                    vrf_proofs: vec![VrfProof(vec![0x11])],
                    alpha_effective: 0.5,
                    entropy_computed: 1.5,
                    entropy_minimum: 1.0,
                    leader_index: 0,
                    mode: ConsensusMode::AiAugmented,
                    zkp_bio_proof: ZeroKnowledgeBiometricProof {
                        proof_a: vec![],
                        proof_b: vec![],
                        proof_c: vec![],
                        public_timestamp: 0,
                        public_entropy_hash: [0; 32],
                    },
                    signature: DilithiumSignature(vec![0x22, 0x33]),
                    signer: ValidatorId(vec![1, 2, 3]),
                },
                mode: ConsensusMode::AiAugmented,
                mode_attestation: None,
            },
            transactions: vec![Transaction {
                data: vec![0x99, 0x88],
            }],
            commit_certificate: CommitCertificate {
                height,
                view: 0,
                block_hash: [0xff; 32],
                commit_signatures: vec![(ValidatorId(vec![4, 5]), DilithiumSignature(vec![6, 7]))],
            },
        }
    }

    #[test]
    fn test_store_and_load_block() {
        let temp_dir = TempDir::new().unwrap();
        let store = RocksDBStore::new(temp_dir.path()).unwrap();

        let block = make_test_block(42);

        assert!(store.store_block(&block).is_ok());

        let loaded = store.load_block(42).unwrap();
        assert_eq!(loaded, block);
    }

    #[test]
    fn test_latest_height_empty() {
        let temp_dir = TempDir::new().unwrap();
        let store = RocksDBStore::new(temp_dir.path()).unwrap();

        assert_eq!(store.latest_height(), None);
    }

    #[test]
    fn test_latest_height_after_stores() {
        let temp_dir = TempDir::new().unwrap();
        let store = RocksDBStore::new(temp_dir.path()).unwrap();

        store.store_block(&make_test_block(10)).unwrap();
        store.store_block(&make_test_block(15)).unwrap();
        store.store_block(&make_test_block(5)).unwrap(); // Out of order, but sorting fixes it

        assert_eq!(store.latest_height(), Some(15));
    }

    #[test]
    fn test_load_nonexistent_block() {
        let temp_dir = TempDir::new().unwrap();
        let store = RocksDBStore::new(temp_dir.path()).unwrap();

        assert_eq!(store.load_block(99), None);
    }
}
