// Acoustic channel simulator: what happens between a speaker and a microphone.
//   - clock offset between the two devices (ppm), by windowed-sinc resampling
//   - the speaker and microphone: a band-pass with a random ripple
//   - the room: direct path, a few early reflections, an exponential diffuse tail (RT60)
//   - background noise: pink, at a given SNR measured in the 1.5–7.5 kHz band
//   - optional noise bursts (claps, speech) and a random start offset
import { fft } from './fft.js';
import { Rng } from '../src/core/util.js';

const FS = 48000;

function gauss(r) {
  const u = (r.next() + 1) / 4294967297;
  const v = r.next() / 4294967296;
  return Math.sqrt(-2 * Math.log(u)) * Math.cos(2 * Math.PI * v);
}

// FFT convolution (overlap-add)
export function convolve(x, h) {
  let n = 1;
  while (n < 2 * h.length) n <<= 1;
  const step = n - h.length + 1;
  const hr = new Float64Array(n);
  const hi = new Float64Array(n);
  hr.set(h);
  fft(hr, hi);
  const out = new Float32Array(x.length + h.length - 1);
  const re = new Float64Array(n);
  const im = new Float64Array(n);
  for (let s = 0; s < x.length; s += step) {
    re.fill(0);
    im.fill(0);
    for (let i = 0; i < step && s + i < x.length; i++) re[i] = x[s + i];
    fft(re, im);
    for (let i = 0; i < n; i++) {
      const a = re[i] * hr[i] - im[i] * hi[i];
      im[i] = re[i] * hi[i] + im[i] * hr[i];
      re[i] = a;
    }
    fft(re, im, true);
    for (let i = 0; i < n && s + i < out.length; i++) out[s + i] += re[i] / n;
  }
  return out;
}

// Resample so that the receiver's clock runs (1 + ppm 1e-6) times the sender's:
// output sample j is input at time j / (1 + ppm 1e-6)... expressed in sender samples.
export function resample(x, ratio, taps = 24) {
  const outLen = Math.floor((x.length - 2 * taps) * ratio);
  const out = new Float32Array(outLen);
  const cut = Math.min(1, 1 / ratio) * 0.95;
  for (let j = 0; j < outLen; j++) {
    const t = j / ratio + taps;
    const i0 = Math.floor(t);
    let acc = 0;
    for (let k = -taps + 1; k <= taps; k++) {
      const d = t - (i0 + k);
      const w = 0.5 + 0.5 * Math.cos((Math.PI * d) / taps); // Hann over +-taps
      const s = d === 0 ? 1 : Math.sin(Math.PI * d * cut) / (Math.PI * d);
      acc += x[i0 + k] * (d === 0 ? cut : s) * w;
    }
    out[j] = acc;
  }
  return out;
}

export function roomImpulse({ rt60 = 0.3, drr = 6, reflections = 4, seed = 1, delay = 40 } = {}) {
  const r = new Rng(seed);
  const len = Math.floor(rt60 * FS * 0.8) + delay + 1;
  const h = new Float64Array(len);
  h[delay] = 1;
  // early reflections within 1–8 ms
  for (let i = 0; i < reflections; i++) {
    const d = delay + 48 + (r.next() % 336);
    h[d] += (r.next() & 1 ? 1 : -1) * (0.2 + 0.4 * (r.next() / 2 ** 32));
  }
  // diffuse tail, starting 2 ms after the direct sound
  const decay = Math.log(1000) / (rt60 * FS);
  let e = 0;
  const tail = new Float64Array(len);
  for (let i = delay + 96; i < len; i++) {
    tail[i] = gauss(r) * Math.exp(-decay * (i - delay));
    e += tail[i] * tail[i];
  }
  // direct-to-reverberant ratio
  const directE = 1;
  const g = Math.sqrt(directE / (e * 10 ** (drr / 10)));
  for (let i = 0; i < len; i++) h[i] += tail[i] * g;
  return h;
}

// Band-pass device response with ripple, as a linear-phase FIR from a designed magnitude.
export function deviceResponse({ low = 600, high = 9000, ripple = 3, seed = 2 } = {}) {
  const n = 512;
  const re = new Float64Array(n);
  const im = new Float64Array(n);
  const r = new Rng(seed);
  const knots = Array.from({ length: 12 }, () => (r.next() / 2 ** 32 - 0.5) * 2 * ripple);
  for (let k = 0; k <= n / 2; k++) {
    const f = (k * FS) / n;
    const hp = 1 / Math.sqrt(1 + (low / Math.max(f, 1)) ** 4);
    const lp = 1 / Math.sqrt(1 + (f / high) ** 4);
    const kn = (Math.log2(Math.max(f, 100) / 100) / 8) * 11;
    const i = Math.min(10, Math.floor(kn));
    const fr = Math.min(1, kn - i);
    const db = knots[i] * (1 - fr) + knots[i + 1] * fr;
    const m = hp * lp * 10 ** (db / 20);
    re[k] = m;
    if (k && k < n / 2) re[n - k] = m;
  }
  fft(re, im, true);
  const h = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    const w = 0.5 - 0.5 * Math.cos((2 * Math.PI * (i + 0.5)) / n);
    h[i] = (re[(i + n / 2) % n] / n) * w;
  }
  return h;
}

