// A whole file over the air on this computer. `node test/air-file.js [speed] [bytes]`
import { mkdirSync } from 'node:fs';
import { Sender, AudioReceiver, preparePayload, SPEEDS } from '../src/core/transfer.js';
import { writeWav } from './wav.js';
import { playAndRecord } from './rec.js';
import { Rng } from '../src/core/util.js';

const speed = process.argv[2] || 'fast';
const size = Number(process.argv[3] || 12000);
mkdirSync('test/out', { recursive: true });
const r = new Rng(size);
const words = ['sono', 'code', 'sound', 'carries', 'data', 'through', 'air', 'between', 'two', 'devices', 'quietly', 'and', 'fast'];
const file = process.argv[4] === 'bin' ? Uint8Array.from({ length: size }, () => r.next() & 255) : new TextEncoder().encode(Array.from({ length: size }, () => words[r.next() % words.length]).join(' ').slice(0, size));
const tx = new Sender(await preparePayload(file, 'air.txt'), SPEEDS[speed]);
const frames = Math.ceil((tx.K + 2) / tx.perFrame) + 3;
const parts = Array.from({ length: frames }, () => tx.nextChunk());
const audio = new Float32Array(12000 + parts.length * parts[0].length + 12000);
parts.forEach((p, i) => audio.set(p, 12000 + i * p.length));
writeWav('test/out/air-file.wav', audio);
console.log(`${speed}: ${file.length} bytes (payload ${tx.payload.length} after compression), ${frames} frames, ${(audio.length / 48000).toFixed(1)} s`);
const y = await playAndRecord('test/out/air-file.wav', audio.length / 48000, 'test/out/air-file-rec.wav');
const rx = new AudioReceiver();
let got = null;
let t = 0;
for (let i = 0; i < y.length && !got; i += 4800) {
  await rx.push(y.subarray(i, i + 4800));
  got = rx.result();
  t = i + 4800;
}
const ok = got && got.bytes && got.bytes.length === file.length && got.bytes.every((v, i) => v === file[i]);
console.log(ok ? `OK after ${(t / 48000).toFixed(1)} s of recording` : 'FAILED', 'frames', rx.stats.frames, 'packets', `${rx.stats.goodPackets}/${rx.stats.packets}`, 'snr', rx.stats.snr?.toFixed(1), 'ppm', rx.stats.drift?.toFixed(1));
