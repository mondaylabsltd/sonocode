// Musical shaping of the carriers (sender side; receivers do not depend on it).
//
// Every carrier keeps carrying data; only its loudness changes, so the speed is the same as
// with a flat spectrum. The energy is gathered on the notes of a chord in every octave of the
// band (a soft chord bed), and in each data symbol one note of the chord, in one octave, is
// lifted well above the bed. Symbol after symbol the lifted note walks up and down the chord:
// a run of chimes, about nine notes a second, over a chord that changes every frame
// (I–V–vi–IV in A major). The receiver measures the strength of every carrier in every frame
// and weights its soft bits, so the quieter carriers cost some signal-to-noise ratio and
// nothing else.

import { C, K0, N, FS, GAINS, comfortGain } from './phy.js';

const A4 = 440;
// pitch classes in semitones above A
const CHORDS = [
  [0, 4, 7], // A major (I)
  [7, 11, 14], // E major (V)
  [9, 12, 16], // F# minor (vi)
  [5, 9, 12], // D major (IV)
];
const WIDTH = 0.3; // semitones: width of a note (Gaussian sigma)
// How musical: the carriers between the notes (floor, relative to a bed note) and the chord bed
// (relative to the lifted note). The faster modulations need every carrier strong, so they get
// a gentler shape (test/phy-sim.js, scenarios close and desk).
const DEPTHS = [
  { floor: -10, bed: -7 }, // DBPSK, DQPSK, D8PSK
  { floor: -7, bed: -5 }, // D16PSK
];
/** Depth of the shaping for a modulation (bits per carrier 1..4). */
export const depthFor = (mod) => (mod === 4 ? 1 : 0);
const MELODY_LOW = 1600; // Hz: the register of the lifted notes
const MELODY_HIGH = 5000;

function semis(f) {
  return 12 * Math.log2(f / A4);
}

function noteDistance(s, pc) {
  const d = (((s - pc) % 12) + 12) % 12; // 0..12
  return Math.min(d, 12 - d);
}

// the chord's notes in the melody register, low to high (semitones from A4)
function melodyNotes(chord) {
  const out = [];
  for (let s = Math.ceil(semis(MELODY_LOW)); s <= semis(MELODY_HIGH); s++)
    if (CHORDS[chord].some((pc) => noteDistance(s, pc) === 0)) out.push(s);
  return out;
}
const MELODY = CHORDS.map((_, c) => melodyNotes(c));

const cache = new Map();

/**
 * Amplitude of each carrier for chord `chord` (0..3) with the melody note `note` (an index
 * into the chord's melody notes, or -1 for none) lifted, at depth `depth` (0..2). The power
 * over the carriers is the same as with the plain comfort gains.
 */
export function musicGains(chord, note, depth = 0) {
  const key = (depth * 4 + chord) * 64 + note + 1;
  let g = cache.get(key);
  if (g) return g;
  g = new Float64Array(C);
  const tones = CHORDS[chord];
  const bed = note < 0 ? 1 : 10 ** (DEPTHS[depth].bed / 20);
  const floor = 10 ** (DEPTHS[depth].floor / 20);
  const lifted = note < 0 ? null : MELODY[chord][note];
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
    const base = comfortGain(f);
    let amp = base * bed * Math.max(floor, v);
    if (lifted != null) {
      // the melody keeps the dip of the comfort gains and half of their tilt, so that its high
      // notes still stand out above the bed
      const d = s - lifted;
      amp = Math.max(amp, base * (f / MELODY_LOW) ** 0.25 * Math.exp(-(d * d) / (2 * WIDTH * WIDTH)));
    }
    g[q] = amp;
    plain += base * base;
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
 * clock offset and header, suffer.) It sounds as a short breath before each phrase of chimes.
 */
export const PREAMBLE_GAINS = GAINS;

/**
 * Gains of data symbol `s` of the frame numbered `frame`, modulation `mod`: the melody walks up
 * the chord, then down.
 */
export function dataGains(frame, s, mod = 1) {
  const chord = frame % CHORDS.length;
  const n = MELODY[chord].length;
  const period = 2 * (n - 1);
  const i = s % period;
  return musicGains(chord, i < n ? i : period - i, depthFor(mod));
}
