// The physical layer: ggwave (https://github.com/ggerganov/ggwave), its official build.
//
// SonoCode sends and receives standard ggwave messages (audible protocols Normal, Fast and
// Fastest; at most 140 bytes each). This wrapper loads the library once and gives
//   encode(bytes, protocol, sampleRate) -> Float32Array   one message, as sound
//   new Decoder(sampleRate).push(samples) -> Uint8Array[]  the messages heard

import factory from './vendor/ggwave.js';

export const PROTOCOLS = { normal: 0, fast: 1, fastest: 2 }; // GGWAVE_PROTOCOL_AUDIBLE_*
export const MAX_PAYLOAD = 140; // bytes in one message (variable-length mode)
export const VOLUME = 50; // ggwave's volume (0..100): RMS about 0.12 before the player's volume
const FRAME = 1024; // ggwave's samples per frame

let lib = null;
let ready = null;
/** The library, once loadGGWave() has resolved. */
export function ggwaveNow() {
  if (!ready) throw new Error('call loadGGWave() first');
  return ready;
}

/** Load the library (once). */
export async function loadGGWave() {
  if (!lib) {
    // the build prints debug lines of its own: keep them out of the console
    lib = factory({ print: () => {}, printErr: () => {} }).then((gg) => {
      gg.disableLog();
      ready = gg;
      return gg;
    });
  }
  return lib;
}

function params(gg, rate) {
  const p = gg.getDefaultParameters();
  p.sampleRateInp = rate;
  p.sampleRateOut = rate;
  p.sampleFormatInp = gg.SampleFormat.GGWAVE_SAMPLE_FORMAT_F32;
  p.sampleFormatOut = gg.SampleFormat.GGWAVE_SAMPLE_FORMAT_F32;
  return p;
}

// the binding wants its enum values, not numbers
const protocolId = (gg, n) => {
  const id = [gg.ProtocolId.GGWAVE_PROTOCOL_AUDIBLE_NORMAL, gg.ProtocolId.GGWAVE_PROTOCOL_AUDIBLE_FAST, gg.ProtocolId.GGWAVE_PROTOCOL_AUDIBLE_FASTEST][n];
  if (!id) throw new Error('unknown protocol');
  return id;
};

function init(gg, rate) {
  const inst = gg.init(params(gg, rate));
  if (inst < 0) throw new Error('ggwave: too many instances (free the decoders you no longer use)');
  return inst;
}

const encoders = new Map();
/** The sound of one message (bytes.length 1..140) at `rate` Hz. Needs loadGGWave() first. */
export function encode(gg, bytes, protocol, rate = 48000) {
  if (!bytes.length || bytes.length > MAX_PAYLOAD) throw new Error('a ggwave message holds 1 to 140 bytes');
  let inst = encoders.get(rate);
  if (inst == null) {
    inst = init(gg, rate);
    encoders.set(rate, inst);
  }
  const w = gg.encode(inst, bytes, protocolId(gg, protocol), VOLUME);
  // the result is a view of the library's memory: copy it
  return new Float32Array(Int8Array.from(w).buffer);
}

/**
 * A stream decoder: microphone samples in, the payloads of the messages heard out. The library
 * holds a few instances at most: free() a decoder that is no longer needed.
 */
export class Decoder {
  constructor(gg, rate = 48000) {
    this.gg = gg;
    this.inst = init(gg, rate);
    this.pending = new Float32Array(FRAME);
    this.fill = 0;
  }

  /** Feed samples (any length); returns the payloads completed by them. */
  push(samples) {
    const out = [];
    let i = 0;
    while (i < samples.length) {
      const n = Math.min(FRAME - this.fill, samples.length - i);
      this.pending.set(samples.subarray(i, i + n), this.fill);
      this.fill += n;
      i += n;
      if (this.fill === FRAME) {
        const r = this.gg.decode(this.inst, new Int8Array(this.pending.slice().buffer));
        if (r && r.length) out.push(Uint8Array.from(r, (v) => v & 255));
        this.fill = 0;
      }
    }
    return out;
  }

  free() {
    if (this.inst != null) this.gg.free(this.inst);
    this.inst = null;
  }
}
