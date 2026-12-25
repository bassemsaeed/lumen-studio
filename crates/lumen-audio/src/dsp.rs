use lumen_model::{AudioEffectInstance, AudioEffectKind, EqBandKind};
use std::f32::consts::PI;

pub const SAMPLE_RATE: f32 = 48_000.0;

#[inline]
pub fn db_to_lin(db: f32) -> f32 {
    if db <= -120.0 {
        0.0
    } else {
        10.0_f32.powf(db / 20.0)
    }
}

#[inline]
pub fn lin_to_db(lin: f32) -> f32 {
    20.0 * lin.max(1e-6).log10()
}

/// Stereo Direct Form II Transposed biquad filter.
#[derive(Debug, Clone, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1_l: f32,
    z2_l: f32,
    z1_r: f32,
    z2_r: f32,
}

impl Biquad {
    pub fn highpass(freq_hz: f32, q: f32, sr: f32) -> Self {
        let w0 = 2.0 * PI * freq_hz.clamp(15.0, sr * 0.45) / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cos_w0) * 0.5) / a0,
            b1: -(1.0 + cos_w0) / a0,
            b2: ((1.0 + cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            ..Default::default()
        }
    }

    pub fn peaking(freq_hz: f32, gain_db: f32, q: f32, sr: f32) -> Self {
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz.clamp(20.0, sr * 0.45) / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos_w0) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha / a) / a0,
            ..Default::default()
        }
    }

    pub fn low_shelf(freq_hz: f32, gain_db: f32, q: f32, sr: f32) -> Self {
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz.clamp(20.0, sr * 0.45) / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let sqrt_a2_alpha = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + sqrt_a2_alpha;
        Self {
            b0: (a * ((a + 1.0) - (a - 1.0) * cos_w0 + sqrt_a2_alpha)) / a0,
            b1: (2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0)) / a0,
            b2: (a * ((a + 1.0) - (a - 1.0) * cos_w0 - sqrt_a2_alpha)) / a0,
            a1: (-2.0 * ((a - 1.0) + (a + 1.0) * cos_w0)) / a0,
            a2: ((a + 1.0) + (a - 1.0) * cos_w0 - sqrt_a2_alpha) / a0,
            ..Default::default()
        }
    }

    pub fn high_shelf(freq_hz: f32, gain_db: f32, q: f32, sr: f32) -> Self {
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz.clamp(20.0, sr * 0.45) / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let sqrt_a2_alpha = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + sqrt_a2_alpha;
        Self {
            b0: (a * ((a + 1.0) + (a - 1.0) * cos_w0 + sqrt_a2_alpha)) / a0,
            b1: (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0)) / a0,
            b2: (a * ((a + 1.0) + (a - 1.0) * cos_w0 - sqrt_a2_alpha)) / a0,
            a1: (2.0 * ((a - 1.0) - (a + 1.0) * cos_w0)) / a0,
            a2: ((a + 1.0) - (a - 1.0) * cos_w0 - sqrt_a2_alpha) / a0,
            ..Default::default()
        }
    }

    /// Update coefficients while preserving filter state (prevents clicks on parameter changes).
    pub fn update_coeffs(&mut self, other: &Self) {
        self.b0 = other.b0;
        self.b1 = other.b1;
        self.b2 = other.b2;
        self.a1 = other.a1;
        self.a2 = other.a2;
    }

    #[inline]
    pub fn process_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        let out_l = self.b0 * l + self.z1_l;
        self.z1_l = self.b1 * l - self.a1 * out_l + self.z2_l;
        self.z2_l = self.b2 * l - self.a2 * out_l;

        let out_r = self.b0 * r + self.z1_r;
        self.z1_r = self.b1 * r - self.a1 * out_r + self.z2_r;
        self.z2_r = self.b2 * r - self.a2 * out_r;
        (out_l, out_r)
    }

    pub fn reset(&mut self) {
        self.z1_l = 0.0;
        self.z2_l = 0.0;
        self.z1_r = 0.0;
        self.z2_r = 0.0;
    }
}

