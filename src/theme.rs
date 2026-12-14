use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use gpui::{Hsla, Pixels, Rgba, px};

use crate::models::{AppearanceSettings, Theme};

static LIGHT_THEME: AtomicBool = AtomicBool::new(false);
static FONT_SCALE_BITS: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());

/// Publishes the appearance settings read by `rgb` and `fs` on every render.
pub(crate) fn apply(settings: &AppearanceSettings) {
    LIGHT_THEME.store(settings.theme == Theme::Light, Ordering::Relaxed);
    FONT_SCALE_BITS.store(settings.font_scale().to_bits(), Ordering::Relaxed);
}

/// Drop-in replacement for `gpui::rgb`. The palette in the views is written for
/// the dark theme; the light theme mirrors each color's lightness and keeps
/// its hue and saturation.
pub(crate) fn rgb(hex: u32) -> Rgba {
    let color = gpui::rgb(hex);
    if !LIGHT_THEME.load(Ordering::Relaxed) {
        return color;
    }

    let mut hsla: Hsla = color.into();
    hsla.l = 1.0 - hsla.l;
    hsla.into()
}

/// Font size in pixels, scaled by the user's font size setting.
pub(crate) fn fs(size: f32) -> Pixels {
    px(size * f32::from_bits(FONT_SCALE_BITS.load(Ordering::Relaxed)))
}
