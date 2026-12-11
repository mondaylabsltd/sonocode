// Interoperability helper for test/test-rust.js.
//   codec encode <file> <out.f32> <speed> <style> <frames>   file -> 48 kHz mono f32 samples
//   codec decode <in.f32> <out-file>                         samples -> file (exit 1 if none)
use sono::transfer::{prepare, AudioReceiver, Finish, Sender, Style, SPEEDS};
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("encode") => {
            let data = std::fs::read(&a[2]).unwrap();
            let (_, m, r) = *SPEEDS.iter().find(|s| s.0 == a[4]).expect("speed");
            let style = match a[5].as_str() {
                "chimes" => Style::Chimes,
                "plain" => Style::Plain,
                _ => Style::Genie,
            };
            let mut tx = Sender::new(&prepare(&data, "rust.bin", true), m, r, style, 0x2b2b).unwrap();
            let frames: usize = a[6].parse().unwrap();
            let mut out = std::fs::File::create(&a[3]).unwrap();
            for _ in 0..frames {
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
                if let Some(Finish::File { name, bytes }) = rx.result() {
                    std::fs::write(&a[3], &bytes).unwrap();
                    let s = rx.stats();
                    println!("{name} {} bytes, frames {}, snr {:.1}, ppm {:.1}", bytes.len(), s.frames, s.snr.unwrap_or(0.0), s.drift.unwrap_or(0.0));
                    return;
                }
            }
            println!("no file; frames {}", rx.stats().frames);
            std::process::exit(1);
        }
        _ => eprintln!("usage: codec encode|decode …"),
    }
}
