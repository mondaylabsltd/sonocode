//! # SonoCode v1
//!
//! Messages and files from a loudspeaker to a microphone. Every sound is a standard
//! [ggwave](https://github.com/ggerganov/ggwave) message (compiled in from
//! `third_party/ggwave`); a short text is one plain message, and a file goes as fountain-coded
//! packets, so a receiver can start at any time and a missed message costs nothing.
//!
//! * [`transfer::Sender`] turns a file into an endless stream of 48 kHz samples.
//! * [`transfer::AudioReceiver`] turns microphone samples back into the file.
//!
//! The format is specified in `docs/PROTOCOL.md`; `test/vectors/sonocode-vectors.json`
//! holds conformance vectors. The JavaScript implementation in `src/core` is the reference.

#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

pub mod deflate;
pub mod fft;
pub mod fountain;
pub mod ggwave;
pub mod packet;
pub mod resample;
pub mod transfer;
pub mod util;

pub use transfer::{payload_rate, prepare, prepare_message, AudioReceiver, Finish, Receiver, Sender, SPEEDS};
