//! The receiver (the website's receive page): start, the listening dashboard, and the result
//! with its reader.

use crate::app::{h1, page, Root};
use crate::theme::*;
use gpui::{div, img, prelude::*, px, AnyElement, Context, FontWeight, HighlightStyle, ObjectFit, SharedString, StyledText, Window};
use sono_app::app::{DoneView, Event, MicError, RecvPhase};
use sono_app::content::{Kind, SpanKind, TEXT_DISPLAY_LIMIT, TEXT_NAME};
use std::sync::Arc;

pub fn render(root: &mut Root, window: &mut Window, cx: &mut Context<Root>) -> AnyElement {
    let mut items: Vec<AnyElement> = vec![h1(root.t("recvTitle"))];
    if let Some(d) = root.view.done.clone() {
        items.push(done(root, &d, window, cx));
        return page("recv", items);
    }
    let r = root.view.recv.clone();
    if r.phase != RecvPhase::Listening || r.mic_error.is_some() {
        items.push(start(root));
        return page("recv", items);
    }
    let name = r.progress.as_ref().map(|p| p.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| r.status_text.clone());
    items.push(stage(root.bars.clone(), r.heard, name, pill(r.status_text.clone(), r.heard)).into_any_element());
    if let Some(p) = &r.progress {
        items.push(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(div().flex_1().min_w_0().child(p.text.clone()))
                        .child(tip(p.eta_text.clone())),
                )
                .child(progress_bar(p.fraction as f32))
                .into_any_element(),
        );
    } else if r.waiting {
        items.push(tip(root.t("waiting")).into_any_element());
    }
    items.push(
        div()
            .flex()
            .flex_wrap()
            .gap(px(10.))
            .child(stat(root.t("quality"), r.quality_text.clone()))
            .child(stat(root.t("senderSpeed"), r.sender_text.clone()))
            .child(stat(root.t("rateNow"), r.rate_text.clone()))
            .child(stat(root.t("level"), r.level_text.clone()))
            .into_any_element(),
    );
    if let Some(a) = &r.advice {
        let color = if a.warn { WARM } else { ACCENT };
        items.push(
            div()
                .px(px(14.))
                .py(px(12.))
                .rounded(px(RADIUS_SM))
                .bg(tint(color, 0.08))
                .border_1()
                .border_color(tint(color, if a.warn { 0.3 } else { 0.25 }))
                .text_size(px(14.))
                .child(a.text.clone())
                .into_any_element(),
        );
    }
    if r.checksum {
        items.push(err(root.t("checksum")).into_any_element());
    }
    if let Some(refused) = &r.refused {
        items.push(err(refused.clone()).into_any_element());
    }
    let rt = root.rt.clone();
    let mut row = div().flex().items_center().gap(px(10.)).child(button("stop", root.t("recvStop"), Btn::Normal, false, true, move |_, _| rt.dispatch(Event::StopListening)));
    if let Some(clock) = &r.clock_text {
        row = row.child(tip(format!("{}: {clock}", root.t("clock"))));
    }
    items.push(row.into_any_element());
    page("recv", items)
}

/// Before listening, or when the microphone could not be opened.
fn start(root: &Root) -> AnyElement {
    let r = &root.view.recv;
    let mut p = panel()
        .flex()
        .flex_col()
        .child(div().flex().items_center().gap(px(10.)).mb(px(6.)).child(icon("mic", 22., c(ACCENT2))).child(div().text_size(px(19.)).font_weight(FontWeight::BOLD).child(root.t("recvStartTitle"))))
        .child(tip(root.t("recvStartDesc")).mb(px(16.)));
    if let Some(e) = &r.mic_error_text {
        let text = match r.mic_message.as_deref().filter(|m| !m.is_empty()) {
            Some(m) => format!("{e} {m}"),
            None => e.clone(),
        };
        p = p.child(err(text).mb(px(16.)));
    }
    let rt = root.rt.clone();
    let failed = r.mic_error.is_some();
    let mut row = div().flex().flex_wrap().gap(px(10.)).child(button(
        "listen",
        root.t(if failed { "tryAgain" } else { "recvStart" }),
        Btn::Primary,
        true,
        true,
        move |_, _| rt.dispatch(Event::StartListening),
    ));
    if r.mic_error == Some(MicError::Denied) && crate::platform::microphone_settings_url().is_some() {
        let rt = root.rt.clone();
        row = row.child(button("settings", root.t("openSettings"), Btn::Normal, true, true, move |_, _| rt.dispatch(Event::OpenSettings)));
    }
    p.child(row).into_any_element()
}

