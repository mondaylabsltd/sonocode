//! uniffi bindings of the SonoCode app core for the Swift (iOS) and Kotlin (Android) shells.
//!
//! Two kinds of surface:
//!
//! - **The state machine, as JSON.** `dispatch(event)` and `resolve(id, output)` go in; every
//!   change comes back through [`ShellListener::on_update`] as
//!   `{ "view": {…}, "requests": [{ "id": 3, "op": { "type": "mic_start" } }] }`, on whichever
//!   thread caused it. A request with `id == 0` is a notification.
//! - **The audio, typed.** The speaker's callback calls [`SonoCore::audio_out`], the
//!   microphone's [`SonoCore::audio_in`]; the screens draw [`SonoCore::spectrum`].

use sono_app::app::{Event, ShellOutput};
use sono_app::content::SpanKind;
use sono_app::i18n::{labels, Lang};
use sono_app::runtime::{Runtime, Update};
use std::sync::Arc;

uniffi::setup_scaffolding!();

#[derive(Debug, uniffi::Error)]
pub enum CoreError {
    /// An event or an answer that is not valid JSON for the core's vocabulary.
    BadMessage { detail: String },
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CoreError::BadMessage { detail } => write!(f, "bad message: {detail}"),
        }
    }
}

impl std::error::Error for CoreError {}

/// Implemented by the shell: receives every update (any thread).
#[uniffi::export(with_foreign)]
pub trait ShellListener: Send + Sync {
    fn on_update(&self, update_json: String);
}

#[derive(Clone, Copy, Debug, uniffi::Enum)]
pub enum JsonSpanKind {
    Key,
    Str,
    Num,
    Bool,
    Null,
    Punct,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct JsonSpan {
    pub kind: JsonSpanKind,
    pub text: String,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct JsonLine {
    /// Nesting depth; indent by two spaces per level and hang wrapped lines under the start.
    pub depth: u32,
    pub spans: Vec<JsonSpan>,
}

/// A link in `ReaderContent::text`, in UTF-16 code units (NSRange, Kotlin indices).
#[derive(Clone, Debug, uniffi::Record)]
pub struct TextLink {
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct ReaderContent {
    pub text: Option<String>,
    pub lines: Vec<JsonLine>,
    pub links: Vec<TextLink>,
    pub truncated: bool,
}

#[derive(uniffi::Object)]
pub struct SonoCore {
    rt: Runtime,
}

/// The static labels of one language ("zh" or "en") as a JSON object.
#[uniffi::export]
pub fn sono_labels(lang: String) -> String {
    serde_json::to_string(&labels(Lang::from_tag(&lang))).unwrap_or_else(|_| "{}".into())
}

/// The version shown in the apps: "0.1.0 · 1a2b3c4 · 2026-12-11".
#[uniffi::export]
pub fn sono_build() -> String {
    sono_app::build()
}

#[uniffi::export]
impl SonoCore {
    #[uniffi::constructor]
    pub fn new(listener: Arc<dyn ShellListener>) -> Arc<Self> {
        let rt = Runtime::new(move |u: Update| {
            if let Ok(json) = serde_json::to_string(&u) {
                listener.on_update(json);
            }
        });
        Arc::new(SonoCore { rt })
    }

    pub fn dispatch(&self, event_json: String) -> Result<(), CoreError> {
        let ev: Event = serde_json::from_str(&event_json).map_err(|e| CoreError::BadMessage { detail: e.to_string() })?;
        self.rt.dispatch(ev);
        Ok(())
    }

    pub fn resolve(&self, id: u64, output_json: String) -> Result<(), CoreError> {
        let out: ShellOutput = serde_json::from_str(&output_json).map_err(|e| CoreError::BadMessage { detail: e.to_string() })?;
        self.rt.resolve(id, out);
        Ok(())
    }

    /// The current view as JSON.
    pub fn view(&self) -> String {
        serde_json::to_string(&self.rt.view()).unwrap_or_default()
    }

    /// A file chosen by the person.
    pub fn load_file(&self, name: String, data: Vec<u8>) {
        self.rt.load_file(&name, data);
    }

    /// The chosen file could not be read.
    pub fn load_failed(&self, message: String) {
        self.rt.load_failed(&message);
    }

    /// The speaker's callback: `frames` mono samples for an output running at `rate` Hz.
    pub fn audio_out(&self, frames: u32, rate: u32) -> Vec<f32> {
        self.rt.audio_out(frames as usize, rate)
    }

    /// Microphone samples (mono) at `rate` Hz, any block size.
    pub fn audio_in(&self, samples: Vec<f32>, rate: u32) {
        self.rt.audio_in(samples, rate);
    }

    /// 32 bars (0..1, 1–8 kHz) of what plays or what the microphone hears.
    pub fn spectrum(&self) -> Vec<f32> {
        self.rt.spectrum()
    }

    pub fn received_name(&self) -> Option<String> {
        self.rt.received_name()
    }

    pub fn received_bytes(&self) -> Option<Vec<u8>> {
        self.rt.received_bytes().map(|b| b.as_ref().clone())
    }

    pub fn copy_text(&self, pretty: bool) -> Option<String> {
        self.rt.copy_text(pretty)
    }

    pub fn reader(&self, pretty: bool) -> Option<ReaderContent> {
        let r = self.rt.reader(pretty)?;
        let links = match &r.text {
            Some(text) if !r.links.is_empty() => sono_app::content::links_utf16(text)
                .into_iter()
                .map(|(a, b)| TextLink { start: a as u32, end: b as u32 })
                .collect(),
            _ => Vec::new(),
        };
        let lines = r
            .lines
            .unwrap_or_default()
            .into_iter()
            .map(|l| JsonLine {
                depth: l.depth,
                spans: l
                    .spans
                    .into_iter()
                    .map(|s| JsonSpan {
                        kind: match s.kind {
                            SpanKind::Key => JsonSpanKind::Key,
                            SpanKind::Str => JsonSpanKind::Str,
                            SpanKind::Num => JsonSpanKind::Num,
                            SpanKind::Bool => JsonSpanKind::Bool,
                            SpanKind::Null => JsonSpanKind::Null,
                            SpanKind::Punct => JsonSpanKind::Punct,
                        },
                        text: s.text,
                    })
                    .collect(),
            })
            .collect();
        Some(ReaderContent { text: r.text, lines, links, truncated: r.truncated })
    }
}
