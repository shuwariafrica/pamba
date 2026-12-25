//! A voice note whose bytes came from outside the program, read and decoded in its process.
//!
//! An Ogg Opus note is read whole before it is offered, decoding nothing: every page's checksum,
//! order and lacing, and every packet's length and duration, so that a note refused is refused
//! before it is shown as playable. Its sound is then decoded one packet at a time as it is asked
//! for, so that no more than one packet's sound is held however long the note.

use std::array;
use std::error::Error;
use std::fmt;
use std::sync::LazyLock;
use std::time::Duration;

use pamba_host::processes::Unanswered;
use rusty_opus::OpusDecoder;

mod confined;

pub use confined::ConfinedSamples;
pub(crate) use confined::TASK;

/// Samples a second of an Opus stream's sound, whatever rate it was recorded at.
const RATE: u64 = 48_000;

/// The most samples, a channel, that one Opus packet decodes to: 120 ms.
const MOST_PACKET_SAMPLES: usize = 5_760;

/// Samples decoded and not given before a position played from, so that the decoder has settled
/// when it is reached (RFC 7845 section 4.6).
const PREROLL: u64 = 3_840;

/// The most bytes one packet is held to: above the most an Opus packet's 120 ms holds, 48 frames
/// of 1,275 bytes with their lengths and padding counts (61,537 bytes).
const MOST_PACKET_BYTES: usize = 65_536;

/// A page's flag that its first packet began on the page before.
const CONTINUED: u8 = 0x01;
/// A page's flag that it is its stream's first.
const FIRST: u8 = 0x02;
/// A page's flag that it is its stream's last.
const LAST: u8 = 0x04;

/// A voice note written as Ogg Opus, read whole and not yet decoded.
pub struct Voice<B: AsRef<[u8]>> {
    bytes: B,
    serial: u32,
    channels: u8,
    pre_skip: u64,
    gain: f32,
    /// Samples, a channel, decoded from the first packet to the end, the pre-skip among them.
    total: u64,
}

impl<B: AsRef<[u8]>> Voice<B> {
    /// The note `bytes` hold, every page and packet of it read.
    ///
    /// # Errors
    ///
    /// [`Unplayed::Unknown`] where the bytes are not Ogg Opus, [`Unplayed::Unsupported`] where its
    /// head is of a later version or maps more than two channels, and [`Unplayed::Malformed`]
    /// where any page or packet is not as Ogg Opus writes it.
    pub fn read(bytes: B) -> Result<Self, Unplayed> {
        let note = bytes.as_ref();
        if !note.starts_with(b"OggS") {
            return Err(Unplayed::Unknown);
        }
        let first = page_at(note, 0)?;
        let mut walk = Walk::new(first.serial);
        let mut packet = Vec::new();
        let head_end = walk
            .next_into(note, &mut packet, Keep::Start(19))?
            .ok_or_else(|| malformed("the stream ends before its head"))?;
        if !packet.starts_with(b"OpusHead") {
            return Err(Unplayed::Unknown);
        }
        if first.flags & FIRST == 0 || head_end.page.is_none() {
            return Err(malformed(
                "its head is not alone on its stream's first page",
            ));
        }
        let head = Head::read(&packet)?;
        walk.next_into(note, &mut packet, Keep::Start(8))?
            .ok_or_else(|| malformed("the stream ends before its comment"))?;
        if !packet.starts_with(b"OpusTags") {
            return Err(malformed("its second packet is not its comment"));
        }

        let mut decoded: u64 = 0;
        let mut base: Option<u64> = None;
        let mut last_granule: Option<u64> = None;
        while let Some(read) = walk.next_into(note, &mut packet, Keep::Whole)? {
            decoded = decoded.saturating_add(packet_samples(&packet)?);
            let Some(end) = read.page else { continue };
            let granule = u64::try_from(end.granule)
                .map_err(|_| malformed("a page ending a packet has no granule position"))?;
            let start = match base {
                Some(start) => start,
                // Only a stream whose every packet ends on its first sound page may end before
                // those packets' samples are all played.
                None if granule < decoded && end.last => 0,
                None => granule.checked_sub(decoded).ok_or_else(|| {
                    malformed("its first page's granule position is before its sound")
                })?,
            };
            base = Some(start);
            let ends = start.saturating_add(decoded);
            if last_granule.is_some_and(|previous| granule < previous) {
                return Err(malformed("a page's granule position goes back"));
            }
            if granule > ends || (granule < ends && !end.last) {
                return Err(malformed(
                    "a page's granule position is not the end of its packets' sound",
                ));
            }
            last_granule = Some(granule);
        }
        let (Some(start), Some(granule)) = (base, last_granule) else {
            return Err(malformed("it holds no sound"));
        };
        let total = granule - start;
        if total <= head.pre_skip {
            return Err(malformed("it holds no sound past its pre-skip"));
        }
        Ok(Self {
            bytes,
            serial: first.serial,
            channels: head.channels,
            pre_skip: head.pre_skip,
            gain: head.gain,
            total,
        })
    }

    /// How many channels the note's sound holds: one or two.
    #[must_use]
    pub fn channels(&self) -> u16 {
        u16::from(self.channels)
    }

    /// How long the note plays.
    #[must_use]
    pub fn length(&self) -> Duration {
        duration(self.total - self.pre_skip)
    }
}

impl<B: AsRef<[u8]> + Clone> Voice<B> {
    /// The note's sound from `from`, or from its end where `from` is past it, decoded as it is
    /// asked for.
    ///
    /// # Errors
    ///
    /// [`Unplayed::Malformed`] where the decoder cannot be made for the note's channels.
    pub fn samples(&self, from: Duration) -> Result<Samples<B>, Unplayed> {
        let decoder = OpusDecoder::new(48_000, usize::from(self.channels))
            .map_err(|error| malformed(error.message()))?;
        let next = self.pre_skip.saturating_add(samples(from)).min(self.total);
        Ok(Samples {
            bytes: self.bytes.clone(),
            walk: Walk::new(self.serial),
            headed: false,
            decoder,
            channels: usize::from(self.channels),
            gain: self.gain,
            pre_skip: self.pre_skip,
            total: self.total,
            decode_from: next.saturating_sub(PREROLL),
            packet: Vec::new(),
            sound: vec![0.0; MOST_PACKET_SAMPLES * usize::from(self.channels)],
            sound_start: 0,
            sound_end: 0,
            next,
            read: 0,
            ended: next >= self.total,
            refused: None,
            stretch: None,
        })
    }
}

