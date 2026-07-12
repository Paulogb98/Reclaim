// Manual probe used to characterize and validate the repair pipeline against
// a real recovered-but-corrupted photo. Not part of the shipped product.
//
//   cargo run --release --example repair_probe -- <input.jpg> <output.jpg>
//
// Prints each diagnostic's pass/fail before and after smart repair, which
// corrections ran, and the input vs output pixel dimensions (to catch the
// pipeline silently rotating/transposing the image via baked-in EXIF).
use image_recovery::correction::band_repair::flagged_row_count;
use image_recovery::correction::pipeline::run_smart_repair;
use opencv::core::{Mat, MatTraitConst};
use opencv::imgcodecs;

fn load(path: &str) -> Mat {
    // IGNORE_ORIENTATION so we see the true stored pixel geometry, not the
    // EXIF-rotated one.
    imgcodecs::imread(path, imgcodecs::IMREAD_COLOR | imgcodecs::IMREAD_IGNORE_ORIENTATION)
        .unwrap_or_default()
}

fn dims(path: &str) -> (i32, i32) {
    let m = load(path);
    (m.cols(), m.rows())
}

fn bands(path: &str) -> usize {
    flagged_row_count(&load(path)).unwrap_or(0)
}

fn pass_line(reports: &[serde_json::Value]) -> String {
    reports
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let p = r.get("pass").and_then(|p| p.as_bool()).unwrap_or(true);
            format!("{i}:{}", if p { "ok" } else { "FAIL" })
        })
        .collect::<Vec<_>>()
        .join("  ")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let input = args.get(1).expect("usage: repair_probe <input> <output>");
    let output = args.get(2).expect("usage: repair_probe <input> <output>");

    let (iw, ih) = dims(input);
    let in_bands = bands(input);
    println!("INPUT  dims: {iw} x {ih}   flagged band rows: {in_bands}   ({input})");

    let report = run_smart_repair(input, output).expect("smart repair failed");

    println!("\nBEFORE: {}", pass_line(&report.diagnostics_before));
    println!("AFTER : {}", pass_line(&report.diagnostics_after));
    println!("\nAPPLIED : {:?}", report.corrections_applied);
    println!("SKIPPED : {:?}", report.corrections_skipped);

    let cluster = |v: &serde_json::Value| -> String {
        let pass = v.get("pass").and_then(|p| p.as_bool()).unwrap_or(true);
        let bands = v.get("corrupted_band_count").and_then(|n| n.as_u64()).unwrap_or(0);
        let total = v.get("total_bands").and_then(|n| n.as_u64()).unwrap_or(0);
        format!("{} ({bands}/{total} bands)", if pass { "ok" } else { "CLUSTER DETECTED" })
    };
    println!(
        "\nPIXEL INTEGRITY (spatial-clustering check, independent of the 7-check array): before={}  after={}",
        cluster(&report.pixel_integrity_before),
        cluster(&report.pixel_integrity_after),
    );

    if std::env::var("REPAIR_PROBE_VERBOSE").is_ok() {
        println!("\ncheck5 (compression_artifacts) BEFORE: {}", report.diagnostics_before[5]);
        println!("check5 (compression_artifacts) AFTER : {}", report.diagnostics_after[5]);
        println!("pixel_integrity BEFORE: {}", report.pixel_integrity_before);
        println!("pixel_integrity AFTER : {}", report.pixel_integrity_after);
    }

    let (ow, oh) = dims(output);
    let out_bands = bands(output);
    println!("\nOUTPUT dims: {ow} x {oh}   flagged band rows: {out_bands}");
    println!("BANDS: {in_bands} -> {out_bands}");
    if (ow, oh) != (iw, ih) {
        println!(">>> GEOMETRY CHANGED (input {iw}x{ih} -> output {ow}x{oh})");
    } else {
        println!(">>> geometry preserved");
    }
}
