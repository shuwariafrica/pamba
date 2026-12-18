// Pamba's addition to windows-reactor: the read of a declaration for whether the control or the
// place an ask for the keyboard names can take it, as the declaration itself states.
use super::*;

/// Why the control or the place an ask names cannot take the keyboard, as its declaration states.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unable {
    /// It is declared not enabled, or stands inside a control that is, which `at` names.
    Disabled {
        /// Where in the declaration the control declared not enabled stands, from the root.
        at: String,
    },
    /// It stands where nothing is in sight: inside a collapsed expander, a closed pane, tip or
    /// bar, a combo box's closed list, or a tab, pivot or flip view item not shown, which `at`
    /// names.
    OutOfSight {
        /// Where in the declaration the thing that keeps it out of sight stands, from the root.
        at: String,
    },
    /// It takes the keyboard only through what it holds, as a place or a border that is no tab stop
    /// does, and nothing inside it takes the keyboard.
    NothingInside,
}

/// Why what `view` declares with `reference` cannot take the keyboard, where the declaration says
/// so; `None` where it can, or where `view` declares nothing with `reference`. A component's own
/// view is drawn when the component is, and is not read here.
pub fn unable(view: &View, reference: &ElementRef) -> Option<Unable> {
    let mut reading = Reading {
        reference: reference.identity(),
        disabled: Vec::new(),
        hidden: Vec::new(),
        found: None,
    };
    reading.node(&view.0, "");
    reading.found.flatten()
}

struct Reading {
    reference: usize,
    /// Where each enclosing control declared not enabled stands, outermost first.
    disabled: Vec<String>,
    /// Where each enclosing thing that keeps its content out of sight stands, outermost first.
    hidden: Vec<String>,
    /// Once the declaration with the reference is read: why it cannot take the keyboard, if so.
    found: Option<Option<Unable>>,
}

fn property(declaration: &Declaration, id: PropertyId) -> Option<&PropertyValue> {
    declaration
        .properties
        .as_slice()
        .iter()
        .find(|property| property.id == id)
        .map(|property| &property.value)
}

/// Whether `declaration` declares the flag `id` false; a flag it does not declare holds its default,
/// which for being enabled and being a tab stop is true.
fn declared_false(declaration: &Declaration, id: PropertyId) -> bool {
    matches!(property(declaration, id), Some(PropertyValue::Bool(false)))
}

/// Whether a relation of `kind` is in sight, with `declaration`'s state.
fn shown(kind: ObjectType, declaration: &Declaration, id: RelationId) -> bool {
    let flag = |id| matches!(property(declaration, id), Some(PropertyValue::Bool(true)));
    match (kind, id) {
        (ObjectType::Expander, RelationId::Content) => flag(PropertyId::IsExpanded),
        (ObjectType::SplitView, RelationId::Pane) => flag(PropertyId::IsPaneOpen),
        (ObjectType::TreeNode, RelationId::Children) => flag(PropertyId::Expanded),
        (ObjectType::InfoBar | ObjectType::TeachingTip, _) => flag(PropertyId::IsOpen),
        (ObjectType::ComboBox, _) => false,
        _ => true,
    }
}

/// Of a control that shows one of its items, which: its selection, else the first.
fn selected(declaration: &Declaration) -> usize {
    match property(declaration, PropertyId::SelectedIndex) {
        Some(PropertyValue::SelectionIndex(Some(index))) => *index,
        _ => 0,
    }
}

/// Whether a kind takes the keyboard where it is enabled, in sight and a tab stop: what a person
/// acts on or types into, and a border made a tab stop.
fn takes_keyboard(declaration: &Declaration) -> bool {
    use ObjectType as K;
    match declaration.kind {
        K::Button
        | K::RepeatButton
        | K::ToggleButton
        | K::HyperlinkButton
        | K::DropDownButton
        | K::SplitButton
        | K::CheckBox
        | K::RadioButton
        | K::RadioButtons
        | K::ListBoxItem
        | K::ListViewItem
        | K::GridViewItem
        | K::NavigationViewItem
        | K::Expander
        | K::ToggleSwitch
        | K::Slider
        | K::CalendarDatePicker
        | K::TextBox
        | K::PasswordBox
        | K::RichEditBox
        | K::AutoSuggestBox
        | K::NumberBox
        | K::ComboBox
        | K::RatingControl
        | K::AppBarButton
        | K::TabViewItem
        | K::PivotItem
        | K::MenuBarItem
        | K::SelectorBarItem
        | K::TreeNode
        | K::DataItem
        | K::DatePicker
        | K::TimePicker
        | K::ColorPicker
        | K::CalendarView
        | K::ListView
        | K::GridView
        | K::ListBox
        | K::TreeView => true,
        K::Border => matches!(
            property(declaration, PropertyId::IsTabStop),
            Some(PropertyValue::Bool(true))
        ),
        _ => false,
    }
}

