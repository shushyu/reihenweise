//! Startmenü: Schriftzug, fünf Punkte und unten ein Stapel, dem immer genau ein Stein fehlt.

use eframe::egui::{Align2, Color32, Pos2, Rect, Ui, Vec2, ViewportCommand};

use crate::app::{App, Keys, View};
use crate::game::{Kind, Phase};
use crate::sound::Sound;
use crate::theme::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Item {
    Resume,
    New,
    Scores,
    Sound,
    Quit,
}

impl App {
    fn menu_items(&self) -> Vec<(Item, &'static str)> {
        let mut v = Vec::new();
        if self.game.phase == Phase::Paused {
            v.push((Item::Resume, "Weiterspielen"));
            v.push((Item::New, "Neues Spiel"));
        } else {
            v.push((Item::New, "Spielen"));
        }
        v.push((Item::Scores, "Bestenliste"));
        v.push((Item::Sound, if self.store.data.toene { "Töne: an" } else { "Töne: aus" }));
        v.push((Item::Quit, "Beenden"));
        v
    }

    pub fn menu(&mut self, ui: &mut Ui, win: Rect, keys: Keys) {
        stack(ui, win, ui.input(|i| i.time));

        let items = self.menu_items();
        let (w, h, gap) = (260.0, 44.0, 10.0);
        let list_h = items.len() as f32 * (h + gap) - gap;
        // Schriftzug und Punkte als Block, etwas über der Mitte des freien Platzes über dem Stapel.
        let block_h = 112.0 + list_h;
        let top = win.top() + ((win.height() - 4.0 * CELL - block_h) * 0.55).max(44.0);
        let cx = win.center().x;
        text(ui, Pos2::new(cx, top), Align2::CENTER_TOP, "reihenweise", 54.0, display(), INK);
        let sub = match self.store.data.best() {
            Some(e) => format!("Rekord: {} Punkte von {}", de_int(e.punkte), e.name),
            None => "Steine stapeln, Reihen füllen".to_string(),
        };
        text(ui, Pos2::new(cx, top + 66.0), Align2::CENTER_TOP, sub, 14.0, regular(), MUTED);

        let n = items.len();
        let before = self.selected;
        self.selected = (self.selected + n + keys.down as usize - (keys.up as usize).min(n)) % n;
        let moving = ui.input(|i| i.pointer.is_moving());
        let mut chosen = (keys.enter + keys.space > 0).then(|| items[self.selected].0);
        for (i, (item, label)) in items.iter().enumerate() {
            let at = Pos2::new(cx - w / 2.0, top + 112.0 + i as f32 * (h + gap));
            let style = if i == self.selected { Btn::Filled } else { Btn::Outline };
            let resp = button(ui, Rect::from_min_size(at, Vec2::new(w, h)), ("menu", i), label, style, 15.0);
            if resp.hovered() && moving {
                self.selected = i;
            }
            if resp.clicked() {
                chosen = Some(*item);
            }
        }
        if self.selected != before && chosen.is_none() {
            self.sound(Sound::Nav);
        }
        match chosen {
            Some(Item::Resume) => self.resume(),
            Some(Item::New) => self.new_game(),
            Some(Item::Scores) => self.go(View::Scores),
            Some(Item::Sound) => self.toggle_sound(),
            Some(Item::Quit) => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
            None => {}
        }
    }
}

/// Zahl mit Tausenderpunkten.
pub fn de_int(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

// ---------------------------------------------------------------------------
// Stapel am unteren Rand
// ---------------------------------------------------------------------------

/// Ungefähre Feldgröße; wird so angepasst, dass die Breite genau aufgeht.
const CELL: f32 = 32.0;
/// Dauer einer Runde in Sekunden.
const LOOP: f64 = 7.0;

/// Eine Runde: Zwei Reihen mit Lücke schieben sich hoch, ein T-Stein fällt hinein, beide Reihen
/// leuchten korallenrot und verschwinden, der Rest sackt nach.
fn stack(ui: &Ui, win: Rect, time: f64) {
    let t = time % LOOP;
    let cols = (win.width() / CELL).round().max(12.0) as i32;
    let cell = win.width() / cols as f32;
    // Lücke rechts neben den Menüpunkten.
    let hole = cols - 4;
    let p = ui.painter();
    // y zählt Reihen von unten.
    let at = |x: i32, y: f32| {
        let min = Pos2::new(win.left() + x as f32 * cell, win.bottom() - (y + 1.0) * cell);
        Rect::from_min_size(min, Vec2::splat(cell))
    };
    let ease = |x: f64| 1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3);
    let rise = 2.0 * (1.0 - ease(t / 0.8)) as f32;

    let rows = (win.height() / cell).ceil() as i32;
    let start = 1.0;
    let step = 0.13;
    let landed = start + step * rows as f64;
    let cleared = landed + 0.7;
    let full = t >= landed && t < cleared;

    if t < cleared {
        for x in 0..cols {
            for y in 0..2 {
                let gap = if y == 0 { x == hole } else { (x - hole).abs() <= 1 };
                if !gap || full {
                    let c = if full { mix(RED, PAPER, ease((t - landed) / 0.7) as f32 * 0.6) } else { shade(x, y) };
                    block(p, at(x, y as f32 - rise), c);
                }
            }
        }
        if t >= start && t < landed {
            let y = rows - ((t - start) / step) as i32;
            for (dx, dy) in [(0, 0), (-1, 1), (0, 1), (1, 1)] {
                block(p, at(hole + dx, (y + dy) as f32), BLUE);
            }
        }
    }
    // Was über den beiden Reihen liegt; über der Lücke bleibt es frei.
    let base = if t < cleared { 2.0 - rise } else { 2.0 * (1.0 - ease((t - cleared) / 0.3)) as f32 };
    for x in 0..cols {
        let height = if (x - hole).abs() <= 1 { 0 } else { [2, 1, 1, 0, 0, 1, 2, 1, 0, 0, 0, 1][x as usize % 12] };
        for y in 0..height {
            block(p, at(x, base + y as f32), shade(x, y + 2));
        }
    }
}

/// Pastellton für ein Feld im Stapel: Nachbarn gehören paarweise zusammen.
fn shade(x: i32, y: i32) -> Color32 {
    const K: [Kind; 7] = [Kind::I, Kind::O, Kind::T, Kind::S, Kind::Z, Kind::J, Kind::L];
    stone(K[((x + y) / 2 * 3 + y * 2) as usize % 7])
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tausenderpunkte() {
        assert_eq!(de_int(0), "0");
        assert_eq!(de_int(999), "999");
        assert_eq!(de_int(1_000), "1.000");
        assert_eq!(de_int(1_234_567), "1.234.567");
    }
}
