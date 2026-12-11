# SonoCode app core — contract for the platform shells

The iOS (SwiftUI), Android (Jetpack Compose) and desktop (GPUI) apps are thin shells around one Rust core (`src/app/core`, bound for Swift and Kotlin by `src/app/ffi` with uniffi; the desktop links the core crate directly). The core decides everything and produces every string that changes with state; a shell draws the view model, performs the operations the core asks for, and runs the two audio paths.

## Surface

| Call | What |
|---|---|
| `SonoCore(listener)` | creates the core; `listener.on_update(json)` receives every update, on any thread |
| `dispatch(event_json)` | an event (below) |
| `resolve(id, output_json)` | the answer to a request whose `id` is not 0 |
| `view()` | the current view model, JSON |
| `load_file(name, bytes)` / `load_failed(message)` | a file the person chose (picker, drop, share) |
| `audio_out(frames, rate) -> [f32]` | **the speaker's callback**: `frames` mono samples for an output running at `rate` Hz. Never blocks; returns silence when nothing plays. Call it from the audio thread. |
| `audio_in(samples, rate)` | **the microphone's samples**, mono, at `rate` Hz, any block size, any thread |
| `spectrum() -> [f32]` | 32 bars (0..1), 1–8 kHz, of what plays (send screen) or what the microphone hears (receive screen). Poll it ~30 times a second for the visual. |
| `received_name()`, `received_bytes()` | the received file |
| `copy_text(pretty)` | the received text (formatted JSON when `pretty`) |
| `reader(pretty)` | typed content for the reader: `text`, `lines` (classed JSON spans), `links` (UTF-16 ranges), `truncated` |
| `sono_labels(lang)` | all static labels of "zh" or "en" as a JSON object (keys in `core/src/i18n.rs`) |
| `sono_build()` | "0.1.0 · 1a2b3c4 · 2026-12-11" |

## Updates

```json
{ "view": { … }, "requests": [ { "id": 0, "op": { "type": "keep_awake", "on": true } }, { "id": 7, "op": { "type": "mic_start" } } ] }
```

Apply the view (skip one whose `rev` is lower than the one shown), then perform every request. `id == 0`: a notification. Otherwise answer with `resolve(id, …)`.

### Operations (`op.type`) and answers

| Op | Do | Answer |
|---|---|---|
| `load_prefs` | read the stored JSON string | `{"type":"prefs","json":"…"}` or `{"type":"prefs"}` |
| `save_prefs {json}` | store it | — |
| `keep_awake {on}` | keep the screen on / let it sleep | — |
| `haptic {kind}` | `light`, `medium`, `selection`, `success`, `warning`, `error` (phones; desktop ignores) | — |
| `speaker_start` | start an audio output stream (mono or stereo with the same sample in both channels) whose callback fills its buffer from `audio_out(frames, outputRate)`. Media/playback path, not a voice-call path. iOS: play even with the ring switch on silent (`.playback` category). | — |
| `speaker_stop` | stop it | — |
| `mic_start` | open the microphone with **no echo cancellation, no noise suppression, no automatic gain** (iOS: `AVAudioSession` mode `.measurement`; Android: `AudioSource.UNPROCESSED` when `AudioManager.PROPERTY_SUPPORT_AUDIO_SOURCE_UNPROCESSED` is true, else `VOICE_RECOGNITION`; desktop: the default input device), and push its samples with `audio_in(samples, rate)` | `{"type":"mic","ok":true}` or `{"type":"mic","ok":false,"error":"denied"|"unavailable"|"failed","message":"…"}` |
| `mic_stop` | close it | — |
| `pick_file` | a document picker; the chosen file goes to `load_file` | `{"type":"finished","ok":true}` / `{"type":"finished","ok":false,"cancelled":true}` |
| `pick_media` | the photo library picker (phones); like `pick_file` | same |
| `save_file {name, mime}` / `share_file {…}` / `open_file {…}` | with `received_bytes()` | same |
| `copy_text {pretty}` | put `copy_text(pretty)` on the clipboard | — |
| `open_url {url}` | open it | — |
| `open_settings` | the app's page in the system settings | — |

## Events (`type`, fields camelCase)

`start {locale, platform}` (platform: `ios`, `android`, `desktop`) · `navigate {screen}` (`home`, `send`, `receive`) · `toggle_lang` · `app_active {active}` · `source_tab {tab}` (`file`, `text`) · `text_changed {text}` · `pick_file` · `pick_media` · `send_text` · `set_speed {value}` (`robust`, `normal`, `fast`, `fastest`, `max`) · `set_style {value}` (`signal`, `genie`, `chimes`, `plain`) · `set_volume {value}` (0.05–1) · `toggle_play` · `close_send` · `start_listening` · `stop_listening` · `receive_another` · `copy` · `open_link` · `save` · `share` · `open_file` · `open_settings` · `set_json_view {pretty}` · `toggle_wrap` · `set_font {delta}`

