use crate::errors::{RecoveryError, Result};
use crate::models::FileFormat;

pub trait FileCarver: Send + Sync {
    fn carve_file(&self, data: &[u8], format: &FileFormat) -> Result<Vec<u8>>;
}

pub struct SignatureBasedCarver;

impl FileCarver for SignatureBasedCarver {
    fn carve_file(&self, data: &[u8], format: &FileFormat) -> Result<Vec<u8>> {
        if !data.starts_with(&format.header) {
            return Err(RecoveryError::InvalidFile {
                reason: format!("Header does not match format {}", format.name),
            });
        }

        if let Some(footer) = &format.footer {
            if let Some(footer_pos) = self.find_footer(data, footer) {
                let end_pos = footer_pos + footer.len();
                return Ok(data[..end_pos].to_vec());
            }
        }

        let max_size = format.max_size.unwrap_or(data.len() as u64) as usize;
        let size = data.len().min(max_size);
        Ok(data[..size].to_vec())
    }
}

impl SignatureBasedCarver {
    pub fn new() -> Self { Self }

    fn find_footer(&self, data: &[u8], footer: &[u8]) -> Option<usize> {
        data.windows(footer.len()).position(|window| window == footer)
    }
}

impl Default for SignatureBasedCarver {
    fn default() -> Self { Self::new() }
}
