use crate::cache::{FrameCache, FrameCacheKey};
use crate::probe::{load_still_rgba, DecodedFrame};
use crate::vaapi::HardwareCaps;
use anyhow::{anyhow, Context, Result};
use lumen_audio::DecodedAudio;
use lumen_model::{MediaAsset, MediaKind, PreviewScale, TimeUs};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::Arc;
use uuid::Uuid;

struct StreamState {
    scale: PreviewScale,
    width: u32,
    height: u32,
    last_frame_idx: i64,
    child: Child,
    stdout: ChildStdout,
}

impl Drop for StreamState {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Media decoder using managed FFmpeg pipes with persistent sequential playback streaming,
/// optional VA-API hardware decode, and a strictly bounded RAM LRU cache.
pub struct MediaDecoder {
    pub caps: HardwareCaps,
    pub cache: Arc<FrameCache>,
    streams: Mutex<HashMap<Uuid, StreamState>>,
}

impl MediaDecoder {
    pub fn new(caps: HardwareCaps, ram_cache_mib: usize) -> Self {
        Self {
            caps,
            cache: Arc::new(FrameCache::new_mib(ram_cache_mib)),
            streams: Mutex::new(HashMap::new()),
        }
    }

    /// Compute scaled decode dimensions respecting `PreviewScale`.
    pub fn scaled_dims(asset: &MediaAsset, scale: PreviewScale) -> (u32, u32) {
        let div = scale.divisor();
        let w = (asset.width.max(2) / div).max(2) & !1;
        let h = (asset.height.max(2) / div).max(2) & !1;
        (w, h)
    }

