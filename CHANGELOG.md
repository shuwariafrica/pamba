# Changelog

<!-- One section per release, newest first, headed by the version exactly as its tag names it
after the `v`: the tag v0.1.0 is "## 0.1.0". The release takes the section's text, to the next
"## " heading, as its notes; a tag with no section of its own is released with notes that say
so. -->

## 0.5.0-alpha.5

- `save_file` shows Windows' dialog for saving a file over the window and gives its callback, on
  the window's thread, the path she chose, or `None` where she closed it without choosing; the
  window goes on drawing beneath it and takes no input until it closes.
- `open_file` does the same for a file to open, and gives the file's path and bytes; a file
  larger than `Open::most` is refused as `Unopened::TooLarge` without being read whole.
- `pamba` adds `Save`, `Open`, `FileType` and `Opened` for what each dialog offers and gives, and
  `Unchosen` and `Unopened` for why it gave nothing.
- The act of an `act_row` holding the keyboard keeps it when the row widens and puts folded acts
  back; the keyboard went to the row's "More options".
- A screen reader says a foremost act's words where the program gives it no name of its own; it
  said no name.

## 0.5.0-alpha.4

- `slips` and `slips_asking` tell each control a person reaches with no name a screen reader can
  say as the new `Slip::Nameless`: its kind and the name the program gave it, where it stands, and
  the nearest name around it, said (`Within::Said`) or given by the program (`Within::Named`). A
  control is reached where she acts on it or reads it as an item, or where it takes the keyboard,
  in sight or scrolled out of view, enabled or not; one inside a collapsed expander, a closed pane,
  flyout or dialog, or a tab not selected is not. A name of spaces alone, or of an icon font's
  glyphs alone, is none, and so is the name Windows fills in for a kind given no words, such as a
  tree node's "TreeViewNode". The name is read as Windows gives it: a control's automation name,
  else, for a button, check box, radio button or list item, its content where that is text alone,
  not a panel of an icon and words; for a text box, its header else its placeholder; for a number
  box or combo box, nothing else. Acts in a row, choices in a group and the parts of a fact line
  are read too. A window's drawing reads no names.
- `Places::name_of` gives the name a drawing gave the control a predicate picks.
- A screen reader says the words of each item of a list drawn of `DataItem`s; it said none.

## 0.5.0-alpha.3

- A control is named by `control.named(name)`, a method of the new sealed trait `Nameable`, which
  every kind that takes a reference implements; it replaces `named(name)` and `element_ref`. It
  is the last call of the control's chain and gives back a `View`. The control's automation
  identifier is Pamba's: one written before is replaced. An act, a row, a row's menu mark and a
  choice group take their names by `Act::named`, `ActRow::named`, `ActRow::menu_mark` and
  `ChoiceGroup::named` in place of their `element_ref`.
- A drawing that takes out the control holding the keyboard, ask or none, no longer leaves Windows
  to move the keyboard to the window's first stop. Where the drawing gives the control's name to a
  control again, the keyboard stays on that one. Otherwise, where the program put the keyboard there
  and she has not moved it since, it goes where the window begins, else where the front part of a
  deck begins; where she brought it there herself, it goes to the next stop of her part of a deck
  that still stands, else the one before, else where her part begins, else where the window begins.
  Windows moves it only where none of these is drawn, and a screen reader hears one move.
- A row of acts whose drawing makes anew the act holding the keyboard keeps the keyboard on the act
  the drawing gives that act's name, else the act of its words, else the act now in its place, else
  the one before, with one move a screen reader hears.
- A document view that leaves the drawing tells how it left wherever its engine stood, so every
  view whose engine was asked for and not refused has a closing line: `HostingStep::Closed` where
  it closed its engine, the new `Dropped` where it left before its engine was given, and the new
  `Unclosed` where its engine was given but its web view was not found to close. An answer to its
  ask that comes after it left is told as the new `Late`, saying whether an engine was given.
- `fact_line(lead, fact, fixed)` draws a line whose fact is never cut: the fact stands beside its
  lead, on one line, where Windows measures that it fits at her font, scale and text size once
  the lead and the fixed parts have their widths, and beneath the lead, wrapping, where it does
  not. It moves without being made anew, so the keyboard stays where it was and a screen reader
  reads the parts in the same order.
- A row of acts starts its acts at its leading edge, as the rest of a pane lays out, where it
  kept them at its trailing edge; it still folds them by the width it is given.
