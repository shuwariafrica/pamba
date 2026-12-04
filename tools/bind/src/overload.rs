//! The web view core's filter for requests of every kind of source, as a method of its class.
//!
//! `CoreWebView2` holds two methods named `AddWebResourceRequestedFilter`: the deprecated one of
//! `ICoreWebView2`, which reaches only the main frame and its same-origin frames, and the one of
//! `ICoreWebView2_Manual`, which takes the kinds of source a request comes from. The generator
//! resolves a member a filter names on a class against the class's interfaces in order and takes
//! the first whose methods match (`crates/libs/bindgen/src/selection.rs:403-414` in Microsoft's
//! repository at `windows-bindgen` 0.101.0, the same at its master `db707eb3`), so the second is
//! never bound to the class, and its interface, which the class alone implements, is bound with
//! its table and no method. So after the generator has written the `document` set, this tool
//! writes that method on the class from the table the generator wrote, under Microsoft's own name
//! for it, `AddWebResourceRequestedFilterWithRequestSourceKinds`. It refuses a set whose table
//! holds the slot in another form, or whose class it cannot find, and a set where the generator
//! writes a method that calls through `ICoreWebView2_Manual` itself, which is the sign that
//! Microsoft's generator selects the overload and this correction is to be removed.
//!
//! The set is read with its whitespace taken out, so the generator's output reads the same whether
//! or not `rustfmt` formatted it.

use std::fmt;

/// What opens the manual interface's table, without whitespace.
const TABLE: &str = "pubstructICoreWebView2_Manual_Vtbl{";
/// The slot the method calls, as the generator writes it in that table, without whitespace.
const SLOT: &str = "pubAddWebResourceRequestedFilter:unsafeextern\"system\"fn(*mutcore::ffi::c_void,\
                    *mutcore::ffi::c_void,CoreWebView2WebResourceContext,\
                    CoreWebView2WebResourceRequestSourceKinds,)->windows_core::HRESULT,";
/// What opens the class's methods, without whitespace.
const CLASS: &str = "implCoreWebView2{";
/// What a method that calls through the manual interface casts, without whitespace.
const THROUGH: &str = "windows_core::Interface::cast::<ICoreWebView2_Manual>(self)";
/// The name the method is written under.
pub(crate) const NAME: &str = "AddWebResourceRequestedFilterWithRequestSourceKinds";
/// The method, as written at the start of the class's methods.
const WRITTEN: &str = "
    pub fn AddWebResourceRequestedFilterWithRequestSourceKinds(
        &self,
        uri: &windows_core::HSTRING,
        resourcecontext: CoreWebView2WebResourceContext,
        requestsourcekinds: CoreWebView2WebResourceRequestSourceKinds,
    ) -> windows_core::Result<()> {
        let this = &windows_core::Interface::cast::<ICoreWebView2_Manual>(self)?;
        unsafe {
            (windows_core::Interface::vtable(this).AddWebResourceRequestedFilter)(
                windows_core::Interface::as_raw(this),
                core::mem::transmute_copy(uri),
                resourcecontext,
                requestsourcekinds,
            )
            .ok()
        }
    }";

/// Why a set the generator wrote is not given the method.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// The manual interface's table does not hold the slot in the form the method calls.
    Slot,
    /// The set holds the manual interface's table and no methods of the class.
    Class,
    /// The generator writes a method that calls through the manual interface itself.
    Mended,
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Slot => {
                "the table of `ICoreWebView2_Manual` does not hold `AddWebResourceRequestedFilter` \
                 in the form this tool's method calls"
            }
            Self::Class => {
                "the set holds the table of `ICoreWebView2_Manual` and no methods of \
                 `CoreWebView2` to write the method in"
            }
            Self::Mended => {
                "the generator writes a method of `CoreWebView2` that calls through \
                 `ICoreWebView2_Manual` itself: remove this tool's correction"
            }
        })
    }
}

