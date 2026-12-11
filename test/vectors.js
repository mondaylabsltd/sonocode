// Conformance vectors (docs/PROTOCOL.md §14). `node test/vectors.js` writes
// test/vectors/sonocode-vectors.json; `--check` regenerates them and compares.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { mix32, Rng, crc32, crc16 } from '../src/core/util.js';
import { writePacketHeader, sealPacket, encodeMeta, parseDescriptor } from '../src/core/packet.js';
import { FountainEncoder, FountainDecoder } from '../src/core/fountain.js';
import { fountainSeed, blockPlan, Sender, preparePayload, PACKET_T, MARK, isPlainMessage } from '../src/core/transfer.js';

const FILE = 'test/vectors/sonocode-vectors.json';
const hex = (b) => Buffer.from(b).toString('hex');
const ascii = (s) => new TextEncoder().encode(s);

function packet(tid, sbn, esi, meta, payload) {
  const msg = new Uint8Array(PACKET_T + 7);
  writePacketHeader(msg, tid, sbn, esi, meta);
  msg.set(payload, 5);
  return sealPacket(msg);
}

async function build() {
  const v = { version: 'SonoCode v1 draft 2 (over ggwave)', spec: 'docs/PROTOCOL.md' };

  // Appendix A
  const r = new Rng(0x50c0de01);
  v.algorithms = {
    mix32: [[1, mix32(1)], [0x51ed, mix32(0x51ed)], [0xffffffff, mix32(0xffffffff)]],
    rng: { seed: 0x50c0de01, first: Array.from({ length: 4 }, () => r.next()) },
    crc32: { input: '123456789', value: crc32(ascii('123456789')) },
    crc16: { input: '123456789', value: crc16(ascii('123456789')) },
  };

  // §8 packets and descriptors
  const meta = { flags: 1, payloadLength: 1000, fileSize: 2345, crc: 0xdeadbeef, name: 'notes-笔记.txt' };
  v.descriptor = { meta, payload: hex(encodeMeta(meta, PACKET_T)) };
  const desc = (mut, why) => {
    const d = encodeMeta(meta, PACKET_T);
    mut(d);
    if (!parseDescriptor(d).error) throw new Error('bad descriptor accepted: ' + why);
    return { payload: hex(d), defect: why };
  };
  v.invalidDescriptors = [
    desc((d) => (d[0] = 2), 'version 2'),
    desc((d) => (d[1] = 3), 'flags bit 1'),
    desc((d) => (d[14] = 120), 'name length'),
    desc((d) => (d[15] = 0xff), 'name not UTF-8'),
    desc((d) => {
      d[1] = 0;
    }, 'L != F without compression'),
  ];
  v.packet = { tid: 0xbeef, sbn: 3, esi: 513, meta: false, bytes: hex(packet(0xbeef, 3, 513, false, new Uint8Array(PACKET_T).fill(7))) };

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
  v.blockPlans = [[1, PACKET_T], [PACKET_T * 16384 + 1, PACKET_T], [32 * 1024 * 1024, PACKET_T]].map(([L, t]) => {
    const p = blockPlan(L, t);
    return { L, T: t, Kt: p.Kt, Z: p.Z, sizes: [p.sizes[0], p.sizes[p.sizes.length - 1]] };
  });

  // the messages on the air: payloads of the first messages of two transfers
  v.messages = [];
  const text = ascii('Hello from SonoCode! 你好');
  const plain = await preparePayload(text, 'message.txt', { message: true });
  v.messages.push({ what: 'a short text: one plain ggwave message, repeated', text: 'Hello from SonoCode! 你好', payloads: [hex(new Sender(plain, { tid: 1 }).nextPayload())] });
  const fileBytes = Uint8Array.from({ length: 300 }, (_, i) => (i * 7 + 3) & 255);
  const file = { payload: fileBytes, meta: { name: 'a.bin', fileSize: 300, crc: crc32(fileBytes), flags: 0, payloadLength: 300 } };
  const tx = new Sender(file, { tid: 0x2b2b });
  v.messages.push({
    what: 'a file of 300 bytes (uncompressed), TID 0x2b2b: 0xF5 + packet; the descriptor first',
    file: hex(fileBytes),
    payloads: Array.from({ length: 6 }, () => hex(tx.nextPayload())),
  });
  v.plainMessage = [
    ['Hello', true],
    ['', false],
    ['x'.repeat(141), false],
  ].map(([t, ok]) => ({ text: t, plain: isPlainMessage(ascii(t)) === ok ? ok : null }));
  v.plainMessage.push({ bytes: hex([MARK, 0x41]), plain: isPlainMessage(Uint8Array.of(MARK, 0x41)) });
  v.plainMessage.push({ bytes: hex([0xc3, 0x28]), plain: isPlainMessage(Uint8Array.of(0xc3, 0x28)) });
  return v;
}

const v = await build();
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
