import { defineConfig } from '@playwright/test';
import path from 'node:path';

// The receiver's microphone is Chrome's fake microphone playing a recorded transfer
// (e2e/setup.ts makes it: a message sent through the channel simulator of test/channel.js).
export const repo = path.resolve(import.meta.dirname, '../..');
export const micWav = path.join(repo, 'test/out/mic.wav');
export const MESSAGE = 'SonoCode e2e ✓ 用声音传文件 https://sonocode.link';

export default defineConfig({
	webServer: {
		command: 'bun run build && bunx vite preview --port 4173 --strictPort',
		port: 4173,
		reuseExistingServer: !process.env.CI,
		timeout: 180_000
	},
	testMatch: '**/*.e2e.{ts,js}',
	globalSetup: './e2e/setup.ts',
	timeout: 120_000,
	use: {
		baseURL: 'http://localhost:4173',
		launchOptions: {
			args: [
				'--use-fake-device-for-media-stream',
				`--use-file-for-fake-audio-capture=${micWav}`,
				'--use-fake-ui-for-media-stream',
				'--autoplay-policy=no-user-gesture-required'
			]
		}
	}
});
