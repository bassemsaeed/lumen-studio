use crate::theme;
use egui::{Align2, Color32, CornerRadius, FontId, Id, Margin, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::ops::RangeInclusive;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    First,
    Prev,
    Next,
    Select,
    Razor,
    Slip,
    Move,
    Anchor,
    CornerPin,
    Pen,
    Track,
    Magnet,
    Eye,
    EyeOff,
    Mute,
    Solo,
    Lock,
    Split,
    Trash,
    Plus,
    Undo,
    Redo,
    Search,
    Up,
    Down,
    Film,
    Type,
    Shapes,
    Sparkles,
    Sliders,
    Captions,
    Repeat,
    Camera,
    Fullscreen,
    Layers,
    ChevronRight,
    ChevronDown,
}

/// Crisp resolution-independent vector studio icons drawn via `egui::Painter`.
pub fn draw_icon(painter: &Painter, center: Pos2, size: f32, icon: Icon, color: Color32) {
    let r = size * 0.42;
    let s = Stroke::new((size * 0.11).max(1.25), color);
    match icon {
        Icon::Play => {
            let pts = vec![
                Pos2::new(center.x - r * 0.65, center.y - r * 0.85),
                Pos2::new(center.x + r * 0.85, center.y),
                Pos2::new(center.x - r * 0.65, center.y + r * 0.85),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Pause => {
            let w = r * 0.42;
            painter.rect_filled(Rect::from_center_size(center + Vec2::new(-r * 0.42, 0.0), Vec2::new(w, r * 1.65)), CornerRadius::same(1), color);
            painter.rect_filled(Rect::from_center_size(center + Vec2::new(r * 0.42, 0.0), Vec2::new(w, r * 1.65)), CornerRadius::same(1), color);
        }
        Icon::First => {
            painter.line_segment([Pos2::new(center.x - r * 0.72, center.y - r * 0.75), Pos2::new(center.x - r * 0.72, center.y + r * 0.75)], s);
            let pts = vec![
                Pos2::new(center.x + r * 0.72, center.y - r * 0.75),
                Pos2::new(center.x - r * 0.45, center.y),
                Pos2::new(center.x + r * 0.72, center.y + r * 0.75),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Prev => {
            let pts = vec![
                Pos2::new(center.x + r * 0.45, center.y - r * 0.72),
                Pos2::new(center.x - r * 0.55, center.y),
                Pos2::new(center.x + r * 0.45, center.y + r * 0.72),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        Icon::Next => {
            let pts = vec![
                Pos2::new(center.x - r * 0.45, center.y - r * 0.72),
                Pos2::new(center.x + r * 0.55, center.y),
                Pos2::new(center.x - r * 0.45, center.y + r * 0.72),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        Icon::Select => {
            let pts = vec![
                Pos2::new(center.x - r * 0.55, center.y - r * 0.85),
                Pos2::new(center.x + r * 0.68, center.y + r * 0.05),
                Pos2::new(center.x + r * 0.05, center.y + r * 0.2),
                Pos2::new(center.x - r * 0.25, center.y + r * 0.82),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Razor | Icon::Split => {
            painter.line_segment([Pos2::new(center.x, center.y - r), Pos2::new(center.x, center.y + r)], s);
            painter.line_segment([Pos2::new(center.x - r * 0.8, center.y - r * 0.45), Pos2::new(center.x - r * 0.28, center.y)], s);
            painter.line_segment([Pos2::new(center.x - r * 0.8, center.y + r * 0.45), Pos2::new(center.x - r * 0.28, center.y)], s);
            painter.line_segment([Pos2::new(center.x + r * 0.8, center.y - r * 0.45), Pos2::new(center.x + r * 0.28, center.y)], s);
            painter.line_segment([Pos2::new(center.x + r * 0.8, center.y + r * 0.45), Pos2::new(center.x + r * 0.28, center.y)], s);
        }
        Icon::Slip => {
            painter.line_segment([Pos2::new(center.x - r, center.y), Pos2::new(center.x + r, center.y)], s);
            painter.line_segment([Pos2::new(center.x - r, center.y), Pos2::new(center.x - r * 0.45, center.y - r * 0.48)], s);
            painter.line_segment([Pos2::new(center.x - r, center.y), Pos2::new(center.x - r * 0.45, center.y + r * 0.48)], s);
            painter.line_segment([Pos2::new(center.x + r, center.y), Pos2::new(center.x + r * 0.45, center.y - r * 0.48)], s);
            painter.line_segment([Pos2::new(center.x + r, center.y), Pos2::new(center.x + r * 0.45, center.y + r * 0.48)], s);
        }
        Icon::Move => {
            painter.line_segment([Pos2::new(center.x - r, center.y), Pos2::new(center.x + r, center.y)], s);
            painter.line_segment([Pos2::new(center.x, center.y - r), Pos2::new(center.x, center.y + r)], s);
            painter.circle_filled(center, r * 0.25, color);
        }
        Icon::Anchor => {
            painter.circle_stroke(center, r * 0.55, s);
            painter.line_segment([Pos2::new(center.x - r, center.y), Pos2::new(center.x + r, center.y)], s);
            painter.line_segment([Pos2::new(center.x, center.y - r), Pos2::new(center.x, center.y + r)], s);
        }
        Icon::CornerPin => {
            let rect = Rect::from_center_size(center, Vec2::splat(r * 1.45));
            painter.rect_stroke(rect, CornerRadius::same(1), s, StrokeKind::Middle);
            for p in [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()] {
                painter.circle_filled(p, r * 0.26, color);
            }
        }
        Icon::Pen => {
            let pts = vec![
                Pos2::new(center.x, center.y - r * 0.9),
                Pos2::new(center.x + r * 0.6, center.y + r * 0.1),
                Pos2::new(center.x + r * 0.28, center.y + r * 0.85),
                Pos2::new(center.x - r * 0.28, center.y + r * 0.85),
                Pos2::new(center.x - r * 0.6, center.y + r * 0.1),
            ];
            painter.add(egui::Shape::closed_line(pts, s));
            painter.circle_filled(center + Vec2::new(0.0, r * 0.15), r * 0.2, color);
        }
        Icon::Track => {
            let rect = Rect::from_center_size(center, Vec2::splat(r * 1.5));
            painter.rect_stroke(rect, CornerRadius::same(2), s, StrokeKind::Middle);
            painter.circle_filled(center, r * 0.3, color);
        }
        Icon::Magnet => {
            let pts = vec![
                Pos2::new(center.x - r * 0.65, center.y - r * 0.7),
                Pos2::new(center.x - r * 0.65, center.y + r * 0.2),
                Pos2::new(center.x - r * 0.35, center.y + r * 0.7),
                Pos2::new(center.x + r * 0.35, center.y + r * 0.7),
                Pos2::new(center.x + r * 0.65, center.y + r * 0.2),
                Pos2::new(center.x + r * 0.65, center.y - r * 0.7),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        Icon::Eye => {
            let top = vec![
                Pos2::new(center.x - r, center.y),
                Pos2::new(center.x, center.y - r * 0.68),
                Pos2::new(center.x + r, center.y),
                Pos2::new(center.x, center.y + r * 0.68),
            ];
            painter.add(egui::Shape::closed_line(top, s));
            painter.circle_filled(center, r * 0.28, color);
        }
        Icon::EyeOff => {
            painter.line_segment([Pos2::new(center.x - r * 0.75, center.y + r * 0.75), Pos2::new(center.x + r * 0.75, center.y - r * 0.75)], s);
            painter.circle_stroke(center, r * 0.36, s);
        }
        Icon::Mute => {
            painter.text(center, Align2::CENTER_CENTER, "M", FontId::proportional(size * 0.72), color);
        }
        Icon::Solo => {
            painter.text(center, Align2::CENTER_CENTER, "S", FontId::proportional(size * 0.72), color);
        }
        Icon::Lock => {
            let body = Rect::from_center_size(center + Vec2::new(0.0, r * 0.28), Vec2::new(r * 1.25, r * 0.95));
            painter.rect_stroke(body, CornerRadius::same(2), s, StrokeKind::Middle);
            painter.line_segment([Pos2::new(center.x - r * 0.35, center.y - r * 0.2), Pos2::new(center.x - r * 0.35, center.y - r * 0.65)], s);
            painter.line_segment([Pos2::new(center.x + r * 0.35, center.y - r * 0.2), Pos2::new(center.x + r * 0.35, center.y - r * 0.65)], s);
            painter.line_segment([Pos2::new(center.x - r * 0.35, center.y - r * 0.65), Pos2::new(center.x + r * 0.35, center.y - r * 0.65)], s);
        }
        Icon::Trash => {
            painter.line_segment([Pos2::new(center.x - r * 0.75, center.y - r * 0.55), Pos2::new(center.x + r * 0.75, center.y - r * 0.55)], s);
            let body = Rect::from_min_max(Pos2::new(center.x - r * 0.55, center.y - r * 0.45), Pos2::new(center.x + r * 0.55, center.y + r * 0.85));
            painter.rect_stroke(body, CornerRadius::same(2), s, StrokeKind::Middle);
        }
        Icon::Plus => {
            painter.line_segment([Pos2::new(center.x - r * 0.75, center.y), Pos2::new(center.x + r * 0.75, center.y)], s);
            painter.line_segment([Pos2::new(center.x, center.y - r * 0.75), Pos2::new(center.x, center.y + r * 0.75)], s);
        }
        Icon::Undo => {
            let pts = vec![
                Pos2::new(center.x - r * 0.75, center.y - r * 0.15),
                Pos2::new(center.x + r * 0.25, center.y - r * 0.15),
                Pos2::new(center.x + r * 0.75, center.y + r * 0.2),
                Pos2::new(center.x + r * 0.45, center.y + r * 0.72),
            ];
            painter.add(egui::Shape::line(pts, s));
            painter.line_segment([Pos2::new(center.x - r * 0.75, center.y - r * 0.15), Pos2::new(center.x - r * 0.25, center.y - r * 0.65)], s);
            painter.line_segment([Pos2::new(center.x - r * 0.75, center.y - r * 0.15), Pos2::new(center.x - r * 0.25, center.y + r * 0.35)], s);
        }
        Icon::Redo => {
            let pts = vec![
                Pos2::new(center.x + r * 0.75, center.y - r * 0.15),
                Pos2::new(center.x - r * 0.25, center.y - r * 0.15),
                Pos2::new(center.x - r * 0.75, center.y + r * 0.2),
                Pos2::new(center.x - r * 0.45, center.y + r * 0.72),
            ];
            painter.add(egui::Shape::line(pts, s));
            painter.line_segment([Pos2::new(center.x + r * 0.75, center.y - r * 0.15), Pos2::new(center.x + r * 0.25, center.y - r * 0.65)], s);
            painter.line_segment([Pos2::new(center.x + r * 0.75, center.y - r * 0.15), Pos2::new(center.x + r * 0.25, center.y + r * 0.35)], s);
        }
        Icon::Search => {
            painter.circle_stroke(center + Vec2::new(-r * 0.2, -r * 0.2), r * 0.52, s);
            painter.line_segment([center + Vec2::new(r * 0.2, r * 0.2), center + Vec2::new(r * 0.75, r * 0.75)], s);
        }
        Icon::Up => {
            let pts = vec![
                Pos2::new(center.x - r * 0.65, center.y + r * 0.32),
                Pos2::new(center.x, center.y - r * 0.38),
                Pos2::new(center.x + r * 0.65, center.y + r * 0.32),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        Icon::Down | Icon::ChevronDown => {
            let pts = vec![
                Pos2::new(center.x - r * 0.62, center.y - r * 0.28),
                Pos2::new(center.x, center.y + r * 0.36),
                Pos2::new(center.x + r * 0.62, center.y - r * 0.28),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        Icon::ChevronRight => {
            let pts = vec![
                Pos2::new(center.x - r * 0.28, center.y - r * 0.62),
                Pos2::new(center.x + r * 0.36, center.y),
                Pos2::new(center.x - r * 0.28, center.y + r * 0.62),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        Icon::Film => {
            let rect = Rect::from_center_size(center, Vec2::new(r * 1.75, r * 1.35));
            painter.rect_stroke(rect, CornerRadius::same(2), s, StrokeKind::Middle);
            painter.line_segment([Pos2::new(rect.left() + r * 0.42, rect.top()), Pos2::new(rect.left() + r * 0.42, rect.bottom())], s);
            painter.line_segment([Pos2::new(rect.right() - r * 0.42, rect.top()), Pos2::new(rect.right() - r * 0.42, rect.bottom())], s);
        }
        Icon::Type => {
            painter.line_segment([Pos2::new(center.x - r * 0.72, center.y - r * 0.68), Pos2::new(center.x + r * 0.72, center.y - r * 0.68)], s);
            painter.line_segment([Pos2::new(center.x, center.y - r * 0.68), Pos2::new(center.x, center.y + r * 0.78)], s);
        }
        Icon::Shapes => {
            painter.circle_stroke(center + Vec2::new(-r * 0.3, -r * 0.25), r * 0.46, s);
            painter.rect_stroke(Rect::from_center_size(center + Vec2::new(r * 0.34, r * 0.32), Vec2::splat(r * 0.78)), CornerRadius::same(1), s, StrokeKind::Middle);
        }
        Icon::Sparkles => {
            painter.line_segment([Pos2::new(center.x, center.y - r * 0.9), Pos2::new(center.x, center.y + r * 0.9)], s);
            painter.line_segment([Pos2::new(center.x - r * 0.9, center.y), Pos2::new(center.x + r * 0.9, center.y)], s);
            painter.circle_filled(center, r * 0.26, color);
        }
        Icon::Sliders => {
            for dy in [-r * 0.55, 0.0, r * 0.55] {
                painter.line_segment([Pos2::new(center.x - r * 0.85, center.y + dy), Pos2::new(center.x + r * 0.85, center.y + dy)], s);
            }
            painter.circle_filled(center + Vec2::new(-r * 0.3, -r * 0.55), r * 0.24, color);
            painter.circle_filled(center + Vec2::new(r * 0.35, 0.0), r * 0.24, color);
            painter.circle_filled(center + Vec2::new(-r * 0.15, r * 0.55), r * 0.24, color);
        }
        Icon::Captions => {
            let rect = Rect::from_center_size(center, Vec2::new(r * 1.8, r * 1.3));
            painter.rect_stroke(rect, CornerRadius::same(2), s, StrokeKind::Middle);
            painter.line_segment([Pos2::new(center.x - r * 0.55, center.y + r * 0.22), Pos2::new(center.x + r * 0.55, center.y + r * 0.22)], s);
            painter.line_segment([Pos2::new(center.x - r * 0.55, center.y - r * 0.16), Pos2::new(center.x + r * 0.2, center.y - r * 0.16)], s);
        }
        Icon::Repeat => {
            let rect = Rect::from_center_size(center, Vec2::new(r * 1.55, r * 1.0));
            painter.rect_stroke(rect, CornerRadius::same(4), s, StrokeKind::Middle);
        }
        Icon::Camera => {
            let body = Rect::from_center_size(center + Vec2::new(0.0, r * 0.1), Vec2::new(r * 1.75, r * 1.15));
            painter.rect_stroke(body, CornerRadius::same(2), s, StrokeKind::Middle);
            painter.circle_stroke(center + Vec2::new(0.0, r * 0.1), r * 0.34, s);
        }
        Icon::Fullscreen => {
            let r1 = Rect::from_center_size(center, Vec2::splat(r * 1.5));
            painter.line_segment([r1.left_top(), r1.left_top() + Vec2::new(r * 0.45, 0.0)], s);
            painter.line_segment([r1.left_top(), r1.left_top() + Vec2::new(0.0, r * 0.45)], s);
            painter.line_segment([r1.right_bottom(), r1.right_bottom() - Vec2::new(r * 0.45, 0.0)], s);
            painter.line_segment([r1.right_bottom(), r1.right_bottom() - Vec2::new(0.0, r * 0.45)], s);
        }
        Icon::Layers => {
            let pts1 = vec![
                Pos2::new(center.x, center.y - r * 0.65),
                Pos2::new(center.x + r * 0.85, center.y - r * 0.15),
                Pos2::new(center.x, center.y + r * 0.32),
                Pos2::new(center.x - r * 0.85, center.y - r * 0.15),
            ];
            painter.add(egui::Shape::closed_line(pts1, s));
            painter.line_segment([Pos2::new(center.x - r * 0.85, center.y + r * 0.25), Pos2::new(center.x, center.y + r * 0.72)], s);
            painter.line_segment([Pos2::new(center.x, center.y + r * 0.72), Pos2::new(center.x + r * 0.85, center.y + r * 0.25)], s);
        }
    }
}

/// Compact modern icon button with smooth hover & active animation.
pub fn icon_button(ui: &mut Ui, id_salt: impl std::hash::Hash, icon: Icon, size: f32, active: bool, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let id = ui.id().with(id_salt);
    let act_t = ui.ctx().animate_bool_with_time(id.with("a"), active, 0.14);
    let hov_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.10);

    let bg = theme::lerp_color(
        theme::lerp_color(Color32::TRANSPARENT, theme::BG_ELEVATED, hov_t),
        theme::ACCENT_SOFT,
        act_t,
    );
    let border = theme::lerp_color(
        theme::lerp_color(Color32::TRANSPARENT, theme::BORDER_STRONG, hov_t),
        theme::ACCENT,
        act_t,
    );
    let fg = theme::lerp_color(
        theme::lerp_color(theme::TEXT_SECONDARY, Color32::WHITE, hov_t),
        theme::ACCENT_GLOW,
        act_t,
    );

    if act_t > 0.01 || hov_t > 0.01 {
        ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
        ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    }
    draw_icon(ui.painter(), rect.center(), size * 0.62, icon, fg);
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

/// Modern smooth animated sliding toggle switch (Linear / iOS aesthetic).
pub fn toggle_switch(ui: &mut Ui, id: Id, label: &str, on: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(11.3).color(theme::TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(32.0, 17.0), Sense::click());
            if resp.clicked() {
                *on = !*on;
                changed = true;
            }
            let t = ui.ctx().animate_bool_with_time(id, *on, 0.14);
            let bg = theme::lerp_color(theme::BG_SURFACE, theme::ACCENT, t);
            let border = theme::lerp_color(theme::BORDER_STRONG, theme::ACCENT_GLOW, t);
            ui.painter().rect_filled(rect, CornerRadius::same(99), bg);
            ui.painter().rect_stroke(rect, CornerRadius::same(99), Stroke::new(1.0_f32, border), StrokeKind::Inside);
            let knob_x = rect.left() + 8.5 + t * (rect.width() - 17.0);
            ui.painter().circle_filled(Pos2::new(knob_x, rect.center().y), 5.6, Color32::WHITE);
        });
    });
    changed
}

/// Clean segmented pill tabs container.
pub fn segmented_tabs<T: Copy + PartialEq>(
    ui: &mut Ui,
    id_salt: &str,
    active: &mut T,
    items: &[(T, &str)],
) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(theme::BG_APP)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (idx, (val, lbl)) in items.iter().enumerate() {
                    let is_active = *active == *val;
                    let galley = ui.painter().layout_no_wrap((*lbl).to_string(), FontId::proportional(11.0), Color32::WHITE);
                    let w = (galley.size().x + 14.0).max(36.0);
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
                    let id = ui.id().with((id_salt, idx));
                    let a_t = ui.ctx().animate_bool_with_time(id.with("a"), is_active, 0.14);
                    let h_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.10);

                    if a_t > 0.01 || h_t > 0.01 {
                        let bg = theme::lerp_color(theme::BG_SURFACE.linear_multiply(h_t), theme::BG_ELEVATED, a_t);
                        ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
                        if a_t > 0.2 {
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(5),
                                Stroke::new(1.0_f32, theme::BORDER_STRONG.linear_multiply(a_t)),
                                StrokeKind::Inside,
                            );
                        }
                    }
                    let fg = theme::lerp_color(
                        theme::lerp_color(theme::TEXT_MUTED, theme::TEXT_PRIMARY, h_t),
                        Color32::WHITE,
                        a_t,
                    );
                    ui.painter().text(rect.center(), Align2::CENTER_CENTER, *lbl, FontId::proportional(11.0), fg);
                    if resp.clicked() && !is_active {
                        *active = *val;
                        changed = true;
                    }
                }
            });
        });
    changed
}

/// Elevated dark studio card section with animated chevron header.
pub fn section_card(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    title: &str,
    default_open: bool,
    add_body: impl FnOnce(&mut Ui),
) {
    let id = ui.make_persistent_id(id_salt);
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(default_open);

    egui::Frame::new()
        .fill(theme::BG_CARD)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(9, 7))
        .show(ui, |ui| {
            let (hdr_rect, hdr_resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::click());
            if hdr_resp.clicked() {
                open = !open;
                ui.ctx().data_mut(|d| d.insert_temp(id, open));
            }
            let hov_t = ui.ctx().animate_bool_with_time(id.with("hov"), hdr_resp.hovered(), 0.1);
            let fg = theme::lerp_color(theme::TEXT_SECONDARY, Color32::WHITE, hov_t);
            draw_icon(
                ui.painter(),
                Pos2::new(hdr_rect.left() + 6.0, hdr_rect.center().y),
                12.0,
                if open { Icon::ChevronDown } else { Icon::ChevronRight },
                fg,
            );
            ui.painter().text(
                Pos2::new(hdr_rect.left() + 18.0, hdr_rect.center().y),
                Align2::LEFT_CENTER,
                title.to_uppercase(),
                FontId::proportional(10.0),
                fg,
            );

            if open {
                ui.add_space(4.0);
                add_body(ui);
            }
        });
    ui.add_space(5.0);
}

/// Sleek modern studio scrubbable progress-pill slider with optional keyframe diamond button.
/// Returns `(value_changed, keyframe_toggled)`.
#[allow(clippy::too_many_arguments)]
pub fn scrub_slider(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    label: &str,
    value: &mut f32,
    range: RangeInclusive<f32>,
    default_val: f32,
    suffix: &str,
    keyframed: Option<bool>,
) -> (bool, bool) {
    let mut changed = false;
    let mut kf_toggled = false;
    let id = ui.id().with(id_salt);
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(1e-6);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let lbl_w = 68.0;
        ui.allocate_ui(Vec2::new(lbl_w, 22.0), |ui| {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(label).size(11.0).color(theme::TEXT_SECONDARY));
            });
        });

        let kf_reserve = if keyframed.is_some() { 20.0 } else { 0.0 };
        let bar_w = (ui.available_width() - kf_reserve).max(70.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(bar_w, 22.0), Sense::click_and_drag());

        let hov_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered() || resp.dragged(), 0.10);
        let bg = theme::lerp_color(theme::BG_APP, theme::BG_SURFACE, hov_t * 0.65);
        let border = theme::lerp_color(theme::BORDER, theme::ACCENT, hov_t * 0.85);

        ui.painter().rect_filled(rect, CornerRadius::same(5), bg);

        let frac = ((*value - min) / span).clamp(0.0, 1.0);
        let fill_w = (rect.width() * frac).max(if frac > 0.001 { 3.0 } else { 0.0 });
        if fill_w > 0.0 {
            let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
            ui.painter().rect_filled(
                fill_rect,
                CornerRadius::same(5),
                Color32::from_rgba_unmultiplied(59, 130, 246, (58.0 + hov_t * 42.0) as u8),
            );
            // Crisp glowing cap line at current value position.
            let lx = (rect.left() + fill_w).min(rect.right() - 1.0);
            ui.painter().line_segment(
                [Pos2::new(lx, rect.top() + 3.0), Pos2::new(lx, rect.bottom() - 3.0)],
                Stroke::new(2.0_f32, theme::ACCENT_GLOW),
            );
        }
        ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0_f32, border), StrokeKind::Inside);

        // Dragging scrubs value smoothly; right-click resets to default.
        if resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                let u = ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
                *value = min + u * span;
                changed = true;
            }
        } else if resp.secondary_clicked() {
            *value = default_val;
            changed = true;
        }

        let txt = if span >= 10.0 {
            format!("{:.1}{suffix}", *value)
        } else {
            format!("{:.2}{suffix}", *value)
        };
        ui.painter().text(
            Pos2::new(rect.right() - 7.0, rect.center().y),
            Align2::RIGHT_CENTER,
            txt,
            FontId::monospace(10.5),
            if hov_t > 0.2 { Color32::WHITE } else { theme::TEXT_PRIMARY },
        );

        // Optional Keyframe Diamond toggle button.
        if let Some(is_kf) = keyframed {
            let (kr, kresp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
            let c = kr.center();
            let rad = if kresp.hovered() { 5.2 } else { 4.2 };
            let pts = vec![
                Pos2::new(c.x, c.y - rad),
                Pos2::new(c.x + rad, c.y),
                Pos2::new(c.x, c.y + rad),
                Pos2::new(c.x - rad, c.y),
            ];
            if is_kf {
                ui.painter().add(egui::Shape::convex_polygon(pts, theme::GOLD, Stroke::NONE));
            } else {
                let col = if kresp.hovered() { theme::GOLD } else { theme::TEXT_MUTED };
                ui.painter().add(egui::Shape::closed_line(pts, Stroke::new(1.2_f32, col)));
            }
            if kresp.on_hover_text("Toggle keyframe at playhead").clicked() {
                kf_toggled = true;
            }
        }
    });
    (changed, kf_toggled)
}
