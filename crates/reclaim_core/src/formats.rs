use crate::models::FileFormat;
use crate::file_headers;
use crate::errors::{RecoveryError, Result};
use std::collections::HashMap;

#[derive(Clone)]
pub struct FileFormatRegistry {
    formats: HashMap<String, FileFormat>,
}

impl FileFormatRegistry {
    pub fn new() -> Self {
        Self { formats: file_headers::known_file_headers() }
    }

    pub fn get(&self, name: &str) -> Result<FileFormat> {
        self.formats.get(name).cloned().ok_or_else(|| RecoveryError::UnsupportedFormat {
            format: name.to_string(),
            available: self.list_names().join(", "),
        })
    }

    #[allow(dead_code)]
    pub fn register(&mut self, format: FileFormat) {
        self.formats.insert(format.name.clone(), format);
    }

    pub fn list_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.formats.keys().cloned().collect();
        names.sort();
        names
    }

    pub fn list_all(&self) -> Vec<FileFormat> {
        let mut formats: Vec<FileFormat> = self.formats.values().cloned().collect();
        formats.sort_by(|a, b| a.name.cmp(&b.name));
        formats
    }

    pub fn detect_format(&self, data: &[u8]) -> Option<FileFormat> {
        for format in self.formats.values() {
            if data.len() >= format.header.len() && data.starts_with(&format.header) {
                return Some(format.clone());
            }
        }
        None
    }

    #[allow(dead_code)]
    pub fn is_supported(&self, name: &str) -> bool { self.formats.contains_key(name) }
    #[allow(dead_code)]
    pub fn count(&self) -> usize { self.formats.len() }
}

impl Default for FileFormatRegistry {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_known_format_succeeds() {
        let registry = FileFormatRegistry::new();
        assert!(registry.get("jpeg").is_ok());
    }

    #[test]
    fn get_unknown_format_lists_available() {
        let registry = FileFormatRegistry::new();
        let err = registry.get("not_a_format").unwrap_err();
        let message = err.to_string();
        assert!(message.contains("not_a_format"));
        assert!(message.contains("jpeg"));
    }

    #[test]
    fn detect_format_matches_by_header() {
        let registry = FileFormatRegistry::new();
        let jpeg = registry.get("jpeg").unwrap();
        let mut data = jpeg.header.clone();
        data.extend_from_slice(&[0u8; 16]);
        let detected = registry.detect_format(&data).expect("should detect jpeg header");
        assert_eq!(detected.name, "jpeg");
    }

    #[test]
    fn detect_format_returns_none_for_unknown_bytes() {
        let registry = FileFormatRegistry::new();
        assert!(registry.detect_format(&[0, 1, 2, 3]).is_none());
    }

    #[test]
    fn list_names_is_sorted_and_non_empty() {
        let registry = FileFormatRegistry::new();
        let names = registry.list_names();
        assert!(!names.is_empty());
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
    }
}
