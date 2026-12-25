use crate::vaapi::HardwareCaps;
use anyhow::{anyhow, Context, Result};
use lumen_model::{ExportCodec, ExportSettings};
use std::io::Write;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};

/// Streaming FFmpeg export encoder accepting tight RGBA8 frames and 48 kHz stereo f32 PCM.
pub struct ExportSession {
    child: Child,
    video_stdin: Option<ChildStdin>,
    audio_temp_path: Option<std::path::PathBuf>,
    pub used_vaapi: bool,
    pub total_frames: u64,
    pub encoded_frames: u64,
}

impl ExportSession {
    pub fn start(
        settings: &ExportSettings,
        caps: &HardwareCaps,
        audio_pcm_stereo_48k: &[f32],
        total_frames: u64,
    ) -> Result<Self> {
        let out_path = Path::new(&settings.output_path);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }

        // Write temporary raw audio file for crisp, deadlock-free muxing (deleted immediately on finish).
        let audio_temp_path = if !audio_pcm_stereo_48k.is_empty() {
            let tmp = std::env::temp_dir().join(format!("lumen_exp_{}.f32", uuid::Uuid::new_v4()));
            let mut bytes = Vec::with_capacity(audio_pcm_stereo_48k.len() * 4);
            for &s in audio_pcm_stereo_48k {
                bytes.extend_from_slice(&s.to_le_bytes());
            }
            std::fs::write(&tmp, bytes)?;
            Some(tmp)
        } else {
            None
        };

        if settings.codec.is_audio_only() {
            let tmp = audio_temp_path
                .as_ref()
                .ok_or_else(|| anyhow!("no audio samples to export"))?;
            let mut cmd = Command::new("ffmpeg");
            cmd.args(["-y", "-v", "error", "-f", "f32le", "-ar", "48000", "-ac", "2", "-i"])
                .arg(tmp);
            match settings.codec {
                ExportCodec::AudioWav => { cmd.args(["-c:a", "pcm_s24le"]); }
                ExportCodec::AudioAac => { cmd.args(["-c:a", "aac", "-b:a", &format!("{}k", settings.audio_bitrate_kbps)]); }
                ExportCodec::AudioFlac => { cmd.args(["-c:a", "flac"]); }
                ExportCodec::AudioMp3 => { cmd.args(["-c:a", "libmp3lame", "-b:a", &format!("{}k", settings.audio_bitrate_kbps)]); }
                _ => {}
            }
            cmd.arg(out_path);
            let status = cmd.status()?;
            let _ = std::fs::remove_file(tmp);
            if !status.success() {
                return Err(anyhow!("audio-only export failed"));
            }
            return Err(anyhow!("AUDIO_ONLY_DONE"));
        }

        let use_vaapi = settings.prefer_vaapi
            && match settings.codec {
                ExportCodec::H264Mp4 => caps.h264_vaapi,
                ExportCodec::HevcMp4 => caps.hevc_vaapi,
                _ => false,
            };

        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-y", "-v", "error"]);
        if use_vaapi {
            cmd.args(["-vaapi_device", "/dev/dri/renderD128"]);
        }
        cmd.args([
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &format!("{}x{}", settings.width, settings.height),
            "-r",
            &settings.fps.ffmpeg_str(),
            "-i",
            "pipe:0",
        ]);
        if let Some(ref tmp) = audio_temp_path {
            cmd.args(["-f", "f32le", "-ar", "48000", "-ac", "2", "-i"]).arg(tmp);
        }

        match settings.codec {
            ExportCodec::H264Mp4 => {
                if use_vaapi {
                    cmd.args([
                        "-vf",
                        "format=nv12,hwupload",
                        "-c:v",
                        "h264_vaapi",
                        "-qp",
                        &settings.crf_or_qp.to_string(),
                    ]);
                } else {
                    cmd.args([
                        "-c:v",
                        "libx264",
                        "-preset",
                        "veryfast",
                        "-crf",
                        &settings.crf_or_qp.to_string(),
                        "-pix_fmt",
                        "yuv420p",
                    ]);
                }
                if audio_temp_path.is_some() {
                    cmd.args(["-c:a", "aac", "-b:a", &format!("{}k", settings.audio_bitrate_kbps)]);
                }
                cmd.args(["-movflags", "+faststart"]);
            }
            ExportCodec::HevcMp4 => {
                if use_vaapi {
                    cmd.args([
                        "-vf",
                        "format=nv12,hwupload",
                        "-c:v",
                        "hevc_vaapi",
                        "-qp",
                        &settings.crf_or_qp.to_string(),
                    ]);
                } else {
                    cmd.args([
                        "-c:v",
                        "libx265",
                        "-preset",
                        "veryfast",
                        "-crf",
                        &settings.crf_or_qp.to_string(),
                        "-pix_fmt",
                        "yuv420p",
                    ]);
                }
                if audio_temp_path.is_some() {
                    cmd.args(["-c:a", "aac", "-b:a", &format!("{}k", settings.audio_bitrate_kbps)]);
                }
                cmd.args(["-movflags", "+faststart"]);
            }
            ExportCodec::Vp9WebmAlpha => {
                cmd.args([
                    "-c:v",
                    "libvpx-vp9",
                    "-pix_fmt",
                    "yuva420p",
                    "-crf",
                    &settings.crf_or_qp.to_string(),
                    "-b:v",
                    "0",
                ]);
                if audio_temp_path.is_some() {
                    cmd.args(["-c:a", "libopus", "-b:a", "128k"]);
                }
            }
            ExportCodec::ProRes4444Mov => {
                cmd.args([
                    "-c:v",
                    "prores_ks",
                    "-profile:v",
                    "4444",
                    "-pix_fmt",
                    "yuva444p10le",
                ]);
                if audio_temp_path.is_some() {
                    cmd.args(["-c:a", "pcm_s24le"]);
                }
            }
            _ => {}
        }

        if audio_temp_path.is_some() {
            cmd.arg("-shortest");
        }
        cmd.arg(out_path).stdin(Stdio::piped()).stderr(Stdio::piped());

        let mut child = cmd.spawn().context("failed to spawn ffmpeg export encoder")?;
        let video_stdin = child.stdin.take();
        Ok(Self {
            child,
            video_stdin,
            audio_temp_path,
            used_vaapi: use_vaapi,
            total_frames,
            encoded_frames: 0,
        })
    }

    pub fn push_rgba_frame(&mut self, rgba: &[u8]) -> Result<()> {
        if let Some(ref mut stdin) = self.video_stdin {
            stdin.write_all(rgba)?;
            self.encoded_frames += 1;
        }
        Ok(())
    }

    pub fn finish(mut self) -> Result<()> {
        drop(self.video_stdin.take());
        let output = self.child.wait_with_output()?;
        if let Some(tmp) = self.audio_temp_path.take() {
            let _ = std::fs::remove_file(tmp);
        }
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow!("ffmpeg export failed: {err}"));
        }
        Ok(())
    }
}

/// Export a single full-resolution still/thumbnail frame as PNG or WebP.
pub fn export_still_image(path: impl AsRef<Path>, width: u32, height: u32, rgba: &[u8]) -> Result<()> {
    let img = image::RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| anyhow!("invalid RGBA buffer dimensions"))?;
    img.save(path)?;
    Ok(())
}
