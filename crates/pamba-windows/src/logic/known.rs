//! What a program that Windows knows by an identity says to Windows and reads back: the link a
//! notification's press and a task start the program by, what a start's words are a start of,
//! and a notification written as Windows reads one.

use std::fmt::Write as _;

/// What a start of the program is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    /// She pressed a notification or one of its buttons, which carried these words.
    Notification(String),
    /// She took a task at the taskbar, which carried these words.
    Task(String),
    /// The program was started with these words, as by its entry in Start or a file opened.
    Launch(Vec<String>),
}

/// The links a program is started by.
pub mod link {
    use std::fmt::Write as _;

    /// What a link starts the program for.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Kind {
        /// A press on a notification.
        Notification,
        /// A task taken at the taskbar.
        Task,
    }

    impl Kind {
        const fn words(self) -> &'static str {
            match self {
                Self::Notification => "notification",
                Self::Task => "task",
            }
        }
    }

    /// The scheme of the program's links: its identifier in small letters, which Windows
    /// tells schemes apart by.
    #[must_use]
    pub fn scheme(id: &str) -> String {
        id.to_ascii_lowercase()
    }

    /// `words` with every byte but letters, digits, `-`, `.`, `_` and `~` written as `%` and
    /// two digits: what stands in a link and on one line whatever the words hold.
    #[must_use]
    pub fn kept(words: &str) -> String {
        let mut kept = String::with_capacity(words.len());
        for byte in words.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
                kept.push(char::from(byte));
            } else {
                let _ = write!(kept, "%{byte:02X}");
            }
        }
        kept
    }

    /// What [`kept`] was given. A `%` that two digits do not follow stands as itself, and
    /// bytes that are no text are read as the mark for what is none.
    #[must_use]
    pub fn read(kept: &str) -> String {
        let bytes = kept.as_bytes();
        let mut read = Vec::with_capacity(bytes.len());
        let mut at = 0;
        while let Some(&byte) = bytes.get(at) {
            let digits = bytes
                .get(at + 1..at + 3)
                .and_then(|digits| std::str::from_utf8(digits).ok())
                .and_then(|digits| u8::from_str_radix(digits, 16).ok());
            if let (b'%', Some(value)) = (byte, digits) {
                read.push(value);
                at += 3;
            } else {
                read.push(byte);
                at += 1;
            }
        }
        String::from_utf8_lossy(&read).into_owned()
    }

    /// The link that starts the program known as `id` for `kind`, carrying `carried`.
    #[must_use]
    pub fn of(id: &str, kind: Kind, carried: &str) -> String {
        format!("{}:{}?{}", scheme(id), kind.words(), kept(carried))
    }

    /// What `link` starts the program known as `id` for, and the words it carries, where it
    /// is a link of that program's.
    #[must_use]
    pub fn parsed(id: &str, link: &str) -> Option<(Kind, String)> {
        let (scheme_given, rest) = link.split_once(':')?;
        if !scheme_given.eq_ignore_ascii_case(id) {
            return None;
        }
        // Windows may write a link it was given with slashes after the scheme.
        let (kind, carried) = rest.trim_start_matches('/').split_once('?')?;
        let kind = [Kind::Notification, Kind::Task].into_iter().find(|known| {
            kind.trim_end_matches('/')
                .eq_ignore_ascii_case(known.words())
        })?;
        Some((kind, read(carried)))
    }

    /// The most letters Windows takes for a notification's tag.
    const MOST_TAG: usize = 64;

    /// `tag` as Windows takes one: itself where it is short enough, and else a number made of
    /// it, the same for the same tag.
    #[must_use]
    pub fn tag(tag: &str) -> String {
        if tag.encode_utf16().count() <= MOST_TAG {
            return tag.to_owned();
        }
        // FNV-1a, 64 bits: told apart well enough, and the same in every run.
        let mut number = 0xcbf2_9ce4_8422_2325_u64;
        for byte in tag.bytes() {
            number ^= u64::from(byte);
            number = number.wrapping_mul(0x0000_0100_0000_01b3);
        }
        let mut made = String::with_capacity(20);
        let _ = write!(made, "tag-{number:016x}");
        made
    }
}

/// What the words `given` to a start of the program known as `id` are a start of.
#[must_use]
pub fn started(id: &str, given: Vec<String>) -> Start {
    let linked = match given.as_slice() {
        [one] => link::parsed(id, one),
        _ => None,
    };
    match linked {
        Some((link::Kind::Notification, carried)) => Start::Notification(carried),
        Some((link::Kind::Task, carried)) => Start::Task(carried),
        None => Start::Launch(given),
    }
}

/// Where a window stands, written as one line to be kept from one run to the next.
#[must_use]
pub fn placed(at: crate::Placement) -> String {
    format!(
        "{} {} {} {} {}\n",
        at.x, at.y, at.width, at.height, at.maximized
    )
}

/// What [`placed`] wrote, read back: none where the line is not whole, or names a window of no
/// size.
#[must_use]
pub fn placement(kept: &str) -> Option<crate::Placement> {
    let mut words = kept.split_whitespace();
    let mut number = || words.next()?.parse::<i32>().ok();
    let (x, y, width, height) = (number()?, number()?, number()?, number()?);
    let maximized = words.next()?.parse::<bool>().ok()?;
    (width > 0 && height > 0 && words.next().is_none()).then_some(crate::Placement {
        x,
        y,
        width,
        height,
        maximized,
    })
}

