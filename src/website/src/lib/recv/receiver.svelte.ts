// The receiver: the microphone, an AudioWorklet that hands its samples to a worker, and what
// the page shows (messages heard, progress, the received file or message).
import { SAMPLE_RATE } from '#lib/protocol';

export interface RecvStatus {
	seconds: number;
	level: number;
	messages: number; // ggwave messages heard
	packets: number;
	goodPackets: number;
	sinceHeard: number | null; // seconds since the last message
	recent: number;
	progress: {
		state: string;
		name: string | null;
		size: number | null;
		received: number;
		needed: number | null;
		done: boolean;
	} | null;
}

export interface Received {
	name: string;
	bytes: Uint8Array;
	text: string | null; // UTF-8 text files and messages
	url: string; // blob URL
	mime: string;
	seconds: number;
}

export type RecvState = 'idle' | 'starting' | 'listening' | 'done' | 'denied' | 'error';

export const TEXT_NAME = 'message.txt';

const MIME: Record<string, string> = {
	txt: 'text/plain',
	md: 'text/markdown',
	json: 'application/json',
	csv: 'text/csv',
	png: 'image/png',
	jpg: 'image/jpeg',
	jpeg: 'image/jpeg',
	gif: 'image/gif',
	webp: 'image/webp',
	svg: 'image/svg+xml',
	pdf: 'application/pdf'
};

function guessText(name: string, bytes: Uint8Array): string | null {
	const ext = name.split('.').pop()?.toLowerCase() ?? '';
	if (
		!['txt', 'md', 'json', 'csv', 'log', 'xml', 'yaml', 'yml', ''].includes(ext) &&
		name !== TEXT_NAME
	)
		return null;
	try {
		return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
	} catch {
		return null;
	}
}

export class RecvController {
	state = $state<RecvState>('idle');
	status = $state<RecvStatus | null>(null);
	result = $state<Received | null>(null);
	checksumFails = $state(0);
	error = $state('');
	rate = $state(SAMPLE_RATE);

	analyser: AnalyserNode | null = null;
	private ctx: AudioContext | null = null;
	private stream: MediaStream | null = null;
	private node: AudioWorkletNode | null = null;
	private worker: Worker | null = null;
	private wake: WakeLockSentinel | null = null;
	private started = 0;

	async start() {
		if (this.state === 'starting' || this.state === 'listening') return;
		this.state = 'starting';
		this.error = '';
		this.result = null;
		try {
			// the context first, inside the tap (iOS needs that for sound to flow)
			this.ctx = makeContext(SAMPLE_RATE);
			this.stream = await navigator.mediaDevices.getUserMedia({
				audio: {
					echoCancellation: false,
					noiseSuppression: false,
					autoGainControl: false,
					channelCount: 1
				},
				video: false
			});
			let src: MediaStreamAudioSourceNode;
			try {
				src = this.ctx.createMediaStreamSource(this.stream);
			} catch {
				// Firefox: a microphone at another rate cannot feed a 48 kHz context. Use the
				// microphone's rate; the worker converts.
				await this.ctx.close();
				this.ctx = makeContext(undefined);
				src = this.ctx.createMediaStreamSource(this.stream);
			}
			// a static file: an inlined data: URL would be refused by the page's CSP
			await this.ctx.audioWorklet.addModule('/capture-worklet.js');
			await this.ctx.resume();
			this.rate = this.ctx.sampleRate;
			this.node = new AudioWorkletNode(this.ctx, 'sono-capture', {
				numberOfInputs: 1,
				numberOfOutputs: 1,
				channelCount: 1,
				channelCountMode: 'explicit'
			});
			// a silent path to the speakers keeps the graph pulled on every browser
			const mute = this.ctx.createGain();
			mute.gain.value = 0;
			src.connect(this.node).connect(mute).connect(this.ctx.destination);
			this.analyser = this.ctx.createAnalyser();
			this.analyser.fftSize = 2048;
			this.analyser.smoothingTimeConstant = 0.7;
			src.connect(this.analyser);
			this.worker = new Worker(new URL('./recv.worker.ts', import.meta.url), { type: 'module' });
			this.worker.onmessage = (e) => this.onWorker(e.data);
			const ch = new MessageChannel();
			this.node.port.postMessage(ch.port1, [ch.port1]);
			this.worker.postMessage({ type: 'init', rate: this.ctx.sampleRate, port: ch.port2 }, [
				ch.port2
			]);
			if (new URLSearchParams(location.search).has('dump'))
				this.worker.postMessage({ type: 'dump' });
			this.started = performance.now();
			this.state = 'listening';
			this.lockScreen();
		} catch (e) {
			const err = e as DOMException;
			this.teardown();
			if (err && (err.name === 'NotAllowedError' || err.name === 'SecurityError'))
				this.state = 'denied';
			else {
				this.state = 'error';
				this.error = String(err?.message || err);
			}
		}
	}

	private onWorker(m: { type: string } & Record<string, unknown>) {
		if (m.type === 'status') this.status = m as unknown as RecvStatus;
		else if (m.type === 'checksum') this.checksumFails++;
		else if (m.type === 'dump') (window as unknown as { __dump: unknown }).__dump = m.samples;
		else if (m.type === 'file') {
			const name = String(m.name || 'file');
			const bytes = m.bytes as Uint8Array;
			const ext = name.split('.').pop()?.toLowerCase() ?? '';
			const mime = MIME[ext] || 'application/octet-stream';
			const url = URL.createObjectURL(new Blob([bytes as BlobPart], { type: mime }));
			this.result = {
				name,
				bytes,
				text: guessText(name, bytes),
				url,
				mime,
				seconds: (performance.now() - this.started) / 1000
			};
			this.state = 'done';
			this.stop(false);
			navigator.vibrate?.(60);
		}
	}

	/** Diagnosis (?dump): ask the worker for the raw samples it kept; they land in window.__dump. */
	requestDump() {
		this.worker?.postMessage({ type: 'dump' });
	}

	/** Listen again after a result (or start). */
	again() {
		if (this.result) URL.revokeObjectURL(this.result.url);
		this.result = null;
		this.status = null;
		this.checksumFails = 0;
		this.state = 'idle';
		this.start();
	}

	stop(toIdle = true) {
		this.teardown();
		if (toIdle) this.state = 'idle';
	}

	private teardown() {
		this.worker?.postMessage({ type: 'stop' });
		this.worker?.terminate();
		this.worker = null;
		this.node?.disconnect();
		this.node = null;
		this.analyser = null;
		this.stream?.getTracks().forEach((t) => t.stop());
		this.stream = null;
		this.ctx?.close().catch(() => {});
		this.ctx = null;
		this.wake?.release().catch(() => {});
		this.wake = null;
	}

	private async lockScreen() {
		try {
			this.wake = (await navigator.wakeLock?.request('screen')) ?? null;
			this.wake?.addEventListener('release', () => (this.wake = null));
		} catch {
			/* not offered */
		}
	}

	/** Visible again: the wake lock is released when a page is hidden. */
	wakeUp() {
		if (this.state === 'listening' && !this.wake) this.lockScreen();
		if (this.state === 'listening') this.ctx?.resume();
	}

	destroy() {
		if (this.result) URL.revokeObjectURL(this.result.url);
		this.teardown();
	}
}

function makeContext(rate: number | undefined): AudioContext {
	const C =
		window.AudioContext ||
		(window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
	try {
		return rate ? new C({ sampleRate: rate, latencyHint: 'interactive' }) : new C();
	} catch {
		return new C();
	}
}
