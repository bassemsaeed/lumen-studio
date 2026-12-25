use crate::anim::EasingCurve;
use crate::time::{ColorRgba, TimeUs};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TransitionAlign {
    Start,
    #[default]
    Center,
    End,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TransitionKind {
    CrossDissolve,
    DipToColor {
        color: ColorRgba,
    },
    WhipPan {
        angle_deg: f32,
        blur_amount: f32,
    },
    CrossZoom {
        strength: f32,
        chromatic_split: f32,
    },
    DirectionalPush {
        angle_deg: f32,
    },
    DirectionalBlurDissolve {
        angle_deg: f32,
        blur_amount: f32,
    },
    SplitScreenReveal {
        angle_deg: f32,
        softness: f32,
    },
    Wipe {
        angle_deg: f32,
        softness: f32,
    },
    FilmBurnLightLeak {
        tint: ColorRgba,
        intensity: f32,
    },
    LumaMatte {
        matte_asset_id: Option<Uuid>,
        softness: f32,
        invert: bool,
    },
    /// Live hot-reloaded custom WGSL transition shader.
    CustomWgsl {
        shader_path: PathBuf,
        direction: f32,
        intensity: f32,
        softness: f32,
    },
}

impl TransitionKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::CrossDissolve => "Cross Dissolve",
            Self::DipToColor { .. } => "Dip to Color",
            Self::WhipPan { .. } => "Whip Pan",
            Self::CrossZoom { .. } => "Cross Zoom",
            Self::DirectionalPush { .. } => "Directional Push",
            Self::DirectionalBlurDissolve { .. } => "Directional Blur Dissolve",
            Self::SplitScreenReveal { .. } => "Split-Screen Reveal",
            Self::Wipe { .. } => "Wipe",
            Self::FilmBurnLightLeak { .. } => "Film Burn / Light Leak",
            Self::LumaMatte { .. } => "Luma Matte",
            Self::CustomWgsl { .. } => "Custom WGSL Shader",
        }
    }

    pub fn shader_id(&self) -> u32 {
        match self {
            Self::CrossDissolve => 0,
            Self::DipToColor { .. } => 1,
            Self::WhipPan { .. } => 2,
            Self::CrossZoom { .. } => 3,
            Self::DirectionalPush { .. } => 4,
            Self::DirectionalBlurDissolve { .. } => 5,
            Self::SplitScreenReveal { .. } => 6,
            Self::Wipe { .. } => 7,
            Self::FilmBurnLightLeak { .. } => 8,
            Self::LumaMatte { .. } => 9,
            Self::CustomWgsl { .. } => 10,
        }
    }

    pub fn catalog() -> Vec<(&'static str, TransitionKind)> {
        vec![
            ("Cross Dissolve", Self::CrossDissolve),
            ("Dip to Black", Self::DipToColor { color: ColorRgba::BLACK }),
            ("Dip to White", Self::DipToColor { color: ColorRgba::WHITE }),
            ("Whip Pan (Right)", Self::WhipPan { angle_deg: 0.0, blur_amount: 1.0 }),
            ("Whip Pan (Up)", Self::WhipPan { angle_deg: 90.0, blur_amount: 1.0 }),
            ("Cross Zoom", Self::CrossZoom { strength: 0.8, chromatic_split: 0.35 }),
            ("Directional Push", Self::DirectionalPush { angle_deg: 0.0 }),
            ("Directional Blur Dissolve", Self::DirectionalBlurDissolve { angle_deg: 0.0, blur_amount: 0.7 }),
            ("Split-Screen Reveal", Self::SplitScreenReveal { angle_deg: 0.0, softness: 0.04 }),
            ("Smooth Wipe", Self::Wipe { angle_deg: 0.0, softness: 0.12 }),
            ("Film Burn / Light Leak", Self::FilmBurnLightLeak { tint: ColorRgba::from_u8(255, 130, 50, 255), intensity: 1.0 }),
            ("Luma Matte Wipe", Self::LumaMatte { matte_asset_id: None, softness: 0.15, invert: false }),
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub id: Uuid,
    pub track_id: Uuid,
    pub from_clip_id: Option<Uuid>,
    pub to_clip_id: Option<Uuid>,
    pub start: TimeUs,
    pub duration: TimeUs,
    pub align: TransitionAlign,
    pub easing: EasingCurve,
    pub kind: TransitionKind,
    pub audio_crossfade_linked: bool,
}

impl Transition {
    pub fn new(
        track_id: Uuid,
        from_clip_id: Option<Uuid>,
        to_clip_id: Option<Uuid>,
        center: TimeUs,
        duration: TimeUs,
        kind: TransitionKind,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            track_id,
            from_clip_id,
            to_clip_id,
            start: TimeUs((center.0 - duration.0 / 2).max(0)),
            duration: TimeUs(duration.0.max(50_000)),
            align: TransitionAlign::Center,
            easing: EasingCurve::EASE_IN_OUT,
            kind,
            audio_crossfade_linked: true,
        }
    }

    pub fn end(&self) -> TimeUs {
        self.start + self.duration
    }

    pub fn progress_at(&self, t: TimeUs) -> Option<f32> {
        if t < self.start || t > self.end() {
            return None;
        }
        let u = ((t.0 - self.start.0) as f32 / self.duration.0.max(1) as f32).clamp(0.0, 1.0);
        Some(self.easing.evaluate(u, self.duration.as_secs_f64() as f32))
    }
}
