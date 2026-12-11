// Transfer layer: packets only (no sound), then whole transfers as ggwave messages through the
// simulated channel.
import { Sender, Receiver, AudioReceiver, preparePayload, blockPlan, payloadRate, SPEEDS } from '../src/core/transfer.js';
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
    let q = [tx.nextPayload().slice(1)].filter(() => (sent++, rng.next() / 2 ** 32 >= loss));
    if (shuffle) q = q.sort(() => (rng.next() & 1) - 0.5);
    for (const p of q) await rx.push(p);
    const out = await rx.tryFinish();
    if (out && out.bytes) {
      const ok = out.bytes.length === size && out.bytes.every((v, i) => v === file[i]);
      console.log(`${label.padEnd(34)} ${ok ? 'OK ' : 'BAD'} size=${size} K=${tx.K} messages=${sent} overhead=${((sent * (1 - loss)) / tx.K - 1).toFixed(3)}`);
      if (!ok) fail(label);
      return;
    }
    if (out && out.error) return fail(label, out.error);
  }
  fail(label, 'did not finish');
}

for (const [L, T] of [[1, 128], [128, 128], [129, 128], [16384 * 128, 128], [16384 * 128 + 1, 128]]) {
  const p = blockPlan(L, T);
  const sum = p.sizes.reduce((a, b) => a + b, 0);
  if (sum !== p.Kt || Math.max(...p.sizes) - Math.min(...p.sizes) > 1 || Math.max(...p.sizes) > 16384) fail('plan', L, T);
}
for (const [name, sp] of Object.entries(SPEEDS)) {
  const measured = await payloadRate(sp.protocol);
  if (Math.abs(measured - sp.rate) > 0.01 * sp.rate) fail('SPEEDS.' + name + '.rate', sp.rate, 'measured', measured.toFixed(2));
}
await packets('tiny text', 12, { loss: 0 });
await packets('small, 30% loss', 3000, { loss: 0.3 });
await packets('shuffled, 35% loss', 200000, { loss: 0.35, shuffle: true });
await packets('two blocks (3 MB), fast', 3_000_000, { loss: 0.1, speed: 'fast' });
await packets('compressible text', 500_000, { compressible: true });
await packets('speed change mid-transfer', 40_000, { switchTo: 'fast' });

// whole transfers through sound: one message at a time through the channel
async function sound(label, bytes, speed, ch, opts = {}) {
  const tx = new Sender(await preparePayload(bytes, 'note.txt', opts), { ...SPEEDS[speed], tid: 777 });
  const rx = new AudioReceiver();
  let got = null;
  let seconds = 0;
  for (let i = 0; i < 200 && !got; i++) {
    const c = tx.nextChunk();
    seconds += c.length / 48000;
    const y = channel(c, { ...ch, seed: i + 1, lead: 0 });
    for (let j = 0; j < y.length && !got; j += 2048) {
      await rx.push(y.subarray(j, j + 2048));
      got = rx.result();
    }
  }
  rx.free();
  const ok = got && got.bytes && got.bytes.length === bytes.length && got.bytes.every((v, i) => v === bytes[i]);
  console.log(`${label.padEnd(34)} ${ok ? 'OK ' : 'BAD'} ${speed} size=${bytes.length} ${seconds.toFixed(1)} s, messages heard ${rx.stats.messages}`);
  if (!ok) fail(label);
  return got;
}
const plain = await sound('sound: short text, quiet room', new TextEncoder().encode('Hello 你好 https://sonocode.link'), 'fast', { rt60: 0.2, drr: 10, snr: 25, ppm: 40 }, { message: true });
if (!plain?.message) fail('a short text goes as a plain message');
await sound('sound: 1 KB, noisy', makeFile(1000, 2), 'normal', { snr: 6, ppm: -80 });
await sound('sound: 2 KB, reverberant room', makeFile(2000, 3), 'fast', { rt60: 0.4, drr: 3, snr: 20, ppm: 25 });
await sound('sound: 500 B, robust, very noisy', makeFile(500, 4), 'robust', { snr: 0 });

if (failures) {
  console.log(failures, 'failures');
  process.exit(1);
}
console.log('transfer: all passed');
