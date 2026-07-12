use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub struct DeviceRateLimiter {
    bytes_per_second: u64,
    bytes_processed: Arc<AtomicU64>,
    window_start: Arc<parking_lot::Mutex<Instant>>,
}

impl DeviceRateLimiter {
    pub fn new(bytes_per_second: u64) -> Self {
        Self {
            bytes_per_second,
            bytes_processed: Arc::new(AtomicU64::new(0)),
            window_start: Arc::new(parking_lot::Mutex::new(Instant::now())),
        }
    }

    pub fn acquire(&self, bytes: u64) -> Option<Duration> {
        if self.bytes_per_second == 0 {
            self.bytes_processed.fetch_add(bytes, Ordering::Relaxed);
            return None;
        }

        let mut window = self.window_start.lock();
        let elapsed_secs = window.elapsed().as_secs_f64();

        if elapsed_secs >= 1.0 {
            self.bytes_processed.store(bytes, Ordering::Relaxed);
            *window = Instant::now();
            return None;
        }

        let current = self.bytes_processed.load(Ordering::Relaxed);
        let allowed = (self.bytes_per_second as f64 * elapsed_secs) as u64;

        if current + bytes > allowed {
            let bytes_to_wait = (current + bytes) - allowed;
            let wait_time = Duration::from_secs_f64(bytes_to_wait as f64 / self.bytes_per_second as f64);
            return Some(wait_time);
        }

        self.bytes_processed.fetch_add(bytes, Ordering::Relaxed);
        None
    }

    pub fn wait_if_needed_blocking(&self, bytes: u64) {
        if let Some(duration) = self.acquire(bytes) {
            std::thread::sleep(duration);
        }
    }

    #[allow(dead_code)]
    pub fn reset(&self) {
        self.bytes_processed.store(0, Ordering::Relaxed);
        *self.window_start.lock() = Instant::now();
    }
}

impl Clone for DeviceRateLimiter {
    fn clone(&self) -> Self {
        Self {
            bytes_per_second: self.bytes_per_second,
            bytes_processed: Arc::clone(&self.bytes_processed),
            window_start: Arc::clone(&self.window_start),
        }
    }
}
