use crate::errors::Result;
use crate::repair::compression_artifacts::{compute_block_grid, BlockGrid};
use serde::Serialize;

/// Catches corruption that `compression_artifacts` measures but its
/// pass/fail threshold misses: a genuinely corrupted region only needs to be
/// a few percent of the frame to blend under a *global* "< 5% of blocks are
/// 3-sigma outliers" bar, especially once a structural-repair pass has
/// re-encoded the file through OpenCV/libjpeg — which applies its own error
/// concealment, so a visibly-still-broken photo can diagnose as fully
/// healthy on every one of the 7 checks.
///
/// The discriminator this adds is spatial clustering, not a stricter global
/// count. Real corruption (dropped/garbage MCUs, colour-band artifacts)
/// concentrates in a handful of contiguous horizontal bands; naturally
/// busy photo content (hair, fabric, foliage) produces high-frequency
/// outlier blocks too, but scattered across however much of the frame that
/// content occupies, not piled into a couple of narrow bands. So instead of
/// one global outlier-fraction, this buckets blocks into row-bands and
/// flags any band whose *local* outlier density is a large, isolated spike
/// relative to the image's other bands.
pub struct PixelIntegrityAnalyzer;

const BAND_BLOCK_ROWS: usize = 4; // 4 * 8px blocks = 32px-tall bands
const MIN_BANDS: usize = 8; // below this, band statistics are too noisy to trust
const GLOBAL_JUMP_K: f64 = 6.0;
const LOCAL_JUMP_K: f64 = 6.0;
const MIN_ABS_FRACTION: f64 = 0.15; // a band must itself be >=15% anomalous blocks to count

