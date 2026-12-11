//! The physical layer (PROTOCOL §4–§6): OFDM frames over sound, differential PSK in time.
//!
//! A frame is `[CP | P | P] [header symbol] [D data symbols]`, every symbol CP + N samples at
//! 48 kHz, carriers K0 … K0 + C − 1 (1.5–9 kHz). Data is the phase change of each carrier from
//! one symbol to the next, so the room, the loudspeaker and the microphone cancel out.

use crate::fft::fft;
use crate::util::Rng;
use std::f64::consts::PI;
use std::sync::OnceLock;

pub const FS: usize = 48_000;
pub const N: usize = 4096;
pub const CP: usize = 1024;
pub const NS: usize = N + CP;
pub const K0: usize = 128;
pub const C: usize = 640;
pub const D: usize = 16;
/// Cross-fade between symbols (6.7 ms), inside the next symbol's cyclic prefix (§4.5).
pub const RAMP: usize = 320;
pub const PRE_LEN: usize = CP + 2 * N;
pub const FRAME_LEN: usize = PRE_LEN + (1 + D) * NS;
/// Receiver: FFT windows start this many samples before the nominal body (§11.6).
pub const BACKOFF: usize = CP / 2;
pub const HDR_BITS: usize = 16;

/// Bits per carrier and symbol of a modulation (1 DBPSK … 4 D16PSK), or 0 if unknown.
pub fn mod_bits(m: u8) -> usize {
    if (1..=4).contains(&m) {
        m as usize
    } else {
        0
    }
}

pub fn mod_name(m: u8) -> &'static str {
    ["?", "DBPSK", "DQPSK", "D8PSK", "D16PSK"][mod_bits(m)]
}

/// Coded bits carried by the data symbols of one frame.
pub fn frame_bits(m: u8) -> usize {
    D * C * mod_bits(m)
}

/// Comfort gain at frequency f (§6.2): −6 dB per octave and a 7 dB dip around 3.2 kHz.
pub fn comfort_gain(f: f64) -> f64 {
    let tilt = 1500.0 / f;
    let o = (f / 3200.0).log2();
    let dip = 7.0 * (-(o * o) / (2.0 * 0.55 * 0.55)).exp();
    tilt * 10f64.powf(-dip / 20.0)
}

pub fn carrier_freq(q: usize) -> f64 {
    ((K0 + q) * FS) as f64 / N as f64
}

pub fn gains() -> &'static [f64] {
    static G: OnceLock<Vec<f64>> = OnceLock::new();
    G.get_or_init(|| (0..C).map(|q| comfort_gain(carrier_freq(q))).collect())
}

/// RMS of a body made with the comfort gains (and with any shape of the same power).
fn rms_unit() -> f64 {
    (2.0 * gains().iter().map(|g| g * g).sum::<f64>()).sqrt()
}

pub fn pre_phases() -> &'static [u8] {
    static P: OnceLock<Vec<u8>> = OnceLock::new();
    P.get_or_init(|| {
        let mut r = Rng::new(0x50c0_de01);
        (0..C).map(|_| (r.next() & 3) as u8).collect()
    })
}

fn hdr_whiten() -> &'static [u8] {
    static W: OnceLock<Vec<u8>> = OnceLock::new();
    W.get_or_init(|| {
        let mut r = Rng::new(0x50c0_de02);
        (0..C).map(|_| (r.next() & 1) as u8).collect()
    })
}

/// CRC-8, polynomial 0x07, initial value 0 (Appendix A.3).
pub fn crc8(b: u8) -> u8 {
    let mut c = b;
    for _ in 0..8 {
        c = if c & 0x80 != 0 { (c << 1) ^ 0x07 } else { c << 1 };
    }
    c
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub modulation: u8,
    pub rate: u8,
}

pub fn pack_header(h: Header) -> [u8; 2] {
    let b0 = ((h.modulation & 7) << 3) | ((h.rate & 3) << 1);
    [b0, crc8(b0)]
}

pub fn unpack_header(b0: u8, b1: u8) -> Option<Header> {
    if crc8(b0) != b1 {
        return None;
    }
    let m = (b0 >> 3) & 7;
    if b0 >> 6 != 0 || !(1..=4).contains(&m) || b0 & 1 != 0 {
        return None;
    }
    Some(Header { modulation: m, rate: (b0 >> 1) & 3 })
}

fn header_bit(hdr: &[u8; 2], q: usize) -> u8 {
    let i = q % HDR_BITS;
    ((hdr[i >> 3] >> (7 - (i & 7))) & 1) ^ hdr_whiten()[q]
}

fn gray(v: usize) -> usize {
    v ^ (v >> 1)
}