impl<B: AsRef<[u8]>> fmt::Debug for Voice<B> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Voice")
            .field("channels", &self.channels)
            .field("length", &self.length())
            .finish_non_exhaustive()
    }
}

/// A voice note's sound from a position, decoded one packet at a time as it is asked for.
pub struct Samples<B: AsRef<[u8]>> {
    bytes: B,
    walk: Walk,
    /// Whether the head and the comment have been passed.
    headed: bool,
    decoder: OpusDecoder,
    channels: usize,
    gain: f32,
    pre_skip: u64,
    total: u64,
    /// The first sample decoded: before the first given, by the decoder's settling.
    decode_from: u64,
    packet: Vec<u8>,
    /// The last packet's sound, its channels interleaved.
    sound: Vec<f32>,
    /// The samples, counted from the first packet's first, that `sound` holds.
    sound_start: u64,
    sound_end: u64,
    /// The next sample to give, counted from the first packet's first.
    next: u64,
    /// The samples the packets read so far hold, counted from the first packet's first.
    read: u64,
    ended: bool,
    refused: Option<Unplayed>,
    /// The sound made faster, where it is.
    stretch: Option<Stretch>,
}

impl<B: AsRef<[u8]>> Samples<B> {
    /// Fills `into` from the start with the next samples, at 48,000 a second, each sample's
    /// channels side by side, and gives how many samples it filled, each [`Voice::channels`]
    /// values. It fills fewer than `into` holds only at the note's end or before an error, and
    /// none after them.
    ///
    /// # Errors
    ///
    /// [`Unplayed::Malformed`] where the decoder refuses a packet. The samples before it were
    /// given by the fill before; none follow it.
    pub fn fill(&mut self, into: &mut [f32]) -> Result<usize, Unplayed> {
        let Some(mut stretch) = self.stretch.take() else {
            return self.fill_source(into);
        };
        let filled = stretch.fill(into, |chunk| self.fill_source(chunk));
        self.stretch = Some(stretch);
        filled
    }

    /// Plays on at `speed` from the sample that would be given next, its pitch kept.
    pub fn set_speed(&mut self, speed: Speed) {
        let at = self.at();
        self.stretch = None;
        self.restart(at);
        if speed != Speed::Once {
            self.stretch = Some(Stretch::new(speed, at, self.channels));
        }
    }

    /// The next sample given, counted from the first packet's first.
    fn at(&self) -> u64 {
        self.stretch
            .as_ref()
            .map_or(self.next, |stretch| stretch.at().min(self.total))
    }

    /// Decodes again from `at`, as a new play from it would.
    fn restart(&mut self, at: u64) {
        if let Ok(decoder) = OpusDecoder::new(48_000, self.channels) {
            self.decoder = decoder;
        }
        self.walk = Walk::new(self.walk.serial);
        self.headed = false;
        self.next = at;
        self.decode_from = at.saturating_sub(PREROLL);
        self.sound_start = 0;
        self.sound_end = 0;
        self.read = 0;
        self.ended = at >= self.total;
        self.refused = None;
    }

    /// The next samples from the note itself, at its own speed.
    fn fill_source(&mut self, into: &mut [f32]) -> Result<usize, Unplayed> {
        if let Some(refused) = self.refused.take() {
            return Err(refused);
        }
        let room = into.len() / self.channels;
        let mut filled = 0;
        while filled < room && !self.ended {
            if self.next >= self.sound_end {
                if let Err(refused) = self.decode_next() {
                    self.ended = true;
                    if filled == 0 {
                        return Err(refused);
                    }
                    self.refused = Some(refused);
                }
                continue;
            }
            let held = usize::try_from(self.sound_end - self.next).unwrap_or(usize::MAX);
            let taken = held.min(room - filled);
            let from = usize::try_from(self.next - self.sound_start).unwrap_or(usize::MAX);
            let source = self
                .sound
                .get(from * self.channels..(from + taken) * self.channels)
                .unwrap_or_default();
            let target = into
                .get_mut(filled * self.channels..(filled + taken) * self.channels)
                .unwrap_or_default();
            for (value, sample) in target.iter_mut().zip(source) {
                *value = sample * self.gain;
            }
            filled += taken;
            self.next += taken as u64;
        }
        Ok(filled)
    }

    /// Where in the note the next sample given stands.
    #[must_use]
    pub fn position(&self) -> Duration {
        duration(self.at().saturating_sub(self.pre_skip))
    }

    /// Decodes the next packet whose sound reaches the first sample decoded, ending the samples
    /// at the note's end.
    fn decode_next(&mut self) -> Result<(), Unplayed> {
        let bytes = self.bytes.as_ref();
        if !self.headed {
            for _ in 0..2 {
                self.walk
                    .next_into(bytes, &mut self.packet, Keep::Start(0))?;
            }
            self.headed = true;
        }
        loop {
            if self.read >= self.total {
                self.ended = true;
                return Ok(());
            }
            if self
                .walk
                .next_into(bytes, &mut self.packet, Keep::Whole)?
                .is_none()
            {
                self.ended = true;
                return Ok(());
            }
            let start = self.read;
            self.read = start.saturating_add(packet_samples(&self.packet)?);
            if self.read <= self.decode_from {
                continue;
            }
            let decoded = self
                .decoder
                .decode(&self.packet, MOST_PACKET_SAMPLES, &mut self.sound)
                .map_err(|error| malformed(error.message()))?;
            self.sound_start = start;
            self.sound_end = start.saturating_add(decoded as u64).min(self.total);
            self.next = self.next.max(start);
            if self.sound_end > self.next {
                return Ok(());
            }
        }
    }
}

impl<B: AsRef<[u8]>> fmt::Debug for Samples<B> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Samples")
            .field("position", &self.position())
            .field("ended", &self.ended)
            .finish_non_exhaustive()
    }
}

/// How fast a voice note plays, its pitch kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Speed {
    /// As it was recorded.
    #[default]
    Once,
    /// Half as fast again: 1.5 times.
    HalfAgain,
    /// Twice as fast.
    Twice,
}

impl Speed {
    /// The speed one press of a cycling speed press gives after this one, from twice back to
    /// once.
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::Once => Self::HalfAgain,
            Self::HalfAgain => Self::Twice,
            Self::Twice => Self::Once,
        }
    }

    /// How many times as fast as recorded.
    #[must_use]
    pub fn rate(self) -> f64 {
        match self {
            Self::Once => 1.0,
            Self::HalfAgain => 1.5,
            Self::Twice => 2.0,
        }
    }
}

