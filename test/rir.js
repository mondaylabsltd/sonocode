// Measure the speaker -> room -> microphone impulse response with a log sine sweep.
// `node test/rir.js [mic]` prints energy over time and the response per band.
import { playAndRecord } from './rec.js';
import { mkdirSync } from 'node:fs';
import { writeWav } from './wav.js';
import { fft } from '../src/core/fft.js';
import { writeFileSync } from 'node:fs';

const FS = 48000, T = 3, f1 = 200, f2 = 16000;
const n = FS * T;
const L = T / Math.log(f2 / f1);
const sweep = new Float32Array(n);
for (let i = 0; i < n; i++) {
  const t = i / FS;
  const fade = Math.min(1, i / 2400, (n - i) / 2400);
  sweep[i] = 0.5 * fade * Math.sin(2 * Math.PI * f1 * L * (Math.exp(t / L) - 1));
}
mkdirSync('test/out', { recursive: true });
const pad = new Float32Array(n + 48000);
pad.set(sweep, 12000);
writeWav('test/out/sweep.wav', pad);
let y = await playAndRecord('test/out/sweep.wav', pad.length / FS, 'test/out/sweep-rec.wav');
let M = 1;
while (M < y.length + n) M <<= 1;
const xr = new Float64Array(M), xi = new Float64Array(M), yr = new Float64Array(M), yi = new Float64Array(M);
xr.set(sweep); for (let i = 0; i < y.length; i++) yr[i] = y[i];
fft(xr, xi); fft(yr, yi);
for (let k = 0; k < M; k++) {
  const f = (Math.min(k, M - k) * FS) / M;
  const d = xr[k] * xr[k] + xi[k] * xi[k];
  // smooth taper 1.2–7.8 kHz (Hann edges of 600 Hz)
  const lo = Math.min(1, Math.max(0, (f - 900) / 600));
  const hi = Math.min(1, Math.max(0, (8100 - f) / 600));
  const w = (0.5 - 0.5 * Math.cos(Math.PI * lo)) * (0.5 - 0.5 * Math.cos(Math.PI * hi));
  const a = w ? (w * (yr[k] * xr[k] + yi[k] * xi[k])) / d : 0;
  const b = w ? (w * (yi[k] * xr[k] - yr[k] * xi[k])) / d : 0;
  yr[k] = a; yi[k] = b;
}
fft(yr, yi, true);
const h = Float64Array.from(yr, (v) => v / M);
let pk = 0;
for (let i = 1; i < h.length; i++) if (Math.abs(h[i]) > Math.abs(h[pk])) pk = i;
console.log('peak at', pk, 'samples (latency', (pk / FS * 1000).toFixed(1), 'ms)');
writeFileSync('test/out/rir.json', JSON.stringify(Array.from(h.subarray(pk - 480, pk + 24000))));
let tot = 0;
for (let i = pk - 480; i < pk + 24000; i++) tot += h[i] * h[i];
let acc = 0;
const marks = [-48, -10, 10, 48, 128, 256, 512, 1024, 2048, 4096, 8192, 16384];
let mi = 0;
for (let i = pk - 480; i < pk + 24000 && mi < marks.length; i++) {
  acc += h[i] * h[i];
  if (i - pk === marks[mi]) {
    console.log(`energy up to ${String(marks[mi]).padStart(6)} samples (${(marks[mi] / 48).toFixed(1).padStart(6)} ms): ${(100 * acc / tot).toFixed(1)}%   remaining ${(10 * Math.log10(Math.max(1e-9, 1 - acc / tot))).toFixed(1)} dB`);
    mi++;
  }
}
