use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct RecoveryTelemetry {
    files_found: Arc<AtomicU64>,
    files_failed: Arc<AtomicU64>,
    bytes_processed: Arc<AtomicU64>,
    carving_time_ms: Arc<AtomicU64>,
    validation_time_ms: Arc<AtomicU64>,
    io_operations: Arc<AtomicU64>,
    rate_limit_hits: Arc<AtomicU64>,
}

impl RecoveryTelemetry {
    pub fn new() -> Self {
        Self {
            files_found: Arc::new(AtomicU64::new(0)),
            files_failed: Arc::new(AtomicU64::new(0)),
            bytes_processed: Arc::new(AtomicU64::new(0)),
            carving_time_ms: Arc::new(AtomicU64::new(0)),
            validation_time_ms: Arc::new(AtomicU64::new(0)),
            io_operations: Arc::new(AtomicU64::new(0)),
            rate_limit_hits: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn record_file_found(&self) { self.files_found.fetch_add(1, Ordering::Relaxed); }
    pub fn record_file_failed(&self) { self.files_failed.fetch_add(1, Ordering::Relaxed); }
    pub fn record_bytes_processed(&self, bytes: u64) { self.bytes_processed.fetch_add(bytes, Ordering::Relaxed); }
    pub fn record_carving_time(&self, duration: Duration) { self.carving_time_ms.fetch_add(duration.as_millis() as u64, Ordering::Relaxed); }
    #[allow(dead_code)]
    pub fn record_validation_time(&self, duration: Duration) { self.validation_time_ms.fetch_add(duration.as_millis() as u64, Ordering::Relaxed); }
    pub fn record_io_operation(&self) { self.io_operations.fetch_add(1, Ordering::Relaxed); }
    #[allow(dead_code)]
    pub fn record_rate_limit_hit(&self) { self.rate_limit_hits.fetch_add(1, Ordering::Relaxed); }

    pub fn files_found(&self) -> u64 { self.files_found.load(Ordering::Relaxed) }
    pub fn files_failed(&self) -> u64 { self.files_failed.load(Ordering::Relaxed) }
    pub fn bytes_processed(&self) -> u64 { self.bytes_processed.load(Ordering::Relaxed) }

    pub fn success_rate(&self) -> f64 {
        let total = self.files_found() + self.files_failed();
        if total == 0 { 0.0 } else { (self.files_found() as f64 / total as f64) * 100.0 }
    }

    pub fn mb_processed(&self) -> f64 {
        self.bytes_processed() as f64 / (1024.0 * 1024.0)
    }

    pub fn print_report(&self) {
        eprintln!("=== TELEMETRY REPORT ===");
        eprintln!("Files found: {}", self.files_found());
        eprintln!("Files failed: {}", self.files_failed());
        eprintln!("Success rate: {:.2}%", self.success_rate());
        eprintln!("Data processed: {:.2} MB", self.mb_processed());
        eprintln!("========================");
    }

    #[allow(dead_code)]
    pub fn reset(&self) {
        self.files_found.store(0, Ordering::Relaxed);
        self.files_failed.store(0, Ordering::Relaxed);
        self.bytes_processed.store(0, Ordering::Relaxed);
        self.carving_time_ms.store(0, Ordering::Relaxed);
        self.validation_time_ms.store(0, Ordering::Relaxed);
        self.io_operations.store(0, Ordering::Relaxed);
        self.rate_limit_hits.store(0, Ordering::Relaxed);
    }
}

impl Default for RecoveryTelemetry {
    fn default() -> Self { Self::new() }
}
