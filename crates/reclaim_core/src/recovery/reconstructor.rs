use crate::errors::{RecoveryError, Result};
use jpeg_decoder::{Decoder, PixelFormat};
use image::{RgbImage, Rgb};

pub struct ImageReconstructor;

impl ImageReconstructor {
    pub fn rebuild_jpeg(data: &[u8], output_file: &str) -> Result<()> {
        let mut decoder = Decoder::new(data);

        let pixels = decoder.decode().map_err(|e| {
            RecoveryError::ImageDecodeError(format!("Failed to decode incomplete JPEG: {}", e))
        })?;

        let metadata = decoder.info().ok_or_else(|| {
            RecoveryError::ImageDecodeError("Failed to get image metadata".to_string())
        })?;

        let width = metadata.width as u32;
        let height = metadata.height as u32;
        let mut img = RgbImage::new(width, height);

        match metadata.pixel_format {
            PixelFormat::L8 => Self::process_grayscale(&pixels, &mut img, width)?,
            PixelFormat::RGB24 => Self::process_rgb(&pixels, &mut img, width)?,
            _ => return Err(RecoveryError::ImageDecodeError(format!(
                "Unsupported pixel format: {:?}", metadata.pixel_format,
            ))),
        }

        img.save(output_file).map_err(|e| {
            RecoveryError::ImageSaveError(format!("Failed to save reconstructed image: {}", e))
        })?;

        Ok(())
    }

    fn process_grayscale(pixels: &[u8], img: &mut RgbImage, width: u32) -> Result<()> {
        for (i, &val) in pixels.iter().enumerate() {
            let x = (i as u32) % width;
            let y = (i as u32) / width;
            if x < img.width() && y < img.height() {
                img.put_pixel(x, y, Rgb([val, val, val]));
            }
        }
        Ok(())
    }

    fn process_rgb(pixels: &[u8], img: &mut RgbImage, width: u32) -> Result<()> {
        for (i, chunk) in pixels.chunks(3).enumerate() {
            if chunk.len() < 3 { continue; }
            let x = (i as u32) % width;
            let y = (i as u32) / width;
            if x < img.width() && y < img.height() {
                img.put_pixel(x, y, Rgb([chunk[0], chunk[1], chunk[2]]));
            }
        }
        Ok(())
    }
}
