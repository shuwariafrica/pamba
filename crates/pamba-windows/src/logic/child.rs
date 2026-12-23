//! A confined child kept over one source, as Pamba's players pull from it, and the words a child
//! writes for the program.

use pamba_host::processes::{Pulled, Unanswered};

/// What a player pulls its answers from: a confined child kept over one source.
pub(crate) trait Child {
    /// The child's answer to `request`, or `None` where its source has ended.
    fn pull(&mut self, request: &[u8]) -> Result<Option<Vec<u8>>, Unanswered>;
}

impl Child for Pulled {
    fn pull(&mut self, request: &[u8]) -> Result<Option<Vec<u8>>, Unanswered> {
        Self::pull(self, request)
    }
}

/// A child started over a source, or how its start was refused.
pub(crate) type Opened = Result<Box<dyn Child + Send>, Unanswered>;

/// Whether words a child writes for the program may carry `character`: none that breaks a line or
/// turns the text's direction where the program shows or logs them.
pub(crate) fn said(character: char) -> bool {
    !character.is_control()
        && !matches!(
            character,
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
}

/// `words` as a child writes them: each character [`said`] refuses made a space, then cut whole
/// to `room` bytes.
pub(crate) fn plain(words: &str, room: usize) -> Vec<u8> {
    let plain: String = words
        .chars()
        .map(|character| if said(character) { character } else { ' ' })
        .collect();
    let mut end = plain.len().min(room);
    while !plain.is_char_boundary(end) {
        end -= 1;
    }
    plain.as_bytes().get(..end).unwrap_or_default().to_vec()
}

/// The words `bytes` hold where a child wrote them as [`plain`] does within `room`, or `None`.
pub(crate) fn heard_words(bytes: &[u8], room: usize) -> Option<String> {
    if bytes.len() > room {
        return None;
    }
    let words = str::from_utf8(bytes).ok()?;
    words.chars().all(said).then(|| words.to_owned())
}
