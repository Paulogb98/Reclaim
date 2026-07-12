// Repair transforms on the decoded MCU stream (coefficient/DC space, no IDCT):
// reconstruct the DC prediction chain, auto re-baseline DC to remove color-cast
// bands (the JVRT "fix colors" idea, applied automatically), and shift MCUs to
// realign horizontal tearing. GPLv3 — see mcu/mod.rs.

use super::codec::Mcu;
use super::jpeg::{Comp, JpegInfo};

fn n_luma(info: &JpegInfo) -> usize {
    info.mcudef.iter().filter(|c| **c == Comp::Y).count()
}

// Effective (accumulated) DC for one MCU, chaining from its scan-order
// predecessor unless a restart marker resets the prediction. Mirrors
// extractPixel's DC handling.
fn compute_dc_one(cur: usize, mcus: &mut [Mcu], n_y: usize) {
    let has_prev = cur > 0 && mcus[cur].restart == -1;
    let prev_last_y = if has_prev {
        // last Y block dc of previous MCU
        mcus[cur - 1].blocks[n_y - 1].dc
    } else {
        0
    };
    let ncomp = mcus[cur].blocks.len();
    for i in 0..ncomp {
        let coeff0 = mcus[cur].blocks[i].coeff.first().copied().unwrap_or(0);
        let dc = match mcus[cur].blocks[i].kind {
            Comp::Y => {
                if i > 0 && mcus[cur].blocks[i - 1].kind == Comp::Y {
                    coeff0 + mcus[cur].blocks[i - 1].dc
                } else if has_prev {
                    coeff0 + prev_last_y
                } else {
                    coeff0
                }
            }
            Comp::C | Comp::C2 => {
                if has_prev {
                    coeff0 + mcus[cur - 1].blocks[i].dc
                } else {
                    coeff0
                }
            }
        };
        mcus[cur].blocks[i].dc = dc;
    }
}

pub fn compute_all_dc(mcus: &mut [Mcu], info: &JpegInfo) {
    let n_y = n_luma(info).max(1);
    for i in 0..mcus.len() {
        compute_dc_one(i, mcus, n_y);
    }
}

// ── Automatic DC re-baseline (color-cast band removal) ──────────────────────
//
// A recovered JPEG's scan often contains byte ranges replaced with foreign
// data. The decoder resyncs (sometimes without any Huffman error), but the
// delta-coded DC chain is left with a wrong accumulated value, so every MCU
// from the desync point to the next restart marker is painted with a constant
// DC offset — a uniform color-cast band. The model is therefore *piecewise
// constant*: within a band the relative DCs are right and only the baseline is
// wrong.
//
// The fix works on the effective (accumulated) DC values:
//   1. split the stream into segments at every known chain reset (restart
//      marker), every MCU flagged with a decode error, and every *silent*
//      desync found by change-point detection on the vertical DC-difference
//      profile;
//   2. walking segments in scan order, estimate each segment's offset as the
//      median difference between its first row of MCUs and the (already
//      corrected) MCUs directly above — one robust scalar per segment, so
//      there is no per-column matching and nothing to turn into stripes;
//   3. subtract the offset from the whole segment, then re-derive the DC
//      difference coefficients from the corrected chain.
//
// Offsets below `threshold` (pixel levels) are treated as content variation
// and left alone. By default only chroma (Cb/Cr) is re-baselined — that is
// what paints the color casts; luma carries content and is only touched when
// explicitly requested.

fn median_of(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Some(v[v.len() / 2])
}

// Median of the defined entries of `e[lo..hi)`; None when fewer than half are defined.
fn window_median(e: &[Option<f64>], lo: usize, hi: usize) -> Option<f64> {
    let vals: Vec<f64> = e[lo..hi.min(e.len())].iter().filter_map(|x| *x).collect();
    if vals.len() * 2 < hi.saturating_sub(lo) {
        return None;
    }
    median_of(vals)
}

// Average effective DC of one component kind in an MCU.
fn avg_dc(mcu: &Mcu, kind: Comp) -> Option<f64> {
    let mut s = 0i64;
    let mut n = 0i64;
    for b in mcu.blocks.iter() {
        if b.kind == kind {
            s += b.dc as i64;
            n += 1;
        }
    }
    (n > 0).then(|| s as f64 / n as f64)
}

