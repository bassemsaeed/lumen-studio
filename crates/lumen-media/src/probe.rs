use anyhow::{anyhow, Context, Result};
use lumen_model::{Fps, MediaAsset, MediaKind, TimeUs};
use serde_json::Value;
use std::path::Path;
use std::process::Command;
use uuid::Uuid;

/// Probe any video, audio, raster image, or SVG file into a `MediaAsset`.
pub fn probe_asset(path: impl AsRef<Path>) -> Result<MediaAsset> {
    let path = path.as_ref();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("asset")
        .to_string();
    let file_size_bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);

    // Pure-Rust path for SVG vector assets.
    if ext == "svg" {
        let data = std::fs::read(path)?;
        let tree = usvg::Tree::from_data(&data, &usvg::Options::default())
            .map_err(|e| anyhow!("invalid SVG: {e}"))?;
        let sz = tree.size().to_int_size();
        return Ok(MediaAsset {
            id: Uuid::new_v4(),
            name,
            path: path.to_path_buf(),
            proxy_path: None,
            kind: MediaKind::Svg,
            duration: TimeUs::from_secs_f64(5.0),
            width: sz.width().max(64),
            height: sz.height().max(64),
            fps: Fps::FPS_30,
            has_audio: false,
            audio_channels: 0,
            audio_sample_rate: 0,
            codec_name: "svg".to_string(),
            file_size_bytes,
            color_tag: None,
            beat_markers: Vec::new(),
        });
    }

    // Pure-Rust path for still images.
    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tif" | "tiff" | "gif") {
        let dims = image::image_dimensions(path).with_context(|| format!("reading image dims: {}", path.display()))?;
        return Ok(MediaAsset {
            id: Uuid::new_v4(),
            name,
            path: path.to_path_buf(),
            proxy_path: None,
            kind: MediaKind::Image,
            duration: TimeUs::from_secs_f64(5.0),
            width: dims.0,
            height: dims.1,
            fps: Fps::FPS_30,
            has_audio: false,
            audio_channels: 0,
            audio_sample_rate: 0,
            codec_name: ext,
            file_size_bytes,
            color_tag: None,
            beat_markers: Vec::new(),
        });
    }

    // FFprobe JSON path for video and audio files.
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .output()
        .context("failed to spawn ffprobe")?;

    if !output.status.success() {
        return Err(anyhow!("ffprobe failed for {}", path.display()));
    }

    let json: Value = serde_json::from_slice(&output.stdout).context("invalid ffprobe JSON")?;
    let streams = json["streams"].as_array().cloned().unwrap_or_default();

    let mut width = 0u32;
    let mut height = 0u32;
    let mut fps = Fps::FPS_30;
    let mut has_video = false;
    let mut has_audio = false;
    let mut audio_channels = 0u16;
    let mut audio_sample_rate = 0u32;
    let mut codec_name = String::from("unknown");

    for s in &streams {
        match s["codec_type"].as_str() {
            Some("video") if !has_video => {
                has_video = true;
                width = s["width"].as_u64().unwrap_or(0) as u32;
                height = s["height"].as_u64().unwrap_or(0) as u32;
                codec_name = s["codec_name"].as_str().unwrap_or("video").to_string();
                if let Some(rf) = s["r_frame_rate"].as_str() {
                    fps = parse_rational_fps(rf);
                }
            }
            Some("audio") if !has_audio => {
                has_audio = true;
                audio_channels = s["channels"].as_u64().unwrap_or(2) as u16;
                audio_sample_rate = s["sample_rate"]
                    .as_str()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(48_000);
                if !has_video {
                    codec_name = s["codec_name"].as_str().unwrap_or("audio").to_string();
                }
            }
            _ => {}
        }
    }

    let duration_secs = json["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);

    let kind = if has_video {
        MediaKind::Video
    } else if has_audio {
        MediaKind::Audio
    } else {
        return Err(anyhow!("no video or audio stream found in {}", path.display()));
    };

    Ok(MediaAsset {
        id: Uuid::new_v4(),
        name,
        path: path.to_path_buf(),
        proxy_path: None,
        kind,
        duration: TimeUs::from_secs_f64(duration_secs.max(0.1)),
        width,
        height,
        fps,
        has_audio,
        audio_channels,
        audio_sample_rate,
        codec_name,
        file_size_bytes,
        color_tag: None,
        beat_markers: Vec::new(),
    })
}

fn parse_rational_fps(s: &str) -> Fps {
    let mut parts = s.split('/');
    let num: u32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(30);
    let den: u32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(1);
    if num == 0 || den == 0 {
        Fps::FPS_30
    } else {
        Fps { num, den }
    }
}

/// Load a still image or SVG into tight RGBA8 bytes (optionally scaled to `max_w x max_h`).
pub fn load_still_rgba(path: &Path, max_w: u32, max_h: u32) -> Result<DecodedFrame> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "svg" {
        let data = std::fs::read(path)?;
        let tree = usvg::Tree::from_data(&data, &usvg::Options::default())
            .map_err(|e| anyhow!("invalid SVG: {e}"))?;
        let orig = tree.size();
        let scale = (max_w as f32 / orig.width().max(1.0))
            .min(max_h as f32 / orig.height().max(1.0))
            .min(2.0)
            .max(0.1);
        let w = (orig.width() * scale).round().max(1.0) as u32;
        let h = (orig.height() * scale).round().max(1.0) as u32;
        let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or_else(|| anyhow!("pixmap alloc failed"))?;
        let tf = tiny_skia::Transform::from_scale(scale, scale);
        resvg::render(&tree, tf, &mut pixmap.as_mut());
        return Ok(DecodedFrame {
            width: w,
            height: h,
            rgba: std::sync::Arc::new(pixmap.take()),
        });
    }

    let img = image::open(path)?.to_rgba8();
    let (iw, ih) = img.dimensions();
    let (tw, th) = if iw > max_w || ih > max_h {
        let scale = (max_w as f32 / iw as f32).min(max_h as f32 / ih as f32);
        ((iw as f32 * scale).round().max(1.0) as u32, (ih as f32 * scale).round().max(1.0) as u32)
    } else {
        (iw, ih)
    };
    let final_img = if tw != iw || th != ih {
        image::imageops::resize(&img, tw, th, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    Ok(DecodedFrame {
        width: tw,
        height: th,
        rgba: std::sync::Arc::new(final_img.into_raw()),
    })
}

/// Decoded tight RGBA8 video or image frame.
#[derive(Debug, Clone)]
pub struct DecodedFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: std::sync::Arc<Vec<u8>>,
}

impl DecodedFrame {
    pub fn byte_len(&self) -> usize {
        self.rgba.len()
    }

    pub fn solid(width: u32, height: u32, rgba: [u8; 4]) -> Self {
        let mut data = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..(width * height) {
            data.extend_from_slice(&rgba);
        }
        Self {
            width,
            height,
            rgba: std::sync::Arc::new(data),
        }
    }
}
