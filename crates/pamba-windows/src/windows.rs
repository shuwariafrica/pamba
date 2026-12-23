//! Everything of the crate that calls Windows: the engine driven, the window's own thread, and each
//! thing a program asks of Windows. Nothing outside this module names a type of Windows'.

// What judged a press by its timing is no longer called and is being taken out, module by module.
#![allow(
    dead_code,
    unused_imports,
    reason = "the judgement of presses is being removed; what it alone used goes with it"
)]

mod accepting;
mod acts;
mod again;
mod ahead;
mod appearance;
pub(crate) mod around;
pub(crate) mod arrive;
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
pub(crate) mod document;
mod dragged;
mod drawn;
mod dropping;
mod ended;
mod files;
mod fill;
mod flow;
mod front;
mod hold;
pub(crate) mod host;
mod keep;
mod keys;
mod landmark;
mod lines;
mod list;
pub(crate) mod lower;
mod motion;
pub(crate) mod named;
mod nameless;
mod native;
mod offers;
mod paste;
mod pictures;
mod plan;
mod press;
mod printers;
mod received;
mod refusal;
pub(crate) mod run;
mod scene;
mod scroll;
mod sizes;
mod spooler;
mod struck;
mod table;
mod tables;
pub(crate) mod taskbar;
mod tell;
mod text;
mod threads;
pub(crate) mod times;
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
pub(crate) mod xaml;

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
