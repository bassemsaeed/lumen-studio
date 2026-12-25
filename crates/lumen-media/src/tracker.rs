use crate::probe::DecodedFrame;
use lumen_model::{MotionTrackData, TimeUs, TrackKeyframe};
use uuid::Uuid;

/// Grayscale float image used by the pure-Rust Pyramidal Lucas-Kanade (KLT) optical-flow tracker.
#[derive(Clone)]
pub struct GrayImage {
    pub width: usize,
    pub height: usize,
    pub data: Vec<f32>,
}

impl GrayImage {
    pub fn from_rgba_frame(frame: &DecodedFrame) -> Self {
        let w = frame.width as usize;
        let h = frame.height as usize;
        let mut data = Vec::with_capacity(w * h);
        for px in frame.rgba.chunks_exact(4) {
            let luma = (0.299 * px[0] as f32 + 0.587 * px[1] as f32 + 0.114 * px[2] as f32) / 255.0;
            data.push(luma);
        }
        Self { width: w, height: h, data }
    }

    pub fn downsample_half(&self) -> Self {
        let nw = (self.width / 2).max(1);
        let nh = (self.height / 2).max(1);
        let mut data = Vec::with_capacity(nw * nh);
        for y in 0..nh {
            for x in 0..nw {
                let x0 = (x * 2).min(self.width - 1);
                let x1 = (x0 + 1).min(self.width - 1);
                let y0 = (y * 2).min(self.height - 1);
                let y1 = (y0 + 1).min(self.height - 1);
                let avg = 0.25
                    * (self.data[y0 * self.width + x0]
                        + self.data[y0 * self.width + x1]
                        + self.data[y1 * self.width + x0]
                        + self.data[y1 * self.width + x1]);
                data.push(avg);
            }
        }
        Self { width: nw, height: nh, data }
    }

    pub fn sample_bilinear(&self, x: f32, y: f32) -> f32 {
        let x = x.clamp(0.0, (self.width - 1) as f32);
        let y = y.clamp(0.0, (self.height - 1) as f32);
        let x0 = x.floor() as usize;
        let y0 = y.floor() as usize;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let fx = x - x0 as f32;
        let fy = y - y0 as f32;
        let a = self.data[y0 * self.width + x0];
        let b = self.data[y0 * self.width + x1];
        let c = self.data[y1 * self.width + x0];
        let d = self.data[y1 * self.width + x1];
        let top = a + (b - a) * fx;
        let bot = c + (d - c) * fx;
        top + (bot - top) * fy
    }

    fn build_pyramid(&self, levels: usize) -> Vec<GrayImage> {
        let mut pyr = vec![self.clone()];
        for _ in 1..levels {
            let next = pyr.last().unwrap().downsample_half();
            if next.width < 16 || next.height < 16 {
                break;
            }
            pyr.push(next);
        }
        pyr
    }
}

/// Track a single normalized point `(0..=1, 0..=1)` from `prev` to `next` using pyramidal Lucas-Kanade optical flow.
pub fn track_point_klt(
    prev: &GrayImage,
    next: &GrayImage,
    pt_norm: [f32; 2],
    patch_radius_px: usize,
) -> ([f32; 2], f32) {
    let pyr_a = prev.build_pyramid(3);
    let pyr_b = next.build_pyramid(3);
    let levels = pyr_a.len().min(pyr_b.len());

    let mut dx = 0.0_f32;
    let mut dy = 0.0_f32;
    let mut confidence = 1.0_f32;

    for lvl in (0..levels).rev() {
        let a = &pyr_a[lvl];
        let b = &pyr_b[lvl];
        let scale = 1.0 / (1 << lvl) as f32;
        let cx = pt_norm[0] * a.width as f32;
        let cy = pt_norm[1] * a.height as f32;
        let rad = ((patch_radius_px as f32 * scale).round() as isize).max(4);

        let mut gxx = 0.0_f32;
        let mut gyy = 0.0_f32;
        let mut gxy = 0.0_f32;
        let mut samples = Vec::new();

        for oy in -rad..=rad {
            for ox in -rad..=rad {
                let px = cx + ox as f32;
                let py = cy + oy as f32;
                let val = a.sample_bilinear(px, py);
                let ix = 0.5 * (a.sample_bilinear(px + 1.0, py) - a.sample_bilinear(px - 1.0, py));
                let iy = 0.5 * (a.sample_bilinear(px, py + 1.0) - a.sample_bilinear(px, py - 1.0));
                gxx += ix * ix;
                gyy += iy * iy;
                gxy += ix * iy;
                samples.push((px, py, val, ix, iy));
            }
        }

        let det = gxx * gyy - gxy * gxy;
        if det.abs() < 1e-6 {
            confidence *= 0.5;
            if lvl > 0 {
                dx *= 2.0;
                dy *= 2.0;
            }
            continue;
        }

        for _ in 0..8 {
            let mut bx = 0.0_f32;
            let mut by = 0.0_f32;
            for &(px, py, val, ix, iy) in &samples {
                let it = val - b.sample_bilinear(px + dx, py + dy);
                bx += it * ix;
                by += it * iy;
            }
            let step_x = (gyy * bx - gxy * by) / det;
            let step_y = (-gxy * bx + gxx * by) / det;
            dx += step_x.clamp(-4.0, 4.0);
            dy += step_y.clamp(-4.0, 4.0);
            if step_x * step_x + step_y * step_y < 1e-4 {
                break;
            }
        }

        if lvl == 0 {
            let mut err_sum = 0.0_f32;
            for &(px, py, val, _, _) in &samples {
                err_sum += (val - b.sample_bilinear(px + dx, py + dy)).abs();
            }
            let mean_err = err_sum / samples.len().max(1) as f32;
            confidence = (1.0 - mean_err * 3.0).clamp(0.0, 1.0);
        } else {
            dx *= 2.0;
            dy *= 2.0;
        }
    }

    let nx = (pt_norm[0] + dx / prev.width.max(1) as f32).clamp(0.0, 1.0);
    let ny = (pt_norm[1] + dy / prev.height.max(1) as f32).clamp(0.0, 1.0);
    ([nx, ny], confidence)
}

/// Run the KLT tracker across a sequence of `(TimeUs, GrayImage)` frames.
pub fn track_sequence(
    name: impl Into<String>,
    initial_point: [f32; 2],
    patch_radius_px: u32,
    frames: &[(TimeUs, GrayImage)],
) -> MotionTrackData {
    let mut keyframes = Vec::with_capacity(frames.len());
    if let Some((t0, _)) = frames.first() {
        keyframes.push(TrackKeyframe {
            time: *t0,
            pos: initial_point,
            scale: 1.0,
            rotation_deg: 0.0,
            corners: None,
            confidence: 1.0,
        });
    }
    let mut cur_pt = initial_point;
    for pair in frames.windows(2) {
        let (_, img_a) = &pair[0];
        let (t_b, img_b) = &pair[1];
        let (next_pt, conf) = track_point_klt(img_a, img_b, cur_pt, patch_radius_px as usize);
        cur_pt = next_pt;
        keyframes.push(TrackKeyframe {
            time: *t_b,
            pos: cur_pt,
            scale: 1.0,
            rotation_deg: 0.0,
            corners: None,
            confidence: conf,
        });
    }
    MotionTrackData {
        id: Uuid::new_v4(),
        name: name.into(),
        target_point: initial_point,
        patch_radius_px,
        keyframes,
    }
}
