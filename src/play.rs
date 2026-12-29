//! Spielansicht: Brett, Seitenleiste, Pause und Namenseingabe am Ende.

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Key, Margin, Pos2, Rect, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

use crate::app::{App, Keys, View};
use crate::game::{Event, H, Kind, Phase, Piece, W};
use crate::menu::de_int;
use crate::sound::Sound;
use crate::store::{NAME_MAX, clean_name};
use crate::theme::*;

const SIDE: f32 = 236.0;
const PAD: f32 = 12.0;
const GAP: f32 = 20.0;

impl App {
    pub fn play(&mut self, ui: &mut Ui, body: Rect, keys: Keys, dt: f64) {
        let mut events = Vec::new();
        self.play_keys(ui, keys, dt, &mut events);
        let level = self.game.level();
        // Beim Verlassen in diesem Bild nicht weiterrechnen.
        if self.view == View::Play {
            self.game.tick(dt, &mut events);
        }
        for e in events {
            match e {
                Event::Locked => {
                    // Der nächste Stein soll nicht gleich mit hinunterrauschen.
                    self.hold[2].block();
                    self.sound(Sound::Lock);
                }
                Event::Cleared(n) => {
                    self.sound(if n >= 4 { Sound::Four } else { Sound::Clear });
                    if self.game.level() > level {
                        self.sound(Sound::Level);
                    }
                }
                Event::Over => self.game_over(),
            }
        }

        // Feldgröße aus dem Platz; Brett und Seitenleiste zusammen mittig.
        let by_h = (body.height() - 2.0 * PAD) / H as f32;
        let by_w = (body.width() - SIDE - GAP - 2.0 * PAD) / W as f32;
        let cell = by_h.min(by_w).floor().clamp(14.0, 48.0);
        let board = Vec2::new(cell * W as f32 + 2.0 * PAD, cell * H as f32 + 2.0 * PAD);
        let group = Vec2::new(board.x + GAP + SIDE, board.y);
        let origin = (body.center() - group / 2.0).max(body.min);
        let card_r = Rect::from_min_size(origin, board);
        self.draw_board(ui, card_r, card_r.shrink(PAD), cell);
        self.side(ui, Rect::from_min_size(Pos2::new(card_r.right() + GAP, card_r.top()), Vec2::new(SIDE, board.y)));
        // Zuletzt: Das Feld kann die Ansicht wechseln.
        self.overlay(ui, card_r.shrink(PAD), keys);
    }

    fn play_keys(&mut self, ui: &Ui, k: Keys, dt: f64, events: &mut Vec<Event>) {
        match self.game.phase {
            Phase::Running => {
                if k.p + k.esc > 0 {
                    self.game.pause();
                    self.sound(Sound::Nav);
                    return;
                }
                let held = ui.input(|i| [Key::ArrowLeft, Key::ArrowRight, Key::ArrowDown].map(|k| i.key_down(k)));
                let pressed = [k.left, k.right, k.down];
                let [l, r, d] = [0, 1, 2].map(|i| self.hold[i].steps(pressed[i], held[i], dt));
                for _ in 0..k.up {
                    self.game.rotate();
                }
                for _ in 0..l {
                    self.game.shift(-1);
                }
                for _ in 0..r {
                    self.game.shift(1);
                }
                for _ in 0..d {
                    self.game.soft_drop(events);
                    // Höchstens ein Stein pro Anschlag.
                    if !events.is_empty() {
                        break;
                    }
                }
                if k.space > 0 && events.is_empty() {
                    self.game.hard_drop(events);
                }
            }
            Phase::Paused => {
                if k.p + k.enter + k.space > 0 {
                    self.resume();
                } else if k.esc > 0 {
                    self.go(View::Menu);
                }
            }
            // Während der Namenseingabe gehören die Tasten dem Textfeld.
            Phase::Over if self.naming.is_none() => {
                if k.enter > 0 {
                    self.new_game();
                } else if k.esc > 0 {
                    self.go(View::Menu);
                }
            }
            Phase::Ready | Phase::Over => {}
        }
    }

