use crate::config::{PerformanceConfig, BufferPool};
use crate::device::{RawDeviceReader, DeviceRateLimiter};
use crate::errors::{RecoveryError, Result};
use crate::formats_cache::get_cached_registry;
use crate::models::{RecoveryConfig, RecoveryStats, RecoveredFile};
use crate::telemetry::RecoveryTelemetry;
use crate::recovery::carver::{FileCarver, SignatureBasedCarver};
use crate::recovery::checkpoint::RecoveryCheckpoint;
use crate::recovery::reconstructor::ImageReconstructor;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

pub struct FileRecoveryEngine {
    config: RecoveryConfig,
    perf_config: PerformanceConfig,
    stats: Arc<RecoveryStats>,
    telemetry: Arc<RecoveryTelemetry>,
    carver: Box<dyn FileCarver>,
    buffer_pool: Arc<BufferPool>,
    rate_limiter: Arc<DeviceRateLimiter>,
    checkpoint_interval: u64,
    start_offset: u64,
    cancel: Arc<AtomicBool>,
    // Resolved once in `new()` from `config.format` (comma-separated list, e.g.
    // "jpeg,png") so `start()` can match any of several signatures in a single
    // disk pass instead of requiring one scan per format.
    formats: Vec<crate::models::FileFormat>,
}

/// Splits a comma-separated format list ("jpeg,png") into trimmed, non-empty names.
fn parse_format_names(format: &str) -> Vec<&str> {
    format.split(',').map(str::trim).filter(|s| !s.is_empty()).collect()
}

impl FileRecoveryEngine {
    pub fn new(config: &RecoveryConfig, perf_config: PerformanceConfig) -> Result<Self> {
        let registry = get_cached_registry();
        let format_names = parse_format_names(&config.format);
        if format_names.is_empty() {
            return Err(RecoveryError::UnsupportedFormat {
                format: config.format.clone(),
                available: registry.list_names().join(", "),
            });
        }
        let mut formats = Vec::with_capacity(format_names.len());
        for name in &format_names {
            formats.push(registry.get(name)?);
        }

        fs::create_dir_all(&config.output_dir).map_err(|e| RecoveryError::OutputDirectoryError {
            path: config.output_dir.clone(),
            reason: e.to_string(),
        })?;

        let buffer_pool = Arc::new(BufferPool::new(
            perf_config.block_size,
            perf_config.buffer_pool_size,
        ));

        let rate_limiter = Arc::new(DeviceRateLimiter::new(100 * 1024 * 1024));

        Ok(Self {
            config: config.clone(),
            perf_config,
            stats: Arc::new(RecoveryStats::new()),
            telemetry: Arc::new(RecoveryTelemetry::new()),
            carver: Box::new(SignatureBasedCarver::new()),
            buffer_pool,
            rate_limiter,
            checkpoint_interval: 100 * 1024 * 1024,
            start_offset: 0,
            cancel: Arc::new(AtomicBool::new(false)),
            formats,
        })
    }

    #[allow(dead_code)]
    pub fn set_checkpoint_interval(&mut self, mb: u64) {
        self.checkpoint_interval = mb * 1024 * 1024;
    }

    /// Shared handle used to request cancellation of a running `start()` from
    /// another thread (see `ffi::start_recovery_c`'s handle/poll bridge).
    pub fn cancel_handle(&self) -> Arc<AtomicBool> { Arc::clone(&self.cancel) }

    /// Shared handle used to poll live progress of a running `start()` from
    /// another thread (already atomic-counter based, safe to read concurrently).
    pub fn stats_handle(&self) -> Arc<RecoveryStats> { Arc::clone(&self.stats) }

