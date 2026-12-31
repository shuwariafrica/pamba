//! What the crate reckons with no platform in it, so that each rule is tested wherever the crate is
//! built: the places a drawing names, a flow's rows, a table's columns, a picture and a voice note
//! decoded from bytes that came from outside, a file attached, a path.

pub mod arrived;
mod attach;
pub mod calm;
pub mod chart;
mod child;
pub mod drag;
mod files;
mod flow;
mod fold;
pub mod gathered;
pub mod known;
pub mod language;
pub mod letters;
pub mod lifted;
pub mod lined;
pub mod lit;
pub mod marks;
pub mod moment;
pub mod painted;
pub mod paper;
mod picture;
mod places;
pub mod plan;
mod received;
pub mod scene;
pub mod solid;
pub mod table;
mod voice;

pub use attach::{Attachment, Kept, Media, Reopened, Unattached, Unkept};
pub use files::{FileType, Open, Opened, Save, Unchosen, Unopened};
pub use flow::{Gaps, Laid, Measured, lay};
pub use fold::{Folding, Mark, fold};
pub use pamba::{
    Dispatcher, Loop, Manual, PerformWith, Performer, Program, ROOM, Running, Sender, Turn, Unsent,
    Unsettled,
};
pub use pamba_host::files::Identity;
pub use picture::{ConfinedFrames, Fit, Format, Frame, Frames, Header, Picture, Undecoded};
pub use places::{
    AccessKeyTaken, Asked, AskedCannotTake, AskedNotDrawn, Asks, BeginningNotDrawn, CannotTake,
    FrontNotGiven, GivenTo, GivenTwice, Giving, Nameless, Places, Refused, Slip, Within,
};
pub use received::{SentName, Unhanded};
pub use voice::{ConfinedSamples, Samples, Speed, Unheard, Unplayed, Voice};

/// The tasks the crate runs in a confined child of the program, which the program's first act in
/// `main` serves: `run` serves them itself, and a program that serves tasks of its own names these
/// beside them.
pub const TASKS: &[pamba_host::processes::Task] = &[picture::TASK, picture::FRAMES, voice::TASK];

/// Keys of the person's that did not arrive at the place the keyboard was asked to: typed after
/// her press and before the keyboard came there, and given into no field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lost {
    /// How many keys of hers did not arrive.
    pub keys: usize,
    /// Whether the key that takes, Enter, was among them.
    pub taking: bool,
}
