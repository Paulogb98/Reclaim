use crate::errors::{RecoveryError, Result};
use crate::formats_cache::get_cached_registry;
use crate::recovery::validator::FileValidator;
use sha2::{Sha256, Digest};
use serde::Serialize;
use std::fs;
use std::path::Path;

pub struct IntegrityChecker;

impl IntegrityChecker {
    pub fn check_file(file_path: &str) -> Result<IntegrityReport> {
        let path = Path::new(file_path);
        if !path.exists() {
            return Err(RecoveryError::InvalidFile {
                reason: format!("File not found: {}", file_path),
            });
        }

        let data = fs::read(file_path).map_err(|e| RecoveryError::IoError(e))?;
        let mut report = IntegrityReport::new(file_path.to_string());

        report.file_size = data.len() as u64;
        let hash = Sha256::digest(&data);
        report.sha256 = format!("{:x}", hash);

        let registry = get_cached_registry();
        if let Some(format) = registry.detect_format(&data) {
            report.detected_format = Some(format.name.clone());
            report.detected_extension = Some(format.extension.clone());

            let has_valid_header = data.starts_with(&format.header);
            report.header_valid = has_valid_header;

            if let Some(footer) = &format.footer {
                if data.len() >= footer.len() {
                    report.footer_valid = data[data.len() - footer.len()..] == *footer;
                    if !report.footer_valid {
                        report.footer_present = data.windows(footer.len())
                            .any(|w| w == footer.as_slice());
                    } else {
                        report.footer_present = true;
                    }
                }
            } else {
                report.footer_valid = true;
                report.footer_present = true;
            }

            let validator = FileValidator;
            match validator.validate_file(&data, &format) {
                Ok(validation) => {
                    report.structure_valid = validation.is_valid;
                    report.validation_errors = validation.errors;
                    report.validation_warnings = validation.warnings;
                    report.validation_checks = validation.checks;
                    report.dimensions = validation.dimensions;
                }
                Err(e) => {
                    report.structure_valid = false;
                    report.validation_errors.push(format!("Validation failed: {}", e));
                }
            }

            report.is_valid = report.header_valid && report.footer_valid && report.structure_valid;

            if !report.is_valid && report.header_valid {
                report.status = IntegrityStatus::PartiallyDamaged;
                report.repairable = true;
            } else if !report.is_valid {
                report.status = IntegrityStatus::Corrupted;
                report.repairable = report.header_valid;
            } else {
                report.status = IntegrityStatus::Healthy;
            }
        } else {
            report.status = IntegrityStatus::UnknownFormat;
            report.is_valid = false;
            report.validation_errors.push("Unable to detect file format from header".to_string());
        }

        report.pass = report.is_valid;
        Ok(report)
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub enum IntegrityStatus {
    Healthy,
    PartiallyDamaged,
    Corrupted,
    UnknownFormat,
}

#[derive(Debug, Clone, Serialize)]
pub struct IntegrityReport {
    pub file_path: String,
    pub file_size: u64,
    pub sha256: String,
    pub detected_format: Option<String>,
    pub detected_extension: Option<String>,
    pub header_valid: bool,
    pub footer_valid: bool,
    pub footer_present: bool,
    pub structure_valid: bool,
    pub is_valid: bool,
    pub repairable: bool,
    pub status: IntegrityStatus,
    pub dimensions: Option<(u32, u32)>,
    pub validation_errors: Vec<String>,
    pub validation_warnings: Vec<String>,
    pub validation_checks: Vec<String>,
    /// Uniform top-level pass/fail flag (mirrors `is_valid`) shared across
    /// every repair-diagnostic report so callers can read one field regardless
    /// of which of the 7 checks produced it.
    pub pass: bool,
}

impl IntegrityReport {
    fn new(file_path: String) -> Self {
        Self {
            file_path,
            file_size: 0,
            sha256: String::new(),
            detected_format: None,
            detected_extension: None,
            header_valid: false,
            footer_valid: false,
            footer_present: false,
            structure_valid: false,
            is_valid: false,
            repairable: false,
            status: IntegrityStatus::UnknownFormat,
            dimensions: None,
            validation_errors: Vec::new(),
            validation_warnings: Vec::new(),
            validation_checks: Vec::new(),
            pass: false,
        }
    }
}
