// Microphone samples, from the audio thread to the decoding worker in blocks of 2048.
// The worker's end of a MessageChannel arrives first, on this node's port.
class SonoCapture extends AudioWorkletProcessor {
	constructor() {
		super();
		this.out = null;
		this.block = new Float32Array(2048);
		this.n = 0;
		this.port.onmessage = (e) => (this.out = e.data);
	}

	process(inputs) {
		const ch = inputs[0] && inputs[0][0];
		if (ch && this.out) {
			for (let i = 0; i < ch.length; i++) {
				this.block[this.n++] = ch[i];
				if (this.n === this.block.length) {
					this.out.postMessage(this.block, [this.block.buffer]);
					this.block = new Float32Array(2048);
					this.n = 0;
				}
			}
		}
		return true;
	}
}

registerProcessor('sono-capture', SonoCapture);
