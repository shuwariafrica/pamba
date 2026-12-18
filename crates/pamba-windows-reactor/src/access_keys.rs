// Pamba's addition to windows-reactor: which native elements the reactor made, and the access key
// each one's declaration chose, for the layer that gives the letters once a drawing stands.
use super::*;

/// The access key a declaration chose for an element the reactor made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclaredAccessKey {
    /// The declaration names none, and says nothing of one.
    Unset,
    /// The letter the declaration names.
    Letter(char),
    /// The declaration says the element takes none.
    Withheld,
}

#[derive(Default)]
struct Made {
    /// Each element made and not yet released, by its `IUnknown`'s address.
    chosen: HashMap<usize, DeclaredAccessKey>,
    /// The address of each object's element, for its release.
    identities: HashMap<ObjectId, usize>,
}

thread_local! {
    static MADE: RefCell<Made> = RefCell::new(Made::default());
}

/// The access key the declaration of `element` chose, where the reactor made `element` on this
/// thread and has not released it; `None` for an element it did not make, such as a part of a
/// control's template.
///
/// `element` is the element's `IUnknown`, whichever interface reached it, since the reactor knows
/// an element by that identity.
#[must_use]
pub fn declared_access_key(element: &windows_core::IUnknown) -> Option<DeclaredAccessKey> {
    let identity = windows_core::Interface::as_raw(element) as usize;
    MADE.with_borrow(|made| made.chosen.get(&identity).copied())
}

/// The reactor made `object` as the element at `identity`.
pub(crate) fn made(object: ObjectId, identity: usize) {
    MADE.with_borrow_mut(|made| {
        made.chosen.insert(identity, DeclaredAccessKey::Unset);
        made.identities.insert(object, identity);
    });
}

/// The declaration of the element at `identity` gives its access key as `letter`: the letter where
/// there is one, an empty string where it takes none, and `None` where the declaration no longer
/// names one.
pub(crate) fn declared(identity: usize, letter: Option<&str>) {
    let chosen = match letter {
        None => DeclaredAccessKey::Unset,
        Some(letter) => letter
            .chars()
            .next()
            .map_or(DeclaredAccessKey::Withheld, DeclaredAccessKey::Letter),
    };
    MADE.with_borrow_mut(|made| {
        if let Some(held) = made.chosen.get_mut(&identity) {
            *held = chosen;
        }
    });
}

/// The reactor released `object`.
pub(crate) fn gone(object: ObjectId) {
    MADE.with_borrow_mut(|made| {
        if let Some(identity) = made.identities.remove(&object) {
            made.chosen.remove(&identity);
        }
    });
}

/// A letter a declaration names for an element's access key that an element before it in the same
/// scope also names: the window, or a flyout or dialog standing open over it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedTwice {
    /// The letter, in upper case.
    pub letter: char,
    /// The element's kind, such as `Button`.
    pub element: String,
    /// Where in the declaration the element stands, from the declaration's root, as
    /// [`Refused::at`] says it.
    pub at: String,
}

/// Each element `view` declares in sight that names a letter for its access key an element before
/// it in the same scope names too, in the declaration's order. A flyout's content is a scope of its
/// own, and so is a dialog's while it stands open. A component's own view is drawn when the
/// component is, and is not read here.
pub fn access_keys_named_twice(view: &View) -> Vec<NamedTwice> {
    let mut reading = Twice {
        scopes: vec![HashSet::new()],
        found: Vec::new(),
    };
    reading.node(&view.0, "");
    reading.found
}

struct Twice {
    /// The letters each scope's elements named, the innermost last.
    scopes: Vec<HashSet<char>>,
    found: Vec<NamedTwice>,
}

impl Twice {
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
        let here = if at.is_empty() {
            format!("{kind:?}")
        } else {
            format!("{at} / {kind:?}")
        };
        if let Some(PropertyValue::String(letter)) = property(declaration, PropertyId::AccessKey)
            && let Some(letter) = letter.chars().next()
        {
            let letter = letter.to_uppercase().next().unwrap_or(letter);
            if let Some(scope) = self.scopes.last_mut()
                && !scope.insert(letter)
            {
                self.found.push(NamedTwice {
                    letter,
                    element: format!("{kind:?}"),
                    at: here.clone(),
                });
            }
        }
        if !whole {
            return;
        }
        self.relations(kind, declaration, &here);
        if let Some(attachments) = &declaration.attachments {
            if let Some(flyout) = &attachments.flyout {
                self.scope(&flyout.content, &format!("{here}.Flyout"));
            }
            if let Some(dialog) = &attachments.content_dialog
                && dialog.open
            {
                self.scopes.push(HashSet::new());
                self.declaration(&dialog.declaration, &format!("{here}.ContentDialog"), true);
                self.scopes.pop();
            }
        }
    }

    fn scope(&mut self, node: &DeclaredNode, at: &str) {
        self.scopes.push(HashSet::new());
        self.node(node, at);
        self.scopes.pop();
    }

    fn relations(&mut self, kind: ObjectType, declaration: &Declaration, here: &str) {
        let one_shown = matches!(kind, ObjectType::Pivot | ObjectType::TabView);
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
                            // it is selected.
                            DeclaredNode::Object(item) if one_shown => {
                                self.declaration(item, &at, index == shown_item);
                            }
                            _ => self.node(child, &at),
                        }
                    }
                }
            }
        }
    }
}