- A window's or a part's beginning that Windows refuses at first, as an act of a row of acts
  refuses while its row is first laid out, is asked again after a pause, as an ask is, until it
  lands or her own move takes the keyboard elsewhere. A window that began at such an act left the
  keyboard on nothing.
- A window that first shows with a beginning nothing drawn holds gives the keyboard where Windows
  was taking it, else its first stop. It left the keyboard on nothing.
- A press of an act of a row of acts, by the pointer, Enter or Space, keeps the ask its step
  makes. After a key of hers on another control, a pointer's press on an act gave the ask up, and
  the keyboard stayed on the control the drawing took out.
- A step's ask that her own move gives up before its drawing stands no longer keeps the keyboard
  on a control that drawing takes out: it lands as it would after a drawing that followed no ask.

## 0.5.0-alpha.2

- A value a drawing gives outside the range its property takes, or one WinUI refuses as it is
  written, no longer ends the program. It is not drawn, the property keeps what it held, and the
  program is told once, through `Window::on_told`, as the new `Slip::Refused`, which names the
  element, the property, the value, why, and where in the drawing it stands where that is known.
  Among such values: a size or a least size below zero or not finite, a most size below zero or
  not a number (a size of NaN stays Auto), padding, borders and corners below zero or not finite,
  a font size not above zero, a grid row or column below zero or a span below one, a grid length
  below zero or whose least passes its most, and a window's client size, constraints or placement
  outside theirs. `slips` and `slips_asking` give each such value a drawing declares, a deck's
  parts out of sight included; the view a component of the program's own draws when it is shown
  is not read.
- `pamba_windows::ui` is `pamba-windows-reactor`: `windows-reactor` 0.101.0 as Pamba carries it,
  its setters recording what they are given and its writes leaving unwritten what lies outside a
  range or what WinUI refuses, in place of panicking. A program that also depends on
  `windows-reactor` itself holds that crate's types apart from these.
- `act_row` carries more of what a row holds. `Act::foremost(true)` draws an act as Windows'
  accent press, folded after every other act of the row. `Act::open(open)`, given to an act that
  opens a form, makes it a toggle to a screen reader and marks it, while its form stands open,
  with the bar Windows draws beneath the item in use of a row of peers; it keeps its own fill, and
  in the row's menu it is checked. A press of it does not change it: it shows open once a drawing
  says so. `Act::automation_name` names an act to a screen reader apart from its words.
  `Act::element_ref` gives an act a place: the keyboard asked of it stands on the act, and on the
  row's menu mark while the row has folded the act or the act is in the menu. `ActRow::menu_mark`
  gives the mark a place of its own.
- `ActRow::menu` takes `RowItem`s: an act, `separator()`, and `submenu(words, acts)`, which shows
  Windows' chevron. A line is drawn only between two items the menu shows. An act's sign is a
  `Sign`: one of Windows' named signs (`From<Symbol>`) or `Sign::glyph`, one glyph of Windows' icon
  font. A row written for 0.5.0-alpha.1 changes in two places: its menu's acts are given as
  `act(..).into()`, and a sign given as an `Icon` is given as a `Symbol` or a `Sign::glyph`.
- Two acts of a row, its menus included, given the same words, or two marked foremost, are told
  as `GivenTwice` to the new `GivenTo::Act` and `GivenTo::Foremost`: the first keeps them, and the
  later acts are left out or drawn plain. A `match` on `GivenTo` takes arms for both.
- A document view tells each step of how Windows hosts it, as the new `Told::Hosting`: its engine
  asked for, with the engine's data folder and the program window's handle; given, with its
  browser process, or refused, with Windows' code; the document sent and its journey's end; where
  the view stands and every window the engine's browser process owns, when the engine is given and
  when the journey ends; a failure of any of the engine's processes; and its close. Each line
  names the view by its number in the launch, so a view that shows nothing leaves in the log where
  its hosting went another way.
- A document that leaves the drawing closes its web view and the engine behind it.
- Every program's manifest asks Windows' common controls 6, so a program can call Windows' task
  dialog, and Windows' own dialogs and message boxes, `tell`'s among them, take their current
  look.