/// Re-derive every block's DC difference (`coeff[0]`) from the effective DC
/// values — the exact inverse of `compute_all_dc`. Untouched components round-
/// trip to their original diffs. Must be run whenever the restart layout has
/// changed (e.g. `normalize_grid` re-imposed a synthetic cadence): the diffs are
/// only valid relative to the resets in effect when they were computed.
pub fn rebuild_dc_diffs(mcus: &mut [Mcu]) {
    for cur in 0..mcus.len() {
        let has_prev = cur > 0 && mcus[cur].restart == -1;
        let ncomp = mcus[cur].blocks.len();
        for i in 0..ncomp {
            let kind = mcus[cur].blocks[i].kind;
            let pred = match kind {
                Comp::Y => {
                    if i > 0 && mcus[cur].blocks[i - 1].kind == Comp::Y {
                        mcus[cur].blocks[i - 1].dc
                    } else if has_prev {
                        // last Y block of the previous MCU
                        let prev = &mcus[cur - 1];
                        prev.blocks
                            .iter()
                            .rev()
                            .find(|b| b.kind == Comp::Y)
                            .map(|b| b.dc)
                            .unwrap_or(0)
                    } else {
                        0
                    }
                }
                Comp::C | Comp::C2 => {
                    if has_prev {
                        mcus[cur - 1].blocks[i].dc
                    } else {
                        0
                    }
                }
            };
            mcus[cur].blocks[i].coeff[0] = mcus[cur].blocks[i].dc - pred;
        }
    }
}

// Change-point detection window (MCUs) for silent desyncs.
const CP_WINDOW: usize = 8;

// Vertical DC-difference profile e(i) = dc(i) − dc(directly above). Along scan
// order, a desync at position p shows up as a step of (new−old) offset that
// persists for exactly one row's worth of MCUs.
fn vertical_profile(avg: &[Option<f64>], mx: usize) -> Vec<Option<f64>> {
    (0..avg.len())
        .map(|i| {
            if i < mx {
                return None;
            }
            match (avg[i], avg[i - mx]) {
                (Some(a), Some(b)) => Some(a - b),
                _ => None,
            }
        })
        .collect()
}

// Silent-desync change points on one component's profile: sustained steps in
// e(i) above `thr`, non-max suppressed per cluster, then refined to the
// sharpest point-to-point jump nearby — the windowed step starts rising half a
// window before the true change point, and a misplaced boundary would mix
// offset-free samples into a segment's estimate. Returns (position, step size).
fn scored_change_points(e: &[Option<f64>], mx: usize, thr: f64) -> Vec<(usize, f64)> {
    let n = e.len();
    let w = CP_WINDOW;
    let mut cands: Vec<(usize, f64)> = Vec::new();
    for i in (mx + w)..n.saturating_sub(w) {
        if let (Some(mb), Some(ma)) = (window_median(e, i - w, i), window_median(e, i, i + w)) {
            let step = (ma - mb).abs();
            if step > thr {
                cands.push((i, step));
            }
        }
    }
    let mut points = Vec::new();
    let mut k = 0usize;
    while k < cands.len() {
        let mut best = cands[k];
        let mut j = k + 1;
        while j < cands.len() && cands[j].0 - cands[j - 1].0 <= w {
            if cands[j].1 > best.1 {
                best = cands[j];
            }
            j += 1;
        }
        let lo = best.0.saturating_sub(w).max(mx + 1);
        let hi = (best.0 + w).min(n);
        let refined = (lo..hi)
            .filter_map(|i| match (e[i], e[i - 1]) {
                (Some(a), Some(b)) => Some((i, (a - b).abs())),
                _ => None,
            })
            .max_by(|x, y| x.1.partial_cmp(&y.1).unwrap())
            .map(|(i, _)| i)
            .unwrap_or(best.0);
        points.push((refined, best.1));
        k = j;
    }
    points
}

fn change_points(e: &[Option<f64>], mx: usize, thr: f64) -> Vec<usize> {
    scored_change_points(e, mx, thr).into_iter().map(|(i, _)| i).collect()
}

// A user walks break points one by one, so only the strongest few are useful.
const MAX_SILENT_BREAKS: usize = 30;

