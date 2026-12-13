use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Pos2, Rect, RichText, Sense,
    Stroke, Style, Ui, Vec2, Visuals,
};

// Discord / Antigravity matte dark charcoal palette
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(20, 21, 25);       // #141519
pub const BG_TOPBAR: Color32 = Color32::from_rgb(24, 25, 30);        // #18191E
pub const BG_CANVAS: Color32 = Color32::from_rgb(26, 27, 32);        // #1A1B20
pub const BG_CARD: Color32 = Color32::from_rgb(34, 36, 43);          // #22242B
pub const BG_CARD_ELEVATED: Color32 = Color32::from_rgb(40, 43, 52); // #282B34
pub const BG_RECESSED: Color32 = Color32::from_rgb(17, 18, 22);      // #111216
pub const BG_BUTTON: Color32 = Color32::from_rgb(43, 46, 56);        // #2B2E38
pub const BG_BUTTON_HOVER: Color32 = Color32::from_rgb(53, 57, 69);  // #353945
pub const BG_NAV_ACTIVE: Color32 = Color32::from_rgb(41, 45, 58);    // #292D3A

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(45, 48, 58);    // #2D303A
pub const BORDER_STRONG: Color32 = Color32::from_rgb(62, 66, 80);    // #3E4250

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(242, 243, 245);  // #F2F3F5
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(181, 186, 193);// #B5BAC1
pub const TEXT_MUTED: Color32 = Color32::from_rgb(132, 138, 150);    // #848A96

// Refined accents: Antigravity/Discord indigo-blue + warm GW2 gold
pub const ACCENT: Color32 = Color32::from_rgb(110, 139, 255);        // #6E8BFF
pub const GOLD: Color32 = Color32::from_rgb(230, 186, 84);           // #E6BA54
pub const PRISMATIC: Color32 = Color32::from_rgb(92, 184, 255);      // #5CB8FF
pub const SUCCESS: Color32 = Color32::from_rgb(66, 196, 118);        // #42C476
pub const WARNING: Color32 = Color32::from_rgb(242, 169, 59);        // #F2A93B
pub const DANGER: Color32 = Color32::from_rgb(242, 95, 92);          // #F25F5C

/// Loads native Windows `Segoe UI` (if available) for crisp Discord/Antigravity typography,
/// and locks `egui` into our matte dark theme across both Light/Dark slots.
pub fn apply_theme(ctx: &egui::Context) {
    install_native_fonts(ctx);

    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.panel_fill = BG_CANVAS;
    visuals.window_fill = BG_CARD;
    visuals.extreme_bg_color = BG_RECESSED;
    visuals.faint_bg_color = BG_CARD_ELEVATED;
    visuals.code_bg_color = BG_RECESSED;
    visuals.hyperlink_color = ACCENT;
    visuals.warn_fg_color = WARNING;
    visuals.error_fg_color = DANGER;
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.window_corner_radius = CornerRadius::same(10);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(110, 139, 255, 58);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.weak_bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = BG_BUTTON;
    visuals.widgets.inactive.weak_bg_fill = BG_BUTTON;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

    visuals.widgets.hovered.bg_fill = BG_BUTTON_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_BUTTON_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

    visuals.widgets.active.bg_fill = BG_NAV_ACTIVE;
    visuals.widgets.active.weak_bg_fill = BG_NAV_ACTIVE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(7);

    visuals.widgets.open.bg_fill = BG_BUTTON_HOVER;
    visuals.widgets.open.weak_bg_fill = BG_BUTTON_HOVER;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.open.corner_radius = CornerRadius::same(7);

    let mut style = Style {
        visuals,
        ..Style::default()
    };
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.floating = true;

    ctx.options_mut(|o| {
        o.theme_preference = egui::ThemePreference::Dark;
    });
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
}

