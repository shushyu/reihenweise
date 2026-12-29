//! Rahmen der App: Zustand, Tasten, Wechsel zwischen Menü, Spiel und Bestenliste.

use eframe::egui::{self, Align2, Event as UiEvent, Key, Pos2, Rect, Ui, Vec2};

use crate::game::{Game, Phase, Repeat};
use crate::sound::{Sound, Sounds};
use crate::store::{Entry, Store, clean_name};
use crate::theme::{self, *};
use crate::window;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Menu,
    Play,
    Scores,
}

/// Neue Tastenanschläge in diesem Bild (ohne die Wiederholung des Systems).
#[derive(Default, Clone, Copy)]
pub struct Keys {
    pub up: u32,
    pub down: u32,
    pub left: u32,
    pub right: u32,
    pub space: u32,
    pub enter: u32,
    pub esc: u32,
    pub p: u32,
}

impl Keys {
    fn read(ui: &Ui) -> Self {
        let mut k = Self::default();
        ui.input(|i| {
            for e in &i.events {
                let UiEvent::Key { key, pressed: true, repeat: false, .. } = e else { continue };
                match key {
                    Key::ArrowUp => k.up += 1,
                    Key::ArrowDown => k.down += 1,
                    Key::ArrowLeft => k.left += 1,
                    Key::ArrowRight => k.right += 1,
                    Key::Space => k.space += 1,
                    Key::Enter => k.enter += 1,
                    Key::Escape => k.esc += 1,
                    Key::P => k.p += 1,
                    _ => {}
                }
            }
        });
        k
    }
}

