use crate::dsp::{db_to_lin, lin_to_db, process_fx_chain, DspNode, SAMPLE_RATE};
use crate::metering::LoudnessMeter;
use lumen_model::{AudioBusId, ClipContent, FadeCurve, Project, TimeUs};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

/// Decoded interleaved stereo f32 PCM asset stored in memory.
#[derive(Clone)]
pub struct DecodedAudio {
    pub sample_rate: u32,
    /// Interleaved L, R samples.
    pub samples: Arc<Vec<f32>>,
}

impl DecodedAudio {
    pub fn frames(&self) -> usize {
        self.samples.len() / 2
    }

    pub fn sample_interpolated(&self, frame_pos: f64) -> (f32, f32) {
        let n = self.frames();
        if n == 0 || frame_pos < 0.0 || frame_pos >= n as f64 {
            return (0.0, 0.0);
        }
        let i0 = frame_pos.floor() as usize;
        let i1 = (i0 + 1).min(n - 1);
        let frac = (frame_pos - i0 as f64) as f32;
        let l = self.samples[i0 * 2] * (1.0 - frac) + self.samples[i1 * 2] * frac;
        let r = self.samples[i0 * 2 + 1] * (1.0 - frac) + self.samples[i1 * 2 + 1] * frac;
        (l, r)
    }
}

#[derive(Debug, Clone, Default)]
pub struct MixerMetersSnapshot {
    pub dialogue_peak: [f32; 2],
    pub music_peak: [f32; 2],
    pub sfx_peak: [f32; 2],
    pub master_peak: [f32; 2],
    pub master_momentary_lufs: f32,
    pub master_short_term_lufs: f32,
    pub master_integrated_lufs: f32,
    pub music_duck_db: f32,
    pub spectrum_bins: Vec<f32>,
}

/// Multi-track audio mixer with submix buses, sidechain auto-ducking, DSP chains, and LUFS metering.
pub struct AudioMixer {
    pub sample_rate: f32,
    pub assets: Arc<RwLock<HashMap<Uuid, DecodedAudio>>>,
    bus_nodes: [Vec<DspNode>; 4],
    clip_nodes: HashMap<Uuid, Vec<DspNode>>,
    pub meters: [LoudnessMeter; 4],
    duck_env: f32,
    pub last_duck_db: f32,
}

impl AudioMixer {
    pub fn new(sample_rate: f32, assets: Arc<RwLock<HashMap<Uuid, DecodedAudio>>>) -> Self {
        Self {
            sample_rate,
            assets,
            bus_nodes: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            clip_nodes: HashMap::new(),
            meters: [
                LoudnessMeter::new(sample_rate),
                LoudnessMeter::new(sample_rate),
                LoudnessMeter::new(sample_rate),
                LoudnessMeter::new(sample_rate),
            ],
            duck_env: 0.0,
            last_duck_db: 0.0,
        }
    }

    pub fn meter_snapshot(&self) -> MixerMetersSnapshot {
        MixerMetersSnapshot {
            dialogue_peak: [self.meters[0].peak_l, self.meters[0].peak_r],
            music_peak: [self.meters[1].peak_l, self.meters[1].peak_r],
            sfx_peak: [self.meters[2].peak_l, self.meters[2].peak_r],
            master_peak: [self.meters[3].peak_l, self.meters[3].peak_r],
            master_momentary_lufs: self.meters[3].momentary_lufs,
            master_short_term_lufs: self.meters[3].short_term_lufs,
            master_integrated_lufs: self.meters[3].integrated_lufs,
            music_duck_db: self.last_duck_db,
            spectrum_bins: self.meters[3].spectrum_bins.clone(),
        }
    }

