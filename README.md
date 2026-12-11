# SonoCode

Send files with sound. The sender plays a file through a loudspeaker; the receiver listens with a microphone and rebuilds it, byte for byte. No network, no pairing, no return channel: the receiver can start at any moment and loses nothing when it misses a second.

[中文说明](README.zh-CN.md) · [Protocol](docs/PROTOCOL.md) · [Test vectors](test/vectors/sonocode-vectors.json) · <https://sonocode.link>

## What it sounds like

Like a smart speaker pairing, not like a modem. Every one of the 640 carriers carries data, but their loudness is shaped. The default **Signal** sound is the sound of data: a pure beep on every symbol (about nine a second) hopping over an A major pentatonic scale between 1.8 and 4.4 kHz, with low trills and two-tone beeps, over a soft open fifth; every two-second phrase opens with the same rising call, A6–E7–A7, the SonoCode sound mark. It costs no speed: every speed needs as much signal as with Genie, or up to 0.8 dB less (spec, Appendix C). **Genie** plays a slow, bell-like pentatonic melody (about five notes a second, low in the band) over warm, dreamy chords that change every two seconds: Am(add9), Fmaj7, C(add9), G6. The spectrum falls 6 dB per octave, dips where the ear is most sensitive, and stops at 9 kHz; neighbouring symbols cross-fade, and playback fades in and out. **Chimes** is brighter (a quick major arpeggio); **Plain** is soft noise and reaches a little farther. The receiver does not care which: themes are the sender's choice. Samples are in [`samples/`](samples); the home page plays one made by the real encoder.

## Speeds

| Speed | Modulation | Payload | Good for |
|---|---|---|---|
| Robust | DBPSK, rate 1/2 | 251 B/s | loud rooms, a metre or more away |
| Normal | DQPSK, rate 2/3 | 670 B/s | noisy rooms, phone near the speaker |
| Fast (default) | D8PSK, rate 2/3 | 1089 B/s | most rooms, phone near the speaker |
| Fastest | D16PSK, rate 3/4 | 1676 B/s | quiet room, devices side by side |
| Max | D16PSK, rate 5/6 | 1843 B/s | quiet desk, a hand apart |

The receiver detects the speed itself and tells you when the signal allows a faster one. The sender can change speed in the middle of a transfer without the receiver losing progress. A short message arrives in one frame (2 s). Files up to 32 MB.

## How it works

1. The file is optionally DEFLATE-compressed and cut into 168-byte source symbols. A Raptor-style fountain code makes an endless stream of new packets from them, so any packets rebuild the file (about K + 2 of them).
2. Each frame carries several packets: Reed–Solomon codewords, interleaved, encoded with the K = 7 convolutional code of Wi-Fi and DVB (rate 1/2 to 5/6), spread over the whole frame by a bit interleaver.
3. The bits modulate 640 carriers between 1.5 and 9 kHz (OFDM, 48 kHz, 85 ms symbols with a 21 ms cyclic prefix that absorbs echoes), by differential phase shift keying in time: the room, the speaker and the microphone cancel out, and no channel estimate is needed.
4. A frame starts with the same symbol twice. It stays periodic after any echo, so the receiver finds it in any room. The receiver then follows timing (a moving hand) and the clock difference between the two devices (it resamples), weights every carrier by its measured quality, and decodes with soft decisions.

The [protocol specification](docs/PROTOCOL.md) gives every detail, the reference receiver and measured thresholds.

## Try it

Online: <https://sonocode.link>. Open **Send** on one device and **Receive** on another. To run the web app yourself (SvelteKit, in [`src/website`](src/website/README.md)):

```sh
cd src/website && bun install
bun run dev            # http://localhost:5173 (the microphone works on localhost)
bun run dev:https      # https://<lan-ip>:5173 for phones (self-signed certificate)
bun run build          # prerendered pages and a Cloudflare Worker
```

## Native apps

The iPhone, Android and desktop (macOS, Windows, Linux) apps share one Rust core ([`src/app`](src/app), on the [Rust implementation](src/rust) of the protocol); each platform shell only draws the screens and runs the speaker and the microphone ([contract](src/app/SHELLS.md)).

| App | Shell | Build and run | Guide |
|---|---|---|---|
| iOS 17+ | SwiftUI, AVAudioEngine | `src/ios/scripts/run.sh` (device), `src/ios/scripts/sim.sh` (simulator) | [src/ios](src/ios/README.md) |
| Android 10+ | Jetpack Compose, AudioTrack / AudioRecord | `cd src/android && ./gradlew :app:installDebug` | [src/android](src/android/README.md) |
| macOS, Windows, Linux | GPUI, cpal | `cd src/desktop && cargo run --release` | [src/desktop](src/desktop/README.md) |

## Use it in your own project

The protocol library is [`src/core`](src/core): plain ES modules, no dependencies, no build step. It runs in browsers, Node, Deno and Bun.

```js
import { Sender, AudioReceiver, preparePayload, SPEEDS } from './src/core/transfer.js';

// sender: 48 kHz mono samples, one frame (2 s) at a time, forever
const tx = new Sender(await preparePayload(bytes, 'notes.txt'), { ...SPEEDS.fast, style: 'genie' });
const chunk = tx.nextChunk(); // Float32Array, play them back to back

// receiver: feed 48 kHz microphone samples in any block size
const rx = new AudioReceiver();
await rx.push(samples);
const file = rx.result(); // { name, bytes } once, when the file is complete and checked
```

Rules for every integration (protocol §11–§12): keep the receiver's limits, never use the received name as a path, and treat the content as coming from an unknown source.

## Repository

```
docs/PROTOCOL.md                 protocol specification
src/core/                        JavaScript reference implementation
  phy.js                           OFDM frames: modulation, demodulation, timing and clock tracking
  listen.js                        detection (Schmidl–Cox + matched filter), flywheel, resampling
  codec.js, conv.js, rs.js         frame layout, convolutional code + Viterbi, Reed–Solomon
  music.js                         the sounds of the carriers (signal, genie, chimes)
  packet.js, fountain.js, transfer.js   packets, descriptor, fountain code, sender and receiver
src/rust/                        Rust implementation (zero dependencies), bit-exact with src/core
src/app/                         the native apps' shared core (state machine, audio runtime, uniffi)
src/ios/ src/android/ src/desktop/   the native shells (SwiftUI, Jetpack Compose, GPUI)
src/website/                     the web app (SvelteKit, Cloudflare): home, send, receive, en + zh
test/                            vectors, transfer and PHY tests, acoustic channel simulator,
                                 over-the-air tests (macOS), impulse-response measurement
```

## Tests

```sh
npm test                 # vectors, Reed–Solomon and fountain code, transfers, PHY, JS <-> Rust through the channel simulator
node test/phy-sim.js     # every modulation through every simulated channel (rooms, noise, clock offset, bursts)
node test/thresholds.js  # the SNR each speed needs
node test/air.js 8       # over the air on a Mac: its speaker to its microphone (builds test/tools/record.swift)
node test/air-file.js fast 20000 bin   # a whole file over the air
cd src/website && bun run test:e2e     # the receiver in Chromium with a fake microphone
```

## Licence

MIT. The packet, descriptor and fountain code layers come from [Lumen Code](https://lumencode.link), the screen-to-camera protocol by the same authors.
