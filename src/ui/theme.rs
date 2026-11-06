//! Farben, Schriften, Icons und wiederverwendbare Widgets.
//!
//! Die Farben kommen aus der aktiven Palette (Theme). Die Funktionen heißen wie
//! früher die Konstanten (`ACCENT()`, `TEXT()` …), damit der UI-Code lesbar bleibt.

#![allow(non_snake_case)]

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText, Stroke, Vec2};
use std::cell::Cell;
use std::sync::Arc;

use crate::config::ThemeKind;

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub input: Color32,
    pub button: Color32,
    pub button_hover: Color32,
    pub accent: Color32,
    pub accent_2: Color32,
    pub accent_dim: Color32,
    pub on_accent: Color32,
    pub soundcloud: Color32,
    pub torbox: Color32,
    pub youtube: Color32,
    pub gdrive: Color32,
    pub green: Color32,
    pub red: Color32,
    pub yellow: Color32,
    pub blue: Color32,
    pub text: Color32,
    pub muted: Color32,
    /// Überschriften, aktive Einträge
    pub strong: Color32,
    pub shadow_alpha: u8,
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Standard: tiefes Blauschwarz mit Cyan
pub const DEBRID: Palette = Palette {
    dark: true,
    bg: rgb(0x0b0e14),
    panel: rgb(0x10141c),
    card: rgb(0x151a24),
    card_hover: rgb(0x1b212e),
    border: rgb(0x232b3a),
    input: rgb(0x080a0f),
    button: rgb(0x1d2331),
    button_hover: rgb(0x252d3e),
    accent: rgb(0x22c3e6),
    accent_2: rgb(0x3b6cf6),
    accent_dim: rgb(0x0e3440),
    on_accent: rgb(0x04161d),
    soundcloud: rgb(0xff6a2b),
    torbox: rgb(0x9b7bff),
    youtube: rgb(0xe8332d),
    gdrive: rgb(0x1f9d63),
    green: rgb(0x3ddc97),
    red: rgb(0xf87171),
    yellow: rgb(0xfbbf24),
    blue: rgb(0x93a5ff),
    text: rgb(0xe6e9f0),
    muted: rgb(0x8a93a6),
    strong: rgb(0xffffff),
    shadow_alpha: 120,
};

/// Komplett dunkel: reines Schwarz, neutrale Grautöne, heller Akzent (OLED)
pub const MIDNIGHT: Palette = Palette {
    dark: true,
    bg: rgb(0x000000),
    panel: rgb(0x060607),
    card: rgb(0x0d0d0f),
    card_hover: rgb(0x151517),
    border: rgb(0x1e1e22),
    input: rgb(0x000000),
    button: rgb(0x131316),
    button_hover: rgb(0x1c1c20),
    accent: rgb(0xe4e4e7),
    accent_2: rgb(0xa1a1aa),
    accent_dim: rgb(0x26262b),
    on_accent: rgb(0x09090b),
    soundcloud: rgb(0xe0632e),
    torbox: rgb(0x8c76e8),
    youtube: rgb(0xd23a33),
    gdrive: rgb(0x23905d),
    green: rgb(0x34c38a),
    red: rgb(0xec6a6a),
    yellow: rgb(0xe2ae2c),
    blue: rgb(0x8d9cec),
    text: rgb(0xd4d4d8),
    muted: rgb(0x71717a),
    strong: rgb(0xfafafa),
    shadow_alpha: 160,
};

/// Hell
pub const LIGHT: Palette = Palette {
    dark: false,
    bg: rgb(0xf3f5f9),
    panel: rgb(0xffffff),
    card: rgb(0xffffff),
    card_hover: rgb(0xf1f4f9),
    border: rgb(0xdde3ec),
    input: rgb(0xf6f8fb),
    button: rgb(0xedf0f5),
    button_hover: rgb(0xe2e7ef),
    accent: rgb(0x0b93b5),
    accent_2: rgb(0x3b6cf6),
    accent_dim: rgb(0xd2eef5),
    on_accent: rgb(0xffffff),
    soundcloud: rgb(0xf05a1a),
    torbox: rgb(0x7656ee),
    youtube: rgb(0xdc2620),
    gdrive: rgb(0x16834f),
    green: rgb(0x0b8f62),
    red: rgb(0xd42a2a),
    yellow: rgb(0xb06d10),
    blue: rgb(0x4b5bd0),
    text: rgb(0x1a2030),
    muted: rgb(0x5f687a),
    strong: rgb(0x0b1220),
    shadow_alpha: 35,
};

