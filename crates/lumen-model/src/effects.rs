use crate::anim::AnimProp;
use crate::time::ColorRgba;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    SoftLight,
    HardLight,
    Add,
    ColorDodge,
    ColorBurn,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

impl BlendMode {
    pub const ALL: [Self; 15] = [
        Self::Normal,
        Self::Multiply,
        Self::Screen,
        Self::Overlay,
        Self::SoftLight,
        Self::HardLight,
        Self::Add,
        Self::ColorDodge,
        Self::ColorBurn,
        Self::Difference,
        Self::Exclusion,
        Self::Hue,
        Self::Saturation,
        Self::Color,
        Self::Luminosity,
    ];

    pub fn index(self) -> u32 {
        match self {
            Self::Normal => 0,
            Self::Multiply => 1,
            Self::Screen => 2,
            Self::Overlay => 3,
            Self::SoftLight => 4,
            Self::HardLight => 5,
            Self::Add => 6,
            Self::ColorDodge => 7,
            Self::ColorBurn => 8,
            Self::Difference => 9,
            Self::Exclusion => 10,
            Self::Hue => 11,
            Self::Saturation => 12,
            Self::Color => 13,
            Self::Luminosity => 14,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Multiply => "Multiply",
            Self::Screen => "Screen",
            Self::Overlay => "Overlay",
            Self::SoftLight => "Soft Light",
            Self::HardLight => "Hard Light",
            Self::Add => "Add (Linear Dodge)",
            Self::ColorDodge => "Color Dodge",
            Self::ColorBurn => "Color Burn",
            Self::Difference => "Difference",
            Self::Exclusion => "Exclusion",
            Self::Hue => "Hue",
            Self::Saturation => "Saturation",
            Self::Color => "Color",
            Self::Luminosity => "Luminosity",
        }
    }
}

/// Full 2D + 2.5D transform with movable anchor point, corner-pin, and shutter-angle motion blur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transform2D {
    pub position_x: AnimProp,
    pub position_y: AnimProp,
    /// Normalized anchor point relative to clip box (`0.5, 0.5` = center).
    pub anchor_x: AnimProp,
    pub anchor_y: AnimProp,
    pub scale_x: AnimProp,
    pub scale_y: AnimProp,
    pub scale_linked: bool,
    pub rotation_deg: AnimProp,
    pub skew_x_deg: AnimProp,
    pub skew_y_deg: AnimProp,
    /// 2.5D perspective tilt around X and Y axes in degrees.
    pub tilt_x_deg: AnimProp,
    pub tilt_y_deg: AnimProp,
    pub perspective: f32,
    /// Optional 4-point corner-pin offsets in normalized coordinates `[TL, TR, BR, BL]`.
    pub corner_pin_enabled: bool,
    pub corner_pin: [[f32; 2]; 4],
    pub opacity: AnimProp,
    pub blend_mode: BlendMode,
    /// True GPU multi-sample shutter-angle motion blur.
    pub motion_blur_enabled: bool,
    pub shutter_angle_deg: f32,
    pub motion_blur_samples: u8,
    pub parent_clip_id: Option<Uuid>,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self {
            position_x: AnimProp::constant(0.0),
            position_y: AnimProp::constant(0.0),
            anchor_x: AnimProp::constant(0.5),
            anchor_y: AnimProp::constant(0.5),
            scale_x: AnimProp::constant(1.0),
            scale_y: AnimProp::constant(1.0),
            scale_linked: true,
            rotation_deg: AnimProp::constant(0.0),
            skew_x_deg: AnimProp::constant(0.0),
            skew_y_deg: AnimProp::constant(0.0),
            tilt_x_deg: AnimProp::constant(0.0),
            tilt_y_deg: AnimProp::constant(0.0),
            perspective: 1200.0,
            corner_pin_enabled: false,
            corner_pin: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            opacity: AnimProp::constant(1.0),
            blend_mode: BlendMode::Normal,
            motion_blur_enabled: false,
            shutter_angle_deg: 180.0,
            motion_blur_samples: 8,
            parent_clip_id: None,
        }
    }
}

/// Native "YouTube Graphic" Card controls built directly into every clip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardStyle {
    pub enabled: bool,
    pub crop_left: AnimProp,
    pub crop_right: AnimProp,
    pub crop_top: AnimProp,
    pub crop_bottom: AnimProp,
    pub crop_feather: f32,
    /// Independent corner radii `[TL, TR, BR, BL]` in pixels.
    pub corner_radii: [f32; 4],
    pub border_width: f32,
    pub border_color: ColorRgba,
    pub shadow_enabled: bool,
    pub shadow_color: ColorRgba,
    pub shadow_offset_x: f32,
    pub shadow_offset_y: f32,
    pub shadow_blur: f32,
    pub shadow_spread: f32,
}

impl Default for CardStyle {
    fn default() -> Self {
        Self {
            enabled: false,
            crop_left: AnimProp::constant(0.0),
            crop_right: AnimProp::constant(0.0),
            crop_top: AnimProp::constant(0.0),
            crop_bottom: AnimProp::constant(0.0),
            crop_feather: 0.0,
            corner_radii: [0.0, 0.0, 0.0, 0.0],
            border_width: 0.0,
            border_color: ColorRgba::from_u8(255, 255, 255, 180),
            shadow_enabled: false,
            shadow_color: ColorRgba::new(0.0, 0.0, 0.0, 0.55),
            shadow_offset_x: 0.0,
            shadow_offset_y: 16.0,
            shadow_blur: 32.0,
            shadow_spread: 0.0,
        }
    }
}

