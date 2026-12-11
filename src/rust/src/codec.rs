//! Packets <-> coded bits of one frame (PROTOCOL §7): Reed–Solomon codewords interleaved byte by
//! byte, the convolutional code, a bit interleaver over the whole frame, whitening.

use crate::conv::{coded_length, encode as conv_encode, info_capacity, viterbi};
use crate::packet::{packet_intact, PKT_OVERHEAD};
use crate::phy::frame_bits;
use crate::rs;
use crate::util::Rng;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Packet payload bytes, the same in every mode (§8.1).
pub const PACKET_T: usize = 168;
pub const RS_MIN_NSYM: usize = 16;

pub struct Layout {
    pub modulation: u8,
    pub rate: u8,
    pub bc: usize,
    pub m: usize,
    pub n: usize,
    pub k: usize,
    pub nsym: usize,
    pub t: usize,
    pub info_bits: usize,
    pub perm: Vec<u32>,
    pub whiten: Vec<u8>,
}

/// Frame layout of a modulation (1–4) and code rate (0–3), §7.1.
pub fn layout(modulation: u8, rate: u8) -> Arc<Layout> {
    static CACHE: OnceLock<Mutex<HashMap<u8, Arc<Layout>>>> = OnceLock::new();
    let key = modulation * 4 + rate;
    let mut map = CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap();
    map.entry(key)
        .or_insert_with(|| {
            let bc = frame_bits(modulation);
            let bytes = info_capacity(bc, rate as usize) / 8;
            let t = PACKET_T;
            let k = t + PKT_OVERHEAD;
            let mut m = bytes / (k + RS_MIN_NSYM);
            if bytes / m > 255 {
                m = bytes.div_ceil(255);
            }
            let n = bytes / m;
            let mut perm: Vec<u32> = (0..bc as u32).collect();
            let mut r = Rng::new(0x50c0_de10 + key as u32);
            for i in (1..bc).rev() {
                let j = r.next() as usize % (i + 1);
                perm.swap(i, j);
            }
            let mut w = Rng::new(0x50c0_de20);
            let mut whiten = vec![0u8; bc];
            let mut i = 0;
            while i < bc {
                let v = w.next();
                for b in 0..32 {
                    if i + b < bc {
                        whiten[i + b] = ((v >> b) & 1) as u8;
                    }
                }
                i += 32;
            }
            Arc::new(Layout { modulation, rate, bc, m, n, k, nsym: n - k, t, info_bits: m * n * 8, perm, whiten })
        })
        .clone()
}

/// Coded bits (carrier order) of a frame carrying the layout's m packets of k bytes.
pub fn encode_frame(modulation: u8, rate: u8, packets: &[Vec<u8>]) -> Vec<u8> {
    let l = layout(modulation, rate);
    assert_eq!(packets.len(), l.m, "a frame holds {} packets", l.m);
    let mut bytes = vec![0u8; l.m * l.n];
    for (c, msg) in packets.iter().enumerate() {
        assert_eq!(msg.len(), l.k);
        let cw = rs::encode(msg, l.nsym);
        for j in 0..l.n {
            bytes[j * l.m + c] = cw[j];
        }
    }
    let info: Vec<u8> = (0..l.info_bits).map(|i| (bytes[i >> 3] >> (7 - (i & 7))) & 1).collect();
    let coded = conv_encode(&info, rate as usize);
    let mut out = vec![0u8; l.bc];
    for (i, &b) in coded.iter().enumerate() {
        out[l.perm[i] as usize] = b;
    }
    for i in 0..l.bc {
        out[i] ^= l.whiten[i];
    }
    out
}

pub struct Decoded {
    pub ok: bool,
    pub bytes: Option<Vec<u8>>,
}

/// Packets of a demodulated frame from its soft bits (carrier order).
pub fn decode_frame(modulation: u8, rate: u8, llr: &[f32]) -> Vec<Decoded> {
    let l = layout(modulation, rate);
    let used = coded_length(l.info_bits, rate as usize);
    let soft: Vec<f64> = (0..used)
        .map(|i| {
            let p = l.perm[i] as usize;
            let v = llr[p] as f64;
            if l.whiten[p] == 1 {
                -v
            } else {
                v
            }
        })
        .collect();
    let info = viterbi(&soft, l.info_bits, rate as usize);
    let mut bytes = vec![0u8; l.m * l.n];
    for (i, &b) in info.iter().enumerate() {
        if b == 1 {
            bytes[i >> 3] |= 0x80 >> (i & 7);
        }
    }
    (0..l.m)
        .map(|c| {
            let mut cw: Vec<u8> = (0..l.n).map(|j| bytes[j * l.m + c]).collect();
            let ok = rs::decode(&mut cw, l.nsym, &[]).is_some() && packet_intact(&cw[..l.k]);
            Decoded { ok, bytes: if ok { Some(cw[..l.k].to_vec()) } else { None } }
        })
        .collect()
}
