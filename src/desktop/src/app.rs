//! The root view: runs the core, shows its view model and performs what it asks for.

use crate::audio::{self, Mic, MicOpen, Speaker};
use crate::text_area::TextArea;
use crate::theme::*;
use crate::{home, options, platform, recv, send, ToggleFullScreen};
use futures::StreamExt;
use gpui::{
    div, prelude::*, px, AnyElement, ClipboardItem, Context, Entity, ExternalPaths, FocusHandle, FontWeight, KeyDownEvent, MouseButton,
    PathPromptOptions, RenderImage, SharedString, Window,
};
use sono_app::app::{Event, MicError, Platform, RecvPhase, Screen, SendPhase, ShellOp, ShellOutput, MAX_FILE};
use sono_app::i18n::{labels, Lang};
use sono_app::runtime::{ReaderContent, Runtime, ShellRequest, Update};
use sono_app::ViewModel;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

/// Bars of the spectrum the core gives (`Runtime::spectrum`).
const BARS: usize = 32;

pub struct Root {
    pub rt: Runtime,
    pub view: ViewModel,
    labels: BTreeMap<&'static str, &'static str>,
    lang: Option<Lang>,
    pub text_area: Entity<TextArea>,
    pub focus: FocusHandle,
    /// The spectrum on screen, smoothed as on the website.
    pub bars: Vec<f32>,
    bars_on: bool,
    bars_gen: u64,
    speaker: Option<Speaker>,
    mic: Option<Mic>,
    mic_gen: u64,
    /// The received file shown (name, size, time): a new one empties the caches below.
    done_key: Option<(String, String, String)>,
    pub done_gen: u64,
    reader: Option<(u64, bool, Arc<ReaderContent>)>,
    image: Option<(u64, Option<Arc<RenderImage>>)>,
    awake: platform::KeepAwake,
    pub volume_slider: SliderState,
}

