//! A file sent from outside, by the name its sender gave it, as a platform's layer writes it to
//! be opened by the program the platform gives its type.

use std::error::Error;
use std::fmt;
use std::io;

/// The most UTF-16 units a name keeps, well inside the 255 a name may hold, so that the folder it
/// is written in still leaves the whole path within what older programs open.
const LONGEST: usize = 128;
/// The longest extension kept whole where a name is shortened, in UTF-16 units.
const LONGEST_EXTENSION: usize = 16;

/// The name a sender gave a file, made into one that Windows writes and its shell shows as it
/// stands.
///
/// Every character a name may not hold, every control character and every bidirectional control,
/// which can show a name ending in `exe` as one ending in `fdp`, becomes `_`. Spaces and periods
/// at its end go. A device name such as `CON` or `LPT1`, alone or before an extension, takes `_`
/// before it. A name left empty is `file`. One longer than 128 UTF-16 units keeps its last
/// extension, where that is no longer than 16, and is shortened before it. The extension the
/// sender gave is never changed: what the name says the file is, is what the platform judges.
///
/// ```
/// use pamba_windows::logic::SentName;
///
/// assert_eq!(SentName::new("Lab results 12/2026.pdf").as_str(), "Lab results 12_2026.pdf");
/// assert_eq!(SentName::new("invoice\u{202E}fdp.exe").as_str(), "invoice_fdp.exe");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SentName(String);

impl SentName {
    /// The name `sent` made into one Windows writes and shows as it stands.
    #[must_use]
    pub fn new(sent: &str) -> Self {
        let mapped: String = sent
            .chars()
            .map(|c| if refused(c) { '_' } else { c })
            .collect();
        let mut name = shortened(without_end(&mapped));
        name.truncate(without_end(&name).len());
        if name.is_empty() {
            name.push_str("file");
        }
        if device(&name) {
            name.insert(0, '_');
        }
        Self(name)
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SentName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Why a file sent from outside was not handed to the program the platform opens its type with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unhanded {
    /// No window of the program stands to open it over.
    NoWindow,
    /// Its folder or the file itself could not be written.
    NotWritten(io::ErrorKind),
    /// The platform's virus scanner found it infected, and removed it.
    Infected,
    /// The platform's policy for files from the internet blocks it, and removed it.
    Blocked,
    /// The platform refused to mark it or to open it, with its code and its own words for it.
    Refused {
        /// The platform's code.
        code: i32,
        /// The platform's words for the code.
        words: String,
    },
}

impl fmt::Display for Unhanded {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoWindow => formatter.write_str("no window stands to open the file over"),
            Self::NotWritten(kind) => write!(formatter, "the file could not be written: {kind}"),
            Self::Infected => formatter.write_str("the virus scanner found the file infected"),
            Self::Blocked => {
                formatter.write_str("the policy for files from the internet blocks it")
            }
            Self::Refused { code, words } => {
                write!(formatter, "the file was not opened (0x{code:08X}): {words}")
            }
        }
    }
}

impl Error for Unhanded {}

/// Whether a name may not hold `c` as it is: Windows' reserved characters, every control
/// character, and the controls that reorder the text around them.
fn refused(c: char) -> bool {
    matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        || c.is_control()
        || matches!(
            c,
            '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        )
}

/// `name` without the spaces and periods at its end, which Windows' shell does not keep.
fn without_end(name: &str) -> &str {
    name.trim_end_matches([' ', '.'])
}

/// `name` within [`LONGEST`] UTF-16 units, keeping its last extension where that is short.
fn shortened(name: &str) -> String {
    if name.encode_utf16().count() <= LONGEST {
        return name.to_owned();
    }
    let extension = name
        .rfind('.')
        .filter(|&dot| dot > 0)
        .map(|dot| name.split_at(dot).1)
        .filter(|extension| extension.encode_utf16().count() <= LONGEST_EXTENSION + 1);
    let kept = extension.unwrap_or("");
    let room = LONGEST - kept.encode_utf16().count();
    let mut name: String = within(name, room);
    name.push_str(kept);
    name
}

/// The longest start of `text` whose characters fit in `room` UTF-16 units, never splitting one.
fn within(text: &str, room: usize) -> String {
    let mut used = 0;
    text.chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= room
        })
        .collect()
}

