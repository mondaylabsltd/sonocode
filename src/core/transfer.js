// Sender: file bytes -> packets -> ggwave messages (sound). Receiver: messages -> file.
//
// Every message on the air is a standard ggwave message (ggwave.js). Two kinds:
//   - a short text (at most 140 bytes of UTF-8): the text itself, as any ggwave app sends it;
//   - a SonoCode packet: the byte 0xF5 (never the first byte of UTF-8 text), then the packet
//     (packet.js: 5 bytes of header, T = 128 bytes, CRC-16), 136 bytes in all.
// A file (or a longer text) goes as fountain-coded packets: every packet is new, so a missed
// message costs nothing and a receiver can start at any time.

import {
  writePacketHeader,
  readPacket,
  sealPacket,
  packetIntact,
  encodeMeta,
  parseDescriptor,
  PKT_HDR,
  PKT_OVERHEAD,
  MIN_T,
  MAX_BLOCKS,
  MAX_BLOCK_SYMBOLS,
  FLAG_DEFLATE,
} from './packet.js';
import { FountainEncoder, FountainDecoder } from './fountain.js';
import { inflate } from './inflate.js';
import { crc32, mix32 } from './util.js';
import { loadGGWave, ggwaveNow, encode, Decoder, PROTOCOLS, MAX_PAYLOAD } from './ggwave.js';

export { FLAG_DEFLATE, MAX_BLOCK_SYMBOLS, PROTOCOLS, loadGGWave };

export const FS = 48000; // the sender's samples and the receiver's input
export const PACKET_T = 128; // packet payload bytes
export const MARK = 0xf5; // first byte of a SonoCode packet message
export const GAP = 4800; // samples of silence after each message (0.1 s)

// Seed of the fountain code for source block `sbn` of transfer `tid`.
export function fountainSeed(tid, sbn = 0) {
  return mix32((((tid * 0x10001 + 0x51ed) >>> 0) + Math.imul(sbn, 0x9e3779b9)) >>> 0);
}

// Split Kt = ceil(L/T) symbols into Z <= 128 source blocks of nearly equal size
// (the first ZL blocks have one symbol more than the others).
export function blockPlan(payloadLength, T) {
  const Kt = Math.max(1, Math.ceil(payloadLength / T));
  const Z = Math.ceil(Kt / MAX_BLOCK_SYMBOLS);
  if (Z > MAX_BLOCKS) throw new Error('payload too large');
  const KS = Math.floor(Kt / Z);
  const ZL = Kt - KS * Z;
  const sizes = [];
  const starts = [];
  let at = 0;
  for (let b = 0; b < Z; b++) {
    const k = b < ZL ? KS + 1 : KS;
    sizes.push(k);
    starts.push(at);
    at += k;
  }
  return { Kt, Z, sizes, starts };
}

async function streamThrough(bytes, stream) {
  const blob = new Blob([bytes]);
  const out = await new Response(blob.stream().pipeThrough(stream)).arrayBuffer();
  return new Uint8Array(out);
}

const UTF8 = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });
/** Whether `bytes` can go as a plain ggwave text message. */
export function isPlainMessage(bytes) {
  if (!bytes.length || bytes.length > MAX_PAYLOAD || bytes[0] === MARK) return false;
  try {
    UTF8.decode(bytes);
    return true;
  } catch {
    return false;
  }
}

/**
 * Prepare a file for sending. With `{ message: true }` a short text goes as one plain ggwave
 * message; anything else is compressed if the platform supports it and it actually helps.
 * Loads ggwave.
 */
export async function preparePayload(fileBytes, name, { message = false } = {}) {
  await loadGGWave();
  if (message && isPlainMessage(fileBytes)) return { message: fileBytes, meta: { name, fileSize: fileBytes.length } };
  const crc = crc32(fileBytes);
  let payload = fileBytes;
  let flags = 0;
  if (typeof CompressionStream !== 'undefined' && fileBytes.length > 64) {
    try {
      const z = await streamThrough(fileBytes, new CompressionStream('deflate-raw'));
      if (z.length < fileBytes.length * 0.97) {
        payload = z;
        flags |= FLAG_DEFLATE;
      }
    } catch (e) {
      /* fall back to raw */
    }
  }
  return { payload, meta: { name, fileSize: fileBytes.length, crc, flags, payloadLength: payload.length } };
}

