//! A voice note decoded in a confined child of the program kept while it plays, so that a decoder
//! a note's bytes exploit reaches only that note, and holds no more than one packet's sound.
//!
//! The child is opened with where to start, in nanoseconds, eight bytes little-endian, then the
//! note's bytes. Each pull asks for a count of samples, four bytes little-endian, and a speed, one
//! byte: `0` once, `1` half again, `2` twice. It is answered `0`, where the next sample then
//! stands in nanoseconds, eight bytes, and the samples' values, four bytes each little-endian; or
//! `1` and the refusal: `0` unknown, `1` unsupported with its version, family and channels, `2`
//! malformed with the words; or, at the note's end, that the source has ended.

use std::fmt;
use std::time::Duration;

use pamba_host::processes::{Bounded, Bounds, Source, Task, Unanswered};

use super::{Samples, Speed, Unplayed, Voice};
use crate::logic::child::{Child, Opened, heard_words, plain};

/// The task's name, which the child's first argument carries.
const NAME: &str = "pamba.voice";

/// The task Pamba's own loop answers in its child.
pub(crate) const TASK: Task = Task::pulled(NAME, opened);

/// The most samples one pull asks for: a second.
const MOST_FILL: usize = 48_000;

/// The bytes of an answer of samples before its values: its kind and where the next sample stands.
const HEAD: usize = 9;

/// The most bytes the words of a refusal take.
const MOST_WORDS: usize = 4_093;

/// The most bytes an answer holds: a second of two channels' sound, or a refusal.
const MOST_ANSWER: usize = HEAD + MOST_FILL * 2 * 4;

/// A child's bounds: its memory holds a note's bytes as a message carries them, the decoder and a
/// second of sound; each pull decodes no more than a second of sound. Provisional until measured.
#[allow(
    clippy::panic,
    reason = "evaluated as the crate builds: bounds that do not hold fail the build"
)]
const BOUNDS: Bounds = match Bounds::new(64 << 20, Duration::from_secs(1), Duration::from_secs(2)) {
    Ok(bounds) => bounds.answering(MOST_ANSWER),
    Err(_) => panic!("a voice note's child is not bounded"),
};

/// A voice note's sound decoded in a confined child of the program as it is asked for, the child
/// kept while the note plays: what [`Voice::samples_confined`] gives.
pub struct ConfinedSamples<B: AsRef<[u8]>> {
    bytes: B,
    channels: usize,
    /// Where the next sample given stands.
    position: Duration,
    speed: Speed,
    child: Option<Box<dyn Child + Send>>,
    open: fn(&[u8]) -> Opened,
    ended: bool,
}

impl<B: AsRef<[u8]> + Clone> Voice<B> {
    /// The note's sound from `from`, as [`Voice::samples`] gives it, decoded in a child of this
    /// program confined and bounded in memory, work and time, so that bytes that exploit the
    /// decoder reach nothing of this program's. The child starts here and is kept until the
    /// samples are dropped or [rest](ConfinedSamples::rest). The program serves it by calling
    /// [`end_if_served`](pamba_host::processes::end_if_served) with [`TASKS`](crate::logic::TASKS) first
    /// in `main`, which Pamba's own loop does.
    ///
    /// # Errors
    ///
    /// [`Unplayed::Unanswered`] where the child was not started:
    /// [`Unanswered::Crowded`] where the program holds as many such children as it may.
    pub fn samples_confined(&self, from: Duration) -> Result<ConfinedSamples<B>, Unplayed> {
        let mut samples = ConfinedSamples {
            bytes: self.bytes.clone(),
            channels: usize::from(self.channels),
            position: from.min(self.length()),
            speed: Speed::Once,
            child: None,
            open: started,
            ended: false,
        };
        samples.child = Some(samples.started()?);
        Ok(samples)
    }
}

/// Starts the voice task's child over `source`.
fn started(source: &[u8]) -> Opened {
    Bounded::new(NAME, BOUNDS)
        .open(source)
        .map(|pulled| -> Box<dyn Child + Send> { Box::new(pulled) })
}

