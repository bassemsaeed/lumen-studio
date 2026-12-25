use lumen_model::{StrokeCap, TimeUs, VectorShapeClip, VectorShapeKind};
use tiny_skia::{Color, FillRule, LineCap, Paint, PathBuilder, Pixmap, Stroke, StrokeDash, Transform};

/// Rasterize a `VectorShapeClip` with animated **Trim Paths** (`start`, `end`, `offset`),
/// scaled relative to `ref_width` (typically `timeline.width`).
pub fn rasterize_vector_shape(
    shape: &VectorShapeClip,
    local_time: TimeUs,
    width: u32,
    height: u32,
    ref_width: u32,
) -> Vec<u8> {
    let mut pixmap = match Pixmap::new(width.max(1), height.max(1)) {
        Some(p) => p,
        None => return vec![0; (width * height * 4) as usize],
    };

    let rs = (width as f32 / ref_width.max(1) as f32).max(0.1);
    let cx = width as f32 * 0.5;
    let cy = height as f32 * 0.5;

    let mut pb = PathBuilder::new();
    match &shape.kind {
        VectorShapeKind::Rectangle { width: rw, height: rh, corner_radius } => {
            let rw = rw * rs;
            let rh = rh * rs;
            let x = cx - rw * 0.5;
            let y = cy - rh * 0.5;
            let r = (corner_radius * rs).clamp(0.0, rw.min(rh) * 0.5);
            let k = 0.552_284_8;
            pb.move_to(x + r, y);
            pb.line_to(x + rw - r, y);
            pb.cubic_to(x + rw - r * (1.0 - k), y, x + rw, y + r * (1.0 - k), x + rw, y + r);
            pb.line_to(x + rw, y + rh - r);
            pb.cubic_to(x + rw, y + rh - r * (1.0 - k), x + rw - r * (1.0 - k), y + rh, x + rw - r, y + rh);
            pb.line_to(x + r, y + rh);
            pb.cubic_to(x + r * (1.0 - k), y + rh, x, y + rh - r * (1.0 - k), x, y + rh - r);
            pb.line_to(x, y + r);
            pb.cubic_to(x, y + r * (1.0 - k), x + r * (1.0 - k), y, x + r, y);
            pb.close();
        }
        VectorShapeKind::Ellipse { rx, ry } => {
            let rx = rx * rs;
            let ry = ry * rs;
            let k = 0.552_284_8;
            pb.move_to(cx + rx, cy);
            pb.cubic_to(cx + rx, cy + ry * k, cx + rx * k, cy + ry, cx, cy + ry);
            pb.cubic_to(cx - rx * k, cy + ry, cx - rx, cy + ry * k, cx - rx, cy);
            pb.cubic_to(cx - rx, cy - ry * k, cx - rx * k, cy - ry, cx, cy - ry);
            pb.cubic_to(cx + rx * k, cy - ry, cx + rx, cy - ry * k, cx + rx, cy);
            pb.close();
        }
        VectorShapeKind::Line { x1, y1, x2, y2 } => {
            pb.move_to(cx + x1 * rs, cy + y1 * rs);
            pb.line_to(cx + x2 * rs, cy + y2 * rs);
        }
        VectorShapeKind::Arrow { x1, y1, x2, y2, head_size } => {
            let ax = cx + x1 * rs;
            let ay = cy + y1 * rs;
            let bx = cx + x2 * rs;
            let by = cy + y2 * rs;
            let hs = head_size * rs;
            pb.move_to(ax, ay);
            pb.line_to(bx, by);
            let ang = (by - ay).atan2(bx - ax);
            let wing = 0.52_f32;
            pb.move_to(bx - hs * (ang - wing).cos(), by - hs * (ang - wing).sin());
            pb.line_to(bx, by);
            pb.line_to(bx - hs * (ang + wing).cos(), by - hs * (ang + wing).sin());
        }
        VectorShapeKind::Polygon { radius, sides } => {
            let n = (*sides).max(3) as usize;
            let r = radius * rs;
            for i in 0..n {
                let a = (i as f32 / n as f32) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                let px = cx + a.cos() * r;
                let py = cy + a.sin() * r;
                if i == 0 { pb.move_to(px, py); } else { pb.line_to(px, py); }
            }
            pb.close();
        }
        VectorShapeKind::Star { outer_radius, inner_radius, points } => {
            let n = (*points).max(3) as usize * 2;
            for i in 0..n {
                let r = (if i % 2 == 0 { *outer_radius } else { *inner_radius }) * rs;
                let a = (i as f32 / n as f32) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                let px = cx + a.cos() * r;
                let py = cy + a.sin() * r;
                if i == 0 { pb.move_to(px, py); } else { pb.line_to(px, py); }
            }
            pb.close();
        }
        VectorShapeKind::BezierPath { vertices, closed } => {
            if !vertices.is_empty() {
                pb.move_to(cx + vertices[0].pos[0] * rs, cy + vertices[0].pos[1] * rs);
                let count = if *closed { vertices.len() } else { vertices.len().saturating_sub(1) };
                for i in 0..count {
                    let a = vertices[i];
                    let b = vertices[(i + 1) % vertices.len()];
                    pb.cubic_to(
                        cx + (a.pos[0] + a.handle_out[0]) * rs, cy + (a.pos[1] + a.handle_out[1]) * rs,
                        cx + (b.pos[0] + b.handle_in[0]) * rs, cy + (b.pos[1] + b.handle_in[1]) * rs,
                        cx + b.pos[0] * rs, cy + b.pos[1] * rs,
                    );
                }
                if *closed { pb.close(); }
            }
        }
        VectorShapeKind::SvgPath { d } => {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}"><path d="{d}" fill="none" stroke="white" stroke-width="{}"/></svg>"#,
                (shape.stroke_width.eval(local_time) * rs).max(1.5)
            );
            if let Ok(tree) = usvg::Tree::from_data(svg.as_bytes(), &usvg::Options::default()) {
                resvg::render(&tree, Transform::identity(), &mut pixmap.as_mut());
            }
            return pixmap.take();
        }
    }

    let Some(path) = pb.finish() else {
        return pixmap.take();
    };

    if shape.fill_enabled && shape.fill_color.a > 0.001 {
        let mut paint = Paint::default();
        let [r, g, b, a] = shape.fill_color.to_u8();
        paint.set_color(Color::from_rgba8(r, g, b, a));
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }

    if shape.stroke_enabled && shape.stroke_color.a > 0.001 {
        let sw = (shape.stroke_width.eval(local_time) * rs).max(0.5);
        let t_start = (shape.trim_start.eval(local_time) / 100.0).clamp(0.0, 1.0);
        let t_end = (shape.trim_end.eval(local_time) / 100.0).clamp(0.0, 1.0);
        let t_off = (shape.trim_offset.eval(local_time) / 100.0).rem_euclid(1.0);

        let mut stroke = Stroke {
            width: sw,
            line_cap: match shape.stroke_cap {
                StrokeCap::Butt => LineCap::Butt,
                StrokeCap::Round => LineCap::Round,
                StrokeCap::Square => LineCap::Square,
            },
            ..Stroke::default()
        };

        // Approximate Trim Paths draw-on by computing path length and applying StrokeDash.
        let total_len = estimate_path_length(&path);
        let span = (t_end - t_start).max(0.0);
        if span < 0.001 {
            return pixmap.take();
        }
        if span < 0.999 || t_start > 0.001 || t_off > 0.001 {
            let draw_len = (span * total_len).max(0.5);
            let gap_len = (total_len * 2.0).max(1.0);
            let offset = -(t_start + t_off) * total_len;
            stroke.dash = StrokeDash::new(vec![draw_len, gap_len], offset);
        } else if !shape.dash_pattern.is_empty() {
            stroke.dash = StrokeDash::new(shape.dash_pattern.clone(), 0.0);
        }

        let mut paint = Paint::default();
        let [r, g, b, a] = shape.stroke_color.to_u8();
        paint.set_color(Color::from_rgba8(r, g, b, a));
        paint.anti_alias = true;
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }

    pixmap.take()
}