    fn draw_board(&self, ui: &Ui, card_r: Rect, grid: Rect, cell: f32) {
        card(ui, card_r);
        let p = ui.painter();
        let at = |x: i32, y: i32| {
            Rect::from_min_size(grid.min + Vec2::new(x as f32 * cell, y as f32 * cell), Vec2::splat(cell))
        };
        for x in 1..W {
            let gx = grid.left() + x as f32 * cell;
            p.line_segment([Pos2::new(gx, grid.top()), Pos2::new(gx, grid.bottom())], (1.0, HOVER));
        }
        for y in 1..H {
            let gy = grid.top() + y as f32 * cell;
            p.line_segment([Pos2::new(grid.left(), gy), Pos2::new(grid.right(), gy)], (1.0, HOVER));
        }
        for (y, row) in self.game.board.iter().enumerate() {
            let full = self.game.clearing.contains(&y);
            for (x, c) in row.iter().enumerate() {
                if let Some(kind) = c {
                    block(p, at(x as i32, y as i32), if full { RED } else { stone(*kind) });
                }
            }
        }
        if matches!(self.game.phase, Phase::Running | Phase::Paused) && self.game.clearing.is_empty() {
            for (x, y) in self.game.piece.cells() {
                if y >= 0 {
                    block(p, at(x, y), BLUE);
                }
            }
        }
    }

    /// Hinweis über dem Brett: Pause, Spiel vorbei, Namenseingabe.
    fn overlay(&mut self, ui: &mut Ui, grid: Rect, keys: Keys) {
        if self.view != View::Play || !matches!(self.game.phase, Phase::Paused | Phase::Over) {
            return;
        }
        ui.painter().rect_filled(grid, 0, Color32::from_rgba_unmultiplied(255, 255, 255, 205));
        let c = grid.center();
        let w = grid.width() - 16.0;
        if self.naming.is_some() {
            self.name_box(ui, Rect::from_center_size(c, Vec2::new(w, 196.0)), keys);
            return;
        }
        let (title, sub) = if self.game.phase == Phase::Paused {
            ("Pause".to_string(), "Enter: weiter · Esc: Menü")
        } else {
            (format!("{} Punkte", de_int(self.game.score)), "Enter: neues Spiel · Esc: Menü")
        };
        card_hero(ui, Rect::from_center_size(c, Vec2::new(w, 96.0)));
        text(ui, Pos2::new(c.x, c.y), Align2::CENTER_BOTTOM, title, 22.0, display(), INK);
        text(ui, Pos2::new(c.x, c.y + 8.0), Align2::CENTER_TOP, sub, 12.0, regular(), HERO_MUTED);
    }

    fn name_box(&mut self, ui: &mut Ui, r: Rect, keys: Keys) {
        let Some(mut name) = self.naming.clone() else { return };
        card_hero(ui, r);
        let c = r.center().x;
        let rank = self.store.data.rank(self.game.score).unwrap_or(0);
        let head = if rank == 0 { "Neuer Rekord".to_string() } else { format!("Platz {}", rank + 1) };
        let points = format!("{} Punkte", de_int(self.game.score));
        text(ui, Pos2::new(c, r.top() + 18.0), Align2::CENTER_TOP, head, 13.0, semi(), RED_TEXT);
        text(ui, Pos2::new(c, r.top() + 38.0), Align2::CENTER_TOP, points, 24.0, display(), INK);

        let field = Rect::from_min_size(Pos2::new(r.left() + 16.0, r.top() + 82.0), Vec2::new(r.width() - 32.0, 42.0));
        ui.painter().rect_filled(field, R_CTRL, PAPER);
        let te = TextEdit::singleline(&mut name)
            .id(ui.scope_id().with("name"))
            .font(FontId::new(17.0, semi()))
            .text_color(INK)
            .char_limit(NAME_MAX)
            .frame(egui::Frame::NONE)
            .margin(Margin::ZERO)
            .align(Align2::LEFT_CENTER)
            .desired_width(field.width() - 24.0)
            .hint_text("Dein Name");
        let resp = ui.put(field.shrink2(Vec2::new(12.0, 2.0)), te).on_hover_cursor(CursorIcon::Text);
        if !self.name_focused {
            resp.request_focus();
            self.name_focused = true;
        }
        let line = if resp.has_focus() { Stroke::new(2.0, BLUE) } else { Stroke::new(LINE, BORDER) };
        ui.painter().rect_stroke(field, R_CTRL, line, StrokeKind::Inside);

        let ok = !clean_name(&name).is_empty();
        self.naming = Some(name);
        let b = Rect::from_min_size(Pos2::new(field.left(), field.bottom() + 12.0), Vec2::new(field.width(), 42.0));
        let style = if ok { Btn::Filled } else { Btn::Outline };
        if button(ui, b, "save", "Eintragen", style, 15.0).clicked() || keys.enter > 0 {
            self.save_score();
            // Ohne Namen bleibt die Eingabe offen.
            self.name_focused = false;
        }
    }