/// Break-point detector for the manual, one-at-a-time repair workflow: the
/// scan positions where the stream most likely desynced. Union of the silent
/// change points found on both chroma profiles (decode-error MCUs are reported
/// separately by the caller), ranked by step size and capped — the color fix
/// happily corrects hundreds of small segments, but as manual anchors only the
/// big tears matter. `threshold` in pixel levels, like the fix; break points
/// use a 3× bar.
pub fn detect_silent_breaks(mcus: &[Mcu], info: &JpegInfo, threshold: f64) -> Vec<usize> {
    let mx = info.mx.max(1) as usize;
    let n = mcus.len();
    if n < 2 * mx {
        return Vec::new();
    }
    let qc = info.q_dc_c.max(1) as f64;
    let thr = (threshold * 3.0 * 8.0 / qc).max(1.0);
    let mut points: Vec<(usize, f64)> = Vec::new();
    for kind in [Comp::C, Comp::C2] {
        let avg: Vec<Option<f64>> = mcus.iter().map(|m| avg_dc(m, kind)).collect();
        let e = vertical_profile(&avg, mx);
        points.extend(scored_change_points(&e, mx, thr));
    }
    points.sort_unstable_by_key(|(i, _)| *i);
    // Merge near-duplicates (the two chroma profiles usually agree within a
    // few MCUs, keeping the stronger score) and drop points sitting on an
    // already-flagged error MCU.
    let mut merged: Vec<(usize, f64)> = Vec::new();
    for (p, s) in points {
        match merged.last_mut() {
            Some((lp, ls)) if p - *lp <= CP_WINDOW => {
                if s > *ls {
                    *ls = s;
                }
            }
            _ => {
                if !mcus[p].has_error {
                    merged.push((p, s));
                }
            }
        }
    }
    // Strongest first, cap, back to scan order.
    merged.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    merged.truncate(MAX_SILENT_BREAKS);
    let mut out: Vec<usize> = merged.into_iter().map(|(i, _)| i).collect();
    out.sort_unstable();
    out
}

// Re-baseline one component kind. `thr_q` is the offset dead-band in quantized
// DC units. Returns the number of segments corrected.
fn rebaseline_component(mcus: &mut [Mcu], mx: usize, kind: Comp, thr_q: f64) -> u32 {
    let n = mcus.len();
    if n < 2 * mx || mx == 0 {
        return 0;
    }

    // Per-MCU average effective DC, kept in sync with applied corrections.
    let mut avg: Vec<Option<f64>> = mcus.iter().map(|m| avg_dc(m, kind)).collect();
    let e = vertical_profile(&avg, mx);

    // Segment boundaries: chain resets + decode errors…
    let mut bounds: Vec<usize> = vec![0];
    for (i, m) in mcus.iter().enumerate() {
        if i > 0 && (m.restart > -1 || m.has_error) {
            bounds.push(i);
        }
    }
    // …plus silent desyncs.
    bounds.extend(change_points(&e, mx, thr_q));

    bounds.sort_unstable();
    bounds.dedup();
    // Merge boundaries closer than the detection window — the earlier one wins.
    let mut merged: Vec<usize> = Vec::with_capacity(bounds.len());
    for b in bounds {
        if merged.last().map_or(true, |last| b - last > CP_WINDOW) {
            merged.push(b);
        }
    }

    // Walk segments in scan order, estimating each offset against the already
    // corrected rows above so corrections propagate down the image.
    //
    // Only segments long enough to hold a *visible* cast band are touched: with
    // a short restart interval a desync can never paint more than a few MCUs,
    // and re-baselining thousands of tiny segments just integrates content
    // noise into a patchwork (seen on files with restart_interval = 4).
    let min_seg = 16usize;
    let min_samples = 8usize;
    let mut fixes = 0u32;
    for (si, &a) in merged.iter().enumerate() {
        let b = merged.get(si + 1).copied().unwrap_or(n);
        if b - a < min_seg {
            continue;
        }
        // Samples: the segment's first row's worth of MCUs (their vertical
        // neighbor is outside the segment), skipping error-flagged references.
        let samples: Vec<f64> = (a..b.min(a + mx))
            .filter_map(|i| {
                if i < mx || mcus[i - mx].has_error {
                    return None;
                }
                match (avg[i], avg[i - mx]) {
                    (Some(x), Some(y)) => Some(x - y),
                    _ => None,
                }
            })
            .collect();
        if samples.len() < min_samples {
            continue;
        }
        let Some(offset) = median_of(samples.clone()) else { continue };
        if offset.abs() <= thr_q {
            continue;
        }
        // The offset must be a broad shift, not one object's edge: most samples
        // have to agree with it in sign and rough size.
        let consistent = samples
            .iter()
            .filter(|s| s.signum() == offset.signum() && s.abs() > 0.5 * thr_q)
            .count();
        if (consistent as f64) < 0.6 * samples.len() as f64 {
            continue;
        }
        let delta = offset.round() as i32;
        for i in a..b {
            for blk in mcus[i].blocks.iter_mut() {
                if blk.kind == kind {
                    blk.dc -= delta;
                }
            }
            if let Some(v) = avg[i].as_mut() {
                *v -= delta as f64;
            }
        }
        fixes += 1;
    }
    fixes
}

