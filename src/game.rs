//! Spielregeln: Steine aus vier Feldern fallen herunter, volle Reihen verschwinden.
//!
//! Alles hier ist rein (keine Uhr, keine Anzeige), damit es sich testen lässt.

pub const W: usize = 10;
pub const H: usize = 20;
/// So lange (s) leuchten volle Reihen, bevor sie verschwinden.
const CLEAR_SECS: f64 = 0.22;
/// So lange (s) bleibt ein aufliegender Stein mindestens noch beweglich.
const LOCK_SECS: f64 = 0.35;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    I,
    O,
    T,
    S,
    Z,
    J,
    L,
}

const KINDS: [Kind; 7] = [Kind::I, Kind::O, Kind::T, Kind::S, Kind::Z, Kind::J, Kind::L];

impl Kind {
    /// Kantenlänge des Drehkastens.
    fn size(self) -> i32 {
        match self {
            Kind::I => 4,
            Kind::O => 2,
            _ => 3,
        }
    }

    fn cells(self) -> [(i32, i32); 4] {
        match self {
            Kind::I => [(0, 1), (1, 1), (2, 1), (3, 1)],
            Kind::O => [(0, 0), (1, 0), (0, 1), (1, 1)],
            Kind::T => [(1, 0), (0, 1), (1, 1), (2, 1)],
            Kind::S => [(1, 0), (2, 0), (0, 1), (1, 1)],
            Kind::Z => [(0, 0), (1, 0), (1, 1), (2, 1)],
            Kind::J => [(0, 0), (0, 1), (1, 1), (2, 1)],
            Kind::L => [(2, 0), (0, 1), (1, 1), (2, 1)],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Piece {
    pub kind: Kind,
    pub rot: u8,
    pub x: i32,
    pub y: i32,
}

impl Piece {
    /// Felder auf dem Brett; Drehung im Uhrzeigersinn um den Drehkasten.
    pub fn cells(&self) -> [(i32, i32); 4] {
        let n = self.kind.size();
        self.kind.cells().map(|(mut cx, mut cy)| {
            for _ in 0..self.rot % 4 {
                (cx, cy) = (n - 1 - cy, cx);
            }
            (self.x + cx, self.y + cy)
        })
    }

    fn moved(self, dx: i32, dy: i32) -> Self {
        Self { x: self.x + dx, y: self.y + dy, ..self }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Ready,
    Running,
    Paused,
    Over,
}

/// Was im Spiel passiert ist (für Klänge und Anzeige).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Locked,
    Cleared(usize),
    Over,
}

pub struct Game {
    /// Liegende Felder mit dem Stein, zu dem sie gehörten (für die Farbe).
    pub board: [[Option<Kind>; W]; H],
    pub piece: Piece,
    pub next: Kind,
    bag: Vec<Kind>,
    rng: u64,
    pub phase: Phase,
    pub score: u32,
    pub lines: u32,
    /// Volle Reihen, die gerade aufleuchten.
    pub clearing: Vec<usize>,
    clear_left: f64,
    fall: f64,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let mut g = Self {
            board: [[None; W]; H],
            piece: Piece { kind: Kind::T, rot: 0, x: 0, y: 0 },
            next: Kind::T,
            bag: Vec::new(),
            rng: seed | 1,
            phase: Phase::Ready,
            score: 0,
            lines: 0,
            clearing: Vec::new(),
            clear_left: 0.0,
            fall: 0.0,
        };
        g.reset();
        g
    }

    /// Mit der Uhrzeit als Zufallsquelle.
    pub fn seeded() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self::new(seed)
    }

    fn reset(&mut self) {
        self.board = [[None; W]; H];
        self.score = 0;
        self.lines = 0;
        self.clearing.clear();
        self.fall = 0.0;
        self.next = self.draw_kind();
        self.spawn();
    }

    pub fn start(&mut self) {
        self.reset();
        self.phase = Phase::Running;
    }

    pub fn pause(&mut self) {
        if self.phase == Phase::Running {
            self.phase = Phase::Paused;
        }
    }

    pub fn resume(&mut self) {
        if self.phase == Phase::Paused {
            self.phase = Phase::Running;
        }
    }

    pub fn level(&self) -> u32 {
        1 + self.lines / 10
    }

    /// Sekunden pro Reihe Fall; wird mit jeder Stufe schneller.
    fn interval(&self) -> f64 {
        (0.8 * 0.85f64.powi(self.level() as i32 - 1)).max(0.05)
    }

    fn rand(&mut self) -> u64 {
        // xorshift64
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
    }

    /// Alle sieben Steine gemischt nacheinander, dann neu mischen.
    fn draw_kind(&mut self) -> Kind {
        if self.bag.is_empty() {
            self.bag = KINDS.to_vec();
            for i in (1..self.bag.len()).rev() {
                let j = (self.rand() % (i as u64 + 1)) as usize;
                self.bag.swap(i, j);
            }
        }
        self.bag.pop().expect("Beutel gefüllt")
    }

    fn collides(&self, p: &Piece) -> bool {
        p.cells().iter().any(|&(x, y)| {
            x < 0 || x >= W as i32 || y >= H as i32 || (y >= 0 && self.board[y as usize][x as usize].is_some())
        })
    }

    fn spawn(&mut self) -> bool {
        let kind = self.next;
        self.next = self.draw_kind();
        let top = kind.cells().iter().map(|c| c.1).min().unwrap_or(0);
        self.piece = Piece { kind, rot: 0, x: (W as i32 - kind.size()) / 2, y: -top };
        self.fall = 0.0;
        !self.collides(&self.piece)
    }

    fn active(&self) -> bool {
        self.phase == Phase::Running && self.clearing.is_empty()
    }

    pub fn shift(&mut self, dx: i32) -> bool {
        let p = self.piece.moved(dx, 0);
        if self.active() && !self.collides(&p) {
            self.piece = p;
            return true;
        }
        false
    }

    /// Drehen, notfalls etwas zur Seite rücken (an Wand oder Stapel).
    pub fn rotate(&mut self) -> bool {
        if !self.active() {
            return false;
        }
        let r = Piece { rot: (self.piece.rot + 1) % 4, ..self.piece };
        for dx in [0, -1, 1, -2, 2] {
            let p = r.moved(dx, 0);
            if !self.collides(&p) {
                self.piece = p;
                return true;
            }
        }
        false
    }

    /// Eine Reihe schneller; liegt der Stein auf, wird er abgelegt.
    pub fn soft_drop(&mut self, events: &mut Vec<Event>) {
        if !self.active() {
            return;
        }
        let p = self.piece.moved(0, 1);
        if self.collides(&p) {
            self.lock(events);
        } else {
            self.piece = p;
            self.score += 1;
            self.fall = 0.0;
        }
    }

    pub fn hard_drop(&mut self, events: &mut Vec<Event>) {
        if !self.active() {
            return;
        }
        let g = self.landing();
        self.score += 2 * (g.y - self.piece.y) as u32;
        self.piece = g;
        self.lock(events);
    }

    /// Wo der Stein landet, wenn er jetzt fällt.
    fn landing(&self) -> Piece {
        let mut p = self.piece;
        while !self.collides(&p.moved(0, 1)) {
            p = p.moved(0, 1);
        }
        p
    }

    fn lock(&mut self, events: &mut Vec<Event>) {
        for (x, y) in self.piece.cells() {
            if y < 0 {
                // Über den Rand gestapelt.
                self.game_over(events);
                return;
            }
            self.board[y as usize][x as usize] = Some(self.piece.kind);
        }
        events.push(Event::Locked);
        self.clearing = (0..H).filter(|&y| self.board[y].iter().all(|c| c.is_some())).collect();
        if self.clearing.is_empty() {
            self.next_piece(events);
        } else {
            self.clear_left = CLEAR_SECS;
        }
    }

    fn next_piece(&mut self, events: &mut Vec<Event>) {
        if !self.spawn() {
            self.game_over(events);
        }
    }

    fn game_over(&mut self, events: &mut Vec<Event>) {
        self.phase = Phase::Over;
        events.push(Event::Over);
    }

    fn remove_full_rows(&mut self, events: &mut Vec<Event>) {
        let n = self.clearing.len();
        let keep: Vec<[Option<Kind>; W]> =
            (0..H).filter(|y| !self.clearing.contains(y)).map(|y| self.board[y]).collect();
        self.board = [[None; W]; H];
        for (i, row) in keep.iter().enumerate() {
            self.board[H - keep.len() + i] = *row;
        }
        self.score += [0, 100, 300, 500, 800][n.min(4)] * self.level();
        self.lines += n as u32;
        self.clearing.clear();
        events.push(Event::Cleared(n));
        self.next_piece(events);
    }

    /// Zeit vergeht: Reihen leuchten aus, der Stein fällt.
    pub fn tick(&mut self, dt: f64, events: &mut Vec<Event>) {
        if self.phase != Phase::Running {
            return;
        }
        if !self.clearing.is_empty() {
            self.clear_left -= dt;
            if self.clear_left <= 0.0 {
                self.remove_full_rows(events);
            }
            return;
        }
        self.fall += dt;
        let step = self.interval();
        while self.active() {
            let p = self.piece.moved(0, 1);
            if self.collides(&p) {
                if self.fall < step.max(LOCK_SECS) {
                    break;
                }
                self.lock(events);
            } else {
                if self.fall < step {
                    break;
                }
                self.fall -= step;
                self.piece = p;
            }
        }
    }
}

/// Wiederholung einer gehaltenen Taste, unabhängig von den Einstellungen des Systems.
#[derive(Default)]
pub struct Repeat {
    /// Zeit bis zum nächsten Schritt; `None`, solange die Taste nicht oder gesperrt gehalten wird.
    next: Option<f64>,
}

impl Repeat {
    pub const DELAY: f64 = 0.17;
    pub const RATE: f64 = 0.045;

