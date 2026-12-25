use crate::dsp::lin_to_db;
use lumen_model::TimeUs;
use rustfft::{num_complex::Complex, FftPlanner};

/// Multi-resolution waveform mipmap (`(min, max)` peak pairs per bucket).
#[derive(Debug, Clone)]
pub struct WaveformMipmap {
    pub sample_rate: u32,
    pub buckets_per_sec: f32,
    pub peaks: Vec<(f32, f32)>,
}

impl WaveformMipmap {
    pub fn build_from_stereo(samples: &[f32], sample_rate: u32, buckets_per_sec: f32) -> Self {
        let frames_per_bucket = ((sample_rate as f32 / buckets_per_sec.max(1.0)).round() as usize).max(1);
        let mut peaks = Vec::with_capacity(samples.len() / (frames_per_bucket * 2) + 1);
        for chunk in samples.chunks(frames_per_bucket * 2) {
            let mut min_v = 0.0_f32;
            let mut max_v = 0.0_f32;
            for f in chunk.chunks_exact(2) {
                let mono = (f[0] + f[1]) * 0.5;
                min_v = min_v.min(mono);
                max_v = max_v.max(mono);
            }
            peaks.push((min_v, max_v));
        }
        Self {
            sample_rate,
            buckets_per_sec,
            peaks,
        }
    }

    pub fn peak_in_range(&self, start_secs: f32, end_secs: f32) -> (f32, f32) {
        if self.peaks.is_empty() {
            return (0.0, 0.0);
        }
        let i0 = ((start_secs * self.buckets_per_sec).floor() as isize).clamp(0, self.peaks.len() as isize - 1) as usize;
        let i1 = ((end_secs * self.buckets_per_sec).ceil() as isize).clamp(i0 as isize + 1, self.peaks.len() as isize) as usize;
        let mut mn = 0.0_f32;
        let mut mx = 0.0_f32;
        for &(a, b) in &self.peaks[i0..i1] {
            mn = mn.min(a);
            mx = mx.max(b);
        }
        (mn, mx)
    }
}

/// Detect musical beats and sharp transients using spectral-flux onset detection (`rustfft`).
pub fn detect_beats(stereo_samples: &[f32], sample_rate: u32, sensitivity: f32) -> Vec<TimeUs> {
    let win = 1024_usize;
    let hop = 512_usize;
    let frames = stereo_samples.len() / 2;
    if frames < win * 2 {
        return Vec::new();
    }

    let mut mono = Vec::with_capacity(frames);
    for f in stereo_samples.chunks_exact(2) {
        mono.push((f[0] + f[1]) * 0.5);
    }

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(win);
    let mut prev_mag = vec![0.0_f32; win / 2];
    let mut flux = Vec::new();

    let mut pos = 0;
    while pos + win <= mono.len() {
        let mut buf: Vec<Complex<f32>> = mono[pos..pos + win]
            .iter()
            .enumerate()
            .map(|(i, &x)| {
                let w = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / win as f32).cos();
                Complex::new(x * w, 0.0)
            })
            .collect();
        fft.process(&mut buf);
        let mut f_sum = 0.0_f32;
        for k in 0..win / 2 {
            let mag = buf[k].norm();
            let diff = (mag - prev_mag[k]).max(0.0);
            f_sum += diff;
            prev_mag[k] = mag;
        }
        flux.push(f_sum);
        pos += hop;
    }

    if flux.is_empty() {
        return Vec::new();
    }

    // Adaptive local-mean peak picking.
    let mut beats = Vec::new();
    let min_gap_frames = ((sample_rate as f32 * 0.22) / hop as f32) as usize;
    let thresh_mult = 1.65 - sensitivity.clamp(0.0, 1.0) * 0.7;
    let mut last_beat = 0usize;

    for i in 1..flux.len() - 1 {
        let lo = i.saturating_sub(12);
        let hi = (i + 12).min(flux.len());
        let mean = flux[lo..hi].iter().sum::<f32>() / (hi - lo) as f32;
        let is_peak = flux[i] > flux[i - 1] && flux[i] >= flux[i + 1];
        if is_peak && flux[i] > mean * thresh_mult && flux[i] > 1.0 && (beats.is_empty() || i - last_beat >= min_gap_frames) {
            last_beat = i;
            let secs = (i * hop) as f64 / sample_rate as f64;
            beats.push(TimeUs::from_secs_f64(secs));
        }
    }
    beats
}

/// Detect dead-air silence spans for 1-click jump-cut removal.
pub fn detect_silences(
    stereo_samples: &[f32],
    sample_rate: u32,
    threshold_db: f32,
    min_silence_ms: u32,
    padding_ms: u32,
) -> Vec<(TimeUs, TimeUs)> {
    let chunk_frames = ((sample_rate as f32 * 0.01) as usize).max(1); // 10ms analysis windows
    let min_chunks = (min_silence_ms / 10).max(1) as usize;
    let pad_us = TimeUs::from_millis(padding_ms as i64);

    let mut spans = Vec::new();
    let mut silent_start: Option<usize> = None;
    let mut chunk_idx = 0usize;

    for chunk in stereo_samples.chunks(chunk_frames * 2) {
        let mut sq = 0.0_f64;
        let frames = chunk.len() / 2;
        if frames == 0 {
            break;
        }
        for f in chunk.chunks_exact(2) {
            let m = (f[0] + f[1]) * 0.5;
            sq += (m * m) as f64;
        }
        let rms_db = lin_to_db((sq / frames as f64).sqrt() as f32);
        if rms_db < threshold_db {
            if silent_start.is_none() {
                silent_start = Some(chunk_idx);
            }
        } else if let Some(start_c) = silent_start.take() {
            if chunk_idx - start_c >= min_chunks {
                let s = TimeUs::from_millis(start_c as i64 * 10) + pad_us;
                let e = TimeUs::from_millis(chunk_idx as i64 * 10).saturating_sub(pad_us);
                if e > s {
                    spans.push((s, e));
                }
            }
        }
        chunk_idx += 1;
    }
    if let Some(start_c) = silent_start {
        if chunk_idx - start_c >= min_chunks {
            let s = TimeUs::from_millis(start_c as i64 * 10) + pad_us;
            let e = TimeUs::from_millis(chunk_idx as i64 * 10);
            if e > s {
                spans.push((s, e));
            }
        }
    }
    spans
}

/// Extract normalized amplitude envelope (0..=1) at `points_per_sec` for Audio-Reactive animation modifiers.
pub fn extract_envelope(stereo_samples: &[f32], sample_rate: u32, points_per_sec: f32) -> Vec<f32> {
    let step = ((sample_rate as f32 / points_per_sec.max(1.0)).round() as usize).max(1);
    let mut env = Vec::new();
    let mut peak = 1e-4_f32;
    for chunk in stereo_samples.chunks(step * 2) {
        let mut sq = 0.0_f64;
        let frames = (chunk.len() / 2).max(1);
        for f in chunk.chunks_exact(2) {
            let m = (f[0] + f[1]) * 0.5;
            sq += (m * m) as f64;
        }
        let rms = (sq / frames as f64).sqrt() as f32;
        peak = peak.max(rms);
        env.push(rms);
    }
    for v in &mut env {
        *v = (*v / peak).clamp(0.0, 1.0);
    }
    env
}
