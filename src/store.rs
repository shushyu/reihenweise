//! Bestenliste, letzter Name und Töne in einer Datei: `reihenweise.json`.
//!
//! Orte (über `directories`):
//! * Linux:   ~/.local/share/reihenweise/
//! * macOS:   ~/Library/Application Support/de.reihenweise.reihenweise/
//! * Windows: %APPDATA%\reihenweise\reihenweise\data\
//!
//! Mit der Umgebungsvariable `REIHENWEISE_DIR` liegt die Datei in diesem Ordner.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

/// Aktuelle Version des Dateiformats.
const VERSION: u32 = 1;
/// So viele Einträge hat die Bestenliste.
pub const TOP: usize = 10;
/// Längster Name in Zeichen.
pub const NAME_MAX: usize = 16;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub punkte: u32,
    pub reihen: u32,
    pub datum: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Data {
    version: u32,
    /// Leise Klänge.
    #[serde(default = "yes")]
    pub toene: bool,
    /// Zuletzt eingetragener Name, als Vorschlag.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub bestenliste: Vec<Entry>,
}

fn yes() -> bool {
    true
}

impl Default for Data {
    fn default() -> Self {
        Self { version: VERSION, toene: true, name: String::new(), bestenliste: Vec::new() }
    }
}

impl Data {
    /// Platz (ab 0), den `punkte` erreichen würden; `None`, wenn es nicht für die Liste reicht.
    /// Bei Gleichstand bleibt der ältere Eintrag vorn.
    pub fn rank(&self, punkte: u32) -> Option<usize> {
        let i = self.bestenliste.iter().take_while(|e| e.punkte >= punkte).count();
        (punkte > 0 && i < TOP).then_some(i)
    }

    pub fn best(&self) -> Option<&Entry> {
        self.bestenliste.first()
    }

    /// Trägt ein und liefert den Platz (ab 0).
    pub fn add(&mut self, e: Entry) -> Option<usize> {
        let i = self.rank(e.punkte)?;
        self.name = e.name.clone();
        self.bestenliste.insert(i, e);
        self.bestenliste.truncate(TOP);
        Some(i)
    }
}

/// Name für die Liste: ohne Steuerzeichen und doppelte Leerzeichen, höchstens `NAME_MAX` Zeichen.
pub fn clean_name(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s.chars().take(NAME_MAX).collect::<String>().trim_end().to_string()
}

enum LoadError {
    Broken(String),
    /// Von einer neueren Version der App: nicht anfassen.
    Newer(String),
}

impl LoadError {
    fn text(self) -> String {
        match self {
            LoadError::Broken(s) | LoadError::Newer(s) => s,
        }
    }
}

pub struct Store {
    path: PathBuf,
    pub data: Data,
    /// Datei nicht überschreiben (neuere Version oder defekt und nicht gesichert).
    locked: bool,
    /// Defekte Datei ist gesichert und darf ersetzt werden.
    replace: bool,
}

impl Store {
    pub fn detect_path() -> PathBuf {
        let dir = match std::env::var_os("REIHENWEISE_DIR") {
            Some(d) => PathBuf::from(d),
            None => {
                ProjectDirs::from("de", "reihenweise", "reihenweise").map(|p| p.data_dir().into()).unwrap_or_default()
            }
        };
        dir.join("reihenweise.json")
    }

    /// Lädt die Datei. Ist sie defekt, wird sie kopiert und die App startet leer; dazu gibt es eine Meldung.
    pub fn open(path: PathBuf) -> (Self, Option<String>) {
        let mut s = Self { path, data: Data::default(), locked: false, replace: false };
        let msg = match load(&s.path) {
            Ok(d) => {
                s.data = d.unwrap_or_default();
                None
            }
            Err(LoadError::Newer(e)) => {
                s.locked = true;
                Some(format!("Bestenliste nicht geladen, Speichern gesperrt – {e}"))
            }
            Err(LoadError::Broken(e)) => match backup(&s.path) {
                Ok(name) => {
                    s.replace = true;
                    Some(format!("Bestenliste nicht lesbar, Kopie als {name} gesichert – {e}"))
                }
                Err(b) => {
                    s.locked = true;
                    Some(format!("Bestenliste nicht lesbar und nicht gesichert, Speichern gesperrt – {e} / {b}"))
                }
            },
        };
        (s, msg)
    }

    /// Ändert den Stand und speichert ihn. Vorher wird die Datei neu gelesen, damit Einträge eines
    /// zweiten Fensters erhalten bleiben. Scheitert das Speichern, gilt die Änderung für die Sitzung.
    pub fn update<T>(&mut self, change: impl FnOnce(&mut Data) -> T) -> (T, Result<(), String>) {
        let mut ready = Ok(());
        if self.locked {
            ready = Err("Datei ist gesperrt".to_string());
        } else {
            match load(&self.path) {
                Ok(Some(d)) => self.data = d,
                Ok(None) => {}
                Err(LoadError::Broken(_)) if self.replace => {}
                Err(e) => ready = Err(e.text()),
            }
        }
        let out = change(&mut self.data);
        let res = ready.and_then(|()| save(&self.path, &self.data)).map_err(|e| format!("Nicht gespeichert – {e}"));
        if res.is_ok() {
            self.replace = false;
        }
        (out, res)
    }
}

