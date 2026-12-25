use crate::audio::AudioMixerConfig;
use crate::timeline::{MediaAsset, Timeline};
use crate::time::Fps;
use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;

pub const PROJECT_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PreviewScale {
    Full,
    #[default]
    Half,
    Quarter,
}

impl PreviewScale {
    pub fn divisor(self) -> u32 {
        match self {
            Self::Full => 1,
            Self::Half => 2,
            Self::Quarter => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Full => "1/1",
            Self::Half => "1/2",
            Self::Quarter => "1/4",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportSettings {
    pub output_path: String,
    pub width: u32,
    pub height: u32,
    pub fps: Fps,
    pub codec: ExportCodec,
    pub prefer_vaapi: bool,
    pub crf_or_qp: u8,
    pub audio_bitrate_kbps: u32,
    pub use_in_out_range: bool,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            output_path: "output.mp4".to_string(),
            width: 1920,
            height: 1080,
            fps: Fps::FPS_30,
            codec: ExportCodec::H264Mp4,
            prefer_vaapi: true,
            crf_or_qp: 20,
            audio_bitrate_kbps: 192,
            use_in_out_range: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ExportCodec {
    #[default]
    H264Mp4,
    HevcMp4,
    Vp9WebmAlpha,
    ProRes4444Mov,
    AudioWav,
    AudioAac,
    AudioFlac,
    AudioMp3,
}

impl ExportCodec {
    pub const ALL: [Self; 8] = [
        Self::H264Mp4,
        Self::HevcMp4,
        Self::Vp9WebmAlpha,
        Self::ProRes4444Mov,
        Self::AudioWav,
        Self::AudioAac,
        Self::AudioFlac,
        Self::AudioMp3,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::H264Mp4 => "MP4 (H.264 — YouTube)",
            Self::HevcMp4 => "MP4 (HEVC / H.265)",
            Self::Vp9WebmAlpha => "WebM (VP9 + Alpha)",
            Self::ProRes4444Mov => "MOV (ProRes 4444)",
            Self::AudioWav => "Audio Only (WAV 48kHz)",
            Self::AudioAac => "Audio Only (AAC)",
            Self::AudioFlac => "Audio Only (FLAC)",
            Self::AudioMp3 => "Audio Only (MP3)",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::H264Mp4 | Self::HevcMp4 => "mp4",
            Self::Vp9WebmAlpha => "webm",
            Self::ProRes4444Mov => "mov",
            Self::AudioWav => "wav",
            Self::AudioAac => "m4a",
            Self::AudioFlac => "flac",
            Self::AudioMp3 => "mp3",
        }
    }

    pub fn is_audio_only(self) -> bool {
        matches!(self, Self::AudioWav | Self::AudioAac | Self::AudioFlac | Self::AudioMp3)
    }
}

/// Top-level Lumen Studio project saved as a tiny, human-readable JSON file (`.lumen.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub id: Uuid,
    pub name: String,
    pub assets: Vec<MediaAsset>,
    pub timelines: Vec<Timeline>,
    pub active_timeline_index: usize,
    pub audio_mixer: AudioMixerConfig,
    pub export_settings: ExportSettings,
    /// RAM frame cache limit in MiB (zero mandatory disk cache!).
    pub ram_cache_limit_mib: usize,
    pub preview_scale: PreviewScale,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            version: PROJECT_FORMAT_VERSION,
            id: Uuid::new_v4(),
            name: "Untitled Project".to_string(),
            assets: Vec::new(),
            timelines: vec![Timeline::default()],
            active_timeline_index: 0,
            audio_mixer: AudioMixerConfig::default(),
            export_settings: ExportSettings::default(),
            ram_cache_limit_mib: 512,
            preview_scale: PreviewScale::Half,
        }
    }
}

impl Project {
    pub fn active_timeline(&self) -> &Timeline {
        let idx = self.active_timeline_index.min(self.timelines.len().saturating_sub(1));
        &self.timelines[idx]
    }

    pub fn active_timeline_mut(&mut self) -> &mut Timeline {
        let idx = self.active_timeline_index.min(self.timelines.len().saturating_sub(1));
        &mut self.timelines[idx]
    }

    pub fn find_asset(&self, id: Uuid) -> Option<&MediaAsset> {
        self.assets.iter().find(|a| a.id == id)
    }

    pub fn add_asset(&mut self, asset: MediaAsset) -> Uuid {
        let id = asset.id;
        if let Some(existing) = self.assets.iter().find(|a| a.path == asset.path) {
            return existing.id;
        }
        self.assets.push(asset);
        id
    }

    pub fn save_to_file(&self, path: impl AsRef<Path>) -> anyhow::Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        if let Some(parent) = path.as_ref().parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        // Atomic write via temp sibling so crashes never corrupt projects.
        let target = path.as_ref();
        let tmp = target.with_extension("lumen.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(tmp, target)?;
        Ok(())
    }

    pub fn load_from_file(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        let project: Self = serde_json::from_str(&text)?;
        Ok(project)
    }
}
