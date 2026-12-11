//! Streaming receiver front end (PROTOCOL §11.6): microphone samples in, packets out.
//!
//! 1. Detection: M(t) = 2 Σ x[t+i] x[t+i+N] / Σ (x[t+i]² + x[t+i+N]²) is close to 1 on the
//!    repeated preamble whatever the room does.
//! 2. Timing: a matched filter with P | P near the detection gives the strongest path.
//! 3. The clock offset is measured and the frame read again at the sender's rate.
//! 4. Flywheel: after a frame, the next one is expected FRAME_LEN later.

use crate::codec::{decode_frame, Decoded};
use crate::fft::fft;
use crate::music::preamble_gains;
use crate::phy::{demodulate_frame, Demodulated, C, CP, FRAME_LEN, K0, N};
use crate::phy::pre_phases;
use crate::resample::interpolate;
use std::f64::consts::PI;
use std::sync::OnceLock;

pub const THRESHOLD: f64 = 0.4;
const FLY: i64 = 192;
const TL: usize = 2 * N;

fn template() -> &'static [f32] {
    static T: OnceLock<Vec<f32>> = OnceLock::new();
    T.get_or_init(|| {
        let g = preamble_gains();
        let mut re = vec![0.0; N];
        let mut im = vec![0.0; N];
        for q in 0..C {
            let k = K0 + q;
            let a = pre_phases()[q] as f64 * PI / 2.0;
            re[k] = g[q] * a.cos();
            im[k] = g[q] * a.sin();
            re[N - k] = re[k];
            im[N - k] = -im[k];
        }
        fft(&mut re, &mut im, true);
        let t: Vec<f64> = (0..TL).map(|i| re[i % N]).collect();
        let norm = t.iter().map(|v| v * v).sum::<f64>().sqrt();
        t.iter().map(|v| (v / norm) as f32).collect()
    })
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub frames: u64,
    pub false_starts: u64,
    pub packets: u64,
    pub good_packets: u64,
    pub snr: Option<f64>,
    pub drift: Option<f64>,
    /// RMS of the last samples pushed
    pub level: f64,
    /// highest M(t) of the last push
    pub metric: f64,
}

pub struct FrameRead {
    /// absolute sample index of the preamble
    pub at: i64,
    pub modulation: u8,
    pub rate: u8,
    pub snr: f64,
    pub drift: f64,
    pub packets: Vec<Decoded>,
}

struct Search {
    lo: i64,
    hi: i64,
    fly: bool,
}

struct Run {
    best: f64,
    best_at: i64,
}

pub struct Listener {
    buf: Vec<f32>,
    base: i64,
    t: i64,
    sums: Option<(f64, f64)>,
    run: Option<Run>,
    block_until: i64,
    queue: Vec<Search>,
    drift: Option<f64>,
    pub stats: Stats,
}

impl Default for Listener {
    fn default() -> Self {
        Self::new()
    }
}

impl Listener {
    pub fn new() -> Self {
        Listener { buf: Vec::new(), base: 0, t: 0, sums: None, run: None, block_until: 0, queue: Vec::new(), drift: None, stats: Stats::default() }
    }

    fn end(&self) -> i64 {
        self.base + self.buf.len() as i64
    }

    /// Feed 48 kHz mono samples; returns the frames read.
    pub fn push(&mut self, samples: &[f32]) -> Vec<FrameRead> {
        self.buf.extend_from_slice(samples);
        if !samples.is_empty() {
            self.stats.level = (samples.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / samples.len() as f64).sqrt();
        }
        self.stats.metric = 0.0;
        let mut out = Vec::new();
        self.scan(&mut out);
        self.drain(&mut out);
        self.trim();
        out
    }

    fn trim(&mut self) {
        let mut keep = self.t - 4 * N as i64;
        for q in &self.queue {
            keep = keep.min(q.lo - 1024);
        }
        let drop = keep - self.base;
        if drop > FRAME_LEN as i64 {
            self.buf.drain(..drop as usize);
            self.base += drop;
        }
    }

    fn scan(&mut self, out: &mut Vec<FrameRead>) {
        while self.t + 2 * (N as i64) < self.end() {
            self.drain(out);
            let t = self.t;
            let o = (t - self.base) as usize;
            if self.sums.is_none() || t & 4095 == 0 {
                let (mut p, mut e) = (0.0, 0.0);
                for i in 0..N {
                    let a = self.buf[o + i] as f64;
                    let b = self.buf[o + i + N] as f64;
                    p += a * b;
                    e += a * a + b * b;
                }
                self.sums = Some((p, e));
            }
            let (p, e) = self.sums.unwrap();
            let m = if e > 1e-10 { 2.0 * p / e } else { 0.0 };
            if m > self.stats.metric {
                self.stats.metric = m;
            }
            self.detect(t, m);
            let a0 = self.buf[o] as f64;
            let b0 = self.buf[o + N] as f64;
            let b1 = self.buf[o + 2 * N] as f64;
            self.sums = Some((p + b0 * b1 - a0 * b0, e + b1 * b1 - a0 * a0));
            self.t += 1;
        }
    }

