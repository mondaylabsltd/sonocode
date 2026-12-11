// The sender: a file or a text becomes a stream of ggwave messages, played until it is stopped.
// A short text is one plain message, repeated; anything else goes as fountain-coded packets, so
// a receiver can start listening at any moment and loses nothing by missing a message. The
// messages are made in a worker (sound.ts) and played here.
import { SPEEDS, SAMPLE_RATE, RateConverter, type Speed } from '#lib/protocol';
import { SendSound } from './sound';

export const TEXT_NAME = 'message.txt';
const AHEAD = 2.2; // seconds of sound scheduled ahead
const FADE = 0.08; // seconds of fade at start, stop and pause

export interface Prefs {
	speed: Speed;
	volume: number; // 0..1
	source: 'file' | 'text';
}

const PREFS_KEY = 'sono.send.v1';
function loadPrefs(): Prefs {
	const d: Prefs = { speed: 'fast', volume: 0.9, source: 'file' };
	try {
		const p = { ...d, ...JSON.parse(localStorage.getItem(PREFS_KEY) || '{}') };
		if (!(p.speed in SPEEDS)) p.speed = d.speed; // a speed of an earlier version
		return p;
	} catch {
		return d;
	}
}

export class SendController {
	prefs = $state<Prefs>({ speed: 'fast', volume: 0.9, source: 'file' });
	sending = $state(false); // a transfer is loaded (playing or paused)
	playing = $state(false);
	preparing = $state(false);
	label = $state('');
	isText = $state(false);
	size = $state(0); // file bytes
	payload = $state(0); // bytes on the air (after compression)
	packets = $state(0); // packets needed (K)
	seconds = $state(0); // sound played
	estimate = $state(0); // seconds of sound for the file to arrive, with no message lost
	error = $state('');

	analyser: AnalyserNode | null = null;
	private ctx: AudioContext | null = null;
	private gain: GainNode | null = null;
	private sound: SendSound | null = null;
	private queue: Float32Array[] = []; // messages made, not yet scheduled
	private fetching = false;
	private conv: InstanceType<typeof RateConverter> | null = null;
	private nextTime = 0;
	private timer = 0;
	private sources: AudioBufferSourceNode[] = [];
	private wake: WakeLockSentinel | null = null;
	private playedFrom = 0;
	private playedBefore = 0;

	constructor() {
		this.prefs = loadPrefs();
		this.sound = new SendSound();
		this.sound.onEstimate = (s) => (this.estimate = s);
	}

	private save() {
		try {
			localStorage.setItem(PREFS_KEY, JSON.stringify(this.prefs));
		} catch {
			/* private mode */
		}
	}

	/** File bytes per second at the chosen speed. */
	get bytesPerSecond() {
		return SPEEDS[this.prefs.speed].rate;
	}

	setSource(v: 'file' | 'text') {
		this.prefs.source = v;
		this.save();
	}

	setSpeed(v: Speed) {
		this.prefs.speed = v;
		this.save();
		// from the next message on; receivers keep their progress
		if (this.sending) this.sound?.setSpeed(v);
	}

	setVolume(v: number) {
		this.prefs.volume = v;
		this.save();
		if (this.gain && this.ctx && this.playing)
			this.gain.gain.setTargetAtTime(v, this.ctx.currentTime, 0.05);
	}

	async start(name: string, bytes: Uint8Array, text?: string) {
		this.stop();
		this.error = '';
		this.preparing = true;
		// the audio context first, inside the tap: phones allow sound only from a user gesture
		this.ensureContext();
		try {
			const started = await this.sound!.start(name, bytes, text !== undefined, this.prefs.speed);
			this.queue = [await this.sound!.next()];
			this.label = text !== undefined ? text.slice(0, 80) : name;
			this.isText = text !== undefined;
			this.size = bytes.length;
			this.payload = started.payload;
			this.packets = started.K;
			this.estimate = started.estimate;
			this.seconds = 0;
			this.playedBefore = 0;
			this.sending = true;
			await this.play();
		} catch (e) {
			this.error = String((e as Error)?.message || e);
			this.sending = false;
		} finally {
			this.preparing = false;
		}
	}

