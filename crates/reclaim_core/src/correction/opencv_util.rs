// Shared OpenCV helpers used by both the correction modules and the
// channel-consistency diagnostic (which needs phase correlation to detect
// real channel shift, not just color correlation).
use crate::errors::{RecoveryError, Result};
use base64::Engine;
use opencv::core::{Mat, MatTraitConst, Vector};
use opencv::{imgcodecs, imgproc};

fn map_cv_err(context: &str) -> impl Fn(opencv::Error) -> RecoveryError + '_ {
    move |e| RecoveryError::Other(format!("{context}: {e}"))
}

/// Loads an image file straight into an OpenCV BGR Mat (CV_8UC3).
///
/// `IMREAD_IGNORE_ORIENTATION` is deliberate: OpenCV otherwise bakes in the
/// EXIF orientation tag on decode, which silently rotates (and transposes the
/// dimensions of) phone photos. A repair pass must preserve the recovered
/// file's stored pixel geometry — the diagnostics read raw pixels too (via the
/// `image` crate, which ignores EXIF) — so ignore orientation here to keep the
/// whole pipeline consistent and to never change the image's dimensions.
pub fn read_bgr(path: &str) -> Result<Mat> {
    let mat = imgcodecs::imread(path, imgcodecs::IMREAD_COLOR | imgcodecs::IMREAD_IGNORE_ORIENTATION)
        .map_err(map_cv_err("Failed to decode image with OpenCV"))?;
    if mat.empty() {
        return Err(RecoveryError::InvalidFile {
            reason: format!("OpenCV could not decode: {path}"),
        });
    }
    Ok(mat)
}

/// Writes a Mat back out to disk, format inferred from the output extension.
pub fn write_mat(path: &str, mat: &Mat) -> Result<()> {
    imgcodecs::imwrite(path, mat, &opencv::core::Vector::new())
        .map_err(map_cv_err("Failed to encode/write image with OpenCV"))?;
    Ok(())
}

/// Extracts a single RGB channel (0=R, 1=G, 2=B) from a decoded `image`-crate
/// buffer as a 32-bit float single-channel Mat, suitable for
/// `imgproc::phase_correlate` (which requires CV_32F input).
pub fn channel_plane_f32(rgb: &image::RgbImage, channel: usize) -> Result<Mat> {
    let (w, h) = (rgb.width() as i32, rgb.height() as i32);
    let data: Vec<f32> = rgb.pixels().map(|p| p[channel] as f32).collect();
    let flat = Mat::from_slice(&data).map_err(map_cv_err("Failed to wrap channel plane"))?;
    let mat = flat
        .reshape(1, h)
        .map_err(map_cv_err("Failed to reshape channel plane"))?;
    debug_assert_eq!(mat.cols(), w);
    mat.try_clone().map_err(map_cv_err("Failed to clone channel plane"))
}

/// Estimates the (dx, dy) translational shift between two single-channel
/// float planes via phase correlation (sub-pixel accurate for small shifts).
pub fn estimate_shift(a: &Mat, b: &Mat) -> Result<(f64, f64)> {
    let mut response = 0.0f64;
    let no_window = Mat::default();
    let point = imgproc::phase_correlate(a, b, &no_window, &mut response)
        .map_err(map_cv_err("phase_correlate failed"))?;
    Ok((point.x, point.y))
}

/// Decodes a recovered file straight from its in-memory bytes, downscales it
/// to fit within `max_dim` on its longest side, and re-encodes as a small JPEG
/// data URI — used to give the scanning/results UI a real preview instead of
/// a placeholder tile, without ever writing an intermediate file to disk.
/// Best-effort by design: the caller skips the preview on any error rather
/// than failing the recovery of the underlying file.
pub fn encode_thumbnail_data_uri(data: &[u8], max_dim: i32) -> Result<String> {
    let encoded = Vector::from_slice(data);
    let mat = imgcodecs::imdecode(&encoded, imgcodecs::IMREAD_COLOR)
        .map_err(map_cv_err("Failed to decode recovered file for thumbnail"))?;
    if mat.empty() {
        return Err(RecoveryError::InvalidFile {
            reason: "OpenCV could not decode recovered file for thumbnail".to_string(),
        });
    }

    let (w, h) = (mat.cols(), mat.rows());
    let longest = w.max(h) as f64;
    let scale = if longest > max_dim as f64 { max_dim as f64 / longest } else { 1.0 };
    let new_size = opencv::core::Size::new(
        ((w as f64) * scale).round().max(1.0) as i32,
        ((h as f64) * scale).round().max(1.0) as i32,
    );

    let mut resized = Mat::default();
    imgproc::resize(&mat, &mut resized, new_size, 0.0, 0.0, imgproc::INTER_AREA)
        .map_err(map_cv_err("Failed to resize thumbnail"))?;

    let mut buf = Vector::<u8>::new();
    imgcodecs::imencode(".jpg", &resized, &mut buf, &Vector::new())
        .map_err(map_cv_err("Failed to encode thumbnail"))?;

    Ok(format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(buf.as_slice()),
    ))
}