    pub fn resume_from_checkpoint(&mut self, checkpoint_path: &str) -> Result<()> {
        let checkpoint = RecoveryCheckpoint::load(checkpoint_path)?;
        if !checkpoint.is_compatible(&self.config.drive, &self.config.format) {
            return Err(RecoveryError::CheckpointError {
                reason: format!(
                    "Incompatible checkpoint: expected {}/{}, found {}/{}",
                    self.config.drive, self.config.format, checkpoint.drive, checkpoint.format,
                ),
            });
        }
        self.start_offset = checkpoint.last_offset;
        self.stats.files_found.store(checkpoint.files_recovered as u64, std::sync::atomic::Ordering::Relaxed);
        self.stats.total_bytes_processed.store(checkpoint.bytes_processed, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }

    pub fn start(&mut self) -> Result<RecoveryStats> {
        let mut device = RawDeviceReader::open(&self.config.drive)?;

        let mut offset = self.start_offset;
        let mut file_count = self.stats.get_files_found() as u32;
        let mut last_checkpoint_bytes = self.stats.get_bytes_processed();

        let checkpoint_path = RecoveryCheckpoint::default_path(&self.config.drive, &self.config.format);

        loop {
            if self.cancel.load(Ordering::Relaxed) {
                break;
            }

            if let Some(max) = self.config.max_files {
                if file_count >= max { break; }
            }

            let mut buffer = self.buffer_pool.acquire();

            device.seek(SeekFrom::Start(offset)).map_err(|e| RecoveryError::DeviceAccessError {
                device: self.config.drive.clone(), offset, reason: e.to_string(),
            })?;

            let bytes_read = device.read(&mut buffer).map_err(|e| RecoveryError::DeviceAccessError {
                device: self.config.drive.clone(), offset, reason: e.to_string(),
            })?;

            if bytes_read == 0 { break; }

            self.rate_limiter.wait_if_needed_blocking(bytes_read as u64);
            self.stats.add_bytes(bytes_read as u64);
            self.telemetry.record_bytes_processed(bytes_read as u64);
            self.telemetry.record_io_operation();

            let current_bytes = self.stats.get_bytes_processed();

            if current_bytes - last_checkpoint_bytes >= self.checkpoint_interval {
                self.save_checkpoint(&checkpoint_path, offset, file_count)?;
                last_checkpoint_bytes = current_bytes;
            }

            let matched_format = self.formats.iter().find(|f| buffer[..bytes_read].starts_with(&f.header)).cloned();
            if let Some(format) = matched_format {
                match self.extract_file(&mut device, &buffer[..bytes_read], &format, offset, file_count) {
                    Ok(recovered_file) => {
                        match self.save_file(&recovered_file) {
                            Ok(()) => {
                                file_count += 1;
                                self.stats.increment_files();
                                self.telemetry.record_file_found();
                            }
                            Err(_) => {
                                self.stats.increment_errors();
                                self.telemetry.record_file_failed();
                            }
                        }
                    }
                    Err(_) => {
                        self.stats.increment_errors();
                        self.telemetry.record_file_failed();
                    }
                }
            }

            self.buffer_pool.release(buffer);

            offset = offset.checked_add(self.perf_config.block_size as u64)
                .ok_or(RecoveryError::OffsetOverflow { offset })?;

            if current_bytes > self.perf_config.max_file_size * 100 { break; }
        }

        self.save_checkpoint(&checkpoint_path, offset, file_count)?;
        self.telemetry.print_report();
        Ok((*self.stats).clone())
    }

    fn save_checkpoint(&self, path: &str, offset: u64, files: u32) -> Result<()> {
        let checkpoint = RecoveryCheckpoint::new(
            offset, files, self.stats.get_bytes_processed(),
            self.config.drive.clone(), self.config.format.clone(), self.config.output_dir.clone(),
        );
        checkpoint.save(path)
    }

    fn extract_file(
        &self,
        device: &mut RawDeviceReader,
        initial_buffer: &[u8],
        format: &crate::models::FileFormat,
        offset: u64,
        file_number: u32,
    ) -> Result<RecoveredFile> {
        let start = Instant::now();
        let mut file_data = Vec::new();
        file_data.extend_from_slice(initial_buffer);

        let mut current_offset = offset.checked_add(self.perf_config.block_size as u64)
            .ok_or(RecoveryError::OffsetOverflow { offset })?;

        let max_size = format.max_size.unwrap_or(self.perf_config.max_file_size);
        let mut footer_found = false;

        while !footer_found && (file_data.len() as u64) < max_size {
            device.seek(SeekFrom::Start(current_offset)).map_err(|e| RecoveryError::DeviceAccessError {
                device: format!("offset {}", current_offset), offset: current_offset, reason: e.to_string(),
            })?;

            let mut next_block = self.buffer_pool.acquire();
            let bytes_read = device.read(&mut next_block).map_err(|e| RecoveryError::DeviceAccessError {
                device: format!("offset {}", current_offset), offset: current_offset, reason: e.to_string(),
            })?;

            if bytes_read == 0 {
                self.buffer_pool.release(next_block);
                break;
            }

            file_data.extend_from_slice(&next_block[..bytes_read]);

            if let Some(footer) = &format.footer {
                if let Some(footer_pos) = self.find_footer(&next_block[..bytes_read], footer) {
                    let excess = bytes_read - (footer_pos + footer.len());
                    file_data.truncate(file_data.len() - excess);
                    footer_found = true;
                }
            }

            self.buffer_pool.release(next_block);

            current_offset = current_offset.checked_add(self.perf_config.block_size as u64)
                .ok_or(RecoveryError::OffsetOverflow { offset: current_offset })?;
        }

        let carved_data = self.carver.carve_file(&file_data, format)
            .unwrap_or_else(|_| {
                self.stats.increment_false_positives();
                file_data.clone()
            });

        self.telemetry.record_carving_time(start.elapsed());

        Ok(RecoveredFile {
            data: carved_data,
            format: format.name.clone(),
            file_number,
            offset,
        })
    }

    fn find_footer(&self, block: &[u8], footer: &[u8]) -> Option<usize> {
        block.windows(footer.len()).position(|window| window == footer)
    }

    fn save_file(&self, recovered_file: &RecoveredFile) -> Result<()> {
        if self.config.dry_run { return Ok(()); }

        let registry = get_cached_registry();
        let format = registry.get(&recovered_file.format)?;
        let file_name = format!(
            "{}/recuperado_{:05}.{}",
            self.config.output_dir, recovered_file.file_number, format.extension,
        );

        if self.stats.thumbnail_count() < crate::models::MAX_STORED_THUMBNAILS {
            if let Ok(thumbnail) = crate::correction::opencv_util::encode_thumbnail_data_uri(&recovered_file.data, 160) {
                self.stats.push_thumbnail(crate::models::ThumbnailPreview {
                    file_number: recovered_file.file_number,
                    filename: format!("recuperado_{:05}.{}", recovered_file.file_number, format.extension),
                    thumbnail,
                });
            }
        }

        if recovered_file.format == "jpeg" && recovered_file.data.len() < 1024 {
            match ImageReconstructor::rebuild_jpeg(&recovered_file.data, &file_name) {
                Ok(()) => return Ok(()),
                Err(_) => {
                    self.stats.increment_corrupted();
                    self.telemetry.record_file_failed();
                }
            }
        }

        fs::write(&file_name, &recovered_file.data).map_err(|e| RecoveryError::FileWriteError {
            path: file_name.clone(),
            reason: e.to_string(),
        })?;

        Ok(())
    }

    #[allow(dead_code)]
    pub fn telemetry(&self) -> Arc<RecoveryTelemetry> { Arc::clone(&self.telemetry) }
}
