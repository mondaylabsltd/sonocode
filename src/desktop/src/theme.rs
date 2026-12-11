//! The website's design tokens (`src/website/src/app.css`) and the widgets every screen uses.

use gpui::{
    canvas, div, fill, linear_color_stop, linear_gradient, point, prelude::*, px, rgb, size, svg, App, Bounds, Corners, DispatchPhase, Div,
    ElementId, FontWeight, HighlightStyle, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Rgba, ScrollWheelEvent,
    SharedString, Stateful, StyledText, Window,
};
use std::cell::Cell;
use std::rc::Rc;

pub const BG: u32 = 0x08090d;
pub const BG2: u32 = 0x0d1017;
pub const PANEL: u32 = 0x11141c;
pub const PANEL2: u32 = 0x161a24;
pub const TEXT: u32 = 0xeaedf3;
pub const MUTED: u32 = 0x8c94a6;
pub const FAINT: u32 = 0x5c6476;
pub const ACCENT: u32 = 0x7c9cff;
pub const ACCENT2: u32 = 0x5ee6c3;
pub const VIOLET: u32 = 0x9b7cff;
pub const WARM: u32 = 0xffb86b;
pub const RED: u32 = 0xff6b7d;
/// Bars of a microphone that hears no sender yet.
pub const IDLE_BAR: u32 = 0x3a4258;
/// Text on the primary (gradient) buttons.
pub const ON_ACCENT: u32 = 0x0b0d14;

pub const RADIUS: f32 = 18.0;
pub const RADIUS_SM: f32 = 11.0;

pub fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// White at an opacity (the web's rgba(255,255,255,a)).
pub fn white(a: f32) -> Hsla {
    Rgba { r: 1.0, g: 1.0, b: 1.0, a }.into()
}

pub fn line() -> Hsla {
    white(0.08)
}
pub fn line2() -> Hsla {
    white(0.14)
}

/// A colour at an opacity.
pub fn tint(hex: u32, a: f32) -> Hsla {
    let mut r: Rgba = rgb(hex);
    r.a = a;
    r.into()
}

/// Monospace face: Menlo ships with macOS, Consolas with Windows, DejaVu Sans Mono with most
/// Linux desktops (GPUI falls back to a sans face when one is missing).
#[cfg(target_os = "macos")]
pub const MONO: &str = "Menlo";
#[cfg(target_os = "windows")]
pub const MONO: &str = "Consolas";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub const MONO: &str = "DejaVu Sans Mono";

/// Room the top bar leaves on its left for macOS's traffic lights (the title bar is transparent
/// and the content runs under it); Windows and Linux have the system title bar above.
pub fn traffic_inset(window: &Window) -> f32 {
    if cfg!(target_os = "macos") && !window.is_fullscreen() {
        74.0
    } else {
        0.0
    }
}

pub fn icon(name: &str, size: f32, color: Hsla) -> gpui::Svg {
    svg().path(SharedString::from(format!("icons/{name}.svg"))).size(px(size)).text_color(color).flex_none()
}

/// The brand mark: three rounded sound bars (teal, blue, teal) in a rounded square.
pub fn mark(side: f32) -> Div {
    let k = side / 30.0;
    let bar = |h: f32, color: u32| div().w(px(3.5 * k)).h(px(h * k)).rounded(px(2.0 * k)).bg(c(color));
    div()
        .size(px(side))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(3.0 * k))
        .rounded(px(9.0 * k))
        .bg(linear_gradient(140., linear_color_stop(c(0x1a2140), 0.), linear_color_stop(c(0x10131c), 1.)))
        .border_1()
        .border_color(line2())
        .child(bar(8.0, ACCENT2))
        .child(bar(15.0, ACCENT))
        .child(bar(11.0, ACCENT2))
}

