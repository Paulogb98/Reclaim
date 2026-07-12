use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use chrono::{DateTime, Utc};
use crate::errors::{RecoveryError, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryCheckpoint {
    pub version: String,
    pub last_offset: u64,
    pub files_recovered: u32,
    pub bytes_processed: u64,
    pub timestamp: DateTime<Utc>,
    pub drive: String,
    pub format: String,
    pub output_dir: String,
}

impl RecoveryCheckpoint {
    pub fn new(
        last_offset: u64,
        files_recovered: u32,
        bytes_processed: u64,
        drive: String,
        format: String,
        output_dir: String,
    ) -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_string(),
            last_offset,
            files_recovered,
            bytes_processed,
            timestamp: Utc::now(),
            drive,
            format,
            output_dir,
        }
    }

    pub fn save(&self, path: &str) -> Result<()> {
        if let Some(parent) = Path::new(path).parent() {
            fs::create_dir_all(parent).map_err(|e| RecoveryError::CheckpointError {
                reason: format!("Failed to create directory: {}", e),
            })?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json).map_err(|e| RecoveryError::CheckpointError {
            reason: format!("Failed to write file: {}", e),
        })?;
        Ok(())
    }

    pub fn load(path: &str) -> Result<Self> {
        let json = fs::read_to_string(path).map_err(|e| RecoveryError::CheckpointError {
            reason: format!("Failed to read file: {}", e),
        })?;
        let checkpoint: Self = serde_json::from_str(&json)?;
        Ok(checkpoint)
    }

    #[allow(dead_code)]
    pub fn exists(path: &str) -> bool { Path::new(path).exists() }

    pub fn default_path(drive: &str, format: &str) -> String {
        format!("./checkpoints/checkpoint_{}_{}.json", drive, format)
    }

    pub fn is_compatible(&self, drive: &str, format: &str) -> bool {
        self.drive == drive && self.format == format
    }
}
