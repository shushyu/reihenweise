//! Leise Bedien-Klänge.
//!
//! Alle Klänge werden beim Start aus Sinustönen berechnet (weicher Anschlag, langsames
//! Ausklingen, etwas Oberton wie bei einer Kalimba). Keine Audiodateien.
//!
//! Ausgabe:
//! * Linux: ALSA, zur Laufzeit aus `libasound.so.2` geladen. Es braucht also beim Bauen
//!   keine ALSA-Header, und ohne ALSA bleibt die App einfach stumm.
//! * Windows/macOS: `cpal`.
//!
//! Ein eigener Thread mischt und spielt; die Oberfläche schickt nur Nachrichten.

use std::sync::Arc;
use std::sync::mpsc::{self, Sender};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    /// Stein liegt.
    Lock,
    /// Reihe voll: zwei Töne aufwärts.
    Clear,
    /// Vier Reihen auf einmal: weicher Akkord.
    Four,
    /// Nächste Stufe.
    Level,
    /// Auswahl im Menü, Pause, Ansicht wechseln.
    Nav,
    /// Spiel vorbei.
    Over,
    /// Neuer Rekord.
    Record,
}

impl Sound {
    const ALL: [Sound; 7] =
        [Sound::Lock, Sound::Clear, Sound::Four, Sound::Level, Sound::Nav, Sound::Over, Sound::Record];

    /// Töne: (Frequenz Hz, Einsatz s, Lautstärke, Abklingzeit s).
    fn notes(self) -> &'static [(f32, f32, f32, f32)] {
        match self {
            // B5, ganz kurz
            Sound::Lock => &[(987.8, 0.0, 0.05, 0.045)],
            // E5 → A5
            Sound::Clear => &[(659.3, 0.0, 0.11, 0.16), (880.0, 0.075, 0.11, 0.26)],
            // C-Dur, leicht gebrochen
            Sound::Four => &[(523.3, 0.0, 0.055, 0.45), (659.3, 0.03, 0.05, 0.45), (784.0, 0.06, 0.045, 0.5)],
            // A5 → D6, nach dem Klang der Reihe
            Sound::Level => &[(880.0, 0.16, 0.06, 0.1), (1174.7, 0.24, 0.06, 0.2)],
            // weicher Holz-Tick
            Sound::Nav => &[(784.0, 0.0, 0.045, 0.035)],
            // A4 → E4
            Sound::Over => &[(440.0, 0.0, 0.11, 0.12), (329.6, 0.07, 0.11, 0.2)],
            // C5 – E5 – G5 – C6
            Sound::Record => &[
                (523.3, 0.0, 0.08, 0.3),
                (659.3, 0.11, 0.08, 0.35),
                (784.0, 0.22, 0.08, 0.4),
                (1046.5, 0.33, 0.08, 0.7),
            ],
        }
    }
}

/// Berechnet einen Klang als Mono-Samples (−1…1).
pub fn render(sound: Sound, rate: u32) -> Vec<f32> {
    use std::f32::consts::TAU;
    let rate_f = rate as f32;
    let notes = sound.notes();
    let len_s = notes.iter().map(|&(_, t0, _, tau)| t0 + 6.0 * tau).fold(0.0, f32::max);
    let n = (len_s * rate_f).ceil() as usize;
    let mut buf = vec![0.0f32; n];
    for &(freq, t0, amp, tau) in notes {
        let start = (t0 * rate_f) as usize;
        for (i, s) in buf.iter_mut().enumerate().skip(start) {
            let t = (i - start) as f32 / rate_f;
            let attack = (t / 0.004).min(1.0);
            let w = TAU * freq * t;
            // Grundton plus leiser Oberton, der schneller verklingt.
            let tone = w.sin() + 0.18 * (2.0 * w).sin() * (-t / (0.4 * tau)).exp();
            *s += amp * attack * (-t / tau).exp() * tone;
        }
    }
    // Letzte 5 ms ausblenden: kein Knacken am Ende.
    let fade = ((0.005 * rate_f) as usize).min(n);
    for k in 0..fade {
        buf[n - 1 - k] *= k as f32 / fade as f32;
    }
    buf
}

