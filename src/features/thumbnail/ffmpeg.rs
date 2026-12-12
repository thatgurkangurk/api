use eyre::{Result, WrapErr, bail};
use std::process::Stdio;
use tokio::process::Command;

pub async fn extract_frame(video_url: &str) -> Result<Vec<u8>> {
    let output = Command::new("ffmpeg")
        .args([
            "-ss",
            "00:00:00.100",
            "-i",
            video_url,
            "-vframes",
            "1",
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .wrap_err("failed to execute ffmpeg process")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("ffmpeg error: '{stderr}'");
    }

    Ok(output.stdout)
}