// Speed presets: the ggwave protocol, and the net file bytes per second it gives (packets of
// 128 bytes in 136-byte messages; payloadRate() measures it, test/test-transfer.js checks it).
export const SPEEDS = {
  robust: { protocol: PROTOCOLS.normal, rate: 9.65 },
  normal: { protocol: PROTOCOLS.fast, rate: 14.06 },
  fast: { protocol: PROTOCOLS.fastest, rate: 25.9 },
};

const durations = new Map();
/** Samples of one message of `length` bytes (with the gap after it) at a protocol. */
export function messageSamples(gg, protocol, length = 1 + PKT_OVERHEAD + PACKET_T) {
  const key = protocol * 256 + length;
  let n = durations.get(key);
  if (n == null) {
    n = encode(gg, new Uint8Array(length), protocol).length + GAP;
    durations.set(key, n);
  }
  return n;
}

/** Net file bytes per second of a protocol (packets of T bytes). Needs loadGGWave() first. */
export async function payloadRate(protocol) {
  const gg = await loadGGWave();
  return PACKET_T / (messageSamples(gg, protocol) / FS);
}

export class Sender {
  /**
   * @param {{ payload?: Uint8Array, message?: Uint8Array, meta: object }} prepared  from preparePayload()
   * @param {{ protocol?: number, tid?: number }} [options]
   */
  constructor(prepared, { protocol = PROTOCOLS.fastest, tid } = {}) {
    this.meta = prepared.meta;
    this.message = prepared.message || null;
    this.tid = tid ?? (Math.random() * 65536) | 0;
    this.T = PACKET_T;
    this.gg = ggwaveNow();
    this.sent = 0; // messages sent
    if (!this.message) {
      this.payload = prepared.payload;
      this.plan = blockPlan(this.payload.length, this.T);
      const padded = new Uint8Array(this.plan.Kt * this.T);
      padded.set(this.payload);
      this.encs = this.plan.sizes.map((k, b) => {
        const start = this.plan.starts[b] * this.T;
        return new FountainEncoder(padded.subarray(start, start + k * this.T), this.T, fountainSeed(this.tid, b));
      });
      this.metaBody = encodeMeta(this.meta, this.T);
      this.counter = 0; // data packets sent; packet i goes to block i mod Z with ESI floor(i / Z)
    }
    this.setSpeed({ protocol });
  }

  /** Source symbols of the file (0 for a plain message). */
  get K() {
    return this.message ? 0 : this.plan.Kt;
  }

  /** Change the ggwave protocol; receivers keep their progress. */
  setSpeed({ protocol }) {
    if (![0, 1, 2].includes(protocol)) throw new Error('unknown speed');
    this.protocol = protocol;
  }

  bytesPerSecond() {
    return PACKET_T / (messageSamples(this.gg, this.protocol) / FS);
  }

  /** Seconds of sound for one pass of the file at the current speed (no loss). */
  estimate() {
    if (this.message) return messageSamples(this.gg, this.protocol, this.message.length) / FS;
    const n = this.K + Math.ceil(this.K / 8) + 2; // data packets, the descriptors among them, and spare
    return (n * messageSamples(this.gg, this.protocol)) / FS;
  }

  /**
   * The payload of the next message. A plain message repeats. Otherwise: the descriptor first,
   * then after every 8 data packets (after every 2 for a file of a few packets), and fountain
   * packets in between.
   */
  nextPayload() {
    this.sent++;
    if (this.message) return this.message;
    const k = this.T + PKT_OVERHEAD;
    const msg = new Uint8Array(1 + k);
    msg[0] = MARK;
    const pkt = msg.subarray(1);
    const every = this.K <= 4 ? 3 : 9;
    if ((this.sent - 1) % every === 0) {
      writePacketHeader(pkt, this.tid, 0, 0, true);
      pkt.set(this.metaBody, PKT_HDR);
    } else {
      const Z = this.plan.Z;
      const b = this.counter % Z;
      const esi = Math.floor(this.counter / Z) & 0xffff; // wraps after 65536 symbols per block
      writePacketHeader(pkt, this.tid, b, esi, false);
      this.encs[b].encode(esi, pkt.subarray(PKT_HDR, PKT_HDR + this.T));
      this.counter++;
    }
    sealPacket(pkt);
    return msg;
  }

