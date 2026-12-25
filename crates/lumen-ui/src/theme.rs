use egui::{Color32, CornerRadius, FontId, Margin, Stroke, Style, Vec2, Visuals};

pub const BG_APP: Color32 = Color32::from_rgb(14, 16, 20);       // #0E1014
pub const BG_PANEL: Color32 = Color32::from_rgb(21, 24, 32);     // #151820
pub const BG_SURFACE: Color32 = Color32::from_rgb(28, 32, 43);   // #1C202B
pub const BG_ELEVATED: Color32 = Color32::from_rgb(36, 41, 54);  // #242936
pub const BORDER: Color32 = Color32::from_rgb(38, 43, 56);       // #262B38
pub const BORDER_STRONG: Color32 = Color32::from_rgb(56, 63, 82);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(237, 240, 246);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(154, 164, 184);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(104, 114, 134);

pub const ACCENT: Color32 = Color32::from_rgb(59, 130, 246);     // #3B82F6
pub const ACCENT_SOFT: Color32 = Color32::from_rgba_premultiplied(24, 48, 88, 255);
pub const GOLD: Color32 = Color32::from_rgb(245, 158, 11);       // #F59E0B
pub const GREEN: Color32 = Color32::from_rgb(16, 185, 129);      // #10B981
pub const RED: Color32 = Color32::from_rgb(244, 63, 94);         // #F43F5E
pub const PURPLE: Color32 = Color32::from_rgb(168, 85, 247);     // #A855F7
pub const TEAL: Color32 = Color32::from_rgb(20, 184, 166);       // #14B8A6

pub fn apply_lumen_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.panel_fill = BG_PANEL;
    visuals.window_fill = BG_SURFACE;
    visuals.faint_bg_color = BG_APP;
    visuals.extreme_bg_color = BG_APP;
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(150),
    };

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(59, 130, 246, 80);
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
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = ACCENT_SOFT;
    visuals.widgets.active.weak_bg_fill = ACCENT_SOFT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    let mut style = Style {
        visuals,
        ..Default::default()
    };
    style.spacing.item_spacing = Vec2::new(6.0, 5.0);
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    style.spacing.window_margin = Margin::same(10);
    style.spacing.indent = 12.0;
    style.spacing.slider_width = 110.0;
    style.spacing.interact_size = Vec2::new(36.0, 22.0);
    ctx.set_style(style);
}

pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 32);
    let border = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 110);
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(99))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).font(FontId::proportional(10.5)).color(color).strong());
        });
}

pub fn section_header(ui: &mut egui::Ui, title: &str) {
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(title.to_uppercase())
            .font(FontId::proportional(10.5))
            .color(TEXT_MUTED)
            .strong(),
    );
    ui.separator();
}

pub fn pill_button(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let fill = if active { ACCENT } else { BG_SURFACE };
    let text_col = if active { Color32::WHITE } else { TEXT_SECONDARY };
    let stroke = if active {
        Stroke::new(1.0_f32, ACCENT)
    } else {
        Stroke::new(1.0_f32, BORDER)
    };
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(11.5).color(text_col).strong())
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(6)),
    )
}

pub fn to_egui_color(c: lumen_model::ColorRgba) -> Color32 {
    let [r, g, b, a] = c.to_u8();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

pub fn from_egui_color(c: Color32) -> lumen_model::ColorRgba {
    lumen_model::ColorRgba::from_u8(c.r(), c.g(), c.b(), c.a())
}