    fn side(&mut self, ui: &mut Ui, r: Rect) {
        let x = r.left() + 20.0;
        // Punkte, Reihen, Stufe, Rekord
        let s = Rect::from_min_size(r.min, Vec2::new(r.width(), 168.0));
        card_hero(ui, s);
        label_caps(ui, Pos2::new(x, s.top() + 18.0), "Punkte", HERO_MUTED);
        let at = Pos2::new(x, s.top() + 36.0);
        text(ui, at, Align2::LEFT_TOP, de_int(self.game.score), 38.0, display(), INK);
        let best = self.store.data.best().map_or(0, |e| e.punkte).max(self.game.score);
        let w = (s.width() - 40.0) / 3.0;
        let stats =
            [("Reihen", de_int(self.game.lines)), ("Stufe", self.game.level().to_string()), ("Rekord", de_int(best))];
        for (i, (k, v)) in stats.iter().enumerate() {
            let sx = x + i as f32 * w;
            label_caps(ui, Pos2::new(sx, s.bottom() - 54.0), k, HERO_MUTED);
            text(ui, Pos2::new(sx, s.bottom() - 37.0), Align2::LEFT_TOP, v, 16.0, display(), INK);
        }

        // Nächster Stein
        let n = Rect::from_min_size(Pos2::new(r.left(), s.bottom() + 12.0), Vec2::new(r.width(), 124.0));
        card(ui, n);
        label_caps(ui, Pos2::new(x, n.top() + 16.0), "Nächster Stein", MUTED);
        next_stone(ui, Rect::from_min_max(Pos2::new(n.left(), n.top() + 30.0), n.max), self.game.next);

        // Knöpfe unten, dazwischen die Steuerung, wenn Platz ist.
        let half = (r.width() - 10.0) / 2.0;
        let b = Rect::from_min_size(Pos2::new(r.left(), r.bottom() - 42.0), Vec2::new(half, 42.0));
        let help = Rect::from_min_max(Pos2::new(r.left(), n.bottom() + 12.0), Pos2::new(r.right(), b.top() - 12.0));
        if help.height() >= 158.0 {
            side_help(ui, Rect::from_min_size(help.min, Vec2::new(help.width(), 174.0_f32.min(help.height()))));
        }
        let left = match self.game.phase {
            Phase::Running => "Pause",
            Phase::Paused => "Weiter",
            Phase::Ready | Phase::Over => "Neues Spiel",
        };
        if button(ui, b, "left", left, Btn::Outline, 14.0).clicked() {
            match self.game.phase {
                Phase::Running => {
                    self.game.pause();
                    self.sound(Sound::Nav);
                }
                Phase::Paused => self.resume(),
                Phase::Ready | Phase::Over => self.new_game(),
            }
        }
        let menu = b.translate(Vec2::new(half + 10.0, 0.0));
        if button(ui, menu, "to_menu", "Menü", Btn::Outline, 14.0).clicked() {
            self.naming = None;
            self.go(View::Menu);
        }
    }
}

fn next_stone(ui: &Ui, area: Rect, kind: Kind) {
    let cell = 24.0;
    let cells = Piece { kind, rot: 0, x: 0, y: 0 }.cells();
    let range =
        |f: fn(&(i32, i32)) -> i32| (cells.iter().map(f).min().unwrap_or(0), cells.iter().map(f).max().unwrap_or(0));
    let ((x0, x1), (y0, y1)) = (range(|c| c.0), range(|c| c.1));
    let size = Vec2::new((x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32) * cell;
    let origin = area.center() - size / 2.0;
    for (x, y) in cells {
        let at = origin + Vec2::new((x - x0) as f32, (y - y0) as f32) * cell;
        block(ui.painter(), Rect::from_min_size(at, Vec2::splat(cell)), stone(kind));
    }
}

fn side_help(ui: &Ui, r: Rect) {
    card(ui, r);
    let x = r.left() + 20.0;
    let rows =
        [("← →", "schieben"), ("↑", "drehen"), ("↓", "schneller"), ("Leertaste", "fallen lassen"), ("P", "Pause")];
    let step = (r.height() - 20.0) / rows.len() as f32;
    for (i, (key, what)) in rows.iter().enumerate() {
        let y = r.top() + 10.0 + (i as f32 + 0.5) * step;
        text(ui, Pos2::new(x, y), Align2::LEFT_CENTER, key, 13.0, semi(), INK);
        text(ui, Pos2::new(x + 84.0, y), Align2::LEFT_CENTER, what, 13.0, regular(), MUTED);
    }
}
