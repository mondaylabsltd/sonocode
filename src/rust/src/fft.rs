//! In-place radix-2 complex FFT on split real/imaginary arrays, with cached plans.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

struct Plan {
    rev: Vec<u32>,
    cos: Vec<f64>,
    sin: Vec<f64>,
}

fn plan(n: usize) -> Arc<Plan> {
    static PLANS: OnceLock<Mutex<HashMap<usize, Arc<Plan>>>> = OnceLock::new();
    let plans = PLANS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = plans.lock().unwrap();
    map.entry(n)
        .or_insert_with(|| {
            assert!(n >= 2 && n.is_power_of_two(), "FFT size must be a power of two");
            let bits = n.trailing_zeros();
            let rev = (0..n as u32).map(|i| i.reverse_bits() >> (32 - bits)).collect();
            let cos = (0..n / 2).map(|i| (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos()).collect();
            let sin = (0..n / 2).map(|i| (2.0 * std::f64::consts::PI * i as f64 / n as f64).sin()).collect();
            Arc::new(Plan { rev, cos, sin })
        })
        .clone()
}

/// Forward transform (e^{-j}) unless `inverse`; the inverse is not scaled.
pub fn fft(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    let p = plan(n);
    for i in 0..n {
        let j = p.rev[i] as usize;
        if j > i {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let sgn = if inverse { 1.0 } else { -1.0 };
    let mut size = 2;
    while size <= n {
        let half = size / 2;
        let step = n / size;
        let mut start = 0;
        while start < n {
            let mut t = 0;
            for k in 0..half {
                let wr = p.cos[t];
                let wi = sgn * p.sin[t];
                let a = start + k;
                let b = a + half;
                let xr = re[b] * wr - im[b] * wi;
                let xi = re[b] * wi + im[b] * wr;
                re[b] = re[a] - xr;
                im[b] = im[a] - xi;
                re[a] += xr;
                im[a] += xi;
                t += step;
            }
            start += size;
        }
        size <<= 1;
    }
}
