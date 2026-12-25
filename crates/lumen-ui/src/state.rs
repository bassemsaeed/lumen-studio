use lumen_audio::{detect_beats, detect_silences, AudioEngine, WaveformMipmap};
use lumen_media::{HardwareCaps, MediaDecoder};
use lumen_model::{
    Clip, ClipContent, MaskOverlayMode, PresetLibrary, Project, RichTextClip, TimeUs, TimelineMarker,
    UndoHistory, VectorShapeClip,
};
use lumen_render::{Compositor, PreviewOverlays, VideoScopes};
use std::collections::HashMap;
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Workspace {
    #[default]
    Edit,
    MotionMask,
    Color,
    Audio,
    Export,
}

impl Workspace {
    pub const ALL: [Self; 5] = [
        Self::Edit,
        Self::MotionMask,
        Self::Color,
        Self::Audio,
        Self::Export,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Edit => "Edit",
            Self::MotionMask => "Motion & Mask",
            Self::Color => "Color",
            Self::Audio => "Audio",
            Self::Export => "Export",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LeftTab {
    #[default]
    Media,
    TextPresets,
    Transitions,
    Effects,
    Shapes,
    Captions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimelineTool {
    #[default]
    Select,
    Razor,
    Slip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CanvasTool {
    #[default]
    Transform,
    Anchor,
    CornerPin,
    BezierPen,
    MotionTracker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BottomPanelTab {
    #[default]
    Timeline,
    GraphEditor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScopeMode {
    #[default]
    Waveform,
    Parade,
    Histogram,
    Vectorscope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InspectorTab {
    #[default]
    Basic,
    Content,
    Mask,
    Effects,
}

#[derive(Debug, Clone)]
pub enum TimelineDrag {
    MoveClip {
        clip_id: Uuid,
        orig_track_id: Uuid,
        grab_offset_us: i64,
        undo_pushed: bool,
    },
    TrimLeft {
        clip_id: Uuid,
        undo_pushed: bool,
    },
    TrimRight {
        clip_id: Uuid,
        undo_pushed: bool,
    },
    FadeIn {
        clip_id: Uuid,
    },
    FadeOut {
        clip_id: Uuid,
    },
    VScroll {
        start_y: f32,
        start_scroll_y: f32,
    },
    HScroll {
        start_x: f32,
        start_scroll_secs: f32,
    },
}

#[derive(Debug, Clone)]
pub struct ExportJobStatus {
    pub output_path: String,
    pub progress: f32,
    pub message: String,
    pub running: bool,
    pub done: bool,
    pub error: Option<String>,
}

/// Complete mutable application state for Lumen Studio UI.
pub struct AppState {
    pub project: Project,
    pub project_path: Option<PathBuf>,
    pub history: UndoHistory,
    pub presets: PresetLibrary,
    pub hw_caps: HardwareCaps,
    pub decoder: MediaDecoder,
    pub audio_engine: AudioEngine,
    pub compositor: Option<Compositor>,
    pub waveforms: HashMap<Uuid, WaveformMipmap>,

    // Navigation & Layout (tuned for 1280x1024)
    pub workspace: Workspace,
    pub left_tab: LeftTab,
    pub inspector_tab: InspectorTab,
    pub show_left_drawer: bool,
    pub show_right_drawer: bool,
    pub fullscreen_preview: bool,
    pub bottom_tab: BottomPanelTab,
    pub command_palette_open: bool,
    pub command_query: String,

    // Playback & Selection
    pub playhead: TimeUs,
    pub selected_clips: Vec<Uuid>,
    pub selected_mask_idx: Option<usize>,
    pub timeline_tool: TimelineTool,
    pub canvas_tool: CanvasTool,
    pub timeline_zoom_px_per_sec: f32,
    pub timeline_scroll_secs: f32,
    pub timeline_scroll_y: f32,
    pub timeline_drag: Option<TimelineDrag>,
    pub snap_guide_time: Option<TimeUs>,
    pub snap_enabled: bool,
    pub loop_playback: bool,

    // Preview & Scopes
    pub overlays: PreviewOverlays,
    pub mask_overlay_mode: MaskOverlayMode,
    pub show_safe_guides: bool,
    pub show_scopes: bool,
    pub scope_mode: ScopeMode,
    pub last_scopes: Option<VideoScopes>,
    pub last_frame_rgba: Option<(u32, u32, Vec<u8>)>,
    pub preview_texture: Option<egui::TextureHandle>,
    pub scope_texture: Option<egui::TextureHandle>,
    pub dirty_preview: bool,
    pub last_rendered_time: TimeUs,
    pub graph_selected_prop: String,
    pub status_toast: Option<(String, std::time::Instant)>,
    pub export_job: Option<ExportJobStatus>,
    pub detected_silences: Vec<(TimeUs, TimeUs)>,
    pub active_color_curve_tab: usize,
    pub active_hsl_band: usize,
    pub selected_audio_bus: lumen_model::AudioBusId,
    pub autosave_timer: std::time::Instant,
    pub dirty_since_save: bool,
    pub bezier_dragging_handle: Option<usize>,
    pub viewport_zoom: f32,
    pub viewport_pan: egui::Vec2,
    pub selected_add_fx_idx: usize,
}

impl AppState {
    pub fn new(project: Project, project_path: Option<PathBuf>, caps: HardwareCaps) -> Self {
        let ram_mib = project.ram_cache_limit_mib;
        let audio_engine = AudioEngine::new(project.clone());
        let decoder = MediaDecoder::new(caps.clone(), ram_mib);
        Self {
            project,
            project_path,
            history: UndoHistory::default(),
            presets: PresetLibrary::with_builtins(),
            hw_caps: caps,
            decoder,
            audio_engine,
            compositor: None,
            waveforms: HashMap::new(),
            workspace: Workspace::Edit,
            left_tab: LeftTab::Media,
            inspector_tab: InspectorTab::Basic,
            show_left_drawer: true,
            show_right_drawer: true,
            fullscreen_preview: false,
            bottom_tab: BottomPanelTab::Timeline,
            command_palette_open: false,
            command_query: String::new(),
            playhead: TimeUs::ZERO,
            selected_clips: Vec::new(),
            selected_mask_idx: None,
            timeline_tool: TimelineTool::Select,
            canvas_tool: CanvasTool::Transform,
            timeline_zoom_px_per_sec: 110.0,
            timeline_scroll_secs: 0.0,
            timeline_scroll_y: 0.0,
            timeline_drag: None,
            snap_guide_time: None,
            snap_enabled: true,
            loop_playback: false,
            overlays: PreviewOverlays::default(),
            mask_overlay_mode: MaskOverlayMode::Outline,
            show_safe_guides: false,
            show_scopes: true,
            scope_mode: ScopeMode::Waveform,
            last_scopes: None,
            last_frame_rgba: None,
            preview_texture: None,
            scope_texture: None,
            dirty_preview: true,
            last_rendered_time: TimeUs(-1),
            graph_selected_prop: "position_x".to_string(),
            status_toast: None,
            export_job: None,
            detected_silences: Vec::new(),
            active_color_curve_tab: 0,
            active_hsl_band: 0,
            selected_audio_bus: lumen_model::AudioBusId::Dialogue,
            autosave_timer: std::time::Instant::now(),
            dirty_since_save: false,
            bezier_dragging_handle: None,
            viewport_zoom: 1.0,
            viewport_pan: egui::Vec2::ZERO,
            selected_add_fx_idx: 0,
        }
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.status_toast = Some((msg.into(), std::time::Instant::now()));
    }

    pub fn record_undo(&mut self, label: impl Into<String>) {
        self.history.push(label, &self.project);
        self.dirty_since_save = true;
        self.dirty_preview = true;
    }

    pub fn undo(&mut self) {
        if let Some((label, prev)) = self.history.undo(&self.project) {
            self.project = prev;
            self.audio_engine.sync_project(&self.project);
            self.dirty_preview = true;
            self.toast(format!("Undo: {label}"));
        }
    }

    pub fn redo(&mut self) {
        if let Some((label, next)) = self.history.redo(&self.project) {
            self.project = next;
            self.audio_engine.sync_project(&self.project);
            self.dirty_preview = true;
            self.toast(format!("Redo: {label}"));
        }
    }

    pub fn primary_selected_clip(&self) -> Option<&Clip> {
        let id = *self.selected_clips.first()?;
        self.project.active_timeline().find_clip(id)
    }

    pub fn primary_selected_clip_mut(&mut self) -> Option<&mut Clip> {
        let id = *self.selected_clips.first()?;
        self.project.active_timeline_mut().find_clip_mut(id)
    }

    pub fn import_media_path(&mut self, path: PathBuf) {
        match lumen_media::probe_asset(&path) {
            Ok(asset) => {
                let id = self.project.add_asset(asset.clone());
                if asset.has_audio {
                    if let Ok(decoded) = self.decoder.decode_audio_48k(&asset.path) {
                        let wf = WaveformMipmap::build_from_stereo(&decoded.samples, decoded.sample_rate, 60.0);
                        self.waveforms.insert(id, wf);
                        self.audio_engine.insert_audio(id, decoded);
                    }
                }
                self.toast(format!("Imported {}", asset.name));
                self.dirty_since_save = true;
            }
            Err(e) => {
                self.toast(format!("Import failed: {e}"));
            }
        }
    }

    pub fn add_asset_to_timeline(&mut self, asset_id: Uuid) {
        let Some(asset) = self.project.find_asset(asset_id).cloned() else {
            return;
        };
        let target_kind = match asset.kind {
            lumen_model::MediaKind::Audio => lumen_model::TrackKind::Audio,
            _ => lumen_model::TrackKind::Video,
        };
        self.record_undo("Add clip");
        let start = self.playhead;
        let track_id = self
            .project
            .active_timeline_mut()
            .find_free_track_or_create(target_kind, start, asset.duration);
        let clip = Clip::new(
            track_id,
            asset.name.clone(),
            start,
            asset.duration,
            ClipContent::Media {
                asset_id: asset.id,
                source_in: TimeUs::ZERO,
            },
        );
        if let Some(cid) = self.project.active_timeline_mut().add_clip(track_id, clip) {
            self.selected_clips = vec![cid];
            self.audio_engine.sync_project(&self.project);
            self.toast(format!("Added {}", asset.name));
        }
    }

    pub fn add_text_preset(&mut self, name: &str, text_clip: RichTextClip) {
        self.record_undo(format!("Add {name}"));
        let dur = TimeUs::from_secs_f64(4.0);
        let start = self.playhead;
        let track_id = self
            .project
            .active_timeline_mut()
            .find_free_track_or_create(lumen_model::TrackKind::Text, start, dur);
        let clip = Clip::new(
            track_id,
            name.to_string(),
            start,
            dur,
            ClipContent::Text(text_clip),
        );
        if let Some(cid) = self.project.active_timeline_mut().add_clip(track_id, clip) {
            self.selected_clips = vec![cid];
            self.inspector_tab = InspectorTab::Content;
            self.toast(format!("Added {name}"));
        }
    }

    pub fn add_vector_shape(&mut self, name: &str, shape: VectorShapeClip) {
        self.record_undo(format!("Add {name}"));
        let dur = TimeUs::from_secs_f64(3.5);
        let start = self.playhead;
        let track_id = self
            .project
            .active_timeline_mut()
            .find_free_track_or_create(lumen_model::TrackKind::Shape, start, dur);
        let clip = Clip::new(
            track_id,
            name.to_string(),
            start,
            dur,
            ClipContent::Shape(shape),
        );
        if let Some(cid) = self.project.active_timeline_mut().add_clip(track_id, clip) {
            self.selected_clips = vec![cid];
            self.inspector_tab = InspectorTab::Content;
            self.toast(format!("Added {name}"));
        }
    }

    pub fn duplicate_selected(&mut self) {
        if let Some(cid) = self.selected_clips.first().copied() {
            self.record_undo("Duplicate clip");
            if let Some(new_id) = self.project.active_timeline_mut().duplicate_clip(cid) {
                self.selected_clips = vec![new_id];
                self.audio_engine.sync_project(&self.project);
                self.toast("Duplicated clip to stacked track");
            }
        }
    }

    pub fn split_at_playhead(&mut self) {
        let t = self.playhead;
        let targets: Vec<Uuid> = if !self.selected_clips.is_empty() {
            self.selected_clips.clone()
        } else {
            self.project
                .active_timeline()
                .tracks
                .iter()
                .filter_map(|tr| tr.active_clip_at(t).map(|c| c.id))
                .collect()
        };
        if targets.is_empty() {
            return;
        }
        self.record_undo("Split at playhead");
        let mut split_count = 0;
        for id in targets {
            if self.project.active_timeline_mut().split_clip(id, t).is_some() {
                split_count += 1;
            }
        }
        if split_count > 0 {
            self.toast(format!("Split {split_count} clip(s)"));
        }
    }

    pub fn delete_selected(&mut self, ripple: bool) {
        if self.selected_clips.is_empty() {
            return;
        }
        let ids = std::mem::take(&mut self.selected_clips);
        self.record_undo(if ripple { "Ripple Delete" } else { "Delete" });
        let n = self.project.active_timeline_mut().delete_clips(&ids, ripple);
        self.audio_engine.sync_project(&self.project);
        self.toast(format!("Removed {n} clip(s)"));
    }

    pub fn run_beat_detection(&mut self) {
        let Some(asset_id) = self.project.assets.iter().find(|a| a.has_audio).map(|a| a.id) else {
            self.toast("No audio asset to analyze");
            return;
        };
        let Some(audio) = self.audio_engine.assets.read().get(&asset_id).cloned() else {
            self.toast("Audio buffer not decoded yet");
            return;
        };
        let beats = detect_beats(&audio.samples, audio.sample_rate, 0.72);
        let count = beats.len();
        self.record_undo("Add beat markers");
        for b in beats {
            self.project.active_timeline_mut().markers.push(TimelineMarker::beat(b));
        }
        self.toast(format!("Detected {count} beats"));
    }

    pub fn run_silence_detection(&mut self) {
        let Some(asset_id) = self.project.assets.iter().find(|a| a.has_audio).map(|a| a.id) else {
            self.toast("No audio asset to analyze");
            return;
        };
        let Some(audio) = self.audio_engine.assets.read().get(&asset_id).cloned() else {
            self.toast("Audio buffer not decoded yet");
            return;
        };
        self.detected_silences = detect_silences(&audio.samples, audio.sample_rate, -36.0, 350, 60);
        self.toast(format!("Found {} silent span(s)", self.detected_silences.len()));
    }

    pub fn save_project(&mut self) {
        let path = self.project_path.clone().or_else(|| {
            rfd::FileDialog::new()
                .add_filter("Lumen Project", &["json"])
                .set_file_name("project.lumen.json")
                .save_file()
        });
        if let Some(p) = path {
            match self.project.save_to_file(&p) {
                Ok(()) => {
                    self.project_path = Some(p.clone());
                    self.dirty_since_save = false;
                    self.toast(format!("Saved {}", p.file_name().unwrap_or_default().to_string_lossy()));
                }
                Err(e) => self.toast(format!("Save error: {e}")),
            }
        }
    }

    pub fn open_project_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Lumen Project", &["json"])
            .pick_file()
        {
            match Project::load_from_file(&p) {
                Ok(proj) => {
                    self.project = proj;
                    self.project_path = Some(p);
                    self.history.clear();
                    self.audio_engine.sync_project(&self.project);
                    self.dirty_preview = true;
                    self.toast("Project loaded");
                }
                Err(e) => self.toast(format!("Load error: {e}")),
            }
        }
    }
}