- `pamba_windows::ui::deck` keeps parts of a program in the window, each by its key while that
  key is given, and shows the part in front. A part out of sight keeps its scroll, its fields'
  text and selection and the keyboard's place in it. Where the program's count of her acts,
  `Deck::brought`, moves in a drawing, or the keyboard stood in the part that leaves, the keyboard
  goes to the last place it held in the part in front, else to where the part `begins_at`, else to
  its first stop, and a screen reader hears that one move, a part taken out with the keyboard in
  it included. A step's ask for the keyboard in that drawing wins, and the keyboard goes once, to
  the place asked. News, and her typing in a field outside the deck, leave the keyboard where it is.
  Of two parts given one key the first keeps it and the second is told as `GivenTwice` to the new
  `GivenTo::Part`; a front no part has shows nothing and is told as the new `Slip::FrontNotGiven`.
  A `match` on `GivenTo` takes an arm for `Part`.
- `Part::of` gives a deck's part as an input and a function that draws the part from it. A part
  out of sight whose input equals the last drawing's is not drawn again: its names, places, keys,
  copies and documents stand as that drawing gave them, and the program and `slips` are told what
  drawing it would tell. The part in front is drawn at each drawing, and `slips` draws every part.
  `Places::named_giving`, `Places::place_giving` and `Places::give_again`, with the new `Giving`,
  let a drawer give a part's names again without drawing it.
- `Part::begins_at` and `Window::begins_at` name where the keyboard begins, by the name the
  drawing gives that control with `named` or that place with `place`: the program's foremost act
  in what is in front, or its mark for more. A part's beginning is taken inside that part alone.
  The window's is taken when it first shows with no step's ask waiting, and when a step's ask
  comes to nothing in a drawing that took out the control holding the keyboard; where the window's
  is not drawn either, the keyboard goes to the stop after that control, else to the window's
  first stop. A beginning whose name nothing drawn where it may begin holds is told, as it is
  taken, as the new `Slip::BeginningNotDrawn`, and the keyboard goes as without one.
- A step's ask for a place that the drawing following it gives to no control and no place is
  told to the program once, as the new `Slip::AskedNotDrawn`, with where the step asked.
  `pamba_windows::slips_asking` gives the slips of the drawing that follows an ask, with no
  window, for a case that walks a program's steps. `Places::ask_at` takes where the ask was
  made, as `Places::named` does; `Places::ask` and `pamba_windows::focus` take their caller's.
  `Places::reference` gives the reference the newest drawing has for a name.
- A window that first shows with a step's ask for the keyboard waiting, or with its beginning
  stated, gives the keyboard there first: a screen reader no longer hears Windows' first stop
  before it.

### Fixes to 0.5.0-alpha.1

- `bring_into_view` brings a place into view where the step's drawing also mounts the scrolling
  area that holds it, as a pane or a day drawn anew. Before, such an ask came to nothing.
- A step's ask for the keyboard holds where the same drawing takes out the control that held the
  keyboard: the keyboard goes to the place asked, and a screen reader hears that move alone; where
  the ask comes to nothing, it goes as `Window::begins_at` says. Before, the ask was given up and
  the keyboard was left on the window's next stop.

## 0.5.0-alpha.1

- `pamba_windows::document` shows a document the program holds, by a name of the program's own,
  inert: no script runs in it, it asks the network for nothing, it goes nowhere, and nothing of the
  program is within its reach. A view that cannot be held so shows nothing. `pamba_windows::print`
  sends the document a drawing shows under that name to paper, on the default printer or a printer
  named as Windows lists it, and answers once with what came of it. A `Print` says how many copies,
  which pages and which way round; a printer alone is one copy of every page, portrait. Pages
  asked are printed once each in the document's order, however the runs overlap; a print naming a
  page past the document's last, as it lays out on the printer's paper, is refused with the
  document's count of pages before anything goes to paper. The document is printed at its own
  scale on the printer's default paper, 1 cm in from each edge, without its background colours and
  images and with no address or date around it, and no window of Windows' is opened. The engine
  keeps its data in a folder of each launch's own under the user's temporary folder. When the
  window closes the folder is removed but for what the engine, still closing, holds; that, and the
  folder of a launch that was killed, the next launch that shows a document removes.
- `pamba_windows::printers` lists the printers Windows holds, each with its name, whether it is
  her default, and whether a print to it puts ink on paper, goes elsewhere (a file, a fax) or
  Windows does not say. `pamba_windows::open_settings(SettingsPage::Printers)` opens Windows'
  settings for printers, where she adds one, chooses her default and sets each printer's own
  preferences.
