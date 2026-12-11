//! The real-time audio paths.
//!
//! - [`SendAudio`]: a producer thread keeps the next ggwave message ready (at least three
//!   seconds of sound); the
//!   platform's audio callback pulls from it with [`SendAudio::pull`] at the output's own rate.
//!   Volume changes, starts and pauses are faded, so nothing ever clicks.
//! - [`RecvAudio`]: the microphone's samples go to a decoder thread (converted to 48 kHz when
//!   needed), which reports the receiver's status and the received file.
//! - [`spectrum`]: bars for the screens, from the last samples played or heard.

use crate::app::{RecvStatus, Speed};
use crate::content::TEXT_NAME;
use sono::fft::fft;
use sono::resample::RateConverter;
use sono::transfer::{prepare, prepare_message, AudioReceiver, Finish, Sender};
use std::collections::VecDeque;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender as Tx};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const FS: usize = sono::transfer::FS as usize;
const AHEAD: usize = 3 * FS; // samples kept ready
const RING: usize = 4096;
const BARS: usize = 32;

/// The last samples played or heard (48 kHz), for the bars on screen.
#[derive(Default)]
pub struct Ring {
    buf: VecDeque<f32>,
}

impl Ring {
    fn push(&mut self, x: &[f32]) {
        self.buf.extend(x.iter().copied());
        while self.buf.len() > RING {
            self.buf.pop_front();
        }
    }

    fn clear(&mut self) {
        self.buf.clear();
    }
}

/// `BARS` levels (0..1) between 1 and 8 kHz on a log scale, from the ring's samples.
pub fn spectrum(ring: &Mutex<Ring>, rate: f64) -> Vec<f32> {
    let r = ring.lock().unwrap();
    let n = 2048;
    if r.buf.len() < n {
        return vec![0.0; BARS];
    }
    let mut re: Vec<f64> = r.buf.iter().skip(r.buf.len() - n).enumerate().map(|(i, &v)| v as f64 * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos())).collect();
    drop(r);
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im, false);
    let hz = rate / n as f64;
    (0..BARS)
        .map(|i| {
            let f0 = 1000.0 * 8f64.powf(i as f64 / BARS as f64);
            let f1 = 1000.0 * 8f64.powf((i + 1) as f64 / BARS as f64);
            let mut m: f64 = 0.0;
            let mut k = (f0 / hz).floor() as usize;
            while k <= (f1 / hz).ceil() as usize && k < n / 2 {
                m = m.max(re[k].hypot(im[k]));
                k += 1;
            }
            let db = 20.0 * (m / n as f64 + 1e-9).log10();
            (((db + 90.0) / 60.0).clamp(0.0, 1.0)) as f32
        })
        .collect()
}

// ---- sending ------------------------------------------------------------------------------

struct SendState {
    sender: Option<Sender>,
    /// a sender is being made or a frame generated outside the lock
    busy: bool,
    ready: VecDeque<f32>,
    playing: bool,
    gain: f32,
    volume: f32,
    out_rate: u32,
    conv: Option<RateConverter>,
    converted: VecDeque<f32>,
    /// samples played (48 kHz) since the transfer started
    played: u64,
    generation: u64,
    /// the ggwave protocol the next message takes (the producer applies it)
    want: u8,
}

pub struct SendAudio {
    state: Arc<(Mutex<SendState>, Condvar)>,
    pub ring: Arc<Mutex<Ring>>,
}

impl Default for SendAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl SendAudio {
    pub fn new() -> Self {
        let state = Arc::new((
            Mutex::new(SendState {
                sender: None,
                busy: false,
                ready: VecDeque::new(),
                playing: false,
                gain: 0.0,
                volume: 0.9,
                out_rate: FS as u32,
                conv: None,
                converted: VecDeque::new(),
                played: 0,
                generation: 0,
                want: Speed::default().wire(),
            }),
            Condvar::new(),
        ));
        let s2 = state.clone();
        std::thread::Builder::new().name("sono-sender".into()).spawn(move || produce(s2)).expect("sender thread");
        SendAudio { state, ring: Arc::new(Mutex::new(Ring::default())) }
    }

