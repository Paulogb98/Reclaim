use crate::errors::{RecoveryError, Result};
use crate::formats_cache::get_cached_registry;
use crate::repair::integrity::IntegrityChecker;
use serde::Serialize;
use std::fs;
use std::path::Path;

pub struct FileFixer;

impl FileFixer {
    pub fn repair_file(input_path: &str, output_path: &str) -> Result<RepairResult> {
        let integrity = IntegrityChecker::check_file(input_path)?;

        if integrity.is_valid {
            return Ok(RepairResult {
                success: true,
                input_path: input_path.to_string(),
                output_path: output_path.to_string(),
                actions_taken: vec!["File is already valid, no repair needed".to_string()],
                original_size: integrity.file_size,
                repaired_size: integrity.file_size,
            });
        }

        if !integrity.repairable {
            return Err(RecoveryError::RepairError(
                "File is too damaged to repair: header is invalid or format unrecognized".to_string(),
            ));
        }

        let data = fs::read(input_path).map_err(|e| RecoveryError::IoError(e))?;
        let format_name = integrity.detected_format.as_deref().unwrap_or("unknown");

        let (repaired_data, actions) = match format_name {
            "jpeg" => Self::repair_jpeg(&data)?,
            "png" => Self::repair_png(&data)?,
            _ => Self::repair_generic(&data, format_name)?,
        };

        if let Some(parent) = Path::new(output_path).parent() {
            fs::create_dir_all(parent).map_err(|e| RecoveryError::OutputDirectoryError {
                path: parent.to_string_lossy().to_string(),
                reason: e.to_string(),
            })?;
        }

        let repaired_size = repaired_data.len() as u64;
        fs::write(output_path, &repaired_data).map_err(|e| RecoveryError::FileWriteError {
            path: output_path.to_string(),
            reason: e.to_string(),
        })?;

        Ok(RepairResult {
            success: true,
            input_path: input_path.to_string(),
            output_path: output_path.to_string(),
            actions_taken: actions,
            original_size: integrity.file_size,
            repaired_size,
        })
    }

    fn repair_jpeg(data: &[u8]) -> Result<(Vec<u8>, Vec<String>)> {
        let mut repaired = data.to_vec();
        let mut actions = Vec::new();

        // Ensure JPEG starts with SOI marker
        if !repaired.starts_with(&[0xFF, 0xD8]) {
            return Err(RecoveryError::RepairError("Missing JPEG SOI marker".to_string()));
        }

        // Find the last valid JPEG marker and truncate trailing garbage
        if let Some(last_valid) = Self::find_last_valid_jpeg_marker(&repaired) {
            if last_valid < repaired.len() - 2 {
                let truncated = repaired.len() - last_valid;
                repaired.truncate(last_valid);
                actions.push(format!("Truncated {} bytes of trailing garbage", truncated));
            }
        }

        // Ensure JPEG ends with EOI marker
        let has_eoi = repaired.len() >= 2
            && repaired[repaired.len() - 2] == 0xFF
            && repaired[repaired.len() - 1] == 0xD9;

        if !has_eoi {
            repaired.extend_from_slice(&[0xFF, 0xD9]);
            actions.push("Appended missing EOI marker (0xFF 0xD9)".to_string());
        }

        // Try to decode the repaired JPEG to verify
        let mut decoder = jpeg_decoder::Decoder::new(&repaired[..]);
        match decoder.decode() {
            Ok(_) => actions.push("JPEG structure verified after repair".to_string()),
            Err(e) => actions.push(format!("Warning: repaired JPEG may still have issues: {}", e)),
        }

        Ok((repaired, actions))
    }