  /** The next message as sound (48 kHz), with its gap of silence. */
  nextChunk() {
    const w = encode(this.gg, this.nextPayload(), this.protocol, FS);
    const out = new Float32Array(w.length + GAP);
    out.set(w);
    return out;
  }
}

// Reference limits of a receiver (§11.4).
export const RECEIVER_LIMITS = {
  maxSize: 32 * 1024 * 1024, // bytes; a transfer with a larger payload or file is refused
  maxKept: 4096, // data packets kept for each transfer before its descriptor arrives
  maxTransfers: 4, // transfer keys kept at the same time
};

// State of one transfer key (TID, T), §11.2: 'collecting', 'receiving', 'refused' or 'complete'.
class Inbound {
  constructor(tid, T) {
    this.tid = tid;
    this.T = T;
    this.touched = 0;
    this.reset();
  }

  reset() {
    this.state = 'collecting';
    this.descBytes = null; // the accepted descriptor, all T bytes
    this.meta = null;
    this.plan = null;
    this.kept = new Map(); // sbn * 65536 + esi -> payload, data packets before the descriptor
    this.decs = null; // one fountain decoder per block, null once the block is decoded
    this.outs = null; // decoded blocks
    this.lastTry = null; // symbol count of the last failed decode of each block
  }

  received() {
    if (this.state === 'collecting') return this.kept.size;
    if (this.state !== 'receiving') return this.state === 'complete' ? this.plan.Kt : 0;
    let r = 0;
    for (let b = 0; b < this.plan.Z; b++) r += this.outs[b] ? this.plan.sizes[b] : this.decs[b].count;
    return r;
  }
}

const sameBytes = (a, b) => a.length === b.length && a.every((v, i) => v === b[i]);

export class Receiver {
  constructor(limits = {}) {
    this.limits = { ...RECEIVER_LIMITS, ...limits };
    this.transfers = new Map(); // "tid:T" -> Inbound
    this.active = null; // the transfer of the newest packet
    this.clock = 0;
  }

  /**
   * Give one packet (k bytes, the message of a codeword) to the transfer state machine.
   * Returns the action of §11.2: 'discard', 'keep' (kept until the descriptor arrives),
   * 'add' (given to a block decoder), 'accept' (descriptor accepted) or 'refuse' (descriptor
   * accepted, transfer over a limit).
   */
  async push(bytes) {
    if (bytes.length < PKT_OVERHEAD + MIN_T || !packetIntact(bytes)) return 'discard';
    const p = readPacket(bytes);
    let desc = null;
    if (p.meta) {
      if (p.sbn !== 0 || p.esi !== 0) return 'discard'; // reserved metadata (§8.3)
      const r = parseDescriptor(p.data);
      if (r.error) return 'discard';
      desc = r.descriptor;
    }
    const key = `${p.tid}:${p.data.length}`;
    let tr = this.transfers.get(key);
    if (!tr) {
      if (this.transfers.size >= this.limits.maxTransfers) {
        let old = null;
        for (const [k, t] of this.transfers) if (!old || t.touched < this.transfers.get(old).touched) old = k;
        this.transfers.delete(old);
      }
      tr = new Inbound(p.tid, p.data.length);
      this.transfers.set(key, tr);
    }
    tr.touched = ++this.clock;
    this.active = tr;

    if (desc) {
      if (tr.descBytes) {
        if (sameBytes(tr.descBytes, p.data)) return 'discard';
        tr.reset(); // another transfer with the same key, or a wrong descriptor (§11.2)
      }
      return this._accept(tr, desc, p.data.slice());
    }
    if (tr.state === 'collecting') {
      const k = p.sbn * 65536 + p.esi;
      if (tr.kept.has(k) || tr.kept.size >= this.limits.maxKept) return 'discard';
      tr.kept.set(k, p.data.slice());
      return 'keep';
    }
    if (tr.state !== 'receiving' || p.sbn >= tr.plan.Z || tr.outs[p.sbn]) return 'discard';
    return tr.decs[p.sbn].add(p.esi, p.data) ? 'add' : 'discard';
  }

