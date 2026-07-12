use std::collections::HashMap;
use crate::models::FileFormat;

pub fn known_file_headers() -> HashMap<String, FileFormat> {
    let mut headers = HashMap::new();

    headers.insert("jpeg".to_string(), FileFormat {
        name: "jpeg".to_string(),
        header: vec![0xFF, 0xD8, 0xFF],
        footer: Some(vec![0xFF, 0xD9]),
        extension: "jpg".to_string(),
        max_size: Some(50 * 1024 * 1024),
    });

    headers.insert("png".to_string(), FileFormat {
        name: "png".to_string(),
        header: vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A],
        footer: Some(vec![0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82]),
        extension: "png".to_string(),
        max_size: Some(50 * 1024 * 1024),
    });

    headers.insert("pdf".to_string(), FileFormat {
        name: "pdf".to_string(),
        header: vec![0x25, 0x50, 0x44, 0x46],
        footer: Some(vec![0x25, 0x25, 0x45, 0x4F, 0x46]),
        extension: "pdf".to_string(),
        max_size: Some(100 * 1024 * 1024),
    });

    headers.insert("zip".to_string(), FileFormat {
        name: "zip".to_string(),
        header: vec![0x50, 0x4B, 0x03, 0x04],
        footer: Some(vec![0x50, 0x4B, 0x05, 0x06]),
        extension: "zip".to_string(),
        max_size: Some(500 * 1024 * 1024),
    });

    headers.insert("bmp".to_string(), FileFormat {
        name: "bmp".to_string(),
        header: vec![0x42, 0x4D],
        footer: None,
        extension: "bmp".to_string(),
        max_size: Some(50 * 1024 * 1024),
    });

    headers.insert("gif".to_string(), FileFormat {
        name: "gif".to_string(),
        header: vec![0x47, 0x49, 0x46, 0x38],
        footer: Some(vec![0x00, 0x3B]),
        extension: "gif".to_string(),
        max_size: Some(20 * 1024 * 1024),
    });

    headers
}
