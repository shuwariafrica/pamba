//! What Ctrl+C copies where the keyboard stands on something the program gives copies of.
//!
//! A field she types in copies her selection there, or nothing where none is selected, and leaves
//! the key unhandled: the window's root hears it after the field, and copies nothing for it.
//! Selectable text takes the key whether or not anything is selected in it, and copies only a
//! selection: the root hears the key taken too, and copies for it where nothing is selected. Where
//! nothing nearer takes the key, the root walks up from what holds the keyboard to the nearest
//! border [`copies`] gave, and copies the first of its copies.
//!
//! Selectable text copies itself with nothing that keeps it out of clipboard history, so inside a
//! border whose copies hold a protected one, at any depth, text is made unselectable as her
//! pointer or the keyboard reaches it, and before any key she presses in it reaches it, whatever
//! its drawing asks: a place can become protected while the keyboard stands in its text.

#![allow(
    unsafe_code,
    reason = "which keys are held is read from Windows' C interface, and nothing safe beneath this crate offers it"
)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use windows_reactor::{Border, Callback, View};

use crate::windows::clipboard::{self, Copied, Kept, Uncopied};
use crate::windows::xaml;

/// The start of every tag a border of copies holds, unlike anything a program would write.
const TAG: &str = "pamba.copies.";

/// Windows' codes for the keys of the chord.
const C: i32 = 0x43;
const INSERT: i32 = 0x2D;
const SHIFT: i32 = 0x10;
const CONTROL: i32 = 0x11;
const ALT: i32 = 0x12;

#[link(name = "user32")]
unsafe extern "system" {
    fn GetKeyState(key: i32) -> i16;
}

/// Which of the keys that change a chord are held as a key goes down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Held {
    control: bool,
    alt: bool,
    shift: bool,
}

impl Held {
    /// As Windows read them for the key the thread is answering now.
    fn now() -> Self {
        // SAFETY: the call takes a key's code and reads this thread's input state.
        let down = |key| unsafe { GetKeyState(key) } < 0;
        Self {
            control: down(CONTROL),
            alt: down(ALT),
            shift: down(SHIFT),
        }
    }
}

/// What holds the keyboard, as far as a copy of the place turns on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Holding {
    /// A field she types in: its text is her entry, and Ctrl+C there copies only her selection.
    Entry,
    /// Anything else.
    Other,
}

impl Holding {
    fn now() -> Self {
        if xaml::keyboard_in_entry() {
            Self::Entry
        } else {
            Self::Other
        }
    }
}

/// Where a key went down, as far as the place's copy turns on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Struck {
    /// Selectable text, which takes Ctrl+C whether or not anything is `selected` in it.
    Text { selected: bool },
    /// Anything else, which `took` the key or left it.
    Other { took: bool },
}

impl Struck {
    /// Struck on text: whether anything is selected is read only where its selection is on, since
    /// text whose selection is off shows none and copies none, whatever it last held.
    pub(crate) fn text(selectable: bool, selected: impl FnOnce() -> bool) -> Self {
        Self::Text {
            selected: selectable && selected(),
        }
    }

    /// Whether the place copies for the key: in selectable text where nothing is selected, since
    /// her selection there is what she copies, and elsewhere where nothing nearer took the key.
    fn leaves_the_key(self) -> bool {
        match self {
            Self::Text { selected } => !selected,
            Self::Other { took } => !took,
        }
    }
}

/// What the borders of copies around text she reaches say of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Around {
    /// Nothing that bears on its selection.
    Nothing,
    /// It is a bar's own words, and the border around the bar holds them as a plain copy.
    Stated,
    /// One of them holds a protected copy.
    Protected,
}

/// What becomes of text she reaches: unselectable inside a border whose copies hold a protected
/// one, and selectable where the layer made it unselectable and it stands in no such border now, or
/// where it is a bar's own words, stated plain. `None` leaves it as its drawing set it.
pub(crate) fn selectable(
    selectable: bool,
    made_unselectable: bool,
    around: Around,
) -> Option<bool> {
    match around {
        Around::Protected => selectable.then_some(false),
        Around::Stated => (!selectable).then_some(true),
        Around::Nothing => (!selectable && made_unselectable).then_some(true),
    }
}

/// Whether `key`, going down with `held` where `holding` holds the keyboard, asks for the place's
/// copy: C or Insert with Control alone, outside a field she types in. With Alt too it is `AltGr`,
/// which types a letter on many layouts; with Shift it is another chord.
fn copies_asked(key: i32, held: Held, holding: Holding) -> bool {
    (key == C || key == INSERT)
        && held.control
        && !held.alt
        && !held.shift
        && holding != Holding::Entry
}

