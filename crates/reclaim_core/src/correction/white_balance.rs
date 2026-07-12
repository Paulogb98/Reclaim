use crate::errors::Result;
use opencv::core::Mat;

/// Gray-world white balance disabled (xphoto::WhiteBalancerTrait not available in current opencv build).
pub fn apply_grayworld(input: &Mat) -> Result<Mat> {
    Ok(input.clone())
}
