use crate::algebra::Operation;
use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use std::path::Path;
use sha2::{Sha256, Digest};

pub struct OpLog {
    conn: Connection,
}

impl OpLog {
    /// Open or create an operation log database
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let conn = Connection::open(path).context("Failed to open SQLite database")?;
        
        // Initialize schema
        conn.execute(
            "CREATE TABLE IF NOT EXISTS operations (
                id BLOB PRIMARY KEY,
                issuer BLOB NOT NULL,
                lamport INTEGER NOT NULL,
                wall INTEGER NOT NULL,
                payload BLOB NOT NULL,
                signature BLOB NOT NULL,
                created_at DATETIME DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        ).context("Failed to initialize operations table")?;

        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_lamport ON operations (lamport, wall)",
            [],
        ).context("Failed to create index")?;

        Ok(Self { conn })
    }

    /// Append a new operation to the log
    pub fn append(&self, op: &Operation) -> Result<()> {
        let payload_bytes = serde_json::to_vec(&op.payload)?;
        
        self.conn.execute(
            "INSERT INTO operations (id, issuer, lamport, wall, payload, signature)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                op.id,
                op.issuer,
                op.timestamp.lamport_clock,
                op.timestamp.wall_clock,
                payload_bytes,
                op.signature.to_vec(),
            ],
        ).context("Failed to append operation to DB")?;

        Ok(())
    }

    /// Get all operations sorted by causal order
    pub fn get_all(&self) -> Result<Vec<Operation>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, issuer, lamport, wall, payload, signature FROM operations ORDER BY lamport ASC, wall ASC"
        )?;

        let op_iter = stmt.query_map([], |row| {
            let id_bytes: Vec<u8> = row.get(0)?;
            let mut id = [0u8; 32];
            id.copy_from_slice(&id_bytes);

            let issuer_bytes: Vec<u8> = row.get(1)?;
            let mut issuer = [0u8; 32];
            issuer.copy_from_slice(&issuer_bytes);

            let lamport: u64 = row.get(2)?;
            let wall: i64 = row.get(3)?;
            let payload_bytes: Vec<u8> = row.get(4)?;
            let signature_vec: Vec<u8> = row.get(5)?;
            let mut signature = [0u8; 64];
            signature.copy_from_slice(&signature_vec);

            let payload = serde_json::from_slice(&payload_bytes).map_err(|_| rusqlite::Error::InvalidColumnType(4, "payload".into(), rusqlite::types::Type::Blob))?;

            Ok(Operation {
                id,
                issuer,
                timestamp: crate::algebra::Timestamp {
                    lamport_clock: lamport,
                    wall_clock: wall,
                },
                payload,
                signature,
            })
        })?;

        let mut ops = Vec::new();
        for op in op_iter {
            ops.push(op?);
        }
        Ok(ops)
    }

    /// Get operations since a specific Lamport time (inclusive)
    pub fn get_since(&self, lamport: u64) -> Result<Vec<Operation>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, issuer, lamport, wall, payload, signature FROM operations WHERE lamport >= ?1 ORDER BY lamport ASC, wall ASC"
        )?;

        let op_iter = stmt.query_map([lamport], |row| {
            let id_bytes: Vec<u8> = row.get(0)?;
            let mut id = [0u8; 32];
            id.copy_from_slice(&id_bytes);

            let issuer_bytes: Vec<u8> = row.get(1)?;
            let mut issuer = [0u8; 32];
            issuer.copy_from_slice(&issuer_bytes);

            let lamport: u64 = row.get(2)?;
            let wall: i64 = row.get(3)?;
            let payload_bytes: Vec<u8> = row.get(4)?;
            let signature_vec: Vec<u8> = row.get(5)?;
            let mut signature = [0u8; 64];
            signature.copy_from_slice(&signature_vec);

            let payload = serde_json::from_slice(&payload_bytes).map_err(|_| rusqlite::Error::InvalidColumnType(4, "payload".into(), rusqlite::types::Type::Blob))?;

            Ok(Operation {
                id,
                issuer,
                timestamp: crate::algebra::Timestamp {
                    lamport_clock: lamport,
                    wall_clock: wall,
                },
                payload,
                signature,
            })
        })?;

        let mut ops = Vec::new();
        for op in op_iter {
            ops.push(op?);
        }
        Ok(ops)
    }

    /// Compute the Merkle root of all operation IDs in the log
    pub fn compute_merkle_root(&self) -> Result<[u8; 32]> {
        let mut stmt = self.conn.prepare("SELECT id FROM operations ORDER BY lamport ASC, wall ASC")?;
        let id_iter = stmt.query_map([], |row| {
            let id_bytes: Vec<u8> = row.get(0)?;
            let mut id = [0u8; 32];
            id.copy_from_slice(&id_bytes);
            Ok(id)
        })?;

        let mut ids = Vec::new();
        for id_res in id_iter {
            ids.push(id_res?);
        }

        let tree = super::MerkleTree::new(&ids);
        Ok(tree.root())
    }

    /// Generate an inclusion proof for an operation by its index (0-based)
    pub fn get_inclusion_proof(&self, index: usize) -> Result<(Vec<([u8; 32], bool)>, [u8; 32])> {
        let mut stmt = self.conn.prepare("SELECT id FROM operations ORDER BY lamport ASC, wall ASC")?;
        let id_iter = stmt.query_map([], |row| {
            let id_bytes: Vec<u8> = row.get(0)?;
            let mut id = [0u8; 32];
            id.copy_from_slice(&id_bytes);
            Ok(id)
        })?;

        let mut ids = Vec::new();
        for id_res in id_iter {
            ids.push(id_res?);
        }

        if index >= ids.len() {
            anyhow::bail!("Operation index out of bounds");
        }

        let tree = super::MerkleTree::new(&ids);
        let proof = tree.get_proof(index);
        Ok((proof, tree.root()))
    }
}