/// The copies one drawing gives, each list by its tag and each tag by its list, and each copy made
/// as it is asked for by its tag.
#[derive(Default)]
struct Given {
    tags: HashMap<Rc<[Copied]>, Rc<str>>,
    copies: HashMap<Rc<str>, Rc<[Copied]>>,
    made: HashMap<Rc<str>, Made>,
}

/// A copy made as it is asked for: a table's rows, too many to be written at each drawing.
#[derive(Clone)]
struct Made {
    protected: bool,
    make: Rc<dyn Fn() -> Copied>,
}

/// The first copy a border gives.
enum First {
    Given(Copied),
    Made(Rc<dyn Fn() -> Copied>),
}

impl First {
    fn copied(self) -> Copied {
        match self {
            Self::Given(copied) => copied,
            // Making the rows runs the program's own drawing of them, whose copies are no window's.
            Self::Made(make) => apart(|| make()),
        }
    }
}

impl Given {
    fn give(&mut self, copies: Rc<[Copied]>, tag: Rc<str>) {
        self.copies.insert(Rc::clone(&tag), Rc::clone(&copies));
        self.tags.insert(copies, tag);
    }
}

/// The copies the window's drawings give, as this thread's window keeps them.
struct Table {
    newest: Given,
    /// Those of the drawing before, which the window may still show while the newest is applied.
    before: Given,
    /// The number of the last tag made.
    last: u64,
    /// The program's handler of what came of each copy.
    told: Option<Callback<Result<(), Uncopied>>>,
}

impl Table {
    fn new() -> Self {
        Self {
            newest: Given::default(),
            before: Given::default(),
            last: 0,
            told: None,
        }
    }

    /// The tag of `copies`: one tag for one list, kept from the drawing before where it gave the
    /// same list, so that a tag the window still shows from that drawing names the same copies in
    /// either, and a border whose copies are unchanged keeps its identifier.
    fn tag(&mut self, copies: Rc<[Copied]>) -> Rc<str> {
        if let Some(tag) = self.newest.tags.get(&copies) {
            return Rc::clone(tag);
        }
        let tag = if let Some(tag) = self.before.tags.get(&copies) {
            Rc::clone(tag)
        } else {
            self.new_tag()
        };
        self.newest.give(copies, Rc::clone(&tag));
        tag
    }

    fn new_tag(&mut self) -> Rc<str> {
        self.last += 1;
        Rc::from(format!("{TAG}{}", self.last))
    }

    fn drawing(&mut self) {
        self.before = std::mem::take(&mut self.newest);
    }

    /// The list `tag` names, in the newest drawing or the one before.
    fn copies(&self, tag: &str) -> Option<&Rc<[Copied]>> {
        self.newest
            .copies
            .get(tag)
            .or_else(|| self.before.copies.get(tag))
    }

    /// The copy made as it is asked for that `tag` names, in the newest drawing or the one before.
    fn made(&self, tag: &str) -> Option<&Made> {
        self.newest
            .made
            .get(tag)
            .or_else(|| self.before.made.get(tag))
    }

    /// The first copy `tag` names.
    fn first(&self, tag: &str) -> Option<First> {
        if let Some(made) = self.made(tag) {
            return Some(First::Made(Rc::clone(&made.make)));
        }
        let first = self.copies(tag)?.first()?;
        Some(First::Given(first.clone()))
    }

    /// Whether what `tag` names holds a protected copy.
    fn protects(&self, tag: &str) -> bool {
        self.made(tag).is_some_and(|made| made.protected)
            || self
                .copies(tag)
                .is_some_and(|copies| copies.iter().any(Copied::is_protected))
    }
}

thread_local! {
    /// What the window that stands on this thread gives to copy; nothing where no window does.
    static TABLE: RefCell<Option<Table>> = const { RefCell::new(None) };
}

/// The window stands on this thread.
pub(crate) fn stands() {
    TABLE.with_borrow_mut(|table| *table = Some(Table::new()));
}

/// The window has gone, and its copies with it.
pub(crate) fn gone() {
    TABLE.with_borrow_mut(|table| *table = None);
}

/// Runs `make` with a table of its own, which no key reaches; the window's is as it was once it
/// returns, or once it unwinds.
pub(crate) fn apart<T>(make: impl FnOnce() -> T) -> T {
    struct Restore(Option<Table>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let standing = self.0.take();
            TABLE.with_borrow_mut(|table| *table = standing);
        }
    }
    let _restore = Restore(TABLE.with_borrow_mut(|table| table.replace(Table::new())));
    make()
}