/// Mischt laufende Klänge.
struct Mixer {
    bank: Vec<(Sound, Arc<[f32]>)>,
    voices: Vec<(Arc<[f32]>, usize)>,
}

impl Mixer {
    fn new(rate: u32) -> Self {
        let bank = Sound::ALL.iter().map(|&s| (s, Arc::from(render(s, rate)))).collect();
        Self { bank, voices: Vec::new() }
    }

    fn start(&mut self, s: Sound) {
        if let Some((_, samples)) = self.bank.iter().find(|(k, _)| *k == s) {
            // Höchstens 8 gleichzeitig, sonst wird es bei schnellem Klicken zu viel.
            if self.voices.len() >= 8 {
                self.voices.remove(0);
            }
            self.voices.push((samples.clone(), 0));
        }
    }

    #[cfg(any(target_os = "linux", test))]
    fn idle(&self) -> bool {
        self.voices.is_empty()
    }

    /// Füllt `out` (mono) und entfernt fertige Klänge.
    fn fill(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        for (samples, pos) in &mut self.voices {
            let n = out.len().min(samples.len() - *pos);
            for (o, s) in out.iter_mut().zip(&samples[*pos..*pos + n]) {
                *o += s;
            }
            *pos += n;
        }
        self.voices.retain(|(samples, pos)| *pos < samples.len());
        for o in out.iter_mut() {
            *o = o.clamp(-1.0, 1.0);
        }
    }
}

/// Griff für die Oberfläche: `play` kehrt sofort zurück.
pub struct Sounds {
    tx: Sender<Sound>,
}

impl Sounds {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        backend::start(rx);
        Self { tx }
    }

    pub fn play(&self, s: Sound) {
        // Ohne Audiogerät ist der Empfänger weg: dann eben stumm.
        let _ = self.tx.send(s);
    }
}

// ---------------------------------------------------------------------------
// Linux: ALSA über dlopen
// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
mod backend {
    use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
    use std::sync::mpsc::Receiver;

    use super::{Mixer, Sound};

    const RATE: u32 = 48_000;
    /// 10 ms pro Block.
    const BLOCK: usize = 480;
    const LATENCY_US: c_uint = 50_000;
    const SND_PCM_STREAM_PLAYBACK: c_int = 0;
    const SND_PCM_FORMAT_S16_LE: c_int = 2;
    const SND_PCM_ACCESS_RW_INTERLEAVED: c_int = 3;

    type Open = unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
    type SetParams = unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
    type Writei = unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long;
    type Recover = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;

    pub fn start(rx: Receiver<Sound>) {
        let _ = std::thread::Builder::new().name("klang".into()).spawn(move || {
            // SAFETY: Signaturen entsprechen der ALSA-API (alsa/pcm.h); `pcm` wird nur in diesem Thread benutzt.
            let _ = unsafe { run(rx) };
        });
    }

