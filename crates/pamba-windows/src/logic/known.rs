//! What a program that Windows knows by an identity says to Windows and reads back: the link a
//! notification's press and a task start the program by, what a start's words are a start of,
//! and a notification written as Windows reads one.
//!
//! A link's scheme is registered for her whole account, so a page in a browser, a mail or a
//! document can hold a link of the program's scheme with any words. Every link the program
//! writes therefore carries a secret that only the program's own folder holds, and a link
//! without it is a stranger's: it starts the program, or brings it forward, and tells it
//! nothing.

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

    /// The link that starts the program known as `id` for `kind`, carrying `carried`, with
    /// the program's `secret` in it.
    #[must_use]
    pub fn of(id: &str, kind: Kind, secret: &str, carried: &str) -> String {
        format!("{}:{}?{secret}.{}", scheme(id), kind.words(), kept(carried))
    }

    /// Whether `word` is a link of the scheme of the program known as `id`, whoever wrote it.
    #[must_use]
    pub fn of_scheme(id: &str, word: &str) -> bool {
        word.split_once(':')
            .is_some_and(|(scheme, _)| scheme.eq_ignore_ascii_case(id))
    }

    /// What `link` starts the program known as `id` for, and the words it carries, where the
    /// program itself wrote it: where it is of the program's scheme, of a kind it knows, and
    /// carries `secret`. A program with no secret wrote no link.
    #[must_use]
    pub fn parsed(id: &str, secret: &str, link: &str) -> Option<(Kind, String)> {
        if secret.is_empty() || !of_scheme(id, link) {
            return None;
        }
        let (_, rest) = link.split_once(':')?;
        // Windows may write a link it was given with slashes after the scheme.
        let (kind, carried) = rest.trim_start_matches('/').split_once('?')?;
        let kind = [Kind::Notification, Kind::Task].into_iter().find(|known| {
            kind.trim_end_matches('/')
                .eq_ignore_ascii_case(known.words())
        })?;
        let (given, carried) = carried.split_once('.')?;
        // Every byte is compared, so that how long the comparing took says nothing of where
        // a guess went wrong.
        let same = given.len() == secret.len()
            && given
                .bytes()
                .zip(secret.bytes())
                .fold(0, |differ, (one, other)| differ | (one ^ other))
                == 0;
        same.then(|| (kind, read(carried)))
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

/// What the words `given` to a start of the program known as `id`, whose secret is `secret`,
/// are a start of.
///
/// A start that names a link of the program's scheme was made by whatever opened that link,
/// which may be a page or a document of a stranger's. It is what the link says where the
/// program itself wrote the link, and else a start with no words: nothing a stranger wrote
/// reaches the program, neither as a press nor as words it was started with.
#[must_use]
pub fn started(id: &str, secret: &str, given: Vec<String>) -> Start {
    let Some(link) = given.iter().find(|word| link::of_scheme(id, word)) else {
        return Start::Launch(given);
    };
    match link::parsed(id, secret, link) {
        Some((link::Kind::Notification, carried)) => Start::Notification(carried),
        Some((link::Kind::Task, carried)) => Start::Task(carried),
        None => Start::Launch(Vec::new()),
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
/// its buttons start the program by a link that carries their words and the program's
/// `secret`.
#[must_use]
pub fn toast(id: &str, secret: &str, notification: &crate::Notification) -> String {
    let link = |carried: &str| link::of(id, link::Kind::Notification, secret, carried);
    let mut xml = String::from("<toast activationType=\"protocol\" launch=\"");
    xml.push_str(&link(&notification.carried));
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
                link(carried)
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
    const SECRET: &str = "00112233445566778899aabbccddeeff";

    #[test]
    fn what_a_link_carries_is_read_back_whatever_it_holds() {
        for carried in [
            "",
            "room:3",
            "a b&c=d?e#f",
            "Chai ya tangawizi \u{1f375}",
            "100%",
            "%zz\n",
            "a.b.c",
        ] {
            let made = link::of(ID, Kind::Task, SECRET, carried);
            assert_eq!(
                link::parsed(ID, SECRET, &made),
                Some((Kind::Task, carried.to_owned())),
                "{made}"
            );
            assert!(made.is_ascii() && !made.contains(['\n', ' ', '"', '<', '&']));
        }
    }

    #[test]
    fn a_link_is_the_programs_own_by_its_identifier_in_any_case_and_with_slashes() {
        assert_eq!(
            link::parsed(
                ID,
                SECRET,
                &format!("AFRICA.EXAMPLE.FLOOR://notification/?{SECRET}.tell%3A3")
            ),
            Some((Kind::Notification, "tell:3".to_owned()))
        );
        let made = |link: &str| link::parsed(ID, SECRET, link);
        assert_eq!(made(&format!("africa.example.till:task?{SECRET}.x")), None);
        assert_eq!(
            made(&format!("africa.example.floor:other?{SECRET}.x")),
            None
        );
        assert_eq!(made(r"C:\orders\today.csv"), None);
    }

    /// What a page in a browser, a mail or a document can hold: a link of the program's
    /// scheme with any words. None of it reaches the program.
    #[test]
    fn a_link_anybody_else_wrote_tells_the_program_nothing() {
        let strangers = [
            "africa.example.floor:notification?approve%3A57".to_owned(),
            "africa.example.floor:notification?.approve%3A57".to_owned(),
            format!(
                "africa.example.floor:notification?{}.approve",
                "0".repeat(32)
            ),
            format!(
                "africa.example.floor:notification?{}.approve",
                SECRET.get(..31).unwrap_or_default()
            ),
            format!("africa.example.floor:notification?{SECRET}0.approve"),
            format!("africa.example.floor:notification?{SECRET}"),
            "africa.example.floor:anything".to_owned(),
            "africa.example.floor:".to_owned(),
        ];
        for link in strangers {
            assert_eq!(link::parsed(ID, SECRET, &link), None, "{link}");
            assert_eq!(
                started(ID, SECRET, vec![link.clone()]),
                Start::Launch(Vec::new()),
                "{link}"
            );
            // A quote in the link may have broken it into further words: none is taken.
            assert_eq!(
                started(ID, SECRET, vec![link.clone(), "--close-the-day".to_owned()]),
                Start::Launch(Vec::new()),
                "{link}"
            );
        }
        // A program that could keep no secret wrote no link, and takes none.
        let made = link::of(ID, Kind::Task, "", "day");
        assert_eq!(started(ID, "", vec![made]), Start::Launch(Vec::new()));
    }

    #[test]
    fn a_start_with_the_programs_own_link_is_what_it_says_and_any_other_is_a_launch() {
        let link = link::of(ID, Kind::Notification, SECRET, "room:3");
        assert_eq!(
            started(ID, SECRET, vec![link]),
            Start::Notification("room:3".to_owned())
        );
        let files = vec!["a.csv".to_owned(), "b.csv".to_owned()];
        assert_eq!(started(ID, SECRET, files.clone()), Start::Launch(files));
        assert_eq!(started(ID, SECRET, Vec::new()), Start::Launch(Vec::new()));
    }

    #[test]
    fn a_notification_is_written_with_its_words_made_safe_and_each_press_a_link() {
        let shown = crate::Notification::new("Room 3 & 4 <ready>", "Say \"karibu\"")
            .carries("room:3")
            .button("Tell the guest", "tell:3");
        assert_eq!(
            toast(ID, SECRET, &shown),
            format!(
                "<toast activationType=\"protocol\" \
                 launch=\"africa.example.floor:notification?{SECRET}.room%3A3\">\
                 <visual><binding template=\"ToastGeneric\"><text>Room 3 &amp; 4 &lt;ready&gt;</text>\
                 <text>Say &quot;karibu&quot;</text></binding></visual><actions>\
                 <action content=\"Tell the guest\" activationType=\"protocol\" \
                 arguments=\"africa.example.floor:notification?{SECRET}.tell%3A3\"/></actions></toast>"
            )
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