impl Root {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<Update>();
        let tx = std::sync::Mutex::new(tx);
        let rt = Runtime::new(move |u: Update| {
            if let Ok(tx) = tx.lock() {
                let _ = tx.unbounded_send(u);
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            while let Some(u) = rx.next().await {
                if this.update_in(cx, |root, window, cx| root.apply(u, window, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        let rt2 = rt.clone();
        let text_area = cx.new(|cx| TextArea::new(cx, move |text| rt2.dispatch(Event::TextChanged { text })));
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        rt.dispatch(Event::Start { locale: platform::locale(), platform: Platform::Desktop });
        if let Some(script) = options().script.clone() {
            cx.spawn_in(window, async move |this, cx| crate::script::run(this, cx, script).await).detach();
        }
        let view = rt.view();
        Root {
            rt,
            view,
            labels: BTreeMap::new(),
            lang: None,
            text_area,
            focus,
            bars: vec![0.0; BARS],
            bars_on: false,
            bars_gen: 0,
            speaker: None,
            mic: None,
            mic_gen: 0,
            done_key: None,
            done_gen: 0,
            reader: None,
            image: None,
            awake: platform::KeepAwake::default(),
            volume_slider: Default::default(),
        }
    }

    /// A static label in the language shown.
    pub fn t(&self, key: &str) -> &'static str {
        self.labels.get(key).copied().unwrap_or_else(|| sono_app::i18n::t(self.view.lang, key))
    }

    pub fn dispatch(&self, ev: Event) {
        self.rt.dispatch(ev);
    }

    fn apply(&mut self, u: Update, window: &mut Window, cx: &mut Context<Self>) {
        if u.view.rev >= self.view.rev {
            if self.lang != Some(u.view.lang) {
                self.lang = Some(u.view.lang);
                self.labels = labels(u.view.lang);
            }
            let key = u.view.done.as_ref().map(|d| (d.name.clone(), d.size_text.clone(), d.time_text.clone()));
            if key != self.done_key {
                self.done_key = key;
                self.done_gen += 1;
                self.reader = None;
                if let Some((_, Some(old))) = self.image.take() {
                    let _ = window.drop_image(old);
                }
            }
            self.view = u.view;
            let want = wants_bars(&self.view);
            if want != self.bars_on {
                self.bars_on = want;
                self.bars_gen += 1;
                if want {
                    self.start_bars(window, cx);
                } else {
                    self.bars.iter_mut().for_each(|b| *b = 0.0);
                }
            }
        }
        for r in u.requests {
            self.perform(r, window, cx);
        }
        cx.notify();
    }

    /// Polls the core's spectrum about 30 times a second while a stage is on screen.
    fn start_bars(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let generation = self.bars_gen;
        cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(33)).await;
            let alive = this
                .update(cx, |root, cx| {
                    if root.bars_gen != generation {
                        return false;
                    }
                    if root.view.screen == Screen::Send && !root.view.send.playing {
                        // paused: the bars settle, as on the website
                        root.bars.iter_mut().for_each(|b| *b *= 0.92);
                    } else {
                        let fresh = root.rt.spectrum();
                        root.bars.resize(fresh.len().max(1), 0.0);
                        for (b, v) in root.bars.iter_mut().zip(fresh) {
                            *b = 0.6 * *b + 0.4 * v.clamp(0.0, 1.0);
                        }
                    }
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !alive {
                break;
            }
        })
        .detach();
    }

    fn answer(&self, id: u64, out: ShellOutput) {
        if id != 0 {
            self.rt.resolve(id, out);
        }
    }

    fn perform(&mut self, r: ShellRequest, window: &mut Window, cx: &mut Context<Self>) {
        let id = r.id;
        let rt = self.rt.clone();
        match r.op {
            ShellOp::LoadPrefs => self.answer(id, ShellOutput::Prefs { json: platform::load_prefs() }),
            ShellOp::SavePrefs { json } => platform::save_prefs(&json),
            ShellOp::KeepAwake { on } => self.awake.set(on),
            ShellOp::Haptic { .. } => {}
            ShellOp::SpeakerStart => {
                self.speaker = None;
                match Speaker::start(rt, options().mute) {
                    Ok(s) => self.speaker = Some(s),
                    Err(e) => eprintln!("[sonocode] could not start the speaker: {e}"),
                }
            }
            ShellOp::SpeakerStop => self.speaker = None,
            ShellOp::MicStart => {
                self.mic = None;
                self.mic_gen += 1;
                match Mic::start(rt, options().no_mic) {
                    MicOpen::Ready(m) => {
                        self.mic = Some(m);
                        self.answer(id, ShellOutput::Mic { ok: true, error: None, message: None });
                    }
                    MicOpen::Failed(error, message) => {
                        self.answer(id, ShellOutput::Mic { ok: false, error: Some(error), message: (!message.is_empty()).then_some(message) });
                    }
                    MicOpen::Asking(m) => {
                        // macOS shows its question now; the answer waits for the person's choice
                        self.mic = Some(m);
                        let generation = self.mic_gen;
                        cx.spawn_in(window, async move |this, cx| loop {
                            cx.background_executor().timer(Duration::from_millis(250)).await;
                            let done = this
                                .update(cx, |root, _| {
                                    if root.mic_gen != generation {
                                        return true;
                                    }
                                    match audio::permission() {
                                        audio::Permission::Undetermined => false,
                                        audio::Permission::Granted => {
                                            root.answer(id, ShellOutput::Mic { ok: true, error: None, message: None });
                                            true
                                        }
                                        audio::Permission::Denied => {
                                            root.mic = None;
                                            root.answer(id, ShellOutput::Mic { ok: false, error: Some(MicError::Denied), message: None });
                                            true
                                        }
                                    }
                                })
                                .unwrap_or(true);
                            if done {
                                break;
                            }
                        })
                        .detach();
                    }
                }
            }
            ShellOp::MicStop => {
                self.mic = None;
                self.mic_gen += 1;
            }
            ShellOp::PickFile | ShellOp::PickMedia => {
                let paths = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
                cx.spawn(async move |_, _| {
                    let picked = paths.await.ok().and_then(|r| r.ok()).flatten().and_then(|p| p.into_iter().next());
                    let out = match picked {
                        Some(path) => ShellOutput::Finished { ok: load_path(&rt, &path), cancelled: false },
                        None => ShellOutput::Finished { ok: false, cancelled: true },
                    };
                    if id != 0 {
                        rt.resolve(id, out);
                    }
                })
                .detach();
            }
            ShellOp::SaveFile { name, .. } | ShellOp::ShareFile { name, .. } => {
                let Some(bytes) = self.rt.received_bytes() else { return self.answer(id, ShellOutput::Finished { ok: false, cancelled: false }) };
                let dir = platform::downloads_dir();
                let path = cx.prompt_for_new_path(&dir, Some(&name));
                cx.spawn(async move |_, _| {
                    let out = match path.await.ok().and_then(|r| r.ok()).flatten() {
                        Some(p) => ShellOutput::Finished { ok: std::fs::write(&p, bytes.as_slice()).is_ok(), cancelled: false },
                        None => ShellOutput::Finished { ok: false, cancelled: true },
                    };
                    rt.resolve(id, out);
                })
                .detach();
            }
            ShellOp::OpenFile { name, .. } => {
                let ok = match (self.rt.received_bytes(), platform::temp_file(&name)) {
                    (Some(bytes), Some(path)) if std::fs::write(&path, bytes.as_slice()).is_ok() => {
                        cx.open_with_system(&path);
                        true
                    }
                    _ => false,
                };
                self.answer(id, ShellOutput::Finished { ok, cancelled: false });
            }
            ShellOp::CopyText { pretty } => {
                if let Some(t) = self.rt.copy_text(pretty) {
                    cx.write_to_clipboard(ClipboardItem::new_string(t));
                }
            }
            ShellOp::OpenUrl { url } => cx.open_url(&url),
            ShellOp::OpenSettings => {
                if let Some(url) = platform::microphone_settings_url() {
                    cx.open_url(url);
                }
            }
        }
    }

    /// Reader content for the received file in the current JSON mode, made once.
    pub fn reader_content(&mut self, pretty: bool) -> Option<Arc<ReaderContent>> {
        if let Some((g, p, c)) = &self.reader {
            if *g == self.done_gen && *p == pretty {
                return Some(c.clone());
            }
        }
        let c = Arc::new(self.rt.reader(pretty)?);
        self.reader = Some((self.done_gen, pretty, c.clone()));
        Some(c)
    }

    /// The received image as a GPU image, decoded once (None: not an image this build reads).
    pub fn received_image(&mut self) -> Option<Arc<RenderImage>> {
        if let Some((g, img)) = &self.image {
            if *g == self.done_gen {
                return img.clone();
            }
        }
        let decoded = self.rt.received_bytes().and_then(|bytes| image::load_from_memory(&bytes).ok()).map(|img| {
            let img = if img.width().max(img.height()) > 4096 { img.resize(4096, 4096, image::imageops::FilterType::Triangle) } else { img };
            Arc::new(platform::render_image(img.to_rgba8()))
        });
        self.image = Some((self.done_gen, decoded.clone()));
        decoded
    }

    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.text_area.read(cx).focus_handle.is_focused(window) {
            if ev.keystroke.key == "escape" {
                self.focus.focus(window, cx);
            }
            return;
        }
        let m = &ev.keystroke.modifiers;
        if m.control || m.platform || m.alt {
            return;
        }
        match ev.keystroke.key.as_str() {
            "space" if self.view.screen == Screen::Send && self.view.send.phase == SendPhase::Ready => self.dispatch(Event::TogglePlay),
            "escape" if self.view.screen != Screen::Home => self.dispatch(Event::Navigate { screen: Screen::Home }),
            _ => {}
        }
    }

    /// The bar at the top of every screen (the website's): the brand, Send and Receive, the
    /// language. On macOS the traffic lights sit at its left and it moves the window.
    fn top_bar(&self, window: &Window) -> AnyElement {
        let screen = self.view.screen;
        let nav = |id: &'static str, label: &str, target: Screen, rt: Runtime| {
            let on = screen == target;
            div()
                .id(id)
                .px(px(12.))
                .py(px(7.))
                .rounded_full()
                .text_size(px(14.))
                .whitespace_nowrap()
                .text_color(c(if on { TEXT } else { MUTED }))
                .when(on, |d| d.bg(c(PANEL2)))
                .when(!on, |d| d.hover(|s| s.bg(c(PANEL)).text_color(c(TEXT))))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, _| rt.dispatch(Event::Navigate { screen: target }))
                .child(label.to_string())
        };
        let rt = self.rt.clone();
        let lang_rt = self.rt.clone();
        div()
            .id("top")
            .flex_none()
            .h(px(58.))
            .w_full()
            .flex()
            .items_center()
            .gap(px(14.))
            .pl(px(20. + traffic_inset(window)))
            .pr(px(20.))
            .bg(tint(BG, 0.82))
            .border_b_1()
            .border_color(line())
            .when(cfg!(target_os = "macos"), |d| {
                d.on_mouse_down(MouseButton::Left, |ev, window, _| {
                    if ev.click_count == 2 {
                        window.titlebar_double_click();
                    } else {
                        window.start_window_move();
                    }
                })
            })
            .child(
                div()
                    .id("brand")
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, _| rt.dispatch(Event::Navigate { screen: Screen::Home }))
                    .child(mark(30.))
                    .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(self.t("brand"))),
            )
            .child(div().flex_1())
            .child(nav("nav-send", self.t("send"), Screen::Send, self.rt.clone()))
            .child(nav("nav-recv", self.t("receive"), Screen::Receive, self.rt.clone()))
            .child(
                div()
                    .id("lang")
                    .px(px(12.))
                    .py(px(7.))
                    .rounded_full()
                    .text_size(px(14.))
                    .text_color(c(MUTED))
                    .hover(|s| s.bg(c(PANEL)).text_color(c(TEXT)))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, _| lang_rt.dispatch(Event::ToggleLang))
                    .child(self.t("language")),
            )
            .into_any_element()
    }
}