pub struct App {
    pub store: Store,
    pub game: Game,
    pub view: View,
    sounds: Sounds,
    /// Meldung, z. B. wenn das Speichern scheitert.
    pub status: Option<String>,
    /// Ausgewählter Menüpunkt.
    pub selected: usize,
    /// Gehaltene Tasten im Spiel: links, rechts, runter.
    pub hold: [Repeat; 3],
    /// egui-Zeit des letzten Bildes.
    last: Option<f64>,
    /// Name wird gerade eingegeben (Spiel vorbei, Platz in der Bestenliste).
    pub naming: Option<String>,
    /// Eingabefeld hat den Fokus schon bekommen.
    pub name_focused: bool,
    /// Gerade eingetragener Platz, wird in der Liste hervorgehoben.
    pub fresh: Option<usize>,
    /// „Liste leeren“ wurde einmal geklickt.
    pub confirm_clear: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with_store(cc, Store::open(Store::detect_path()))
    }

    fn with_store(cc: &eframe::CreationContext<'_>, (store, status): (Store, Option<String>)) -> Self {
        theme::install(&cc.egui_ctx);
        Self {
            store,
            game: Game::seeded(),
            view: View::Menu,
            sounds: Sounds::new(),
            status,
            selected: 0,
            hold: Default::default(),
            last: None,
            naming: None,
            name_focused: false,
            fresh: None,
            confirm_clear: false,
        }
    }

    pub fn sound(&self, s: Sound) {
        if self.store.data.toene {
            self.sounds.play(s);
        }
    }

    pub fn go(&mut self, view: View) {
        self.game.pause();
        self.view = view;
        self.selected = 0;
        self.confirm_clear = false;
        if view != View::Scores {
            self.fresh = None;
        }
        self.sound(Sound::Nav);
    }

    pub fn new_game(&mut self) {
        self.naming = None;
        self.hold = Default::default();
        self.go(View::Play);
        self.game.start();
    }

    pub fn resume(&mut self) {
        self.go(View::Play);
        self.game.resume();
    }

    pub fn toggle_sound(&mut self) {
        let on = !self.store.data.toene;
        let (_, res) = self.store.update(|d| d.toene = on);
        self.status = res.err();
        self.sound(Sound::Nav);
    }

    pub fn clear_scores(&mut self) {
        let (_, res) = self.store.update(|d| d.bestenliste.clear());
        self.status = res.err();
        self.fresh = None;
        self.confirm_clear = false;
        self.sound(Sound::Over);
    }

    /// Spiel vorbei: Reicht es für die Bestenliste, nach dem Namen fragen.
    pub fn game_over(&mut self) {
        let rank = self.store.data.rank(self.game.score);
        self.naming = rank.map(|_| self.store.data.name.clone());
        self.name_focused = false;
        self.sound(if rank == Some(0) { Sound::Record } else { Sound::Over });
    }

    /// Trägt das beendete Spiel ein und zeigt die Liste. Ohne Namen passiert nichts.
    pub fn save_score(&mut self) {
        let Some(name) = self.naming.as_deref().map(clean_name).filter(|n| !n.is_empty()) else { return };
        let e =
            Entry { name, punkte: self.game.score, reihen: self.game.lines, datum: chrono::Local::now().date_naive() };
        let (rank, res) = self.store.update(|d| d.add(e));
        self.status = res.err();
        self.naming = None;
        self.go(View::Scores);
        self.fresh = rank;
    }

    fn draw(&mut self, ui: &mut Ui) {
        let win = ui.max_rect();
        let (now, focused) = ui.input(|i| (i.time, i.focused));
        let dt = self.last.map_or(0.0, |l| (now - l).clamp(0.0, 0.25));
        self.last = Some(now);
        if !focused {
            self.game.pause();
        }
        // Tasten gehören der App: kein Knopf darf Leertaste oder Enter zusätzlich als Klick verstehen.
        if self.naming.is_none() {
            ui.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        let keys = Keys::read(ui);

        // Erst die Zieh-Fläche, dann alles darüber: so behalten die Knöpfe ihre Klicks.
        window::drag_area(ui, Rect::from_min_size(win.min, Vec2::new(win.width(), 44.0)));
        if self.view != View::Menu {
            let l = Rect::from_min_size(win.min + Vec2::new(24.0, 12.0), Vec2::splat(22.0));
            logo(ui, l);
            let at = Pos2::new(l.right() + 9.0, l.center().y);
            text(ui, at, Align2::LEFT_CENTER, "reihenweise", 15.0, display(), INK);
        }
        let body = Rect::from_min_max(win.min + Vec2::new(24.0, 48.0), win.max - Vec2::splat(24.0));
        match self.view {
            View::Menu => self.menu(ui, win, keys),
            View::Play => self.play(ui, body, keys, dt),
            View::Scores => self.scores(ui, body, keys),
        }
        if let Some(s) = &self.status {
            let r =
                Rect::from_min_size(Pos2::new(win.left() + 24.0, win.bottom() - 21.0), Vec2::new(body.width(), 18.0));
            ui.painter().rect_filled(r.expand2(Vec2::new(6.0, 0.0)), 4, PAPER);
            message(ui, r, s, RED_TEXT);
        }

        // Fensterknöpfe, Kanten zum Größenändern (zuletzt: liegen obenauf) und feiner Rand.
        window::controls(ui, win);
        window::resize_edges(ui, win);
        window::border(ui.ctx(), win);

        if self.view == View::Menu || self.game.phase == Phase::Running {
            ui.ctx().request_repaint();
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(PAPER)).show(ui, |ui| self.draw(ui));
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Context, Modifiers, RawInput};

    use super::*;

    /// Bedient die App ohne Fenster: ein Aufruf = ein Bild.
    struct Robot {
        ctx: Context,
        app: App,
        time: f64,
        dir: std::path::PathBuf,
    }

    impl Robot {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("reihenweise-{name}-{}", std::process::id()));
            let ctx = Context::default();
            let cc = eframe::CreationContext::_new_kittest(ctx.clone());
            let mut app = App::with_store(&cc, Store::open(dir.join("reihenweise.json")));
            app.store.data.toene = false;
            let mut r = Self { ctx, app, time: 0.0, dir };
            r.frame(vec![]);
            r
        }

        fn frame(&mut self, events: Vec<UiEvent>) {
            self.time += 0.016;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(720.0, 760.0))),
                time: Some(self.time),
                focused: true,
                events,
                ..Default::default()
            };
            let app = &mut self.app;
            // Es wird nichts gezeichnet: Texturen ausdrücklich verwerfen.
            self.ctx.run_ui(input, |ui| app.draw(ui)).textures_delta.clear();
        }

        fn key(&mut self, key: Key) {
            let e =
                |pressed| UiEvent::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
            self.frame(vec![e(true)]);
            self.frame(vec![e(false)]);
        }

        fn lose(&mut self) {
            for _ in 0..200 {
                if self.app.game.phase == Phase::Over {
                    return;
                }
                self.key(Key::Space);
            }
            panic!("Spiel endet nicht");
        }
    }

    impl Drop for Robot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn vom_menue_bis_in_die_bestenliste() {
        let mut r = Robot::new("ablauf");
        r.key(Key::Enter);
        assert_eq!((r.app.view, r.app.game.phase), (View::Play, Phase::Running));
        r.lose();
        let score = r.app.game.score;
        assert!(score > 0 && r.app.naming.is_some());

        // Ohne Namen bleibt die Eingabe offen.
        r.frame(vec![]);
        r.key(Key::Enter);
        assert!(r.app.naming.is_some() && r.app.store.data.bestenliste.is_empty());
        r.frame(vec![]);
        r.frame(vec![UiEvent::Text("Anna".into())]);
        r.key(Key::Enter);
        assert_eq!(r.app.view, View::Scores);
        assert_eq!(r.app.fresh, Some(0));

        // Steht in der Datei und ist der Vorschlag für das nächste Mal.
        let (s, msg) = Store::open(r.dir.join("reihenweise.json"));
        assert!(msg.is_none());
        assert_eq!((s.data.bestenliste[0].name.as_str(), s.data.bestenliste[0].punkte), ("Anna", score));
        r.key(Key::Enter);
        r.lose();
        assert_eq!(r.app.naming.as_deref(), Some("Anna"));
    }

    #[test]
    fn pause_menue_und_weiterspielen() {
        let mut r = Robot::new("pause");
        r.key(Key::Enter);
        r.key(Key::Space);
        let score = r.app.game.score;
        r.key(Key::Escape);
        assert_eq!((r.app.view, r.app.game.phase), (View::Play, Phase::Paused));
        r.key(Key::Escape);
        assert_eq!(r.app.view, View::Menu);
        // Erster Punkt ist jetzt „Weiterspielen“.
        r.key(Key::Enter);
        assert_eq!((r.app.view, r.app.game.phase), (View::Play, Phase::Running));
        assert_eq!(r.app.game.score, score);
        // Menü: zwei nach unten ist die Bestenliste, nach oben geht es im Kreis.
        r.key(Key::P);
        r.key(Key::Escape);
        r.key(Key::ArrowUp);
        assert_eq!(r.app.selected, 4);
        for _ in 0..3 {
            r.key(Key::ArrowDown);
        }
        r.key(Key::Enter);
        assert_eq!(r.app.view, View::Scores);
        r.key(Key::Escape);
        assert_eq!(r.app.view, View::Menu);
    }
}
