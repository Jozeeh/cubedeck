//! Tokens visuales de CubeDeck (ver `docs/DESIGN.md`).
//!
//! El tema activo es global (`papel` claro por defecto u `noche` oscuro) y lo
//! fija la preferencia `theme`. Las consolas siempre usan fondo oscuro.

use std::sync::atomic::{AtomicU8, Ordering};

use gpui::{rgb, rgba, Rgba};

pub const SANS: &str = "IBM Plex Sans";
pub const MONO: &str = "IBM Plex Mono";
pub const DISPLAY: &str = "Archivo";

pub const TITLE_BAR_H: f32 = 40.0;
pub const TABS_H: f32 = 44.0;
pub const SUBTABS_H: f32 = 38.0;
pub const STATUS_H: f32 = 28.0;
pub const RAIL_W: f32 = 300.0;
pub const PAD_X: f32 = 28.0;

static DARK_MODE: AtomicU8 = AtomicU8::new(0);

/// Activa o desactiva el tema oscuro (`noche`).
pub fn set_dark(dark: bool) {
    DARK_MODE.store(u8::from(dark), Ordering::Relaxed);
}

pub fn is_dark() -> bool {
    DARK_MODE.load(Ordering::Relaxed) == 1
}

/// Aplica el tema guardado en preferencias (`papel` o `noche`).
pub fn apply_theme(name: &str) {
    set_dark(name.eq_ignore_ascii_case("noche") || name.eq_ignore_ascii_case("dark"));
}

pub fn paper() -> Rgba {
    if is_dark() {
        rgb(0x0F151C)
    } else {
        rgb(0xE9EEF3)
    }
}
pub fn paper2() -> Rgba {
    if is_dark() {
        rgb(0x0A1016)
    } else {
        rgb(0xDCE3EA)
    }
}
pub fn paper3() -> Rgba {
    if is_dark() {
        rgb(0x161F29)
    } else {
        rgb(0xF8FAFC)
    }
}
pub fn rule() -> Rgba {
    if is_dark() {
        rgb(0x33455A)
    } else {
        rgb(0xAEB9C4)
    }
}
pub fn rule_soft() -> Rgba {
    if is_dark() {
        rgb(0x243241)
    } else {
        rgb(0xC7D1DA)
    }
}
pub fn ink() -> Rgba {
    if is_dark() {
        rgb(0xE9EFF5)
    } else {
        rgb(0x1B1B1B)
    }
}
pub fn ink_soft() -> Rgba {
    if is_dark() {
        rgb(0xC3D0DC)
    } else {
        rgb(0x333B42)
    }
}
pub fn mute() -> Rgba {
    if is_dark() {
        rgb(0x8FA1B3)
    } else {
        rgb(0x5F6B75)
    }
}
pub fn navy() -> Rgba {
    if is_dark() {
        rgb(0x6FA9D8)
    } else {
        rgb(0x1F4A70)
    }
}
pub fn red() -> Rgba {
    if is_dark() {
        rgb(0xF07A82)
    } else {
        rgb(0xDC2634)
    }
}
pub fn ok_bg() -> Rgba {
    if is_dark() {
        rgb(0x1A2C3C)
    } else {
        rgb(0xE2EAF1)
    }
}
pub fn err_bg() -> Rgba {
    if is_dark() {
        rgb(0x3A1C20)
    } else {
        rgb(0xFBE6E8)
    }
}
pub fn warn_bg() -> Rgba {
    if is_dark() {
        rgb(0x1C2733)
    } else {
        rgb(0xF0F3F6)
    }
}

/// Fondo de elementos al pasar el ratón.
pub fn hover_bg() -> Rgba {
    if is_dark() {
        rgb(0x1F2B38)
    } else {
        rgb(0xE4EAF0)
    }
}

/// Fondo de botones primarios al pasar el ratón.
pub fn navy_hover() -> Rgba {
    if is_dark() {
        rgb(0x5D95C2)
    } else {
        rgb(0x183B5A)
    }
}

/// Fondo de campos de texto enfocados.
pub fn field_bg() -> Rgba {
    if is_dark() {
        rgb(0x111923)
    } else {
        rgb(0xFFFFFF)
    }
}

/// Fondo del velo de los modales.
pub fn overlay_bg() -> Rgba {
    if is_dark() {
        rgba(0x05080CBF)
    } else {
        rgba(0x0D141AA6)
    }
}

/// Fondo de los avisos temporales.
pub fn toast_bg(error: bool) -> Rgba {
    match (error, is_dark()) {
        (true, true) => rgb(0x4A1D22),
        (true, false) => rgb(0x3A1519),
        (false, true) => rgb(0x1B3A54),
        (false, false) => rgb(0x16324A),
    }
}

/// Color de aviso (ámbar) legible en ambos temas.
pub fn amber() -> Rgba {
    if is_dark() {
        rgb(0xEFB54A)
    } else {
        rgb(0x9A6A12)
    }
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
