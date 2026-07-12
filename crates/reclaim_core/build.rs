// Compiles the vendored wavelib (2D DWT primitives, see vendor/wavelib/COPYRIGHT
// for its BSD-3 license) plus our small denoising shim on top of it. OpenCV
// itself is linked via the `opencv` crate's own build script — nothing to do
// here for that part.
fn main() {
    let wavelib_dir = "vendor/wavelib";

    let mut build = cc::Build::new();
    build.include(wavelib_dir);

    for entry in std::fs::read_dir(format!("{wavelib_dir}/src")).expect("read wavelib/src") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("c") {
            build.file(&path);
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }

    build.file(format!("{wavelib_dir}/reclaim_wavelet_shim.c"));
    println!("cargo:rerun-if-changed={wavelib_dir}/reclaim_wavelet_shim.c");

    build.warnings(false).compile("reclaim_wavelib");
}
