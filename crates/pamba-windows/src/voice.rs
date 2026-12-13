//! A voice note played where it was sent: one press to play and pause, its place in the note on a
//! slider, how far it has played of how long it is, and a press for its speed.
//!
//! One note plays at a time in a window: starting one pauses the one playing. A note stops as its
//! row goes, with the pane that held it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use pamba::{Speed, Unheard, Unplayed, Voice};
use windows_reactor::{
    Border, Button, Callback, Component, ComponentContext, FocusEventInfo, Orientation, Slider,
    StackPanel, Symbol, SymbolIcon, TextBlock, VerticalAlignment, View, ViewContext,
};

use crate::audio::{Heard, Playing};
use crate::window_thread::WindowThread;

/// How far one arrow key moves the note, in seconds, and how far Page Up and Page Down do.
const STEP: f64 = 5.0;
const PAGE: f64 = 15.0;

/// How close the slider's value comes to where the sound stands before a change of it is taken as
/// her own move rather than the note's playing.
const HER_MOVE: f64 = 0.25;

thread_local! {
    /// The number of the next note's tag.
    static NEXT: Cell<u64> = const { Cell::new(0) };
    /// What each playing note's sound tells is delivered to, by its number, on the window's
    /// thread.
    static HEARING: RefCell<HashMap<u64, Callback<Heard>>> = RefCell::new(HashMap::new());
    /// The note that plays, by its number, with what pauses it.
    static NOW: RefCell<Option<(u64, Callback<()>)>> = const { RefCell::new(None) };
}

fn next() -> u64 {
    let number = NEXT.get();
    NEXT.set(number.wrapping_add(1));
    number
}

/// The words a note is told in, each the program's own.
#[derive(Clone)]
struct Words(Rc<dyn Fn(Duration) -> String>);

impl PartialEq for Words {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A voice note whose bytes came from outside, played in its row: named for a screen reader by
/// `name`, given how long the note is, such as "Voice note, 0:42".
///
/// The note is read whole before it is offered, so its length shows before it plays; a note that
/// cannot be read shows its name alone, and the program hears why through
/// [`on_unplayed`](VoiceNote::on_unplayed).
#[must_use]
pub fn voice_note(bytes: Arc<[u8]>, name: impl Fn(Duration) -> String + 'static) -> VoiceNote {
    VoiceNote {
        given: Given {
            bytes: Bytes(bytes),
            name: Words(Rc::new(name)),
            place: Words(Rc::new(clock)),
            played: Rc::from(""),
            play: Rc::from("Play"),
            pause: Rc::from("Pause"),
            speed: Speed::Once,
            speed_words: SpeedWords(Rc::new(|speed: Speed| format!("{}x", speed.rate()))),
            speed_chosen: None,
            unplayed: None,
            unheard: None,
        },
    }
}

/// A voice note in its row, as [`voice_note`] makes it.
pub struct VoiceNote {
    given: Given,
}

impl VoiceNote {
    /// The words a screen reader says of where the note stands, on the keyboard's coming to it and
    /// on each move of hers; never while it plays.
    #[must_use]
    pub fn place_words(mut self, words: impl Fn(Duration) -> String + 'static) -> Self {
        self.given.place = Words(Rc::new(words));
        self
    }

    /// The words a screen reader says as the note plays to its end, such as "Played".
    #[must_use]
    pub fn played_words(mut self, words: impl Into<Rc<str>>) -> Self {
        self.given.played = words.into();
        self
    }

    /// The names of the press that plays and pauses, while it would play and while it would pause.
    #[must_use]
    pub fn press_words(mut self, play: impl Into<Rc<str>>, pause: impl Into<Rc<str>>) -> Self {
        self.given.play = play.into();
        self.given.pause = pause.into();
        self
    }

    /// The speed the note plays at, one setting she keeps across notes; `chosen` hears the speed
    /// her press on the speed press moves it to, and `words` names each speed on that press.
    #[must_use]
    pub fn speed(
        mut self,
        speed: Speed,
        chosen: Callback<Speed>,
        words: impl Fn(Speed) -> String + 'static,
    ) -> Self {
        self.given.speed = speed;
        self.given.speed_chosen = Some(chosen);
        self.given.speed_words = SpeedWords(Rc::new(words));
        self
    }

    /// What the program hears where the note cannot be read or a part of it cannot be played.
    #[must_use]
    pub fn on_unplayed(mut self, unplayed: Callback<Unplayed>) -> Self {
        self.given.unplayed = Some(unplayed);
        self
    }

