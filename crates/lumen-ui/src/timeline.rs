use crate::state::{AppState, BottomPanelTab, TimelineDrag, TimelineTool};
use crate::theme;
use crate::widgets::{self, Icon};
use egui::{Align2, Color32, CornerRadius, CursorIcon, FontId, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use lumen_model::{ClipContent, MarkerKind, TimeUs, Track, TrackKind, Transition, TransitionKind};
use uuid::Uuid;

const HEADER_W: f32 = 166.0;
const RULER_H: f32 = 26.0;
const SCROLLBAR_W: f32 = 8.0;
const SCROLLBAR_H: f32 = 8.0;
const DIVIDER_H: f32 = 18.0;

#[derive(Clone)]
struct DisplayRow {
    y_top: f32,
    height: f32,
    is_divider: bool,
    track_idx: usize,
    track: Option<Track>,
}

fn track_accent(kind: TrackKind) -> Color32 {
    match kind {
        TrackKind::Video => theme::ACCENT,
        TrackKind::Text => theme::PURPLE,
        TrackKind::Shape => theme::GOLD,
        TrackKind::Caption => theme::TEAL,
        TrackKind::Audio => theme::GREEN,
        TrackKind::Adjustment => Color32::from_rgb(236, 72, 153),
        TrackKind::Camera | TrackKind::Null => theme::RED,
    }
}

pub fn show_timeline_panel(ui: &mut egui::Ui, state: &mut AppState) {
    // Slim polished timeline toolbar
    egui::Frame::new()
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let mut tab = state.bottom_tab;
                if widgets::segmented_tabs(
                    ui,
                    "bt_tabs",
                    &mut tab,
                    &[
                        (BottomPanelTab::Timeline, "Timeline"),
                        (BottomPanelTab::GraphEditor, "Curves"),
                    ],
                ) {
                    state.bottom_tab = tab;
                }

                ui.separator();
                if widgets::icon_button(ui, "tl_sel", Icon::Select, 24.0, state.timeline_tool == TimelineTool::Select, "Select & Move (V)").clicked() {
                    state.timeline_tool = TimelineTool::Select;
                }
                if widgets::icon_button(ui, "tl_raz", Icon::Razor, 24.0, state.timeline_tool == TimelineTool::Razor, "Razor Split (C)").clicked() {
                    state.timeline_tool = TimelineTool::Razor;
                }
                if widgets::icon_button(ui, "tl_slp", Icon::Slip, 24.0, state.timeline_tool == TimelineTool::Slip, "Slip Tool").clicked() {
                    state.timeline_tool = TimelineTool::Slip;
                }
                if widgets::icon_button(ui, "tl_spl", Icon::Split, 24.0, false, "Split at Playhead (S)").clicked() {
                    state.split_at_playhead();
                }
                if widgets::icon_button(ui, "tl_del", Icon::Trash, 24.0, false, "Ripple Delete Selected (Shift+Del)").clicked() {
                    state.delete_selected(true);
                }
                if widgets::icon_button(ui, "tl_snp", Icon::Magnet, 24.0, state.snap_enabled, "Toggle Magnetic Snap").clicked() {
                    state.snap_enabled = !state.snap_enabled;
                }

                ui.separator();
                egui::ComboBox::from_id_salt("add_track_dd")
                    .width(78.0)
                    .selected_text("+ Track")
                    .show_ui(ui, |ui| {
                        if ui.button("Video Layer").clicked() {
                            let n = state.project.active_timeline().tracks.iter().filter(|t| t.kind == TrackKind::Video).count() + 1;
                            let id = state.project.active_timeline_mut().find_free_track_or_create(TrackKind::Video, TimeUs(i64::MAX / 2), TimeUs(1));
                            if let Some(tr) = state.project.active_timeline_mut().find_track_mut(id) {
                                tr.name = format!("V{n} Layer");
                            }
                            state.toast(format!("Added video track V{n}"));
                        }
                        if ui.button("Text Layer").clicked() {
                            let n = state.project.active_timeline().tracks.iter().filter(|t| t.kind == TrackKind::Text).count() + 1;
                            let id = state.project.active_timeline_mut().add_track(format!("T{n} Text"), TrackKind::Text);
                            let idx = state.project.active_timeline().tracks.iter().position(|t| t.id == id);
                            let first_audio = state.project.active_timeline().tracks.iter().position(|t| t.kind == TrackKind::Audio);
                            if let (Some(i), Some(a)) = (idx, first_audio) {
                                if i > a {
                                    let tr = state.project.active_timeline_mut().tracks.remove(i);
                                    state.project.active_timeline_mut().tracks.insert(a, tr);
                                }
                            }
                        }
                        if ui.button("Audio Track").clicked() {
                            let n = state.project.active_timeline().tracks.iter().filter(|t| t.kind == TrackKind::Audio).count() + 1;
                            state.project.active_timeline_mut().add_track(format!("A{n} Audio"), TrackKind::Audio);
                        }
                        if ui.button("Adjustment Layer").clicked() {
                            state.project.active_timeline_mut().add_track("Adj Layer", TrackKind::Adjustment);
                        }
                    });

                if !state.selected_clips.is_empty() {
                    if ui.small_button("Duplicate").clicked() {
                        state.duplicate_selected();
                    }
                    if ui.small_button("Compound").clicked() {
                        let ids = state.selected_clips.clone();
                        state.record_undo("Create Compound Clip");
                        if let Some(cid) = state.project.active_timeline_mut().create_compound_clip(&ids, "Compound Clip") {
                            state.selected_clips = vec![cid];
                            state.toast("Grouped into Compound Clip");
                        }
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::Slider::new(&mut state.timeline_zoom_px_per_sec, 20.0..=360.0).show_value(false));
                    ui.label(
                        egui::RichText::new(format!("{:.0}%", state.timeline_zoom_px_per_sec / 110.0 * 100.0))
                            .monospace()
                            .size(10.0)
                            .color(theme::TEXT_MUTED),
                    );
                });
            });
        });

    if state.bottom_tab == BottomPanelTab::GraphEditor {
        crate::graph_editor::show_graph_editor(ui, state);
        return;
    }

    // Build Pro NLE display order: Visual tracks TOP-DOWN (highest layer first), then AUDIO divider, then Audio tracks.
    let tracks_snapshot = state.project.active_timeline().tracks.clone();
    let mut rows: Vec<DisplayRow> = Vec::new();
    let mut cur_y = 0.0_f32;
    let mut visual_indices: Vec<usize> = tracks_snapshot
        .iter()
        .enumerate()
        .filter(|(_, t)| t.kind != TrackKind::Audio)
        .map(|(i, _)| i)
        .collect();
    visual_indices.reverse();
    let audio_indices: Vec<usize> = tracks_snapshot
        .iter()
        .enumerate()
        .filter(|(_, t)| t.kind == TrackKind::Audio)
        .map(|(i, _)| i)
        .collect();

    for idx in visual_indices {
        let tr = tracks_snapshot[idx].clone();
        let h = tr.height_px;
        rows.push(DisplayRow { y_top: cur_y, height: h, is_divider: false, track_idx: idx, track: Some(tr) });
        cur_y += h + 2.0;
    }
    if !audio_indices.is_empty() {
        rows.push(DisplayRow { y_top: cur_y, height: DIVIDER_H, is_divider: true, track_idx: 0, track: None });
        cur_y += DIVIDER_H + 2.0;
        for idx in audio_indices {
            let tr = tracks_snapshot[idx].clone();
            let h = tr.height_px;
            rows.push(DisplayRow { y_top: cur_y, height: h, is_divider: false, track_idx: idx, track: Some(tr) });
            cur_y += h + 2.0;
        }
    }
    let total_content_h = cur_y + 24.0;

    // Reserve full timeline area.
    let avail = ui.available_size();
    let (full_rect, _) = ui.allocate_exact_size(Vec2::new(avail.x.max(200.0), avail.y.max(96.0)), Sense::hover());
    ui.painter().rect_filled(full_rect, CornerRadius::ZERO, theme::BG_APP);

    let view_w = (full_rect.width() - HEADER_W - SCROLLBAR_W).max(80.0);
    let view_h = (full_rect.height() - RULER_H - SCROLLBAR_H).max(40.0);

    let corner_rect = Rect::from_min_size(full_rect.min, Vec2::new(HEADER_W, RULER_H));
    let ruler_rect = Rect::from_min_size(Pos2::new(full_rect.left() + HEADER_W, full_rect.top()), Vec2::new(view_w, RULER_H));
    let headers_rect = Rect::from_min_size(Pos2::new(full_rect.left(), full_rect.top() + RULER_H), Vec2::new(HEADER_W, view_h));
    let lanes_rect = Rect::from_min_size(Pos2::new(full_rect.left() + HEADER_W, full_rect.top() + RULER_H), Vec2::new(view_w, view_h));
    let vscroll_rect = Rect::from_min_size(Pos2::new(lanes_rect.right(), lanes_rect.top()), Vec2::new(SCROLLBAR_W, view_h));
    let hscroll_rect = Rect::from_min_size(Pos2::new(lanes_rect.left(), lanes_rect.bottom()), Vec2::new(view_w, SCROLLBAR_H));

    let max_scroll_y = (total_content_h - view_h).max(0.0);
    state.timeline_scroll_y = state.timeline_scroll_y.clamp(0.0, max_scroll_y);

    // Wheel scrolling: plain = VERTICAL tracks, Shift/X = HORIZONTAL, Ctrl = CURSOR-CENTERED ZOOM!
    let pointer_pos = ui.input(|i| i.pointer.hover_pos());
    if ui.rect_contains_pointer(full_rect) {
        let (scroll_delta, mods) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers));
        if mods.ctrl || mods.command {
            if scroll_delta.y.abs() > 0.1 {
                let old_zoom = state.timeline_zoom_px_per_sec;
                let factor = (1.0 + scroll_delta.y * 0.003).clamp(0.7, 1.4);
                let new_zoom = (old_zoom * factor).clamp(20.0, 360.0);
                if let Some(pp) = pointer_pos {
                    let rel_x = (pp.x - lanes_rect.left()).max(0.0);
                    let anchor_sec = state.timeline_scroll_secs + rel_x / old_zoom;
                    state.timeline_zoom_px_per_sec = new_zoom;
                    state.timeline_scroll_secs = (anchor_sec - rel_x / new_zoom).max(0.0);
                } else {
                    state.timeline_zoom_px_per_sec = new_zoom;
                }
            }
        } else if mods.shift {
            state.timeline_scroll_secs = (state.timeline_scroll_secs - (scroll_delta.y + scroll_delta.x) / state.timeline_zoom_px_per_sec).max(0.0);
        } else {
            if scroll_delta.y.abs() > 0.1 {
                state.timeline_scroll_y = (state.timeline_scroll_y - scroll_delta.y).clamp(0.0, max_scroll_y);
            }
            if scroll_delta.x.abs() > 0.1 {
                state.timeline_scroll_secs = (state.timeline_scroll_secs - scroll_delta.x / state.timeline_zoom_px_per_sec).max(0.0);
            }
        }
    }

    let zoom = state.timeline_zoom_px_per_sec;
    let scroll_x = state.timeline_scroll_secs;
    let scroll_y = state.timeline_scroll_y;
    let total_dur_secs = (state.project.active_timeline().duration().as_secs_f64() as f32).max(12.0) + 10.0;

    let t_to_x = |t: TimeUs| -> f32 {
        lanes_rect.left() + ((t.as_secs_f64() as f32) - scroll_x) * zoom
    };
    let x_to_t = |x: f32| -> TimeUs {
        let secs = ((x - lanes_rect.left()) / zoom + scroll_x).max(0.0);
        TimeUs::from_secs_f64(secs as f64)
    };

    // Header corner badge
    ui.painter().rect_filled(corner_rect, CornerRadius::ZERO, theme::BG_PANEL);
    ui.painter().rect_stroke(corner_rect, CornerRadius::ZERO, Stroke::new(1.0_f32, theme::BORDER), StrokeKind::Inside);
    ui.painter().text(
        Pos2::new(corner_rect.left() + 10.0, corner_rect.center().y),
        Align2::LEFT_CENTER,
        "TRACKS  (Top = Front)",
        FontId::proportional(9.5),
        theme::TEXT_MUTED,
    );

    // ---- Sticky Top Timecode Ruler ----
    ui.painter().rect_filled(ruler_rect, CornerRadius::ZERO, theme::BG_PANEL);
    ui.painter().line_segment([ruler_rect.left_bottom(), ruler_rect.right_bottom()], Stroke::new(1.0_f32, theme::BORDER_STRONG));
    let ruler_p = ui.painter().with_clip_rect(ruler_rect);

    // Highlight Mark In / Out range on ruler
    let tl_ref = state.project.active_timeline();
    if let (Some(mi), Some(mo)) = (tl_ref.mark_in, tl_ref.mark_out) {
        if mo > mi {
            let rx0 = t_to_x(mi).max(ruler_rect.left());
            let rx1 = t_to_x(mo).min(ruler_rect.right());
            ruler_p.rect_filled(
                Rect::from_min_max(Pos2::new(rx0, ruler_rect.top()), Pos2::new(rx1, ruler_rect.bottom())),
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(59, 130, 246, 48),
            );
        }
    }

    let major_step = if zoom >= 180.0 { 0.5 } else if zoom >= 75.0 { 1.0 } else if zoom >= 35.0 { 2.0 } else { 5.0 };
    let minor_step = major_step * 0.25;
    let vis_secs = (view_w / zoom) + major_step;
    let mut s = ((scroll_x / major_step).floor() * major_step).max(0.0);
    while s <= scroll_x + vis_secs {
        let mx = lanes_rect.left() + (s - scroll_x) * zoom;
        if mx >= ruler_rect.left() - 2.0 && mx <= ruler_rect.right() + 2.0 {
            ruler_p.line_segment(
                [Pos2::new(mx, ruler_rect.bottom() - 10.0), Pos2::new(mx, ruler_rect.bottom())],
                Stroke::new(1.0_f32, theme::BORDER_STRONG),
            );
            let secs_i = s.floor() as u32;
            let mins = secs_i / 60;
            let rem = secs_i % 60;
            let lbl = if major_step < 1.0 {
                format!("{mins:02}:{rem:02}.{}", ((s.fract() * 10.0).round() as u32))
            } else {
                format!("{mins:02}:{rem:02}")
            };
            ruler_p.text(Pos2::new(mx + 4.0, ruler_rect.top() + 3.0), Align2::LEFT_TOP, lbl, FontId::monospace(9.5), theme::TEXT_SECONDARY);
        }
        // Subtle minor ticks
        for k in 1..4 {
            let tx = lanes_rect.left() + (s + minor_step * k as f32 - scroll_x) * zoom;
            if tx >= ruler_rect.left() && tx <= ruler_rect.right() {
                ruler_p.line_segment(
                    [Pos2::new(tx, ruler_rect.bottom() - 4.0), Pos2::new(tx, ruler_rect.bottom())],
                    Stroke::new(1.0_f32, theme::BORDER),
                );
            }
        }
        s += major_step;
    }

    let ruler_resp = ui.interact(ruler_rect, ui.id().with("tl_ruler_scrub"), Sense::click_and_drag());
    if ruler_resp.clicked() || ruler_resp.dragged() {
        if let Some(p) = ruler_resp.interact_pointer_pos() {
            let mut new_t = x_to_t(p.x);
            if state.snap_enabled {
                let thresh = TimeUs::from_secs_f64((8.0 / zoom) as f64);
                new_t = state.project.active_timeline().snap_time(new_t, new_t, thresh, None);
            }
            state.playhead = new_t;
            state.audio_engine.seek(new_t);
            state.dirty_preview = true;
        }
    }

    // ---- Scrolled & Strictly Clipped Track Headers + Lanes ----
    let hdr_p = ui.painter().with_clip_rect(headers_rect);
    let lane_p = ui.painter().with_clip_rect(lanes_rect);

    // Subtle vertical time gridlines behind clips.
    let mut gs = ((scroll_x / major_step).floor() * major_step).max(0.0);
    while gs <= scroll_x + vis_secs {
        let gx = lanes_rect.left() + (gs - scroll_x) * zoom;
        if gx >= lanes_rect.left() && gx <= lanes_rect.right() {
            lane_p.line_segment(
                [Pos2::new(gx, lanes_rect.top()), Pos2::new(gx, lanes_rect.bottom())],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 8)),
            );
        }
        gs += major_step;
    }

    // Determine drag-hover target track (for visual highlight & cross-track stacking!).
    let moving_clip_id = match state.timeline_drag {
        Some(TimelineDrag::MoveClip { clip_id, .. }) => Some(clip_id),
        _ => None,
    };
    let hover_drop_above_top = moving_clip_id.is_some()
        && pointer_pos.map_or(false, |p| p.x >= lanes_rect.left() && p.x <= lanes_rect.right() && p.y >= ruler_rect.top() && p.y < lanes_rect.top() + 12.0);
    let hover_target_track: Option<Uuid> = if moving_clip_id.is_some() {
        pointer_pos.and_then(|p| {
            let rel_y = p.y - lanes_rect.top() + scroll_y;
            rows.iter()
                .find(|r| !r.is_divider && rel_y >= r.y_top && rel_y <= r.y_top + r.height)
                .and_then(|r| r.track.as_ref().map(|t| t.id))
        })
    } else {
        None
    };

    // Deferred actions to keep borrow checker happy.
    let mut toggle_mute: Option<Uuid> = None;
    let mut toggle_solo: Option<Uuid> = None;
    let mut toggle_vis: Option<Uuid> = None;
    let mut toggle_lock: Option<Uuid> = None;
    let mut move_track_req: Option<(Uuid, isize)> = None;
    let mut ctx_action: Option<(&'static str, Uuid)> = None;

    for row in &rows {
        let ry = lanes_rect.top() + row.y_top - scroll_y;
        if ry + row.height < lanes_rect.top() || ry > lanes_rect.bottom() {
            continue;
        }

        if row.is_divider {
            let div_h_rect = Rect::from_min_size(Pos2::new(headers_rect.left(), ry), Vec2::new(HEADER_W, row.height));
            let div_l_rect = Rect::from_min_size(Pos2::new(lanes_rect.left(), ry), Vec2::new(view_w, row.height));
            hdr_p.rect_filled(div_h_rect, CornerRadius::ZERO, theme::BG_PANEL);
            lane_p.rect_filled(div_l_rect, CornerRadius::ZERO, theme::BG_PANEL);
            hdr_p.text(Pos2::new(div_h_rect.left() + 10.0, div_h_rect.center().y), Align2::LEFT_CENTER, "AUDIO TRACKS", FontId::proportional(9.0), theme::GREEN);
            continue;
        }

        let Some(ref track) = row.track else { continue };
        let accent = track_accent(track.kind);
        let is_drop_target = hover_target_track == Some(track.id);

        let hdr_rect = Rect::from_min_size(Pos2::new(headers_rect.left(), ry), Vec2::new(HEADER_W, row.height));
        let lane_rect = Rect::from_min_size(Pos2::new(lanes_rect.left(), ry), Vec2::new(view_w, row.height));
        let hdr_vis = hdr_rect.intersect(headers_rect);
        let lane_vis = lane_rect.intersect(lanes_rect);

        // Track header surface with colored left stripe
        hdr_p.rect_filled(hdr_rect, CornerRadius::ZERO, if is_drop_target { theme::BG_ELEVATED } else { theme::BG_PANEL });
        hdr_p.rect_filled(Rect::from_min_size(hdr_rect.min, Vec2::new(3.5, row.height)), CornerRadius::ZERO, accent);
        hdr_p.line_segment([hdr_rect.left_bottom(), hdr_rect.right_bottom()], Stroke::new(1.0_f32, theme::BORDER));
        hdr_p.text(
            Pos2::new(hdr_rect.left() + 10.0, hdr_rect.top() + 6.0),
            Align2::LEFT_TOP,
            &track.name,
            FontId::proportional(11.0),
            if track.visible { theme::TEXT_PRIMARY } else { theme::TEXT_MUTED },
        );

        // Track mini controls: Eye, Mute, Solo, Lock, Reorder ↑/↓ (only interact inside clipped header rect!)
        if hdr_vis.height() > 14.0 {
            let by = hdr_rect.bottom() - 19.0;
            let mk_btn = |ui: &mut egui::Ui, x: f32, salt: &str, icon: Icon, active: bool, active_col: Color32, tip: &str| -> bool {
                let r = Rect::from_min_size(Pos2::new(x, by), Vec2::splat(16.0));
                if !headers_rect.contains(r.center()) {
                    return false;
                }
                let resp = ui.interact(r, ui.id().with((salt, track.id)), Sense::click()).on_hover_text(tip);
                if active || resp.hovered() {
                    hdr_p.rect_filled(r, CornerRadius::same(3), if active { active_col.linear_multiply(0.85) } else { theme::BG_ELEVATED });
                }
                widgets::draw_icon(&hdr_p, r.center(), 11.5, icon, if active { Color32::WHITE } else { theme::TEXT_MUTED });
                resp.clicked()
            };
            if mk_btn(ui, hdr_rect.left() + 9.0, "vis", if track.visible { Icon::Eye } else { Icon::EyeOff }, !track.visible, theme::BORDER_STRONG, "Toggle Visibility") {
                toggle_vis = Some(track.id);
            }
            if mk_btn(ui, hdr_rect.left() + 28.0, "mut", Icon::Mute, track.muted, theme::RED, "Mute Track") {
                toggle_mute = Some(track.id);
            }
            if mk_btn(ui, hdr_rect.left() + 47.0, "sol", Icon::Solo, track.solo, theme::GOLD, "Solo Track") {
                toggle_solo = Some(track.id);
            }
            if mk_btn(ui, hdr_rect.left() + 66.0, "lck", Icon::Lock, track.locked, theme::ACCENT, "Lock Track") {
                toggle_lock = Some(track.id);
            }
            // Reorder track layer up/down (note: visual stack is reversed, so moving "up" increases track index)
            let is_audio = track.kind == TrackKind::Audio;
            if mk_btn(ui, hdr_rect.right() - 40.0, "up", Icon::Up, false, theme::ACCENT, "Move Track Up") {
                move_track_req = Some((track.id, if is_audio { -1 } else { 1 }));
            }
            if mk_btn(ui, hdr_rect.right() - 21.0, "dn", Icon::Down, false, theme::ACCENT, "Move Track Down") {
                move_track_req = Some((track.id, if is_audio { 1 } else { -1 }));
            }
        }

        // Track lane background + active drop target glow
        let lane_bg = if is_drop_target {
            Color32::from_rgba_unmultiplied(59, 130, 246, 32)
        } else if row.track_idx % 2 == 0 {
            theme::BG_APP
        } else {
            Color32::from_rgb(13, 16, 22)
        };
        lane_p.rect_filled(lane_rect, CornerRadius::ZERO, lane_bg);
        lane_p.line_segment([lane_rect.left_bottom(), lane_rect.right_bottom()], Stroke::new(1.0_f32, theme::BORDER.linear_multiply(0.75)));
        if is_drop_target {
            lane_p.rect_stroke(lane_rect, CornerRadius::ZERO, Stroke::new(1.5_f32, theme::ACCENT), StrokeKind::Inside);
        }

        // Render clips inside this track
        for clip in &track.clips {
            let x0 = t_to_x(clip.start);
            let x1 = t_to_x(clip.end());
            if x1 < lanes_rect.left() - 2.0 || x0 > lanes_rect.right() + 2.0 {
                continue;
            }
            let cx0 = x0.max(lanes_rect.left());
            let cx1 = x1.min(lanes_rect.right()).max(cx0 + 4.0);
            let clip_rect = Rect::from_min_max(
                Pos2::new(cx0, lane_rect.top() + 3.0),
                Pos2::new(cx1, lane_rect.bottom() - 3.0),
            );
            let clip_inter = clip_rect.intersect(lane_vis);
            if clip_inter.width() < 2.0 || clip_inter.height() < 2.0 {
                continue;
            }

            let selected = state.selected_clips.contains(&clip.id);
            let base_col = theme::to_egui_color(clip.color_label);
            let body_col = Color32::from_rgba_unmultiplied(
                base_col.r(),
                base_col.g(),
                base_col.b(),
                if selected { 195 } else { 135 },
            );
            let top_bar_col = Color32::from_rgba_unmultiplied(
                base_col.r().saturating_add(30),
                base_col.g().saturating_add(30),
                base_col.b().saturating_add(30),
                if selected { 245 } else { 205 },
            );

            lane_p.rect_filled(clip_rect, CornerRadius::same(6), body_col);
            // Crisp top color cap strip for studio polish
            let cap_h = 16.0_f32.min(clip_rect.height() * 0.48);
            let cap_rect = Rect::from_min_size(clip_rect.min, Vec2::new(clip_rect.width(), cap_h));
            lane_p.rect_filled(cap_rect, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, top_bar_col);

            // Fade-in / Fade-out diagonal overlay ramps
            if clip.audio_fade_in.0 > 0 {
                let fx = (clip.audio_fade_in.as_secs_f64() as f32 * zoom).min(clip_rect.width() * 0.45);
                if fx > 2.0 {
                    let pts = vec![
                        Pos2::new(clip_rect.left(), clip_rect.top()),
                        Pos2::new(clip_rect.left() + fx, clip_rect.top()),
                        Pos2::new(clip_rect.left(), clip_rect.bottom()),
                    ];
                    lane_p.add(egui::Shape::convex_polygon(pts, Color32::from_black_alpha(115), Stroke::NONE));
                }
            }
            if clip.audio_fade_out.0 > 0 {
                let fx = (clip.audio_fade_out.as_secs_f64() as f32 * zoom).min(clip_rect.width() * 0.45);
                if fx > 2.0 {
                    let pts = vec![
                        Pos2::new(clip_rect.right(), clip_rect.top()),
                        Pos2::new(clip_rect.right() - fx, clip_rect.top()),
                        Pos2::new(clip_rect.right(), clip_rect.bottom()),
                    ];
                    lane_p.add(egui::Shape::convex_polygon(pts, Color32::from_black_alpha(115), Stroke::NONE));
                }
            }

            // Audio waveform bars inside clip
            if let ClipContent::Media { asset_id, source_in } = clip.content {
                if let Some(wf) = state.waveforms.get(&asset_id) {
                    let mid_y = clip_rect.center().y + 5.0;
                    let amp_h = clip_rect.height() * 0.28;
                    let cols = (clip_rect.width() / 2.5).ceil() as usize;
                    for ci in 0..cols.min(300) {
                        let px = clip_rect.left() + ci as f32 * 2.5;
                        let frac = ((px - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
                        let t0 = source_in.as_secs_f64() as f32 + frac * clip.duration.as_secs_f64() as f32;
                        let (mn, mx) = wf.peak_in_range(t0, t0 + 0.03);
                        lane_p.line_segment(
                            [Pos2::new(px, mid_y - mx.abs().min(1.0) * amp_h), Pos2::new(px, mid_y + mn.abs().min(1.0) * amp_h)],
                            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 130)),
                        );
                    }
                }
            }

            // Keyframe diamonds on clip bottom edge
            for kf in clip
                .transform
                .position_x
                .keyframes
                .iter()
                .chain(clip.transform.scale_x.keyframes.iter())
                .chain(clip.transform.opacity.keyframes.iter())
            {
                let kx = t_to_x(clip.start + kf.time);
                if kx >= clip_rect.left() + 3.0 && kx <= clip_rect.right() - 3.0 {
                    let ky = clip_rect.bottom() - 6.0;
                    let pts = vec![
                        Pos2::new(kx, ky - 3.5),
                        Pos2::new(kx + 3.5, ky),
                        Pos2::new(kx, ky + 3.5),
                        Pos2::new(kx - 3.5, ky),
                    ];
                    lane_p.add(egui::Shape::convex_polygon(pts, theme::GOLD, Stroke::NONE));
                }
            }

            // Clip label
            lane_p.text(
                Pos2::new(clip_rect.left() + 7.0, clip_rect.top() + cap_h * 0.5),
                Align2::LEFT_CENTER,
                &clip.name,
                FontId::proportional(10.2),
                Color32::WHITE,
            );

            // Outer border highlight
            lane_p.rect_stroke(
                clip_rect,
                CornerRadius::same(6),
                Stroke::new(
                    if selected { 2.0_f32 } else { 1.0_f32 },
                    if selected { theme::GOLD } else { base_col.linear_multiply(0.95) },
                ),
                StrokeKind::Inside,
            );

            // Handle clip body, edge trim, and fade interactions
            if !track.locked {
                let c_resp = ui.interact(clip_inter, ui.id().with(("clip_body", clip.id)), Sense::click_and_drag());
                let edge_w = 8.0_f32.min(clip_rect.width() * 0.25);

                if c_resp.hovered() && state.timeline_tool == TimelineTool::Select {
                    if let Some(hp) = pointer_pos {
                        if (hp.x - x0).abs() <= edge_w || (hp.x - x1).abs() <= edge_w {
                            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                        } else {
                            ui.ctx().set_cursor_icon(CursorIcon::Grab);
                        }
                    }
                } else if c_resp.hovered() && state.timeline_tool == TimelineTool::Razor {
                    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                }

                // Drag start detection (Body Move / TrimLeft / TrimRight / FadeIn / FadeOut)
                if c_resp.drag_started() && state.timeline_tool == TimelineTool::Select {
                    if let Some(sp) = ui.input(|i| i.pointer.press_origin()) {
                        let near_left = (sp.x - x0).abs() <= edge_w;
                        let near_right = (sp.x - x1).abs() <= edge_w;
                        let near_top = (sp.y - clip_rect.top()).abs() <= 10.0;
                        if near_left && near_top {
                            state.timeline_drag = Some(TimelineDrag::FadeIn { clip_id: clip.id });
                        } else if near_right && near_top {
                            state.timeline_drag = Some(TimelineDrag::FadeOut { clip_id: clip.id });
                        } else if near_left {
                            state.timeline_drag = Some(TimelineDrag::TrimLeft { clip_id: clip.id, undo_pushed: false });
                        } else if near_right {
                            state.timeline_drag = Some(TimelineDrag::TrimRight { clip_id: clip.id, undo_pushed: false });
                        } else {
                            let grab_us = x_to_t(sp.x).0 - clip.start.0;
                            state.timeline_drag = Some(TimelineDrag::MoveClip {
                                clip_id: clip.id,
                                orig_track_id: track.id,
                                grab_offset_us: grab_us,
                                undo_pushed: false,
                            });
                        }
                        state.selected_clips = vec![clip.id];
                    }
                }

                if c_resp.clicked() {
                    if state.timeline_tool == TimelineTool::Razor {
                        if let Some(p) = c_resp.interact_pointer_pos() {
                            let split_t = x_to_t(p.x);
                            state.record_undo("Razor Split");
                            state.project.active_timeline_mut().split_clip(clip.id, split_t);
                            state.audio_engine.sync_project(&state.project);
                        }
                    } else {
                        let shift = ui.input(|i| i.modifiers.shift);
                        if shift {
                            if let Some(pos) = state.selected_clips.iter().position(|x| *x == clip.id) {
                                state.selected_clips.remove(pos);
                            } else {
                                state.selected_clips.push(clip.id);
                            }
                        } else {
                            state.selected_clips = vec![clip.id];
                        }
                    }
                }

                // Right-click context menu on every clip!
                c_resp.context_menu(|ui| {
                    if ui.button("Split at Playhead (S)").clicked() {
                        ctx_action = Some(("split", clip.id));
                        ui.close_menu();
                    }
                    if ui.button("Duplicate to Stacked Track").clicked() {
                        ctx_action = Some(("dup", clip.id));
                        ui.close_menu();
                    }
                    if ui.button("Add Cross-Dissolve Here").clicked() {
                        ctx_action = Some(("trans", clip.id));
                        ui.close_menu();
                    }
                    if ui.button("Unlink Audio / Video").clicked() {
                        ctx_action = Some(("unlink", clip.id));
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Delete").clicked() {
                        ctx_action = Some(("del", clip.id));
                        ui.close_menu();
                    }
                    if ui.button("Ripple Delete").clicked() {
                        ctx_action = Some(("rdel", clip.id));
                        ui.close_menu();
                    }
                });
            }
        }
    }

    // Highlight "+ Drop above to create new stacked track" strip while dragging a clip above top!
    if hover_drop_above_top {
        let drop_bar = Rect::from_min_size(lanes_rect.min, Vec2::new(view_w, 20.0));
        lane_p.rect_filled(drop_bar, CornerRadius::same(4), Color32::from_rgba_unmultiplied(16, 185, 129, 70));
        lane_p.rect_stroke(drop_bar, CornerRadius::same(4), Stroke::new(1.5_f32, theme::GREEN), StrokeKind::Inside);
        lane_p.text(drop_bar.center(), Align2::CENTER_CENTER, "+ Drop to Create New Stacked Track", FontId::proportional(10.5), Color32::WHITE);
    }

    // Transition bowties positioned accurately on their owning track row!
    for tr in &state.project.active_timeline().transitions {
        if let Some(row) = rows.iter().find(|r| r.track.as_ref().map(|t| t.id) == Some(tr.track_id)) {
            let ty = lanes_rect.top() + row.y_top - scroll_y + row.height * 0.5;
            let tx = t_to_x(tr.start + TimeUs(tr.duration.0 / 2));
            if tx >= lanes_rect.left() - 16.0 && tx <= lanes_rect.right() + 16.0 && ty >= lanes_rect.top() && ty <= lanes_rect.bottom() {
                let b_rect = Rect::from_center_size(Pos2::new(tx, ty), Vec2::new(26.0, 15.0));
                lane_p.rect_filled(b_rect, CornerRadius::same(4), theme::PURPLE);
                lane_p.rect_stroke(b_rect, CornerRadius::same(4), Stroke::new(1.0_f32, Color32::WHITE.linear_multiply(0.5)), StrokeKind::Inside);
                lane_p.text(b_rect.center(), Align2::CENTER_CENTER, "T", FontId::proportional(9.5), Color32::WHITE);
            }
        }
    }

    // Markers & Beat Markers lines (clipped cleanly).
    for m in &state.project.active_timeline().markers {
        let mx = t_to_x(m.time);
        if mx >= lanes_rect.left() && mx <= lanes_rect.right() {
            let col = if m.kind == MarkerKind::Beat { theme::CYAN } else { theme::GOLD };
            lane_p.line_segment([Pos2::new(mx, lanes_rect.top()), Pos2::new(mx, lanes_rect.bottom())], Stroke::new(1.0_f32, col.linear_multiply(0.32)));
            ruler_p.circle_filled(Pos2::new(mx, ruler_rect.bottom() - 5.0), 3.5, col);
        }
    }

    // Active Magnetic Snap Guide (crisp golden vertical line!)
    if let Some(st) = state.snap_guide_time {
        let sx = t_to_x(st);
        if sx >= lanes_rect.left() && sx <= lanes_rect.right() {
            lane_p.line_segment([Pos2::new(sx, lanes_rect.top()), Pos2::new(sx, lanes_rect.bottom())], Stroke::new(1.5_f32, theme::GOLD));
        }
    }

    // Playhead needle (clipped strictly to ruler + lanes!)
    let ph_x = t_to_x(state.playhead);
    if ph_x >= ruler_rect.left() && ph_x <= ruler_rect.right() {
        lane_p.line_segment([Pos2::new(ph_x, lanes_rect.top()), Pos2::new(ph_x, lanes_rect.bottom())], Stroke::new(2.0_f32, theme::RED));
        ruler_p.line_segment([Pos2::new(ph_x, ruler_rect.top()), Pos2::new(ph_x, ruler_rect.bottom())], Stroke::new(2.0_f32, theme::RED));
        let cap = vec![
            Pos2::new(ph_x - 6.0, ruler_rect.top() + 1.0),
            Pos2::new(ph_x + 6.0, ruler_rect.top() + 1.0),
            Pos2::new(ph_x + 6.0, ruler_rect.top() + 11.0),
            Pos2::new(ph_x, ruler_rect.top() + 18.0),
            Pos2::new(ph_x - 6.0, ruler_rect.top() + 11.0),
        ];
        ruler_p.add(egui::Shape::convex_polygon(cap, theme::RED, Stroke::NONE));
    }

    // ---- Sleek Draggable Vertical Scrollbar ----
    ui.painter().rect_filled(vscroll_rect, CornerRadius::ZERO, theme::BG_PANEL);
    let v_ratio = (view_h / total_content_h.max(1.0)).clamp(0.08, 1.0);
    let v_thumb_h = (view_h * v_ratio).max(24.0);
    let v_frac = if max_scroll_y > 0.0 { scroll_y / max_scroll_y } else { 0.0 };
    let v_thumb = Rect::from_min_size(
        Pos2::new(vscroll_rect.left() + 1.5, vscroll_rect.top() + v_frac * (view_h - v_thumb_h)),
        Vec2::new(SCROLLBAR_W - 3.0, v_thumb_h),
    );
    let v_resp = ui.interact(vscroll_rect, ui.id().with("tl_vscroll"), Sense::click_and_drag());
    ui.painter().rect_filled(
        v_thumb,
        CornerRadius::same(99),
        if v_resp.hovered() || v_resp.dragged() { theme::TEXT_SECONDARY } else { theme::BORDER_STRONG },
    );
    if v_resp.drag_started() {
        if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
            state.timeline_drag = Some(TimelineDrag::VScroll { start_y: p.y, start_scroll_y: scroll_y });
        }
    }

    // ---- Sleek Draggable Horizontal Scrollbar ----
    ui.painter().rect_filled(hscroll_rect, CornerRadius::ZERO, theme::BG_PANEL);
    let vis_span = view_w / zoom;
    let max_scroll_x = (total_dur_secs - vis_span).max(0.0);
    let h_ratio = (vis_span / total_dur_secs).clamp(0.08, 1.0);
    let h_thumb_w = (view_w * h_ratio).max(28.0);
    let h_frac = if max_scroll_x > 0.0 { (scroll_x / max_scroll_x).clamp(0.0, 1.0) } else { 0.0 };
    let h_thumb = Rect::from_min_size(
        Pos2::new(hscroll_rect.left() + h_frac * (view_w - h_thumb_w), hscroll_rect.top() + 1.5),
        Vec2::new(h_thumb_w, SCROLLBAR_H - 3.0),
    );
    let h_resp = ui.interact(hscroll_rect, ui.id().with("tl_hscroll"), Sense::click_and_drag());
    ui.painter().rect_filled(
        h_thumb,
        CornerRadius::same(99),
        if h_resp.hovered() || h_resp.dragged() { theme::TEXT_SECONDARY } else { theme::BORDER_STRONG },
    );
    if h_resp.drag_started() {
        if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
            state.timeline_drag = Some(TimelineDrag::HScroll { start_x: p.x, start_scroll_secs: scroll_x });
        }
    }

    // ---- Active Drag Processing (Cross-Track Move, Edge Trim, Fades, Scrollbars) ----
    state.snap_guide_time = None;
    let pointer_down = ui.input(|i| i.pointer.primary_down());
    let cur_ptr = ui.input(|i| i.pointer.latest_pos());
    let snap_thresh = TimeUs::from_secs_f64((9.0 / zoom) as f64);

    if pointer_down {
        if let Some(mut drag) = state.timeline_drag.take() {
            if let Some(p) = cur_ptr {
                match &mut drag {
                    TimelineDrag::MoveClip { clip_id, grab_offset_us, undo_pushed, .. } => {
                        if !*undo_pushed {
                            state.history.push("Move Clip", &state.project);
                            *undo_pushed = true;
                        }
                        let mut target_start = TimeUs((x_to_t(p.x).0 - *grab_offset_us).max(0));
                        if state.snap_enabled {
                            let snapped = state.project.active_timeline().snap_time(target_start, state.playhead, snap_thresh, Some(*clip_id));
                            if snapped != target_start {
                                target_start = snapped;
                                state.snap_guide_time = Some(snapped);
                            }
                        }
                        let target_track = if let Some(tid) = hover_target_track {
                            tid
                        } else {
                            state.project.active_timeline().find_clip(*clip_id).map(|c| c.track_id).unwrap_or(Uuid::nil())
                        };
                        if !target_track.is_nil() {
                            state.project.active_timeline_mut().move_clip_to_track(*clip_id, target_track, target_start);
                            state.dirty_preview = true;
                            state.dirty_since_save = true;
                        }
                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    }
                    TimelineDrag::TrimLeft { clip_id, undo_pushed } => {
                        if !*undo_pushed {
                            state.history.push("Trim Start", &state.project);
                            *undo_pushed = true;
                        }
                        let mut nt = x_to_t(p.x);
                        if state.snap_enabled {
                            let sn = state.project.active_timeline().snap_time(nt, state.playhead, snap_thresh, Some(*clip_id));
                            if sn != nt { nt = sn; state.snap_guide_time = Some(sn); }
                        }
                        state.project.active_timeline_mut().trim_clip_start(*clip_id, nt);
                        state.dirty_preview = true;
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    }
                    TimelineDrag::TrimRight { clip_id, undo_pushed } => {
                        if !*undo_pushed {
                            state.history.push("Trim End", &state.project);
                            *undo_pushed = true;
                        }
                        let mut nt = x_to_t(p.x);
                        if state.snap_enabled {
                            let sn = state.project.active_timeline().snap_time(nt, state.playhead, snap_thresh, Some(*clip_id));
                            if sn != nt { nt = sn; state.snap_guide_time = Some(sn); }
                        }
                        state.project.active_timeline_mut().trim_clip_end(*clip_id, nt);
                        state.dirty_preview = true;
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    }
                    TimelineDrag::FadeIn { clip_id } => {
                        if let Some(c) = state.project.active_timeline_mut().find_clip_mut(*clip_id) {
                            let f = (x_to_t(p.x).0 - c.start.0).clamp(0, c.duration.0 / 2);
                            c.audio_fade_in = TimeUs(f);
                        }
                    }
                    TimelineDrag::FadeOut { clip_id } => {
                        if let Some(c) = state.project.active_timeline_mut().find_clip_mut(*clip_id) {
                            let f = (c.end().0 - x_to_t(p.x).0).clamp(0, c.duration.0 / 2);
                            c.audio_fade_out = TimeUs(f);
                        }
                    }
                    TimelineDrag::VScroll { start_y, start_scroll_y } => {
                        let dy = p.y - *start_y;
                        let track_travel = (view_h - v_thumb_h).max(1.0);
                        state.timeline_scroll_y = (*start_scroll_y + (dy / track_travel) * max_scroll_y).clamp(0.0, max_scroll_y);
                    }
                    TimelineDrag::HScroll { start_x, start_scroll_secs } => {
                        let dx = p.x - *start_x;
                        let travel = (view_w - h_thumb_w).max(1.0);
                        state.timeline_scroll_secs = (*start_scroll_secs + (dx / travel) * max_scroll_x).max(0.0);
                    }
                }
            }
            state.timeline_drag = Some(drag);
        }
    } else if let Some(finished) = state.timeline_drag.take() {
        // On drop above top visual track, auto-create a brand new stacked layer!
        if let TimelineDrag::MoveClip { clip_id, .. } = finished {
            if hover_drop_above_top {
                let kind = state
                    .project
                    .active_timeline()
                    .find_clip(clip_id)
                    .map(|c| match c.content {
                        ClipContent::Text(_) => TrackKind::Text,
                        ClipContent::Shape(_) => TrackKind::Shape,
                        ClipContent::Captions(_) => TrackKind::Caption,
                        _ => TrackKind::Video,
                    })
                    .unwrap_or(TrackKind::Video);
                let start = state.project.active_timeline().find_clip(clip_id).map(|c| c.start).unwrap_or(TimeUs::ZERO);
                let new_tid = state.project.active_timeline_mut().find_free_track_or_create(kind, TimeUs(i64::MAX / 2), TimeUs(1));
                state.project.active_timeline_mut().move_clip_to_track(clip_id, new_tid, start);
                state.toast("Created new stacked track");
            }
            state.audio_engine.sync_project(&state.project);
        }
    }

    // Apply deferred track & context menu actions cleanly.
    if let Some(tid) = toggle_mute {
        if let Some(t) = state.project.active_timeline_mut().find_track_mut(tid) {
            t.muted = !t.muted;
        }
    }
    if let Some(tid) = toggle_solo {
        if let Some(t) = state.project.active_timeline_mut().find_track_mut(tid) {
            t.solo = !t.solo;
        }
    }
    if let Some(tid) = toggle_vis {
        if let Some(t) = state.project.active_timeline_mut().find_track_mut(tid) {
            t.visible = !t.visible;
            state.dirty_preview = true;
        }
    }
    if let Some(tid) = toggle_lock {
        if let Some(t) = state.project.active_timeline_mut().find_track_mut(tid) {
            t.locked = !t.locked;
        }
    }
    if let Some((tid, delta)) = move_track_req {
        state.record_undo("Reorder Track");
        state.project.active_timeline_mut().move_track(tid, delta);
        state.dirty_preview = true;
    }
    if let Some((act, cid)) = ctx_action {
        state.selected_clips = vec![cid];
        match act {
            "split" => state.split_at_playhead(),
            "dup" => state.duplicate_selected(),
            "unlink" => {
                state.record_undo("Unlink");
                state.project.active_timeline_mut().unlink_clip(cid);
                state.toast("Unlinked audio/video");
            }
            "trans" => {
                if let Some(c) = state.project.active_timeline().find_clip(cid).cloned() {
                    let tr = Transition::new(c.track_id, Some(cid), None, c.end(), TimeUs::from_millis(650), TransitionKind::CrossDissolve);
                    state.record_undo("Add Cross-Dissolve");
                    state.project.active_timeline_mut().transitions.push(tr);
                    state.dirty_preview = true;
                }
            }
            "del" => state.delete_selected(false),
            "rdel" => state.delete_selected(true),
            _ => {}
        }
    }
}
