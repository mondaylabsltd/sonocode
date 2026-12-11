// Two app cores, as two devices: one sends a file, the other listens to its speaker output
// (pulled and fed at 44.1 kHz, so both sides convert rates). Then a typed message.
use sono_app::app::{Event, Platform, Screen, ShellOp, ShellOutput};
use sono_app::runtime::{Runtime, Update};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Device {
    rt: Runtime,
    updates: Arc<Mutex<Vec<Update>>>,
}

fn device() -> Device {
    let updates = Arc::new(Mutex::new(Vec::new()));
    let u2 = updates.clone();
    let rt = Runtime::new(move |u: Update| u2.lock().unwrap().push(u));
    rt.dispatch(Event::Start { locale: "zh-CN".into(), platform: Platform::Desktop });
    Device { rt, updates }
}

impl Device {
    /// Answer what the core asked (prefs: none; microphone: granted), return the ops seen.
    fn answer(&self) -> Vec<ShellOp> {
        let ups: Vec<Update> = self.updates.lock().unwrap().drain(..).collect();
        let mut ops = Vec::new();
        for u in ups {
            for r in u.requests {
                ops.push(r.op.clone());
                if r.id != 0 {
                    let out = match r.op {
                        ShellOp::LoadPrefs => ShellOutput::Prefs { json: None },
                        ShellOp::MicStart => ShellOutput::Mic { ok: true, error: None, message: None },
                        _ => ShellOutput::Finished { ok: true, cancelled: false },
                    };
                    self.rt.resolve(r.id, out);
                }
            }
        }
        ops
    }
}

fn transfer(send: impl Fn(&Device), want: &[u8]) {
    let tx = device();
    let rx = device();
    tx.answer();
    rx.answer();
    tx.rt.dispatch(Event::Navigate { screen: Screen::Send });
    rx.rt.dispatch(Event::Navigate { screen: Screen::Receive });
    rx.rt.dispatch(Event::StartListening);
    rx.answer();
    send(&tx);
    let start = Instant::now();
    let mut speaker = false;
    loop {
        assert!(start.elapsed() < Duration::from_secs(60), "no file");
        if tx.answer().iter().any(|o| *o == ShellOp::SpeakerStart) {
            speaker = true;
        }
        if speaker {
            let block = tx.rt.audio_out(4410, 44_100); // 100 ms
            rx.rt.audio_in(block, 44_100);
        } else {
            std::thread::sleep(Duration::from_millis(5));
        }
        rx.answer();
        if let Some(got) = rx.rt.received_bytes() {
            assert_eq!(got.as_slice(), want);
            let v = rx.rt.view();
            assert!(v.done.is_some());
            return;
        }
    }
}

#[test]
fn a_file_from_one_core_to_another() {
    let file: Vec<u8> = (0..5000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 11) as u8).collect();
    let f2 = file.clone();
    transfer(move |tx| tx.rt.load_file("photo.bin", f2.clone()), &file);
}

#[test]
fn a_message() {
    let text = "你好，SonoCode！ https://sonocode.link";
    transfer(
        move |tx| {
            tx.rt.dispatch(Event::TextChanged { text: text.into() });
            tx.rt.dispatch(Event::SendText);
        },
        text.as_bytes(),
    );
}
