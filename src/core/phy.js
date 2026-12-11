// SonoCode physical layer: OFDM over sound.
//
// A frame is   [ preamble: CP | P | P ] [ header symbol ] [ D data symbols ]
// Every symbol is CP + N samples at 48 kHz. Carriers are the FFT bins K0 .. K0+C-1
// (1.5–9 kHz). Data is carried by the phase change of each carrier from one symbol
// to the next (differential PSK), so the receiver needs no channel estimate: the
// room, the speaker and the microphone only scale and rotate each carrier, and that
// cancels between neighbouring symbols. The second P is the phase reference of the
// header symbol, the header symbol is the reference of the first data symbol, and so on.

import { fft } from './fft.js';
import { Rng, mix32 } from './util.js';

export const FS = 48000; // samples per second
const ENV = (globalThis.process && globalThis.process.env) || {};
export const N = Number(ENV.SONO_N || 4096); // FFT size (85.3 ms)
export const CP = Number(ENV.SONO_CP || 1024); // cyclic prefix (21.3 ms): echoes up to this long cost nothing
export const NS = N + CP; // samples per symbol
export const K0 = (1500 * N) / FS; // first carrier: 1500 Hz
export const C = (7500 * N) / FS; // carriers: 1500 Hz .. 9000 Hz (640 at N 4096)
export const D = Number(ENV.SONO_D || 16); // data symbols per frame
export const RAMP = 64; // raised-cosine edge of every symbol, overlapping the next symbol's CP
export const PRE_LEN = CP + 2 * N; // preamble: CP + P + P
export const FRAME_LEN = PRE_LEN + (1 + D) * NS; // 96256 samples, 2.005 s
export const BACKOFF = Number(ENV.SONO_BO || CP / 2); // receiver: the FFT window starts this many samples before the nominal body

// Modulations: bits per carrier per symbol.
export const MODS = {
  1: { name: 'DBPSK', bits: 1 },
  2: { name: 'DQPSK', bits: 2 },
  3: { name: 'D8PSK', bits: 3 },
  4: { name: 'D16PSK', bits: 4 },
};

/** Coded bits carried by the data symbols of one frame. */
export function frameBits(mod) {
  return D * C * MODS[mod].bits;
}

// ---- comfort shaping (sender side only; the receiver does not depend on it) ----------
// Amplitude per carrier: a pink tilt (-3 dB per octave from 1.5 kHz) and a 5 dB dip around
// 3.5 kHz, where the ear is most sensitive. The signal sounds like soft rushing water
// rather than a hiss. Differential detection is blind to a fixed gain per carrier.
export function comfortGain(f) {
  const tilt = Math.sqrt(1500 / f);
  const o = Math.log2(f / 3500);
  const dipDb = 5 * Math.exp(-(o * o) / (2 * 0.45 * 0.45));
  return tilt * 10 ** (-dipDb / 20);
}

export const GAINS = (() => {
  const g = new Float64Array(C);
  for (let q = 0; q < C; q++) g[q] = comfortGain(((K0 + q) * FS) / N);
  return g;
})();

// ---- known sequences ------------------------------------------------------------------
function phaseSeq(seed) {
  const r = new Rng(seed);
  const out = new Uint8Array(C);
  for (let q = 0; q < C; q++) out[q] = r.next() & 3; // QPSK phase index
  return out;
}
export const PRE_PHASES = phaseSeq(0x50c0de01);
const HDR_WHITEN = (() => {
  const r = new Rng(0x50c0de02);
  return Uint8Array.from({ length: C }, () => r.next() & 1);
})();

// ---- header: 2 bytes, DBPSK, each bit on 8 carriers ------------------------------------
// byte 0: version (2 bits, 0) | modulation (3 bits, 1..4: bits per carrier) | code rate (2 bits, 0..3) | reserved (1 bit, 0)
// byte 1: CRC-8 (poly 0x07, init 0) of byte 0
export const HDR_BITS = 16;