    /// Mix `frames` stereo samples starting at `start_time` into `out_interleaved`.
    pub fn mix_block(&mut self, project: &Project, start_time: TimeUs, frames: usize, out_interleaved: &mut [f32]) {
        out_interleaved.fill(0.0);
        if frames == 0 {
            return;
        }
        let mut bus_bufs = [
            vec![0.0_f32; frames * 2],
            vec![0.0_f32; frames * 2],
            vec![0.0_f32; frames * 2],
        ];
        let mut clip_buf = vec![0.0_f32; frames * 2];

        let tl = project.active_timeline();
        let any_solo = tl.tracks.iter().any(|t| t.solo);
        let assets = self.assets.read();
        let sr_f64 = self.sample_rate as f64;
        let block_end = TimeUs(start_time.0 + (frames as f64 / sr_f64 * 1_000_000.0) as i64);

        for track in &tl.tracks {
            if track.muted || (any_solo && !track.solo) {
                continue;
            }
            for clip in &track.clips {
                if !clip.enabled || clip.audio_muted || clip.end() <= start_time || clip.start >= block_end {
                    continue;
                }
                let ClipContent::Media { asset_id, source_in } = clip.content else {
                    continue;
                };
                let Some(audio) = assets.get(&asset_id) else {
                    continue;
                };

                clip_buf.fill(0.0);
                let speed = clip.time_remap.speed.abs().max(0.02) as f64;
                let ratio = audio.sample_rate as f64 / sr_f64 * speed;

                for i in 0..frames {
                    let t_us = TimeUs(start_time.0 + (i as f64 / sr_f64 * 1_000_000.0) as i64);
                    if t_us < clip.start || t_us >= clip.end() {
                        continue;
                    }
                    let local_t = t_us - clip.start;
                    let src_frame = if clip.time_remap.reverse {
                        let end_us = source_in.0 as f64 + clip.duration.0 as f64 * speed;
                        let pos_us = end_us - local_t.0 as f64 * speed;
                        pos_us * audio.sample_rate as f64 / 1_000_000.0
                    } else {
                        (source_in.0 as f64 / 1_000_000.0) * audio.sample_rate as f64
                            + (local_t.0 as f64 / 1_000_000.0) * ratio * sr_f64
                    };

                    let (mut l, mut r) = audio.sample_interpolated(src_frame);
                    let gain = db_to_lin(clip.audio_gain_db.eval(local_t));
                    let fade_g = eval_fade(local_t, clip.duration, clip.audio_fade_in, clip.audio_fade_out, clip.audio_fade_curve);
                    let pan = clip.audio_pan.eval(local_t).clamp(-1.0, 1.0);
                    let angle = (pan + 1.0) * 0.25 * std::f32::consts::PI;
                    l *= gain * fade_g * angle.cos() * std::f32::consts::SQRT_2;
                    r *= gain * fade_g * angle.sin() * std::f32::consts::SQRT_2;
                    clip_buf[i * 2] = l;
                    clip_buf[i * 2 + 1] = r;
                }

                if !clip.audio_effects.is_empty() {
                    let nodes = self.clip_nodes.entry(clip.id).or_default();
                    process_fx_chain(nodes, &clip.audio_effects, &mut clip_buf, self.sample_rate);
                }

                let bus_idx = match clip.audio_bus {
                    AudioBusId::Dialogue => 0,
                    AudioBusId::Music => 1,
                    AudioBusId::Sfx => 2,
                    AudioBusId::Master => 0,
                };
                for (dst, src) in bus_bufs[bus_idx].iter_mut().zip(clip_buf.iter()) {
                    *dst += *src;
                }
            }
        }
        drop(assets);

        // Apply per-bus DSP, gain, pan, and mute.
        let bus_ids = [AudioBusId::Dialogue, AudioBusId::Music, AudioBusId::Sfx];
        let any_bus_solo = bus_ids.iter().any(|&b| project.audio_mixer.bus(b).solo);

        for (idx, &id) in bus_ids.iter().enumerate() {
            let cfg = project.audio_mixer.bus(id);
            if cfg.muted || (any_bus_solo && !cfg.solo) {
                bus_bufs[idx].fill(0.0);
                continue;
            }
            if !cfg.effects.is_empty() {
                process_fx_chain(&mut self.bus_nodes[idx], &cfg.effects, &mut bus_bufs[idx], self.sample_rate);
            }
            let gain = db_to_lin(cfg.gain_db);
            let pan = cfg.pan.clamp(-1.0, 1.0);
            let angle = (pan + 1.0) * 0.25 * std::f32::consts::PI;
            let gl = gain * angle.cos() * std::f32::consts::SQRT_2;
            let gr = gain * angle.sin() * std::f32::consts::SQRT_2;
            for f in bus_bufs[idx].chunks_exact_mut(2) {
                f[0] *= gl;
                f[1] *= gr;
            }
        }

        // Sidechain auto-ducking (typically Music ducked by Dialogue).
        self.last_duck_db = 0.0;
        for (idx, &id) in bus_ids.iter().enumerate() {
            let duck = &project.audio_mixer.bus(id).ducking;
            if !duck.enabled {
                continue;
            }
            let trig_idx = match duck.trigger_bus {
                AudioBusId::Dialogue => 0,
                AudioBusId::Music => 1,
                AudioBusId::Sfx => 2,
                AudioBusId::Master => 0,
            };
            if trig_idx == idx {
                continue;
            }
            let atk = (-1.0 / (duck.attack_ms.max(2.0) * 0.001 * self.sample_rate)).exp();
            let rel = (-1.0 / (duck.release_ms.max(10.0) * 0.001 * self.sample_rate)).exp();
            let mut trig_sq = 0.0_f64;
            for f in bus_bufs[trig_idx].chunks_exact(2) {
                trig_sq += (f[0] * f[0] + f[1] * f[1]) as f64 * 0.5;
            }
            let trig_db = lin_to_db((trig_sq / frames.max(1) as f64).sqrt() as f32);
            let target = if trig_db >= duck.threshold_db { 1.0 } else { 0.0 };
            for f in bus_bufs[idx].chunks_exact_mut(2) {
                let coeff = if target > self.duck_env { atk } else { rel };
                self.duck_env = coeff * self.duck_env + (1.0 - coeff) * target;
                let g_db = duck.duck_amount_db * self.duck_env;
                let g = db_to_lin(g_db);
                f[0] *= g;
                f[1] *= g;
                self.last_duck_db = g_db;
            }
        }

        // Meter submix buses and sum into master.
        for idx in 0..3 {
            self.meters[idx].feed_stereo(&bus_bufs[idx]);
            for (dst, src) in out_interleaved.iter_mut().zip(bus_bufs[idx].iter()) {
                *dst += *src;
            }
        }

        // Master DSP chain & gain.
        let mcfg = &project.audio_mixer.master;
        if mcfg.muted {
            out_interleaved.fill(0.0);
        } else {
            if !mcfg.effects.is_empty() {
                process_fx_chain(&mut self.bus_nodes[3], &mcfg.effects, out_interleaved, self.sample_rate);
            }
            let mg = db_to_lin(mcfg.gain_db);
            for s in out_interleaved.iter_mut() {
                *s = (*s * mg).clamp(-2.0, 2.0);
            }
        }
        self.meters[3].feed_stereo(out_interleaved);
    }