/// A drawing begins: the copies the drawing before the last gave are let go.
pub(crate) fn drawing() {
    TABLE.with_borrow_mut(|table| {
        if let Some(table) = table {
            table.drawing();
        }
    });
}

/// The newest drawing's window names `told` as the program's handler of what came of each copy.
pub(crate) fn told_by(told: Option<Callback<Result<(), Uncopied>>>) {
    TABLE.with_borrow_mut(|table| {
        if let Some(table) = table {
            table.told = told;
        }
    });
}

/// Whether the element whose automation identifier is `id` is a border whose copies hold a
/// protected one.
pub(crate) fn protects(id: &str) -> bool {
    id.starts_with(TAG)
        && TABLE.with_borrow(|table| table.as_ref().is_some_and(|table| table.protects(id)))
}

/// Whether the element whose automation identifier is `id` is a border of copies one of which,
/// not protected, holds `words`; `None` where it is no such border.
pub(crate) fn states(id: &str, words: &str) -> Option<bool> {
    if !id.starts_with(TAG) {
        return None;
    }
    TABLE.with_borrow(|table| {
        let copies = table.as_ref()?.copies(id)?;
        Some(states_words(copies, words))
    })
}

fn states_words(copies: &[Copied], words: &str) -> bool {
    !words.is_empty()
        && copies
            .iter()
            .any(|copied| !copied.is_protected() && copied.words().contains(words))
}

/// A key went down where it `struck`: where it asks for a copy, the place copies for it, and the
/// keyboard stands inside a border of copies, the nearest's first is copied, the program is told
/// what came of it, and the key is taken. Gives whether it was.
pub(crate) fn key(key: i32, struck: Struck) -> bool {
    if !struck.leaves_the_key() || !copies_asked(key, Held::now(), Holding::now()) {
        return false;
    }
    let found = xaml::from_keyboard(|id| {
        id.starts_with(TAG)
            .then(|| TABLE.with_borrow(|table| table.as_ref()?.first(id)))
            .flatten()
    });
    // Made with nothing borrowed: a table's rows are the program's, which may give copies.
    let Some(copied) = found.map(First::copied) else {
        return false;
    };
    clipboard::copy(&copied, |result| {
        // Not borrowed while the program is told: its handler sends a message.
        let told = TABLE.with_borrow(|table| table.as_ref()?.told.clone());
        if let Some(told) = told {
            told.call(result);
        }
    });
    true
}

/// `content`, whose `copies` Ctrl+C or Ctrl+Insert puts on the clipboard, the first of them, where
/// the keyboard stands on it or on anything inside it, outside a field she types in and outside a
/// selection in selectable text, and nothing nearer takes the key: a nearer border of copies does.
/// A menu's Copy offers the others through [`copy`](crate::windows::copy). What came of each copy is told
/// to the window's [`on_copied`](crate::windows::Window::on_copied).
///
/// Where `copies` hold a [protected](Copied::protected) one, no text inside `content` can be
/// selected, whatever its drawing asks: selectable text copies itself as any copy, kept in
/// clipboard history. Ctrl+C there copies the border's first copy. Around an information bar, the
/// bar's title and message can be selected where one of `copies` holds them and none is protected.
///
/// The keyboard inside a list a control of `content` opened, or inside a flyout shown at an
/// element of it, stands inside `content`. The border draws nothing and is placed as any border
/// is. With no copies it is a plain border, and Ctrl+C there goes on to a border of copies around
/// it. Around a list, [`Copied::plain_rows`] or [`Copied::protected_rows`] copies it whole, and a
/// border around one of its rows copies the row while the keyboard stands on it.
///
/// ```no_run
/// use pamba_windows::old::Copied;
/// use pamba_windows::old::ui::TextBlock;
///
/// // In the drawing: a client's row, whose number Ctrl+C copies, kept out of clipboard history.
/// let row = pamba_windows::old::copies(
///     TextBlock::new().text("Amina Said  0712 345 678"),
///     [Copied::protected("0712 345 678"), Copied::protected("Amina Said")],
/// );
/// ```
pub fn copies(content: impl Into<View>, copies: impl IntoIterator<Item = Copied>) -> Border {
    let copies: Rc<[Copied]> = copies.into_iter().collect();
    let border = Border::new().content(content);
    if copies.is_empty() {
        return border;
    }
    if crate::windows::again::kept() {
        let copies = Rc::clone(&copies);
        crate::windows::again::keep(move || {
            TABLE.with_borrow_mut(|table| {
                if let Some(table) = table {
                    table.tag(Rc::clone(&copies));
                }
            });
        });
    }
    match TABLE.with_borrow_mut(|table| table.as_mut().map(|table| table.tag(copies))) {
        Some(tag) => border.automation_id(&*tag),
        None => border,
    }
}