    /// What the program hears where the note was read but not heard, such as with no output
    /// connected. The row says and shows nothing of its own: the program shows its words, and the
    /// press stays as it was, so that a press once an output is connected plays.
    #[must_use]
    pub fn on_unheard(mut self, unheard: Callback<Unheard>) -> Self {
        self.given.unheard = Some(unheard);
        self
    }
}

impl fmt::Debug for VoiceNote {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("VoiceNote").finish_non_exhaustive()
    }
}

impl From<VoiceNote> for View {
    fn from(note: VoiceNote) -> Self {
        Self::component::<Row>(note.given)
    }
}

/// A note's bytes, one told from another by the bytes held.
#[derive(Clone)]
struct Bytes(Arc<[u8]>);

impl PartialEq for Bytes {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone)]
struct SpeedWords(Rc<dyn Fn(Speed) -> String>);

impl PartialEq for SpeedWords {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, PartialEq)]
struct Given {
    bytes: Bytes,
    name: Words,
    place: Words,
    played: Rc<str>,
    play: Rc<str>,
    pause: Rc<str>,
    speed: Speed,
    speed_words: SpeedWords,
    speed_chosen: Option<Callback<Speed>>,
    unplayed: Option<Callback<Unplayed>>,
    unheard: Option<Callback<Unheard>>,
}