/// Automatic DC re-baseline (see module notes above). `threshold` is the
/// minimum offset, in pixel levels, treated as corruption rather than content.
/// Chroma-only by default; `fix_luma` extends it to Y with a doubled dead-band.
pub fn auto_fix_colors(mcus: &mut [Mcu], info: &JpegInfo, threshold: f64, fix_luma: bool) -> u32 {
    let mx = info.mx.max(1) as usize;
    let qc = info.q_dc_c.max(1) as f64;
    let qy = info.q_dc_y.max(1) as f64;
    // pixel levels → quantized DC units (average pixel shift = dc·q/8)
    let thr_c = (threshold * 8.0 / qc).max(1.0);

    let mut fixes = 0u32;
    fixes += rebaseline_component(mcus, mx, Comp::C, thr_c);
    fixes += rebaseline_component(mcus, mx, Comp::C2, thr_c);
    if fix_luma {
        let thr_y = (threshold * 2.0 * 8.0 / qy).max(1.0);
        fixes += rebaseline_component(mcus, mx, Comp::Y, thr_y);
    }
    if fixes > 0 {
        rebuild_dc_diffs(mcus);
    }
    fixes
}

fn neutral_mcu(template: &Mcu) -> Mcu {
    let blocks = template
        .blocks
        .iter()
        .map(|b| super::codec::Block { kind: b.kind, coeff: vec![0; 64], errors: String::new(), dc: 0 })
        .collect();
    Mcu { blocks, restart: -1, row: 0, col: 0, has_error: false }
}

/// Force the MCU stream onto the frame's exact grid and re-impose a compliant
/// restart structure so re-encoding always yields a valid JPEG:
///   • every block has exactly 64 coefficients and every component present;
///   • the stream has exactly `mx*my` MCUs (corruption-induced drift is
///     truncated; a short stream is padded with neutral MCUs);
///   • restart markers are placed strictly every `Ri` MCUs with the cyclic
///     RST0..RST7 number a compliant decoder expects (DC prediction resets
///     there, matching how the original file was laid out).
pub fn normalize_grid(mcus: &mut Vec<Mcu>, info: &JpegInfo) {
    let ncomp = info.mcudef.len();
    for m in mcus.iter_mut() {
        for b in m.blocks.iter_mut() {
            if b.coeff.len() != 64 {
                b.coeff.resize(64, 0);
            }
        }
        while m.blocks.len() < ncomp {
            let kind = info.mcudef[m.blocks.len()];
            m.blocks.push(super::codec::Block { kind, coeff: vec![0; 64], errors: String::new(), dc: 0 });
        }
        m.blocks.truncate(ncomp);
    }

    let target = (info.mx as usize).saturating_mul(info.my as usize);
    if target == 0 || mcus.is_empty() {
        return;
    }
    if mcus.len() > target {
        mcus.truncate(target);
    } else {
        let template = mcus.last().cloned().unwrap();
        while mcus.len() < target {
            mcus.push(neutral_mcu(&template));
        }
    }

    let mx = info.mx.max(1);
    let ri = info.restart_interval;
    for (i, m) in mcus.iter_mut().enumerate() {
        m.row = (i as u32) / mx;
        m.col = (i as u32) % mx;
        m.restart = if ri > 0 && i > 0 && (i as i32) % ri == 0 {
            (i as i32 / ri - 1).rem_euclid(8)
        } else {
            -1
        };
    }
}

