// ─────────────────────────────────────────────────────────────────────────────
// Baseline-JPEG MCU repair engine.
//
// This module is a Rust port of the algorithm in Alberto Maccioni's
// JPEG Visual Repair Tool (JVRT), https://github.com/albmac/JPEGVisualRepairTool ,
// which is licensed under the GNU General Public License v3. Because this code
// is a derivative work of JVRT, the Reclaim project as a whole is distributed
// under the GPLv3 (see the repository LICENSE). Original tool © Alberto Maccioni.
//
// It decodes a baseline sequential JPEG's entropy-coded scan into per-MCU
// coefficient blocks (preserving file order and tolerating corruption),
// automatically re-baselines DC coefficients to remove the color-cast bands
// produced by scan-stream desync, optionally realigns MCUs to fix horizontal
// tearing, and re-encodes a valid baseline JPEG. Progressive/arithmetic JPEGs
// are detected and reported as unsupported (JVRT has the same limitation).
// ─────────────────────────────────────────────────────────────────────────────

pub mod jpeg;
mod codec;
mod repair_ops;

use crate::errors::{RecoveryError, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct ErrorMcu {
    pub index: usize,
    pub x: u32,
    pub y: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct McuReport {
    pub file_path: String,
    pub baseline: bool,
    pub unsupported_reason: Option<String>,
    pub width: u32,
    pub height: u32,
    pub mcu_w: u32,
    pub mcu_h: u32,
    pub mcus_per_row: u32,
    pub mcu_rows: u32,
    pub restart_interval: i32,
    pub mcu_count: usize,
    pub error_count: usize,
    pub error_mcus: Vec<ErrorMcu>,
    /// Silent-desync candidates (no decode error, but the DC statistics jump):
    /// extra break points offered to the manual one-at-a-time repair.
    pub suspect_mcus: Vec<ErrorMcu>,
    pub suggested_shift_at: usize,
    pub applied: Vec<String>,
    pub output_path: Option<String>,
    /// `pass` = no decode errors found (matches the other analyzers' convention).
    pub pass: bool,
}

/// One manual realignment: insert (`shift` > 0) or delete (`shift` < 0) MCUs
/// at break point `at`. `at` is an MCU index in the ORIGINAL decoded stream
/// (as reported by `analyze`), regardless of earlier shifts — `repair` applies
/// the list in ascending order and offsets later positions itself.
#[derive(Debug, Clone, Deserialize)]
pub struct ShiftAt {
    pub at: usize,
    pub shift: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RepairOps {
    /// Automatic DC re-baseline removing color-cast bands (see auto_fix_colors).
    #[serde(default = "yes")]
    pub fix_colors: bool,
    /// Extend the re-baseline to luma (brightness bands), doubled dead-band.
    #[serde(default = "yes")]
    pub fix_luma: bool,
    /// Per-break realignments (the JVRT workflow: fix one break, then the
    /// next). When non-empty, takes precedence over the legacy single shift.
    #[serde(default)]
    pub shifts: Vec<ShiftAt>,
    #[serde(default)]
    pub shift: i32,
    /// MCU index to anchor the legacy single shift; -1 = the first error MCU.
    #[serde(default = "neg_one")]
    pub shift_at_mcu: i64,
    /// Minimum band offset (pixel levels) treated as corruption, not content.
    #[serde(default = "default_threshold")]
    pub threshold: f64,
}

fn neg_one() -> i64 {
    -1
}
fn yes() -> bool {
    true
}
fn default_threshold() -> f64 {
    8.0
}

impl Default for RepairOps {
    fn default() -> Self {
        RepairOps {
            fix_colors: true,
            fix_luma: true,
            shifts: Vec::new(),
            shift: 0,
            shift_at_mcu: -1,
            threshold: 8.0,
        }
    }
}

const MAX_ERROR_MCUS: usize = 4000;

fn read_file(file_path: &str) -> Result<Vec<u8>> {
    let path = Path::new(file_path);
    if !path.exists() {
        return Err(RecoveryError::InvalidFile { reason: format!("File not found: {file_path}") });
    }
    std::fs::read(path).map_err(|e| RecoveryError::InvalidFile { reason: format!("read failed: {e}") })
}

fn base_report(file_path: &str, info: &jpeg::JpegInfo) -> McuReport {
    McuReport {
        file_path: file_path.to_string(),
        baseline: info.baseline,
        unsupported_reason: info.unsupported_reason.clone(),
        width: info.width,
        height: info.height,
        mcu_w: info.mcu_px_x,
        mcu_h: info.mcu_px_y,
        mcus_per_row: info.mx,
        mcu_rows: info.my,
        restart_interval: info.restart_interval,
        mcu_count: 0,
        error_count: 0,
        error_mcus: Vec::new(),
        suspect_mcus: Vec::new(),
        suggested_shift_at: 0,
        applied: Vec::new(),
        output_path: None,
        pass: info.baseline,
    }
}

fn collect_errors(mcus: &[codec::Mcu]) -> (usize, Vec<ErrorMcu>) {
    let mut count = 0usize;
    let mut list = Vec::new();
    for (i, m) in mcus.iter().enumerate() {
        if m.has_error {
            count += 1;
            if list.len() < MAX_ERROR_MCUS {
                list.push(ErrorMcu { index: i, x: m.col, y: m.row });
            }
        }
    }
    (count, list)
}

/// Parse + decode + report; makes no changes. For non-baseline files it returns
/// a report with `baseline:false` and an `unsupported_reason`.
pub fn analyze(file_path: &str) -> Result<McuReport> {
    let buf = read_file(file_path)?;
    let info = jpeg::parse(&buf)?;
    let mut report = base_report(file_path, &info);
    if !info.baseline {
        report.pass = false;
        return Ok(report);
    }
    let mut mcus = codec::decode_scan(&buf, &info);
    let (count, list) = collect_errors(&mcus); // errors from the raw decode
    let expected = (info.mx as usize).saturating_mul(info.my as usize);
    let corrupted = count > 0 || mcus.len() != expected;
    repair_ops::normalize_grid(&mut mcus, &info);
    repair_ops::compute_all_dc(&mut mcus, &info);
    report.mcu_count = mcus.len();
    report.error_count = count;
    report.error_mcus = list;
    // Silent break points only make sense on a file with corruption evidence —
    // on a pristine image every candidate would be a legitimate content edge.
    if corrupted {
        let mx = info.mx.max(1);
        report.suspect_mcus = repair_ops::detect_silent_breaks(&mcus, &info, default_threshold())
            .into_iter()
            .take(MAX_ERROR_MCUS)
            .map(|i| ErrorMcu { index: i, x: (i as u32) % mx, y: (i as u32) / mx })
            .collect();
    }
    report.suggested_shift_at = repair_ops::first_error_index(&mcus);
    report.pass = count == 0;
    Ok(report)
}

/// Decode, apply the requested transforms, re-encode to `output_path`, and
/// report on the result.
pub fn repair(file_path: &str, output_path: &str, ops: &RepairOps) -> Result<McuReport> {
    let buf = read_file(file_path)?;
    let info = jpeg::parse(&buf)?;
    let mut report = base_report(file_path, &info);
    if !info.baseline {
        report.pass = false;
        return Ok(report);
    }

    let mut mcus = codec::decode_scan(&buf, &info);
    // Corruption evidence, judged on the raw stream: any decode error, or an
    // MCU count that disagrees with the frame grid. A pristine JPEG shows
    // neither, and on pristine content the DC re-baseline must never run —
    // legitimate horizontal edges (a horizon) are locally indistinguishable
    // from a cast band and would be "corrected".
    let expected = (info.mx as usize).saturating_mul(info.my as usize);
    let corrupted = mcus.iter().any(|m| m.has_error) || mcus.len() != expected;
    let shift_anchor = if ops.shift_at_mcu < 0 {
        repair_ops::first_error_index(&mcus)
    } else {
        ops.shift_at_mcu as usize
    };
    report.suggested_shift_at = shift_anchor;

    // Reconstruct the true absolute DC chain NOW, from the restart layout the
    // decoder actually saw. `coeff[0]` holds each block's DC *difference*,
    // meaningful only relative to the reset points in effect when it was read.
    // `normalize_grid` below re-imposes a synthetic every-Ri restart cadence
    // (needed for a valid re-encode and after shifts), which moves those reset
    // points; if we computed DC after that, every restart cell would inherit a
    // wrong baseline and re-encode as a grey/colour comb (worst on files with a
    // short restart interval). Compute absolute DC here, then re-derive the
    // diffs against the new layout after normalizing.
    repair_ops::compute_all_dc(&mut mcus, &info);

    // Manual realignment happens on the raw stream (before it's forced onto the
    // grid), so inserting/deleting MCUs actually shifts content. Per-break
    // shifts are given in original-stream indices and applied in ascending
    // order; each earlier insert/delete displaces later positions, so a running
    // delta keeps every break anchored to the content it was picked on.
    if !ops.shifts.is_empty() {
        let mut list = ops.shifts.clone();
        list.sort_by_key(|s| s.at);
        let mut delta: i64 = 0;
        for sh in &list {
            if sh.shift == 0 {
                continue;
            }
            let at = (sh.at as i64 + delta).max(0) as usize;
            repair_ops::apply_shift(&mut mcus, at, sh.shift);
            delta += sh.shift as i64;
            report.applied.push(format!("shift {} @ mcu {}", sh.shift, sh.at));
        }
    } else if ops.shift != 0 {
        repair_ops::apply_shift(&mut mcus, shift_anchor, ops.shift);
        report.applied.push(format!("shift {} @ mcu {}", ops.shift, shift_anchor));
    }
    repair_ops::normalize_grid(&mut mcus, &info);
    if ops.fix_colors {
        if corrupted {
            let fixes = repair_ops::auto_fix_colors(&mut mcus, &info, ops.threshold, ops.fix_luma);
            report.applied.push(format!("dc_rebaseline ({fixes} segments)"));
        } else {
            report.applied.push("dc_rebaseline skipped (no corruption)".to_string());
        }
    }
    // Always re-derive DC diffs against the normalized restart layout — even
    // when no colour fix ran and even when it found no segments — so `coeff[0]`
    // stays consistent with the restart markers `encode_scan` will emit.
    // (Idempotent after auto_fix_colors, which rebuilds internally on a hit.)
    repair_ops::rebuild_dc_diffs(&mut mcus);

    let out_bytes = codec::encode_scan(&buf, &info, &mcus);
    std::fs::write(output_path, &out_bytes)
        .map_err(|e| RecoveryError::InvalidFile { reason: format!("write failed: {e}") })?;

    let (count, list) = collect_errors(&mcus);
    report.mcu_count = mcus.len();
    report.error_count = count;
    report.error_mcus = list;
    report.output_path = Some(output_path.to_string());
    report.pass = true;
    Ok(report)
}
