//! The runtime: the app's state machine plus everything that runs in Rust on its behalf.
//!
//! ```text
//!  shell ──dispatch(event)──► Model::update ──► EngineCmd ──► runtime (sender, receiver)
//!    ▲                              │                              │
//!    └──── update(view, ShellOps) ◄─┘◄──── facts as events ◄───────┘
//! ```
//!
//! A platform shell sees only [`Update`]s: the view and the [`ShellOp`]s to perform. The audio
//! paths never cross JSON: the speaker's callback calls [`Runtime::audio_out`], the microphone's
//! calls [`Runtime::audio_in`], and the screens draw [`Runtime::spectrum`].
//!
//! [`Shell::update`] is called on whichever thread caused the change (UI, decoder, timers).
//! Performing the requests is mandatory; a view whose `rev` is older than the one on screen may
//! be skipped.

use crate::app::{Cmd, EngineCmd, Event, Model, Screen, ShellOp, ShellOutput, ViewModel};
use crate::audio::{spectrum, RecvAudio, RecvEvent, SendAudio};
use crate::content::{self, JsonLine, Kind};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

/// A request for the platform shell. `id == 0`: a notification, never answered.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShellRequest {
    pub id: u64,
    pub op: ShellOp,
}

#[derive(Clone, Debug, Serialize)]
pub struct Update {
    pub view: ViewModel,
    pub requests: Vec<ShellRequest>,
}

pub trait Shell: Send + Sync + 'static {
    fn update(&self, update: Update);
}

impl<F: Fn(Update) + Send + Sync + 'static> Shell for F {
    fn update(&self, update: Update) {
        self(update)
    }
}

/// What the reader shows for the received file.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ReaderContent {
    pub kind: Option<Kind>,
    /// Plain text (messages, text files, raw or unhighlighted JSON), cut to the display limit.
    pub text: Option<String>,
    /// Formatted, classed JSON lines.
    pub lines: Option<Vec<JsonLine>>,
    /// Link ranges in `text` (bytes).
    pub links: Vec<(usize, usize)>,
    pub truncated: bool,
}

struct Received {
    name: String,
    bytes: Arc<Vec<u8>>,
    text: Option<Arc<String>>,
    kind: Kind,
}

struct State {
    model: Model,
    rev: u64,
    next_id: u64,
    pending: HashMap<u64, ShellOp>,
    source: Option<(String, Arc<Vec<u8>>)>,
    received: Option<Received>,
}

struct Inner {
    state: Mutex<State>,
    shell: Box<dyn Shell>,
    send: SendAudio,
    recv: Mutex<Option<RecvAudio>>,
    build: String,
}

