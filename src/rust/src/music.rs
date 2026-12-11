//! Musical shaping of the carriers (PROTOCOL §6.5, sender side; receivers do not depend on it).
//! Every carrier keeps carrying data; only its loudness changes.
//!
//! * genie (default): Am(add9) – Fmaj7 – C(add9) – G6, a slow pentatonic bell melody, 1.5–3.6 kHz.
//! * chimes: A major I–V–vi–IV, a quick arpeggio of the chord, 1.6–5 kHz.

use crate::phy::{carrier_freq, comfort_gain, C};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Theme {
    Genie,
    Chimes,
}

struct ThemeDef {
    chords: &'static [&'static [i32]],
    scale: Option<&'static [i32]>,
    low: f64,
    high: f64,
    hold: usize,
    decay_db: f64,
    pattern: Option<&'static [usize]>,
}

const GENIE: ThemeDef = ThemeDef {
    chords: &[&[0, 3, 7, 2], &[8, 0, 3, 7], &[3, 7, 10, 2], &[10, 2, 5, 7]],
    scale: Some(&[0, 3, 5, 7, 10]),
    low: 1500.0,
    high: 3600.0,
    hold: 2,
    decay_db: -7.0,
    pattern: Some(&[0, 2, 4, 3, 5, 4, 2, 1]),
};

const CHIMES: ThemeDef = ThemeDef {
    chords: &[&[0, 4, 7], &[7, 11, 14], &[9, 12, 16], &[5, 9, 12]],
    scale: None,
    low: 1600.0,
    high: 5000.0,
    hold: 1,
    decay_db: 0.0,
    pattern: None,
};

fn def(t: Theme) -> &'static ThemeDef {
    match t {
        Theme::Genie => &GENIE,
        Theme::Chimes => &CHIMES,
    }
}

const WIDTH: f64 = 0.3;
// (floor dB, bed dB, brighten): DBPSK–D8PSK, D16PSK
const DEPTHS: [(f64, f64, f64); 2] = [(-10.0, -7.0, 0.0), (-7.0, -5.0, 0.25)];

pub fn depth_for(modulation: u8) -> usize {
    if modulation == 4 {
        1
    } else {
        0
    }
}

fn semis(f: f64) -> f64 {
    12.0 * (f / 440.0).log2()
}

fn note_distance(s: f64, pc: i32) -> f64 {
    let d = (s - pc as f64).rem_euclid(12.0);
    d.min(12.0 - d)
}

fn notes_in(pcs: &[i32], low: f64, high: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let mut s = semis(low).ceil();
    while s <= semis(high) {
        if pcs.iter().any(|&pc| note_distance(s, pc) == 0.0) {
            out.push(s);
        }
        s += 1.0;
    }
    out
}

type Key = (Theme, usize, i64, i64, usize);

/// Carrier amplitudes for a chord with the note `lifted` (semitones from A4) at `lift_db`.
pub fn music_gains(theme: Theme, chord: usize, lifted: Option<f64>, lift_db: f64, depth: usize) -> Arc<Vec<f64>> {
    static CACHE: OnceLock<Mutex<HashMap<Key, Arc<Vec<f64>>>>> = OnceLock::new();
    let key = (theme, chord, lifted.map(|v| v as i64).unwrap_or(i64::MIN), lift_db as i64, depth);
    let mut map = CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap();
    if let Some(g) = map.get(&key) {
        return g.clone();
    }
    let t = def(theme);
    let (floor_db, bed_db, brighten) = DEPTHS[depth];
    let tones = t.chords[chord];
    let bed = if lifted.is_none() { 1.0 } else { 10f64.powf(bed_db / 20.0) };
    let floor = 10f64.powf(floor_db / 20.0);
    let lift = 10f64.powf(lift_db / 20.0);
    let mut g = vec![0.0; C];
    let (mut plain, mut shaped) = (0.0, 0.0);
    for q in 0..C {
        let f = carrier_freq(q);
        let s = semis(f);
        let mut v: f64 = 0.0;
        for &pc in tones {
            let d = note_distance(s, pc);
            v = v.max((-(d * d) / (2.0 * WIDTH * WIDTH)).exp());
        }
        let base = comfort_gain(f) * (f / 1500.0).powf(brighten);
        let mut amp = base * bed * floor.max(v);
        if let Some(l) = lifted {
            let d = s - l;
            amp = amp.max(lift * base * (f / t.low).powf(0.375) * (-(d * d) / (2.0 * WIDTH * WIDTH)).exp());
        }
        g[q] = amp;
        plain += comfort_gain(f).powi(2);
        shaped += amp * amp;
    }
    let k = (plain / shaped).sqrt();
    for v in g.iter_mut() {
        *v *= k;
    }
    let g = Arc::new(g);
    map.insert(key, g.clone());
    g
}

fn melody(theme: Theme, chord: usize) -> Vec<f64> {
    let t = def(theme);
    let notes = notes_in(t.scale.unwrap_or(t.chords[chord]), t.low, t.high);
    match t.pattern {
        Some(p) => p.iter().map(|&i| notes[i.min(notes.len() - 1)]).collect(),
        None => {
            let mut m = notes.clone();
            if notes.len() > 2 {
                m.extend(notes[1..notes.len() - 1].iter().rev());
            }
            m
        }
    }
}

/// Amplitudes of data symbol `s` of frame number `frame`.
pub fn data_gains(frame: u64, s: usize, modulation: u8, theme: Theme) -> Arc<Vec<f64>> {
    let t = def(theme);
    let chord = (frame % t.chords.len() as u64) as usize;
    let m = melody(theme, chord);
    let step = s / t.hold;
    let within = s % t.hold;
    music_gains(theme, chord, Some(m[step % m.len()]), if within > 0 { t.decay_db } else { 0.0 }, depth_for(modulation))
}

/// Amplitudes of the preamble and header: the plain comfort gains (§6.2).
pub fn preamble_gains() -> &'static [f64] {
    crate::phy::gains()
}