impl<B: AsRef<[u8]>> ConfinedSamples<B> {
    /// Fills `into` as [`Samples::fill`] does, from the child; a fill after
    /// [rest](Self::rest) starts a child again where the samples stand.
    ///
    /// # Errors
    ///
    /// As [`Samples::fill`], and [`Unplayed::Unanswered`] where the child gave no answer whole, or
    /// a child could not be started again: none follow either, but for
    /// [`Unanswered::Crowded`], after which a later fill tries again.
    pub fn fill(&mut self, into: &mut [f32]) -> Result<usize, Unplayed> {
        let wanted = (into.len() / self.channels.max(1)).min(MOST_FILL);
        if self.ended || wanted == 0 {
            return Ok(0);
        }
        let mut child = match self.child.take() {
            Some(child) => child,
            None => match self.started() {
                Ok(child) => child,
                Err(Unplayed::Unanswered(Unanswered::Crowded)) => {
                    return Err(Unplayed::Unanswered(Unanswered::Crowded));
                }
                Err(unplayed) => return Err(self.end(unplayed)),
            },
        };
        let answer = match child.pull(&asked(wanted, self.speed)) {
            Ok(Some(answer)) => answer,
            Ok(None) => {
                self.ended = true;
                return Ok(0);
            }
            Err(unanswered) => return Err(self.end(Unplayed::Unanswered(unanswered))),
        };
        match heard(&answer, into, self.channels, wanted) {
            Some(Ok((position, filled))) => {
                self.position = position;
                self.child = Some(child);
                Ok(filled)
            }
            Some(Err(unplayed)) => Err(self.end(unplayed)),
            None => Err(self.end(Unplayed::Unanswered(Unanswered::Torn))),
        }
    }

    /// Plays on at `speed` from the sample that would be given next, its pitch kept.
    pub fn set_speed(&mut self, speed: Speed) {
        self.speed = speed;
    }

    /// Where in the note the next sample given stands.
    #[must_use]
    pub fn position(&self) -> Duration {
        self.position
    }

    /// Lets the child go, ending it and giving back its room, where the note has rested a while:
    /// the next fill starts one again where the samples stand.
    pub fn rest(&mut self) {
        self.child = None;
    }

    fn started(&self) -> Result<Box<dyn Child + Send>, Unplayed> {
        let at = u64::try_from(self.position.as_nanos()).unwrap_or(u64::MAX);
        let note = self.bytes.as_ref();
        let mut source = Vec::with_capacity(8 + note.len());
        source.extend_from_slice(&at.to_le_bytes());
        source.extend_from_slice(note);
        (self.open)(&source).map_err(Unplayed::Unanswered)
    }

    /// Ends the samples for `unplayed`, letting the child go, and gives it back.
    fn end(&mut self, unplayed: Unplayed) -> Unplayed {
        self.ended = true;
        self.child = None;
        unplayed
    }
}

impl<B: AsRef<[u8]>> fmt::Debug for ConfinedSamples<B> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ConfinedSamples")
            .field("position", &self.position)
            .field("speed", &self.speed)
            .field("running", &self.child.is_some())
            .field("ended", &self.ended)
            .finish_non_exhaustive()
    }
}

/// A pull's request for `wanted` samples at `speed`.
fn asked(wanted: usize, speed: Speed) -> [u8; 5] {
    let [a, b, c, d] = u32::try_from(wanted).unwrap_or(u32::MAX).to_le_bytes();
    let speed = match speed {
        Speed::Once => 0,
        Speed::HalfAgain => 1,
        Speed::Twice => 2,
    };
    [a, b, c, d, speed]
}

/// The count and speed a pull's request asks for, or `None` where it is not as the program writes
/// one.
fn asking(request: &[u8]) -> Option<(usize, Speed)> {
    let (count, rest) = request.split_first_chunk::<4>()?;
    let speed = match rest {
        [0] => Speed::Once,
        [1] => Speed::HalfAgain,
        [2] => Speed::Twice,
        _ => return None,
    };
    Some((usize::try_from(u32::from_le_bytes(*count)).ok()?, speed))
}

