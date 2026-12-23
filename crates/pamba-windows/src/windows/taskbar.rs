//! What needs her, marked on the window's taskbar button while the window is behind.

#![allow(
    unsafe_code,
    reason = "the taskbar's mark, its flash and the window's messages are reached through Windows' C interface, and nothing safe beneath this crate offers them"
)]

use std::cell::RefCell;
use std::ffi::c_void;
use std::iter::once;
use std::ptr::{null, null_mut};

use windows_core::{HSTRING, PCWSTR};

use self::bindings::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS,
    CLSCTX_INPROC_SERVER, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, CoCreateInstance, CreateBitmap,
    CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateIconIndirect, DEFAULT_CHARSET,
    DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DWORD_PTR,
    DefSubclassProc, DeleteDC, DeleteObject, DestroyIcon, DrawTextW, FLASHW_STOP, FLASHW_TRAY,
    FLASHWINFO, FW_SEMIBOLD, FlashWindowEx, GdiFlush, GetDpiForWindow, GetForegroundWindow,
    GetSysColor, GetSystemMetricsForDpi, HICON, HWND, ICONINFO, ITaskbarList3, LPARAM, LRESULT,
    OUT_TT_PRECIS, RECT, RegisterWindowMessageW, RemoveWindowSubclass, SM_CXSMICON, SelectObject,
    SetBkMode, SetTextColor, SetWindowSubclass, TRANSPARENT, TaskbarList, UINT, UINT_PTR,
    WM_DPICHANGED, WM_SETTINGCHANGE, WM_THEMECHANGED, WPARAM,
};
use crate::windows::beside;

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
pub(crate) mod bindings;

/// What needs her: how many things, and what Windows says of the mark on the window's taskbar
/// button, in the program's words. [`Window::needs`](crate::windows::Window::needs) declares it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Needs {
    count: u32,
    words: String,
}

impl Needs {
    /// Nothing needs her: the taskbar button carries no mark.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// `count` things need her, and `words` are what Windows says of the mark, as "3 need you".
    /// A count of nought is [`none`](Self::none).
    #[must_use]
    pub fn count(count: u32, words: impl Into<String>) -> Self {
        if count == 0 {
            return Self::none();
        }
        Self {
            count,
            words: words.into(),
        }
    }
}

/// What a change of the count asks of the taskbar button's flash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flash {
    /// Nothing.
    Leave,
    /// One flash, the button staying lit until she brings the window forward.
    Once,
    /// A flash standing is stopped.
    Stop,
}

/// The flash a count going from `before` to `after` asks for: one where more wait while the window
/// is not in front, a stop where none wait now.
fn flash(before: u32, after: u32, in_front: bool) -> Flash {
    if after == 0 && before > 0 {
        Flash::Stop
    } else if after > before && !in_front {
        Flash::Once
    } else {
        Flash::Leave
    }
}

/// The figures the mark shows for `count`: none at nought, the count to nine, then `9+`.
fn figures(count: u32) -> Option<String> {
    match count {
        0 => None,
        1..=9 => Some(count.to_string()),
        _ => Some("9+".to_owned()),
    }
}

/// Windows' critical colour, as its badges draw what needs attention, red, green and blue.
const CRITICAL: [u8; 3] = [0xC4, 0x2B, 0x1C];
/// The figures on it.
const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];

/// The mark's colours, red, green and blue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Colours {
    /// The circle.
    fill: [u8; 3],
    /// The figures.
    ink: [u8; 3],
    /// A ring at the circle's edge, in a contrast theme, where the lit button behind it takes the
    /// circle's own colour.
    ring: Option<[u8; 3]>,
}

