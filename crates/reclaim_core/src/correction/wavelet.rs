use crate::errors::{RecoveryError, Result};
use opencv::core::{Mat, Vector};
use opencv::{core, prelude::*};
use std::ffi::CString;
use std::os::raw::{c_char, c_double, c_int};

// Implemented in vendor/wavelib/reclaim_wavelet_shim.c, compiled by build.rs
// (2D DWT via the vendored wavelib + universal/VisuShrink soft-thresholding
// on the detail sub-bands — see that file for the algorithm).
extern "C" {
    fn reclaim_wavelet_denoise_channel(
        data: *mut c_double,
        rows: c_int,
        cols: c_int,
        levels: c_int,
        wavelet_name: *const c_char,
    ) -> c_int;
}

const WAVELET_NAME: &str = "db4";

fn map_err(context: &'static str) -> impl Fn(opencv::Error) -> RecoveryError {
    move |e| RecoveryError::Other(format!("{context}: {e}"))
}

/// `levels` is the DWT decomposition depth (default 2 — higher denoises more
/// aggressively at the cost of fine detail).
pub fn apply_wavelet_denoise(input: &Mat, levels: i32) -> Result<Mat> {
    let rows = input.rows();
    let cols = input.cols();

    let mut channels = Vector::<Mat>::new();
    core::split(input, &mut channels).map_err(map_err("split failed"))?;

    let wname = CString::new(WAVELET_NAME).expect("static wavelet name has no NUL bytes");

    let mut denoised = Vector::<Mat>::new();
    for i in 0..channels.len() {
        let channel = channels.get(i).map_err(map_err("channel get failed"))?;
        let mut buf = channel_to_f64(&channel, rows, cols)?;

        let status = unsafe {
            reclaim_wavelet_denoise_channel(buf.as_mut_ptr(), rows, cols, levels, wname.as_ptr())
        };
        if status != 0 {
            return Err(RecoveryError::Other(format!(
                "wavelet denoise failed (status {status})"
            )));
        }

        denoised.push(f64_to_channel(&buf, rows, cols)?);
    }

    let mut output = Mat::default();
    core::merge(&denoised, &mut output).map_err(map_err("merge failed"))?;
    Ok(output)
}

fn channel_to_f64(channel: &Mat, rows: i32, cols: i32) -> Result<Vec<f64>> {
    let mut buf = Vec::with_capacity((rows * cols) as usize);
    for y in 0..rows {
        for x in 0..cols {
            let v: u8 = *channel
                .at_2d::<u8>(y, x)
                .map_err(map_err("pixel read failed"))?;
            buf.push(v as f64);
        }
    }
    Ok(buf)
}

fn f64_to_channel(buf: &[f64], rows: i32, cols: i32) -> Result<Mat> {
    let mut out = Mat::new_rows_cols_with_default(rows, cols, opencv::core::CV_8UC1, opencv::core::Scalar::all(0.0))
        .map_err(map_err("channel allocation failed"))?;
    for y in 0..rows {
        for x in 0..cols {
            let v = buf[(y * cols + x) as usize].clamp(0.0, 255.0) as u8;
            *out
                .at_2d_mut::<u8>(y, x)
                .map_err(map_err("pixel write failed"))? = v;
        }
    }
    Ok(out)
}