/// The frames, at 48,000 a second, of each window of sound the stretch lays down: 20 ms.
const WINDOW: usize = 960;
/// How far apart, in frames, the stretch lays its windows down: half a window, so that their
/// fades sum to one.
const HOP: usize = WINDOW / 2;
/// How far either way of its place by the speed a window may be taken from, to continue the
/// window before it: 5 ms.
const SEEK: usize = 240;

/// The fade of a window at its frame `index`: Hann's, whose halves laid half a window apart sum
/// to one.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "a frame of a window, far below where a double loses one, and a fade from nought to \
              one as a sample's factor"
)]
fn fade(index: usize) -> f32 {
    let share = index as f64 / WINDOW as f64;
    (0.5 - 0.5 * (std::f64::consts::TAU * share).cos()) as f32
}

/// A note's sound made faster with its pitch kept: windows of it taken further apart than they
/// are laid down, each taken where it best continues the window laid before it, and faded into
/// one another (WSOLA).
#[derive(Debug)]
struct Stretch {
    rate: f64,
    channels: usize,
    /// The sample of the note, counted from the first packet's first, the stretch began at.
    start: u64,
    /// The frames given.
    given: u64,
    /// The note's frames taken in and not yet passed, from frame `offset` of the stretch.
    input: Vec<f32>,
    offset: usize,
    /// Whether the note has given its last frame.
    drained: bool,
    /// What the note refused, given once the sound before it has been.
    refused: Option<Unplayed>,
    /// The windows laid down.
    laid: usize,
    /// Where in the input the last window laid was taken from.
    previous: Option<usize>,
    /// The windows laid, summed, from the first frame not yet finished: a window's frames.
    sum: Vec<f32>,
    /// Frames finished and not yet given.
    ready: Vec<f32>,
    ready_from: usize,
    ended: bool,
}

impl Stretch {
    fn new(speed: Speed, start: u64, channels: usize) -> Self {
        Self {
            rate: speed.rate(),
            channels,
            start,
            given: 0,
            input: Vec::new(),
            offset: 0,
            drained: false,
            refused: None,
            laid: 0,
            previous: None,
            sum: vec![0.0; WINDOW * channels],
            ready: Vec::new(),
            ready_from: 0,
            ended: false,
        }
    }

    /// The sample of the note heard at the next frame given.
    fn at(&self) -> u64 {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "a count of frames, far below where a double loses a frame"
        )]
        let played = (self.given as f64 * self.rate).round() as u64;
        self.start.saturating_add(played)
    }

    /// The frames of input held.
    fn held(&self) -> usize {
        self.input.len() / self.channels
    }

    /// Takes in the note's frames until frame `until` of the stretch is held or the note ends.
    fn take_in(
        &mut self,
        until: usize,
        source: &mut impl FnMut(&mut [f32]) -> Result<usize, Unplayed>,
    ) {
        let mut chunk = vec![0.0; 2_048 * self.channels];
        while !self.drained && self.offset + self.held() < until {
            match source(&mut chunk) {
                Ok(0) => self.drained = true,
                Ok(filled) => self
                    .input
                    .extend_from_slice(chunk.get(..filled * self.channels).unwrap_or_default()),
                Err(refused) => {
                    self.refused = Some(refused);
                    self.drained = true;
                }
            }
        }
    }

    /// The sum, across channels, of input frame `frame` of the stretch.
    fn mono(&self, frame: usize) -> f32 {
        let from = (frame - self.offset) * self.channels;
        self.input
            .get(from..from + self.channels)
            .map_or(0.0, |values| values.iter().sum())
    }

    /// Lays the next window down and finishes the frames before the next; `false` where the note
    /// has no window left to lay.
    fn lay(&mut self, source: &mut impl FnMut(&mut [f32]) -> Result<usize, Unplayed>) -> bool {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "a count of frames, far below where a double loses a frame"
        )]
        let ideal = (self.laid as f64 * HOP as f64 * self.rate).round() as usize;
        let natural = self.previous.map(|previous| previous + HOP);
        let until = (ideal + SEEK).max(natural.unwrap_or(0)) + WINDOW;
        self.take_in(until, source);
        let end = self.offset + self.held();
        if ideal >= end {
            return false;
        }
        let from = match natural {
            None => ideal,
            Some(natural) => {
                let lowest = ideal.saturating_sub(SEEK).max(self.offset);
                let highest = (ideal + SEEK).min(end.saturating_sub(1));
                let mut best = (f32::MIN, ideal.clamp(lowest, highest));
                for at in lowest..=highest {
                    let likeness: f32 = (0..WINDOW)
                        .step_by(4)
                        .filter(|index| at + index < end && natural + index < end)
                        .map(|index| self.mono(natural + index) * self.mono(at + index))
                        .sum();
                    if likeness > best.0 {
                        best = (likeness, at);
                    }
                }
                best.1
            }
        };
        for index in 0..WINDOW {
            let weight = if self.laid == 0 && index < HOP {
                1.0
            } else {
                fade(index)
            };
            let source = (from + index)
                .checked_sub(self.offset)
                .map(|frame| frame * self.channels);
            for channel in 0..self.channels {
                let value = source
                    .and_then(|frame| self.input.get(frame + channel))
                    .copied()
                    .unwrap_or(0.0);
                if let Some(sum) = self.sum.get_mut(index * self.channels + channel) {
                    *sum += weight * value;
                }
            }
        }
        self.finish(HOP);
        self.laid += 1;
        self.previous = Some(from);
        // Nothing before where the next window may be taken from is read again.
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "a count of frames, far below where a double loses a frame"
        )]
        let next_ideal = (self.laid as f64 * HOP as f64 * self.rate).round() as usize;
        let keep_from = next_ideal.saturating_sub(SEEK).min(from + HOP);
        if keep_from > self.offset {
            let passed = (keep_from - self.offset).min(self.held());
            self.input.drain(..passed * self.channels);
            self.offset += passed;
        }
        true
    }

    /// Moves `frames` finished frames of the sum to those ready to give.
    fn finish(&mut self, frames: usize) {
        let values = frames * self.channels;
        self.ready
            .extend_from_slice(self.sum.get(..values).unwrap_or_default());
        self.sum.drain(..values.min(self.sum.len()));
        self.sum.resize(WINDOW * self.channels, 0.0);
    }

    fn fill(
        &mut self,
        into: &mut [f32],
        mut source: impl FnMut(&mut [f32]) -> Result<usize, Unplayed>,
    ) -> Result<usize, Unplayed> {
        let room = into.len() / self.channels;
        let mut filled = 0;
        while filled < room {
            let ready = (self.ready.len() / self.channels).saturating_sub(self.ready_from);
            if ready > 0 {
                let taken = ready.min(room - filled);
                let from = self.ready_from * self.channels;
                let given = self
                    .ready
                    .get(from..from + taken * self.channels)
                    .unwrap_or_default();
                if let Some(target) =
                    into.get_mut(filled * self.channels..(filled + taken) * self.channels)
                {
                    target.copy_from_slice(given);
                }
                filled += taken;
                self.ready_from += taken;
                self.given += taken as u64;
                continue;
            }
            self.ready.clear();
            self.ready_from = 0;
            if self.ended {
                break;
            }
            if !self.lay(&mut source) {
                // The last window's fading half.
                self.finish(HOP);
                self.ended = true;
            }
        }
        if filled == 0
            && self.ended
            && let Some(refused) = self.refused.take()
        {
            return Err(refused);
        }
        Ok(filled)
    }
}

