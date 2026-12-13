//! A picture decoded in a confined child of the program, so that a decoder a picture's bytes
//! exploit reaches only that picture, and a decoder's panic or overrun ends only the child.
//!
//! The child is asked with the fit's width and height, four bytes each little-endian, then the
//! picture's bytes. It answers `0`, the format, the width and height, and the pixels; or `1` and
//! the refusal: `0` unknown, `1` too large with the format, width and height, `2` malformed with
//! the format and the decoder's words, `3` no room with the format.

use std::time::Duration;

use pamba_host::processes::{Bounded, Bounds, Stop, Task, Unanswered};

use super::{Fit, Format, Picture, Undecoded};

/// The task's name, which the child's first argument carries.
const NAME: &str = "pamba.picture";

/// The task Pamba's own loop answers in its child.
pub(crate) const TASK: Task = Task::new(NAME, answer);

/// A child's bounds. Its memory holds the largest picture read, four bytes a pixel, as decoded, as
/// decoded again to its fit, and once more for the decoder's own work, which leaves room for a
/// picture's bytes as a message carries them.
#[allow(
    clippy::panic,
    reason = "evaluated as the crate builds: bounds that do not hold fail the build"
)]
const BOUNDS: Bounds = match Bounds::new(3 << 28, Duration::from_secs(10), Duration::from_secs(30))
{
    Ok(bounds) => bounds,
    Err(_) => panic!("a picture's child is not bounded"),
};

/// The bytes of an answer before its pixels: its kind, format, width and height.
const HEAD: usize = 10;

/// The most bytes an answer of a refusal holds: the decoder's words are cut to fit.
const MOST_REFUSAL: usize = 4096;

impl Picture {
    /// Decodes the picture `bytes` hold to `fit`, as [`Picture::decode`] does, in a child of this
    /// program confined and bounded in memory, work and time, so that bytes that exploit a
    /// decoder reach nothing of this program's. Blocks until the child answers; run it off the
    /// window's thread. The program serves the child by calling
    /// [`end_if_served`](pamba_host::processes::end_if_served) with [`TASKS`](crate::TASKS)
    /// first in `main`, which Pamba's own loop does.
    ///
    /// # Errors
    ///
    /// [`Undecoded`] as [`Picture::decode`] gives it, or [`Undecoded::Unanswered`] where the child
    /// gave no answer whole.
    pub fn decode_confined(bytes: &[u8], fit: Fit) -> Result<Self, Undecoded> {
        Self::decode_confined_until(bytes, fit, &Stop::new())
    }

    /// Decodes as [`Picture::decode_confined`] does, and ends the child where `stop` is stopped
    /// before it answers: what a program does once it no longer wants the picture.
    ///
    /// # Errors
    ///
    /// As [`Picture::decode_confined`], and [`Undecoded::Unanswered`] with
    /// [`Unanswered::Stopped`] where `stop` ended the child.
    pub fn decode_confined_until(bytes: &[u8], fit: Fit, stop: &Stop) -> Result<Self, Undecoded> {
        let answer = Bounded::new(NAME, BOUNDS.answering(most_answer(fit)))
            .run_until(&asked(bytes, fit), stop)
            .map_err(Undecoded::Unanswered)?;
        answered(answer, fit)
    }
}

/// The most bytes an answer to a picture asked at `fit` holds.
fn most_answer(fit: Fit) -> usize {
    let pixels = u64::from(fit.width)
        .saturating_mul(u64::from(fit.height))
        .min(Picture::MOST_PIXELS);
    usize::try_from(pixels.saturating_mul(4))
        .unwrap_or(usize::MAX)
        .saturating_add(HEAD)
        .max(MOST_REFUSAL)
}

/// What the child is given for `bytes` at `fit`.
fn asked(bytes: &[u8], fit: Fit) -> Vec<u8> {
    let mut asked = Vec::with_capacity(8 + bytes.len());
    asked.extend_from_slice(&fit.width.to_le_bytes());
    asked.extend_from_slice(&fit.height.to_le_bytes());
    asked.extend_from_slice(bytes);
    asked
}