    fn detect(&mut self, t: i64, m: f64) {
        if t < self.block_until {
            self.run = None;
            return;
        }
        if m >= THRESHOLD {
            match &mut self.run {
                None => self.run = Some(Run { best: m, best_at: t }),
                Some(r) => {
                    if m > r.best {
                        r.best = m;
                        r.best_at = t;
                    }
                }
            }
            if t - self.run.as_ref().unwrap().best_at < (CP + 512) as i64 {
                return;
            }
        }
        if let Some(r) = self.run.take() {
            self.queue.push(Search { lo: r.best_at - CP as i64 - 1024, hi: r.best_at + 1024, fly: false });
            self.queue.sort_by_key(|s| s.lo);
            self.block_until = r.best_at + 2 * N as i64;
        }
    }

    fn drain(&mut self, out: &mut Vec<FrameRead>) {
        while !self.queue.is_empty() && self.queue[0].hi + FRAME_LEN as i64 + 64 <= self.end() {
            let q = self.queue.remove(0);
            if let Some(f) = self.read(q) {
                out.push(f);
            }
        }
    }

    fn align(&self, lo: i64, hi: i64) -> i64 {
        let tpl = template();
        let mut best = f64::NEG_INFINITY;
        let mut at = lo;
        for p in lo..=hi {
            let o = (p + CP as i64 - self.base) as usize;
            let mut c = 0.0f32;
            for i in 0..TL {
                c += self.buf[o + i] * tpl[i];
            }
            if c as f64 > best {
                best = c as f64;
                at = p;
            }
        }
        at
    }

    fn demod_at(&self, p: i64, ppm: f64) -> Option<Demodulated> {
        let local = (p - self.base) as usize;
        if ppm.abs() <= 3.0 {
            return demodulate_frame(&self.buf, local);
        }
        let step = 1.0 + ppm * 1e-6;
        let seg = interpolate(&self.buf, local as f64 - 256.0 * step, step, FRAME_LEN + 512);
        demodulate_frame(&seg, 256).map(|mut r| {
            r.drift += ppm;
            r
        })
    }

    fn read(&mut self, q: Search) -> Option<FrameRead> {
        if q.lo + (CP as i64) < self.base {
            return None;
        }
        let p = self.align(q.lo, q.hi);
        let prior = self.drift.unwrap_or(0.0);
        let mut r = self.demod_at(p, prior);
        if let Some(first) = &r {
            if (first.drift - prior).abs() > 3.0 {
                if let Some(r2) = self.demod_at(p, first.drift) {
                    if r2.snr > first.snr {
                        r = Some(r2);
                    }
                }
            }
        }
        // a false start can pass the 8-bit header check (1 in 256): a frame with an impossible
        // clock offset, or with no good packet at a negative SNR, is not a frame. Only frames
        // that delivered a packet teach the clock offset.
        let decoded = r.filter(|r| r.drift.abs() <= 1000.0).map(|r| {
            let packets = decode_frame(r.header.modulation, r.header.rate, &r.llr);
            (r, packets)
        });
        let (r, packets) = match decoded {
            Some((r, packets)) if packets.iter().any(|k| k.ok) || r.snr >= 0.0 => (r, packets),
            _ => {
                if !q.fly {
                    self.stats.false_starts += 1;
                }
                return None;
            }
        };
        let good = packets.iter().filter(|k| k.ok).count();
        if good > 0 {
            self.drift = Some(match self.drift {
                Some(d) if (r.drift - d).abs() <= 50.0 => 0.7 * d + 0.3 * r.drift,
                _ => r.drift,
            });
        }
        self.stats.frames += 1;
        self.stats.snr = Some(r.snr);
        self.stats.drift = Some(r.drift);
        let e = p + (FRAME_LEN as f64 * (1.0 + r.drift * 1e-6)).round() as i64;
        self.queue.push(Search { lo: e - FLY, hi: e + FLY, fly: true });
        self.queue.sort_by_key(|s| s.lo);
        self.block_until = self.block_until.max(e + 2 * N as i64);
        self.stats.packets += packets.len() as u64;
        self.stats.good_packets += good as u64;
        Some(FrameRead { at: p, modulation: r.header.modulation, rate: r.header.rate, snr: r.snr, drift: r.drift, packets })
    }
}
