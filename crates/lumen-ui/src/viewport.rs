use crate::state::{AppState, CanvasTool};
use crate::theme;
use crate::widgets::{self, Icon};
use egui::{Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use lumen_model::{BezierVertex, HandleMode, MaskOverlayMode, MaskShape, TimeUs};

pub fn show_viewport(ui: &mut egui::Ui, state: &mut AppState) {
    // Sleek slim Viewport Toolstrip with vector icons
    egui::Frame::new()
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                if widgets::icon_button(ui, "vt_mv", Icon::Move, 24.0, state.canvas_tool == CanvasTool::Transform, "Move / Transform").clicked() {
                    state.canvas_tool = CanvasTool::Transform;
                }
                if widgets::icon_button(ui, "vt_an", Icon::Anchor, 24.0, state.canvas_tool == CanvasTool::Anchor, "Anchor Point").clicked() {
                    state.canvas_tool = CanvasTool::Anchor;
                }
                if widgets::icon_button(ui, "vt_cp", Icon::CornerPin, 24.0, state.canvas_tool == CanvasTool::CornerPin, "2.5D Corner Pin").clicked() {
                    state.canvas_tool = CanvasTool::CornerPin;
                }
                if widgets::icon_button(ui, "vt_pn", Icon::Pen, 24.0, state.canvas_tool == CanvasTool::BezierPen, "Bezier Pen Tool (P)").clicked() {
                    state.canvas_tool = CanvasTool::BezierPen;
                }
                if widgets::icon_button(ui, "vt_tr", Icon::Track, 24.0, state.canvas_tool == CanvasTool::MotionTracker, "2D Motion Tracker").clicked() {
                    state.canvas_tool = CanvasTool::MotionTracker;
                }

                ui.separator();
                if theme::pill_button(ui, "A/B", state.overlays.ab_compare_enabled).clicked() {
                    state.overlays.ab_compare_enabled = !state.overlays.ab_compare_enabled;
                    state.dirty_preview = true;
                }
                if theme::pill_button(ui, "Onion", state.overlays.onion_skin_enabled).clicked() {
                    state.overlays.onion_skin_enabled = !state.overlays.onion_skin_enabled;
                    state.dirty_preview = true;
                }
                if theme::pill_button(ui, "Alpha", state.overlays.alpha_only_mask).clicked() {
                    state.overlays.alpha_only_mask = !state.overlays.alpha_only_mask;
                    state.dirty_preview = true;
                }
                if theme::pill_button(ui, "Guides", state.show_safe_guides).clicked() {
                    state.show_safe_guides = !state.show_safe_guides;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::icon_button(ui, "vt_full", Icon::Fullscreen, 24.0, state.fullscreen_preview, "Fullscreen Preview (Tab)").clicked() {
                        state.fullscreen_preview = !state.fullscreen_preview;
                    }
                    let cur = state.project.preview_scale;
                    egui::ComboBox::from_id_salt("prev_scale")
                        .width(52.0)
                        .selected_text(cur.label())
                        .show_ui(ui, |ui| {
                            for sc in [
                                lumen_model::PreviewScale::Full,
                                lumen_model::PreviewScale::Half,
                                lumen_model::PreviewScale::Quarter,
                            ] {
                                if ui.selectable_label(cur == sc, sc.label()).clicked() {
                                    state.project.preview_scale = sc;
                                    state.dirty_preview = true;
                                }
                            }
                        });
                    if (state.viewport_zoom - 1.0).abs() > 0.02 || state.viewport_pan.length() > 1.0 {
                        if ui.small_button(format!("{:.0}%", state.viewport_zoom * 100.0)).on_hover_text("Reset zoom & pan").clicked() {
                            state.viewport_zoom = 1.0;
                            state.viewport_pan = Vec2::ZERO;
                        }
                    }
                });
            });
        });

    // Main Canvas Stage (reserves room for the 38px transport bar)
    let avail = ui.available_size();
    let canvas_h = (avail.y - 40.0).max(120.0);
    let (area_rect, stage_resp) = ui.allocate_exact_size(Vec2::new(avail.x, canvas_h), Sense::hover());
    ui.painter().rect_filled(area_rect, CornerRadius::ZERO, Color32::from_rgb(9, 11, 15));

    // Wheel zoom & middle-drag pan on viewport stage.
    if ui.rect_contains_pointer(area_rect) {
        let sd = ui.input(|i| i.smooth_scroll_delta.y);
        if sd.abs() > 0.2 {
            state.viewport_zoom = (state.viewport_zoom * (1.0 + sd * 0.002)).clamp(0.4, 3.0);
        }
        if ui.input(|i| i.pointer.middle_down()) {
            state.viewport_pan += ui.input(|i| i.pointer.delta());
        }
    }
    let _ = stage_resp;

    let tl = state.project.active_timeline();
    let aspect = (tl.width.max(1) as f32) / (tl.height.max(1) as f32);
    let pad = 20.0;
    let max_w = (area_rect.width() - pad * 2.0).max(64.0);
    let max_h = (area_rect.height() - pad * 2.0).max(64.0);
    let (vw, vh) = if max_w / max_h > aspect {
        (max_h * aspect, max_h)
    } else {
        (max_w, max_w / aspect)
    };
    let zoom = state.viewport_zoom.clamp(0.4, 3.0);
    let view_rect = Rect::from_center_size(
        area_rect.center() + state.viewport_pan,
        Vec2::new(vw * zoom, vh * zoom),
    );

    let canvas_p = ui.painter().with_clip_rect(area_rect);
    // Clean matte frame drop shadow & subtle hairline frame.
    canvas_p.rect_filled(view_rect.translate(Vec2::new(0.0, 6.0)).expand(2.0), CornerRadius::same(6), Color32::from_black_alpha(110));
    canvas_p.rect_stroke(view_rect.expand(0.5), CornerRadius::same(3), Stroke::new(1.0_f32, theme::BORDER_STRONG), StrokeKind::Outside);

    if let Some(ref tex) = state.preview_texture {
        canvas_p.image(
            tex.id(),
            view_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        canvas_p.text(
            view_rect.center(),
            Align2::CENTER_CENTER,
            "Drop media or pick a creative preset",
            FontId::proportional(13.0),
            theme::TEXT_MUTED,
        );
    }

    // Safe-area & rule-of-thirds guides (toggleable).
    if state.show_safe_guides {
        let gcol = Color32::from_rgba_unmultiplied(255, 255, 255, 42);
        let safe = view_rect.shrink2(view_rect.size() * 0.05);
        canvas_p.rect_stroke(safe, CornerRadius::ZERO, Stroke::new(1.0_f32, gcol), StrokeKind::Inside);
        for f in [1.0 / 3.0, 2.0 / 3.0] {
            let x = view_rect.left() + view_rect.width() * f;
            let y = view_rect.top() + view_rect.height() * f;
            canvas_p.line_segment([Pos2::new(x, view_rect.top()), Pos2::new(x, view_rect.bottom())], Stroke::new(1.0_f32, gcol));
            canvas_p.line_segment([Pos2::new(view_rect.left(), y), Pos2::new(view_rect.right(), y)], Stroke::new(1.0_f32, gcol));
        }
    }

    // Interactive Canvas Gizmos.
    let resp = ui.interact(view_rect, ui.id().with("viewport_canvas"), Sense::click_and_drag());
    let to_norm = |p: Pos2| -> [f32; 2] {
        [
            ((p.x - view_rect.left()) / view_rect.width().max(1.0)).clamp(0.0, 1.0),
            ((p.y - view_rect.top()) / view_rect.height().max(1.0)).clamp(0.0, 1.0),
        ]
    };
    let from_norm = |n: [f32; 2]| -> Pos2 {
        Pos2::new(
            view_rect.left() + n[0] * view_rect.width(),
            view_rect.top() + n[1] * view_rect.height(),
        )
    };

    // A/B Compare Wipe drag handle.
    if state.overlays.ab_compare_enabled {
        let wx = view_rect.left() + state.overlays.ab_wipe_pos * view_rect.width();
        canvas_p.line_segment([Pos2::new(wx, view_rect.top()), Pos2::new(wx, view_rect.bottom())], Stroke::new(2.0_f32, theme::GOLD));
        canvas_p.circle_filled(Pos2::new(wx, view_rect.center().y), 8.0, theme::GOLD);
        if resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                if (p.x - wx).abs() < 24.0 {
                    state.overlays.ab_wipe_pos = to_norm(p)[0];
                    state.dirty_preview = true;
                }
            }
        }
    }

    if let Some(cid) = state.selected_clips.first().copied() {
        let ref_w = state.project.active_timeline().width.max(1) as f32;
        let tool = state.canvas_tool;
        match tool {
            CanvasTool::Transform => {
                if resp.dragged() {
                    let d = resp.drag_delta();
                    if let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) {
                        let scale = ref_w / view_rect.width().max(1.0);
                        clip.transform.position_x.base += d.x * scale;
                        clip.transform.position_y.base += d.y * scale;
                        state.dirty_preview = true;
                    }
                }
                // Only show clean subtle selection frame on hover or drag (no distracting permanent blue box!).
                let gizmo_t = ui.ctx().animate_bool_with_time(ui.id().with("tf_gizmo"), resp.hovered() || resp.dragged(), 0.14);
                if gizmo_t > 0.02 {
                    canvas_p.rect_stroke(
                        view_rect.shrink(3.0),
                        CornerRadius::same(2),
                        Stroke::new(1.2_f32, theme::ACCENT.linear_multiply(gizmo_t * 0.75)),
                        StrokeKind::Inside,
                    );
                    for corner in [view_rect.left_top() + Vec2::new(3.0, 3.0), view_rect.right_top() + Vec2::new(-3.0, 3.0), view_rect.right_bottom() + Vec2::new(-3.0, -3.0), view_rect.left_bottom() + Vec2::new(3.0, -3.0)] {
                        canvas_p.circle_filled(corner, 3.5, theme::ACCENT_GLOW.linear_multiply(gizmo_t));
                    }
                }
            }
            CanvasTool::Anchor => {
                if resp.dragged() || resp.clicked() {
                    if let Some(p) = resp.interact_pointer_pos() {
                        let n = to_norm(p);
                        if let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) {
                            clip.transform.anchor_x.base = n[0];
                            clip.transform.anchor_y.base = n[1];
                            state.dirty_preview = true;
                        }
                    }
                }
                if let Some(clip) = state.project.active_timeline().find_clip(cid) {
                    let ap = from_norm([clip.transform.anchor_x.base, clip.transform.anchor_y.base]);
                    canvas_p.circle_stroke(ap, 9.0, Stroke::new(2.0_f32, theme::GOLD));
                    canvas_p.line_segment([ap + Vec2::new(-14.0, 0.0), ap + Vec2::new(14.0, 0.0)], Stroke::new(1.5_f32, theme::GOLD));
                    canvas_p.line_segment([ap + Vec2::new(0.0, -14.0), ap + Vec2::new(0.0, 14.0)], Stroke::new(1.5_f32, theme::GOLD));
                }
            }
            CanvasTool::CornerPin => {
                if let Some(clip) = state.project.active_timeline().find_clip(cid) {
                    let corners = clip.transform.corner_pin;
                    for i in 0..4 {
                        let p0 = from_norm(corners[i]);
                        let p1 = from_norm(corners[(i + 1) % 4]);
                        canvas_p.line_segment([p0, p1], Stroke::new(1.5_f32, theme::PURPLE));
                        canvas_p.circle_filled(p0, 6.0, theme::PURPLE);
                    }
                }
            }
            CanvasTool::BezierPen => {
                let alt_down = ui.input(|i| i.modifiers.alt);
                let mask_idx = state.selected_mask_idx.unwrap_or(0);
                let overlay_mode = state.mask_overlay_mode;
                if let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) {
                    if clip.masks.layers.is_empty() {
                        clip.masks.layers.push(lumen_model::MaskLayer::new(
                            "Bezier Mask",
                            MaskShape::BezierPath {
                                closed: true,
                                keyframes: vec![lumen_model::PathKeyframe {
                                    id: uuid::Uuid::new_v4(),
                                    time: TimeUs::ZERO,
                                    vertices: Vec::new(),
                                    closed: true,
                                }],
                            },
                        ));
                    }
                    if let Some(layer) = clip.masks.layers.get_mut(mask_idx) {
                        if let MaskShape::BezierPath { keyframes, closed } = &mut layer.shape {
                            if keyframes.is_empty() {
                                keyframes.push(lumen_model::PathKeyframe {
                                    id: uuid::Uuid::new_v4(),
                                    time: TimeUs::ZERO,
                                    vertices: Vec::new(),
                                    closed: *closed,
                                });
                            }
                            let verts = &mut keyframes[0].vertices;
                            if resp.clicked() {
                                if let Some(p) = resp.interact_pointer_pos() {
                                    let n = to_norm(p);
                                    verts.push(BezierVertex::corner(n[0], n[1]));
                                    state.dirty_preview = true;
                                }
                            }
                            if resp.dragged() {
                                if let Some(p) = resp.interact_pointer_pos() {
                                    if let Some(last) = verts.last_mut() {
                                        let n = to_norm(p);
                                        let hx = n[0] - last.pos[0];
                                        let hy = n[1] - last.pos[1];
                                        last.handle_out = [hx, hy];
                                        if alt_down {
                                            last.mode = HandleMode::Broken;
                                        } else {
                                            last.handle_in = [-hx, -hy];
                                            last.mode = HandleMode::Smooth;
                                        }
                                        state.dirty_preview = true;
                                    }
                                }
                            }
                            let stroke_col = match overlay_mode {
                                MaskOverlayMode::MarchingAnts => Color32::WHITE,
                                MaskOverlayMode::Tint => theme::TEAL,
                                _ => theme::GOLD,
                            };
                            if verts.len() >= 2 {
                                let count = if *closed { verts.len() } else { verts.len() - 1 };
                                for i in 0..count {
                                    let a = verts[i];
                                    let b = verts[(i + 1) % verts.len()];
                                    let pts: Vec<Pos2> = (0..=16)
                                        .map(|s| {
                                            let t = s as f32 / 16.0;
                                            let u = 1.0 - t;
                                            let c1 = [a.pos[0] + a.handle_out[0], a.pos[1] + a.handle_out[1]];
                                            let c2 = [b.pos[0] + b.handle_in[0], b.pos[1] + b.handle_in[1]];
                                            from_norm([
                                                u*u*u*a.pos[0] + 3.0*u*u*t*c1[0] + 3.0*u*t*t*c2[0] + t*t*t*b.pos[0],
                                                u*u*u*a.pos[1] + 3.0*u*u*t*c1[1] + 3.0*u*t*t*c2[1] + t*t*t*b.pos[1],
                                            ])
                                        })
                                        .collect();
                                    canvas_p.add(egui::Shape::line(pts, Stroke::new(2.0_f32, stroke_col)));
                                }
                            }
                            for v in verts.iter() {
                                let vp = from_norm(v.pos);
                                let hi = from_norm([v.pos[0] + v.handle_in[0], v.pos[1] + v.handle_in[1]]);
                                let ho = from_norm([v.pos[0] + v.handle_out[0], v.pos[1] + v.handle_out[1]]);
                                if v.handle_in != [0.0, 0.0] {
                                    canvas_p.line_segment([vp, hi], Stroke::new(1.0_f32, theme::ACCENT));
                                    canvas_p.circle_filled(hi, 3.0, theme::ACCENT);
                                }
                                if v.handle_out != [0.0, 0.0] {
                                    canvas_p.line_segment([vp, ho], Stroke::new(1.0_f32, theme::ACCENT));
                                    canvas_p.circle_filled(ho, 3.0, theme::ACCENT);
                                }
                                canvas_p.circle_filled(vp, 4.5, Color32::WHITE);
                                canvas_p.circle_stroke(vp, 4.5, Stroke::new(1.5_f32, stroke_col));
                            }
                        }
                    }
                }
            }
            CanvasTool::MotionTracker => {
                if resp.clicked() {
                    if let Some(p) = resp.interact_pointer_pos() {
                        let n = to_norm(p);
                        if let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) {
                            clip.motion_tracks.push(lumen_model::MotionTrackData {
                                id: uuid::Uuid::new_v4(),
                                name: format!("Track {}", clip.motion_tracks.len() + 1),
                                target_point: n,
                                patch_radius_px: 18,
                                keyframes: Vec::new(),
                            });
                            state.toast("Placed motion tracker target");
                        }
                    }
                }
                if let Some(clip) = state.project.active_timeline().find_clip(cid) {
                    for td in &clip.motion_tracks {
                        let p = from_norm(td.target_point);
                        let box_r = Rect::from_center_size(p, Vec2::splat(36.0));
                        canvas_p.rect_stroke(box_r, CornerRadius::same(2), Stroke::new(1.5_f32, theme::GREEN), StrokeKind::Outside);
                        canvas_p.circle_filled(p, 3.0, theme::GREEN);
                    }
                }
            }
        }
    }

    // Modern Transport Bar (36px) with crisp vector icons
    egui::Frame::new()
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .inner_margin(Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let fps = state.project.active_timeline().fps;
                egui::Frame::new()
                    .fill(theme::BG_APP)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(state.playhead.format_timecode(fps))
                                .monospace()
                                .size(12.5)
                                .color(theme::ACCENT_GLOW)
                                .strong(),
                        );
                    });

                ui.add_space(6.0);
                let f_dur = fps.frame_duration();
                if widgets::icon_button(ui, "tr_first", Icon::First, 26.0, false, "Jump to Start").clicked() {
                    state.playhead = TimeUs::ZERO;
                    state.audio_engine.seek(TimeUs::ZERO);
                    state.dirty_preview = true;
                }
                if widgets::icon_button(ui, "tr_prev", Icon::Prev, 26.0, false, "Step Back 1 Frame (Left)").clicked() {
                    state.playhead = state.playhead.saturating_sub(f_dur);
                    state.audio_engine.seek(state.playhead);
                    state.dirty_preview = true;
                }
                let playing = state.audio_engine.is_playing();
                let play_bg = if playing { theme::ACCENT } else { theme::BG_ELEVATED };
                let (pr, presp) = ui.allocate_exact_size(Vec2::new(34.0, 26.0), Sense::click());
                ui.painter().rect_filled(pr, CornerRadius::same(6), play_bg);
                ui.painter().rect_stroke(pr, CornerRadius::same(6), Stroke::new(1.0_f32, if playing { theme::ACCENT_GLOW } else { theme::BORDER_STRONG }), StrokeKind::Inside);
                widgets::draw_icon(ui.painter(), pr.center(), 14.0, if playing { Icon::Pause } else { Icon::Play }, Color32::WHITE);
                if presp.on_hover_text("Play / Pause (Space)").clicked() {
                    state.audio_engine.set_shuttle_rate(1.0);
                    state.audio_engine.seek(state.playhead);
                    state.audio_engine.set_playing(!playing);
                }
                if widgets::icon_button(ui, "tr_next", Icon::Next, 26.0, false, "Step Forward 1 Frame (Right)").clicked() {
                    state.playhead = state.playhead + f_dur;
                    state.audio_engine.seek(state.playhead);
                    state.dirty_preview = true;
                }
                ui.separator();
                if ui.small_button("I").on_hover_text("Mark In (I)").clicked() {
                    state.project.active_timeline_mut().mark_in = Some(state.playhead);
                }
                if ui.small_button("O").on_hover_text("Mark Out (O)").clicked() {
                    state.project.active_timeline_mut().mark_out = Some(state.playhead);
                }
                if widgets::icon_button(ui, "tr_loop", Icon::Repeat, 24.0, state.loop_playback, "Toggle Loop Playback").clicked() {
                    state.loop_playback = !state.loop_playback;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::icon_button(ui, "tr_grab", Icon::Camera, 26.0, false, "Grab Frame as PNG/WebP Thumbnail").clicked() {
                        if let Some((w, h, ref rgba)) = state.last_frame_rgba {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("PNG", &["png"])
                                .add_filter("WebP", &["webp"])
                                .set_file_name("thumbnail.png")
                                .save_file()
                            {
                                match lumen_media::export_still_image(&p, w, h, rgba) {
                                    Ok(()) => state.toast("Saved thumbnail frame"),
                                    Err(e) => state.toast(format!("Still save error: {e}")),
                                }
                            }
                        } else {
                            state.toast("No rendered frame yet");
                        }
                    }
                    let rate = state.audio_engine.shuttle_rate();
                    if (rate - 1.0).abs() > 0.05 && playing {
                        theme::badge(ui, &format!("{rate:.1}x"), theme::GOLD);
                    }
                    let dur = state.project.active_timeline().duration();
                    ui.label(
                        egui::RichText::new(dur.format_timecode(fps))
                            .monospace()
                            .size(11.0)
                            .color(theme::TEXT_MUTED),
                    );
                });
            });
        });
}
