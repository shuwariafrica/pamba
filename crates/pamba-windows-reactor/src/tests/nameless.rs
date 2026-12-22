// Pamba's addition: each control a person reaches with no name a screen reader can say is read out of
// a declaration, as Windows names each kind.
use super::*;

const GLYPH: &str = "\u{E710}";

/// Each nameless control `view` declares, as its kind and where it stands.
fn found(view: impl Into<View>) -> Vec<(String, String)> {
    nameless(&view.into())
        .into_iter()
        .map(|nameless| (nameless.element, nameless.at))
        .collect()
}

/// The kinds of the nameless controls `view` declares.
fn kinds(view: impl Into<View>) -> Vec<String> {
    found(view).into_iter().map(|(kind, _)| kind).collect()
}

fn none() -> Vec<String> {
    Vec::new()
}

fn one(kind: &str) -> Vec<String> {
    vec![kind.to_owned()]
}

#[test]
fn a_name_of_spaces_or_of_icon_glyphs_alone_says_nothing() {
    for nothing in [
        "",
        " ",
        "\t\n",
        GLYPH,
        "\u{E710}\u{E711}",
        " \u{E710} ",
        "\u{F0000}",
    ] {
        assert!(!says_something(nothing), "{nothing:?}");
    }
    for something in ["Pay", " Pay ", "\u{E710} Pay", "1"] {
        assert!(says_something(something), "{something:?}");
    }
}

#[test]
fn a_button_is_named_by_its_automation_name_else_its_text_content() {
    assert_eq!(kinds(Button::new()), one("Button"));
    assert_eq!(kinds(Button::new().content("Pay")), none());
    assert_eq!(
        kinds(Button::new().content(TextBlock::new().text("Pay"))),
        none()
    );
    assert_eq!(kinds(Button::new().automation_name("Pay")), none());
    // A tooltip names nothing.
    assert_eq!(kinds(Button::new().tooltip("Pay")), one("Button"));
}

#[test]
fn a_button_not_enabled_is_reached_and_read() {
    assert_eq!(kinds(Button::new().is_enabled(false)), one("Button"));
    assert_eq!(
        kinds(Button::new().is_enabled(false).content("Pay")),
        none()
    );
}

#[test]
fn an_icon_button_whose_glyph_is_its_only_name_is_nameless() {
    assert_eq!(kinds(Button::new().content(GLYPH)), one("Button"));
    assert_eq!(
        kinds(Button::new().content(FontIcon::new().glyph(GLYPH))),
        one("Button")
    );
    assert_eq!(
        kinds(AppBarButton::new().icon(Icon::font(GLYPH))),
        one("AppBarButton")
    );
    assert_eq!(
        kinds(Button::new().content(GLYPH).automation_name("Add")),
        none()
    );
    assert_eq!(
        kinds(AppBarButton::new().icon(Icon::font(GLYPH)).label("Add")),
        none()
    );
}

#[test]
fn a_name_of_spaces_is_nameless_and_wins_over_the_content() {
    assert_eq!(kinds(Button::new().content(" ")), one("Button"));
    assert_eq!(kinds(CheckBox::new().automation_name(" ")), one("CheckBox"));
    assert_eq!(
        kinds(Button::new().automation_name(" ").content("Pay")),
        one("Button")
    );
}

#[test]
fn content_that_is_not_one_text_names_nothing() {
    let icon_and_words =
        || StackPanel::new().children((FontIcon::new().glyph(GLYPH), TextBlock::new().text("Pay")));
    assert_eq!(
        kinds(Button::new().content(icon_and_words())),
        one("Button")
    );
    assert_eq!(
        kinds(Button::new().content(Border::new().content("In"))),
        one("Button")
    );
    assert_eq!(
        kinds(
            Button::new()
                .content(icon_and_words())
                .automation_name("Pay")
        ),
        none()
    );
}

#[test]
fn a_list_item_with_no_words_is_nameless() {
    assert_eq!(
        kinds(ListBox::new().items((ListBoxItem::new(),))),
        one("ListBoxItem")
    );
    assert_eq!(
        kinds(ListBox::new().items((ListBoxItem::new().content("Row"),))),
        none()
    );
    assert_eq!(
        kinds(ListView::new().items([DataItem::new("a", "Apples"), DataItem::new("b", " ")])),
        one("DataItem")
    );
    assert_eq!(
        kinds(GridView::new().items((GridViewItem::new(),))),
        one("GridViewItem")
    );
}

#[test]
fn a_kind_given_no_words_is_nameless_whatever_windows_fills_in() {
    // Windows reads these as "NavigationViewItem", "TreeViewNode", "SelectorBarItem" and "Item".
    assert_eq!(
        kinds(NavigationView::new().menu_items((NavigationViewItem::new(),))),
        one("NavigationViewItem")
    );
    assert_eq!(
        kinds(TreeView::new().nodes([TreeNode::new("n", "")])),
        one("TreeNode")
    );
    assert_eq!(
        kinds(SelectorBar::new().items((SelectorBarItem::new(),))),
        one("SelectorBarItem")
    );
    assert_eq!(
        kinds(MenuBar::new().items((MenuBarItem::new(),))),
        one("MenuBarItem")
    );
    assert_eq!(
        kinds(NavigationView::new().menu_items((NavigationViewItem::new().content("Day"),))),
        none()
    );
}

