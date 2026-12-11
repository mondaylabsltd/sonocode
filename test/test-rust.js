// The Rust implementation (src/rust, ggwave compiled from third_party) against the JavaScript
// reference (ggwave's WebAssembly build), through the simulated channel, in both directions.
// Skipped when cargo is not installed.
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
let failures = 0;

for (const [speed, what, room] of [
  ['fast', 'file', { rt60: 0.2, drr: 12, snr: 20, ppm: 60, seed: 4 }],
  ['normal', 'text', { rt60: 0.3, drr: 6, snr: 10, ppm: -40, seed: 5 }],
  ['robust', 'file', { snr: 3, ppm: 90, seed: 6 }],
]) {
  const isText = what === 'text';
  const file = isText ? new TextEncoder().encode('SonoCode 你好 https://sonocode.link') : Uint8Array.from({ length: 400 }, () => r.next() & 255);
  // JavaScript sends, Rust receives
  const tx = new Sender(await preparePayload(file, 'js.bin', { message: isText }), { ...SPEEDS[speed], tid: 77 });
  const n = isText ? 2 : tx.K + Math.ceil(tx.K / 2) + 3;
  const parts = Array.from({ length: n }, () => tx.nextChunk());
  const audio = new Float32Array(parts.reduce((a, p) => a + p.length, 0));
  let at = 0;
  for (const p of parts) (audio.set(p, at), (at += p.length));
  writeFileSync('test/out/js-to-rust.f32', Buffer.from(channel(audio, room).buffer));
  let ok1 = false;
  try {
    const out = run('decode', 'test/out/js-to-rust.f32', 'test/out/js-to-rust.bin');
    ok1 = Buffer.compare(readFileSync('test/out/js-to-rust.bin'), Buffer.from(file)) === 0;
    console.log(`${ok1 ? 'ok  ' : 'FAIL'} JS -> Rust  ${speed} ${what}: ${out.trim()}`);
  } catch (e) {
    console.log(`FAIL JS -> Rust  ${speed} ${what}: ${String(e.stdout || e).trim()}`);
  }
  // Rust sends, JavaScript receives
  writeFileSync('test/out/rust-in.bin', file);
  run('encode', 'test/out/rust-in.bin', 'test/out/rust-to-js.f32', speed, String(n), isText ? 'text' : 'file');
  const y = channel(f32('test/out/rust-to-js.f32'), room);
  const rx = new AudioReceiver();
  let got = null;
  for (let i = 0; i < y.length && !got; i += 4096) {
    await rx.push(y.subarray(i, i + 4096));
    got = rx.result();
  }
  rx.free();
  const ok2 = !!got?.bytes && Buffer.compare(Buffer.from(got.bytes), Buffer.from(file)) === 0;
  console.log(`${ok2 ? 'ok  ' : 'FAIL'} Rust -> JS  ${speed} ${what}: messages ${rx.stats.messages}${got?.message ? ' (plain message)' : ''}`);
  if (!ok1) failures++;
  if (!ok2) failures++;
}
if (failures) {
  console.log(failures, 'failures');
  process.exit(1);
}
console.log('rust: all passed');
