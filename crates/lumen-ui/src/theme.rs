use egui::{Color32, CornerRadius, FontId, Margin, Sense, Stroke, Style, Vec2, Visuals};

// Refined modern dark-studio palette (Linear / DaVinci Resolve / Figma aesthetic)
pub const BG_APP: Color32 = Color32::from_rgb(11, 13, 18);        // #0B0D12
pub const BG_PANEL: Color32 = Color32::from_rgb(18, 21, 29);      // #12151D
pub const BG_CARD: Color32 = Color32::from_rgb(23, 27, 36);       // #171B24
pub const BG_SURFACE: Color32 = Color32::from_rgb(29, 34, 48);    // #1D2230
pub const BG_ELEVATED: Color32 = Color32::from_rgb(37, 43, 59);   // #252B3B
pub const BORDER: Color32 = Color32::from_rgb(38, 44, 59);        // #262C3B
pub const BORDER_STRONG: Color32 = Color32::from_rgb(56, 65, 88); // #384158

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(236, 240, 248);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(152, 162, 184);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(98, 108, 128);

pub const ACCENT: Color32 = Color32::from_rgb(59, 130, 246);      // #3B82F6
pub const ACCENT_GLOW: Color32 = Color32::from_rgb(96, 165, 250); // #60A5FA
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(24, 44, 82);
pub const GOLD: Color32 = Color32::from_rgb(245, 158, 11);        // #F59E0B
pub const GREEN: Color32 = Color32::from_rgb(16, 185, 129);       // #10B981
pub const RED: Color32 = Color32::from_rgb(244, 63, 94);          // #F43F5E
pub const PURPLE: Color32 = Color32::from_rgb(168, 85, 247);      // #A855F7
pub const TEAL: Color32 = Color32::from_rgb(20, 184, 166);        // #14B8A6
pub const CYAN: Color32 = Color32::from_rgb(56, 189, 248);        // #38BDF8

pub fn apply_lumen_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.panel_fill = BG_PANEL;
    visuals.window_fill = BG_CARD;
    visuals.faint_bg_color = BG_APP;
    visuals.extreme_bg_color = BG_APP;
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(170),
    };

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(59, 130, 246, 75);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = BG_SURFACE;
    visuals.widgets.inactive.weak_bg_fill = BG_SURFACE;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = BG_ELEVATED;
    visuals.widgets.hovered.weak_bg_fill = BG_ELEVATED;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = ACCENT_SOFT;
    visuals.widgets.active.weak_bg_fill = ACCENT_SOFT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.slider_trailing_fill = true;

    let mut style = Style {
        visuals,
        ..Default::default()
    };
    style.animation_time = 0.14;
    style.spacing.item_spacing = Vec2::new(6.0, 5.0);
    style.spacing.button_padding = Vec2::new(9.0, 4.0);
    style.spacing.window_margin = Margin::same(10);
    style.spacing.indent = 10.0;
    style.spacing.slider_width = 120.0;
    style.spacing.interact_size = Vec2::new(34.0, 22.0);
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.bar_inner_margin = 2.0;
    style.spacing.scroll.floating = true;
    ctx.set_style(style);
}

#[inline]
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t).round() as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t).round() as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t).round() as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t).round() as u8,
    )
}

pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28);
    let border = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 100);
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(99))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).font(FontId::proportional(10.0)).color(color).strong());
        });
}

pub fn section_header(ui: &mut egui::Ui, title: &str) {
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(title.to_uppercase())
            .font(FontId::proportional(9.8))
            .color(TEXT_MUTED)
            .strong(),
    );
    ui.add_space(2.0);
}

/// Smooth animated pill button with hover & active transitions.
pub fn pill_button(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::proportional(11.5),
        Color32::WHITE,
    );
    let size = Vec2::new(galley.size().x + 18.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let id = ui.id().with(("pill", label));
    let active_t = ui.ctx().animate_bool_with_time(id.with("a"), active, 0.14);
    let hover_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.10);

    let bg = lerp_color(lerp_color(BG_SURFACE, BG_ELEVATED, hover_t), ACCENT, active_t);
    let border = lerp_color(lerp_color(BORDER, BORDER_STRONG, hover_t), ACCENT_GLOW, active_t * 0.7);
    let fg = lerp_color(lerp_color(TEXT_SECONDARY, TEXT_PRIMARY, hover_t), Color32::WHITE, active_t);

    ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
    ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.2),
        fg,
    );
    resp
}

pub fn to_egui_color(c: lumen_model::ColorRgba) -> Color32 {
    let [r, g, b, a] = c.to_u8();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

pub fn from_egui_color(c: Color32) -> lumen_model::ColorRgba {
    lumen_model::ColorRgba::from_u8(c.r(), c.g(), c.b(), c.a())
}
