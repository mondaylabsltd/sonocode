//! # SonoCode v1
//!
//! File transfer from a loudspeaker to a microphone: coded OFDM with differential PSK in time,
//! a convolutional code with soft Viterbi decoding, Reed–Solomon codewords and a Raptor-style
//! fountain code. Zero dependencies.
//!
//! * [`transfer::Sender`] turns a file into an endless stream of 48 kHz samples.
//! * [`transfer::AudioReceiver`] turns microphone samples back into the file.
//!
//! The wire format is specified in `docs/PROTOCOL.md`; `test/vectors/sonocode-vectors.json`
//! holds conformance vectors. The JavaScript implementation in `src/core` is the reference.

#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

pub mod codec;
pub mod conv;
pub mod deflate;
pub mod fft;
pub mod fountain;
pub mod listen;
pub mod music;
pub mod packet;
pub mod phy;
pub mod resample;
pub mod rs;
pub mod transfer;
pub mod util;

pub use transfer::{payload_rate, prepare, AudioReceiver, Finish, Receiver, Sender, Style, SPEEDS};
