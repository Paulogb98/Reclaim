pub mod opencv_util;
pub mod white_balance;
pub mod contrast;
pub mod denoise;
pub mod geometry;
pub mod band_repair;
pub mod restoration;
pub mod refine;
pub mod wavelet;
pub mod pipeline;

use crate::errors::{RecoveryError, Result};
use opencv::core::Mat;
use serde_json::Value;

/// Reads a numeric param by key, falling back to `default` if the key is
/// absent or isn't a number — keeps every algorithm call site working
/// unchanged when the caller passes `{}`/`Value::Null` (smart-repair pipeline
/// always does, manual Reparo tab only sends the keys its UI exposes).
fn param_f64(params: &Value, key: &str, default: f64) -> f64 {
    params.get(key).and_then(Value::as_f64).unwrap_or(default)
}

fn param_i32(params: &Value, key: &str, default: i32) -> i32 {
    params.get(key).and_then(Value::as_i64).map(|v| v as i32).unwrap_or(default)
}

/// Every correction the manual "Reparo" tab and the smart pipeline can run,
/// keyed by a stable string id shared with the frontend
/// (`src/data/correctionAlgorithms.js` mirrors these exact ids, the same
/// contract already used for the 7 diagnostic `checkId`s). `params` carries
/// optional per-algorithm tuning knobs (see `src/data/correctionAlgorithmParams.js`);
/// the smart-repair pipeline always calls this with `Value::Null`, so every
/// knob below must default to the same value that used to be hardcoded.
pub fn apply_by_id(algorithm_id: &str, input: &Mat, params: &Value) -> Result<Mat> {
    match algorithm_id {
        "white_balance" => white_balance::apply_grayworld(input),
        "clahe" => contrast::apply_clahe_with_limit(input, param_f64(params, "clip_limit", 2.0)),
        "histogram_eq" => contrast::apply_histogram_eq(input),
        "channel_realign" => geometry::realign_channels(input),
        "swap_rb" => geometry::swap_red_blue(input),
        "band_repair" => band_repair::repair_bands(input),
        "denoise_bm3d" => denoise::apply_bm3d(input, param_f64(params, "strength", 1.0)),
        "denoise_wavelet" => wavelet::apply_wavelet_denoise(input, param_i32(params, "levels", 2)),
        "denoise_guided" => denoise::apply_guided_filter(
            input,
            param_i32(params, "radius", 8),
            param_f64(params, "eps", 100.0),
        ),
        "denoise_anisotropic" => denoise::apply_anisotropic_diffusion(input, param_i32(params, "iterations", 20)),
        "deblock" => denoise::apply_deblock(input, param_f64(params, "sigma_r", 0.4)),
        "inpaint_clipped" => restoration::inpaint_clipped_regions(input),
        "tone_map" => restoration::tone_map_clipping(input),
        "sharpen" => refine::apply_sharpen(input, param_f64(params, "amount", 0.6)),
        "super_resolution" => refine::apply_super_resolution(input),
        other => Err(RecoveryError::Other(format!("Unknown correction algorithm id: {other}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::{param_f64, param_i32};
    use serde_json::json;

    #[test]
    fn param_f64_uses_default_when_absent() {
        assert_eq!(param_f64(&json!({}), "clip_limit", 2.0), 2.0);
    }

    #[test]
    fn param_f64_uses_default_when_wrong_type() {
        assert_eq!(param_f64(&json!({"clip_limit": "high"}), "clip_limit", 2.0), 2.0);
    }

    #[test]
    fn param_f64_uses_provided_value() {
        assert_eq!(param_f64(&json!({"clip_limit": 3.5}), "clip_limit", 2.0), 3.5);
    }

    #[test]
    fn param_i32_uses_default_when_absent() {
        assert_eq!(param_i32(&json!({}), "levels", 2), 2);
    }

    #[test]
    fn param_i32_uses_provided_value() {
        assert_eq!(param_i32(&json!({"levels": 4}), "levels", 2), 4);
    }

    #[test]
    fn param_f64_handles_null_params() {
        assert_eq!(param_f64(&serde_json::Value::Null, "clip_limit", 2.0), 2.0);
    }
}
