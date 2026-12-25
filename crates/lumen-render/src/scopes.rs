/// Computed real-time video scopes (Waveform, RGB Parade, Histogram, Vectorscope) as RGBA8 images.
#[derive(Clone)]
pub struct VideoScopes {
    pub width: u32,
    pub height: u32,
    pub waveform_rgba: Vec<u8>,
    pub parade_rgba: Vec<u8>,
    pub histogram_rgba: Vec<u8>,
    pub vectorscope_rgba: Vec<u8>,
}

impl VideoScopes {
    pub fn compute(frame_rgba: &[u8], fw: u32, fh: u32, scope_w: u32, scope_h: u32) -> Self {
        let sw = scope_w.max(64) as usize;
        let sh = scope_h.max(64) as usize;
        let mut wf = vec![0u8; sw * sh * 4];
        let mut parade = vec![0u8; sw * sh * 4];
        let mut hist = vec![0u8; sw * sh * 4];
        let mut vec_sc = vec![0u8; sw * sh * 4];

        // Fill dark backgrounds.
        for buf in [&mut wf, &mut parade, &mut hist, &mut vec_sc] {
            for px in buf.chunks_exact_mut(4) {
                px[0] = 14;
                px[1] = 16;
                px[2] = 22;
                px[3] = 255;
            }
        }

        // Draw subtle graticule lines.
        for &g_pct in &[0.25_f32, 0.5, 0.75] {
            let gy = (g_pct * (sh - 1) as f32) as usize;
            for x in 0..sw {
                let i = (gy * sw + x) * 4;
                wf[i] = 38; wf[i + 1] = 44; wf[i + 2] = 56;
                parade[i] = 38; parade[i + 1] = 44; parade[i + 2] = 56;
            }
        }

        let mut hist_r = vec![0u32; 256];
        let mut hist_g = vec![0u32; 256];
        let mut hist_b = vec![0u32; 256];
        let mut hist_l = vec![0u32; 256];

        let step_y = (fh as usize / 120).max(1);
        let step_x = (fw as usize / 200).max(1);
        let third = sw / 3;

        for y in (0..fh as usize).step_by(step_y) {
            for x in (0..fw as usize).step_by(step_x) {
                let src_i = (y * fw as usize + x) * 4;
                if src_i + 3 >= frame_rgba.len() {
                    continue;
                }
                let r = frame_rgba[src_i];
                let g = frame_rgba[src_i + 1];
                let b = frame_rgba[src_i + 2];
                let luma = (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32).clamp(0.0, 255.0) as u8;

                hist_r[r as usize] += 1;
                hist_g[g as usize] += 1;
                hist_b[b as usize] += 1;
                hist_l[luma as usize] += 1;

                // Waveform plot.
                let wx = (x * (sw - 1)) / fw.max(1) as usize;
                let wy = sh - 1 - ((luma as usize * (sh - 1)) / 255);
                let wi = (wy * sw + wx) * 4;
                wf[wi] = wf[wi].saturating_add(16);
                wf[wi + 1] = wf[wi + 1].saturating_add(24);
                wf[wi + 2] = wf[wi + 2].saturating_add(28);

                // RGB Parade plot.
                let px_base = (x * third.saturating_sub(1)) / fw.max(1) as usize;
                let py_r = sh - 1 - ((r as usize * (sh - 1)) / 255);
                let py_g = sh - 1 - ((g as usize * (sh - 1)) / 255);
                let py_b = sh - 1 - ((b as usize * (sh - 1)) / 255);
                let ir = (py_r * sw + px_base) * 4;
                let ig = (py_g * sw + px_base + third) * 4;
                let ib = (py_b * sw + (px_base + third * 2).min(sw - 1)) * 4;
                parade[ir] = parade[ir].saturating_add(34);
                parade[ig + 1] = parade[ig + 1].saturating_add(34);
                parade[ib + 2] = parade[ib + 2].saturating_add(38);

                // Vectorscope (Cb, Cr plane).
                let rf = r as f32 / 255.0;
                let gf = g as f32 / 255.0;
                let bf = b as f32 / 255.0;
                let cb = -0.168736 * rf - 0.331264 * gf + 0.5 * bf;
                let cr = 0.5 * rf - 0.418688 * gf - 0.081312 * bf;
                let vx = ((cb * 1.6 + 0.5) * (sw - 1) as f32).clamp(0.0, (sw - 1) as f32) as usize;
                let vy = (((0.5 - cr * 1.6)) * (sh - 1) as f32).clamp(0.0, (sh - 1) as f32) as usize;
                let vi = (vy * sw + vx) * 4;
                vec_sc[vi] = vec_sc[vi].saturating_add(22);
                vec_sc[vi + 1] = vec_sc[vi + 1].saturating_add(30);
                vec_sc[vi + 2] = vec_sc[vi + 2].saturating_add(22);
            }
        }

        // Render Histogram bars.
        let max_h = hist_l.iter().copied().max().unwrap_or(1).max(1) as f32;
        for x in 0..sw {
            let bin = (x * 255) / (sw - 1).max(1);
            let hr = ((hist_r[bin] as f32 / max_h) * (sh - 1) as f32).min((sh - 1) as f32) as usize;
            let hg = ((hist_g[bin] as f32 / max_h) * (sh - 1) as f32).min((sh - 1) as f32) as usize;
            let hb = ((hist_b[bin] as f32 / max_h) * (sh - 1) as f32).min((sh - 1) as f32) as usize;
            for y in 0..sh {
                let fy = sh - 1 - y;
                let i = (y * sw + x) * 4;
                if fy <= hr { hist[i] = hist[i].saturating_add(160); }
                if fy <= hg { hist[i + 1] = hist[i + 1].saturating_add(160); }
                if fy <= hb { hist[i + 2] = hist[i + 2].saturating_add(180); }
            }
        }

        Self {
            width: sw as u32,
            height: sh as u32,
            waveform_rgba: wf,
            parade_rgba: parade,
            histogram_rgba: hist,
            vectorscope_rgba: vec_sc,
        }
    }
}
