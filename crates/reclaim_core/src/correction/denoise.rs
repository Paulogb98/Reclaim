use crate::errors::{RecoveryError, Result};
use opencv::core::Mat;
use opencv::photo;

fn map_err(context: &'static str) -> impl Fn(opencv::Error) -> RecoveryError {
    move |e| RecoveryError::Other(format!("{context}: {e}"))
}

/// BM3D disabled (xphoto not available in current opencv build).
pub fn apply_bm3d(input: &Mat, _h: f64) -> Result<Mat> {
    Ok(input.clone())
}

/// Guided filter disabled (ximgproc not available in current opencv build).
pub fn apply_guided_filter(input: &Mat, _radius: i32, _eps: f64) -> Result<Mat> {
    Ok(input.clone())
}

/// Anisotropic diffusion disabled (ximgproc not available in current opencv build).
pub fn apply_anisotropic_diffusion(input: &Mat, _iterations: i32) -> Result<Mat> {
    Ok(input.clone())
}

/// Edge-preserving smoothing — the closest OpenCV equivalent to a JPEG
/// deblocking filter (no function literally named "deblock" exists).
/// `sigma_r` controls how much edges are preserved vs. smoothed (0-1,
/// default 0.4 — lower preserves more edges).
pub fn apply_deblock(input: &Mat, sigma_r: f64) -> Result<Mat> {
    let mut output = Mat::default();
    photo::edge_preserving_filter(input, &mut output, photo::RECURS_FILTER, 60.0, sigma_r as f32)
        .map_err(map_err("edgePreservingFilter failed"))?;
    Ok(output)
}
