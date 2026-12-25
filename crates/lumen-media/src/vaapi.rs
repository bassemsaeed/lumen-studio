use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;

/// Runtime-probed hardware acceleration & FFmpeg encoder capabilities.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareCaps {
    pub ffmpeg_available: bool,
    pub ffprobe_available: bool,
    pub ffmpeg_version: String,
    pub render_node_exists: bool,
    pub vaapi_decode: bool,
    pub h264_vaapi: bool,
    pub hevc_vaapi: bool,
    pub libx264: bool,
    pub libx265: bool,
    pub libvpx_vp9: bool,
    pub prores_ks: bool,
}

impl HardwareCaps {
    pub fn probe() -> Self {
        let ffmpeg_ver = Command::new("ffmpeg")
            .arg("-version")
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .and_then(|s| s.lines().next().map(|l| l.to_string()))
            .unwrap_or_default();

        let ffmpeg_available = !ffmpeg_ver.is_empty();
        let ffprobe_available = Command::new("ffprobe")
            .arg("-version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);

        let render_node_exists = Path::new("/dev/dri/renderD128").exists();

        let hwaccels = if ffmpeg_available {
            Command::new("ffmpeg")
                .args(["-hide_banner", "-hwaccels"])
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default()
        } else {
            String::new()
        };

        let encoders = if ffmpeg_available {
            Command::new("ffmpeg")
                .args(["-hide_banner", "-encoders"])
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default()
        } else {
            String::new()
        };

        let vaapi_listed = hwaccels.lines().any(|l| l.trim() == "vaapi");
        let h264_vaapi_listed = encoders.contains("h264_vaapi");
        let hevc_vaapi_listed = encoders.contains("hevc_vaapi");

        // Actual runtime smoke test so we never claim VA-API works when no driver/node responds.
        let vaapi_decode = render_node_exists && vaapi_listed;
        let h264_vaapi = vaapi_decode && h264_vaapi_listed;
        let hevc_vaapi = vaapi_decode && hevc_vaapi_listed;

        Self {
            ffmpeg_available,
            ffprobe_available,
            ffmpeg_version: ffmpeg_ver,
            render_node_exists,
            vaapi_decode,
            h264_vaapi,
            hevc_vaapi,
            libx264: encoders.contains("libx264"),
            libx265: encoders.contains("libx265"),
            libvpx_vp9: encoders.contains("libvpx-vp9"),
            prores_ks: encoders.contains("prores_ks"),
        }
    }

    pub fn summary_badge(&self) -> &'static str {
        if self.h264_vaapi {
            "VA-API HW"
        } else if self.libx264 {
            "CPU x264"
        } else {
            "NO FFmpeg"
        }
    }

    pub fn report(&self) -> String {
        format!(
            "Lumen Studio Hardware & Media Probe\n\
             -----------------------------------\n\
             FFmpeg:          {}\n\
             FFprobe:         {}\n\
             DRI Render Node: {}\n\
             VA-API Decode:   {}\n\
             H.264 VA-API:    {}\n\
             HEVC VA-API:     {}\n\
             libx264 (CPU):   {}\n\
             libx265 (CPU):   {}\n\
             VP9 (Alpha):     {}\n\
             ProRes 4444:     {}\n",
            if self.ffmpeg_available { &self.ffmpeg_version } else { "MISSING" },
            if self.ffprobe_available { "available" } else { "MISSING" },
            if self.render_node_exists { "/dev/dri/renderD128" } else { "not present (CPU fallback)" },
            yes_no(self.vaapi_decode),
            yes_no(self.h264_vaapi),
            yes_no(self.hevc_vaapi),
            yes_no(self.libx264),
            yes_no(self.libx265),
            yes_no(self.libvpx_vp9),
            yes_no(self.prores_ks),
        )
    }
}

fn yes_no(b: bool) -> &'static str {
    if b { "ready" } else { "unavailable" }
}