    /// Fetch a frame at `source_time`, serving from RAM cache or reading sequentially from
    /// an open persistent FFmpeg stream before falling back to a single-frame seek decode.
    pub fn get_frame(&self, asset: &MediaAsset, source_time: TimeUs, scale: PreviewScale) -> Result<DecodedFrame> {
        let frame_idx = match asset.kind {
            MediaKind::Image | MediaKind::Svg => 0,
            MediaKind::Video => asset.fps.time_to_frame(source_time).max(0),
            MediaKind::Audio => return Err(anyhow!("cannot decode video frame from audio asset")),
        };

        let key = FrameCacheKey {
            asset_id: asset.id,
            frame_idx,
            scale,
        };
        if let Some(hit) = self.cache.get(&key) {
            return Ok(hit);
        }

        let path = asset.proxy_path.as_deref().unwrap_or(asset.path.as_path());
        let (tw, th) = Self::scaled_dims(asset, scale);

        let frame = match asset.kind {
            MediaKind::Image | MediaKind::Svg => load_still_rgba(path, tw, th)?,
            MediaKind::Video => self.decode_video_frame_fast(asset, path, frame_idx, source_time, tw, th, scale)?,
            MediaKind::Audio => unreachable!(),
        };

        self.cache.insert(key, frame.clone());
        Ok(frame)
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_video_frame_fast(
        &self,
        asset: &MediaAsset,
        path: &Path,
        frame_idx: i64,
        source_time: TimeUs,
        tw: u32,
        th: u32,
        scale: PreviewScale,
    ) -> Result<DecodedFrame> {
        let frame_bytes = (tw * th * 4) as usize;
        let mut streams = self.streams.lock();

        // Try reusing the active sequential FFmpeg stream if reading within 1..=4 frames ahead.
        if let Some(st) = streams.get_mut(&asset.id) {
            let gap = frame_idx - st.last_frame_idx;
            if st.scale == scale && st.width == tw && st.height == th && (1..=4).contains(&gap) {
                let mut buf = vec![0u8; frame_bytes];
                let mut ok = true;
                for _ in 0..gap {
                    if st.stdout.read_exact(&mut buf).is_err() {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    st.last_frame_idx = frame_idx;
                    return Ok(DecodedFrame {
                        width: tw,
                        height: th,
                        rgba: Arc::new(buf),
                    });
                }
            }
            streams.remove(&asset.id);
        }

        // Start a fresh sequential FFmpeg pipe starting at `source_time` so subsequent playback frames fly!
        if let Ok(mut st) = spawn_stream_decoder(path, source_time, tw, th, scale, frame_idx, self.caps.vaapi_decode) {
            let mut buf = vec![0u8; frame_bytes];
            if st.stdout.read_exact(&mut buf).is_ok() {
                streams.insert(asset.id, st);
                return Ok(DecodedFrame {
                    width: tw,
                    height: th,
                    rgba: Arc::new(buf),
                });
            }
        }
        drop(streams);

        // Graceful single-frame fallback (handles tricky seeks / EOF / codecs).
        decode_single_video_frame(path, source_time, tw, th, self.caps.vaapi_decode)
    }

    /// Close all open streaming pipes (e.g. when switching projects).
    pub fn reset_streams(&self) {
        self.streams.lock().clear();
    }

    /// Extract a small thumbnail strip for the Media Bin or Timeline filmstrip.
    pub fn extract_thumbnail(&self, asset: &MediaAsset, at_time: TimeUs, thumb_h: u32) -> Result<DecodedFrame> {
        let aspect = if asset.height > 0 {
            asset.width as f32 / asset.height as f32
        } else {
            16.0 / 9.0
        };
        let th = thumb_h.max(24);
        let tw = ((th as f32 * aspect).round() as u32).max(24) & !1;
        let path = asset.proxy_path.as_deref().unwrap_or(asset.path.as_path());
        match asset.kind {
            MediaKind::Image | MediaKind::Svg => load_still_rgba(path, tw, th),
            MediaKind::Video => decode_single_video_frame(path, at_time, tw, th, false),
            MediaKind::Audio => Ok(DecodedFrame::solid(tw, th, [24, 34, 48, 255])),
        }
    }

    /// Decode full asset audio as 48 kHz interleaved stereo f32 PCM for waveforms, analysis, and mixing.
    pub fn decode_audio_48k(&self, path: impl AsRef<Path>) -> Result<DecodedAudio> {
        let path = path.as_ref();
        let mut child = Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(path)
            .args(["-vn", "-f", "f32le", "-acodec", "pcm_f32le", "-ac", "2", "-ar", "48000", "pipe:1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("failed to spawn ffmpeg audio decoder")?;

        let mut bytes = Vec::new();
        if let Some(mut stdout) = child.stdout.take() {
            stdout.read_to_end(&mut bytes)?;
        }
        let status = child.wait()?;
        if !status.success() && bytes.is_empty() {
            return Err(anyhow!("ffmpeg audio decode failed for {}", path.display()));
        }

        let sample_count = bytes.len() / 4;
        let mut samples = Vec::with_capacity(sample_count);
        for chunk in bytes.chunks_exact(4) {
            samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
        Ok(DecodedAudio {
            sample_rate: 48_000,
            samples: Arc::new(samples),
        })
    }
}

fn spawn_stream_decoder(
    path: &Path,
    time: TimeUs,
    width: u32,
    height: u32,
    scale: PreviewScale,
    start_frame_idx: i64,
    try_vaapi: bool,
) -> Result<StreamState> {
    let build = |use_vaapi: bool| -> Result<StreamState> {
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-v", "error"]);
        if use_vaapi {
            cmd.args(["-hwaccel", "vaapi", "-vaapi_device", "/dev/dri/renderD128"]);
        }
        cmd.args(["-ss", &format!("{:.4}", time.as_secs_f64().max(0.0))])
            .arg("-i")
            .arg(path)
            .args([
                "-vf",
                &format!("scale={width}:{height}"),
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "pipe:1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn().context("spawning ffmpeg stream decoder")?;
        let stdout = child.stdout.take().ok_or_else(|| anyhow!("missing ffmpeg stdout"))?;
        Ok(StreamState {
            scale,
            width,
            height,
            last_frame_idx: start_frame_idx,
            child,
            stdout,
        })
    };

    if try_vaapi {
        if let Ok(st) = build(true) {
            return Ok(st);
        }
    }
    build(false)
}

/// Fast single-frame seek decode with automatic CPU fallback if VA-API refuses a codec (e.g., AV1).
fn decode_single_video_frame(
    path: &Path,
    time: TimeUs,
    width: u32,
    height: u32,
    try_vaapi: bool,
) -> Result<DecodedFrame> {
    if try_vaapi {
        if let Ok(f) = run_ffmpeg_single_frame(path, time, width, height, true) {
            return Ok(f);
        }
    }
    run_ffmpeg_single_frame(path, time, width, height, false)
}

fn run_ffmpeg_single_frame(
    path: &Path,
    time: TimeUs,
    width: u32,
    height: u32,
    use_vaapi: bool,
) -> Result<DecodedFrame> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error"]);
    if use_vaapi {
        cmd.args(["-hwaccel", "vaapi", "-vaapi_device", "/dev/dri/renderD128"]);
    }
    cmd.args(["-ss", &format!("{:.4}", time.as_secs_f64().max(0.0))])
        .arg("-i")
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &format!("scale={width}:{height}"),
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let mut child = cmd.spawn().context("spawning ffmpeg frame decode")?;
    let expected = (width * height * 4) as usize;
    let mut buf = Vec::with_capacity(expected);
    if let Some(mut stdout) = child.stdout.take() {
        stdout.read_to_end(&mut buf)?;
    }
    let _ = child.wait();
    if buf.len() < expected {
        return Err(anyhow!("short video frame read: got {} expected {}", buf.len(), expected));
    }
    buf.truncate(expected);
    Ok(DecodedFrame {
        width,
        height,
        rgba: Arc::new(buf),
    })
}