/// The mark's pixels, `side` by `side`, blue, green, red and alpha, the colours not multiplied by
/// it: a circle across the whole side in `colours.fill`, its edge smoothed over a pixel, ringed
/// where `colours.ring` gives a ring, a sixteenth of the side wide, with the figures whose
/// coverage `ink_cover` holds, a byte a pixel, in `colours.ink`.
fn painted(side: usize, ink_cover: &[u8], colours: Colours) -> Vec<u8> {
    let Colours { fill, ink, ring } = colours;
    #[allow(
        clippy::cast_precision_loss,
        reason = "a side is a few dozen pixels, which a float holds exactly"
    )]
    let radius = side as f32 / 2.0;
    // A small icon is sixteen pixels at a scale of one.
    #[allow(clippy::cast_precision_loss, reason = "as `radius`")]
    let ring_width = side as f32 / 16.0;
    let mut out = Vec::with_capacity(side * side * 4);
    for row in 0..side {
        for column in 0..side {
            #[allow(clippy::cast_precision_loss, reason = "as `radius`")]
            let (x, y) = (column as f32 + 0.5 - radius, row as f32 + 0.5 - radius);
            let distance = x.hypot(y);
            let inside = (radius - distance + 0.5).clamp(0.0, 1.0);
            let ringed = ring.map_or(0.0, |_| {
                (distance - (radius - ring_width) + 0.5).clamp(0.0, 1.0)
            });
            let ring = ring.unwrap_or(fill);
            let cover = f32::from(ink_cover.get(row * side + column).copied().unwrap_or(0)) / 255.0;
            let mix = |fill: u8, ring: u8, ink: u8| {
                let ground = f32::from(fill) * (1.0 - ringed) + f32::from(ring) * ringed;
                let value = ground * (1.0 - cover) + f32::from(ink) * cover;
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "the value lies between two bytes' values and is rounded"
                )]
                let byte = value.round().clamp(0.0, 255.0) as u8;
                byte
            };
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "the coverage lies between nought and one"
            )]
            let alpha = (inside * 255.0).round() as u8;
            out.extend_from_slice(&[
                mix(fill[2], ring[2], ink[2]),
                mix(fill[1], ring[1], ink[1]),
                mix(fill[0], ring[0], ink[0]),
                alpha,
            ]);
        }
    }
    out
}

/// The mark's colours: Windows' critical colour with white figures, or in a contrast theme the
/// theme's highlight with its text's colour for the figures and the ring.
fn colours() -> Colours {
    if crate::windows::contrast::read().is_none() {
        return Colours {
            fill: CRITICAL,
            ink: WHITE,
            ring: None,
        };
    }
    let rgb = |index: i32| {
        // SAFETY: the call takes a colour's index and reads the system's colour for it.
        let colour = unsafe { GetSysColor(index) };
        let [red, green, blue, _] = colour.to_le_bytes();
        [red, green, blue]
    };
    let text = rgb(COLOR_HIGHLIGHTTEXT);
    Colours {
        fill: rgb(COLOR_HIGHLIGHT),
        ink: text,
        ring: Some(text),
    }
}

