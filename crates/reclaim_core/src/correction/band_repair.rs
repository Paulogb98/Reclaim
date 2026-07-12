// Repairs the horizontal "corruption bands" left by damaged JPEG scan data.
//
// When a JPEG's entropy-coded stream is corrupted (missing/misaligned restart
// markers, flipped bits), everything from the error point until the next
// resync is decoded wrong. Because MCUs are stored in raster order, this shows
// up as full-width horizontal bands with a strong colour cast and/or a sudden
// brightness offset relative to the rest of the image. None of the global
// tonal/colour corrections in this crate touch that — they operate on the
// whole frame and leave the bands in place (while wrecking the good pixels).
//
// This module works in the pixel domain: it finds rows whose per-channel mean
// departs sharply from a locally-smoothed baseline (a colour/brightness
// discontinuity that snaps back), groups them into contiguous bands, and
// rebuilds each band by interpolating vertically between the nearest clean rows
// above and below. It cannot invent detail the corruption destroyed, but it
// removes the jarring coloured strips instead of leaving them untouched.
use crate::errors::{RecoveryError, Result};
use opencv::core::{Mat, MatTraitConst, Vec3f};
use opencv::{core, prelude::*};

fn map_err(context: &'static str) -> impl Fn(opencv::Error) -> RecoveryError {
    move |e| RecoveryError::Other(format!("{context}: {e}"))
}

// Row-to-row jump (0-255) in luma or colour cast that marks a band boundary —
// the sharp horizontal seam where corrupted scan data starts or stops.
const EDGE_LUMA: f32 = 9.0;
const EDGE_CAST: f32 = 7.0;
// How far a whole segment's colour cast may exceed the image-wide baseline, or
// its luma may swing away from it, before the segment is judged a corruption
// band. Cast (a coloured tint the rest of the photo doesn't share) is the
// strongest signature; the luma test only fires on extreme, band-like swings.
const CAST_MARGIN: f32 = 9.0;
const LUMA_MARGIN: f32 = 42.0;
// A genuine band is a minority stripe. Never flag a segment taller than this
// fraction of the image — that's main content, not a band.
const MAX_BAND_FRACTION: f32 = 0.40;

struct RowStats {
    luma: f32, // mean brightness of the row
    cast: f32, // colour spread between channels (0 for neutral grey rows)
}

/// Detects and repairs horizontal corruption bands. Returns a clone with the
/// bands rebuilt; if no band is detected the image is returned unchanged.
pub fn repair_bands(input: &Mat) -> Result<Mat> {
    let (h, w) = (input.rows(), input.cols());
    if h < 32 || w < 8 {
        return input.try_clone().map_err(map_err("clone (too small) failed"));
    }

    let stats = row_stats(input)?;
    let flagged = flag_rows(&stats);

    if !flagged.iter().any(|&f| f) {
        return input.try_clone().map_err(map_err("clone (no bands) failed"));
    }

    rebuild_bands(input, &flagged)
}

/// Number of rows the detector flags — exposed so the repair probe / tests can
/// quantify how banded an image is before vs after.
pub fn flagged_row_count(input: &Mat) -> Result<usize> {
    let stats = row_stats(input)?;
    Ok(flag_rows(&stats).iter().filter(|&&f| f).count())
}

fn row_stats(input: &Mat) -> Result<Vec<RowStats>> {
    // Per-channel mean of every row via a single OpenCV reduce (dim=1 collapses
    // the columns), promoted to f32 so the averages don't saturate.
    let mut row_means = Mat::default();
    core::reduce(input, &mut row_means, 1, core::REDUCE_AVG, core::CV_32F)
        .map_err(map_err("reduce row means failed"))?;

    let h = input.rows();
    let mut stats = Vec::with_capacity(h as usize);
    for y in 0..h {
        let m = *row_means
            .at_2d::<Vec3f>(y, 0)
            .map_err(map_err("read row mean failed"))?;
        let max = m[0].max(m[1]).max(m[2]);
        let min = m[0].min(m[1]).min(m[2]);
        stats.push(RowStats {
            luma: (m[0] + m[1] + m[2]) / 3.0,
            cast: max - min,
        });
    }
    Ok(stats)
}

