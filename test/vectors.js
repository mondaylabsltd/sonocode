// Conformance vectors (docs/PROTOCOL.md §14). `node test/vectors.js` writes
// test/vectors/sonocode-vectors.json; `--check` regenerates them and compares.
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { mix32, Rng, crc32, crc16 } from '../src/core/util.js';
import { rsEncode } from '../src/core/rs.js';
import { crc8, packHeader, unpackHeader, PRE_PHASES, MODS, modulateFrame, FRAME_LEN, PRE_LEN, NS, CP, GAINS } from '../src/core/phy.js';
import { frameLayout, encodeFrame, RATES } from '../src/core/codec.js';
import { convEncode } from '../src/core/conv.js';
import { writePacketHeader, sealPacket, encodeMeta, parseDescriptor } from '../src/core/packet.js';
import { FountainEncoder, FountainDecoder } from '../src/core/fountain.js';
import { fountainSeed, blockPlan } from '../src/core/transfer.js';

const FILE = 'test/vectors/sonocode-vectors.json';
const hex = (b) => Buffer.from(b).toString('hex');
const sha = (b) => createHash('sha256').update(Buffer.from(b)).digest('hex');
const bitsHex = (bits) => {
  const out = new Uint8Array(Math.ceil(bits.length / 8));
  for (let i = 0; i < bits.length; i++) if (bits[i]) out[i >> 3] |= 0x80 >> (i & 7);
  return out;
};
const ascii = (s) => new TextEncoder().encode(s);

function packet(tid, sbn, esi, meta, payload) {
  const msg = new Uint8Array(175);
  writePacketHeader(msg, tid, sbn, esi, meta);
  msg.set(payload, 5);
  return sealPacket(msg);
}

