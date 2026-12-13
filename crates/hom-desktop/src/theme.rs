use egui::{Color32, CornerRadius, Stroke, Style, Visuals};

pub const BG_PRIMARY: Color32 = Color32::from_rgb(15, 18, 26);
pub const BG_PANEL: Color32 = Color32::from_rgb(21, 25, 36);
pub const BG_CARD: Color32 = Color32::from_rgb(28, 33, 47);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(48, 56, 78);

pub const GOLD: Color32 = Color32::from_rgb(228, 185, 79);
pub const PRISMATIC: Color32 = Color32::from_rgb(86, 182, 247);
pub const SUCCESS: Color32 = Color32::from_rgb(67, 198, 122);
pub const WARNING: Color32 = Color32::from_rgb(245, 166, 35);
pub const DANGER: Color32 = Color32::from_rgb(232, 93, 93);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(152, 162, 184);

/// Applies a custom obsidian & GW2/GW3 gold/prismatic dark theme to `egui`.
pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG_PRIMARY;
    visuals.window_fill = BG_PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(11, 13, 20);
    visuals.faint_bg_color = BG_CARD;

    visuals.selection.bg_fill = Color32::from_rgb(55, 76, 114);
    visuals.selection.stroke = Stroke::new(1.0_f32, GOLD);

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(35, 41, 58);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(46, 55, 78);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, GOLD);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = Color32::from_rgb(56, 67, 94);
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, GOLD);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    let mut style = Style {
        visuals,
        ..Style::default()
    };
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    ctx.set_style(style);
}

/// Renders a compact colored pill badge.
pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 32);
    egui::Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, color))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.5).strong().color(color));
        });
}

/// Renders a styled card container.
pub fn card_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
}
