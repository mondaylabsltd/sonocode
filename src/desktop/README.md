# SonoCode for the desktop

A [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui) shell over the [shared Rust core](../app/core) (crate `sono-app`). The core makes all decisions and produces every string that changes with state; this crate lays out its view model, forwards input, performs the operations the core asks for (files, clipboard, keeping the computer awake) and runs the two audio paths. It calls the core's runtime directly, with no FFI and no JSON. The contract it follows is [`src/app/SHELLS.md`](../app/SHELLS.md); the look is the website's (`src/website`).

Sound goes through [cpal](https://github.com/RustAudio/cpal): CoreAudio on macOS, WASAPI on Windows, ALSA on Linux.

- **Speaker**: an output stream on the default output device (f32 when the device takes it, else its own format, converted) whose callback fills each buffer from `Runtime::audio_out(frames, rate)`, the same sample in every channel. It runs from `speaker_start` to `speaker_stop`.
- **Microphone**: an input stream on the default input device, mixed to mono and handed to `Runtime::audio_in(samples, rate)`. The answer to `mic_start` is `unavailable` without an input device, `denied` when macOS refuses (read with `AVCaptureDevice authorizationStatusForMediaType:`; when macOS has not asked yet, the answer waits for the person's choice), or `failed` with cpal's message.

Built on macOS (Apple silicon), where the screens and a whole transfer through the core (the `loopback` script below) are checked; the real speaker and microphone paths have not been exercised yet. Windows and Linux use the system title bar and Ctrl shortcuts (Ctrl+Q, F11 for full screen); they compile from the same code but have not been tried on real machines.

## Build and run

```sh
cargo build --release      # first build fetches and compiles GPUI from the Zed repository (several minutes)
./target/release/sonocode
```

The GPUI revision is pinned in `Cargo.lock`. Started from a terminal, macOS asks for microphone access for the terminal app the first time the receiver listens.

Keys: Space pauses and plays on the send screen, Esc goes back home, ⌘↵ (Ctrl+Enter) plays the typed message. A file dropped on the window (anywhere but on the receive screen) is sent.

## Development without sound

```sh
./target/release/sonocode --mute      # the speaker plays nothing: a thread pulls the samples in real time
                                      # and throws them away (the send screen's bars still move)
./target/release/sonocode --no-mic    # the microphone is never opened; the receiver is told it works
```

The same as environment variables: `SONO_MUTE=1`, `SONO_NO_MIC=1`.

`--script "<cmds>"` (or `SONO_SCRIPT`) drives the app, commands separated by `;`: `nav:<home|send|receive>`, `lang`, `tab:<file|text>`, `text:<s>`, `sendtext`, `json`, `file:<path>`, `demo:<bytes>`, `play`, `close`, `speed:<robust|normal|fast|fastest|max>`, `style:<signal|genie|chimes|plain>`, `volume:<0.05..1>`, `listen`, `stop`, `again`, `pretty:<0|1>`, `wrap`, `font:<±n>`, `size:<w>x<h>`, `wait:<s>`, `diag` (prints the state), `quit`, and `loopback:<text>`, `loopback-json`, `loopback-file:<path>`: a second, private core sends the content and its samples go straight into this one's receiver, so a whole transfer runs with no speaker and no microphone. `SONO_WINDOW_AT="x,y"` places the window.

```sh
./target/release/sonocode --mute --script "nav:send;tab:text;text:Hello;sendtext"
./target/release/sonocode --no-mic --script "nav:receive;listen;loopback-json;diag"
```

## Releases

Pushing a `release/vX.Y.Z` branch makes a release ([`.github/workflows/release.yml`](../../.github/workflows/release.yml)):

```sh
git switch -c release/v0.1.1 main      # bump version in Cargo.toml, cargo update -p sonocode-desktop, commit
git push origin release/v0.1.1
```

The macOS build is signed on the maintainer's Mac, so no signing key is stored on GitHub:

```sh
git fetch --tags && git checkout v0.1.1
scripts/release-macos-local.sh v0.1.1 --upload   # Developer ID signature, notarization, three .dmg images
```

`scripts/build-macos-app.sh` can also be run by itself to make `SonoCode.app` and its disk image: ad-hoc signed for local use, or signed and notarized when `SONO_SIGN_IDENTITY` and `SONO_NOTARY_PROFILE` are set. The bundle (`packaging/macos/`) carries `NSMicrophoneUsageDescription` and the `com.apple.security.device.audio-input` entitlement for the hardened runtime; without them a notarized build gets no microphone at all. The icon comes from `scripts/icon.py` (no dependencies): three rounded sound bars on a dark rounded square, like the website's favicon.

## Layout

```
src/main.rs        window, menus, icons, development flags
src/app.rs         Root view: applies the core's updates, performs its operations, the top bar,
                   the spectrum timer (~30 fps while a stage shows)
src/audio.rs       speaker and microphone (cpal), the macOS microphone permission
src/home.rs, send.rs, recv.rs   the screens (recv.rs holds the result and its reader)
src/theme.rs       colours, buttons, segmented controls, the stage with its bars, the slider
src/text_area.rs   multi-line input with input methods (Chinese, Japanese)
src/platform.rs    preferences, file locations, keeping the computer awake, settings pages
src/script.rs      test hooks (--script)
packaging/         macOS bundle template and entitlements, Linux desktop entry, release notes
scripts/           build-macos-app.sh, release-macos-local.sh, icon.py
```
