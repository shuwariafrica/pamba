//! The signature of a delegate that takes no type parameter, as the Windows Runtime defines it.
//!
//! The generator writes such a delegate's `RuntimeType::SIGNATURE` as its interface's own,
//! `{guid}` (`crates/libs/bindgen/src/types/delegate.rs:66` at Microsoft's `63a5e3d9`), where the
//! Windows Runtime and the generator's own `runtime_signature` (`:188-191`) give
//! `delegate({guid})`. The signature
//! makes the identifier of the box a delegate is handed over in, so XAML refuses a handler boxed
//! for `UIElement::AddHandler` with `E_NOINTERFACE`. A delegate with type parameters is written
//! rightly, and a delegate given to an event's own `add_` method is not boxed.
//!
//! Each delegate's text is read with its whitespace taken out, so the generator's output reads
//! the same whether or not `rustfmt` formatted it.

use std::fmt;

/// What opens the `RuntimeType` of a type with no type parameters, without whitespace.
const RUNTIME_TYPE: &str = "implwindows_core::RuntimeTypefor";
/// What defines a delegate's interface, and also a COM interface, which holds no `RuntimeType`,
/// without whitespace.
const DEFINED: &str = "windows_core::imp::define_interface!(";
/// The generator's form, without whitespace.
const FAULTY: &str = "constSIGNATURE:windows_core::imp::ConstBuffer=\
                      windows_core::imp::ConstBuffer::for_interface::<Self>();";
/// A delegate's form, without whitespace.
const DELEGATE: &str = "constSIGNATURE:windows_core::imp::ConstBuffer=\
                        windows_core::imp::ConstBuffer::new().push_slice(b\"delegate(\")\
                        .push_other(windows_core::imp::ConstBuffer::for_interface::<Self>())\
                        .push_slice(b\")\");";
/// A delegate's form, as written in its place.
const WRITTEN: &str = "\n    const SIGNATURE: windows_core::imp::ConstBuffer = \
                       windows_core::imp::ConstBuffer::new()\n        \
                       .push_slice(b\"delegate(\")\n        \
                       .push_other(windows_core::imp::ConstBuffer::\
                       for_interface::<Self>())\n        \
                       .push_slice(b\")\");\n";

/// Why a set the generator wrote is not corrected.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// A delegate's signature is neither the generator's faulty form nor a delegate's form.
    Unread(String),
    /// The generator wrote a delegate's form itself: it has been mended, and the correction goes.
    Mended(String),
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unread(name) => write!(
                formatter,
                "the signature of the delegate `{name}` is neither the generator's faulty form nor \
                 a delegate's form, so this tool does not know what it corrects"
            ),
            Self::Mended(name) => write!(
                formatter,
                "the generator writes the delegate `{name}` with a delegate's signature itself: \
                 remove this tool's correction"
            ),
        }
    }
}

/// A set without its whitespace, with where each of its characters stands in the set.
struct Compact {
    text: String,
    at: Vec<usize>,
}

impl Compact {
    fn of(set: &str) -> Self {
        let (at, text) = set
            .char_indices()
            .filter(|(_, character)| !character.is_whitespace())
            .unzip();
        Self { text, at }
    }

    /// Where the character at `index` of the compact text stands in the set.
    fn place(&self, index: usize) -> Option<usize> {
        self.at.get(index).copied()
    }
}

/// One `RuntimeType` written for a type with no type parameters.
struct Found<'a> {
    name: &'a str,
    /// Where its body starts and ends in the set, inside its braces.
    body: (usize, usize),
    /// Its body without whitespace.
    compact: &'a str,
}

/// The names `define_interface!` defines with an interface identifier, which are the delegates and
/// the COM interfaces.
fn defined(compact: &Compact) -> Vec<&str> {
    let text = compact.text.as_str();
    text.match_indices(DEFINED)
        .filter_map(|(at, opening)| {
            let rest = text.get(at + opening.len()..)?;
            let inside = rest.get(..rest.find(')')?)?;
            let mut parts = inside.split(',');
            let (name, table, identifier) = (parts.next()?, parts.next()?, parts.next()?);
            let delegate = parts.next().is_none()
                && table.strip_suffix("_Vtbl") == Some(name)
                && identifier.starts_with("0x");
            delegate.then_some(name)
        })
        .collect()
}

fn found(compact: &Compact) -> Vec<Found<'_>> {
    let text = compact.text.as_str();
    text.match_indices(RUNTIME_TYPE)
        .filter_map(|(at, opening)| {
            let named = at + opening.len();
            let rest = text.get(named..)?;
            let name = rest.get(
                ..rest
                    .find(|character: char| !(character.is_alphanumeric() || character == '_'))?,
            )?;
            // A type with type parameters opens `impl<`, so `RUNTIME_TYPE` never finds one.
            let open = named + name.len();
            // A `RuntimeType`'s body holds one constant and no brace of its own.
            let close = open + 1 + text.get(open + 1..)?.find('}')?;
            Some(Found {
                name,
                body: (compact.place(open)? + 1, compact.place(close)?),
                compact: text.get(open + 1..close)?,
            })
        })
        .collect()
}

