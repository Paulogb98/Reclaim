use crate::errors::{RecoveryError, Result};
use crate::recovery::checkpoint::RecoveryCheckpoint;
use std::fs;
use std::path::{Path, PathBuf};

pub struct CheckpointManager {
    checkpoint_dir: PathBuf,
    max_age_days: u64,
}

impl CheckpointManager {
    pub fn new(checkpoint_dir: impl AsRef<Path>) -> Result<Self> {
        let dir = checkpoint_dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir).map_err(|e| RecoveryError::CheckpointError {
            reason: format!("Failed to create checkpoint directory: {}", e),
        })?;
        Ok(Self { checkpoint_dir: dir, max_age_days: 30 })
    }

    #[allow(dead_code)]
    pub fn set_max_age_days(&mut self, days: u64) { self.max_age_days = days; }

    pub fn list_available(&self) -> Result<Vec<CheckpointInfo>> {
        let mut checkpoints = Vec::new();
        if !self.checkpoint_dir.exists() { return Ok(checkpoints); }

        for entry in fs::read_dir(&self.checkpoint_dir).map_err(|e| RecoveryError::CheckpointError {
            reason: format!("Failed to read checkpoint directory: {}", e),
        })? {
            let entry = entry.map_err(|e| RecoveryError::CheckpointError {
                reason: format!("Error iterating checkpoints: {}", e),
            })?;
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "json") {
                if let Ok(checkpoint) = RecoveryCheckpoint::load(path.to_str().unwrap()) {
                    checkpoints.push(CheckpointInfo {
                        path: path.clone(),
                        drive: checkpoint.drive,
                        format: checkpoint.format,
                        files_recovered: checkpoint.files_recovered,
                        bytes_processed: checkpoint.bytes_processed,
                        last_offset: checkpoint.last_offset,
                        timestamp: checkpoint.timestamp,
                    });
                }
            }
        }
        Ok(checkpoints)
    }

    #[allow(dead_code)]
    pub fn find_compatible(&self, drive: &str, format: &str) -> Result<Option<CheckpointInfo>> {
        let checkpoints = self.list_available()?;
        Ok(checkpoints.into_iter().find(|cp| cp.drive == drive && cp.format == format))
    }

    #[allow(dead_code)]
    pub fn remove(&self, checkpoint_path: impl AsRef<Path>) -> Result<()> {
        let path = checkpoint_path.as_ref();
        if path.exists() {
            fs::remove_file(path).map_err(|e| RecoveryError::CheckpointError {
                reason: format!("Failed to remove checkpoint: {}", e),
            })?;
        }
        Ok(())
    }

    pub fn cleanup_expired(&self) -> Result<u32> {
        let checkpoints = self.list_available()?;
        let mut removed = 0;
        let now = chrono::Utc::now();
        for cp in checkpoints {
            let age = (now - cp.timestamp).num_days();
            if age > self.max_age_days as i64 {
                if let Err(_) = fs::remove_file(&cp.path) { continue; }
                removed += 1;
            }
        }
        Ok(removed)
    }
}

#[derive(Debug, Clone)]
pub struct CheckpointInfo {
    pub path: PathBuf,
    pub drive: String,
    pub format: String,
    pub files_recovered: u32,
    pub bytes_processed: u64,
    pub last_offset: u64,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}
