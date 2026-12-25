// Pamba's addition to windows-reactor: the native elements the reactor made, by the automation
// identifier each one's declaration gives, for a layer that reaches an element it tagged.
use super::*;

#[derive(Default)]
struct Identified {
    /// Each object whose declaration gives an identifier, with its element.
    elements: HashMap<Rc<str>, Vec<(ObjectId, windows_core::Weak<windows_core::IUnknown>)>>,
    /// The identifier each object's declaration gives.
    given: HashMap<ObjectId, Rc<str>>,
}

thread_local! {
    static IDENTIFIED: RefCell<Identified> = RefCell::new(Identified::default());
}

/// The elements the reactor made on this thread and has not released whose declarations give the
/// automation identifier `id`, in the order they were given it, whether or not they stand in a
/// window's tree.
///
/// It costs the same however many elements a window holds.
#[must_use]
pub fn identified(id: &str) -> Vec<windows_core::IUnknown> {
    IDENTIFIED.with_borrow(|identified| {
        identified.elements.get(id).map_or_else(Vec::new, |held| {
            held.iter()
                .filter_map(|(_, element)| element.upgrade())
                .collect()
        })
    })
}

/// The declaration of `object`, made as `element`, gives its automation identifier as `id`, or no
/// longer gives one.
pub(crate) fn given(
    object: ObjectId,
    element: &windows_core::IUnknown,
    id: Option<&Rc<str>>,
) -> windows_core::Result<()> {
    gone(object);
    if let Some(id) = id {
        let element = windows_core::Interface::downgrade(element)?;
        IDENTIFIED.with_borrow_mut(|identified| {
            identified
                .elements
                .entry(Rc::clone(id))
                .or_default()
                .push((object, element));
            identified.given.insert(object, Rc::clone(id));
        });
    }
    Ok(())
}

/// The reactor released `object`.
pub(crate) fn gone(object: ObjectId) {
    IDENTIFIED.with_borrow_mut(|identified| {
        if let Some(id) = identified.given.remove(&object)
            && let Some(held) = identified.elements.get_mut(&id)
        {
            held.retain(|(held, _)| *held != object);
            if held.is_empty() {
                identified.elements.remove(&id);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(number: i32) -> windows_core::IUnknown {
        windows_core::Interface::cast(&windows_reference::IReference::from(number)).unwrap()
    }

    fn object(index: u32) -> ObjectId {
        ObjectId {
            index,
            generation: 0,
        }
    }

    #[test]
    fn an_element_is_found_by_the_identifier_its_newest_drawing_gives_until_it_is_released() {
        let (row, other) = (object(1), object(2));
        let (stands, beside) = (element(1), element(2));
        given(row, &stands, Some(&Rc::from("row"))).unwrap();
        given(other, &beside, Some(&Rc::from("row"))).unwrap();
        assert_eq!(identified("row"), [stands.clone(), beside.clone()]);

        given(row, &stands, Some(&Rc::from("moved"))).unwrap();
        assert_eq!(identified("row"), std::slice::from_ref(&beside));
        assert_eq!(identified("moved"), std::slice::from_ref(&stands));

        given(row, &stands, None).unwrap();
        assert!(identified("moved").is_empty());

        gone(other);
        assert!(identified("row").is_empty());
    }

    #[test]
    fn an_element_let_go_by_all_who_held_it_is_not_kept() {
        let let_go = element(3);
        given(object(3), &let_go, Some(&Rc::from("let go"))).unwrap();
        drop(let_go);
        assert!(identified("let go").is_empty());
    }
}
