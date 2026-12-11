// Conformance with test/vectors/sonocode-vectors.json (made by the JavaScript reference).
mod json;
use json::{parse, J};
use sono::codec::{encode_frame, layout};
use sono::conv::{encode as conv_encode, RATES};
use sono::fountain::{Decoder, Encoder};
use sono::packet::{encode_descriptor, parse_descriptor, seal_packet, write_packet_header, Descriptor};
use sono::phy::{crc8, gains, modulate_frame, pack_header, pre_phases, unpack_header, Header, Shape};
use sono::rs;
use sono::transfer::{block_plan, fountain_seed};
use sono::util::{crc16, crc32, mix32, Rng};

fn vectors() -> J {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test/vectors/sonocode-vectors.json");
    parse(&std::fs::read_to_string(path).expect("vectors"))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn bits_to_bytes(bits: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; bits.len().div_ceil(8)];
    for (i, &b) in bits.iter().enumerate() {
        if b == 1 {
            out[i >> 3] |= 0x80 >> (i & 7);
        }
    }
    out
}

// SHA-256, for the frame vectors (the crate itself has no dependencies)
fn sha256(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be,
        0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa,
        0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85,
        0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
        0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
        0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    let bitlen = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[test]
fn algorithms() {
    let v = vectors();
    let a = v.get("algorithms");
    for p in a.get("mix32").arr() {
        assert_eq!(mix32(p.at(0).u() as u32) as u64, p.at(1).u());
    }
    let r = a.get("rng");
    let mut rng = Rng::new(r.get("seed").u() as u32);
    for x in r.get("first").arr() {
        assert_eq!(rng.next() as u64, x.u());
    }
    assert_eq!(crc32(b"123456789") as u64, a.get("crc32").get("value").u());
    assert_eq!(crc16(b"123456789") as u64, a.get("crc16").get("value").u());
    for p in a.get("crc8").arr() {
        assert_eq!(crc8(p.at(0).u() as u8) as u64, p.at(1).u());
    }
}

#[test]
fn preamble_and_headers() {
    let v = vectors();
    let s: String = pre_phases().iter().map(|p| char::from(b'0' + p)).collect();
    assert_eq!(s, v.get("preamblePhases").s());
    for h in v.get("headers").get("valid").arr() {
        let hd = Header { modulation: h.get("mod").u() as u8, rate: h.get("rate").u() as u8 };
        let b = pack_header(hd);
        assert_eq!(hex(&b), h.get("bytes").s());
        assert_eq!(unpack_header(b[0], b[1]), Some(hd));
    }
    for h in v.get("headers").get("invalid").arr() {
        let b = h.get("bytes").hex();
        assert_eq!(unpack_header(b[0], b[1]), None, "{}", h.get("defect").s());
    }
}

#[test]
fn layouts_and_convolutional_code() {
    let v = vectors();
    for l in v.get("layouts").arr() {
        let x = layout(l.get("mod").u() as u8, l.get("rate").u() as u8);
        assert_eq!((x.bc, x.m, x.n, x.nsym), (l.get("Bc").u() as usize, l.get("m").u() as usize, l.get("n").u() as usize, l.get("nsym").u() as usize));
    }
    let c = v.get("convolutional");
    let info: Vec<u8> = c.get("infoBits").s().bytes().map(|b| b - b'0').collect();
    for (rate, e) in c.get("coded").arr().iter().enumerate() {
        assert_eq!(e.get("rate").s(), RATES[rate].name);
        let coded: String = conv_encode(&info, rate).iter().map(|b| char::from(b'0' + b)).collect();
        assert_eq!(coded, e.get("bits").s());
    }
}

#[test]
fn frames() {
    let v = vectors();
    for f in v.get("frames").arr() {
        let (m, r) = (f.get("mod").u() as u8, f.get("rate").u() as u8);
        let packets: Vec<Vec<u8>> = f.get("packets").arr().iter().map(|p| p.hex()).collect();
        let bits = encode_frame(m, r, &packets);
        let bytes = bits_to_bytes(&bits);
        assert_eq!(sha256(&bytes), f.get("bitsSha256").s(), "frame mod {m} rate {r}");
        if let Some(b) = f.opt("bits") {
            assert_eq!(hex(&bytes), b.s());
        }
    }
    // samples within 1e-4
    let f = v.get("frames").arr().iter().find(|f| f.get("mod").u() == 2 && f.get("rate").u() == 1).unwrap();
    let packets: Vec<Vec<u8>> = f.get("packets").arr().iter().map(|p| p.hex()).collect();
    let bits = encode_frame(2, 1, &packets);
    let g = gains();
    let data = |_s: usize| g;
    let s = modulate_frame(Header { modulation: 2, rate: 1 }, &bits, 0.25, Some(&Shape { pre: g, data: &data }));
    for at in v.get("samples").get("at").arr() {
        let o = at.get("offset").u() as usize;
        for (i, want) in at.get("values").arr().iter().enumerate() {
            let d = (s[o + i] as f64 - want.num()).abs();
            assert!(d < 1e-4, "sample {} differs by {d}", o + i);
        }
    }
}

#[test]
fn packets_descriptors_rs_fountain() {
    let v = vectors();
    let d = v.get("descriptor");
    let meta = d.get("meta");
    let desc = Descriptor {
        flags: meta.get("flags").u() as u8,
        payload_length: meta.get("payloadLength").u() as u32,
        file_size: meta.get("fileSize").u() as u32,
        crc: meta.get("crc").u() as u32,
        name: meta.get("name").s().into(),
        records: vec![],
    };
    assert_eq!(hex(&encode_descriptor(&desc, 168)), d.get("payload").s());
    for bad in v.get("invalidDescriptors").arr() {
        assert!(parse_descriptor(&bad.get("payload").hex()).is_err(), "{}", bad.get("defect").s());
    }
    let p = v.get("packet");
    let mut msg = vec![0u8; 175];
    write_packet_header(&mut msg, p.get("tid").u() as u16, p.get("sbn").u() as u32, p.get("esi").u() as u32, p.get("meta").b());
    msg[5..173].fill(7);
    seal_packet(&mut msg);
    assert_eq!(hex(&msg), p.get("bytes").s());
    let r = v.get("reedSolomon");
    assert_eq!(hex(&rs::encode(&r.get("message").hex(), r.get("nsym").u() as usize)), r.get("codeword").s());
    let f = v.get("fountain");
    let (k, t) = (f.get("K").u() as u32, f.get("T").u() as usize);
    let seed = fountain_seed(f.get("tid").u() as u16, 0);
    assert_eq!(seed as u64, f.get("seed").u());
    let src = f.get("source").hex();
    let enc = Encoder::new(&src, t, seed);
    let sym = |x: u32| {
        let mut o = vec![0u8; t];
        enc.encode(x, &mut o);
        o
    };
    for s in f.get("symbols").arr() {
        assert_eq!(hex(&sym(s.get("esi").u() as u32)), s.get("symbol").s());
    }
    for set in f.get("sets").arr() {
        let mut dec = Decoder::new(k, t, seed);
        for x in set.get("esis").arr() {
            dec.add(x.u() as u32, &sym(x.u() as u32));
        }
        assert_eq!(dec.decode().map(|o| o == src).unwrap_or(false), set.get("decodable").b());
    }
    for bp in v.get("blockPlans").arr() {
        let plan = block_plan(bp.get("L").u(), bp.get("T").u() as usize).unwrap();
        assert_eq!((plan.kt as u64, plan.z as u64), (bp.get("Kt").u(), bp.get("Z").u()));
    }
}
