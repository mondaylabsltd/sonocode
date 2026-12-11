// Record the default microphone while playing a WAV on the default speaker (macOS).
// Uses test/out/record, built from test/tools/record.swift (ffmpeg's avfoundation input
// drops 512-sample buffers, which looks like a comb of echoes).
import { execFileSync, spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { readWav } from './wav.js';
import { resample } from './channel.js';

export function ensureRecorder() {
  if (!existsSync('test/out/record')) execFileSync('swiftc', ['-O', 'test/tools/record.swift', '-o', 'test/out/record'], { stdio: 'inherit' });
}

/** Play `wav` and record; returns 48 kHz samples. */
export async function playAndRecord(wav, seconds, out = 'test/out/rec.wav') {
  ensureRecorder();
  const r = spawn('test/out/record', [out, String(seconds + 1.5)], { stdio: ['ignore', 'ignore', 'ignore'] });
  await new Promise((res) => setTimeout(res, 600));
  execFileSync('afplay', [wav]);
  await new Promise((res) => r.on('exit', res));
  const { rate, samples } = readWav(out);
  return rate === 48000 ? samples : resample(samples, 48000 / rate);
}
