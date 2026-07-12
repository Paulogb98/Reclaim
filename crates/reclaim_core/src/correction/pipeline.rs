// Smart repair pipeline: runs the full 7-check diagnosis, decides which
// corrections are actually relevant, applies only those (in a fixed
// Structure -> Geometry -> Noise/Artifacts -> Color/Contrast -> Refinement
// order regardless of which checks failed), then re-diagnoses the result so
// the caller can tell what genuinely improved instead of trusting a blind
// "repaired" flag.
use crate::correction::{self, opencv_util};
use crate::errors::{RecoveryError, Result};
use crate::repair::{
    ChannelConsistencyAnalyzer, ChromaticAnalyzer, CompressionArtifactAnalyzer,
    DynamicRangeAnalyzer, EntropyAnalyzer, FileFixer, IntegrityChecker, PixelIntegrityAnalyzer,
    StructuralAnalyzer,
};
use opencv::core::Mat;
use opencv::prelude::MatTraitConst;
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
pub struct SmartRepairReport {
    pub input_path: String,
    pub output_path: String,
    pub diagnostics_before: Vec<Value>,
    pub corrections_applied: Vec<String>,
    pub corrections_skipped: Vec<String>,
    pub diagnostics_after: Vec<Value>,
    // Not one of the 7 indexed checks (those gate correction stages and drive
    // the UI checklist by fixed index) — an independent signal, since a
    // structural-repair pass re-encodes through OpenCV/libjpeg, which applies
    // its own error concealment and can make a genuinely still-broken photo
    // (e.g. an MCU-shifted one) diagnose as fully healthy on every one of the
    // 7 checks. This is what actually still detects that case.
    pub pixel_integrity_before: Value,
    pub pixel_integrity_after: Value,
}

fn to_value<T: Serialize>(report: T) -> Result<Value> {
    serde_json::to_value(report).map_err(|e| RecoveryError::Other(format!("serialize report failed: {e}")))
}

/// Runs all 7 diagnostics, indices matching `src/data/diagnosticChecks.js`
/// exactly: 0 integrity, 1 entropy, 2 chromatic, 3 dynamic range,
/// 4 structural, 5 compression artifacts, 6 channel consistency.
fn diagnose_all(path: &str) -> Result<Vec<Value>> {
    Ok(vec![
        to_value(IntegrityChecker::check_file(path)?)?,
        to_value(EntropyAnalyzer::analyze_file(path)?)?,
        to_value(ChromaticAnalyzer::analyze_file(path)?)?,
        to_value(DynamicRangeAnalyzer::analyze_file(path)?)?,
        to_value(StructuralAnalyzer::analyze_file(path)?)?,
        to_value(CompressionArtifactAnalyzer::analyze_file(path)?)?,
        to_value(ChannelConsistencyAnalyzer::analyze_file(path)?)?,
    ])
}

fn passed(reports: &[Value], index: usize) -> bool {
    reports
        .get(index)
        .and_then(|r| r.get("pass"))
        .and_then(|p| p.as_bool())
        .unwrap_or(true)
}

/// Re-runs the full diagnosis against an intermediate frame. The analyzers work
/// off files, so the frame is written to `temp_path` (the eventual output path,
/// reused as scratch) and diagnosed from there.
fn rediagnose(working: &Mat, temp_path: &str) -> Result<Vec<Value>> {
    opencv_util::write_mat(temp_path, working)?;
    diagnose_all(temp_path)
}

fn run_stage(input: &Mat, algorithm_id: &str, applied: &mut Vec<String>, skipped: &mut Vec<String>) -> Result<Mat> {
    // Smart repair always uses each algorithm's default tuning — per-run
    // parameter overrides are a manual "Reparo" tab concept only.
    match correction::apply_by_id(algorithm_id, input, &Value::Null) {
        Ok(result) => {
            applied.push(algorithm_id.to_string());
            Ok(result)
        }
        Err(e) => {
            skipped.push(format!("{algorithm_id} (failed: {e})"));
            input
                .try_clone()
                .map_err(|e| RecoveryError::Other(format!("clone after failed stage: {e}")))
        }
    }
}

