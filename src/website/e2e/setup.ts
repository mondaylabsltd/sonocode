// The fake microphone's sound: a text message (one plain ggwave message, repeated) at Normal speed
// through a small room, with noise and a clock offset, after a second of silence (Chrome loops
// the file).
import { mkdirSync } from 'node:fs';
import { micWav, repo, MESSAGE } from '../playwright.config';

export default async function setup() {
	const core = (f: string) => import(`${repo}/src/core/${f}`);
	const test = (f: string) => import(`${repo}/test/${f}`);
	const { Sender, preparePayload, SPEEDS } = await core('transfer.js');
	const { channel } = await test('channel.js');
	const { writeWav } = await test('wav.js');
	const bytes = new TextEncoder().encode(MESSAGE);
	const tx = new Sender(await preparePayload(bytes, 'message.txt', { message: true }), {
		...SPEEDS.normal,
		tid: 4242
	});
	const parts: Float32Array[] = [];
	for (let i = 0; i < 3; i++) parts.push(tx.nextChunk());
	const audio = new Float32Array(48000 + parts.reduce((a, p) => a + p.length, 0));
	let at = 48000;
	for (const p of parts) {
		audio.set(p, at);
		at += p.length;
	}
	const y = channel(audio, { rt60: 0.25, drr: 8, snr: 22, ppm: 45, lead: 0, seed: 9 });
	mkdirSync(`${repo}/test/out`, { recursive: true });
	writeWav(micWav, y);
}