	private ensureContext() {
		if (this.ctx) return;
		// iOS: sound from a page plays even with the ring switch on silent
		const nav = navigator as unknown as { audioSession?: { type: string } };
		if (nav.audioSession) nav.audioSession.type = 'playback';
		const C =
			window.AudioContext ||
			(window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
		try {
			this.ctx = new C({ sampleRate: SAMPLE_RATE, latencyHint: 'playback' });
		} catch {
			this.ctx = new C();
		}
		this.conv =
			this.ctx.sampleRate === SAMPLE_RATE
				? null
				: new RateConverter(SAMPLE_RATE, this.ctx.sampleRate);
		this.gain = this.ctx.createGain();
		this.gain.gain.value = 0;
		this.analyser = this.ctx.createAnalyser();
		this.analyser.fftSize = 2048;
		this.analyser.smoothingTimeConstant = 0.75;
		this.gain.connect(this.analyser).connect(this.ctx.destination);
	}

	async play() {
		if (!this.sending && !this.queue.length) return;
		this.ensureContext();
		const ctx = this.ctx!;
		await ctx.resume();
		this.nextTime = ctx.currentTime + 0.12;
		this.gain!.gain.cancelScheduledValues(ctx.currentTime);
		this.gain!.gain.setValueAtTime(0, ctx.currentTime);
		this.gain!.gain.linearRampToValueAtTime(this.prefs.volume, this.nextTime + FADE);
		this.playing = true;
		this.playedFrom = this.nextTime;
		this.schedule();
		clearInterval(this.timer);
		this.timer = window.setInterval(() => this.schedule(), 250);
		this.lockScreen();
	}

	// keep one message made ahead
	private fetch() {
		if (this.fetching || this.queue.length || !this.sound) return;
		this.fetching = true;
		this.sound
			.next()
			.then((m) => {
				if (this.sending) this.queue.push(m);
				this.schedule();
			})
			.catch((e) => (this.error = String(e?.message || e)))
			.finally(() => (this.fetching = false));
	}

	private schedule() {
		const ctx = this.ctx;
		if (!ctx || !this.sending || !this.playing) return;
		this.seconds = this.playedBefore + Math.max(0, ctx.currentTime - this.playedFrom);
		while (this.nextTime < ctx.currentTime + AHEAD && this.queue.length) {
			let chunk: Float32Array = this.queue.shift()!;
			if (this.conv) chunk = this.conv.push(chunk);
			const buf = ctx.createBuffer(1, chunk.length, ctx.sampleRate);
			buf.getChannelData(0).set(chunk);
			const src = ctx.createBufferSource();
			src.buffer = buf;
			src.connect(this.gain!);
			if (this.nextTime < ctx.currentTime) this.nextTime = ctx.currentTime + 0.05; // fell behind
			src.start(this.nextTime);
			src.onended = () => {
				const i = this.sources.indexOf(src);
				if (i >= 0) this.sources.splice(i, 1);
			};
			this.sources.push(src);
			this.nextTime += chunk.length / ctx.sampleRate;
		}
		this.fetch();
	}

	/** Pause: fade out and drop what is scheduled; play() starts a fresh message. */
	pause() {
		if (!this.ctx || !this.playing) return;
		const ctx = this.ctx;
		this.playedBefore = this.seconds;
		this.gain!.gain.cancelScheduledValues(ctx.currentTime);
		this.gain!.gain.setTargetAtTime(0, ctx.currentTime, FADE / 3);
		const stopAt = ctx.currentTime + FADE;
		for (const s of this.sources) s.stop(stopAt);
		this.sources = [];
		this.playing = false;
		clearInterval(this.timer);
		this.wake?.release().catch(() => {});
		this.wake = null;
	}

	toggle() {
		if (this.playing) this.pause();
		else this.play();
	}

	stop() {
		this.pause();
		this.sound?.stop();
		this.queue = [];
		this.sending = false;
		this.seconds = 0;
	}

	private async lockScreen() {
		try {
			this.wake = (await navigator.wakeLock?.request('screen')) ?? null;
			this.wake?.addEventListener('release', () => (this.wake = null));
		} catch {
			/* not offered */
		}
	}

	wakeUp() {
		if (this.playing && !this.wake) this.lockScreen();
	}

	destroy() {
		this.stop();
		this.sound?.destroy();
		this.sound = null;
		this.ctx?.close().catch(() => {});
		this.ctx = null;
	}
}