pub fn run_smart_repair(input_path: &str, output_path: &str) -> Result<SmartRepairReport> {
    let diagnostics_before = diagnose_all(input_path)?;

    let mut applied = Vec::new();
    let mut skipped = Vec::new();
    let mut current_path = input_path.to_string();

    // Stage 1 — structure. Without a valid container, decoding into a Mat
    // downstream fails outright, so this runs first whenever needed.
    if !passed(&diagnostics_before, 0) {
        match FileFixer::repair_file(&current_path, output_path) {
            Ok(_) => {
                applied.push("structural_repair".to_string());
                current_path = output_path.to_string();
            }
            Err(e) => skipped.push(format!("structural_repair (failed: {e})")),
        }
    }

    let mut working = opencv_util::read_bgr(&current_path)?;

    // Stage 2 — band repair. The dominant, most visible damage in recovered
    // JPEGs is full-width horizontal corruption bands (colour cast / brightness
    // jumps from scan-stream desync). Removing these first is what actually
    // makes the photo look repaired; it also removes the very anomalies that
    // otherwise trip the chromatic / structural / channel checks into applying
    // destructive global colour ops. Triggered by any of those three.
    let banded = !passed(&diagnostics_before, 2)
        || !passed(&diagnostics_before, 4)
        || !passed(&diagnostics_before, 6);
    if banded {
        working = run_stage(&working, "band_repair", &mut applied, &mut skipped)?;
    } else {
        skipped.push("band_repair (not needed)".to_string());
    }

    // Re-diagnose from the band-repaired frame so every later stage decides
    // against the *current* state, not the pre-repair one. This stops the color
    // stages from firing on anomalies the band repair already resolved.
    let current = if banded {
        rediagnose(&working, output_path).unwrap_or_else(|_| diagnostics_before.clone())
    } else {
        diagnostics_before.clone()
    };

    // Stage 3 — geometry (residual channel realignment).
    if !passed(&current, 6) {
        working = run_stage(&working, "channel_realign", &mut applied, &mut skipped)?;
    } else {
        skipped.push("channel_realign (not needed)".to_string());
    }

    // Stage 4 — noise/artifacts. Entropy (index 1) alone never triggers this:
    // it's only corroborating evidence alongside a structural or
    // compression-artifact failure, since entropy in isolation doesn't
    // indicate corruption.
    let mut denoise_ran = false;
    if !passed(&current, 4) || !passed(&current, 5) {
        working = run_stage(&working, "denoise_bm3d", &mut applied, &mut skipped)?;
        denoise_ran = true;
    } else {
        skipped.push("denoise_bm3d (not needed)".to_string());
    }

    // Stage 5 — color/contrast. Only gray-world white balance runs
    // automatically: per-channel histogram equalization is globally
    // destructive on a real photo (it wrecks skin tones and colour balance),
    // so it stays a manual-only "Reparo" choice, never part of auto repair.
    if !passed(&current, 2) {
        working = run_stage(&working, "white_balance", &mut applied, &mut skipped)?;
    } else {
        skipped.push("white_balance (not needed)".to_string());
    }
    if !passed(&current, 3) {
        working = run_stage(&working, "clahe", &mut applied, &mut skipped)?;
        working = run_stage(&working, "inpaint_clipped", &mut applied, &mut skipped)?;
    } else {
        skipped.push("clahe/inpaint_clipped (not needed)".to_string());
    }

    // Stage 6 — refinement. Only to counter softness introduced by denoising;
    // super-resolution is deliberately excluded (changes dimensions, opt-in
    // only via the manual "Reparo" tab).
    if denoise_ran {
        working = run_stage(&working, "sharpen", &mut applied, &mut skipped)?;
    }

    opencv_util::write_mat(output_path, &working)?;
    let diagnostics_after = diagnose_all(output_path)?;

    // Best-effort: a seam-detection failure shouldn't fail the whole repair,
    // it just means this particular signal is unavailable for this file.
    let pixel_integrity = |path: &str| -> Value {
        PixelIntegrityAnalyzer::analyze_file(path)
            .ok()
            .and_then(|r| to_value(r).ok())
            .unwrap_or_else(|| serde_json::json!({ "pass": true, "note": "seam analysis unavailable" }))
    };
    let pixel_integrity_before = pixel_integrity(input_path);
    let pixel_integrity_after = pixel_integrity(output_path);

    Ok(SmartRepairReport {
        input_path: input_path.to_string(),
        output_path: output_path.to_string(),
        diagnostics_before,
        corrections_applied: applied,
        corrections_skipped: skipped,
        diagnostics_after,
        pixel_integrity_before,
        pixel_integrity_after,
    })
}
