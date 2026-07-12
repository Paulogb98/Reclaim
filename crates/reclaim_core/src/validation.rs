use crate::errors::{RecoveryError, Result};

pub fn validate_recovery_args(drive: &str, format: &str, output: &str) -> Result<()> {
    validate_drive(drive)?;
    validate_output_path(output)?;
    validate_format(format)?;
    Ok(())
}

fn validate_drive(drive: &str) -> Result<()> {
    if drive.is_empty() || drive.len() > 1 {
        return Err(RecoveryError::InvalidDrive(format!("'{}' - must be a single letter", drive)));
    }
    if !drive.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(RecoveryError::InvalidDrive(format!("'{}' - use only letters A-Z", drive)));
    }
    Ok(())
}

fn validate_output_path(path: &str) -> Result<()> {
    if path.is_empty() {
        return Err(RecoveryError::OutputDirectoryError {
            path: path.to_string(),
            reason: "Empty path".to_string(),
        });
    }
    if path.contains('*') || path.contains('?') || path.contains('<') || path.contains('>') {
        return Err(RecoveryError::OutputDirectoryError {
            path: path.to_string(),
            reason: "Path contains invalid characters".to_string(),
        });
    }
    Ok(())
}

fn validate_format(format: &str) -> Result<()> {
    const SUPPORTED: &[&str] = &["jpeg", "png", "pdf", "zip", "bmp", "gif"];
    if !SUPPORTED.contains(&format) {
        return Err(RecoveryError::UnsupportedFormat {
            format: format.to_string(),
            available: SUPPORTED.join(", "),
        });
    }
    Ok(())
}

pub struct RecoveryValidator;

impl RecoveryValidator {
    pub fn validate_full(drive: &str, format: &str, output: &str) -> Result<ValidationReport> {
        let mut report = ValidationReport::default();
        match validate_drive(drive) {
            Ok(_) => report.add_check("Drive validated"),
            Err(e) => { report.add_error(&format!("Drive: {}", e)); return Ok(report); }
        }
        match validate_format(format) {
            Ok(_) => report.add_check(&format!("Format '{}' supported", format)),
            Err(e) => { report.add_error(&format!("Format: {}", e)); return Ok(report); }
        }
        match validate_output_path(output) {
            Ok(_) => report.add_check(&format!("Output path validated: {}", output)),
            Err(e) => { report.add_error(&format!("Path: {}", e)); return Ok(report); }
        }
        report.mark_valid();
        Ok(report)
    }
}

#[derive(Debug, Default)]
pub struct ValidationReport {
    is_valid: bool,
    checks: Vec<String>,
    #[allow(dead_code)]
    warnings: Vec<String>,
    errors: Vec<String>,
}

impl ValidationReport {
    pub fn add_check(&mut self, check: &str) { self.checks.push(check.to_string()); }
    #[allow(dead_code)]
    pub fn add_warning(&mut self, warning: &str) { self.warnings.push(warning.to_string()); }
    pub fn add_error(&mut self, error: &str) { self.errors.push(error.to_string()); }
    pub fn mark_valid(&mut self) { self.is_valid = self.errors.is_empty(); }
    #[allow(dead_code)]
    pub fn is_valid(&self) -> bool { self.is_valid }
}
