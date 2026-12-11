// Pull a sender's sound the way an audio callback does (512 frames at 44.1 kHz, in real time)
// and write it as raw f32 to the path given, for checking the speaker path without a speaker.
use sono_app::app::{Event, Platform, Screen};
use sono_app::runtime::{Runtime, Update};
use std::io::Write;
use std::time::{Duration, Instant};

fn main() {
    let path = std::env::args().nth(1).expect("out path");
    let rt = Runtime::new(|_u: Update| {});
    rt.dispatch(Event::Start { locale: "en".into(), platform: Platform::Desktop });
    rt.dispatch(Event::Navigate { screen: Screen::Send });
    rt.dispatch(Event::TextChanged { text: "pulled like a speaker".into() });
    rt.dispatch(Event::SendText);
    let mut out = std::fs::File::create(path).unwrap();
    let start = Instant::now();
    let mut pulled = 0u64;
    while start.elapsed() < Duration::from_secs(8) {
        for v in rt.audio_out(512, 44_100) {
            out.write_all(&v.to_le_bytes()).unwrap();
        }
        pulled += 512;
        let due = Duration::from_secs_f64(pulled as f64 / 44_100.0);
        if let Some(w) = due.checked_sub(start.elapsed()) {
            std::thread::sleep(w);
        }
    }
}