fn wants_bars(v: &ViewModel) -> bool {
    match v.screen {
        Screen::Send => v.send.phase == SendPhase::Ready,
        Screen::Receive => v.done.is_none() && v.recv.phase == RecvPhase::Listening && v.recv.mic_error.is_none(),
        Screen::Home => false,
    }
}

/// Reads a file the person chose (picker or drop) and gives it to the core; a file too large
/// to send is refused before it is read.
pub fn load_path(rt: &Runtime, path: &std::path::Path) -> bool {
    if std::fs::metadata(path).is_ok_and(|m| m.len() > MAX_FILE) {
        let lang = rt.view().lang;
        rt.load_failed(&sono_app::i18n::t(lang, "tooLarge").replace("{n}", &sono_app::format::bytes(MAX_FILE as f64)));
        return false;
    }
    match std::fs::read(path) {
        Ok(bytes) => {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
            rt.load_file(&name, bytes);
            true
        }
        Err(_) => {
            rt.load_failed("");
            false
        }
    }
}

/// A send or receive page: one scrolling column, 640 wide at most (the website's `main`).
pub fn page(id: &'static str, children: Vec<AnyElement>) -> AnyElement {
    div()
        .id(SharedString::from(id))
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .child(div().w_full().max_w(px(672.)).mx_auto().px(px(16.)).pt(px(22.)).pb(px(40.)).flex().flex_col().gap(px(16.)).children(children))
        .into_any_element()
}

/// A page title (`.app h1`).
pub fn h1(text: &str) -> AnyElement {
    div().text_size(px(24.)).font_weight(FontWeight::BOLD).mt(px(4.)).child(text.to_string()).into_any_element()
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let top = self.top_bar(window);
        let screen = match self.view.screen {
            Screen::Home => home::render(self, window, cx),
            Screen::Send => send::render(self, window, cx),
            Screen::Receive => recv::render(self, window, cx),
        };
        div()
            .id("root")
            .size_full()
            .flex()
            .flex_col()
            .bg(c(BG))
            .text_color(c(TEXT))
            .text_size(px(15.))
            .font_family(".SystemUIFont")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| this.on_key(ev, window, cx)))
            .on_action(cx.listener(|_, _: &ToggleFullScreen, window, _| window.toggle_fullscreen()))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, _| {
                // a file dropped anywhere but on the receiver is a file to send
                if this.view.screen == Screen::Receive {
                    return;
                }
                if let Some(p) = paths.paths().first() {
                    if this.view.screen != Screen::Send {
                        this.rt.dispatch(Event::Navigate { screen: Screen::Send });
                    }
                    load_path(&this.rt, p);
                }
            }))
            .child(top)
            .child(screen)
    }
}
