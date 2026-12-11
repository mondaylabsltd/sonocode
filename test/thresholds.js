// The lowest SNR (in band, pink noise, in a small room) at which each mode delivers at
// least 95 % of its packets. `node test/thresholds.js`
import { makeSignal, listenAll, score } from './phy-sim.js';
import { channel } from './channel.js';
import { MODS } from '../src/core/phy.js';
import { RATES, frameLayout } from '../src/core/codec.js';
import { FRAME_LEN } from '../src/core/phy.js';

const room = process.env.ROOM === '0' ? {} : { rt60: 0.25, drr: 8, ppm: 60 };
const combos = (process.env.COMBOS || '1:0,2:1,3:1,4:2').split(',').map((c) => c.split(':').map(Number));
for (const [mod, rate] of combos) {
  {
    const { samples, sent } = makeSignal({ mod, rate, frames: 5, seed: mod * 7 + rate });
    let need = null;
    let measured = null;
    for (let snr = Number(process.env.FROM || 0); snr <= 36; snr += Number(process.env.STEP || 1.5)) {
      const { frames } = listenAll(channel(samples, { ...room, snr, seed: 3 }));
      const s = score(sent, frames);
      if (s.ok >= 0.95 * s.total && !s.bad) {
        need = snr;
        measured = frames.reduce((a, f) => a + f.snr, 0) / frames.length;
        break;
      }
    }
    const L = frameLayout(mod, rate);
    console.log(`${MODS[mod].name.padEnd(6)} ${RATES[rate].name}  ${String(Math.round((L.m * L.T) / (FRAME_LEN / 48000))).padStart(5)} B/s  needs ${need ?? '>36'} dB (receiver measures ${measured?.toFixed(1) ?? '-'} dB)`);
  }
}
