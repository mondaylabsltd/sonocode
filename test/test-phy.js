// The physical layer through the simulated acoustic channel: what must decode (docs/PROTOCOL.md
// Appendix C). Each case: scenario, style, modulation, code rate, the share of packets that
// must arrive. No wrong packet may ever pass.
import { makeSignal, listenAll, score, SCENARIOS } from './phy-sim.js';
import { channel } from './channel.js';
import { MODS } from '../src/core/phy.js';
import { RATES } from '../src/core/codec.js';

const CASES = [
  ['clean', 'music', [1, 2, 3, 4], 3, 1],
  ['snr15', 'music', [1, 2], 1, 0.95],
  ['snr20', 'music', [3], 1, 1],
  ['ppm-300', 'music', [1, 2, 3], 1, 1],
  ['ppm150', 'plain', [4], 2, 1],
  ['room 0.3s drr6', 'music', [1, 2], 1, 0.95],
  ['room 0.3s drr6', 'plain', [3], 0, 0.95],
  ['measured room', 'music', [1, 2, 3], 1, 1],
  ['close', 'music', [3, 4], 2, 1],
  ['desk', 'music', [4], 3, 0.95],
  ['bursts', 'music', [1], 0, 0.3],
];

let failures = 0;
for (const [name, style, mods, rate, need] of CASES) {
  for (const mod of mods) {
    const { samples, sent } = makeSignal({ mod, rate, frames: 3, seed: 3 + mod, style });
    const { frames } = listenAll(channel(samples, { ...SCENARIOS[name], seed: 11 }));
    const s = score(sent, frames);
    const ok = s.ok >= need * s.total && s.bad === 0;
    if (!ok) failures++;
    console.log(`${ok ? 'ok  ' : 'FAIL'} ${name.padEnd(16)} ${style.padEnd(6)} ${MODS[mod].name} ${RATES[rate].name}: ${s.ok}/${s.total}${s.bad ? ` WRONG ${s.bad}` : ''}`);
  }
}
if (failures) {
  console.log(failures, 'failures');
  process.exit(1);
}
console.log('phy: all passed');
