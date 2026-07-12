// Dev probe for the baseline-JPEG MCU repair engine. Not shipped.
//
//   cargo run --release --example mcu_probe -- <input.jpg> <output.jpg>
//
// Prints the analyze report, runs repair (auto DC re-sync + optional shift via
// MCU_SHIFT env), writes the output, then re-decodes the output with the
// `image` crate to prove it is a valid JPEG.
use image_recovery::mcu;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let input = args.get(1).expect("usage: mcu_probe <input> <output>");
    let output = args.get(2).expect("usage: mcu_probe <input> <output>");

    let a = mcu::analyze(input).expect("analyze failed");
    println!(
        "ANALYZE {}\n  baseline={} reason={:?}\n  {}x{} MCU {}x{}px grid {}x{} restart={} mcus={} errors={}",
        input, a.baseline, a.unsupported_reason, a.width, a.height, a.mcu_w, a.mcu_h,
        a.mcus_per_row, a.mcu_rows, a.restart_interval, a.mcu_count, a.error_count,
    );
    if !a.baseline {
        println!("  -> not baseline, skipping repair");
        return;
    }

    let shift: i32 = std::env::var("MCU_SHIFT").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let fix_colors = std::env::var("FIX_COLORS").map(|v| v != "0").unwrap_or(true);
    let fix_luma = std::env::var("FIX_LUMA").map(|v| v != "0").unwrap_or(true);
    let threshold: f64 = std::env::var("THRESH").ok().and_then(|s| s.parse().ok()).unwrap_or(8.0);
    let ops = mcu::RepairOps { fix_colors, fix_luma, shift, shift_at_mcu: -1, threshold, ..Default::default() };
    let r = mcu::repair(input, output, &ops).expect("repair failed");
    println!("REPAIR -> {}\n  applied={:?} errors_after={}", output, r.applied, r.error_count);

    match image::open(output) {
        Ok(img) => {
            let (w, h) = (img.width(), img.height());
            println!("VALID JPEG: re-decoded {output} as {w}x{h}");
        }
        Err(e) => println!("!!! output did NOT decode: {e}"),
    }
}
