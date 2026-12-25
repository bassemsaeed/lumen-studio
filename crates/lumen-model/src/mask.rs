use crate::anim::AnimProp;
use crate::time::TimeUs;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MaskBooleanOp {
    #[default]
    Add,
    Subtract,
    Intersect,
    Difference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum HandleMode {
    #[default]
    Corner,
    Smooth,
    Broken,
}

/// Bezier vertex in normalized clip/frame coordinates (`0.0..=1.0` relative to frame).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BezierVertex {
    pub pos: [f32; 2],
    /// Relative handle offset from `pos`.
    pub handle_in: [f32; 2],
    /// Relative handle offset from `pos`.
    pub handle_out: [f32; 2],
    pub mode: HandleMode,
}

impl BezierVertex {
    pub fn corner(x: f32, y: f32) -> Self {
        Self {
            pos: [x, y],
            handle_in: [0.0, 0.0],
            handle_out: [0.0, 0.0],
            mode: HandleMode::Corner,
        }
    }

    pub fn smooth(x: f32, y: f32, hx: f32, hy: f32) -> Self {
        Self {
            pos: [x, y],
            handle_in: [-hx, -hy],
            handle_out: [hx, hy],
            mode: HandleMode::Smooth,
        }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            pos: [
                self.pos[0] + (other.pos[0] - self.pos[0]) * t,
                self.pos[1] + (other.pos[1] - self.pos[1]) * t,
            ],
            handle_in: [
                self.handle_in[0] + (other.handle_in[0] - self.handle_in[0]) * t,
                self.handle_in[1] + (other.handle_in[1] - self.handle_in[1]) * t,
            ],
            handle_out: [
                self.handle_out[0] + (other.handle_out[0] - self.handle_out[0]) * t,
                self.handle_out[1] + (other.handle_out[1] - self.handle_out[1]) * t,
            ],
            mode: self.mode,
        }
    }
}

/// Keyframed Bezier path snapshot for vertex path morphing / rotoscoping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PathKeyframe {
    pub id: Uuid,
    pub time: TimeUs,
    pub vertices: Vec<BezierVertex>,
    pub closed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MaskShape {
    Rectangle {
        center: [f32; 2],
        size: [f32; 2],
        /// Independent per-corner radii `[TL, TR, BR, BL]` in normalized units.
        corner_radii: [f32; 4],
        rotation_deg: f32,
    },
    Ellipse {
        center: [f32; 2],
        radii: [f32; 2],
        rotation_deg: f32,
    },
    PolygonStar {
        center: [f32; 2],
        outer_radius: f32,
        inner_radius: f32,
        points: u8,
        rotation_deg: f32,
    },
    LinearSplit {
        /// Point on the split line in normalized frame coords.
        origin: [f32; 2],
        angle_deg: f32,
        softness: f32,
    },
    Pill {
        center: [f32; 2],
        size: [f32; 2],
        rotation_deg: f32,
    },
    BezierPath {
        closed: bool,
        keyframes: Vec<PathKeyframe>,
    },
}

impl MaskShape {
    pub fn default_rect() -> Self {
        Self::Rectangle {
            center: [0.5, 0.5],
            size: [0.6, 0.6],
            corner_radii: [0.04, 0.04, 0.04, 0.04],
            rotation_deg: 0.0,
        }
    }

    pub fn default_ellipse() -> Self {
        Self::Ellipse {
            center: [0.5, 0.5],
            radii: [0.28, 0.36],
            rotation_deg: 0.0,
        }
    }

    pub fn default_star() -> Self {
        Self::PolygonStar {
            center: [0.5, 0.5],
            outer_radius: 0.32,
            inner_radius: 0.14,
            points: 5,
            rotation_deg: -90.0,
        }
    }

    pub fn default_pill() -> Self {
        Self::Pill {
            center: [0.5, 0.5],
            size: [0.55, 0.25],
            rotation_deg: 0.0,
        }
    }

    pub fn default_split() -> Self {
        Self::LinearSplit {
            origin: [0.5, 0.5],
            angle_deg: 0.0,
            softness: 0.05,
        }
    }

    pub fn default_bezier() -> Self {
        Self::BezierPath {
            closed: true,
            keyframes: vec![PathKeyframe {
                id: Uuid::new_v4(),
                time: TimeUs::ZERO,
                closed: true,
                vertices: vec![
                    BezierVertex::smooth(0.3, 0.3, 0.06, -0.04),
                    BezierVertex::smooth(0.7, 0.3, 0.06, 0.04),
                    BezierVertex::smooth(0.7, 0.7, -0.06, 0.04),
                    BezierVertex::smooth(0.3, 0.7, -0.06, -0.04),
                ],
            }],
        }
    }