    /// Render an entire timeline range offline for bit-exact export audio.
    pub fn render_offline_range(&mut self, project: &Project, start: TimeUs, duration: TimeUs) -> Vec<f32> {
        let total_frames = ((duration.as_secs_f64() * self.sample_rate as f64).round() as usize).max(0);
        let mut out = vec![0.0_f32; total_frames * 2];
        let block = 1024;
        let mut pos = 0;
        while pos < total_frames {
            let n = (total_frames - pos).min(block);
            let t = TimeUs(start.0 + (pos as f64 / self.sample_rate as f64 * 1_000_000.0) as i64);
            self.mix_block(project, t, n, &mut out[pos * 2..(pos + n) * 2]);
            pos += n;
        }
        out
    }
}

pub fn default_mixer(assets: Arc<RwLock<HashMap<Uuid, DecodedAudio>>>) -> AudioMixer {
    AudioMixer::new(SAMPLE_RATE, assets)
}

fn eval_fade(local_t: TimeUs, dur: TimeUs, fade_in: TimeUs, fade_out: TimeUs, curve: FadeCurve) -> f32 {
    let mut g = 1.0_f32;
    if fade_in.0 > 0 && local_t < fade_in {
        let u = (local_t.0 as f32 / fade_in.0 as f32).clamp(0.0, 1.0);
        g *= match curve {
            FadeCurve::Linear => u,
            FadeCurve::EqualPower => (u * std::f32::consts::FRAC_PI_2).sin(),
            FadeCurve::SCurve => u * u * (3.0 - 2.0 * u),
        };
    }
    let rem = dur - local_t;
    if fade_out.0 > 0 && rem < fade_out {
        let u = (rem.0 as f32 / fade_out.0 as f32).clamp(0.0, 1.0);
        g *= match curve {
            FadeCurve::Linear => u,
            FadeCurve::EqualPower => (u * std::f32::consts::FRAC_PI_2).sin(),
            FadeCurve::SCurve => u * u * (3.0 - 2.0 * u),
        };
    }
    g
}
