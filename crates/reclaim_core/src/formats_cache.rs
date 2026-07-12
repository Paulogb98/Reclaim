use crate::formats::FileFormatRegistry;
use once_cell::sync::Lazy;
use parking_lot::RwLock;

static FORMAT_CACHE: Lazy<RwLock<FileFormatRegistry>> =
    Lazy::new(|| RwLock::new(FileFormatRegistry::new()));

pub fn get_cached_registry() -> FileFormatRegistry {
    FORMAT_CACHE.read().clone()
}

#[allow(dead_code)]
pub fn invalidate_cache() {
    let mut cache = FORMAT_CACHE.write();
    *cache = FileFormatRegistry::new();
}