export function crc8(b) {
  let c = b & 255;
  for (let i = 0; i < 8; i++) c = c & 0x80 ? ((c << 1) ^ 0x07) & 255 : (c << 1) & 255;
  return c;
}

export function packHeader({ mod, rate }) {
  const b0 = ((mod & 7) << 3) | ((rate & 3) << 1);
  return [b0, crc8(b0)];
}

export function unpackHeader(b0, b1) {
  if (crc8(b0) !== b1) return null;
  const version = b0 >>> 6;
  const mod = (b0 >>> 3) & 7;
  const rate = (b0 >>> 1) & 3;
  if (version !== 0 || mod < 1 || mod > 4 || b0 & 1) return null;
  return { mod, rate };
}

function headerBit(hdr, q) {
  const i = q % HDR_BITS;
  return ((hdr[i >>> 3] >>> (7 - (i & 7))) & 1) ^ HDR_WHITEN[q];
}

// ---- Gray mapping: phase step p (of 2^bits) carries the bits gray(p) = p ^ (p >> 1) ----------
const gray = (v) => v ^ (v >>> 1);
const INV_GRAY = [1, 2, 3, 4].map((bits) => {
  const t = new Uint8Array(1 << bits);
  for (let p = 0; p < 1 << bits; p++) t[gray(p)] = p;
  return t;
});

// ---- modulator -----------------------------------------------------------------------------

// Real time-domain body (N samples) from carrier phases (radians), with the comfort gains.
const _re = new Float64Array(N);
const _im = new Float64Array(N);
function body(phases, out, gains = GAINS) {
  _re.fill(0);
  _im.fill(0);
  for (let q = 0; q < C; q++) {
    const k = K0 + q;
    const a = gains[q];
    _re[k] = a * Math.cos(phases[q]);
    _im[k] = a * Math.sin(phases[q]);
    _re[N - k] = _re[k];
    _im[N - k] = -_im[k];
  }
  fft(_re, _im, true);
  for (let i = 0; i < N; i++) out[i] = _re[i];
  return out;
}

const RMS_UNIT = (() => {
  let s = 0;
  for (let q = 0; q < C; q++) s += GAINS[q] * GAINS[q];
  return Math.sqrt(2 * s); // RMS of body() output
})();

const RAMP_W = Float64Array.from({ length: RAMP }, (_, i) => 0.5 - 0.5 * Math.cos((Math.PI * (i + 0.5)) / RAMP));

// Add a segment: `len` samples of the periodic body starting at phase N - pre (so the first
// `pre` samples are the cyclic prefix), plus RAMP samples of cyclic suffix, edges windowed.
function addSegment(out, at, bodyBuf, pre, len, scale) {
  for (let i = 0; i < len + RAMP; i++) {
    let w = scale;
    if (i < RAMP) w *= RAMP_W[i];
    else if (i >= len) w *= RAMP_W[len + RAMP - 1 - i];
    const idx = at + i;
    if (idx < out.length) out[idx] += w * bodyBuf[(((i - pre) % N) + N) % N];
  }
}

/**
 * Samples of one frame: FRAME_LEN + RAMP floats (the last RAMP overlap the next frame).
 * `bits` holds frameBits(mod) coded bits (0/1), in carrier order: bit b of carrier q of
 * data symbol s is bits[(s * C + q) * bitsPerCarrier + b]. `level` is the output RMS.
 * `shape` gives the carrier amplitudes: `pre` for the preamble and the header, `data(s)` for
 * data symbol s (music.js); every set must have the power of GAINS.
 */
