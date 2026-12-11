# sonocode (Rust)

The Rust implementation of SonoCode v1: messages and files from a loudspeaker to a microphone, as standard [ggwave](https://github.com/ggerganov/ggwave) messages with a packet and fountain-code layer on top. The library is named `sono`. It is bit-exact with the JavaScript reference (`src/core`) on the conformance vectors, and the two interoperate in both directions through the channel simulator (`node test/test-rust.js`).

No runtime dependencies. At build time it depends on [`cc`](https://crates.io/crates/cc), which compiles ggwave's C++ (by Georgi Gerganov, MIT, vendored in [`third_party/ggwave`](../../third_party/ggwave)) into the crate, so a C++ compiler is needed and whatever links the crate needs a C++ standard library (on Android `build.rs` uses the NDK's static libc++).

```toml
[dependencies]
sonocode = { git = "https://github.com/mondaylabsltd/sonocode" }
```

```rust
use sono::{prepare, prepare_message, AudioReceiver, Finish, Sender, SPEEDS};

// sender: 48 kHz mono samples, one ggwave message (and 0.1 s of silence) at a time, forever
let (_, protocol) = SPEEDS[2]; // ("fast", ggwave Fastest)
let mut tx = Sender::new(&prepare(&bytes, "notes.txt", true), protocol, tid).unwrap(); // tid: a random u16
let chunk: Vec<f32> = tx.next_chunk(); // play the chunks back to back
// a text of up to 140 bytes of UTF-8 as one plain ggwave message, readable by any ggwave app:
let mut msg = Sender::new(&prepare_message("Hello".as_bytes(), "message.txt"), protocol, tid).unwrap();

// receiver: 48 kHz microphone samples, any block size
let mut rx = AudioReceiver::new();
rx.push(&samples);
match rx.result() {
    Some(Finish::File { name, bytes }) => { /* checked against its CRC-32 */ }
    Some(Finish::Message { bytes }) => { /* a plain text, valid UTF-8 */ }
    Some(Finish::ChecksumError) => { /* a file failed its check; it is being received again */ }
    None => {}
}
```

| Item | What |
|---|---|
| `prepare(file, name, compress)` | payload (DEFLATE when it helps) and file descriptor |
| `prepare_message(text, name)` | a plain message when the text is 1–140 bytes of UTF-8, else as `prepare` |
| `Sender::new(&prepared, protocol, tid)` | `next_chunk()`: the next message as samples; `next_payload()`: its bytes; `set_speed`, `estimate`, `bytes_per_second` |
| `AudioReceiver::new()` / `with_limits` | `push(samples)`, `result()`, `progress()`, `stats()` (messages, packets, plain texts, level) |
| `SPEEDS` | `("robust", 0)`, `("normal", 1)`, `("fast", 2)`: the ggwave protocols Normal, Fast, Fastest |
| `payload_rate(protocol)` | file bytes per second: 9.65, 14.06, 25.9 |
| `Receiver` | the transfer state machine alone, packets in (§9.2) |

ggwave keeps at most 4 instances in the process; each `AudioReceiver` holds one (encoding shares another). A receiver made when none is free hears nothing: drop the ones you no longer need.

| Module | What |
|---|---|
| `ggwave` | the physical layer: ggwave's C API, encode one message, stream decoder, 48 kHz (§4) |
| `transfer` | messages, sender, receiver state machine, `AudioReceiver`, speeds (§5, §8, §9) |
| `packet`, `fountain` | packets and file descriptor, fountain code (§6, §7) |
| `deflate` | raw DEFLATE: compressor and inflater with an output limit |
| `resample`, `fft` | sample-rate conversion and an FFT, for the platforms' audio paths |
| `util` | CRC-32, CRC-16, mix32, Rng (Appendix A) |

```sh
cargo test --release       # vectors (test/vectors/sonocode-vectors.json) and a sound round trip
```

The specification is [docs/PROTOCOL.md](../../docs/PROTOCOL.md). The native apps use this crate through the app core in [`src/app`](../app).
