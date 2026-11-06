//! Farben, Schriften und wiederverwendbare Widgets.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Margin, RichText, Stroke, Vec2};
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(0x0e, 0x10, 0x15);
pub const PANEL: Color32 = Color32::from_rgb(0x14, 0x17, 0x1f);
pub const CARD: Color32 = Color32::from_rgb(0x1a, 0x1e, 0x29);
pub const CARD_HOVER: Color32 = Color32::from_rgb(0x21, 0x26, 0x34);
pub const BORDER: Color32 = Color32::from_rgb(0x2a, 0x30, 0x40);
pub const ACCENT: Color32 = Color32::from_rgb(0xff, 0x5a, 0x1f);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x5a, 0x2a, 0x18);
pub const TORBOX: Color32 = Color32::from_rgb(0x8b, 0x6c, 0xff);
pub const YOUTUBE: Color32 = Color32::from_rgb(0xe5, 0x2d, 0x27);
pub const GDRIVE: Color32 = Color32::from_rgb(0x1e, 0x8e, 0x5a);
pub const GREEN: Color32 = Color32::from_rgb(0x34, 0xd3, 0x99);
pub const RED: Color32 = Color32::from_rgb(0xf8, 0x71, 0x71);
pub const YELLOW: Color32 = Color32::from_rgb(0xfb, 0xbf, 0x24);
pub const BLUE: Color32 = Color32::from_rgb(0x60, 0xa5, 0xfa);
pub const TEXT: Color32 = Color32::from_rgb(0xe8, 0xea, 0xf0);
pub const MUTED: Color32 = Color32::from_rgb(0x8d, 0x95, 0xa8);

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(0x0b, 0x0d, 0x12);
    v.faint_bg_color = Color32::from_rgb(0x17, 0x1b, 0x24);
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = ACCENT_DIM;
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.striped = true;

    let r = CornerRadius::same(7);
    v.widgets.noninteractive.bg_fill = CARD;
    v.widgets.noninteractive.weak_bg_fill = CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.noninteractive.corner_radius = r;

    v.widgets.inactive.bg_fill = Color32::from_rgb(0x23, 0x28, 0x36);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x23, 0x28, 0x36);
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.corner_radius = r;

    v.widgets.hovered.bg_fill = Color32::from_rgb(0x2d, 0x33, 0x45);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x2d, 0x33, 0x45);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x44, 0x4c, 0x63));
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    v.widgets.hovered.corner_radius = r;

    v.widgets.active.bg_fill = ACCENT_DIM;
    v.widgets.active.weak_bg_fill = ACCENT_DIM;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    v.widgets.active.corner_radius = r;

    v.widgets.open = v.widgets.hovered;

    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = Vec2::new(8.0, 8.0);
        s.spacing.button_padding = Vec2::new(12.0, 6.0);
        s.spacing.interact_size.y = 28.0;
        s.spacing.window_margin = Margin::same(14);
        s.spacing.scroll.bar_width = 8.0;
        use egui::{FontId, TextStyle};
        s.text_styles.insert(TextStyle::Body, FontId::proportional(14.5));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(14.5));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
        s.text_styles.insert(TextStyle::Heading, FontId::proportional(22.0));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.0));
    });
}

/// Unter Windows Segoe UI als Hauptschrift + Fallbacks für Japanisch/Chinesisch/Koreanisch.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let candidates: [(&str, &str, bool); 6] = [
        ("segoe", r"C:\Windows\Fonts\segoeui.ttf", true),
        ("segoe_sym", r"C:\Windows\Fonts\seguisym.ttf", false),
        ("yugoth", r"C:\Windows\Fonts\YuGothM.ttc", false),
        ("msyh", r"C:\Windows\Fonts\msyh.ttc", false),
        ("malgun", r"C:\Windows\Fonts\malgun.ttf", false),
        ("noto_cjk", "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", false),
    ];
    for (name, path, primary) in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_owned(bytes)));
            let fam = fonts.families.entry(FontFamily::Proportional).or_default();
            if primary {
                fam.insert(0, name.to_string());
            } else {
                fam.push(name.to_string());
            }
            fonts.families.entry(FontFamily::Monospace).or_default().push(name.to_string());
        }
    }
    ctx.set_fonts(fonts);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(10))
}

