use super::*;

#[test]
fn a_list_item_takes_its_own_menu() {
    let list: View = ListView::new()
        .items([DataItem::new("day", "Day")
            .menu(Menu::new([MenuItem::item("up", "Move up")], |_: Key| {}))])
        .into();
    assert_eq!(
        DeclarationValidator::default().validate(&list.0.object()),
        2
    );
}
