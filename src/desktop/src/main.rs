//! SonoCode for the desktop: the GPUI shell over the shared Rust core.
//!
//! The core (`src/app/core`) decides everything; this crate lays out its view model, forwards
//! input, performs the operations it asks for (files, clipboard, keeping awake) and runs the two
//! audio paths (speaker and microphone, `audio.rs`). It drives the core's runtime directly — no
//! FFI, no JSON.
//!
//! Development flags (or the environment variables beside them):
//!   --mute              SONO_MUTE=1     the speaker plays silence (no output device is opened)
//!   --no-mic            SONO_NO_MIC=1   the microphone is never opened (answered as working)
//!   --script "<cmds>"   SONO_SCRIPT     drive the app (script.rs)
//!                       SONO_WINDOW_AT="x,y" places the window

// a GUI app on Windows: no console window beside it
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod audio;
mod home;
mod platform;
mod recv;
mod script;
mod send;
mod text_area;
mod theme;

use gpui::{
    actions, point, px, size, App, AppContext, AssetSource, Bounds, KeyBinding, Menu, MenuItem, QuitMode, SharedString, TitlebarOptions,
    WindowBounds, WindowOptions,
};
use std::borrow::Cow;
use std::sync::OnceLock;

actions!(sonocode, [Quit, ToggleFullScreen]);

/// Development options from the command line and the environment.
#[derive(Debug, Default)]
pub struct Options {
    pub mute: bool,
    pub no_mic: bool,
    pub script: Option<String>,
}

static OPTIONS: OnceLock<Options> = OnceLock::new();

pub fn options() -> &'static Options {
    OPTIONS.get_or_init(|| {
        let env_on = |k: &str| std::env::var(k).is_ok_and(|v| !v.is_empty() && v != "0");
        let mut o = Options { mute: env_on("SONO_MUTE"), no_mic: env_on("SONO_NO_MIC"), script: std::env::var("SONO_SCRIPT").ok() };
        let mut args = std::env::args().skip(1);
        while let Some(a) = args.next() {
            match a.as_str() {
                "--mute" => o.mute = true,
                "--no-mic" => o.no_mic = true,
                "--script" => o.script = args.next(),
                _ => {
                    if let Some(s) = a.strip_prefix("--script=") {
                        o.script = Some(s.to_string());
                    }
                }
            }
        }
        o
    })
}

/// The SVG icons, compiled in.
struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        macro_rules! icons {
            ($($name:literal),*) => {
                match path {
                    $(concat!("icons/", $name, ".svg") => Some(include_bytes!(concat!("../assets/icons/", $name, ".svg")).as_slice()),)*
                    _ => None,
                }
            };
        }
        let bytes = icons!("check", "mic", "spinner", "upload", "warn", "wrap");
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

fn main() {
    let o = options();
    if o.mute || o.no_mic {
        eprintln!("[sonocode] development mode:{}{}", if o.mute { " speaker muted" } else { "" }, if o.no_mic { " · microphone off" } else { "" });
    }
    let application = gpui_platform::application().with_assets(Assets).with_quit_mode(QuitMode::LastWindowClosed);
    application.run(|cx: &mut App| {
        cx.on_action(|_: &Quit, cx| cx.quit());
        if cfg!(target_os = "macos") {
            cx.bind_keys([KeyBinding::new("cmd-q", Quit, None), KeyBinding::new("ctrl-cmd-f", ToggleFullScreen, None)]);
        } else {
            // Windows closes with Alt-F4 by itself
            cx.bind_keys([KeyBinding::new("ctrl-q", Quit, None), KeyBinding::new("f11", ToggleFullScreen, None)]);
        }
        text_area::bind_keys(cx);
        cx.set_menus(vec![Menu { name: "SonoCode".into(), items: vec![MenuItem::action("Quit SonoCode", Quit)], disabled: false }]);

        let mut bounds = Bounds::centered(None, size(px(1040.), px(800.)), cx);
        // test runs: SONO_WINDOW_AT="x,y" places the window (screenshots need it on a display)
        if let Some((x, y)) = std::env::var("SONO_WINDOW_AT").ok().as_deref().and_then(|v| v.split_once(',')).and_then(|(x, y)| Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?))) {
            bounds.origin = point(px(x), px(y));
        }
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                // macOS: content under a transparent title bar, the traffic lights in the top
                // bar; Windows and Linux: the system's title bar, with its buttons
                titlebar: Some(TitlebarOptions {
                    title: Some("SonoCode".into()),
                    appears_transparent: cfg!(target_os = "macos"),
                    traffic_light_position: cfg!(target_os = "macos").then(|| point(px(18.), px(22.))),
                }),
                window_min_size: Some(size(px(520.), px(480.))),
                app_id: Some("ltd.mondaylabs.sonocode".into()),
                focus: true,
                ..Default::default()
            },
            |window, cx| cx.new(|cx| app::Root::new(window, cx)),
        )
        .expect("window");
        cx.activate(true);
    });
}
