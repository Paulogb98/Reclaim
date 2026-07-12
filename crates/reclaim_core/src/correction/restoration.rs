use super::contrast::apply_clahe_with_limit;
use crate::errors::{RecoveryError, Result};
use opencv::core::Mat;
use opencv::{core, imgproc, photo};

fn map_err(context: &'static str) -> impl Fn(opencv::Error) -> RecoveryError {
    move |e| RecoveryError::Other(format!("{context}: {e}"))
}

const CLIP_LOW: f64 = 2.0;
const CLIP_HIGH: f64 = 253.0;
const INPAINT_RADIUS: f64 = 3.0;

/// Builds a mask of near-fully-clipped pixels (very close to 0 or 255 in
/// luma) and inpaints just those — safe for small blown highlights/shadows.
/// Not meant for large clipped areas: there's no real data left to
/// reconstruct there, inpainting would just be inventing texture.
pub fn inpaint_clipped_regions(input: &Mat) -> Result<Mat> {
    let mut gray = Mat::default();
    imgproc::cvt_color(input, &mut gray, imgproc::COLOR_BGR2GRAY, 0, core::AlgorithmHint::ALGO_HINT_DEFAULT)
        .map_err(map_err("cvtColor failed"))?;

    let mut mask_low = Mat::default();
    let mut mask_high = Mat::default();
    imgproc::threshold(&gray, &mut mask_low, CLIP_LOW, 255.0, imgproc::THRESH_BINARY_INV)
        .map_err(map_err("threshold (low) failed"))?;
    imgproc::threshold(&gray, &mut mask_high, CLIP_HIGH, 255.0, imgproc::THRESH_BINARY)
        .map_err(map_err("threshold (high) failed"))?;

    let mut mask = Mat::default();
    core::bitwise_or(&mask_low, &mask_high, &mut mask, &core::no_array()).map_err(map_err("bitwise_or failed"))?;

    let mut output = Mat::default();
    photo::inpaint(input, &mask, &mut output, INPAINT_RADIUS, photo::INPAINT_TELEA)
        .map_err(map_err("inpaint failed"))?;
    Ok(output)
}

/// Local contrast stretch (CLAHE with a stronger clip limit than the
/// diagnostic-driven `contrast::apply_clahe`) to pull some separation back
/// into clipped highlight/shadow zones. This is 8-bit SDR recovery, not an
/// HDR tonemap merge — OpenCV's Tonemap* classes solve a different problem
/// (multi-exposure fusion) and don't apply here.
pub fn tone_map_clipping(input: &Mat) -> Result<Mat> {
    apply_clahe_with_limit(input, 3.0)
}
