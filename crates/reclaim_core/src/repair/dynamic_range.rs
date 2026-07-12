use crate::errors::{RecoveryError, Result};
use serde::Serialize;
use std::path::Path;

pub struct DynamicRangeAnalyzer;

impl DynamicRangeAnalyzer {
    pub fn analyze_file(file_path: &str) -> Result<DynamicRangeReport> {
        let path = Path::new(file_path);
        if !path.exists() {
            return Err(RecoveryError::InvalidFile {
                reason: format!("File not found: {}", file_path),
            });
        }

        let img = match image::open(path) {
            Ok(img) => img,
            Err(e) => {
                return Ok(DynamicRangeReport {
                    file_path: file_path.to_string(),
                    min_luma: 0,
                    max_luma: 0,
                    mean_luma: 0.0,
                    clipped_low_pct: 0.0,
                    clipped_high_pct: 0.0,
                    range: 0,
                    pass: false,
                    error_message: Some(format!("Unable to decode image: {}", e)),
                });
            }
        };
        let rgb = img.to_rgb8();
        let total = (rgb.width() as u64) * (rgb.height() as u64);

        let mut min_luma = 255u8;
        let mut max_luma = 0u8;
        let mut sum: u64 = 0;
        let mut clipped_low: u64 = 0;
        let mut clipped_high: u64 = 0;

        for px in rgb.pixels() {
            let luma = (0.299 * px[0] as f64 + 0.587 * px[1] as f64 + 0.114 * px[2] as f64).round() as u8;
            min_luma = min_luma.min(luma);
            max_luma = max_luma.max(luma);
            sum += luma as u64;
            if luma < 2 { clipped_low += 1; }
            if luma > 253 { clipped_high += 1; }
        }

        let mean_luma = if total > 0 { sum as f64 / total as f64 } else { 0.0 };
        let clipped_low_pct = if total > 0 { clipped_low as f64 / total as f64 * 100.0 } else { 0.0 };
        let clipped_high_pct = if total > 0 { clipped_high as f64 / total as f64 * 100.0 } else { 0.0 };
        let range = max_luma as i32 - min_luma as i32;

        let pass = clipped_low_pct < 5.0 && clipped_high_pct < 5.0 && range >= 40;

        Ok(DynamicRangeReport {
            file_path: file_path.to_string(),
            min_luma,
            max_luma,
            mean_luma,
            clipped_low_pct,
            clipped_high_pct,
            range,
            pass,
            error_message: None,
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DynamicRangeReport {
    pub file_path: String,
    pub min_luma: u8,
    pub max_luma: u8,
    pub mean_luma: f64,
    pub clipped_low_pct: f64,
    pub clipped_high_pct: f64,
    pub range: i32,
    pub pass: bool,
    pub error_message: Option<String>,
}
