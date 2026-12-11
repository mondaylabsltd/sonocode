# SonoCode for Android

A Jetpack Compose shell over the [shared Rust core](../app/README.md), following the shell contract in [`src/app/SHELLS.md`](../app/SHELLS.md). It draws the core's view model, performs the operations the core asks for, and runs the two audio paths: the speaker (what the core plays) and the microphone (what the core listens to). Everything else (what to show, when to play or listen, every string) is decided in Rust and is the same on iOS and the desktop.

## Requirements

- JDK 17 or later (Android Studio's bundled JBR works: `JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"`), Android SDK 36 with an NDK
- Rust with the Android targets and [cargo-ndk](https://github.com/bbqsrc/cargo-ndk):
  ```sh
  rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
  cargo install cargo-ndk
  ```
- A device with Android 10 (API 29) or later

Gradle builds the Rust core: the `cargoBuild` task runs `scripts/build-core.sh` (crate `sono-ffi` in `src/app` → `libsono_ffi.so` for each ABI, and the uniffi Kotlin bindings, package `uniffi.sono_ffi`) and is up to date when nothing under `src/app` or `src/rust` has changed. Pass `-PsonoSkipRust` to skip it when only Kotlin changed.

## Build and run

```sh
./gradlew :app:installDebug      # debug build
./gradlew :app:assembleBench     # release code + test hooks: what to measure performance with
./gradlew :app:assembleRelease   # release
```

The application id is `ltd.mondaylabs.sonocode`; the Kotlin packages are `com.shelchin.sonocode…`.

| Build type | Use |
|---|---|
| `debug` | Development. The build is debuggable, so ART interprets much of the UI and checks every JNI call; the interface and every call into Rust run several times slower than in release. Do not judge performance with it. |
| `bench` | The same R8 code and resource optimization as release, profileable with simpleperf, with the test hooks below. |
| `release` | R8 code shrinking, optimization and obfuscation, with resource shrinking. Signed with the upload key configured in the git-ignored `keystore.properties`; unsigned when no release key is configured. |

Release and bench use AGP's optimization DSL. JNA and the generated UniFFI JNI, structure and callback boundaries have explicit rules in `app/src/main/keepRules/jna.keep`; avoid blanket application-wide keep rules. The AAB includes the R8 metadata and deobfuscation mapping automatically. Preserve `app/build/outputs/mapping/release/` alongside each distributed build.

## Layout

```
app/src/main/java/com/shelchin/sonocode/
  MainActivity.kt          window, microphone permission, pickers, "Send with SonoCode" share target
  core/AppModel.kt         the shell side of the core: events in, view model and operations out
  core/Wire.kt             view model types (kotlinx.serialization), events
  platform/Audio.kt        Speaker (AudioTrack) and Microphone (AudioRecord)
  platform/Platform.kt     haptics, screen kept on, files (load, save, share, open)
  ui/                      Home, Send, Receive, Done (reader), the spectrum stage, theme, icons
  DebugScript.kt           test hooks (debug and bench builds)
scripts/build-core.sh      Rust core → jniLibs + generated Kotlin bindings (uniffi, via JNA)
scripts/release-apk.sh     the signed APK of a release, attached to its GitHub release
```

## What the shell does

- **Speaker** (`speaker_start` / `speaker_stop`). A streaming `AudioTrack`: float PCM, mono, at the output's native rate (`AudioManager.PROPERTY_OUTPUT_SAMPLE_RATE`), `USAGE_MEDIA` / `CONTENT_TYPE_MUSIC` (the media path and its volume, not a call path). One thread at urgent-audio priority pulls 1024-frame blocks from `core.audioOut(frames, rate)` and writes them blocking; the buffer holds four blocks. The core returns silence while paused, so pausing needs nothing here.
- **Microphone** (`mic_start` / `mic_stop`). Asks for `RECORD_AUDIO` first (refused: answers `{"type":"mic","ok":false,"error":"denied"}`, and the receive screen offers Open Settings). The source is `UNPROCESSED` when `AudioManager.PROPERTY_SUPPORT_AUDIO_SOURCE_UNPROCESSED` says so, else `VOICE_RECOGNITION`, both without echo cancellation, noise suppression or automatic gain (vendor effects attached to the session are switched off as well). Float PCM where the device gives it, else 16-bit converted; mono; 48 kHz, else 44.1 kHz. A reader thread passes 1024-sample blocks to `core.audioIn(samples, rate)`. No microphone or one held by another app: `unavailable`; anything else: `failed` with the message.
- **Spectrum.** The send and receive screens poll `core.spectrum()` (32 bars, 1–8 kHz) about 30 times a second and draw the bars; only the canvas redraws.
- **Files.** A file over the core's 32 MiB limit is refused before it is read; the shell reports it through `load_failed` in the core's words. Received images are saved to Pictures/SonoCode, everything else through the system's save dialog.
- **Prefs** live in SharedPreferences (`sono`, key `prefs`) as the JSON string the core gives.

The app keeps playing or listening while the screen is on and the app is in front (`keep_awake` holds the screen on). It does not run a foreground service, so Android may cut the microphone when the app goes to the background.

## Device tests without touching the phone

Debug and bench builds run a script passed as an intent extra. Each command is logged (tag `sono-script`):

```sh
adb shell am start -n ltd.mondaylabs.sonocode/com.shelchin.sonocode.MainActivity \
  --es sono.script "'nav:send;tab:text;text:Hello;sendtext'"
```

| Command | Effect |
|---|---|
| `nav:<home\|send\|receive>`, `lang`, `tab:<file\|text>`, `text:<message>`, `sendtext`, `demo:<bytes>[:<name>]`, `json`, `image`, `play`, `close`, `speed:<robust\|normal\|fast>`, `volume:<0..1>`, `listen`, `stop`, `again`, `event:<json>` | drive the app as a person would |
| `capture:<seconds>` | stops the speaker and pulls that much of the sender's sound from the core into memory (nothing is played) |
| `loopback` | starts listening with the captured sound in place of the microphone (fed at twice real time): a whole transfer, received and shown, with no sound at all |
| `wait:<seconds>`, `dump` (view model to `files/view.json`), `watch:<seconds>` (the receiver's numbers each second, tag `sono-watch`) | timing and inspection |

A script also runs in an app that is already open (the activity is `singleTask`). A silent end-to-end test:

```sh
adb shell am start -n ltd.mondaylabs.sonocode/com.shelchin.sonocode.MainActivity \
  --es sono.script "'nav:send;image;wait:2;capture:30;nav:receive;loopback'"
```

Start emulators with `-no-audio` when nothing may be heard. To profile, install the bench build and record with simpleperf. The library in `src/app/target/aarch64-linux-android/release/` keeps the symbols that the APK strips:

```sh
adb shell simpleperf record --app ltd.mondaylabs.sonocode --duration 5 -o /data/local/tmp/perf.data
adb shell simpleperf report -i /data/local/tmp/perf.data --sort comm,symbol
```
