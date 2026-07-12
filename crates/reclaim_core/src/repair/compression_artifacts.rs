use crate::errors::{RecoveryError, Result};
use serde::Serialize;
use std::path::Path;

const BLOCK: usize = 8;

/// Per-8x8-block high-frequency energy ratio, shared with `pixel_integrity`
/// so both analyzers agree on what "anomalous" means instead of each
/// re-deriving their own DCT pass.
pub(crate) enum BlockGrid {
    Ready { ratios: Vec<f64>, blocks_x: usize, blocks_y: usize },
    DecodeFailed(String),
    TooSmall,
}

pub(crate) fn compute_block_grid(file_path: &str) -> Result<BlockGrid> {
    let path = Path::new(file_path);
    if !path.exists() {
        return Err(RecoveryError::InvalidFile {
            reason: format!("File not found: {}", file_path),
        });
    }

    let img = match image::open(path) {
        Ok(img) => img,
        Err(e) => return Ok(BlockGrid::DecodeFailed(format!("Unable to decode image: {}", e))),
    };
    let gray = img.to_luma8();
    let (w, h) = (gray.width() as usize, gray.height() as usize);

    let blocks_x = w / BLOCK;
    let blocks_y = h / BLOCK;
    let mut ratios = Vec::with_capacity(blocks_x * blocks_y);

    for by in 0..blocks_y {
        for bx in 0..blocks_x {
            let mut block = [[0.0f64; BLOCK]; BLOCK];
            for y in 0..BLOCK {
                for x in 0..BLOCK {
                    let px = gray.get_pixel((bx * BLOCK + x) as u32, (by * BLOCK + y) as u32)[0];
                    block[y][x] = px as f64 - 128.0;
                }
            }
            let coeffs = dct_2d_8x8(&block);

            let mut total_energy = 0.0;
            let mut low_energy = 0.0;
            for v in 0..BLOCK {
                for u in 0..BLOCK {
                    let e = coeffs[v][u] * coeffs[v][u];
                    total_energy += e;
                    if u < 3 && v < 3 {
                        low_energy += e;
                    }
                }
            }

            let hf_ratio = if total_energy > 1e-6 { 1.0 - (low_energy / total_energy) } else { 0.0 };
            ratios.push(hf_ratio);
        }
    }

    if ratios.is_empty() {
        return Ok(BlockGrid::TooSmall);
    }

    Ok(BlockGrid::Ready { ratios, blocks_x, blocks_y })
}

/// Proxy for JPEG DCT-coefficient anomaly detection. True coefficient
/// analysis needs the pre-quantization/pre-IDCT data, which `jpeg-decoder`
/// does not expose. Instead this re-derives approximate coefficients by
/// running a small forward 8x8 DCT-II over the *decoded* luma blocks (the
/// same "re-DCT" trick used by several JPEG-forensics tools when raw
/// coefficients aren't accessible) and looks for blocks with anomalously
/// high high-frequency energy relative to the image's overall average.
pub struct CompressionArtifactAnalyzer;

impl CompressionArtifactAnalyzer {
    pub fn analyze_file(file_path: &str) -> Result<CompressionArtifactReport> {
        let ratios = match compute_block_grid(file_path)? {
            BlockGrid::DecodeFailed(msg) => {
                return Ok(CompressionArtifactReport {
                    file_path: file_path.to_string(),
                    mean_hf_energy_ratio: 0.0,
                    hf_energy_variance: 0.0,
                    anomalous_block_count: 0,
                    total_blocks: 0,
                    pass: false,
                    note: "Unable to decode image.".to_string(),
                    error_message: Some(msg),
                });
            }
            BlockGrid::TooSmall => {
                return Ok(CompressionArtifactReport {
                    file_path: file_path.to_string(),
                    mean_hf_energy_ratio: 0.0,
                    hf_energy_variance: 0.0,
                    anomalous_block_count: 0,
                    total_blocks: 0,
                    pass: true,
                    note: "Image too small for 8x8 block DCT analysis; skipped.".to_string(),
                    error_message: None,
                });
            }
            BlockGrid::Ready { ratios, .. } => ratios,
        };

        let n = ratios.len() as f64;
        let mean = ratios.iter().sum::<f64>() / n;
        let variance = ratios.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / n;
        let stddev = variance.sqrt();

        let anomalous_block_count = ratios.iter().filter(|r| **r > mean + 3.0 * stddev).count();
        let pass = anomalous_block_count < ((ratios.len() / 20).max(3));

        Ok(CompressionArtifactReport {
            file_path: file_path.to_string(),
            mean_hf_energy_ratio: mean,
            hf_energy_variance: variance,
            anomalous_block_count: anomalous_block_count as u32,
            total_blocks: ratios.len() as u32,
            pass,
            note: "Approximate re-DCT over decoded pixels; original pre-quantization coefficients aren't available from jpeg-decoder.".to_string(),
            error_message: None,
        })
    }
}

fn dct_1d(input: &[f64; BLOCK]) -> [f64; BLOCK] {
    let n = BLOCK as f64;
    let mut out = [0.0f64; BLOCK];
    for k in 0..BLOCK {
        let mut sum = 0.0;
        for x in 0..BLOCK {
            sum += input[x] * ((std::f64::consts::PI / n) * (x as f64 + 0.5) * k as f64).cos();
        }
        let alpha = if k == 0 { (1.0 / n).sqrt() } else { (2.0 / n).sqrt() };
        out[k] = alpha * sum;
    }
    out
}

fn dct_2d_8x8(block: &[[f64; BLOCK]; BLOCK]) -> [[f64; BLOCK]; BLOCK] {
    let mut temp = [[0.0f64; BLOCK]; BLOCK];
    for y in 0..BLOCK {
        temp[y] = dct_1d(&block[y]);
    }
    let mut out = [[0.0f64; BLOCK]; BLOCK];
    for x in 0..BLOCK {
        let col = [
            temp[0][x], temp[1][x], temp[2][x], temp[3][x],
            temp[4][x], temp[5][x], temp[6][x], temp[7][x],
        ];
        let t = dct_1d(&col);
        for y in 0..BLOCK {
            out[y][x] = t[y];
        }
    }
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct CompressionArtifactReport {
    pub file_path: String,
    pub mean_hf_energy_ratio: f64,
    pub hf_energy_variance: f64,
    pub anomalous_block_count: u32,
    pub total_blocks: u32,
    pub pass: bool,
    pub note: String,
    pub error_message: Option<String>,
}