/// Why a voice note was not played.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unplayed {
    /// The bytes are not Ogg Opus.
    Unknown,
    /// Its head is of a later version of Ogg Opus than is read, or maps more than two channels
    /// or two of its own.
    Unsupported {
        /// The head's version, as written.
        version: u8,
        /// Its channel mapping family, as written.
        family: u8,
        /// Its channels, as written.
        channels: u8,
    },
    /// A page or a packet is not as Ogg Opus writes it.
    Malformed {
        /// What was found.
        reason: String,
    },
    /// The confined child decoding the note gave no answer whole, or was not started.
    Unanswered(Unanswered),
}

impl fmt::Display for Unplayed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => formatter.write_str("the bytes are not an Ogg Opus voice note"),
            Self::Unsupported {
                version,
                family,
                channels,
            } => write!(
                formatter,
                "the voice note's head, version {version}, maps {channels} channels by family \
                 {family}, which is not played"
            ),
            Self::Malformed { reason } => {
                write!(formatter, "the voice note is malformed: {reason}")
            }
            Self::Unanswered(unanswered) => {
                write!(
                    formatter,
                    "the voice note's decoder gave no answer: {unanswered}"
                )
            }
        }
    }
}

impl Error for Unplayed {}

/// Why a voice note that could be read was not heard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unheard {
    /// No output took the sound: none is connected or enabled. A press once one is plays.
    NoOutput {
        /// The platform's words for why.
        words: String,
    },
}

impl fmt::Display for Unheard {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoOutput { words } => write!(formatter, "no output took the sound: {words}"),
        }
    }
}

impl Error for Unheard {}

fn malformed(reason: &str) -> Unplayed {
    Unplayed::Malformed {
        reason: reason.to_owned(),
    }
}

/// `samples` at 48,000 a second.
fn duration(samples: u64) -> Duration {
    Duration::from_secs(samples / RATE)
        + Duration::from_nanos(samples % RATE * 1_000_000_000 / RATE)
}

/// The samples at 48,000 a second `duration` spans, rounded down.
fn samples(duration: Duration) -> u64 {
    duration
        .as_secs()
        .saturating_mul(RATE)
        .saturating_add(u64::from(duration.subsec_nanos()) * RATE / 1_000_000_000)
}

/// What an Ogg Opus head says of its stream.
struct Head {
    channels: u8,
    pre_skip: u64,
    gain: f32,
}

impl Head {
    /// The head `packet` holds, its first 19 bytes at least (RFC 7845 section 5.1).
    fn read(packet: &[u8]) -> Result<Self, Unplayed> {
        let [version, channels, skip_low, skip_high, ..] = read::<8>(packet, 8)?;
        let [gain_low, gain_high, family] = read::<3>(packet, 16)?;
        if version >> 4 != 0 || family != 0 || channels > 2 {
            return Err(Unplayed::Unsupported {
                version,
                family,
                channels,
            });
        }
        if channels == 0 {
            return Err(malformed("its head names no channel"));
        }
        let gain = f32::from(i16::from_le_bytes([gain_low, gain_high]));
        Ok(Self {
            channels,
            pre_skip: u64::from(u16::from_le_bytes([skip_low, skip_high])),
            // Q7.8 decibels, as an amplitude.
            gain: 10f32.powf(gain / (20.0 * 256.0)),
        })
    }
}

/// The `N` bytes of `bytes` from `at`.
fn read<const N: usize>(bytes: &[u8], at: usize) -> Result<[u8; N], Unplayed> {
    bytes
        .get(at..at.saturating_add(N))
        .and_then(|read| <[u8; N]>::try_from(read).ok())
        .ok_or_else(|| malformed("a header is cut short"))
}

/// The samples, a channel, an Opus packet decodes to, by its table of contents (RFC 6716 section
/// 3.1).
fn packet_samples(packet: &[u8]) -> Result<u64, Unplayed> {
    let Some(&toc) = packet.first() else {
        return Err(malformed("a packet is empty"));
    };
    let config = toc >> 3;
    let frame: u64 = match (config, config & 3) {
        (0..=11, 0) => 480,
        (0..=11, 1) => 960,
        (0..=11, 2) => 1_920,
        (0..=11, _) => 2_880,
        (12..=15, _) if config & 1 == 0 => 480,
        (12..=15, _) => 960,
        (_, size) => 120 << size,
    };
    let frames = match toc & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => match packet.get(1) {
            Some(count) if count & 0x3F > 0 => u64::from(count & 0x3F),
            _ => return Err(malformed("a packet's frame count is missing or nought")),
        },
    };
    let samples = frame * frames;
    if samples > MOST_PACKET_SAMPLES as u64 {
        return Err(malformed("a packet holds more than 120 ms"));
    }
    Ok(samples)
}

/// An Ogg page's header, and where its lacing and body lie.
#[derive(Debug, Clone, Copy)]
struct Page {
    flags: u8,
    granule: i64,
    serial: u32,
    sequence: u32,
    lacing: usize,
    segments: usize,
    end: usize,
}

/// The page that begins at `at`, its checksum held to (RFC 3533 section 6).
fn page_at(bytes: &[u8], at: usize) -> Result<Page, Unplayed> {
    let header = read::<27>(bytes, at)?;
    let [b'O', b'g', b'g', b'S', version, flags, ..] = header else {
        return Err(malformed("a page does not begin as a page"));
    };
    if version != 0 {
        return Err(malformed("a page is of a later version"));
    }
    let field = |from: usize| read::<4>(&header, from).map(u32::from_le_bytes);
    let granule = i64::from_le_bytes(read::<8>(&header, 6)?);
    let serial = field(14)?;
    let sequence = field(18)?;
    let checksum = field(22)?;
    let [.., segments] = header;
    let lacing = at + 27;
    let body = lacing + usize::from(segments);
    let laced = bytes
        .get(lacing..body)
        .ok_or_else(|| malformed("a page is cut short"))?;
    let end = body + laced.iter().map(|&lace| usize::from(lace)).sum::<usize>();
    let whole = bytes
        .get(at..end)
        .ok_or_else(|| malformed("a page is cut short"))?;
    let sum = crc(
        crc(crc(0, whole.get(..22).unwrap_or_default()), &[0; 4]),
        whole.get(26..).unwrap_or_default(),
    );
    if sum != checksum {
        return Err(malformed("a page's checksum does not match it"));
    }
    Ok(Page {
        flags,
        granule,
        serial,
        sequence,
        lacing,
        segments: usize::from(segments),
        end,
    })
}

