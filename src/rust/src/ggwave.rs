//! The physical layer: [ggwave](https://github.com/ggerganov/ggwave) (MIT), compiled from
//! `third_party/ggwave` by `build.rs`.
//!
//! SonoCode sends and receives standard ggwave messages: audible protocols Normal, Fast and
//! Fastest, at most 140 bytes each, always at 48 kHz (the platforms convert).

use std::os::raw::{c_int, c_void};
use std::sync::{Mutex, OnceLock};

/// GGWAVE_PROTOCOL_AUDIBLE_NORMAL, _FAST, _FASTEST
pub const PROTOCOL_NORMAL: u8 = 0;
pub const PROTOCOL_FAST: u8 = 1;
pub const PROTOCOL_FASTEST: u8 = 2;
/// Bytes in one message (variable-length mode).
pub const MAX_PAYLOAD: usize = 140;
/// ggwave's volume (0..100): RMS about 0.12 before the player's volume.
pub const VOLUME: i32 = 50;
/// The sample rate of everything ggwave sees and makes here.
pub const FS: u32 = 48000;
const FRAME: usize = 1024;
const SAMPLE_FORMAT_F32: c_int = 5;

#[repr(C)]
#[derive(Clone, Copy)]
struct Parameters {
    payload_length: c_int,
    sample_rate_inp: f32,
    sample_rate_out: f32,
    sample_rate: f32,
    samples_per_frame: c_int,
    sound_marker_threshold: f32,
    sample_format_inp: c_int,
    sample_format_out: c_int,
    operating_mode: c_int,
}

extern "C" {
    fn ggwave_setLogFile(fptr: *mut c_void);
    fn ggwave_getDefaultParameters() -> Parameters;
    fn ggwave_init(parameters: Parameters) -> c_int;
    fn ggwave_free(instance: c_int);
    fn ggwave_encode(instance: c_int, payload: *const c_void, size: c_int, protocol: c_int, volume: c_int, out: *mut c_void, query: c_int) -> c_int;
    fn ggwave_ndecode(instance: c_int, waveform: *const c_void, size: c_int, payload: *mut c_void, max: c_int) -> c_int;
}

// ggwave keeps its instances in a global table: create, free and encode under one lock
fn lock() -> std::sync::MutexGuard<'static, Option<c_int>> {
    static L: OnceLock<Mutex<Option<c_int>>> = OnceLock::new();
    L.get_or_init(|| {
        unsafe { ggwave_setLogFile(std::ptr::null_mut()) };
        Mutex::new(None)
    })
    .lock()
    .unwrap_or_else(|e| e.into_inner())
}

fn new_instance() -> Option<c_int> {
    unsafe {
        let mut p = ggwave_getDefaultParameters();
        p.sample_rate_inp = FS as f32;
        p.sample_rate_out = FS as f32;
        p.sample_format_inp = SAMPLE_FORMAT_F32;
        p.sample_format_out = SAMPLE_FORMAT_F32;
        let id = ggwave_init(p);
        (id >= 0).then_some(id)
    }
}

/// The sound of one message (1..=140 bytes) at 48 kHz.
pub fn encode(payload: &[u8], protocol: u8) -> Option<Vec<f32>> {
    if payload.is_empty() || payload.len() > MAX_PAYLOAD || protocol > PROTOCOL_FASTEST {
        return None;
    }
    let mut g = lock();
    if g.is_none() {
        *g = Some(new_instance()?);
    }
    let id = g.unwrap();
    unsafe {
        let n = ggwave_encode(id, payload.as_ptr() as *const c_void, payload.len() as c_int, protocol as c_int, VOLUME, std::ptr::null_mut(), 2);
        if n <= 0 {
            return None;
        }
        let mut out = vec![0f32; n as usize];
        let m = ggwave_encode(id, payload.as_ptr() as *const c_void, payload.len() as c_int, protocol as c_int, VOLUME, out.as_mut_ptr() as *mut c_void, 0);
        if m <= 0 {
            return None;
        }
        out.truncate(m as usize / 4);
        Some(out)
    }
}

/// A stream decoder: 48 kHz samples in, the payloads of the messages heard out.
pub struct Decoder {
    id: c_int,
    pending: Vec<f32>,
}

impl Decoder {
    /// None when ggwave holds its maximum of instances.
    pub fn new() -> Option<Decoder> {
        let _g = lock();
        Some(Decoder { id: new_instance()?, pending: Vec::with_capacity(FRAME) })
    }

    /// Feed samples (any length); returns the payloads completed by them.
    pub fn push(&mut self, samples: &[f32]) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        let mut buf = [0u8; 256];
        for &s in samples {
            self.pending.push(s);
            if self.pending.len() == FRAME {
                let n = unsafe { ggwave_ndecode(self.id, self.pending.as_ptr() as *const c_void, (FRAME * 4) as c_int, buf.as_mut_ptr() as *mut c_void, buf.len() as c_int) };
                if n > 0 {
                    out.push(buf[..n as usize].to_vec());
                }
                self.pending.clear();
            }
        }
        out
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        let _g = lock();
        unsafe { ggwave_free(self.id) };
    }
}

// Decoder only touches its own instance; creation and freeing are under the lock
unsafe impl Send for Decoder {}
