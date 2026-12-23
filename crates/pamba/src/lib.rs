//! The loop a native program runs on.
//!
//! A program is written as a [`Program`]: state that answers each message by changing and by
//! returning the side effects it wants, as data, and that says what it stays subscribed to. It
//! names no platform. A [`Performer`] carries the effects out on one platform, and a [`Loop`]
//! runs the two together under that platform's window: one message at a time, each step's effects
//! performed before the next message is taken, nothing delivered from a subscription once it is
//! stopped.
//!
//! Because effects are values, a program's every rule is a function call and a comparison, with
//! no window, thread or clock. A program with its real performer runs the same way under
//! [`Manual`].
//!
//! A program a person presses in a window is [`Pressed`] as well: it says whether its state holds
//! what her last press came to, and what is taken in place of a press she made too early.
//!
//! What a platform's layer needs beside the loop is here too: [`Places`] keeps the places a
//! program names for what one drawing after another shows, so that what the program asks of a
//! place reaches the control that stands there. [`Asks`] keeps, beside it, what a program asks of a
//! named thing where each ask is owed an answer. A [`Picture`] is decoded from bytes that came
//! from outside the program, at the size it is shown, by decoders that hold no unsafe code, in a
//! confined child of the program where [`Picture::decode_confined`] asks; [`TASKS`] are what that
//! child answers.
//!
//! An [`Attachment`] is a file attached to a draft, read nothing of until [`Kept::open`] opens it
//! to send it.
//!
//! [`lay`] breaks a flow's parts into rows by the widths a platform measured, for that platform's
//! panel to place, and [`fold`] keeps as many of a row's acts in view as its width holds.
//!
//! The Windows layer, which draws a program with WinUI 3, is the crate `pamba-windows`.

#![forbid(unsafe_code)]

mod attach;
pub mod chart;
mod child;
mod files;
mod flow;
mod fold;
pub mod letters;
mod mailbox;
mod manual;
pub mod path;
mod performer;
mod picture;
mod places;
mod pressed;
mod program;
mod received;
mod run;
pub mod table;
mod voice;

pub use attach::{Attachment, Kept, Media, Reopened, Unattached, Unkept};
pub use files::{FileType, Open, Opened, Save, Unchosen, Unopened};
pub use flow::{Gaps, Laid, Measured, lay};
pub use fold::{Folding, Mark, fold};
pub use mailbox::{Dispatcher, Sender, Unsent};
pub use manual::{Manual, Unsettled};
pub use pamba_host::files::Identity;
pub use performer::{Performer, Running};
pub use picture::{ConfinedFrames, Fit, Format, Frame, Frames, Header, Picture, Undecoded};
pub use places::{
    AccessKeyTaken, Asked, AskedCannotTake, AskedNotDrawn, Asks, BeginningNotDrawn, CannotTake,
    FrontNotGiven, GivenTo, GivenTwice, Giving, Nameless, Places, Refused, Slip, Within,
};
pub use pressed::{Lost, Pressed};
pub use program::{Never, Program};
pub use received::{SentName, Unhanded};
pub use run::{Loop, ROOM, Turn};
pub use voice::{ConfinedSamples, Samples, Speed, Unheard, Unplayed, Voice};

/// The tasks Pamba runs in a confined child of the program, which the program's first act in
/// `main` serves: a platform's loop serves them itself, and a program that serves tasks of its
/// own names these beside them.
pub const TASKS: &[pamba_host::processes::Task] = &[picture::TASK, picture::FRAMES, voice::TASK];
