use crate::errors::{RecoveryError, Result};
use opencv::core::{Mat, Size, Vector};
use opencv::{core, imgproc, prelude::*};

fn map_err(context: &'static str) -> impl Fn(opencv::Error) -> RecoveryError {
    move |e| RecoveryError::Other(format!("{context}: {e}"))
}

/// CLAHE applied to the L channel in LAB space (so color balance isn't
/// disturbed), with a caller-chosen clip limit. Shared by the "clahe"
/// correction (`correction::apply_by_id`, clip limit from the manual Reparo
/// tab's params or the default 2.0) and `restoration::tone_map_clipping`
/// (same recipe, stronger clip limit for pulling back highlight/shadow
/// separation).
pub(crate) fn apply_clahe_with_limit(input: &Mat, clip_limit: f64) -> Result<Mat> {
    let mut lab = Mat::default();
    imgproc::cvt_color(input, &mut lab, imgproc::COLOR_BGR2Lab, 0, core::AlgorithmHint::ALGO_HINT_DEFAULT)
        .map_err(map_err("cvtColor BGR2Lab failed"))?;

    let mut channels = Vector::<Mat>::new();
    core::split(&lab, &mut channels).map_err(map_err("split failed"))?;

    let mut clahe = imgproc::create_clahe(clip_limit, Size::new(8, 8)).map_err(map_err("create_clahe failed"))?;
    let mut l_eq = Mat::default();
    clahe
        .apply(&channels.get(0).map_err(map_err("channel 0 get failed"))?, &mut l_eq)
        .map_err(map_err("CLAHE apply failed"))?;
    channels.set(0, l_eq).map_err(map_err("set channel 0 failed"))?;

    let mut merged = Mat::default();
    core::merge(&channels, &mut merged).map_err(map_err("merge failed"))?;

    let mut output = Mat::default();
    imgproc::cvt_color(&merged, &mut output, imgproc::COLOR_Lab2BGR, 0, core::AlgorithmHint::ALGO_HINT_DEFAULT)
        .map_err(map_err("cvtColor Lab2BGR failed"))?;
    Ok(output)
}

/// Per-channel histogram equalization directly on B/G/R (unlike CLAHE this
/// isn't luma-only, matching the "recalibração por canal" the diagnostic
/// copy already promises for the chromatic-distribution check).
pub fn apply_histogram_eq(input: &Mat) -> Result<Mat> {
    let mut channels = Vector::<Mat>::new();
    core::split(input, &mut channels).map_err(map_err("split failed"))?;

    let mut eq_channels = Vector::<Mat>::new();
    for i in 0..channels.len() {
        let ch = channels.get(i).map_err(map_err("channel get failed"))?;
        let mut eq = Mat::default();
        imgproc::equalize_hist(&ch, &mut eq).map_err(map_err("equalizeHist failed"))?;
        eq_channels.push(eq);
    }

    let mut output = Mat::default();
    core::merge(&eq_channels, &mut output).map_err(map_err("merge failed"))?;
    Ok(output)
}
