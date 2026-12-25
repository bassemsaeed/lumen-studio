use crate::vaapi::HardwareCaps;
use anyhow::{anyhow, Result};
use lumen_model::MediaAsset;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Opt-in low-resolution proxy generator for heavy 4K / AV1 footage.
/// Never runs automatically — preserves tight disk space on user machines.
pub fn generate_proxy(
    asset: &MediaAsset,
    out_dir: impl AsRef<Path>,
    target_height: u32,
    caps: &HardwareCaps,
) -> Result<PathBuf> {
    let dir = out_dir.as_ref();
    std::fs::create_dir_all(dir)?;
    let out_path = dir.join(format!("{}_proxy_{target_height}p.mp4", asset.id));

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-y", "-v", "error"]);
    if caps.h264_vaapi {
        cmd.args([
            "-vaapi_device",
            "/dev/dri/renderD128",
            "-i",
        ])
        .arg(&asset.path)
        .args([
            "-vf",
            &format!("scale=-2:{target_height},format=nv12,hwupload"),
            "-c:v",
            "h264_vaapi",
            "-qp",
            "26",
            "-g",
            "15",
        ]);
    } else {
        cmd.arg("-i").arg(&asset.path).args([
            "-vf",
            &format!("scale=-2:{target_height}"),
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "27",
            "-g",
            "15",
            "-pix_fmt",
            "yuv420p",
        ]);
    }
    cmd.args(["-c:a", "aac", "-b:a", "96k"]).arg(&out_path);

    let status = cmd.status()?;
    if !status.success() {
        return Err(anyhow!("proxy generation failed for {}", asset.name));
    }
    Ok(out_path)
}
