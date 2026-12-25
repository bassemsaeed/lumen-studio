use crate::state::AppState;
use crate::theme;
use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use lumen_model::{EasingCurve, LoopMode, PropModifier, TimeUs};

/// Interactive Keyframe Curve Graph Editor (CubicBezier handles + Spring physics preview + Procedural Modifiers).
pub fn show_graph_editor(ui: &mut egui::Ui, state: &mut AppState) {
    let Some(cid) = state.selected_clips.first().copied() else {
        ui.centered_and_justified(|ui| {
            ui.label(egui::RichText::new("Select a clip to edit animation curves & procedural modifiers").color(theme::TEXT_MUTED));
        });
        return;
    };

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Property:").color(theme::TEXT_SECONDARY).size(11.5));
        for prop_name in ["position_x", "position_y", "scale_x", "rotation_deg", "opacity"] {
            if theme::pill_button(ui, prop_name, state.graph_selected_prop == prop_name).clicked() {
                state.graph_selected_prop = prop_name.to_string();
            }
        }
        ui.separator();
        if ui.small_button("+ Add Key").clicked() {
            let playhead = state.playhead;
            if let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) {
                let lt = playhead - clip.start;
                let prop = get_prop_mut(clip, &state.graph_selected_prop);
                let v = prop.eval(lt);
                prop.set_keyframe(lt, v, EasingCurve::EASE_OUT_EXPO);
                state.dirty_preview = true;
            }
        }
        if ui.small_button("+ Wiggle").clicked() {
            if let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) {
                get_prop_mut(clip, &state.graph_selected_prop).modifiers.push(PropModifier::Wiggle {
                    frequency_hz: 2.5,
                    amplitude: 18.0,
                    octaves: 2,
                    seed: 7,
                });
                state.dirty_preview = true;
                state.toast("Added handheld Wiggle modifier");
            }
        }
        if ui.small_button("+ Audio-React").clicked() {
            if let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) {
                get_prop_mut(clip, &state.graph_selected_prop).modifiers.push(PropModifier::AudioReactive {
                    source_bus: "Music".to_string(),
                    freq_min_hz: 40.0,
                    freq_max_hz: 180.0,
                    sensitivity: 0.25,
                    smoothing: 0.4,
                    offset: 0.0,
                });
                state.dirty_preview = true;
                state.toast("Added Audio-Reactive modifier");
            }
        }
        if ui.small_button("+ Loop").clicked() {
            if let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) {
                get_prop_mut(clip, &state.graph_selected_prop).modifiers.push(PropModifier::Loop {
                    mode: LoopMode::PingPong,
                });
                state.dirty_preview = true;
            }
        }
        if ui.small_button("Ease: Spring").clicked() {
            if let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) {
                for kf in &mut get_prop_mut(clip, &state.graph_selected_prop).keyframes {
                    kf.easing_out = EasingCurve::SNAPPY_SPRING;
                }
                state.dirty_preview = true;
            }
        }
        if ui.small_button("Ease: Expo").clicked() {
            if let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) {
                for kf in &mut get_prop_mut(clip, &state.graph_selected_prop).keyframes {
                    kf.easing_out = EasingCurve::EASE_OUT_EXPO;
                }
                state.dirty_preview = true;
            }
        }
    });

    let avail = ui.available_size();
    let graph_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(avail.x, (avail.y - 4.0).max(80.0)));
    let _resp = ui.allocate_exact_size(graph_rect.size(), Sense::hover());
    ui.painter().rect_filled(graph_rect, CornerRadius::same(6), theme::BG_APP);
    ui.painter().rect_stroke(graph_rect, CornerRadius::same(6), Stroke::new(1.0_f32, theme::BORDER), StrokeKind::Inside);

    // Subtle grid lines.
    for i in 1..4 {
        let fy = graph_rect.top() + graph_rect.height() * (i as f32 / 4.0);
        ui.painter().line_segment(
            [Pos2::new(graph_rect.left(), fy), Pos2::new(graph_rect.right(), fy)],
            Stroke::new(1.0_f32, theme::BORDER.linear_multiply(0.5)),
        );
    }

    if let Some(clip) = state.project.active_timeline().find_clip(cid) {
        let dur_us = clip.duration.0.max(100_000) as f32;
        let prop = get_prop_ref(clip, &state.graph_selected_prop);

        // Evaluate 120 samples to compute dynamic Y bounds and plot curve.
        let mut pts_val = Vec::with_capacity(121);
        let mut min_v = f32::MAX;
        let mut max_v = f32::MIN;
        for i in 0..=120 {
            let u = i as f32 / 120.0;
            let v = prop.eval(TimeUs((u * dur_us) as i64));
            min_v = min_v.min(v);
            max_v = max_v.max(v);
            pts_val.push((u, v));
        }
        if (max_v - min_v).abs() < 1.0 {
            min_v -= 1.0;
            max_v += 1.0;
        }
        let pad_v = (max_v - min_v) * 0.15;
        let lo = min_v - pad_v;
        let hi = max_v + pad_v;

        let to_pos = |u: f32, v: f32| -> Pos2 {
            let x = graph_rect.left() + 10.0 + u * (graph_rect.width() - 20.0);
            let yn = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
            let y = graph_rect.bottom() - 10.0 - yn * (graph_rect.height() - 20.0);
            Pos2::new(x, y)
        };

        let line: Vec<Pos2> = pts_val.iter().map(|&(u, v)| to_pos(u, v)).collect();
        ui.painter().add(egui::Shape::line(line, Stroke::new(2.2_f32, theme::ACCENT)));

        for kf in &prop.keyframes {
            let u = (kf.time.0 as f32 / dur_us).clamp(0.0, 1.0);
            let p = to_pos(u, kf.value);
            ui.painter().circle_filled(p, 5.0, theme::GOLD);
            ui.painter().circle_stroke(p, 5.0, Stroke::new(1.5_f32, Color32::WHITE));
        }

        // Playhead indicator inside curve graph.
        let pu = (((state.playhead - clip.start).0 as f32) / dur_us).clamp(0.0, 1.0);
        let px = graph_rect.left() + 10.0 + pu * (graph_rect.width() - 20.0);
        ui.painter().line_segment(
            [Pos2::new(px, graph_rect.top()), Pos2::new(px, graph_rect.bottom())],
            Stroke::new(1.5_f32, theme::RED),
        );

        // Active modifier chips.
        if !prop.modifiers.is_empty() {
            let mut bx = graph_rect.left() + 12.0;
            for m in &prop.modifiers {
                let txt = match m {
                    PropModifier::Wiggle { .. } => "Wiggle",
                    PropModifier::SineWave { .. } => "Sine",
                    PropModifier::Loop { .. } => "Loop",
                    PropModifier::AudioReactive { .. } => "Audio-Reactive",
                };
                ui.painter().text(
                    Pos2::new(bx, graph_rect.top() + 8.0),
                    egui::Align2::LEFT_TOP,
                    txt,
                    egui::FontId::proportional(10.5),
                    theme::GREEN,
                );
                bx += 86.0;
            }
        }
    }
}

fn get_prop_ref<'a>(clip: &'a lumen_model::Clip, name: &str) -> &'a lumen_model::AnimProp {
    match name {
        "position_x" => &clip.transform.position_x,
        "position_y" => &clip.transform.position_y,
        "scale_x" => &clip.transform.scale_x,
        "rotation_deg" => &clip.transform.rotation_deg,
        _ => &clip.transform.opacity,
    }
}

fn get_prop_mut<'a>(clip: &'a mut lumen_model::Clip, name: &str) -> &'a mut lumen_model::AnimProp {
    match name {
        "position_x" => &mut clip.transform.position_x,
        "position_y" => &mut clip.transform.position_y,
        "scale_x" => &mut clip.transform.scale_x,
        "rotation_deg" => &mut clip.transform.rotation_deg,
        _ => &mut clip.transform.opacity,
    }
}
