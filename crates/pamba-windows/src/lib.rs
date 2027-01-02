//! A Windows program, written as what stands in its window and what it does.
//!
//! A program is three things you write. Its **state** is any type of yours. [`Program::update`]
//! says how the state answers a message, which is something a person did or something that
//! arrived, and returns the side effects it wants as values. A **view** function says what
//! stands in the window for a state, as a [`Window`] of [`view`]s. [`run`] opens the window and
//! keeps the three together: after every step the view is made again, and only what differs is
//! changed on the screen.
//!
//! ```no_run
//! use pamba_windows::view::{button, column, text};
//! use pamba_windows::{Fault, Program, Window, run};
//!
//! struct Counter {
//!     count: u32,
//! }
//!
//! #[derive(Clone)]
//! enum Message {
//!     Add,
//! }
//!
//! impl Program for Counter {
//!     type Message = Message;
//!     type Effect = !;
//!     type Subscription = !;
//!
//!     fn update(&mut self, message: Message) -> Vec<!> {
//!         match message {
//!             Message::Add => self.count += 1,
//!         }
//!         Vec::new()
//!     }
//! }
//!
//! fn view(counter: &Counter) -> Window<Message> {
//!     Window::new(
//!         "Counter",
//!         column((
//!             text(format!("Pressed {} times", counter.count)),
//!             button("Press").on_press(Message::Add),
//!         ))
//!         .padding(24.0),
//!     )
//! }
//!
//! fn main() -> Result<(), Fault> {
//!     run(Counter { count: 0 }, view)
//! }
//! ```
//!
//! # Where to look
//!
//! - [`view`]: everything that stands in a window. Words, what she presses, types in and sets,
//!   rows and columns, a list of any length, shapes you draw, things placed by measure
//!   ([`view::plan`]) and in depth ([`view::scene`]). A view carries the messages it sends, and
//!   what every view takes is said once, in [`view::Element`].
//! - [`Window`]: what the window is called, how large it first is, where she left it.
//! - [`Request`]: what a program asks of its window, as a value `update` returns:
//!   [`focus`] sends the keyboard to the view the drawing gave an [id](view::Element::id),
//!   [`scroll_to`] brings one into sight, [`announce`] tells a screen reader, [`copy`] fills the
//!   clipboard. A program whose effects are these needs nothing to perform them.
//! - [`app`]: one description of a program, which is either run or tested. A program with
//!   effects of its own gives it what performs them, as a function or as a [`Performer`].
//!   [`App::identity`] makes it known to Windows as one thing: it runs once, its
//!   [`Notification`]s carry its name and their presses come back to it, and its taskbar button
//!   lists its tasks. [`App::cost`] is told what each drawing cost.
//! - [`languages`], [`Window::language`] and [`collate`]: what a program that speaks several
//!   languages asks of her computer.
//! - [`test`](mod@test): the program and its window run with no window and used as a hand uses them:
//!   find a thing by the name a screen reader says, press it, type where the keyboard stands.
//! - [`Outline`]: a window as a person meets it, as a value. What a test reads, what a screen
//!   reader is held against, and what a program hands a model that acts for somebody: written
//!   as JSON by [`Outline::to_json`], with what the model answers read as an [`Act`] and made
//!   the messages her own hand would send by [`Outline::perform`].
//!
//! # What holds
//!
//! - **Every press and every letter reaches the program, in the order she made them.** What a
//!   press means while an earlier one is still on its way is a rule of the program's state,
//!   written in `update` and tested by a call. What she types straight after a press that
//!   sends the keyboard to a field is given to that field, and an Enter that ends it is the
//!   field's own.
//! - **What she typed is never written over by an older text of the program's.** While a
//!   change she made has not reached `update`, the field stands as she left it.
//! - **What is drawn is everybody's.** A view is named for a screen reader by its words or by
//!   [`name`](view::Element::name); [`Outline::problems`] finds what she reaches that has no
//!   name. What a hand does by dragging, keys do too: a view that takes files dropped on it
//!   takes them pasted. Colours of Windows' theme follow light, dark and a contrast theme. Nothing moves for
//!   somebody who has turned Windows' animations off.
//! - **A value Windows refuses leaves the window standing.** It is left as it stood, and the
//!   program is told what happened as a [`Trouble`], in the words of what it wrote, through
//!   [`App::log`].
//!
//! The crate builds on every system, so a program's rules, its drawing and its tests are
//! checked where they are written. It draws on Windows alone: elsewhere [`run`] answers
//! [`Fault::NotWindows`].

#![deny(unsafe_code)]
#![cfg_attr(
    not(windows),
    allow(
        dead_code,
        reason = "a view holds how it is drawn, which only the Windows side reads"
    )
)]

mod acts;
mod app;
mod language;
#[doc(hidden)]
pub mod logic;
mod outline;
mod request;
pub mod test;
mod theme;
mod trouble;
pub mod view;
mod window;
#[cfg(windows)]
mod windows;

/// The drawing vocabulary this crate had before [`view`], kept out of the documentation and
/// reachable only so that a program written in it can move to [`view`] a part at a time. It is
/// not part of what this crate promises, and it is gone before 0.5.0. What it alone still reaches
/// is a voice note, a received file and a row of acts that folds.
#[doc(hidden)]
#[cfg(windows)]
pub mod old {
    pub use crate::windows::*;

    /// A drawing in the old vocabulary, as a view of the crate's own: what lets a program move to
    /// the new vocabulary a part at a time. What the old drawing sends, it sends as it did.
    pub fn in_view<M>(old: impl Into<ui::View>) -> crate::view::View<M> {
        crate::view::View::of(crate::view::Kind::Old(Box::new(old.into())))
    }

    /// From now each drawing's cost is told to `told`, as [`App::cost`](crate::App::cost) tells
    /// it to a program run the new way: how long finding what differs took, how long writing
    /// it to Windows took, and in how many changes. What the program's own drawing and its
    /// lowering took is the program's to time here.
    pub fn costs(told: impl Fn(&crate::Cost) + 'static) {
        let _ = crate::windows::times::asked(Some(std::rc::Rc::new(told)));
    }

    /// A view of the crate's own, as a drawing in the old vocabulary: its messages go where
    /// `messages` sends them.
    pub fn from_view<M: 'static>(
        view: impl Into<crate::view::View<M>>,
        messages: &Messages<M>,
    ) -> ui::View {
        let began = std::time::Instant::now();
        let lowering = crate::windows::lower::Lowering::new(messages);
        let lowered = crate::windows::lower::view(view.into(), &lowering);
        // Told as the lowering's part of what the drawing cost, where the program asked ([`costs`]).
        crate::windows::times::lowered(began.elapsed());
        lowered
    }
}

pub use acts::Act;
pub use app::{App, Cost, Fault, app, draws_in_software, folder, run};
pub use language::{collate, languages};

pub use logic::paper::{Copies, PageOrientation, Pages, Print, Printer, Unprinted, Unshown};
pub use logic::{FileType, Open, Opened, Save, Unchosen, Unopened};
pub use outline::{Outline, Problem, ROWS_READ, Role, Thing};
pub use pamba::{
    Dispatcher, Loop, Manual, PerformWith, Performer, Program, ROOM, Running, Sender, Turn, Unsent,
    Unsettled,
};
pub use request::{
    ByWindow, Notification, Request, Sound, WindowEffect, announce, copy, copy_private, focus,
    hide, notify, open_file, print, quit, save_file, scroll_to, show, sound, time_is, withdraw,
};
pub use theme::Theme;
pub use trouble::Trouble;
pub use window::{Backdrop, Dialog, Placement, Tray, Window};