/// The child's work: the picture it was asked for, decoded, or why not.
#[allow(
    clippy::needless_pass_by_value,
    reason = "a task's work is given its input whole, as a `Task` names it"
)]
fn answer(asked: Vec<u8>) -> Vec<u8> {
    let Some((width, rest)) = asked.split_first_chunk::<4>() else {
        return refused(&Undecoded::Unknown);
    };
    let Some((height, bytes)) = rest.split_first_chunk::<4>() else {
        return refused(&Undecoded::Unknown);
    };
    let fit = Fit {
        width: u32::from_le_bytes(*width),
        height: u32::from_le_bytes(*height),
    };
    match Picture::decode(bytes, fit) {
        Ok(picture) => {
            let mut answer = Vec::new();
            if answer
                .try_reserve_exact(HEAD + picture.pixels.len())
                .is_err()
            {
                return refused(&Undecoded::NoRoom(picture.format));
            }
            answer.push(0);
            answer.push(format_byte(picture.format));
            answer.extend_from_slice(&picture.width.to_le_bytes());
            answer.extend_from_slice(&picture.height.to_le_bytes());
            answer.extend_from_slice(&picture.pixels);
            answer
        }
        Err(undecoded) => refused(&undecoded),
    }
}

/// The answer that tells `undecoded`.
fn refused(undecoded: &Undecoded) -> Vec<u8> {
    let mut answer = vec![1];
    match undecoded {
        Undecoded::Unknown | Undecoded::Unanswered(_) => answer.push(0),
        Undecoded::TooLarge {
            format,
            width,
            height,
        } => {
            answer.extend_from_slice(&[1, format_byte(*format)]);
            answer.extend_from_slice(&width.to_le_bytes());
            answer.extend_from_slice(&height.to_le_bytes());
        }
        Undecoded::Malformed { format, reason } => {
            answer.extend_from_slice(&[2, format_byte(*format)]);
            let plain: String = reason
                .chars()
                .map(|character| if said(character) { character } else { ' ' })
                .collect();
            let room = MOST_REFUSAL - answer.len();
            let mut end = plain.len().min(room);
            while !plain.is_char_boundary(end) {
                end -= 1;
            }
            answer.extend_from_slice(plain.as_bytes().get(..end).unwrap_or_default());
        }
        Undecoded::NoRoom(format) => answer.extend_from_slice(&[3, format_byte(*format)]),
    }
    answer
}