#[derive(Clone)]
pub struct Runtime(Arc<Inner>);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Runtime {
    pub fn new(shell: impl Shell) -> Runtime {
        let inner = Arc::new(Inner {
            state: Mutex::new(State { model: Model::default(), rev: 0, next_id: 1, pending: HashMap::new(), source: None, received: None }),
            shell: Box::new(shell),
            send: SendAudio::new(),
            recv: Mutex::new(None),
            build: crate::build(),
        });
        // the time played, twice a second while a transfer plays
        let weak = Arc::downgrade(&inner);
        std::thread::Builder::new()
            .name("sono-ticker".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_millis(500));
                let Some(inner) = weak.upgrade() else { return };
                let rt = Runtime(inner);
                let playing = lock(&rt.0.state).model.send.playing;
                if playing {
                    let seconds = rt.0.send.played();
                    rt.dispatch(Event::Played { seconds });
                }
            })
            .expect("ticker thread");
        Runtime(inner)
    }

    /// Apply an event from the shell (or from the runtime itself).
    pub fn dispatch(&self, event: Event) {
        let mut queue = VecDeque::from([event]);
        let mut requests = Vec::new();
        let mut engine = Vec::new();
        let view = {
            let mut st = lock(&self.0.state);
            while let Some(ev) = queue.pop_front() {
                for cmd in st.model.update(ev) {
                    match cmd {
                        Cmd::Shell(op) => {
                            let id = if op.expects_answer() {
                                st.next_id += 1;
                                let id = st.next_id;
                                st.pending.insert(id, op.clone());
                                id
                            } else {
                                0
                            };
                            requests.push(ShellRequest { id, op });
                        }
                        Cmd::Engine(EngineCmd::LoadText(text)) => {
                            let bytes = Arc::new(text.clone().into_bytes());
                            st.source = Some((content::TEXT_NAME.into(), bytes.clone()));
                            queue.push_back(Event::SourceLoaded { name: content::TEXT_NAME.into(), size: bytes.len() as u64, text: Some(text) });
                        }
                        Cmd::Engine(e) => engine.push(e),
                    }
                }
            }
            st.rev += 1;
            st.model.view(st.rev, &self.0.build)
        };
        for e in engine {
            self.run(e);
        }
        if requests.iter().any(|r| matches!(r.op, ShellOp::CopyText { .. })) {
            self.copied_later();
        }
        self.0.shell.update(Update { view, requests });
    }

    /// The shell's answer to a request with an id.
    pub fn resolve(&self, id: u64, out: ShellOutput) {
        let op = lock(&self.0.state).pending.remove(&id);
        if let Some(op) = op {
            self.dispatch(Event::Answer { op, out });
        }
    }

    pub fn view(&self) -> ViewModel {
        let st = lock(&self.0.state);
        st.model.view(st.rev, &self.0.build)
    }

    fn weak(&self) -> Weak<Inner> {
        Arc::downgrade(&self.0)
    }

    fn run(&self, e: EngineCmd) {
        match e {
            EngineCmd::StartSender { speed, style } => {
                let Some((name, bytes)) = lock(&self.0.state).source.clone() else { return };
                let weak = self.weak();
                std::thread::spawn(move || {
                    let Some(inner) = weak.upgrade() else { return };
                    let rt = Runtime(inner);
                    let (payload, estimate) = rt.0.send.start(&name, &bytes, speed, style);
                    rt.dispatch(Event::SenderReady { payload, estimate });
                });
            }
            EngineCmd::SetSpeed(s) => self.0.send.set_speed(s),
            EngineCmd::SetStyle(s) => self.0.send.set_style(s),
            EngineCmd::SetVolume(v) => self.0.send.set_volume(v),
            EngineCmd::Play => self.0.send.set_playing(true),
            EngineCmd::Pause => self.0.send.set_playing(false),
            EngineCmd::StopSender => self.0.send.stop(),
            EngineCmd::RecvOn => {
                let weak = self.weak();
                let rx = RecvAudio::start(move |ev| {
                    let Some(inner) = weak.upgrade() else { return };
                    let rt = Runtime(inner);
                    match ev {
                        RecvEvent::Status(s) => rt.dispatch(Event::Status(s)),
                        RecvEvent::Checksum => rt.dispatch(Event::ChecksumError),
                        RecvEvent::File { name, bytes, seconds } => {
                            let (classified, text) = content::classify(&name, &bytes);
                            let size = bytes.len() as u64;
                            lock(&rt.0.state).received =
                                Some(Received { name: name.clone(), bytes: Arc::new(bytes), text: text.map(Arc::new), kind: classified.kind });
                            rt.dispatch(Event::Received { name, size, classified, seconds });
                        }
                    }
                });
                *lock(&self.0.recv) = Some(rx);
            }
            EngineCmd::RecvOff => {
                lock(&self.0.recv).take();
            }
            EngineCmd::LoadText(_) => unreachable!("handled in dispatch"),
        }
    }

    /// A file chosen by the person (picker, drop, share sheet).
    pub fn load_file(&self, name: &str, bytes: Vec<u8>) {
        let size = bytes.len() as u64;
        lock(&self.0.state).source = Some((name.into(), Arc::new(bytes)));
        self.dispatch(Event::SourceLoaded { name: name.into(), size, text: None });
    }

    /// The shell could not read the chosen file.
    pub fn load_failed(&self, message: &str) {
        self.dispatch(Event::SourceFailed { message: message.into() });
    }

    /// The speaker's audio callback: `frames` mono samples for an output at `rate` Hz.
    pub fn audio_out(&self, frames: usize, rate: u32) -> Vec<f32> {
        self.0.send.pull(frames, rate)
    }

    /// The microphone's samples (mono) at `rate` Hz, any block size, any thread.
    pub fn audio_in(&self, samples: Vec<f32>, rate: u32) {
        if let Some(rx) = lock(&self.0.recv).as_ref() {
            rx.push(samples, rate);
        }
    }

    /// Bars (0..1, 1–8 kHz) of what plays (send screen) or what the microphone hears.
    pub fn spectrum(&self) -> Vec<f32> {
        let screen = lock(&self.0.state).model.screen;
        if screen == Screen::Receive {
            if let Some(rx) = lock(&self.0.recv).as_ref() {
                let rate = *lock(&rx.rate);
                return spectrum(&rx.ring, rate);
            }
            return vec![0.0; 32];
        }
        spectrum(&self.0.send.ring, sono::phy::FS as f64)
    }

    pub fn received_name(&self) -> Option<String> {
        lock(&self.0.state).received.as_ref().map(|r| r.name.clone())
    }

    pub fn received_bytes(&self) -> Option<Arc<Vec<u8>>> {
        lock(&self.0.state).received.as_ref().map(|r| r.bytes.clone())
    }

    pub fn copy_text(&self, pretty: bool) -> Option<String> {
        let st = lock(&self.0.state);
        let r = st.received.as_ref()?;
        let text = r.text.as_ref()?;
        if pretty && r.kind == Kind::Json {
            Some(content::format_json(text, false).iter().map(JsonLine::plain).collect::<Vec<_>>().join("\n"))
        } else {
            Some(text.as_str().to_owned())
        }
    }

    pub fn reader(&self, pretty: bool) -> Option<ReaderContent> {
        let st = lock(&self.0.state);
        let r = st.received.as_ref()?;
        let mut out = ReaderContent { kind: Some(r.kind), ..Default::default() };
        let Some(text) = r.text.as_ref() else { return Some(out) };
        let cut = |s: &str| -> (String, bool) {
            if s.len() <= content::TEXT_DISPLAY_LIMIT {
                return (s.to_string(), false);
            }
            let mut end = content::TEXT_DISPLAY_LIMIT;
            while !s.is_char_boundary(end) {
                end -= 1;
            }
            (s[..end].to_string(), true)
        };
        if r.kind == Kind::Json && pretty {
            if text.len() <= content::HIGHLIGHT_LIMIT {
                out.lines = Some(content::format_json(text, true));
            } else {
                let all = content::format_json(text, false).iter().map(JsonLine::plain).collect::<Vec<_>>().join("\n");
                let (t, c) = cut(&all);
                out.text = Some(t);
                out.truncated = c;
            }
        } else {
            let (t, c) = cut(text);
            if r.kind == Kind::Message && t.len() <= 200_000 {
                out.links = content::links(&t);
            }
            out.text = Some(t);
            out.truncated = c;
        }
        Some(out)
    }

    /// The "Copied" mark goes away after a moment.
    pub fn copied_later(&self) {
        let weak = self.weak();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            if let Some(inner) = weak.upgrade() {
                Runtime(inner).dispatch(Event::CopiedReset);
            }
        });
    }
}
