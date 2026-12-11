// Physical layer through the simulated channel: frames of random packets in,
// codewords recovered out. `node test/phy-sim.js [scenario...]`
import { modulateFrame, FRAME_LEN, RAMP, MODS } from '../src/core/phy.js';
import { encodeFrame, frameLayout, RATES } from '../src/core/codec.js';
import { sealPacket } from '../src/core/packet.js';
import { Listener } from '../src/core/listen.js';
import { Rng } from '../src/core/util.js';
import { channel } from './channel.js';
import { readFileSync } from 'node:fs';
import { PREAMBLE_GAINS, dataGains } from '../src/core/music.js';
import { GAINS } from '../src/core/phy.js';

// speaker -> room -> microphone of a laptop, measured with test/rir.js (first 180 ms)
const measured = Float64Array.from(JSON.parse(readFileSync(new URL('./data/rir-laptop.json', import.meta.url), 'utf8')));

export function makeSignal({ mod = 2, rate = 0, frames = 6, seed = 1, level = 0.25, style = process.env.STYLE || 'genie' } = {}) {
  const r = new Rng(seed);
  const { m, k } = frameLayout(mod, rate);
  const sent = [];
  const out = new Float32Array(frames * FRAME_LEN + RAMP);
  for (let f = 0; f < frames; f++) {
    const msgs = [];
    for (let c = 0; c < m; c++) {
      const msg = new Uint8Array(k);
      for (let i = 0; i < k - 2; i++) msg[i] = r.next() & 255;
      msgs.push(sealPacket(msg));
    }
    sent.push(msgs);
    const shape = { pre: PREAMBLE_GAINS, data: style === 'plain' ? () => GAINS : (sym) => dataGains(f, sym, mod, style === 'chimes' ? 'chimes' : 'genie') };
    const s = modulateFrame({ mod, rate }, encodeFrame(mod, rate, msgs), level, shape);
    for (let i = 0; i < s.length; i++) out[f * FRAME_LEN + i] += s[i];
  }
  return { samples: out, sent };
}

export function listenAll(samples, chunk = 4096) {
  const L = new Listener();
  const frames = [];
  for (let i = 0; i < samples.length; i += chunk) frames.push(...L.push(samples.subarray(i, i + chunk)));
  return { frames, stats: L.stats };
}

export function score(sent, frames) {
  const all = new Set(sent.flat().map((m) => Buffer.from(m).toString('hex')));
  let ok = 0;
  let bad = 0;
  for (const f of frames)
    for (const c of f.packets)
      if (c.ok) {
        if (all.has(Buffer.from(c.bytes).toString('hex'))) ok++;
        else bad++;
      }
  return { ok, bad, total: sent.flat().length };
}

export const SCENARIOS = {
  clean: { device: false },
  device: {},
  'snr20': { snr: 20 },
  'snr15': { snr: 15 },
  'snr12': { snr: 12 },
  'snr9': { snr: 9 },
  'snr6': { snr: 6 },
  'ppm+150': { ppm: 150, snr: 25 },
  'ppm-300': { ppm: -300, snr: 25 },
  'room 0.3s drr6': { rt60: 0.3, drr: 6, snr: 25 },
  'room 0.5s drr0': { rt60: 0.5, drr: 0, snr: 25 },
  'room 0.6s drr-3': { rt60: 0.6, drr: -3, snr: 25 },
  'room+ppm+snr15': { rt60: 0.4, drr: 3, ppm: 80, snr: 15 },
  bursts: { snr: 25, bursts: 4, burstDb: 6 },
  'ppm60': { ppm: 60 },
  'ppm150': { ppm: 150 },
  'room only': { rt60: 0.25, drr: 8 },
  'room drr15': { rt60: 0.3, drr: 15 },
  'close': { rt60: 0.15, drr: 18, snr: 28, ppm: 25 },
  'desk': { rt60: 0.2, drr: 24, snr: 30, ppm: 25 },
  'measured room': { device: false, ir: measured, snr: 30, ppm: 40 },
};

if (import.meta.url === `file://${process.argv[1]}`) {
  const names = process.argv.slice(2).length ? process.argv.slice(2) : Object.keys(SCENARIOS);
  const mods = (process.env.MODS || '1,2,3,4').split(',').map(Number);
  const rate = Number(process.env.RATE ?? 0);
  for (const name of names) {
    const line = [name.padEnd(18)];
    for (const mod of mods) {
      const { samples, sent } = makeSignal({ mod, rate, frames: Number(process.env.FRAMES ?? 6), seed: 3 });
      const rx = channel(samples, { ...SCENARIOS[name], seed: 11 });
      const t0 = performance.now();
      const { frames, stats } = listenAll(rx);
      const ms = performance.now() - t0;
      const s = score(sent, frames);
      const L = frameLayout(mod, rate);
      line.push(`${MODS[mod].name}${RATES[rate].name} ${s.ok}/${s.total}${s.bad ? ` BAD${s.bad}` : ''} fr=${frames.length} snr=${stats.snr?.toFixed(1)} ${((L.m * L.T * 8) / (FRAME_LEN / 48000) / 1000).toFixed(1)}kb/s`);
    }
    console.log(line.join('  |  '));
  }
}
