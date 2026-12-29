//! Bestenliste: die zehn besten Spiele mit Namen.

use eframe::egui::{Align2, Pos2, Rect, Stroke, Ui, Vec2};

use crate::app::{App, Keys, View};
use crate::menu::de_int;
use crate::store::TOP;
use crate::theme::*;

impl App {
    pub fn scores(&mut self, ui: &mut Ui, body: Rect, keys: Keys) {
        let w = body.width().min(600.0);
        let row_h = 38.0;
        let h = 60.0 + 28.0 + TOP as f32 * row_h + 16.0 + 44.0;
        let row_h = if h > body.height() { row_h - (h - body.height()) / TOP as f32 } else { row_h };
        let h = h.min(body.height());
        let r = Rect::from_center_size(body.center(), Vec2::new(w, h));

        text(ui, r.min + Vec2::new(0.0, 4.0), Align2::LEFT_TOP, "Bestenliste", 30.0, display(), INK);

        // Spalten: Platz, Name, Datum, Reihen, Punkte
        let (c_name, c_date, c_lines, c_points) =
            (r.left() + 52.0, r.right() - 232.0, r.right() - 116.0, r.right() - 14.0);
        let y = r.top() + 60.0;
        label_caps(ui, Pos2::new(c_name, y), "Name", MUTED);
        for (x, l) in [(c_date, "Datum"), (c_lines, "Reihen"), (c_points, "Punkte")] {
            caps_right(ui, x, y, l);
        }
        let list = Rect::from_min_size(Pos2::new(r.left(), y + 22.0), Vec2::new(w, TOP as f32 * row_h));
        ui.painter().line_segment([list.left_top(), list.right_top()], Stroke::new(LINE, BORDER));
        let entries = &self.store.data.bestenliste;
        for (i, e) in entries.iter().enumerate() {
            let row = Rect::from_min_size(
                Pos2::new(list.left(), list.top() + i as f32 * row_h),
                Vec2::new(list.width(), row_h),
            );
            let fresh = self.fresh == Some(i);
            if fresh {
                ui.painter().rect_filled(row.shrink2(Vec2::new(0.0, 2.0)), R_CTRL, BLUE_SOFT);
            }
            let cy = row.center().y;
            let strong = if fresh { BLUE } else { INK };
            let rank = Pos2::new(row.left() + 30.0, cy);
            text(ui, rank, Align2::RIGHT_CENTER, i + 1, 15.0, semi(), if fresh { BLUE } else { MUTED });
            text(ui, Pos2::new(c_name, cy), Align2::LEFT_CENTER, &e.name, 15.0, semi(), strong);
            let date = e.datum.format("%d.%m.%Y");
            text(ui, Pos2::new(c_date, cy), Align2::RIGHT_CENTER, date, 13.0, regular(), MUTED);
            text(ui, Pos2::new(c_lines, cy), Align2::RIGHT_CENTER, de_int(e.reihen), 13.0, regular(), MUTED);
            text(ui, Pos2::new(c_points, cy), Align2::RIGHT_CENTER, de_int(e.punkte), 16.0, display(), strong);
        }
        let empty = entries.is_empty();
        if empty {
            let c = list.center();
            text(ui, c, Align2::CENTER_BOTTOM, "Noch keine Einträge", 18.0, display(), INK);
            let sub = "Nach dem ersten Spiel steht hier dein Name.";
            text(ui, c + Vec2::new(0.0, 8.0), Align2::CENTER_TOP, sub, 13.0, regular(), MUTED);
        }

        let b = Rect::from_min_size(Pos2::new(r.left(), r.bottom() - 44.0), Vec2::new(140.0, 44.0));
        if button(ui, b, "new", "Neues Spiel", Btn::Filled, 14.0).clicked() || keys.enter > 0 {
            self.new_game();
            return;
        }
        let back = b.translate(Vec2::new(150.0, 0.0));
        if button(ui, back, "back", "Menü", Btn::Outline, 14.0).clicked() || keys.esc > 0 {
            self.go(View::Menu);
            return;
        }
        if !empty {
            // Zweimal klicken, damit nichts aus Versehen verschwindet.
            let label = if self.confirm_clear { "Wirklich leeren?" } else { "Liste leeren" };
            let c = Rect::from_min_size(Pos2::new(r.right() - 150.0, b.top()), Vec2::new(150.0, 44.0));
            if button(ui, c, "clear", label, Btn::Outline, 14.0).clicked() {
                if self.confirm_clear {
                    self.clear_scores();
                } else {
                    self.confirm_clear = true;
                }
            }
        }
    }
}

/// Rechtsbündiges kleines Label in Versalien.
fn caps_right(ui: &Ui, right: f32, y: f32, s: &str) {
    let w = caps_width(ui, s);
    label_caps(ui, Pos2::new(right - w, y), s, MUTED);
}