impl Reading {
    fn node(&mut self, node: &DeclaredNode, at: &str) {
        if self.found.is_some() {
            return;
        }
        match node {
            DeclaredNode::Object(declaration) => self.declaration(declaration, at),
            DeclaredNode::Component { .. } => {}
            DeclaredNode::Provider(provider) => self.node(&provider.child, at),
        }
    }

    fn declaration(&mut self, declaration: &Declaration, at: &str) {
        let kind = declaration.kind;
        let here = join(at, &format!("{kind:?}"));
        let disabled = declared_false(declaration, PropertyId::IsEnabled);
        if disabled {
            self.disabled.push(here.clone());
        }
        if declaration
            .reference
            .as_ref()
            .is_some_and(|reference| reference.identity() == self.reference)
        {
            self.found = Some(self.judge(declaration));
        } else {
            self.inside(declaration, &here);
        }
        if disabled {
            self.disabled.pop();
        }
    }

    /// Why the declaration asked for cannot take the keyboard, from what encloses it and what it
    /// declares.
    fn judge(&self, declaration: &Declaration) -> Option<Unable> {
        if let Some(at) = self.disabled.first() {
            return Some(Unable::Disabled { at: at.clone() });
        }
        if let Some(at) = self.hidden.first() {
            return Some(Unable::OutOfSight { at: at.clone() });
        }
        if takes_keyboard(declaration) {
            return None;
        }
        // A place: Windows hands the ask to the first thing inside it that takes the keyboard.
        let mut inner = Self {
            reference: 0,
            disabled: Vec::new(),
            hidden: Vec::new(),
            found: None,
        };
        (!inner.any_taker(declaration)).then_some(Unable::NothingInside)
    }

    /// Whether anything inside `declaration` takes the keyboard as declared.
    fn any_taker(&mut self, declaration: &Declaration) -> bool {
        let mut found = false;
        self.each_shown(declaration, &mut |reading, child| {
            if !found {
                found = reading.taker(child);
            }
        });
        found
    }

    fn taker(&mut self, node: &DeclaredNode) -> bool {
        match node {
            DeclaredNode::Object(declaration) => {
                if declared_false(declaration, PropertyId::IsEnabled) {
                    return false;
                }
                if takes_keyboard(declaration) {
                    return true;
                }
                self.any_taker(declaration)
            }
            // A component's view is not read: what it draws may take the keyboard.
            DeclaredNode::Component { .. } => true,
            DeclaredNode::Provider(provider) => self.taker(&provider.child),
        }
    }

    /// Reads what `declaration` holds, keeping out of sight what it does not show.
    fn inside(&mut self, declaration: &Declaration, here: &str) {
        let kind = declaration.kind;
        let one_shown = matches!(
            kind,
            ObjectType::Pivot | ObjectType::TabView | ObjectType::FlipView
        );
        let shown_item = selected(declaration);
        for relation in declaration.relations.as_slice() {
            let hides = !shown(kind, declaration, relation.id);
            if hides {
                self.hidden.push(here.to_owned());
            }
            match &relation.value {
                RelationValue::One(Some(child)) => {
                    self.node(child, &format!("{here}.{:?}", relation.id));
                }
                RelationValue::One(None) => {}
                RelationValue::Many(children) => {
                    for (index, child) in children.iter().enumerate() {
                        let item_hidden = one_shown && index != shown_item;
                        if item_hidden {
                            self.hidden.push(here.to_owned());
                        }
                        self.node(child, &format!("{here}.{:?}[{index}]", relation.id));
                        if item_hidden {
                            self.hidden.pop();
                        }
                    }
                }
            }
            if hides {
                self.hidden.pop();
            }
        }
        if let Some(attachments) = &declaration.attachments
            && let Some(dialog) = &attachments.content_dialog
        {
            if !dialog.open {
                self.hidden.push(here.to_owned());
            }
            self.declaration(&dialog.declaration, &format!("{here}.ContentDialog"));
            if !dialog.open {
                self.hidden.pop();
            }
        }
    }

    /// Calls `each` with each child `declaration` shows.
    fn each_shown(
        &mut self,
        declaration: &Declaration,
        each: &mut dyn FnMut(&mut Self, &DeclaredNode),
    ) {
        let kind = declaration.kind;
        let one_shown = matches!(
            kind,
            ObjectType::Pivot | ObjectType::TabView | ObjectType::FlipView
        );
        let shown_item = selected(declaration);
        for relation in declaration.relations.as_slice() {
            if !shown(kind, declaration, relation.id) {
                continue;
            }
            match &relation.value {
                RelationValue::One(Some(child)) => each(self, child),
                RelationValue::One(None) => {}
                RelationValue::Many(children) => {
                    for (index, child) in children.iter().enumerate() {
                        if !one_shown || index == shown_item {
                            each(self, child);
                        }
                    }
                }
            }
        }
    }
}

fn join(at: &str, step: &str) -> String {
    if at.is_empty() {
        step.to_owned()
    } else {
        format!("{at} / {step}")
    }
}
