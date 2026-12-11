// Renders the listening samples: 10 s of a transfer at each speed, as MP3 (ffmpeg).
// `node test/tools/samples.js [speed ...]`
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { Sender, preparePayload, SPEEDS } from '../../src/core/transfer.js';
import { Rng } from '../../src/core/util.js';
import { writeWav } from '../wav.js';

const speeds = process.argv.slice(2).length ? process.argv.slice(2) : Object.keys(SPEEDS);
const r = new Rng(5);
const file = Uint8Array.from({ length: 4000 }, () => r.next() & 255);
mkdirSync('test/out', { recursive: true });
mkdirSync('samples', { recursive: true });
for (const speed of speeds) {
  const tx = new Sender(await preparePayload(file, 'sample.bin'), { ...SPEEDS[speed], tid: 1 });
  const parts = [];
  let n = 0;
  while (n < 10 * 48000) {
    const c = tx.nextChunk().slice();
    parts.push(c);
    n += c.length;
  }
  const audio = new Float32Array(10 * 48000);
  let at = 0;
  for (const p of parts) {
    audio.set(p.subarray(0, Math.min(p.length, audio.length - at)), at);
    at += p.length;
  }
  const wav = `test/out/sample-${speed}.wav`;
  writeWav(wav, audio);
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', wav, '-b:a', '128k', `samples/${speed}.mp3`]);
  console.log(`samples/${speed}.mp3`);
}
