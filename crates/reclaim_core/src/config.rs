use serde::{Deserialize, Serialize};
use std::sync::Arc;
use parking_lot::Mutex;
use anyhow::Result;

pub const BLOCK_SIZE: usize = 512;
pub const MAX_FILE_SIZE: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct AppConfig {
    #[serde(default)]
    pub performance: PerformanceConfig,
    #[serde(default)]
    pub logging: LoggingConfig,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct PerformanceConfig {
    pub block_size: usize,
    pub buffer_pool_size: usize,
    pub max_file_size: u64,
    #[cfg(feature = "parallel")]
    pub parallel_chunks: usize,
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self {
            block_size: BLOCK_SIZE,
            buffer_pool_size: 10,
            max_file_size: MAX_FILE_SIZE,
            #[cfg(feature = "parallel")]
            parallel_chunks: 4,
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct LoggingConfig {
    pub level: String,
    pub json_output: bool,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: "info".to_string(),
            json_output: false,
        }
    }
}

impl AppConfig {
    pub fn load() -> Result<Self> {
        let config = config::Config::builder()
            .add_source(config::File::with_name("config/default").required(false))
            .add_source(config::File::with_name("config/local").required(false))
            .add_source(config::Environment::with_prefix("RECLAIM"))
            .build()?;
        Ok(config.try_deserialize().unwrap_or_default())
    }
}

pub struct BufferPool {
    buffers: Arc<Mutex<Vec<Vec<u8>>>>,
    buffer_size: usize,
    pool_size: usize,
}

impl BufferPool {
    pub fn new(buffer_size: usize, pool_size: usize) -> Self {
        let buffers = (0..pool_size).map(|_| vec![0u8; buffer_size]).collect();
        Self {
            buffers: Arc::new(Mutex::new(buffers)),
            buffer_size,
            pool_size,
        }
    }

    pub fn acquire(&self) -> Vec<u8> {
        self.buffers.lock().pop().unwrap_or_else(|| vec![0u8; self.buffer_size])
    }

    pub fn release(&self, mut buffer: Vec<u8>) {
        if buffer.len() == self.buffer_size {
            buffer.clear();
            buffer.resize(self.buffer_size, 0);
            self.buffers.lock().push(buffer);
        }
    }

    #[allow(dead_code)]
    pub fn size(&self) -> usize { self.buffers.lock().len() }
    #[allow(dead_code)]
    pub fn capacity(&self) -> usize { self.pool_size }
}

impl Clone for BufferPool {
    fn clone(&self) -> Self {
        Self {
            buffers: Arc::clone(&self.buffers),
            buffer_size: self.buffer_size,
            pool_size: self.pool_size,
        }
    }
}
