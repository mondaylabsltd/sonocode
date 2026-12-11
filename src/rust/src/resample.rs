//! Windowed-sinc interpolation: converting between 48 kHz (all that ggwave sees and makes
//! here) and a microphone or speaker running at another rate.

use std::sync::OnceLock;

const TAPS: usize = 16;
const PHASES: usize = 256;
const BETA: f64 = 7.0;

fn bessel0(x: f64) -> f64 {
    let (mut s, mut t) = (1.0, 1.0);
    for k in 1..30 {
        t *= (x / (2.0 * k as f64)).powi(2);
        s += t;
    }
    s
}

fn table(cutoff: f64) -> Vec<f32> {
    let i0 = bessel0(BETA);
    let mut t = vec![0.0f32; (PHASES + 1) * 2 * TAPS];
    for ph in 0..=PHASES {
        let frac = ph as f64 / PHASES as f64;
        for k in 0..2 * TAPS {
            let d = (k as f64 - (TAPS as f64 - 1.0)) - frac;
            let w = bessel0(BETA * (1.0 - (d / TAPS as f64).powi(2)).max(0.0).sqrt()) / i0;
            let s = if d == 0.0 { cutoff } else { (std::f64::consts::PI * d * cutoff).sin() / (std::f64::consts::PI * d) };
            t[ph * 2 * TAPS + k] = (s * w) as f32;
        }
    }
    t
}

fn full_band() -> &'static [f32] {
    static T: OnceLock<Vec<f32>> = OnceLock::new();
    T.get_or_init(|| table(1.0))
}

fn interp(x: &[f32], t: &[f32], pos: f64) -> f32 {
    let i = pos.floor();
    let ph = ((pos - i) * PHASES as f64).round() as usize;
    let base = ph * 2 * TAPS;
    let lo = i as i64 - TAPS as i64 + 1;
    let mut acc = 0.0f32;
    for k in 0..2 * TAPS {
        let idx = lo + k as i64;
        if idx >= 0 && (idx as usize) < x.len() {
            acc += x[idx as usize] * t[base + k];
        }
    }
    acc
}

/// out[j] = x at position start + j·step, j < count (zeros outside x).
pub fn interpolate(x: &[f32], start: f64, step: f64, count: usize) -> Vec<f32> {
    let t = full_band();
    (0..count).map(|j| interp(x, t, start + j as f64 * step)).collect()
}

/// Streaming rate converter (for example 44 100 -> 48 000 Hz).
pub struct RateConverter {
    step: f64,
    table: Vec<f32>,
    buf: Vec<f32>,
    pos: f64,
}

impl RateConverter {
    pub fn new(from: f64, to: f64) -> Self {
        RateConverter { step: from / to, table: table((to / from).min(1.0) * 0.96), buf: Vec::new(), pos: TAPS as f64 }
    }

    pub fn push(&mut self, samples: &[f32]) -> Vec<f32> {
        self.buf.extend_from_slice(samples);
        let mut out = Vec::new();
        while self.pos + (TAPS + 1) as f64 <= self.buf.len() as f64 {
            out.push(interp(&self.buf, &self.table, self.pos));
            self.pos += self.step;
        }
        let drop = (self.pos.floor() as usize).saturating_sub(TAPS);
        if drop > 0 {
            self.buf.drain(..drop);
            self.pos -= drop as f64;
        }
        out
    }
}