fn estimate_path_length(path: &tiny_skia::Path) -> f32 {
    let mut len = 0.0_f32;
    let mut cur = (0.0_f32, 0.0_f32);
    let mut start = cur;
    for seg in path.segments() {
        match seg {
            tiny_skia::PathSegment::MoveTo(p) => { cur = (p.x, p.y); start = cur; }
            tiny_skia::PathSegment::LineTo(p) => {
                len += ((p.x - cur.0).powi(2) + (p.y - cur.1).powi(2)).sqrt();
                cur = (p.x, p.y);
            }
            tiny_skia::PathSegment::QuadTo(c, p) => {
                len += 0.5 * (((c.x - cur.0).powi(2) + (c.y - cur.1).powi(2)).sqrt()
                    + ((p.x - c.x).powi(2) + (p.y - c.y).powi(2)).sqrt()
                    + ((p.x - cur.0).powi(2) + (p.y - cur.1).powi(2)).sqrt());
                cur = (p.x, p.y);
            }
            tiny_skia::PathSegment::CubicTo(c1, c2, p) => {
                len += ((c1.x - cur.0).powi(2) + (c1.y - cur.1).powi(2)).sqrt()
                    + ((c2.x - c1.x).powi(2) + (c2.y - c1.y).powi(2)).sqrt()
                    + ((p.x - c2.x).powi(2) + (p.y - c2.y).powi(2)).sqrt();
                cur = (p.x, p.y);
            }
            tiny_skia::PathSegment::Close => {
                len += ((start.0 - cur.0).powi(2) + (start.1 - cur.1).powi(2)).sqrt();
                cur = start;
            }
        }
    }
    len.max(1.0)
}
