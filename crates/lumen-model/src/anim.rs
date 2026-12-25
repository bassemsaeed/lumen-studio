use crate::time::TimeUs;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Handle/interpolation curve between a keyframe and the next keyframe.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum EasingCurve {
    Linear,
    Hold,
    /// Normalized cubic Bezier handles (x in 0..=1, y may overshoot for snappy curves).
    CubicBezier {
        out_handle: [f32; 2],
        in_handle: [f32; 2],
    },
    /// Analytic damped harmonic oscillator spring solver.
    Spring {
        stiffness: f32,
        damping: f32,
        mass: f32,
    },
}

impl Default for EasingCurve {
    fn default() -> Self {
        Self::EASE_OUT_EXPO
    }
}

impl EasingCurve {
    pub const EASE_IN_OUT: Self = Self::CubicBezier {
        out_handle: [0.42, 0.0],
        in_handle: [0.58, 1.0],
    };
    pub const EASE_OUT_EXPO: Self = Self::CubicBezier {
        out_handle: [0.16, 1.0],
        in_handle: [0.3, 1.0],
    };
    pub const EASE_OUT_BACK: Self = Self::CubicBezier {
        out_handle: [0.34, 1.56],
        in_handle: [0.64, 1.0],
    };
    pub const SNAPPY_SPRING: Self = Self::Spring {
        stiffness: 280.0,
        damping: 22.0,
        mass: 1.0,
    };

    /// Evaluate easing for normalized time `t` in `0.0..=1.0`, given segment duration in seconds.
    pub fn evaluate(self, t: f32, segment_secs: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::Hold => if t >= 1.0 { 1.0 } else { 0.0 },
            Self::CubicBezier { out_handle, in_handle } => {
                solve_cubic_bezier(t, out_handle[0], out_handle[1], in_handle[0], in_handle[1])
            }
            Self::Spring { stiffness, damping, mass } => {
                if t <= 0.0 {
                    return 0.0;
                }
                if t >= 1.0 {
                    return 1.0;
                }
                let dur = segment_secs.max(0.05);
                eval_spring(t * dur, stiffness.max(1.0), damping.max(0.1), mass.max(0.05))
            }
        }
    }
}

/// Evaluate a cubic Bezier curve `B(u) = (x(u), y(u))` at given `x` via Newton-Raphson + bisection fallback.
pub fn solve_cubic_bezier(x: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let x1 = x1.clamp(0.0, 1.0);
    let x2 = x2.clamp(0.0, 1.0);

    let sample_x = |u: f32| -> f32 {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * x1 + 3.0 * inv * u * u * x2 + u * u * u
    };
    let sample_dx = |u: f32| -> f32 {
        let inv = 1.0 - u;
        3.0 * inv * inv * x1 + 6.0 * inv * u * (x2 - x1) + 3.0 * u * u * (1.0 - x2)
    };
    let sample_y = |u: f32| -> f32 {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * y1 + 3.0 * inv * u * u * y2 + u * u * u
    };

    let mut u = x;
    for _ in 0..8 {
        let err = sample_x(u) - x;
        if err.abs() < 1e-5 {
            return sample_y(u);
        }
        let d = sample_dx(u);
        if d.abs() < 1e-6 {
            break;
        }
        u = (u - err / d).clamp(0.0, 1.0);
    }

    // Bisection fallback for monotonicity guarantee.
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    u = x;
    for _ in 0..16 {
        let cx = sample_x(u);
        if (cx - x).abs() < 1e-5 {
            break;
        }
        if cx < x {
            lo = u;
        } else {
            hi = u;
        }
        u = 0.5 * (lo + hi);
    }
    sample_y(u)
}

