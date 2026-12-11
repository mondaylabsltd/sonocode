// Over the air on this computer: play frames on the speaker, record them with a microphone
// (macOS: afplay + test/tools/record.swift), decode. `node test/air.js [seconds]`
// Env: MODS=1,2,3 ECC=1 LEVEL=0.25. Writes test/out/air-*.wav.
import { playAndRecord } from './rec.js';
import { mkdirSync } from 'node:fs';
import { makeSignal, listenAll, score } from './phy-sim.js';
import { MODS, FRAME_LEN } from '../src/core/phy.js';
import { writeWav } from './wav.js';

const secs = Number(process.argv[2] || 6);
const combos = (process.env.COMBOS || '1:0,2:1,3:1,4:2,4:3').split(',').map((c) => c.split(':').map(Number));
mkdirSync('test/out', { recursive: true });
for (const [mod, rate] of combos) {
  const frames = Math.ceil((secs * 48000) / FRAME_LEN);
  const { samples, sent } = makeSignal({ mod, rate, frames, seed: 5 + mod, level: Number(process.env.LEVEL ?? 0.25) });
  const pad = new Float32Array(samples.length + 24000);
  pad.set(samples, 12000);
  const play = `test/out/air-play-${mod}.wav`;
  const rec = `test/out/air-rec-${mod}.wav`;
  writeWav(play, pad);
  const y = await playAndRecord(play, pad.length / 48000, rec);
  const { frames: got, stats } = listenAll(y);
  const s = score(sent, got);
  const snrs = got.map((f) => f.snr.toFixed(1)).join(' ');
  console.log(`${MODS[mod].name} rate${rate}: ${s.ok}/${s.total} packets${s.bad ? ` BAD ${s.bad}` : ''}, frames ${got.length}/${frames}, false starts ${stats.falseStarts}, ppm ${stats.drift?.toFixed(1)}, snr [${snrs}]`);
}
