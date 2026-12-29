# pamba-windows-reactor

> **Status:** pre-release and under active development. The API is not yet stable.

[`windows-reactor`](https://crates.io/crates/windows-reactor) 0.101.0, Microsoft's declarative
WinUI 3 library, as [Pamba](https://github.com/shuwariafrica/pamba)'s Windows layer carries it.
A program on Pamba takes it through `pamba_windows::ui`; it is not meant to be depended on apart
from Pamba.

`windows-reactor` 0.101.0 ends the process on a value outside the range its property takes: its
setters panic on many such values, and a value WinUI refuses as it is written is unwrapped where
the drawing is applied. A size a program computes that goes below zero, or is not a number, at
one window's width ends the day of the person using that program. In this crate such a value is
recorded as given, is not written, and leaves the property as it held; it is told through
`on_refused`, and `refused` and `refused_visuals` read a declaration for every such value before
it is drawn.

## How it differs from windows-reactor 0.101.0

- `Cargo.toml` is Pamba's: the package's name, version and licence are the workspace's, its
  dependencies are Windows' alone, and its lints are the release's with `map_unwrap_or` and
  `wrong_self_convention` allowed, which the release's own code trips on Pamba's toolchain. This
  readme and `LICENSE` stand for the release's `readme.md` and licence files.
- `src/refused.rs` is added: the ranges a declared number must lie in (WinUI's own, from
  Microsoft's pages and from what WinUI was seen to refuse, and the reactor's own), `Refused`,
  `Refusal`, `Range`, `on_refused`, `refused` and `refused_visuals`. `src/lib.rs` declares it,
  and makes the crate empty off Windows.
- `src/generated_declarations.rs`: the 37 setters that asserted a range record their value;
  `on_key_down` is added beside `on_key_up`, a key going down that no element inside has
  handled; `TabView`'s `on_close_requested` and `on_reordered` say which key an unkeyed tab is
  told by. `src/generated.rs` declares its event, `src/native/generated.rs` wires it as `KeyUp`
  is wired, and `src/native/bindings.rs` binds `UIElement`'s `KeyDown` as it binds `KeyUp`, in
  the slots the release left unbound.
- `src/flow.rs` is added: `compose_flow_with`, by which the host gives the thread the panel a
  `Flow` is made as. `src/generated.rs` declares `Flow` as a visual kind with children, after
  every kind the release declares; `src/generated_declarations.rs` declares its builder; and
  `src/native/generated.rs` makes it through that panel and reaches its children as a panel's.
  `src/nameless.rs` reads it as a container.
- `src/access_keys.rs` is added: `declared_access_key`, by which the layer knows each element the
  crate made and the access key its declaration chose, and `access_keys_named_twice`, the read of a
  declaration for a letter two elements of one scope name. `src/lib.rs` declares it.
  `src/generated.rs` declares `AccessKey` as a property of every visual kind, sorted after every
  other; `src/generated_declarations.rs` declares `access_key` beside `automation_id`; and
  `src/native/winui/objects.rs` records each element made, released and given an access key, and
  writes the access key to no member. `src/nameless.rs` lends the read its rules for what is in
  sight.
- An element says the look it and all it holds are drawn in: `src/generated.rs` declares
  `RequestedTheme` as a property of every visual kind, sorted after every other;
  `src/generated_declarations.rs` declares `requested_theme`, which takes a `WindowTheme`; and
  `src/native/winui/objects.rs` writes it to the element's own `RequestedTheme`, since Windows
  has no such dependency property on every kind, and clears it to the look of what holds the
  element.
- `src/reconcile/unheard.rs` is added: a property whose newest value a control has reported, and
  whose message still waits behind others, is left as the control holds it by every drawing made
  before the program is handed that message. The release wrote the program's older value over it.
  `src/reconcile/plan.rs`, `feedback.rs` and `runtime.rs` and `src/component/mod.rs` call it.
- `src/identified.rs` is added: `identified`, by which the layer reaches an element by the automation
  identifier its declaration gives. `src/lib.rs` declares it, and `src/native/winui/objects.rs`
  records each identifier given and each element released. `src/reconcile/mod.rs` opens an object id's
  fields to the crate, for its tests.
- `src/unable.rs` is added: `unable` and `Unable`, the read of a declaration for whether what an
  element reference names can take the keyboard as declared. `src/lib.rs` declares it.
- `Flyout` tells its program it opened and closed: `src/declaration.rs` declares
  `Flyout::on_opened` and `on_closed`, `src/reconcile/` carries them with the flyout's mutation,
  `src/native/winui/attachments.rs` hears `Opened` and `Closed` on the flyout it makes, and
  `src/native/bindings.rs` binds `FlyoutBase`'s `Opened` as it binds `Closed`, in the slots the
  release left unbound.
- A dropped file with no path of its own is read: `src/declaration.rs` declares
  `DragDropAction::pathless_into`, `DroppedStorageItem::kept` and `DroppedKept`;
  `src/native/winui/events.rs` reads each dropped file with no path of its own into a numbered file
  of that folder on Windows' thread pool while the drop is held open; and `src/native/storage.rs`,
  written by Pamba's `tools/bind` from Windows' metadata, binds the file's stream.
- `TeachingTip` takes content: `src/generated.rs` declares its `Content` relation as
  `ContentDialog`'s, `src/native/generated.rs` sets it as `ContentDialog`'s is set, and
  `src/generated_declarations.rs` declares `TeachingTip::content`.
- `src/declaration.rs`: `GridLength::Pixel`, `Star`, `min` and `max`, and
  `ResourceOverrides::set` for a thickness or a radius, record their value.
- `src/window.rs`: `WindowVisuals::client_size`, `initial_placement` and `constraints`, and
  `WindowPolicy::client_size` and `minimum_client_size`, record their value; `applied` gives the
  copy a window applies, telling only the values outside their range not told before, each
  compared as it is told, so that a size of NaN is not told again.
- `src/ir.rs`: `validate_property` leaves a vector's range to the ranges.
- `src/declaration.rs`: `ThemeBrush::resource_key` is public, so Pamba writes a theme brush into
  markup it loads itself.
- `src/native/winui/objects.rs`: `set_properties` and `set_transition_properties` skip and tell a
  value outside its range, and a write WinUI refuses.
- `src/native/winui/style.rs`: a resource outside its range is skipped and told.
- `src/native/winui/window/mod.rs`: a window applies its visuals and its policy as `applied`
  gives them, keeping the values outside their range it told last, so that each is told once
  while it stands.
- A list item is shown by one container at a time and carries its own menu:
  `src/native/winui/containers.rs` is added; the list template in `src/native/winui/relations.rs`
  names its content's presenter where the release binds it; `src/native/winui/objects.rs` hears each
  list's `ContainerContentChanging` and gives the container its item's content and menu, taking the
  content from the container that showed it before, the menu as the container's attached flyout,
  and hears each list's `ContextRequested`, opening an item's menu at the pointer, or at the item's
  start where a key asks; `src/native/winui/attachments.rs`
  holds a data item's menu in the item; `src/generated_declarations.rs` declares `DataItem::menu`
  and `src/ir.rs` admits it; and `src/native/items.rs`, written by Pamba's `tools/bind` from
  Windows' metadata, binds the list's containers and where a menu opens. In the release, a list item
  drawn with content and dragged to another place ends the process.
- `ListView::virtual_source` builds a list view's rows only as Windows shows them, each row the
  program's own view, while Windows keeps the list's keys, choosing and focus mark:
  `src/generated_declarations.rs` gives `ListView` the setter; `src/ir.rs` admits a source for a
  list view's items and `src/reconcile/virtualization.rs` keeps it, as for an items repeater's;
  `src/native/winui/virtualization.rs` gives the list its source and puts each row's realised
  shell in the container Windows shows it in, taking it back when the container is reused, and
  names the container as the row's view is named, or by its text where it is a text block with no
  name; `src/native/winui/adapter.rs` and `objects.rs`
  hand the list's containers and its rows' names to it; and `src/native/items.rs` binds the name.
- `src/lists.rs` is added: `compose_lists_with`, by which the host gives the thread the object each
  list view is made as, so that a list can be read as a table. `src/lib.rs` declares it, and
  `src/native/generated.rs` makes a list view through it where one is given.
- A list view takes a header, which scrolls sideways with its rows: `src/generated.rs` declares its
  `Header` relation, `src/generated_declarations.rs` declares `ListView::header`,
  `src/native/generated.rs` sets it, and `src/native/items.rs` binds the setter.
- A list view tells its program the place of a row she presses, or chooses with Enter, and the
  modifier keys held as she did, as `src/declaration.rs`'s `ItemInvokedInfo`:
  `src/generated.rs` gives `ListView` the `ItemInvoked` event, `src/generated_declarations.rs`
  declares `ListView::on_item_invoked`, `src/native/generated.rs` turns Windows' item press on
  while it is told and hears it, and `src/native/items.rs` binds the press.
- A list view's arrows can move the keyboard without choosing: `src/generated.rs` declares the
  `SingleSelectionFollowsFocus` property, `src/generated_declarations.rs` declares
  `ListView::single_selection_follows_focus`, `src/native/generated.rs` maps it to its dependency
  property, which `src/native/winui/mod.rs` takes from `src/native/items.rs`'s binding.
- A tab carries a sign before its header: `src/generated.rs` declares `TabViewItem`'s `IconSource`
  as `TitleBar`'s, `src/generated_declarations.rs` declares `TabViewItem::icon`,
  `src/native/generated.rs` and `src/native/winui/` set it and load its image once the tab is
  loaded, and `src/native/bindings.rs` binds its property in the slot the release left unbound.
  A tab's or a title bar's icon drawn as a path, with which WinUI ends the process, is refused as a
  value outside its range is.
- A field's text written by the program leaves a caret that stood at its end at the end of the new
  text: `set_edit_text` in `src/native/winui/mod.rs`. In the release it stands where it stood.
- A tab's header takes a view, as an expander's does: `src/generated.rs` declares it as
  `TabViewItem`'s `Header` relation, `src/generated_declarations.rs` declares
  `TabViewItem::header`, `src/native/generated.rs` and `src/native/winui/mod.rs` set it, and
  `src/nameless.rs` gives a tab headed by words alone the name and the tooltip WinUI gives one
  headed by a string.
- Any element can be painted over what stands beside it: `src/generated.rs` declares the
  `CanvasZIndex` property, `src/generated_declarations.rs` declares `canvas_z_index` with the
  attached setters, `src/native/generated.rs` maps it, and `src/native/bindings.rs` binds its
  property, which the release left unbound.
- Text can be selected unasked, and never inside what takes a press: `src/component/taken.rs` is
  added, by which a declaration's environment holds whether something around it takes her press (a
  press, a tooltip, an item of a list she chooses from or opens, a field's or an expander's heading,
  an element with a handler for the pointer). `src/generated_declarations.rs` declares
  `TextBlock` and `RichTextBlock` selectable as they are made; `src/component/expand.rs` tells the
  environment down the tree and takes the selection from text inside such a thing, whatever its
  declaration asks; and `src/declaration.rs`, `src/reconcile/` and
  `src/component/virtualization.rs` keep it with a list's rows, which are built later.
- The doc examples name the crate `pamba_windows_reactor`.
- `src/tests/` holds this crate's own cases alone: `refused.rs` a case per range, among them the
  window's placement and sizes, `nameless.rs` and a list item's menu. The release's own tests, its
  examples that must not compile, and the items only they used, are not carried, and it keeps
  no such example of its own.

Everything else is the release as published.

## When it ends

It is kept in step with each release of `windows-reactor` Pamba takes, as the same changes at the
same places. It is retired once `windows-reactor` itself neither panics on such a value in its
setters nor ends the process where WinUI refuses a value it writes, telling it through a hook or
by fallible setters instead, carries every other change above, and Pamba then takes
`windows-reactor` again. The request to
`windows-reactor` for both is
[microsoft/windows-rs#5551](https://github.com/microsoft/windows-rs/issues/5551).

## Licence

`windows-reactor` is offered under the MIT licence or the Apache License 2.0, at the user's
choice. This crate takes it under the Apache License 2.0 and is offered under that licence alone:
see `LICENSE`, which keeps Microsoft's copyright notice.