/// The received file: the time and size, the content (reader, image or file card), the actions.
fn done(root: &mut Root, d: &DoneView, window: &mut Window, cx: &mut Context<Root>) -> AnyElement {
    let text = d.chars.is_some();
    let mut p = panel().flex().flex_col().gap(px(12.)).child(
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(pill(d.time_text.clone(), true))
            .child(tip(d.size_text.clone()).flex_1())
            .when(text, |row| row.child(reader_tools(root, d))),
    );
    let viewport = f32::from(window.viewport_size().height);
    match d.kind {
        Kind::Message | Kind::Json | Kind::Text => {
            if d.kind != Kind::Message && d.name != TEXT_NAME {
                p = p.child(tip(d.name.clone()));
            }
            p = p.child(reader(root, d, viewport, cx));
        }
        Kind::Image => match root.received_image() {
            Some(image) => {
                p = p.child(tip(d.name.clone())).child(
                    div()
                        .w_full()
                        .h(px((viewport * 0.5).max(200.)))
                        .rounded(px(RADIUS_SM))
                        .overflow_hidden()
                        .child(img(image).size_full().object_fit(ObjectFit::Contain)),
                );
            }
            None => p = p.child(file_card(d)),
        },
        Kind::File => p = p.child(file_card(d)),
    }
    let rt = root.rt.clone();
    let mut row = div().flex().flex_wrap().gap(px(10.)).mt(px(2.));
    if text {
        let r = rt.clone();
        row = row.child(button("copy", root.t(if d.copied { "copied" } else { "copy" }), Btn::Primary, false, true, move |_, _| r.dispatch(Event::Copy)));
    }
    if d.link.is_some() {
        let r = rt.clone();
        row = row.child(button("link", root.t("openLink"), Btn::Normal, false, true, move |_, _| r.dispatch(Event::OpenLink)));
    }
    let r = rt.clone();
    row = row.child(button("save", root.t("save"), if text { Btn::Normal } else { Btn::Primary }, false, true, move |_, _| r.dispatch(Event::Save)));
    let r = rt.clone();
    row = row.child(button("open", root.t("open"), Btn::Normal, false, true, move |_, _| r.dispatch(Event::OpenFile)));
    let r = rt.clone();
    row = row.child(button("again", root.t("again"), Btn::Ghost, false, true, move |_, _| r.dispatch(Event::ReceiveAnother)));
    p.child(row).into_any_element()
}