/// Text with `part` in the hero gradient (teal → blue → violet), one colour per character.
pub fn gradient_text(text: &str, part: &str) -> StyledText {
    let stops: [(f32, Rgba); 3] = [(0.0, rgb(ACCENT2)), (0.6, rgb(ACCENT)), (1.0, rgb(0xb28cff))];
    let mut highlights = Vec::new();
    if let Some(start) = (!part.is_empty()).then(|| text.find(part)).flatten() {
        let n = part.chars().count().max(1) as f32;
        for (i, (at, ch)) in part.char_indices().enumerate() {
            // the colour at the middle of each character
            let t = (i as f32 + 0.5) / n;
            let (a, b) = if t <= stops[1].0 { (stops[0], stops[1]) } else { (stops[1], stops[2]) };
            let k = ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
            let mix = Rgba { r: a.1.r + (b.1.r - a.1.r) * k, g: a.1.g + (b.1.g - a.1.g) * k, b: a.1.b + (b.1.b - a.1.b) * k, a: 1.0 };
            let color: Hsla = mix.into();
            let from = start + at;
            highlights.push((from..from + ch.len_utf8(), HighlightStyle { color: Some(color), ..Default::default() }));
        }
    }
    StyledText::new(text.to_string()).with_highlights(highlights)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Btn {
    /// The gradient button with dark text.
    Primary,
    Normal,
    /// No background until hovered.
    Ghost,
}

/// A pill button (`.btn`, `.btn.primary`, `.btn.ghost`; `big`: `.btn.big`).
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: Btn,
    big: bool,
    enabled: bool,
    on: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let mut b = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .min_h(px(if big { 54. } else { 44. }))
        .px(px(if big { 30. } else { 20. }))
        .rounded_full()
        .border_1()
        .text_size(px(if big { 17. } else { 15. }))
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .child(label.into());
    b = match kind {
        Btn::Primary => b
            .bg(linear_gradient(135., linear_color_stop(c(ACCENT), 0.), linear_color_stop(c(VIOLET), 1.)))
            .border_color(gpui::transparent_black())
            .text_color(c(ON_ACCENT))
            .when(enabled, |b| b.hover(|s| s.bg(linear_gradient(135., linear_color_stop(c(0x8ba8ff), 0.), linear_color_stop(c(0xa98cff), 1.))))),
        Btn::Normal => b.bg(c(PANEL2)).border_color(line2()).text_color(c(TEXT)).when(enabled, |b| b.hover(|s| s.bg(c(0x1d2230)))),
        Btn::Ghost => b.border_color(line2()).text_color(c(TEXT)).when(enabled, |b| b.hover(|s| s.bg(c(PANEL2)))),
    };
    if enabled {
        b.cursor_pointer().on_click(move |_, w, cx| on(w, cx))
    } else {
        b.opacity(0.45)
    }
}

/// The web's `.seg`: a pill holding pill buttons; the chosen one is raised.
pub fn segmented<T: Clone + PartialEq + 'static>(id: &str, items: Vec<(T, SharedString)>, selected: T, pick: impl Fn(T, &mut Window, &mut App) + 'static) -> Div {
    let pick = Rc::new(pick);
    let mut row = div().flex().flex_none().p(px(4.)).gap(px(4.)).rounded_full().bg(c(BG2)).border_1().border_color(line());
    for (i, (value, label)) in items.into_iter().enumerate() {
        let on = value == selected;
        let pick = pick.clone();
        row = row.child(
            div()
                .id(SharedString::from(format!("{id}-{i}")))
                .flex()
                .items_center()
                .justify_center()
                .px(px(16.))
                .py(px(7.))
                .rounded_full()
                .border_1()
                .text_size(px(14.5))
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap()
                .when(on, |d| d.bg(c(PANEL2)).border_color(line2()).text_color(c(TEXT)))
                .when(!on, |d| d.border_color(gpui::transparent_black()).text_color(c(MUTED)).hover(|s| s.text_color(c(TEXT))).cursor_pointer())
                .child(label)
                .on_click(move |_, w, cx| {
                    if !on {
                        pick(value.clone(), w, cx)
                    }
                }),
        );
    }
    row
}

/// A panel (`.panel`).
pub fn panel() -> Div {
    div().w_full().p(px(22.)).rounded(px(RADIUS)).bg(c(PANEL)).border_1().border_color(line())
}

/// A small muted line (`.tip`).
pub fn tip(text: impl Into<SharedString>) -> Div {
    div().text_size(px(13.5)).line_height(px(21.)).text_color(c(MUTED)).child(text.into())
}

