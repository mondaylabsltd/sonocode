// The protocol library (src/core: plain ES modules, and ggwave's WebAssembly build). The site
// uses it as it is; this is the one place that knows where it lives.
export {
	Sender,
	Receiver,
	AudioReceiver,
	preparePayload,
	loadGGWave,
	SPEEDS
} from '../../../core/transfer.js';
export { RateConverter } from '../../../core/resample.js';

export const SAMPLE_RATE = 48000;
export type Speed = 'robust' | 'normal' | 'fast';
export const SPEED_LIST: Speed[] = ['robust', 'normal', 'fast'];