/// Ogg's checksum, CRC-32 by the polynomial 0x04C11DB7 from nought, unreflected, of `bytes`
/// after `sum`.
fn crc(sum: u32, bytes: &[u8]) -> u32 {
    bytes.iter().fold(sum, |sum, &byte| {
        let index = usize::from(u8::try_from(sum >> 24).unwrap_or_default() ^ byte);
        (sum << 8) ^ CRC_TABLE.get(index).copied().unwrap_or_default()
    })
}

static CRC_TABLE: LazyLock<[u32; 256]> = LazyLock::new(|| {
    array::from_fn(|index| {
        (0..8).fold(
            u32::try_from(index).unwrap_or_default() << 24,
            |value, _| {
                if value & 0x8000_0000 == 0 {
                    value << 1
                } else {
                    (value << 1) ^ 0x04C1_1DB7
                }
            },
        )
    })
});

/// How much of a packet is held.
#[derive(Debug, Clone, Copy)]
enum Keep {
    /// The whole packet, refused where it is longer than [`MOST_PACKET_BYTES`].
    Whole,
    /// Its first bytes, however long it is.
    Start(usize),
}

/// A packet read whole.
#[derive(Debug, Clone, Copy)]
struct Completed {
    /// The page it ends, where it is the last packet that ends on its page.
    page: Option<PageEnd>,
}

#[derive(Debug, Clone, Copy)]
struct PageEnd {
    granule: i64,
    last: bool,
}

/// The way through one logical stream's pages, packet by packet.
#[derive(Debug)]
struct Walk {
    serial: u32,
    /// Where the next page begins.
    at: usize,
    page: Option<Page>,
    /// The next segment of `page` to read, and where its bytes begin.
    segment: usize,
    data: usize,
    sequence: Option<u32>,
    ended: bool,
}

impl Walk {
    fn new(serial: u32) -> Self {
        Self {
            serial,
            at: 0,
            page: None,
            segment: 0,
            data: 0,
            sequence: None,
            ended: false,
        }
    }

    /// Reads the next packet of the stream into `into`, as much of it as `keep` asks; `None` at
    /// the stream's end.
    fn next_into(
        &mut self,
        bytes: &[u8],
        into: &mut Vec<u8>,
        keep: Keep,
    ) -> Result<Option<Completed>, Unplayed> {
        into.clear();
        let mut begun = false;
        loop {
            let page = match self.page {
                Some(page) if self.segment < page.segments => page,
                _ => {
                    let Some(page) = self.next_page(bytes)? else {
                        if begun {
                            return Err(malformed("its last packet is cut short"));
                        }
                        return Ok(None);
                    };
                    if (page.flags & CONTINUED != 0) != begun {
                        return Err(malformed(
                            "a page's continued flag does not match the packet before it",
                        ));
                    }
                    page
                }
            };
            let lace = bytes
                .get(page.lacing + self.segment)
                .map(|&lace| usize::from(lace))
                .ok_or_else(|| malformed("a page is cut short"))?;
            let segment = bytes
                .get(self.data..self.data + lace)
                .ok_or_else(|| malformed("a page is cut short"))?;
            let room = match keep {
                Keep::Whole => {
                    if into.len() + lace > MOST_PACKET_BYTES {
                        return Err(malformed("a packet is longer than any Opus packet"));
                    }
                    lace
                }
                Keep::Start(most) => most.saturating_sub(into.len()).min(lace),
            };
            into.extend_from_slice(segment.get(..room).unwrap_or_default());
            self.segment += 1;
            self.data += lace;
            begun = true;
            if lace < 255 {
                let later = bytes
                    .get(page.lacing + self.segment..page.lacing + page.segments)
                    .unwrap_or_default();
                let ends_page = later.iter().all(|&lace| lace == 255);
                return Ok(Some(Completed {
                    page: ends_page.then_some(PageEnd {
                        granule: page.granule,
                        last: page.flags & LAST != 0,
                    }),
                }));
            }
        }
    }