fn inv_gray(bits: usize) -> Vec<usize> {
    let mut t = vec![0; 1 << bits];
    for p in 0..1 << bits {
        t[gray(p)] = p;
    }
    t
}

// ---- modulator -------------------------------------------------------------------------------

fn body(phases: &[f64], gains: &[f64], out: &mut [f64]) {
    let mut re = vec![0.0; N];
    let mut im = vec![0.0; N];
    for q in 0..C {
        let k = K0 + q;
        re[k] = gains[q] * phases[q].cos();
        im[k] = gains[q] * phases[q].sin();
        re[N - k] = re[k];
        im[N - k] = -im[k];
    }
    fft(&mut re, &mut im, true);
    out.copy_from_slice(&re);
}

fn ramp() -> &'static [f64] {
    static R: OnceLock<Vec<f64>> = OnceLock::new();
    R.get_or_init(|| (0..RAMP).map(|i| 0.5 - 0.5 * (PI * (i as f64 + 0.5) / RAMP as f64).cos()).collect())
}

fn add_segment(out: &mut [f64], at: usize, body: &[f64], len: usize, scale: f64) {
    let w = ramp();
    for i in 0..len + RAMP {
        let mut g = scale;
        if i < RAMP {
            g *= w[i];
        } else if i >= len {
            g *= w[len + RAMP - 1 - i];
        }
        if at + i < out.len() {
            out[at + i] += g * body[(i + N - CP) % N];
        }
    }
}

/// Amplitudes of a frame: `pre` for the preamble and header, `data(s)` for data symbol s.
pub struct Shape<'a> {
    pub pre: &'a [f64],
    pub data: &'a dyn Fn(usize) -> &'a [f64],
}

/// Samples of one frame: FRAME_LEN + RAMP values (the last RAMP overlap the next frame).
/// `bits`: frame_bits(modulation) coded bits, 0/1, carrier order (§4.4). `level`: output RMS.
pub fn modulate_frame(h: Header, bits: &[u8], level: f64, shape: Option<&Shape>) -> Vec<f32> {
    let nb = mod_bits(h.modulation);
    let m = 1usize << nb;
    let mut out = vec![0.0f64; FRAME_LEN + RAMP];
    let scale = level / rms_unit();
    let g = gains();
    let pre = shape.map(|s| s.pre).unwrap_or(g);
    let mut ph: Vec<f64> = pre_phases().iter().map(|&p| p as f64 * PI / 2.0).collect();
    let mut buf = vec![0.0; N];
    body(&ph, pre, &mut buf);
    add_segment(&mut out, 0, &buf, PRE_LEN, scale);
    let mut at = PRE_LEN;
    let hdr = pack_header(h);
    for q in 0..C {
        if header_bit(&hdr, q) == 1 {
            ph[q] += PI;
        }
    }
    body(&ph, pre, &mut buf);
    add_segment(&mut out, at, &buf, NS, scale);
    at += NS;
    let inv = inv_gray(nb);
    for s in 0..D {
        for q in 0..C {
            let o = (s * C + q) * nb;
            let mut v = 0;
            for b in 0..nb {
                v = (v << 1) | bits[o + b] as usize;
            }
            ph[q] += inv[v] as f64 * 2.0 * PI / m as f64;
        }
        let gs = shape.map(|sh| (sh.data)(s)).unwrap_or(g);
        body(&ph, gs, &mut buf);
        add_segment(&mut out, at, &buf, NS, scale);
        at += NS;
    }
    out.iter().map(|&v| v.clamp(-1.0, 1.0) as f32).collect()
}

// ---- demodulator -----------------------------------------------------------------------------

struct Carriers {
    fr: Vec<f64>,
    fi: Vec<f64>,
}

impl Carriers {
    fn new() -> Self {
        Carriers { fr: vec![0.0; N], fi: vec![0.0; N] }
    }

    /// Carriers of N samples at x[start..], as if the window started `tau` samples later.
    fn read(&mut self, x: &[f32], start: usize, tau: f64, re: &mut [f64], im: &mut [f64]) {
        for i in 0..N {
            self.fr[i] = x[start + i] as f64;
            self.fi[i] = 0.0;
        }
        fft(&mut self.fr, &mut self.fi, false);
        for q in 0..C {
            let k = K0 + q;
            let a = 2.0 * PI * k as f64 * tau / N as f64;
            let (s, c) = a.sin_cos();
            re[q] = self.fr[k] * c - self.fi[k] * s;
            im[q] = self.fr[k] * s + self.fi[k] * c;
        }
    }
}