- `pamba_windows::ui::act_row` draws a row of acts, each its words beside its sign, that keeps in
  view as many as its width holds and folds the rest into its own menu, by Windows' measure at her
  font, scale and text size, again whenever any of them changes. `Act::fold_order` says which fold
  first; acts given none fold from the row's end. `menu` adds the row's own items after the acts
  it folds. An act's press is handed back as a button's is.
- `pamba_windows::ui::choice_group` offers a group of choices, each a value of the program's and
  the words that name it, and tells the program only a choice she made herself, by its value,
  against the choices shown when she made it. `choosing` holds a choice and refuses a value not
  offered (`ChoiceNotOffered`).
- `pamba_windows::copies` gives a border copies of what it holds: Ctrl+C or Ctrl+Insert where the
  keyboard stands inside it, outside a field she types in, copies its first copy; where she has
  selected text, it copies her selection. A copy is `Copied::plain` or `Copied::protected`; a
  protected copy stays out of clipboard history and off her other devices, and text inside a
  border that holds one cannot be selected.
- `pamba_windows::copy` takes a `Copied` in place of a `&str`: `copy(&Copied::plain(text))` copies
  as it did.
- Asking the keyboard to a place where it already stands, on whatever inside the place holds it,
  leaves it there. A combo box's list, a date picker's calendar, and a flyout attached to a control
  of the place stand inside the place while they are open.
- A date picker's calendar opens with the keyboard on the day the picker holds, else on today,
  or, where today is not among the days it offers, on the end of them nearer today, whether Enter
  or a click opened it; before, Windows put the keyboard on the month's name, three Tabs from the
  days. `DayPicker::today` states the program's today and gives the picker as a `Dated`, which
  takes only where it stands in its parent, so everything else is set on the picker first; a
  picker given no today opens on the computer's.

### Fixes to 0.4.0

- A press she cannot have seen no longer moves the keyboard, whatever the control and whether by
  mouse, finger or pen: it stays where it stood. Before, the control the press fell on took the
  keyboard though it took nothing else of the press. A finger's or a pen's tap on a check box or a
  radio button a drawing put where it last touched, within her double-press time, takes nothing,
  as a mouse's click does; before, it ticked the box or chose the button. A button, a hyperlink, a
  repeating button or a menu's item so pressed and released hands the press to the program's
  `unseen` at its release, by every kind of pointer alike.
- A finger's or a pen's tap on a control a drawing made or moved under it within her double-press
  time is one she cannot have seen, as a mouse's click there is; before, it was taken as her press.
  Each kind of pointer rests where it alone was left, so a finger's touch elsewhere leaves the
  mouse's next click, where it rests unmoved, judged as before the touch.
- A date picker she presses takes the keyboard, as a button does, so that closing its calendar
  returns her to it; before, the keyboard went back to whatever she had pressed before, where her
  next Enter acted again.
- A press on an item of a menu, which the menu's opening put under her resting pointer within her
  double-press time, comes to nothing: the item is not chosen, the menu stays open, the keyboard
  stays where it stood, and her next press after a move is taken. Every menu is alike: a row's,
  where its folded acts stand, a press's, a thing's own and one in the window's title band. Before,
  the press chose the item, the second half of a double press that opened the menu included.
- A panic while `run` runs, in the program's handling or in Pamba's, leaves its place and its first
  words in the report Windows keeps of the program's end (the keys `Panic1At` and `Panic1Said`),
  and the whole line with a backtrace in the debugger's output, before the panic hook the program
  set is called. Before, a program with no hook of its own ended with no word anywhere: Windows
  gives a program of its own subsystem no standard error.

## 0.4.0

Pamba is written in Rust. The .NET runtime of 0.1.0 to 0.3.0 is gone, and nothing of its API
carries over.

