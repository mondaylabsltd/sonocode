//! Musical shaping of the carriers (PROTOCOL §6.5, sender side; receivers do not depend on it).
//! Every carrier keeps carrying data; only its loudness changes.
//!
//! * signal (default): the sound of data, a pure beep on every symbol hopping over an A major
//!   pentatonic scale (1.76–4.43 kHz) over a soft open fifth, every frame opening with the same
//!   rising call A6 – E7 – A7.
//! * genie: Am(add9) – Fmaj7 – C(add9) – G6, a slow pentatonic bell melody, 1.5–3.6 kHz.
//! * chimes: A major I–V–vi–IV, a quick arpeggio of the chord, 1.6–5 kHz.

use crate::phy::{carrier_freq, comfort_gain, C};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Theme {
    Signal,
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
        Theme::Genie | Theme::Signal => &GENIE,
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
    if theme == Theme::Signal {
        return signal_gains(&signal_script(frame)[s], depth_for(modulation));
    }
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

// ---- signal -------------------------------------------------------------------------------

const SIGNAL_BED: [i32; 2] = [0, 7];
const SIGNAL_LOW: [i32; 4] = [24, 26, 28, 31];
const SIGNAL_HIGH: [i32; 4] = [33, 36, 38, 40];
const SIGNAL_CALL: [i32; 3] = [24, 31, 36];
const SIGNAL_WIDTH: f64 = 0.2;
const SIGNAL_REF: f64 = 1760.0;
// (floor dB relative to the drone, drone dB relative to a beep, brighten)
const SIGNAL_DEPTHS: [(f64, f64, f64); 2] = [(-8.0, -9.0, 0.0), (-6.0, -6.0, 0.25)];

/// Carrier amplitudes with the beeps `notes` (semitones from A4) over the open fifth.
pub fn signal_gains(notes: &[i32], depth: usize) -> Arc<Vec<f64>> {
    static CACHE: OnceLock<Mutex<HashMap<(Vec<i32>, usize), Arc<Vec<f64>>>>> = OnceLock::new();
    let key = (notes.to_vec(), depth);
    let mut map = CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap();
    if let Some(g) = map.get(&key) {
        return g.clone();
    }
    let (floor_db, bed_db, brighten) = SIGNAL_DEPTHS[depth];
    let bed = 10f64.powf(bed_db / 20.0);
    let floor = 10f64.powf(floor_db / 20.0);
    let mut g = vec![0.0; C];
    let (mut plain, mut shaped) = (0.0, 0.0);
    for q in 0..C {
        let f = carrier_freq(q);
        let s = semis(f);
        let mut v: f64 = 0.0;
        for &pc in &SIGNAL_BED {
            let d = note_distance(s, pc);
            v = v.max((-(d * d) / (2.0 * WIDTH * WIDTH)).exp());
        }
        let base = comfort_gain(f) * (f / 1500.0).powf(brighten);
        let mut amp = base * bed * floor.max(v);
        for &n in notes {
            let d = s - n as f64;
            amp = amp.max(base * (f / SIGNAL_REF).powf(0.375) * (-(d * d) / (2.0 * SIGNAL_WIDTH * SIGNAL_WIDTH)).exp());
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

/// The beeps of the 16 data symbols of frame `frame` (the same in every implementation).
pub fn signal_script(frame: u64) -> Vec<Vec<i32>> {
    let mut x = (frame as u32).wrapping_mul(2654435761).wrapping_add(0x50c0de30);
    let mut pick = |n: usize| -> usize {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        ((x >> 16) as usize) % n
    };
    let all: Vec<i32> = SIGNAL_LOW.iter().chain(SIGNAL_HIGH.iter()).copied().collect();
    let mut m: Vec<Vec<i32>> = SIGNAL_CALL.iter().map(|&n| vec![n]).collect();
    let mut last = SIGNAL_CALL[SIGNAL_CALL.len() - 1];
    let note = |set: &[i32], pick: &mut dyn FnMut(usize) -> usize, last: &mut i32| -> i32 {
        let i = pick(set.len());
        let mut n = set[i];
        if n == *last {
            n = set[(i + 1) % set.len()];
        }
        *last = n;
        n
    };
    while m.len() < 16 {
        let w = pick(8);
        if w < 3 {
            let a = note(&all, &mut pick, &mut last);
            let b = note(&all, &mut pick, &mut last);
            m.push(vec![a]);
            m.push(vec![b]);
        } else if w < 5 {
            let i = pick(SIGNAL_LOW.len() - 1);
            let (a, b) = (SIGNAL_LOW[i], SIGNAL_LOW[i + 1]);
            m.extend([vec![a], vec![b], vec![a], vec![b]]);
            last = b;
        } else if w < 7 {
            let a = note(&SIGNAL_HIGH, &mut pick, &mut last);
            let b = note(&SIGNAL_HIGH, &mut pick, &mut last);
            m.push(vec![a]);
            m.push(vec![b]);
        } else {
            let lo = note(&SIGNAL_LOW, &mut pick, &mut last);
            let hi = note(&SIGNAL_HIGH, &mut pick, &mut last);
            m.push(vec![lo, hi]);
        }
    }
    m.truncate(16);
    m
}
