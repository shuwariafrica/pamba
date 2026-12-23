//! Values of a drawing the reactor does not write, which lie outside the range their property
//! takes or which WinUI refuses: told to the program as they are met, and read by [`slips`].
//!
//! [`slips`]: crate::windows::slips

use std::cell::RefCell;

use crate::logic::{AccessKeyTaken, Refused, Slip};

use windows_reactor::View;

use crate::windows::told::{self, Told};
use crate::windows::window::Window;

thread_local! {
    /// What the reactor told while it wrote a drawing, not yet told to the program.
    static HEARD: RefCell<Vec<Slip>> = const { RefCell::new(Vec::new()) };
    /// Where a drawing is read: each view drawn inside one of the layer's components, by what
    /// stands for it in a slip, and whether it is in sight.
    static INSIDE: RefCell<Option<Vec<(String, View, bool)>>> = const { RefCell::new(None) };
}

fn slip(refused: windows_reactor::Refused, inside: &str) -> Slip {
    let at = match (inside.is_empty(), refused.at.is_empty()) {
        (true, _) => refused.at,
        (false, true) => inside.to_owned(),
        (false, false) => format!("{inside} / {}", refused.at),
    };
    Slip::Refused(Refused {
        element: refused.element,
        property: refused.property,
        value: refused.value,
        why: refused.reason.to_string(),
        at,
    })
}

/// The slips of the letters `view` names for access keys that an element before it in the same
/// scope names too, where it stands inside what `inside` says.
fn named_twice(view: &View, inside: &str) -> impl Iterator<Item = Slip> {
    let inside = inside.to_owned();
    windows_reactor::access_keys_named_twice(view)
        .into_iter()
        .map(move |twice| {
            Slip::AccessKeyTaken(AccessKeyTaken {
                letter: twice.letter,
                control: twice.element,
                at: if inside.is_empty() {
                    twice.at
                } else {
                    format!("{inside} / {}", twice.at)
                },
            })
        })
}

/// What the reactor tells of a value it did not write. The program is told from the window's
/// queue once the write has returned: the reactor is inside the drawing's call when it tells, and
/// the program's callback may send.
pub(crate) fn heard(refused: windows_reactor::Refused) {
    let first = HEARD.with_borrow_mut(|heard| {
        heard.push(slip(refused, ""));
        heard.len() == 1
    });
    if first {
        crate::windows::xaml::put(tell);
    }
}

fn tell() {
    for slip in HEARD.take() {
        told::now(Told::Slip(slip));
    }
}

/// A view the layer draws inside one of its components, standing for `what`: read with the
/// drawing where the drawing is read, since a component's own view is drawn only once it is
/// applied. One out of sight, such as a deck's part not in front, is read for its values alone.
pub(crate) fn inside(what: impl FnOnce() -> String, view: &View, in_sight: bool) {
    INSIDE.with_borrow_mut(|inside| {
        if let Some(inside) = inside {
            inside.push((what(), view.clone(), in_sight));
        }
    });
}

/// Whether a drawing is being read: a component that draws its view only once applied makes
/// one to read only then.
pub(crate) fn reading() -> bool {
    INSIDE.with_borrow(Option::is_some)
}

/// Puts back what the thread held for reading, also where the drawing unwinds.
struct Reading(Option<Vec<(String, View, bool)>>);

impl Drop for Reading {
    fn drop(&mut self) {
        INSIDE.set(self.0.take());
    }
}

/// The slips of the values `draw`'s window declares outside their range, in its content, its
/// visuals and the views it drew inside the layer's components, and of the controls in sight in
/// them that a person reaches with no name a screen reader can say, after the slips `draw` gives.
pub(crate) fn read(draw: impl FnOnce() -> (Window, Vec<Slip>)) -> Vec<Slip> {
    let reading = Reading(INSIDE.replace(Some(Vec::new())));
    let (window, mut slips) = draw();
    let inside = INSIDE.take().unwrap_or_default();
    drop(reading);
    slips.extend(
        windows_reactor::refused(&window.content)
            .into_iter()
            .map(|refused| slip(refused, "")),
    );
    slips.extend(crate::windows::nameless::read(&window.content, ""));
    slips.extend(named_twice(&window.content, ""));
    for (what, view, in_sight) in inside {
        slips.extend(
            windows_reactor::refused(&view)
                .into_iter()
                .map(|refused| slip(refused, &what)),
        );
        if in_sight {
            slips.extend(crate::windows::nameless::read(&view, &what));
            slips.extend(named_twice(&view, &what));
        }
    }
    if let Some(visuals) = &window.visuals {
        slips.extend(
            windows_reactor::refused_visuals(visuals)
                .into_iter()
                .map(|refused| slip(refused, "")),
        );
    }
    slips
}

#[cfg(test)]
mod tests {
    use crate::logic::{AccessKeyTaken, Slip};
    use windows_reactor::{Button, Flyout, FlyoutExt as _, StackPanel, TabView, TabViewItem, View};

    use crate::windows::window::Window;
    use crate::windows::{Messages, slips};

    /// The letters one drawing of `view` names twice, as `slips` tells them.
    fn twice(view: impl Fn() -> View) -> Vec<AccessKeyTaken> {
        slips(&(), |(), _: &Messages<()>| Window::new(view()))
            .into_iter()
            .filter_map(|slip| match slip {
                Slip::AccessKeyTaken(taken) => Some(taken),
                _ => None,
            })
            .collect()
    }

    fn press(words: &str, letter: char) -> View {
        Button::new().content(words).access_key(letter).into()
    }

    #[test]
    fn a_letter_named_twice_in_a_scope_is_told_of_the_second_whatever_its_case() {
        let told = twice(|| {
            StackPanel::new()
                .children(vec![
                    press("Keep for later", 'k'),
                    press("Send reminder", 'K'),
                ])
                .into()
        });
        assert_eq!(
            told,
            [AccessKeyTaken {
                letter: 'K',
                control: "Button".to_owned(),
                at: "StackPanel.Children[1] / Button".to_owned(),
            }]
        );
    }

    #[test]
    fn a_flyout_names_its_letters_in_a_scope_of_its_own() {
        let told = twice(|| {
            StackPanel::new()
                .children(vec![
                    press("Copy", 'C'),
                    Button::new().content("More").flyout_with(Flyout::rich(
                        StackPanel::new()
                            .children(vec![press("Cancel visit", 'C'), press("Call client", 'C')]),
                    )),
                ])
                .into()
        });
        let ats: Vec<&str> = told.iter().map(|taken| taken.at.as_str()).collect();
        assert_eq!(
            ats,
            ["StackPanel.Children[1] / Button.Flyout / StackPanel.Children[1] / Button"]
        );
    }

    #[test]
    fn a_tab_not_chosen_names_nothing_in_sight() {
        let told = twice(|| {
            StackPanel::new()
                .children(vec![
                    press("Today's list", 'T'),
                    TabView::new()
                        .selected_index(0)
                        .tab_items(vec![
                            View::from(TabViewItem::new().header("Day").content(press("Day", 'D'))),
                            View::from(
                                TabViewItem::new()
                                    .header("Week")
                                    .content(press("Take", 'T')),
                            ),
                        ])
                        .into(),
                ])
                .into()
        });
        assert_eq!(told, []);
    }
}
