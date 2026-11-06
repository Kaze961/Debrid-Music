//! Farben, Schriften und wiederverwendbare Widgets – Look von „Debrid Downloader“:
//! tiefes Blauschwarz mit Cyan als Akzent, Quellen behalten ihre Markenfarben.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText, Stroke, Vec2};
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(0x0b, 0x0e, 0x14);
pub const PANEL: Color32 = Color32::from_rgb(0x10, 0x14, 0x1c);
pub const CARD: Color32 = Color32::from_rgb(0x15, 0x1a, 0x24);
pub const CARD_HOVER: Color32 = Color32::from_rgb(0x1b, 0x21, 0x2e);
pub const BORDER: Color32 = Color32::from_rgb(0x23, 0x2b, 0x3a);
/// Hauptakzent (Cyan)
pub const ACCENT: Color32 = Color32::from_rgb(0x22, 0xc3, 0xe6);
/// Zweiter Ton für Verläufe (Blau)
pub const ACCENT_2: Color32 = Color32::from_rgb(0x3b, 0x6c, 0xf6);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x0e, 0x34, 0x40);
/// Dunkle Schrift auf Akzentflächen
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x04, 0x16, 0x1d);

// Markenfarben der Quellen
pub const SOUNDCLOUD: Color32 = Color32::from_rgb(0xff, 0x6a, 0x2b);
pub const TORBOX: Color32 = Color32::from_rgb(0x9b, 0x7b, 0xff);
pub const YOUTUBE: Color32 = Color32::from_rgb(0xe8, 0x33, 0x2d);
pub const GDRIVE: Color32 = Color32::from_rgb(0x1f, 0x9d, 0x63);

pub const GREEN: Color32 = Color32::from_rgb(0x3d, 0xdc, 0x97);
pub const RED: Color32 = Color32::from_rgb(0xf8, 0x71, 0x71);
pub const YELLOW: Color32 = Color32::from_rgb(0xfb, 0xbf, 0x24);
pub const BLUE: Color32 = Color32::from_rgb(0x93, 0xa5, 0xff);
pub const TEXT: Color32 = Color32::from_rgb(0xe6, 0xe9, 0xf0);
pub const MUTED: Color32 = Color32::from_rgb(0x8a, 0x93, 0xa6);

/// Schriftfamilie für Überschriften (Segoe UI Semibold, sonst normale Schrift)
pub fn strong_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(0x08, 0x0a, 0x0f);
    v.faint_bg_color = Color32::from_rgb(0x13, 0x17, 0x20);
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = ACCENT_DIM;
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.striped = true;
    v.text_cursor.stroke = Stroke::new(2.0, ACCENT);

    let r = CornerRadius::same(8);
    v.widgets.noninteractive.bg_fill = CARD;
    v.widgets.noninteractive.weak_bg_fill = CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.noninteractive.corner_radius = r;

    let btn = Color32::from_rgb(0x1d, 0x23, 0x31);
    v.widgets.inactive.bg_fill = btn;
    v.widgets.inactive.weak_bg_fill = btn;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x26, 0x2e, 0x3e));
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.corner_radius = r;

    let hov = Color32::from_rgb(0x25, 0x2d, 0x3e);
    v.widgets.hovered.bg_fill = hov;
    v.widgets.hovered.weak_bg_fill = hov;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT.gamma_multiply(0.55));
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
        s.spacing.button_padding = Vec2::new(14.0, 7.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.window_margin = Margin::same(16);
        s.spacing.scroll.bar_width = 6.0;
        s.spacing.scroll.floating = true;
        use egui::TextStyle;
        s.text_styles.insert(TextStyle::Body, FontId::proportional(14.5));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(14.0));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
        s.text_styles.insert(TextStyle::Heading, strong_font(24.0));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.0));
    });
}

/// Unter Windows Segoe UI (Variable) als Hauptschrift + Fallbacks für Symbole und CJK.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut primary_set = false;
    let candidates: [(&str, &str, bool); 7] = [
        ("segoe_var", r"C:\Windows\Fonts\SegUIVar.ttf", true),
        ("segoe", r"C:\Windows\Fonts\segoeui.ttf", true),
        ("segoe_sym", r"C:\Windows\Fonts\seguisym.ttf", false),
        ("yugoth", r"C:\Windows\Fonts\YuGothM.ttc", false),
        ("msyh", r"C:\Windows\Fonts\msyh.ttc", false),
        ("malgun", r"C:\Windows\Fonts\malgun.ttf", false),
        ("noto_cjk", "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", false),
    ];
    for (name, path, primary) in candidates {
        if primary && primary_set {
            continue;
        }
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_owned(bytes)));
            let fam = fonts.families.entry(FontFamily::Proportional).or_default();
            if primary {
                fam.insert(0, name.to_string());
                primary_set = true;
            } else {
                fam.push(name.to_string());
            }
            fonts.families.entry(FontFamily::Monospace).or_default().push(name.to_string());
        }
    }
    // Halbfett für Überschriften; fällt auf die normale Schriftliste zurück
    let mut semibold = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\seguisb.ttf") {
        fonts.font_data.insert("segoe_sb".into(), Arc::new(FontData::from_owned(bytes)));
        semibold.insert(0, "segoe_sb".into());
    }
    fonts.families.insert(FontFamily::Name("semibold".into()), semibold);
    ctx.set_fonts(fonts);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
}

