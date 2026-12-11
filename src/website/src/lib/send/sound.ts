// The page's side of the send worker: start a transfer, change its speed, ask for its messages.
import type { Speed } from '#lib/protocol';

export interface Started {
	payload: number; // bytes on the air
	K: number; // packets of the file (0 for a plain message)
	estimate: number; // seconds of sound for one pass
}

export class SendSound {
	private worker = new Worker(new URL('./send.worker.ts', import.meta.url), { type: 'module' });
	private id = 0;
	private waiting = new Map<string, (v: unknown) => void>();
	private failed: ((e: Error) => void) | null = null;
	onEstimate: (seconds: number) => void = () => {};

	constructor() {
		this.worker.onmessage = (e) => {
			const m = e.data;
			if (m.id !== this.id) return;
			if (m.type === 'estimate') this.onEstimate(m.estimate);
			else if (m.type === 'error') this.failed?.(new Error(m.message));
			else this.waiting.get(m.type)?.(m);
		};
	}

	private wait<T>(type: string): Promise<T> {
		return new Promise((resolve, reject) => {
			this.waiting.set(type, (v) => resolve(v as T));
			this.failed = reject;
		});
	}

	/** Prepare a file (or, with `message`, a short text as one plain ggwave message). */
	start(name: string, bytes: Uint8Array, message: boolean, speed: Speed): Promise<Started> {
		this.id++;
		const ready = this.wait<Started>('ready');
		this.worker.postMessage({ type: 'start', id: this.id, name, bytes, message, speed });
		return ready;
	}

	setSpeed(speed: Speed) {
		this.worker.postMessage({ type: 'speed', speed });
	}

	/** The next message's samples (48 kHz). */
	next(): Promise<Float32Array> {
		const chunk = this.wait<{ samples: Float32Array }>('chunk').then((m) => m.samples);
		this.worker.postMessage({ type: 'next', id: this.id });
		return chunk;
	}

	/** Forget the transfer: answers still on their way are dropped. */
	stop() {
		this.id++;
	}

	destroy() {
		this.worker.terminate();
	}
}
