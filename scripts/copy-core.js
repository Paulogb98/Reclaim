// Copies the compiled reclaim_core cdylib from crates/reclaim_core into
// vendor/reclaim_core/, where electron/main.js and electron-builder's
// `extraResources` expect to find it. On Windows this also copies the
// OpenCV + third-party runtime DLLs from vcpkg's dynamic build (the crate
// links OpenCV dynamically — VCPKGRS_DYNAMIC=1 — so image_recovery.dll can't
// load without them next to it).
const path = require('node:path');
const fs = require('node:fs');

const CORE_DIR = path.join(__dirname, '../crates/reclaim_core');
const VENDOR_DIR = path.join(__dirname, '../vendor/reclaim_core');
const VCPKG_BIN_DIR = process.env.VCPKG_ROOT
  ? path.join(process.env.VCPKG_ROOT, 'installed/x64-windows/bin')
  : 'C:/vcpkg/installed/x64-windows/bin';

const LIB_NAME_BY_PLATFORM = {
  win32: 'image_recovery.dll',
  linux: 'libimage_recovery.so',
  darwin: 'libimage_recovery.dylib',
};

function copyRuntimeDlls() {
  if (!fs.existsSync(VCPKG_BIN_DIR)) {
    console.warn(`vcpkg bin dir not found at ${VCPKG_BIN_DIR} — skipping OpenCV runtime DLL copy.`);
    return;
  }
  let count = 0;
  for (const file of fs.readdirSync(VCPKG_BIN_DIR)) {
    if (!file.toLowerCase().endsWith('.dll')) continue;
    fs.copyFileSync(path.join(VCPKG_BIN_DIR, file), path.join(VENDOR_DIR, file));
    count += 1;
  }
  console.log(`Copied ${count} OpenCV/third-party runtime DLLs from ${VCPKG_BIN_DIR}`);
}

function main() {
  const libName = LIB_NAME_BY_PLATFORM[process.platform];
  if (!libName) {
    throw new Error(`Unsupported platform for reclaim_core: ${process.platform}`);
  }

  const src = path.join(CORE_DIR, 'target/release', libName);
  if (!fs.existsSync(src)) {
    throw new Error(
      `Built core library not found at ${src}. Run "cargo build --release" in ${CORE_DIR} first.`,
    );
  }

  fs.mkdirSync(VENDOR_DIR, { recursive: true });
  const dest = path.join(VENDOR_DIR, libName);
  fs.copyFileSync(src, dest);
  console.log(`Copied ${src} -> ${dest}`);

  if (process.platform === 'win32') {
    copyRuntimeDlls();
  }
}

main();
