// Pamba's addition to windows-reactor: the read of a declaration for each control a person reaches
// that has no name a screen reader can say, as Windows names each kind from what it is given.
use super::*;

/// A control a declaration draws where a person reaches it, as one she acts on or reads as an
/// item or as one that takes the keyboard, that has no name a screen reader can say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nameless {
    /// The control's kind, such as `TextBox`; an item a control makes from a string it is given,
    /// as `RadioButtons` does, is `RadioButtons item 2`, counted from 1.
    pub element: String,
    /// The automation identifier the declaration gives the control, where it gives one.
    pub automation_id: Option<Rc<str>>,
    /// Where in the declaration the control stands, from the declaration's root, as
    /// [`Refused::at`] says it.
    pub at: String,
    /// What stands around the control, nearest first, as far as the first that has a name a screen
    /// reader can say.
    pub around: Vec<Around>,
}

/// An element around a [`Nameless`] control that has a name, or an automation identifier a layer
/// above may know as a name of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Around {
    /// The name a screen reader says for it, where it has one.
    pub said: Option<String>,
    /// Its automation identifier, where the declaration gives one.
    pub automation_id: Option<Rc<str>>,
}

/// Whether `name` says anything: a name of spaces alone, or of private-use characters alone, which
/// an icon font draws its glyphs with and a screen reader has no word for, says nothing.
#[must_use]
pub fn says_something(name: &str) -> bool {
    name.chars()
        .any(|character| !character.is_whitespace() && !private_use(character))
}

fn private_use(character: char) -> bool {
    matches!(
        u32::from(character),
        0xE000..=0xF8FF | 0xF_0000..=0xF_FFFD | 0x10_0000..=0x10_FFFD
    )
}

/// Each control `view` declares where a person reaches it with no name a screen reader can say, in
/// the declaration's order. A control out of sight is not reached: inside a collapsed expander, a
/// closed pane, flyout, menu, tip or bar, a tab or pivot item not selected, a flip view's item not
/// shown, or a closed dialog. A control scrolled out of view is reached, and so is one that is not
/// enabled, which a screen reader reads as dimmed. A component's own view is drawn when the
/// component is, and is not read here.
pub fn nameless(view: &View) -> Vec<Nameless> {
    let mut reading = Reading {
        around: Vec::new(),
        found: Vec::new(),
    };
    reading.node(&view.0, "");
    reading.found
}

struct Reading {
    /// What stands around the node being read, outermost first.
    around: Vec<Around>,
    found: Vec<Nameless>,
}

/// How a kind takes part in what a person reaches.
enum Reached {
    /// A control she reaches, named as `Named` says.
    Control(Named),
    /// A control Windows always names itself.
    NamedByWindows,
    /// Not a control she reaches; it holds what it holds.
    Holder,
}

/// Where Windows takes a reached control's name from, after an automation name the declaration
/// gives, which comes first for every kind.
enum Named {
    /// The automation name alone.
    Automation,
    /// The text of its content.
    Content,
    /// The text of its header.
    Header,
    /// The text of its header, else its placeholder text.
    HeaderOrPlaceholder,
    /// A string property: a label, header, title or text.
    Property(PropertyId),
}

fn reached(kind: ObjectType, declaration: &Declaration) -> Reached {
    use ObjectType as K;
    match kind {
        K::Button
        | K::RepeatButton
        | K::ToggleButton
        | K::HyperlinkButton
        | K::DropDownButton
        | K::SplitButton
        | K::CheckBox
        | K::RadioButton
        | K::ListBoxItem
        | K::ListViewItem
        | K::GridViewItem
        | K::NavigationViewItem => Reached::Control(Named::Content),
        K::Expander
        | K::ToggleSwitch
        | K::Slider
        | K::CalendarDatePicker
        | K::TabViewItem => Reached::Control(Named::Header),
        K::TextBox | K::PasswordBox | K::RichEditBox | K::AutoSuggestBox => {
            Reached::Control(Named::HeaderOrPlaceholder)
        }
        K::NumberBox | K::ComboBox | K::RatingControl => Reached::Control(Named::Automation),
        K::AppBarButton => Reached::Control(Named::Property(PropertyId::Label)),
        K::PivotItem => Reached::Control(Named::Property(PropertyId::Header)),
        K::MenuBarItem => Reached::Control(Named::Property(PropertyId::Title)),
        K::SelectorBarItem | K::TreeNode | K::DataItem => {
            Reached::Control(Named::Property(PropertyId::Text))
        }
        // A border made a tab stop takes the keyboard, and Windows gives it no name of its content.
        K::Border | K::Custom(_) if flag(declaration, PropertyId::IsTabStop) => {
            Reached::Control(Named::Automation)
        }
        K::DatePicker | K::TimePicker | K::ColorPicker | K::CalendarView => {
            Reached::NamedByWindows
        }
        K::TextBlock
        | K::Border
        | K::Grid
        | K::StackPanel
        | K::Flow
        | K::Custom(_)
        | K::Landmark
        | K::Canvas
        | K::ScrollViewer
        | K::Viewbox
        | K::TitleBar
        | K::TreeView
        | K::ListView
        | K::BreadcrumbBar
        | K::VariableSizedWrapGrid
        | K::NavigationView
        | K::SplitView
        | K::ProgressBar
        | K::RadioButtons
        | K::ItemsRepeater
        | K::InfoBadge
        | K::InfoBar
        | K::PersonPicture
        | K::ScrollView
        | K::Image
        | K::ProgressRing
        | K::ListBox
        | K::Rectangle
        | K::Ellipse
        | K::Line
        | K::SymbolIcon
        | K::ImageIcon
        | K::FontIcon
        | K::BitmapIcon
        | K::PathIcon
        | K::Pivot
        | K::FlipView
        | K::SelectorBar
        | K::TabView
        | K::TeachingTip
        | K::CommandBar
        | K::AppBarSeparator
        | K::MenuBar
        | K::ToolTip
        | K::ContentDialog
        | K::GridView
        | K::RelativePanel
        | K::RichTextBlock
        // A web view's name is its document's, which no declaration holds.
        | K::WebView2
        | K::SwapChainPanel
        | K::SystemBackdropElement => Reached::Holder,
    }
}