#[test]
fn a_field_is_named_by_its_header_else_its_placeholder() {
    assert_eq!(kinds(TextBox::new()), one("TextBox"));
    assert_eq!(kinds(TextBox::new().header("Amount")), none());
    assert_eq!(kinds(TextBox::new().placeholder_text("Amount")), none());
    assert_eq!(kinds(PasswordBox::new().placeholder_text("PIN")), none());
    assert_eq!(kinds(AutoSuggestBox::new().header("Find")), none());
    assert_eq!(
        kinds(TextBox::new().header(" ").placeholder_text("Amount")),
        one("TextBox")
    );
    let panel = StackPanel::new().children((TextBlock::new().text("Amount"),));
    assert_eq!(kinds(TextBox::new().header(panel)), one("TextBox"));
}

#[test]
fn a_number_box_or_combo_box_is_named_by_its_automation_name_alone() {
    assert_eq!(kinds(NumberBox::new().header("Amount")), one("NumberBox"));
    assert_eq!(kinds(NumberBox::new().automation_name("Amount")), none());
    assert_eq!(
        kinds(ComboBox::new().header("Till").placeholder_text("Till")),
        one("ComboBox")
    );
    assert_eq!(kinds(ComboBox::new().automation_name("Till")), none());
}

#[test]
fn a_switch_slider_or_date_field_is_named_by_its_header() {
    assert_eq!(kinds(ToggleSwitch::new()), one("ToggleSwitch"));
    assert_eq!(kinds(ToggleSwitch::new().header("Print")), none());
    assert_eq!(kinds(Slider::new().header("Volume")), none());
    assert_eq!(
        kinds(CalendarDatePicker::new().placeholder_text("Day")),
        one("CalendarDatePicker")
    );
    assert_eq!(kinds(CalendarDatePicker::new().header("Day")), none());
    // Windows names these itself.
    assert_eq!(
        kinds(StackPanel::new().children((DatePicker::new(), TimePicker::new()))),
        none()
    );
}

#[test]
fn a_border_taking_the_keyboard_is_named_by_its_automation_name_alone() {
    assert_eq!(kinds(Border::new().is_tab_stop(true)), one("Border"));
    assert_eq!(
        kinds(Border::new().is_tab_stop(true).content("Note")),
        one("Border")
    );
    assert_eq!(
        kinds(Border::new().is_tab_stop(true).automation_name("Note")),
        none()
    );
    assert_eq!(kinds(Border::new()), none());
    assert_eq!(kinds(Border::new().is_tab_stop(false)), none());
}

#[test]
fn what_is_out_of_sight_is_not_read() {
    assert_eq!(
        kinds(Expander::new().header("More").content(Button::new())),
        none(),
        "a collapsed expander"
    );
    assert_eq!(
        kinds(
            Expander::new()
                .header("More")
                .content(Button::new())
                .is_expanded(true)
        ),
        one("Button")
    );
    assert_eq!(
        kinds(
            Button::new()
                .content("Pay")
                .flyout_with(Flyout::rich(Button::new()))
        ),
        none(),
        "a closed flyout"
    );
    let split = || {
        SplitView::new()
            .pane(Button::new())
            .content(Button::new().content("Pay"))
    };
    assert_eq!(kinds(split()), none(), "a closed pane");
    assert_eq!(kinds(split().is_pane_open(true)), one("Button"));
    assert_eq!(
        kinds(
            ComboBox::new()
                .automation_name("Till")
                .items_source(["", " "])
        ),
        none()
    );
    assert_eq!(
        kinds(
            TreeView::new().nodes([TreeNode::new("n", "Nuts").children([TreeNode::new("e", "")])])
        ),
        none(),
        "a collapsed node's children"
    );
    assert_eq!(
        kinds(
            TreeView::new().nodes([TreeNode::new("n", "Nuts")
                .expanded(true)
                .children([TreeNode::new("e", "")])])
        ),
        one("TreeNode")
    );
}

