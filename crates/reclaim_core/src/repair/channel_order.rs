use crate::errors::{RecoveryError, Result};
use serde::Serialize;
use std::path::Path;

/// Detects a probable red/blue channel swap (BGR data decoded as RGB, or the
/// reverse) in a recovered image. Correcting the swap is exact and trivial
/// (`correction::geometry::swap_red_blue`); *detecting* it from a single image
/// is inherently ambiguous, so this analyzer only ever produces a
/// **recommendation** — the caller previews both versions and the user decides.
///
/// ## Heuristic (deterministic, conservative)
///
/// Natural photographs are overwhelmingly warm-biased at the chromatic pixels:
/// skin, foliage, wood, and most artificial lighting put **red above blue**.
/// A correctly-ordered photo therefore has, among its colourful pixels where
/// green sits between the red/blue extremes (the skin/warm/sky family), a
/// majority with `R > B`. When red and blue are swapped that majority inverts
/// to `B > R`.
///
/// We measure `warm_ratio = #(R>B) / #(R>B or B>R)` over chromatic pixels and
/// flag a probable swap only when the ratio is strongly inverted **and** blue
/// genuinely dominates the mean. The bar is deliberately high: a false negative
/// costs nothing (the user can still apply the swap manually), while a false
/// positive that fired on every cool-toned photo would erode trust. Genuinely
/// cool scenes (open sky, water) can still trip it — that is why the result is
/// surfaced as a suggestion behind a before/after preview, never auto-applied.
pub struct ChannelOrderAnalyzer;

/// Ignore near-neutral pixels: with little chroma there is no R-vs-B ordering
/// signal, only sensor noise.
const CHROMA_THRESHOLD: u8 = 20;
/// Need enough colourful pixels for the ratio to mean anything.
const MIN_CHROMATIC_FRACTION: f64 = 0.05;
/// Warm bias this far below an even split reads as an inverted (swapped) image.
const SWAP_WARM_RATIO: f64 = 0.35;
/// Blue must also win the global mean by at least this margin (0-255 scale).
const SWAP_MEAN_MARGIN: f64 = 6.0;

impl ChannelOrderAnalyzer {
    pub fn analyze_file(file_path: &str) -> Result<ChannelOrderReport> {
        let path = Path::new(file_path);
        if !path.exists() {
            return Err(RecoveryError::InvalidFile {
                reason: format!("File not found: {}", file_path),
            });
        }

        let img = match image::open(path) {
            Ok(img) => img,
            Err(e) => {
                return Ok(ChannelOrderReport {
                    file_path: file_path.to_string(),
                    width: 0,
                    height: 0,
                    r_mean: 0.0,
                    g_mean: 0.0,
                    b_mean: 0.0,
                    chromatic_fraction: 0.0,
                    warm_ratio: 0.0,
                    likely_swapped: false,
                    confidence: 0.0,
                    method: METHOD.to_string(),
                    pass: false,
                    error_message: Some(format!("Unable to decode image: {}", e)),
                });
            }
        };

        let rgb = img.to_rgb8();
        let total = (rgb.width() as u64) * (rgb.height() as u64);

        let mut sum_r = 0u64;
        let mut sum_g = 0u64;
        let mut sum_b = 0u64;
        let mut chromatic = 0u64;
        let mut warm = 0u64; // R > B among the skin/warm/sky family
        let mut cool = 0u64; // B > R among that family

        for px in rgb.pixels() {
            let (r, g, b) = (px[0], px[1], px[2]);
            sum_r += r as u64;
            sum_g += g as u64;
            sum_b += b as u64;

            let max = r.max(g).max(b);
            let min = r.min(g).min(b);
            if max - min < CHROMA_THRESHOLD {
                continue; // near-neutral: no ordering signal
            }
            chromatic += 1;

            // Only weigh pixels where green is the middle value, i.e. red and
            // blue are the chromatic extremes and their ordering is meaningful.
            if g >= r.min(b) && g <= r.max(b) {
                if r > b {
                    warm += 1;
                } else if b > r {
                    cool += 1;
                }
            }
        }

        let (r_mean, g_mean, b_mean) = if total > 0 {
            (
                sum_r as f64 / total as f64,
                sum_g as f64 / total as f64,
                sum_b as f64 / total as f64,
            )
        } else {
            (0.0, 0.0, 0.0)
        };

        let chromatic_fraction = if total > 0 { chromatic as f64 / total as f64 } else { 0.0 };
        let ordered = warm + cool;
        let warm_ratio = if ordered > 0 { warm as f64 / ordered as f64 } else { 0.5 };

        let likely_swapped = chromatic_fraction >= MIN_CHROMATIC_FRACTION
            && warm_ratio < SWAP_WARM_RATIO
            && (b_mean - r_mean) > SWAP_MEAN_MARGIN;

        // Confidence blends how far the warm bias is inverted with how strongly
        // blue outweighs red in the mean; 0 when not flagged.
        let confidence = if likely_swapped {
            let ratio_term = ((SWAP_WARM_RATIO - warm_ratio) / SWAP_WARM_RATIO).clamp(0.0, 1.0);
            let mean_term = ((b_mean - r_mean) / 40.0).clamp(0.0, 1.0);
            (0.6 * ratio_term + 0.4 * mean_term).clamp(0.0, 1.0)
        } else {
            0.0
        };

        Ok(ChannelOrderReport {
            file_path: file_path.to_string(),
            width: rgb.width(),
            height: rgb.height(),
            r_mean,
            g_mean,
            b_mean,
            chromatic_fraction,
            warm_ratio,
            likely_swapped,
            confidence,
            method: METHOD.to_string(),
            // `pass` = no problem detected, matching the other analyzers'
            // convention consumed by the frontend's `!result.pass` test.
            pass: !likely_swapped,
            error_message: None,
        })
    }
}

const METHOD: &str =
    "Warm-bias prior: among chromatic pixels, a correctly-ordered photo keeps R>B in the majority; a strong B>R inversion with blue-dominant mean suggests an R/B swap.";

#[derive(Debug, Clone, Serialize)]
pub struct ChannelOrderReport {
    pub file_path: String,
    pub width: u32,
    pub height: u32,
    pub r_mean: f64,
    pub g_mean: f64,
    pub b_mean: f64,
    pub chromatic_fraction: f64,
    pub warm_ratio: f64,
    pub likely_swapped: bool,
    pub confidence: f64,
    pub method: String,
    pub pass: bool,
    pub error_message: Option<String>,
}