/// `content`, for which Ctrl+C or Ctrl+Insert copies what `make` makes as she presses it, as
/// [`copies`] does of the first of its copies.
pub(crate) fn made(
    content: impl Into<View>,
    kept: Kept,
    make: impl Fn() -> Copied + 'static,
) -> Border {
    let border = Border::new().content(content);
    let given = Made {
        protected: kept == Kept::Here,
        make: Rc::new(make),
    };
    let tag = TABLE.with_borrow_mut(|table| {
        let table = table.as_mut()?;
        let tag = table.new_tag();
        table.newest.made.insert(Rc::clone(&tag), given.clone());
        Some(tag)
    });
    let Some(tag) = tag else {
        return border;
    };
    if crate::windows::again::kept() {
        let tag = Rc::clone(&tag);
        crate::windows::again::keep(move || {
            TABLE.with_borrow_mut(|table| {
                if let Some(table) = table {
                    table.newest.made.insert(Rc::clone(&tag), given.clone());
                }
            });
        });
    }
    border.automation_id(&*tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTROL_ALONE: Held = Held {
        control: true,
        alt: false,
        shift: false,
    };

    fn copied_by(table: &Table, tag: &str) -> Option<Copied> {
        table.first(tag).map(First::copied)
    }

    fn number() -> Rc<[Copied]> {
        Rc::from([Copied::protected("0712 345 678"), Copied::plain("Amina")])
    }

    #[test]
    fn c_or_insert_with_control_alone_asks_for_a_copy() {
        assert!(copies_asked(C, CONTROL_ALONE, Holding::Other));
        assert!(copies_asked(INSERT, CONTROL_ALONE, Holding::Other));
    }

    #[test]
    fn altgr_with_c_types_and_does_not_copy() {
        let altgr = Held {
            alt: true,
            ..CONTROL_ALONE
        };
        assert!(
            !copies_asked(C, altgr, Holding::Other),
            "AltGr+C, a letter on many layouts, was taken as a copy"
        );
        assert!(!copies_asked(INSERT, altgr, Holding::Other));
    }

    #[test]
    fn shift_or_no_control_asks_for_no_copy() {
        let shifted = Held {
            shift: true,
            ..CONTROL_ALONE
        };
        assert!(
            !copies_asked(C, shifted, Holding::Other),
            "Ctrl+Shift+C was taken as a copy"
        );
        let alone = Held {
            control: false,
            ..CONTROL_ALONE
        };
        assert!(
            !copies_asked(C, alone, Holding::Other),
            "C alone was taken as a copy"
        );
        assert!(
            !copies_asked(INSERT, alone, Holding::Other),
            "Insert alone was taken as a copy"
        );
        assert!(
            !copies_asked(0x56, CONTROL_ALONE, Holding::Other),
            "Ctrl+V was taken as a copy"
        );
    }

    #[test]
    fn ctrl_c_in_a_field_she_types_in_copies_nothing_of_the_place() {
        for key in [C, INSERT] {
            assert!(
                !copies_asked(key, CONTROL_ALONE, Holding::Entry),
                "the chord in a field she types in copied the place over her selection"
            );
            assert!(copies_asked(key, CONTROL_ALONE, Holding::Other));
        }
    }

    #[test]
    fn selectable_text_with_nothing_selected_leaves_the_key_to_the_place_though_it_took_it() {
        assert!(
            Struck::Text { selected: false }.leaves_the_key(),
            "Ctrl+C on selectable text with nothing selected copied nothing of the place"
        );
    }

    #[test]
    fn a_selection_in_selectable_text_is_hers_to_copy() {
        assert!(
            !Struck::Text { selected: true }.leaves_the_key(),
            "the place's copy went over the text she selected"
        );
    }

    #[test]
    fn text_whose_selection_is_off_leaves_the_key_to_the_place_whatever_it_held() {
        assert!(
            Struck::text(false, || true).leaves_the_key(),
            "a selection left in text made unselectable kept the place's copy away"
        );
        assert!(!Struck::text(true, || true).leaves_the_key());
        assert!(Struck::text(true, || false).leaves_the_key());
    }

    #[test]
    fn elsewhere_the_place_copies_only_for_a_key_nothing_nearer_took() {
        assert!(Struck::Other { took: false }.leaves_the_key());
        assert!(
            !Struck::Other { took: true }.leaves_the_key(),
            "the place copied for a key a control took"
        );
    }

    #[test]
    fn text_inside_a_protected_border_is_made_unselectable() {
        assert_eq!(
            selectable(true, false, Around::Protected),
            Some(false),
            "selectable text inside a protected border was left selectable"
        );
        assert_eq!(selectable(false, false, Around::Protected), None);
        assert_eq!(selectable(false, true, Around::Protected), None);
    }

    #[test]
    fn text_the_layer_made_unselectable_is_selectable_again_outside_a_protected_border() {
        assert_eq!(
            selectable(false, true, Around::Nothing),
            Some(true),
            "text the layer made unselectable stayed so in no protected border"
        );
        assert_eq!(
            selectable(true, false, Around::Nothing),
            None,
            "text outside a protected border was changed"
        );
        assert_eq!(
            selectable(false, false, Around::Nothing),
            None,
            "text its drawing made unselectable was made selectable"
        );
    }

    #[test]
    fn a_bars_words_can_be_selected_where_a_plain_copy_around_it_holds_them() {
        let plain = [Copied::plain("Not printed. The printer is out of paper.")];
        assert!(states_words(&plain, "The printer is out of paper."));
        assert!(
            !states_words(&plain, "Amina Said is waiting"),
            "a bar's words its drawing did not state were taken as stated"
        );
        assert!(
            !states_words(&[Copied::protected("Amina Said is waiting")], "Amina Said"),
            "a protected copy was taken as leave to select the bar's words"
        );
        assert!(!states_words(&plain, ""));
    }

    #[test]
    fn a_bars_words_stated_plain_are_made_selectable() {
        assert_eq!(selectable(false, false, Around::Stated), Some(true));
    }

    #[test]
    fn a_list_holding_a_protected_copy_protects_and_a_plain_one_does_not() {
        let mut table = Table::new();
        let client = table.tag(number());
        let figure = table.tag(Rc::from([Copied::plain("3,500.00")]));
        assert!(
            table.protects(&client),
            "a list holding a protected copy did not protect"
        );
        assert!(!table.protects(&figure), "a list of plain copies protected");
        assert!(!table.protects("pamba.copies.99"));
        table.drawing();
        assert!(
            table.protects(&client),
            "a protected border the window still shows from the drawing before did not protect"
        );
    }

    #[test]
    fn the_first_copy_of_a_list_is_the_one_copied() {
        let mut table = Table::new();
        let tag = table.tag(number());
        assert_eq!(
            copied_by(&table, &tag),
            Some(Copied::protected("0712 345 678"))
        );
        assert_eq!(copied_by(&table, "pamba.copies.99"), None);
    }

    #[test]
    fn a_list_given_again_keeps_its_tag_and_another_list_has_its_own() {
        let mut table = Table::new();
        let first = table.tag(number());
        assert_eq!(
            table.tag(number()),
            first,
            "one list given twice in a drawing had two tags"
        );
        table.drawing();
        assert_eq!(
            table.tag(number()),
            first,
            "an unchanged list had a new tag at the next drawing"
        );
        let other = table.tag(Rc::from([Copied::plain("3,500.00")]));
        assert_ne!(other, first, "two lists shared a tag");
        assert_eq!(copied_by(&table, &other), Some(Copied::plain("3,500.00")));
    }

    #[test]
    fn a_tag_the_window_still_shows_from_the_drawing_before_names_its_copies() {
        let mut table = Table::new();
        let shown = table.tag(number());
        table.drawing();
        let newest = table.tag(Rc::from([Copied::plain("3,500.00")]));
        assert_ne!(newest, shown);
        assert_eq!(
            copied_by(&table, &shown),
            Some(Copied::protected("0712 345 678")),
            "a border the window still shows from the drawing before copied nothing"
        );
        table.drawing();
        assert_eq!(
            copied_by(&table, &shown),
            None,
            "a list two drawings gone was still copied"
        );
    }

    #[test]
    fn a_copy_made_as_it_is_asked_for_is_the_newest_and_protects_where_it_is_protected() {
        stands();
        let rows = Rc::new(std::cell::Cell::new("Amina"));
        let given = Rc::clone(&rows);
        let _border = made(Border::new(), Kept::Here, move || {
            // As a row of the program's does, drawn with a copy of its own.
            let _ = copies(Border::new(), [Copied::plain(given.get())]);
            Copied::protected(given.get())
        });
        let tag = format!("{TAG}1");
        rows.set("Said");
        drawing();
        assert!(
            protects(&tag),
            "text in a table kept out of history could be selected"
        );
        let first = TABLE.with_borrow(|table| table.as_ref()?.first(&tag));
        assert_eq!(
            first.map(First::copied),
            Some(Copied::protected("Said")),
            "the rows copied were not those standing at the press"
        );
        gone();
    }
}
