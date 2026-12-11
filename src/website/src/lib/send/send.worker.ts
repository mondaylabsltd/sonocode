// The sender's sound, off the page: ggwave (WebAssembly, with code generated at startup) runs
// here, where the page's Content-Security-Policy does not reach. The page asks for messages one
// at a time and gets their 48 kHz samples.
import { Sender, preparePayload, SPEEDS, type Speed } from '#lib/protocol';

type In =
	| { type: 'start'; id: number; name: string; bytes: Uint8Array; message: boolean; speed: Speed }
	| { type: 'speed'; speed: Speed }
	| { type: 'next'; id: number };

let sender: InstanceType<typeof Sender> | null = null;
let current = 0;

self.onmessage = async (e: MessageEvent<In>) => {
	const m = e.data;
	try {
		if (m.type === 'start') {
			current = m.id;
			sender = null;
			const prepared = await preparePayload(m.bytes, m.name, { message: m.message });
			if (current !== m.id) return;
			sender = new Sender(prepared, SPEEDS[m.speed]);
			const payload = (prepared.message ?? prepared.payload).length;
			self.postMessage({
				type: 'ready',
				id: m.id,
				payload,
				K: sender.K,
				estimate: sender.estimate()
			});
		} else if (m.type === 'speed') {
			if (!sender) return;
			sender.setSpeed(SPEEDS[m.speed]);
			self.postMessage({ type: 'estimate', id: current, estimate: sender.estimate() });
		} else if (m.type === 'next') {
			if (!sender || m.id !== current) return;
			const samples = sender.nextChunk();
			self.postMessage({ type: 'chunk', id: m.id, samples }, { transfer: [samples.buffer] });
		}
	} catch (err) {
		self.postMessage({
			type: 'error',
			id: current,
			message: String((err as Error)?.message || err)
		});
	}
};