/// Windows' own type's coverage of `text`, centred in a square of `side`, a byte a pixel: white
/// drawn on black with grey smoothing, its green read.
fn ink_cover(text: &str, side: i32) -> Option<Vec<u8>> {
    let pixels = usize::try_from(side).ok()?.pow(2);
    let header = BITMAPINFOHEADER {
        biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).ok()?,
        biWidth: side,
        // From the top.
        biHeight: -side,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: u32::try_from(BI_RGB).ok()?,
        biSizeImage: 0,
        biXPelsPerMeter: 0,
        biYPelsPerMeter: 0,
        biClrUsed: 0,
        biClrImportant: 0,
    };
    // SAFETY: the bitmap info is the full structure the call reads; the bits it hands back hold
    // `side` by `side` pixels of four bytes, written by GDI on this thread and read once GDI has
    // flushed, before the bitmap is deleted. Each object made here is selected out and deleted
    // before the function returns.
    unsafe {
        let info = BITMAPINFO {
            bmiHeader: header,
            bmiColors: [core::mem::zeroed()],
        };
        let dc = CreateCompatibleDC(None);
        if dc.is_null() {
            return None;
        }
        let mut bits: *mut c_void = null_mut();
        let bitmap = CreateDIBSection(
            Some(dc),
            &raw const info,
            DIB_RGB_COLORS as u32,
            &raw mut bits,
            None,
            0,
        );
        if bitmap.is_null() || bits.is_null() {
            let _ = DeleteDC(dc);
            return None;
        }
        let old_bitmap = SelectObject(dc, bitmap.cast());
        let font = CreateFontW(
            -(side * 3 / 4).max(1),
            0,
            0,
            0,
            FW_SEMIBOLD,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_TT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            ANTIALIASED_QUALITY as u32,
            DEFAULT_PITCH as u32,
            &HSTRING::from("Segoe UI"),
        );
        let old_font = SelectObject(dc, font.cast());
        SetTextColor(dc, 0x00FF_FFFF);
        SetBkMode(dc, TRANSPARENT);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: side,
            bottom: side,
        };
        DrawTextW(
            dc,
            PCWSTR(wide.as_ptr()),
            i32::try_from(wide.len()).unwrap_or(0),
            &raw mut rect,
            (DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX) as u32,
        );
        let _ = GdiFlush();
        let read = std::slice::from_raw_parts(bits.cast::<u8>(), pixels * 4)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[_, green, _, _]| green)
            .collect();
        SelectObject(dc, old_font);
        SelectObject(dc, old_bitmap);
        let _ = DeleteObject(font.cast());
        let _ = DeleteObject(bitmap.cast());
        let _ = DeleteDC(dc);
        Some(read)
    }
}

/// An icon of `side` from `pixels`, blue, green, red and alpha.
fn icon(side: i32, pixels: &[u8]) -> Option<HICON> {
    // SAFETY: both bitmaps are made from buffers of the size they state and live through
    // `CreateIconIndirect`, which copies them; they are deleted after it, as Windows asks.
    unsafe {
        let color = CreateBitmap(side, side, 1, 32, Some(pixels.as_ptr().cast()));
        let mask_bytes =
            vec![0_u8; usize::try_from(side).ok()?.div_ceil(16) * 2 * usize::try_from(side).ok()?];
        let mask = CreateBitmap(side, side, 1, 1, Some(mask_bytes.as_ptr().cast()));
        let mut info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&raw mut info);
        let _ = DeleteObject(color.cast());
        let _ = DeleteObject(mask.cast());
        (!icon.is_null()).then_some(icon)
    }
}

/// The mark as it stands on this thread's window.
struct Marked {
    window: HWND,
    shown: Needs,
    list: Option<ITaskbarList3>,
    icon: HICON,
    /// The message Windows sends when the window's taskbar button is made.
    button_made: u32,
}

thread_local! {
    static MARKED: RefCell<Option<Marked>> = const { RefCell::new(None) };
}

/// The window became the one she works in, or stopped being it (`WM_ACTIVATE`): the low word of
/// what comes with it is nought where it stopped.
const ACTIVATED: UINT = 0x0006;
/// The window's frame is drawn as the one she works in, or no longer (`WM_NCACTIVATE`). It alone
/// is sent where a window opened behind another first comes forward, since that window was its
/// thread's active one all along.
const FRAME_ACTIVATED: UINT = 0x0086;

/// The number the window's subclass of this module goes by.
const SUBCLASS: UINT_PTR = 0x7061_6d62;

/// Declares what needs her on this thread's window: the taskbar button's mark set or taken
/// away, and its flash, where the count changed. A declaration that changes nothing does nothing.
pub(crate) fn declare(needs: Needs) {
    let Some(window) = beside::window() else {
        return;
    };
    let window: HWND = window.cast();
    let after = needs.count;
    let before = MARKED.with_borrow_mut(|marked| {
        let marked = marked.get_or_insert_with(|| hear(window));
        if marked.shown == needs {
            return None;
        }
        Some(std::mem::replace(&mut marked.shown, needs).count)
    });
    let Some(before) = before else {
        return;
    };
    // SAFETY: the call takes no argument.
    let in_front = unsafe { GetForegroundWindow() } == window;
    match flash(before, after, in_front) {
        Flash::Leave => {}
        Flash::Once => flashed(window, FLASHW_TRAY as u32, 1),
        Flash::Stop => flashed(window, FLASHW_STOP as u32, 0),
    }
    mark();
}