// in-band power (1.5–7.5 kHz) via FFT of the whole signal, roughly
function bandPower(x, lo = 1500, hi = 7500) {
  let n = 1;
  while (n < Math.min(x.length, 1 << 18)) n <<= 1;
  const re = new Float64Array(n);
  const im = new Float64Array(n);
  for (let i = 0; i < n && i < x.length; i++) re[i] = x[i];
  fft(re, im);
  let p = 0;
  const k0 = Math.floor((lo * n) / FS);
  const k1 = Math.ceil((hi * n) / FS);
  for (let k = k0; k <= k1; k++) p += re[k] * re[k] + im[k] * im[k];
  return p;
}

export function pinkNoise(len, seed) {
  const r = new Rng(seed);
  const out = new Float32Array(len);
  let b0 = 0, b1 = 0, b2 = 0, b3 = 0, b4 = 0, b5 = 0, b6 = 0;
  for (let i = 0; i < len; i++) {
    const w = gauss(r) * 0.1;
    b0 = 0.99886 * b0 + w * 0.0555179;
    b1 = 0.99332 * b1 + w * 0.0750759;
    b2 = 0.969 * b2 + w * 0.153852;
    b3 = 0.8665 * b3 + w * 0.3104856;
    b4 = 0.55 * b4 + w * 0.5329522;
    b5 = -0.7616 * b5 - w * 0.016898;
    out[i] = b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362;
    b6 = w * 0.115926;
  }
  return out;
}

/**
 * Pass `x` through the channel. Options:
 *   ppm, rt60, drr, snr (dB, in band), device ({low, high, ripple}), lead (silence samples),
 *   bursts (count of 150 ms noise bursts at +burstDb over the signal), gain, seed
 */
export function channel(x, o = {}) {
  const seed = o.seed ?? 7;
  let y = x;
  if (o.device !== false) y = convolve(y, deviceResponse({ ...(o.device || {}), seed: seed + 1 }));
  if (o.rt60) y = convolve(y, roomImpulse({ rt60: o.rt60, drr: o.drr ?? 6, seed: seed + 2 }));
  if (o.ir) y = convolve(y, o.ir);
  if (o.ppm) y = resample(y, 1 + o.ppm * 1e-6);
  const lead = o.lead ?? 12345;
  const out = new Float32Array(y.length + lead + 4800);
  out.set(y, lead);
  const g = o.gain ?? 1;
  for (let i = 0; i < out.length; i++) out[i] *= g;
  if (o.snrAbs != null) {
    // absolute: total signal power against pink noise measured over 200 Hz - 8 kHz
    let ps = 0;
    for (let i = 0; i < y.length; i++) ps += y[i] * y[i];
    ps /= y.length;
    const nz = pinkNoise(out.length, seed + 3);
    const pn = (2 * bandPower(nz, 200, 8000)) / Math.min(nz.length, 1 << 18) / Math.min(nz.length, 1 << 18);
    const k = Math.sqrt((ps * g * g) / pn / 10 ** (o.snrAbs / 10));
    for (let i = 0; i < out.length; i++) out[i] += nz[i] * k;
  }
  if (o.snr != null) {
    const ps = bandPower(y) / Math.min(y.length, 1 << 18);
    const nz = pinkNoise(out.length, seed + 3);
    const pn = bandPower(nz) / Math.min(nz.length, 1 << 18);
    const k = Math.sqrt((ps * g * g) / pn / 10 ** (o.snr / 10));
    for (let i = 0; i < out.length; i++) out[i] += nz[i] * k;
  }
  if (o.bursts) {
    const r = new Rng(seed + 4);
    let rms = 0;
    for (let i = 0; i < y.length; i++) rms += y[i] * y[i];
    rms = Math.sqrt(rms / y.length) * g;
    const amp = rms * 10 ** ((o.burstDb ?? 6) / 20);
    for (let b = 0; b < o.bursts; b++) {
      const at = r.next() % Math.max(1, out.length - 7200);
      for (let i = 0; i < 7200; i++) out[at + i] += gauss(r) * amp;
    }
  }
  return out;
}

export { gauss };
