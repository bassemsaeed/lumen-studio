use lumen_model::{MaskBooleanOp, MaskLayer, MaskShape, MaskStack, MotionTrackData, TimeUs};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Transform};

/// Rasterize an entire `MaskStack` (Booleans, Invert, Directional Feather, Expansion/Choke, Opacity)
/// into a tight RGBA8 mask texture (value stored in R,G,B,A=255).
pub fn rasterize_mask_stack(
    stack: &MaskStack,
    tracks: &[MotionTrackData],
    local_time: TimeUs,
    width: u32,
    height: u32,
) -> Option<Vec<u8>> {
    let active: Vec<&MaskLayer> = stack.layers.iter().filter(|m| m.enabled).collect();
    if active.is_empty() {
        return None;
    }
    let w = width.max(1) as usize;
    let h = height.max(1) as usize;
    let mut accum = vec![0.0_f32; w * h];
    let mut first = true;

    for layer in active {
        let mut layer_buf = rasterize_single_mask(layer, tracks, local_time, width, height);
        if layer.inverted {
            for v in &mut layer_buf {
                *v = 1.0 - *v;
            }
        }
        let op = layer.opacity.eval(local_time).clamp(0.0, 1.0);
        for v in &mut layer_buf {
            *v *= op;
        }
        if first && layer.op == MaskBooleanOp::Add {
            accum = layer_buf;
        } else {
            for (dst, &src) in accum.iter_mut().zip(layer_buf.iter()) {
                *dst = match layer.op {
                    MaskBooleanOp::Add => (*dst + src).clamp(0.0, 1.0),
                    MaskBooleanOp::Subtract => (*dst - src).clamp(0.0, 1.0),
                    MaskBooleanOp::Intersect => (*dst).min(src),
                    MaskBooleanOp::Difference => (*dst - src).abs(),
                };
            }
        }
        first = false;
    }

    let mut rgba = Vec::with_capacity(w * h * 4);
    for v in accum {
        let b = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        rgba.extend_from_slice(&[b, b, b, 255]);
    }
    Some(rgba)
}

fn rasterize_single_mask(
    layer: &MaskLayer,
    tracks: &[MotionTrackData],
    local_time: TimeUs,
    width: u32,
    height: u32,
) -> Vec<f32> {
    let w = width.max(1) as usize;
    let h = height.max(1) as usize;
    let fw = width as f32;
    let fh = height as f32;

    // Apply optional attached motion tracker delta.
    let (track_dx, track_dy) = layer
        .tracker_id
        .and_then(|id| tracks.iter().find(|t| t.id == id))
        .map(|td| {
            let (off, _, _) = td.sample_offset(local_time);
            (off[0] * fw, off[1] * fh)
        })
        .unwrap_or((0.0, 0.0));

    let expansion = layer.expansion.eval(local_time);

    // Handle smooth LinearSplit directly in float space.
    if let MaskShape::LinearSplit { origin, angle_deg, softness } = &layer.shape {
        let rad = angle_deg.to_radians();
        let nx = rad.cos();
        let ny = rad.sin();
        let ox = origin[0] * fw + track_dx;
        let oy = origin[1] * fh + track_dy;
        let soft = (softness * fw.min(fh)).max(1.0);
        let mut out = vec![0.0_f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let d = (x as f32 - ox) * nx + (y as f32 - oy) * ny + expansion;
                out[y * w + x] = smoothstep(-soft, soft, d);
            }
        }
        return out;
    }

    let mut pixmap = match Pixmap::new(width.max(1), height.max(1)) {
        Some(p) => p,
        None => return vec![1.0; w * h],
    };

    let mut pb = PathBuilder::new();
    let mut center_px = (fw * 0.5, fh * 0.5);
    let mut rot_deg = 0.0_f32;

    match &layer.shape {
        MaskShape::Rectangle { center, size, corner_radii, rotation_deg } => {
            center_px = (center[0] * fw, center[1] * fh);
            rot_deg = *rotation_deg;
            let hw = (size[0] * fw * 0.5 + expansion).max(1.0);
            let hh = (size[1] * fh * 0.5 + expansion).max(1.0);
            let m = fw.min(fh);
            let r = corner_radii.map(|v| (v * m).clamp(0.0, hw.min(hh)));
            build_rounded_rect(&mut pb, center_px.0 - hw, center_px.1 - hh, hw * 2.0, hh * 2.0, r);
        }
        MaskShape::Pill { center, size, rotation_deg } => {
            center_px = (center[0] * fw, center[1] * fh);
            rot_deg = *rotation_deg;
            let hw = (size[0] * fw * 0.5 + expansion).max(1.0);
            let hh = (size[1] * fh * 0.5 + expansion).max(1.0);
            let r = hw.min(hh);
            build_rounded_rect(&mut pb, center_px.0 - hw, center_px.1 - hh, hw * 2.0, hh * 2.0, [r; 4]);
        }
        MaskShape::Ellipse { center, radii, rotation_deg } => {
            center_px = (center[0] * fw, center[1] * fh);
            rot_deg = *rotation_deg;
            let rx = (radii[0] * fw + expansion).max(1.0);
            let ry = (radii[1] * fh + expansion).max(1.0);
            let k = 0.552_284_8_f32;
            pb.move_to(center_px.0 + rx, center_px.1);
            pb.cubic_to(center_px.0 + rx, center_px.1 + ry * k, center_px.0 + rx * k, center_px.1 + ry, center_px.0, center_px.1 + ry);
            pb.cubic_to(center_px.0 - rx * k, center_px.1 + ry, center_px.0 - rx, center_px.1 + ry * k, center_px.0 - rx, center_px.1);
            pb.cubic_to(center_px.0 - rx, center_px.1 - ry * k, center_px.0 - rx * k, center_px.1 - ry, center_px.0, center_px.1 - ry);
            pb.cubic_to(center_px.0 + rx * k, center_px.1 - ry, center_px.0 + rx, center_px.1 - ry * k, center_px.0 + rx, center_px.1);
            pb.close();
        }
        MaskShape::PolygonStar { center, outer_radius, inner_radius, points, rotation_deg } => {
            center_px = (center[0] * fw, center[1] * fh);
            rot_deg = *rotation_deg;
            let m = fw.min(fh);
            let ro = (outer_radius * m + expansion).max(2.0);
            let ri = (inner_radius * m + expansion * 0.6).max(1.0);
            let n = (*points).max(3) as usize;
            for i in 0..n * 2 {
                let rad = if i % 2 == 0 { ro } else { ri };
                let a = (i as f32 / (n * 2) as f32) * std::f32::consts::TAU;
                let px = center_px.0 + a.cos() * rad;
                let py = center_px.1 + a.sin() * rad;
                if i == 0 { pb.move_to(px, py); } else { pb.line_to(px, py); }
            }
            pb.close();
        }
        MaskShape::BezierPath { .. } => {
            if let Some((verts, closed)) = layer.shape.sample_bezier(local_time) {
                if !verts.is_empty() {
                    pb.move_to(verts[0].pos[0] * fw, verts[0].pos[1] * fh);
                    let count = if closed { verts.len() } else { verts.len().saturating_sub(1) };
                    for i in 0..count {
                        let a = verts[i];
                        let b = verts[(i + 1) % verts.len()];
                        pb.cubic_to(
                            (a.pos[0] + a.handle_out[0]) * fw,
                            (a.pos[1] + a.handle_out[1]) * fh,
                            (b.pos[0] + b.handle_in[0]) * fw,
                            (b.pos[1] + b.handle_in[1]) * fh,
                            b.pos[0] * fw,
                            b.pos[1] * fh,
                        );
                    }
                    if closed {
                        pb.close();
                    }
                }
            }
        }
        MaskShape::LinearSplit { .. } => {}
    }

    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(Color::WHITE);
        paint.anti_alias = true;
        let tf = Transform::from_translate(track_dx, track_dy)
            .post_rotate_at(rot_deg, center_px.0 + track_dx, center_px.1 + track_dy);
        pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
    }

    let mut out = Vec::with_capacity(w * h);
    for px in pixmap.data().chunks_exact(4) {
        out.push(px[3] as f32 / 255.0);
    }

    // Separable directional box blur approximation for feather_x / feather_y.
    let fx = layer.feather_x.eval(local_time).max(0.0).round() as usize;
    let fy = layer.feather_y.eval(local_time).max(0.0).round() as usize;
    if fx > 0 {
        out = box_blur_h(&out, w, h, fx.min(64));
        out = box_blur_h(&out, w, h, fx.min(64));
    }
    if fy > 0 {
        out = box_blur_v(&out, w, h, fy.min(64));
        out = box_blur_v(&out, w, h, fy.min(64));
    }
    out
}

