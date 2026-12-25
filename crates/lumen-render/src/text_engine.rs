use cosmic_text::{Attrs, Buffer, Color as CtColor, Family, FontSystem, Metrics, Shaping, Style, SwashCache, Weight, Wrap};
use lumen_model::{
    AnimatorOrder, AnimatorUnit, CaptionTrackData, ColorRgba, FillLayer, RichTextClip, SpecialTextMode, TextAlign,
    TimeUs,
};
use parking_lot::Mutex;
use std::sync::Arc;
use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, Point, RadialGradient, SpreadMode, Transform};

/// Rich typography & per-unit motion text rasterizer backed by `cosmic-text` + `tiny-skia`.
pub struct TextEngine {
    inner: Arc<Mutex<TextInner>>,
}

struct TextInner {
    font_system: FontSystem,
    swash_cache: SwashCache,
}

impl Default for TextEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TextEngine {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(TextInner {
                font_system: FontSystem::new(),
                swash_cache: SwashCache::new(),
            })),
        }
    }

    pub fn render_text_clip(&self, clip: &RichTextClip, local_time: TimeUs, width: u32, height: u32) -> Vec<u8> {
        let mut pixmap = match Pixmap::new(width.max(1), height.max(1)) {
            Some(p) => p,
            None => return vec![0; (width * height * 4) as usize],
        };

        let text_str = clip.display_text(local_time);
        if text_str.is_empty() {
            return pixmap.take();
        }

        let mut inner = self.inner.lock();
        let line_height = (clip.font_size * clip.leading).max(clip.font_size * 0.85);
        let metrics = Metrics::new(clip.font_size.max(8.0), line_height);
        let mut buffer = Buffer::new(&mut inner.font_system, metrics);
        let max_w = clip.max_width.unwrap_or(width as f32 * 0.9);
        buffer.set_size(&mut inner.font_system, Some(max_w), Some(height as f32));

        let fam_lower = clip.font_family.to_ascii_lowercase();
        let family = match fam_lower.as_str() {
            "monospace" | "mono" => Family::Monospace,
            "serif" => Family::Serif,
            "sans-serif" | "sans" | "" => Family::SansSerif,
            _ => Family::Name(&clip.font_family),
        };
        let attrs = Attrs::new()
            .family(family)
            .weight(Weight(clip.font_weight.clamp(100, 900)))
            .style(if clip.italic { Style::Italic } else { Style::Normal });
        buffer.set_text(&mut inner.font_system, &text_str, attrs, Shaping::Advanced);
        buffer.shape_until_scroll(&mut inner.font_system, false);

        // Compute tight bounding box of shaped glyphs.
        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        let mut total_units = 0usize;

        for run in buffer.layout_runs() {
            let mut last_word_start = false;
            for g in run.glyphs.iter() {
                min_x = min_x.min(g.x);
                max_x = max_x.max(g.x + g.w);
                min_y = min_y.min(run.line_y - clip.font_size * 0.85);
                max_y = max_y.max(run.line_y + clip.font_size * 0.25);
                let is_space = text_str.get(g.start..g.end).map(|s| s.trim().is_empty()).unwrap_or(false);
                if is_space {
                    last_word_start = true;
                } else if last_word_start || total_units == 0 {
                    last_word_start = false;
                }
                total_units += 1;
            }
        }
        if min_x > max_x {
            return pixmap.take();
        }
        let text_w = (max_x - min_x).max(8.0);
        let text_h = (max_y - min_y).max(clip.font_size);

        let origin_x = match clip.align {
            TextAlign::Left => (width as f32 - text_w) * 0.5 - min_x,
            TextAlign::Center => (width as f32 - text_w) * 0.5 - min_x,
            TextAlign::Right => (width as f32 + text_w) * 0.5 - max_x,
        };
        let origin_y = (height as f32 - text_h) * 0.5 - min_y + clip.baseline_shift;

        // 1. Auto-sizing pill / highlighter sweep background.
        if clip.pill.enabled {
            let pad_x = clip.pill.padding_x.eval(local_time);
            let pad_y = clip.pill.padding_y.eval(local_time);
            let rad = clip.pill.corner_radius.eval(local_time);
            let sweep = clip.pill.sweep_progress.eval(local_time).clamp(0.0, 1.0);
            let bx = origin_x + min_x - pad_x;
            let by = origin_y + min_y - pad_y;
            let bw = (text_w + pad_x * 2.0) * sweep;
            let bh = text_h + pad_y * 2.0;
            if bw > 1.0 && bh > 1.0 {
                draw_rounded_rect(&mut pixmap, bx, by, bw, bh, rad, clip.pill.color);
                if clip.pill.border_width > 0.25 && clip.pill.border_color.a > 0.01 {
                    stroke_rounded_rect(&mut pixmap, bx, by, bw, bh, rad, clip.pill.border_width, clip.pill.border_color);
                }
            }
        }

        // 2. Auto-callout accent bar & dot.
        if let SpecialTextMode::AutoCallout {
            accent_color,
            bar_width,
            dot_radius,
            reveal_progress,
        } = &clip.special_mode
        {
            let rev = reveal_progress.eval(local_time).clamp(0.0, 1.0);
            let pad_x = if clip.pill.enabled { clip.pill.padding_x.eval(local_time) } else { 20.0 };
            let bx = origin_x + min_x - pad_x - bar_width - 8.0;
            let by = origin_y + min_y;
            let bh = text_h * rev;
            draw_rounded_rect(&mut pixmap, bx, by, *bar_width, bh.max(2.0), 2.0, *accent_color);
            if *dot_radius > 0.5 && rev > 0.2 {
                let mut pb = PathBuilder::new();
                pb.push_circle(bx + bar_width * 0.5, by + bh, *dot_radius * rev);
                if let Some(p) = pb.finish() {
                    let mut paint = Paint::default();
                    let [r, g, b, a] = accent_color.to_u8();
                    paint.set_color(Color::from_rgba8(r, g, b, a));
                    paint.anti_alias = true;
                    pixmap.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
                }
            }
        }

        // 3. Base fill color (solid or gradient approximated onto glyphs).
        let primary_fill = clip
            .fills
            .first()
            .map(|f| match f {
                FillLayer::Solid { color, opacity } => ColorRgba::new(color.r, color.g, color.b, color.a * opacity),
                FillLayer::LinearGradient { start, opacity, .. } => ColorRgba::new(start.r, start.g, start.b, start.a * opacity),
                FillLayer::RadialGradient { inner, opacity, .. } => ColorRgba::new(inner.r, inner.g, inner.b, inner.a * opacity),
                FillLayer::ClippedMedia { opacity, .. } => ColorRgba::new(1.0, 1.0, 1.0, *opacity),
            })
            .unwrap_or(ColorRgba::WHITE);

        let shadow = clip.shadows.iter().find(|s| s.enabled);

        // Precompute gradient tint function if gradient fill is configured.
        let grad_info = clip.fills.first().and_then(|f| match f {
            FillLayer::LinearGradient { start, end, angle_deg, opacity } => Some((*start, *end, *angle_deg, *opacity)),
            _ => None,
        });

        let TextInner { font_system, swash_cache } = &mut *inner;
        let line_count = buffer.layout_runs().count().max(1);
        let mut glyph_idx = 0usize;

        for (line_idx, run) in buffer.layout_runs().enumerate() {
            let line_top = origin_y + run.line_y - clip.font_size * 0.95;
            let line_bot = origin_y + run.line_y + clip.font_size * 0.35;
            let mut word_idx = 0usize;
            let mut prev_space = true;

            for glyph in run.glyphs.iter() {
                let s_slice = text_str.get(glyph.start..glyph.end).unwrap_or("");
                if s_slice.trim().is_empty() {
                    prev_space = true;
                } else if prev_space {
                    word_idx += 1;
                    prev_space = false;
                }

                // Inline style override lookup.
                let span = clip.spans.iter().find(|sp| glyph.start >= sp.byte_start && glyph.start < sp.byte_end);
                let mut col = span.and_then(|sp| sp.color).unwrap_or(primary_fill);
                if let Some((gs, ge, _ang, op)) = grad_info {
                    let frac = ((glyph.x - min_x) / text_w.max(1.0)).clamp(0.0, 1.0);
                    let lc = gs.lerp(ge, frac);
                    col = ColorRgba::new(lc.r, lc.g, lc.b, lc.a * op);
                }

                // Evaluate composable per-unit text animators!
                let mut off_x = 0.0_f32;
                let mut off_y = 0.0_f32;
                let mut op_mul = 1.0_f32;
                let mut clip_box = false;

                for anim in &clip.animators {
                    if !anim.enabled {
                        continue;
                    }
                    let (unit_i, unit_n) = match anim.unit {
                        AnimatorUnit::Character => (glyph_idx, total_units.max(1)),
                        AnimatorUnit::Word => (word_idx.saturating_sub(1), text_str.split_whitespace().count().max(1)),
                        AnimatorUnit::Line => (line_idx, line_count),
                    };
                    let ord_pos = match anim.order {
                        AnimatorOrder::Forward => unit_i as f32 / unit_n as f32,
                        AnimatorOrder::Reverse => (unit_n - 1 - unit_i.min(unit_n - 1)) as f32 / unit_n as f32,
                        AnimatorOrder::CenterOut => {
                            let mid = (unit_n as f32 - 1.0) * 0.5;
                            ((unit_i as f32 - mid).abs() / mid.max(1.0)).clamp(0.0, 1.0)
                        }
                        AnimatorOrder::RandomSeeded(seed) => {
                            let h = (unit_i as u64).wrapping_mul(2654435761) ^ seed;
                            (h % 1000) as f32 / 1000.0
                        }
                    };
                    let start_p = anim.start_pct.eval(local_time) / 100.0;
                    let end_p = anim.end_pct.eval(local_time) / 100.0;
                    let off_p = anim.offset_pct.eval(local_time) / 100.0;
                    let sel_pos = (ord_pos + off_p).clamp(0.0, 1.0);
                    let revealed = if sel_pos >= start_p && sel_pos <= end_p {
                        1.0
                    } else {
                        0.0
                    };
                    // Weight = 1 means "unrevealed / offset state", 0 means "settled resting state".
                    let weight = 1.0 - revealed;
                    off_x += anim.offset_x * weight;
                    off_y += anim.offset_y * weight;
                    op_mul *= 1.0 + (anim.opacity - 1.0) * weight;
                    if let Some(tint) = anim.color_tint {
                        col = col.lerp(tint, weight);
                    }
                    if anim.clip_to_line_box {
                        clip_box = true;
                    }
                }

                // Inline text-on-path displacement approximation.
                let (path_dx, path_dy) = if clip.text_on_path.enabled {
                    let t = (((glyph.x - min_x) / text_w.max(1.0)) + clip.text_on_path.offset_pct.eval(local_time) / 100.0)
                        .clamp(0.0, 1.0);
                    let p = eval_cubic_2d(&clip.text_on_path.points, t);
                    (p[0] - (glyph.x - min_x - text_w * 0.5), p[1] + clip.text_on_path.perpendicular_offset)
                } else {
                    (0.0, 0.0)
                };

                let base_x = origin_x + glyph.x + off_x + path_dx + glyph_idx as f32 * clip.tracking;
                let base_y = origin_y + run.line_y + off_y + path_dy;

                // Optional shadow pass.
                if let Some(sh) = shadow {
                    if op_mul > 0.02 {
                        let [sr, sg, sb, sa] = sh.color.to_u8();
                        draw_glyph_swash(
                            &mut pixmap,
                            font_system,
                            swash_cache,
                            glyph.physical((base_x + sh.offset_x, base_y + sh.offset_y), 1.0),
                            CtColor::rgba(sr, sg, sb, ((sa as f32) * op_mul) as u8),
                            if clip_box { Some((line_top, line_bot)) } else { None },
                        );
                    }
                }

                // Stroke pass (outer outline approximation via 4-offset ring).
                for st in &clip.strokes {
                    if st.enabled && st.width > 0.25 && op_mul > 0.02 {
                        let [sr, sg, sb, sa] = st.color.to_u8();
                        let s_col = CtColor::rgba(sr, sg, sb, ((sa as f32) * st.opacity * op_mul) as u8);
                        let d = st.width.min(8.0);
                        for (ox, oy) in [(-d, 0.0), (d, 0.0), (0.0, -d), (0.0, d)] {
                            draw_glyph_swash(
                                &mut pixmap,
                                font_system,
                                swash_cache,
                                glyph.physical((base_x + ox, base_y + oy), 1.0),
                                s_col,
                                if clip_box { Some((line_top, line_bot)) } else { None },
                            );
                        }
                    }
                }

                // Main fill glyph pass.
                if op_mul > 0.02 {
                    let [r, g, b, a] = col.to_u8();
                    draw_glyph_swash(
                        &mut pixmap,
                        font_system,
                        swash_cache,
                        glyph.physical((base_x, base_y), 1.0),
                        CtColor::rgba(r, g, b, ((a as f32) * op_mul.clamp(0.0, 1.0)) as u8),
                        if clip_box { Some((line_top, line_bot)) } else { None },
                    );
                }

                glyph_idx += 1;
            }
        }

        // Optional radial glow halo pass on high-alpha pixels.
        if let Some(glow) = clip.glows.iter().find(|g| g.enabled && g.intensity > 0.01) {
            let [gr, gg, gb, _] = glow.color.to_u8();
            let rad = glow.radius.clamp(2.0, 16.0);
            if let Some(shader) = RadialGradient::new(
                Point::from_xy(width as f32 * 0.5, height as f32 * 0.5),
                Point::from_xy(width as f32 * 0.5, height as f32 * 0.5),
                (text_w * 0.6 + rad * 4.0).max(40.0),
                vec![
                    GradientStop::new(0.0, Color::from_rgba8(gr, gg, gb, (glow.intensity.clamp(0.0, 1.0) * 60.0) as u8)),
                    GradientStop::new(1.0, Color::from_rgba8(gr, gg, gb, 0)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                let mut p = Paint::default();
                p.shader = shader;
                let mut pb = PathBuilder::new();
                pb.push_rect(tiny_skia::Rect::from_xywh(0.0, 0.0, width as f32, height as f32).unwrap());
                if let Some(path) = pb.finish() {
                    let mut under = Pixmap::new(width.max(1), height.max(1)).unwrap();
                    under.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
                    // Composite existing text over soft glow.
                    under.draw_pixmap(0, 0, pixmap.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), None);
                    return under.take();
                }
            }
        }

        // Suppress unused import warning for LinearGradient by keeping gradient helper cleanly ready.
        let _ = LinearGradient::new;

        pixmap.take()
    }

    pub fn render_captions(&self, data: &CaptionTrackData, timeline_time: TimeUs, width: u32, height: u32) -> Option<Vec<u8>> {
        let cue = data.cue_at(timeline_time)?;
        let mut tc = RichTextClip::default();
        tc.text = cue.text.clone();
        tc.font_family = data.style.font_family.clone();
        tc.font_size = data.style.font_size;
        tc.font_weight = data.style.font_weight;
        tc.fills = vec![FillLayer::Solid {
            color: data.style.text_color,
            opacity: 1.0,
        }];
        tc.pill.enabled = data.style.pill_bg.is_some();
        if let Some(bg) = data.style.pill_bg {
            tc.pill.color = bg;
        }
        if data.style.outline_width > 0.2 {
            tc.strokes.push(lumen_model::StrokeLayer {
                enabled: true,
                color: data.style.outline_color,
                width: data.style.outline_width,
                position: lumen_model::StrokePosition::Outer,
                opacity: 1.0,
            });
        }
        // Highlight active word inline!
        let mut cursor = 0usize;
        for w in &cue.words {
            if let Some(pos) = cue.text[cursor..].find(&w.text) {
                let b0 = cursor + pos;
                let b1 = b0 + w.text.len();
                cursor = b1;
                if timeline_time >= w.start && timeline_time <= w.end {
                    tc.spans.push(lumen_model::InlineSpan {
                        byte_start: b0,
                        byte_end: b1,
                        color: Some(data.style.active_word_color),
                        font_weight: Some(900),
                        italic: None,
                        size_scale: Some(data.style.active_word_scale),
                        highlight_bg: data.style.active_pill_bg,
                        underline: false,
                    });
                }
            }
        }
        let mut rendered = self.render_text_clip(&tc, timeline_time - cue.start, width, height);
        // Shift captions vertically toward bottom safe zone (`y_position_pct`).
        let shift_y = ((data.style.y_position_pct - 0.5) * height as f32).round() as isize;
        if shift_y != 0 {
            let mut shifted = vec![0u8; rendered.len()];
            let row_bytes = width as usize * 4;
            for y in 0..height as isize {
                let ny = y + shift_y;
                if ny >= 0 && ny < height as isize {
                    let s0 = y as usize * row_bytes;
                    let d0 = ny as usize * row_bytes;
                    shifted[d0..d0 + row_bytes].copy_from_slice(&rendered[s0..s0 + row_bytes]);
                }
            }
            rendered = shifted;
        }
        let _ = Wrap::Word;
        Some(rendered)
    }
}

