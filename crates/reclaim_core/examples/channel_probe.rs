// Smoke test for the R/B channel-swap detector + corrector added for the MCU
// Repair screen. Not part of the shipped product.
//
//   cargo run --release --example channel_probe -- <input.jpg> <swapped_out.jpg>
//
// Prints the ChannelOrderAnalyzer report for the input, applies the `swap_rb`
// corrector, writes the swapped image, and re-analyzes it — the red/blue means
// (and the swap verdict) should flip, confirming both halves work end to end.
use image_recovery::correction::apply_by_id;
use image_recovery::correction::opencv_util;
use image_recovery::repair::ChannelOrderAnalyzer;
use serde_json::Value;

fn report(path: &str) -> Value {
    let r = ChannelOrderAnalyzer::analyze_file(path).expect("analyze failed");
    serde_json::to_value(&r).unwrap()
}

fn show(tag: &str, v: &Value) {
    println!(
        "{tag}: swapped={}  confidence={:.2}  warm_ratio={:.3}  r_mean={:.1}  g_mean={:.1}  b_mean={:.1}  pass={}",
        v["likely_swapped"], v["confidence"].as_f64().unwrap_or(0.0),
        v["warm_ratio"].as_f64().unwrap_or(0.0),
        v["r_mean"].as_f64().unwrap_or(0.0),
        v["g_mean"].as_f64().unwrap_or(0.0),
        v["b_mean"].as_f64().unwrap_or(0.0),
        v["pass"],
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let input = args.get(1).expect("usage: channel_probe <input> <swapped_out>");
    let output = args.get(2).expect("usage: channel_probe <input> <swapped_out>");

    let before = report(input);
    show("INPUT ", &before);

    let mat = opencv_util::read_bgr(input).expect("read failed");
    let swapped = apply_by_id("swap_rb", &mat, &Value::Null).expect("swap_rb failed");
    opencv_util::write_mat(output, &swapped).expect("write failed");
    println!("wrote swapped image -> {output}");

    let after = report(output);
    show("SWAPPED", &after);

    let (rb, ra) = (before["r_mean"].as_f64().unwrap(), after["r_mean"].as_f64().unwrap());
    let (bb, ba) = (before["b_mean"].as_f64().unwrap(), after["b_mean"].as_f64().unwrap());
    let ok = (rb - ba).abs() < 0.001 && (bb - ra).abs() < 0.001;
    println!("\nR/B means exchanged after swap_rb: {}", if ok { "YES (correct)" } else { "NO (!!)" });
}
