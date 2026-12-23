//! How large the person has made Windows' text.
//!
//! Windows lets a person make its text larger than it comes, up to two and a quarter times (Settings, Accessibility,
//! Text size), and XAML then draws every word that much larger by itself. What a program reckons for itself does not
//! follow: a column as wide as its longest word's letters, a row as high as two lines. [`text_scale`] is the factor she
//! set, for a program to reckon such measures at the size she reads the words in.

#![allow(
    unsafe_code,
    reason = "Windows' setting is read through its own class, which nothing safe beneath this crate reaches"
)]

use std::cell::OnceCell;

use self::bindings::UISettings;

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    dead_code,
    elided_lifetimes_in_paths,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    trivial_casts,
    unreachable_pub,
    unsafe_code,
    reason = "written by Microsoft's generator from Windows' own metadata: see `tools/bind`"
)]
#[rustfmt::skip]
mod bindings;

thread_local! {
    /// Windows' settings as this thread reads them, made once: none where Windows gives none.
    static SETTINGS: OnceCell<Option<UISettings>> = const { OnceCell::new() };
}

/// The factor the person has set Windows' text to: one as Windows comes, and at most two and a quarter. Where Windows
/// does not answer it is one, so nothing is drawn larger than she asked.
///
/// It is read each time it is asked, so a drawing made after she moved the setting reckons by the new size. Ask it on
/// the window's thread.
///
/// ```no_run
/// // A column as wide as twelve letters of her text, at whatever size she reads it.
/// let wide = 12.0 * 7.5 * pamba_windows::old::text_scale();
/// ```
#[must_use]
pub fn text_scale() -> f64 {
    SETTINGS.with(|held| {
        let factor = held
            .get_or_init(|| UISettings::new().ok())
            .as_ref()
            .and_then(|settings| settings.TextScaleFactor().ok());
        factor
            .filter(|factor| factor.is_finite())
            .map_or(1.0, |factor| factor.clamp(1.0, 2.25))
    })
}
