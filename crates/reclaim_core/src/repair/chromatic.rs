use crate::errors::{RecoveryError, Result};
use serde::Serialize;
use std::path::Path;

// ── Channel-collapse thresholds ─────────────────────────────────────────────
/// Per-channel histogram entropy below this reads as a collapsed / garbage
/// channel — a healthy photographic channel spreads across many intensity bins.
const LOW_ENTROPY: f64 = 3.0;
/// A single intensity bin holding more than this fraction of a channel is the
/// other collapse signal (a channel overwritten with a near-constant value).
const DOMINANT_FRACTION: f64 = 0.4;

// ── Colour-cast thresholds ──────────────────────────────────────────────────
/// Chroma (max−min over RGB) at or below which a pixel counts as near-neutral:
/// it *should* be grey, so any consistent tint there is a genuine cast, not
/// scene colour.
const NEUTRAL_CHROMA: u8 = 24;
/// Ignore near-black / near-white pixels — they are neutral by construction and
/// only dilute the cast estimate (clipped highlights especially).
const LUMA_FLOOR: u8 = 26;
const LUMA_CEIL: u8 = 229;
/// Fraction of near-neutral pixels required before the cast estimate is trusted;
/// a heavily saturated frame simply has no reliable grey reference.
const MIN_NEUTRAL_FRACTION: f64 = 0.02;
/// Mean tint (0-255 levels) on the near-neutral set beyond which a cast is
/// flagged. Grey pixels are meant to read equal across channels, so even a few
/// levels of consistent bias is visible to the eye.
const CAST_THRESHOLD: f64 = 5.0;

/// Detects two independent chroma faults on a recovered image:
///   1. **channel collapse** — a garbage or near-constant R/G/B channel, caught
///      by low histogram entropy or an over-dominant single bin;
///   2. **colour cast** — a uniform tint over the whole frame, caught with a
///      grey-world estimate restricted to near-neutral, non-clipped pixels
///      (the robust reference: those pixels are meant to be grey, so their mean
///      bias *is* the cast).
///
/// Both are surfaced as a single `pass` flag consumed by the MCU-repair colour
/// step; the richer fields let the UI explain *what* it found. The analyzer only
/// measures — corrections (`white_balance`, `swap_rb`, …) stay user-gated.
pub struct ChromaticAnalyzer;

impl ChromaticAnalyzer {
    pub fn analyze_file(file_path: &str) -> Result<ChromaticReport> {
        let path = Path::new(file_path);
        if !path.exists() {
            return Err(RecoveryError::InvalidFile {
                reason: format!("File not found: {file_path}"),
            });
        }

        let img = match image::open(path) {
            Ok(img) => img,
            Err(e) => return Ok(ChromaticReport::decode_error(file_path, e)),
        };
        let rgb = img.to_rgb8();
        let total = u64::from(rgb.width()) * u64::from(rgb.height());

        let mut hist = [[0u64; 256]; 3];
        // Grey-world accumulators over the near-neutral, non-clipped subset.
        let mut neutral_sum = [0u64; 3];
        let mut neutral_count = 0u64;

        for px in rgb.pixels() {
            let [r, g, b] = px.0;
            hist[0][r as usize] += 1;
            hist[1][g as usize] += 1;
            hist[2][b as usize] += 1;

            let max = r.max(g).max(b);
            let min = r.min(g).min(b);
            let luma = ((u16::from(r) * 299 + u16::from(g) * 587 + u16::from(b) * 114) / 1000) as u8;
            if max - min <= NEUTRAL_CHROMA && (LUMA_FLOOR..=LUMA_CEIL).contains(&luma) {
                neutral_sum[0] += u64::from(r);
                neutral_sum[1] += u64::from(g);
                neutral_sum[2] += u64::from(b);
                neutral_count += 1;
            }
        }

        let (per_channel, anomalous_channels) = channel_stats(&hist, total);
        let collapsed = anomalous_channels.len() >= 2;

        let cast = CastInfo::estimate(&neutral_sum, neutral_count, total);

        // Fail on either a real cast or a multi-channel collapse.
        let pass = !collapsed && !cast.detected;

        Ok(ChromaticReport {
            file_path: file_path.to_string(),
            width: rgb.width(),
            height: rgb.height(),
            per_channel,
            anomalous_channels,
            cast,
            pass,
            error_message: None,
        })
    }
}

const CHANNEL_NAMES: [&str; 3] = ["R", "G", "B"];

/// Per-channel histogram entropy + dominant-bin stats, and the list of channels
/// that look collapsed.
fn channel_stats(hist: &[[u64; 256]; 3], total: u64) -> (Vec<ChannelStat>, Vec<String>) {
    let mut per_channel = Vec::with_capacity(3);
    let mut anomalous = Vec::new();
    for (name, h) in CHANNEL_NAMES.iter().zip(hist.iter()) {
        let entropy = histogram_entropy(h, total);
        let (dominant_bin, dominant_count) = h
            .iter()
            .enumerate()
            .max_by_key(|(_, count)| **count)
            .map(|(i, count)| (i as u32, *count))
            .unwrap_or((0, 0));
        let dominant_fraction = if total > 0 { dominant_count as f64 / total as f64 } else { 0.0 };
        if entropy < LOW_ENTROPY || dominant_fraction > DOMINANT_FRACTION {
            anomalous.push((*name).to_string());
        }
        per_channel.push(ChannelStat {
            channel: (*name).to_string(),
            entropy,
            dominant_bin,
            dominant_fraction,
        });
    }
    (per_channel, anomalous)
}