fn build_rounded_rect(pb: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: [f32; 4]) {
    let [tl, tr, br, bl] = r;
    let k = 0.552_284_8_f32;
    pb.move_to(x + tl, y);
    pb.line_to(x + w - tr, y);
    if tr > 0.0 { pb.cubic_to(x + w - tr * (1.0 - k), y, x + w, y + tr * (1.0 - k), x + w, y + tr); }
    pb.line_to(x + w, y + h - br);
    if br > 0.0 { pb.cubic_to(x + w, y + h - br * (1.0 - k), x + w - br * (1.0 - k), y + h, x + w - br, y + h); }
    pb.line_to(x + bl, y + h);
    if bl > 0.0 { pb.cubic_to(x + bl * (1.0 - k), y + h, x, y + h - bl * (1.0 - k), x, y + h - bl); }
    pb.line_to(x, y + tl);
    if tl > 0.0 { pb.cubic_to(x, y + tl * (1.0 - k), x + tl * (1.0 - k), y, x + tl, y); }
    pb.close();
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn box_blur_h(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    let mut dst = vec![0.0_f32; w * h];
    let win = (radius * 2 + 1) as f32;
    for y in 0..h {
        let row = y * w;
        let mut sum = src[row] * (radius + 1) as f32;
        for x in 1..=radius {
            sum += src[row + x.min(w - 1)];
        }
        for x in 0..w {
            dst[row + x] = sum / win;
            let add_x = (x + radius + 1).min(w - 1);
            let sub_x = x.saturating_sub(radius);
            sum += src[row + add_x] - src[row + sub_x];
        }
    }
    dst
}

fn box_blur_v(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    let mut dst = vec![0.0_f32; w * h];
    let win = (radius * 2 + 1) as f32;
    for x in 0..w {
        let mut sum = src[x] * (radius + 1) as f32;
        for y in 1..=radius {
            sum += src[y.min(h - 1) * w + x];
        }
        for y in 0..h {
            dst[y * w + x] = sum / win;
            let add_y = (y + radius + 1).min(h - 1);
            let sub_y = y.saturating_sub(radius);
            sum += src[add_y * w + x] - src[sub_y * w + x];
        }
    }
    dst
}