/// The window's messages heard from now on, and its state kept.
fn hear(window: HWND) -> Marked {
    let name: Vec<u16> = "TaskbarButtonCreated"
        .encode_utf16()
        .chain(once(0))
        .collect();
    // SAFETY: `name` is a UTF-16 string ended by a zero unit, living across the call; the
    // subclass is this module's function, which lives as long as the program, and is removed
    // when the window goes.
    let button_made = unsafe {
        let button_made = RegisterWindowMessageW(PCWSTR(name.as_ptr()));
        let _ = SetWindowSubclass(window, Some(heard), SUBCLASS, 0);
        button_made
    };
    Marked {
        window,
        shown: Needs::none(),
        list: None,
        icon: null_mut(),
        button_made,
    }
}

fn flashed(window: HWND, flags: u32, count: u32) {
    let mut info = FLASHWINFO {
        cbSize: u32::try_from(size_of::<FLASHWINFO>()).unwrap_or(0),
        hwnd: window,
        dwFlags: flags,
        uCount: count,
        dwTimeout: 0,
    };
    // SAFETY: `info` states its own size and names this thread's window.
    unsafe {
        let _ = FlashWindowEx(&raw mut info);
    }
}

/// Sets the mark the window's state holds on its taskbar button, or takes it away.
fn mark() {
    let Some((window, shown, list)) = MARKED.with_borrow_mut(|marked| {
        let marked = marked.as_mut()?;
        if marked.list.is_none() {
            // SAFETY: the class and the interface are Windows' own; the window's thread is in
            // the apartment XAML made it in.
            marked.list = unsafe {
                CoCreateInstance::<_, ITaskbarList3>(
                    &TaskbarList,
                    None,
                    CLSCTX_INPROC_SERVER as u32,
                )
            }
            .ok()
            .filter(|list| unsafe { list.HrInit() }.is_ok());
        }
        Some((marked.window, marked.shown.clone(), marked.list.clone()?))
    }) else {
        return;
    };
    let made = figures(shown.count).and_then(|text| {
        // SAFETY: the calls read the window's scale and the small icon's size at it.
        let side = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(window)) };
        let cover = ink_cover(&text, side)?;
        icon(
            side,
            &painted(usize::try_from(side).ok()?, &cover, colours()),
        )
    });
    let words = HSTRING::from(shown.words.as_str());
    // SAFETY: the window is this thread's; the taskbar copies the icon, so the one it held before
    // is destroyed once the new one is set.
    unsafe {
        let _ = list.SetOverlayIcon(
            window,
            made.unwrap_or(null_mut()),
            if made.is_some() {
                PCWSTR(words.as_ptr())
            } else {
                PCWSTR(null())
            },
        );
    }
    let old = MARKED.with_borrow_mut(|marked| {
        marked
            .as_mut()
            .map(|marked| std::mem::replace(&mut marked.icon, made.unwrap_or(null_mut())))
    });
    if let Some(old) = old.filter(|old| !old.is_null()) {
        // SAFETY: the icon was made here and no longer stands on the taskbar.
        unsafe {
            let _ = DestroyIcon(old);
        }
    }
}