    /// The stream's next page, passing over other streams' pages; `None` after its last page or
    /// at the bytes' end.
    fn next_page(&mut self, bytes: &[u8]) -> Result<Option<Page>, Unplayed> {
        loop {
            if self.ended || self.at >= bytes.len() {
                return Ok(None);
            }
            let page = page_at(bytes, self.at)?;
            self.at = page.end;
            if page.serial != self.serial {
                continue;
            }
            if self
                .sequence
                .is_some_and(|sequence| page.sequence != sequence.wrapping_add(1))
            {
                return Err(malformed("a page of the stream is missing"));
            }
            if self.sequence.is_some() && page.flags & FIRST != 0 {
                return Err(malformed("a page after the first says it is the first"));
            }
            self.sequence = Some(page.sequence);
            self.ended = page.flags & LAST != 0;
            self.page = Some(page);
            self.segment = 0;
            self.data = page.lacing + page.segments;
            return Ok(Some(page));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::time::Duration;

    use rusty_opus::{Application, OpusEncoder};

    use super::{Speed, Unplayed, Voice, crc};

    const SERIAL: u32 = 0x5EED;

    /// `count` packets of 20 ms of a tone, encoded for `channels`.
    pub(crate) fn packets(channels: usize, count: usize) -> Vec<Vec<u8>> {
        let mut encoder = OpusEncoder::new(48_000, channels, Application::Voip).unwrap();
        (0..count)
            .map(|packet| {
                let input: Vec<f32> = (0..960 * channels)
                    .map(|index| {
                        // A whole second holds whole cycles of the tone, so a second's place is enough.
                        let at = f32::from(
                            u16::try_from((packet * 960 + index / channels) % 48_000).unwrap(),
                        ) / 48_000.0;
                        0.5 * (at * 440.0 * std::f32::consts::TAU).sin()
                    })
                    .collect();
                let mut output = vec![0; 4_000];
                let written = encoder.encode(&input, 960, &mut output).unwrap();
                output.truncate(written);
                output
            })
            .collect()
    }

    pub(crate) fn head(channels: u8, pre_skip: u16, gain: i16, family: u8) -> Vec<u8> {
        let mut head = b"OpusHead".to_vec();
        head.push(1);
        head.push(channels);
        head.extend(pre_skip.to_le_bytes());
        head.extend(48_000_u32.to_le_bytes());
        head.extend(gain.to_le_bytes());
        head.push(family);
        if family != 0 {
            head.extend([1, 0]);
            head.extend(0..channels);
        }
        head
    }

    /// An Ogg stream's pages, written as Ogg writes them.
    struct Writer {
        bytes: Vec<u8>,
        serial: u32,
        sequence: u32,
    }

    impl Writer {
        fn new(serial: u32) -> Self {
            Self {
                bytes: Vec::new(),
                serial,
                sequence: 0,
            }
        }

        /// A page holding `packets`, the first of them continued from the page before where
        /// `continued`, the last not ended on this page where `open`.
        fn page(&mut self, flags: u8, granule: i64, packets: &[&[u8]], open: bool) {
            let mut lacing = Vec::new();
            for (index, packet) in packets.iter().enumerate() {
                lacing.extend(std::iter::repeat_n(255, packet.len() / 255));
                if !(open && index == packets.len() - 1) {
                    lacing.push(u8::try_from(packet.len() % 255).unwrap());
                }
            }
            let start = self.bytes.len();
            self.bytes.extend(b"OggS");
            self.bytes.push(0);
            self.bytes.push(flags);
            self.bytes.extend(granule.to_le_bytes());
            self.bytes.extend(self.serial.to_le_bytes());
            self.bytes.extend(self.sequence.to_le_bytes());
            self.bytes.extend([0; 4]);
            self.bytes.push(u8::try_from(lacing.len()).unwrap());
            self.bytes.extend(lacing);
            for packet in packets {
                self.bytes.extend(*packet);
            }
            let sum = crc(0, &self.bytes[start..]);
            self.bytes[start + 22..start + 26].copy_from_slice(&sum.to_le_bytes());
            self.sequence += 1;
        }
    }

    /// A note of `sound`'s packets, `per_page` to a page, the last page's granule position
    /// `end` where given.
    pub(crate) fn note(
        head: &[u8],
        sound: &[Vec<u8>],
        per_page: usize,
        end: Option<u64>,
    ) -> Vec<u8> {
        let mut writer = Writer::new(SERIAL);
        writer.page(0x02, 0, &[head], false);
        writer.page(0, 0, &[b"OpusTags\0\0\0\0\0\0\0\0"], false);
        let pages: Vec<&[Vec<u8>]> = sound.chunks(per_page).collect();
        let mut granule = 0;
        for (index, page) in pages.iter().enumerate() {
            granule += 960 * page.len() as u64;
            let last = index == pages.len() - 1;
            let written = if last {
                end.unwrap_or(granule)
            } else {
                granule
            };
            let page: Vec<&[u8]> = page.iter().map(Vec::as_slice).collect();
            writer.page(
                if last { 0x04 } else { 0 },
                i64::try_from(written).unwrap(),
                &page,
                false,
            );
        }
        writer.bytes
    }

    /// Every sample `voice` gives from `from`, filled 1,000 values at a time.
    fn played(voice: &Voice<&[u8]>, from: Duration) -> Vec<f32> {
        let mut samples = voice.samples(from).unwrap();
        let mut buffer = [0.0; 1_000];
        let mut all = Vec::new();
        loop {
            let filled = samples.fill(&mut buffer).unwrap();
            if filled == 0 {
                return all;
            }
            all.extend_from_slice(&buffer[..filled * usize::from(voice.channels())]);
        }
    }

    fn malformed(bytes: &[u8]) -> bool {
        matches!(Voice::read(bytes), Err(Unplayed::Malformed { .. }))
    }

    #[test]
    fn oggs_checksum_is_crc_32_from_nought_unreflected() {
        // CRC-32/CKSUM's check value, 0x765E7680, without its final inversion.
        assert_eq!(crc(0, b"123456789"), 0x89A1_897F);
    }

    #[test]
    fn bytes_that_are_not_ogg_opus_are_unknown() {
        assert_eq!(Voice::read(&b"GIF89a"[..]).unwrap_err(), Unplayed::Unknown);
        let vorbis = note(
            b"\x01vorbis\0\0\0\0\x01\x44\xac\0\0",
            &packets(1, 2),
            10,
            None,
        );
        assert_eq!(
            Voice::read(vorbis.as_slice()).unwrap_err(),
            Unplayed::Unknown
        );
    }

    #[test]
    fn a_note_lasts_its_last_granule_position_less_its_pre_skip() {
        let sound = packets(1, 50);
        let bytes = note(&head(1, 312, 0, 0), &sound, 10, Some(47_000));
        let voice = Voice::read(bytes.as_slice()).unwrap();
        assert_eq!(voice.channels(), 1);
        assert_eq!(
            voice.length(),
            Duration::from_nanos((47_000 - 312) * 1_000_000_000 / 48_000)
        );
        assert_eq!(played(&voice, Duration::ZERO).len(), 47_000 - 312);
    }

    #[test]
    fn a_stereo_note_gives_each_sample_both_channels() {
        let bytes = note(&head(2, 312, 0, 0), &packets(2, 10), 4, None);
        let voice = Voice::read(bytes.as_slice()).unwrap();
        assert_eq!(voice.channels(), 2);
        assert_eq!(played(&voice, Duration::ZERO).len(), 2 * (9_600 - 312));
    }

    #[test]
    fn the_pre_skip_is_not_played() {
        let sound = packets(1, 10);
        let none = note(&head(1, 0, 0, 0), &sound, 10, None);
        let skipped = note(&head(1, 312, 0, 0), &sound, 10, None);
        let all = played(&Voice::read(none.as_slice()).unwrap(), Duration::ZERO);
        let after = played(&Voice::read(skipped.as_slice()).unwrap(), Duration::ZERO);
        assert_eq!(after.as_slice(), &all[312..]);
    }

    #[test]
    fn the_heads_output_gain_is_applied() {
        let sound = packets(1, 10);
        let level = |gain| {
            let bytes = note(&head(1, 0, gain, 0), &sound, 10, None);
            let played = played(&Voice::read(bytes.as_slice()).unwrap(), Duration::ZERO);
            played.iter().map(|value| value * value).sum::<f32>().sqrt()
        };
        // Minus 6 dB in Q7.8.
        let ratio = level(-1_536) / level(0);
        assert!((ratio - 0.501).abs() < 0.001, "{ratio}");
    }

    #[test]
    fn a_note_played_from_a_position_gives_nothing_before_it() {
        let bytes = note(&head(1, 312, 0, 0), &packets(1, 50), 10, None);
        let voice = Voice::read(bytes.as_slice()).unwrap();
        let from = voice.samples(Duration::from_millis(500)).unwrap();
        assert_eq!(from.position(), Duration::from_millis(500));
        let whole = played(&voice, Duration::ZERO);
        let later = played(&voice, Duration::from_millis(500));
        assert_eq!(later.len(), whole.len() - 24_000);
    }

    #[test]
    fn a_note_played_from_a_position_is_decoded_from_before_it_so_it_sounds_as_played_through() {
        let bytes = note(&head(1, 312, 0, 0), &packets(1, 50), 10, None);
        let voice = Voice::read(bytes.as_slice()).unwrap();
        let whole = played(&voice, Duration::ZERO);
        let later = played(&voice, Duration::from_millis(500));
        // Its first 20 ms, where a decoder begun at the position has not yet settled.
        let through = &whole[24_000..24_960];
        let error = later
            .iter()
            .zip(through)
            .map(|(later, whole)| (later - whole).powi(2))
            .sum::<f32>()
            .sqrt();
        let level = through
            .iter()
            .map(|value| value.powi(2))
            .sum::<f32>()
            .sqrt();
        assert!(error < level / 4.0, "{error} against {level}");
    }

    #[test]
    fn a_note_played_from_past_its_end_gives_nothing() {
        let bytes = note(&head(1, 312, 0, 0), &packets(1, 10), 10, None);
        let voice = Voice::read(bytes.as_slice()).unwrap();
        assert_eq!(played(&voice, Duration::from_secs(60)), Vec::<f32>::new());
    }

    #[test]
    fn a_page_whose_checksum_does_not_match_it_is_malformed() {
        let mut bytes = note(&head(1, 312, 0, 0), &packets(1, 30), 10, None);
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        assert!(malformed(&bytes));
    }

    #[test]
    fn a_missing_page_is_malformed() {
        let sound = packets(1, 30);
        let whole = note(&head(1, 312, 0, 0), &sound, 10, None);
        let mut writer = Writer::new(SERIAL);
        writer.page(0x02, 0, &[&head(1, 312, 0, 0)], false);
        writer.page(0, 0, &[b"OpusTags\0\0\0\0\0\0\0\0"], false);
        let first: Vec<&[u8]> = sound[..10].iter().map(Vec::as_slice).collect();
        writer.page(0, 9_600, &first, false);
        // A page passed over in the count, its sound gone, the next page's granule position
        // ending the sound that is there, so that the count alone tells of it.
        writer.sequence += 1;
        let last: Vec<&[u8]> = sound[20..].iter().map(Vec::as_slice).collect();
        writer.page(0x04, 19_200, &last, false);
        assert!(Voice::read(whole.as_slice()).is_ok());
        assert!(malformed(&writer.bytes));
    }

    #[test]
    fn a_page_cut_short_is_malformed() {
        let bytes = note(&head(1, 312, 0, 0), &packets(1, 30), 10, None);
        assert!(malformed(&bytes[..bytes.len() - 10]));
    }

    #[test]
    fn a_granule_position_that_is_not_its_packets_end_is_malformed() {
        let sound = packets(1, 20);
        let mut writer = Writer::new(SERIAL);
        writer.page(0x02, 0, &[&head(1, 312, 0, 0)], false);
        writer.page(0, 0, &[b"OpusTags\0\0\0\0\0\0\0\0"], false);
        let first: Vec<&[u8]> = sound[..10].iter().map(Vec::as_slice).collect();
        writer.page(0, 9_600, &first, false);
        let second: Vec<&[u8]> = sound[10..].iter().map(Vec::as_slice).collect();
        writer.page(0, 19_000, &second, false);
        assert!(malformed(&writer.bytes));
    }

    #[test]
    fn a_last_page_ending_before_the_page_before_it_is_malformed() {
        let sound = packets(1, 20);
        let mut writer = Writer::new(SERIAL);
        writer.page(0x02, 0, &[&head(1, 312, 0, 0)], false);
        writer.page(0, 0, &[b"OpusTags\0\0\0\0\0\0\0\0"], false);
        let first: Vec<&[u8]> = sound[..10].iter().map(Vec::as_slice).collect();
        writer.page(0, 9_600, &first, false);
        let second: Vec<&[u8]> = sound[10..].iter().map(Vec::as_slice).collect();
        writer.page(0x04, 9_000, &second, false);
        assert!(malformed(&writer.bytes));
    }

    #[test]
    fn a_head_mapping_more_than_two_channels_is_unsupported() {
        let bytes = note(&head(3, 312, 0, 1), &packets(1, 2), 10, None);
        assert_eq!(
            Voice::read(bytes.as_slice()).unwrap_err(),
            Unplayed::Unsupported {
                version: 1,
                family: 1,
                channels: 3
            }
        );
    }

    #[test]
    fn a_packet_longer_than_any_opus_packet_is_refused_and_one_as_long_is_read() {
        for (length, refused) in [(65_536, false), (65_537, true)] {
            let mut sound = packets(1, 2);
            sound[1].resize(length, 0);
            let mut writer = Writer::new(SERIAL);
            writer.page(0x02, 0, &[&head(1, 312, 0, 0)], false);
            writer.page(0, 0, &[b"OpusTags\0\0\0\0\0\0\0\0"], false);
            // A page's body is at most 255 segments, so the long packet runs over to the next.
            let (start, rest) = sound[1].split_at(255 * 250);
            writer.page(0, 960, &[&sound[0], start], true);
            writer.page(0x01 | 0x04, 1_920, &[rest], false);
            assert_eq!(malformed(&writer.bytes), refused, "{length}");
        }
    }

    #[test]
    fn a_long_comment_is_passed_over_unheld() {
        let mut writer = Writer::new(SERIAL);
        writer.page(0x02, 0, &[&head(1, 312, 0, 0)], false);
        let mut comment = b"OpusTags".to_vec();
        comment.resize(200_000, 0);
        for (index, part) in comment.chunks(255 * 200).enumerate() {
            let continued = u8::from(index > 0);
            let open = (index + 1) * 255 * 200 < comment.len();
            writer.page(continued, if open { -1 } else { 0 }, &[part], open);
        }
        let sound = packets(1, 10);
        let page: Vec<&[u8]> = sound.iter().map(Vec::as_slice).collect();
        writer.page(0x04, 9_600, &page, false);
        assert_eq!(
            Voice::read(writer.bytes.as_slice()).unwrap().length(),
            Duration::from_micros(193_500)
        );
    }

    #[test]
    fn a_packet_of_more_than_120_ms_is_malformed() {
        let mut sound = packets(1, 2);
        // Code 3, thirteen frames of 10 ms of SILK narrowband.
        sound[1] = vec![0x03, 13, 0, 0];
        assert!(malformed(&note(&head(1, 312, 0, 0), &sound, 10, None)));
    }

    #[test]
    fn pages_of_another_stream_are_passed_over() {
        let sound = packets(1, 20);
        let mut writer = Writer::new(SERIAL);
        let mut other = Writer::new(SERIAL + 1);
        writer.page(0x02, 0, &[&head(1, 312, 0, 0)], false);
        writer.page(0, 0, &[b"OpusTags\0\0\0\0\0\0\0\0"], false);
        other.page(0x02, 0, &[b"\x80theora"], false);
        let first: Vec<&[u8]> = sound[..10].iter().map(Vec::as_slice).collect();
        writer.page(0, 9_600, &first, false);
        writer.bytes.extend(&other.bytes);
        let second: Vec<&[u8]> = sound[10..].iter().map(Vec::as_slice).collect();
        writer.page(0x04, 19_200, &second, false);
        let voice = Voice::read(writer.bytes.as_slice()).unwrap();
        assert_eq!(played(&voice, Duration::ZERO).len(), 19_200 - 312);
    }

    #[test]
    fn a_packet_the_decoder_refuses_ends_the_samples_after_those_before_it() {
        let mut sound = packets(1, 10);
        // Code 2 whose first frame is longer than the packet.
        sound[5] = vec![(1 << 3) | 2, 200, 1, 2];
        let bytes = note(&head(1, 0, 0, 0), &sound, 10, None);
        let voice = Voice::read(bytes.as_slice()).unwrap();
        let mut samples = voice.samples(Duration::ZERO).unwrap();
        let mut buffer = [0.0; 960];
        let mut given = 0;
        let refused = loop {
            match samples.fill(&mut buffer) {
                Ok(filled) => given += filled,
                Err(refused) => break refused,
            }
        };
        assert!(matches!(refused, Unplayed::Malformed { .. }), "{refused:?}");
        assert_eq!(given, 5 * 960);
        assert_eq!(samples.fill(&mut buffer), Ok(0));
    }

    /// Every sample of a two-second tone's note, from its start, at `speed`.
    fn faster(speed: Speed) -> (Voice<Vec<u8>>, Vec<f32>) {
        let voice = Voice::read(note(&head(1, 312, 0, 0), &packets(1, 100), 10, None)).unwrap();
        let mut samples = voice.samples(Duration::ZERO).unwrap();
        samples.set_speed(speed);
        let mut buffer = [0.0; 1_000];
        let mut all = Vec::new();
        loop {
            let filled = samples.fill(&mut buffer).unwrap();
            if filled == 0 {
                return (voice, all);
            }
            all.extend_from_slice(&buffer[..filled]);
        }
    }

    /// The tone's pitch in `sound`, by its rising crossings of nought, over its middle second's
    /// worth of samples or what there is.
    fn pitch(sound: &[f32]) -> f32 {
        let middle = &sound[sound.len() / 4..sound.len() * 3 / 4];
        let rising = middle
            .windows(2)
            .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0)
            .count();
        f32::from(u16::try_from(rising).unwrap()) * 48_000.0
            / f32::from(u16::try_from(middle.len()).unwrap())
    }

    fn level(sound: &[f32]) -> f32 {
        let middle = &sound[sound.len() / 4..sound.len() * 3 / 4];
        (middle.iter().map(|value| value * value).sum::<f32>()
            / f32::from(u16::try_from(middle.len()).unwrap()))
        .sqrt()
    }

    #[test]
    fn a_speed_press_goes_from_once_to_half_again_to_twice_and_back() {
        assert_eq!(Speed::default(), Speed::Once);
        assert_eq!(Speed::Once.next(), Speed::HalfAgain);
        assert_eq!(Speed::HalfAgain.next(), Speed::Twice);
        assert_eq!(Speed::Twice.next(), Speed::Once);
    }

    #[test]
    fn a_note_played_faster_lasts_its_length_over_its_speed() {
        let (_, once) = faster(Speed::Once);
        for speed in [Speed::HalfAgain, Speed::Twice] {
            let (_, played) = faster(speed);
            let expected = f64::from(u32::try_from(once.len()).unwrap()) / speed.rate();
            let given = f64::from(u32::try_from(played.len()).unwrap());
            assert!(
                (given - expected).abs() <= 960.0,
                "{speed:?}: {given} against {expected}"
            );
        }
    }

    #[test]
    fn a_note_played_faster_keeps_its_pitch_and_its_level() {
        let (_, once) = faster(Speed::Once);
        for speed in [Speed::HalfAgain, Speed::Twice] {
            let (_, played) = faster(speed);
            let (heard, as_recorded) = (pitch(&played), pitch(&once));
            assert!(
                (heard / as_recorded - 1.0).abs() < 0.03,
                "{speed:?}: {heard} against {as_recorded} Hz"
            );
            let ratio = level(&played) / level(&once);
            assert!((0.84..1.19).contains(&ratio), "{speed:?}: level {ratio}");
        }
    }

    #[test]
    fn a_note_played_faster_stands_where_its_speed_has_brought_it() {
        let voice = Voice::read(note(&head(1, 312, 0, 0), &packets(1, 100), 10, None)).unwrap();
        let mut samples = voice.samples(Duration::ZERO).unwrap();
        let mut buffer = vec![0.0; 12_000];
        assert_eq!(samples.fill(&mut buffer), Ok(12_000));
        assert_eq!(samples.position(), Duration::from_millis(250));
        samples.set_speed(Speed::Twice);
        assert_eq!(samples.position(), Duration::from_millis(250));
        assert_eq!(samples.fill(&mut buffer), Ok(12_000));
        assert_eq!(samples.position(), Duration::from_millis(750));
        // The rest of the note, from where the change of speed found it, at twice the speed.
        let mut rest = 12_000;
        loop {
            match samples.fill(&mut buffer) {
                Ok(0) => break,
                Ok(filled) => rest += filled,
                Err(refused) => panic!("{refused}"),
            }
        }
        let remaining = (96_000 - 312 - 12_000) / 2;
        assert!(
            rest.abs_diff(remaining) <= 960,
            "{rest} against {remaining}"
        );
    }
}