    /// Prepare `bytes` and start a sender, paused: a typed text short enough goes as one plain
    /// ggwave message, anything else as packets (DEFLATE when it helps). Returns (bytes on the
    /// air, estimated seconds, plain message). Runs on the caller's thread.
    pub fn start(&self, name: &str, bytes: &[u8], speed: Speed) -> (u64, f64, bool) {
        let prepared = if name == TEXT_NAME { prepare_message(bytes, name) } else { prepare(bytes, name, true) };
        let protocol = speed.wire();
        let tid = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(7) ^ 0x5a5a) as u16;
        let sender = Sender::new(&prepared, protocol, tid).expect("valid speed");
        let est = sender.estimate();
        let plain = prepared.message.is_some();
        let on_air = prepared.message.as_ref().map_or(prepared.payload.len(), |m| m.len()) as u64;
        let (lock, cv) = &*self.state;
        let mut st = lock.lock().unwrap();
        st.sender = Some(sender);
        st.ready.clear();
        st.converted.clear();
        st.conv = None;
        st.played = 0;
        st.playing = false;
        st.generation += 1;
        st.want = protocol;
        cv.notify_all();
        (on_air, est, plain)
    }

    pub fn stop(&self) {
        let (lock, _) = &*self.state;
        let mut st = lock.lock().unwrap();
        st.sender = None;
        st.ready.clear();
        st.converted.clear();
        st.playing = false;
        st.generation += 1;
        self.ring.lock().unwrap().clear();
    }

    pub fn set_playing(&self, on: bool) {
        let (lock, cv) = &*self.state;
        lock.lock().unwrap().playing = on;
        cv.notify_all();
    }

    pub fn set_volume(&self, v: f32) {
        self.state.0.lock().unwrap().volume = v.clamp(0.0, 1.0);
    }

    /// From the next message on; receivers keep their progress.
    pub fn set_speed(&self, speed: Speed) {
        self.state.0.lock().unwrap().want = speed.wire();
    }

    /// Seconds played since the transfer started.
    pub fn played(&self) -> f64 {
        self.state.0.lock().unwrap().played as f64 / FS as f64
    }

    /// The next `frames` samples for an output running at `rate` Hz (the audio callback).
    /// Silence when nothing plays; never blocks on the producer.
    pub fn pull(&self, frames: usize, rate: u32) -> Vec<f32> {
        let (lock, cv) = &*self.state;
        let mut st = lock.lock().unwrap();
        if st.out_rate != rate {
            st.out_rate = rate;
            st.conv = None;
            st.converted.clear();
        }
        // (while the producer makes a message it holds the sender: that is not a pause)
        let target = if st.playing && (st.sender.is_some() || st.busy) { st.volume } else { 0.0 };
        let mut out = vec![0.0f32; frames];
        if st.gain == 0.0 && target == 0.0 {
            return out;
        }
        // 48 kHz samples in, `rate` out
        let mut raw = Vec::with_capacity(frames);
        if rate as usize == FS {
            for _ in 0..frames {
                raw.push(st.ready.pop_front().unwrap_or(0.0));
            }
        } else {
            if st.conv.is_none() {
                st.conv = Some(RateConverter::new(FS as f64, rate as f64));
            }
            while st.converted.len() < frames {
                let need = ((frames - st.converted.len()) as f64 * FS as f64 / rate as f64).ceil() as usize + 64;
                let chunk: Vec<f32> = (0..need).map(|_| st.ready.pop_front().unwrap_or(0.0)).collect();
                let more = st.conv.as_mut().unwrap().push(&chunk);
                st.converted.extend(more);
            }
            for _ in 0..frames {
                raw.push(st.converted.pop_front().unwrap_or(0.0));
            }
        }
        // fades: about 60 ms from silence to the volume
        let step = 1.0 / (0.06 * rate as f32);
        for (i, v) in raw.iter().enumerate() {
            if st.gain < target {
                st.gain = (st.gain + step).min(target);
            } else if st.gain > target {
                st.gain = (st.gain - step).max(target);
            }
            out[i] = v * st.gain;
        }
        if st.playing {
            st.played += (frames as f64 * FS as f64 / rate as f64) as u64;
        }
        drop(st);
        cv.notify_all();
        self.ring.lock().unwrap().push(&out);
        out
    }
}

fn produce(state: Arc<(Mutex<SendState>, Condvar)>) {
    let (lock, cv) = &*state;
    loop {
        let mut st = lock.lock().unwrap();
        while st.sender.is_none() || st.busy || st.ready.len() >= AHEAD {
            st = cv.wait(st).unwrap();
        }
        let mut sender = st.sender.take().unwrap();
        let generation = st.generation;
        sender.set_speed(st.want);
        st.busy = true;
        drop(st);
        let chunk = sender.next_chunk();
        let mut st = lock.lock().unwrap();
        st.busy = false;
        if st.generation == generation {
            st.ready.extend(chunk);
            if st.sender.is_none() {
                st.sender = Some(sender);
            }
        }
        cv.notify_all();
    }
}

