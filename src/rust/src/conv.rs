//! Convolutional code K = 7, generators 0o171 and 0o133, punctured to rate 1/2, 2/3, 3/4 or 5/6,
//! with a soft-decision Viterbi decoder (PROTOCOL §7.3). The trellis starts in state 0 and is
//! closed by 6 zero tail bits.

pub struct Rate {
    pub name: &'static str,
    pub num: usize,
    pub den: usize,
    pub p0: &'static [u8],
    pub p1: &'static [u8],
}

pub const RATES: [Rate; 4] = [
    Rate { name: "1/2", num: 1, den: 2, p0: &[1], p1: &[1] },
    Rate { name: "2/3", num: 2, den: 3, p0: &[1, 0], p1: &[1, 1] },
    Rate { name: "3/4", num: 3, den: 4, p0: &[1, 0, 1], p1: &[1, 1, 0] },
    Rate { name: "5/6", num: 5, den: 6, p0: &[1, 0, 1, 0, 1], p1: &[1, 1, 0, 1, 0] },
];

const G0: u32 = 0o171;
const G1: u32 = 0o133;
const KM1: usize = 6;
const STATES: usize = 64;

fn out_bits(state: usize, b: usize) -> (u8, u8) {
    let reg = ((b << 6) | state) as u32;
    ((reg & G0).count_ones() as u8 & 1, (reg & G1).count_ones() as u8 & 1)
}

/// Coded bits for `info` information bits (tail included).
pub fn coded_length(info: usize, rate: usize) -> usize {
    let r = &RATES[rate];
    let p = r.p0.len();
    (0..info + KM1).map(|i| (r.p0[i % p] + r.p1[i % p]) as usize).sum()
}

/// Largest number of information bits whose coded length fits `coded` bits.
pub fn info_capacity(coded: usize, rate: usize) -> usize {
    let r = &RATES[rate];
    let mut k = (coded * r.num / r.den).saturating_sub(KM1);
    while k > 0 && coded_length(k, rate) > coded {
        k -= 1;
    }
    k
}

pub fn encode(bits: &[u8], rate: usize) -> Vec<u8> {
    let r = &RATES[rate];
    let p = r.p0.len();
    let mut out = Vec::with_capacity(coded_length(bits.len(), rate));
    let mut s = 0usize;
    for i in 0..bits.len() + KM1 {
        let b = if i < bits.len() { bits[i] as usize } else { 0 };
        let (o0, o1) = out_bits(s, b);
        if r.p0[i % p] == 1 {
            out.push(o0);
        }
        if r.p1[i % p] == 1 {
            out.push(o1);
        }
        s = (s >> 1) | (b << 5);
    }
    out
}

/// Viterbi decoding. llr[i] > 0: coded bit i is more likely 0. Returns `info` bits.
pub fn viterbi(llr: &[f64], info: usize, rate: usize) -> Vec<u8> {
    let r = &RATES[rate];
    let p = r.p0.len();
    let total = info + KM1;
    let mut outs = [(0u8, 0u8); STATES * 2];
    for s in 0..STATES {
        for b in 0..2 {
            outs[s * 2 + b] = out_bits(s, b);
        }
    }
    let neg = f64::NEG_INFINITY;
    let mut metric = [neg; STATES];
    let mut next = [neg; STATES];
    metric[0] = 0.0;
    let mut surv = vec![0u8; total * STATES];
    let mut o = 0;
    let at = |o: usize| if o < llr.len() { llr[o] } else { 0.0 };
    for i in 0..total {
        let l0 = if r.p0[i % p] == 1 {
            o += 1;
            at(o - 1)
        } else {
            0.0
        };
        let l1 = if r.p1[i % p] == 1 {
            o += 1;
            at(o - 1)
        } else {
            0.0
        };
        next.fill(neg);
        let tail = i >= info;
        for s in 0..STATES {
            let m = metric[s];
            if m == neg {
                continue;
            }
            for b in 0..if tail { 1 } else { 2 } {
                let (o0, o1) = outs[s * 2 + b];
                let bm = (if o0 == 1 { -l0 } else { l0 }) + (if o1 == 1 { -l1 } else { l1 });
                let ns = (s >> 1) | (b << 5);
                let v = m + bm;
                if v > next[ns] {
                    next[ns] = v;
                    surv[i * STATES + ns] = (s & 1) as u8;
                }
            }
        }
        std::mem::swap(&mut metric, &mut next);
    }
    let mut out = vec![0u8; info];
    let mut s = 0usize;
    for i in (0..total).rev() {
        let b = s >> 5;
        if i < info {
            out[i] = b as u8;
        }
        s = ((s << 1) & 63) | surv[i * STATES + s] as usize;
    }
    out
}
