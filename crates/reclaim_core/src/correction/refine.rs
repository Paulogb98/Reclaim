use crate::errors::{RecoveryError, Result};
use opencv::core::{Mat, Size};
use opencv::{core, imgproc, prelude::*};

fn map_err(context: &'static str) -> impl Fn(opencv::Error) -> RecoveryError {
    move |e| RecoveryError::Other(format!("{context}: {e}"))
}

/// Unsharp mask — OpenCV has no dedicated sharpen function; this is the
/// standard composition (blur, then push the original away from the blur).
/// `amount` controls sharpening strength (default 0.6).
pub fn apply_sharpen(input: &Mat, amount: f64) -> Result<Mat> {
    let mut blurred = Mat::default();
    imgproc::gaussian_blur(
        input,
        &mut blurred,
        Size::new(0, 0),
        3.0,
        0.0,
        core::BORDER_DEFAULT,
        core::AlgorithmHint::ALGO_HINT_DEFAULT,
    )
    .map_err(map_err("GaussianBlur failed"))?;

    let mut output = Mat::default();
    core::add_weighted(input, 1.0 + amount, &blurred, -amount, 0.0, &mut output, -1)
        .map_err(map_err("addWeighted failed"))?;
    Ok(output)
}

/// Classical (non-deep-learning) 2x upscale: Lanczos resize + a mild sharpen
/// pass to counter the softness resizing introduces. Changes output
/// dimensions, so this only ever runs when explicitly chosen (manual "Reparo"
/// tab) — never as part of the automatic smart-repair pipeline.
pub fn apply_super_resolution(input: &Mat) -> Result<Mat> {
    let mut upscaled = Mat::default();
    let new_size = Size::new(input.cols() * 2, input.rows() * 2);
    imgproc::resize(input, &mut upscaled, new_size, 0.0, 0.0, imgproc::INTER_LANCZOS4)
        .map_err(map_err("resize failed"))?;
    apply_sharpen(&upscaled, 0.6)
}
