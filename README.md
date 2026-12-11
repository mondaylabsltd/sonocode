# SonoCode

Send messages and files with sound. The sender plays them through a loudspeaker; the receiver listens with a microphone and rebuilds them, byte for byte. No network, no pairing, no return channel: the receiver can start at any moment and loses nothing when it misses a sound.

Every sound is a standard [ggwave](https://github.com/ggerganov/ggwave) message. ggwave, by Georgi Gerganov (MIT licence), is the physical layer: SonoCode adds a packet and fountain-code layer on top of it for files.

[中文说明](README.zh-CN.md) · [Protocol](docs/PROTOCOL.md) · [Test vectors](test/vectors/sonocode-vectors.json) · <https://sonocode.link>

## What it sounds like

ggwave's sound: short runs of pure tones, six at a time, between 1.9 and 6.3 kHz, with no noise underneath. Each message opens and closes with a marker of 16 tones (a third of a second each), and the sender leaves 0.1 s of silence between messages. The three speeds use the same tones; they differ only in how long each group of tones lasts (192, 128 or 64 ms).

Samples are in [`samples/`](samples): `robust.mp3`, `normal.mp3` and `fast.mp3`, 10 seconds of a file transfer at each speed, made by the real encoder (`node test/tools/samples.js`).

## Messages and files

- **A short text** (up to 140 bytes of UTF-8) goes as one plain ggwave message, repeated until you stop. It is exactly what any ggwave app sends, so other ggwave apps receive it, and SonoCode receives texts sent by them. At Fast a 30-byte text takes about 1.7 s.
- **A file, or a longer text**, goes as fountain-coded packets of 128 bytes, one per ggwave message (136 bytes with its header, CRC and the mark byte 0xF5). Every message carries new data: a missed message costs nothing, and the receiver can start at any time. Files up to 32 MB, but sound is slow: SonoCode is best for messages, links, passwords and small files.

## Speeds

| Speed | ggwave protocol | File rate | A 30-byte text | Good for |
|---|---|---|---|---|
| Robust | Normal | 9.65 B/s | 3.7 s | noisy rooms, or a metre or more away |
| Normal | Fast | 14.06 B/s | 2.7 s | most rooms |
| Fast (default) | Fastest | 25.9 B/s | 1.7 s | devices close together |

The file rate counts the 128 payload bytes of each packet message; the file descriptor takes one message in nine. A 600-byte file at Fast takes six messages, about 30 seconds. The receiver understands all three speeds, and the sender can change speed in the middle of a transfer without the receiver losing progress.

## How it works

1. A short text that fits in one ggwave message is sent as it is.
2. Anything else is optionally DEFLATE-compressed and cut into 128-byte source symbols. A Raptor-style fountain code makes an endless stream of new packets from them, so any packets rebuild the file (about K + 2 of them for K symbols).
3. Each packet (transfer ID, block and symbol numbers, 128 bytes, CRC-16) follows the byte 0xF5, which never occurs in UTF-8, so a receiver tells packets from texts by the first byte. The file descriptor (name, size, CRC-32) goes the same way, in the first message and every ninth.
4. ggwave turns each message into sound: a start marker, the length and the bytes with Reed–Solomon parity, sent three bytes at a time as six tones, and an end marker. Everything runs at 48 kHz; the platforms convert other rates themselves.
5. The receiver decodes the ggwave messages, shows plain texts, feeds packets to the fountain decoder, and delivers the file once it passes its CRC-32 check.

The [protocol specification](docs/PROTOCOL.md) gives every detail and the measured results.

## Try it

Online: <https://sonocode.link>. Open **Send** on one device and **Receive** on another. To run the web app yourself (SvelteKit, in [`src/website`](src/website/README.md)):

```sh
cd src/website && bun install
bun run dev            # http://localhost:5173 (the microphone works on localhost)
bun run dev:https      # https://<lan-ip>:5173 for phones (self-signed certificate)
bun run build          # prerendered pages and a Cloudflare Worker
```

## Native apps

The iPhone, Android and desktop (macOS, Windows, Linux) apps share one Rust core ([`src/app`](src/app), on the [Rust implementation](src/rust) of the protocol); each platform shell only draws the screens and runs the speaker and the microphone ([contract](src/app/SHELLS.md)). The Rust crate compiles ggwave's C++ ([`third_party/ggwave`](third_party/ggwave)) with `cc`, so the apps link a C++ standard library: libc++ on iOS (declared in [`src/ios/SonoCoreKit/Package.swift`](src/ios/SonoCoreKit/Package.swift)), the NDK's static libc++ on Android.

| App | Shell | Build and run | Guide |
|---|---|---|---|
| iOS 17+ | SwiftUI, AVAudioEngine | `src/ios/scripts/run.sh` (device), `src/ios/scripts/sim.sh` (simulator) | [src/ios](src/ios/README.md) |
| Android 10+ | Jetpack Compose, AudioTrack / AudioRecord | `cd src/android && ./gradlew :app:installDebug` | [src/android](src/android/README.md) |
| macOS, Windows, Linux | GPUI, cpal | `cd src/desktop && cargo run --release` | [src/desktop](src/desktop/README.md) |

## Use it in your own project

The protocol library is [`src/core`](src/core): plain ES modules, no build step. Its one dependency, ggwave's official WebAssembly build, is vendored in [`src/core/vendor/ggwave.js`](src/core/vendor/ggwave.js) with the module embedded, so nothing is fetched. It runs in browsers, Node, Deno and Bun.

```js
import { Sender, AudioReceiver, preparePayload, SPEEDS } from './src/core/transfer.js';

// sender: 48 kHz mono samples, one ggwave message (and 0.1 s of silence) at a time, forever.
// With { message: true }, a text of up to 140 bytes goes as one plain ggwave message.
const tx = new Sender(await preparePayload(bytes, 'notes.txt', { message: false }), SPEEDS.fast);
const chunk = tx.nextChunk(); // Float32Array; play the chunks back to back

// receiver: feed 48 kHz microphone samples in any block size
const rx = new AudioReceiver();
await rx.push(samples);
const got = rx.result(); // { name, bytes } once a file is complete and checked;
                         // { name: 'message.txt', bytes, message: true } for a plain text;
                         // { error: 'checksum', name } if a file failed its check
rx.free();               // ggwave keeps a few instances at most: free receivers you are done with
```

`preparePayload` loads ggwave; create a `Sender` after it. Rules for every integration (protocol §9–§10): keep the receiver's limits, never use the received name as a path, and treat the content, plain texts included, as coming from an unknown source.

## Repository

```
docs/PROTOCOL.md                 protocol specification (中文: docs/PROTOCOL.zh-CN.md)
third_party/ggwave/              ggwave by Georgi Gerganov (MIT): the C++ library at commit 060aec7
src/core/                        JavaScript reference implementation
  ggwave.js                        the physical layer: encode one message, stream decoder, 48 kHz
  vendor/ggwave.js                 ggwave's official WebAssembly build (npm ggwave 0.4.0)
  transfer.js                      messages, sender, receiver state machine, AudioReceiver, speeds
  packet.js, fountain.js           packets and file descriptor, fountain code
  inflate.js                       raw DEFLATE decompression with an output limit
  resample.js                      sample-rate conversion for microphones not at 48 kHz
  util.js                          CRC-32, CRC-16, mix32, Rng
src/rust/                        Rust implementation (compiles third_party/ggwave), bit-exact with src/core
src/app/                         the native apps' shared core (state machine, audio runtime, uniffi)
src/ios/ src/android/ src/desktop/   the native shells (SwiftUI, Jetpack Compose, GPUI)
src/website/                     the web app (SvelteKit, Cloudflare): home, send, receive, en + zh
samples/                         robust.mp3, normal.mp3, fast.mp3: a file transfer at each speed
test/                            vectors, fountain and transfer tests, acoustic channel simulator,
                                 JS <-> Rust, over-the-air test (macOS), impulse-response measurement
```

## Tests

```sh
npm test                               # vectors, fountain code, transfers through the channel simulator, JS <-> Rust
node test/air-file.js fast 600         # a 600-byte file over the air on a Mac: its speaker to its microphone
node test/air-file.js fast "Hello"     # a short text over the air, as one plain ggwave message
node test/tools/samples.js             # render samples/*.mp3 (needs ffmpeg)
cd src/rust && cargo test --release    # the Rust implementation against the vectors
cd src/website && bun run test:e2e     # the receiver in Chromium with a fake microphone
```

The over-the-air test builds its recorder from `test/tools/record.swift`.

## Licence

MIT. The physical layer is [ggwave](https://github.com/ggerganov/ggwave) by Georgi Gerganov, MIT licence ([`third_party/ggwave/LICENSE`](third_party/ggwave/LICENSE); its Reed–Solomon code, by Mike Lubinets, carries its own MIT licence). The packet, descriptor and fountain code layers come from [Lumen Code](https://lumencode.link), the screen-to-camera protocol by the same authors.