    unsafe fn run(rx: Receiver<Sound>) -> Option<()> {
        unsafe {
            let lib = libloading::Library::new("libasound.so.2").ok()?;
            let open: libloading::Symbol<Open> = lib.get(c"snd_pcm_open").ok()?;
            let set_params: libloading::Symbol<SetParams> = lib.get(c"snd_pcm_set_params").ok()?;
            let writei: libloading::Symbol<Writei> = lib.get(c"snd_pcm_writei").ok()?;
            let recover: libloading::Symbol<Recover> = lib.get(c"snd_pcm_recover").ok()?;

            let mut pcm: *mut c_void = std::ptr::null_mut();
            if open(&mut pcm, c"default".as_ptr(), SND_PCM_STREAM_PLAYBACK, 0) < 0 || pcm.is_null() {
                return None;
            }
            if set_params(pcm, SND_PCM_FORMAT_S16_LE, SND_PCM_ACCESS_RW_INTERLEAVED, 1, RATE, 1, LATENCY_US) < 0 {
                return None;
            }

            let mut mixer = Mixer::new(RATE);
            let mut block = [0.0f32; BLOCK];
            let mut pcm16 = [0i16; BLOCK];
            // Nach dem letzten Klang noch etwas Stille schreiben, damit der Puffer sicher ausgespielt wird.
            let tail_blocks = (LATENCY_US as usize / 10_000) + 2;
            let mut tail = 0;
            loop {
                if mixer.idle() && tail == 0 {
                    // Nichts zu tun: schlafen, bis ein Klang kommt.
                    mixer.start(rx.recv().ok()?);
                    tail = tail_blocks;
                }
                while let Ok(s) = rx.try_recv() {
                    mixer.start(s);
                    tail = tail_blocks;
                }
                mixer.fill(&mut block);
                if mixer.idle() {
                    tail = tail.saturating_sub(1);
                } else {
                    tail = tail_blocks;
                }
                for (d, s) in pcm16.iter_mut().zip(&block) {
                    *d = (s * i16::MAX as f32) as i16;
                }
                let mut off = 0;
                while off < BLOCK {
                    let r = writei(pcm, pcm16[off..].as_ptr().cast(), (BLOCK - off) as c_ulong);
                    if r < 0 {
                        if recover(pcm, r as c_int, 1) < 0 {
                            return None;
                        }
                    } else {
                        off += r as usize;
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Windows, macOS: cpal
// ---------------------------------------------------------------------------

#[cfg(not(target_os = "linux"))]
mod backend {
    use std::sync::mpsc::Receiver;

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    use super::{Mixer, Sound};

    pub fn start(rx: Receiver<Sound>) {
        let _ = std::thread::Builder::new().name("klang".into()).spawn(move || {
            // Der Stream muss leben bleiben; er gehört diesem Thread.
            if let Some(_stream) = open(rx) {
                loop {
                    std::thread::park();
                }
            }
        });
    }

    fn open(rx: Receiver<Sound>) -> Option<cpal::Stream> {
        let device = cpal::default_host().default_output_device()?;
        let supported = device.default_output_config().ok()?;
        if supported.sample_format() != cpal::SampleFormat::F32 {
            return None;
        }
        let config: cpal::StreamConfig = supported.into();
        let channels = (config.channels as usize).max(1);
        let mut mixer = Mixer::new(config.sample_rate);
        let mut mono = Vec::new();
        let stream = device
            .build_output_stream(
                config,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    while let Ok(s) = rx.try_recv() {
                        mixer.start(s);
                    }
                    mono.resize(data.len() / channels, 0.0);
                    mixer.fill(&mut mono);
                    for (frame, v) in data.chunks_mut(channels).zip(&mono) {
                        frame.fill(*v);
                    }
                },
                |_| {},
                None,
            )
            .ok()?;
        stream.play().ok()?;
        Some(stream)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn klaenge_sind_leise_und_enden_still() {
        for s in Sound::ALL {
            let buf = render(s, 48_000);
            assert!(buf.len() > 1_000, "{s:?} zu kurz");
            let peak = buf.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.02 && peak < 0.35, "{s:?}: Spitze {peak}");
            assert!(buf.last().unwrap().abs() < 1e-4, "{s:?} endet nicht still");
        }
    }

    /// Spielt alle Klänge über das echte Audiogerät. Hörbar, daher nur auf Wunsch:
    /// `cargo test -- --ignored alle_klaenge_abspielen`
    #[test]
    #[ignore]
    fn alle_klaenge_abspielen() {
        let s = Sounds::new();
        std::thread::sleep(std::time::Duration::from_millis(300));
        for k in Sound::ALL {
            // Schlägt fehl, wenn der Audio-Thread beendet ist (kein Gerät, ALSA-Fehler).
            assert!(s.tx.send(k).is_ok(), "Audioausgabe nicht verfügbar");
            std::thread::sleep(std::time::Duration::from_millis(900));
        }
        assert!(s.tx.send(Sound::Nav).is_ok(), "Audioausgabe abgebrochen");
        std::thread::sleep(std::time::Duration::from_millis(300));
    }

    #[test]
    fn mixer_mischt_und_wird_wieder_leer() {
        let mut m = Mixer::new(8_000);
        m.start(Sound::Lock);
        m.start(Sound::Nav);
        let mut out = vec![0.0; 256];
        m.fill(&mut out);
        assert!(out.iter().any(|x| x.abs() > 0.0));
        for _ in 0..100 {
            m.fill(&mut out);
        }
        assert!(m.idle());
    }
}