  _accept(tr, meta, bytes) {
    tr.descBytes = bytes;
    tr.meta = meta;
    tr.plan = blockPlan(meta.payloadLength, tr.T);
    if (Math.max(meta.payloadLength, meta.fileSize) > this.limits.maxSize) {
      tr.state = 'refused';
      tr.kept.clear();
      return 'refuse';
    }
    const { Z, sizes } = tr.plan;
    tr.decs = sizes.map((k, b) => new FountainDecoder(k, tr.T, fountainSeed(tr.tid, b)));
    tr.outs = new Array(Z).fill(null);
    tr.lastTry = new Int32Array(Z).fill(-1);
    for (const [k, data] of tr.kept) {
      const sbn = Math.floor(k / 65536);
      if (sbn < Z) tr.decs[sbn].add(k % 65536, data);
    }
    tr.kept.clear();
    tr.state = 'receiving';
    return 'accept';
  }

  progress() {
    const tr = this.active;
    if (!tr) return null;
    return {
      tid: tr.tid,
      T: tr.T,
      state: tr.state,
      name: tr.meta ? tr.meta.name : null,
      size: tr.meta ? tr.meta.fileSize : null,
      payloadLength: tr.meta ? tr.meta.payloadLength : null,
      received: tr.received(),
      needed: tr.plan ? tr.plan.Kt : null,
      blocks: tr.plan ? tr.plan.Z : null,
      done: tr.state === 'complete',
    };
  }

  /**
   * Decode what can be decoded in the active transfer and, when every block is decoded,
   * do the file check (§11.3). Returns { name, bytes } once, { error: 'checksum', name }
   * when the check fails (the transfer then starts again), or null.
   */
  async tryFinish() {
    const tr = this.active;
    if (!tr || tr.state !== 'receiving') return null;
    const { Z, sizes, starts, Kt } = tr.plan;
    for (let b = 0; b < Z; b++) {
      const dec = tr.decs[b];
      if (!dec || dec.count < sizes[b] || dec.count === tr.lastTry[b]) continue;
      tr.lastTry[b] = dec.count;
      const out = dec.decode();
      if (out) {
        tr.outs[b] = out;
        tr.decs[b] = null;
      }
    }
    if (tr.outs.some((o) => !o)) return null;
    const { payloadLength, fileSize, flags, crc, name } = tr.meta;
    const all = new Uint8Array(Kt * tr.T);
    tr.outs.forEach((o, b) => all.set(o, starts[b] * tr.T));
    const payload = all.subarray(0, payloadLength);
    const bytes = flags & FLAG_DEFLATE ? inflate(payload, fileSize) : payload;
    if (!bytes || bytes.length !== fileSize || crc32(bytes) !== crc) {
      tr.reset();
      return { error: 'checksum', name };
    }
    tr.state = 'complete';
    tr.decs = null;
    tr.outs = null;
    return { name, bytes: bytes.slice() };
  }
}

/**
 * Microphone to file: the listener (sound -> packets) and the transfer state machine.
 * push() returns the frames read; poll progress() and result() for the transfer.
 */
export class AudioReceiver {
  constructor(limits) {
    this.receiver = new Receiver(limits);
    this.decoder = null;
    this.done = [];
    this.stats = { messages: 0, packets: 0, goodPackets: 0, plain: 0, level: 0 };
  }

  /** Feed microphone samples (48 kHz mono). Returns the payloads of the messages heard. */
  async push(samples) {
    if (!this.decoder) this.decoder = new Decoder(await loadGGWave(), FS);
    let lvl = 0;
    for (let i = 0; i < samples.length; i++) lvl += samples[i] * samples[i];
    if (samples.length) this.stats.level = Math.sqrt(lvl / samples.length);
    const heard = this.decoder.push(samples);
    let packets = false;
    for (const p of heard) {
      this.stats.messages++;
      if (p[0] === MARK && p.length > 1 + PKT_OVERHEAD) {
        this.stats.packets++;
        const pkt = p.subarray(1);
        if (packetIntact(pkt)) {
          this.stats.goodPackets++;
          await this.receiver.push(pkt.slice());
          packets = true;
        }
      } else if (isPlainMessage(p)) {
        this.stats.plain++;
        this.done.push({ name: 'message.txt', bytes: p, message: true });
      }
    }
    if (packets) {
      const r = await this.receiver.tryFinish();
      if (r) this.done.push(r);
    }
    return heard;
  }

  /** The next finished file ({ name, bytes, message? }) or checksum error ({ error, name }), or null. */
  result() {
    return this.done.shift() || null;
  }

  progress() {
    return this.receiver.progress();
  }

  free() {
    if (this.decoder) this.decoder.free();
    this.decoder = null;
  }
}