/// Manual horizontal realignment: insert (`shift` > 0) neutral MCUs or delete
/// (`shift` < 0) MCUs starting at `at`, pushing/pulling subsequent content to
/// re-line-up a tear. Restart flags travel with their MCUs.
pub fn apply_shift(mcus: &mut Vec<Mcu>, at: usize, shift: i32) {
    if shift == 0 || mcus.is_empty() {
        return;
    }
    let at = at.min(mcus.len().saturating_sub(1));
    if shift > 0 {
        let template = mcus[at].clone();
        for _ in 0..shift {
            mcus.insert(at, neutral_mcu(&template));
        }
    } else {
        let remove = (-shift as usize).min(mcus.len() - at);
        mcus.drain(at..at + remove);
    }
}

/// Index of the first MCU flagged with a decode error (the natural place to
/// anchor a manual shift), or 0 if none.
pub fn first_error_index(mcus: &[Mcu]) -> usize {
    mcus.iter().position(|m| m.has_error).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcu::codec::Block;

    fn test_info(mx: u32, my: u32) -> JpegInfo {
        JpegInfo {
            baseline: true,
            unsupported_reason: None,
            width: mx * 16,
            height: my * 16,
            mcudef: vec![Comp::Y, Comp::C, Comp::C2],
            mcu_px_x: 16,
            mcu_px_y: 16,
            mx,
            my,
            restart_interval: -1,
            scan_offset: 0,
            end_offset: 0,
            ydc: Vec::new(),
            yac: Vec::new(),
            cdc: Vec::new(),
            cac: Vec::new(),
            q_dc_y: 1,
            q_dc_c: 1,
        }
    }

    // A flat image whose Cb chain is knocked off by +200 from MCU 24 onward
    // (a silent desync: no error flag, no restart). The re-baseline must find
    // the change point and restore the original DC everywhere, leaving the
    // other components untouched.
    #[test]
    fn rebaseline_cancels_silent_dc_offset() {
        let info = test_info(8, 8);
        let n = 64usize;
        let mut mcus: Vec<Mcu> = (0..n)
            .map(|i| {
                let mut blocks: Vec<Block> = info
                    .mcudef
                    .iter()
                    .map(|k| Block { kind: *k, coeff: vec![0; 64], errors: String::new(), dc: 0 })
                    .collect();
                if i == 0 {
                    blocks[0].coeff[0] = 30; // Y base
                    blocks[1].coeff[0] = 50; // Cb base
                    blocks[2].coeff[0] = -20; // Cr base
                }
                Mcu { blocks, restart: -1, row: (i / 8) as u32, col: (i % 8) as u32, has_error: false }
            })
            .collect();
        mcus[24].blocks[1].coeff[0] = 200; // corrupt Cb diff → +200 cast from row 3 on

        compute_all_dc(&mut mcus, &info);
        assert_eq!(mcus[30].blocks[1].dc, 250); // cast in place before the fix

        let fixes = auto_fix_colors(&mut mcus, &info, 8.0, false);
        assert!(fixes >= 1, "expected at least one corrected segment");

        compute_all_dc(&mut mcus, &info); // re-derive from the rewritten diffs
        for (i, m) in mcus.iter().enumerate() {
            assert_eq!(m.blocks[0].dc, 30, "Y changed at mcu {i}");
            assert_eq!(m.blocks[1].dc, 50, "Cb not restored at mcu {i}");
            assert_eq!(m.blocks[2].dc, -20, "Cr changed at mcu {i}");
        }
    }

    // On an offset-free stream the pass must not touch anything.
    #[test]
    fn rebaseline_noop_on_clean_stream() {
        let info = test_info(8, 8);
        let mut mcus: Vec<Mcu> = (0..64usize)
            .map(|i| {
                let mut blocks: Vec<Block> = info
                    .mcudef
                    .iter()
                    .map(|k| Block { kind: *k, coeff: vec![0; 64], errors: String::new(), dc: 0 })
                    .collect();
                if i == 0 {
                    blocks[1].coeff[0] = 50;
                }
                Mcu { blocks, restart: -1, row: (i / 8) as u32, col: (i % 8) as u32, has_error: false }
            })
            .collect();
        compute_all_dc(&mut mcus, &info);
        let fixes = auto_fix_colors(&mut mcus, &info, 8.0, true);
        assert_eq!(fixes, 0);
    }
}
