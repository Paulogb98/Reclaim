use crate::errors::{RecoveryError, Result};
use serde::Serialize;
use std::path::Path;

const BLOCK: u32 = 8;

/// Proxy for JPEG MCU/scan-block alignment. `jpeg-decoder` decodes straight
/// to pixel buffers and does not expose raw pre-IDCT MCU boundaries, so this
/// cannot be a bit-exact MCU check. Instead it measures how much sharper the
/// pixel discontinuity is *across* 8x8 block edges than *within* blocks — a
/// correctly reconstructed JPEG blends block edges smoothly, while
/// MCU/scan desync leaves a visible "grid" at block boundaries.
pub struct StructuralAnalyzer;

impl StructuralAnalyzer {
    pub fn analyze_file(file_path: &str) -> Result<StructuralReport> {
        let path = Path::new(file_path);
        if !path.exists() {
            return Err(RecoveryError::InvalidFile {
                reason: format!("File not found: {}", file_path),
            });
        }

        let img = match image::open(path) {
            Ok(img) => img,
            Err(e) => {
                return Ok(StructuralReport {
                    file_path: file_path.to_string(),
                    boundary_discontinuity_ratio: 0.0,
                    block_size: BLOCK,
                    pass: false,
                    note: "Unable to decode image.".to_string(),
                    error_message: Some(format!("Unable to decode image: {}", e)),
                });
            }
        };
        let gray = img.to_luma8();
        let (w, h) = (gray.width(), gray.height());

        if w < 16 || h < 16 {
            return Ok(StructuralReport {
                file_path: file_path.to_string(),
                boundary_discontinuity_ratio: 1.0,
                block_size: BLOCK,
                pass: true,
                note: "Image too small for block-boundary analysis; skipped.".to_string(),
                error_message: None,
            });
        }

        let get = |x: u32, y: u32| gray.get_pixel(x, y)[0] as i32;

        let mut boundary_sum = 0i64;
        let mut boundary_count = 0i64;
        let mut interior_sum = 0i64;
        let mut interior_count = 0i64;

        for y in 0..h {
            for x in 1..w {
                let delta = (get(x, y) - get(x - 1, y)).abs() as i64;
                if x % BLOCK == 0 {
                    boundary_sum += delta;
                    boundary_count += 1;
                } else {
                    interior_sum += delta;
                    interior_count += 1;
                }
            }
        }
        for x in 0..w {
            for y in 1..h {
                let delta = (get(x, y) - get(x, y - 1)).abs() as i64;
                if y % BLOCK == 0 {
                    boundary_sum += delta;
                    boundary_count += 1;
                } else {
                    interior_sum += delta;
                    interior_count += 1;
                }
            }
        }

        let boundary_mean = if boundary_count > 0 { boundary_sum as f64 / boundary_count as f64 } else { 0.0 };
        let interior_mean = if interior_count > 0 { interior_sum as f64 / interior_count as f64 } else { 0.0 };
        let ratio = if interior_mean > 0.01 { boundary_mean / interior_mean } else { 1.0 };

        let pass = ratio <= 2.5;

        Ok(StructuralReport {
            file_path: file_path.to_string(),
            boundary_discontinuity_ratio: ratio,
            block_size: BLOCK,
            pass,
            note: "Proxy metric over decoded pixels (8x8 block-edge discontinuity vs. interior); not a bit-exact MCU/coefficient inspection.".to_string(),
            error_message: None,
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct StructuralReport {
    pub file_path: String,
    pub boundary_discontinuity_ratio: f64,
    pub block_size: u32,
    pub pass: bool,
    pub note: String,
    pub error_message: Option<String>,
}
