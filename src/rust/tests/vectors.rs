// Conformance with test/vectors/sonocode-vectors.json (made by the JavaScript reference).
mod json;
use json::{parse, J};
use sono::fountain::{Decoder, Encoder};
use sono::packet::{encode_descriptor, parse_descriptor, seal_packet, write_packet_header, Descriptor};
use sono::transfer::{block_plan, fountain_seed, is_plain_message, prepare_message, Prepared, Sender, PACKET_T};
use sono::util::{crc16, crc32, mix32, Rng};

fn vectors() -> J {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test/vectors/sonocode-vectors.json");
    parse(&std::fs::read_to_string(path).expect("vectors"))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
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
}

#[test]
fn packets_descriptors_fountain() {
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
    assert_eq!(hex(&encode_descriptor(&desc, PACKET_T)), d.get("payload").s());
    for bad in v.get("invalidDescriptors").arr() {
        assert!(parse_descriptor(&bad.get("payload").hex()).is_err(), "{}", bad.get("defect").s());
    }
    let p = v.get("packet");
    let mut msg = vec![0u8; PACKET_T + 7];
    write_packet_header(&mut msg, p.get("tid").u() as u16, p.get("sbn").u() as u32, p.get("esi").u() as u32, p.get("meta").b());
    msg[5..5 + PACKET_T].fill(7);
    seal_packet(&mut msg);
    assert_eq!(hex(&msg), p.get("bytes").s());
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

#[test]
fn messages() {
    let v = vectors();
    let m = v.get("messages").arr();
    // a short text: one plain message
    let text = m[0].get("text").s();
    let tx = Sender::new(&prepare_message(text.as_bytes(), "message.txt"), 2, 1).unwrap();
    let mut tx = tx;
    assert_eq!(hex(&tx.next_payload()), m[0].get("payloads").arr()[0].s());
    // a file: the sender's first payloads
    let file = m[1].get("file").hex();
    let desc = Descriptor { flags: 0, payload_length: file.len() as u32, file_size: file.len() as u32, crc: crc32(&file), name: "a.bin".into(), records: vec![] };
    let mut tx = Sender::new(&Prepared { payload: file, descriptor: desc, message: None }, 2, 0x2b2b).unwrap();
    for want in m[1].get("payloads").arr() {
        assert_eq!(hex(&tx.next_payload()), want.s());
    }
    for c in v.get("plainMessage").arr() {
        let bytes = match c.opt("text") { Some(t) => t.s().as_bytes().to_vec(), None => c.get("bytes").hex() };
        assert_eq!(is_plain_message(&bytes), c.get("plain").b());
    }
}

#[test]
fn sound_roundtrip() {
    // a file and a text through ggwave (no channel), every speed
    for (speed, protocol) in sono::SPEEDS {
        let file: Vec<u8> = (0..700u32).map(|i| (mix32(i) & 255) as u8).collect();
        let mut tx = Sender::new(&sono::prepare(&file, "a.bin", true), protocol, 0x77).unwrap();
        let mut rx = sono::AudioReceiver::new();
        let mut got = None;
        for _ in 0..40 {
            rx.push(&tx.next_chunk());
            if let Some(sono::Finish::File { bytes, .. }) = rx.result() {
                got = Some(bytes);
                break;
            }
        }
        assert_eq!(got.as_deref(), Some(&file[..]), "{speed}");
    }
    let mut tx = Sender::new(&prepare_message("你好 SonoCode".as_bytes(), "message.txt"), 2, 1).unwrap();
    let mut rx = sono::AudioReceiver::new();
    rx.push(&tx.next_chunk());
    assert!(matches!(rx.result(), Some(sono::Finish::Message { bytes }) if bytes == "你好 SonoCode".as_bytes()));
}
