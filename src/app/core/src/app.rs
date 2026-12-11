//! The SonoCode app as one state machine: home, send and receive.
//!
//! Everything here **decides**; nothing here **does**. An [`Event`] updates the [`Model`] and
//! returns [`Cmd`]s: a [`ShellOp`] for the platform (microphone, speaker, files, haptics) or an
//! [`EngineCmd`] for the runtime (sender, receiver). No clock, no I/O, no threads, so the rules
//! are testable and identical on iOS, Android and the desktop.

use crate::content::{Classified, Kind};
use crate::format;
use crate::i18n::{t, Lang};
use serde::{Deserialize, Serialize};
use sono::transfer::{payload_rate, Style as WireStyle, SPEEDS};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    #[default]
    Ios,
    Android,
    Desktop,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Screen {
    #[default]
    Home,
    Send,
    Receive,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceTab {
    #[default]
    File,
    Text,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speed {
    Robust,
    Normal,
    #[default]
    Fast,
    Fastest,
    Max,
}

impl Speed {
    pub const ALL: [Speed; 5] = [Speed::Robust, Speed::Normal, Speed::Fast, Speed::Fastest, Speed::Max];

    /// (modulation, code rate)
    pub fn wire(self) -> (u8, u8) {
        let s = SPEEDS[self as usize];
        (s.1, s.2)
    }

    pub fn label_key(self) -> &'static str {
        ["speedRobust", "speedNormal", "speedFast", "speedFastest", "speedMax"][self as usize]
    }

    /// Payload bytes per second.
    pub fn rate(self) -> f64 {
        let (m, r) = self.wire();
        payload_rate(m, r)
    }

    /// The SNR the receiver measures that this speed needs, with about 2.5 dB of margin
    /// (genie style; the signal style needs up to 0.8 dB less; test/thresholds.js).
    fn needs_db(self) -> f64 {
        [5.5, 9.5, 12.5, 16.0, 17.5][self as usize]
    }

    fn from_wire(modulation: u8, rate: u8) -> Option<Speed> {
        Speed::ALL.into_iter().find(|s| s.wire() == (modulation, rate))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    #[default]
    Signal,
    Genie,
    Chimes,
    Plain,
}

impl Style {
    pub fn wire(self) -> WireStyle {
        match self {
            Style::Signal => WireStyle::Signal,
            Style::Genie => WireStyle::Genie,
            Style::Chimes => WireStyle::Chimes,
            Style::Plain => WireStyle::Plain,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReaderPrefs {
    pub pretty: bool,
    pub wrap: bool,
    pub font: i32,
}

impl Default for ReaderPrefs {
    fn default() -> Self {
        ReaderPrefs { pretty: true, wrap: true, font: 0 }
    }
}

/// Choices that persist across launches. Stored values are checked, never trusted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    pub lang: Option<Lang>,
    pub speed: Speed,
    pub style: Style,
    pub volume: f32,
    pub source: SourceTab,
    pub reader: ReaderPrefs,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { lang: None, speed: Speed::Fast, style: Style::Signal, volume: 0.9, source: SourceTab::File, reader: ReaderPrefs::default() }
    }
}

impl Prefs {
    fn sanitized(mut self) -> Prefs {
        if !self.volume.is_finite() {
            self.volume = 0.9;
        }
        self.volume = self.volume.clamp(0.05, 1.0);
        self.reader.font = self.reader.font.clamp(-4, 8);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HapticKind {
    Light,
    Medium,
    Selection,
    Success,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MicError {
    /// The person (or a policy) refused access.
    Denied,
    /// No usable microphone.
    Unavailable,
    /// Anything else; the message says what.
    Failed,
}

/// What the platform shell is asked to do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum ShellOp {
    /// Read the stored preferences (answer: `prefs`).
    LoadPrefs,
    SavePrefs { json: String },
    /// Keep the screen on (sending, listening) or let it sleep.
    KeepAwake { on: bool },
    Haptic { kind: HapticKind },
    /// Start playing: the audio callback pulls samples from `audio_out(frames, rate)` at the
    /// output's own rate. Use the media / playback audio path (not a call path), and play even
    /// when the ring switch is on silent if the platform allows it.
    SpeakerStart,
    SpeakerStop,
    /// Open the microphone without echo cancellation, noise suppression or automatic gain, and
    /// hand its samples to `audio_in(samples, rate)` (answer: `mic`).
    MicStart,
    MicStop,
    /// Show a file picker; the chosen file goes to `load_file` (answer: `finished`).
    PickFile,
    /// The photo library's picker (phones); what is chosen goes to `load_file`.
    PickMedia,
    /// Save / share / open the received file (`received_bytes`), answer `finished`.
    SaveFile { name: String, mime: String },
    ShareFile { name: String, mime: String },
    OpenFile { name: String, mime: String },
    /// Copy the received text (`copy_text(pretty)`).
    CopyText { pretty: bool },
    OpenUrl { url: String },
    /// The app's page in the system settings (microphone permission).
    OpenSettings,
}

impl ShellOp {
    /// Operations whose answer the core waits for.
    pub fn expects_answer(&self) -> bool {
        matches!(
            self,
            ShellOp::LoadPrefs
                | ShellOp::MicStart
                | ShellOp::PickFile
                | ShellOp::PickMedia
                | ShellOp::SaveFile { .. }
                | ShellOp::ShareFile { .. }
                | ShellOp::OpenFile { .. }
        )
    }
}

/// A shell's answer to an operation that expects one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum ShellOutput {
    Done,
    Prefs {
        #[serde(default)]
        json: Option<String>,
    },
    Mic {
        ok: bool,
        #[serde(default)]
        error: Option<MicError>,
        #[serde(default)]
        message: Option<String>,
    },
    Finished {
        ok: bool,
        #[serde(default)]
        cancelled: bool,
    },
}

/// Work for the runtime (never seen by a shell).
#[derive(Clone, Debug, PartialEq)]
pub enum EngineCmd {
    /// Make the typed text the source.
    LoadText(String),
    /// Prepare the loaded source and start a sender (paused until `Play`).
    StartSender { speed: Speed, style: Style },
    SetSpeed(Speed),
    SetStyle(Style),
    SetVolume(f32),
    Play,
    Pause,
    StopSender,
    /// Accept microphone samples (a new reception), or stop.
    RecvOn,
    RecvOff,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Shell(ShellOp),
    Engine(EngineCmd),
}

/// A receiver's status, as the runtime measures it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecvStatus {
    /// seconds of sound heard
    pub seconds: f64,
    /// RMS of the last samples
    pub level: f64,
    pub snr: Option<f64>,
    pub drift: Option<f64>,
    pub frames: u64,
    /// the last frame read: modulation, code rate, SNR, seconds since
    pub sender: Option<(u8, u8, f64, f64)>,
    /// good packets in the last 10 seconds
    pub recent: u32,
    pub name: Option<String>,
    pub size: Option<u64>,
    pub received: u32,
    pub needed: Option<u32>,
    pub refused: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum Event {
    // ---- from the shell
    /// App launch: the system language and the platform.
    Start { locale: String, platform: Platform },
    Navigate { screen: Screen },
    ToggleLang,
    /// The app went to the background (or came back).
    AppActive { active: bool },
    SourceTab { tab: SourceTab },
    TextChanged { text: String },
    PickFile,
    PickMedia,
    SendText,
    SetSpeed { value: Speed },
    SetStyle { value: Style },
    SetVolume { value: f32 },
    TogglePlay,
    CloseSend,
    StartListening,
    StopListening,
    ReceiveAnother,
    Copy,
    OpenLink,
    Save,
    Share,
    OpenFile,
    OpenSettings,
    SetJsonView { pretty: bool },
    ToggleWrap,
    SetFont { delta: i32 },

    // ---- from the runtime (internal)
    #[serde(skip)]
    Answer { op: ShellOp, out: ShellOutput },
    #[serde(skip)]
    SourceLoaded { name: String, size: u64, text: Option<String> },
    #[serde(skip)]
    SourceFailed { message: String },
    #[serde(skip)]
    SenderReady { payload: u64, estimate: f64 },
    #[serde(skip)]
    Played { seconds: f64 },
    #[serde(skip)]
    Status(Box<RecvStatus>),
    #[serde(skip)]
    Received { name: String, size: u64, classified: Classified, seconds: f64 },
    #[serde(skip)]
    ChecksumError,
    #[serde(skip)]
    CopiedReset,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SendPhase {
    #[default]
    Pick,
    Preparing,
    Ready,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RecvPhase {
    #[default]
    Start,
    Listening,
    Done,
}

#[derive(Clone, Debug, Default)]
pub struct SendModel {
    pub phase: SendPhase,
    pub text: String,
    pub label: String,
    pub is_text: bool,
    pub size: u64,
    pub payload: u64,
    pub estimate: f64,
    pub playing: bool,
    pub played: f64,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct RecvModel {
    pub phase: RecvPhase,
    pub mic_error: Option<MicError>,
    pub mic_message: Option<String>,
    pub status: RecvStatus,
    pub checksum: bool,
}

#[derive(Clone, Debug)]
pub struct DoneModel {
    pub name: String,
    pub size: u64,
    pub classified: Classified,
    pub seconds: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    pub screen: Screen,
    pub platform: Platform,
    pub lang: Lang,
    pub prefs: Prefs,
    pub active: bool,
    pub send: SendModel,
    pub recv: RecvModel,
    pub done: Option<DoneModel>,
    pub copied: bool,
}

/// Files larger than this are refused before they are prepared (the receiver's limit).
pub const MAX_FILE: u64 = 32 << 20;

fn haptic(kind: HapticKind) -> Cmd {
    Cmd::Shell(ShellOp::Haptic { kind })
}

impl Model {
    fn save(&self) -> Cmd {
        Cmd::Shell(ShellOp::SavePrefs { json: serde_json::to_string(&self.prefs).unwrap_or_default() })
    }

    fn sending(&self) -> bool {
        self.send.phase != SendPhase::Pick
    }

    fn listening(&self) -> bool {
        self.recv.phase == RecvPhase::Listening && self.recv.mic_error.is_none()
    }

    fn stop_send(&mut self, out: &mut Vec<Cmd>) {
        if self.sending() {
            out.push(Cmd::Engine(EngineCmd::StopSender));
            out.push(Cmd::Shell(ShellOp::SpeakerStop));
        }
        self.send = SendModel { text: std::mem::take(&mut self.send.text), ..SendModel::default() };
    }

    fn stop_recv(&mut self, out: &mut Vec<Cmd>) {
        if self.recv.phase == RecvPhase::Listening {
            out.push(Cmd::Engine(EngineCmd::RecvOff));
            out.push(Cmd::Shell(ShellOp::MicStop));
        }
    }

    fn awake(&self) -> Cmd {
        Cmd::Shell(ShellOp::KeepAwake { on: (self.send.playing && self.screen == Screen::Send) || self.listening() })
    }

    /// Apply an event. Returns what must happen as a consequence.
    pub fn update(&mut self, ev: Event) -> Vec<Cmd> {
        let mut out = Vec::new();
        match ev {
            Event::Start { locale, platform } => {
                self.platform = platform;
                self.lang = Lang::from_tag(&locale);
                self.active = true;
                out.push(Cmd::Shell(ShellOp::LoadPrefs));
            }
            Event::Answer { op: ShellOp::LoadPrefs, out: ShellOutput::Prefs { json } } => {
                if let Some(p) = json.and_then(|j| serde_json::from_str::<Prefs>(&j).ok()) {
                    self.prefs = p.sanitized();
                    if let Some(l) = self.prefs.lang {
                        self.lang = l;
                    }
                }
            }
            Event::Navigate { screen } => {
                if screen == self.screen {
                    return out;
                }
                if self.screen == Screen::Send {
                    self.stop_send(&mut out);
                }
                if self.screen == Screen::Receive {
                    self.stop_recv(&mut out);
                    self.recv = RecvModel::default();
                    self.done = None;
                }
                self.screen = screen;
                out.push(self.awake());
            }
            Event::ToggleLang => {
                self.lang = self.lang.toggled();
                self.prefs.lang = Some(self.lang);
                out.push(self.save());
            }
            Event::AppActive { active } => {
                self.active = active;
                // a page in the background keeps playing / listening: that is the point
            }
            Event::SourceTab { tab } => {
                self.prefs.source = tab;
                out.push(self.save());
                out.push(haptic(HapticKind::Selection));
            }
            Event::TextChanged { text } => self.send.text = text,
            Event::PickFile => out.push(Cmd::Shell(ShellOp::PickFile)),
            Event::PickMedia => out.push(Cmd::Shell(ShellOp::PickMedia)),
            Event::SendText => {
                if !self.send.text.is_empty() {
                    out.push(Cmd::Engine(EngineCmd::LoadText(self.send.text.clone())));
                }
            }
            Event::SourceLoaded { name, size, text } => {
                if size > MAX_FILE {
                    self.send.error = Some(t(self.lang, "tooLarge").replace("{n}", &format::bytes(MAX_FILE as f64)));
                    return out;
                }
                self.stop_send(&mut out);
                self.send.phase = SendPhase::Preparing;
                self.send.is_text = text.is_some();
                self.send.label = match &text {
                    Some(t) => t.chars().take(80).collect(),
                    None => name,
                };
                self.send.size = size;
                self.send.error = None;
                out.push(Cmd::Engine(EngineCmd::StartSender { speed: self.prefs.speed, style: self.prefs.style }));
                out.push(Cmd::Engine(EngineCmd::SetVolume(self.prefs.volume)));
            }
            Event::SourceFailed { message } => {
                self.send.phase = SendPhase::Pick;
                self.send.error = Some(if message.is_empty() { t(self.lang, "readFailed").into() } else { message });
                out.push(haptic(HapticKind::Error));
            }
            Event::SenderReady { payload, estimate } => {
                if self.send.phase != SendPhase::Preparing {
                    return out;
                }
                self.send.phase = SendPhase::Ready;
                self.send.payload = payload;
                self.send.estimate = estimate;
                self.send.playing = true;
                self.send.played = 0.0;
                out.push(Cmd::Shell(ShellOp::SpeakerStart));
                out.push(Cmd::Engine(EngineCmd::Play));
                out.push(haptic(HapticKind::Medium));
                out.push(self.awake());
            }
            Event::Played { seconds } => self.send.played = seconds,
            Event::SetSpeed { value } => {
                self.prefs.speed = value;
                out.push(self.save());
                out.push(haptic(HapticKind::Selection));
                if self.sending() {
                    out.push(Cmd::Engine(EngineCmd::SetSpeed(value)));
                    let (m, r) = value.wire();
                    self.send.estimate = estimate_for(self.send.payload, m, r);
                }
            }
            Event::SetStyle { value } => {
                self.prefs.style = value;
                out.push(self.save());
                out.push(haptic(HapticKind::Selection));
                if self.sending() {
                    out.push(Cmd::Engine(EngineCmd::SetStyle(value)));
                }
            }
            Event::SetVolume { value } => {
                self.prefs.volume = if value.is_finite() { value.clamp(0.05, 1.0) } else { 0.9 };
                out.push(self.save());
                out.push(Cmd::Engine(EngineCmd::SetVolume(self.prefs.volume)));
            }
            Event::TogglePlay => {
                if self.send.phase != SendPhase::Ready {
                    return out;
                }
                self.send.playing = !self.send.playing;
                out.push(Cmd::Engine(if self.send.playing { EngineCmd::Play } else { EngineCmd::Pause }));
                out.push(haptic(HapticKind::Light));
                out.push(self.awake());
            }
            Event::CloseSend => {
                self.stop_send(&mut out);
                out.push(self.awake());
            }
            Event::StartListening => {
                if self.recv.phase == RecvPhase::Listening && self.recv.mic_error.is_none() {
                    return out;
                }
                self.recv = RecvModel { phase: RecvPhase::Listening, ..RecvModel::default() };
                self.done = None;
                out.push(Cmd::Engine(EngineCmd::RecvOn));
                out.push(Cmd::Shell(ShellOp::MicStart));
            }
            Event::Answer { op: ShellOp::MicStart, out: ShellOutput::Mic { ok, error, message } } => {
                if self.recv.phase != RecvPhase::Listening {
                    return out;
                }
                if ok {
                    out.push(self.awake());
                } else {
                    self.recv.mic_error = Some(error.unwrap_or(MicError::Failed));
                    self.recv.mic_message = message;
                    out.push(Cmd::Engine(EngineCmd::RecvOff));
                    out.push(haptic(HapticKind::Error));
                }
            }
            Event::StopListening => {
                self.stop_recv(&mut out);
                self.recv = RecvModel::default();
                out.push(self.awake());
            }
            Event::Status(s) => {
                if self.recv.phase == RecvPhase::Listening {
                    let heard_before = self.recv.status.sender.is_some_and(|x| x.3 < 4.0);
                    self.recv.status = *s;
                    if !heard_before && self.recv.status.sender.is_some_and(|x| x.3 < 4.0) {
                        out.push(haptic(HapticKind::Light));
                    }
                }
            }
            Event::ChecksumError => self.recv.checksum = true,
            Event::Received { name, size, classified, seconds } => {
                if self.recv.phase != RecvPhase::Listening {
                    return out;
                }
                self.stop_recv(&mut out);
                self.recv.phase = RecvPhase::Done;
                self.done = Some(DoneModel { name, size, classified, seconds });
                out.push(haptic(HapticKind::Success));
                out.push(self.awake());
            }
            Event::ReceiveAnother => {
                self.done = None;
                self.recv = RecvModel::default();
                return self.update(Event::StartListening);
            }
            Event::Copy => {
                if self.done.as_ref().is_some_and(|d| d.classified.chars.is_some()) {
                    out.push(Cmd::Shell(ShellOp::CopyText { pretty: self.prefs.reader.pretty }));
                    out.push(haptic(HapticKind::Success));
                    self.copied = true;
                }
            }
            Event::CopiedReset => self.copied = false,
            Event::OpenLink => {
                if let Some(url) = self.done.as_ref().and_then(|d| d.classified.link.clone()) {
                    out.push(Cmd::Shell(ShellOp::OpenUrl { url }));
                }
            }
            Event::Save | Event::Share | Event::OpenFile => {
                if let Some(d) = &self.done {
                    let name = format::safe_name(&d.name);
                    let mime = d.classified.mime.clone();
                    out.push(Cmd::Shell(match ev {
                        Event::Save => ShellOp::SaveFile { name, mime },
                        Event::Share => ShellOp::ShareFile { name, mime },
                        _ => ShellOp::OpenFile { name, mime },
                    }));
                }
            }
            Event::OpenSettings => out.push(Cmd::Shell(ShellOp::OpenSettings)),
            Event::SetJsonView { pretty } => {
                self.prefs.reader.pretty = pretty;
                out.push(self.save());
            }
            Event::ToggleWrap => {
                self.prefs.reader.wrap = !self.prefs.reader.wrap;
                out.push(self.save());
            }
            Event::SetFont { delta } => {
                self.prefs.reader.font = (self.prefs.reader.font + delta).clamp(-4, 8);
                out.push(self.save());
            }
            Event::Answer { .. } => {}
        }
        out
    }

    pub fn view(&self, rev: u64, build: &str) -> ViewModel {
        let l = self.lang;
        let tr = |k: &str| t(l, k).to_string();
        let s = &self.send;
        let send = SendView {
            phase: s.phase,
            tab: self.prefs.source,
            text_info: if s.text.is_empty() { String::new() } else { format!("{} {} · {}", s.text.chars().count(), tr("chars"), format::bytes(s.text.len() as f64)) },
            can_send_text: !s.text.is_empty(),
            label: if s.is_text { format!("{}: {}", tr("message"), s.label) } else { s.label.clone() },
            is_text: s.is_text,
            size_text: format::bytes(s.size as f64),
            payload_text: format::bytes(s.payload as f64),
            estimate_text: format::time(s.estimate),
            played_text: format::time(s.played),
            playing: s.playing,
            speed: self.prefs.speed,
            style: self.prefs.style,
            volume: self.prefs.volume,
            volume_text: format!("{}%", (self.prefs.volume * 100.0).round()),
            speeds: Speed::ALL.iter().map(|&sp| SpeedOption { id: sp, label: tr(sp.label_key()), rate_text: format!("{}/s", format::bytes(sp.rate())) }).collect(),
            error: s.error.clone(),
        };
        let r = &self.recv;
        let st = &r.status;
        let heard = st.sender.is_some_and(|x| x.3 < 4.0);
        let fraction = match (st.needed, st.size) {
            (Some(n), _) if n > 0 => (st.received as f64 / n as f64).min(1.0),
            _ => 0.0,
        };
        let rate = st.recent as f64 * 168.0 / st.seconds.clamp(1.0, 10.0);
        let progress = st.needed.filter(|&n| n > 0).map(|n| {
            let size = st.size.unwrap_or(0) as f64;
            let left = if rate > 0.0 { (n.saturating_sub(st.received)) as f64 * 168.0 / rate } else { f64::NAN };
            ProgressView {
                name: format::safe_name(st.name.as_deref().unwrap_or("")),
                text: format!("{} / {} {}", format::bytes(size * fraction), format::bytes(size), tr("receivedOf")),
                fraction,
                eta_text: if left.is_finite() { t(l, "eta").replace("{t}", &format::time(left)) } else { String::new() },
            }
        });
        let advice = st.sender.filter(|x| x.3 < 6.0).and_then(|(m, rr, snr, _)| {
            let best = Speed::ALL.into_iter().filter(|sp| snr >= sp.needs_db()).last();
            match best {
                None => Some(AdviceView { warn: true, text: tr("adviceWeak") }),
                Some(b) if b.rate() > payload_rate(m, rr) * 1.15 => Some(AdviceView { warn: false, text: t(l, "adviceFaster").replace("{s}", t(l, b.label_key())) }),
                _ => None,
            }
        });
        let recv = RecvView {
            phase: r.phase,
            mic_error: r.mic_error,
            mic_error_text: r.mic_error.map(|e| tr(if e == MicError::Denied { "micDenied" } else { "micFailed" })),
            mic_message: r.mic_message.clone(),
            heard,
            status_text: tr(if heard { "heard" } else { "listening" }),
            waiting: !heard && progress.is_none(),
            // real rooms give 0–35 dB; a digital loopback gives absurd numbers
            quality_text: st.sender.map(|x| if x.2 >= 40.0 { "40+ dB".into() } else { format!("{:.0} dB", x.2) }).unwrap_or_else(|| "–".into()),
            sender_text: st
                .sender
                .map(|(m, rr, _, _)| match Speed::from_wire(m, rr) {
                    Some(sp) => tr(sp.label_key()),
                    None => format!("{} {}", sono::phy::mod_name(m), sono::conv::RATES[rr as usize % 4].name),
                })
                .unwrap_or_else(|| "–".into()),
            rate_text: if rate > 0.0 { format!("{}/s", format::bytes(rate)) } else { "–".into() },
            level_text: if st.level > 0.0 { format!("{:.0} dB", 20.0 * st.level.log10()) } else { "–".into() },
            clock_text: st.drift.map(|d| format!("{:.0} ppm", if d.abs() < 0.5 { 0.0 } else { d })),
            progress,
            advice,
            checksum: r.checksum,
            refused: st.refused.then(|| t(l, "refused").replace("{n}", &format::bytes(MAX_FILE as f64))),
        };
        let done = self.done.as_ref().map(|d| DoneView {
            name: format::safe_name(&d.name),
            size_text: format::bytes(d.size as f64),
            kind: d.classified.kind,
            mime: d.classified.mime.clone(),
            link: d.classified.link.clone(),
            chars: d.classified.chars,
            lines: d.classified.lines,
            time_text: t(l, "doneIn").replace("{t}", &format::time(d.seconds)),
            pretty: self.prefs.reader.pretty,
            wrap: self.prefs.reader.wrap,
            font: self.prefs.reader.font,
            copied: self.copied,
        });
        ViewModel { rev, screen: self.screen, lang: self.lang, platform: self.platform, build: build.into(), send, recv, done }
    }
}

/// Seconds of sound for a payload at a speed, with no frame lost.
pub fn estimate_for(payload: u64, modulation: u8, rate: u8) -> f64 {
    let l = sono::codec::layout(modulation, rate);
    let k = (payload as usize).div_ceil(l.t).max(1);
    ((k + 2).div_ceil(l.m) * sono::phy::FRAME_LEN) as f64 / sono::phy::FS as f64
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedOption {
    pub id: Speed,
    pub label: String,
    pub rate_text: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendView {
    pub phase: SendPhase,
    pub tab: SourceTab,
    pub text_info: String,
    pub can_send_text: bool,
    pub label: String,
    pub is_text: bool,
    pub size_text: String,
    pub payload_text: String,
    pub estimate_text: String,
    pub played_text: String,
    pub playing: bool,
    pub speed: Speed,
    pub style: Style,
    pub volume: f32,
    pub volume_text: String,
    pub speeds: Vec<SpeedOption>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressView {
    pub name: String,
    /// "1.2 KB / 4.0 KB received"
    pub text: String,
    pub fraction: f64,
    pub eta_text: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdviceView {
    pub warn: bool,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecvView {
    pub phase: RecvPhase,
    pub mic_error: Option<MicError>,
    pub mic_error_text: Option<String>,
    pub mic_message: Option<String>,
    pub heard: bool,
    pub status_text: String,
    /// no signal and no progress yet: show the hint
    pub waiting: bool,
    pub quality_text: String,
    pub sender_text: String,
    pub rate_text: String,
    pub level_text: String,
    pub clock_text: Option<String>,
    pub progress: Option<ProgressView>,
    pub advice: Option<AdviceView>,
    pub checksum: bool,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DoneView {
    pub name: String,
    pub size_text: String,
    pub kind: Kind,
    pub mime: String,
    pub link: Option<String>,
    pub chars: Option<u64>,
    pub lines: Option<u64>,
    pub time_text: String,
    pub pretty: bool,
    pub wrap: bool,
    pub font: i32,
    pub copied: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewModel {
    pub rev: u64,
    pub screen: Screen,
    pub lang: Lang,
    pub platform: Platform,
    /// "0.1.0 · 1a2b3c4 · 2026-12-11"
    pub build: String,
    pub send: SendView,
    pub recv: RecvView,
    pub done: Option<DoneView>,
}
