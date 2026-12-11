// Renders the listening samples: 10 s of each sound at a speed, as MP3 (ffmpeg).
// `node test/tools/samples.js [style:speed ...]` (default: the files in samples/)
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { Sender, preparePayload, SPEEDS } from '../../src/core/transfer.js';
import { Rng } from '../../src/core/util.js';
import { writeWav } from '../wav.js';

const jobs = process.argv.slice(2).length ? process.argv.slice(2) : ['signal:fast', 'genie:fast', 'genie:max', 'chimes:fast', 'plain:fast'];
const r = new Rng(5);
const file = Uint8Array.from({ length: 20000 }, () => r.next() & 255);
mkdirSync('test/out', { recursive: true });
for (const job of jobs) {
  const [style, speed] = job.split(':');
  const tx = new Sender(await preparePayload(file, 'sample.bin'), { ...SPEEDS[speed], style, tid: 1 });
  const parts = Array.from({ length: 5 }, () => tx.nextChunk().slice());
  const audio = new Float32Array(parts.length * parts[0].length);
  parts.forEach((p, i) => audio.set(p, i * p.length));
  const wav = `test/out/sample-${style}-${speed}.wav`;
  writeWav(wav, audio);
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', wav, '-b:a', '128k', `samples/${style}-${speed}.mp3`]);
  console.log(`samples/${style}-${speed}.mp3`);
}
