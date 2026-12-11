// Streaming receiver front end: microphone samples in, packets out.
//
// Finding a frame takes two steps.
//  1. Detection. The preamble is the same N samples twice, and it stays periodic after
//     any echo, so M(t) = sum x[t+i] x[t+i+N] / energy, over N samples, is close to 1 on a
//     preamble whatever the room does, about CP/N on data and about 0 on other sound.
//  2. Timing. Near a detection, a matched filter with the preamble finds the strongest
//     path; the FFT windows are placed from it.
// After a frame decodes, the next one is expected FRAME_LEN later (stretched by the
// measured clock offset), and the matched filter is run there directly (the flywheel), so
// frames follow each other even when a noise hides a preamble from step 1.

import { fft } from './fft.js';
import { N, CP, C, K0, FRAME_LEN, PRE_PHASES, demodulateFrame } from './phy.js';
import { PREAMBLE_GAINS } from './music.js';
import { decodeFrame } from './codec.js';
import { interpolate } from './resample.js';

const ENV = (globalThis.process && globalThis.process.env) || {};
export const THRESHOLD = Number(ENV.SONO_TH || 0.4); // detection level of M(t)
const FLY = 192; // flywheel search: samples either side of the expected preamble
const TL = 2 * N; // matched filter template: the two copies of P

const TEMPLATE = (() => {
  const re = new Float64Array(N);
  const im = new Float64Array(N);
  for (let q = 0; q < C; q++) {
    const k = K0 + q;
    const a = (PRE_PHASES[q] * Math.PI) / 2;
    re[k] = PREAMBLE_GAINS[q] * Math.cos(a);
    im[k] = PREAMBLE_GAINS[q] * Math.sin(a);
    re[N - k] = re[k];
    im[N - k] = -im[k];
  }
  fft(re, im, true);
  const t = new Float64Array(TL);
  for (let i = 0; i < TL; i++) t[i] = re[i % N];
  let e = 0;
  for (const v of t) e += v * v;
  const norm = Math.sqrt(e);
  for (let i = 0; i < TL; i++) t[i] /= norm;
  return t;
})();

export class Listener {
  constructor() {
    this.buf = new Float32Array(FRAME_LEN * 3);
    this.base = 0; // absolute index of buf[0]
    this.len = 0;
    this.t = 0; // next lag of M(t)
    this.sums = null; // running sums for M at this.t
    this.run = null; // current stretch of M above the threshold
    this.blockUntil = 0; // no detection below this lag
    this.queue = []; // searches waiting for samples: { lo, hi, fly }
    this.drift = null; // clock offset (ppm), smoothed over the frames read
    this.stats = {
      frames: 0, // frames with a good header
      falseStarts: 0, // detections that were not frames
      packets: 0,
      goodPackets: 0,
      snr: null,
      drift: null,
      level: 0, // RMS of the last samples
      metric: 0, // highest M(t) of the last push
    };
  }

  get end() {
    return this.base + this.len;
  }

  /** Feed samples (48 kHz mono). Returns the frames read: { at, mod, rate, snr, drift, packets[] }. */
  push(samples) {
    this._append(samples);
    let lvl = 0;
    for (let i = 0; i < samples.length; i++) lvl += samples[i] * samples[i];
    if (samples.length) this.stats.level = Math.sqrt(lvl / samples.length);
    this.stats.metric = 0;
    const out = [];
    this._scan(out);
    this._drain(out);
    this._trim();
    return out;
  }

  _append(s) {
    if (this.len + s.length > this.buf.length) {
      const nb = new Float32Array(Math.max(this.buf.length * 2, this.len + s.length));
      nb.set(this.buf.subarray(0, this.len));
      this.buf = nb;
    }
    this.buf.set(s, this.len);
    this.len += s.length;
  }

  _trim() {
    let keep = this.t - 4 * N;
    for (const q of this.queue) keep = Math.min(keep, q.lo - 1024);
    const drop = keep - this.base;
    if (drop > FRAME_LEN) {
      this.buf.copyWithin(0, drop, this.len);
      this.len -= drop;
      this.base += drop;
    }
  }