pub(crate) fn property(declaration: &Declaration, id: PropertyId) -> Option<&PropertyValue> {
    declaration
        .properties
        .as_slice()
        .iter()
        .find(|property| property.id == id)
        .map(|property| &property.value)
}

fn string(declaration: &Declaration, id: PropertyId) -> Option<&str> {
    match property(declaration, id) {
        Some(PropertyValue::String(text)) => Some(text),
        _ => None,
    }
}

fn flag(declaration: &Declaration, id: PropertyId) -> bool {
    matches!(property(declaration, id), Some(PropertyValue::Bool(true)))
}

fn relation(declaration: &Declaration, id: RelationId) -> Option<&RelationValue> {
    declaration
        .relations
        .as_slice()
        .iter()
        .find(|relation| relation.id == id)
        .map(|relation| &relation.value)
}

/// The text Windows names a control by from what `node` draws: a text block's text.
fn text(node: &DeclaredNode) -> Option<String> {
    match node {
        DeclaredNode::Object(declaration) if declaration.kind == ObjectType::TextBlock => {
            string(declaration, PropertyId::Text).map(str::to_owned)
        }
        DeclaredNode::Provider(provider) => text(&provider.child),
        DeclaredNode::Object(_) | DeclaredNode::Component { .. } => None,
    }
}

fn related_text(declaration: &Declaration, id: RelationId) -> Option<String> {
    match relation(declaration, id) {
        Some(RelationValue::One(Some(node))) => text(node),
        _ => None,
    }
}

/// A tab whose header is words alone, called by them and saying them in its tooltip, unless it is
/// given a name or a tooltip of its own: WinUI does both only for a header that is a string, and
/// calls a tab headed by an element by the element's kind.
pub(crate) fn tab_said(mut tab: Declaration) -> Declaration {
    let Some(words) = related_text(&tab, RelationId::Header) else {
        return tab;
    };
    if string(&tab, PropertyId::AutomationName).is_none() {
        tab.properties.upsert(
            |property| property.id == PropertyId::AutomationName,
            Property {
                id: PropertyId::AutomationName,
                value: PropertyValue::String(Rc::from(words.as_str())),
            },
        );
    }
    let attachments = tab.attachments.get_or_insert_with(Default::default);
    if attachments.tooltip.is_none() && !words.is_empty() {
        attachments.tooltip = Some(DeclaredTooltip {
            content: Box::new(View::from(words).0),
            placement: TooltipPlacement::Top,
        });
    }
    tab
}

/// The name a screen reader says for the control `declaration` declares, read as `named` says:
/// none where the declaration gives no words, whatever Windows fills in, such as a tree node's
/// "TreeViewNode".
fn said(declaration: &Declaration, named: &Named) -> Option<String> {
    if let Some(name) = string(declaration, PropertyId::AutomationName) {
        return Some(name.to_owned());
    }
    match named {
        Named::Automation => None,
        Named::Content => related_text(declaration, RelationId::Content),
        Named::Header => related_text(declaration, RelationId::Header),
        Named::HeaderOrPlaceholder => related_text(declaration, RelationId::Header)
            .or_else(|| string(declaration, PropertyId::PlaceholderText).map(str::to_owned)),
        Named::Property(id) => string(declaration, *id).map(str::to_owned),
    }
}

/// Whether a relation of `kind` is in sight, with `declaration`'s state: what a collapsed expander
/// or a closed pane holds is not.
pub(crate) fn shown(kind: ObjectType, declaration: &Declaration, id: RelationId) -> bool {
    match (kind, id) {
        (ObjectType::Expander, RelationId::Content) => flag(declaration, PropertyId::IsExpanded),
        (ObjectType::SplitView, RelationId::Pane) => flag(declaration, PropertyId::IsPaneOpen),
        (ObjectType::TreeNode, RelationId::Children) => flag(declaration, PropertyId::Expanded),
        (ObjectType::InfoBar | ObjectType::TeachingTip, _) => flag(declaration, PropertyId::IsOpen),
        // A combo box's items stand in its drop-down, closed until she opens it.
        (ObjectType::ComboBox, _) => false,
        _ => true,
    }
}

