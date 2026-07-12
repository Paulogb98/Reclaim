use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use once_cell::sync::Lazy;

fn c_str_to_string(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() { return None; }
    unsafe { CStr::from_ptr(ptr).to_str().ok().map(|s| s.to_string()) }
}

fn string_to_c_ptr(s: &str) -> *mut c_char {
    CString::new(s).unwrap_or_default().into_raw()
}

// ============================================================
// Recovery
// ============================================================

#[no_mangle]
pub extern "C" fn recover_files_c(
    drive: *const c_char,
    output: *const c_char,
    format: *const c_char,
) -> c_int {
    let drive = match c_str_to_string(drive) { Some(s) => s, None => return 1 };
    let output = match c_str_to_string(output) { Some(s) => s, None => return 1 };
    let format = match c_str_to_string(format) { Some(s) => s, None => return 1 };

    let config = crate::models::RecoveryConfig {
        drive,
        output_dir: output,
        format,
        dry_run: false,
        max_files: None,
    };

    let perf_config = crate::config::PerformanceConfig::default();

    match crate::recovery::FileRecoveryEngine::new(&config, perf_config) {
        Ok(mut engine) => match engine.start() {
            Ok(_) => 0,
            Err(_) => 1,
        },
        Err(_) => 1,
    }
}

// ============================================================
// Long-running Recovery: handle + polling
// ============================================================
//
// `recover_files_c` above blocks until the whole scan finishes, with no way
// to report progress or cancel. These additive functions run the same
// engine on a background thread and expose its already-atomic `RecoveryStats`
// for lock-free polling, plus a cooperative cancel flag.

struct RecoveryHandle {
    stats: Arc<crate::models::RecoveryStats>,
    cancel: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
    error: Arc<Mutex<Option<String>>>,
    join: Mutex<Option<JoinHandle<()>>>,
}

static RECOVERY_REGISTRY: Lazy<Mutex<HashMap<u64, RecoveryHandle>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));
static NEXT_RECOVERY_HANDLE: AtomicU64 = AtomicU64::new(1);

#[no_mangle]
pub extern "C" fn start_recovery_c(
    drive: *const c_char,
    output: *const c_char,
    format: *const c_char,
) -> u64 {
    let drive = match c_str_to_string(drive) { Some(s) => s, None => return 0 };
    let output = match c_str_to_string(output) { Some(s) => s, None => return 0 };
    let format = match c_str_to_string(format) { Some(s) => s, None => return 0 };

    let config = crate::models::RecoveryConfig {
        drive,
        output_dir: output,
        format,
        dry_run: false,
        max_files: None,
    };
    let perf_config = crate::config::PerformanceConfig::default();

    let mut engine = match crate::recovery::FileRecoveryEngine::new(&config, perf_config) {
        Ok(engine) => engine,
        Err(_) => return 0,
    };

    let stats = engine.stats_handle();
    let cancel = engine.cancel_handle();
    let done = Arc::new(AtomicBool::new(false));
    let error = Arc::new(Mutex::new(None));

    let done_thread = Arc::clone(&done);
    let error_thread = Arc::clone(&error);
    let join = std::thread::spawn(move || {
        if let Err(e) = engine.start() {
            *error_thread.lock().unwrap() = Some(e.to_string());
        }
        done_thread.store(true, Ordering::Relaxed);
    });

    let handle_id = NEXT_RECOVERY_HANDLE.fetch_add(1, Ordering::Relaxed);
    RECOVERY_REGISTRY.lock().unwrap().insert(handle_id, RecoveryHandle {
        stats,
        cancel,
        done,
        error,
        join: Mutex::new(Some(join)),
    });

    handle_id
}

#[no_mangle]
pub extern "C" fn poll_recovery_c(handle: u64) -> *mut c_char {
    let registry = RECOVERY_REGISTRY.lock().unwrap();
    let entry = match registry.get(&handle) {
        Some(entry) => entry,
        None => {
            let error_json = serde_json::json!({ "error": true, "message": "Unknown recovery handle" });
            return string_to_c_ptr(&error_json.to_string());
        }
    };

    let json = serde_json::json!({
        "found": entry.stats.get_files_found(),
        "bytes": entry.stats.get_bytes_processed(),
        "elapsed": entry.stats.elapsed_seconds(),
        "errors": entry.stats.get_errors(),
        "done": entry.done.load(Ordering::Relaxed),
        "error": entry.error.lock().unwrap().clone(),
        "thumbnails": entry.stats.get_thumbnails(),
    });

    string_to_c_ptr(&json.to_string())
}

