use serde::{Deserialize, Serialize};
use std::fmt;

/// Timeline timestamp in microseconds (signed to allow pre-roll / offsets).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
pub struct TimeUs(pub i64);

impl TimeUs {
    pub const ZERO: Self = Self(0);
    pub const SECOND: i64 = 1_000_000;

    #[inline]
    pub fn from_secs_f64(secs: f64) -> Self {
        Self((secs * 1_000_000.0).round() as i64)
    }

    #[inline]
    pub fn from_millis(ms: i64) -> Self {
        Self(ms.saturating_mul(1_000))
    }

    #[inline]
    pub fn as_secs_f64(self) -> f64 {
        self.0 as f64 / 1_000_000.0
    }

    #[inline]
    pub fn as_millis_f64(self) -> f64 {
        self.0 as f64 / 1_000.0
    }

    #[inline]
    pub fn max(self, other: Self) -> Self {
        Self(self.0.max(other.0))
    }

    #[inline]
    pub fn min(self, other: Self) -> Self {
        Self(self.0.min(other.0))
    }

    #[inline]
    pub fn clamp(self, min: Self, max: Self) -> Self {
        Self(self.0.clamp(min.0, max.0))
    }

    #[inline]
    pub fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }

    #[inline]
    pub fn saturating_sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }

    /// Format as `HH:MM:SS:FF` for a given frame rate.
    pub fn format_timecode(self, fps: Fps) -> String {
        let neg = self.0 < 0;
        let abs = self.0.unsigned_abs() as f64 / 1_000_000.0;
        let f_rate = fps.as_f64().max(1.0);
        let total_frames = (abs * f_rate).floor() as u64;
        let fps_int = f_rate.round().max(1.0) as u64;
        let frames = total_frames % fps_int;
        let total_secs = total_frames / fps_int;
        let secs = total_secs % 60;
        let mins = (total_secs / 60) % 60;
        let hours = total_secs / 3600;
        if neg {
            format!("-{hours:02}:{mins:02}:{secs:02}:{frames:02}")
        } else {
            format!("{hours:02}:{mins:02}:{secs:02}:{frames:02}")
        }
    }

    /// Format as SRT timestamp `HH:MM:SS,mmm`.
    pub fn format_srt(self) -> String {
        let total_ms = self.0.max(0) / 1_000;
        let ms = total_ms % 1_000;
        let total_secs = total_ms / 1_000;
        let secs = total_secs % 60;
        let mins = (total_secs / 60) % 60;
        let hours = total_secs / 3600;
        format!("{hours:02}:{mins:02}:{secs:02},{ms:03}")
    }

    /// Format as VTT timestamp `HH:MM:SS.mmm`.
    pub fn format_vtt(self) -> String {
        let total_ms = self.0.max(0) / 1_000;
        let ms = total_ms % 1_000;
        let total_secs = total_ms / 1_000;
        let secs = total_secs % 60;
        let mins = (total_secs / 60) % 60;
        let hours = total_secs / 3600;
        format!("{hours:02}:{mins:02}:{secs:02}.{ms:03}")
    }
}

impl std::ops::Add for TimeUs {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self(self.0.saturating_add(rhs.0))
    }
}

impl std::ops::Sub for TimeUs {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(self.0.saturating_sub(rhs.0))
    }
}

impl fmt::Display for TimeUs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_timecode(Fps::FPS_30))
    }
}

/// Rational frame rate (e.g., 30000/1001 for 29.97 fps, 60/1 for 60 fps).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Fps {
    pub num: u32,
    pub den: u32,
}

impl Default for Fps {
    fn default() -> Self {
        Self::FPS_30
    }
}

impl Fps {
    pub const FPS_24: Self = Self { num: 24, den: 1 };
    pub const FPS_23_976: Self = Self { num: 24000, den: 1001 };
    pub const FPS_25: Self = Self { num: 25, den: 1 };
    pub const FPS_29_97: Self = Self { num: 30000, den: 1001 };
    pub const FPS_30: Self = Self { num: 30, den: 1 };
    pub const FPS_50: Self = Self { num: 50, den: 1 };
    pub const FPS_59_94: Self = Self { num: 60000, den: 1001 };
    pub const FPS_60: Self = Self { num: 60, den: 1 };

    #[inline]
    pub fn as_f64(self) -> f64 {
        if self.den == 0 {
            30.0
        } else {
            self.num as f64 / self.den as f64
        }
    }

    #[inline]
    pub fn frame_duration(self) -> TimeUs {
        if self.num == 0 {
            return TimeUs(33_333);
        }
        let us = (1_000_000.0 * self.den as f64 / self.num as f64).round() as i64;
        TimeUs(us.max(1))
    }

    #[inline]
    pub fn frame_to_time(self, frame: i64) -> TimeUs {
        if self.num == 0 {
            return TimeUs::ZERO;
        }
        let us = (frame as f64 * 1_000_000.0 * self.den as f64 / self.num as f64).round() as i64;
        TimeUs(us)
    }

    #[inline]
    pub fn time_to_frame(self, time: TimeUs) -> i64 {
        if self.den == 0 {
            return 0;
        }
        (time.0 as f64 * self.num as f64 / (1_000_000.0 * self.den as f64)).round() as i64
    }

    #[inline]
    pub fn snap_to_frame(self, time: TimeUs) -> TimeUs {
        self.frame_to_time(self.time_to_frame(time))
    }

    pub fn ffmpeg_str(self) -> String {
        format!("{}/{}", self.num.max(1), self.den.max(1))
    }
}

impl fmt::Display for Fps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let v = self.as_f64();
        if (v - v.round()).abs() < 0.001 {
            write!(f, "{} fps", v.round() as u32)
        } else {
            write!(f, "{v:.3} fps")
        }
    }
}

/// RGBA color stored in normalized 0.0..=1.0 sRGB floats.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColorRgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Default for ColorRgba {
    fn default() -> Self {
        Self::WHITE
    }
}

impl ColorRgba {
    pub const TRANSPARENT: Self = Self::new(0.0, 0.0, 0.0, 0.0);
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);
    pub const ACCENT_BLUE: Self = Self::new(0.231, 0.510, 0.965, 1.0);
    pub const GOLD: Self = Self::new(0.961, 0.620, 0.043, 1.0);
    pub const GREEN: Self = Self::new(0.063, 0.725, 0.506, 1.0);
    pub const RED: Self = Self::new(0.957, 0.247, 0.369, 1.0);

    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_u8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: a as f32 / 255.0,
        }
    }

    pub fn to_u8(self) -> [u8; 4] {
        [
            (self.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let s = hex.trim().trim_start_matches('#');
        match s.len() {
            6 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()?;
                let g = u8::from_str_radix(&s[2..4], 16).ok()?;
                let b = u8::from_str_radix(&s[4..6], 16).ok()?;
                Some(Self::from_u8(r, g, b, 255))
            }
            8 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()?;
                let g = u8::from_str_radix(&s[2..4], 16).ok()?;
                let b = u8::from_str_radix(&s[4..6], 16).ok()?;
                let a = u8::from_str_radix(&s[6..8], 16).ok()?;
                Some(Self::from_u8(r, g, b, a))
            }
            _ => None,
        }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }

    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}