- `pamba`, the loop. A `Program` answers each message by changing its state and returning its side
  effects as data; a `Performer` carries them out on one platform; a `Loop` runs the two on the
  thread that draws. `Manual` runs a program and its performer in a test with no window and no
  second thread. `Places` keeps, for a platform's layer, the places a program names from one drawing
  to the next, and retries an ask the platform cannot carry out yet. `Places::place` gives a name to
  a place round part of a drawing as `Places::named` gives it to a control, and an ask of a name the
  drawing gives to both goes to the control. `Sender::wrapping` gives a part of a program a sender
  for its own messages, made from the whole's by a function. `Pressed` is what a program a person
  presses in a window says beside its logic: `answered`, whether its state holds what her last press
  came to, which every such program states; `again`, what is taken in place of a press made again on
  the control pressed last before the window had shown that; and `early`, what is taken in place of
  every other press made too early. `Loop::again`, `Loop::early` and `Loop::unseen` hand such
  presses to them.
  `Pressed::Place` is the type a program names the keyboard's places by (`Never` where it asks the
  keyboard nowhere). What a person types after a press whose step asks the keyboard to a place, and
  before the keyboard has come there, is typed into the place when it comes, all of it or none: her
  Enter made in that time reaches `ahead`, with how many characters she typed before it, and the
  keys that did not arrive reach `lost` as a `Lost`. What she types after an Enter that takes is
  typed ahead of the place that Enter's own step asks the keyboard to. A pointer's press on a
  control a drawing put under it less than her double-press time before, where she did not move
  the pointer there since, reaches `unseen`. Each of the three
  takes nothing where the program does not answer it. `Places::give_up` also gives up the ask that
  waits for its drawing, and gives the name it gave up.
- `pamba-host`, what a program asks of the computer it runs on, with no window and no drawing, on
  every platform. `session::switch_user` says once whether the computer offers to leave the screen
  to another person: the act, `SwitchUser`, whose `now` leaves the screen and answers `Stayed`
  where the platform refused, or `Unoffered`, which says why not. On Windows it is offered where the
  administrator has not hidden switching and another person can sign in: more than one enabled
  account, or a computer joined to a domain or to Entra.
- `pamba-windows`, the Windows layer. `run` opens a program's window, drawn with WinUI 3 through
  Microsoft's `windows-reactor` 0.101.0, whose controls are all under `ui`. A window's backdrop is a
  `SystemBackdrop` given to `WindowVisuals::backdrop`, and a reactor `Component` a program writes
  itself draws in `view(&self, input, &mut ViewContext<Self>)`. A control made pass-through with
  `is_hit_test_visible(false)` cannot be pressed by the pointer at all; a program disables a press
  with `is_enabled(false)`. A moment after the window first
  stands, the layer checks that its content fills it, and where it does not, has Windows tell the
  window its size again. The check reads the size the content is laid out at as well as the size of
  its child window, and `Window::on_told` tells the program what it found and mended, as an
  `Unfilled` that says itself in one plain sentence for the program's log. `Messages` turns what a
  control reports into a message of the program's, and `Messages::routed` lets a program take a key
  or a pointer for itself. `Messages::press` wires a control's press so that it is taken once: of
  presses of one control in quick succession, each within the person's double-press time of the one
  before, only the first counts, by any hand. A press counts from the first frame drawn once the
  program is answered, and from the drawing that followed the last news the program took: one made
  earlier goes to the program's `again` where it fell on the control pressed last before what that
  press came to was shown, and to its `early` otherwise, as does a screen reader's or voice
  control's press that runs within the person's double-press time after either was shown. Enter
  after a figure she typed into a field her own press brought the keyboard to is taken however soon
  after the field was shown. `run` takes a `Pressed` program. `Messages::callback_press` takes a press that reports a value, such as
  a menu's item, the same way, and `Messages::routed_press` a key the program takes for itself. Each
  such press waits until every text field holding what the person typed before it has told the
  program, so a press behind a busy window steps her whole entry; one held two seconds is told as
  `Told::Held`. A pointer's press moves the keyboard only onto something that takes it: a press on
  the window's ground, on words or on its title band leaves the keyboard where it stood. `named`
  gives a control a name of the program's, and `focus` stands the keyboard at it once the drawing
  after the step stands, asking again for a control Windows shows a moment later, such as a field in
  an expander the person has just opened, until the person presses a pointer or a key that moves
  the keyboard,
  so that a form a menu's item opens takes the keyboard after the menu closes. Where the drawing
  gives the name to no control and to a `place`, `focus` stands the keyboard at the first control
  inside the place that takes it: a date picker, or whichever control a part of the window holds
  first. No key of hers presses what holds the keyboard while what she types waits for the place it
  was asked to, and `Told::Lost` tells the window's log of every key that did not arrive. Enter, and
  Space where no field holds the keyboard, do not press a control that `focus` brought under the
  keyboard, that the keyboard came to as a drawing took out, collapsed or disabled what held it, or
  that a drawing gave another name where the keyboard rests, as when another press is drawn in the
  place of the one she pressed, until her double-press time has passed since it came; where her
  own press made the drawing, her typing into the control makes it hers sooner. Every other move of the keyboard is hers: a screen
  reader's, any program's through UI Automation, and the program's own where it asks
  `windows-reactor` directly rather than through `focus`. A mouse resting where a drawing puts a
  control does not press it: a press, a hyperlink, a repeating button or a menu's item wired with
  `press` hands the press to `unseen`, one wired with `message` takes nothing, and every other
  control takes nothing of it. A mouse moved there after the control came was aimed, and its
  press is hers, as is one on a control only her own scroll brought under it. A finger's or a
  pen's tap on a check box or a radio button a drawing put where it last touched is taken as
  Windows takes it. On a button wired with `press` or `message` a drawing put there, it is no
  press within her double-press time on that button. A field of one line holds its text selected when the keyboard comes to
  it by Tab or by `focus`, so what she types replaces the value; her pointer places the caret, and
  Windows' own moves leave her text as it was. Every element that takes the keyboard is marked as
  Windows marks a button, outside its edge, a border made a stop included. `ui::ScrollViewer` holds
  its content clear of its every edge by the room the widest of Windows' own marks takes, a check
  box's, 7 view pixels across and 3 down, so a stop at a scroller's edge is marked whole, and
  `ui::InsetContent::inset_content` puts content into a `ScrollView` the same way. A stop the
  keyboard comes to beyond a scrolling area's edge, in any scrolling area, is brought into view
  with its mark whole, as far outside its edge as its own style draws it.
  `place` gives part of the drawing a name of the program's as the place where an answer arrives:
  `bring_into_view` moves every scrolling area it stands in as little as shows it, once the drawing
  after the step stands, and `announce` says words to a screen reader without moving the keyboard.
  `copy` puts text on the clipboard. `WindowThread` lets any thread ask work of the window's thread,
  which runs it there with the window's `WindowHandle` once the window stands, and refuses with
  `Unrun` once the window has gone. `WindowHandle::bring_forward` restores the window where it was
  minimised and asks Windows for the foreground, and answers `Behind` where Windows keeps it behind.
  `tell` says a word through Windows itself where WinUI could not start. `Window::on_appearance`
  tells a program how Windows draws now, the person's colour mode and her contrast theme, and
  `ui::FillColor` names thirteen colours of Windows' theme that `windows-reactor` does not, each
  resolved for that appearance by `Appearance::brush`. `Appearance::accent` gives the accent as the
  ground of a filled mark together with the words that stand on it, which under a contrast theme are
  the theme's own pair for what is selected. `ui::CalendarDay` is a day of the calendar as a program
  holds one, and `ui::DayPicker` has Windows' date picker hold that day and tell the day a person
  picks, the same day in whichever time zone the computer is in. `CalendarDay::new` says why three
  figures are no day (`NoDay`), and `ui::Days` holds the days a picker offers with the day it holds
  among them, refusing a day that is not offered (`NotOffered`): Windows would show another day in
  its place.