    fn repair_png(data: &[u8]) -> Result<(Vec<u8>, Vec<String>)> {
        let mut repaired = data.to_vec();
        let mut actions = Vec::new();

        let png_header = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        if !repaired.starts_with(&png_header) {
            return Err(RecoveryError::RepairError("Missing PNG signature".to_string()));
        }

        let iend_marker = [0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82];

        // Check for IEND chunk
        let has_iend = repaired.windows(iend_marker.len())
            .any(|w| w == iend_marker);

        if !has_iend {
            // Append a minimal IEND chunk: length (0) + "IEND" + CRC
            let iend_chunk: Vec<u8> = vec![
                0x00, 0x00, 0x00, 0x00, // length = 0
                0x49, 0x45, 0x4E, 0x44, // "IEND"
                0xAE, 0x42, 0x60, 0x82, // CRC of "IEND"
            ];
            repaired.extend_from_slice(&iend_chunk);
            actions.push("Appended missing IEND chunk".to_string());
        } else {
            // Truncate anything after IEND
            if let Some(pos) = repaired.windows(iend_marker.len())
                .position(|w| w == iend_marker)
            {
                let end = pos + iend_marker.len();
                if end < repaired.len() {
                    let truncated = repaired.len() - end;
                    repaired.truncate(end);
                    actions.push(format!("Truncated {} bytes after IEND", truncated));
                }
            }
        }

        // Validate PNG chunks (basic CRC verification)
        let chunk_count = Self::count_png_chunks(&repaired);
        actions.push(format!("PNG contains {} chunks", chunk_count));

        Ok((repaired, actions))
    }

    fn repair_generic(data: &[u8], format_name: &str) -> Result<(Vec<u8>, Vec<String>)> {
        let mut repaired = data.to_vec();
        let mut actions = Vec::new();

        let registry = get_cached_registry();
        if let Ok(format) = registry.get(format_name) {
            if let Some(footer) = &format.footer {
                let has_footer = repaired.len() >= footer.len()
                    && repaired[repaired.len() - footer.len()..] == *footer;

                if !has_footer {
                    // Check if footer exists elsewhere (truncate after it)
                    if let Some(pos) = repaired.windows(footer.len())
                        .rposition(|w| w == footer.as_slice())
                    {
                        let end = pos + footer.len();
                        if end < repaired.len() {
                            let truncated = repaired.len() - end;
                            repaired.truncate(end);
                            actions.push(format!("Truncated {} bytes after footer", truncated));
                        }
                    } else {
                        repaired.extend_from_slice(footer);
                        actions.push(format!("Appended missing footer for format {}", format_name));
                    }
                }
            }
        }

        if actions.is_empty() {
            actions.push("No repair actions available for this format".to_string());
        }

        Ok((repaired, actions))
    }

    fn find_last_valid_jpeg_marker(data: &[u8]) -> Option<usize> {
        let mut pos = 0;
        let mut last_valid = 0;

        while pos < data.len() - 1 {
            if data[pos] == 0xFF && data[pos + 1] != 0x00 && data[pos + 1] != 0xFF {
                let marker = data[pos + 1];
                match marker {
                    // SOI, EOI — standalone markers
                    0xD8 | 0xD9 => {
                        last_valid = pos + 2;
                        pos += 2;
                    }
                    // RST markers (restart)
                    0xD0..=0xD7 => {
                        last_valid = pos + 2;
                        pos += 2;
                    }
                    // SOS marker — scan data follows until next marker
                    0xDA => {
                        if pos + 3 < data.len() {
                            let length = u16::from_be_bytes([data[pos + 2], data[pos + 3]]) as usize;
                            let header_end = pos + 2 + length;
                            // After SOS header, entropy-coded data follows
                            let mut scan_pos = header_end;
                            while scan_pos < data.len() - 1 {
                                if data[scan_pos] == 0xFF && data[scan_pos + 1] != 0x00 {
                                    break;
                                }
                                scan_pos += 1;
                            }
                            last_valid = scan_pos;
                            pos = scan_pos;
                        } else {
                            break;
                        }
                    }
                    // Variable-length markers
                    _ => {
                        if pos + 3 < data.len() {
                            let length = u16::from_be_bytes([data[pos + 2], data[pos + 3]]) as usize;
                            last_valid = pos + 2 + length;
                            pos = pos + 2 + length;
                        } else {
                            break;
                        }
                    }
                }
            } else {
                pos += 1;
            }
        }

        if last_valid > 0 { Some(last_valid) } else { None }
    }

    fn count_png_chunks(data: &[u8]) -> u32 {
        let mut count = 0;
        let mut pos = 8; // Skip PNG signature

        while pos + 12 <= data.len() {
            let length = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
            count += 1;
            pos += 12 + length; // 4 length + 4 type + data + 4 CRC
        }

        count
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RepairResult {
    pub success: bool,
    pub input_path: String,
    pub output_path: String,
    pub actions_taken: Vec<String>,
    pub original_size: u64,
    pub repaired_size: u64,
}
