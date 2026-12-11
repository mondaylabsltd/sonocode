// A file through Sender -> samples -> AudioReceiver, every speed and style, with a clock offset.
use sono::resample::interpolate;
use sono::transfer::{prepare, AudioReceiver, Finish, Sender, Style, SPEEDS};

fn roundtrip(speed: &str, style: Style, ppm: f64) {
    let file: Vec<u8> = (0..3000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    let (_, m, r) = *SPEEDS.iter().find(|s| s.0 == speed).unwrap();
    let mut tx = Sender::new(&prepare(&file, "a.bin", true), m, r, style, 0x1234).unwrap();
    let mut audio = vec![0.0f32; 5000];
    for _ in 0..tx.k() as usize / tx.per_frame + 3 {
        audio.extend(tx.next_chunk());
    }
    let step = 1.0 / (1.0 + ppm * 1e-6);
    let y = interpolate(&audio, 0.0, step, (audio.len() as f64 / step) as usize - 64);
    let mut rx = AudioReceiver::new();
    for c in y.chunks(3000) {
        rx.push(c);
        if let Some(Finish::File { bytes, .. }) = rx.result() {
            assert_eq!(bytes, file, "{speed} {style:?}");
            return;
        }
    }
    panic!("{speed} {style:?}: no file, {} frames", rx.stats().frames);
}

#[test]
fn every_speed_and_style() {
    for (speed, _, _) in SPEEDS {
        roundtrip(speed, Style::Signal, 0.0);
    }
    roundtrip("fastest", Style::Genie, -60.0);
    roundtrip("fast", Style::Chimes, 120.0);
    roundtrip("normal", Style::Plain, -200.0);
}
