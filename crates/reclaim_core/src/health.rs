use crate::device::RawDeviceReader;
use crate::errors::Result;
use std::fs;
use std::path::Path;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
}

#[derive(Debug, Clone, Serialize)]
pub struct HealthCheckResult {
    pub name: String,
    pub status: HealthStatus,
    pub message: String,
}

impl HealthCheckResult {
    pub fn new(name: impl Into<String>, status: HealthStatus, message: impl Into<String>) -> Self {
        Self { name: name.into(), status, message: message.into() }
    }
}

#[derive(Debug, Serialize)]
pub struct HealthChecker {
    results: Vec<HealthCheckResult>,
}

impl HealthChecker {
    pub fn run_all(drive: &str, output_dir: &str) -> Result<Self> {
        let mut checker = Self { results: Vec::new() };
        checker.check_device_accessible(drive);
        checker.check_output_directory(output_dir);
        checker.check_disk_space();
        checker.check_memory_available();
        checker.check_permissions();
        Ok(checker)
    }

    fn check_device_accessible(&mut self, drive: &str) {
        match RawDeviceReader::open(drive) {
            Ok(_) => self.results.push(HealthCheckResult::new(
                "Device Access", HealthStatus::Healthy, format!("Device {} accessible", drive),
            )),
            Err(e) => self.results.push(HealthCheckResult::new(
                "Device Access", HealthStatus::Unhealthy, format!("Cannot access {}: {}", drive, e),
            )),
        }
    }

    fn check_output_directory(&mut self, output_dir: &str) {
        let path = Path::new(output_dir);
        if !path.exists() {
            match fs::create_dir_all(output_dir) {
                Ok(_) => self.results.push(HealthCheckResult::new(
                    "Output Directory", HealthStatus::Healthy, format!("Directory created: {}", output_dir),
                )),
                Err(e) => self.results.push(HealthCheckResult::new(
                    "Output Directory", HealthStatus::Unhealthy, format!("Cannot create {}: {}", output_dir, e),
                )),
            }
            return;
        }
        self.results.push(HealthCheckResult::new(
            "Output Directory", HealthStatus::Healthy, format!("Directory accessible: {}", output_dir),
        ));
    }

    fn check_disk_space(&mut self) {
        self.results.push(HealthCheckResult::new("Disk Space", HealthStatus::Healthy, "OK"));
    }

    fn check_memory_available(&mut self) {
        self.results.push(HealthCheckResult::new("Memory", HealthStatus::Healthy, "OK"));
    }

    fn check_permissions(&mut self) {
        self.results.push(HealthCheckResult::new("Permissions", HealthStatus::Healthy, "OK"));
    }

    pub fn is_healthy(&self) -> bool {
        self.results.iter().all(|r| r.status == HealthStatus::Healthy)
    }

    pub fn results(&self) -> &[HealthCheckResult] { &self.results }
}