pub fn palette_for(kind: ThemeKind) -> Palette {
    match kind {
        ThemeKind::Debrid => DEBRID,
        ThemeKind::Midnight => MIDNIGHT,
        ThemeKind::Light => LIGHT,
    }
}

thread_local! {
    static PAL: Cell<Palette> = const { Cell::new(DEBRID) };
}

pub fn pal() -> Palette {
    PAL.with(|p| p.get())
}

pub fn BG() -> Color32 { pal().bg }
pub fn PANEL() -> Color32 { pal().panel }
pub fn CARD() -> Color32 { pal().card }
pub fn CARD_HOVER() -> Color32 { pal().card_hover }
pub fn BORDER() -> Color32 { pal().border }
pub fn ACCENT() -> Color32 { pal().accent }
pub fn ACCENT_2() -> Color32 { pal().accent_2 }
pub fn ACCENT_DIM() -> Color32 { pal().accent_dim }
pub fn ON_ACCENT() -> Color32 { pal().on_accent }
pub fn SOUNDCLOUD() -> Color32 { pal().soundcloud }
pub fn TORBOX() -> Color32 { pal().torbox }
pub fn YOUTUBE() -> Color32 { pal().youtube }
pub fn GDRIVE() -> Color32 { pal().gdrive }
pub fn GREEN() -> Color32 { pal().green }
pub fn RED() -> Color32 { pal().red }
pub fn YELLOW() -> Color32 { pal().yellow }
pub fn BLUE() -> Color32 { pal().blue }
pub fn TEXT() -> Color32 { pal().text }
pub fn MUTED() -> Color32 { pal().muted }
pub fn STRONG() -> Color32 { pal().strong }

/// Icons aus „Segoe Fluent Icons“ (Windows 11) bzw. „Segoe MDL2 Assets“ (Windows 10).
#[allow(dead_code)]
pub mod icon {
    pub const ADD: &str = "\u{E710}";
    pub const CANCEL: &str = "\u{E711}";
    pub const MORE: &str = "\u{E712}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const VIDEO: &str = "\u{E714}";
    pub const LINK: &str = "\u{E71B}";
    pub const SEARCH: &str = "\u{E721}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const CHECK: &str = "\u{E73E}";
    pub const DELETE: &str = "\u{E74D}";
    pub const CLOUD: &str = "\u{E753}";
    pub const PLAY: &str = "\u{E768}";
    pub const PAUSE: &str = "\u{E769}";
    pub const GLOBE: &str = "\u{E774}";
    pub const REDO: &str = "\u{E7A6}";
    pub const PACKAGE: &str = "\u{E7B8}";
    pub const WARNING: &str = "\u{E7BA}";
    pub const CLOCK: &str = "\u{E823}";
    pub const FOLDER: &str = "\u{E838}";
    pub const SYNC: &str = "\u{E895}";
    pub const DOWNLOAD: &str = "\u{E896}";
    pub const UPLOAD: &str = "\u{E898}";
    pub const AUDIO: &str = "\u{E8D6}";
    pub const KEY: &str = "\u{E8D7}";
    pub const BOLT: &str = "\u{E945}";
    pub const INFO: &str = "\u{E946}";
    pub const CHEVRON_UP: &str = "\u{E70E}";
    pub const CHEVRON_DOWN: &str = "\u{E70D}";
    pub const SORT_UP: &str = "\u{E96D}";
    pub const SORT_DOWN: &str = "\u{E96E}";
    pub const HEART: &str = "\u{EB51}";
    pub const BROOM: &str = "\u{EA99}";
    pub const PALETTE: &str = "\u{E790}";
}

/// Schriftfamilie für Überschriften (Segoe UI Semibold, sonst normale Schrift)
pub fn strong_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

/// Theme setzen. Beim Start und bei jedem Wechsel in den Einstellungen aufrufen.
pub fn apply(ctx: &egui::Context, kind: ThemeKind) {
    static FONTS: std::sync::Once = std::sync::Once::new();
    FONTS.call_once(|| install_fonts(ctx));
    let p = palette_for(kind);
    PAL.with(|c| c.set(p));

    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.input;
    v.text_edit_bg_color = Some(p.input);
    v.faint_bg_color = p.card_hover;
    v.code_bg_color = p.card;
    v.override_text_color = Some(p.text);
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.accent_dim;
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_shadow.color = Color32::from_black_alpha(p.shadow_alpha);
    v.popup_shadow.color = Color32::from_black_alpha(p.shadow_alpha);
    v.striped = true;
    v.text_cursor.stroke = Stroke::new(2.0, p.accent);
    v.warn_fg_color = p.yellow;
    v.error_fg_color = p.red;

    let r = CornerRadius::same(8);
    v.widgets.noninteractive.bg_fill = p.card;
    v.widgets.noninteractive.weak_bg_fill = p.card;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.noninteractive.corner_radius = r;

    v.widgets.inactive.bg_fill = p.button;
    v.widgets.inactive.weak_bg_fill = p.button;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.corner_radius = r;

    v.widgets.hovered.bg_fill = p.button_hover;
    v.widgets.hovered.weak_bg_fill = p.button_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.55));
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, p.strong);
    v.widgets.hovered.corner_radius = r;

    v.widgets.active.bg_fill = p.accent_dim;
    v.widgets.active.weak_bg_fill = p.accent_dim;
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.5, p.strong);
    v.widgets.active.corner_radius = r;

    v.widgets.open = v.widgets.hovered;

    let theme = if p.dark { egui::Theme::Dark } else { egui::Theme::Light };
    ctx.set_visuals_of(theme, v);
    ctx.set_theme(theme);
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
    ctx.request_repaint();
}

