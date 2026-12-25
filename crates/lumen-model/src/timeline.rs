use crate::anim::AnimProp;
use crate::audio::{AudioBusId, AudioEffectInstance, FadeCurve};
use crate::captions::CaptionTrackData;
use crate::color::ColorGrade;
use crate::effects::{CardStyle, EffectInstance, Transform2D};
use crate::mask::{MaskStack, MotionTrackData, TrackMatteConfig};
use crate::text::{RichTextClip, VectorShapeClip};
use crate::time::{ColorRgba, TimeUs};
use crate::transition::Transition;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TrackKind {
    #[default]
    Video,
    Audio,
    Text,
    Shape,
    Caption,
    Adjustment,
    Camera,
    Null,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MediaKind {
    #[default]
    Video,
    Audio,
    Image,
    Svg,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaAsset {
    pub id: Uuid,
    pub name: String,
    pub path: PathBuf,
    pub proxy_path: Option<PathBuf>,
    pub kind: MediaKind,
    pub duration: TimeUs,
    pub width: u32,
    pub height: u32,
    pub fps: crate::time::Fps,
    pub has_audio: bool,
    pub audio_channels: u16,
    pub audio_sample_rate: u32,
    pub codec_name: String,
    pub file_size_bytes: u64,
    pub color_tag: Option<ColorRgba>,
    #[serde(default)]
    pub beat_markers: Vec<TimeUs>,
}

/// Time remapping supporting constant speed, reverse, freeze frame, and Bezier speed ramping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeRemap {
    pub speed: f32,
    pub reverse: bool,
    pub freeze_frame: Option<TimeUs>,
    /// Optional animated speed multiplier curve (1.0 = normal, 2.0 = 2x fast, 0.25 = slow-mo).
    pub speed_curve: Option<AnimProp>,
}

impl Default for TimeRemap {
    fn default() -> Self {
        Self {
            speed: 1.0,
            reverse: false,
            freeze_frame: None,
            speed_curve: None,
        }
    }
}

impl TimeRemap {
    /// Numerically integrate speed curve to convert clip-local timeline time into source media time.
    pub fn timeline_to_source_time(&self, local_t: TimeUs, source_in: TimeUs, clip_dur: TimeUs) -> TimeUs {
        if let Some(freeze) = self.freeze_frame {
            return freeze;
        }
        let local_clamped = local_t.clamp(TimeUs::ZERO, clip_dur);
        let offset_us = if let Some(curve) = &self.speed_curve {
            let steps = 64;
            let dt = local_clamped.as_secs_f64() / steps as f64;
            let mut acc = 0.0_f64;
            for i in 0..steps {
                let sample_t = TimeUs::from_secs_f64((i as f64 + 0.5) * dt);
                let spd = curve.eval(sample_t).clamp(0.02, 16.0) as f64;
                acc += spd * dt;
            }
            (acc * 1_000_000.0).round() as i64
        } else {
            (local_clamped.0 as f64 * (self.speed.abs().max(0.02) as f64)).round() as i64
        };

        if self.reverse {
            let end = source_in.0 + (clip_dur.0 as f64 * self.speed.abs().max(0.02) as f64).round() as i64;
            TimeUs((end - offset_us).max(0))
        } else {
            TimeUs((source_in.0 + offset_us).max(0))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ClipContent {
    Media {
        asset_id: Uuid,
        source_in: TimeUs,
    },
    Text(RichTextClip),
    Shape(VectorShapeClip),
    Captions(CaptionTrackData),
    SolidColor {
        color: ColorRgba,
    },
    AdjustmentLayer,
    Compound {
        nested_timeline: Box<Timeline>,
    },
    NullObject,
    Camera2D,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: Uuid,
    pub track_id: Uuid,
    pub name: String,
    pub start: TimeUs,
    pub duration: TimeUs,
    pub enabled: bool,
    pub locked: bool,
    pub color_label: ColorRgba,
    /// Optional link group ID connecting video & audio clips (unlink for J-cuts / L-cuts).
    pub link_group_id: Option<Uuid>,
    pub content: ClipContent,
    pub transform: Transform2D,
    pub card: CardStyle,
    pub masks: MaskStack,
    pub track_matte: TrackMatteConfig,
    pub motion_tracks: Vec<MotionTrackData>,
    pub color_grade: ColorGrade,
    pub effects: Vec<EffectInstance>,
    pub time_remap: TimeRemap,
    // Audio properties on the clip
    pub audio_gain_db: AnimProp,
    pub audio_pan: AnimProp,
    pub audio_fade_in: TimeUs,
    pub audio_fade_out: TimeUs,
    pub audio_fade_curve: FadeCurve,
    pub audio_bus: AudioBusId,
    pub audio_effects: Vec<AudioEffectInstance>,
    pub audio_muted: bool,
}

impl Clip {
    pub fn new(track_id: Uuid, name: impl Into<String>, start: TimeUs, duration: TimeUs, content: ClipContent) -> Self {
        let color_label = match &content {
            ClipContent::Media { .. } => ColorRgba::from_u8(59, 130, 246, 255),
            ClipContent::Text(_) => ColorRgba::from_u8(168, 85, 247, 255),
            ClipContent::Shape(_) => ColorRgba::from_u8(245, 158, 11, 255),
            ClipContent::Captions(_) => ColorRgba::from_u8(20, 184, 166, 255),
            ClipContent::SolidColor { .. } => ColorRgba::from_u8(100, 116, 139, 255),
            ClipContent::AdjustmentLayer => ColorRgba::from_u8(236, 72, 153, 255),
            ClipContent::Compound { .. } => ColorRgba::from_u8(16, 185, 129, 255),
            ClipContent::NullObject | ClipContent::Camera2D => ColorRgba::from_u8(244, 63, 94, 255),
        };
        Self {
            id: Uuid::new_v4(),
            track_id,
            name: name.into(),
            start,
            duration: TimeUs(duration.0.max(16_667)),
            enabled: true,
            locked: false,
            color_label,
            link_group_id: None,
            content,
            transform: Transform2D::default(),
            card: CardStyle::default(),
            masks: MaskStack::default(),
            track_matte: TrackMatteConfig::default(),
            motion_tracks: Vec::new(),
            color_grade: ColorGrade::default(),
            effects: Vec::new(),
            time_remap: TimeRemap::default(),
            audio_gain_db: AnimProp::constant(0.0),
            audio_pan: AnimProp::constant(0.0),
            audio_fade_in: TimeUs::ZERO,
            audio_fade_out: TimeUs::ZERO,
            audio_fade_curve: FadeCurve::EqualPower,
            audio_bus: AudioBusId::Dialogue,
            audio_effects: Vec::new(),
            audio_muted: false,
        }
    }

    pub fn end(&self) -> TimeUs {
        self.start + self.duration
    }

    pub fn contains(&self, t: TimeUs) -> bool {
        t >= self.start && t < self.end()
    }

    pub fn source_in(&self) -> TimeUs {
        match &self.content {
            ClipContent::Media { source_in, .. } => *source_in,
            _ => TimeUs::ZERO,
        }
    }

    pub fn set_source_in(&mut self, value: TimeUs) {
        if let ClipContent::Media { source_in, .. } = &mut self.content {
            *source_in = TimeUs(value.0.max(0));
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: Uuid,
    pub name: String,
    pub kind: TrackKind,
    pub height_px: f32,
    pub muted: bool,
    pub solo: bool,
    pub locked: bool,
    pub visible: bool,
    pub audio_bus: AudioBusId,
    pub clips: Vec<Clip>,
}

impl Track {
    pub fn new(name: impl Into<String>, kind: TrackKind) -> Self {
        let height_px = match kind {
            TrackKind::Video => 48.0,
            TrackKind::Audio => 42.0,
            TrackKind::Text | TrackKind::Shape | TrackKind::Caption => 40.0,
            _ => 34.0,
        };
        let audio_bus = match kind {
            TrackKind::Audio => AudioBusId::Music,
            _ => AudioBusId::Dialogue,
        };
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            kind,
            height_px,
            muted: false,
            solo: false,
            locked: false,
            visible: true,
            audio_bus,
            clips: Vec::new(),
        }
    }

    pub fn sort_clips(&mut self) {
        self.clips.sort_by_key(|c| c.start);
    }

    pub fn active_clip_at(&self, t: TimeUs) -> Option<&Clip> {
        if !self.visible {
            return None;
        }
        self.clips.iter().find(|c| c.enabled && c.contains(t))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MarkerKind {
    #[default]
    Manual,
    Beat,
    Chapter,
    Todo,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimelineMarker {
    pub id: Uuid,
    pub time: TimeUs,
    pub label: String,
    pub color: ColorRgba,
    pub kind: MarkerKind,
}

impl TimelineMarker {
    pub fn manual(time: TimeUs, label: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            time,
            label: label.into(),
            color: ColorRgba::GOLD,
            kind: MarkerKind::Manual,
        }
    }

    pub fn beat(time: TimeUs) -> Self {
        Self {
            id: Uuid::new_v4(),
            time,
            label: "Beat".to_string(),
            color: ColorRgba::from_u8(56, 189, 248, 220),
            kind: MarkerKind::Beat,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    pub id: Uuid,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: crate::time::Fps,
    pub tracks: Vec<Track>,
    pub transitions: Vec<Transition>,
    pub markers: Vec<TimelineMarker>,
    pub mark_in: Option<TimeUs>,
    pub mark_out: Option<TimeUs>,
}

impl Default for Timeline {
    fn default() -> Self {
        let mut t = Self {
            id: Uuid::new_v4(),
            name: "Main Sequence".to_string(),
            width: 1920,
            height: 1080,
            fps: crate::time::Fps::FPS_30,
            tracks: Vec::new(),
            transitions: Vec::new(),
            markers: Vec::new(),
            mark_in: None,
            mark_out: None,
        };
        t.tracks.push(Track::new("V1 Main", TrackKind::Video));
        t.tracks.push(Track::new("V2 Overlay", TrackKind::Video));
        t.tracks.push(Track::new("T1 Titles", TrackKind::Text));
        t.tracks.push(Track::new("A1 Dialogue", TrackKind::Audio));
        t.tracks[3].audio_bus = AudioBusId::Dialogue;
        t.tracks.push(Track::new("A2 Music", TrackKind::Audio));
        t.tracks[4].audio_bus = AudioBusId::Music;
        t
    }
}

impl Timeline {
    pub fn duration(&self) -> TimeUs {
        self.tracks
            .iter()
            .flat_map(|tr| tr.clips.iter())
            .map(|c| c.end())
            .max()
            .unwrap_or(TimeUs::from_secs_f64(10.0))
    }

    pub fn add_track(&mut self, name: impl Into<String>, kind: TrackKind) -> Uuid {
        let tr = Track::new(name, kind);
        let id = tr.id;
        self.tracks.push(tr);
        id
    }

    pub fn find_clip(&self, id: Uuid) -> Option<&Clip> {
        self.tracks.iter().flat_map(|t| t.clips.iter()).find(|c| c.id == id)
    }

    pub fn find_clip_mut(&mut self, id: Uuid) -> Option<&mut Clip> {
        self.tracks.iter_mut().flat_map(|t| t.clips.iter_mut()).find(|c| c.id == id)
    }

    pub fn find_track(&self, id: Uuid) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    pub fn find_track_mut(&mut self, id: Uuid) -> Option<&mut Track> {
        self.tracks.iter_mut().find(|t| t.id == id)
    }

    pub fn add_clip(&mut self, track_id: Uuid, mut clip: Clip) -> Option<Uuid> {
        let tr = self.find_track_mut(track_id)?;
        clip.track_id = track_id;
        let id = clip.id;
        tr.clips.push(clip);
        tr.sort_clips();
        Some(id)
    }

    /// Split the specified clip at `at_time`, returning the new right-hand clip ID.
    pub fn split_clip(&mut self, clip_id: Uuid, at_time: TimeUs) -> Option<Uuid> {
        let tr = self.tracks.iter_mut().find(|t| t.clips.iter().any(|c| c.id == clip_id))?;
        let idx = tr.clips.iter().position(|c| c.id == clip_id)?;
        let min_slice = TimeUs(33_333);
        let clip_start = tr.clips[idx].start;
        let clip_end = tr.clips[idx].end();
        if at_time <= clip_start + min_slice || at_time >= clip_end - min_slice {
            return None;
        }
        let left_dur = at_time - clip_start;
        let right_dur = clip_end - at_time;
        let mut right = tr.clips[idx].clone();
        right.id = Uuid::new_v4();
        right.start = at_time;
        right.duration = right_dur;
        right.audio_fade_in = TimeUs::ZERO;
        if let ClipContent::Media { source_in, .. } = &mut right.content {
            let speed = right.time_remap.speed.abs().max(0.02) as f64;
            *source_in = TimeUs(source_in.0 + (left_dur.0 as f64 * speed).round() as i64);
        }
        // Trim left clip.
        tr.clips[idx].duration = left_dur;
        tr.clips[idx].audio_fade_out = TimeUs::ZERO;
        let new_id = right.id;
        tr.clips.insert(idx + 1, right);
        Some(new_id)
    }

    /// Delete clips by ID; if `ripple` is true, close the gap on their track.
    pub fn delete_clips(&mut self, ids: &[Uuid], ripple: bool) -> usize {
        let mut removed = 0;
        for tr in &mut self.tracks {
            if ripple {
                let mut gaps: Vec<(TimeUs, TimeUs)> = tr
                    .clips
                    .iter()
                    .filter(|c| ids.contains(&c.id))
                    .map(|c| (c.start, c.duration))
                    .collect();
                gaps.sort_by_key(|(s, _)| *s);
                let before = tr.clips.len();
                tr.clips.retain(|c| !ids.contains(&c.id));
                removed += before - tr.clips.len();
                // Shift clips left by cumulative removed duration prior to them.
                for clip in &mut tr.clips {
                    let shift: i64 = gaps
                        .iter()
                        .filter(|(s, _)| *s < clip.start)
                        .map(|(_, d)| d.0)
                        .sum();
                    clip.start = TimeUs((clip.start.0 - shift).max(0));
                }
            } else {
                let before = tr.clips.len();
                tr.clips.retain(|c| !ids.contains(&c.id));
                removed += before - tr.clips.len();
            }
        }
        self.transitions.retain(|tr| {
            tr.from_clip_id.map_or(true, |id| !ids.contains(&id))
                && tr.to_clip_id.map_or(true, |id| !ids.contains(&id))
        });
        removed
    }

    /// Trim left edge of a clip (adjusting `source_in` for media clips).
    pub fn trim_clip_start(&mut self, clip_id: Uuid, new_start: TimeUs) {
        if let Some(clip) = self.find_clip_mut(clip_id) {
            let old_start = clip.start;
            let end = clip.end();
            let clamped = TimeUs(new_start.0.clamp(0, end.0 - 33_333));
            let delta = clamped.0 - old_start.0;
            clip.start = clamped;
            clip.duration = end - clamped;
            if let ClipContent::Media { source_in, .. } = &mut clip.content {
                let speed = clip.time_remap.speed.abs().max(0.02) as f64;
                source_in.0 = (source_in.0 + (delta as f64 * speed).round() as i64).max(0);
            }
        }
    }

    /// Trim right edge of a clip.
    pub fn trim_clip_end(&mut self, clip_id: Uuid, new_end: TimeUs) {
        if let Some(clip) = self.find_clip_mut(clip_id) {
            let dur = (new_end.0 - clip.start.0).max(33_333);
            clip.duration = TimeUs(dur);
        }
    }

    /// Slip edit: shift `source_in` without changing timeline position or duration.
    pub fn slip_clip(&mut self, clip_id: Uuid, delta_source: TimeUs) {
        if let Some(clip) = self.find_clip_mut(clip_id) {
            let cur = clip.source_in();
            clip.set_source_in(TimeUs((cur.0 + delta_source.0).max(0)));
        }
    }

    /// Move a clip to another track (stacking/unstacking across tracks) and update its start time.
    pub fn move_clip_to_track(&mut self, clip_id: Uuid, target_track_id: Uuid, new_start: TimeUs) -> bool {
        if !self.tracks.iter().any(|t| t.id == target_track_id) {
            return false;
        }
        let mut extracted: Option<Clip> = None;
        for tr in &mut self.tracks {
            if let Some(pos) = tr.clips.iter().position(|c| c.id == clip_id) {
                extracted = Some(tr.clips.remove(pos));
                break;
            }
        }
        let Some(mut clip) = extracted else {
            return false;
        };
        clip.track_id = target_track_id;
        clip.start = TimeUs(new_start.0.max(0));
        if let Some(target) = self.tracks.iter_mut().find(|t| t.id == target_track_id) {
            target.clips.push(clip);
            target.sort_clips();
            true
        } else {
            false
        }
    }

    /// Reorder a track up (`delta < 0` toward base) or down (`delta > 0` toward higher layer).
    pub fn move_track(&mut self, track_id: Uuid, delta: isize) -> bool {
        let Some(idx) = self.tracks.iter().position(|t| t.id == track_id) else {
            return false;
        };
        let target = idx as isize + delta;
        if target < 0 || target >= self.tracks.len() as isize || target as usize == idx {
            return false;
        }
        self.tracks.swap(idx, target as usize);
        true
    }

    /// Check whether a time interval `[start, start + duration)` has no overlapping clips on `track_id`.
    pub fn is_range_free(&self, track_id: Uuid, start: TimeUs, duration: TimeUs, exclude: Option<Uuid>) -> bool {
        let Some(tr) = self.find_track(track_id) else {
            return false;
        };
        let end = start + duration;
        !tr.clips.iter().any(|c| {
            if Some(c.id) == exclude {
                return false;
            }
            c.start < end && c.end() > start
        })
    }

    /// Find an existing compatible track with free space at `[start, start + duration)`,
    /// or automatically create a new stacked track above existing compatible tracks.
    pub fn find_free_track_or_create(&mut self, kind: TrackKind, start: TimeUs, duration: TimeUs) -> Uuid {
        let is_audio = kind == TrackKind::Audio;
        let compatible = |tk: TrackKind| {
            if is_audio {
                tk == TrackKind::Audio
            } else {
                tk == kind || (kind == TrackKind::Shape && tk == TrackKind::Text)
            }
        };

        for tr in &self.tracks {
            if compatible(tr.kind) && self.is_range_free(tr.id, start, duration, None) {
                return tr.id;
            }
        }
        // Fallback: check any non-audio visual track for shape/text if none strictly matched.
        if !is_audio {
            for tr in &self.tracks {
                if tr.kind != TrackKind::Audio && tr.kind != TrackKind::Null && tr.kind != TrackKind::Camera
                    && self.is_range_free(tr.id, start, duration, None)
                {
                    return tr.id;
                }
            }
        }

        // Create a new stacked track with a tidy name (`V3`, `T2`, `A3`, etc.).
        let prefix = match kind {
            TrackKind::Video => "V",
            TrackKind::Audio => "A",
            TrackKind::Text => "T",
            TrackKind::Shape => "S",
            TrackKind::Caption => "C",
            TrackKind::Adjustment => "ADJ",
            TrackKind::Camera => "CAM",
            TrackKind::Null => "N",
        };
        let count = self.tracks.iter().filter(|t| t.kind == kind).count() + 1;
        let label = match kind {
            TrackKind::Video => format!("{prefix}{count} Layer"),
            TrackKind::Audio => format!("{prefix}{count} Audio"),
            TrackKind::Text => format!("{prefix}{count} Text"),
            _ => format!("{prefix}{count}"),
        };
        let tr = Track::new(label, kind);
        let new_id = tr.id;
        if is_audio {
            self.tracks.push(tr);
        } else {
            // Insert at the top of the visual stack (before the first Audio track).
            let insert_at = self
                .tracks
                .iter()
                .position(|t| t.kind == TrackKind::Audio)
                .unwrap_or(self.tracks.len());
            self.tracks.insert(insert_at, tr);
        }
        new_id
    }

    /// Duplicate a clip onto a free stacked track at the same start time (or right after it).
    pub fn duplicate_clip(&mut self, clip_id: Uuid) -> Option<Uuid> {
        let orig = self.find_clip(clip_id)?.clone();
        let tr_kind = self.find_track(orig.track_id).map(|t| t.kind).unwrap_or(TrackKind::Video);
        let target_track = self.find_free_track_or_create(tr_kind, orig.start, orig.duration);
        let mut copy = orig;
        copy.id = Uuid::new_v4();
        copy.name = format!("{} Copy", copy.name);
        self.add_clip(target_track, copy)
    }

    /// Unlink selected clip from its audio/video pair for clean J-cuts / L-cuts.
    pub fn unlink_clip(&mut self, clip_id: Uuid) {
        if let Some(clip) = self.find_clip_mut(clip_id) {
            clip.link_group_id = None;
        }
    }

    /// Group selected clips into a reusable Compound Clip (nested timeline).
    pub fn create_compound_clip(&mut self, clip_ids: &[Uuid], name: impl Into<String>) -> Option<Uuid> {
        if clip_ids.is_empty() {
            return None;
        }
        let mut nested = Timeline {
            id: Uuid::new_v4(),
            name: name.into(),
            width: self.width,
            height: self.height,
            fps: self.fps,
            tracks: Vec::new(),
            transitions: Vec::new(),
            markers: Vec::new(),
            mark_in: None,
            mark_out: None,
        };
        let mut min_start = TimeUs(i64::MAX);
        let mut max_end = TimeUs::ZERO;
        let mut target_track: Option<Uuid> = None;

        for tr in &self.tracks {
            let mut extracted = Vec::new();
            for c in &tr.clips {
                if clip_ids.contains(&c.id) {
                    min_start = min_start.min(c.start);
                    max_end = max_end.max(c.end());
                    if target_track.is_none() {
                        target_track = Some(tr.id);
                    }
                    extracted.push(c.clone());
                }
            }
            if !extracted.is_empty() {
                let mut ntr = Track::new(tr.name.clone(), tr.kind);
                ntr.clips = extracted;
                nested.tracks.push(ntr);
            }
        }
        if nested.tracks.is_empty() {
            return None;
        }
        for ntr in &mut nested.tracks {
            for c in &mut ntr.clips {
                c.start = c.start - min_start;
                c.track_id = ntr.id;
            }
        }
        let track_id = target_track?;
        self.delete_clips(clip_ids, false);
        let comp = Clip::new(
            track_id,
            nested.name.clone(),
            min_start,
            TimeUs((max_end.0 - min_start.0).max(100_000)),
            ClipContent::Compound {
                nested_timeline: Box::new(nested),
            },
        );
        self.add_clip(track_id, comp)
    }

    /// Find nearest magnetic snap point (clip edges, playhead, markers, beat markers) within `threshold`.
    pub fn snap_time(&self, raw: TimeUs, playhead: TimeUs, threshold: TimeUs, exclude_clip: Option<Uuid>) -> TimeUs {
        let mut best = raw;
        let mut best_dist = threshold.0;

        let mut check = |candidate: TimeUs| {
            let d = (candidate.0 - raw.0).abs();
            if d < best_dist {
                best_dist = d;
                best = candidate;
            }
        };

        check(TimeUs::ZERO);
        check(playhead);
        if let Some(mi) = self.mark_in {
            check(mi);
        }
        if let Some(mo) = self.mark_out {
            check(mo);
        }
        for m in &self.markers {
            check(m.time);
        }
        for tr in &self.tracks {
            for c in &tr.clips {
                if Some(c.id) == exclude_clip {
                    continue;
                }
                check(c.start);
                check(c.end());
            }
        }
        best
    }

    /// Create a vertical 9:16 (Shorts/Reels) or 1:1 duplicate of this timeline.
    pub fn duplicate_with_aspect(&self, name: impl Into<String>, width: u32, height: u32) -> Self {
        let mut copy = self.clone();
        copy.id = Uuid::new_v4();
        copy.name = name.into();
        copy.width = width;
        copy.height = height;
        copy
    }
}
