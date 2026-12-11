// Packet and file descriptor formats (the same as Lumen Code's).

import { crc16 } from './util.js';

// Packet = k = T + 7 bytes (in a ggwave message, after the byte 0xF5):
//   [0..1]  transfer id (big-endian)
//   [2..4]  M(1) | SBN(7) | ESI(16)     M = descriptor/metadata packet, SBN = source block
//   [5..k-3] T = k-7 payload bytes
//   [k-2..k-1] CRC-16/CCITT-FALSE of bytes 0..k-3 (guards the fountain decoder against
//              RS miscorrection)
export const PKT_HDR = 5;
export const PKT_OVERHEAD = PKT_HDR + 2;
export const MAX_SBN = 127;
export const MAX_ESI = 0xffff;

export const MIN_T = 16; // smallest packet payload a receiver accepts

export function sealPacket(msg) {
  const c = crc16(msg, msg.length - 2);
  msg[msg.length - 2] = c >>> 8;
  msg[msg.length - 1] = c & 255;
  return msg;
}

export function packetIntact(msg) {
  return crc16(msg, msg.length - 2) === ((msg[msg.length - 2] << 8) | msg[msg.length - 1]);
}

export function writePacketHeader(buf, tid, sbn, esi, isMeta) {
  buf[0] = (tid >>> 8) & 255;
  buf[1] = tid & 255;
  buf[2] = (isMeta ? 0x80 : 0) | (sbn & 0x7f);
  buf[3] = (esi >>> 8) & 255;
  buf[4] = esi & 255;
}

export function readPacket(buf) {
  return {
    tid: (buf[0] << 8) | buf[1],
    meta: (buf[2] & 0x80) !== 0,
    sbn: buf[2] & 0x7f,
    esi: (buf[3] << 8) | buf[4],
    data: buf.subarray(PKT_HDR, buf.length - 2),
  };
}

// File descriptor (payload of the metadata packet with ESI 0):
//   [0] version = 1   [1] flags (bit 0: payload is raw DEFLATE)
//   [2..5] payload length  [6..9] file size  [10..13] CRC-32 of the file  (big-endian)
//   [14] name length N  [15..15+N) name, UTF-8
//   then optional TLV records (type u8, length u8, value); type 0 ends the list.
export const DESC_FIXED = 15;

function utf8Truncate(bytes, max) {
  if (bytes.length <= max) return bytes;
  let end = max;
  while (end > 0 && (bytes[end] & 0xc0) === 0x80) end--; // do not split a code point
  return bytes.subarray(0, end);
}

export function encodeMeta(meta, T) {
  const out = new Uint8Array(T);
  const name = utf8Truncate(new TextEncoder().encode(meta.name ?? ''), Math.max(0, Math.min(255, T - DESC_FIXED)));
  out[0] = 1;
  out[1] = meta.flags & 255;
  const dv = new DataView(out.buffer);
  dv.setUint32(2, meta.payloadLength);
  dv.setUint32(6, meta.fileSize);
  dv.setUint32(10, meta.crc >>> 0);
  out[14] = name.length;
  out.set(name, DESC_FIXED);
  return out;
}

export const FLAG_DEFLATE = 1;
export const MAX_BLOCKS = MAX_SBN + 1;
export const MAX_BLOCK_SYMBOLS = 16384;

const UTF8 = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });
const u32 = (d, o) => ((d[o] << 24) | (d[o + 1] << 16) | (d[o + 2] << 8) | d[o + 3]) >>> 0;

/**
 * Descriptor validity (§6.4). `data` is the T payload bytes of metadata packet 0.
 * Returns { descriptor } or { error } with the first failed rule: 'version', 'flags',
 * 'name-length', 'name-utf8', 'tlv', 'length' (L != F without compression), 'blocks' (Z > 128).
 * descriptor.records holds the TLV records ({ type, value }), known or not.
 */
export function parseDescriptor(data) {
  const T = data.length;
  if (T < DESC_FIXED || data[0] !== 1) return { error: 'version' };
  const flags = data[1];
  if (flags & ~FLAG_DEFLATE) return { error: 'flags' };
  const N = data[14];
  if (N > T - DESC_FIXED) return { error: 'name-length' };
  let name;
  try {
    name = UTF8.decode(data.subarray(DESC_FIXED, DESC_FIXED + N));
  } catch (e) {
    return { error: 'name-utf8' };
  }
  const records = [];
  for (let p = DESC_FIXED + N; p < T; ) {
    const type = data[p];
    if (type === 0) break;
    if (p + 2 > T || p + 2 + data[p + 1] > T) return { error: 'tlv' };
    records.push({ type, value: data.slice(p + 2, p + 2 + data[p + 1]) });
    p += 2 + data[p + 1];
  }
  const payloadLength = u32(data, 2);
  const fileSize = u32(data, 6);
  if (!(flags & FLAG_DEFLATE) && payloadLength !== fileSize) return { error: 'length' };
  const Kt = Math.max(1, Math.ceil(payloadLength / T));
  if (Math.ceil(Kt / MAX_BLOCK_SYMBOLS) > MAX_BLOCKS) return { error: 'blocks' };
  return { descriptor: { flags, payloadLength, fileSize, crc: u32(data, 10), name, records } };
}

export function decodeMeta(data) {
  return parseDescriptor(data).descriptor || null;
}
