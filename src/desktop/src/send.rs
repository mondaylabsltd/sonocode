//! The sender (the website's send page): pick a file or type a message; then the stage with the
//! live spectrum of what plays, the figures and the controls; always below, speed, sound and volume.

use crate::app::{h1, page, Root};
use crate::theme::*;
use gpui::{
    div, percentage, prelude::*, px, Animation, AnimationExt, AnyElement, Context, ExternalPaths, FontWeight, SharedString, Transformation,
    Window,
};
use sono_app::app::{Event, SendPhase, SourceTab, Style};
use std::time::Duration;

pub fn render(root: &mut Root, window: &mut Window, cx: &mut Context<Root>) -> AnyElement {
    let s = root.view.send.clone();
    let rt = root.rt.clone();
    let mut items: Vec<AnyElement> = vec![h1(root.t("sendTitle"))];
    match s.phase {
        SendPhase::Pick => {
            let r = rt.clone();
            items.push(
                div()
                    .flex()
                    .child(segmented(
                        "tabs",
                        vec![(SourceTab::File, root.t("tabFile").into()), (SourceTab::Text, root.t("tabText").into())],
                        s.tab,
                        move |tab, _, _| r.dispatch(Event::SourceTab { tab }),
                    ))
                    .into_any_element(),
            );
            if s.tab == SourceTab::File {
                items.push(drop_area(root));
            } else {
                let placeholder: SharedString = root.t("textPh").into();
                let r = rt.clone();
                root.text_area.update(cx, |t, _| {
                    t.placeholder = placeholder;
                    if t.on_submit.is_none() {
                        t.on_submit = Some(Box::new(move || r.dispatch(Event::SendText)));
                    }
                });
                items.push(root.text_area.clone().into_any_element());
                let r = rt.clone();
                items.push(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(tip(s.text_info.clone()).flex_1().min_w_0())
                        .child(button("send-text", root.t("sendText"), Btn::Primary, false, s.can_send_text, move |_, _| r.dispatch(Event::SendText)))
                        .into_any_element(),
                );
            }
        }
        SendPhase::Preparing => {
            // the text box is gone: keys (Space, Esc) go to the root again
            if root.text_area.read(cx).focus_handle.is_focused(window) {
                root.focus.focus(window, cx);
            }
            items.push(preparing(root.t("preparing")));
        }
        SendPhase::Ready => {
            if root.text_area.read(cx).focus_handle.is_focused(window) {
                root.focus.focus(window, cx);
            }
            let status = pill(root.t(if s.playing { "playing" } else { "paused" }), s.playing);
            items.push(stage(root.bars.clone(), true, s.label.clone(), status).into_any_element());
            items.push(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(10.))
                    .child(stat(root.t("onAir"), s.payload_text.clone()))
                    .child(stat(root.t("onePass"), s.estimate_text.clone()))
                    .child(stat(root.t("played"), s.played_text.clone()))
                    .into_any_element(),
            );
            let (r1, r2) = (rt.clone(), rt.clone());
            items.push(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(button("play", root.t(if s.playing { "pause" } else { "play" }), Btn::Primary, false, true, move |_, _| r1.dispatch(Event::TogglePlay)))
                    .child(button("stop", root.t("close"), Btn::Normal, false, true, move |_, _| r2.dispatch(Event::CloseSend)))
                    .into_any_element(),
            );
        }
    }
    if let Some(e) = &s.error {
        items.push(err(e.clone()).into_any_element());
    }
    items.push(speeds(root));
    items.push(sound(root));
    items.push(volume(root));
    items.push(tip(root.t("sendTip")).into_any_element());
    page("send", items)
}

/// The file area (`.drop`): click to choose, or drop a file on it (or anywhere in the window).
fn drop_area(root: &Root) -> AnyElement {
    let rt = root.rt.clone();
    div()
        .id("drop")
        .w_full()
        .min_h(px(180.))
        .p(px(24.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .rounded(px(RADIUS))
        .border(px(1.5))
        .border_dashed()
        .border_color(line2())
        .bg(c(BG2))
        .cursor_pointer()
        .hover(|s| s.border_color(c(ACCENT)))
        .drag_over::<ExternalPaths>(|s, _, _, _| s.border_color(c(ACCENT)).bg(tint(ACCENT, 0.06)))
        .on_click(move |_, _, _| rt.dispatch(Event::PickFile))
        .child(icon("upload", 28., c(ACCENT)).mb(px(6.)))
        .child(div().text_size(px(17.)).font_weight(FontWeight::BOLD).child(root.t("dropTitle")))
        .child(div().text_color(c(MUTED)).text_center().child(root.t("dropDesc")))
        .into_any_element()
}

fn preparing(label: &str) -> AnyElement {
    div()
        .w_full()
        .h(px(180.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(line())
        .bg(c(PANEL))
        .child(
            icon("spinner", 28., c(ACCENT))
                .with_animation("spin", Animation::new(Duration::from_millis(900)).repeat(), |svg, t| svg.with_transformation(Transformation::rotate(percentage(t)))),
        )
        .child(tip(label.to_string()))
        .into_any_element()
}

/// Speed: five choices with their rates (`.speeds`).
fn speeds(root: &Root) -> AnyElement {
    let s = &root.view.send;
    let mut grid = div().w_full().flex().flex_wrap().gap(px(8.));
    for (i, o) in s.speeds.iter().enumerate() {
        let on = o.id == s.speed;
        let (rt, value) = (root.rt.clone(), o.id);
        grid = grid.child(
            div()
                .id(SharedString::from(format!("speed-{i}")))
                .flex_1()
                .min_w(px(96.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .px(px(12.))
                .py(px(10.))
                .rounded(px(RADIUS_SM))
                .border_1()
                .border_color(if on { c(ACCENT) } else { line() })
                .bg(if on { tint(ACCENT, 0.1) } else { c(BG2) })
                .when(!on, |d| d.hover(|st| st.border_color(line2())))
                .cursor_pointer()
                .on_click(move |_, _, _| rt.dispatch(Event::SetSpeed { value }))
                .child(div().font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(o.label.clone()))
                .child(div().text_size(px(12.)).text_color(c(MUTED)).whitespace_nowrap().child(o.rate_text.clone())),
        );
    }
    div().flex().flex_col().gap(px(8.)).child(field_label(root.t("speed"))).child(grid).into_any_element()
}

/// Sound: Signal, Genie, Chimes, Plain, and the tip.
fn sound(root: &Root) -> AnyElement {
    let rt = root.rt.clone();
    let seg = segmented(
        "style",
        vec![(Style::Signal, root.t("styleSignal").into()), (Style::Genie, root.t("styleGenie").into()), (Style::Chimes, root.t("styleChimes").into()), (Style::Plain, root.t("stylePlain").into())],
        root.view.send.style,
        move |value, _, _| rt.dispatch(Event::SetStyle { value }),
    );
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(field_label(root.t("sound")))
        .child(div().flex().flex_wrap().items_center().gap(px(10.)).child(seg).child(tip(root.t("styleTip")).flex_1().min_w(px(200.))))
        .into_any_element()
}

/// Volume: a slider from 5 % to 100 % in steps of 5.
fn volume(root: &Root) -> AnyElement {
    let s = &root.view.send;
    let rt = root.rt.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(field_label(format!("{} · {}", root.t("volume"), s.volume_text)))
        .child(slider(&root.volume_slider, s.volume, 0.05, 1.0, 0.05, move |value, _, _| rt.dispatch(Event::SetVolume { value })))
        .into_any_element()
}