pub fn section_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(18))
}

pub fn accent_button(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text.into()).color(ON_ACCENT).font(strong_font(14.0)))
            .fill(ACCENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8)),
    )
}

pub fn colored_button(ui: &mut egui::Ui, text: impl Into<String>, color: Color32) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text.into()).color(Color32::WHITE).font(strong_font(14.0)))
            .fill(color)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8)),
    )
}

pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), strong_font(11.0), color);
    let size = galley.size() + Vec2::new(14.0, 5.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(255), color.gamma_multiply(0.14), Stroke::new(1.0, color.gamma_multiply(0.45)), egui::StrokeKind::Inside);
    p.galley(rect.center() - galley.size() / 2.0, galley, color);
}

pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).color(MUTED)
}

pub fn heading(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).font(strong_font(26.0)).color(Color32::WHITE));
    if !subtitle.is_empty() {
        ui.label(muted(subtitle));
    }
    ui.add_space(8.0);
}

/// Große Suchleiste. Gibt true zurück, wenn gesucht werden soll.
pub fn search_bar(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32) -> bool {
    let resp = ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(format!("🔍  {hint}"))
            .desired_width(width)
            .font(FontId::proportional(16.0))
            .margin(Margin::symmetric(14, 9)),
    );
    resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

pub fn empty_state(ui: &mut egui::Ui, icon: &str, title: &str, text: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(70.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(76.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 38.0, ACCENT.gamma_multiply(0.08));
        ui.painter().circle_stroke(rect.center(), 38.0, Stroke::new(1.0, ACCENT.gamma_multiply(0.25)));
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, icon, FontId::proportional(32.0), ACCENT);
        ui.add_space(12.0);
        ui.label(RichText::new(title).font(strong_font(19.0)));
        ui.label(muted(text));
    });
}

/// Fortschrittsbalken in der Farbe der Quelle.
pub fn progress(ui: &mut egui::Ui, frac: f32, color: Color32, text: Option<String>) {
    let mut bar = egui::ProgressBar::new(frac.clamp(0.0, 1.0)).fill(color).corner_radius(CornerRadius::same(255)).desired_height(16.0);
    if let Some(t) = text {
        bar = bar.text(RichText::new(t).size(11.5));
    }
    ui.add(bar);
}

/// Logo zeichnen: abgerundetes Cyan-Quadrat mit Download-Pfeil.
pub fn paint_logo(p: &egui::Painter, rect: egui::Rect) {
    p.rect_filled(rect, CornerRadius::same((rect.width() * 0.28) as u8), ACCENT);
    let c = rect.center();
    let s = rect.width();
    let st = Stroke::new((s * 0.085).max(2.0), ON_ACCENT);
    let top = c.y - s * 0.24;
    let tip = c.y + s * 0.10;
    p.line_segment([egui::pos2(c.x, top), egui::pos2(c.x, tip)], st);
    p.line_segment([egui::pos2(c.x - s * 0.16, tip - s * 0.15), egui::pos2(c.x, tip)], st);
    p.line_segment([egui::pos2(c.x + s * 0.16, tip - s * 0.15), egui::pos2(c.x, tip)], st);
    let base = c.y + s * 0.25;
    p.line_segment([egui::pos2(c.x - s * 0.22, base), egui::pos2(c.x + s * 0.22, base)], st);
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// App-Icon (Taskleiste/Fenster) als RGBA – gleiches Motiv wie `paint_logo`.
pub fn app_icon() -> egui::IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let dark = [ON_ACCENT.r(), ON_ACCENT.g(), ON_ACCENT.b()];
    // Abstand eines Punkts zu einer Strecke
    let seg = |px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32| {
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        let (qx, qy) = (ax + t * dx - px, ay + t * dy - py);
        (qx * qx + qy * qy).sqrt()
    };
    for y in 0..size {
        for x in 0..size {
            let i = ((y * size + x) * 4) as usize;
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // abgerundetes Quadrat mit Kantenglättung
            let r = 16.0;
            let dx = ((fx - 32.0).abs() - (32.0 - r)).max(0.0);
            let dy = ((fy - 32.0).abs() - (32.0 - r)).max(0.0);
            let edge = r - (dx * dx + dy * dy).sqrt();
            if edge <= -0.5 {
                continue;
            }
            let alpha = (edge + 0.5).clamp(0.0, 1.0);
            let t = (fx + fy) / 128.0;
            let c = lerp(ACCENT, ACCENT_2, t);
            let mut px = [c.r() as f32, c.g() as f32, c.b() as f32];
            // Pfeil + Ablage
            let w = 3.0;
            let d = seg(fx, fy, 32.0, 15.0, 32.0, 38.0)
                .min(seg(fx, fy, 22.0, 28.5, 32.0, 38.0))
                .min(seg(fx, fy, 42.0, 28.5, 32.0, 38.0))
                .min(seg(fx, fy, 18.0, 48.0, 46.0, 48.0));
            let cover = (w - d + 0.5).clamp(0.0, 1.0);
            for k in 0..3 {
                px[k] = px[k] * (1.0 - cover) + dark[k] as f32 * cover;
            }
            rgba[i] = px[0] as u8;
            rgba[i + 1] = px[1] as u8;
            rgba[i + 2] = px[2] as u8;
            rgba[i + 3] = (alpha * 255.0) as u8;
        }
    }
    egui::IconData { rgba, width: size, height: size }
}
