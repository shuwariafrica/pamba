// Pamba's addition: text she reads can be selected, and text inside what takes her press cannot.
//! WinUI's selectable text takes the pointer's press for itself, so a press, a tab or a list's row
//! whose words could be selected would not answer a press on its words. Whether something takes the
//! press where a declaration stands is told down the tree as components are expanded, in the
//! environment each keeps, so that one drawn again on its own still knows where it stands.

use super::*;
use std::borrow::Cow;

/// What an environment holds where something around takes her press. No context a program makes has
/// this identity: theirs begin at 1.
const TAKEN: ContextId = ContextId(0);

/// Whether something around takes her press where `environment` holds.
pub(super) fn taken(environment: &ContextEnvironment) -> bool {
    environment.contains_key(&TAKEN)
}

/// `environment` where something takes her press, or where nothing does.
pub(super) fn where_taken(
    environment: &ContextEnvironment,
    now: bool,
) -> Cow<'_, ContextEnvironment> {
    if taken(environment) == now {
        return Cow::Borrowed(environment);
    }
    let mut environment = Rc::clone(environment);
    let provided = Rc::make_mut(&mut environment);
    if now {
        provided.insert(
            TAKEN,
            ContextValue {
                equals: |_, _| true,
                value: Rc::new(()),
            },
        );
    } else {
        provided.remove(&TAKEN);
    }
    Cow::Owned(environment)
}

/// Whether `declaration` has a handler of its own for her press.
fn hears_the_pointer(declaration: &Declaration) -> bool {
    declaration.events.iter().any(|event| {
        matches!(
            event.id,
            EventId::PointerPressed | EventId::PointerReleased | EventId::DoubleTapped
        )
    })
}

/// Whether what `declaration` holds in `relation` stands inside something that takes her press: a
/// press, an item she chooses or opens, a field's heading, or an element with a handler of its own
/// for the pointer.
pub(super) fn takes(declaration: &Declaration, relation: RelationId) -> bool {
    use ObjectType as K;
    let hears = |id: EventId| declaration.events.iter().any(|event| event.id == id);
    if hears_the_pointer(declaration) {
        return true;
    }
    match declaration.kind {
        K::Button
        | K::RepeatButton
        | K::ToggleButton
        | K::HyperlinkButton
        | K::DropDownButton
        | K::SplitButton
        | K::CheckBox
        | K::RadioButton
        | K::ToggleSwitch
        | K::ToolTip
        | K::NavigationViewItem
        | K::TreeNode
        | K::ListBoxItem
        | K::ListViewItem
        | K::GridViewItem => true,
        K::ListBox | K::GridView | K::FlipView => relation == RelationId::Items,
        // A list she neither chooses from nor opens an item of is a list she reads.
        K::ListView => {
            relation == RelationId::Items
                && (hears(EventId::ItemInvoked)
                    || declaration
                        .properties
                        .iter()
                        .find(|property| property.id == PropertyId::SelectionMode)
                        .is_none_or(|property| {
                            property.value != ListViewSelectionMode::None.property_value()
                        }))
        }
        K::NavigationView => false,
        // A field's heading, whose press goes to the field, and an expander's, which opens it.
        _ => relation == RelationId::Header,
    }
}

/// Where `environment` holds, text inside what takes her press is not selectable, whatever its
/// declaration asks.
pub(super) fn settle(declaration: &mut Cow<'_, Declaration>, environment: &ContextEnvironment) {
    if !matches!(
        declaration.kind,
        ObjectType::TextBlock | ObjectType::RichTextBlock
    ) || !(taken(environment) || hears_the_pointer(declaration))
    {
        return;
    }
    let selection = |property: &Property| property.id == PropertyId::IsTextSelectionEnabled;
    if declaration
        .properties
        .iter()
        .any(|property| selection(property) && property.value == PropertyValue::Bool(true))
    {
        declaration.to_mut().properties.upsert(
            selection,
            Property {
                id: PropertyId::IsTextSelectionEnabled,
                value: PropertyValue::Bool(false),
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether `text`, declared in `relation` of `holder`, can be selected.
    fn selects(holder: impl Into<View>, relation: RelationId, text: impl Into<View>) -> bool {
        let holder = holder.into().0.object();
        let within =
            where_taken(&ContextEnvironment::default(), takes(&holder, relation)).into_owned();
        let text = text.into().0.object();
        let mut text = Cow::Borrowed(&text);
        settle(&mut text, &within);
        text.properties.iter().any(|property| {
            property.id == PropertyId::IsTextSelectionEnabled
                && property.value == PropertyValue::Bool(true)
        })
    }

    fn words() -> TextBlock {
        TextBlock::new().text("Therapeutic Massage")
    }

    #[test]
    fn text_she_reads_selects_unasked_and_not_where_its_drawing_says_so() {
        assert!(selects(Border::new(), RelationId::Content, words()));
        assert!(selects(
            StackPanel::new(),
            RelationId::Children,
            RichTextBlock::new()
        ));
        assert!(!selects(
            Border::new(),
            RelationId::Content,
            words().is_text_selection_enabled(false)
        ));
    }

    #[test]
    fn a_presss_words_never_select_whatever_their_drawing_asks() {
        let presses: [View; 9] = [
            Button::new().into(),
            RepeatButton::new().into(),
            ToggleButton::new().into(),
            HyperlinkButton::new().into(),
            DropDownButton::new().into(),
            SplitButton::new().into(),
            CheckBox::new().into(),
            RadioButton::new().into(),
            ToggleSwitch::new().into(),
        ];
        for press in presses {
            let kind = press.0.as_object().kind;
            assert!(
                !selects(
                    press,
                    RelationId::Content,
                    words().is_text_selection_enabled(true)
                ),
                "{kind:?}'s words take its press"
            );
        }
    }

    #[test]
    fn a_heading_that_takes_a_press_does_not_select_and_what_stands_under_it_does() {
        for field in [
            View::from(TextBox::new()),
            NumberBox::new().into(),
            ComboBox::new().into(),
            Expander::new().into(),
        ] {
            let kind = field.0.as_object().kind;
            assert!(
                !selects(field, RelationId::Header, words()),
                "{kind:?}'s heading takes its press"
            );
        }
        assert!(selects(Expander::new(), RelationId::Content, words()));
        assert!(selects(ListView::new(), RelationId::Header, words()));
    }

    #[test]
    fn a_row_she_chooses_or_opens_does_not_select_and_a_row_she_only_reads_does() {
        assert!(!selects(ListView::new(), RelationId::Items, words()));
        let read = || ListView::new().selection_mode(ListViewSelectionMode::None);
        assert!(selects(read(), RelationId::Items, words()));
        assert!(!selects(
            read().on_item_invoked(|_: ItemInvokedInfo| {}),
            RelationId::Items,
            words()
        ));
    }

    #[test]
    fn text_inside_an_element_that_hears_the_pointer_does_not_select() {
        assert!(!selects(
            Border::new().on_pointer_pressed(|_: PointerEventInfo| {}),
            RelationId::Content,
            words()
        ));
    }

    #[test]
    fn what_opens_over_the_window_from_a_press_is_read_as_the_window_is() {
        let pressed = where_taken(&ContextEnvironment::default(), true).into_owned();
        assert!(taken(&pressed));
        assert!(!taken(&where_taken(&pressed, false)));
    }
}