Dispatch `start` once at launch, then `navigate` as the person moves. Going back from Send or Receive to Home is `navigate {screen:"home"}`: the core stops the speaker / microphone itself.

## View model

```text
rev, screen ("home"|"send"|"receive"), lang ("zh"|"en"), platform, build
send: {
  phase: "pick" | "preparing" | "ready",
  tab: "file" | "text", textInfo, canSendText,
  label (file name, or "Message: …"), isText, sizeText, payloadText, estimateText, playedText,
  playing, speed, style, volume (0.05–1), volumeText ("90%"),
  speeds: [{ id, label, rateText }] (five), error?
}
recv: {
  phase: "start" | "listening" | "done",
  micError?: "denied"|"unavailable"|"failed", micErrorText?, micMessage?,
  heard, statusText ("Listening…" / "Signal found"), waiting (show the "No signal yet" hint),
  qualityText, senderText, rateText, levelText, clockText?,
  progress?: { name, text ("1.2 KB / 4.0 KB received"), fraction 0..1, etaText },
  advice?: { warn, text }, checksum (show the "check failed, receiving again" line), refused?
}
done?: { name, sizeText, kind ("message"|"json"|"text"|"image"|"file"), mime, link?, chars?, lines?,
         timeText ("Received in 4s"), pretty, wrap, font (-4..8), copied }
```

Static labels (titles, buttons, hints) come from `sono_labels`: `sendTitle`, `tabFile`, `tabText`, `dropTitle`, `dropDesc`, `choose`, `chooseMedia`, `textPh`, `sendText`, `speed`, `sound`, `styleSignal`, `styleGenie`, `styleChimes`, `stylePlain`, `styleTip`, `volume`, `preparing`, `playing`, `paused`, `play`, `pause`, `close`, `onAir`, `onePass`, `played`, `sendTip`, `silentTip`, `recvTitle`, `recvStartTitle`, `recvStartDesc`, `recvStart`, `recvStop`, `waiting`, `quality`, `senderSpeed`, `rateNow`, `level`, `clock`, `openSettings`, `tryAgain`, `checksum`, `copy`, `copied`, `save`, `share`, `open`, `openLink`, `again`, `vPretty`, `vRaw`, `wrap`, `smaller`, `larger`, `lines`, `truncated`, `heroTitle`, `heroSub`, `heroNote`, `send`, `receive`, `home`, `language`, `version`, `privacy`, `terms`.

## Screens (the website's design: <https://sonocode.link>, `src/website`)

Dark theme: background `#08090d`, panels `#11141c` / `#161a24`, lines `rgba(255,255,255,0.08)`, text `#eaedf3`, muted `#8c94a6`, faint `#5c6476`, accent `#7c9cff`, accent 2 `#5ee6c3`, warning `#ffb86b`, error `#ff6b7d`; rounded corners 18 / 11; primary buttons a gradient `#7c9cff → #9b7cff` with dark text. The mark: three rounded vertical bars (teal, blue, teal; heights 8/15/11 of 30) in a rounded square.

- **Home**: the mark and "SonoCode", the hero title and text, two large buttons Send / Receive, a language switch, the version.
- **Send**: phase `pick` — tabs File / Text; File: a large "choose" area (and "Choose from Photos" on phones); Text: a text box and "Play message". Phase `preparing`: a spinner. Phase `ready`: a stage with the live spectrum bars (gradient teal→blue, rounded, centred vertically), the label and a "Playing / Paused" pill; three stats (On the air, Arrives in about, Played); Pause/Play and Stop buttons. Always below: Speed (five choices with their rates), Sound (Signal / Genie / Chimes / Plain + the tip), Volume (slider), the send tip (and the silent-switch tip on iPhone).
- **Receive**: phase `start` — a panel with the title, the text and "Start listening" (or the microphone error, "Open Settings" and "Try again"). Phase `listening` — the stage with the microphone's spectrum bars (teal when `heard`, grey otherwise) and the status pill; the progress (name, text, bar, ETA) or the waiting hint; four stats (Signal, Sender speed, Rate, Level); the advice box (warning colour when `warn`); the checksum line; Stop and the clock offset.
- **Done** (`done` present): "Received in …" and the size; the content: a text reader (`reader(pretty)`, links tappable, JSON highlighted with the view's pretty/wrap/font), an image preview, or a file card; Copy (text), Open link (when `link`), Save, Share (phones), Open, Receive another.