/// Analytic damped harmonic oscillator step response from 0 -> 1 over physical time `t` seconds.
pub fn eval_spring(t: f32, stiffness: f32, damping: f32, mass: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    let omega_n = (stiffness / mass).sqrt();
    let zeta = damping / (2.0 * (stiffness * mass).sqrt());
    let disp = if zeta < 0.999 {
        let omega_d = omega_n * (1.0 - zeta * zeta).sqrt();
        let decay = (-zeta * omega_n * t).exp();
        1.0 - decay * ((omega_d * t).cos() + (zeta * omega_n / omega_d) * (omega_d * t).sin())
    } else if zeta > 1.001 {
        let s = (zeta * zeta - 1.0).sqrt();
        let r1 = -omega_n * (zeta - s);
        let r2 = -omega_n * (zeta + s);
        let c1 = r2 / (r2 - r1);
        let c2 = -r1 / (r2 - r1);
        1.0 - (c1 * (r1 * t).exp() + c2 * (r2 * t).exp())
    } else {
        let decay = (-omega_n * t).exp();
        1.0 - decay * (1.0 + omega_n * t)
    };
    disp
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Keyframe {
    pub id: Uuid,
    /// Time relative to the owning clip start.
    pub time: TimeUs,
    pub value: f32,
    pub easing_out: EasingCurve,
}

impl Keyframe {
    pub fn new(time: TimeUs, value: f32, easing_out: EasingCurve) -> Self {
        Self {
            id: Uuid::new_v4(),
            time,
            value,
            easing_out,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoopMode {
    Cycle,
    PingPong,
    Offset,
}

/// Procedural modifier stackable on any `AnimProp`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PropModifier {
    Wiggle {
        frequency_hz: f32,
        amplitude: f32,
        octaves: u8,
        seed: u64,
    },
    SineWave {
        frequency_hz: f32,
        amplitude: f32,
        phase_deg: f32,
        bias: f32,
    },
    Loop {
        mode: LoopMode,
    },
    AudioReactive {
        source_bus: String,
        freq_min_hz: f32,
        freq_max_hz: f32,
        sensitivity: f32,
        smoothing: f32,
        offset: f32,
    },
}

/// Deterministic smooth value noise in `-1.0..=1.0` for repeatable camera shake / wiggle.
fn hash_noise_1d(i: i64, seed: u64) -> f32 {
    let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    ((x as f64 / u64::MAX as f64) * 2.0 - 1.0) as f32
}

pub fn smooth_noise_1d(t: f32, seed: u64) -> f32 {
    let i = t.floor() as i64;
    let f = t - i as f32;
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash_noise_1d(i, seed);
    let b = hash_noise_1d(i + 1, seed);
    a + (b - a) * u
}

/// Context passed when evaluating `AnimProp` to resolve audio-reactive modifiers.
#[derive(Debug, Default, Clone)]
pub struct EvalContext {
    /// Pre-sampled normalized audio envelope value (0.0..=1.0) for the given source bus name.
    pub audio_levels: Vec<(String, f32)>,
}

impl EvalContext {
    pub fn audio_level(&self, bus: &str) -> f32 {
        self.audio_levels
            .iter()
            .find(|(b, _)| b.eq_ignore_ascii_case(bus))
            .map(|(_, v)| *v)
            .unwrap_or(0.0)
    }
}

/// Animatable scalar property with keyframes, easing curves, springs, and procedural modifiers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimProp {
    pub base: f32,
    pub keyframes: Vec<Keyframe>,
    pub modifiers: Vec<PropModifier>,
    #[serde(default)]
    pub enabled: bool,
}

impl Default for AnimProp {
    fn default() -> Self {
        Self::constant(0.0)
    }
}

impl AnimProp {
    pub fn constant(value: f32) -> Self {
        Self {
            base: value,
            keyframes: Vec::new(),
            modifiers: Vec::new(),
            enabled: true,
        }
    }

    pub fn is_animated(&self) -> bool {
        !self.keyframes.is_empty() || !self.modifiers.is_empty()
    }

    pub fn sort_keyframes(&mut self) {
        self.keyframes.sort_by_key(|k| k.time);
    }

    pub fn set_keyframe(&mut self, time: TimeUs, value: f32, easing_out: EasingCurve) {
        if let Some(existing) = self.keyframes.iter_mut().find(|k| (k.time.0 - time.0).abs() < 500) {
            existing.value = value;
            existing.easing_out = easing_out;
        } else {
            self.keyframes.push(Keyframe::new(time, value, easing_out));
            self.sort_keyframes();
        }
    }

    pub fn remove_keyframe(&mut self, id: Uuid) -> bool {
        let len = self.keyframes.len();
        self.keyframes.retain(|k| k.id != id);
        self.keyframes.len() != len
    }

    /// Evaluate the property at clip-local time `t`.
    pub fn eval(&self, t: TimeUs) -> f32 {
        self.eval_with_context(t, &EvalContext::default())
    }

    pub fn eval_with_context(&self, t: TimeUs, ctx: &EvalContext) -> f32 {
        let loop_mode = self.modifiers.iter().find_map(|m| {
            if let PropModifier::Loop { mode } = m {
                Some(*mode)
            } else {
                None
            }
        });

        let mut val = self.eval_keyframes(t, loop_mode);
        let secs = t.as_secs_f64() as f32;

        for m in &self.modifiers {
            match m {
                PropModifier::Wiggle {
                    frequency_hz,
                    amplitude,
                    octaves,
                    seed,
                } => {
                    let oct = (*octaves).clamp(1, 5);
                    let mut sum = 0.0_f32;
                    let mut norm = 0.0_f32;
                    let mut amp = 1.0_f32;
                    let mut freq = frequency_hz.max(0.01);
                    for o in 0..oct {
                        sum += smooth_noise_1d(secs * freq, seed.wrapping_add(o as u64 * 7919)) * amp;
                        norm += amp;
                        amp *= 0.5;
                        freq *= 2.0;
                    }
                    val += (sum / norm.max(1e-5)) * amplitude;
                }
                PropModifier::SineWave {
                    frequency_hz,
                    amplitude,
                    phase_deg,
                    bias,
                } => {
                    let rad = secs * frequency_hz * std::f32::consts::TAU + phase_deg.to_radians();
                    val += rad.sin() * amplitude + bias;
                }
                PropModifier::Loop { .. } => {}
                PropModifier::AudioReactive {
                    source_bus,
                    sensitivity,
                    offset,
                    ..
                } => {
                    let level = ctx.audio_level(source_bus);
                    val += level * sensitivity + offset;
                }
            }
        }
        val
    }

    fn eval_keyframes(&self, t: TimeUs, loop_mode: Option<LoopMode>) -> f32 {
        let kfs = &self.keyframes;
        if kfs.is_empty() {
            return self.base;
        }
        if kfs.len() == 1 {
            return kfs[0].value;
        }

        let first = &kfs[0];
        let last = &kfs[kfs.len() - 1];
        let span = (last.time.0 - first.time.0).max(1);

        let (sample_t, cycle_offset) = if t > last.time {
            match loop_mode {
                Some(LoopMode::Cycle) => {
                    let rel = (t.0 - first.time.0).rem_euclid(span);
                    (TimeUs(first.time.0 + rel), 0.0)
                }
                Some(LoopMode::PingPong) => {
                    let rel = (t.0 - first.time.0).rem_euclid(span * 2);
                    let pos = if rel <= span { rel } else { span * 2 - rel };
                    (TimeUs(first.time.0 + pos), 0.0)
                }
                Some(LoopMode::Offset) => {
                    let elapsed = t.0 - first.time.0;
                    let cycles = elapsed.div_euclid(span);
                    let rel = elapsed.rem_euclid(span);
                    (TimeUs(first.time.0 + rel), (last.value - first.value) * cycles as f32)
                }
                None => return last.value,
            }
        } else if t <= first.time {
            return first.value;
        } else {
            (t, 0.0)
        };

        // Find bounding segment.
        for pair in kfs.windows(2) {
            let a = &pair[0];
            let b = &pair[1];
            if sample_t >= a.time && sample_t <= b.time {
                let seg = (b.time.0 - a.time.0).max(1) as f64;
                let u = ((sample_t.0 - a.time.0) as f64 / seg).clamp(0.0, 1.0) as f32;
                let seg_secs = (seg / 1_000_000.0) as f32;
                let e = a.easing_out.evaluate(u, seg_secs);
                return a.value + (b.value - a.value) * e + cycle_offset;
            }
        }
        last.value + cycle_offset
    }

    /// Estimate instantaneous derivative (units per second) for velocity-based motion blur.
    pub fn velocity(&self, t: TimeUs, ctx: &EvalContext) -> f32 {
        let dt = TimeUs(16_667);
        let v0 = self.eval_with_context(t.saturating_sub(dt), ctx);
        let v1 = self.eval_with_context(t.saturating_add(dt), ctx);
        (v1 - v0) / (dt.as_secs_f64() as f32 * 2.0)
    }
}
