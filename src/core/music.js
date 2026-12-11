// Musical shaping of the carriers (sender side; receivers do not depend on it).
//
// Every carrier keeps carrying data; only its loudness changes, so the speed is the same as
// with a flat spectrum. The energy is gathered on the notes of a chord in every octave of the
// band (the bed), and a melody note is lifted above it. The receiver measures the strength of
// every carrier in every frame and weights its soft bits, so the quieter carriers cost some
// signal-to-noise ratio and nothing else.
//
// Themes:
//   genie  — warm and a little mysterious: a dreamy minor progression of four-note chords
//            (Am(add9) – Fmaj7 – C(add9) – G6), a slow pentatonic melody low in the band, each
//            note ringing for two symbols and fading like a bell (4.7 notes a second).
//   chimes — bright: A major I–V–vi–IV, a quick run of chime notes (9.4 a second).
//   signal — the sound of data: a pure beep on every symbol (9.4 a second) hopping over an
//            A major pentatonic scale like the tones of an acoustic pairing, low "gurgling"
//            trills and two-tone beeps over a soft open fifth, every frame opening with the same
//            rising three-note call (the sound mark).

import { C, K0, N, FS, GAINS, comfortGain } from './phy.js';

const A4 = 440;
const WIDTH = 0.3; // semitones: width of a note (Gaussian sigma)

export const THEMES = {
  genie: {
    // pitch classes in semitones above A
    chords: [
      [0, 3, 7, 2], // Am(add9): A C E B
      [8, 0, 3, 7], // Fmaj7: F A C E
      [3, 7, 10, 2], // C(add9): C E G D
      [10, 2, 5, 7], // G6: G B D E
    ],
    scale: [0, 3, 5, 7, 10], // A minor pentatonic: A C D E G
    low: 1500, // Hz: register of the melody
    high: 3600,
    hold: 2, // symbols a melody note lasts
    decayDb: -7, // the note's level in its second symbol
    // the melody steps through the pentatonic notes of the register (indices, low to high)
    pattern: [0, 2, 4, 3, 5, 4, 2, 1],
  },
  chimes: {
    chords: [
      [0, 4, 7], // A major (I)
      [7, 11, 14], // E major (V)
      [9, 12, 16], // F# minor (vi)
      [5, 9, 12], // D major (IV)
    ],
    scale: null, // the melody walks the chord's own notes
    low: 1600,
    high: 5000,
    hold: 1,
    decayDb: 0,
    pattern: null, // up the chord, then down
  },
};

// How musical: the carriers between the notes (floor, relative to a bed note) and the chord bed
// (relative to the lifted note). The fastest modulation needs every carrier strong, so it gets
// a gentler shape (test/phy-sim.js, scenarios close and desk).
// `brighten` undoes part of the comfort tilt: the fastest modulation needs its high carriers.
const DEPTHS = [
  { floor: -10, bed: -7, brighten: 0 }, // DBPSK, DQPSK, D8PSK
  { floor: -7, bed: -5, brighten: 0.25 }, // D16PSK: -4.5 dB per octave instead of -6
];
/** Depth of the shaping for a modulation (bits per carrier 1..4). */
export const depthFor = (mod) => (mod === 4 ? 1 : 0);

function semis(f) {
  return 12 * Math.log2(f / A4);
}

function noteDistance(s, pc) {
  const d = (((s - pc) % 12) + 12) % 12; // 0..12
  return Math.min(d, 12 - d);
}

// notes (semitones from A4) of the given pitch classes between low and high Hz
function notesIn(pcs, low, high) {
  const out = [];
  for (let s = Math.ceil(semis(low)); s <= semis(high); s++) if (pcs.some((pc) => noteDistance(s, pc) === 0)) out.push(s);
  return out;
}

const cache = new Map();

/**
 * Amplitude of each carrier for theme `theme`, chord `chord`, with the note `lifted` (semitones
 * from A4, or null for none) at level `liftDb`, at depth `depth`. The power over the carriers is
 * the same as with the plain comfort gains.
 */
export function musicGains(theme, chord, lifted, liftDb = 0, depth = 0) {
  const key = `${theme}:${chord}:${lifted}:${liftDb}:${depth}`;
  let g = cache.get(key);
  if (g) return g;
  const T = THEMES[theme];
  g = new Float64Array(C);
  const tones = T.chords[chord];
  const bed = lifted == null ? 1 : 10 ** (DEPTHS[depth].bed / 20);
  const floor = 10 ** (DEPTHS[depth].floor / 20);
  const lift = 10 ** (liftDb / 20);
  let plain = 0;
  let shaped = 0;
  for (let q = 0; q < C; q++) {
    const f = ((K0 + q) * FS) / N;
    const s = semis(f);
    let v = 0;
    for (const pc of tones) {
      const d = noteDistance(s, pc);
      v = Math.max(v, Math.exp(-(d * d) / (2 * WIDTH * WIDTH)));
    }
    const base = comfortGain(f) * (f / 1500) ** DEPTHS[depth].brighten;
    let amp = base * bed * Math.max(floor, v);
    if (lifted != null) {
      // the melody keeps the dip of the comfort gains and half of their tilt, so that its high
      // notes still stand out above the bed
      const d = s - lifted;
      amp = Math.max(amp, lift * base * (f / T.low) ** 0.375 * Math.exp(-(d * d) / (2 * WIDTH * WIDTH)));
    }
    g[q] = amp;
    plain += comfortGain(f) ** 2;
    shaped += g[q] * g[q];
  }
  const k = Math.sqrt(plain / shaped);
  for (let q = 0; q < C; q++) g[q] *= k;
  cache.set(key, g);
  return g;
}

