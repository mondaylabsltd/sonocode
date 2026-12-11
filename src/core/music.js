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
  const T = THEMES[theme];
  const chord = frame % T.chords.length;
  const m = melody(theme, chord);
  const step = Math.floor(s / T.hold);
  const within = s % T.hold;
  return musicGains(theme, chord, m[step % m.length], within ? T.decayDb : 0, depthFor(mod));
}
