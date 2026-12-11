//! SonoCode app core, shared by the iOS, Android and desktop shells.
//!
//! - [`app`] — the state machine: every decision and every string on screen
//! - [`runtime`] — runs it, and the real-time audio it asks for; talks to a platform
//!   [`runtime::Shell`]
//! - [`audio`] — the sender's sound and the receiver's decoder thread
//! - [`content`], [`format`], [`i18n`] — rules the core and the shells share
//!
//! The wire protocol itself is the zero-dependency `sonocode` crate (`src/rust`).

pub mod app;
pub mod audio;
pub mod content;
pub mod format;
pub mod i18n;
pub mod runtime;

pub use app::{Event, Platform, Screen, ViewModel};
pub use runtime::{Runtime, Shell, ShellRequest, Update};

/// The version, its commit and date, and "+dev" when the sources had uncommitted changes:
/// "0.1.0 · 1a2b3c4 · 2026-12-11". What a user quotes in a report.
pub fn build() -> String {
    let dev = if env!("SONO_DIRTY").is_empty() { "" } else { "+dev" };
    let date = env!("SONO_COMMIT_DATE");
    let v = env!("CARGO_PKG_VERSION");
    if date.is_empty() {
        format!("{v} · {}{dev}", env!("SONO_COMMIT"))
    } else {
        format!("{v} · {}{dev} · {date}", env!("SONO_COMMIT"))
    }
}
