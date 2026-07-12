use crate::errors::Result;
use crate::models::FileFormat;
use sha2::{Sha256, Digest};
use serde::Serialize;

pub struct FileValidator;

impl FileValidator {
    pub fn validate_file(&self, data: &[u8], format: &FileFormat) -> Result<FileValidationReport> {
        let mut report = FileValidationReport::new();

        if data.len() < format.header.len() {
            report.add_error("File too small to contain a valid header");
            return Ok(report);
        }

        if !data.starts_with(&format.header) {
            report.add_error("Invalid or corrupted header");
        } else {
            report.add_check("Valid header");
        }

        if let Some(footer) = &format.footer {
            if data.len() >= footer.len() && data[data.len() - footer.len()..] == *footer {
                report.add_check("Valid footer");
            } else {
                report.add_warning("Footer not found or incomplete");
            }
        }

        if let Some(max_size) = format.max_size {
            if data.len() as u64 > max_size {
                report.add_warning(&format!("File exceeds expected max size: {} bytes", max_size));
            }
        }

        let hash = Sha256::digest(data);
        report.hash = Some(format!("{:x}", hash));
        report.size = Some(data.len());

        match format.name.as_str() {
            "jpeg" => self.validate_jpeg(data, &mut report)?,
            "png" => self.validate_png(data, &mut report)?,
            "pdf" => self.validate_pdf(data, &mut report)?,
            _ => {}
        }

        if report.errors.is_empty() {
            report.is_valid = true;
        }

        Ok(report)
    }

    fn validate_jpeg(&self, data: &[u8], report: &mut FileValidationReport) -> Result<()> {
        let mut decoder = jpeg_decoder::Decoder::new(data);
        match decoder.decode() {
            Ok(_pixels) => {
                if let Some(info) = decoder.info() {
                    report.add_check(&format!("JPEG decoded: {}x{}", info.width, info.height));
                    report.dimensions = Some((info.width as u32, info.height as u32));
                }
            }
            Err(e) => report.add_error(&format!("Corrupted JPEG: {}", e)),
        }
        Ok(())
    }

    fn validate_png(&self, data: &[u8], report: &mut FileValidationReport) -> Result<()> {
        match image::load_from_memory_with_format(data, image::ImageFormat::Png) {
            Ok(img) => {
                report.add_check(&format!("PNG decoded: {}x{}", img.width(), img.height()));
                report.dimensions = Some((img.width(), img.height()));
            }
            Err(e) => report.add_error(&format!("Corrupted PNG: {}", e)),
        }
        Ok(())
    }

    fn validate_pdf(&self, data: &[u8], report: &mut FileValidationReport) -> Result<()> {
        if data.windows(5).any(|w| w == b"%PDF-") {
            report.add_check("PDF header marker found");
        } else {
            report.add_error("%PDF- marker not found");
        }
        if data.ends_with(b"%%EOF") || data.ends_with(b"%%EOF\n") || data.ends_with(b"%%EOF\r\n") {
            report.add_check("%%EOF marker found");
        } else {
            report.add_warning("%%EOF marker not found at end");
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct FileValidationReport {
    pub is_valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub checks: Vec<String>,
    pub hash: Option<String>,
    pub size: Option<usize>,
    pub dimensions: Option<(u32, u32)>,
}

impl FileValidationReport {
    pub fn new() -> Self {
        Self {
            is_valid: false,
            errors: Vec::new(),
            warnings: Vec::new(),
            checks: Vec::new(),
            hash: None,
            size: None,
            dimensions: None,
        }
    }

    pub fn add_error(&mut self, error: &str) { self.errors.push(error.to_string()); }
    pub fn add_warning(&mut self, warning: &str) { self.warnings.push(warning.to_string()); }
    pub fn add_check(&mut self, check: &str) { self.checks.push(check.to_string()); }
}

impl Default for FileValidationReport {
    fn default() -> Self { Self::new() }
}
