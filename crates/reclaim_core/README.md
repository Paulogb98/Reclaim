# Reclaim Core

Rust engine behind the [Reclaim](../../README.md) desktop app: signature-based
file recovery, raw device access, file-integrity diagnostics, and real
OpenCV-backed image correction. Built as a `cdylib` and exposed to
Electron/Node through a plain C ABI (`src/ffi.rs`) — no Node-API/napi
bindings, so the library stays usable from any C-compatible caller.

This README covers the Rust engine's internals. For the Electron/React shell
and end-to-end architecture, see the [project root README](../../README.md).

## Prerequisites: OpenCV via vcpkg

The `correction/` module (below) binds real OpenCV algorithms through the
[`opencv`](https://crates.io/crates/opencv) crate. This needs OpenCV 4.x with
the `contrib` modules (`xphoto`, `ximgproc`) built and available, plus a
`libclang`/`clang` recent enough for MSVC's C++ standard library headers.
This is the single heaviest one-time setup in the project.

### 1. Install OpenCV via vcpkg

```bash
git clone https://github.com/microsoft/vcpkg C:/vcpkg
C:/vcpkg/bootstrap-vcpkg.bat
C:/vcpkg/vcpkg install "opencv4[core,contrib,nonfree,jpeg,png,tiff,webp]:x64-windows"
```

The explicit feature list matters: `opencv4`'s *default* vcpkg features
include `win32ui`/`directml`/`dshow`/`msmf`/`gapi`/`highgui`, none of which
this headless correction pipeline needs — and `win32ui` additionally requires
the ATL Visual Studio component, which most machines don't have installed.
The `core` pseudo-feature above explicitly opts out of those defaults.

### 2. Install a compatible LLVM/Clang

Do **not** use `vcpkg install llvm` — it builds LLVM from source (very slow)
and also needs the ATL component. Instead grab a prebuilt Windows LLVM
installer and install it to a local, non-admin path:

```bash
# Download LLVM-19.1.7-win64.exe from
# https://github.com/llvm/llvm-project/releases/tag/llvmorg-19.1.7
LLVM-19.1.7-win64.exe /S /D=C:\tools\llvm19
```

The exact version matters, not just "recent": LLVM 18.x is too old for the
installed MSVC toolset's `<yvals_core.h>` minimum-supported-Clang check
(`error STL1000: Unexpected compiler version, expected Clang 19.0.0 or
newer`), while LLVM 21.x segfaults inside `opencv-binding-generator`
(a pre-1.0 crate, ABI-sensitive to the exact libclang version). LLVM 19.1.x
is the version the generator's own code has a documented workaround for.

### 3. Point cargo at both

The project root's `.cargo/config.toml` sets this up already — adjust the
paths if your local install locations differ:

```toml
[env]
VCPKG_ROOT = "C:/vcpkg"
VCPKGRS_DYNAMIC = "1"
VCPKGRS_TRIPLET = "x64-windows"
LIBCLANG_PATH = "C:/tools/llvm19/bin"
CLANG_PATH = "C:/tools/llvm19/bin/clang.exe"
```

`LIBCLANG_PATH` is the standard `bindgen`/`clang-sys` variable for finding
`libclang.dll`. `CLANG_PATH` is a separate, less commonly needed variable:
`opencv-binding-generator` additionally shells out to the `clang` executable
itself (not just the library), and `clang-sys` reads this exact env var to
find it without requiring LLVM on the system `PATH`.

## Build

```bash
cargo build --release
```

Produces `target/release/image_recovery.dll` (Windows) / `libimage_recovery.so`
(Linux) / `libimage_recovery.dylib` (macOS). From the project root, `npm run
build:core` builds this crate and copies the result into
`vendor/reclaim_core/`. First build compiles OpenCV's bindings (a few
minutes); subsequent builds are incremental.

## Modules

