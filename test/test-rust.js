// The Rust implementation (src/rust) against the JavaScript reference, through the simulated
// channel, in both directions. Skipped when cargo is not installed.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { Sender, AudioReceiver, preparePayload, SPEEDS } from '../src/core/transfer.js';
import { channel } from './channel.js';
import { Rng } from '../src/core/util.js';

try {
  execFileSync('cargo', ['--version'], { stdio: 'ignore' });
} catch {
  console.log('rust: cargo not found, skipped');
  process.exit(0);
}
mkdirSync('test/out', { recursive: true });
const run = (...args) =>
  execFileSync('cargo', ['run', '-q', '--release', '--manifest-path', 'src/rust/Cargo.toml', '--example', 'codec', '--', ...args], { encoding: 'utf8' });
const f32 = (file) => {
  const b = readFileSync(file);
  return new Float32Array(b.buffer, b.byteOffset, b.length / 4);
};
const r = new Rng(9);
const file = Uint8Array.from({ length: 6000 }, () => r.next() & 255);
let failures = 0;

for (const [speed, style, room] of [
  ['fast', 'genie', { rt60: 0.2, drr: 12, snr: 25, ppm: 60, seed: 4 }],
  ['max', 'plain', { rt60: 0.15, drr: 24, snr: 30, ppm: -40, seed: 5 }],
  ['robust', 'chimes', { rt60: 0.3, drr: 6, snr: 12, ppm: 90, seed: 6 }],
]) {
  // JavaScript sends, Rust receives
  const tx = new Sender(await preparePayload(file, 'js.bin'), { ...SPEEDS[speed], style, tid: 77 });
  const parts = Array.from({ length: Math.ceil((tx.K + 2) / tx.perFrame) + 3 }, () => tx.nextChunk());
  const audio = new Float32Array(parts.length * parts[0].length);
  parts.forEach((p, i) => audio.set(p, i * p.length));
  writeFileSync('test/out/js-to-rust.f32', Buffer.from(channel(audio, room).buffer));
  let ok1 = false;
  try {
    const out = run('decode', 'test/out/js-to-rust.f32', 'test/out/js-to-rust.bin');
    ok1 = Buffer.compare(readFileSync('test/out/js-to-rust.bin'), Buffer.from(file)) === 0;
    console.log(`${ok1 ? 'ok  ' : 'FAIL'} JS -> Rust  ${speed} ${style}: ${out.trim()}`);
  } catch (e) {
    console.log(`FAIL JS -> Rust  ${speed} ${style}: ${String(e.stdout || e).trim()}`);
  }
  // Rust sends, JavaScript receives
  writeFileSync('test/out/rust-in.bin', file);
  run('encode', 'test/out/rust-in.bin', 'test/out/rust-to-js.f32', speed, style, String(parts.length));
  const y = channel(f32('test/out/rust-to-js.f32'), room);
  const rx = new AudioReceiver();
  let got = null;
  for (let i = 0; i < y.length && !got; i += 4096) {
    await rx.push(y.subarray(i, i + 4096));
    got = rx.result();
  }
  const ok2 = !!got?.bytes && Buffer.compare(Buffer.from(got.bytes), Buffer.from(file)) === 0;
  console.log(`${ok2 ? 'ok  ' : 'FAIL'} Rust -> JS  ${speed} ${style}: frames ${rx.stats.frames}, snr ${rx.stats.snr?.toFixed(1)}`);
  if (!ok1) failures++;
  if (!ok2) failures++;
}
if (failures) {
  console.log(failures, 'failures');
  process.exit(1);
}
console.log('rust: all passed');