- A name a drawing gives to two controls, or to two places, does not end the program: the first
  in the drawing's order keeps the name, and the end of the drawing tells of it as a `Slip`, with
  the name and the two lines of the program's code that gave it. `named` and `place` take any name
  that is `Debug`, and a program's wrapper of either is `#[track_caller]`, so that the line told is
  the drawing's. `Places::end` gives a drawing's slips. `Window::on_told` is the window's one
  callback for what the layer tells: a `Told`, an unfilled start or a slip, each told once.
  `slips` reads one drawing's slips with no window, for a case over every state a program can be
  in. `Slip` and `Told` gain kinds as the layer learns to find them, and a program takes those it
  does not name in one arm.
- A key given to two children of one element, or to two items of one menu, does not end the
  program where `ui::keyed` makes them. Among children the first keeps the key and each later one
  is drawn under a key the layer makes; among a menu's items, its submenus' included, the first
  keeps it and each later one is left out. Each key is told as a `Slip`, with the line of the
  `keyed` call, once for each run of drawings that give it twice.
- `pamba-windows-build`, what the build script of a program on the Windows layer calls, so that
  the program starts on a Windows computer that has no Windows App Runtime installed. It stages
  the runtime beside the executable, with the licence texts of its two packages in `licenses`,
  and takes each of its two downloads only where its SHA-256 is the one this version holds. A
  build at an earlier revision of this rewrite kept the packages in
  `%LOCALAPPDATA%\pamba\windows-app-runtime\`, which can be deleted once no program on the
  machine builds at such a revision.
