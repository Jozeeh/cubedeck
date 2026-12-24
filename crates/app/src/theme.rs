//! Tokens visuales de CubeDeck (ver `docs/DESIGN.md`).

use gpui::{rgb, Rgba};

pub const SANS: &str = "IBM Plex Sans";
pub const MONO: &str = "IBM Plex Mono";
pub const DISPLAY: &str = "Archivo";

pub const TITLE_BAR_H: f32 = 40.0;
pub const TABS_H: f32 = 44.0;
pub const SUBTABS_H: f32 = 38.0;
pub const STATUS_H: f32 = 28.0;
pub const RAIL_W: f32 = 300.0;
pub const PAD_X: f32 = 28.0;

pub fn paper() -> Rgba {
    rgb(0xE9EEF3)
}
pub fn paper2() -> Rgba {
    rgb(0xDCE3EA)
}
pub fn paper3() -> Rgba {
    rgb(0xF8FAFC)
}
pub fn rule() -> Rgba {
    rgb(0xAEB9C4)
}
pub fn rule_soft() -> Rgba {
    rgb(0xC7D1DA)
}
pub fn ink() -> Rgba {
    rgb(0x1B1B1B)
}
pub fn ink_soft() -> Rgba {
    rgb(0x333B42)
}
pub fn mute() -> Rgba {
    rgb(0x5F6B75)
}
pub fn navy() -> Rgba {
    rgb(0x1F4A70)
}
pub fn red() -> Rgba {
    rgb(0xDC2634)
}
pub fn ok_bg() -> Rgba {
    rgb(0xE2EAF1)
}
pub fn err_bg() -> Rgba {
    rgb(0xFBE6E8)
}
pub fn warn_bg() -> Rgba {
    rgb(0xF0F3F6)
}

pub fn console_bg() -> Rgba {
    rgb(0x12161A)
}
pub fn console_head() -> Rgba {
    rgb(0x1B2229)
}
pub fn console_rule() -> Rgba {
    rgb(0x2C343C)
}
pub fn console_ink() -> Rgba {
    rgb(0xE6EBF0)
}
pub fn console_dim() -> Rgba {
    rgb(0x8493A1)
}
pub fn console_info() -> Rgba {
    rgb(0x9FC1DC)
}
pub fn console_warn() -> Rgba {
    rgb(0xEFB54A)
}
pub fn console_error() -> Rgba {
    rgb(0xEE7B6B)
}
pub fn console_ok() -> Rgba {
    rgb(0x7BE08A)
}