    /// Interpolate vertices for BezierPath morphing at clip-local time.
    pub fn sample_bezier(&self, t: TimeUs) -> Option<(Vec<BezierVertex>, bool)> {
        let Self::BezierPath { closed, keyframes } = self else {
            return None;
        };
        if keyframes.is_empty() {
            return Some((Vec::new(), *closed));
        }
        if keyframes.len() == 1 || t <= keyframes[0].time {
            return Some((keyframes[0].vertices.clone(), keyframes[0].closed));
        }
        let last = keyframes.last().unwrap();
        if t >= last.time {
            return Some((last.vertices.clone(), last.closed));
        }
        for pair in keyframes.windows(2) {
            let a = &pair[0];
            let b = &pair[1];
            if t >= a.time && t <= b.time {
                let u = ((t.0 - a.time.0) as f32 / (b.time.0 - a.time.0).max(1) as f32).clamp(0.0, 1.0);
                if a.vertices.len() == b.vertices.len() {
                    let verts = a
                        .vertices
                        .iter()
                        .zip(b.vertices.iter())
                        .map(|(va, vb)| va.lerp(*vb, u))
                        .collect();
                    return Some((verts, a.closed));
                } else {
                    return Some((a.vertices.clone(), a.closed));
                }
            }
        }
        Some((last.vertices.clone(), last.closed))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaskLayer {
    pub id: Uuid,
    pub name: String,
    pub enabled: bool,
    pub shape: MaskShape,
    pub op: MaskBooleanOp,
    pub inverted: bool,
    pub opacity: AnimProp,
    /// Directional feather X/Y in pixels.
    pub feather_x: AnimProp,
    pub feather_y: AnimProp,
    /// Mask expansion / choke in pixels (positive expands, negative chokes).
    pub expansion: AnimProp,
    /// Optional motion tracker attached to offset this mask.
    pub tracker_id: Option<Uuid>,
}

impl MaskLayer {
    pub fn new(name: impl Into<String>, shape: MaskShape) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            enabled: true,
            shape,
            op: MaskBooleanOp::Add,
            inverted: false,
            opacity: AnimProp::constant(1.0),
            feather_x: AnimProp::constant(0.0),
            feather_y: AnimProp::constant(0.0),
            expansion: AnimProp::constant(0.0),
            tracker_id: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct MaskStack {
    pub layers: Vec<MaskLayer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MaskOverlayMode {
    #[default]
    Outline,
    Tint,
    MarchingAnts,
    AlphaOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TrackMatteMode {
    #[default]
    None,
    Alpha,
    AlphaInverted,
    Luma,
    LumaInverted,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TrackMatteConfig {
    pub mode: TrackMatteMode,
    pub source_track_id: Option<Uuid>,
}

/// 2D / Planar motion tracking data produced by the pyramidal KLT optical-flow tracker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackKeyframe {
    pub time: TimeUs,
    /// Normalized 0..=1 frame coordinates.
    pub pos: [f32; 2],
    pub scale: f32,
    pub rotation_deg: f32,
    /// Optional 4-corner planar quad in normalized coordinates.
    pub corners: Option<[[f32; 2]; 4]>,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotionTrackData {
    pub id: Uuid,
    pub name: String,
    pub target_point: [f32; 2],
    pub patch_radius_px: u32,
    pub keyframes: Vec<TrackKeyframe>,
}

impl MotionTrackData {
    pub fn sample_offset(&self, t: TimeUs) -> ([f32; 2], f32, f32) {
        if self.keyframes.is_empty() {
            return ([0.0, 0.0], 1.0, 0.0);
        }
        let origin = self.keyframes[0].pos;
        if t <= self.keyframes[0].time {
            return ([0.0, 0.0], 1.0, 0.0);
        }
        for pair in self.keyframes.windows(2) {
            let a = &pair[0];
            let b = &pair[1];
            if t >= a.time && t <= b.time {
                let u = ((t.0 - a.time.0) as f32 / (b.time.0 - a.time.0).max(1) as f32).clamp(0.0, 1.0);
                let px = a.pos[0] + (b.pos[0] - a.pos[0]) * u;
                let py = a.pos[1] + (b.pos[1] - a.pos[1]) * u;
                let sc = a.scale + (b.scale - a.scale) * u;
                let rot = a.rotation_deg + (b.rotation_deg - a.rotation_deg) * u;
                return ([px - origin[0], py - origin[1]], sc, rot);
            }
        }
        let last = self.keyframes.last().unwrap();
        ([last.pos[0] - origin[0], last.pos[1] - origin[1]], last.scale, last.rotation_deg)
    }
}
