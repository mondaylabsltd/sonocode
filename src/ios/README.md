# SonoCode for iOS

A SwiftUI shell over the [shared Rust core](../app/SHELLS.md). One iPhone plays a file as sound through its loudspeaker; another listens with its microphone and rebuilds it. The shell shows the core's view model, performs the operations the core asks for (speaker, microphone, pickers, save / share, haptics) and runs the two audio paths. Everything else (what to show, every string, the sound itself: standard ggwave messages) is decided in Rust and is the same on Android and the desktop. The contract between the core and the shells is [`src/app/SHELLS.md`](../app/SHELLS.md).

## Requirements

- A current Xcode (tested with Xcode 26.3), iOS 17 or later, an arm64 device or simulator
- [XcodeGen](https://github.com/yonaskolb/XcodeGen) (`brew install xcodegen`): the Xcode project is generated from `project.yml` and not committed
- Rust with the iOS targets: `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`

Bundle id `ltd.mondaylabs.sonocode`. Signing uses the team set in `project.yml` (`DEVELOPMENT_TEAM`); change it to yours.

## Build and run

```sh
scripts/build-core.sh       # Rust core (src/app, crate sono-ffi) → SonoCoreKit (xcframework + Swift bindings);
                            # after any change in src/app or src/rust. SONO_IOS_SIM_ONLY=1: simulator slice only
scripts/run.sh              # core, project, build, install and launch on the first connected iPhone
SONO_SKIP_CORE=1 SONO_DEVICE=<udid> scripts/run.sh    # reuse the last core build, pick a device
scripts/sim.sh              # build, install and launch on the booted simulator (muted, simulated microphone)
```

Or run `scripts/build-core.sh` and `xcodegen generate`, then open `Sono.xcodeproj`. Xcode does not rebuild the Rust core, so run `build-core.sh` again after changing it.

## Layout

```
project.yml                  XcodeGen project (bundle id, team, Info.plist keys)
SonoCoreKit/                 Swift package around the Rust core (Artifacts/ and sono_ffi.swift are build output)
Sono/App/                    SonoApp, AppModel (the shell side of the core), Wire (view model and events),
                             Audio (speaker and microphone), Platform (haptics, files), DebugScript
Sono/Home/                   home screen
Sono/Send/                   SendScreen (choose, the spectrum stage, speed, sound, volume)
Sono/Receive/                ReceiveScreen (start, listening dashboard), DoneScreen (reader, image, file card)
Sono/Design/                 Theme: the website's colours (src/website/src/app.css), buttons, pills, the live bars
scripts/                     build-core.sh, run.sh, sim.sh
```

## What the shell does

- **Speaker** (`speaker_start` / `speaker_stop`). `AVAudioSession` category `.playback` (it plays with the ring switch on silent; the media path, never the earpiece), an `AVAudioEngine` with an `AVAudioSourceNode` at the output's own sample rate. The render block calls `core.audioOut(frames:rate:)` on the audio thread and copies the mono samples to every channel; the core resamples from 48 kHz and never blocks.
- **Microphone** (`mic_start` / `mic_stop`). `AVAudioApplication.requestRecordPermission`, then category `.record` with mode `.measurement` (no echo cancellation, noise suppression or automatic gain), an input-node tap in the hardware's format whose first channel goes to `core.audioIn(samples:rate:)` on the tap's own thread. The answer is `{"type":"mic","ok":true}` or `ok:false` with `denied`, `unavailable` or `failed`; the receive screen then offers Open Settings / Try again.
- **Interruptions.** After an interruption ends, a route change, a media-services reset or an engine configuration change (headphones, a new sample rate), whatever is needed and stopped is built again. Engines are built and torn down on one serial queue.
- **Background.** `UIBackgroundModes: audio`: a transfer keeps playing or listening when the app leaves the screen. While sending or listening, the screen stays on.
- **Screens.** Home, Send, Receive and the result follow the website (dark theme, the gradient buttons, the stage with the live spectrum polled from `core.spectrum()` about 30 times a second). Text comes from the view model and `sonoLabels(lang:)` (English and Chinese); fonts follow Dynamic Type.
- **Files.** Files opened with SonoCode from another app are sent right away. The received file opens in the reader (links tappable, JSON highlighted, formatted / raw, wrap, text size), an image preview with pinch to zoom, or a file card; Save (photos for images, Files otherwise), Share, Quick Look.

## Tests without sound

Other things on the same Mac (or in the same room) may be using the speakers and the microphone, so debug builds can run the whole app silently:

- `SONO_MUTE=1`: the speaker path runs (the core's samples are pulled, the spectrum moves) but the output is silence.
- `SONO_FAKE_MIC=1`: the microphone is never opened; `mic_start` succeeds and the receiver is fed faint noise, or the sound of a second core (`loop`).
- `SONO_SCRIPT`: a script of commands run after launch. `scripts/sim.sh "<script>"` sets all three (mute and fake microphone on unless `SONO_MUTE=0` / `SONO_FAKE_MIC=0`).

```sh
scripts/sim.sh "nav:send;tab:text;text:hello;sendtext"         # a message playing (silently)
scripts/sim.sh "nav:receive;loop:Hello https://sonocode.link;listen"   # a full digital loopback: sender core → receiver
scripts/sim.sh "nav:receive;loopfile:8000;listen"              # an 8000-byte file through the loopback
scripts/sim.sh "lang"                                          # switch the language (it is kept)
```

Commands: `nav`, `lang`, `tab`, `text`, `sendtext`, `demo:<bytes>`, `file:<name>:<bytes>`, `json`, `image`, `play`, `close`, `speed`, `volume`, `listen`, `stop`, `again`, `loop:<text>`, `loopjson`, `loopfile:<bytes>`, `loopimage`, `wait:<s>`, `snap:<name>` (screenshot to Documents), `dump`, `keep` (the received file to Documents), `event:<json>`. On a phone, `scripts/run.sh "<script>"` sets `SONO_SCRIPT` only: sound and microphone are real there.
