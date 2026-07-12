use crate::errors::{RecoveryError, Result};
use std::path::Path;
use serde::Serialize;

#[derive(Debug)]
pub struct SecurityContext {
    drive: String,
    output_dir: String,
    #[allow(dead_code)]
    dry_run: bool,
}

impl SecurityContext {
    pub fn new(drive: impl Into<String>, output_dir: impl Into<String>, dry_run: bool) -> Self {
        Self { drive: drive.into(), output_dir: output_dir.into(), dry_run }
    }

    pub fn validate_all(&self) -> Result<SecurityReport> {
        let mut report = SecurityReport::new();
        self.validate_drive(&mut report)?;
        self.validate_output_directory(&mut report)?;
        report.mark_valid();
        Ok(report)
    }

    fn validate_drive(&self, report: &mut SecurityReport) -> Result<()> {
        crate::device::validate_device_path(&self.drive)?;
        report.add_check("Drive", "Path validated against traversal");
        Ok(())
    }

    fn validate_output_directory(&self, report: &mut SecurityReport) -> Result<()> {
        if self.output_dir.contains("..") {
            return Err(RecoveryError::PathTraversalAttempt(self.output_dir.clone()));
        }
        let path = Path::new(&self.output_dir);
        if path.exists() && !path.is_dir() {
            return Err(RecoveryError::OutputDirectoryError {
                path: self.output_dir.clone(),
                reason: "Path exists but is not a directory".to_string(),
            });
        }
        report.add_check("Output Dir", "Output directory validated");
        Ok(())
    }
}

#[derive(Debug, Default, Serialize)]
pub struct SecurityReport {
    valid: bool,
    checks: Vec<(String, String)>,
    warnings: Vec<String>,
    errors: Vec<String>,
}

impl SecurityReport {
    pub fn new() -> Self { Self::default() }
    pub fn add_check(&mut self, category: &str, message: &str) {
        self.checks.push((category.to_string(), message.to_string()));
    }
    #[allow(dead_code)]
    pub fn add_warning(&mut self, _category: &str, message: impl Into<String>) {
        self.warnings.push(message.into());
    }
    pub fn mark_valid(&mut self) { self.valid = self.errors.is_empty(); }
    pub fn is_valid(&self) -> bool { self.valid }
}
