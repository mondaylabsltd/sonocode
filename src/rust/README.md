# sonocode (Rust)

The Rust implementation of SonoCode v1: file transfer from a loudspeaker to a microphone. Zero dependencies. It is bit-exact with the JavaScript reference (`src/core`) on the conformance vectors, and the two interoperate in both directions through the channel simulator (`node test/test-rust.js`).

```toml
[dependencies]
sonocode = { git = "https://github.com/mondaylabsltd/sonocode" }
```

```rust
use sono::transfer::{prepare, AudioReceiver, Finish, Sender, Style, SPEEDS};

// sender: 48 kHz mono samples, one 2-second frame at a time, forever
let (_, modulation, rate) = SPEEDS[2]; // "fast"
let mut tx = Sender::new(&prepare(&bytes, "notes.txt", true), modulation, rate, Style::Genie, 0x1234).unwrap();
let chunk: Vec<f32> = tx.next_chunk(); // play the chunks back to back

// receiver: 48 kHz microphone samples, any block size
let mut rx = AudioReceiver::new();
rx.push(&samples);
if let Some(Finish::File { name, bytes }) = rx.result() { /* checked against its CRC-32 */ }
```

| Module | What |
|---|---|
| `phy` | OFDM frames: modulation, demodulation, timing and clock-offset tracking (§4–§6) |
| `listen` | detection (Schmidl–Cox + matched filter), flywheel, clock-offset resampling (§11.6) |
| `codec`, `conv`, `rs` | frame layout, convolutional code + soft Viterbi, Reed–Solomon (§7) |
| `music` | the musical themes of the carriers (§6.5) |
| `packet`, `fountain`, `transfer`, `deflate` | packets and descriptor, fountain code, sender and receiver state machine (§8–§11) |

```sh
cargo test --release       # vectors (test/vectors/sonocode-vectors.json), round trips at every speed and style
```

The specification is [docs/PROTOCOL.md](../../docs/PROTOCOL.md). The native apps use this crate through the app core in [`src/app`](../app).
