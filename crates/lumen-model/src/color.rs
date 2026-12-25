use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Control point in a normalized `[0..=1, 0..=1]` curve.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CurvePoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurveChannel {
    pub points: Vec<CurvePoint>,
}

impl Default for CurveChannel {
    fn default() -> Self {
        Self {
            points: vec![CurvePoint { x: 0.0, y: 0.0 }, CurvePoint { x: 1.0, y: 1.0 }],
        }
    }
}

impl CurveChannel {
    /// Sample curve at `x` in `0.0..=1.0` using smooth monotone cubic interpolation.
    pub fn sample(&self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        let pts = &self.points;
        if pts.is_empty() {
            return x;
        }
        if pts.len() == 1 {
            return pts[0].y.clamp(0.0, 1.0);
        }
        if x <= pts[0].x {
            return pts[0].y.clamp(0.0, 1.0);
        }
        if x >= pts[pts.len() - 1].x {
            return pts[pts.len() - 1].y.clamp(0.0, 1.0);
        }
        for i in 0..pts.len() - 1 {
            let a = pts[i];
            let b = pts[i + 1];
            if x >= a.x && x <= b.x {
                let dx = (b.x - a.x).max(1e-5);
                let t = ((x - a.x) / dx).clamp(0.0, 1.0);
                // Smoothstepped tangent blend for artifact-free grading curves.
                let s = t * t * (3.0 - 2.0 * t);
                let y = a.y + (b.y - a.y) * (t * 0.65 + s * 0.35);
                return y.clamp(0.0, 1.0);
            }
        }
        x
    }

    /// Bake curve to a 256-entry normalized lookup table for fast GPU upload.
    pub fn bake_lut_256(&self) -> [f32; 256] {
        let mut lut = [0.0_f32; 256];
        for (i, v) in lut.iter_mut().enumerate() {
            *v = self.sample(i as f32 / 255.0);
        }
        lut
    }
}

/// 3-Way Color Wheel control (RGB tint offset + master luminance offset).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColorWheel {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub master: f32,
}

impl Default for ColorWheel {
    fn default() -> Self {
        Self { r: 0.0, g: 0.0, b: 0.0, master: 0.0 }
    }
}

/// Per-band HSL adjustment across 8 hue bands (Red, Orange, Yellow, Green, Cyan, Blue, Purple, Magenta).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct HslShift {
    /// Hue shift in degrees (-180..=180).
    pub hue_deg: f32,
    /// Saturation multiplier delta (-1.0..=1.0).
    pub sat: f32,
    /// Luminance delta (-1.0..=1.0).
    pub lum: f32,
}

pub const HSL_BAND_NAMES: [&str; 8] = [
    "Red", "Orange", "Yellow", "Green", "Cyan", "Blue", "Purple", "Magenta",
];

/// Complete real-time GPU color grading parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColorGrade {
    pub enabled: bool,
    /// Exposure in EV stops (-4.0..=4.0).
    pub exposure: f32,
    /// Contrast (-1.0..=1.0).
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub whites: f32,
    pub blacks: f32,
    /// Color temperature (-1.0 cool .. +1.0 warm).
    pub temperature: f32,
    /// Color tint (-1.0 green .. +1.0 magenta).
    pub tint: f32,
    pub vibrance: f32,
    /// Saturation multiplier (0.0 grayscale, 1.0 neutral, 2.0 vivid).
    pub saturation: f32,
    pub lift: ColorWheel,
    pub gamma: ColorWheel,
    pub gain: ColorWheel,
    pub curve_luma: CurveChannel,
    pub curve_red: CurveChannel,
    pub curve_green: CurveChannel,
    pub curve_blue: CurveChannel,
    pub hsl_bands: [HslShift; 8],
    pub lut_path: Option<PathBuf>,
    pub lut_intensity: f32,
}

impl Default for ColorGrade {
    fn default() -> Self {
        Self {
            enabled: true,
            exposure: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            whites: 0.0,
            blacks: 0.0,
            temperature: 0.0,
            tint: 0.0,
            vibrance: 0.0,
            saturation: 1.0,
            lift: ColorWheel::default(),
            gamma: ColorWheel::default(),
            gain: ColorWheel::default(),
            curve_luma: CurveChannel::default(),
            curve_red: CurveChannel::default(),
            curve_green: CurveChannel::default(),
            curve_blue: CurveChannel::default(),
            hsl_bands: [HslShift::default(); 8],
            lut_path: None,
            lut_intensity: 1.0,
        }
    }
}

impl ColorGrade {
    pub fn is_neutral(&self) -> bool {
        if !self.enabled {
            return true;
        }
        self.exposure.abs() < 1e-4
            && self.contrast.abs() < 1e-4
            && self.highlights.abs() < 1e-4
            && self.shadows.abs() < 1e-4
            && self.whites.abs() < 1e-4
            && self.blacks.abs() < 1e-4
            && self.temperature.abs() < 1e-4
            && self.tint.abs() < 1e-4
            && self.vibrance.abs() < 1e-4
            && (self.saturation - 1.0).abs() < 1e-4
            && self.lift == ColorWheel::default()
            && self.gamma == ColorWheel::default()
            && self.gain == ColorWheel::default()
            && self.lut_path.is_none()
            && self.curve_luma == CurveChannel::default()
            && self.curve_red == CurveChannel::default()
            && self.curve_green == CurveChannel::default()
            && self.curve_blue == CurveChannel::default()
            && self.hsl_bands.iter().all(|b| b.hue_deg.abs() < 1e-4 && b.sat.abs() < 1e-4 && b.lum.abs() < 1e-4)
    }

    pub fn preset_cinematic_teal_orange() -> Self {
        Self {
            contrast: 0.16,
            highlights: -0.18,
            shadows: 0.12,
            saturation: 1.08,
            temperature: 0.08,
            lift: ColorWheel { r: -0.04, g: 0.01, b: 0.06, master: -0.01 },
            gain: ColorWheel { r: 0.06, g: 0.02, b: -0.04, master: 0.02 },
            ..Default::default()
        }
    }

    pub fn preset_crisp_editorial() -> Self {
        Self {
            exposure: 0.12,
            contrast: 0.12,
            whites: 0.1,
            blacks: -0.08,
            vibrance: 0.18,
            saturation: 1.02,
            ..Default::default()
        }
    }

    pub fn preset_moody_film() -> Self {
        let mut g = Self {
            exposure: -0.1,
            contrast: 0.08,
            highlights: -0.25,
            blacks: 0.06,
            saturation: 0.84,
            temperature: 0.05,
            ..Default::default()
        };
        g.curve_luma.points = vec![
            CurvePoint { x: 0.0, y: 0.05 },
            CurvePoint { x: 0.25, y: 0.22 },
            CurvePoint { x: 0.75, y: 0.78 },
            CurvePoint { x: 1.0, y: 0.94 },
        ];
        g
    }
}
