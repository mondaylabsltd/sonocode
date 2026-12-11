// Convolutional code K = 7, generators 171 and 133 (octal), the code of DVB, 802.11 and DAB,
// punctured to rate 1/2, 2/3, 3/4 or 5/6, with a soft-decision Viterbi decoder.
// The trellis starts in state 0 and is closed by 6 zero tail bits.

export const RATES = [
  { name: '1/2', num: 1, den: 2, pattern: [[1], [1]] },
  { name: '2/3', num: 2, den: 3, pattern: [[1, 0], [1, 1]] },
  { name: '3/4', num: 3, den: 4, pattern: [[1, 0, 1], [1, 1, 0]] },
  { name: '5/6', num: 5, den: 6, pattern: [[1, 0, 1, 0, 1], [1, 1, 0, 1, 0]] },
];
const G0 = 0o171;
const G1 = 0o133;
const KM1 = 6;
const STATES = 64;

const parity = (v) => {
  v ^= v >>> 4;
  v ^= v >>> 2;
  v ^= v >>> 1;
  return v & 1;
};

// outputs for (state, input): state = last 6 input bits, newest in bit 5
const OUT0 = new Uint8Array(STATES * 2);
const OUT1 = new Uint8Array(STATES * 2);
for (let s = 0; s < STATES; s++)
  for (let b = 0; b < 2; b++) {
    const reg = (b << 6) | s; // 7 bits: newest input at bit 6
    OUT0[s * 2 + b] = parity(reg & G0);
    OUT1[s * 2 + b] = parity(reg & G1);
  }

/** Coded bits produced for `infoBits` information bits (tail included). */
export function codedLength(infoBits, rate) {
  const { pattern } = RATES[rate];
  const p = pattern[0].length;
  const total = infoBits + KM1;
  let n = 0;
  for (let i = 0; i < total; i++) n += pattern[0][i % p] + pattern[1][i % p];
  return n;
}

/** Largest number of information bits whose coded length fits `codedBits`. */
export function infoCapacity(codedBits, rate) {
  const { num, den } = RATES[rate];
  let k = Math.floor((codedBits * num) / den) - KM1;
  while (k > 0 && codedLength(k, rate) > codedBits) k--;
  return Math.max(0, k);
}

/** Encode bits (Uint8Array of 0/1) -> punctured coded bits (Uint8Array of 0/1). */
export function convEncode(bits, rate) {
  const { pattern } = RATES[rate];
  const p = pattern[0].length;
  const out = new Uint8Array(codedLength(bits.length, rate));
  let s = 0;
  let o = 0;
  const total = bits.length + KM1;
  for (let i = 0; i < total; i++) {
    const b = i < bits.length ? bits[i] : 0;
    if (pattern[0][i % p]) out[o++] = OUT0[s * 2 + b];
    if (pattern[1][i % p]) out[o++] = OUT1[s * 2 + b];
    s = (s >>> 1) | (b << 5);
  }
  return out;
}

/**
 * Viterbi decoding. llr[i] > 0 means coded bit i is more likely 0. Returns `infoBits` bits.
 */
export function viterbi(llr, infoBits, rate) {
  const { pattern } = RATES[rate];
  const p = pattern[0].length;
  const total = infoBits + KM1;
  let metric = new Float64Array(STATES).fill(-1e300);
  let next = new Float64Array(STATES);
  metric[0] = 0;
  const surv = new Uint8Array(total * STATES); // chosen predecessor's low bit
  let o = 0;
  for (let i = 0; i < total; i++) {
    const l0 = pattern[0][i % p] ? llr[o++] : 0;
    const l1 = pattern[1][i % p] ? llr[o++] : 0;
    next.fill(-1e300);
    const tail = i >= infoBits;
    for (let s = 0; s < STATES; s++) {
      const m = metric[s];
      if (m === -1e300) continue;
      for (let b = 0; b <= (tail ? 0 : 1); b++) {
        const k = s * 2 + b;
        // correlation metric: +llr when the branch bit is 0
        const bm = (OUT0[k] ? -l0 : l0) + (OUT1[k] ? -l1 : l1);
        const ns = (s >>> 1) | (b << 5);
        const v = m + bm;
        if (v > next[ns]) {
          next[ns] = v;
          surv[i * STATES + ns] = s & 1;
        }
      }
    }
    const t = metric;
    metric = next;
    next = t;
  }
  // trace back from state 0
  const out = new Uint8Array(infoBits);
  let s = 0;
  for (let i = total - 1; i >= 0; i--) {
    const b = s >>> 5; // input bit that led into s
    if (i < infoBits) out[i] = b;
    s = ((s << 1) & 63) | surv[i * STATES + s];
  }
  return out;
}