pub fn section_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
}

pub fn accent_button(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text.into()).color(Color32::WHITE).strong())
            .fill(ACCENT)
            .corner_radius(CornerRadius::same(7)),
    )
}

pub fn colored_button(ui: &mut egui::Ui, text: impl Into<String>, color: Color32) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text.into()).color(Color32::WHITE).strong())
            .fill(color)
            .corner_radius(CornerRadius::same(7)),
    )
}

pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(11.5), color);
    let size = galley.size() + Vec2::new(12.0, 4.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(5), color.gamma_multiply(0.16), Stroke::new(1.0, color.gamma_multiply(0.55)), egui::StrokeKind::Inside);
    p.galley(rect.center() - galley.size() / 2.0, galley, color);
}

pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).color(MUTED)
}

pub fn heading(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(title).size(24.0).strong());
    if !subtitle.is_empty() {
        ui.label(muted(subtitle));
    }
    ui.add_space(6.0);
}

/// Große Suchleiste. Gibt true zurück, wenn gesucht werden soll.
pub fn search_bar(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32) -> bool {
    let resp = ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .desired_width(width)
            .font(egui::FontId::proportional(16.0))
            .margin(Margin::symmetric(12, 8)),
    );
    resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

pub fn empty_state(ui: &mut egui::Ui, icon: &str, title: &str, text: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(60.0);
        ui.label(RichText::new(icon).size(48.0).color(MUTED));
        ui.add_space(8.0);
        ui.label(RichText::new(title).size(18.0).strong());
        ui.label(muted(text));
    });
}

/// Fortschrittsbalken in Akzentfarbe.
pub fn progress(ui: &mut egui::Ui, frac: f32, color: Color32, text: Option<String>) {
    let mut bar = egui::ProgressBar::new(frac.clamp(0.0, 1.0)).fill(color).corner_radius(CornerRadius::same(4));
    if let Some(t) = text {
        bar = bar.text(t);
    }
    ui.add(bar);
}

/// App-Icon (Wellenform-Logo) als RGBA.
pub fn app_icon() -> egui::IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let bars = [0.35f32, 0.6, 0.9, 0.7, 1.0, 0.55, 0.8, 0.4];
    for y in 0..size {
        for x in 0..size {
            let i = ((y * size + x) * 4) as usize;
            // abgerundetes Quadrat
            let (fx, fy) = (x as f32 - 31.5, y as f32 - 31.5);
            let r = 14.0;
            let dx = (fx.abs() - (32.0 - r)).max(0.0);
            let dy = (fy.abs() - (32.0 - r)).max(0.0);
            if dx * dx + dy * dy > r * r {
                continue;
            }
            let t = y as f32 / size as f32;
            let (mut cr, mut cg, mut cb) = (
                (255.0 * (1.0 - t) + 139.0 * t) as u8,
                (90.0 * (1.0 - t) + 108.0 * t) as u8,
                (31.0 * (1.0 - t) + 255.0 * t) as u8,
            );
            // Balken
            let bx = x as i32 - 10;
            if (0..44).contains(&bx) && bx % 6 < 4 {
                let h = bars[(bx / 6) as usize % bars.len()] * 36.0;
                if (fy).abs() < h / 2.0 {
                    cr = 255;
                    cg = 255;
                    cb = 255;
                }
            }
            rgba[i] = cr;
            rgba[i + 1] = cg;
            rgba[i + 2] = cb;
            rgba[i + 3] = 255;
        }
    }
    egui::IconData { rgba, width: size, height: size }
}
