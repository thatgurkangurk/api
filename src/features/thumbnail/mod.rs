use bytes::Bytes;

use crate::error::Result;

mod ffmpeg;
mod image_processing;

pub async fn generate_thumbnail(video_url: &str) -> Result<Bytes> {
    let raw_frame_bytes = ffmpeg::extract_frame(video_url).await?;
    let compressed_webp =
        image_processing::compress_image(&raw_frame_bytes, 320, image::ImageFormat::WebP)?;
    Ok(Bytes::from(compressed_webp))
}
