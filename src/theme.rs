//! Farben, Schriften und kleine Zeichen-Helfer.
//!
//! Designsprache: ruhig und pastellig. Anthrazit statt Schwarz, helle graue Linien.
//! Kräftiges Blau gehört dem fallenden Stein und der aktuellen Auswahl, Koralle den vollen Reihen.
//! Liegende Steine haben je nach Form einen leicht anderen kühlen Pastellton.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Response, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};

use crate::game::Kind;

/// Text: weiches Anthrazit statt Schwarz.
pub const INK: Color32 = Color32::from_rgb(0x2F, 0x32, 0x39);
pub const PAPER: Color32 = Color32::WHITE;
/// Rahmen und Trennlinien.
pub const BORDER: Color32 = Color32::from_rgb(0xD3, 0xD7, 0xDF);
/// Blau für Text, Rahmen, Akzente (≥ 4,5:1 auf Weiß).
pub const BLUE: Color32 = Color32::from_rgb(0x4B, 0x67, 0xD2);
pub const BLUE_HOVER: Color32 = Color32::from_rgb(0x3E, 0x58, 0xBE);
/// Hellblau für Flächen.
pub const BLUE_FILL: Color32 = Color32::from_rgb(0x9C, 0xB0, 0xEE);
/// Hervorgehobene Zeile.
pub const BLUE_SOFT: Color32 = Color32::from_rgb(0xE9, 0xEE, 0xFC);
/// Koralle für volle Reihen.
pub const RED: Color32 = Color32::from_rgb(0xE2, 0x7D, 0x71);
/// Rot für kleine Schrift (≥ 4,5:1 auf Weiß).
pub const RED_TEXT: Color32 = Color32::from_rgb(0xB1, 0x45, 0x3A);
pub const MUTED: Color32 = Color32::from_rgb(0x64, 0x69, 0x77);
pub const HOVER: Color32 = Color32::from_rgb(0xF0, 0xF2, 0xF6);
/// Heller, blaugrauer Grund für hervorgehobene Karten.
pub const HERO: Color32 = Color32::from_rgb(0xEC, 0xEF, 0xF6);
pub const HERO_MUTED: Color32 = Color32::from_rgb(0x5F, 0x64, 0x72);

pub const LINE: f32 = 1.25;
pub const R_CARD: u8 = 8;
pub const R_CTRL: u8 = 6;

pub fn regular() -> FontFamily {
    FontFamily::Proportional
}
pub fn semi() -> FontFamily {
    FontFamily::Name("semi".into())
}
pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("inter".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Inter-Medium.ttf"))));
    fonts.font_data.insert(
        "inter-semi".into(),
        Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Inter-SemiBold.ttf"))),
    );
    fonts.font_data.insert(
        "inter-display".into(),
        Arc::new(FontData::from_static(include_bytes!("../assets/fonts/InterDisplay-Bold.ttf"))),
    );
    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let with = |first: &str| {
        let mut v = vec![first.to_string()];
        v.extend(fallback.iter().cloned());
        v
    };
    fonts.families.insert(FontFamily::Proportional, with("inter"));
    fonts.families.insert(semi(), with("inter-semi"));
    fonts.families.insert(display(), with("inter-display"));
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Light);
    let mut v = egui::Visuals::light();
    v.panel_fill = PAPER;
    v.window_fill = PAPER;
    v.extreme_bg_color = PAPER;
    v.override_text_color = Some(INK);
    v.selection.bg_fill = Color32::from_rgb(0xC9, 0xD2, 0xFF);
    v.selection.stroke = Stroke::new(1.0, BLUE);
    v.text_cursor.stroke = Stroke::new(2.0, BLUE);
    v.widgets.noninteractive.bg_stroke = Stroke::new(LINE, BORDER);
    ctx.set_visuals(v);
}

// ---------------------------------------------------------------------------
// Text
// ---------------------------------------------------------------------------

pub fn text(
    ui: &Ui,
    pos: Pos2,
    anchor: Align2,
    s: impl ToString,
    size: f32,
    family: FontFamily,
    color: Color32,
) -> Rect {
    ui.painter().text(pos, anchor, s, FontId::new(size, family), color)
}

/// Kleines Label in Versalien mit Sperrung.
fn caps(ui: &Ui, s: &str, color: Color32) -> Arc<egui::Galley> {
    let job = egui::text::LayoutJob::single_section(
        s.to_uppercase(),
        egui::TextFormat { font_id: FontId::new(10.5, semi()), color, extra_letter_spacing: 1.1, ..Default::default() },
    );
    ui.ctx().fonts_mut(|f| f.layout_job(job))
}