/// `words` as they stand in what Windows reads a notification from.
fn written(words: &str, into: &mut String) {
    for letter in words.chars() {
        match letter {
            '&' => into.push_str("&amp;"),
            '<' => into.push_str("&lt;"),
            '>' => into.push_str("&gt;"),
            '"' => into.push_str("&quot;"),
            '\'' => into.push_str("&apos;"),
            // What the format has no letter for is left out.
            control if control < ' ' && !matches!(control, '\n' | '\t') => {}
            other => into.push(other),
        }
    }
}

/// `notification` as Windows reads one, for the program known as `id`: its press and each of
/// its buttons start the program by a link that carries their words.
#[must_use]
pub fn toast(id: &str, notification: &crate::Notification) -> String {
    let mut xml = String::from("<toast activationType=\"protocol\" launch=\"");
    xml.push_str(&link::of(
        id,
        link::Kind::Notification,
        &notification.carried,
    ));
    xml.push_str("\"><visual><binding template=\"ToastGeneric\"><text>");
    written(&notification.title, &mut xml);
    xml.push_str("</text><text>");
    written(&notification.words, &mut xml);
    xml.push_str("</text></binding></visual>");
    if !notification.buttons.is_empty() {
        xml.push_str("<actions>");
        for (words, carried) in &notification.buttons {
            xml.push_str("<action content=\"");
            written(words, &mut xml);
            let _ = write!(
                xml,
                "\" activationType=\"protocol\" arguments=\"{}\"/>",
                link::of(id, link::Kind::Notification, carried)
            );
        }
        xml.push_str("</actions>");
    }
    xml.push_str("</toast>");
    xml
}

#[cfg(test)]
mod tests {
    use super::link::{self, Kind};
    use super::{Start, started, toast};

    const ID: &str = "africa.example.Floor";

    #[test]
    fn what_a_link_carries_is_read_back_whatever_it_holds() {
        for carried in [
            "",
            "room:3",
            "a b&c=d?e#f",
            "Chai ya tangawizi \u{1f375}",
            "100%",
            "%zz\n",
        ] {
            let made = link::of(ID, Kind::Task, carried);
            assert_eq!(
                link::parsed(ID, &made),
                Some((Kind::Task, carried.to_owned())),
                "{made}"
            );
            assert!(made.is_ascii() && !made.contains(['\n', ' ', '"', '<', '&']));
        }
    }

    #[test]
    fn a_link_is_the_programs_own_by_its_identifier_in_any_case_and_with_slashes() {
        assert_eq!(
            link::parsed(ID, "AFRICA.EXAMPLE.FLOOR://notification/?tell%3A3"),
            Some((Kind::Notification, "tell:3".to_owned()))
        );
        assert_eq!(link::parsed(ID, "africa.example.till:task?x"), None);
        assert_eq!(link::parsed(ID, "africa.example.floor:other?x"), None);
        assert_eq!(link::parsed(ID, r"C:\orders\today.csv"), None);
    }

    #[test]
    fn a_start_with_one_link_is_what_the_link_says_and_any_other_is_a_launch() {
        let link = link::of(ID, Kind::Notification, "room:3");
        assert_eq!(
            started(ID, vec![link.clone()]),
            Start::Notification("room:3".to_owned())
        );
        let files = vec!["a.csv".to_owned(), link];
        assert_eq!(started(ID, files.clone()), Start::Launch(files));
        assert_eq!(started(ID, Vec::new()), Start::Launch(Vec::new()));
    }

    #[test]
    fn a_notification_is_written_with_its_words_made_safe_and_each_press_a_link() {
        let shown = crate::Notification::new("Room 3 & 4 <ready>", "Say \"karibu\"")
            .carries("room:3")
            .button("Tell the guest", "tell:3");
        assert_eq!(
            toast(ID, &shown),
            "<toast activationType=\"protocol\" launch=\"africa.example.floor:notification?room%3A3\">\
             <visual><binding template=\"ToastGeneric\"><text>Room 3 &amp; 4 &lt;ready&gt;</text>\
             <text>Say &quot;karibu&quot;</text></binding></visual><actions>\
             <action content=\"Tell the guest\" activationType=\"protocol\" \
             arguments=\"africa.example.floor:notification?tell%3A3\"/></actions></toast>"
        );
    }

    #[test]
    fn where_a_window_stood_is_read_back_as_written_and_half_a_line_is_none() {
        let at = crate::Placement {
            x: -1920,
            y: 40,
            width: 1280,
            height: 860,
            maximized: true,
        };
        assert_eq!(super::placement(&super::placed(at)), Some(at));
        for none in [
            "",
            "1 2 3",
            "1 2 3 4",
            "1 2 0 4 false",
            "1 2 3 4 false 5",
            "a b c d e",
        ] {
            assert_eq!(super::placement(none), None, "{none:?}");
        }
    }

    #[test]
    fn a_tag_too_long_for_windows_is_a_number_made_of_it() {
        assert_eq!(link::tag("room:3"), "room:3");
        let long = "x".repeat(65);
        let made = link::tag(&long);
        assert!(made.len() <= 64 && made == link::tag(&long));
        assert_ne!(made, link::tag(&"y".repeat(65)));
    }
}