fn draw_glyph_swash(
    pixmap: &mut Pixmap,
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    phys: cosmic_text::PhysicalGlyph,
    color: CtColor,
    clip_y: Option<(f32, f32)>,
) {
    let w = pixmap.width() as i32;
    let h = pixmap.height() as i32;
    let data = pixmap.data_mut();
    swash_cache.with_pixels(font_system, phys.cache_key, color, |dx, dy, c| {
        let px = phys.x + dx;
        let py = phys.y + dy;
        if px < 0 || py < 0 || px >= w || py >= h {
            return;
        }
        if let Some((y0, y1)) = clip_y {
            if (py as f32) < y0 || (py as f32) > y1 {
                return;
            }
        }
        let sa = c.a() as f32 / 255.0;
        if sa <= 0.001 {
            return;
        }
        let idx = ((py * w + px) * 4) as usize;
        let inv = 1.0 - sa;
        data[idx] = (c.r() as f32 * sa + data[idx] as f32 * inv).min(255.0) as u8;
        data[idx + 1] = (c.g() as f32 * sa + data[idx + 1] as f32 * inv).min(255.0) as u8;
        data[idx + 2] = (c.b() as f32 * sa + data[idx + 2] as f32 * inv).min(255.0) as u8;
        data[idx + 3] = ((sa + (data[idx + 3] as f32 / 255.0) * inv) * 255.0).min(255.0) as u8;
    });
}

