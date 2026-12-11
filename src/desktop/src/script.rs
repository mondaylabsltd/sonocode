//! Drive the app without a mouse, for development and screenshots: `--script "<cmds>"` or
//! SONO_SCRIPT, commands separated by `;`:
//!
//!   nav:<home|send|receive>  lang  tab:<file|text>  text:<s>  sendtext  json  file:<path>
//!   demo:<bytes>  play  close  speed:<robust|normal|fast|fastest|max>  style:<signal|genie|chimes|plain>
//!   volume:<0.05..1>  listen  stop  again  pretty:<0|1>  wrap  font:<±n>  size:<w>x<h>
//!   wait:<seconds>  diag  quit
//!   loopback:<text>  loopback-json  loopback-file:<path>
//!
//! `loopback…` sends through a second, private core whose samples go straight into this one's
//! receiver: a whole transfer with no speaker and no microphone (start the receiver first with
//! `listen` under `--no-mic`). Use `--mute` for anything that plays.

use crate::app::Root;
use gpui::{AsyncWindowContext, WeakEntity};
use sono_app::app::{Event, Platform, Screen, SendPhase, SourceTab, Speed, Style};
use sono_app::runtime::{Runtime, Update};
use std::time::{Duration, Instant};

const SAMPLE_JSON: &str = r#"{"name":"SonoCode","version":1,"big":12345678901234567890,"list":[1,2,3,{"deep":true}],"url":"https://sonocode.link/","note":"用声音传文件","nothing":null}"#;

pub async fn run(this: WeakEntity<Root>, cx: &mut AsyncWindowContext, script: String) {
    cx.background_executor().timer(Duration::from_millis(600)).await;
    for raw in script.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let (cmd, arg) = raw.split_once(':').unwrap_or((raw, ""));
        eprintln!("[sono-script] {raw}");
        let Ok(rt) = this.update(cx, |root, _| root.rt.clone()) else { return };
        match cmd {
            "nav" => rt.dispatch(Event::Navigate {
                screen: match arg {
                    "send" => Screen::Send,
                    "receive" | "recv" => Screen::Receive,
                    _ => Screen::Home,
                },
            }),
            "lang" => rt.dispatch(Event::ToggleLang),
            "tab" => rt.dispatch(Event::SourceTab { tab: if arg == "text" { SourceTab::Text } else { SourceTab::File } }),
            "text" => set_text(&this, cx, arg),
            "sendtext" => rt.dispatch(Event::SendText),
            "json" => {
                set_text(&this, cx, SAMPLE_JSON);
                rt.dispatch(Event::SendText);
            }
            "file" => {
                crate::app::load_path(&rt, std::path::Path::new(arg));
            }
            "demo" => {
                let n: usize = arg.parse().unwrap_or(2_000);
                rt.load_file(&format!("demo-{n}.bin"), noise(n));
            }
            "play" => rt.dispatch(Event::TogglePlay),
            "close" => rt.dispatch(Event::CloseSend),
            "speed" => {
                let value = match arg {
                    "robust" => Speed::Robust,
                    "normal" => Speed::Normal,
                    "fastest" => Speed::Fastest,
                    "max" => Speed::Max,
                    _ => Speed::Fast,
                };
                rt.dispatch(Event::SetSpeed { value });
            }
            "style" => {
                let value = match arg {
                    "chimes" => Style::Chimes,
                    "plain" => Style::Plain,
                    "genie" => Style::Genie,
                    _ => Style::Signal,
                };
                rt.dispatch(Event::SetStyle { value });
            }
            "volume" => rt.dispatch(Event::SetVolume { value: arg.parse().unwrap_or(0.05) }),
            "listen" => rt.dispatch(Event::StartListening),
            "stop" => rt.dispatch(Event::StopListening),
            "again" => rt.dispatch(Event::ReceiveAnother),
            "pretty" => rt.dispatch(Event::SetJsonView { pretty: arg != "0" }),
            "wrap" => rt.dispatch(Event::ToggleWrap),
            "font" => rt.dispatch(Event::SetFont { delta: arg.trim_start_matches('+').parse().unwrap_or(1) }),
            "size" => {
                let (w, h) = arg.split_once('x').map_or((1040.0, 800.0), |(w, h)| (w.parse().unwrap_or(1040.0), h.parse().unwrap_or(800.0)));
                let _ = this.update_in(cx, |_, window, _| window.resize(gpui::size(gpui::px(w), gpui::px(h))));
            }
            "wait" => cx.background_executor().timer(Duration::from_secs_f64(arg.parse().unwrap_or(1.0))).await,
            "diag" => {
                let v = rt.view();
                let r = &v.recv;
                let progress = r.progress.as_ref().map_or(String::new(), |p| format!(" · {} {:.0}%", p.text, p.fraction * 100.0));
                let done = v.done.as_ref().map_or(String::new(), |d| format!(" · done: {} {} {:?} {}", d.name, d.size_text, d.kind, d.time_text));
                eprintln!(
                    "[sono-diag] {:?} send {:?} playing={} played {} · recv {:?} {} · signal {} · sender {} · rate {} · level {}{progress}{done} · build {}",
                    v.screen, v.send.phase, v.send.playing, v.send.played_text, r.phase, r.status_text, r.quality_text, r.sender_text, r.rate_text, r.level_text, v.build
                );
            }
            "loopback" => loopback(&rt, cx, sono_app::content::TEXT_NAME.into(), arg.as_bytes().to_vec()).await,
            "loopback-json" => loopback(&rt, cx, sono_app::content::TEXT_NAME.into(), SAMPLE_JSON.as_bytes().to_vec()).await,
            "loopback-file" => match std::fs::read(arg) {
                Ok(bytes) => {
                    let name = std::path::Path::new(arg).file_name().map_or("file".into(), |n| n.to_string_lossy().into_owned());
                    loopback(&rt, cx, name, bytes).await
                }
                Err(e) => eprintln!("[sono-script] cannot read {arg}: {e}"),
            },
            "quit" => {
                let _ = cx.update(|_, cx| cx.quit());
                return;
            }
            _ => eprintln!("[sono-script] unknown command {raw}"),
        }
    }
}

