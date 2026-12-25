use crate::dsp::{lin_to_db, Biquad};
use rustfft::{num_complex::Complex, FftPlanner};
use std::collections::VecDeque;

/// Real-time VU Peak/RMS + ITU-R BS.1770-4 K-weighted LUFS meter.
pub struct LoudnessMeter {
    pub peak_l: f32,
    pub peak_r: f32,
    pub rms_db: f32,
    pub momentary_lufs: f32,
    pub short_term_lufs: f32,
    pub integrated_lufs: f32,
    /// 64-bin normalized log-frequency spectrum for live EQ visualization.
    pub spectrum_bins: Vec<f32>,
    sr: f32,
    k_shelf: Biquad,
    k_hp: Biquad,
    energy_blocks: VecDeque<f32>,
    integrated_sum: f64,
    integrated_count: u64,
    accum_sq: f64,
    accum_samples: usize,
    fft_buf: Vec<f32>,
}

impl LoudnessMeter {
    pub fn new(sr: f32) -> Self {
        Self {
            peak_l: 0.0,
            peak_r: 0.0,
            rms_db: -60.0,
            momentary_lufs: -70.0,
            short_term_lufs: -70.0,
            integrated_lufs: -70.0,
            spectrum_bins: vec![0.0; 64],
            sr,
            // ITU-R BS.1770-4 K-weighting approximation: +4 dB high shelf + 38 Hz HPF.
            k_shelf: Biquad::high_shelf(1681.0, 4.0, 0.707, sr),
            k_hp: Biquad::highpass(38.0, 0.5, sr),
            energy_blocks: VecDeque::with_capacity(30),
            integrated_sum: 0.0,
            integrated_count: 0,
            accum_sq: 0.0,
            accum_samples: 0,
            fft_buf: Vec::with_capacity(1024),
        }
    }

    pub fn feed_stereo(&mut self, samples: &[f32]) {
        let mut pl = 0.0_f32;
        let mut pr = 0.0_f32;
        let mut sq_sum = 0.0_f64;
        let frames = samples.len() / 2;
        if frames == 0 {
            return;
        }

        for frame in samples.chunks_exact(2) {
            let l = frame[0];
            let r = frame[1];
            pl = pl.max(l.abs());
            pr = pr.max(r.abs());
            sq_sum += (l * l + r * r) as f64 * 0.5;

            let (kl, kr) = self.k_shelf.process_stereo(l, r);
            let (kl, kr) = self.k_hp.process_stereo(kl, kr);
            self.accum_sq += (kl * kl + kr * kr) as f64;
            self.accum_samples += 1;

            if self.fft_buf.len() < 1024 {
                self.fft_buf.push((l + r) * 0.5);
            }
        }

        self.peak_l = (self.peak_l * 0.85).max(pl);
        self.peak_r = (self.peak_r * 0.85).max(pr);
        let rms = (sq_sum / frames as f64).sqrt() as f32;
        self.rms_db = lin_to_db(rms);

        // 100ms K-weighted block -> 400ms momentary, 3s short-term, integrated.
        let block_len = (self.sr * 0.1) as usize;
        if self.accum_samples >= block_len {
            let mean_sq = (self.accum_sq / self.accum_samples as f64) as f32;
            self.accum_sq = 0.0;
            self.accum_samples = 0;

            self.energy_blocks.push_back(mean_sq);
            while self.energy_blocks.len() > 30 {
                self.energy_blocks.pop_front();
            }

            let mom_n = self.energy_blocks.len().min(4);
            let mom_e: f32 = self.energy_blocks.iter().rev().take(mom_n).sum::<f32>() / mom_n.max(1) as f32;
            self.momentary_lufs = (-0.691 + 10.0 * mom_e.max(1e-10).log10()).clamp(-70.0, 6.0);

            let st_e: f32 = self.energy_blocks.iter().sum::<f32>() / self.energy_blocks.len().max(1) as f32;
            self.short_term_lufs = (-0.691 + 10.0 * st_e.max(1e-10).log10()).clamp(-70.0, 6.0);

            if self.momentary_lufs > -70.0 {
                self.integrated_sum += mom_e as f64;
                self.integrated_count += 1;
                let avg = (self.integrated_sum / self.integrated_count as f64) as f32;
                self.integrated_lufs = (-0.691 + 10.0 * avg.max(1e-10).log10()).clamp(-70.0, 6.0);
            }
        }

        if self.fft_buf.len() >= 1024 {
            self.update_spectrum();
            self.fft_buf.clear();
        }
    }

    fn update_spectrum(&mut self) {
        let n = 1024;
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(n);
        let mut complex: Vec<Complex<f32>> = self.fft_buf[..n]
            .iter()
            .enumerate()
            .map(|(i, &x)| {
                let w = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos();
                Complex::new(x * w, 0.0)
            })
            .collect();
        fft.process(&mut complex);
        let bins = self.spectrum_bins.len();
        let half = n / 2;
        for b in 0..bins {
            let f0 = ((b as f32 / bins as f32).powf(2.2) * (half - 1) as f32) as usize;
            let f1 = (((b + 1) as f32 / bins as f32).powf(2.2) * (half - 1) as f32).ceil() as usize;
            let f1 = f1.max(f0 + 1).min(half);
            let mut max_m = 0.0_f32;
            for c in &complex[f0..f1] {
                max_m = max_m.max(c.norm() / (n as f32 * 0.25));
            }
            let db = lin_to_db(max_m);
            let norm = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
            self.spectrum_bins[b] = self.spectrum_bins[b] * 0.65 + norm * 0.35;
        }
    }

    pub fn reset_integrated(&mut self) {
        self.energy_blocks.clear();
        self.integrated_sum = 0.0;
        self.integrated_count = 0;
        self.integrated_lufs = -70.0;
    }
}
