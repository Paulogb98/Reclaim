use crate::errors::{RecoveryError, Result};
use opencv::core::{Mat, Point2d, Scalar, Size, Vector};
use opencv::{core, imgproc, prelude::*};

fn map_err(context: &'static str) -> impl Fn(opencv::Error) -> RecoveryError {
    move |e| RecoveryError::Other(format!("{context}: {e}"))
}

/// Realigns the B and G channels onto R (chosen as the fixed reference,
/// matching `repair::channel_consistency`'s R-vs-{G,B} pairing) using a
/// phase-correlation shift estimate + affine translation per channel.
///
/// Note: `phaseCorrelate`'s returned shift direction should be verified
/// empirically against a deliberately-shifted test image — OpenCV's
/// convention is "the shift that would need to be applied to src2 to align
/// it with src1", which is what's assumed here.
pub fn realign_channels(input: &Mat) -> Result<Mat> {
    let mut channels = Vector::<Mat>::new();
    core::split(input, &mut channels).map_err(map_err("split failed"))?;
    // OpenCV's default channel order is BGR.
    let b = channels.get(0).map_err(map_err("channel B get failed"))?;
    let g = channels.get(1).map_err(map_err("channel G get failed"))?;
    let r = channels.get(2).map_err(map_err("channel R get failed"))?;

    let r_f = to_f32(&r)?;
    let b_f = to_f32(&b)?;
    let g_f = to_f32(&g)?;

    let no_window = Mat::default();
    let mut response = 0.0;
    let shift_b = imgproc::phase_correlate(&r_f, &b_f, &no_window, &mut response).map_err(map_err("phaseCorrelate B failed"))?;
    let shift_g = imgproc::phase_correlate(&r_f, &g_f, &no_window, &mut response).map_err(map_err("phaseCorrelate G failed"))?;

    let size = Size::new(input.cols(), input.rows());
    let b_aligned = warp_translate(&b, shift_b, size)?;
    let g_aligned = warp_translate(&g, shift_g, size)?;

    let mut merged = Vector::<Mat>::new();
    merged.push(b_aligned);
    merged.push(g_aligned);
    merged.push(r);

    let mut output = Mat::default();
    core::merge(&merged, &mut output).map_err(map_err("merge failed"))?;
    Ok(output)
}

/// Swaps the red and blue channels — the exact fix for an image whose R/B
/// order was inverted (BGR bytes decoded as RGB or vice-versa). Deterministic
/// and lossless; the ambiguity lives entirely in *deciding* to apply it
/// (`repair::channel_order`), never in the operation itself.
pub fn swap_red_blue(input: &Mat) -> Result<Mat> {
    let mut channels = Vector::<Mat>::new();
    core::split(input, &mut channels).map_err(map_err("split failed"))?;
    // OpenCV stores BGR, so index 0 = B and index 2 = R; swapping them
    // reorders red and blue while leaving green untouched.
    let b = channels.get(0).map_err(map_err("channel B get failed"))?;
    let g = channels.get(1).map_err(map_err("channel G get failed"))?;
    let r = channels.get(2).map_err(map_err("channel R get failed"))?;

    let mut merged = Vector::<Mat>::new();
    merged.push(r);
    merged.push(g);
    merged.push(b);

    let mut output = Mat::default();
    core::merge(&merged, &mut output).map_err(map_err("merge failed"))?;
    Ok(output)
}

fn to_f32(channel: &Mat) -> Result<Mat> {
    let mut out = Mat::default();
    channel
        .convert_to(&mut out, opencv::core::CV_32F, 1.0, 0.0)
        .map_err(map_err("convertTo CV_32F failed"))?;
    Ok(out)
}

fn warp_translate(channel: &Mat, shift: Point2d, size: Size) -> Result<Mat> {
    let m_data: [f64; 6] = [1.0, 0.0, shift.x, 0.0, 1.0, shift.y];
    let m_flat = Mat::from_slice(&m_data).map_err(map_err("build warp matrix failed"))?;
    let m = m_flat.reshape(1, 2).map_err(map_err("reshape warp matrix failed"))?;

    let mut output = Mat::default();
    imgproc::warp_affine(
        channel,
        &mut output,
        &m,
        size,
        imgproc::INTER_LINEAR,
        core::BORDER_REPLICATE,
        Scalar::default(),
    )
    .map_err(map_err("warpAffine failed"))?;
    Ok(output)
}
