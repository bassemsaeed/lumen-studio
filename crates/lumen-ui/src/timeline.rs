use crate::state::{AppState, BottomPanelTab, TimelineTool};
use crate::theme;
use egui::{Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use lumen_model::{ClipContent, MarkerKind, TimeUs, TrackKind};

const HEADER_W: f32 = 138.0;
const RULER_H: f32 = 24.0;

pub fn show_timeline_panel(ui: &mut egui::Ui, state: &mut AppState) {
    // Mini Toolbar above timeline / graph editor
    egui::Frame::new()
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if theme::pill_button(ui, "Timeline", state.bottom_tab == BottomPanelTab::Timeline).clicked() {
                    state.bottom_tab = BottomPanelTab::Timeline;
                }
                if theme::pill_button(ui, "Curve Graph", state.bottom_tab == BottomPanelTab::GraphEditor).clicked() {
                    state.bottom_tab = BottomPanelTab::GraphEditor;
                }
                ui.separator();
                if theme::pill_button(ui, "Select (V)", state.timeline_tool == TimelineTool::Select).clicked() {
                    state.timeline_tool = TimelineTool::Select;
                }
                if theme::pill_button(ui, "Razor (C)", state.timeline_tool == TimelineTool::Razor).clicked() {
                    state.timeline_tool = TimelineTool::Razor;
                }
                if theme::pill_button(ui, "Slip", state.timeline_tool == TimelineTool::Slip).clicked() {
                    state.timeline_tool = TimelineTool::Slip;
                }
                ui.separator();
                if ui.small_button("Split").clicked() {
                    state.split_at_playhead();
                }
                if ui.small_button("Ripple Del").clicked() {
                    state.delete_selected(true);
                }
                if theme::pill_button(ui, "Snap", state.snap_enabled).clicked() {
                    state.snap_enabled = !state.snap_enabled;
                }
                if ui.small_button("+V").on_hover_text("Add Video Track").clicked() {
                    let n = state.project.active_timeline().tracks.len() + 1;
                    state.project.active_timeline_mut().add_track(format!("V{n}"), TrackKind::Video);
                }
                if ui.small_button("+A").on_hover_text("Add Audio Track").clicked() {
                    let n = state.project.active_timeline().tracks.len() + 1;
                    state.project.active_timeline_mut().add_track(format!("A{n}"), TrackKind::Audio);
                }
                if ui.small_button("Compound").clicked() && !state.selected_clips.is_empty() {
                    let ids = state.selected_clips.clone();
                    state.record_undo("Create Compound Clip");
                    if let Some(cid) = state.project.active_timeline_mut().create_compound_clip(&ids, "Compound Clip") {
                        state.selected_clips = vec![cid];
                        state.toast("Grouped into Compound Clip");
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::Slider::new(&mut state.timeline_zoom_px_per_sec, 20.0..=400.0).show_value(false));
                    ui.label(egui::RichText::new("Zoom").size(11.0).color(theme::TEXT_MUTED));
                });
            });
        });

    if state.bottom_tab == BottomPanelTab::GraphEditor {
        crate::graph_editor::show_graph_editor(ui, state);
        return;
    }

    let zoom = state.timeline_zoom_px_per_sec;
    let avail = ui.available_size();
    let total_tracks_h: f32 = state.project.active_timeline().tracks.iter().map(|t| t.height_px + 2.0).sum();
    let canvas_h = (avail.y).max(total_tracks_h + RULER_H + 8.0).min(avail.y.max(120.0));

    let scroll = state.timeline_scroll_secs;
    let t_to_x = |left: f32, t: TimeUs| -> f32 {
        left + HEADER_W + ((t.as_secs_f64() as f32) - scroll) * zoom
    };
    let x_to_t = |left: f32, x: f32| -> TimeUs {
        let secs = ((x - left - HEADER_W) / zoom + scroll).max(0.0);
        TimeUs::from_secs_f64(secs as f64)
    };

    let (full_rect, _) = ui.allocate_exact_size(Vec2::new(avail.x, canvas_h), Sense::hover());
    ui.painter().rect_filled(full_rect, CornerRadius::ZERO, theme::BG_APP);

    // Ruler interaction (click/drag scrubs playhead!)
    let ruler_rect = Rect::from_min_size(
        Pos2::new(full_rect.left() + HEADER_W, full_rect.top()),
        Vec2::new((full_rect.width() - HEADER_W).max(40.0), RULER_H),
    );
    ui.painter().rect_filled(ruler_rect, CornerRadius::ZERO, theme::BG_PANEL);
    let ruler_resp = ui.interact(ruler_rect, ui.id().with("tl_ruler"), Sense::click_and_drag());
    if ruler_resp.clicked() || ruler_resp.dragged() {
        if let Some(p) = ruler_resp.interact_pointer_pos() {
            let new_t = x_to_t(full_rect.left(), p.x);
            state.playhead = new_t;
            state.audio_engine.seek(new_t);
            state.dirty_preview = true;
        }
    }

    // Draw ruler ticks & timecode labels.
    let step_secs = if zoom >= 180.0 { 0.5 } else if zoom >= 80.0 { 1.0 } else if zoom >= 35.0 { 2.0 } else { 5.0 };
    let vis_secs = (ruler_rect.width() / zoom) + step_secs;
    let first_tick = (scroll / step_secs).floor() * step_secs;
    let mut s = first_tick.max(0.0);
    while s <= scroll + vis_secs {
        let x = full_rect.left() + HEADER_W + (s - scroll) * zoom;
        if x >= ruler_rect.left() && x <= ruler_rect.right() {
            ui.painter().line_segment(
                [Pos2::new(x, ruler_rect.bottom() - 8.0), Pos2::new(x, ruler_rect.bottom())],
                Stroke::new(1.0_f32, theme::BORDER_STRONG),
            );
            let lbl = format!("{s:.1}s");
            ui.painter().text(
                Pos2::new(x + 3.0, ruler_rect.top() + 3.0),
                egui::Align2::LEFT_TOP,
                lbl,
                egui::FontId::proportional(10.0),
                theme::TEXT_MUTED,
            );
        }
        s += step_secs;
    }

    // Draw Markers & Beat Markers on ruler.
    for m in &state.project.active_timeline().markers {
        let x = t_to_x(full_rect.left(), m.time);
        if x >= ruler_rect.left() && x <= ruler_rect.right() {
            let col = if m.kind == MarkerKind::Beat {
                Color32::from_rgb(56, 189, 248)
            } else {
                theme::GOLD
            };
            ui.painter().line_segment(
                [Pos2::new(x, ruler_rect.top()), Pos2::new(x, full_rect.bottom())],
                Stroke::new(1.0_f32, col.linear_multiply(0.35)),
            );
            ui.painter().circle_filled(Pos2::new(x, ruler_rect.bottom() - 4.0), 3.5, col);
        }
    }

    // Render Track Rows & Clips.
    let mut y = full_rect.top() + RULER_H + 2.0;
    let mut clicked_clip: Option<(uuid::Uuid, bool)> = None;
    let mut razor_target: Option<(uuid::Uuid, TimeUs)> = None;
    let mut drag_move: Option<(uuid::Uuid, f32)> = None;
    let mut toggle_mute: Option<uuid::Uuid> = None;
    let mut toggle_vis: Option<uuid::Uuid> = None;

    let tl_tracks = state.project.active_timeline().tracks.clone();
    for track in &tl_tracks {
        if y > full_rect.bottom() {
            break;
        }
        let row_h = track.height_px;
        let hdr_rect = Rect::from_min_size(Pos2::new(full_rect.left(), y), Vec2::new(HEADER_W, row_h));
        let lane_rect = Rect::from_min_size(
            Pos2::new(full_rect.left() + HEADER_W, y),
            Vec2::new((full_rect.width() - HEADER_W).max(40.0), row_h),
        );

        ui.painter().rect_filled(hdr_rect, CornerRadius::ZERO, theme::BG_SURFACE);
        ui.painter().rect_stroke(hdr_rect, CornerRadius::ZERO, Stroke::new(1.0_f32, theme::BORDER), StrokeKind::Inside);
        ui.painter().rect_filled(lane_rect, CornerRadius::ZERO, theme::BG_APP);
        ui.painter().rect_stroke(lane_rect, CornerRadius::ZERO, Stroke::new(1.0_f32, theme::BORDER.linear_multiply(0.6)), StrokeKind::Inside);

        // Track Header label & Mute / Eye mini buttons.
        ui.painter().text(
            Pos2::new(hdr_rect.left() + 8.0, hdr_rect.top() + 8.0),
            egui::Align2::LEFT_TOP,
            &track.name,
            egui::FontId::proportional(11.0),
            theme::TEXT_PRIMARY,
        );
        let btn_y = hdr_rect.bottom() - 20.0;
        let mute_rect = Rect::from_min_size(Pos2::new(hdr_rect.left() + 8.0, btn_y), Vec2::new(22.0, 15.0));
        let mute_r = ui.interact(mute_rect, ui.id().with(("mute", track.id)), Sense::click());
        ui.painter().rect_filled(mute_rect, CornerRadius::same(3), if track.muted { theme::RED } else { theme::BG_ELEVATED });
        ui.painter().text(mute_rect.center(), egui::Align2::CENTER_CENTER, "M", egui::FontId::proportional(9.5), Color32::WHITE);
        if mute_r.clicked() {
            toggle_mute = Some(track.id);
        }

        let vis_rect = Rect::from_min_size(Pos2::new(hdr_rect.left() + 34.0, btn_y), Vec2::new(22.0, 15.0));
        let vis_r = ui.interact(vis_rect, ui.id().with(("vis", track.id)), Sense::click());
        ui.painter().rect_filled(vis_rect, CornerRadius::same(3), if track.visible { theme::GREEN.linear_multiply(0.6) } else { theme::BG_ELEVATED });
        ui.painter().text(vis_rect.center(), egui::Align2::CENTER_CENTER, "V", egui::FontId::proportional(9.5), Color32::WHITE);
        if vis_r.clicked() {
            toggle_vis = Some(track.id);
        }

        // Draw Clips inside lane.
        for clip in &track.clips {
            let x0 = t_to_x(full_rect.left(), clip.start);
            let x1 = t_to_x(full_rect.left(), clip.end());
            if x1 < lane_rect.left() || x0 > lane_rect.right() {
                continue;
            }
            let cx0 = x0.max(lane_rect.left());
            let cx1 = x1.min(lane_rect.right());
            let clip_rect = Rect::from_min_max(
                Pos2::new(cx0, lane_rect.top() + 3.0),
                Pos2::new(cx1.max(cx0 + 4.0), lane_rect.bottom() - 3.0),
            );
            let selected = state.selected_clips.contains(&clip.id);
            let base_col = theme::to_egui_color(clip.color_label);
            let fill = Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), if selected { 215 } else { 155 });

            ui.painter().rect_filled(clip_rect, CornerRadius::same(5), fill);
            ui.painter().rect_stroke(
                clip_rect,
                CornerRadius::same(5),
                Stroke::new(if selected { 2.0_f32 } else { 1.0_f32 }, if selected { theme::GOLD } else { base_col }),
                StrokeKind::Inside,
            );

            // Render Audio Waveform inside audio/video clips.
            if let ClipContent::Media { asset_id, source_in } = clip.content {
                if let Some(wf) = state.waveforms.get(&asset_id) {
                    let mid_y = clip_rect.center().y + 4.0;
                    let amp_h = clip_rect.height() * 0.34;
                    let cols = (clip_rect.width() / 2.5).ceil() as usize;
                    for ci in 0..cols.min(240) {
                        let px = clip_rect.left() + ci as f32 * 2.5;
                        let frac = ((px - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
                        let t0 = source_in.as_secs_f64() as f32 + frac * clip.duration.as_secs_f64() as f32;
                        let (mn, mx) = wf.peak_in_range(t0, t0 + 0.03);
                        let y_top = mid_y - mx.abs().min(1.0) * amp_h;
                        let y_bot = mid_y + mn.abs().min(1.0) * amp_h;
                        ui.painter().line_segment(
                            [Pos2::new(px, y_top), Pos2::new(px, y_bot)],
                            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 110)),
                        );
                    }
                }
            }

            // Keyframe diamond indicators along bottom edge of clip.
            for kf in &clip.transform.position_x.keyframes {
                let kx = t_to_x(full_rect.left(), clip.start + kf.time);
                if kx >= clip_rect.left() && kx <= clip_rect.right() {
                    let ky = clip_rect.bottom() - 7.0;
                    let pts = vec![
                        Pos2::new(kx, ky - 4.0),
                        Pos2::new(kx + 4.0, ky),
                        Pos2::new(kx, ky + 4.0),
                        Pos2::new(kx - 4.0, ky),
                    ];
                    ui.painter().add(egui::Shape::convex_polygon(pts, theme::GOLD, Stroke::NONE));
                }
            }

            ui.painter().text(
                Pos2::new(clip_rect.left() + 6.0, clip_rect.top() + 4.0),
                egui::Align2::LEFT_TOP,
                &clip.name,
                egui::FontId::proportional(10.5),
                Color32::WHITE,
            );

            let c_resp = ui.interact(clip_rect, ui.id().with(("clip", clip.id)), Sense::click_and_drag());
            if c_resp.clicked() {
                if state.timeline_tool == TimelineTool::Razor {
                    if let Some(p) = c_resp.interact_pointer_pos() {
                        razor_target = Some((clip.id, x_to_t(full_rect.left(), p.x)));
                    }
                } else {
                    let shift = ui.input(|i| i.modifiers.shift);
                    clicked_clip = Some((clip.id, shift));
                }
            }
            if c_resp.dragged() && state.timeline_tool == TimelineTool::Select {
                drag_move = Some((clip.id, c_resp.drag_delta().x));
            }
        }

        y += row_h + 2.0;
    }

    // Draw Transition bowties.
    for tr in &state.project.active_timeline().transitions {
        let tx = t_to_x(full_rect.left(), tr.start + TimeUs(tr.duration.0 / 2));
        if tx >= ruler_rect.left() && tx <= ruler_rect.right() {
            let b_rect = Rect::from_center_size(Pos2::new(tx, full_rect.top() + RULER_H + 18.0), Vec2::new(24.0, 12.0));
            ui.painter().rect_filled(b_rect, CornerRadius::same(3), theme::PURPLE);
            ui.painter().text(b_rect.center(), egui::Align2::CENTER_CENTER, "T", egui::FontId::proportional(9.0), Color32::WHITE);
        }
    }

    // Playhead vertical line & handle cap.
    let ph_x = t_to_x(full_rect.left(), state.playhead);
    if ph_x >= ruler_rect.left() && ph_x <= ruler_rect.right() {
        ui.painter().line_segment(
            [Pos2::new(ph_x, ruler_rect.top()), Pos2::new(ph_x, full_rect.bottom())],
            Stroke::new(2.0_f32, theme::RED),
        );
        let cap = vec![
            Pos2::new(ph_x - 6.0, ruler_rect.top()),
            Pos2::new(ph_x + 6.0, ruler_rect.top()),
            Pos2::new(ph_x + 6.0, ruler_rect.top() + 10.0),
            Pos2::new(ph_x, ruler_rect.top() + 17.0),
            Pos2::new(ph_x - 6.0, ruler_rect.top() + 10.0),
        ];
        ui.painter().add(egui::Shape::convex_polygon(cap, theme::RED, Stroke::NONE));
    }

    // Horizontal wheel scrolling.
    if ui.rect_contains_pointer(full_rect) {
        let scroll_delta = ui.input(|i| i.smooth_scroll_delta);
        if scroll_delta.x.abs() > 0.1 {
            state.timeline_scroll_secs = (state.timeline_scroll_secs - scroll_delta.x / zoom).max(0.0);
        }
    }

    // Apply deferred mutations cleanly.
    if let Some(tid) = toggle_mute {
        if let Some(t) = state.project.active_timeline_mut().find_track_mut(tid) {
            t.muted = !t.muted;
        }
    }
    if let Some(tid) = toggle_vis {
        if let Some(t) = state.project.active_timeline_mut().find_track_mut(tid) {
            t.visible = !t.visible;
            state.dirty_preview = true;
        }
    }
    if let Some((cid, shift)) = clicked_clip {
        if shift {
            if let Some(pos) = state.selected_clips.iter().position(|x| *x == cid) {
                state.selected_clips.remove(pos);
            } else {
                state.selected_clips.push(cid);
            }
        } else {
            state.selected_clips = vec![cid];
        }
    }
    if let Some((cid, at_t)) = razor_target {
        state.record_undo("Razor Split");
        state.project.active_timeline_mut().split_clip(cid, at_t);
        state.audio_engine.sync_project(&state.project);
    }
    if let Some((cid, dx_px)) = drag_move {
        let dt_us = (dx_px as f64 / zoom as f64 * 1_000_000.0).round() as i64;
        if let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) {
            clip.start = TimeUs((clip.start.0 + dt_us).max(0));
            state.dirty_preview = true;
        }
    }
}
