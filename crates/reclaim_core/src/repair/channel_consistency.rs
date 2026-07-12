use crate::correction::opencv_util;
use crate::errors::{RecoveryError, Result};
use serde::Serialize;
use std::path::Path;

/// Shift magnitude (pixels) beyond which we consider a channel pair
/// genuinely misaligned ("ghosting"), as opposed to sub-pixel jitter that
/// phase correlation always reports some tiny non-zero value for.
const SHIFT_THRESHOLD_PX: f64 = 0.75;

pub struct ChannelConsistencyAnalyzer;

impl ChannelConsistencyAnalyzer {
    pub fn analyze_file(file_path: &str) -> Result<ChannelConsistencyReport> {
        let path = Path::new(file_path);
        if !path.exists() {
            return Err(RecoveryError::InvalidFile {
                reason: format!("File not found: {}", file_path),
            });
        }

        let img = match image::open(path) {
            Ok(img) => img,
            Err(e) => {
                return Ok(ChannelConsistencyReport {
                    file_path: file_path.to_string(),
                    corr_rg: 0.0,
                    corr_rb: 0.0,
                    corr_gb: 0.0,
                    shift_rg: Shift::default(),
                    shift_rb: Shift::default(),
                    shift_gb: Shift::default(),
                    weakest_pair: String::new(),
                    pass: false,
                    error_message: Some(format!("Unable to decode image: {}", e)),
                });
            }
        };
        let rgb = img.to_rgb8();
        let n = (rgb.width() as u64 * rgb.height() as u64) as f64;

        let mut sum_r = 0.0f64;
        let mut sum_g = 0.0f64;
        let mut sum_b = 0.0f64;
        let mut sum_rr = 0.0f64;
        let mut sum_gg = 0.0f64;
        let mut sum_bb = 0.0f64;
        let mut sum_rg = 0.0f64;
        let mut sum_rb = 0.0f64;
        let mut sum_gb = 0.0f64;

        for px in rgb.pixels() {
            let (r, g, b) = (px[0] as f64, px[1] as f64, px[2] as f64);
            sum_r += r;
            sum_g += g;
            sum_b += b;
            sum_rr += r * r;
            sum_gg += g * g;
            sum_bb += b * b;
            sum_rg += r * g;
            sum_rb += r * b;
            sum_gb += g * b;
        }

        let pearson = |sum_x: f64, sum_y: f64, sum_xx: f64, sum_yy: f64, sum_xy: f64| -> f64 {
            if n < 2.0 {
                return 1.0;
            }
            let cov = sum_xy / n - (sum_x / n) * (sum_y / n);
            let var_x = sum_xx / n - (sum_x / n).powi(2);
            let var_y = sum_yy / n - (sum_y / n).powi(2);
            let denom = (var_x * var_y).sqrt();
            if denom < 1e-9 { 1.0 } else { (cov / denom).clamp(-1.0, 1.0) }
        };

        let corr_rg = pearson(sum_r, sum_g, sum_rr, sum_gg, sum_rg);
        let corr_rb = pearson(sum_r, sum_b, sum_rr, sum_bb, sum_rb);
        let corr_gb = pearson(sum_g, sum_b, sum_gg, sum_bb, sum_gb);

        // Correlation alone doesn't catch real "ghosting" (a channel shifted
        // a few pixels can still correlate reasonably well); phase
        // correlation gives the actual estimated translational shift.
        let (shift_rg, shift_rb, shift_gb) = match Self::estimate_shifts(&rgb) {
            Ok(shifts) => shifts,
            Err(_) => (Shift::default(), Shift::default(), Shift::default()),
        };

        let pairs = [
            ("R-G", corr_rg, shift_rg.magnitude()),
            ("R-B", corr_rb, shift_rb.magnitude()),
            ("G-B", corr_gb, shift_gb.magnitude()),
        ];
        let weakest_pair = pairs
            .iter()
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
            .map(|(name, _, _)| name.to_string())
            .unwrap_or_default();

        let pass = pairs.iter().all(|(_, corr, shift)| *corr >= 0.5 && *shift < SHIFT_THRESHOLD_PX);

        Ok(ChannelConsistencyReport {
            file_path: file_path.to_string(),
            corr_rg,
            corr_rb,
            corr_gb,
            shift_rg,
            shift_rb,
            shift_gb,
            weakest_pair,
            pass,
            error_message: None,
        })
    }

    fn estimate_shifts(rgb: &image::RgbImage) -> Result<(Shift, Shift, Shift)> {
        let r = opencv_util::channel_plane_f32(rgb, 0)?;
        let g = opencv_util::channel_plane_f32(rgb, 1)?;
        let b = opencv_util::channel_plane_f32(rgb, 2)?;

        let (dx_rg, dy_rg) = opencv_util::estimate_shift(&r, &g)?;
        let (dx_rb, dy_rb) = opencv_util::estimate_shift(&r, &b)?;
        let (dx_gb, dy_gb) = opencv_util::estimate_shift(&g, &b)?;

        Ok((
            Shift { dx: dx_rg, dy: dy_rg },
            Shift { dx: dx_rb, dy: dy_rb },
            Shift { dx: dx_gb, dy: dy_gb },
        ))
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Shift {
    pub dx: f64,
    pub dy: f64,
}

impl Shift {
    pub fn magnitude(&self) -> f64 {
        (self.dx * self.dx + self.dy * self.dy).sqrt()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelConsistencyReport {
    pub file_path: String,
    pub corr_rg: f64,
    pub corr_rb: f64,
    pub corr_gb: f64,
    pub shift_rg: Shift,
    pub shift_rb: Shift,
    pub shift_gb: Shift,
    pub weakest_pair: String,
    pub pass: bool,
    pub error_message: Option<String>,
}
