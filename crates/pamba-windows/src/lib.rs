//! Pamba's Windows layer: a program a person presses, a `pamba::Pressed`, drawn with WinUI 3.
//!
//! `run` opens the program's window and runs its loop on the window's thread. What is drawn is a
//! function of the program, written with the controls of `ui`; a control's event becomes a
//! message of the program's through `Messages`, whose `press` says which of her presses, and of
//! what she types ahead of the keyboard, reach the program, and when. What a program's effect asks of a control
//! reaches it by a name the drawing gives it with `named`: `focus` stands the keyboard there.
//! What arrives in answer stands in a place the drawing gives with `place`: `bring_into_view`
//! scrolls it into sight, and `announce` says the answer to a screen reader.
//! A document the program holds is shown with `document`, inert, and `print` sends it to paper.
//! What WinUI's reactor does not reach, Windows itself gives beside it: `copy` puts text on the
//! clipboard, and `save_file` and `open_file` show Windows' own dialogs for choosing a file to
//! save to or to open. Other threads ask work of the window's thread through `WindowThread`, which runs it
//! there with the window's `WindowHandle`: `bring_forward` brings the window in front of the
//! others. Where WinUI itself cannot start, so that no window of the program can say so,
//! `tell` says it through Windows. A window whose content does not fill it when it first stands is
//! mended, a name a drawing gives twice is kept by the first it is given to, and the program is
//! told of each through `Window::on_told`; `slips` reads a drawing's slips with no window, for a
//! case over every state a program can be in. Microsoft's
//! `windows-reactor` draws beneath this crate, and a program names this crate alone: a fault of
//! the layer beneath is mended here, once, for every program.
//!
//! The crate is empty on every other platform, so a workspace that holds a Windows program beside
//! its platform-free logic checks everywhere.

#![cfg(windows)]
#![deny(unsafe_code)]

mod acts;
mod again;
mod ahead;
mod appearance;
mod arrive;
mod audio;
mod begins;
mod beside;
mod carry;
mod choice;
mod clipboard;
mod clock;
mod content;
mod contrast;
mod copies;
mod days;
mod deck;
mod depth;
mod document;
mod drawn;
mod dropping;
mod ended;
mod files;
mod fill;
mod flow;
mod front;
mod hold;
mod host;
mod keep;
mod keys;
mod landmark;
mod lines;
mod motion;
mod named;
mod nameless;
mod paste;
mod pictures;
mod press;
mod printers;
mod received;
mod refusal;
mod scroll;
mod sizes;
mod spooler;
mod table;
mod tables;
mod taskbar;
mod tell;
mod text;
mod threads;
mod tips;
mod told;
mod turning;
pub mod ui;
mod unfilled;
mod voice;
mod watch;
mod wheel;
mod window;
mod window_thread;
mod words;
mod xaml;

pub use arrive::{announce, bring_into_view, place};
pub use beside::{Behind, Unclosed, WindowHandle};
pub use clipboard::{Copied, Uncopied, copy};
pub use copies::copies;
pub use document::{
    Copies, Document, EngineWindow, Hosting, HostingStep, PageOrientation, Pages, Print, Printer,
    Stage, Unprinted, Unshown, document, print,
};
pub use dropping::{Dropping, dropping};
pub use files::{attach_files, open_file, save_file};
pub use hold::Held;
pub use host::{Fault, Messages, run, slips, slips_asking};
pub use named::{Caret, DrawnSize, Nameable, drawn_size, focus, focus_with};
pub use paste::{Attached, Pasting, pasting};
pub use printers::{Installed, Kind, SettingsPage, Unlisted, Unopened, open_settings, printers};
pub use received::{forget_received, open_received};
pub use sizes::{Unworded, size_words};
pub use table::{data_list_table, data_table};
pub use taskbar::Needs;
pub use tell::tell;
pub use text::text_scale;
pub use told::{Told, Unarrived, Unreached, Unwritten, Waiting};
pub use unfilled::Unfilled;
pub use window::Window;
pub use window_thread::{Unrun, WindowThread};