/// `None`, wenn es die Datei noch nicht gibt.
fn load(path: &Path) -> Result<Option<Data>, LoadError> {
    let broken = |e: &dyn std::fmt::Display| LoadError::Broken(format!("{}: {e}", path.display()));
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(broken(&e)),
    };
    // Erst nur die Version: ein neueres Format muss sonst nicht zu unserem passen.
    #[derive(Deserialize)]
    struct Head {
        version: u32,
    }
    let head: Head = serde_json::from_str(&text).map_err(|e| broken(&e))?;
    if head.version > VERSION {
        return Err(LoadError::Newer(format!("{}: von einer neueren Version", path.display())));
    }
    let mut d: Data = serde_json::from_str(&text).map_err(|e| broken(&e))?;
    // Von Hand geänderte Dateien: Reihenfolge, Länge und Namen in Ordnung bringen.
    d.bestenliste.sort_by_key(|e| std::cmp::Reverse(e.punkte));
    d.bestenliste.truncate(TOP);
    for e in &mut d.bestenliste {
        e.name = clean_name(&e.name);
    }
    d.name = clean_name(&d.name);
    Ok(Some(d))
}

fn backup(path: &Path) -> Result<String, String> {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let name = format!("reihenweise.json.defekt-{stamp}");
    fs::copy(path, path.with_file_name(&name)).map_err(|e| e.to_string())?;
    Ok(name)
}

/// Erst in eine Temp-Datei schreiben, dann umbenennen: kein halber Zustand bei Absturz.
fn save(path: &Path, data: &Data) -> Result<(), String> {
    let text = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| err(dir, e))?;
    }
    let tmp = path.with_extension("tmp");
    let mut f = fs::File::create(&tmp).map_err(|e| err(&tmp, e))?;
    f.write_all(text.as_bytes()).and_then(|()| f.sync_all()).map_err(|e| err(&tmp, e))?;
    drop(f);
    fs::rename(&tmp, path).map_err(|e| err(path, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, punkte: u32) -> Entry {
        Entry { name: name.into(), punkte, reihen: 1, datum: NaiveDate::from_ymd_opt(2027, 1, 4).unwrap() }
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("reihenweise-{name}-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn platzierung() {
        let mut d = Data::default();
        assert_eq!(d.rank(0), None);
        assert_eq!(d.add(entry("A", 500)), Some(0));
        assert_eq!(d.add(entry("B", 900)), Some(0));
        // Gleichstand: der ältere Eintrag bleibt vorn.
        assert_eq!(d.add(entry("C", 500)), Some(2));
        for i in 0..7 {
            d.add(entry("X", 1_000 + i));
        }
        assert_eq!(d.bestenliste.len(), TOP);
        assert_eq!(d.rank(500), None);
        assert_eq!(d.rank(501), Some(8));
        d.add(entry("D", 501));
        assert_eq!(d.bestenliste.len(), TOP);
        assert_eq!(d.name, "D");
    }

    #[test]
    fn namen() {
        assert_eq!(clean_name("  Anna \n  Maria "), "Anna Maria");
        assert_eq!(clean_name("   "), "");
        assert_eq!(clean_name("ÄÖÜäöüß1234567890"), "ÄÖÜäöüß123456789");
    }

    #[test]
    fn zwei_fenster_verlieren_nichts() {
        let d = dir("zwei");
        let path = d.join("reihenweise.json");
        let (mut a, _) = Store::open(path.clone());
        let (mut b, _) = Store::open(path.clone());
        a.update(|d| d.add(entry("A", 100))).1.unwrap();
        b.update(|d| d.add(entry("B", 200))).1.unwrap();
        let (c, msg) = Store::open(path);
        assert!(msg.is_none());
        let names: Vec<_> = c.data.bestenliste.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["B", "A"]);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn defekte_und_neuere_dateien() {
        let d = dir("defekt");
        let path = d.join("reihenweise.json");
        fs::write(&path, "{ kaputt").unwrap();
        let (mut s, msg) = Store::open(path.clone());
        assert!(msg.unwrap().contains("Kopie"));
        s.update(|d| d.add(entry("A", 100))).1.unwrap();
        let copies = fs::read_dir(&d).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().contains("defekt"));
        assert_eq!(copies.count(), 1);

        // Während des Spiels defekt geworden: nicht überschreiben, Eintrag bleibt in der Sitzung.
        fs::write(&path, "{ kaputt").unwrap();
        assert!(s.update(|d| d.add(entry("B", 200))).1.is_err());
        assert_eq!(s.data.bestenliste.len(), 2);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ kaputt");

        fs::write(&path, r#"{"version":2}"#).unwrap();
        let (mut s, msg) = Store::open(path.clone());
        assert!(msg.is_some());
        assert!(s.update(|d| d.toene = false).1.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), r#"{"version":2}"#);
        let _ = fs::remove_dir_all(d);
    }
}
