// Windowed-sinc interpolation, for two jobs:
//  - undo the clock offset between the two devices before a frame is demodulated (the
//    stretch would otherwise leak each carrier into its neighbours);
//  - convert a microphone stream that is not at 48 kHz.

const TAPS = 16; // either side
const PHASES = 256; // table resolution between samples
const KAISER_BETA = 7;

function bessel0(x) {
  let s = 1;
  let t = 1;
  for (let k = 1; k < 30; k++) {
    t *= (x / (2 * k)) ** 2;
    s += t;
  }
  return s;
}

const tables = new Map();
// cutoff: fraction of the input Nyquist frequency that passes
function table(cutoff) {
  const key = Math.round(cutoff * 1000);
  let t = tables.get(key);
  if (t) return t;
  t = new Float32Array((PHASES + 1) * 2 * TAPS);
  const i0 = bessel0(KAISER_BETA);
  for (let ph = 0; ph <= PHASES; ph++) {
    const frac = ph / PHASES;
    for (let k = -TAPS + 1; k <= TAPS; k++) {
      const d = k - frac;
      const w = bessel0(KAISER_BETA * Math.sqrt(Math.max(0, 1 - (d / TAPS) ** 2))) / i0;
      const s = d === 0 ? cutoff : Math.sin(Math.PI * d * cutoff) / (Math.PI * d);
      t[ph * 2 * TAPS + k + TAPS - 1] = s * w;
    }
  }
  tables.set(key, t);
  return t;
}

/**
 * out[j] = x at position start + j * step (fractional), j < count. Positions too close to
 * the ends of x read zeros. `cutoff` (0..1] limits the band when step > 1 (decimation).
 */
export function interpolate(x, start, step, count, cutoff = 1) {
  const t = table(Math.min(1, cutoff));
  const out = new Float32Array(count);
  for (let j = 0; j < count; j++) {
    const pos = start + j * step;
    const i = Math.floor(pos);
    const fr = pos - i;
    const ph = Math.round(fr * PHASES);
    const base = ph * 2 * TAPS;
    let acc = 0;
    const lo = i - TAPS + 1;
    if (lo >= 0 && i + TAPS < x.length) {
      for (let k = 0; k < 2 * TAPS; k++) acc += x[lo + k] * t[base + k];
    } else {
      for (let k = 0; k < 2 * TAPS; k++) {
        const idx = lo + k;
        if (idx >= 0 && idx < x.length) acc += x[idx] * t[base + k];
      }
    }
    out[j] = acc;
  }
  return out;
}

/** Streaming rate converter (for example 44100 -> 48000). */
export class RateConverter {
  constructor(fromRate, toRate) {
    this.step = fromRate / toRate;
    this.cutoff = Math.min(1, toRate / fromRate) * 0.96;
    this.buf = new Float32Array(0);
    this.pos = TAPS; // next output position within buf
  }

  push(samples) {
    const nb = new Float32Array(this.buf.length + samples.length);
    nb.set(this.buf);
    nb.set(samples, this.buf.length);
    this.buf = nb;
    const avail = this.buf.length - TAPS - 1;
    const count = Math.max(0, Math.floor((avail - this.pos) / this.step) + 1);
    const out = interpolate(this.buf, this.pos, this.step, count, this.cutoff);
    this.pos += count * this.step;
    const drop = Math.max(0, Math.floor(this.pos) - TAPS);
    this.buf = this.buf.slice(drop);
    this.pos -= drop;
    return out;
  }
}
