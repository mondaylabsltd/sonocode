// Packets <-> coded bits of one frame.
//
//   m packets (RS messages) -> RS(n, n - 16) codewords -> bytes interleaved across the
//   codewords -> bits -> convolutional code (K = 7, rate 1/2, 2/3 or 3/4) -> bit
//   interleaver over the whole frame -> whitening -> carriers.
//
// The convolutional code with soft decisions does the heavy work: a carrier in a notch of
// the room, or drowned by an echo, gives weak soft bits, and the decoder rebuilds the data
// from the others. The interleaver spreads neighbouring coded bits over the band and the
// frame. The Reed–Solomon code removes the few short error bursts that the Viterbi decoder
// leaves, and the packet CRC catches what is left.

import { rsEncode, rsDecode } from './rs.js';
import { Rng } from './util.js';
import { frameBits } from './phy.js';
import { RATES, convEncode, viterbi, infoCapacity } from './conv.js';
import { PKT_OVERHEAD, packetIntact } from './packet.js';

export const PACKET_T = 168; // packet payload bytes, the same in every mode
export const RS_MIN_NSYM = 16; // RS parity bytes at least; a frame's spare bytes add more

const layouts = new Map();

/**
 * Frame layout for a modulation and code rate: m codewords of n bytes (n - nsym = k =
 * T + 7 bytes of packet, nsym >= 16 parity), the bit interleaver and the whitening.
 * T is the same in every mode, so a sender can change speed in the middle of a transfer.
 */
export function frameLayout(mod, rate) {
  const key = mod * 4 + rate;
  let l = layouts.get(key);
  if (l) return l;
  const Bc = frameBits(mod);
  const bytes = Math.floor(infoCapacity(Bc, rate) / 8);
  const T = PACKET_T;
  const k = T + PKT_OVERHEAD;
  let m = Math.floor(bytes / (k + RS_MIN_NSYM));
  if (Math.floor(bytes / m) > 255) m = Math.ceil(bytes / 255);
  const n = Math.floor(bytes / m);
  const nsym = n - k;
  // interleaver: coded bit i goes to carrier bit perm[i]
  const perm = new Uint32Array(Bc);
  for (let i = 0; i < Bc; i++) perm[i] = i;
  const r = new Rng(0x50c0de10 + key);
  for (let i = Bc - 1; i > 0; i--) {
    const j = r.next() % (i + 1);
    const v = perm[i];
    perm[i] = perm[j];
    perm[j] = v;
  }
  const w = new Rng(0x50c0de20);
  const whiten = new Uint8Array(Bc);
  for (let i = 0; i < Bc; i += 32) {
    const v = w.next();
    for (let b = 0; b < 32 && i + b < Bc; b++) whiten[i + b] = (v >>> b) & 1;
  }
  l = { mod, rate, Bc, m, n, k, nsym, T, infoBits: m * n * 8, perm, whiten };
  layouts.set(key, l);
  return l;
}

/** Coded bits (carrier order) of a frame carrying m packets of k = n - 16 bytes. */
export function encodeFrame(mod, rate, packets) {
  const L = frameLayout(mod, rate);
  if (packets.length !== L.m) throw new Error(`a frame holds ${L.m} packets`);
  const bytes = new Uint8Array(L.m * L.n);
  const cw = new Uint8Array(L.n);
  packets.forEach((msg, c) => {
    if (msg.length !== L.k) throw new Error(`packets are ${L.k} bytes`);
    rsEncode(msg, L.nsym, cw);
    for (let j = 0; j < L.n; j++) bytes[j * L.m + c] = cw[j];
  });
  const info = new Uint8Array(L.infoBits);
  for (let i = 0; i < info.length; i++) info[i] = (bytes[i >>> 3] >>> (7 - (i & 7))) & 1;
  const coded = convEncode(info, rate);
  const out = new Uint8Array(L.Bc); // coded bits past the code's end stay 0 (then whitened)
  for (let i = 0; i < coded.length; i++) out[L.perm[i]] = coded[i];
  for (let i = 0; i < L.Bc; i++) out[i] ^= L.whiten[i];
  return out;
}

/**
 * Packets of a demodulated frame, from its soft bits (carrier order).
 * Returns m entries { ok, bytes (k bytes when ok), corrected }.
 */
export function decodeFrame(mod, rate, llr) {
  const L = frameLayout(mod, rate);
  const n = L.infoBits;
  const codedLen = llr.length;
  const soft = new Float64Array(codedLen);
  for (let i = 0; i < codedLen; i++) {
    const v = llr[L.perm[i]];
    soft[i] = L.whiten[L.perm[i]] ? -v : v;
  }
  const info = viterbi(soft, n, rate);
  const bytes = new Uint8Array(L.m * L.n);
  for (let i = 0; i < n; i++) if (info[i]) bytes[i >>> 3] |= 0x80 >>> (i & 7);
  const out = [];
  const cw = new Uint8Array(L.n);
  for (let c = 0; c < L.m; c++) {
    for (let j = 0; j < L.n; j++) cw[j] = bytes[j * L.m + c];
    const res = rsDecode(cw, L.nsym, null);
    const msg = cw.subarray(0, L.k);
    const ok = res >= 0 && packetIntact(msg);
    out.push({ ok, corrected: res, bytes: ok ? msg.slice() : null });
  }
  return out;
}

export { RATES };
