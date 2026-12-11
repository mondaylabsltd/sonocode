// Interoperability helper for test/test-rust.js.
//   codec encode <file> <out.f32> <speed> <messages> [text]   file -> 48 kHz mono f32 samples
//   codec decode <in.f32> <out-file>                         samples -> file or message (exit 1 if none)
use sono::transfer::{prepare, prepare_message, AudioReceiver, Finish, Sender, SPEEDS};
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("encode") => {
            let data = std::fs::read(&a[2]).unwrap();
            let (_, protocol) = *SPEEDS.iter().find(|s| s.0 == a[4]).expect("speed");
            let prepared = if a.get(6).map(|s| s == "text").unwrap_or(false) { prepare_message(&data, "message.txt") } else { prepare(&data, "rust.bin", true) };
            let mut tx = Sender::new(&prepared, protocol, 0x2b2b).unwrap();
            let n: usize = a[5].parse().unwrap();
            let mut out = std::fs::File::create(&a[3]).unwrap();
            for _ in 0..n {
                for v in tx.next_chunk() {
                    out.write_all(&v.to_le_bytes()).unwrap();
                }
            }
        }
        Some("decode") => {
            let b = std::fs::read(&a[2]).unwrap();
            let x: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
            let mut rx = AudioReceiver::new();
            for chunk in x.chunks(4096) {
                rx.push(chunk);
                match rx.result() {
                    Some(Finish::File { name, bytes }) => {
                        std::fs::write(&a[3], &bytes).unwrap();
                        println!("{name} {} bytes, messages {}", bytes.len(), rx.stats().messages);
                        return;
                    }
                    Some(Finish::Message { bytes }) => {
                        std::fs::write(&a[3], &bytes).unwrap();
                        println!("message {} bytes", bytes.len());
                        return;
                    }
                    _ => {}
                }
            }
            println!("nothing; messages {}", rx.stats().messages);
            std::process::exit(1);
        }
        _ => eprintln!("usage: codec encode|decode ..."),
    }
}
