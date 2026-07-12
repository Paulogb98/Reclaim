use std::time::Instant;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use serde::{Deserialize, Serialize};

/// Caps how many recovered-file previews `RecoveryStats` keeps in memory —
/// enough to cover the Scanning screen's rolling grid and the Results
/// screen's fixed tile count, without the JSON payload or thumbnail-encoding
/// CPU cost growing unbounded on scans that recover thousands of files.
pub const MAX_STORED_THUMBNAILS: usize = 60;

/// A small real preview of one recovered file, generated best-effort from its
/// carved bytes (see `correction::opencv_util::encode_thumbnail_data_uri`).
#[derive(Debug, Clone, Serialize)]
pub struct ThumbnailPreview {
    pub file_number: u32,
    pub filename: String,
    pub thumbnail: String,
}

#[derive(Debug, Clone)]
pub struct RecoveryConfig {
    pub drive: String,
    pub output_dir: String,
    pub format: String,
    pub dry_run: bool,
    pub max_files: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileFormat {
    pub name: String,
    pub header: Vec<u8>,
    pub footer: Option<Vec<u8>>,
    pub extension: String,
    pub max_size: Option<u64>,
}

#[derive(Debug)]
pub struct RecoveryStats {
    pub files_found: AtomicU64,
    pub total_bytes_processed: AtomicU64,
    pub start_time: Instant,
    pub errors_count: AtomicU64,
    pub false_positives: AtomicU64,
    pub corrupted_files: AtomicU64,
    pub thumbnails: Mutex<Vec<ThumbnailPreview>>,
}

impl RecoveryStats {
    pub fn new() -> Self {
        Self {
            files_found: AtomicU64::new(0),
            total_bytes_processed: AtomicU64::new(0),
            start_time: Instant::now(),
            errors_count: AtomicU64::new(0),
            false_positives: AtomicU64::new(0),
            corrupted_files: AtomicU64::new(0),
            thumbnails: Mutex::new(Vec::new()),
        }
    }

    pub fn increment_files(&self) { self.files_found.fetch_add(1, Ordering::Relaxed); }
    pub fn add_bytes(&self, bytes: u64) { self.total_bytes_processed.fetch_add(bytes, Ordering::Relaxed); }
    pub fn increment_errors(&self) { self.errors_count.fetch_add(1, Ordering::Relaxed); }
    pub fn increment_false_positives(&self) { self.false_positives.fetch_add(1, Ordering::Relaxed); }
    pub fn increment_corrupted(&self) { self.corrupted_files.fetch_add(1, Ordering::Relaxed); }

    /// Best-effort store of a recovered-file preview, capped at
    /// `MAX_STORED_THUMBNAILS` — callers should skip even generating the
    /// preview once `thumbnail_count()` reaches the cap (see `scanner.rs`).
    pub fn push_thumbnail(&self, preview: ThumbnailPreview) {
        let mut guard = self.thumbnails.lock().unwrap();
        if guard.len() < MAX_STORED_THUMBNAILS {
            guard.push(preview);
        }
    }

    pub fn get_thumbnails(&self) -> Vec<ThumbnailPreview> {
        self.thumbnails.lock().unwrap().clone()
    }

    pub fn thumbnail_count(&self) -> usize {
        self.thumbnails.lock().unwrap().len()
    }

    pub fn get_files_found(&self) -> u64 { self.files_found.load(Ordering::Relaxed) }
    pub fn get_bytes_processed(&self) -> u64 { self.total_bytes_processed.load(Ordering::Relaxed) }
    pub fn get_errors(&self) -> u64 { self.errors_count.load(Ordering::Relaxed) }
    pub fn get_false_positives(&self) -> u64 { self.false_positives.load(Ordering::Relaxed) }
    pub fn get_corrupted(&self) -> u64 { self.corrupted_files.load(Ordering::Relaxed) }

    pub fn elapsed_seconds(&self) -> u64 { self.start_time.elapsed().as_secs() }

    pub fn bytes_per_second(&self) -> u64 {
        let elapsed = self.elapsed_seconds();
        if elapsed == 0 { 0 } else { self.get_bytes_processed() / elapsed }
    }

    pub fn success_rate(&self) -> f64 {
        let total = self.get_files_found() + self.get_errors();
        if total == 0 { 100.0 } else { (self.get_files_found() as f64 / total as f64) * 100.0 }
    }

    pub fn corruption_rate(&self) -> f64 {
        let found = self.get_files_found();
        if found == 0 { 0.0 } else { (self.get_corrupted() as f64 / found as f64) * 100.0 }
    }
}

impl Default for RecoveryStats {
    fn default() -> Self { Self::new() }
}

impl Clone for RecoveryStats {
    fn clone(&self) -> Self {
        Self {
            files_found: AtomicU64::new(self.files_found.load(Ordering::Relaxed)),
            total_bytes_processed: AtomicU64::new(self.total_bytes_processed.load(Ordering::Relaxed)),
            start_time: self.start_time,
            errors_count: AtomicU64::new(self.errors_count.load(Ordering::Relaxed)),
            false_positives: AtomicU64::new(self.false_positives.load(Ordering::Relaxed)),
            corrupted_files: AtomicU64::new(self.corrupted_files.load(Ordering::Relaxed)),
            thumbnails: Mutex::new(self.thumbnails.lock().unwrap().clone()),
        }
    }
}

#[allow(dead_code)]
#[derive(Debug)]
pub struct RecoveredFile {
    pub data: Vec<u8>,
    pub format: String,
    pub file_number: u32,
    pub offset: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview(n: u32) -> ThumbnailPreview {
        ThumbnailPreview { file_number: n, filename: format!("recuperado_{n:05}.jpg"), thumbnail: "data:image/jpeg;base64,".to_string() }
    }

    #[test]
    fn push_thumbnail_stops_at_cap() {
        let stats = RecoveryStats::new();
        for i in 0..(MAX_STORED_THUMBNAILS as u32 + 10) {
            stats.push_thumbnail(preview(i));
        }
        assert_eq!(stats.thumbnail_count(), MAX_STORED_THUMBNAILS);
        assert_eq!(stats.get_thumbnails().len(), MAX_STORED_THUMBNAILS);
    }

    #[test]
    fn clone_copies_thumbnails() {
        let stats = RecoveryStats::new();
        stats.push_thumbnail(preview(0));
        let cloned = stats.clone();
        assert_eq!(cloned.thumbnail_count(), 1);
    }
}