impl PixelIntegrityAnalyzer {
    pub fn analyze_file(file_path: &str) -> Result<PixelIntegrityReport> {
        let (ratios, blocks_x, blocks_y) = match compute_block_grid(file_path)? {
            BlockGrid::DecodeFailed(msg) => {
                return Ok(PixelIntegrityReport {
                    file_path: file_path.to_string(),
                    corrupted_band_count: 0,
                    total_bands: 0,
                    max_band_anomaly_fraction: 0.0,
                    median_band_anomaly_fraction: 0.0,
                    pass: false,
                    note: "Unable to decode image.".to_string(),
                    error_message: Some(msg),
                });
            }
            BlockGrid::TooSmall => {
                return Ok(PixelIntegrityReport {
                    file_path: file_path.to_string(),
                    corrupted_band_count: 0,
                    total_bands: 0,
                    max_band_anomaly_fraction: 0.0,
                    median_band_anomaly_fraction: 0.0,
                    pass: true,
                    note: "Image too small for band-clustering analysis; skipped.".to_string(),
                    error_message: None,
                });
            }
            BlockGrid::Ready { ratios, blocks_x, blocks_y } => (ratios, blocks_x, blocks_y),
        };

        // A robust (median + MAD) threshold rather than mean + 3*stddev: a
        // contiguous corrupted cluster large enough to matter (a real band
        // spans several percent of the frame) drags the mean and stddev
        // toward itself, which can hide the very outliers it's made of.
        // Median/MAD have a much higher breakdown point, so the cluster
        // has to be a much larger share of the image before it can pull its
        // own detection threshold up to escape flagging.
        let mut sorted_ratios = ratios.clone();
        sorted_ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let global_median = percentile(&sorted_ratios, 0.5);
        let global_mad = {
            let mut dev: Vec<f64> = sorted_ratios.iter().map(|v| (v - global_median).abs()).collect();
            dev.sort_by(|a, b| a.partial_cmp(b).unwrap());
            percentile(&dev, 0.5).max(1e-4)
        };
        let global_threshold = global_median + GLOBAL_JUMP_K * global_mad;
        let is_anomalous = |r: f64| r > global_threshold;

        let total_bands = blocks_y.div_ceil(BAND_BLOCK_ROWS);
        if total_bands < MIN_BANDS {
            return Ok(PixelIntegrityReport {
                file_path: file_path.to_string(),
                corrupted_band_count: 0,
                total_bands: total_bands as u32,
                max_band_anomaly_fraction: 0.0,
                median_band_anomaly_fraction: 0.0,
                pass: true,
                note: "Image too short for reliable band-clustering statistics; skipped.".to_string(),
                error_message: None,
            });
        }

        let mut band_fraction = vec![0.0f64; total_bands];
        for band in 0..total_bands {
            let by_start = band * BAND_BLOCK_ROWS;
            let by_end = (by_start + BAND_BLOCK_ROWS).min(blocks_y);
            let mut anomalous = 0usize;
            let mut total = 0usize;
            for by in by_start..by_end {
                for bx in 0..blocks_x {
                    total += 1;
                    if is_anomalous(ratios[by * blocks_x + bx]) {
                        anomalous += 1;
                    }
                }
            }
            band_fraction[band] = if total > 0 { anomalous as f64 / total as f64 } else { 0.0 };
        }

        let mut sorted = band_fraction.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = percentile(&sorted, 0.5);
        let mad = {
            let mut dev: Vec<f64> = sorted.iter().map(|v| (v - median).abs()).collect();
            dev.sort_by(|a, b| a.partial_cmp(b).unwrap());
            percentile(&dev, 0.5).max(0.01)
        };
        let threshold = median + LOCAL_JUMP_K * mad;

        let mut corrupted_band_count = 0u32;
        let mut max_band_anomaly_fraction = 0.0f64;
        for &f in &band_fraction {
            if f > max_band_anomaly_fraction {
                max_band_anomaly_fraction = f;
            }
            if f > threshold && f > MIN_ABS_FRACTION {
                corrupted_band_count += 1;
            }
        }

        Ok(PixelIntegrityReport {
            file_path: file_path.to_string(),
            corrupted_band_count,
            total_bands: total_bands as u32,
            max_band_anomaly_fraction,
            median_band_anomaly_fraction: median,
            pass: corrupted_band_count == 0,
            note: "Flags horizontal bands where high-frequency-block anomalies cluster far above the image's other bands — real corruption piles into a few contiguous bands, natural busy content (hair, fabric) scatters across however much of the frame it occupies.".to_string(),
            error_message: None,
        })
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

#[derive(Debug, Clone, Serialize)]
pub struct PixelIntegrityReport {
    pub file_path: String,
    pub corrupted_band_count: u32,
    pub total_bands: u32,
    pub max_band_anomaly_fraction: f64,
    pub median_band_anomaly_fraction: f64,
    pub pass: bool,
    pub note: String,
    pub error_message: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Luma};

    fn write_gray(path: &str, pixels: impl Fn(u32, u32) -> u8, w: u32, h: u32) {
        let img: ImageBuffer<Luma<u8>, Vec<u8>> = ImageBuffer::from_fn(w, h, |x, y| Luma([pixels(x, y)]));
        img.save(path).unwrap();
    }

    // Deterministic "noisy" texture: high-frequency but smoothly varying
    // across the image, standing in for naturally busy photo content
    // (hair, fabric) rather than a synced block of real random corruption.
    fn scattered_texture(x: u32, y: u32) -> u8 {
        let v = ((x as f64 * 0.9).sin() * 60.0) + ((y as f64 * 1.7).sin() * 60.0) + ((x ^ y) % 37) as f64;
        (128.0 + v).clamp(0.0, 255.0) as u8
    }

    #[test]
    fn scattered_high_frequency_content_passes() {
        let path = std::env::temp_dir().join("pixel_integrity_scattered.png");
        let path = path.to_str().unwrap();
        write_gray(path, scattered_texture, 256, 256);
        let report = PixelIntegrityAnalyzer::analyze_file(path).unwrap();
        assert!(report.pass, "scattered high-frequency texture shouldn't read as a corruption cluster: {:?}", report);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn clustered_noise_band_is_flagged() {
        let path = std::env::temp_dir().join("pixel_integrity_cluster.png");
        let path = path.to_str().unwrap();
        // Rows 96..128 are checkerboard noise (the corrupted-MCU signature);
        // everywhere else is a smooth low-frequency gradient.
        write_gray(
            path,
            |x, y| {
                if (96..128).contains(&y) {
                    if (x / 2 + y / 2) % 2 == 0 { 20 } else { 235 }
                } else {
                    ((x + y) % 256) as u8
                }
            },
            256,
            256,
        );
        let report = PixelIntegrityAnalyzer::analyze_file(path).unwrap();
        assert!(!report.pass, "a checkerboard noise band should be flagged as clustered corruption: {:?}", report);
        assert!(report.corrupted_band_count >= 1);
        let _ = std::fs::remove_file(path);
    }
}