fn draw_rounded_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, col: ColorRgba) {
    let r = r.clamp(0.0, w.min(h) * 0.5);
    let mut pb = PathBuilder::new();
    let k = 0.552_284_8;
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r * (1.0 - k), y, x + w, y + r * (1.0 - k), x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r * (1.0 - k), x + w - r * (1.0 - k), y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r * (1.0 - k), y + h, x, y + h - r * (1.0 - k), x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r * (1.0 - k), x + r * (1.0 - k), y, x + r, y);
    pb.close();
    if let Some(p) = pb.finish() {
        let mut paint = Paint::default();
        let [cr, cg, cb, ca] = col.to_u8();
        paint.set_color(Color::from_rgba8(cr, cg, cb, ca));
        paint.anti_alias = true;
        pixmap.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn stroke_rounded_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, col: ColorRgba) {
    let r = r.clamp(0.0, w.min(h) * 0.5);
    let mut pb = PathBuilder::new();
    let k = 0.552_284_8;
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r * (1.0 - k), y, x + w, y + r * (1.0 - k), x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r * (1.0 - k), x + w - r * (1.0 - k), y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r * (1.0 - k), y + h, x, y + h - r * (1.0 - k), x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r * (1.0 - k), x + r * (1.0 - k), y, x + r, y);
    pb.close();
    if let Some(p) = pb.finish() {
        let mut paint = Paint::default();
        let [cr, cg, cb, ca] = col.to_u8();
        paint.set_color(Color::from_rgba8(cr, cg, cb, ca));
        paint.anti_alias = true;
        let stroke = tiny_skia::Stroke { width, ..Default::default() };
        pixmap.stroke_path(&p, &paint, &stroke, Transform::identity(), None);
    }
}

fn eval_cubic_2d(pts: &[[f32; 2]; 4], t: f32) -> [f32; 2] {
    let u = 1.0 - t;
    let x = u * u * u * pts[0][0] + 3.0 * u * u * t * pts[1][0] + 3.0 * u * t * t * pts[2][0] + t * t * t * pts[3][0];
    let y = u * u * u * pts[0][1] + 3.0 * u * u * t * pts[1][1] + 3.0 * u * t * t * pts[2][1] + t * t * t * pts[3][1];
    [x, y]
}