/// The window's messages, heard before the reactor's: the taskbar button made again (Explorer
/// started again), or the scale or the theme changed, set the mark again.
unsafe extern "system" fn heard(
    window: HWND,
    message: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: UINT_PTR,
    _data: DWORD_PTR,
) -> LRESULT {
    let button_made = MARKED.with_borrow_mut(|marked| {
        let marked = marked.as_mut()?;
        let made = message == marked.button_made;
        if made {
            // A taskbar made again holds none of the lists made before it.
            marked.list = None;
        }
        Some(made)
    });
    let again = button_made == Some(true)
        || [WM_DPICHANGED, WM_SETTINGCHANGE, WM_THEMECHANGED]
            .into_iter()
            .any(|changed| u32::try_from(changed) == Ok(message));
    if again {
        mark();
    }
    if message == ACTIVATED || message == FRAME_ACTIVATED {
        crate::windows::front::tell(wparam & 0xFFFF != 0);
    }
    // SAFETY: the arguments are the ones Windows handed this subclass.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// The window has gone: its subclass is removed and its mark's icon destroyed.
pub(crate) fn gone() {
    let gone = MARKED.with_borrow_mut(Option::take);
    if let Some(gone) = gone {
        // SAFETY: the subclass was set on this window by this module, and the icon made here.
        unsafe {
            let _ = RemoveWindowSubclass(gone.window, Some(heard), SUBCLASS);
            if !gone.icon.is_null() {
                let _ = DestroyIcon(gone.icon);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Colours, Flash, Needs, figures, flash, painted};

    #[test]
    fn a_count_of_nought_needs_nothing() {
        assert_eq!(Needs::count(0, "none"), Needs::none());
    }

    #[test]
    fn more_needing_her_while_she_is_elsewhere_flashes_once_and_none_stops_it() {
        assert_eq!(flash(0, 1, false), Flash::Once);
        assert_eq!(flash(2, 3, false), Flash::Once);
        assert_eq!(flash(2, 3, true), Flash::Leave);
        assert_eq!(flash(3, 2, false), Flash::Leave);
        assert_eq!(flash(2, 2, false), Flash::Leave);
        assert_eq!(flash(2, 0, false), Flash::Stop);
        assert_eq!(flash(2, 0, true), Flash::Stop);
        assert_eq!(flash(0, 0, false), Flash::Leave);
    }

    #[test]
    fn the_mark_counts_to_nine_then_says_more() {
        assert_eq!(figures(0), None);
        assert_eq!(figures(1).as_deref(), Some("1"));
        assert_eq!(figures(9).as_deref(), Some("9"));
        assert_eq!(figures(10).as_deref(), Some("9+"));
    }

    #[test]
    fn the_mark_is_a_filled_circle_with_its_figures_in_ink() {
        let side = 16;
        let mut cover = vec![0_u8; side * side];
        cover[8 * side + 8] = 255;
        let pixels = painted(
            side,
            &cover,
            Colours {
                fill: [0xC4, 0x2B, 0x1C],
                ink: [0xFF, 0xFF, 0xFF],
                ring: None,
            },
        );
        let at = |row: usize, column: usize| &pixels[(row * side + column) * 4..][..4];
        // The corner lies outside the circle, the middle inside, an edge pixel part way.
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(4, 8), [0x1C, 0x2B, 0xC4, 255]);
        assert_eq!(at(8, 8), [0xFF, 0xFF, 0xFF, 255]);
        let edge = at(8, 0)[3];
        assert!(edge > 0 && edge < 255, "edge alpha {edge}");
    }

    #[test]
    fn in_a_contrast_theme_the_circle_is_ringed_in_the_figures_colour() {
        let side = 32;
        let cover = vec![0_u8; side * side];
        let fill = [0x8E, 0xE3, 0xF0];
        let text = [0x26, 0x3B, 0x50];
        let pixels = painted(
            side,
            &cover,
            Colours {
                fill,
                ink: text,
                ring: Some(text),
            },
        );
        let at = |row: usize, column: usize| &pixels[(row * side + column) * 4..][..4];
        // Two pixels wide at this side, across the middle row: the pixel inside the circle's
        // smoothed edge is wholly the ring's, and from the fourth inward the circle's own.
        assert_eq!(at(16, 1), [0x50, 0x3B, 0x26, 255]);
        assert_eq!(at(16, 3), [0xF0, 0xE3, 0x8E, 255]);
        assert_eq!(at(16, 16), [0xF0, 0xE3, 0x8E, 255]);
    }
}