/// An error line (`.tip.err`).
pub fn err(text: impl Into<SharedString>) -> Div {
    tip(text).text_color(c(RED))
}

/// A small label (`.field > span`).
pub fn field_label(text: impl Into<SharedString>) -> Div {
    div().text_size(px(13.)).text_color(c(MUTED)).child(text.into())
}

/// The status pill (`.pill`, `.pill.live` with its dot).
pub fn pill(text: impl Into<SharedString>, live: bool) -> Div {
    let mut p = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .px(px(10.))
        .py(px(3.))
        .rounded_full()
        .bg(white(0.07))
        .text_size(px(12.5))
        .whitespace_nowrap()
        .text_color(c(if live { ACCENT2 } else { MUTED }));
    if live {
        p = p.child(div().size(px(7.)).rounded_full().bg(c(ACCENT2)));
    }
    p.child(text.into())
}

/// One figure of the stats row (`.stat`).
pub fn stat(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Div {
    div()
        .flex_1()
        .min_w(px(120.))
        .px(px(14.))
        .py(px(12.))
        .rounded(px(RADIUS_SM))
        .bg(c(BG2))
        .border_1()
        .border_color(line())
        .child(div().text_size(px(12.)).text_color(c(MUTED)).whitespace_nowrap().child(label.into()))
        .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().overflow_hidden().text_ellipsis().child(value.into()))
}

/// A horizontal progress bar (`.bar`), `fraction` 0..1.
pub fn progress_bar(fraction: f32) -> Div {
    div().h(px(10.)).w_full().rounded_full().bg(c(BG2)).border_1().border_color(line()).overflow_hidden().child(
        div()
            .h_full()
            .w(gpui::relative(fraction.clamp(0.0, 1.0)))
            .rounded_full()
            .bg(linear_gradient(90., linear_color_stop(c(ACCENT2), 0.), linear_color_stop(c(ACCENT), 1.))),
    )
}

/// The stage: the live spectrum bars, with a line of text and a pill at its bottom
/// (`.stage`, its canvas and `.over`). `heard`: the gradient bars; otherwise grey.
pub fn stage(bars: Vec<f32>, colored: bool, name: impl Into<SharedString>, status: Div) -> Div {
    let painter = canvas(
        |_, _, _| {},
        move |b: Bounds<gpui::Pixels>, _, window, _| {
            let n = bars.len().max(1);
            let (x0, y0) = (f32::from(b.origin.x), f32::from(b.origin.y));
            let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
            let bw = w / n as f32;
            for (i, &v) in bars.iter().enumerate() {
                let v = v.clamp(0.02, 1.0);
                let bh = v * h * 0.62;
                let x = x0 + i as f32 * bw + bw * 0.22;
                let y = y0 + h * 0.42 - bh / 2.0;
                let bounds = Bounds::new(point(px(x), px(y)), size(px(bw * 0.56), px(bh)));
                let color: gpui::Background = if colored {
                    // the web's gradient runs from teal at the bottom of the canvas to blue at its top
                    let at = |yy: f32| 1.0 - ((yy - y0) / h).clamp(0.0, 1.0);
                    let mix = |t: f32| -> Hsla {
                        let (a, z) = (rgb(ACCENT2), rgb(ACCENT));
                        Rgba { r: a.r + (z.r - a.r) * t, g: a.g + (z.g - a.g) * t, b: a.b + (z.b - a.b) * t, a: 1.0 }.into()
                    };
                    linear_gradient(0., linear_color_stop(mix(at(y + bh)), 0.), linear_color_stop(mix(at(y)), 1.))
                } else {
                    c(IDLE_BAR).into()
                };
                window.paint_quad(fill(bounds, color).corner_radii(Corners::all(px(bw * 0.28))));
            }
        },
    )
    .size_full();
    div()
        .w_full()
        .h(px(180.))
        .flex_none()
        .relative()
        .rounded(px(RADIUS))
        .border_1()
        .border_color(line())
        .overflow_hidden()
        .bg(linear_gradient(180., linear_color_stop(c(0x182040), 0.), linear_color_stop(c(PANEL), 0.6)))
        .child(painter)
        .child(
            div()
                .absolute()
                .left(px(16.))
                .right(px(16.))
                .bottom(px(14.))
                .flex()
                .items_end()
                .justify_between()
                .gap(px(12.))
                .child(div().min_w_0().font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().overflow_hidden().text_ellipsis().child(name.into()))
                .child(status),
        )
}

