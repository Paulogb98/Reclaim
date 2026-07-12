use thiserror::Error;
use std::io;

#[derive(Error, Debug)]
pub enum RecoveryError {
    #[error("Unsupported file format '{format}'. Available: {available}")]
    UnsupportedFormat { format: String, available: String },

    #[error("Invalid drive: {0}. Must be a single letter (e.g. C, D, E)")]
    InvalidDrive(String),

    #[error("Failed to open device '{device}' at offset {offset}: {reason}")]
    DeviceAccessError {
        device: String,
        offset: u64,
        reason: String,
    },

    #[error("Failed to create output directory '{path}': {reason}")]
    OutputDirectoryError { path: String, reason: String },

    #[error("Failed to save recovered file '{path}': {reason}")]
    FileWriteError { path: String, reason: String },

    #[error("Image decode error: {0}")]
    ImageDecodeError(String),

    #[error("Image save error: {0}")]
    ImageSaveError(String),

    #[error("Offset overflow during read: current offset = {offset}")]
    OffsetOverflow { offset: u64 },

    #[error("Invalid or corrupted file: {reason}")]
    InvalidFile { reason: String },

    #[error("Invalid or corrupted checkpoint: {reason}")]
    CheckpointError { reason: String },

    #[error("I/O error accessing device: {0}")]
    IoError(#[from] io::Error),

    #[error("Configuration error: {0}")]
    ConfigError(#[from] config::ConfigError),

    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),

    #[error("Access denied: {0}. Check permissions (run as administrator)")]
    PermissionDenied(String),

    #[error("Device not found: {0}")]
    DeviceNotFound(String),

    #[error("Insufficient disk space: {0}")]
    InsufficientSpace(String),

    #[error("Operation cancelled by user")]
    Cancelled,

    #[error("Path traversal detected: {0}")]
    PathTraversalAttempt(String),

    #[error("Rate limit exceeded: {0}")]
    RateLimitExceeded(String),

    #[error("Repair error: {0}")]
    RepairError(String),

    #[error("General error: {0}")]
    Other(String),
}

impl From<String> for RecoveryError {
    fn from(err: String) -> Self {
        RecoveryError::Other(err)
    }
}

impl RecoveryError {
    pub fn suggestion(&self) -> Option<&'static str> {
        match self {
            RecoveryError::InvalidDrive(_) => Some("Check that the drive letter exists (C, D, E, etc.)"),
            RecoveryError::DeviceAccessError { .. } => Some("Run as Administrator and verify the drive is not encrypted"),
            RecoveryError::OutputDirectoryError { .. } => Some("Check write permissions on the output directory"),
            RecoveryError::PermissionDenied(_) => Some("Run with administrator privileges"),
            RecoveryError::InsufficientSpace(_) => Some("Free up space on the destination disk"),
            RecoveryError::PathTraversalAttempt(_) => Some("Only valid devices are allowed (/dev/* or C:, D:, etc.)"),
            RecoveryError::RateLimitExceeded(_) => Some("Reduce processing speed or wait before resuming"),
            _ => None,
        }
    }

    pub fn exit_code(&self) -> i32 {
        match self {
            RecoveryError::InvalidDrive(_) => 10,
            RecoveryError::DeviceAccessError { .. } => 11,
            RecoveryError::PermissionDenied(_) => 12,
            RecoveryError::InsufficientSpace(_) => 13,
            RecoveryError::OutputDirectoryError { .. } => 14,
            RecoveryError::UnsupportedFormat { .. } => 20,
            RecoveryError::PathTraversalAttempt(_) => 21,
            RecoveryError::RateLimitExceeded(_) => 22,
            RecoveryError::Cancelled => 1,
            _ => 255,
        }
    }
}

pub type Result<T> = std::result::Result<T, RecoveryError>;
