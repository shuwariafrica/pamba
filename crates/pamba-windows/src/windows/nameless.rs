//! Controls of a drawing a person reaches with no name a screen reader can say, read by [`slips`]
//! and never at a drawing on her desk: the read walks the whole drawing.
//!
//! [`slips`]: crate::windows::slips

use crate::logic::{Nameless, Slip, Within};

use windows_reactor::View;

/// The slips of the nameless controls `view` draws, where it stands inside what `inside` says.
pub(crate) fn read(view: &View, inside: &str) -> impl Iterator<Item = Slip> {
    let inside = inside.to_owned();
    windows_reactor::nameless(view)
        .into_iter()
        .map(move |found| slip(found, &inside))
}

fn slip(found: windows_reactor::Nameless, inside: &str) -> Slip {
    let control = match found
        .automation_id
        .as_deref()
        .and_then(crate::windows::named::name_of)
    {
        Some(name) => format!("{} {name}", found.element),
        None => found.element,
    };
    let within = found
        .around
        .into_iter()
        .find_map(|around| match around.said {
            Some(said) => Some(Within::Said(said)),
            None => around
                .automation_id
                .as_deref()
                .and_then(crate::windows::named::name_of)
                .map(Within::Named),
        });
    let at = if inside.is_empty() {
        found.at
    } else {
        format!("{inside} / {}", found.at)
    };
    Slip::Nameless(Nameless {
        control,
        at,
        within,
    })
}

#[cfg(test)]
mod tests {
    use crate::logic::{Nameless, Slip, Within};
    use windows_reactor::{Border, Button, Callback, StackPanel, TextBlock, TextBox, View};

    use crate::windows::acts::{act, act_row};
    use crate::windows::choice::choice_group;
    use crate::windows::deck::{Part, deck};
    use crate::windows::lines::fact_line;
    use crate::windows::named::Nameable as _;
    use crate::windows::window::Window;
    use crate::windows::{Messages, slips};

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Place {
        Form,
        Amount,
    }

    /// The nameless controls of one drawing of `view`, as `slips` tells them.
    fn told(view: impl Fn() -> View) -> Vec<Nameless> {
        slips(&(), |(), _: &Messages<()>| Window::new(view()))
            .into_iter()
            .filter_map(|slip| match slip {
                Slip::Nameless(nameless) => Some(nameless),
                _ => None,
            })
            .collect()
    }

    fn controls(view: impl Fn() -> View) -> Vec<String> {
        told(view)
            .into_iter()
            .map(|nameless| nameless.control)
            .collect()
    }

    #[test]
    fn a_nameless_box_is_told_within_the_nearest_name_a_screen_reader_says() {
        let told = told(|| {
            Border::new()
                .automation_name("Count the drawer")
                .content(StackPanel::new().children((TextBox::new(),)))
                .into()
        });
        assert_eq!(
            told,
            [Nameless {
                control: "TextBox".to_owned(),
                at: "Border.Content / StackPanel.Children[0] / TextBox".to_owned(),
                within: Some(Within::Said("Count the drawer".to_owned())),
            }]
        );
    }

    #[test]
    fn a_control_the_program_named_is_told_by_its_name_and_within_its_named_holder() {
        let told = told(|| {
            Border::new()
                .content(StackPanel::new().children((TextBox::new().named(Place::Amount),)))
                .named(Place::Form)
        });
        let [nameless] = told.as_slice() else {
            panic!("one nameless box: {told:?}");
        };
        assert_eq!(nameless.control, "TextBox Amount");
        assert_eq!(nameless.within, Some(Within::Named("Form".to_owned())));
    }

    #[test]
    fn a_named_control_is_not_told() {
        assert_eq!(
            controls(|| TextBox::new().header("Amount").into()),
            Vec::<String>::new()
        );
        assert_eq!(
            controls(|| Button::new().content("Pay").into()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn of_a_deck_only_the_part_in_front_is_read() {
        let view = |front: &'static str| {
            move || -> View {
                deck(
                    front,
                    [
                        Part::new("day", Button::new()),
                        Part::new("sale", Button::new().content("Pay")),
                    ],
                )
                .into()
            }
        };
        assert_eq!(controls(view("sale")), Vec::<String>::new());
        let told = told(view("day"));
        let [nameless] = told.as_slice() else {
            panic!("the front part's nameless button alone: {told:?}");
        };
        assert!(
            nameless.at.starts_with("Deck part \"day\" / "),
            "{}",
            nameless.at
        );
    }

    #[test]
    fn an_act_with_no_words_in_a_row_is_told() {
        let row = |words: &'static str| {
            move || -> View {
                act_row([
                    act("Pay", Callback::new(|()| {})),
                    act(words, Callback::new(|()| {})),
                ])
                .into()
            }
        };
        assert_eq!(controls(row("Refund")), Vec::<String>::new());
        assert_eq!(controls(row(" ")), ["AppBarButton"]);
        // An act's own name is what a screen reader says; an empty one leaves its words.
        let named = |words: &'static str, name: &'static str| {
            move || -> View {
                act_row([act(words, Callback::new(|()| {})).automation_name(name)]).into()
            }
        };
        assert_eq!(controls(named(" ", "Pay")), Vec::<String>::new());
        assert_eq!(controls(named("Pay", "")), Vec::<String>::new());
        assert_eq!(controls(named("Pay", " ")), ["AppBarButton"]);
        let told = told(row(""));
        assert!(
            told.iter()
                .all(|nameless| nameless.at.starts_with("Act row / ")),
            "{told:?}"
        );
    }

    #[test]
    fn a_choice_with_no_words_in_a_group_is_told() {
        assert_eq!(
            controls(|| choice_group([(1, "Cash"), (2, " ")])
                .automation_name("Tender")
                .into()),
            ["RadioButtons item 2"]
        );
        assert_eq!(
            controls(|| choice_group([(1, "Cash"), (2, "Card")]).into()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_nameless_part_of_a_fact_line_is_told() {
        let line = || -> View {
            fact_line(
                TextBlock::new().text("Total"),
                TextBlock::new().text("5,000"),
                [Button::new().into()],
            )
            .into()
        };
        let told = told(line);
        let [nameless] = told.as_slice() else {
            panic!("the line's nameless button alone: {told:?}");
        };
        assert!(nameless.at.starts_with("Fact line / "), "{}", nameless.at);
    }
}
