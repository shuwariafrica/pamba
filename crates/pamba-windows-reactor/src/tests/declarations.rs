use super::*;

#[test]
fn usize_keys_preserve_their_integer_value() {
    assert_eq!(Key::from(7usize), Key::from(7u64));
}

#[test]
fn callbacks_clone_without_clone_payloads() {
    struct Payload(u8);

    let callback = Callback::new(|payload: Payload| assert!(payload.0 < 2));
    let cloned = callback.clone();
    callback.call(Payload(0));
    cloned.call(Payload(1));

    let callback = RoutedCallback::new(|payload: Payload| payload.0 < 2);
    let cloned = callback.clone();
    assert!(callback.call(Payload(0)));
    assert!(cloned.call(Payload(1)));
}

#[test]
fn typed_relation_rejects_other_visual_kinds() {
    let contract = relation_contracts(ObjectType::Pivot)
        .iter()
        .find(|contract| contract.id == RelationId::Items)
        .unwrap();
    assert!(relation_accepts(contract, ObjectType::PivotItem));
    assert!(!relation_accepts(contract, ObjectType::Button));
}

#[test]
fn property_contract_enumeration_matches_point_lookup() {
    for kind in ALL_OBJECT_TYPES.iter().copied() {
        let contracts = property_contracts(kind);
        for id in ALL_PROPERTY_IDS.iter().copied() {
            assert_eq!(
                contracts.iter().find(|contract| contract.id == id).copied(),
                property_contract(kind, id),
                "{kind:?}.{id:?}"
            );
        }
        assert!(
            contracts
                .windows(2)
                .all(|pair| property_order(kind, pair[0].id) < property_order(kind, pair[1].id))
        );
    }
    let mut shared_shape = false;
    for (index, left) in ALL_OBJECT_TYPES.iter().copied().enumerate() {
        for right in ALL_OBJECT_TYPES.iter().copied().skip(index + 1) {
            let left = property_contracts(left);
            let right = property_contracts(right);
            if left == right {
                shared_shape = true;
                assert!(std::ptr::eq(left, right));
            }
        }
    }
    assert!(shared_shape);
}

#[test]
fn shared_value_builders_cover_the_public_family() {
    let resources = ResourceOverrides::new()
        .set("AccentFillColorDefaultBrush", Color::rgb(1, 2, 3))
        .set("ControlCornerRadius", CornerRadius::uniform(4.0))
        .set("ControlBorderThemeThickness", Thickness::uniform(1.0));
    let accelerators = KeyAccelerators::new([KeyAccelerator::new(
        AcceleratorKey::Enter,
        AcceleratorModifiers::Control,
        || {},
    )]);

    let _ = Grid::new()
        .background(ThemeBrush::SolidBackground)
        .key_accelerators(accelerators.clone())
        .keyed_children([
            keyed(
                "button",
                Button::new()
                    .background(Color::rgb(4, 5, 6))
                    .resource_overrides(resources)
                    .style(ButtonStyle::Accent)
                    .key_accelerators(accelerators),
            ),
            keyed(
                "link",
                HyperlinkButton::new()
                    .navigate_uri("https://example.com")
                    .unwrap(),
            ),
            keyed(
                "border",
                Border::new()
                    .background(ThemeBrush::CardBackground)
                    .border_brush(ThemeBrush::CardStroke)
                    .opacity_transition(Duration::from_millis(100))
                    .scale(0.95, 0.95)
                    .scale_transition(Duration::from_millis(120)),
            ),
            keyed(
                "text",
                TextBlock::new()
                    .text("Text")
                    .foreground(ThemeBrush::PrimaryText),
            ),
            keyed(
                "input",
                TextBox::new()
                    .text("Text")
                    .background(Color::rgb(7, 8, 9))
                    .border_brush(ThemeBrush::Accent)
                    .border_thickness(Thickness::uniform(2.0)),
            ),
            keyed(
                "rectangle",
                Rectangle::new()
                    .fill(ThemeBrush::Accent)
                    .stroke(Color::rgb(10, 11, 12)),
            ),
            keyed(
                "ellipse",
                Ellipse::new()
                    .fill(Color::rgb(13, 14, 15))
                    .stroke(ThemeBrush::SystemCritical),
            ),
            keyed("line", Line::new().stroke(ThemeBrush::AccentText)),
            keyed(
                "bitmap",
                BitmapIcon::new()
                    .uri_source("ms-appx:///Assets/icon.png")
                    .unwrap(),
            ),
            keyed("path", PathIcon::new().data("M 0,0 L 8,8")),
        ]);
}

#[test]
fn shared_value_validation_rejects_invalid_inputs() {
    assert!(HyperlinkButton::new().navigate_uri("not a uri").is_err());
    assert!(BitmapIcon::new().uri_source("").is_err());
    assert!(
        std::panic::catch_unwind(|| {
            ResourceOverrides::new().set("", Color::rgb(0, 0, 0));
        })
        .is_err()
    );
}

#[test]
fn unchanged_nan_properties_are_not_changes() {
    let declare = || {
        View::from(
            ScrollView::new()
                .horizontal_anchor_ratio(f64::NAN)
                .vertical_anchor_ratio(f64::NAN),
        )
        .0
        .object()
        .properties
        .clone()
    };
    assert_eq!(declare().as_slice(), declare().as_slice());
}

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