/// Reads an answer to a pull for `wanted` samples of `channels` into `into`: where the next sample
/// stands and how many samples were filled, or the refusal; `None` where it is not as the child
/// writes one.
fn heard(
    answer: &[u8],
    into: &mut [f32],
    channels: usize,
    wanted: usize,
) -> Option<Result<(Duration, usize), Unplayed>> {
    let (kind, rest) = answer.split_first()?;
    match kind {
        0 => {
            let (position, values) = rest.split_first_chunk::<8>()?;
            let (values, []) = values.as_chunks::<4>() else {
                return None;
            };
            let filled = values.len() / channels.max(1);
            if values.len() % channels.max(1) != 0 || filled > wanted || values.len() > into.len() {
                return None;
            }
            for (to, value) in into.iter_mut().zip(values) {
                let value = f32::from_le_bytes(*value);
                if !value.is_finite() {
                    return None;
                }
                *to = value;
            }
            Some(Ok((
                Duration::from_nanos(u64::from_le_bytes(*position)),
                filled,
            )))
        }
        1 => refusal(rest).map(Err),
        _ => None,
    }
}

/// The refusal `rest` tells, or `None` where it is not as the child writes one.
fn refusal(rest: &[u8]) -> Option<Unplayed> {
    match rest {
        [0] => Some(Unplayed::Unknown),
        [1, version, family, channels] => Some(Unplayed::Unsupported {
            version: *version,
            family: *family,
            channels: *channels,
        }),
        [2, words @ ..] => Some(Unplayed::Malformed {
            reason: heard_words(words, MOST_WORDS)?,
        }),
        _ => None,
    }
}

/// The child's side: the note opened over its input, answering each pull with its next samples.
struct Playing {
    samples: Result<(Samples<Vec<u8>>, usize), Unplayed>,
    speed: Speed,
    values: Vec<f32>,
}

/// The child's work: the note `input` names, opened where it asks.
fn opened(input: Vec<u8>) -> Box<dyn Source> {
    Box::new(playing(input))
}

fn playing(mut input: Vec<u8>) -> Playing {
    let Some(at) = input.first_chunk::<8>().copied() else {
        return Playing {
            samples: Err(Unplayed::Unknown),
            speed: Speed::Once,
            values: Vec::new(),
        };
    };
    input.drain(..8);
    let from = Duration::from_nanos(u64::from_le_bytes(at));
    let samples = Voice::read(input).and_then(|voice| {
        let channels = usize::from(voice.channels());
        voice.samples(from).map(|samples| (samples, channels))
    });
    Playing {
        samples,
        speed: Speed::Once,
        values: Vec::new(),
    }
}

impl Source for Playing {
    fn pull(&mut self, request: Vec<u8>) -> Option<Vec<u8>> {
        let (samples, channels) = match &mut self.samples {
            Ok(playing) => playing,
            Err(unplayed) => return Some(refused(unplayed)),
        };
        let Some((wanted, speed)) = asking(&request) else {
            return Some(refused(&Unplayed::Malformed {
                reason: "the program's request is not as it writes one".to_owned(),
            }));
        };
        if speed != self.speed {
            samples.set_speed(speed);
            self.speed = speed;
        }
        self.values.resize(wanted.min(MOST_FILL) * *channels, 0.0);
        match samples.fill(&mut self.values) {
            Ok(0) if !self.values.is_empty() => None,
            Ok(filled) => {
                let values = self.values.get(..filled * *channels).unwrap_or_default();
                Some(answered(samples.position(), values))
            }
            Err(unplayed) => Some(refused(&unplayed)),
        }
    }
}

/// The answer that gives `values`, the next sample then standing at `position`.
fn answered(position: Duration, values: &[f32]) -> Vec<u8> {
    let mut answer = Vec::with_capacity(HEAD + values.len() * 4);
    answer.push(0);
    let at = u64::try_from(position.as_nanos()).unwrap_or(u64::MAX);
    answer.extend_from_slice(&at.to_le_bytes());
    for value in values {
        answer.extend_from_slice(&value.to_le_bytes());
    }
    answer
}

