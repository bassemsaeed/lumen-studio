use crate::state::{AppState, CanvasTool};
use crate::theme;
use egui::{Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use lumen_model::{BezierVertex, HandleMode, MaskOverlayMode, MaskShape, TimeUs};

pub fn show_viewport(ui: &mut egui::Ui, state: &mut AppState) {
    // Slim Viewport Toolstrip
    egui::Frame::new()
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if theme::pill_button(ui, "Move", state.canvas_tool == CanvasTool::Transform).clicked() {
                    state.canvas_tool = CanvasTool::Transform;
                }
                if theme::pill_button(ui, "Anchor", state.canvas_tool == CanvasTool::Anchor).clicked() {
                    state.canvas_tool = CanvasTool::Anchor;
                }
                if theme::pill_button(ui, "CornerPin", state.canvas_tool == CanvasTool::CornerPin).clicked() {
                    state.canvas_tool = CanvasTool::CornerPin;
                }
                if theme::pill_button(ui, "Pen (P)", state.canvas_tool == CanvasTool::BezierPen).clicked() {
                    state.canvas_tool = CanvasTool::BezierPen;
                }
                if theme::pill_button(ui, "Track", state.canvas_tool == CanvasTool::MotionTracker).clicked() {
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
                    let cur = state.project.preview_scale;
                    egui::ComboBox::from_id_salt("prev_scale")
                        .width(56.0)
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
                    if ui.small_button(if state.fullscreen_preview { "Exit" } else { "Full" }).clicked() {
                        state.fullscreen_preview = !state.fullscreen_preview;
                    }
                });
            });
        });

    // Main Canvas Area (reserves room for the 32px transport bar)
    let avail = ui.available_size();
    let canvas_h = (avail.y - 38.0).max(120.0);
    let (area_rect, _) = ui.allocate_exact_size(Vec2::new(avail.x, canvas_h), Sense::hover());
    ui.painter().rect_filled(area_rect, CornerRadius::ZERO, theme::BG_APP);

    let tl = state.project.active_timeline();
    let aspect = (tl.width.max(1) as f32) / (tl.height.max(1) as f32);
    let pad = 16.0;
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

    // Subtle viewport card drop shadow & hairline border.
    ui.painter().rect_filled(view_rect.expand(1.5), CornerRadius::same(4), Color32::from_rgb(8, 9, 12));
    ui.painter().rect_stroke(view_rect, CornerRadius::same(2), Stroke::new(1.0_f32, theme::BORDER_STRONG), StrokeKind::Outside);

    // Draw rendered preview texture.
    if let Some(ref tex) = state.preview_texture {
        ui.painter().image(
            tex.id(),
            view_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        ui.painter().text(
            view_rect.center(),
            egui::Align2::CENTER_CENTER,
            "Lumen Studio Viewport — Import media or add a Creative Title preset",
            egui::FontId::proportional(13.0),
            theme::TEXT_MUTED,
        );
    }

    // Safe-area & rule-of-thirds guides.
    if state.show_safe_guides {
        let gcol = Color32::from_rgba_unmultiplied(255, 255, 255, 48);
        let safe = view_rect.shrink2(view_rect.size() * 0.05);
        ui.painter().rect_stroke(safe, CornerRadius::ZERO, Stroke::new(1.0_f32, gcol), StrokeKind::Inside);
        for f in [1.0 / 3.0, 2.0 / 3.0] {
            let x = view_rect.left() + view_rect.width() * f;
            let y = view_rect.top() + view_rect.height() * f;
            ui.painter().line_segment([Pos2::new(x, view_rect.top()), Pos2::new(x, view_rect.bottom())], Stroke::new(1.0_f32, gcol));
            ui.painter().line_segment([Pos2::new(view_rect.left(), y), Pos2::new(view_rect.right(), y)], Stroke::new(1.0_f32, gcol));
        }
    }

    // Interactive Canvas Gizmos.
    let resp = ui.interact(view_rect, ui.id().with("viewport_canvas"), Sense::click_and_drag());
    let to_norm = |p: Pos2| -> [f32; 2] {
        [
            ((p.x - view_rect.left()) / view_rect.width()).clamp(0.0, 1.0),
            ((p.y - view_rect.top()) / view_rect.height()).clamp(0.0, 1.0),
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
        ui.painter().line_segment(
            [Pos2::new(wx, view_rect.top()), Pos2::new(wx, view_rect.bottom())],
            Stroke::new(2.0_f32, theme::GOLD),
        );
        if resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                if (p.x - wx).abs() < 18.0 {
                    state.overlays.ab_wipe_pos = to_norm(p)[0];
                    state.dirty_preview = true;
                }
            }
        }
    }

    // Tool-specific gizmos on selected clip.
    if let Some(cid) = state.selected_clips.first().copied() {
        let playhead = state.playhead;
        let tool = state.canvas_tool;
        match tool {
            CanvasTool::Transform => {
                if resp.dragged() {
                    let d = resp.drag_delta();
                    if let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) {
                        let fw = 1920.0 / view_rect.width().max(1.0);
                        clip.transform.position_x.base += d.x * fw;
                        clip.transform.position_y.base += d.y * fw;
                        state.dirty_preview = true;
                    }
                }
                if let Some(clip) = state.project.active_timeline().find_clip(cid) {
                    let lt = playhead - clip.start;
                    let ax = clip.transform.anchor_x.eval(lt);
                    let ay = clip.transform.anchor_y.eval(lt);
                    let ap = from_norm([ax, ay]);
                    ui.painter().circle_stroke(ap, 6.0, Stroke::new(1.5_f32, theme::ACCENT));
                    ui.painter().rect_stroke(view_rect.shrink(4.0), CornerRadius::ZERO, Stroke::new(1.0_f32, theme::ACCENT.linear_multiply(0.5)), StrokeKind::Inside);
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
                    ui.painter().circle_stroke(ap, 9.0, Stroke::new(2.0_f32, theme::GOLD));
                    ui.painter().line_segment([ap + Vec2::new(-14.0, 0.0), ap + Vec2::new(14.0, 0.0)], Stroke::new(1.5_f32, theme::GOLD));
                    ui.painter().line_segment([ap + Vec2::new(0.0, -14.0), ap + Vec2::new(0.0, 14.0)], Stroke::new(1.5_f32, theme::GOLD));
                }
            }
            CanvasTool::CornerPin => {
                if let Some(clip) = state.project.active_timeline().find_clip(cid) {
                    let corners = clip.transform.corner_pin;
                    for i in 0..4 {
                        let p0 = from_norm(corners[i]);
                        let p1 = from_norm(corners[(i + 1) % 4]);
                        ui.painter().line_segment([p0, p1], Stroke::new(1.5_f32, theme::PURPLE));
                        ui.painter().circle_filled(p0, 6.0, theme::PURPLE);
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

                            // Click adds a new Bezier vertex (or closes path when clicking first vertex).
                            if resp.clicked() {
                                if let Some(p) = resp.interact_pointer_pos() {
                                    let n = to_norm(p);
                                    verts.push(BezierVertex::corner(n[0], n[1]));
                                    state.dirty_preview = true;
                                }
                            }
                            // Drag adjusts the last vertex's smooth symmetrical handles (Alt breaks handles).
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

                            // Paint Bezier curve preview & vertex handles.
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
                                    let pts = (0..=16)
                                        .map(|s| {
                                            let t = s as f32 / 16.0;
                                            let u = 1.0 - t;
                                            let c1 = [a.pos[0] + a.handle_out[0], a.pos[1] + a.handle_out[1]];
                                            let c2 = [b.pos[0] + b.handle_in[0], b.pos[1] + b.handle_in[1]];
                                            let x = u*u*u*a.pos[0] + 3.0*u*u*t*c1[0] + 3.0*u*t*t*c2[0] + t*t*t*b.pos[0];
                                            let y = u*u*u*a.pos[1] + 3.0*u*u*t*c1[1] + 3.0*u*t*t*c2[1] + t*t*t*b.pos[1];
                                            from_norm([x, y])
                                        })
                                        .collect::<Vec<_>>();
                                    ui.painter().add(egui::Shape::line(pts, Stroke::new(2.0_f32, stroke_col)));
                                }
                            }
                            for v in verts.iter() {
                                let vp = from_norm(v.pos);
                                let hi = from_norm([v.pos[0] + v.handle_in[0], v.pos[1] + v.handle_in[1]]);
                                let ho = from_norm([v.pos[0] + v.handle_out[0], v.pos[1] + v.handle_out[1]]);
                                if v.handle_in != [0.0, 0.0] {
                                    ui.painter().line_segment([vp, hi], Stroke::new(1.0_f32, theme::ACCENT));
                                    ui.painter().circle_filled(hi, 3.0, theme::ACCENT);
                                }
                                if v.handle_out != [0.0, 0.0] {
                                    ui.painter().line_segment([vp, ho], Stroke::new(1.0_f32, theme::ACCENT));
                                    ui.painter().circle_filled(ho, 3.0, theme::ACCENT);
                                }
                                ui.painter().circle_filled(vp, 4.5, Color32::WHITE);
                                ui.painter().circle_stroke(vp, 4.5, Stroke::new(1.5_f32, stroke_col));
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
                        ui.painter().rect_stroke(box_r, CornerRadius::same(2), Stroke::new(1.5_f32, theme::GREEN), StrokeKind::Outside);
                        ui.painter().circle_filled(p, 3.0, theme::GREEN);
                    }
                }
            }
        }
    }

    // Slim 32px Transport Bar
    egui::Frame::new()
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let fps = state.project.active_timeline().fps;
                ui.label(
                    egui::RichText::new(state.playhead.format_timecode(fps))
                        .monospace()
                        .size(13.0)
                        .color(theme::ACCENT)
                        .strong(),
                );
                ui.separator();

                let f_dur = fps.frame_duration();
                if ui.button("|<").clicked() {
                    state.playhead = TimeUs::ZERO;
                    state.audio_engine.seek(TimeUs::ZERO);
                    state.dirty_preview = true;
                }
                if ui.button("<").clicked() {
                    state.playhead = state.playhead.saturating_sub(f_dur);
                    state.audio_engine.seek(state.playhead);
                    state.dirty_preview = true;
                }
                let playing = state.audio_engine.is_playing();
                if theme::pill_button(ui, if playing { "Pause" } else { "Play" }, playing).clicked() {
                    state.audio_engine.set_shuttle_rate(1.0);
                    state.audio_engine.seek(state.playhead);
                    state.audio_engine.set_playing(!playing);
                }
                if ui.button(">").clicked() {
                    state.playhead = state.playhead + f_dur;
                    state.audio_engine.seek(state.playhead);
                    state.dirty_preview = true;
                }
                if ui.button("In").on_hover_text("Mark In (I)").clicked() {
                    state.project.active_timeline_mut().mark_in = Some(state.playhead);
                }
                if ui.button("Out").on_hover_text("Mark Out (O)").clicked() {
                    state.project.active_timeline_mut().mark_out = Some(state.playhead);
                }
                if theme::pill_button(ui, "Loop", state.loop_playback).clicked() {
                    state.loop_playback = !state.loop_playback;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Grab PNG").on_hover_text("Export current frame as PNG thumbnail").clicked() {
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
                        egui::RichText::new(format!("/ {}", dur.format_timecode(fps)))
                            .monospace()
                            .size(11.0)
                            .color(theme::TEXT_MUTED),
                    );
                });
            });
        });
}
