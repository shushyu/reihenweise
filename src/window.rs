//! Eigene Fensterleiste, damit die App auf allen Systemen gleich aussieht.
//!
//! * Linux, Windows: ohne Systemrahmen. Die App zeichnet Minimieren/Maximieren/Schließen,
//!   einen feinen Rand, verschiebt das Fenster beim Ziehen am Kopfbereich und ändert die
//!   Größe an den Kanten.
//! * macOS: Titelleiste durchsichtig, Ampel-Knöpfe ausgeblendet, dieselben eigenen Knöpfe.
//!   Rand, Schatten und Größenändern übernimmt dort das System.

use eframe::egui::{
    Context, CursorIcon, Id, LayerId, Order, PointerButton, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    ViewportBuilder, ViewportCommand, viewport::ResizeDirection,
};

use crate::theme::{BORDER, HOVER, MUTED, PAPER, R_CTRL, RED};

/// Fenster ohne Systemrahmen einrichten (macOS: Titelleiste durchsichtig).
pub fn configure(v: ViewportBuilder) -> ViewportBuilder {
    if cfg!(target_os = "macos") {
        v.with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
            .with_titlebar_buttons_shown(false)
    } else {
        v.with_decorations(false)
    }
}

fn maximized(ctx: &Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

fn toggle_maximized(ctx: &Context) {
    ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized(ctx)));
}

/// Kopfbereich zum Verschieben; Doppelklick maximiert. Vor den Knöpfen im Kopf aufrufen,
/// damit diese darüber liegen und ihre Klicks behalten.
pub fn drag_area(ui: &Ui, rect: Rect) {
    let resp = ui.interact(rect, ui.scope_id().with("fenster-ziehen"), Sense::click_and_drag());
    if resp.drag_started_by(PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if resp.double_clicked() {
        toggle_maximized(ui.ctx());
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Control {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// Drei Knöpfe oben rechts im Fenster.
pub fn controls(ui: &Ui, win: Rect) {
    let size = Vec2::new(34.0, 26.0);
    let close = Rect::from_min_size(Pos2::new(win.right() - 8.0 - size.x, win.top() + 8.0), size);
    let max = close.translate(Vec2::new(-(size.x + 4.0), 0.0));
    let min = max.translate(Vec2::new(-(size.x + 4.0), 0.0));
    let ctx = ui.ctx();
    if control(ui, min, Control::Minimize).clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }
    let kind = if maximized(ctx) { Control::Restore } else { Control::Maximize };
    if control(ui, max, kind).clicked() {
        toggle_maximized(ctx);
    }
    if control(ui, close, Control::Close).clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

fn control(ui: &Ui, r: Rect, kind: Control) -> Response {
    let tip = match kind {
        Control::Minimize => "Minimieren",
        Control::Maximize => "Maximieren",
        Control::Restore => "Wiederherstellen",
        Control::Close => "Schließen",
    };
    let resp = ui.interact(r, ui.scope_id().with(("fenster", tip)), Sense::click()).on_hover_text(tip);
    let p = ui.painter();
    let hovered = resp.hovered();
    if hovered {
        p.rect_filled(r, R_CTRL, if kind == Control::Close { RED } else { HOVER });
    }
    let color = if hovered && kind == Control::Close { PAPER } else { MUTED };
    let s = Stroke::new(1.3, color);
    let c = r.center();
    let h = 5.0;
    match kind {
        Control::Minimize => {
            p.line_segment([c + Vec2::new(-h, 0.0), c + Vec2::new(h, 0.0)], s);
        }
        Control::Maximize => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::splat(2.0 * h)), 1, s, StrokeKind::Inside);
        }
        Control::Restore => {
            // Hinteres Fenster nur als Ecke, vorderes ganz.
            p.line_segment([c + Vec2::new(-2.5, -h), c + Vec2::new(h, -h)], s);
            p.line_segment([c + Vec2::new(h, -h), c + Vec2::new(h, 2.5)], s);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(-1.2, 1.2), Vec2::splat(7.8)), 1, s, StrokeKind::Inside);
        }
        Control::Close => {
            p.line_segment([c + Vec2::new(-h, -h), c + Vec2::new(h, h)], s);
            p.line_segment([c + Vec2::new(-h, h), c + Vec2::new(h, -h)], s);
        }
    }
    resp
}

/// Kanten und Ecken zum Größenändern (nicht unter macOS, nicht maximiert). Zuletzt aufrufen.
pub fn resize_edges(ui: &Ui, win: Rect) {
    if cfg!(target_os = "macos") || maximized(ui.ctx()) {
        return;
    }
    let e = 5.0;
    let c = 10.0;
    let (l, r, t, b) = (win.left(), win.right(), win.top(), win.bottom());
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1));
    let zones = [
        (rect(l, t, l + c, t + c), ResizeDirection::NorthWest, CursorIcon::ResizeNwSe),
        (rect(r - c, t, r, t + c), ResizeDirection::NorthEast, CursorIcon::ResizeNeSw),
        (rect(l, b - c, l + c, b), ResizeDirection::SouthWest, CursorIcon::ResizeNeSw),
        (rect(r - c, b - c, r, b), ResizeDirection::SouthEast, CursorIcon::ResizeNwSe),
        (rect(l + c, t, r - c, t + e), ResizeDirection::North, CursorIcon::ResizeVertical),
        (rect(l + c, b - e, r - c, b), ResizeDirection::South, CursorIcon::ResizeVertical),
        (rect(l, t + c, l + e, b - c), ResizeDirection::West, CursorIcon::ResizeHorizontal),
        (rect(r - e, t + c, r, b - c), ResizeDirection::East, CursorIcon::ResizeHorizontal),
    ];
    for (i, (zone, dir, cursor)) in zones.into_iter().enumerate() {
        let resp = ui.interact(zone, ui.scope_id().with(("fenster-rand", i)), Sense::drag()).on_hover_cursor(cursor);
        if resp.drag_started_by(PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}

/// Feiner Rand ums Fenster, damit es sich ohne Systemrahmen vom Hintergrund abhebt.
pub fn border(ctx: &Context, win: Rect) {
    if cfg!(target_os = "macos") || maximized(ctx) {
        return;
    }
    ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("fensterrand"))).rect_stroke(
        win,
        0,
        Stroke::new(1.0, BORDER),
        StrokeKind::Inside,
    );
}