/// Whether Windows takes `name` for a device: `CON`, `PRN`, `AUX`, `NUL`, or `COM` or `LPT` with
/// a digit from 1 to 9 or a superscript one to three, before any extension and spaces before it.
fn device(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    let upper = base.to_ascii_uppercase();
    match upper.as_str() {
        "CON" | "PRN" | "AUX" | "NUL" => true,
        _ => {
            let mut chars = upper.chars();
            let head: String = chars.by_ref().take(3).collect();
            matches!(head.as_str(), "COM" | "LPT")
                && matches!(
                    (chars.next(), chars.next()),
                    (Some('1'..='9' | '\u{00B9}' | '\u{00B2}' | '\u{00B3}'), None)
                )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SentName;

    fn named(sent: &str) -> String {
        SentName::new(sent).as_str().to_owned()
    }

    #[test]
    fn a_character_windows_reserves_becomes_an_underscore() {
        assert_eq!(
            named("a<b>c:d\"e/f\\g|h?i*j.pdf"),
            "a_b_c_d_e_f_g_h_i_j.pdf"
        );
    }

    #[test]
    fn a_control_or_a_reordering_mark_becomes_an_underscore() {
        assert_eq!(named("invoice\u{202E}fdp.exe"), "invoice_fdp.exe");
        assert_eq!(named("\u{1}x\u{7F}y\u{85}z\u{2067}.txt"), "_x_y_z_.txt");
        assert_eq!(named("a\u{200F}b\u{061C}c.pdf"), "a_b_c.pdf");
    }

    #[test]
    fn spaces_and_periods_at_the_end_go() {
        assert_eq!(named("report.pdf. . "), "report.pdf");
        assert_eq!(named(" .hidden"), " .hidden");
    }

    #[test]
    fn a_name_left_empty_is_file() {
        assert_eq!(named(""), "file");
        assert_eq!(named(". . ."), "file");
        assert_eq!(named(".."), "file");
    }

    #[test]
    fn a_device_name_alone_or_before_an_extension_takes_an_underscore() {
        assert_eq!(named("con"), "_con");
        assert_eq!(named("NUL.tar.gz"), "_NUL.tar.gz");
        assert_eq!(named("AUX .txt"), "_AUX .txt");
        assert_eq!(named("com\u{00B9}.txt"), "_com\u{00B9}.txt");
        assert_eq!(named("Lpt9"), "_Lpt9");
        assert_eq!(named("prn."), "_prn");
    }

    #[test]
    fn a_name_near_a_device_name_is_kept() {
        assert_eq!(named("console.txt"), "console.txt");
        assert_eq!(named("COM0.txt"), "COM0.txt");
        assert_eq!(named("COM10"), "COM10");
        assert_eq!(named("NULL.pdf"), "NULL.pdf");
    }

    #[test]
    fn the_extension_the_sender_gave_is_never_changed() {
        assert_eq!(named("photo.jpg.exe"), "photo.jpg.exe");
        assert_eq!(named("notes"), "notes");
    }

    #[test]
    fn a_long_name_keeps_its_extension_and_is_shortened_before_it() {
        let long = format!("{}.pdf", "a".repeat(200));
        let kept = named(&long);
        assert_eq!(kept.encode_utf16().count(), 128);
        assert_eq!(kept, format!("{}.pdf", "a".repeat(124)));
    }

    #[test]
    fn a_long_name_with_a_long_extension_is_shortened_whole() {
        let long = format!("{}.{}", "a".repeat(150), "b".repeat(17));
        assert_eq!(named(&long), "a".repeat(128));
    }

    #[test]
    fn a_long_name_is_never_cut_inside_a_character() {
        // Each face is two UTF-16 units, so 128 units hold 62 of them beside ".pdf".
        let long = format!("{}.pdf", "\u{1F600}".repeat(100));
        let kept = named(&long);
        assert_eq!(kept, format!("{}.pdf", "\u{1F600}".repeat(62)));
        assert!(kept.encode_utf16().count() <= 128);
    }

    #[test]
    fn a_name_shortened_to_end_in_a_period_loses_it() {
        let long = format!("{}. {}", "a".repeat(127), "b".repeat(40));
        assert_eq!(named(&long), "a".repeat(127));
    }
}