/// `set` with the method written on the class, and whether it was: a set without the manual
/// interface's table is left as it is.
pub(crate) fn written(set: &str) -> Result<(String, bool), Refused> {
    let (at, text): (Vec<usize>, String) = set
        .char_indices()
        .filter(|(_, character)| !character.is_whitespace())
        .unzip();
    let Some(table) = text.find(TABLE) else {
        return Ok((set.to_owned(), false));
    };
    if text.contains(THROUGH) {
        return Err(Refused::Mended);
    }
    let held = text
        .get(table + TABLE.len()..)
        .and_then(|rest| rest.get(..rest.find('}')?))
        .is_some_and(|slots| slots.contains(SLOT));
    if !held {
        return Err(Refused::Slot);
    }
    // Just past the class's opening brace, in the set itself.
    let opened = text
        .find(CLASS)
        .and_then(|class| at.get(class + CLASS.len() - 1))
        .map(|brace| brace + 1)
        .ok_or(Refused::Class)?;
    let mut written = String::with_capacity(set.len() + WRITTEN.len());
    written.push_str(set.get(..opened).unwrap_or_default());
    written.push_str(WRITTEN);
    written.push_str(set.get(opened..).unwrap_or_default());
    Ok((written, true))
}

#[cfg(test)]
mod tests {
    use super::{Refused, WRITTEN, written};

    /// The class's methods and the manual interface's table, as the generator writes them.
    const GENERATED: &str = "impl CoreWebView2 {
    pub fn Settings(&self) -> windows_core::Result<CoreWebView2Settings> {
        todo()
    }
}
#[repr(C)]
#[doc(hidden)]
pub struct ICoreWebView2_Manual_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub AddWebResourceRequestedFilter: unsafe extern \"system\" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        CoreWebView2WebResourceContext,
        CoreWebView2WebResourceRequestSourceKinds,
    ) -> windows_core::HRESULT,
    pub RemoveWebResourceRequestedFilter: unsafe extern \"system\" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        CoreWebView2WebResourceContext,
        CoreWebView2WebResourceRequestSourceKinds,
    ) -> windows_core::HRESULT,
}
";

    #[test]
    fn the_method_opens_the_class_and_nothing_else_changes() {
        let (text, wrote) = written(GENERATED).unwrap();
        assert!(wrote);
        assert_eq!(
            text,
            GENERATED.replacen(
                "impl CoreWebView2 {",
                &format!("impl CoreWebView2 {{{WRITTEN}"),
                1
            )
        );
    }

    #[test]
    fn the_set_reads_the_same_without_rustfmt() {
        let set: String = GENERATED.split_whitespace().collect::<Vec<_>>().join(" ");
        let (text, wrote) = written(&set).unwrap();
        assert!(wrote);
        assert!(text.starts_with(&format!("impl CoreWebView2 {{{WRITTEN} pub fn Settings")));
    }

    #[test]
    fn a_set_without_the_manual_table_is_left_as_it_is() {
        let set = "impl CoreWebView2Settings {\n}\n";
        assert_eq!(written(set), Ok((set.to_owned(), false)));
    }

    #[test]
    fn a_generator_that_calls_through_the_manual_interface_says_the_correction_goes() {
        let (mended, _) = written(GENERATED).unwrap();
        assert_eq!(written(&mended), Err(Refused::Mended));
    }

    #[test]
    fn a_slot_of_another_form_is_refused() {
        let set = GENERATED.replacen(
            "        CoreWebView2WebResourceRequestSourceKinds,\n    ) -> windows_core::HRESULT,\n    pub Remove",
            "    ) -> windows_core::HRESULT,\n    pub Remove",
            1,
        );
        assert_ne!(set, GENERATED);
        assert_eq!(written(&set), Err(Refused::Slot));
    }

    #[test]
    fn a_slot_of_another_table_is_not_read_as_the_manual_one() {
        let set = GENERATED.replacen(
            "pub AddWebResourceRequestedFilter:",
            "pub AddWebResourceRequestedFilterAgain:",
            1,
        );
        assert_ne!(set, GENERATED);
        assert_eq!(written(&set), Err(Refused::Slot));
    }

    #[test]
    fn a_manual_table_without_the_class_is_refused() {
        let set = GENERATED.replacen("impl CoreWebView2 {", "impl CoreWebView2Settings {", 1);
        assert_eq!(written(&set), Err(Refused::Class));
    }
}
