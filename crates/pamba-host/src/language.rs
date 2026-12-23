//! The languages she has asked her computer to speak to her in.

/// The languages she has set her account to, as tags such as `sw-TZ` and `en-GB`, the one she
/// most wants first: what a program that speaks several chooses among. On Windows they are her
/// preferred display languages; elsewhere, what `LC_ALL`, `LC_MESSAGES` and `LANG` name. Empty
/// where nothing says.
#[must_use]
pub fn preferred() -> Vec<String> {
    #[cfg(windows)]
    {
        windows::preferred()
    }
    #[cfg(not(windows))]
    {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|name| std::env::var(name).ok())
            .filter_map(|named| of_environment(&named))
            .take(1)
            .collect()
    }
}

/// The tag a locale named as an environment names one is: `sw_TZ.UTF-8` is `sw-TZ`. None for
/// `C`, `POSIX` and what names no language.
#[cfg(not(windows))]
fn of_environment(named: &str) -> Option<String> {
    let named = named.split(['.', '@']).next().unwrap_or_default();
    if named.is_empty() || named.eq_ignore_ascii_case("C") || named.eq_ignore_ascii_case("POSIX") {
        return None;
    }
    let letters =
        |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_alphanumeric());
    named
        .split('_')
        .all(letters)
        .then(|| named.replace('_', "-"))
}

#[cfg(windows)]
mod windows {
    #![allow(
        unsafe_code,
        reason = "Windows names her languages through its C interface alone"
    )]

    /// `winnls/mod.rs`: names as tags, not numbers.
    const LANGUAGE_NAME: u32 = 0x8;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        /// `winnls/mod.rs`: her preferred display languages, each ended by a zero and the list
        /// by another.
        fn GetUserPreferredUILanguages(
            flags: u32,
            count: *mut u32,
            languages: *mut u16,
            length: *mut u32,
        ) -> i32;
    }

    pub(super) fn preferred() -> Vec<String> {
        let (mut count, mut length) = (0_u32, 0_u32);
        // SAFETY: with no buffer the call writes only how long a buffer it needs.
        let asked = unsafe {
            GetUserPreferredUILanguages(
                LANGUAGE_NAME,
                &raw mut count,
                std::ptr::null_mut(),
                &raw mut length,
            )
        };
        if asked == 0 || length == 0 {
            return Vec::new();
        }
        let mut names = vec![0_u16; length as usize];
        // SAFETY: the buffer holds the length given beside it, and lives across the call.
        let read = unsafe {
            GetUserPreferredUILanguages(
                LANGUAGE_NAME,
                &raw mut count,
                names.as_mut_ptr(),
                &raw mut length,
            )
        };
        if read == 0 {
            return Vec::new();
        }
        names
            .split(|&unit| unit == 0)
            .filter(|name| !name.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    }
}