/// Drag state of a slider that outlives each render.
#[derive(Clone, Default)]
pub struct SliderState {
    dragging: Rc<Cell<bool>>,
    scroll: Rc<Cell<f32>>,
    last: Rc<Cell<f32>>,
}

/// The web's range input: a track, an accent fill and a round thumb, from `min` to `max` in
/// `step`s. Drag it, click anywhere on it, or scroll over it; `on_change` gets each new value once.
pub fn slider(state: &SliderState, value: f32, min: f32, max: f32, step: f32, on_change: impl Fn(f32, &mut Window, &mut App) + 'static) -> impl IntoElement {
    let st = state.clone();
    let on_change = Rc::new(on_change);
    let body = canvas(
        |_, _, _| {},
        move |bounds: Bounds<gpui::Pixels>, _, window, _| {
            let r = 9.0f32;
            let left = f32::from(bounds.origin.x) + r;
            let span = (f32::from(bounds.size.width) - 2.0 * r).max(1.0);
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0;
            let f = ((value - min) / (max - min)).clamp(0.0, 1.0);
            let x = left + f * span;
            let track = |x0: f32, x1: f32, color: Hsla, window: &mut Window| {
                let b = Bounds::new(point(px(x0), px(cy - 2.0)), size(px((x1 - x0).max(0.0)), px(4.0)));
                window.paint_quad(fill(b, color).corner_radii(Corners::all(px(2.0))));
            };
            track(left, left + span, line2(), window);
            track(left, x, c(ACCENT), window);
            let thumb = |rad: f32, color: Hsla, dy: f32, window: &mut Window| {
                let b = Bounds::new(point(px(x - rad), px(cy - rad + dy)), size(px(2.0 * rad), px(2.0 * rad)));
                window.paint_quad(fill(b, color).corner_radii(Corners::all(px(rad))));
            };
            thumb(r + 1.0, Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.3 }.into(), 1.0, window);
            thumb(r, c(ACCENT), 0.0, window);

            let quantize = move |v: f32| (min + ((v - min) / step).round() * step).clamp(min, max);
            let pick = move |x: f32| quantize(min + ((x - left) / span).clamp(0.0, 1.0) * (max - min));
            let emit = {
                let (st, on_change) = (st.clone(), on_change.clone());
                move |v: f32, window: &mut Window, cx: &mut App| {
                    if (v - st.last.get()).abs() > step / 4.0 || (v - value).abs() > step / 4.0 {
                        st.last.set(v);
                        on_change(v, window, cx);
                    }
                }
            };
            {
                let (st, emit) = (st.clone(), emit.clone());
                window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && ev.button == MouseButton::Left && bounds.contains(&ev.position) {
                        st.dragging.set(true);
                        emit(pick(f32::from(ev.position.x)), window, cx);
                    }
                });
            }
            {
                let (st, emit) = (st.clone(), emit.clone());
                window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || !st.dragging.get() {
                        return;
                    }
                    if ev.pressed_button == Some(MouseButton::Left) {
                        emit(pick(f32::from(ev.position.x)), window, cx);
                    } else {
                        st.dragging.set(false);
                    }
                });
            }
            {
                let st = st.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, _| st.dragging.set(false));
            }
            {
                let (st, emit) = (st.clone(), emit.clone());
                window.on_mouse_event(move |ev: &ScrollWheelEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || !bounds.contains(&ev.position) {
                        return;
                    }
                    let d = ev.delta.pixel_delta(px(16.0));
                    let acc = st.scroll.get() + f32::from(d.x) - f32::from(d.y);
                    let steps = (acc / 12.0).trunc();
                    st.scroll.set(acc - steps * 12.0);
                    if steps != 0.0 {
                        emit(quantize(value + steps * step), window, cx);
                    }
                });
            }
        },
    )
    .size_full();
    div().w_full().h(px(32.)).cursor_pointer().child(body)
}