#[no_mangle]
pub extern "C" fn cancel_recovery_c(handle: u64) -> c_int {
    let registry = RECOVERY_REGISTRY.lock().unwrap();
    match registry.get(&handle) {
        Some(entry) => {
            entry.cancel.store(true, Ordering::Relaxed);
            0
        }
        None => 1,
    }
}

#[no_mangle]
pub extern "C" fn free_recovery_c(handle: u64) -> c_int {
    let entry = RECOVERY_REGISTRY.lock().unwrap().remove(&handle);
    match entry {
        Some(entry) => {
            if let Some(join) = entry.join.lock().unwrap().take() {
                let _ = join.join();
            }
            0
        }
        None => 1,
    }
}

// ============================================================
// Device Listing
// ============================================================

#[no_mangle]
pub extern "C" fn list_devices_c() -> *mut c_char {
    match crate::device::list_devices() {
        Ok(devices) => {
            let json: Vec<_> = devices.iter().map(|d| {
                serde_json::json!({
                    "name": d.name,
                    "path": d.path,
                    "total_size": d.total_size,
                    "free_size": d.free_size,
                    "sector_size": d.sector_size,
                    "is_removable": d.is_removable,
                })
            }).collect();
            match serde_json::to_string(&json) {
                Ok(json) => string_to_c_ptr(&json),
                Err(_) => std::ptr::null_mut(),
            }
        }
        Err(e) => {
            let error_json = serde_json::json!({ "error": true, "message": e.to_string() });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// Integrity Check
// ============================================================

#[no_mangle]
pub extern "C" fn check_integrity_c(file_path: *const c_char) -> *mut c_char {
    let path = match c_str_to_string(file_path) { Some(s) => s, None => return std::ptr::null_mut() };

    match crate::repair::IntegrityChecker::check_file(&path) {
        Ok(report) => {
            match serde_json::to_string(&report) {
                Ok(json) => string_to_c_ptr(&json),
                Err(_) => std::ptr::null_mut(),
            }
        }
        Err(e) => {
            let error_json = serde_json::json!({
                "error": true,
                "message": e.to_string(),
            });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// Entropy Analysis
// ============================================================

#[no_mangle]
pub extern "C" fn compute_entropy_c(file_path: *const c_char) -> *mut c_char {
    let path = match c_str_to_string(file_path) { Some(s) => s, None => return std::ptr::null_mut() };

    match crate::repair::EntropyAnalyzer::analyze_file(&path) {
        Ok(report) => {
            match serde_json::to_string(&report) {
                Ok(json) => string_to_c_ptr(&json),
                Err(_) => std::ptr::null_mut(),
            }
        }
        Err(e) => {
            let error_json = serde_json::json!({
                "error": true,
                "message": e.to_string(),
            });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// Chromatic Distribution Analysis
// ============================================================

#[no_mangle]
pub extern "C" fn analyze_chromatic_c(file_path: *const c_char) -> *mut c_char {
    let path = match c_str_to_string(file_path) { Some(s) => s, None => return std::ptr::null_mut() };

    match crate::repair::ChromaticAnalyzer::analyze_file(&path) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(json) => string_to_c_ptr(&json),
            Err(_) => std::ptr::null_mut(),
        },
        Err(e) => {
            let error_json = serde_json::json!({ "error": true, "message": e.to_string() });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// Dynamic Range Analysis
// ============================================================

#[no_mangle]
pub extern "C" fn analyze_dynamic_range_c(file_path: *const c_char) -> *mut c_char {
    let path = match c_str_to_string(file_path) { Some(s) => s, None => return std::ptr::null_mut() };

    match crate::repair::DynamicRangeAnalyzer::analyze_file(&path) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(json) => string_to_c_ptr(&json),
            Err(_) => std::ptr::null_mut(),
        },
        Err(e) => {
            let error_json = serde_json::json!({ "error": true, "message": e.to_string() });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// Structural Consistency Analysis (MCU alignment proxy)
// ============================================================

#[no_mangle]
pub extern "C" fn analyze_structural_c(file_path: *const c_char) -> *mut c_char {
    let path = match c_str_to_string(file_path) { Some(s) => s, None => return std::ptr::null_mut() };

    match crate::repair::StructuralAnalyzer::analyze_file(&path) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(json) => string_to_c_ptr(&json),
            Err(_) => std::ptr::null_mut(),
        },
        Err(e) => {
            let error_json = serde_json::json!({ "error": true, "message": e.to_string() });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// Compression Artifact Analysis (DCT coefficient proxy)
// ============================================================

#[no_mangle]
pub extern "C" fn analyze_compression_artifacts_c(file_path: *const c_char) -> *mut c_char {
    let path = match c_str_to_string(file_path) { Some(s) => s, None => return std::ptr::null_mut() };

    match crate::repair::CompressionArtifactAnalyzer::analyze_file(&path) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(json) => string_to_c_ptr(&json),
            Err(_) => std::ptr::null_mut(),
        },
        Err(e) => {
            let error_json = serde_json::json!({ "error": true, "message": e.to_string() });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// Channel Consistency Analysis
// ============================================================

#[no_mangle]
pub extern "C" fn analyze_channel_consistency_c(file_path: *const c_char) -> *mut c_char {
    let path = match c_str_to_string(file_path) { Some(s) => s, None => return std::ptr::null_mut() };

    match crate::repair::ChannelConsistencyAnalyzer::analyze_file(&path) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(json) => string_to_c_ptr(&json),
            Err(_) => std::ptr::null_mut(),
        },
        Err(e) => {
            let error_json = serde_json::json!({ "error": true, "message": e.to_string() });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// Channel Order Analysis (R/B swap detection)
// ============================================================

#[no_mangle]
pub extern "C" fn analyze_channel_order_c(file_path: *const c_char) -> *mut c_char {
    let path = match c_str_to_string(file_path) { Some(s) => s, None => return std::ptr::null_mut() };

    match crate::repair::ChannelOrderAnalyzer::analyze_file(&path) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(json) => string_to_c_ptr(&json),
            Err(_) => std::ptr::null_mut(),
        },
        Err(e) => {
            let error_json = serde_json::json!({ "error": true, "message": e.to_string() });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// MCU Repair (baseline-JPEG bitstream)
// ============================================================

#[no_mangle]
pub extern "C" fn analyze_mcu_c(file_path: *const c_char) -> *mut c_char {
    let path = match c_str_to_string(file_path) { Some(s) => s, None => return std::ptr::null_mut() };

    match crate::mcu::analyze(&path) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(json) => string_to_c_ptr(&json),
            Err(_) => std::ptr::null_mut(),
        },
        Err(e) => {
            let error_json = serde_json::json!({ "error": true, "message": e.to_string() });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

#[no_mangle]
pub extern "C" fn repair_mcu_c(
    file_path: *const c_char,
    output_path: *const c_char,
    ops_json: *const c_char,
) -> *mut c_char {
    let path = match c_str_to_string(file_path) { Some(s) => s, None => return std::ptr::null_mut() };
    let out = match c_str_to_string(output_path) { Some(s) => s, None => return std::ptr::null_mut() };
    let ops_str = c_str_to_string(ops_json).unwrap_or_else(|| "{}".to_string());
    let ops: crate::mcu::RepairOps = serde_json::from_str(&ops_str).unwrap_or_default();

    match crate::mcu::repair(&path, &out, &ops) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(json) => string_to_c_ptr(&json),
            Err(_) => std::ptr::null_mut(),
        },
        Err(e) => {
            let error_json = serde_json::json!({ "error": true, "message": e.to_string() });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// File Repair
// ============================================================

#[no_mangle]
pub extern "C" fn repair_file_c(
    input_path: *const c_char,
    output_path: *const c_char,
) -> *mut c_char {
    let input = match c_str_to_string(input_path) { Some(s) => s, None => return std::ptr::null_mut() };
    let output = match c_str_to_string(output_path) { Some(s) => s, None => return std::ptr::null_mut() };

    match crate::repair::FileFixer::repair_file(&input, &output) {
        Ok(result) => {
            match serde_json::to_string(&result) {
                Ok(json) => string_to_c_ptr(&json),
                Err(_) => std::ptr::null_mut(),
            }
        }
        Err(e) => {
            let error_json = serde_json::json!({
                "error": true,
                "message": e.to_string(),
            });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// Smart Repair Pipeline
// ============================================================

#[no_mangle]
pub extern "C" fn run_smart_repair_c(
    input_path: *const c_char,
    output_path: *const c_char,
) -> *mut c_char {
    let input = match c_str_to_string(input_path) { Some(s) => s, None => return std::ptr::null_mut() };
    let output = match c_str_to_string(output_path) { Some(s) => s, None => return std::ptr::null_mut() };

    match crate::correction::pipeline::run_smart_repair(&input, &output) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(json) => string_to_c_ptr(&json),
            Err(_) => std::ptr::null_mut(),
        },
        Err(e) => {
            let error_json = serde_json::json!({ "error": true, "message": e.to_string() });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// Manual Correction (single algorithm, for the "Reparo" tab)
// ============================================================

#[no_mangle]
pub extern "C" fn apply_correction_c(
    algorithm_id: *const c_char,
    input_path: *const c_char,
    output_path: *const c_char,
    params_json: *const c_char,
) -> *mut c_char {
    let algorithm_id = match c_str_to_string(algorithm_id) { Some(s) => s, None => return std::ptr::null_mut() };
    let input_path = match c_str_to_string(input_path) { Some(s) => s, None => return std::ptr::null_mut() };
    let output_path = match c_str_to_string(output_path) { Some(s) => s, None => return std::ptr::null_mut() };
    let params: serde_json::Value = c_str_to_string(params_json)
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null);

    let result = (|| -> crate::errors::Result<()> {
        let input = crate::correction::opencv_util::read_bgr(&input_path)?;
        let output = crate::correction::apply_by_id(&algorithm_id, &input, &params)?;
        crate::correction::opencv_util::write_mat(&output_path, &output)
    })();

    match result {
        Ok(()) => {
            let json = serde_json::json!({
                "success": true,
                "algorithm_id": algorithm_id,
                "input_path": input_path,
                "output_path": output_path,
            });
            string_to_c_ptr(&json.to_string())
        }
        Err(e) => {
            let error_json = serde_json::json!({ "error": true, "message": e.to_string() });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// File Validation
// ============================================================

#[no_mangle]
pub extern "C" fn validate_file_c(file_path: *const c_char) -> *mut c_char {
    let path = match c_str_to_string(file_path) { Some(s) => s, None => return std::ptr::null_mut() };

    let data = match std::fs::read(&path) {
        Ok(d) => d,
        Err(e) => {
            let error_json = serde_json::json!({ "error": true, "message": e.to_string() });
            return string_to_c_ptr(&error_json.to_string());
        }
    };

    let registry = crate::formats_cache::get_cached_registry();
    let format = match registry.detect_format(&data) {
        Some(f) => f,
        None => {
            let error_json = serde_json::json!({
                "error": true,
                "message": "Unable to detect file format",
            });
            return string_to_c_ptr(&error_json.to_string());
        }
    };

    let validator = crate::recovery::validator::FileValidator;
    match validator.validate_file(&data, &format) {
        Ok(report) => {
            match serde_json::to_string(&report) {
                Ok(json) => string_to_c_ptr(&json),
                Err(_) => std::ptr::null_mut(),
            }
        }
        Err(e) => {
            let error_json = serde_json::json!({ "error": true, "message": e.to_string() });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// Health Check
// ============================================================

#[no_mangle]
pub extern "C" fn health_check_c(
    drive: *const c_char,
    output_dir: *const c_char,
) -> *mut c_char {
    let drive = match c_str_to_string(drive) { Some(s) => s, None => return std::ptr::null_mut() };
    let output = match c_str_to_string(output_dir) { Some(s) => s, None => return std::ptr::null_mut() };

    match crate::health::HealthChecker::run_all(&drive, &output) {
        Ok(checker) => {
            match serde_json::to_string(&checker) {
                Ok(json) => string_to_c_ptr(&json),
                Err(_) => std::ptr::null_mut(),
            }
        }
        Err(e) => {
            let error_json = serde_json::json!({ "error": true, "message": e.to_string() });
            string_to_c_ptr(&error_json.to_string())
        }
    }
}

// ============================================================
// Supported Formats
// ============================================================

#[no_mangle]
pub extern "C" fn list_supported_formats_c() -> *mut c_char {
    let registry = crate::formats_cache::get_cached_registry();
    let formats: Vec<_> = registry.list_all().iter().map(|f| {
        serde_json::json!({
            "name": f.name,
            "extension": f.extension,
            "max_size": f.max_size,
        })
    }).collect();

    match serde_json::to_string(&formats) {
        Ok(json) => string_to_c_ptr(&json),
        Err(_) => std::ptr::null_mut(),
    }
}

// ============================================================
// Memory Management
// ============================================================

#[no_mangle]
pub extern "C" fn free_string_c(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe { drop(CString::from_raw(ptr)); }
    }
}
