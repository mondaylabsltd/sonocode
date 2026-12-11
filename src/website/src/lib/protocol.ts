// The protocol library (src/core: plain ES modules, no dependencies). The site uses it as it
// is; this is the one place that knows where it lives.
export {
	Sender,
	Receiver,
	AudioReceiver,
	preparePayload,
	payloadRate,
	SPEEDS,
	FRAME_LEN
} from '../../../core/transfer.js';
export { MODS } from '../../../core/phy.js';
export { RATES } from '../../../core/codec.js';
export { RateConverter } from '../../../core/resample.js';

export const SAMPLE_RATE = 48000;
export type Speed = 'robust' | 'normal' | 'fast' | 'fastest' | 'max';
export const SPEED_LIST: Speed[] = ['robust', 'normal', 'fast', 'fastest', 'max'];