fn install_native_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    #[cfg(windows)]
    {
        let candidates = [
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\SegUIVar.ttf",
        ];
        for path in candidates {
            if let Ok(bytes) = std::fs::read(path) {
                fonts
                    .font_data
                    .insert("segoe_ui".to_owned(), Arc::new(FontData::from_owned(bytes)));
                if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
                    family.insert(0, "segoe_ui".to_owned());
                }
                break;
            }
        }
    }

    ctx.set_fonts(fonts);
}

/// Renders a refined soft-tinted pill badge (Discord / Antigravity style).
pub fn pill(ui: &mut Ui, text: &str, color: Color32) {
    let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26);
    let border = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 88);
    egui::Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(9, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).strong().color(color));
        });
}

/// Renders a soft pill with a live painted status dot.
pub fn status_pill(ui: &mut Ui, text: &str, dot_color: Color32) {
    let fill = Color32::from_rgba_unmultiplied(dot_color.r(), dot_color.g(), dot_color.b(), 22);
    let border = Color32::from_rgba_unmultiplied(dot_color.r(), dot_color.g(), dot_color.b(), 80);
    egui::Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                status_dot(ui, dot_color, 7.0);
                ui.label(RichText::new(text).size(11.5).strong().color(dot_color));
            });
        });
}

/// Paints a crisp circular status indicator.
pub fn status_dot(ui: &mut Ui, color: Color32, diameter: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
    ui.painter().circle_filled(rect.center(), diameter * 0.5, color);
}

/// Renders a clean Discord/Antigravity card surface.
pub fn card_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(16))
}

/// Renders a card with a subtle colored left status stripe (for objectives & alerts).
pub fn accent_card(ui: &mut Ui, stripe_color: Color32, add_contents: impl FnOnce(&mut Ui)) {
    let resp = egui::Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin {
            left: 16,
            right: 14,
            top: 12,
            bottom: 12,
        })
        .show(ui, add_contents);

    let r = resp.response.rect;
    let stripe = Rect::from_min_max(
        Pos2::new(r.left() + 1.0, r.top() + 8.0),
        Pos2::new(r.left() + 4.0, r.bottom() - 8.0),
    );
    ui.painter()
        .rect_filled(stripe, CornerRadius::same(2), stripe_color);
}

/// Renders an uppercase muted section header (Discord/Antigravity style).
pub fn section_label(ui: &mut Ui, title: &str) {
    ui.label(
        RichText::new(title.to_uppercase())
            .size(11.0)
            .strong()
            .color(TEXT_MUTED),
    );
}

/// Primary accent button (Indigo-blue Discord/Antigravity CTA).
pub fn primary_button(ui: &mut Ui, label: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
        .fill(Color32::from_rgb(76, 102, 224))
        .stroke(Stroke::new(1.0_f32, ACCENT))
        .corner_radius(CornerRadius::same(7));
    ui.add(btn)
}

/// Draws a sleek slim progress bar (8px height) with optional GW3 reward milestone ticks.
pub fn slim_progress_bar(
    ui: &mut Ui,
    ratio: f32,
    fill_color: Color32,
    height: f32,
    milestone_ratios: &[f32],
) {
    let clamped = ratio.clamp(0.0, 1.0);
    let desired = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
    let radius = CornerRadius::same((height * 0.5) as u8);
    let painter = ui.painter();

    // Recessed track
    painter.rect_filled(rect, radius, BG_RECESSED);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, BORDER_SUBTLE),
        egui::StrokeKind::Inside,
    );

    // Filled progress
    if clamped > 0.0 {
        let fill_width = (rect.width() * clamped).max(height);
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_width.min(rect.width()), height));
        painter.rect_filled(fill_rect, radius, fill_color);
    }

    // Subtle milestone tick notches (e.g. 7/14/21/28/35 GW3 reward tiers)
    for &m in milestone_ratios {
        if m > 0.0 && m < 1.0 {
            let x = rect.left() + rect.width() * m;
            painter.line_segment(
                [Pos2::new(x, rect.top() + 1.0), Pos2::new(x, rect.bottom() - 1.0)],
                Stroke::new(1.5_f32, BG_CARD),
            );
        }
    }
}