#[test]
fn of_tabs_pivots_and_flip_views_only_the_selected_item_shows_its_content() {
    let tabs = |selected: usize| {
        TabView::new()
            .tab_items((
                TabViewItem::new().header("Day").content(Button::new()),
                TabViewItem::new()
                    .header("Week")
                    .content(Button::new().content("Pay")),
            ))
            .selected_index(selected)
    };
    assert_eq!(kinds(tabs(0)), one("Button"));
    assert_eq!(kinds(tabs(1)), none());
    assert_eq!(
        kinds(
            TabView::new().tab_items((TabViewItem::new().content(Button::new().content("Pay")),))
        ),
        one("TabViewItem"),
        "a tab with no header"
    );
    let pivot = Pivot::new().items([
        PivotItem::new()
            .header("Day")
            .content(Button::new().content("Pay")),
        PivotItem::new().header("").content(Button::new()),
    ]);
    assert_eq!(
        kinds(pivot),
        one("PivotItem"),
        "the unselected pivot's header alone"
    );
    // A tab given no header shows its content in its place in the strip, selected or not.
    assert_eq!(
        kinds(
            TabView::new()
                .tab_items((
                    TabViewItem::new()
                        .header("Day")
                        .content(Button::new().content("Pay")),
                    TabViewItem::new().content(Button::new()),
                ))
                .selected_index(0)
        ),
        ["TabViewItem", "Button"]
    );
    // Windows holds the item shown in an item of its own, named only by text it is given.
    let flip = || FlipView::new().items((Button::new().content("Pay"), Button::new()));
    assert_eq!(kinds(flip()), ["FlipView item 1"]);
    assert_eq!(
        kinds(flip().selected_index(1)),
        ["FlipView item 2", "Button"]
    );
    assert_eq!(
        kinds(FlipView::new().items((TextBlock::new().text("Receipt"),))),
        none()
    );
}

/// What `tab` is called, and what its tooltip says, once it is a view.
fn tab_says(tab: TabViewItem) -> (Option<PropertyValue>, Option<View>) {
    let tab = View::from(tab).0.object();
    let name = tab
        .properties
        .iter()
        .find(|property| property.id == PropertyId::AutomationName)
        .map(|property| property.value.clone());
    let tooltip = tab
        .attachments
        .as_ref()
        .and_then(|attachments| attachments.tooltip.as_ref())
        .map(|tooltip| View(tooltip.content.as_ref().clone()));
    (name, tooltip)
}

#[test]
fn a_tab_headed_by_words_is_called_by_them_and_says_them_in_its_tooltip() {
    let words = |words: &str| Some(PropertyValue::String(Rc::from(words)));

    assert_eq!(
        tab_says(TabViewItem::new().header("Amina Said")),
        (words("Amina Said"), Some(View::from("Amina Said")))
    );
    assert_eq!(
        tab_says(
            TabViewItem::new()
                .header("Amina Said")
                .automation_name("Amina Said, a visit")
        ),
        (words("Amina Said, a visit"), Some(View::from("Amina Said"))),
        "a name of its own gave way to the header's words"
    );
}

#[test]
fn a_tab_headed_by_a_view_is_called_by_its_automation_name_alone() {
    let headed = || {
        TabViewItem::new()
            .header(StackPanel::new().children([View::from("Amina Said"), View::from("owed")]))
    };
    let strip = |tab: TabViewItem| kinds(TabView::new().tab_items((tab,)));

    assert_eq!(strip(headed()), one("TabViewItem"));
    assert_eq!(strip(headed().automation_name("Amina Said, owed")), none());
}

#[test]
fn an_item_a_control_makes_from_a_string_is_read_by_its_string() {
    assert_eq!(
        kinds(RadioButtons::new().items_source(["Cash", "", " ", GLYPH])),
        [
            "RadioButtons item 2",
            "RadioButtons item 3",
            "RadioButtons item 4"
        ]
    );
    assert_eq!(
        kinds(BreadcrumbBar::new().items_source(["Day", ""])),
        one("BreadcrumbBar item 2")
    );
}

#[test]
fn every_item_of_a_repeater_is_read_in_view_or_not() {
    let source = VirtualSource::new(
        0,
        40,
        |index| index.to_string(),
        |index| {
            if index == 37 {
                Button::new()
            } else {
                Button::new().content("Row")
            }
        },
    );
    assert_eq!(
        found(ItemsRepeater::new().virtual_source(source)),
        [(
            "Button".to_owned(),
            "ItemsRepeater.Items[37] / Button".to_owned()
        )]
    );
}

#[test]
fn an_open_dialog_is_read_and_a_closed_one_is_not() {
    let dialog = |open: bool| {
        Button::new().content("Pay").content_dialog(
            ContentDialog::new()
                .title("Pay")
                .content(TextBox::new())
                .is_open(open),
        )
    };
    assert_eq!(kinds(dialog(false)), none());
    assert_eq!(kinds(dialog(true)), one("TextBox"));
}

#[test]
fn what_stands_around_is_told_as_far_as_the_first_that_has_a_name() {
    let form = Border::new()
        .automation_name("Count the drawer")
        .automation_id("form")
        .content(
            Grid::new()
                .automation_id("fields")
                .children((TextBox::new().automation_id("amount"),)),
        );
    let view = StackPanel::new()
        .automation_name("Day")
        .automation_id("page")
        .children((form,));
    let [told]: [Nameless; 1] = nameless(&view.into()).try_into().expect("one nameless box");
    assert_eq!(told.element, "TextBox");
    assert_eq!(told.automation_id.as_deref(), Some("amount"));
    assert_eq!(
        told.at,
        "StackPanel.Children[0] / Border.Content / Grid.Children[0] / TextBox"
    );
    assert_eq!(
        told.around,
        [
            Around {
                said: None,
                automation_id: Some(Rc::from("fields"))
            },
            Around {
                said: Some("Count the drawer".to_owned()),
                automation_id: Some(Rc::from("form"))
            },
        ]
    );
}