pub fn label_caps(ui: &Ui, pos: Pos2, s: &str, color: Color32) {
    ui.painter().galley(pos, caps(ui, s, color), color);
}

pub fn caps_width(ui: &Ui, s: &str) -> f32 {
    caps(ui, s, INK).size().x
}

// ---------------------------------------------------------------------------
// Flächen und Muster
// ---------------------------------------------------------------------------

pub fn card(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect, R_CARD, PAPER);
    ui.painter().rect_stroke(rect, R_CARD, Stroke::new(LINE, BORDER), StrokeKind::Inside);
}

/// Hervorgehobene Karte: heller Grund, kein Rahmen.
pub fn card_hero(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect, R_CARD, HERO);
}

// ---------------------------------------------------------------------------
// Bedienelemente
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Btn {
    Outline,
    Filled,
}

/// Rechteckiger Knopf an fester Position.
pub fn button(
    ui: &mut Ui,
    rect: Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    style: Btn,
    size: f32,
) -> Response {
    let resp = ui.interact(rect, ui.scope_id().with(id), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let hovered = resp.hovered();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let p = ui.painter();
    let (fg, family) = match style {
        Btn::Outline => {
            p.rect_filled(rect, R_CTRL, if hovered { HOVER } else { PAPER });
            p.rect_stroke(rect, R_CTRL, Stroke::new(LINE, BORDER), StrokeKind::Inside);
            (INK, semi())
        }
        Btn::Filled => {
            p.rect_filled(rect, R_CTRL, if hovered { BLUE_HOVER } else { BLUE });
            (PAPER, semi())
        }
    };
    text(ui, rect.center(), Align2::CENTER_CENTER, label, size, family, fg);
    if resp.has_focus() {
        p.rect_stroke(rect.expand(2.0), R_CTRL, Stroke::new(2.0, BLUE), StrokeKind::Outside);
    }
    resp
}

// ---------------------------------------------------------------------------
// Steine
// ---------------------------------------------------------------------------

/// Pastellton eines liegenden Steins.
pub fn stone(kind: Kind) -> Color32 {
    match kind {
        Kind::I => BLUE_FILL,
        Kind::O => Color32::from_rgb(0xBB, 0xC8, 0xF3),
        Kind::T => Color32::from_rgb(0x8E, 0xA4, 0xE2),
        Kind::S => Color32::from_rgb(0xA6, 0xC6, 0xEA),
        Kind::Z => Color32::from_rgb(0xC0, 0xBB, 0xEC),
        Kind::J => Color32::from_rgb(0xA4, 0xB3, 0xD6),
        Kind::L => Color32::from_rgb(0xB4, 0xD2, 0xE6),
    }
}

/// Ein Feld eines Steins in der Rasterzelle `cell`.
pub fn block(p: &egui::Painter, cell: Rect, color: Color32) {
    let w = cell.width();
    p.rect_filled(cell.shrink((w * 0.05).max(1.0)), (w * 0.16).round() as u8, color);
}

/// Logo wie `packaging/icons/reihenweise.svg`: blauer Stein auf voller Reihe.
pub fn logo(ui: &Ui, rect: Rect) {
    let p = ui.painter();
    let w = rect.width();
    p.rect_filled(rect, (w * 0.18) as u8, INK);
    let (s, gap) = (w * 0.205, w * 0.036);
    let o = rect.center() - Vec2::splat(1.5 * s + gap);
    for (x, y) in [(1, 0), (0, 1), (1, 1), (2, 1), (0, 2), (1, 2), (2, 2)] {
        let at = o + Vec2::new(x as f32, y as f32) * (s + gap);
        p.rect_filled(Rect::from_min_size(at, Vec2::splat(s)), 1, if y == 2 { RED } else { BLUE_FILL });
    }
}

/// Einzeilige Meldung; zu lange werden gekürzt und stehen vollständig im Hinweis beim Überfahren.
pub fn message(ui: &Ui, r: Rect, msg: &str, color: Color32) {
    let line = msg.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut job = egui::text::LayoutJob::simple_singleline(line, FontId::new(12.0, regular()), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width());
    let g = ui.ctx().fonts_mut(|f| f.layout_job(job));
    let elided = g.elided;
    ui.painter().galley(Pos2::new(r.left(), r.center().y - g.size().y / 2.0), g, color);
    if elided {
        ui.interact(r, ui.scope_id().with("meldung"), Sense::hover()).on_hover_text(msg);
    }
}
