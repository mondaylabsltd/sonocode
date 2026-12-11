// A transfer over the air on this computer: its speaker plays, its microphone records
// (macOS: afplay + test/tools/record.swift), then the recording is decoded.
// `node test/air-file.js [speed] [bytes|text]`, e.g. `node test/air-file.js fast 600` or
// `node test/air-file.js fast "Hello"` (a short text goes as one plain ggwave message).
import { mkdirSync } from 'node:fs';
import { Sender, AudioReceiver, preparePayload, SPEEDS } from '../src/core/transfer.js';
import { writeWav } from './wav.js';
import { playAndRecord } from './rec.js';
import { Rng } from '../src/core/util.js';

const speed = process.argv[2] || 'fast';
const arg = process.argv[3] || '600';
mkdirSync('test/out', { recursive: true });
const isText = Number.isNaN(Number(arg));
const r = new Rng(7);
const file = isText ? new TextEncoder().encode(arg) : Uint8Array.from({ length: Number(arg) }, () => r.next() & 255);
const tx = new Sender(await preparePayload(file, isText ? 'message.txt' : 'air.bin', { message: isText }), SPEEDS[speed]);
const want = tx.estimate() * 1.3 + 2;
const parts = [];
let n = 0;
while (n < want * 48000) {
  const c = tx.nextChunk();
  parts.push(c);
  n += c.length;
}
const audio = new Float32Array(12000 + n + 12000);
let at = 12000;
for (const p of parts) (audio.set(p, at), (at += p.length));
writeWav('test/out/air-file.wav', audio);
console.log(`${speed}: ${file.length} bytes, ${tx.sent} messages, ${(audio.length / 48000).toFixed(1)} s`);
const y = await playAndRecord('test/out/air-file.wav', audio.length / 48000, 'test/out/air-file-rec.wav');
const rx = new AudioReceiver();
let got = null;
let t = 0;
for (let i = 0; i < y.length && !got; i += 4800) {
  await rx.push(y.subarray(i, i + 4800));
  got = rx.result();
  t = i + 4800;
}
rx.free();
const ok = got && got.bytes && got.bytes.length === file.length && got.bytes.every((v, i) => v === file[i]);
console.log(ok ? `OK after ${(t / 48000).toFixed(1)} s of recording` : 'FAILED', `messages heard ${rx.stats.messages}, packets ${rx.stats.goodPackets}/${rx.stats.packets}`);
process.exit(ok ? 0 : 1);