// ---- receiving ----------------------------------------------------------------------------

pub enum RecvEvent {
    Status(Box<RecvStatus>),
    File { name: String, bytes: Vec<u8>, seconds: f64 },
    Checksum,
}

enum Msg {
    Samples(Vec<f32>, u32),
    Stop,
}

pub struct RecvAudio {
    tx: Tx<Msg>,
    pub ring: Arc<Mutex<Ring>>,
    pub rate: Arc<Mutex<f64>>,
}

impl RecvAudio {
    /// A new reception; `report` is called on the decoder thread.
    pub fn start(report: impl Fn(RecvEvent) + Send + 'static) -> RecvAudio {
        let (tx, rx) = channel::<Msg>();
        let ring = Arc::new(Mutex::new(Ring::default()));
        let rate = Arc::new(Mutex::new(FS as f64));
        let (ring2, rate2) = (ring.clone(), rate.clone());
        std::thread::Builder::new()
            .name("sono-receiver".into())
            .spawn(move || {
                let mut rx_audio = AudioReceiver::new();
                let mut conv: Option<(u32, RateConverter)> = None;
                let mut samples = 0u64;
                let mut last_heard: Option<u64> = None;
                let mut recent: VecDeque<Instant> = VecDeque::new();
                let started = Instant::now();
                let mut last_report = Instant::now();
                loop {
                    let msg = rx.recv_timeout(Duration::from_millis(250));
                    let mut heard_now = false;
                    match msg {
                        Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                        Ok(Msg::Samples(x, r)) => {
                            ring2.lock().unwrap().push(&x);
                            *rate2.lock().unwrap() = r as f64;
                            let x48 = if r as usize == FS {
                                x
                            } else {
                                if conv.as_ref().map(|c| c.0) != Some(r) {
                                    conv = Some((r, RateConverter::new(r as f64, FS as f64)));
                                }
                                conv.as_mut().unwrap().1.push(&x)
                            };
                            samples += x48.len() as u64;
                            let before = rx_audio.stats().good_packets;
                            if !rx_audio.push(&x48).is_empty() {
                                heard_now = true;
                                last_heard = Some(samples);
                                for _ in before..rx_audio.stats().good_packets {
                                    recent.push_back(Instant::now());
                                }
                            }
                            match rx_audio.result() {
                                Some(Finish::File { name, bytes }) => {
                                    report(RecvEvent::File { name, bytes, seconds: started.elapsed().as_secs_f64() });
                                    return;
                                }
                                Some(Finish::Message { bytes }) => {
                                    report(RecvEvent::File { name: TEXT_NAME.into(), bytes, seconds: started.elapsed().as_secs_f64() });
                                    return;
                                }
                                Some(Finish::ChecksumError) => report(RecvEvent::Checksum),
                                None => {}
                            }
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                    if heard_now || last_report.elapsed() >= Duration::from_millis(250) {
                        last_report = Instant::now();
                        while recent.front().is_some_and(|t| t.elapsed() > Duration::from_secs(10)) {
                            recent.pop_front();
                        }
                        let s = rx_audio.stats();
                        let p = rx_audio.progress();
                        report(RecvEvent::Status(Box::new(RecvStatus {
                            seconds: samples as f64 / FS as f64,
                            level: s.level,
                            messages: s.messages,
                            since_heard: last_heard.map(|at| (samples - at) as f64 / FS as f64),
                            recent: recent.len() as u32,
                            name: p.as_ref().and_then(|p| p.name.clone()),
                            size: p.as_ref().and_then(|p| p.size.map(|s| s as u64)),
                            received: p.as_ref().map_or(0, |p| p.received),
                            needed: p.as_ref().and_then(|p| p.needed),
                            refused: p.as_ref().is_some_and(|p| p.state == sono::transfer::State::Refused),
                        })));
                    }
                }
            })
            .expect("receiver thread");
        RecvAudio { tx, ring, rate }
    }

    /// Microphone samples (mono, any block size) at `rate` Hz.
    pub fn push(&self, samples: Vec<f32>, rate: u32) {
        let _ = self.tx.send(Msg::Samples(samples, rate));
    }

    pub fn stop(&self) {
        let _ = self.tx.send(Msg::Stop);
    }
}

impl Drop for RecvAudio {
    fn drop(&mut self) {
        self.stop();
    }
}