export function modulateFrame({ mod, rate }, bits, level = 0.25, shape = null) {
  const preG = shape ? shape.pre : GAINS;
  const dataG = shape ? shape.data : () => GAINS;
  const nb = MODS[mod].bits;
  const M = 1 << nb;
  const out = new Float32Array(FRAME_LEN + RAMP);
  const scale = level / RMS_UNIT;
  const ph = new Float64Array(C);
  const buf = new Float64Array(N);
  for (let q = 0; q < C; q++) ph[q] = (PRE_PHASES[q] * Math.PI) / 2;
  body(ph, buf, preG);
  addSegment(out, 0, buf, CP, PRE_LEN, scale);
  let at = PRE_LEN;
  const hdr = packHeader({ mod, rate });
  for (let q = 0; q < C; q++) if (headerBit(hdr, q)) ph[q] += Math.PI;
  body(ph, buf, preG);
  addSegment(out, at, buf, CP, NS, scale);
  at += NS;
  const inv = INV_GRAY[nb - 1];
  for (let s = 0; s < D; s++) {
    for (let q = 0; q < C; q++) {
      let v = 0;
      const o = (s * C + q) * nb;
      for (let b = 0; b < nb; b++) v = (v << 1) | bits[o + b];
      ph[q] += (inv[v] * 2 * Math.PI) / M;
    }
    body(ph, buf, dataG(s));
    addSegment(out, at, buf, CP, NS, scale);
    at += NS;
  }
  for (let i = 0; i < out.length; i++) out[i] = Math.max(-1, Math.min(1, out[i]));
  return out;
}

// ---- demodulator ---------------------------------------------------------------------------

// Carriers of the N samples at x[start..], corrected by a fractional delay `tau` (samples):
// the result is what a window started exactly `tau` later would give.
const _fr = new Float64Array(N);
const _fi = new Float64Array(N);
function carriers(x, start, tau, re, im) {
  for (let i = 0; i < N; i++) {
    _fr[i] = x[start + i];
    _fi[i] = 0;
  }
  fft(_fr, _fi);
  for (let q = 0; q < C; q++) {
    const k = K0 + q;
    const a = (2 * Math.PI * k * tau) / N;
    const c = Math.cos(a);
    const s = Math.sin(a);
    re[q] = _fr[k] * c - _fi[k] * s;
    im[q] = _fr[k] * s + _fi[k] * c;
  }
}

function wrap(a) {
  a %= 2 * Math.PI;
  if (a > Math.PI) a -= 2 * Math.PI;
  else if (a < -Math.PI) a += 2 * Math.PI;
  return a;
}

/**
 * Demodulate the frame whose preamble starts at sample `p` of `x` (x must hold
 * p + FRAME_LEN samples). Returns null when the header does not check, otherwise
 * { mod, rate, llr, snr, drift }: llr[i] > 0 when coded bit i (carrier order, as in
 * modulateFrame) is more likely 0; snr is the mean signal-to-noise ratio of the
 * differential products (dB); drift is the clock offset between the devices (ppm).
 */
