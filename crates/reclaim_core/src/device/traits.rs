use std::io::{Read, Seek};
use crate::errors::{RecoveryError, Result};

#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub name: String,
    pub path: String,
    pub total_size: u64,
    pub free_size: u64,
    pub sector_size: u32,
    pub is_removable: bool,
}

impl DeviceInfo {
    #[allow(dead_code)]
    pub fn size_gb(&self) -> f64 { self.total_size as f64 / (1024.0 * 1024.0 * 1024.0) }
    #[allow(dead_code)]
    pub fn size_mb(&self) -> f64 { self.total_size as f64 / (1024.0 * 1024.0) }
}

pub trait DeviceReader: Read + Seek + Send + Sync {
    fn device_name(&self) -> &str;
    fn total_size(&self) -> Result<u64>;

    fn sector_size(&self) -> Result<u32> { Ok(512) }

    fn device_info(&self) -> Result<DeviceInfo> {
        Ok(DeviceInfo {
            name: self.device_name().to_string(),
            path: self.device_name().to_string(),
            total_size: self.total_size()?,
            free_size: 0,
            sector_size: self.sector_size()?,
            is_removable: false,
        })
    }
}

pub fn validate_device_path(device_path: &str) -> Result<()> {
    if device_path.is_empty() {
        return Err(RecoveryError::InvalidDrive("Path cannot be empty".to_string()));
    }
    if device_path.contains("..") {
        return Err(RecoveryError::PathTraversalAttempt(device_path.to_string()));
    }

    #[cfg(target_os = "windows")]
    validate_windows_path(device_path)?;

    #[cfg(target_os = "linux")]
    validate_linux_path(device_path)?;

    #[cfg(target_os = "macos")]
    validate_macos_path(device_path)?;

    Ok(())
}

#[cfg(target_os = "windows")]
fn validate_windows_path(path: &str) -> Result<()> {
    let path_upper = path.to_uppercase();
    if path_upper.len() != 1 {
        return Err(RecoveryError::InvalidDrive(format!("Invalid drive '{}': must be a single letter", path)));
    }
    if !path_upper.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(RecoveryError::InvalidDrive(format!("Invalid drive '{}': must be a letter A-Z", path)));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn validate_linux_path(path: &str) -> Result<()> {
    if !path.starts_with("/dev/") {
        return Err(RecoveryError::InvalidDrive(format!("Linux path must start with /dev/, got: {}", path)));
    }
    let device_name = &path[5..];
    if device_name.is_empty() {
        return Err(RecoveryError::InvalidDrive("Device name cannot be empty".to_string()));
    }
    if device_name.contains('/') {
        return Err(RecoveryError::PathTraversalAttempt(format!("Additional slashes detected: {}", path)));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn validate_macos_path(path: &str) -> Result<()> {
    if !path.starts_with("/dev/") {
        return Err(RecoveryError::InvalidDrive(format!("macOS path must start with /dev/, got: {}", path)));
    }
    let device_name = &path[5..];
    if device_name.is_empty() {
        return Err(RecoveryError::InvalidDrive("Device name cannot be empty".to_string()));
    }
    if device_name.contains('/') {
        return Err(RecoveryError::PathTraversalAttempt(format!("Additional slashes detected: {}", path)));
    }
    Ok(())
}