/// Reorderable GPU Effects Rack entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectInstance {
    pub id: Uuid,
    pub enabled: bool,
    pub kind: EffectKind,
}

impl EffectInstance {
    pub fn new(kind: EffectKind) -> Self {
        Self {
            id: Uuid::new_v4(),
            enabled: true,
            kind,
        }
    }

    pub fn label(&self) -> &'static str {
        self.kind.label()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EffectKind {
    GaussianBlur {
        radius: AnimProp,
    },
    DirectionalBlur {
        angle_deg: AnimProp,
        amount: AnimProp,
    },
    RadialBlur {
        center: [f32; 2],
        amount: AnimProp,
    },
    LensBlur {
        radius: AnimProp,
        blades: u8,
    },
    GlowBloom {
        threshold: f32,
        intensity: AnimProp,
        radius: f32,
        tint: ColorRgba,
    },
    Sharpen {
        amount: AnimProp,
    },
    FilmGrain {
        amount: AnimProp,
        size: f32,
        colored: bool,
    },
    Halation {
        threshold: f32,
        intensity: AnimProp,
        spread: f32,
    },
    ChromaticAberration {
        amount: AnimProp,
        angle_deg: f32,
    },
    Vignette {
        amount: AnimProp,
        midpoint: f32,
        feather: f32,
    },
    DisplacementMap {
        amount: AnimProp,
        frequency: f32,
        speed: f32,
    },
    PosterizeTime {
        fps: f32,
    },
    ChromaKey {
        key_color: ColorRgba,
        tolerance: f32,
        softness: f32,
        spill_suppression: f32,
        edge_choke: f32,
    },
    LumaKey {
        threshold: f32,
        softness: f32,
        invert: bool,
    },
    MosaicPixelate {
        block_size: AnimProp,
    },
    LensDistortion {
        k1: AnimProp,
        scale: f32,
    },
    EchoTrails {
        decay: f32,
        count: u8,
    },
}

impl EffectKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::GaussianBlur { .. } => "Gaussian Blur",
            Self::DirectionalBlur { .. } => "Directional Blur",
            Self::RadialBlur { .. } => "Radial Blur",
            Self::LensBlur { .. } => "Lens Blur",
            Self::GlowBloom { .. } => "Glow / Bloom",
            Self::Sharpen { .. } => "Sharpen",
            Self::FilmGrain { .. } => "Film Grain",
            Self::Halation { .. } => "Halation",
            Self::ChromaticAberration { .. } => "Chromatic Aberration",
            Self::Vignette { .. } => "Vignette",
            Self::DisplacementMap { .. } => "Displacement Map",
            Self::PosterizeTime { .. } => "Posterize Time",
            Self::ChromaKey { .. } => "Chroma Key",
            Self::LumaKey { .. } => "Luma Key",
            Self::MosaicPixelate { .. } => "Mosaic / Pixelate",
            Self::LensDistortion { .. } => "Lens Distortion",
            Self::EchoTrails { .. } => "Echo / Trails",
        }
    }

    pub fn catalog() -> Vec<(&'static str, EffectKind)> {
        vec![
            ("Gaussian Blur", Self::GaussianBlur { radius: AnimProp::constant(12.0) }),
            ("Directional Blur", Self::DirectionalBlur { angle_deg: AnimProp::constant(0.0), amount: AnimProp::constant(16.0) }),
            ("Radial Blur", Self::RadialBlur { center: [0.5, 0.5], amount: AnimProp::constant(0.25) }),
            ("Lens Blur", Self::LensBlur { radius: AnimProp::constant(10.0), blades: 6 }),
            ("Glow / Bloom", Self::GlowBloom { threshold: 0.72, intensity: AnimProp::constant(0.55), radius: 14.0, tint: ColorRgba::WHITE }),
            ("Sharpen", Self::Sharpen { amount: AnimProp::constant(0.4) }),
            ("Film Grain", Self::FilmGrain { amount: AnimProp::constant(0.18), size: 1.2, colored: false }),
            ("Halation", Self::Halation { threshold: 0.75, intensity: AnimProp::constant(0.45), spread: 10.0 }),
            ("Chromatic Aberration", Self::ChromaticAberration { amount: AnimProp::constant(0.35), angle_deg: 0.0 }),
            ("Vignette", Self::Vignette { amount: AnimProp::constant(0.45), midpoint: 0.55, feather: 0.45 }),
            ("Displacement Map", Self::DisplacementMap { amount: AnimProp::constant(0.12), frequency: 12.0, speed: 1.5 }),
            ("Posterize Time", Self::PosterizeTime { fps: 12.0 }),
            ("Chroma Key", Self::ChromaKey { key_color: ColorRgba::from_u8(0, 177, 64, 255), tolerance: 0.34, softness: 0.14, spill_suppression: 0.6, edge_choke: 0.0 }),
            ("Luma Key", Self::LumaKey { threshold: 0.12, softness: 0.08, invert: false }),
            ("Mosaic / Pixelate", Self::MosaicPixelate { block_size: AnimProp::constant(16.0) }),
            ("Lens Distortion", Self::LensDistortion { k1: AnimProp::constant(-0.18), scale: 1.0 }),
            ("Echo / Trails", Self::EchoTrails { decay: 0.65, count: 4 }),
        ]
    }
}