export function demodulateFrame(x, p) {
  let pr = new Float64Array(C);
  let pi = new Float64Array(C);
  let cr = new Float64Array(C);
  let ci = new Float64Array(C);
  const b0 = p + CP - BACKOFF;
  // P1 -> P2: the phase change is the clock offset alone
  carriers(x, b0, 0, cr, ci);
  carriers(x, b0 + N, 0, pr, pi);
  let num = 0;
  let den = 0;
  for (let q = 0; q < C; q++) {
    const zr = pr[q] * cr[q] + pi[q] * ci[q];
    const zi = pi[q] * cr[q] - pr[q] * ci[q];
    const w = Math.hypot(zr, zi);
    const k = K0 + q;
    num += w * k * Math.atan2(zi, zr);
    den += w * k * k;
  }
  if (!(den > 0)) return null;
  let rate = -(num / den) / (2 * Math.PI); // delay gained per sample
  if (!Number.isFinite(rate) || Math.abs(rate) > 1e-3) rate = 0;
  const p2 = b0 + N;
  const symStart = (s) => p + PRE_LEN + s * NS + CP - BACKOFF; // s = 0: header

  // header (DBPSK, every bit on C / 16 carriers)
  let tau = (symStart(0) - p2) * rate;
  let sh = Math.round(tau);
  carriers(x, symStart(0) + sh, tau - sh, cr, ci);
  const soft = new Float64Array(HDR_BITS);
  for (let q = 0; q < C; q++) {
    const v = cr[q] * pr[q] + ci[q] * pi[q];
    soft[q % HDR_BITS] += HDR_WHITEN[q] ? -v : v;
  }
  const hb = [0, 0];
  for (let i = 0; i < HDR_BITS; i++) if (soft[i] < 0) hb[i >>> 3] |= 0x80 >>> (i & 7);
  const hdr = unpackHeader(hb[0], hb[1]);
  if (!hdr) return null;
  // SNR from the header symbol, whose bits are now known: the differential product along
  // the known phase is signal, across it is noise (half of the noise power)
  let sig = 0;
  let noi = 0;
  for (let q = 0; q < C; q++) {
    const sgn = headerBit(hb, q) ? -1 : 1;
    const re = (cr[q] * pr[q] + ci[q] * pi[q]) * sgn;
    const im = ci[q] * pr[q] - cr[q] * pi[q];
    sig += re;
    noi += im * im;
  }
  sig /= C;
  const hdrSnr = 10 * Math.log10((sig * sig) / Math.max((2 * noi) / C, 1e-30));
  [pr, cr] = [cr, pr];
  [pi, ci] = [ci, pi];

  // data: differential products, timing tracked symbol by symbol
  const nb = MODS[hdr.mod].bits;
  const M = 1 << nb;
  const step = (2 * Math.PI) / M;
  const zre = new Float64Array(D * C);
  const zim = new Float64Array(D * C);
  let rateSym = rate * NS;
  const powR = new Float64Array(C);
  const powI = new Float64Array(C);
  for (let s = 0; s < D; s++) {
    tau += rateSym;
    sh = Math.round(tau);
    carriers(x, symStart(s + 1) + sh, tau - sh, cr, ci);
    // 1. blind: z^M has no data left; the phase step of z^M between carriers d apart is
    //    M d slope. Spacings 1, 4, 16, 64, each unwrapped by the last, give a wide capture
    //    range (N / 2M samples) and a fine result.
    for (let q = 0; q < C; q++) {
      let mr = cr[q] * pr[q] + ci[q] * pi[q];
      let mi = ci[q] * pr[q] - cr[q] * pi[q];
      for (let j = 1; j < M; j <<= 1) {
        const t = mr * mr - mi * mi;
        mi = 2 * mr * mi;
        mr = t;
      }
      const g = Math.sqrt(Math.hypot(mr, mi)) || 1; // weight |z|^(M/2)
      powR[q] = mr / g;
      powI[q] = mi / g;
    }
    let slope0 = 0; // radians per carrier, relative to the predicted timing
    for (let d = 1; d < C / 2; d *= 4) {
      let ar = 0;
      let ai = 0;
      for (let q = d; q < C; q++) {
        ar += powR[q] * powR[q - d] + powI[q] * powI[q - d];
        ai += powI[q] * powR[q - d] - powR[q] * powI[q - d];
      }
      const phi = Math.atan2(ai, ar);
      const want = M * d * slope0;
      slope0 = (phi + 2 * Math.PI * Math.round((want - phi) / (2 * Math.PI))) / (M * d);
    }
    // 2. decision-directed fit around each start (the prediction, the blind slope); keep the
    //    one whose fit explains the symbol best. At low SNR the prediction wins; when the
    //    phone moves, the blind slope does.
    let dt = 0;
    let bestQ = -Infinity;
    for (const start of slope0 === 0 ? [0] : [0, slope0]) {
      let snum = 0;
      let sden = 0;
      for (let q = 0; q < C; q++) {
        const zr = cr[q] * pr[q] + ci[q] * pi[q];
        const zi = ci[q] * pr[q] - cr[q] * pi[q];
        const k = K0 + q;
        const ang = wrap(Math.atan2(zi, zr) - start * k);
        const res = wrap(ang - Math.round(ang / step) * step) + start * k;
        const w = Math.hypot(zr, zi);
        snum += w * k * res;
        sden += w * k * k;
      }
      const slope = sden > 0 ? snum / sden : 0;
      let Q = 0;
      for (let q = 0; q < C; q++) {
        const zr = cr[q] * pr[q] + ci[q] * pi[q];
        const zi = ci[q] * pr[q] - cr[q] * pi[q];
        Q += Math.hypot(zr, zi) * Math.cos(M * (Math.atan2(zi, zr) - slope * (K0 + q)));
      }
      if (Q > bestQ) {
        bestQ = Q;
        dt = -slope * (N / (2 * Math.PI)); // timing error of this symbol (samples)
      }
    }
    if (!(Math.abs(dt) < N / (4 * M))) dt = 0;
    tau += dt;
    rateSym += 0.25 * dt;
    // rotate this symbol to the corrected timing; it is the next symbol's reference
    for (let q = 0; q < C; q++) {
      const a = (2 * Math.PI * dt * (K0 + q)) / N;
      const c = Math.cos(a);
      const sn = Math.sin(a);
      const xr = cr[q] * c - ci[q] * sn;
      ci[q] = cr[q] * sn + ci[q] * c;
      cr[q] = xr;
      const o = s * C + q;
      zre[o] = cr[q] * pr[q] + ci[q] * pi[q];
      zim[o] = ci[q] * pr[q] - cr[q] * pi[q];
    }
    [pr, cr] = [cr, pr];
    [pi, ci] = [ci, pi];
  }

  // reliability of each carrier over the frame: mean amplitude A and the variance of the
  // error from the nearest constellation point
  const weight = new Float64Array(C);
  let snrSum = 0;
  for (let q = 0; q < C; q++) {
    let a = 0;
    let e = 0;
    for (let s = 0; s < D; s++) {
      const o = s * C + q;
      const mag = Math.hypot(zre[o], zim[o]);
      const ang = Math.atan2(zim[o], zre[o]);
      const t = Math.round(ang / step) * step;
      const dr = zre[o] - mag * Math.cos(t);
      const di = zim[o] - mag * Math.sin(t);
      a += mag;
      e += dr * dr + di * di + 1e-30;
    }
    a /= D;
    e /= D;
    // the residual misses the noise along the radius: double it
    const nv = 2 * e;
    weight[q] = a / nv;
    snrSum += (a * a) / nv;
  }
  // soft bits, max-log: correlation with the best point having the bit 0 minus with 1
  const llr = new Float32Array(frameBits(hdr.mod));
  const cosT = Float64Array.from({ length: M }, (_, i) => Math.cos(i * step));
  const sinT = Float64Array.from({ length: M }, (_, i) => Math.sin(i * step));
  const corr = new Float64Array(M);
  for (let s = 0; s < D; s++)
    for (let q = 0; q < C; q++) {
      const o = s * C + q;
      for (let i = 0; i < M; i++) corr[i] = zre[o] * cosT[i] + zim[o] * sinT[i];
      for (let b = 0; b < nb; b++) {
        let m0 = -Infinity;
        let m1 = -Infinity;
        for (let i = 0; i < M; i++) {
          if ((gray(i) >>> (nb - 1 - b)) & 1) {
            if (corr[i] > m1) m1 = corr[i];
          } else if (corr[i] > m0) m0 = corr[i];
        }
        llr[o * nb + b] = (m0 - m1) * weight[q];
      }
    }
  return { ...hdr, llr, snr: hdrSnr, dataSnr: 10 * Math.log10(snrSum / C), drift: (rateSym / NS) * 1e6 };
}
