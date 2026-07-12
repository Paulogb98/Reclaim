use crate::errors::{RecoveryError, Result};
use serde::Serialize;
use std::fs;
use std::path::Path;

pub struct EntropyAnalyzer;

impl EntropyAnalyzer {
    pub fn analyze_file(file_path: &str) -> Result<EntropyReport> {
        let path = Path::new(file_path);
        if !path.exists() {
            return Err(RecoveryError::InvalidFile {
                reason: format!("File not found: {}", file_path),
            });
        }

        let data = fs::read(file_path).map_err(|e| RecoveryError::IoError(e))?;
        Self::analyze_data(&data, file_path)
    }

    pub fn analyze_data(data: &[u8], file_path: &str) -> Result<EntropyReport> {
        let overall_entropy = Self::shannon_entropy(data);
        let block_size = Self::optimal_block_size(data.len());
        let mut blocks = Vec::new();
        let mut anomaly_count = 0;

        for (i, chunk) in data.chunks(block_size).enumerate() {
            let entropy = Self::shannon_entropy(chunk);
            let offset = i * block_size;
            let is_anomaly = Self::is_anomalous(entropy, overall_entropy, chunk);

            if is_anomaly {
                anomaly_count += 1;
            }

            blocks.push(BlockEntropy {
                offset: offset as u64,
                size: chunk.len() as u64,
                entropy,
                is_anomaly,
                block_index: i as u32,
            });
        }

        let total_blocks = blocks.len();
        let healthy_blocks = total_blocks - anomaly_count;
        let health_score = if total_blocks == 0 {
            100.0
        } else {
            (healthy_blocks as f64 / total_blocks as f64) * 100.0
        };

        let corruption_regions = Self::find_corruption_regions(&blocks);
        let pass = health_score >= 80.0;

        Ok(EntropyReport {
            file_path: file_path.to_string(),
            file_size: data.len() as u64,
            overall_entropy,
            block_size: block_size as u64,
            total_blocks: total_blocks as u32,
            anomalous_blocks: anomaly_count as u32,
            health_score,
            blocks,
            corruption_regions,
            pass,
        })
    }

    fn shannon_entropy(data: &[u8]) -> f64 {
        if data.is_empty() {
            return 0.0;
        }

        let mut frequency = [0u64; 256];
        for &byte in data {
            frequency[byte as usize] += 1;
        }

        let len = data.len() as f64;
        let mut entropy = 0.0;

        for &count in &frequency {
            if count > 0 {
                let p = count as f64 / len;
                entropy -= p * p.log2();
            }
        }

        entropy
    }

    fn optimal_block_size(file_size: usize) -> usize {
        if file_size < 4096 {
            512
        } else if file_size < 65536 {
            1024
        } else if file_size < 1048576 {
            4096
        } else {
            16384
        }
    }

    fn is_anomalous(block_entropy: f64, overall_entropy: f64, data: &[u8]) -> bool {
        if data.is_empty() {
            return true;
        }

        // Completely uniform (all same byte) — suspicious in image data
        if data.iter().all(|&b| b == data[0]) && data.len() > 64 {
            return true;
        }

        // All zeros — clear corruption indicator
        if data.iter().all(|&b| b == 0) && data.len() > 32 {
            return true;
        }

        // Entropy deviation: if block entropy is much lower than overall
        let deviation = (block_entropy - overall_entropy).abs();
        if overall_entropy > 2.0 && deviation > overall_entropy * 0.6 {
            return true;
        }

        // Extremely low entropy in a typically high-entropy file
        if overall_entropy > 5.0 && block_entropy < 1.0 {
            return true;
        }

        false
    }

    fn find_corruption_regions(blocks: &[BlockEntropy]) -> Vec<CorruptionRegion> {
        let mut regions = Vec::new();
        let mut current_start: Option<u64> = None;
        let mut current_end: u64 = 0;
        let mut current_blocks = 0u32;

        for block in blocks {
            if block.is_anomaly {
                if current_start.is_none() {
                    current_start = Some(block.offset);
                }
                current_end = block.offset + block.size;
                current_blocks += 1;
            } else if let Some(start) = current_start {
                regions.push(CorruptionRegion {
                    start_offset: start,
                    end_offset: current_end,
                    size: current_end - start,
                    block_count: current_blocks,
                });
                current_start = None;
                current_blocks = 0;
            }
        }

        if let Some(start) = current_start {
            regions.push(CorruptionRegion {
                start_offset: start,
                end_offset: current_end,
                size: current_end - start,
                block_count: current_blocks,
            });
        }

        regions
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct EntropyReport {
    pub file_path: String,
    pub file_size: u64,
    pub overall_entropy: f64,
    pub block_size: u64,
    pub total_blocks: u32,
    pub anomalous_blocks: u32,
    pub health_score: f64,
    pub blocks: Vec<BlockEntropy>,
    pub corruption_regions: Vec<CorruptionRegion>,
    /// Uniform top-level pass/fail flag (health_score >= 80) shared across
    /// every repair-diagnostic report.
    pub pass: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BlockEntropy {
    pub offset: u64,
    pub size: u64,
    pub entropy: f64,
    pub is_anomaly: bool,
    pub block_index: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct CorruptionRegion {
    pub start_offset: u64,
    pub end_offset: u64,
    pub size: u64,
    pub block_count: u32,
}