  // M(t) over the new samples; frames are read as soon as their samples are in
  _scan(out) {
    const buf = this.buf;
    while (this.t + 2 * N < this.end) {
      this._drain(out);
      const t = this.t;
      const o = t - this.base;
      if (!this.sums || (t & 4095) === 0) {
        let p = 0;
        let e = 0;
        for (let i = 0; i < N; i++) {
          const a = buf[o + i];
          const b = buf[o + i + N];
          p += a * b;
          e += a * a + b * b;
        }
        this.sums = { p, e };
      }
      const s = this.sums;
      const m = s.e > 1e-10 ? (2 * s.p) / s.e : 0;
      if (m > this.stats.metric) this.stats.metric = m;
      this._detect(t, m);
      // slide by one
      const a0 = buf[o];
      const b0 = buf[o + N];
      const b1 = buf[o + 2 * N];
      s.p += b0 * b1 - a0 * b0;
      s.e += b1 * b1 - a0 * a0;
      this.t++;
    }
  }

  _detect(t, m) {
    if (t < this.blockUntil) {
      this.run = null;
      return;
    }
    if (m >= THRESHOLD) {
      if (!this.run) this.run = { first: t, best: m, bestAt: t };
      else if (m > this.run.best) {
        this.run.best = m;
        this.run.bestAt = t;
      }
      // wait for the plateau to end, or for no better point within CP + 512
      if (t - this.run.bestAt < CP + 512) return;
    }
    if (this.run) {
      // the best point lies on the plateau [p + echo, p + CP]
      const r = this.run;
      this.run = null;
      this.queue.push({ lo: r.bestAt - CP - 1024, hi: r.bestAt + 1024, fly: false });
      this.queue.sort((a, b) => a.lo - b.lo);
      this.blockUntil = r.bestAt + 2 * N;
    }
  }

  _drain(out) {
    while (this.queue.length && this.queue[0].hi + FRAME_LEN + 64 <= this.end) {
      const f = this._read(this.queue.shift());
      if (f) out.push(f);
    }
  }

  // best matched-filter position in [lo, hi]
  _align(lo, hi) {
    let best = -Infinity;
    let at = lo;
    for (let p = lo; p <= hi; p++) {
      let c = 0;
      const o = p + CP - this.base;
      for (let i = 0; i < TL; i++) c += this.buf[o + i] * TEMPLATE[i];
      if (c > best) {
        best = c;
        at = p;
      }
    }
    return at;
  }

  _read(q) {
    if (q.lo + CP < this.base) return null;
    const p = this._align(q.lo, q.hi);
    // read the frame at the sender's rate (the clock offset would leak each carrier into its
    // neighbours): with the offset measured on earlier frames, then with this frame's own
    const at = (ppm) => {
      if (Math.abs(ppm) <= 3) return demodulateFrame(this.buf, p - this.base);
      const step = 1 + ppm * 1e-6;
      const seg = interpolate(this.buf, p - this.base - 256 * step, step, FRAME_LEN + 512);
      const r = demodulateFrame(seg, 256);
      return r && { ...r, drift: r.drift + ppm };
    };
    const prior = this.drift ?? 0;
    let r = at(prior);
    if (r && Math.abs(r.drift - prior) > 3) {
      const r2 = at(r.drift);
      if (r2 && r2.snr > r.snr) r = r2;
    }
    // a false start can pass the 8-bit header check (1 in 256): a frame with an impossible clock
    // offset, or with no good packet at a negative SNR, is not a frame. Only frames that
    // delivered a packet teach the clock offset, so that a bogus one cannot mislead the next.
    const packets = r && Math.abs(r.drift) <= 1000 ? decodeFrame(r.mod, r.rate, r.llr) : null;
    const good = packets ? packets.filter((k) => k.ok).length : 0;
    if (!r || !packets || (good === 0 && r.snr < 0)) {
      if (!q.fly) this.stats.falseStarts++;
      return null;
    }
    if (good > 0)
      this.drift = this.drift == null || Math.abs(r.drift - this.drift) > 50 ? r.drift : 0.7 * this.drift + 0.3 * r.drift;
    this.stats.frames++;
    this.stats.snr = r.snr;
    this.stats.drift = r.drift;
    // the next frame follows directly
    const e = p + Math.round(FRAME_LEN * (1 + r.drift * 1e-6));
    this.queue.push({ lo: e - FLY, hi: e + FLY, fly: true });
    this.queue.sort((a, b) => a.lo - b.lo);
    this.blockUntil = Math.max(this.blockUntil, e + 2 * N);
    this.stats.packets += packets.length;
    this.stats.goodPackets += good;
    return { at: p, mod: r.mod, rate: r.rate, snr: r.snr, drift: r.drift, packets, llr: r.llr };
  }
}