/// Runtime state for a single stereo DSP effect node.
pub struct DspNode {
    pub sr: f32,
    biquads: Vec<Biquad>,
    env: f32,
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    delay_pos: usize,
    reverb_combs: [(Vec<f32>, usize, f32); 4],
    pitch_buf_l: Vec<f32>,
    pitch_buf_r: Vec<f32>,
    pitch_write: usize,
    pitch_phase: f32,
    pub last_gain_reduction_db: f32,
}

impl DspNode {
    pub fn new(sr: f32) -> Self {
        let max_delay = (sr * 2.0) as usize;
        let comb_lens = [1557, 1617, 1491, 1422];
        let reverb_combs = comb_lens.map(|n| (vec![0.0; ((n as f32 * sr / 44_100.0) as usize).max(64)], 0, 0.0));
        Self {
            sr,
            biquads: Vec::new(),
            env: 0.0,
            delay_l: vec![0.0; max_delay],
            delay_r: vec![0.0; max_delay],
            delay_pos: 0,
            reverb_combs,
            pitch_buf_l: vec![0.0; 4096],
            pitch_buf_r: vec![0.0; 4096],
            pitch_write: 0,
            pitch_phase: 0.0,
            last_gain_reduction_db: 0.0,
        }
    }

    pub fn process(&mut self, kind: &AudioEffectKind, samples: &mut [f32]) {
        self.last_gain_reduction_db = 0.0;
        match kind {
            AudioEffectKind::HighPassVoiceClarity {
                cutoff_hz,
                clarity_boost_db,
            } => {
                if self.biquads.len() != 2 {
                    self.biquads = vec![
                        Biquad::highpass(*cutoff_hz, 0.707, self.sr),
                        Biquad::peaking(3200.0, *clarity_boost_db, 1.1, self.sr),
                    ];
                } else {
                    self.biquads[0].update_coeffs(&Biquad::highpass(*cutoff_hz, 0.707, self.sr));
                    self.biquads[1].update_coeffs(&Biquad::peaking(3200.0, *clarity_boost_db, 1.1, self.sr));
                }
                for frame in samples.chunks_exact_mut(2) {
                    let (l, r) = self.biquads[0].process_stereo(frame[0], frame[1]);
                    let (l, r) = self.biquads[1].process_stereo(l, r);
                    frame[0] = l;
                    frame[1] = r;
                }
            }
            AudioEffectKind::ParametricEq { bands } => {
                if self.biquads.len() != bands.len() {
                    self.biquads = vec![Biquad::default(); bands.len()];
                }
                for (bq, band) in self.biquads.iter_mut().zip(bands.iter()) {
                    let target = match band.kind {
                        EqBandKind::LowShelf => Biquad::low_shelf(band.freq_hz, band.gain_db, band.q, self.sr),
                        EqBandKind::Bell => Biquad::peaking(band.freq_hz, band.gain_db, band.q, self.sr),
                        EqBandKind::HighShelf => Biquad::high_shelf(band.freq_hz, band.gain_db, band.q, self.sr),
                    };
                    bq.update_coeffs(&target);
                }
                for frame in samples.chunks_exact_mut(2) {
                    let mut l = frame[0];
                    let mut r = frame[1];
                    for (bq, band) in self.biquads.iter_mut().zip(bands.iter()) {
                        if band.enabled && band.gain_db.abs() > 0.01 {
                            (l, r) = bq.process_stereo(l, r);
                        }
                    }
                    frame[0] = l;
                    frame[1] = r;
                }
            }
            AudioEffectKind::Compressor {
                threshold_db,
                ratio,
                attack_ms,
                release_ms,
                makeup_db,
            } => {
                let atk = (-1.0 / (attack_ms.max(0.5) * 0.001 * self.sr)).exp();
                let rel = (-1.0 / (release_ms.max(5.0) * 0.001 * self.sr)).exp();
                let makeup = db_to_lin(*makeup_db);
                let ratio = ratio.max(1.0);
                let mut worst_gr = 0.0_f32;
                for frame in samples.chunks_exact_mut(2) {
                    let peak = frame[0].abs().max(frame[1].abs());
                    let coeff = if peak > self.env { atk } else { rel };
                    self.env = coeff * self.env + (1.0 - coeff) * peak;
                    let env_db = lin_to_db(self.env);
                    let gr_db = if env_db > *threshold_db {
                        -(env_db - *threshold_db) * (1.0 - 1.0 / ratio)
                    } else {
                        0.0
                    };
                    if gr_db < worst_gr {
                        worst_gr = gr_db;
                    }
                    let g = db_to_lin(gr_db) * makeup;
                    frame[0] *= g;
                    frame[1] *= g;
                }
                self.last_gain_reduction_db = worst_gr;
            }
            AudioEffectKind::DeEsser {
                freq_hz,
                threshold_db,
                reduction_db,
            } => {
                if self.biquads.len() != 1 {
                    self.biquads = vec![Biquad::highpass(*freq_hz, 0.9, self.sr)];
                } else {
                    self.biquads[0].update_coeffs(&Biquad::highpass(*freq_hz, 0.9, self.sr));
                }
                let atk = (-1.0 / (0.002 * self.sr)).exp();
                let rel = (-1.0 / (0.050 * self.sr)).exp();
                for frame in samples.chunks_exact_mut(2) {
                    let (sl, sr) = self.biquads[0].process_stereo(frame[0], frame[1]);
                    let s_peak = sl.abs().max(sr.abs());
                    let coeff = if s_peak > self.env { atk } else { rel };
                    self.env = coeff * self.env + (1.0 - coeff) * s_peak;
                    let env_db = lin_to_db(self.env);
                    if env_db > *threshold_db {
                        let amt = ((env_db - *threshold_db) / 12.0).clamp(0.0, 1.0);
                        let g = db_to_lin(-reduction_db.abs() * amt);
                        frame[0] *= g;
                        frame[1] *= g;
                    }
                }
            }
            AudioEffectKind::NoiseGate {
                threshold_db,
                attack_ms,
                release_ms,
                floor_db,
            } => {
                let atk = (-1.0 / (attack_ms.max(0.5) * 0.001 * self.sr)).exp();
                let rel = (-1.0 / (release_ms.max(5.0) * 0.001 * self.sr)).exp();
                let floor = db_to_lin(*floor_db);
                for frame in samples.chunks_exact_mut(2) {
                    let peak = frame[0].abs().max(frame[1].abs());
                    let target = if lin_to_db(peak) >= *threshold_db { 1.0 } else { floor };
                    let coeff = if target > self.env { atk } else { rel };
                    self.env = coeff * self.env + (1.0 - coeff) * target;
                    frame[0] *= self.env;
                    frame[1] *= self.env;
                }
            }
            AudioEffectKind::Limiter { ceiling_db, release_ms } => {
                let ceil = db_to_lin(*ceiling_db);
                let rel = (-1.0 / (release_ms.max(5.0) * 0.001 * self.sr)).exp();
                if self.env <= 0.0 {
                    self.env = 1.0;
                }
                for frame in samples.chunks_exact_mut(2) {
                    let peak = frame[0].abs().max(frame[1].abs());
                    let needed = if peak > ceil { ceil / peak } else { 1.0 };
                    if needed < self.env {
                        self.env = needed;
                    } else {
                        self.env = rel * self.env + (1.0 - rel) * 1.0;
                    }
                    frame[0] = (frame[0] * self.env).clamp(-ceil, ceil);
                    frame[1] = (frame[1] * self.env).clamp(-ceil, ceil);
                }
            }
            AudioEffectKind::Reverb { room_size, damping, wet } => {
                let feedback = (0.55 + room_size.clamp(0.0, 1.0) * 0.4).min(0.95);
                let damp = damping.clamp(0.05, 0.95);
                let wet = wet.clamp(0.0, 1.0);
                let dry = 1.0 - wet * 0.5;
                for frame in samples.chunks_exact_mut(2) {
                    let input = (frame[0] + frame[1]) * 0.25;
                    let mut sum_l = 0.0_f32;
                    let mut sum_r = 0.0_f32;
                    for (i, (buf, pos, lp)) in self.reverb_combs.iter_mut().enumerate() {
                        let out = buf[*pos];
                        *lp = out * (1.0 - damp) + *lp * damp;
                        buf[*pos] = input + *lp * feedback;
                        *pos = (*pos + 1) % buf.len();
                        if i % 2 == 0 {
                            sum_l += out;
                        } else {
                            sum_r += out;
                        }
                    }
                    frame[0] = frame[0] * dry + sum_l * wet;
                    frame[1] = frame[1] * dry + sum_r * wet;
                }
            }
            AudioEffectKind::Delay {
                time_ms,
                feedback,
                wet,
                ping_pong,
            } => {
                let max_d = self.delay_l.len();
                let d_samples = ((time_ms.clamp(10.0, 1800.0) * 0.001 * self.sr) as usize).clamp(1, max_d - 1);
                let fb = feedback.clamp(0.0, 0.92);
                let wet = wet.clamp(0.0, 1.0);
                for frame in samples.chunks_exact_mut(2) {
                    let read = (self.delay_pos + max_d - d_samples) % max_d;
                    let dl = self.delay_l[read];
                    let dr = self.delay_r[read];
                    if *ping_pong {
                        self.delay_l[self.delay_pos] = frame[0] + dr * fb;
                        self.delay_r[self.delay_pos] = frame[1] + dl * fb;
                    } else {
                        self.delay_l[self.delay_pos] = frame[0] + dl * fb;
                        self.delay_r[self.delay_pos] = frame[1] + dr * fb;
                    }
                    self.delay_pos = (self.delay_pos + 1) % max_d;
                    frame[0] += dl * wet;
                    frame[1] += dr * wet;
                }
            }
            AudioEffectKind::PitchShift { semitones, mix } => {
                if semitones.abs() < 0.01 {
                    return;
                }
                let ratio = 2.0_f32.powf(*semitones / 12.0);
                let len = self.pitch_buf_l.len();
                let window = 1024.0_f32;
                let mix = mix.clamp(0.0, 1.0);
                let inc = (1.0 - ratio) / window;
                for frame in samples.chunks_exact_mut(2) {
                    self.pitch_buf_l[self.pitch_write] = frame[0];
                    self.pitch_buf_r[self.pitch_write] = frame[1];

                    let p1 = self.pitch_phase.rem_euclid(1.0);
                    let p2 = (self.pitch_phase + 0.5).rem_euclid(1.0);
                    let w1 = 0.5 - 0.5 * (p1 * 2.0 * PI).cos();
                    let w2 = 0.5 - 0.5 * (p2 * 2.0 * PI).cos();

                    let read_at = |buf: &[f32], delay: f32| -> f32 {
                        let d = delay.clamp(1.0, (len - 2) as f32);
                        let i0 = (self.pitch_write as f32 - d).rem_euclid(len as f32) as usize;
                        let i1 = (i0 + 1) % len;
                        let frac = d.fract();
                        buf[i0] * (1.0 - frac) + buf[i1] * frac
                    };

                    let wl = read_at(&self.pitch_buf_l, p1 * window) * w1 + read_at(&self.pitch_buf_l, p2 * window) * w2;
                    let wr = read_at(&self.pitch_buf_r, p1 * window) * w1 + read_at(&self.pitch_buf_r, p2 * window) * w2;
                    frame[0] = frame[0] * (1.0 - mix) + wl * mix;
                    frame[1] = frame[1] * (1.0 - mix) + wr * mix;

                    self.pitch_phase = (self.pitch_phase + inc).rem_euclid(1.0);
                    self.pitch_write = (self.pitch_write + 1) % len;
                }
            }
        }
    }
}

/// Process a complete chain of audio effect instances in place.
pub fn process_fx_chain(nodes: &mut Vec<DspNode>, chain: &[AudioEffectInstance], samples: &mut [f32], sr: f32) {
    while nodes.len() < chain.len() {
        nodes.push(DspNode::new(sr));
    }
    for (node, fx) in nodes.iter_mut().zip(chain.iter()) {
        if fx.enabled {
            node.process(&fx.kind, samples);
        }
    }
}
