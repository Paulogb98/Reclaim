use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::io::{FromRawHandle, RawHandle};
use windows::{
    core::PCWSTR,
    Win32::Foundation::HANDLE,
    Win32::Storage::FileSystem::{
        CreateFileW, FILE_GENERIC_READ, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        GetDiskFreeSpaceExW, GetDriveTypeW,
    },
};

// windows-rs 0.52 doesn't expose the DRIVE_* GetDriveTypeW result constants;
// this is the well-known WinAPI value for "removable drive" (USB/SD/floppy).
const DRIVE_REMOVABLE: u32 = 2;
use crate::errors::{RecoveryError, Result};
use crate::device::traits::{DeviceReader, DeviceInfo};

pub struct RawDeviceReader {
    file: File,
    device_path: String,
}

impl RawDeviceReader {
    pub fn open(drive_letter: &str) -> Result<Self> {
        let device_path = format!(r"\\.\{}:", drive_letter);
        let file = Self::create_device_handle(&device_path)?;
        Ok(Self { file, device_path })
    }

    fn create_device_handle(device_path: &str) -> Result<File> {
        let path_utf16: Vec<u16> = device_path
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        let handle: HANDLE = unsafe {
            CreateFileW(
                PCWSTR(path_utf16.as_ptr()),
                FILE_GENERIC_READ.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                None,
            ).map_err(|e| RecoveryError::DeviceAccessError {
                device: device_path.to_string(),
                offset: 0,
                reason: format!("{}. Check permissions (admin).", e),
            })?
        };

        if handle.is_invalid() {
            return Err(RecoveryError::DeviceAccessError {
                device: device_path.to_string(),
                offset: 0,
                reason: "Invalid handle returned".to_string(),
            });
        }

        let file = unsafe { File::from_raw_handle(handle.0 as RawHandle) };
        Ok(file)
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

fn root_path_utf16(root: &str) -> Vec<u16> {
    root.encode_utf16().chain(std::iter::once(0)).collect()
}

fn drive_space(root_utf16: &[u16]) -> (u64, u64) {
    let mut total_bytes: u64 = 0;
    let mut total_free_bytes: u64 = 0;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(root_utf16.as_ptr()),
            None,
            Some(&mut total_bytes),
            Some(&mut total_free_bytes),
        )
    };
    if ok.is_ok() { (total_bytes, total_free_bytes) } else { (0, 0) }
}

fn drive_is_removable(root_utf16: &[u16]) -> bool {
    unsafe { GetDriveTypeW(PCWSTR(root_utf16.as_ptr())) == DRIVE_REMOVABLE }
}

pub fn list_devices() -> Result<Vec<DeviceInfo>> {
    let mut devices = Vec::new();
    for letter in b'A'..=b'Z' {
        let drive = format!("{}:", letter as char);
        let root = format!("{}\\", drive);
        let path = std::path::Path::new(&root);
        if path.exists() {
            let root_utf16 = root_path_utf16(&root);
            let (total_size, free_size) = drive_space(&root_utf16);
            devices.push(DeviceInfo {
                name: drive.clone(),
                path: format!(r"\\.\{}", drive),
                total_size,
                free_size,
                sector_size: 512,
                is_removable: drive_is_removable(&root_utf16),
            });
        }
    }
    Ok(devices)
}