/// Of a control that shows one of its items, which: its selection, else the first.
pub(crate) fn selected(declaration: &Declaration) -> usize {
    match property(declaration, PropertyId::SelectedIndex) {
        Some(PropertyValue::SelectionIndex(Some(index))) => *index,
        _ => 0,
    }
}

impl Reading {
    fn node(&mut self, node: &DeclaredNode, at: &str) {
        match node {
            DeclaredNode::Object(declaration) => self.declaration(declaration, at, true),
            DeclaredNode::Component { .. } => {}
            DeclaredNode::Provider(provider) => self.node(&provider.child, at),
        }
    }

    /// Reads `declaration`; `whole` is false for a tab or pivot item not selected, whose header is
    /// in sight and whose content is not.
    fn declaration(&mut self, declaration: &Declaration, at: &str, whole: bool) {
        let kind = declaration.kind;
        let here = join(at, &format!("{kind:?}"));
        let automation_id = string(declaration, PropertyId::AutomationId).map(Rc::from);
        let said = match reached(kind, declaration) {
            Reached::Control(named) => {
                let said = said(declaration, &named);
                if !said.as_deref().is_some_and(says_something) {
                    self.tell(format!("{kind:?}"), automation_id.clone(), &here);
                }
                said
            }
            Reached::NamedByWindows => None,
            Reached::Holder => string(declaration, PropertyId::AutomationName).map(str::to_owned),
        };
        self.around.push(Around {
            said: said.filter(|said| says_something(said)),
            automation_id,
        });
        if whole {
            self.items(kind, declaration, &here);
            self.relations(kind, declaration, &here);
            if let Some(attachments) = &declaration.attachments
                && let Some(dialog) = &attachments.content_dialog
                && dialog.open
            {
                self.declaration(&dialog.declaration, &format!("{here}.ContentDialog"), true);
            }
        }
        self.around.pop();
    }

    /// The items a control makes from the strings it is given.
    fn items(&mut self, kind: ObjectType, declaration: &Declaration, here: &str) {
        if !matches!(kind, ObjectType::RadioButtons | ObjectType::BreadcrumbBar) {
            return;
        }
        if let Some(PropertyValue::StringList(items)) =
            property(declaration, PropertyId::ItemsSource)
        {
            for (index, item) in items.iter().enumerate() {
                if !says_something(item) {
                    self.tell(format!("{kind:?} item {}", index + 1), None, here);
                }
            }
        }
    }

    fn relations(&mut self, kind: ObjectType, declaration: &Declaration, here: &str) {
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
                RelationValue::One(Some(child)) => {
                    self.node(child, &format!("{here}.{:?}", relation.id));
                }
                RelationValue::One(None) => {}
                RelationValue::Many(children) => {
                    for (index, child) in children.iter().enumerate() {
                        let at = format!("{here}.{:?}[{index}]", relation.id);
                        match child {
                            // A tab or pivot item's header is in sight; its content only while
                            // it is selected, or, for a tab given no header, in the tab's place
                            // in the strip. A flip view shows its selected item alone, in an item
                            // of its own named by the item's text.
                            DeclaredNode::Object(item) if one_shown => match kind {
                                ObjectType::FlipView if index != shown_item => {}
                                ObjectType::FlipView => {
                                    if !text(child).as_deref().is_some_and(says_something) {
                                        self.tell(
                                            format!("FlipView item {}", index + 1),
                                            None,
                                            here,
                                        );
                                    }
                                    self.node(child, &at);
                                }
                                ObjectType::TabView
                                    if self::relation(item, RelationId::Header).is_none() =>
                                {
                                    self.declaration(item, &at, true);
                                }
                                _ => self.declaration(item, &at, index == shown_item),
                            },
                            _ => self.node(child, &at),
                        }
                    }
                }
            }
        }
        if let Some(virtual_items) = &declaration.virtual_items {
            match &virtual_items.items {
                VirtualItems::Eager(items) => {
                    for (index, (_, view)) in items.iter().enumerate() {
                        self.node(&view.0, &format!("{here}.Items[{index}]"));
                    }
                }
                // Every item, since she reaches each one, in view or not.
                VirtualItems::Lazy(source) => {
                    for index in 0..source.len {
                        let view = (source.view)(index);
                        self.node(&view.0, &format!("{here}.Items[{index}]"));
                    }
                }
            }
        }
    }

    fn tell(&mut self, element: String, automation_id: Option<Rc<str>>, at: &str) {
        let mut around = Vec::new();
        for outer in self.around.iter().rev() {
            around.push(outer.clone());
            if outer.said.is_some() {
                break;
            }
        }
        self.found.push(Nameless {
            element,
            automation_id,
            at: at.to_owned(),
            around,
        });
    }
}

fn join(at: &str, step: &str) -> String {
    if at.is_empty() {
        step.to_owned()
    } else {
        format!("{at} / {step}")
    }
}