/// The file card (`.filecard`): the extension in a tile and the name.
fn file_card(d: &DoneView) -> AnyElement {
    let ext: String = d.name.rsplit_once('.').map(|(_, e)| e.chars().take(4).collect::<String>().to_uppercase()).unwrap_or_default();
    div()
        .flex()
        .items_center()
        .gap(px(14.))
        .child(
            div()
                .size(px(46.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(12.))
                .bg(c(PANEL2))
                .border_1()
                .border_color(line2())
                .text_size(px(11.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(MUTED))
                .child(ext),
        )
        .child(div().min_w_0().font_weight(FontWeight::BOLD).overflow_hidden().text_ellipsis().child(d.name.clone()))
        .into_any_element()
}

/// The reader's tools: Formatted / Raw (JSON), wrap, smaller and larger text, the count.
fn reader_tools(root: &Root, d: &DoneView) -> AnyElement {
    let rt = root.rt.clone();
    let tool = |id: &'static str, pressed: bool, child: AnyElement, ev: Event| {
        let rt = rt.clone();
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .min_w(px(34.))
            .h(px(32.))
            .px(px(8.))
            .rounded(px(9.))
            .border_1()
            .border_color(if pressed { line2() } else { line() })
            .bg(if pressed { c(PANEL2) } else { c(BG2) })
            .text_color(c(if pressed { TEXT } else { MUTED }))
            .cursor_pointer()
            .hover(|s| s.text_color(c(TEXT)))
            .on_click(move |_, _, _| rt.dispatch(ev.clone()))
            .child(child)
    };
    let count = match (d.kind, d.pretty, d.lines, d.chars) {
        (Kind::Json, true, Some(l), _) => format!("{} {}", sono_app::format::grouped(l), root.t("lines")),
        (_, _, _, Some(ch)) => format!("{} {}", sono_app::format::grouped(ch), root.t("chars")),
        _ => String::new(),
    };
    let mut row = div().flex().items_center().gap(px(6.)).child(div().text_size(px(12.5)).text_color(c(FAINT)).whitespace_nowrap().mr(px(4.)).child(count));
    if d.kind == Kind::Json {
        let r = rt.clone();
        row = row.child(segmented("view", vec![(true, root.t("vPretty").into()), (false, root.t("vRaw").into())], d.pretty, move |pretty, _, _| {
            r.dispatch(Event::SetJsonView { pretty })
        }));
    }
    let wrap_color = c(if d.wrap { TEXT } else { MUTED });
    row.child(tool("wrap", d.wrap, icon("wrap", 17., wrap_color).into_any_element(), Event::ToggleWrap))
        .child(tool("smaller", false, div().text_size(px(12.)).font_weight(FontWeight::BOLD).child("A−").into_any_element(), Event::SetFont { delta: -1 }))
        .child(tool("larger", false, div().text_size(px(16.)).font_weight(FontWeight::BOLD).child("A+").into_any_element(), Event::SetFont { delta: 1 }))
        .into_any_element()
}

fn span_color(k: SpanKind) -> u32 {
    // the website's .j-k, .j-s, .j-n, .j-b / .j-z, .j-p
    match k {
        SpanKind::Key => 0x9cc4ff,
        SpanKind::Str => 0xa8e6a1,
        SpanKind::Num => 0xffcf8a,
        SpanKind::Bool | SpanKind::Null => 0xe5a3ff,
        SpanKind::Punct => MUTED,
    }
}

/// The text reader (`.reader`): a message with tappable links, or a text file or JSON
/// (highlighted when formatted) in the monospace face.
fn reader(root: &mut Root, d: &DoneView, viewport: f32, _cx: &mut Context<Root>) -> AnyElement {
    let Some(content) = root.reader_content(d.pretty) else { return div().into_any_element() };
    let mono = d.kind != Kind::Message;
    let size = (if mono { 13.0 } else { 15.0 }) + d.font as f32;
    let frame = div()
        .id("reader")
        .w_full()
        .max_h(px((viewport * 0.55).max(180.)))
        .overflow_y_scroll()
        .when(!d.wrap, |el| el.overflow_x_scroll())
        .p(px(16.))
        .rounded(px(RADIUS_SM))
        .bg(c(BG2))
        .border_1()
        .border_color(line())
        .text_size(px(size))
        .line_height(px(size * if mono { 1.6 } else { 1.65 }))
        .when(mono, |el| el.font_family(MONO));
    let mut out = if let Some(lines) = &content.lines {
        // formatted JSON: indentation by depth, wrapped lines kept under their start
        let mut col = div().flex().flex_col();
        for line in lines.iter().take(20_000) {
            let mut text = String::new();
            let mut hl = Vec::new();
            for sp in &line.spans {
                let a = text.len();
                text.push_str(&sp.text);
                hl.push((a..text.len(), HighlightStyle { color: Some(c(span_color(sp.kind))), ..Default::default() }));
            }
            col = col.child(
                div()
                    .flex()
                    .child(div().w(px(line.depth as f32 * 2.0 * size * 0.6)).flex_none())
                    .child(div().flex_1().min_w_0().when(!d.wrap, |el| el.whitespace_nowrap()).child(StyledText::new(text).with_highlights(hl))),
            );
        }
        frame.child(col)
    } else {
        let text = content.text.clone().unwrap_or_default();
        if d.kind == Kind::Message && !content.links.is_empty() {
            let hl: Vec<_> = content
                .links
                .iter()
                .map(|&(a, b)| {
                    (a..b, HighlightStyle { color: Some(c(ACCENT)), underline: Some(gpui::UnderlineStyle { thickness: px(1.), color: Some(tint(ACCENT, 0.5)), wavy: false }), ..Default::default() })
                })
                .collect();
            let links: Arc<Vec<(usize, usize)>> = Arc::new(content.links.clone());
            let source = text.clone();
            let ranges: Vec<_> = links.iter().map(|&(a, b)| a..b).collect();
            let interactive = gpui::InteractiveText::new("message", StyledText::new(text).with_highlights(hl)).on_click(ranges, move |ix, _, cx| {
                if let Some(&(a, b)) = links.get(ix) {
                    cx.open_url(&source[a..b]);
                }
            });
            frame.child(div().when(!d.wrap, |el| el.whitespace_nowrap()).child(interactive))
        } else {
            let mut col = div().flex().flex_col();
            for line in text.split('\n').take(50_000) {
                col = col.child(div().min_h(px(size * 1.6)).when(!d.wrap, |el| el.whitespace_nowrap()).child(SharedString::from(line.to_string())));
            }
            frame.child(col)
        }
    }
    .into_any_element();
    if content.truncated {
        let note = root.t("truncated").replace("{n}", &sono_app::format::grouped(TEXT_DISPLAY_LIMIT as u64));
        out = div().flex().flex_col().gap(px(8.)).child(out).child(tip(note)).into_any_element();
    }
    out
}
