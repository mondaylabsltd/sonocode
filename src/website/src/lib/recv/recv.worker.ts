// The receiver's work, off the main thread: microphone samples -> ggwave messages -> packets
// -> file (or a plain text message).
import { AudioReceiver, RateConverter, SAMPLE_RATE } from '#lib/protocol';

type In =
	| { type: 'init'; rate: number; port: MessagePort }
	| { type: 'samples'; samples: Float32Array }
	| { type: 'reset' }
	| { type: 'dump' }
	| { type: 'stop' };

let rx = new AudioReceiver();
let conv: InstanceType<typeof RateConverter> | null = null;
let port: MessagePort | null = null;
let stopped = false;
let last = 0;
let samples = 0;
let lastHeard: number | null = null; // samples, when the last message was heard
let busy = Promise.resolve();
const recent: number[] = []; // times of good packets (ms), for the rate shown

function status(force = false) {
	const now = performance.now();
	if (!force && now - last < 200) return;
	last = now;
	const s = rx.stats;
	while (recent.length && now - recent[0] > 10000) recent.shift();
	self.postMessage({
		type: 'status',
		seconds: samples / SAMPLE_RATE,
		level: s.level,
		messages: s.messages,
		packets: s.packets,
		goodPackets: s.goodPackets,
		sinceHeard: lastHeard == null ? null : (samples - lastHeard) / SAMPLE_RATE,
		recent: recent.length,
		progress: rx.progress()
	});
}

// ?dump on the page keeps the first 60 s of raw microphone samples, for diagnosis
let dump: Float32Array[] | null = null;
let dumped = 0;

async function onAudio(block: Float32Array) {
	if (stopped) return;
	if (dump && dumped < 60 * 48000) {
		dump.push(block.slice());
		dumped += block.length;
	}
	const x = conv ? conv.push(block) : block;
	samples += x.length;
	const before = rx.stats.goodPackets;
	const heard = await rx.push(x);
	if (heard.length) lastHeard = samples;
	for (let i = before; i < rx.stats.goodPackets; i++) recent.push(performance.now());
	const r = rx.result();
	if (r) {
		status(true);
		if (r.bytes) {
			const bytes = r.bytes as Uint8Array;
			self.postMessage(
				{ type: 'file', name: r.name, bytes, message: !!r.message },
				{ transfer: [bytes.buffer] }
			);
		} else self.postMessage({ type: 'checksum', name: r.name });
	}
	status(heard.length > 0);
}

const queue = (b: Float32Array) => {
	busy = busy.then(() => onAudio(b));
};

self.onmessage = (e: MessageEvent<In>) => {
	const m = e.data;
	if (m.type === 'init') {
		conv = m.rate === SAMPLE_RATE ? null : new RateConverter(m.rate, SAMPLE_RATE);
		port = m.port;
		port.onmessage = (ev: MessageEvent<Float32Array>) => queue(ev.data);
	} else if (m.type === 'samples') {
		// tests and file input: samples sent directly, already at 48 kHz unless init said otherwise
		queue(m.samples);
	} else if (m.type === 'reset') {
		rx.free();
		rx = new AudioReceiver();
		lastHeard = null;
		recent.length = 0;
		stopped = false;
	} else if (m.type === 'dump') {
		if (!dump) dump = [];
		else {
			const all = new Float32Array(dumped);
			let at = 0;
			for (const b of dump) {
				all.set(b, at);
				at += b.length;
			}
			self.postMessage({ type: 'dump', samples: all }, { transfer: [all.buffer] });
		}
	} else if (m.type === 'stop') {
		stopped = true;
		port?.close();
		rx.free();
	}
};
