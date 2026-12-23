//! What a window is drawn with: WinUI 3's controls, layout and brushes, as values.
//!
//! Everything `windows-reactor` offers is here under its own name, so no capability of WinUI's
//! that it reaches is withheld. A name this module defines itself takes the place of the one
//! beneath: that is where a fault of the layer beneath is mended.
//!
//! `windows-reactor` names eight of Windows' theme brushes and tells a window its colour mode
//! alone. [`FillColor`] names the colours of Windows' theme it does not, and [`Appearance`], with
//! [`Contrast`], is how Windows draws now, by which one is resolved. Windows' date picker holds an
//! instant, whose day depends on where the computer is. [`CalendarDay`] is a day as a program holds
//! one, and [`DayPicker`] gives the picker a day and takes one from it.
//!
//! A scrolling area cuts what it scrolls at its own edge, and the keyboard's mark stands outside
//! the stop that holds the keyboard. [`ScrollViewer`] holds its content clear of its every edge by
//! the mark's room. A [`ScrollView`] keeps the reactor's own type, so that an [`ElementRef`] of it
//! still observes its scrolling, and its content goes in by [`InsetContent::inset_content`]: its
//! own `content` sets the content flush with its edge, where a stop's mark is cut away.
//!
//! The layer beneath does not refuse four things a drawing can hold: it ends the program at the
//! drawing, and this layer cannot check them first. They are an [`ElementRef`] of the program's
//! own making given to two controls, one [`Key`] given to two children of one element or to two
//! items of one menu, a drawing more than 128 deep or of 65,536 objects or more, and a number that
//! is not finite. Keyed children and a menu's items made by [`keyed`] hold no key twice: it draws
//! them by a rule and tells the program. A key joined by [`KeyedView::new`], and items handed to
//! [`Menu::new`] as they are, do not pass through this layer.

pub use windows_reactor::*;

pub use crate::windows::acts::{
    Act, ActRow, RowItem, Sign, Submenu, act, act_row, separator, submenu,
};
pub use crate::windows::appearance::{Accent, Appearance, FillColor};
pub use crate::windows::carry::{Area, Carrying, Landing, Over, Spot, Taking, carrying, taking};
pub use crate::windows::choice::{ChoiceGroup, ChoiceNotOffered, choice_group};
pub use crate::windows::content::content;
pub use crate::windows::contrast::{Contrast, Page, Pair};
pub use crate::windows::days::{CalendarDay, Dated, DayPicker, Days, NoDay, NotOffered};
pub use crate::windows::deck::{Deck, Part, deck};
pub use crate::windows::depth::{Depth, raised};
pub use crate::windows::drawn::moved::{Axis, Motion, Passage, Transform, Transformed};
pub use crate::windows::drawn::paint::{Linear, Paint};
pub use crate::windows::drawn::shape::{Cap, Fit, Join, Shape};
pub use crate::windows::flow::{Flow, FlowPart, flow};
pub use crate::windows::keys::{Keyed, keyed};
pub use crate::windows::landmark::{Landmark, landmark};
pub use crate::windows::lines::{FactLine, fact_line};
pub use crate::windows::pictures::{LargerPicture, ShownPicture, larger_picture, picture};
pub use crate::windows::scroll::{EndAnchor, EndAnchored, InsetContent, ScrollViewer};
pub use crate::windows::tables::{Cell, Column, Row, Rows, Table};
pub use crate::windows::tips::{WideTip, WideToContent};
pub use crate::windows::turning::turning;
pub use crate::windows::voice::{VoiceNote, voice_note};
pub use crate::windows::wheel::{Wheel, Wheeled, wheeled};