// Median of a copy of the values.
fn median(values: &[f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut v = values.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

/// Flags corruption bands by segmenting the image at sharp horizontal seams and
/// judging each whole segment against the image-wide baseline. Keying off the
/// band *edges* (not a per-row local window) is what lets thick uniform bands
/// be caught — their interior no longer hides inside its own local baseline.
fn flag_rows(stats: &[RowStats]) -> Vec<bool> {
    let h = stats.len();
    let mut flagged = vec![false; h];
    if h == 0 {
        return flagged;
    }

    // Image-wide robust baseline (bands are a minority, so the medians reflect
    // the clean image).
    let base_luma = median(&stats.iter().map(|s| s.luma).collect::<Vec<_>>());
    let base_cast = median(&stats.iter().map(|s| s.cast).collect::<Vec<_>>());

    // Segment boundaries: image top/bottom plus every sharp seam.
    let mut boundaries = vec![0usize];
    for y in 1..h {
        let d_luma = (stats[y].luma - stats[y - 1].luma).abs();
        let d_cast = (stats[y].cast - stats[y - 1].cast).abs();
        if d_luma > EDGE_LUMA || d_cast > EDGE_CAST {
            boundaries.push(y);
        }
    }
    boundaries.push(h);

    let max_band = (h as f32 * MAX_BAND_FRACTION) as usize;
    let last_seg = boundaries.len() - 2; // index of final [a,b) segment

    for (i, pair) in boundaries.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let len = b - a;
        if len == 0 || len > max_band {
            continue;
        }
        let seg_luma = median(&stats[a..b].iter().map(|s| s.luma).collect::<Vec<_>>());
        let seg_cast = median(&stats[a..b].iter().map(|s| s.cast).collect::<Vec<_>>());

        // A coloured tint the rest of the photo doesn't share is the clearest
        // corruption signature and is trusted anywhere.
        let cast_band = seg_cast - base_cast > CAST_MARGIN;
        // A pure brightness band (e.g. a dead-black strip) is only trusted for
        // *interior* segments — the top/bottom segments are real content (dark
        // clothing, bright sky) that legitimately sits far from the baseline.
        let interior = i != 0 && i != last_seg;
        let luma_band = interior && (seg_luma - base_luma).abs() > LUMA_MARGIN;

        if cast_band || luma_band {
            for f in flagged.iter_mut().take(b).skip(a) {
                *f = true;
            }
        }
    }

    flagged
}

fn rebuild_bands(input: &Mat, flagged: &[bool]) -> Result<Mat> {
    let h = input.rows() as usize;
    let w = input.cols() as usize;
    let stride = w * 3;

    // imread/most OpenCV Mats are continuous; require it so we can address the
    // pixel bytes directly instead of paying a bounds-checked at_2d per pixel.
    if !input.is_continuous() {
        return Err(RecoveryError::Other("band repair needs a continuous Mat".into()));
    }
    let src: Vec<u8> = input.data_bytes().map_err(map_err("read input bytes failed"))?.to_vec();

    let mut output = input.try_clone().map_err(map_err("clone for rebuild failed"))?;
    let dst = output.data_bytes_mut().map_err(map_err("mutable bytes failed"))?;

    // Per-channel mean of a single row of the *original* pixels.
    let row_mean = |y: usize| -> [f32; 3] {
        let mut sum = [0f32; 3];
        for x in 0..w {
            let base = y * stride + x * 3;
            sum[0] += src[base] as f32;
            sum[1] += src[base + 1] as f32;
            sum[2] += src[base + 2] as f32;
        }
        let n = w.max(1) as f32;
        [sum[0] / n, sum[1] / n, sum[2] / n]
    };

    let mut y = 0usize;
    while y < h {
        if !flagged[y] {
            y += 1;
            continue;
        }
        // Contiguous flagged run [start, end].
        let start = y;
        let mut end = y;
        while end + 1 < h && flagged[end + 1] {
            end += 1;
        }

        // Nearest clean rows bounding the band.
        let top = if start == 0 { None } else { Some(start - 1) };
        let bottom = if end + 1 >= h { None } else { Some(end + 1) };

        // Clean-anchor colour means bounding the band. When the whole image is
        // flagged (no anchor on either side) there's nothing to correct
        // against, so leave the band untouched rather than invent data.
        let (top_mean, bottom_mean, span) = match (top, bottom) {
            (Some(t), Some(b)) => (row_mean(t), row_mean(b), (b - t) as f32),
            (Some(t), None) => { let m = row_mean(t); (m, m, 1.0) }
            (None, Some(b)) => { let m = row_mean(b); (m, m, 1.0) }
            (None, None) => { y = end + 1; continue; }
        };

        // De-stripe instead of discard+interpolate. A corruption band from DC
        // desync carries a roughly-constant per-channel colour/brightness OFFSET
        // over otherwise-real content; the old code threw that content away and
        // vertically interpolated between the clean anchors, which smears the
        // whole strip into vertical streaks when the band is thick. Here each
        // band row keeps its own spatial detail and only has its flat offset
        // removed — shifted toward the linearly-interpolated clean baseline —
        // so a tinted-but-visible strip is de-tinted rather than destroyed.
        for row in start..=end {
            let f = match (top, bottom) {
                (Some(t), Some(_)) => (row - t) as f32 / span,
                _ => 0.0,
            };
            let target = [
                top_mean[0] + (bottom_mean[0] - top_mean[0]) * f,
                top_mean[1] + (bottom_mean[1] - top_mean[1]) * f,
                top_mean[2] + (bottom_mean[2] - top_mean[2]) * f,
            ];
            let cur = row_mean(row);
            let delta = [target[0] - cur[0], target[1] - cur[1], target[2] - cur[2]];
            for x in 0..w {
                let base = row * stride + x * 3;
                for c in 0..3 {
                    let v = src[base + c] as f32 + delta[c];
                    dst[base + c] = v.round().clamp(0.0, 255.0) as u8;
                }
            }
        }

        y = end + 1;
    }

    Ok(output)
}