function build() {
  const v = { version: 'SonoCode v1 draft 1', spec: 'docs/PROTOCOL.md' };

  // Appendix A
  const r = new Rng(0x50c0de01);
  v.algorithms = {
    mix32: [[1, mix32(1)], [0x51ed, mix32(0x51ed)], [0xffffffff, mix32(0xffffffff)]],
    rng: { seed: 0x50c0de01, first: Array.from({ length: 4 }, () => r.next()) },
    crc32: { input: '123456789', value: crc32(ascii('123456789')) },
    crc16: { input: '123456789', value: crc16(ascii('123456789')) },
    crc8: [[0x1a, crc8(0x1a)], [0x12, crc8(0x12)], [0x00, crc8(0)]],
  };

  // §4.3 preamble phases (PRE[q], q = 0 … 639), as digits
  v.preamblePhases = Array.from(PRE_PHASES).join('');

  // §5 header
  v.headers = { valid: [], invalid: [] };
  for (const mod of [1, 2, 3, 4])
    for (const rate of [0, 1, 2, 3]) {
      const h = packHeader({ mod, rate });
      v.headers.valid.push({ mod, rate, bytes: hex(h) });
    }
  const bad = (b0, why) => v.headers.invalid.push({ bytes: hex([b0, crc8(b0)]), defect: why });
  bad(0x40 | (2 << 3), 'version 1');
  bad(0, 'modulation 0');
  bad(5 << 3, 'modulation 5');
  bad((2 << 3) | 1, 'reserved bit set');
  v.headers.invalid.push({ bytes: hex([0x12, 0x7f]), defect: 'CRC-8' });
  for (const x of v.headers.invalid) {
    const [a, b] = Buffer.from(x.bytes, 'hex');
    if (unpackHeader(a, b)) throw new Error('invalid header accepted');
  }

  // §7.1 layouts, §7.3 convolutional code
  v.layouts = [];
  for (const mod of [1, 2, 3, 4])
    for (const rate of [0, 1, 2, 3]) {
      const L = frameLayout(mod, rate);
      v.layouts.push({ mod, rate, Bc: L.Bc, m: L.m, n: L.n, nsym: L.nsym });
    }
  const info = Uint8Array.from({ length: 40 }, (_, i) => (mix32(i) >>> 7) & 1);
  v.convolutional = {
    infoBits: Array.from(info).join(''),
    coded: RATES.map((x, rate) => ({ rate: x.name, bits: Array.from(convEncode(info, rate)).join('') })),
  };

  // §7 whole frames: packets -> coded carrier bits
  const rng = new Rng(77);
  v.frames = [];
  for (const mod of [1, 2, 3, 4])
    for (const rate of [0, 1, 2, 3]) {
      const L = frameLayout(mod, rate);
      const pk = Array.from({ length: L.m }, (_, i) =>
        packet(0x1234, 0, i, false, Uint8Array.from({ length: 168 }, () => rng.next() & 255)),
      );
      const bits = encodeFrame(mod, rate, pk);
      const e = { mod, rate, packets: pk.map(hex), bitsSha256: sha(bitsHex(bits)) };
      if (mod === 1 && rate === 0) e.bits = hex(bitsHex(bits));
      v.frames.push(e);
    }

  // samples of one frame with the comfort gains, level 0.25 (match within 1e-4)
  const f = v.frames.find((x) => x.mod === 2 && x.rate === 1);
  const bits = encodeFrame(2, 1, f.packets.map((p) => Buffer.from(p, 'hex')));
  const s = modulateFrame({ mod: 2, rate: 1 }, bits, 0.25, { pre: GAINS, data: () => GAINS });
  const at = (o) => Array.from(s.subarray(o, o + 16), (x) => Math.round(x * 1e6) / 1e6);
  v.samples = {
    frame: 'frames[mod 2, rate 1], comfort gains, level 0.25, edges as §4.5',
    length: FRAME_LEN,
    at: [CP + 1000, PRE_LEN + CP + 100, PRE_LEN + NS * 5 + CP + 2000].map((o) => ({ offset: o, values: at(o) })),
  };

  // §8 packets and descriptors
  const meta = { flags: 1, payloadLength: 1000, fileSize: 2345, crc: 0xdeadbeef, name: 'notes-笔记.txt' };
  v.descriptor = { meta, payload: hex(encodeMeta(meta, 168)) };
  const desc = (mut, why) => {
    const d = encodeMeta(meta, 168);
    mut(d);
    if (!parseDescriptor(d).error) throw new Error('bad descriptor accepted: ' + why);
    return { payload: hex(d), defect: why };
  };
  v.invalidDescriptors = [
    desc((d) => (d[0] = 2), 'version 2'),
    desc((d) => (d[1] = 3), 'flags bit 1'),
    desc((d) => (d[14] = 160), 'name length'),
    desc((d) => (d[15] = 0xff), 'name not UTF-8'),
    desc((d) => {
      d[1] = 0;
    }, 'L != F without compression'),
  ];
  v.packet = { tid: 0xbeef, sbn: 3, esi: 513, meta: false, bytes: hex(packet(0xbeef, 3, 513, false, new Uint8Array(168).fill(7))) };

  // RS
  const msg = Uint8Array.from({ length: 175 }, (_, i) => i);
  v.reedSolomon = { message: hex(msg), nsym: 16, codeword: hex(rsEncode(msg, 16, new Uint8Array(191))) };

  // §9 fountain
  const K = 10;
  const T = 16;
  const data = Uint8Array.from({ length: K * T }, (_, i) => (i * 31 + 7) & 255);
  const seed = fountainSeed(0x1234, 0);
  const enc = new FountainEncoder(data, T, seed);
  const sym = (x) => hex(enc.encode(x, new Uint8Array(T)));
  const decodable = (esis) => {
    const d = new FountainDecoder(K, T, seed);
    for (const x of esis) d.add(x, enc.encode(x, new Uint8Array(T)));
    const out = d.decode();
    return !!out && hex(out) === hex(data);
  };
  const sets = [
    Array.from({ length: 12 }, (_, i) => i),
    Array.from({ length: 12 }, (_, i) => 100 + 3 * i),
    Array.from({ length: 10 }, (_, i) => 1000 + i),
    [0, 1, 2],
  ];
  v.fountain = {
    tid: 0x1234,
    sbn: 0,
    seed,
    K,
    T,
    source: hex(data),
    symbols: [0, 1, 2, 9, 10, 11, 100, 65535].map((x) => ({ esi: x, symbol: sym(x) })),
    sets: sets.map((esis) => ({ esis, decodable: decodable(esis) })),
  };
  v.blockPlans = [[1, 168], [168 * 16384 + 1, 168], [32 * 1024 * 1024, 168]].map(([L, t]) => {
    const p = blockPlan(L, t);
    return { L, T: t, Kt: p.Kt, Z: p.Z, sizes: [p.sizes[0], p.sizes[p.sizes.length - 1]] };
  });
  return v;
}

const v = build();
const json = JSON.stringify(v, null, 1) + '\n';
if (process.argv.includes('--check')) {
  const old = readFileSync(FILE, 'utf8');
  if (old !== json) {
    console.log('vectors: MISMATCH with', FILE);
    process.exit(1);
  }
  console.log('vectors: match');
} else {
  mkdirSync('test/vectors', { recursive: true });
  writeFileSync(FILE, json);
  console.log('wrote', FILE, (json.length / 1024).toFixed(0), 'KB');
}