    /// Schritte in diesem Bild: `pressed` neue Anschläge, `held` = Taste ist unten.
    pub fn steps(&mut self, pressed: u32, held: bool, dt: f64) -> u32 {
        if pressed > 0 {
            self.next = held.then_some(Self::DELAY);
            return pressed;
        }
        if !held {
            self.next = None;
        }
        let Some(left) = &mut self.next else { return 0 };
        *left -= dt;
        let mut n = 0;
        while *left <= 0.0 {
            *left += Self::RATE;
            n += 1;
        }
        n
    }

    /// Nicht weiter wiederholen, bis die Taste neu gedrückt wird.
    pub fn block(&mut self) {
        self.next = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running() -> Game {
        let mut g = Game::new(42);
        g.start();
        g
    }

    #[test]
    fn beutel_liefert_alle_sieben() {
        let mut g = Game::new(7);
        g.bag.clear();
        let mut seen: Vec<Kind> = (0..7).map(|_| g.draw_kind()).collect();
        seen.sort_by_key(|k| *k as u8);
        assert_eq!(seen, KINDS.to_vec());
    }

    #[test]
    fn vier_drehungen_ergeben_den_ausgangsstein() {
        for kind in KINDS {
            let p = Piece { kind, rot: 0, x: 3, y: 3 };
            let mut a = p.cells();
            let mut b = Piece { rot: 4, ..p }.cells();
            a.sort();
            b.sort();
            assert_eq!(a, b);
        }
    }

    #[test]
    fn stein_bleibt_im_brett() {
        let mut g = running();
        for _ in 0..20 {
            g.shift(-1);
        }
        assert!(g.piece.cells().iter().all(|c| c.0 >= 0));
        for _ in 0..20 {
            g.shift(1);
        }
        assert!(g.piece.cells().iter().all(|c| c.0 < W as i32));
    }

    #[test]
    fn volle_reihe_verschwindet_und_zaehlt() {
        let mut g = running();
        // Unterste Reihe bis auf eine Lücke füllen, dazu einen senkrechten I-Stein in die Lücke.
        g.board[H - 1][..W - 1].fill(Some(Kind::O));
        g.piece = Piece { kind: Kind::I, rot: 1, x: W as i32 - 3, y: 0 };
        assert_eq!(g.piece.cells()[0].0, W as i32 - 1);
        let mut ev = Vec::new();
        g.hard_drop(&mut ev);
        assert_eq!(g.clearing, vec![H - 1]);
        g.tick(CLEAR_SECS + 0.01, &mut ev);
        assert!(ev.contains(&Event::Cleared(1)));
        assert_eq!(g.lines, 1);
        assert!(g.score >= 100);
        // Die drei übrigen Felder des I-Steins sind eine Reihe nach unten gerutscht.
        assert!((H - 3..H).all(|y| g.board[y][W - 1] == Some(Kind::I)));
        assert!(g.board[H - 4][W - 1].is_none());
    }

    #[test]
    fn voller_stapel_beendet_das_spiel() {
        let mut g = running();
        for (y, row) in g.board.iter_mut().enumerate() {
            for (x, c) in row.iter_mut().enumerate() {
                *c = ((x + y) % 2 == 0).then_some(Kind::O);
            }
        }
        let mut ev = Vec::new();
        g.hard_drop(&mut ev);
        assert_eq!(g.phase, Phase::Over);
        assert!(ev.contains(&Event::Over));
    }

    #[test]
    fn schwerkraft_laesst_fallen() {
        let mut g = running();
        let y = g.piece.y;
        let mut ev = Vec::new();
        g.tick(0.81, &mut ev);
        assert_eq!(g.piece.y, y + 1);
    }

    #[test]
    fn pause_haelt_an() {
        let mut g = running();
        g.pause();
        let y = g.piece.y;
        g.tick(5.0, &mut Vec::new());
        assert_eq!(g.piece.y, y);
        g.resume();
        assert_eq!(g.phase, Phase::Running);
    }

    #[test]
    fn aufliegender_stein_bleibt_kurz_beweglich() {
        let mut g = running();
        g.lines = 300; // höchste Geschwindigkeit
        g.piece = g.landing();
        g.fall = 0.0;
        let mut ev = Vec::new();
        g.tick(LOCK_SECS * 0.8, &mut ev);
        assert!(ev.is_empty());
        assert!(g.shift(1) || g.shift(-1));
        g.tick(LOCK_SECS * 0.4, &mut ev);
        assert!(ev.contains(&Event::Locked));
    }

    #[test]
    fn tastenwiederholung() {
        let mut r = Repeat::default();
        // Antippen: genau ein Schritt.
        assert_eq!(r.steps(1, true, 0.016), 1);
        assert_eq!(r.steps(0, false, 0.016), 0);
        // Halten: erst Pause, dann gleichmäßig.
        assert_eq!(r.steps(1, true, 0.016), 1);
        assert_eq!(r.steps(0, true, Repeat::DELAY - 0.01), 0);
        let n: u32 = (0..10).map(|_| r.steps(0, true, Repeat::RATE)).sum();
        assert!((9..=11).contains(&n), "{n}");
        // Gesperrt, bis die Taste losgelassen wird.
        r.block();
        assert_eq!(r.steps(0, true, 1.0), 0);
        r.steps(0, false, 0.016);
        assert_eq!(r.steps(1, true, 0.016), 1);
    }
}