/// `at` as minutes and seconds, as a clock shows a length.
fn clock(at: Duration) -> String {
    let seconds = at.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// What the row is told.
enum Told {
    Press,
    Heard(Heard),
    Moved(f64),
    Focused,
    Others,
    Speed,
}

/// The note in its row as drawn.
struct Row {
    number: u64,
    voice: Result<Voice<Arc<[u8]>>, Unplayed>,
    playing: Option<Playing>,
    paused: bool,
    /// Where the sound stands.
    at: Duration,
    speed: Speed,
}

impl Row {
    fn length(&self) -> Duration {
        self.voice.as_ref().map_or(Duration::ZERO, Voice::length)
    }

    /// Starts the sound at `self.at`, pausing whatever note plays, and hears it on this thread.
    fn start(&mut self, context: &ComponentContext<'_, Self>) {
        let Ok(voice) = &self.voice else {
            return;
        };
        let Ok(mut samples) = voice.samples(self.at) else {
            return;
        };
        samples.set_speed(self.speed);
        let number = self.number;
        let paused = context.callback(|()| Told::Others);
        let others = NOW.with_borrow_mut(|now| now.replace((number, paused)));
        if let Some((other, pause)) = others
            && other != number
        {
            pause.call(());
        }
        HEARING.with_borrow_mut(|hearing| {
            hearing.insert(number, context.callback(Told::Heard));
        });
        let window = WindowThread::current();
        self.playing = Some(Playing::start(samples, voice.channels(), move |heard| {
            let _ = window.run(move |_| {
                let told = HEARING.with_borrow(|hearing| hearing.get(&number).cloned());
                if let Some(told) = told {
                    told.call(heard);
                }
            });
        }));
        self.paused = false;
    }

    /// Goes on from `self.at` at `self.speed`, where the sound plays or stands paused.
    fn again(&self) {
        if let (Some(playing), Ok(voice)) = (&self.playing, &self.voice)
            && let Ok(mut samples) = voice.samples(self.at)
        {
            samples.set_speed(self.speed);
            playing.from(samples);
        }
    }

    fn stop(&mut self) {
        self.playing = None;
        self.paused = false;
        let number = self.number;
        HEARING.with_borrow_mut(|hearing| hearing.remove(&number));
        NOW.with_borrow_mut(|now| {
            if now.as_ref().is_some_and(|(playing, _)| *playing == number) {
                *now = None;
            }
        });
    }
}

impl Drop for Row {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Component for Row {
    type Input = Given;
    type Message = Told;

    fn create(input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        Self {
            number: next(),
            voice: Voice::read(Arc::clone(&input.bytes.0)),
            playing: None,
            paused: false,
            at: Duration::ZERO,
            speed: input.speed,
        }
    }

    fn input_changed(&mut self, input: &Self::Input, _context: &ComponentContext<'_, Self>) {
        if input.speed != self.speed {
            self.speed = input.speed;
            self.again();
        }
    }

    fn update(&mut self, message: Self::Message, context: &ComponentContext<'_, Self>) {
        match message {
            Told::Press => match (&self.playing, self.paused) {
                (None, _) => self.start(context),
                (Some(playing), false) => {
                    playing.pause();
                    self.paused = true;
                }
                (Some(playing), true) => {
                    playing.resume();
                    self.paused = false;
                    let number = self.number;
                    let paused = context.callback(|()| Told::Others);
                    let others = NOW.with_borrow_mut(|now| now.replace((number, paused)));
                    if let Some((other, pause)) = others
                        && other != number
                    {
                        pause.call(());
                    }
                }
            },
            Told::Others => {
                if let Some(playing) = &self.playing {
                    playing.pause();
                    self.paused = true;
                }
            }
            Told::Heard(Heard::At(at)) => self.at = at,
            Told::Heard(Heard::Ended) => {
                self.stop();
                self.at = Duration::ZERO;
                if !context.input().played.is_empty() {
                    crate::announce(&context.input().played);
                }
            }
            Told::Heard(Heard::Refused(unplayed)) => {
                self.stop();
                if let Some(told) = &context.input().unplayed {
                    told.call(unplayed);
                }
            }
            Told::Heard(Heard::NoOutput(words)) => {
                self.stop();
                if let Some(told) = &context.input().unheard {
                    told.call(Unheard::NoOutput { words });
                }
            }
            Told::Moved(seconds) => {
                if (seconds - self.at.as_secs_f64()).abs() < HER_MOVE {
                    return;
                }
                self.at = Duration::from_secs_f64(seconds.clamp(0.0, self.length().as_secs_f64()));
                self.again();
                crate::announce(&(context.input().place.0)(self.at));
            }
            Told::Focused => crate::announce(&(context.input().place.0)(self.at)),
            Told::Speed => {
                if let Some(chosen) = &context.input().speed_chosen {
                    chosen.call(self.speed.next());
                }
            }
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        if let (Err(unplayed), Some(told)) = (&self.voice, input.unplayed.clone()) {
            let unplayed = unplayed.clone();
            context.use_effect("pamba-windows: a voice note unread", (), move || {
                told.call(unplayed);
                None
            });
        }
        let length = self.length();
        let name = (input.name.0)(length);
        let Ok(_) = &self.voice else {
            return TextBlock::new().text(&*name).into();
        };
        let playing = self.playing.is_some() && !self.paused;
        let press_words = if playing { &input.pause } else { &input.play };
        let press = Button::new()
            .content(SymbolIcon::new().symbol(if playing { Symbol::Pause } else { Symbol::Play }))
            .automation_name(&**press_words)
            .on_click(context.callback(|()| Told::Press));
        let tag = format!("pamba-windows-voice-{}", self.number);
        let slider = Slider::new()
            .minimum(0.0)
            .maximum(length.as_secs_f64())
            .value(self.at.as_secs_f64())
            .step_frequency(0.1)
            .width(160.0)
            .automation_id(&tag)
            .automation_name(&*name)
            .on_value_changed(context.callback(Told::Moved));
        let stepped = tag.clone();
        context.use_effect("pamba-windows: a voice note's step", (), move || {
            crate::xaml::when_reached(move || crate::xaml::voice::step(&stepped, STEP, PAGE));
            None
        });
        // Kept while the note plays, so that nothing is raised as it advances; set again where she
        // moves it, pauses it or it ends.
        let place = (!playing).then(|| (input.place.0)(self.at));
        context.use_effect(
            "pamba-windows: a voice note's place",
            place.clone(),
            move || {
                if let Some(place) = place {
                    crate::xaml::when_reached(move || crate::xaml::voice::place(&tag, &place));
                }
                None
            },
        );
        let speed_words = (input.speed_words.0)(self.speed);
        let speed = Button::new()
            .content(&*speed_words)
            .automation_name(&*speed_words)
            .on_click(context.callback(|()| Told::Speed));
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children(vec![
                press.into(),
                Border::new()
                    .on_got_focus(context.callback(|_: FocusEventInfo| Told::Focused))
                    .content(slider)
                    .into(),
                TextBlock::new()
                    .vertical_alignment(VerticalAlignment::Center)
                    .text(format!("{} / {}", clock(self.at), clock(length)))
                    .into(),
                speed.into(),
            ])
            .into()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::clock;

    #[test]
    fn a_length_reads_as_minutes_and_seconds() {
        assert_eq!(clock(Duration::from_millis(42_900)), "0:42");
        assert_eq!(clock(Duration::from_secs(125)), "2:05");
    }
}