/// `set` with each delegate's signature corrected, and the names of the delegates corrected.
pub(crate) fn corrected(set: &str) -> Result<(String, Vec<String>), Refused> {
    let compact = Compact::of(set);
    let delegates = defined(&compact);
    let mut text = String::with_capacity(set.len());
    let mut names = Vec::new();
    let mut from = 0;
    for found in found(&compact) {
        let delegate = delegates.contains(&found.name);
        if found.compact == FAULTY && delegate {
            text.push_str(set.get(from..found.body.0).unwrap_or_default());
            text.push_str(WRITTEN);
            from = found.body.1;
            names.push(found.name.to_owned());
        } else if found.compact == DELEGATE && delegate {
            return Err(Refused::Mended(found.name.to_owned()));
        } else if delegate || found.compact == FAULTY {
            return Err(Refused::Unread(found.name.to_owned()));
        }
    }
    text.push_str(set.get(from..).unwrap_or_default());
    Ok((text, names))
}

/// The delegates of `set` that carry their interface's signature.
#[cfg(test)]
pub(crate) fn faulty(set: &str) -> Vec<String> {
    let compact = Compact::of(set);
    let delegates = defined(&compact);
    found(&compact)
        .into_iter()
        .filter(|found| found.compact == FAULTY && delegates.contains(&found.name))
        .map(|found| found.name.to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Refused, corrected, faulty};

    /// A delegate as the generator writes it, formatted.
    const WRITTEN_BY_GENERATOR: &str = "windows_core::imp::define_interface!(
    KeyEventHandler,
    KeyEventHandler_Vtbl,
    0x7c63d2e5_7a0e_5e34_8a3b_6d4b7b2b7f5c
);
impl windows_core::RuntimeType for KeyEventHandler {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_interface::<Self>();
}
impl KeyEventHandler {
    pub fn new() {}
}
";

    /// A class, whose signature is its own and is left as it is.
    const CLASS: &str = "impl windows_core::RuntimeType for UIElement {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, IUIElement>();
}
";

    /// A delegate with a type parameter, which the generator writes rightly.
    const GENERIC: &str = "impl<T: windows_core::RuntimeType + 'static> windows_core::RuntimeType
    for EventHandler<T>
{
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::new()
        .push_slice(b\"pinterface({9de1c535-6ae1-11e0-84e1-18a905bcc53f}\")
        .push_slice(b\";\")
        .push_other(T::SIGNATURE)
        .push_slice(b\")\");
}
";

    #[test]
    fn a_delegate_takes_a_delegates_signature_and_nothing_else_changes() {
        let set = format!("{CLASS}{WRITTEN_BY_GENERATOR}{GENERIC}");
        let (text, names) = corrected(&set).unwrap();
        assert_eq!(names, ["KeyEventHandler"]);
        let wanted = set.replace(
            "    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_interface::<Self>();
",
            "    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::new()
        .push_slice(b\"delegate(\")
        .push_other(windows_core::imp::ConstBuffer::for_interface::<Self>())
        .push_slice(b\")\");
",
        );
        assert_eq!(text, wanted);
        assert_eq!(faulty(&text), Vec::<String>::new());
    }

    #[test]
    fn a_delegate_reads_the_same_as_the_generator_writes_it_without_rustfmt() {
        let set = "windows_core :: imp :: define_interface ! (KeyEventHandler , \
                   KeyEventHandler_Vtbl , 0x7c63d2e5_7a0e_5e34_8a3b_6d4b7b2b7f5c) ; impl \
                   windows_core :: RuntimeType for KeyEventHandler { const SIGNATURE : \
                   windows_core :: imp :: ConstBuffer = windows_core :: imp :: ConstBuffer :: \
                   for_interface :: < Self > () ; }";
        let (text, names) = corrected(set).unwrap();
        assert_eq!(names, ["KeyEventHandler"]);
        assert_eq!(faulty(&text), Vec::<String>::new());
        assert!(text.ends_with(&format!("KeyEventHandler {{{}}}", super::WRITTEN)));
    }

    #[test]
    fn a_set_without_delegates_is_left_as_it_is() {
        let set = format!("{CLASS}{GENERIC}");
        assert_eq!(corrected(&set).unwrap(), (set.clone(), Vec::new()));
    }

    #[test]
    fn a_delegate_the_generator_writes_rightly_says_the_correction_goes() {
        let (mended, _) = corrected(WRITTEN_BY_GENERATOR).unwrap();
        assert_eq!(
            corrected(&mended),
            Err(Refused::Mended("KeyEventHandler".to_owned()))
        );
    }

    #[test]
    fn a_delegate_of_another_form_is_refused() {
        let set = WRITTEN_BY_GENERATOR.replace("for_interface::<Self>()", "for_other::<Self>()");
        assert_eq!(
            corrected(&set),
            Err(Refused::Unread("KeyEventHandler".to_owned()))
        );
    }

    #[test]
    fn the_faulty_form_on_what_no_delegate_defines_is_refused() {
        let set = WRITTEN_BY_GENERATOR.replace(
            "windows_core::imp::define_interface!(",
            "windows_core::imp::define_winrt_interface!(",
        );
        assert_eq!(
            corrected(&set),
            Err(Refused::Unread("KeyEventHandler".to_owned()))
        );
    }

    #[test]
    fn a_delegate_in_its_interfaces_form_is_found() {
        assert_eq!(faulty(WRITTEN_BY_GENERATOR), ["KeyEventHandler"]);
        assert_eq!(faulty(CLASS), Vec::<String>::new());
    }
}