- **`recovery/`** — signature-based scanning engine
  - `scanner.rs` — `FileRecoveryEngine`: reads a raw device block-by-block, matches file-format signatures, carves and reconstructs files. Exposes `cancel_handle()`/`stats_handle()` so a long-running scan can be polled/cancelled from another thread (see `ffi.rs`'s handle registry).
  - `carver.rs`, `reconstructor.rs`, `validator.rs` — carving strategy, JPEG/PNG reconstruction, structural validation
  - `checkpoint.rs`, `checkpoint_manager.rs` — resumable-scan checkpoints
- **`repair/`** — the diagnostic checks used by the Diagnóstico tab, each with a `pub fn analyze_file(path) -> Result<XReport>` and a report struct with a uniform `pass: bool`:
  - `integrity.rs` — header/footer/structure validation + SHA-256
  - `entropy.rs` — per-block Shannon entropy, corruption-region detection (informational only — never triggers a correction on its own, see `correction/pipeline.rs`)
  - `chromatic.rs` — two chroma faults in one pass: **channel collapse** (per-channel histogram entropy / dominant-bin) **and a global colour cast** via a grey-world estimate restricted to near-neutral, non-clipped pixels (their mean bias off grey *is* the cast); reports `cast { strength, hue, neutral_fraction, … }`
  - `dynamic_range.rs` — luma clipping and tonal-range analysis
  - `structural.rs` — **proxy** for JPEG MCU/scan-block alignment: measures 8×8 pixel block-boundary discontinuity on the decoded image, since `jpeg-decoder` doesn't expose raw pre-IDCT MCU boundaries. Not a bit-exact check.
  - `compression_artifacts.rs` — **proxy** for DCT-coefficient anomalies: re-derives approximate coefficients with a small forward 8×8 DCT-II over decoded pixels (original pre-quantization coefficients aren't available from `jpeg-decoder`), then flags blocks with anomalous high-frequency energy.
  - `channel_consistency.rs` — pairwise Pearson correlation **and** a real phase-correlation shift estimate `(dx, dy)` per channel pair (via `correction::opencv_util`), so "ghosting" is detected from actual spatial misalignment, not just a correlation drop
  - `channel_order.rs` — heuristic red/blue channel-swap detector (`warm_ratio` over chromatic pixels); only ever a **recommendation** behind a before/after preview, never auto-applied, since detecting a swap from a single image is inherently ambiguous
  - `pixel_integrity.rs` — reuses `compression_artifacts`'s block grid but flags **spatially clustered** outlier bands instead of a global outlier fraction, catching corruption that blends under the global check's threshold (especially after a structural-repair re-encode's own error concealment)
  - `fixer.rs` — `FileFixer`: JPEG SOI/EOI repair, PNG IEND repair, generic footer repair (the one correction the diagnostics module does itself, since it's needed before a file can even decode into a Mat)
- **`correction/`** — real image-correction algorithms, mostly thin wrappers over OpenCV, used by both the Diagnóstico tab's smart pipeline and the manual Reparo tab:
  - `opencv_util.rs` — shared Mat/file helpers (`read_bgr`, `write_mat`, channel-plane extraction, phase correlation, `encode_thumbnail_data_uri` — decodes recovered-file bytes straight from memory and re-encodes a small JPEG data URI for the Scanning/Results previews)
  - `white_balance.rs` — gray-world white balance (`xphoto::GrayworldWB`)
  - `contrast.rs` — CLAHE on the LAB L-channel (`apply_clahe_with_limit(input, clip_limit)`, default 2.0), per-channel histogram equalization
  - `denoise.rs` — BM3D (`apply_bm3d(input, h)`, default `h` 1.0), guided filter (`apply_guided_filter(input, radius, eps)`, default 8/100.0), anisotropic diffusion (`apply_anisotropic_diffusion(input, iterations)`, default 20), edge-preserving "deblocking" (`apply_deblock(input, sigma_r)`, default 0.4 — `photo::edgePreservingFilter`, OpenCV has no function literally named deblocking)
  - `geometry.rs` — channel realignment: phase correlation to estimate shift, `warpAffine` to register B/G onto R
  - `band_repair.rs` — pixel-domain fix for the full-width horizontal colour/brightness bands left by a corrupted JPEG scan (`repair_bands`): finds rows whose per-channel mean snaps away from a locally-smoothed baseline, groups them into bands, rebuilds each by vertical interpolation between the nearest clean rows
  - `restoration.rs` — inpainting of small fully-clipped regions (`photo::inpaint`), CLAHE-based highlight/shadow recovery (not an HDR tonemap — that solves a different problem)
  - `refine.rs` — unsharp-mask sharpening (`apply_sharpen(input, amount)`, default 0.6 — composed from `GaussianBlur` + `addWeighted`, OpenCV has no dedicated sharpen call), classical 2× super-resolution (Lanczos resize + sharpen, no deep learning/model files)
  - `wavelet.rs` — wavelet denoising (`apply_wavelet_denoise(input, levels)`, default 2). OpenCV has **no** built-in wavelet transform in core or contrib, so this binds a small vendored C library instead (see below) rather than reimplementing a DWT from scratch
  - `pipeline.rs` — `run_smart_repair`: the "smart" auto-repair used by the Diagnóstico tab (see below); always calls `apply_by_id` with `Value::Null`, so every algorithm above must default to the same value that used to be hardcoded
  - `mod.rs` — `apply_by_id(algorithm_id, mat, params)`, the string-id dispatch table shared by the pipeline and the manual Reparo tab's per-algorithm calls (ids mirror `src/data/correctionAlgorithms.js` on the JS side). `params` is a `serde_json::Value` carrying optional per-algorithm tuning knobs (`clip_limit`, `strength`, `radius`, `eps`, `iterations`, `sigma_r`, `levels`, `amount` — see the schema in `src/data/correctionAlgorithmParams.js`); missing or wrong-typed keys fall back to the defaults noted above via the `param_f64`/`param_i32` helpers
- **`mcu/`** — baseline-JPEG MCU repair engine, a Rust port of [JPEG Visual Repair Tool](https://github.com/albmac/JPEGVisualRepairTool) (JVRT) by Alberto Maccioni, GPLv3 (see `mod.rs`'s header for the full attribution note):
  - `jpeg.rs` — parses the JFIF container down to the entropy-coded scan byte range
  - `codec.rs` — bit-level entropy decode/re-encode of the scan into per-MCU coefficient blocks, tolerating corruption
  - `repair_ops.rs` — DC re-baseline (removes corruption colour/brightness bands), manual MCU insert/delete realignment, silent-break detection
  - `mod.rs` — `analyze()` (parse + decode + report, read-only) and `repair()` (apply `RepairOps` and re-encode); Progressive/arithmetic JPEGs are detected and reported as unsupported (JVRT has the same limitation)
- **`device/`** — raw device access, per-platform (`platform/windows.rs`, `linux.rs`, `macos.rs`)
  - `list_devices()` enumerates drives; on Windows it also calls `GetDiskFreeSpaceExW`/`GetDriveTypeW` for real free/total space and removable-media detection
  - `RawDeviceReader` opens a raw device handle for scanning (`\\.\<Letter>:` on Windows) — requires Administrator/root
- **`health.rs`** — pre-flight checks (device access, output directory, disk space, memory, permissions)
- **`security.rs`** — path-traversal / drive-path validation
- **`formats.rs` / `formats_cache.rs` / `file_headers.rs`** — the file-format signature registry (JPEG, PNG, BMP, GIF, PDF, ZIP)
- **`ffi.rs`** — every function exposed across the C ABI (see below)

### The vendored `wavelib`

`vendor/wavelib/` is a copy of [rafat/wavelib](https://github.com/rafat/wavelib)
(BSD-3, see `vendor/wavelib/COPYRIGHT`), a small C library providing 2D DWT
primitives (`wt2_init`, `dwt2`, `idwt2`, `getWT2Coeffs`). `vendor/wavelib/reclaim_wavelet_shim.c`
is a thin layer on top implementing the actual denoising recipe (universal/
VisuShrink soft-thresholding of the detail sub-bands — the standard approach
from Donoho & Johnstone 1994) — the shim doesn't reimplement the wavelet
transform itself, just the well-known thresholding step. `build.rs` compiles
all of it via the `cc` crate into the final cdylib; `correction/wavelet.rs`
calls it through a plain `extern "C"` declaration, same pattern as the rest
of this crate's own FFI surface.

## The smart repair pipeline (`correction/pipeline.rs`)

`run_smart_repair(input_path, output_path)` replaces the old "one repair
button fixes everything" behavior:

1. Runs all 7 indexed diagnostics (0 integrity … 6 channel consistency).
2. Structure: if check 0 (integrity) failed, runs `FileFixer::repair_file`
   first — nothing else can decode into a Mat without valid structure.
3. Band repair: if check 2 (chromatic), 4 (structural), or 6 (channel
   consistency) failed, runs `band_repair` (the full-width corruption-band
   fix, see above) — this is what actually makes a recovered photo look
   repaired, and it removes the very anomalies that would otherwise trip the
   later stages into applying destructive global colour ops. The frame is
   then re-diagnosed so every later stage decides against the *current*
   state, not the pre-repair one.
4. Geometry: if channel consistency still fails, runs `channel_realign`.
5. Noise/artifacts: if structural or compression-artifacts still fail, runs
   `denoise_bm3d`. Entropy (check 1) alone never triggers this stage — it's
   only corroborating evidence, entropy in isolation doesn't indicate
   corruption.
6. Color/contrast: chromatic failure → `white_balance` only (per-channel
   histogram equalization is globally destructive on a real photo, so it
   stays a manual-only Reparo-tab choice); dynamic-range failure → `clahe` +
   `inpaint_clipped`.
7. Refinement: `sharpen` only if the denoise stage ran (to counter
   softness). `super_resolution` is deliberately excluded from the automatic
   pipeline — it changes the image's dimensions, so it's opt-in only via the
   manual Reparo tab.
8. Re-runs all 7 diagnostics on the result and returns
   `{diagnostics_before, corrections_applied, corrections_skipped,
   diagnostics_after, pixel_integrity_before, pixel_integrity_after}` —
   `pixel_integrity` is an independent, non-indexed signal (see
   `pixel_integrity.rs` above) since a structural-repair re-encode's own
   error concealment can make a genuinely still-broken photo diagnose as
   healthy on every one of the 7 indexed checks.

## FFI surface (`src/ffi.rs`)

All functions are `#[no_mangle] extern "C"`. Functions returning data return a
JSON-encoded `*mut c_char`, which the caller must release via
`free_string_c` (the Electron bridge does this automatically via koffi's
`disposable` wrapper — see `../../electron/native/reclaimCore.js`).

| Function | Signature | Notes |
|---|---|---|
| `recover_files_c` | `(drive, output, format) -> c_int` | Blocking, one-shot scan. Superseded by the handle-based functions below for anything the UI needs progress/cancel for. |
| `start_recovery_c` | `(drive, output, format) -> u64` | `format` is a comma-separated list of registered format names (e.g. `"jpeg,png"`) — every one is matched in the same disk pass (`FileRecoveryEngine::formats`, resolved once in `new()`). Spawns the scan on a background thread, returns a handle (0 = failed to start) |
| `poll_recovery_c` | `(handle) -> JSON` | `{found, bytes, elapsed, errors, done, error, thumbnails}` — `thumbnails` is up to `MAX_STORED_THUMBNAILS` (60) `{file_number, filename, thumbnail}` entries, `thumbnail` a `data:image/jpeg;base64,...` URI generated best-effort from each recovered file's carved bytes |
| `cancel_recovery_c` | `(handle) -> c_int` | Sets a cooperative cancel flag checked at the top of the scan loop |
| `free_recovery_c` | `(handle) -> c_int` | Joins the thread and releases the handle — call only after `poll` reports `done: true` |
| `list_devices_c` | `() -> JSON` | Array of `{name, path, total_size, free_size, sector_size, is_removable}` |
| `health_check_c` | `(drive, output_dir) -> JSON` | Device access, output dir, disk space, memory, permissions |
| `check_integrity_c` | `(file_path) -> JSON` | Diagnostic check 0 |
| `compute_entropy_c` | `(file_path) -> JSON` | Diagnostic check 1 |
| `analyze_chromatic_c` | `(file_path) -> JSON` | Diagnostic check 2 |
| `analyze_dynamic_range_c` | `(file_path) -> JSON` | Diagnostic check 3 |
| `analyze_structural_c` | `(file_path) -> JSON` | Diagnostic check 4 (proxy, see above) |
| `analyze_compression_artifacts_c` | `(file_path) -> JSON` | Diagnostic check 5 (proxy, see above) |
| `analyze_channel_consistency_c` | `(file_path) -> JSON` | Diagnostic check 6 (correlation + shift) |
| `analyze_channel_order_c` | `(file_path) -> JSON` | Red/blue channel-swap heuristic (recommendation only, see `channel_order.rs`) |
| `analyze_mcu_c` | `(file_path) -> JSON` | Read-only MCU/bitstream analysis for the MCU Repair screen — `McuReport` with error/suspect MCU positions |
| `repair_mcu_c` | `(file_path, output_path, ops_json) -> JSON` | Applies `RepairOps` (`fix_colors`, `fix_luma`, per-break `shifts`, `threshold`, …) and re-encodes a valid baseline JPEG |
| `repair_file_c` | `(input_path, output_path) -> JSON` | Structural repair only (header/footer) |
| `run_smart_repair_c` | `(input_path, output_path) -> JSON` | The smart pipeline described above |
| `apply_correction_c` | `(algorithm_id, input_path, output_path, params_json) -> JSON` | Runs exactly one named correction — see `correction::apply_by_id` for valid ids and `params_json`'s supported keys per algorithm |
| `validate_file_c` | `(file_path) -> JSON` | Format detection + structural validation |
| `list_supported_formats_c` | `() -> JSON` | Registered format list |
| `free_string_c` | `(ptr) -> void` | Releases a string returned by any of the above |

### A note on the "proxy" reports and algorithms

`analyze_structural_c`, `analyze_compression_artifacts_c` and their
corresponding corrections intentionally document their own limitation:
`jpeg-decoder` decodes straight to pixel buffers and never exposes the
pre-IDCT MCU boundaries or DCT coefficients a bit-exact implementation would
need. These instead work from the *decoded* image — measuring block-boundary
pixel discontinuity, re-deriving approximate coefficients with a small custom
DCT — which is a real, useful signal, just not a byte-exact reconstruction of
the original JPEG encoding process.

## Testing

`cargo test --manifest-path crates/reclaim_core/Cargo.toml` runs a small unit
suite covering what's practical without a disk/OpenCV image fixture:

- `formats.rs` — registry lookup, header-based `detect_format`, `list_names`
- `models.rs` — `RecoveryStats::push_thumbnail` respecting `MAX_STORED_THUMBNAILS`, and that `Clone` copies the thumbnail buffer
- `correction/mod.rs` — the `param_f64`/`param_i32` defaulting helpers (absent key, wrong type, present value, `Value::Null`)

Everything that needs a real raw device or a real OpenCV-decodable image
(the recovery scan loop, the diagnostic analyzers, the correction algorithms
themselves, thumbnail generation) still needs manual verification: run a
check against a known-good image and a deliberately corrupted/degraded one
(truncated file, manually shifted color channel, blown-out highlights) and
confirm `pass` flips accordingly, then confirm `run_smart_repair_c`'s
`diagnostics_after` shows the same check passing post-repair. See the
Electron app's README for the end-to-end flow.
