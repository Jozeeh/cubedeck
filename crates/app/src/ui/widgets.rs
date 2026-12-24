//! Piezas visuales reutilizables (botones, tarjetas, etiquetas, chips).

use gpui::prelude::*;
use gpui::{
    div, rgb, AnyElement, App, ClickEvent, Div, ElementId, FontWeight, Rgba, SharedString,
    Window,
};

use super::px;
use crate::theme::*;

pub fn label_section(text: impl Into<SharedString>) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(8.5))
        .text_color(mute())
        .child(text.into())
}

pub fn eyebrow(text: impl Into<SharedString>, color: Rgba) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(8.5))
        .text_color(color)
        .child(text.into())
}

pub fn mono(text: impl Into<SharedString>, size: f32, color: Rgba) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(size))
        .text_color(color)
        .child(text.into())
}

pub fn title(text: impl Into<SharedString>, size: f32) -> Div {
    div()
        .font_family(DISPLAY)
        .font_weight(FontWeight::BOLD)
        .text_size(px(size))
        .text_color(ink())
        .child(text.into())
}

pub fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .bg(paper3())
        .border_1()
        .border_color(rule())
        .rounded(px(6.))
}

pub fn card_pad() -> Div {
    card().p(px(16.))
}

pub fn hrule() -> Div {
    div().flex_none().h(px(1.)).w_full().bg(rule())
}

pub fn hrule_soft() -> Div {
    div().flex_none().h(px(1.)).w_full().bg(rule_soft())
}

pub fn btn_primary(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .h(px(32.))
        .px(px(14.))
        .rounded(px(4.))
        .bg(navy())
        .text_color(paper3())
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0x183B5A)))
        .active(|s| s.opacity(0.85))
        .child(label.into())
        .on_click(on_click)
        .into_any_element()
}

pub fn btn_secondary(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .h(px(32.))
        .px(px(14.))
        .rounded(px(4.))
        .bg(paper3())
        .border_1()
        .border_color(rule())
        .text_color(ink())
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|s| s.bg(paper2()))
        .active(|s| s.opacity(0.85))
        .child(label.into())
        .on_click(on_click)
        .into_any_element()
}

pub fn btn_danger(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .h(px(32.))
        .px(px(14.))
        .rounded(px(4.))
        .bg(red())
        .text_color(paper3())
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|s| s.opacity(0.9))
        .child(label.into())
        .on_click(on_click)
        .into_any_element()
}

pub fn btn_ghost(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .h(px(26.))
        .px(px(8.))
        .rounded(px(4.))
        .text_color(ink_soft())
        .text_size(px(10.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|s| s.bg(paper2()))
        .child(label.into())
        .on_click(on_click)
        .into_any_element()
}

pub fn chip(text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .h(px(18.))
        .px(px(7.))
        .rounded(px(3.))
        .border_1()
        .border_color(rule_soft())
        .bg(paper3())
        .font_family(MONO)
        .text_size(px(7.5))
        .text_color(mute())
        .child(text.into())
}

pub fn pill(text: impl Into<SharedString>, bg: Rgba, fg: Rgba) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .h(px(18.))
        .px(px(7.))
        .rounded(px(3.))
        .bg(bg)
        .font_family(MONO)
        .text_size(px(7.5))
        .text_color(fg)
        .child(text.into())
}

pub fn dot(color: Rgba) -> Div {
    div().flex_none().w(px(6.)).h(px(6.)).rounded(px(3.)).bg(color)
}

pub fn kv_row(label: &str, value: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .py(px(2.))
        .child(
            div()
                .text_size(px(9.5))
                .text_color(mute())
                .child(label.to_string()),
        )
        .child(
            div()
                .font_family(MONO)
                .text_size(px(9.))
                .text_color(ink_soft())
                .child(value.into()),
        )
}

pub fn glyph(symbol: &'static str, color: Rgba, size: f32) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(px(size))
        .h(px(size))
        .font_family(SANS)
        .text_size(px(size * 0.86))
        .text_color(color)
        .child(symbol)
}

/// Fondo de panel de consola oscuro.
pub fn console_panel() -> Div {
    div()
        .flex()
        .flex_col()
        .bg(console_bg())
        .border_1()
        .border_color(console_rule())
        .rounded(px(4.))
}

pub fn empty_state(title_text: &str, body: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .w_full()
        .py(px(48.))
        .child(
            div()
                .font_family(DISPLAY)
                .font_weight(FontWeight::BOLD)
                .text_size(px(15.))
                .text_color(ink_soft())
                .child(title_text.to_string()),
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(mute())
                .child(body.to_string()),
        )
}