/// Segoe UI (Variable) als Hauptschrift, Segoe Fluent Icons für Symbole,
/// Fallbacks für Sonderzeichen und CJK.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let read = |path: &str| std::fs::read(path).ok();
    let prop = fonts.families.entry(FontFamily::Proportional).or_default().clone();
    let mut list: Vec<String> = Vec::new();

    if let Some(b) = read(r"C:\Windows\Fonts\SegUIVar.ttf").or_else(|| read(r"C:\Windows\Fonts\segoeui.ttf")) {
        fonts.font_data.insert("segoe".into(), Arc::new(FontData::from_owned(b)));
        list.push("segoe".into());
    }
    // Icon-Schrift direkt nach der Hauptschrift: Die Icons liegen im privaten
    // Unicode-Bereich, den sonst egui-eigene Schriften belegen würden.
    if let Some(b) = read(r"C:\Windows\Fonts\SegoeIcons.ttf").or_else(|| read(r"C:\Windows\Fonts\segmdl2.ttf")) {
        fonts.font_data.insert("icons".into(), Arc::new(FontData::from_owned(b)));
        list.push("icons".into());
    }
    list.extend(prop);
    for (name, path) in [
        ("segoe_sym", r"C:\Windows\Fonts\seguisym.ttf"),
        ("yugoth", r"C:\Windows\Fonts\YuGothM.ttc"),
        ("msyh", r"C:\Windows\Fonts\msyh.ttc"),
        ("malgun", r"C:\Windows\Fonts\malgun.ttf"),
        ("noto_cjk", "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
    ] {
        if let Some(b) = read(path) {
            fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(b)));
            list.push(name.into());
        }
    }
    fonts.families.insert(FontFamily::Proportional, list.clone());
    fonts.families.entry(FontFamily::Monospace).or_default().extend(list.iter().cloned());

    let mut semibold = list;
    if let Some(b) = read(r"C:\Windows\Fonts\seguisb.ttf") {
        fonts.font_data.insert("segoe_sb".into(), Arc::new(FontData::from_owned(b)));
        semibold.insert(0, "segoe_sb".into());
    }
    fonts.families.insert(FontFamily::Name("semibold".into()), semibold);
    ctx.set_fonts(fonts);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD())
        .stroke(Stroke::new(1.0, BORDER()))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
}

pub fn section_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL())
        .stroke(Stroke::new(1.0, BORDER()))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(18))
}

pub fn accent_button(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text.into()).color(ON_ACCENT()).font(strong_font(14.0)))
            .fill(ACCENT())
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
    RichText::new(text.into()).color(MUTED())
}

pub fn heading(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).font(strong_font(26.0)).color(STRONG()));
    if !subtitle.is_empty() {
        ui.label(muted(subtitle));
    }
    ui.add_space(8.0);
}

/// Große Suchleiste. Gibt true zurück, wenn gesucht werden soll.
pub fn search_bar(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32) -> bool {
    let resp = ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(format!("\u{E721}   {hint}"))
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
        ui.painter().circle_filled(rect.center(), 38.0, ACCENT().gamma_multiply(0.08));
        ui.painter().circle_stroke(rect.center(), 38.0, Stroke::new(1.0, ACCENT().gamma_multiply(0.25)));
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, icon, FontId::proportional(32.0), ACCENT());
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
    p.rect_filled(rect, CornerRadius::same((rect.width() * 0.28) as u8), ACCENT());
    let c = rect.center();
    let s = rect.width();
    let st = Stroke::new((s * 0.085).max(2.0), ON_ACCENT());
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
    let dark = [ON_ACCENT().r(), ON_ACCENT().g(), ON_ACCENT().b()];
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
            let c = lerp(ACCENT(), ACCENT_2(), t);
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