/**
 * Gains of the preamble and header symbols: the plain comfort gains. (A shaped preamble leaves
 * its quiet carriers to the echoes of the loud ones, and the receiver's first measurements,
 * clock offset and header, suffer.) It sounds as a short breath before each phrase.
 */
export const PREAMBLE_GAINS = GAINS;

const melodies = new Map();
function melody(theme, chord) {
  const key = `${theme}:${chord}`;
  let m = melodies.get(key);
  if (m) return m;
  const T = THEMES[theme];
  const notes = notesIn(T.scale || T.chords[chord], T.low, T.high);
  if (T.pattern) m = T.pattern.map((i) => notes[Math.min(i, notes.length - 1)]);
  else m = [...notes, ...notes.slice(1, -1).reverse()]; // up the chord, then down
  melodies.set(key, m);
  return m;
}

/** Gains of data symbol `s` of the frame numbered `frame`, modulation `mod`, theme `theme`. */
export function dataGains(frame, s, mod = 1, theme = 'genie') {
  if (theme === 'signal') return signalGains(signalScript(frame)[s], depthFor(mod));
  if (!THEMES[theme]) theme = 'genie';
  const T = THEMES[theme];
  const chord = frame % T.chords.length;
  const m = melody(theme, chord);
  const step = Math.floor(s / T.hold);
  const within = s % T.hold;
  return musicGains(theme, chord, m[step % m.length], within ? T.decayDb : 0, depthFor(mod));
}

// ---- signal -------------------------------------------------------------------------------

export const SIGNAL = {
  bed: [0, 7], // an open fifth (A, E) under the beeps
  low: [24, 26, 28, 31], // A6 B6 C#7 E7 (1.76–2.64 kHz), semitones from A4
  high: [33, 36, 38, 40], // F#7 A7 B7 C#8 (2.96–4.43 kHz)
  call: [[24], [31], [36]], // the sound mark: A6 – E7 – A7, rising, at the start of every frame
  width: 0.2, // semitones: a beep is almost a pure tone
  ref: 1760, // Hz: the beeps keep half of the comfort tilt above this
};
// floor (relative to the bed) and bed (relative to a beep), per depth
// (beep to floor: -17 dB, -12 dB at D16PSK, as with the genie; the drone kept low so the beeps
// stand out against it)
const SIGNAL_DEPTHS = [
  { floor: -8, bed: -9, brighten: 0 },
  { floor: -6, bed: -6, brighten: 0.25 },
];

/** Amplitudes with the beeps `notes` (semitones from A4) over the open fifth, at depth `depth`. */
export function signalGains(notes, depth = 0) {
  const key = `signal:${notes.join(',')}:${depth}`;
  let g = cache.get(key);
  if (g) return g;
  const P = SIGNAL_DEPTHS[depth];
  g = new Float64Array(C);
  const bed = 10 ** (P.bed / 20);
  const floor = 10 ** (P.floor / 20);
  let plain = 0;
  let shaped = 0;
  for (let q = 0; q < C; q++) {
    const f = ((K0 + q) * FS) / N;
    const s = semis(f);
    let v = 0;
    for (const pc of SIGNAL.bed) {
      const d = noteDistance(s, pc);
      v = Math.max(v, Math.exp(-(d * d) / (2 * WIDTH * WIDTH)));
    }
    const base = comfortGain(f) * (f / 1500) ** P.brighten;
    let amp = base * bed * Math.max(floor, v);
    for (const n of notes) {
      const d = s - n;
      amp = Math.max(amp, base * (f / SIGNAL.ref) ** 0.375 * Math.exp(-(d * d) / (2 * SIGNAL.width * SIGNAL.width)));
    }
    g[q] = amp;
    plain += comfortGain(f) ** 2;
    shaped += amp * amp;
  }
  const k = Math.sqrt(plain / shaped);
  for (let q = 0; q < C; q++) g[q] *= k;
  cache.set(key, g);
  return g;
}

// a small generator, the same in every implementation (32-bit LCG)
function lcg(seed) {
  let x = seed >>> 0;
  return (n) => {
    x = (Math.imul(x, 1664525) + 1013904223) >>> 0;
    return (x >>> 16) % n;
  };
}

const scripts = new Map();
/**
 * The beeps of the D data symbols of frame `frame`: the call, then "words" drawn from the
 * frame number: a chirp (two notes anywhere), a gurgle (a low trill of four), a leap (two
 * high notes) or a two-tone beep (one low and one high note together).
 */
export function signalScript(frame) {
  let m = scripts.get(frame);
  if (m) return m;
  const pick = lcg(Math.imul(frame, 2654435761) + 0x50c0de30);
  const all = [...SIGNAL.low, ...SIGNAL.high];
  m = SIGNAL.call.map((n) => n.slice());
  let last = m[m.length - 1][0];
  const note = (set) => {
    let n = set[pick(set.length)];
    if (n === last) n = set[(set.indexOf(n) + 1) % set.length];
    last = n;
    return n;
  };
  while (m.length < 16) {
    const w = pick(8);
    if (w < 3) m.push([note(all)], [note(all)]); // chirp
    else if (w < 5) {
      const i = pick(SIGNAL.low.length - 1); // gurgle
      const a = SIGNAL.low[i];
      const b = SIGNAL.low[i + 1];
      m.push([a], [b], [a], [b]);
      last = b;
    } else if (w < 7) m.push([note(SIGNAL.high)], [note(SIGNAL.high)]); // leap
    else {
      const lo = note(SIGNAL.low); // two-tone
      m.push([lo, note(SIGNAL.high)]);
    }
  }
  m.length = 16;
  if (scripts.size > 64) scripts.clear();
  scripts.set(frame, m);
  return m;
}