fn histogram_entropy(hist: &[u64; 256], total: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    let mut entropy = 0.0;
    for &count in hist.iter() {
        if count > 0 {
            let p = count as f64 / total as f64;
            entropy -= p * p.log2();
        }
    }
    entropy
}

/// Grey-world colour-cast estimate over the near-neutral pixel set.
#[derive(Debug, Clone, Serialize)]
pub struct CastInfo {
    /// Fraction of the frame that was near-neutral and usable as a grey anchor.
    pub neutral_fraction: f64,
    /// Per-channel bias (levels) of the near-neutral mean vs. its grey average.
    pub bias_r: f64,
    pub bias_g: f64,
    pub bias_b: f64,
    /// Strongest single-channel bias magnitude (0 = perfectly neutral).
    pub strength: f64,
    /// Human-readable tint direction ("blue", "warm (red)", "green", …).
    pub hue: String,
    /// True when the cast is both strong enough and backed by enough grey pixels.
    pub detected: bool,
}

impl CastInfo {
    fn estimate(neutral_sum: &[u64; 3], neutral_count: u64, total: u64) -> Self {
        let neutral_fraction = if total > 0 { neutral_count as f64 / total as f64 } else { 0.0 };
        if neutral_count == 0 {
            return CastInfo {
                neutral_fraction,
                bias_r: 0.0,
                bias_g: 0.0,
                bias_b: 0.0,
                strength: 0.0,
                hue: "none".to_string(),
                detected: false,
            };
        }
        let mean = [
            neutral_sum[0] as f64 / neutral_count as f64,
            neutral_sum[1] as f64 / neutral_count as f64,
            neutral_sum[2] as f64 / neutral_count as f64,
        ];
        let grey = (mean[0] + mean[1] + mean[2]) / 3.0;
        let bias = [mean[0] - grey, mean[1] - grey, mean[2] - grey];
        let (strongest, strength) = bias
            .iter()
            .enumerate()
            .map(|(i, b)| (i, b.abs()))
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
            .unwrap_or((0, 0.0));

        let detected = neutral_fraction >= MIN_NEUTRAL_FRACTION && strength > CAST_THRESHOLD;
        let hue = if detected { describe_cast(strongest, bias[strongest]) } else { "none" };

        CastInfo {
            neutral_fraction,
            bias_r: bias[0],
            bias_g: bias[1],
            bias_b: bias[2],
            strength,
            hue: hue.to_string(),
            detected,
        }
    }
}

/// Name the tint from its strongest-deviating channel and sign.
fn describe_cast(channel: usize, bias: f64) -> &'static str {
    match (channel, bias > 0.0) {
        (0, true) => "warm (red)",
        (0, false) => "cyan",
        (1, true) => "green",
        (1, false) => "magenta",
        (2, true) => "cool (blue)",
        (2, false) => "yellow",
        _ => "none",
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelStat {
    pub channel: String,
    pub entropy: f64,
    pub dominant_bin: u32,
    pub dominant_fraction: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChromaticReport {
    pub file_path: String,
    pub width: u32,
    pub height: u32,
    pub per_channel: Vec<ChannelStat>,
    pub anomalous_channels: Vec<String>,
    pub cast: CastInfo,
    pub pass: bool,
    pub error_message: Option<String>,
}

impl ChromaticReport {
    fn decode_error(file_path: &str, e: image::ImageError) -> Self {
        ChromaticReport {
            file_path: file_path.to_string(),
            width: 0,
            height: 0,
            per_channel: Vec::new(),
            anomalous_channels: Vec::new(),
            cast: CastInfo {
                neutral_fraction: 0.0,
                bias_r: 0.0,
                bias_g: 0.0,
                bias_b: 0.0,
                strength: 0.0,
                hue: "none".to_string(),
                detected: false,
            },
            pass: false,
            error_message: Some(format!("Unable to decode image: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn neutral_means(sum: [u64; 3], count: u64) -> CastInfo {
        CastInfo::estimate(&sum, count, count.max(1) * 4) // ~25% neutral
    }

    #[test]
    fn flat_grey_has_no_cast() {
        let c = neutral_means([12800, 12800, 12800], 100);
        assert!(!c.detected);
        assert!(c.strength < 1e-9);
    }

    #[test]
    fn blue_bias_is_flagged_cool() {
        // near-neutral pixels average ~10 levels bluer than red/green
        let c = neutral_means([12000, 12000, 13500], 100);
        assert!(c.detected);
        assert_eq!(c.hue, "cool (blue)");
    }

    #[test]
    fn tiny_bias_below_threshold_passes() {
        // 2-level bias: real scene variation, not a cast
        let c = neutral_means([12800, 12800, 13000], 100);
        assert!(!c.detected);
    }

    #[test]
    fn too_few_neutral_pixels_is_inconclusive() {
        // strong bias but the grey set is a rounding error of the frame
        let info = CastInfo::estimate(&[1200, 1200, 1500], 10, 1_000_000);
        assert!(!info.detected);
    }
}
