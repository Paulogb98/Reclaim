pub mod traits;
pub mod rate_limiter;

#[cfg(target_os = "windows")]
pub mod platform {
    pub mod windows;
    pub use windows::RawDeviceReader;
}

#[cfg(target_os = "linux")]
pub mod platform {
    pub mod linux;
    pub use linux::RawDeviceReader;
}

#[cfg(target_os = "macos")]
pub mod platform {
    pub mod macos;
    pub use macos::RawDeviceReader;
}

pub use traits::{DeviceReader, DeviceInfo, validate_device_path};
pub use rate_limiter::DeviceRateLimiter;
pub use platform::RawDeviceReader;

pub fn list_devices() -> crate::errors::Result<Vec<DeviceInfo>> {
    #[cfg(target_os = "windows")]
    return platform::windows::list_devices();

    #[cfg(target_os = "linux")]
    return platform::linux::list_devices();

    #[cfg(target_os = "macos")]
    return platform::macos::list_devices();

    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        Err(crate::errors::RecoveryError::Other("Unsupported platform".to_string()))
    }
}
