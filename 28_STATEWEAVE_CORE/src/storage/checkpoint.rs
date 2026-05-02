use crate::algebra::State;
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

pub struct CheckpointManager {
    root_dir: PathBuf,
}

impl CheckpointManager {
    pub fn new<P: AsRef<Path>>(root_dir: P) -> Result<Self> {
        let root_dir = root_dir.as_ref().to_path_buf();
        if !root_dir.exists() {
            fs::create_dir_all(&root_dir)?;
        }
        Ok(Self { root_dir })
    }

    /// Save a state checkpoint
    pub fn save_checkpoint(&self, state: &State, lamport: u64) -> Result<()> {
        let filename = format!("checkpoint_{:020}.json", lamport);
        let path = self.root_dir.join(filename);
        let data = serde_json::to_vec(state)?;
        fs::write(path, data).context("Failed to write checkpoint file")?;
        Ok(())
    }

    /// Load the latest available checkpoint
    pub fn load_latest(&self) -> Result<Option<(State, u64)>> {
        let mut entries: Vec<_> = fs::read_dir(&self.root_dir)?
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().into_string().ok()?;
                if name.starts_with("checkpoint_") && name.ends_with(".json") {
                    let lamport_str = &name[11..name.len() - 5];
                    let lamport = lamport_str.parse::<u64>().ok()?;
                    Some((lamport, e.path()))
                } else {
                    None
                }
            })
            .collect();

        entries.sort_by_key(|(lamport, _)| *lamport);

        if let Some((lamport, path)) = entries.pop() {
            let data = fs::read(path)?;
            let state = serde_json::from_slice(&data)?;
            Ok(Some((state, lamport)))
        } else {
            Ok(None)
        }
    }
}