/// Whether a decoder's words may carry `character`: none that breaks a line or turns the text's
/// direction where the program shows or logs them.
fn said(character: char) -> bool {
    !character.is_control()
        && !matches!(
            character,
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
}

/// The picture or refusal `answer` tells for a picture asked at `fit`; [`Unanswered::Torn`] where
/// it is not as the child writes one.
fn answered(answer: Vec<u8>, fit: Fit) -> Result<Picture, Undecoded> {
    read(answer, fit).unwrap_or(Err(Undecoded::Unanswered(Unanswered::Torn)))
}

/// The picture or refusal `answer` tells, or `None` where it is not as the child writes one. A
/// picture keeps the answer's own room for its pixels.
fn read(mut answer: Vec<u8>, fit: Fit) -> Option<Result<Picture, Undecoded>> {
    let (kind, rest) = answer.split_first()?;
    match kind {
        0 => {
            let (format, rest) = rest.split_first()?;
            let format = format_of(*format)?;
            let (width, rest) = rest.split_first_chunk::<4>()?;
            let (height, pixels) = rest.split_first_chunk::<4>()?;
            let (width, height) = (u32::from_le_bytes(*width), u32::from_le_bytes(*height));
            let within = (1..=fit.width.min(Picture::MOST_EDGE)).contains(&width)
                && (1..=fit.height.min(Picture::MOST_EDGE)).contains(&height);
            // Within the edges, the product and its four bytes a pixel stay far inside a u64.
            let whole = within
                && u64::from(width) * u64::from(height) <= Picture::MOST_PIXELS
                && u64::try_from(pixels.len()).ok()? == u64::from(width) * u64::from(height) * 4;
            if !whole {
                return None;
            }
            answer.drain(..HEAD);
            Some(Ok(Picture {
                format,
                width,
                height,
                pixels: answer,
            }))
        }
        1 => {
            let (reason, rest) = rest.split_first()?;
            match (reason, rest) {
                (0, []) => Some(Err(Undecoded::Unknown)),
                (1, [format, size @ ..]) => {
                    let format = format_of(*format)?;
                    let (width, height) = size.split_first_chunk::<4>()?;
                    let height: [u8; 4] = height.try_into().ok()?;
                    Some(Err(Undecoded::TooLarge {
                        format,
                        width: u32::from_le_bytes(*width),
                        height: u32::from_le_bytes(height),
                    }))
                }
                (2, [format, words @ ..]) if words.len() <= MOST_REFUSAL - 2 => {
                    let format = format_of(*format)?;
                    let reason = str::from_utf8(words).ok()?;
                    reason.chars().all(said).then(|| {
                        Err(Undecoded::Malformed {
                            format,
                            reason: reason.to_owned(),
                        })
                    })
                }
                (3, [format]) => Some(Err(Undecoded::NoRoom(format_of(*format)?))),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The byte an answer names `format` by.
fn format_byte(format: Format) -> u8 {
    match format {
        Format::Png => 0,
        Format::Jpeg => 1,
        Format::WebP => 2,
    }
}

/// The format an answer's byte names.
fn format_of(byte: u8) -> Option<Format> {
    match byte {
        0 => Some(Format::Png),
        1 => Some(Format::Jpeg),
        2 => Some(Format::WebP),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use pamba_host::processes::Unanswered;

    use super::{HEAD, MOST_REFUSAL, answer, answered, asked, most_answer, refused};
    use crate::picture::{Fit, Format, Picture, Undecoded};

    /// An eight-bit RGBA PNG of `width` by `height`, each pixel its own.
    fn png(width: u32, height: u32) -> Vec<u8> {
        let data: Vec<u8> = (0..width * height * 4)
            .map(|at| u8::try_from(at % 251).unwrap())
            .collect();
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&data).unwrap();
        writer.finish().unwrap();
        bytes
    }

    /// What the parent reads of the child's answer to `bytes` at `fit`.
    fn through_the_child(bytes: &[u8], fit: Fit) -> Result<Picture, Undecoded> {
        answered(answer(asked(bytes, fit)), fit)
    }

    #[test]
    fn the_child_answers_the_picture_the_program_would_have_decoded() {
        let bytes = png(4, 3);
        for fit in [Fit::OWN, Fit::within(2, 2), Fit::within(1, 1)] {
            let decoded = Picture::decode(&bytes, fit).unwrap();
            assert_eq!(through_the_child(&bytes, fit), Ok(decoded.clone()));
            assert_eq!(answered(answer(asked(&bytes, fit)), fit), Ok(decoded));
        }
    }

    #[test]
    fn each_refusal_reaches_the_program_as_the_decoder_gave_it() {
        let mut large = png(1, 1);
        // The header's width, past the signature, the chunk's length and its name.
        large.splice(16..20, 20_000_u32.to_be_bytes());
        let mut cut = png(4, 3);
        cut.truncate(cut.len() - 20);
        for bytes in [&b"not a picture"[..], &large, &cut] {
            let decoded = Picture::decode(bytes, Fit::OWN);
            assert!(decoded.is_err());
            assert_eq!(through_the_child(bytes, Fit::OWN), decoded);
        }
        for refusal in [
            Undecoded::NoRoom(Format::WebP),
            Undecoded::TooLarge {
                format: Format::Jpeg,
                width: 7,
                height: 70_000,
            },
            Undecoded::Malformed {
                format: Format::Png,
                reason: "a chunk ends early".to_owned(),
            },
        ] {
            assert_eq!(answered(refused(&refusal), Fit::OWN), Err(refusal));
        }
    }

    #[test]
    fn a_decoder_s_long_words_are_cut_whole_to_the_answer_s_room() {
        let reason = "\u{e9}".repeat(MOST_REFUSAL);
        let answer = refused(&Undecoded::Malformed {
            format: Format::Png,
            reason,
        });
        assert!(answer.len() <= MOST_REFUSAL, "{} bytes", answer.len());
        let Err(Undecoded::Malformed { reason, .. }) = answered(answer, Fit::OWN) else {
            panic!("the words were not read back");
        };
        assert_eq!(reason.len(), MOST_REFUSAL - 4);
    }

    #[test]
    fn words_longer_than_the_child_writes_or_that_break_a_line_or_turn_its_direction_are_torn() {
        let words = |reason: &[u8]| {
            let mut answer = vec![1, 2, 0];
            answer.extend_from_slice(reason);
            answered(answer, Fit::OWN)
        };
        assert!(
            words(&[b'a'; MOST_REFUSAL - 2])
                .is_err_and(|refusal| matches!(refusal, Undecoded::Malformed { .. }))
        );
        for torn in [
            &[b'a'; MOST_REFUSAL - 1][..],
            b"a line\nthat is not",
            "a \u{202e}turned word".as_bytes(),
            "an \u{2066}isolate".as_bytes(),
        ] {
            assert_eq!(
                words(torn),
                Err(Undecoded::Unanswered(Unanswered::Torn)),
                "{} bytes",
                torn.len()
            );
        }
        let plain = refused(&Undecoded::Malformed {
            format: Format::Png,
            reason: "a chunk\nends \u{202e}early".to_owned(),
        });
        assert_eq!(
            answered(plain, Fit::OWN),
            Err(Undecoded::Malformed {
                format: Format::Png,
                reason: "a chunk ends  early".to_owned()
            })
        );
    }

    #[test]
    fn a_picture_larger_than_was_asked_for_is_torn() {
        let bytes = png(4, 3);
        let whole = answer(asked(&bytes, Fit::OWN));
        assert_eq!(
            answered(whole.clone(), Fit::within(3, 3)),
            Err(Undecoded::Unanswered(Unanswered::Torn))
        );
        assert_eq!(
            answered(whole.clone(), Fit::within(4, 2)),
            Err(Undecoded::Unanswered(Unanswered::Torn))
        );
        assert!(answered(whole, Fit::within(4, 3)).is_ok());
    }

    #[test]
    fn pixels_that_do_not_fill_their_picture_are_torn() {
        let whole = answer(asked(&png(4, 3), Fit::OWN));
        let short = &whole[..whole.len() - 1];
        let mut long = whole.clone();
        long.push(0);
        for torn in [short, &long] {
            assert_eq!(
                answered(torn.to_vec(), Fit::OWN),
                Err(Undecoded::Unanswered(Unanswered::Torn))
            );
        }
        let mut nothing = whole[..HEAD].to_vec();
        nothing[2..10].copy_from_slice(&[0; 8]);
        assert_eq!(
            answered(nothing, Fit::OWN),
            Err(Undecoded::Unanswered(Unanswered::Torn))
        );
    }

    #[test]
    fn an_answer_the_child_does_not_write_is_torn() {
        let picture = answer(asked(&png(1, 1), Fit::OWN));
        let mut unknown_format = picture.clone();
        unknown_format[1] = 3;
        for torn in [
            &[][..],
            &[2],
            &unknown_format,
            &[1, 0, 0],
            &[1, 1, 0, 1, 0, 0, 0, 1, 0, 0],
            &[1, 2, 0, 0xff],
            &[1, 3, 0, 0],
            &[1, 4],
        ] {
            assert_eq!(
                answered(torn.to_vec(), Fit::OWN),
                Err(Undecoded::Unanswered(Unanswered::Torn)),
                "{torn:?}"
            );
        }
    }

    #[test]
    fn the_program_holds_no_more_of_an_answer_than_its_fit_needs() {
        assert_eq!(most_answer(Fit::within(100, 100)), 100 * 100 * 4 + HEAD);
        assert_eq!(most_answer(Fit::within(10, 10)), MOST_REFUSAL);
        assert_eq!(
            most_answer(Fit::OWN),
            usize::try_from(Picture::MOST_PIXELS).unwrap() * 4 + HEAD
        );
    }
}
