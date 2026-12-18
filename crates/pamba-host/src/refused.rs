//! What the platform refused, as a value.

use std::error::Error;
use std::fmt;

/// What the platform refused, with its code and its own words for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The platform refused it. On Windows the code is an `HRESULT`, a Win32 error mapped as
    /// Windows maps one, and the words are Windows' own for that code, empty where it has none.
    Platform {
        /// The platform's code.
        code: i32,
        /// The platform's words for the code.
        words: String,
    },
    /// This platform has no side for it.
    Unbuilt,
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Platform { code, words } if words.is_empty() => {
                write!(formatter, "refused ({code:#010x})")
            }
            Self::Platform { code, words } => write!(formatter, "{words} ({code:#010x})"),
            Self::Unbuilt => formatter.write_str("this platform has no side for it"),
        }
    }
}

impl Error for Refused {}

#[cfg(windows)]
pub(crate) mod windows {
    //! Windows' words for a code.
    //!
    //! Each declaration cites the line of Microsoft's `windows-sys` it was read from: at the
    //! commit of `windows-rs` that `Cargo.lock` names, `crates/libs/sys/src/Windows/Win32/`.

    #![allow(
        unsafe_code,
        reason = "Windows gives the words for its codes through its C interface alone"
    )]

    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    use super::Refused;

    /// `winbase/mod.rs:1923`.
    const FROM_SYSTEM: u32 = 4096;
    /// `winbase/mod.rs:1924`.
    const IGNORE_INSERTS: u32 = 512;
    /// The longest words read: Windows' messages for its codes run to a few hundred units.
    const LONGEST: usize = 1024;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        /// `winbase/mod.rs:279`.
        fn FormatMessageW(
            flags: u32,
            source: *const c_void,
            message: u32,
            language: u32,
            buffer: *mut u16,
            size: u32,
            arguments: *const c_void,
        ) -> u32;
    }

    /// Windows' mapping of a Win32 error to an `HRESULT`: failure, `FACILITY_WIN32`.
    pub(crate) const fn hresult(code: u32) -> i32 {
        if code == 0 {
            0
        } else {
            (0x8007_0000 | (code & 0xFFFF)).cast_signed()
        }
    }

    /// Windows' words for `code`, its trailing line end left out; empty where it has none.
    pub(crate) fn words(code: i32) -> String {
        let mut buffer = vec![0_u16; LONGEST];
        // SAFETY: the buffer holds the length given; no inserts are read.
        let written = unsafe {
            FormatMessageW(
                FROM_SYSTEM | IGNORE_INSERTS,
                null(),
                code.cast_unsigned(),
                0,
                buffer.as_mut_ptr(),
                u32::try_from(buffer.len()).unwrap_or(0),
                null_mut(),
            )
        };
        let written = usize::try_from(written).unwrap_or(0).min(buffer.len());
        String::from_utf16_lossy(buffer.get(..written).unwrap_or_default())
            .trim_end()
            .to_owned()
    }

    /// `code` refused, with Windows' words for it.
    pub(crate) fn refused(code: i32) -> Refused {
        Refused::Platform {
            code,
            words: words(code),
        }
    }

    /// The failure the calling thread last met, refused.
    pub(crate) fn last() -> Refused {
        let code = std::io::Error::last_os_error()
            .raw_os_error()
            .map_or(-1, |code| hresult(code.cast_unsigned()));
        refused(code)
    }
}
