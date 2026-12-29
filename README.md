# reihenweise

**Steine stapeln, Reihen füllen, Punkte sammeln.**
Ein schlichtes Stapelspiel für den Desktop: Steine aus vier Feldern fallen herunter, volle Reihen verschwinden. Die zehn besten Spiele stehen mit Namen in der Bestenliste.

Läuft unter Ubuntu/Debian, Red Hat/Rocky/Alma/Fedora und Windows.

### [⬇ Neueste Version herunterladen](https://github.com/shushyu/reihenweise/releases/latest)

## Steuerung

| Taste | Wirkung |
|---|---|
| **← →** | schieben (gedrückt halten geht auch) |
| **↑** | drehen |
| **↓** | schneller fallen |
| **Leertaste** | sofort fallen lassen |
| **P** oder **Esc** | Pause; in der Pause führt **Esc** ins Menü |

Menü und Listen lassen sich mit Pfeiltasten und **Enter** oder mit der Maus bedienen. Verliert das Fenster den Fokus, pausiert das Spiel. Aus dem Menü geht es mit **Weiterspielen** zurück.

## Punkte

| Aktion | Punkte |
|---|---|
| 1 / 2 / 3 / 4 Reihen auf einmal | 100 / 300 / 500 / 800 × Stufe |
| schneller fallen (↓) | 1 pro Feld |
| fallen lassen (Leertaste) | 2 pro Feld |

Alle zehn Reihen steigt die Stufe, und die Steine fallen schneller. Alle sieben Steine kommen gemischt je einmal, dann wird neu gemischt.

## Bestenliste

Reicht ein Spiel für die ersten zehn Plätze, fragt die App nach deinem Namen (höchstens 16 Zeichen). Der letzte Name ist beim nächsten Mal schon eingetragen. Bei gleicher Punktzahl bleibt der ältere Eintrag vorn.

Gespeichert wird nur auf deinem Rechner, in `reihenweise.json`:

- **Linux:** `~/.local/share/reihenweise/`
- **Windows:** `%APPDATA%\reihenweise\reihenweise\data\`
- **macOS:** `~/Library/Application Support/de.reihenweise.reihenweise/`

Mit `REIHENWEISE_DIR=/pfad` liegt die Datei in diesem Ordner. Ist sie nicht lesbar, legt die App zuerst eine Kopie an und startet dann mit einer leeren Liste.

## Installieren

| System | Datei | Installation |
|---|---|---|
| Ubuntu 22.04+ / Debian 12+ | `reihenweise_*_amd64.deb` | `sudo apt install ./reihenweise_*.deb` |
| RHEL / Rocky / Alma 8+, Fedora | `reihenweise-*.x86_64.rpm` | `sudo dnf install ./reihenweise-*.rpm` |
| Windows 10/11 | `reihenweise-*-windows-x64.zip` | entpacken, `reihenweise.exe` starten |

**Hinweis Windows:** Die SmartScreen-Warnung bestätigst du mit „Weitere Informationen“ → „Trotzdem ausführen“.

## Selbst bauen

```bash
# Ubuntu: Abhängigkeiten
sudo apt install libxkbcommon-dev libgl1-mesa-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev

cargo run --release            # starten
cargo test                     # Regeln, Speichern und Ablauf testen
packaging/macos/build-app.sh 0.1.0   # .app + .dmg (auf macOS)
```

Ein Tag wie `v0.1.0` startet `release.yml`: Der Workflow baut `.deb`, `.rpm` und die Windows-`.zip` und hängt sie an das GitHub-Release. Der Tag muss zur Version in `Cargo.toml` passen. `ci.yml` prüft bei jedem Push Format, Clippy und Tests auf Ubuntu und Windows.

## Aufbau

```
src/
  game.rs     Spielregeln (mit Tests)
  app.rs      Zustand, Tasten, Wechsel der Ansichten (mit Tests)
  menu.rs     Startmenü
  play.rs     Spielansicht, Pause, Namenseingabe
  scores.rs   Bestenliste
  store.rs    reihenweise.json laden und speichern (mit Tests)
  sound.rs    Klänge, in der App berechnet (Linux: ALSA, Windows/macOS: cpal)
  theme.rs    Farben, Schriften, Steine, Knöpfe
  window.rs   eigene Fensterleiste
packaging/    Icons, .desktop-Datei, macOS-Bundle
```

Technik: Rust, [egui/eframe](https://github.com/emilk/egui). Schrift: [Inter](https://rsms.me/inter/) (SIL Open Font License).

## Lizenz

MIT