fn wrap(a: f64) -> f64 {
    let mut a = a % (2.0 * PI);
    if a > PI {
        a -= 2.0 * PI;
    } else if a < -PI {
        a += 2.0 * PI;
    }
    a
}

pub struct Demodulated {
    pub header: Header,
    /// soft values of the coded bits, carrier order; > 0: more likely 0
    pub llr: Vec<f32>,
    /// SNR measured on the header symbol (dB)
    pub snr: f64,
    /// clock offset between the devices (ppm)
    pub drift: f64,
}

/// Demodulate the frame whose preamble starts at x[p] (x must hold p + FRAME_LEN − BACKOFF samples).
/// None when the header does not check.
pub fn demodulate_frame(x: &[f32], p: usize) -> Option<Demodulated> {
    if p + FRAME_LEN > x.len() + BACKOFF {
        return None;
    }
    let mut cw = Carriers::new();
    let (mut pr, mut pi) = (vec![0.0; C], vec![0.0; C]);
    let (mut cr, mut ci) = (vec![0.0; C], vec![0.0; C]);
    let b0 = p + CP - BACKOFF;
    cw.read(x, b0, 0.0, &mut cr, &mut ci);
    cw.read(x, b0 + N, 0.0, &mut pr, &mut pi);
    let (mut num, mut den) = (0.0, 0.0);
    for q in 0..C {
        let zr = pr[q] * cr[q] + pi[q] * ci[q];
        let zi = pi[q] * cr[q] - pr[q] * ci[q];
        let w = zr.hypot(zi);
        let k = (K0 + q) as f64;
        num += w * k * zi.atan2(zr);
        den += w * k * k;
    }
    if den <= 0.0 {
        return None;
    }
    let mut rate = -(num / den) / (2.0 * PI);
    if !rate.is_finite() || rate.abs() > 1e-3 {
        rate = 0.0;
    }
    let p2 = (b0 + N) as f64;
    let sym_start = |s: usize| p + PRE_LEN + s * NS + CP - BACKOFF;
    let in_range = |start: usize, sh: i64| {
        let a = start as i64 + sh;
        a >= 0 && (a as usize) + N <= x.len()
    };

    // header
    let mut tau = (sym_start(0) as f64 - p2) * rate;
    let mut sh = tau.round() as i64;
    if !in_range(sym_start(0), sh) {
        return None;
    }
    cw.read(x, (sym_start(0) as i64 + sh) as usize, tau - sh as f64, &mut cr, &mut ci);
    let mut soft = [0.0f64; HDR_BITS];
    for q in 0..C {
        let v = cr[q] * pr[q] + ci[q] * pi[q];
        soft[q % HDR_BITS] += if hdr_whiten()[q] == 1 { -v } else { v };
    }
    let mut hb = [0u8; 2];
    for i in 0..HDR_BITS {
        if soft[i] < 0.0 {
            hb[i >> 3] |= 0x80 >> (i & 7);
        }
    }
    let header = unpack_header(hb[0], hb[1])?;
    let (mut sig, mut noi) = (0.0, 0.0);
    for q in 0..C {
        let sgn = if header_bit(&hb, q) == 1 { -1.0 } else { 1.0 };
        sig += (cr[q] * pr[q] + ci[q] * pi[q]) * sgn;
        let im = ci[q] * pr[q] - cr[q] * pi[q];
        noi += im * im;
    }
    sig /= C as f64;
    let snr = 10.0 * ((sig * sig) / (2.0 * noi / C as f64).max(1e-30)).log10();
    std::mem::swap(&mut pr, &mut cr);
    std::mem::swap(&mut pi, &mut ci);

    // data symbols, timing tracked symbol by symbol
    let nb = mod_bits(header.modulation);
    let m = 1usize << nb;
    let step = 2.0 * PI / m as f64;
    let mut zre = vec![0.0; D * C];
    let mut zim = vec![0.0; D * C];
    let mut rate_sym = rate * NS as f64;
    let (mut pow_r, mut pow_i) = (vec![0.0; C], vec![0.0; C]);
    for s in 0..D {
        tau += rate_sym;
        sh = tau.round() as i64;
        if !in_range(sym_start(s + 1), sh) {
            return None;
        }
        cw.read(x, (sym_start(s + 1) as i64 + sh) as usize, tau - sh as f64, &mut cr, &mut ci);
        // 1. blind slope: z^M has no data left; carriers 1, 4, 16, 64 apart
        for q in 0..C {
            let mut mr = cr[q] * pr[q] + ci[q] * pi[q];
            let mut mi = ci[q] * pr[q] - cr[q] * pi[q];
            let mut j = 1;
            while j < m {
                let t = mr * mr - mi * mi;
                mi = 2.0 * mr * mi;
                mr = t;
                j <<= 1;
            }
            let g = mr.hypot(mi).sqrt();
            let g = if g > 0.0 { g } else { 1.0 };
            pow_r[q] = mr / g;
            pow_i[q] = mi / g;
        }
        let mut slope0 = 0.0;
        let mut d = 1;
        while d < C / 2 {
            let (mut ar, mut ai) = (0.0, 0.0);
            for q in d..C {
                ar += pow_r[q] * pow_r[q - d] + pow_i[q] * pow_i[q - d];
                ai += pow_i[q] * pow_r[q - d] - pow_r[q] * pow_i[q - d];
            }
            let phi = ai.atan2(ar);
            let want = (m * d) as f64 * slope0;
            slope0 = (phi + 2.0 * PI * ((want - phi) / (2.0 * PI)).round()) / (m * d) as f64;
            d *= 4;
        }
        // 2. decision-directed fit around the prediction and around the blind slope
        let mut dt = 0.0;
        let mut best_q = f64::NEG_INFINITY;
        let starts: &[f64] = if slope0 == 0.0 { &[0.0] } else { &[0.0, slope0] };
        for &st in starts {
            let (mut snum, mut sden) = (0.0, 0.0);
            for q in 0..C {
                let zr = cr[q] * pr[q] + ci[q] * pi[q];
                let zi = ci[q] * pr[q] - cr[q] * pi[q];
                let k = (K0 + q) as f64;
                let ang = wrap(zi.atan2(zr) - st * k);
                let res = wrap(ang - (ang / step).round() * step) + st * k;
                let w = zr.hypot(zi);
                snum += w * k * res;
                sden += w * k * k;
            }
            let slope = if sden > 0.0 { snum / sden } else { 0.0 };
            let mut qv = 0.0;
            for q in 0..C {
                let zr = cr[q] * pr[q] + ci[q] * pi[q];
                let zi = ci[q] * pr[q] - cr[q] * pi[q];
                qv += zr.hypot(zi) * (m as f64 * (zi.atan2(zr) - slope * (K0 + q) as f64)).cos();
            }
            if qv > best_q {
                best_q = qv;
                dt = -slope * (N as f64 / (2.0 * PI));
            }
        }
        if !(dt.abs() < N as f64 / (4 * m) as f64) {
            dt = 0.0;
        }
        tau += dt;
        rate_sym += 0.25 * dt;
        for q in 0..C {
            let a = 2.0 * PI * dt * (K0 + q) as f64 / N as f64;
            let (sn, c) = a.sin_cos();
            let xr = cr[q] * c - ci[q] * sn;
            ci[q] = cr[q] * sn + ci[q] * c;
            cr[q] = xr;
            let o = s * C + q;
            zre[o] = cr[q] * pr[q] + ci[q] * pi[q];
            zim[o] = ci[q] * pr[q] - cr[q] * pi[q];
        }
        std::mem::swap(&mut pr, &mut cr);
        std::mem::swap(&mut pi, &mut ci);
    }

    // reliability of each carrier: mean amplitude over the variance of the decision error
    let mut weight = vec![0.0; C];
    for q in 0..C {
        let (mut a, mut e) = (0.0, 0.0);
        for s in 0..D {
            let o = s * C + q;
            let mag = zre[o].hypot(zim[o]);
            let t = (zim[o].atan2(zre[o]) / step).round() * step;
            let dr = zre[o] - mag * t.cos();
            let di = zim[o] - mag * t.sin();
            a += mag;
            e += dr * dr + di * di + 1e-30;
        }
        weight[q] = (a / D as f64) / (2.0 * e / D as f64);
    }
    let cos_t: Vec<f64> = (0..m).map(|i| (i as f64 * step).cos()).collect();
    let sin_t: Vec<f64> = (0..m).map(|i| (i as f64 * step).sin()).collect();
    let mut llr = vec![0.0f32; frame_bits(header.modulation)];
    let mut corr = vec![0.0; m];
    for s in 0..D {
        for q in 0..C {
            let o = s * C + q;
            for i in 0..m {
                corr[i] = zre[o] * cos_t[i] + zim[o] * sin_t[i];
            }
            for b in 0..nb {
                let (mut m0, mut m1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
                for i in 0..m {
                    if (gray(i) >> (nb - 1 - b)) & 1 == 1 {
                        m1 = m1.max(corr[i]);
                    } else {
                        m0 = m0.max(corr[i]);
                    }
                }
                llr[o * nb + b] = ((m0 - m1) * weight[q]) as f32;
            }
        }
    }
    Some(Demodulated { header, llr, snr, drift: rate_sym / NS as f64 * 1e6 })
}
