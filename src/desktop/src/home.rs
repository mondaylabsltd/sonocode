//! The home screen (the website's hero): the headline, Send and Receive, the version.

use crate::app::Root;
use crate::theme::*;
use gpui::{div, linear_color_stop, linear_gradient, prelude::*, px, AnyElement, Context, FontWeight, Window};
use sono_app::app::{Event, Screen};
use sono_app::i18n::Lang;

/// The sound bars beside the headline (the website's `.wave`), still: a bell of heights.
fn wave() -> AnyElement {
    let mut row = div()
        .w_full()
        .h(px(220.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.))
        .rounded(px(28.))
        .border_1()
        .border_color(line())
        .bg(linear_gradient(160., linear_color_stop(c(0x1a2346), 0.), linear_color_stop(c(0x0e111a), 0.8)));
    let n = 28;
    for i in 0..n {
        let x = i as f32 / (n - 1) as f32;
        let bell = (-((x - 0.5) * 3.2).powi(2)).exp();
        let ripple = 0.5 + 0.5 * (x * 19.0).sin() * (x * 7.0).cos();
        let h = 18.0 + 140.0 * bell * (0.45 + 0.55 * ripple);
        row = row.child(
            div()
                .w(px(6.))
                .h(px(h))
                .rounded(px(3.))
                .opacity(0.9)
                .bg(linear_gradient(180., linear_color_stop(c(ACCENT2), 0.), linear_color_stop(c(ACCENT), 1.))),
        );
    }
    row.into_any_element()
}

pub fn render(root: &mut Root, window: &mut Window, _cx: &mut Context<Root>) -> AnyElement {
    let (r1, r2) = (root.rt.clone(), root.rt.clone());
    let lang = root.view.lang;
    let width = f32::from(window.viewport_size().width);
    let wide = width >= 860.0;
    let title = root.t("heroTitle");
    let part = if lang == Lang::Zh { "声音" } else { "sound" };
    let text = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(
            div()
                .text_size(px(if wide { 56. } else { 42. }))
                .line_height(px(if wide { 60. } else { 46. }))
                .font_weight(FontWeight::BOLD)
                .mb(px(18.))
                .child(gradient_text(title, part)),
        )
        .child(div().max_w(px(520.)).text_size(px(17.)).line_height(px(26.)).text_color(c(MUTED)).mb(px(24.)).child(root.t("heroSub")))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(10.))
                .child(button("go-send", root.t("send"), Btn::Primary, true, true, move |_, _| r1.dispatch(Event::Navigate { screen: Screen::Send })))
                .child(button("go-recv", root.t("receive"), Btn::Normal, true, true, move |_, _| r2.dispatch(Event::Navigate { screen: Screen::Receive }))),
        )
        .child(div().mt(px(14.)).text_size(px(13.5)).text_color(c(FAINT)).child(root.t("heroNote")));
    let hero = if wide {
        div().w_full().flex().items_center().gap(px(40.)).child(text).child(div().w(px(380.)).flex_none().child(wave()))
    } else {
        div().w_full().flex().flex_col().gap(px(32.)).child(text).child(wave())
    };
    let site = |page: &str| if lang == Lang::Zh { format!("https://sonocode.link/zh/{page}") } else { format!("https://sonocode.link/{page}") };
    let link = |id: &'static str, label: &str, url: String| {
        div()
            .id(id)
            .cursor_pointer()
            .hover(|s| s.text_color(c(TEXT)))
            .child(label.to_string())
            .on_click(move |_, _, cx| cx.open_url(&url))
    };
    let footer = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(16.))
        .pt(px(18.))
        .border_t_1()
        .border_color(line())
        .text_size(px(13.))
        .text_color(c(FAINT))
        .child(link("privacy", root.t("privacy"), site("privacy")))
        .child(link("terms", root.t("terms"), site("terms")))
        .child(div().flex_1())
        .child(div().font_family(MONO).text_size(px(12.)).child(format!("{} {}", root.t("version"), root.view.build)));
    div()
        .id("home")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .child(
            div()
                .w_full()
                .max_w(px(1040.))
                .min_h_full()
                .mx_auto()
                .px(px(28.))
                .flex()
                .flex_col()
                .child(div().flex_1().min_h(px(40.)))
                .child(hero)
                .child(div().flex_1().min_h(px(40.)))
                .child(div().pb(px(20.)).child(footer)),
        )
        .into_any_element()
}
