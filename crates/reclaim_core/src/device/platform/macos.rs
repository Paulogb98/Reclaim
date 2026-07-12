use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use crate::errors::{RecoveryError, Result};
use crate::device::traits::{DeviceReader, DeviceInfo};

pub struct RawDeviceReader {
    file: File,
    device_path: String,
}

impl RawDeviceReader {
    pub fn open(device_path: &str) -> Result<Self> {
        let path = if device_path.starts_with("/dev/") {
            device_path.to_string()
        } else {
            format!("/dev/{}", device_path)
        };

        let file = File::open(&path).map_err(|e| RecoveryError::DeviceAccessError {
            device: path.clone(),
            offset: 0,
            reason: format!("{}. Check permissions (sudo).", e),
        })?;

        Ok(Self { file, device_path: path })
    }
}

impl Read for RawDeviceReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> { self.file.read(buf) }
}

impl Seek for RawDeviceReader {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> { self.file.seek(pos) }
}

impl DeviceReader for RawDeviceReader {
    fn device_name(&self) -> &str { &self.device_path }

    fn total_size(&self) -> Result<u64> {
        match self.file.metadata() {
            Ok(metadata) => Ok(metadata.len()),
            Err(_) => Ok(u64::MAX),
        }
    }
}

pub fn list_devices() -> Result<Vec<DeviceInfo>> {
    let mut devices = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/dev") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("disk") || name.starts_with("rdisk") {
                devices.push(DeviceInfo {
                    name: name.clone(),
                    path: format!("/dev/{}", name),
                    total_size: 0,
                    free_size: 0,
                    sector_size: 512,
                    is_removable: false,
                });
            }
        }
    }
    Ok(devices)
}
