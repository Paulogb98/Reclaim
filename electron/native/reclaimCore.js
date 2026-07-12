// Thin koffi bridge to the reclaim_core Rust cdylib. Only ever required
// from the main process (electron/main.js / electron/ipc.js) — never from
// the renderer, so contextIsolation/sandbox stay intact.
const path = require('node:path');
const fs = require('node:fs');
const { app } = require('electron');
const koffi = require('koffi');

const LIB_NAME_BY_PLATFORM = {
  win32: 'image_recovery.dll',
  linux: 'libimage_recovery.so',
  darwin: 'libimage_recovery.dylib',
};

const VENDOR_DIR = path.join(__dirname, '../../vendor/reclaim_core');

function resolveLibDir() {
  if (!app.isPackaged) return VENDOR_DIR;
  const packagedDir = path.join(process.resourcesPath || '', 'reclaim_core');
  // `npm run start` runs `electron .` (unpackaged) with NODE_ENV=production,
  // so app.isPackaged is false there too and this branch only fires for a
  // real packaged build — but fall back to the vendor copy just in case
  // extraResources wasn't copied (e.g. a dev build of the installer).
  return fs.existsSync(packagedDir) ? packagedDir : VENDOR_DIR;
}

function resolveLibPath() {
  const libName = LIB_NAME_BY_PLATFORM[process.platform];
  if (!libName) throw new Error(`Unsupported platform for reclaim_core: ${process.platform}`);

  const libPath = path.join(resolveLibDir(), libName);
  if (!fs.existsSync(libPath)) {
    throw new Error(
      `reclaim_core library not found at ${libPath}. Run "npm run build:core" first.`,
    );
  }
  return libPath;
}

// image_recovery.dll links OpenCV dynamically, so on Windows it needs its
// sibling opencv_*/third-party DLLs (copied here by scripts/copy-core.js) to
// be resolvable at LoadLibrary time — Windows doesn't search the loaded
// DLL's own directory by default, only PATH/system dirs, so prepend it here.
if (process.platform === 'win32') {
  process.env.PATH = `${resolveLibDir()}${path.delimiter}${process.env.PATH || ''}`;
}

const lib = koffi.load(resolveLibPath());

// JSON-returning C functions allocate their string on the Rust side and
// expect the caller to release it via free_string_c — koffi's `disposable`
// wraps the 'str' type so that release happens automatically right after
// the pointer is decoded into a JS string, with no manual bookkeeping here.
const freeStringC = lib.func('void free_string_c(char *result)');
const jsonStr = koffi.disposable('str', freeStringC);

const startRecoveryC = lib.func('start_recovery_c', 'uint64_t', ['str', 'str', 'str']);
const pollRecoveryC = lib.func('poll_recovery_c', jsonStr, ['uint64_t']);
const cancelRecoveryC = lib.func('cancel_recovery_c', 'int', ['uint64_t']);
const freeRecoveryC = lib.func('free_recovery_c', 'int', ['uint64_t']);

const listDevicesC = lib.func('list_devices_c', jsonStr, []);
const healthCheckC = lib.func('health_check_c', jsonStr, ['str', 'str']);
const listSupportedFormatsC = lib.func('list_supported_formats_c', jsonStr, []);

const analyzeMcuC = lib.func('analyze_mcu_c', jsonStr, ['str']);
const repairMcuC = lib.func('repair_mcu_c', jsonStr, ['str', 'str', 'str']);

const repairFileC = lib.func('repair_file_c', jsonStr, ['str', 'str']);
const validateFileC = lib.func('validate_file_c', jsonStr, ['str']);

const runSmartRepairC = lib.func('run_smart_repair_c', jsonStr, ['str', 'str']);

function parseJson(raw, context) {
  if (raw == null) throw new Error(`${context}: core returned no data`);
  const data = JSON.parse(raw);
  // The FFI's hard-error envelope is `{ error: true, message }`; report
  // structs use a distinct `error_message` field for graceful decode
  // failures, so this check only trips on the former.
  if (data && data.error === true) throw new Error(data.message || `${context}: core reported an error`);
  return data;
}

module.exports = {
  listDevices() {
    return parseJson(listDevicesC(), 'list_devices');
  },
  healthCheck(drive, outputDir) {
    return parseJson(healthCheckC(drive, outputDir), 'health_check');
  },
  listSupportedFormats() {
    return parseJson(listSupportedFormatsC(), 'list_supported_formats');
  },

  startRecovery(drive, outputDir, format) {
    const handle = startRecoveryC(drive, outputDir, format);
    if (handle === 0n) throw new Error('Failed to start recovery (invalid drive/output/format)');
    return Number(handle);
  },
  pollRecovery(handle) {
    return parseJson(pollRecoveryC(BigInt(handle)), 'poll_recovery');
  },
  cancelRecovery(handle) {
    return cancelRecoveryC(BigInt(handle)) === 0;
  },
  freeRecovery(handle) {
    return freeRecoveryC(BigInt(handle)) === 0;
  },

  repairFile(inputPath, outputPath) {
    return parseJson(repairFileC(inputPath, outputPath), 'repair_file');
  },
  validateFile(filePath) {
    return parseJson(validateFileC(filePath), 'validate_file');
  },

  runSmartRepair(inputPath, outputPath) {
    return parseJson(runSmartRepairC(inputPath, outputPath), 'run_smart_repair');
  },
  // Baseline-JPEG MCU repair engine (bitstream-level): decode + error map.
  analyzeMcu(filePath) {
    return parseJson(analyzeMcuC(filePath), 'analyze_mcu');
  },
  // Apply MCU repair (auto DC re-sync + optional manual shift) and re-encode.
  repairMcu(inputPath, outputPath, ops) {
    const opsJson = JSON.stringify(ops || {});
    return parseJson(repairMcuC(inputPath, outputPath, opsJson), 'repair_mcu');
  },
};