/// The text box and the core both take the text (as if typed).
fn set_text(this: &WeakEntity<Root>, cx: &mut AsyncWindowContext, text: &str) {
    let text = text.to_string();
    let _ = this.update(cx, |root, cx| {
        root.text_area.update(cx, |t, cx| t.set_text(text.clone(), cx));
        root.rt.dispatch(Event::TextChanged { text });
    });
}

fn noise(n: usize) -> Vec<u8> {
    let mut x: u32 = 0x9e37_79b9;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect()
}

/// Sends `bytes` from a second core straight into `rx`'s receiver, ten times faster than real
/// time, until `rx` has the file (or two minutes of sound went by).
async fn loopback(rx: &Runtime, cx: &mut AsyncWindowContext, name: String, bytes: Vec<u8>) {
    let rx = rx.clone();
    let worker = std::thread::spawn(move || {
        let tx = Runtime::new(|_: Update| {});
        tx.dispatch(Event::Start { locale: "en".into(), platform: Platform::Desktop });
        tx.load_file(&name, bytes);
        let t0 = Instant::now();
        while tx.view().send.phase != SendPhase::Ready {
            if t0.elapsed() > Duration::from_secs(30) {
                eprintln!("[sono-script] loopback: the sender never got ready");
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut seconds = 0.0;
        while seconds < 120.0 && rx.view().done.is_none() {
            rx.audio_in(tx.audio_out(4_800, 48_000), 48_000);
            seconds += 0.1;
            std::thread::sleep(Duration::from_millis(10));
        }
        eprintln!("[sono-script] loopback: {seconds:.1} s of sound, received: {}", rx.view().done.is_some());
    });
    while !worker.is_finished() {
        cx.background_executor().timer(Duration::from_millis(100)).await;
    }
    let _ = worker.join();
}