/// The answer that tells `unplayed`.
fn refused(unplayed: &Unplayed) -> Vec<u8> {
    match unplayed {
        Unplayed::Unknown | Unplayed::Unanswered(_) => vec![1, 0],
        Unplayed::Unsupported {
            version,
            family,
            channels,
        } => vec![1, 1, *version, *family, *channels],
        Unplayed::Malformed { reason } => {
            let mut answer = vec![1, 2];
            answer.extend(plain(reason, MOST_WORDS));
            answer
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use pamba_host::processes::{Source, Unanswered};

    use super::{
        Child, ConfinedSamples, MOST_FILL, MOST_WORDS, Opened, Playing, Speed, Unplayed, Voice,
        asked, heard, playing, refused,
    };
    use crate::logic::voice::tests::{head, note, packets};

    /// A child run in the test's own process over the note it is opened with.
    struct Here(Playing);

    impl Child for Here {
        fn pull(&mut self, request: &[u8]) -> Result<Option<Vec<u8>>, Unanswered> {
            Ok(self.0.pull(request.to_vec()))
        }
    }

    #[allow(
        clippy::unnecessary_wraps,
        reason = "it stands where a start that can be refused is called"
    )]
    fn here(source: &[u8]) -> Opened {
        Ok(Box::new(Here(playing(source.to_vec()))))
    }

    /// A note of a 440 Hz tone, `seconds` long, on `channels`.
    fn tone(seconds: usize, channels: u8) -> Vec<u8> {
        note(
            &head(channels, 312, 0, 0),
            &packets(usize::from(channels), seconds * 50),
            4,
            None,
        )
    }

    fn confined(note: &[u8], open: fn(&[u8]) -> Opened) -> ConfinedSamples<Vec<u8>> {
        let voice = Voice::read(note.to_vec()).unwrap();
        let mut samples = ConfinedSamples {
            bytes: note.to_vec(),
            channels: usize::from(voice.channels()),
            position: std::time::Duration::ZERO,
            speed: Speed::Once,
            child: None,
            open,
            ended: false,
        };
        samples.child = Some(samples.started().unwrap());
        samples
    }

    /// Every fill of `chunk` values from `fill` until it gives none, with where each left the
    /// samples standing, at most `most` fills.
    fn drained(
        mut fill: impl FnMut(&mut [f32]) -> (usize, std::time::Duration),
        chunk: usize,
        most: usize,
    ) -> Vec<(Vec<f32>, std::time::Duration)> {
        let mut fills = Vec::new();
        for _ in 0..most {
            let mut into = vec![0.0; chunk];
            let (filled, at) = fill(&mut into);
            if filled == 0 {
                return fills;
            }
            into.truncate(filled * 2);
            fills.push((into, at));
        }
        panic!("the samples did not end within {most} fills");
    }

    #[test]
    fn the_child_s_samples_are_the_note_s_samples_and_end_where_it_does() {
        let bytes = tone(2, 2);
        let voice = Voice::read(bytes.clone()).unwrap();
        let mut inside = voice.samples(std::time::Duration::ZERO).unwrap();
        let mut outside = confined(&bytes, here);
        let expected = drained(
            |into| (inside.fill(into).unwrap(), inside.position()),
            1_920,
            200,
        );
        let given = drained(
            |into| (outside.fill(into).unwrap(), outside.position()),
            1_920,
            200,
        );
        assert_eq!(given.len(), expected.len(), "fills");
        assert!(
            given == expected,
            "the child's sound differs from the note's"
        );
        assert!(outside.child.is_none(), "the ended note kept its child");
        assert_eq!(outside.fill(&mut [0.0; 8]), Ok(0));
    }

    #[test]
    fn a_change_of_speed_reaches_the_child_at_the_next_fill() {
        let bytes = tone(2, 2);
        let voice = Voice::read(bytes.clone()).unwrap();
        let mut inside = voice.samples(std::time::Duration::ZERO).unwrap();
        let mut outside = confined(&bytes, here);
        let (mut first, mut second) = (vec![0.0; 9_600], vec![0.0; 9_600]);
        inside.fill(&mut first).unwrap();
        outside.fill(&mut second).unwrap();
        inside.set_speed(Speed::Twice);
        outside.set_speed(Speed::Twice);
        let (mut faster, mut asked_faster) = (vec![0.0; 9_600], vec![0.0; 9_600]);
        let filled = inside.fill(&mut faster).unwrap();
        assert_eq!(outside.fill(&mut asked_faster), Ok(filled));
        assert!(
            faster == asked_faster,
            "the child played on at another speed"
        );
        assert_eq!(outside.position(), inside.position());
    }

    static STARTS: AtomicUsize = AtomicUsize::new(0);

    /// Started in the test's process, but for the second start, which the program has no room for.
    fn crowded_second(source: &[u8]) -> Opened {
        if STARTS.fetch_add(1, Ordering::SeqCst) == 1 {
            return Err(Unanswered::Crowded);
        }
        here(source)
    }

    #[test]
    fn a_rested_note_plays_on_from_where_it_stood_in_a_child_started_again() {
        STARTS.store(0, Ordering::SeqCst);
        let bytes = tone(2, 1);
        let mut outside = confined(&bytes, crowded_second);
        let mut into = vec![0.0; 4_800];
        assert_eq!(outside.fill(&mut into), Ok(4_800));
        let stood = outside.position();
        outside.rest();
        assert!(outside.child.is_none(), "a rested note kept its child");
        assert_eq!(
            outside.fill(&mut into),
            Err(Unplayed::Unanswered(Unanswered::Crowded))
        );
        assert_eq!(outside.position(), stood, "a refused start moved the note");
        let mut again = vec![0.0; 4_800];
        assert_eq!(outside.fill(&mut again), Ok(4_800), "the note gave up");
        assert_eq!(STARTS.load(Ordering::SeqCst), 3);
        let mut from = Voice::read(bytes).unwrap().samples(stood).unwrap();
        let mut expected = vec![0.0; 4_800];
        from.fill(&mut expected).unwrap();
        assert!(
            again == expected,
            "the note did not play on from where it stood"
        );
    }

    #[test]
    fn a_note_the_child_refuses_ends_with_its_refusal() {
        let mut outside = ConfinedSamples {
            bytes: b"not a note".to_vec(),
            channels: 1,
            position: std::time::Duration::ZERO,
            speed: Speed::Once,
            child: None,
            open: here,
            ended: false,
        };
        assert_eq!(outside.fill(&mut [0.0; 8]), Err(Unplayed::Unknown));
        assert!(outside.child.is_none());
        assert_eq!(
            outside.fill(&mut [0.0; 8]),
            Ok(0),
            "samples followed a refusal"
        );
    }

    #[test]
    fn a_child_s_answer_not_as_it_writes_one_is_torn() {
        let samples = |values: &[f32]| {
            let mut answer = vec![0];
            answer.extend_from_slice(&7_u64.to_le_bytes());
            for value in values {
                answer.extend_from_slice(&value.to_le_bytes());
            }
            answer
        };
        let mut into = [0.0; 4];
        assert_eq!(
            heard(&samples(&[0.5, -0.5]), &mut into, 2, 2),
            Some(Ok((std::time::Duration::from_nanos(7), 1)))
        );
        assert_eq!(into[..2], [0.5, -0.5]);
        for (torn, wanted) in [
            (samples(&[0.5]), 2),
            (samples(&[0.5; 6]), 2),
            (samples(&[0.5; 4]), 1),
            (samples(&[0.5, f32::NAN]), 2),
            (samples(&[f32::INFINITY, 0.5]), 2),
            (vec![0, 1, 2], 2),
            (vec![2], 2),
            ([samples(&[0.5, 0.5]), vec![9]].concat(), 2),
        ] {
            assert_eq!(
                heard(&torn, &mut into, 2, wanted),
                None,
                "{} bytes",
                torn.len()
            );
        }
        let long = [&[1_u8, 2][..], &[b'a'; MOST_WORDS + 1]].concat();
        assert_eq!(heard(&long, &mut into, 2, 2), None);
        assert_eq!(heard(&[1, 2, b'\n'], &mut into, 2, 2), None);
    }

    #[test]
    fn each_refusal_reaches_the_program_as_the_child_gave_it() {
        let mut into = [0.0; 2];
        for unplayed in [
            Unplayed::Unknown,
            Unplayed::Unsupported {
                version: 2,
                family: 1,
                channels: 6,
            },
            Unplayed::Malformed {
                reason: "a page's checksum".to_owned(),
            },
        ] {
            assert_eq!(
                heard(&refused(&unplayed), &mut into, 1, 2),
                Some(Err(unplayed))
            );
        }
        let turned = Unplayed::Malformed {
            reason: "a\nb\u{202e}c".to_owned(),
        };
        assert_eq!(
            heard(&refused(&turned), &mut into, 1, 2),
            Some(Err(Unplayed::Malformed {
                reason: "a b c".to_owned()
            }))
        );
    }

    #[test]
    fn a_pull_asks_for_no_more_than_a_second() {
        let bytes = tone(2, 1);
        let mut child = playing([&0_u64.to_le_bytes()[..], &bytes].concat());
        let answer = child
            .pull(asked(10 * MOST_FILL, Speed::Once).to_vec())
            .unwrap();
        assert_eq!(answer.len(), 9 + MOST_FILL * 4);
    }
}
