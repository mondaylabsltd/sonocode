// Minimal WAV reading and writing (PCM 16/24/32-bit integer, 32-bit float; mono mixdown).
import { readFileSync, writeFileSync } from 'node:fs';

export function readWav(file) {
  const b = readFileSync(file);
  let p = 12;
  let fmt = null;
  let data = null;
  while (p + 8 <= b.length) {
    const id = b.toString('ascii', p, p + 4);
    const size = b.readUInt32LE(p + 4);
    if (id === 'fmt ') fmt = { tag: b.readUInt16LE(p + 8), channels: b.readUInt16LE(p + 10), rate: b.readUInt32LE(p + 12), bits: b.readUInt16LE(p + 22) };
    if (id === 'data') data = b.subarray(p + 8, p + 8 + Math.min(size, b.length - p - 8));
    p += 8 + size + (size & 1);
  }
  if (!fmt || !data) throw new Error('not a WAV file');
  const tag = fmt.tag === 0xfffe ? (fmt.bits === 32 ? 3 : 1) : fmt.tag;
  const bytes = fmt.bits / 8;
  const frames = Math.floor(data.length / bytes / fmt.channels);
  const out = new Float32Array(frames);
  for (let i = 0; i < frames; i++) {
    let s = 0;
    for (let c = 0; c < fmt.channels; c++) {
      const o = (i * fmt.channels + c) * bytes;
      if (tag === 3) s += data.readFloatLE(o);
      else if (bytes === 2) s += data.readInt16LE(o) / 32768;
      else if (bytes === 3) s += data.readIntLE(o, 3) / 8388608;
      else s += data.readInt32LE(o) / 2147483648;
    }
    out[i] = s / fmt.channels;
  }
  return { rate: fmt.rate, samples: out };
}

export function writeWav(file, samples, rate = 48000) {
  const b = Buffer.alloc(44 + samples.length * 2);
  b.write('RIFF', 0);
  b.writeUInt32LE(36 + samples.length * 2, 4);
  b.write('WAVEfmt ', 8);
  b.writeUInt32LE(16, 16);
  b.writeUInt16LE(1, 20);
  b.writeUInt16LE(1, 22);
  b.writeUInt32LE(rate, 24);
  b.writeUInt32LE(rate * 2, 28);
  b.writeUInt16LE(2, 32);
  b.writeUInt16LE(16, 34);
  b.write('data', 36);
  b.writeUInt32LE(samples.length * 2, 40);
  for (let i = 0; i < samples.length; i++) b.writeInt16LE(Math.max(-32768, Math.min(32767, Math.round(samples[i] * 32767))), 44 + i * 2);
  writeFileSync(file, b);
}
