// Transfer layer: packets only (no sound), then whole files through the simulated channel.
import { Sender, Receiver, AudioReceiver, preparePayload, blockPlan, SPEEDS } from '../src/core/transfer.js';
import { Rng } from '../src/core/util.js';
import { channel } from './channel.js';

let failures = 0;
const fail = (...a) => {
  failures++;
  console.log('FAIL', ...a);
};

function makeFile(size, seed, compressible = false) {
  const rng = new Rng(size ^ seed);
  const file = new Uint8Array(size);
  if (compressible) for (let i = 0; i < size; i++) file[i] = 97 + ((i * 7) % 13) + (rng.next() % 50 === 0 ? 1 : 0);
  else for (let i = 0; i < size; i++) file[i] = rng.next() & 255;
  return file;
}

async function packets(label, size, { loss = 0.2, speed = 'normal', compressible = false, shuffle = false, switchTo } = {}) {
  const rng = new Rng(size ^ 0x5eed);
  const file = makeFile(size, 1, compressible);
  const tx = new Sender(await preparePayload(file, 'blocks.bin'), SPEEDS[speed]);
  const rx = new Receiver();
  let sent = 0;
  for (let f = 0; f < 100000; f++) {
    if (switchTo && f === 3) tx.setSpeed(SPEEDS[switchTo]);
    let q = tx.nextPackets().filter(() => (sent++, rng.next() / 2 ** 32 >= loss));
    if (shuffle) q = q.sort(() => (rng.next() & 1) - 0.5);
    for (const p of q) await rx.push(p);
    const out = await rx.tryFinish();
    if (out && out.bytes) {
      const ok = out.bytes.length === size && out.bytes.every((v, i) => v === file[i]);
      console.log(`${label.padEnd(34)} ${ok ? 'OK ' : 'BAD'} size=${size} K=${tx.K} frames=${f + 1} packets=${sent} overhead=${((sent * (1 - loss)) / tx.K - 1).toFixed(3)}`);
      if (!ok) fail(label);
      return;
    }
    if (out && out.error) return fail(label, out.error);
  }
  fail(label, 'did not finish');
}

for (const [L, T] of [[1, 168], [168, 168], [169, 168], [16384 * 168, 168], [16384 * 168 + 1, 168]]) {
  const p = blockPlan(L, T);
  const sum = p.sizes.reduce((a, b) => a + b, 0);
  if (sum !== p.Kt || Math.max(...p.sizes) - Math.min(...p.sizes) > 1 || Math.max(...p.sizes) > 16384) fail('plan', L, T);
}
await packets('tiny text', 12, { loss: 0 });
await packets('small, 30% loss', 3000, { loss: 0.3 });
await packets('shuffled, 35% loss', 200000, { loss: 0.35, shuffle: true });
await packets('two blocks (3 MB), fastest', 3_000_000, { loss: 0.1, speed: 'fastest' });
await packets('compressible text', 500_000, { compressible: true });
await packets('speed change mid-transfer', 40_000, { switchTo: 'fastest' });

// whole files through sound
async function sound(label, size, speed, ch) {
  const file = makeFile(size, 2, false);
  const tx = new Sender(await preparePayload(file, 'note.txt'), { ...SPEEDS[speed], tid: 777 });
  const frames = Math.ceil(tx.estimate() / (tx.estimate() / Math.ceil((tx.K + 2) / tx.perFrame))) + 2;
  const parts = [];
  for (let i = 0; i < frames + 4; i++) parts.push(tx.nextChunk());
  const audio = new Float32Array(parts.reduce((a, p) => a + p.length, 0));
  let at = 0;
  for (const p of parts) (audio.set(p, at), (at += p.length));
  const rx = new AudioReceiver();
  const y = channel(audio, ch);
  let got = null;
  for (let i = 0; i < y.length && !got; i += 2048) {
    await rx.push(y.subarray(i, i + 2048));
    got = rx.result();
  }
  const ok = got && got.bytes && got.bytes.length === size && got.bytes.every((v, i) => v === file[i]);
  console.log(`${label.padEnd(34)} ${ok ? 'OK ' : 'BAD'} ${speed} size=${size} frames=${rx.stats.frames} snr=${rx.stats.snr?.toFixed(1)}`);
  if (!ok) fail(label);
}
await sound('sound: text, quiet room', 40, 'normal', { rt60: 0.2, drr: 10, snr: 25, ppm: 40 });
await sound('sound: 4 KB, noisy', 4000, 'robust', { snr: 10, ppm: -80 });
await sound('sound: 8 KB, fastest, close', 8000, 'fastest', { rt60: 0.15, drr: 18, snr: 28, ppm: 25 });

if (failures) {
  console.log(failures, 'failures');
  process.exit(1);
}
console.log('transfer: all passed');
