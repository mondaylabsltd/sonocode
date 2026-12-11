import { FountainEncoder, FountainDecoder, fountainParams } from '../src/core/fountain.js';
import { crc32, Rng } from '../src/core/util.js';

let failures = 0;
function check(cond, msg) {
  if (!cond) {
    failures++;
    console.log('FAIL', msg);
  }
}

// ---------- Fountain
function fountainTrial(size, T, seed, lossRate, rng) {
  const payload = new Uint8Array(size);
  for (let i = 0; i < size; i++) payload[i] = rng.next() & 255;
  const enc = new FountainEncoder(payload, T, seed);
  const dec = new FountainDecoder(enc.K, T, seed);
  const buf = new Uint8Array(T);
  let esi = rng.next() % 1000;
  let attempts = 0;
  const t0 = performance.now();
  let tDecode = 0;
  for (;;) {
    esi++;
    if (rng.next() / 4294967296 < lossRate) continue;
    enc.encode(esi, buf);
    dec.add(esi, buf);
    if (dec.count >= enc.K) {
      attempts++;
      const td = performance.now();
      const out = dec.decode();
      tDecode += performance.now() - td;
      if (out) {
        const same = out.subarray(0, size).every((v, i) => v === payload[i]);
        return { overhead: dec.count - enc.K, ok: same, attempts, stats: dec.lastStats, ms: performance.now() - t0, tDecode };
      }
    }
    if (dec.count > enc.K * 1.5 + 50) return { overhead: -1, ok: false, stats: dec.lastStats };
  }
}

{
  const rng = new Rng(99);
  for (const [K, T, trials] of [[1, 64, 30], [3, 64, 30], [20, 100, 50], [200, 100, 40], [1000, 200, 20], [5000, 200, 4], [20000, 200, 1]]) {
    const hist = [];
    let ok = true;
    let maxI = 0;
    let ms = 0, td = 0;
    for (let t = 0; t < trials; t++) {
      const size = K * T - (rng.next() % T);
      const r = fountainTrial(size, T, rng.next(), 0.2, rng);
      ok = ok && r.ok;
      hist.push(r.overhead);
      maxI = Math.max(maxI, r.stats ? r.stats.inactive : 0);
      ms += r.ms || 0;
      td += r.tDecode || 0;
    }
    hist.sort((a, b) => a - b);
    const mean = hist.reduce((a, b) => a + b, 0) / hist.length;
    const p = fountainParams(K);
    console.log(`fountain K=${K} S=${p.S} P=${p.P}: ok=${ok} overhead mean=${mean.toFixed(2)} max=${hist[hist.length - 1]} maxInactive=${maxI} avgTotal=${(ms / trials).toFixed(0)}ms decodeTime=${(td / trials).toFixed(0)}ms`);
    check(ok && hist[hist.length - 1] >= 0, `fountain K=${K}`);
  }
}

check(crc32(new TextEncoder().encode('123456789')) === 0xcbf43926, 'crc32');

if (failures) {
  console.log(`${failures} failures`);
  process.exit(1);
}
console.log('core: all passed');
