# Changelog

<!-- One section per release, newest first, headed by the version exactly as its tag names it
after the `v`: the tag v0.1.0 is "## 0.1.0". The release takes the section's text, to the next
"## " heading, as its notes; a tag with no section of its own is released with notes that say
so. -->

## 0.5.0-alpha.18

A program written on 0.5.0-alpha.17 builds on this version as it stands. One thing it does differs:
the keyboard no longer comes to rest on nothing.

- The keyboard is never left where no key is heard. A drawing could take out what held it while an
  ask of the program's came to nothing, and then nothing held it until she pressed something with
  the pointer. Once nothing has held it for a fifth of a second it is brought to where the window
  begins, or to what stands first; where something is still on its way to take it, that is given a
  second. `on_told` is told of it, as `Told::Unheld`, with how many times so far. Nothing is ever
  taken from what holds the keyboard.
- An ask for the keyboard at a place that a drawing has just made anew reaches the new one. What the
  drawing had taken out was still counted as standing there, so the ask was taken for answered.
- `Scene::drags_across`: a plain drag moves her across a scene seen through a camera, as it does
  across a plan, for a place somebody works in and knows by the way round it lies. The right button
  or Shift turns it, and so does Ctrl with an arrow; an arrow alone moves across it. What she looks
  at stays over what stands there, so that no drag takes the place out of sight, and Home brings
  back the sight the program gave.

## 0.5.0-alpha.17

A program written on 0.5.0-alpha.16 builds on this version as it stands, unless it matches on
`Passage`, which has one case more, `Out`. What it draws differs so: a thing of a scene that takes a
press rises under the pointer and is lit, where a pale sheet lay over it; a solid that is `exact` or
that `glows` keeps its own colour under every light; a press on a part of the ground that takes none
reaches the floor beneath it; a view comes and goes by its motion's `ease`, where it did so at an
even pace; and a view in a row keeps to its `max_width`. In `pamba-windows-reactor`, `KeyEventInfo`
has one field more, `in_text`.

- The whole window in a mode of its own: `Window::mode(Some(Mode::Dark))` draws the window, its
  title bar and everything in it in that mode whatever Windows is set to, for a program in which
  each person chooses; `None` follows Windows. A contrast theme stands over it.
- A part of a window in a mode of its own: `mode(Mode::Light)` or `mode(Mode::Dark)` on any view
  draws it and all it holds as Windows draws that mode, whatever mode the window is in. Windows'
  own controls inside it, each `ThemeColor` and each colour of the program's `Theme` follow. Under
  a contrast theme Windows draws that theme everywhere.
- Many presses as one stop of the keyboard: `Element::walked_by_arrows` has Tab come into a view
  once and the arrows go from thing to thing in it by where each stands, for whatever a program
  lays out by hand: the marks of a chart, the days of a month, the visits on a `plan`.
- A pointer over a thing: `Element::on_pointer_over` tells the program when a mouse or a pen comes
  over a view and when it has left, each once, for what a program shows of a thing while she
  points at it. A finger tells nothing there, and `Tester::point` says it in a case. A solid or a
  group of a `scene` that takes a press is told too, once the pointer has rested on it a moment.
- A scene lit by a light of its own: `Scene::light` gives a place its hour. `Light::DAY`,
  `Light::NIGHT` and every hour between (`Light::toward`) are one light with a place in the sky,
  which throws each solid's shade on the ground and on the other solids, the sky itself, and how
  much of its lamps a scene takes; so a place is said once, in the paints of what it is made of,
  and is pale at noon and dim under its lamps at night. A `lamp` then lights whatever stands in
  its pool, a cloth and whoever sits at it as much as the floor, on a floor above the ground's as
  well. A thing sits in a soft shade where it meets its floor, with nothing said for it.
  `Solid::glows` has a solid give light of its own: at once it stands in exactly its paint, and at
  more it is brighter than white. A light that a later drawing changes comes to the new one over a
  moment. A scene with a `ground` of its own is drawn so by a renderer of Pamba's own (Direct3D
  11, in a picture that Windows lays under everything the window draws, on a thread of its own, so
  a camera on its way is drawn at the screen's speed whatever the program is doing); a scene with
  none, every scene under a contrast theme, and every scene on a computer that gives no device is
  drawn by Windows' own scene renderer, in paints as the scene's light would show them. A program
  names neither. `PAMBA_SCENES=windows` in the environment leaves every scene to Windows'.
  `examples/evening` is a dining room from noon to night.
- `gives_way(GivesWay::Up(rank))` and `gives_way(GivesWay::Out(rank))` on a flat thing of a scene
  have it give way where it would lie over another once her eye rests: it moves straight up the
  glass by as little as frees it, with a hair down to where it belongs, or it is not seen until
  there is room. The lower the rank, the sooner it is laid; what says nothing stands where it is
  drawn, and everything gives way to it. So the words of things that stand close together never
  lie over one another: a table's number stays, the flag that calls keeps its place, its
  neighbour's flag stands clear above it. It is pressed where it is seen. While the camera travels
  each keeps to its thing as it was laid. It holds where Pamba's own renderer draws the scene's
  words.
- `Scene::on_rest(message)` sends the program a message each time the camera has come to rest
  after going somewhere: where a drawing sent it, and where her hand left it. A program draws the
  new sight with what already stands, so that the eye sets out at her press, and adds what is
  costly to make once the eye is there and nothing moves.
- `Framing` says how a scene that `frames` a part of itself is seen in a room, before the scene is
  drawn: `Framing::new(camera, lens, least, most, margins, room)` takes what the scene is given
  and the room it will have, and answers `unit_at(place)`, how many effective pixels a unit is at
  a place; `on_glass(place)`, where the place comes to stand; and `lying(place, wide, deep)`, the
  room of a rectangle that lies there. Under a lens what is further is drawn the smaller, so one
  measure does not hold all over a scene: a program that writes on its things as much as each has
  room for asks the measure where the thing stands.
- `Mesh::tinted(|point| colour)` gives a form of the program's own a colour at each corner, by
  where the corner stands; between corners the colours run into one another. The colour multiplies
  the solid's paint, so a solid painted white is drawn in exactly these colours, lit as any other.
  It holds for a solid at rest among others and for one that travels.
- `Scene::on_span(says, message)`: she pulls out a rectangle on a scene's ground. It lies there
  from where her hand went down to where it is, what `says` makes of it (its size, in the
  program's words and measure) is written beside her hand as she pulls, and the program is sent
  its two corners as a `Span` when she lets go. A plain drag on such a scene's ground pulls the
  rectangle and no longer turns the scene or moves a plan. Nothing is pulled out by keys yet.
- A press on a part of the ground that takes none (`Solid::floor` with no `on_press`) is a press
  on the floor beneath it: a slab laid on a plot she presses no longer takes the plot's press
  away. A solid that stands still hides what stands behind it.
- A solid that is `exact`, or that `glows`, takes no light in a scene that Pamba's own renderer
  draws, as both have always said. Until now that renderer lit it like any other solid, so it
  stood near its paint only while the scene's light was near white: under a night it went as dim
  as the floor beneath it, and a ring or a flag in a colour that means something lost that colour.
- `arc` is a part of a ring, from one turn round to another: how much of something has run, laid
  round the thing it is of. `Group::scaled` draws a group and all it holds at another size, so
  that a place written once in its own measure is a model on a map and itself where she walks into
  it.
- Each row of the old vocabulary's `Table` is held by the key it says, as every view with a key
  is: a press that began on a row that leaves is not the next row's.
- `Surface::depth` and `Surface::shadow` now say what they always did: a surface that stands
  above its page is drawn over its neighbours that stand lower, whatever the order they were
  written in, so a ground that other views are laid on as neighbours is given no depth of its
  own. Nothing in the library changed.
- A scene behind her work: `Scene::backdrop` stands a scene behind something else as a picture
  of the place, a cook's tickets over her kitchen, a form over the room it is about. Its solids
  are drawn on its ground under its light and lamps; nothing of it takes a press, the pointer
  or a key, it is no stop of Tab and is told to no screen reader, and the words and other
  views among its solids are not made. The same scene is worked in one moment and stands
  behind her work the next, written once.
- A solid or a group of a scene that takes a press answers her pointer by itself: under it the
  thing rises as far as three effective pixels are where it stands and more light falls on it,
  a quarter more on its top and three fifths more along the edges round its top, reckoned as
  light so that a dark thing stays dark; under her press it goes down a hair
  beneath where it rests; and it settles back as her pointer leaves, the one before already on
  its way down as the next sets out. `Solid::lifts(Lift)` and `Group::lifts(Lift)` say
  otherwise: `Lift::by(units)` for a travel that is a fact about the thing, `Lift::on_glass`,
  `lighter`, `edged`, `within`, and `Lift::STILL` for a thing whose answer the program draws
  itself. Nothing passes through the program and nothing of the scene is made anew for it: the
  thread that draws carries the parts of the thing where they stand in the picture, so a thing
  answers at the speed of the screen however busy the program is. Until now the thing under
  her pointer wore a pale sheet, for which every solid of the scene was made corners again at
  each thing her pointer crossed. Nothing rises for somebody who has turned Windows' animations
  off: the light stands at once. Where Windows' own renderer draws a scene, the pale
  sheet stands as before. A scene's ground no longer keeps a thing marked that her pointer has
  left for something else of the window.
- A window is drawn again only after a step of its program, or when Windows begins to draw
  otherwise. Until now it was also drawn after each piece of the window's own keeping (work
  handed to its thread, a wait that ended), so that every message a program took drew its whole
  window twice: its `view` ran twice, and the second drawing was compared with the first and
  found the same. An ask made between two steps (the keyboard sent somewhere, a print) still has
  the drawing that carries it out.
- A drawing that gives a scene what already stands in it asks nothing of the renderer: no
  solid is made corners again and no picture is drawn. A program draws its whole window after
  every step, and until now each step had every solid of every lit scene made again and the
  scene drawn, whatever the step was.
- `Lamp::strength` takes up to 4: above 1 a lamp gives that many times its paint's own light,
  as one hung low over what matters most, so that one thing of a scene can be lit far above the
  rest. It was held to 1. Where Windows' own renderer draws the scene a lamp is whole from 1 on.
- `Passage::Out` has a view come out of the thing it belongs to and go back into it: it grows
  out of a point given from its own top left corner, which is where the thing stands on the
  glass and need not lie inside the view, and shrinks into that point as it goes. A sheet
  taken up from a table comes up out of the table. `Motion::passing(coming, going)` says how
  long a coming and a going take, where it was 180 milliseconds for every one; and every
  coming now follows the motion's `ease`, and every going follows it backwards, so that what
  comes to rest gently sets out gently. Until now a view came and went at an even pace
  whatever its `ease` said.
- Where a program asks what its drawings cost and the environment names a file as
  `PAMBA_COST_WRITTEN`, each drawing's changes are written to that file by kind before they go
  to Windows: how many of each kind, and which properties and events were set most. A window
  that writes while nothing in it changes says there what it writes.
- A view in a row that says a `max_width` and does not grow keeps to it. Its words took all the room
  they asked for and were written over what stands beside them.
- `Framing`, and a scene that `frames` a part of itself, frame what is far larger than the camera's
  own distance: a yard some hundreds of metres across, seen from a dozen units off.
- A word that fills its room in a scene exactly is written whole. It was cut: a table's "12" stood
  on its top as a "1" and three dots.

## 0.5.0-alpha.16

This release remakes the library. A program written on 0.5.0-alpha.14 changes as "Moving" says.
0.5.0-alpha.15 was never published: what it held is in this release, and its section below says what
that was.

**What a program is written with**

- `pamba_windows::view` is the crate's own drawing vocabulary. A view is plain data that carries
  the messages it sends, so `fn view(&Program) -> Window<Message>` is a pure function and no
  `Messages` is threaded through a drawing. `View::map` draws a part with messages of its own.
  - Words and what is read at a glance: `text`, `icon`, `badge`, `picture`, `progress`, `notice`,
    `divider`.
  - What she presses and sets: `button`, `link`, `toggle_button`, `checkbox`, `switch`, `choice`,
    `picker`, `slider` and `Menu`.
  - What she types: `text_field`, `secret_field`, `number_field`, `date_field`. A `text_field`
    with `offers` is a box that finds and does.
  - Where things stand: `row`, which wraps where told to, `column`, `grid`, `layers`, `spacer`,
    `scroll`, `surface`, `card`, `expander`, `tabs`, and `split`, whose edge she moves.
  - Many rows: `list` and `table` build only those in sight. She chooses rows as Windows' own
    lists let her, opens one by Enter or a double press, and copies the chosen ones with Ctrl+C.
    A screen reader hears a `table`'s heads as she moves across it.
  - What you draw: `shape` over a `Path` (lines, curves, arcs, rings, sectors), filled or stroked
    with a `Color`, a `ThemeColor` or a `Gradient`.
  - What shows a fact live: `level` and `dial`, a bar and a ring of how much there is, with a
    `mark` for what it should be and another paint `once_full`; `figure`, a number that runs to
    its new value; `elapsed` and `remaining`, words that tell time. A `Share` of time is given
    as when it began and how long it lasts, so a ring goes on with the clock by itself and the
    program draws nothing for it. Each is read by a screen reader as how much there is, and
    `Tester::set_time` says what time it is in a case.
  - What stands above its page: `Surface::depth` casts a shadow by how high a surface stands,
    `Surface::shadow` says one whole, and `Surface::lamp` lights what calls from beneath. Each
    travels to what a later drawing gives, inside a press as well as outside one.
  - Things placed by measure: `plan`, in units of the program's own under a scale and an origin.
    She scales it by Ctrl with the wheel and by a pinch, and moves it by the wheel and a finger;
    the program is told once, when her hand rests.
  - How large something came out: `Element::on_size` tells the program the width and height a
    view was laid out at, for what it places by another thing's size, as beneath a thing of a
    `plan` that is as tall as its words.
  - Things placed in depth: `scene`, a place under a `Camera` she turns by a drag and by the
    arrow keys, draws near in by the wheel, and that goes on turning a little after she lets
    go. Solids take its light and cast their shadows on its `ground`: `block`, `cylinder`,
    `ball`, `cone`, `ring`, `prism`, and `solid` for any form a program makes or brings as a
    `Mesh` (faceted, smooth, a profile turned, or the parts of a Wavefront model). `group` makes
    one thing of several: placed, turned, pressed, named and lit together. A solid that calls
    stands over a `lamp`. A scene that says no `unit` fits the room it is given, on a small
    screen and on a large one. What faces her stands at its own size, so words in a scene are
    as sharp as any others. A solid that changes its place, size, turn or paint travels there,
    a new one rises and one that is gone sinks, each as its own `motion` says where it gives
    one; a solid goes pale and comes back by `seen_through`. `Solid::floor` makes a solid part
    of the ground, which takes the shadows of what stands on it. A drawing that gives another
    `camera` brings the scene there, as the scene's `motion` says, and `Scene::on_view` tells
    the program the room the scene stands in and its measure there (`SceneView`), by which a
    thing says more where it stands larger on the glass. Each thing is a view, so it is pressed
    where it is drawn, reached by Tab and read aloud. A thousand solids are drawn as a handful of things:
    a store of two hundred bays holds some 106 MB where Windows draws in software and uses no
    processor time while nothing changes.
  - A document shown as its author wrote it, and able to do nothing: `document`.
- What every view takes is said once, in `view::Element`: size, margin, alignment, `grow`, a
  screen reader's `name`, `tooltip`, `menu`, `key`, `id`, `opacity`, `transform`, `motion` and
  `perspective`. `on_drag` tells of a view she takes hold of and moves, `on_key` of a key struck
  while the keyboard stands on it, and `carries` and `accepts` let her carry one view onto
  another. `accepts_at` tells the accepting view where on it she let go, as a `Landed`: in
  effective pixels, and for a `plan` in its own units, so a visit is carried to another hour.
  What she carries is in her hand: a picture of it lifts over a shadow, over everything else
  in the window, and Windows' compositor moves it with her pointer, so it keeps up with a mouse
  and a pen however busy the program is; let go where nothing takes it, it travels back by
  itself. A mouse and a pen take hold at once; a finger takes hold once it has rested on the
  view, and until then moves what the view stands in.
- A place answers before she lets go. What `accepts` and `accepts_at` are given is asked at
  every move of her hand while she carries a thing over the view, and what it answers is shown:
  the view is outlined in her accent where it would take the thing, and an `Answer` says more.
  `Answer::takes(message).stands(across, down, width, height)` outlines the room the thing
  would stand in, in the view's own measure, and the outline goes from one such room to the
  next as she moves; `.says("10:45 with Rama")` stands beside her hand; `Answer::not_here(why)`
  says why the thing cannot stand here, and it goes back if she lets go there. Let go where
  the place named a room, the thing travels into it. `Some(message)` and `None` still answer
  as they did. `Tester::carried_over` gives a case the answer without letting go, and a carry
  onto a place that refuses fails as `Missed::NotHere` with the place's own words.
- `App::theme(Theme)` states a program's own colours for the theme's keys, light and dark, for
  the whole program, and how round its corners are. `Theme::color` takes a `ThemeColor`, and
  `Theme::resource` any key of Windows' theme by its own name, as `ButtonBackground`. What is
  stated is drawn by every view that takes a `ThemeColor`, by what the crate draws itself, and
  by Windows' own controls; a stated `ThemeColor::Ground` is the window's ground. Under a
  contrast theme Windows' own colours stand.
- `Paint::colors(light, dark)` is a colour of the program's own said for each mode, taken
  wherever a paint is, and `Surface::ground_colors` and `edge_colors` say a surface's: a place
  painted in its own materials is dark stone by night, and the theme's words on it are read
  in both. A place painted in one `Color` stays as it is in every mode, as before.
- Under a contrast theme a scene is a line drawing in the theme's own colours. Every solid is
  drawn by its edges, empty or filled: filled where its paint is one of the theme's that
  stands out, where it is `exact`, and where a colour of the program's own stands out from the
  scene's ground by day. A lamp is a ring about what calls, the ground is the theme's, and a
  surface whose ground is a colour of the program's own is the theme's ground with an edge.
  Before, a solid was drawn in one flat colour of the theme with no edge, which on the theme's
  ground is nothing at all, and the press of each solid stood over it as an outlined box.
- A bare button that holds nothing draws nothing in any theme: it is a place that takes a
  press where something else is drawn.
- A scene is two stops of the Tab key, however many things stand in it: its ground, where the
  arrows turn it, and its things, where an arrow takes the keyboard to the nearest thing that
  way on the glass and the eye follows it out of sight. Before, each thing was a stop of its
  own, two hundred bays two hundred stops, and an arrow on a thing turned the scene under it.
  The scene's name is said as the keyboard comes to its ground.
- What the window moves by itself, it moves while an eye could follow: where a program draws
  more than three times within a second, what changes with nothing said of how stands at
  once, and moves again a second after the drawings have thinned out. A `Motion` given to a
  view is done whatever the rate. A board of two hundred figures with twenty readings a
  second, drawn in software, took two thirds of one processor before and takes a tenth now.
- `SceneView` tells a scene's program how large she reads letters (`letters`), and reckons
  two things for it: `lying(wide, deep, camera)`, the room on the glass of a rectangle that
  lies on the ground however the camera is turned and tipped, and `fitted(size, room)`, the
  size at which words stand within a room at her size of letters. `SceneView` has a third
  field, so one written out by hand names it.
- In a `row`, what has no height of its own takes the row's: a `scene`, a `plan`, a `list`,
  a `table`, a `document` and what scrolls. Before, each stood in the middle of the row at the
  height it needed, which is none, and was drawn nowhere.
- Under a contrast theme a solid that is seen through is its outline alone, and what stands
  inside it is seen whole: glass about what it holds.
- `examples/sell` and `examples/tanks`: a counter of goods chosen by a quick hand, and
  something drawn by the program itself with a light, a press and a name.
- A press belongs to the keyed thing it began on. Her finger comes down on a row of a `list`,
  the row is answered elsewhere and leaves, and the row beneath slides up under the finger
  before it lifts: where the rows say their keys (`key` on a row's view) nothing is pressed,
  and a ring shows where the press fell. Until now the press was the next row's, since a list's
  rows are known by their places. Every view with a key is held by the same rule.
- A scene tells the program's log, once, where things it was given by `each` say no key and
  their number is another than at the drawing before (`Told::Unkeyed`): each thing after the
  one that came or went is then taken for another, and is seen to sink away and rise again.
- `examples/yard`: pallets stacked up to four high in a yard, as a plan with no camera said. A
  stack is pressed by its top alone, and its top pallet is lifted over the others and set down
  on the dock while nothing else moves.
- `Solid::pressed_by_top()` has a solid pressed by its top alone: a pointer on one of its sides
  presses whatever stands behind that side. On a plan a tall thing's front is drawn over what
  stands behind it; so pressed, it takes no press meant for that thing.
- `Motion::over(height)` is a way that rises: what travels goes up as it sets out and comes
  down where it lands, so high above the straight way at its highest, two fifths of the way
  along: lifted quickly and set down slowly. A plate that travels from
  the pass to a seat goes over the guests and not through them, and its shadow falls further
  from it while it is up. For a solid of a scene the height is in the scene's units; for any
  other view that travels it is in effective pixels up the glass.
- `Motion::after(delay)` has a movement begin so long after the drawing that asks it, the thing
  standing as it stood until then: six plates sent in one drawing, each 70 milliseconds after
  the one before, are seen to go one by one. A way rises only where it leads to another place:
  what grows, turns, comes or goes where it stands does so straight. It holds for whatever a `Motion` moves: a place,
  a size, a turn, a paint, a solid that rises where it is new.
- `examples/tables` has a pass: a table's plates stand on it while they are up, and are brought
  to the seats when the table is seen to, over the guests' heads, one after another.
- A scene that `frames` a part of itself tells its true measure through `on_view`: what
  `SceneView::on_glass` gives for the distance of the program's own camera is what stands on
  the glass. Until now it told the measure before the frame, so that a face sized by it stood
  a little larger or smaller than its thing, and a scene that said its own `unit` and framed
  was drawn at another size than the unit said with nothing to tell the program so.
- A scene is a plan unless it says its camera. With nothing said it is seen from straight above
  at a rise of 0.62 (`Camera::ABOVE`); `Scene::camera(..)` has it seen through that camera,
  turned and tipped, as every scene was until now. A scene that says both is a plan turned and
  drawn near as its camera says. A program whose scene said no camera and should stay as it
  was says `.camera(Camera::FIRST)`.
- `Scene::shade(reach)` says how long a scene's shadows are: so far along the ground for each
  unit a thing is high. A camera's scene casts at 0.55 as before; a plan casts at 0.2, since
  its rise already shows how high a thing stands and a long shadow lay under what stood beside
  it.
- `Scene::oblique(rise)` has a scene seen as a plan with height: from straight above, with each
  unit of a thing's height drawn `rise` units straight up the glass. What lies on the ground is
  where it is and as large as it is wherever it stands: a table at the far wall is as large as
  one at the near wall, a room is a rectangle, no line leans, and a floor fills a room of its
  own shape. Bodies are still lit, a top above its front, and still cast. Her hand is a plan's:
  a drag moves the ground, which slides on a little when she lets go while it moves; the wheel
  draws near to what her pointer stands on; the right button or Shift turns the plan, and
  nothing tips it. On its ground the arrows move across it. A camera's ground slides on in the
  same way when it is moved across and let go. `examples/tables` and `examples/sell` are plans.
- `Scene::frames(least, most, margins)` has the camera hold in sight what stands between two
  corners of the scene: turned and tipped as the scene's camera says, it stands as far off and
  looks at such a place that the corners fill the scene's room less the margins, in every
  room and as the window is resized. Other corners at a later drawing bring the eye there.
- `pamba_windows_build::self_contained` warns where the program being built would need
  Microsoft's C runtime installed on the computer it runs on, which a new Windows 11 does not
  bring, and says the two lines that make it need nothing.
- `old::theme(Theme)` states the same theme for a program run through `old::run`: call it
  before `run`, and it is taken into the application's resources as the first window is drawn.
- Wherever words are taken, any string is: a `&str`, a `String`, and the `&String` a program's
  state holds.
- `flyout(Option<Flyout>)` stands a small panel beside any view for as long as the program's
  state says so, as `Window::dialog` does a dialog: a press, a key and a model open the same
  thing, the keyboard is inside it while it stands, and Escape or a press outside it sends the
  message it was made with.
- `irreversible` says once of an act that it cannot be undone, on a `button`, in a `Menu` and in a
  `Dialog`, with the words that say so. The act is drawn with a warning sign, a screen reader says
  the words after its name, and a window, a dialog and a flyout begin on what changes nothing, so
  that Enter alone never does it.
- `accepts_files` and `accepts_text` take what comes to a view from outside the program: files
  or words dropped on it from another program, and the same pasted while the keyboard stands in
  it, so that keys alone do what a dragging hand does. A file is told by its path and none of
  it is read; a pasted picture, and a file its source keeps nowhere, are written among her
  temporary files until the program ends.
- What a program asks of its window is a `Request`, a value `update` returns: `focus`,
  `scroll_to`, `announce`, `copy`, `copy_private`, `notify`, `withdraw`, `hide`, `show` and
  `quit`. A `Notification` says more than `notify`: the words its press comes back with, up to
  five buttons with words of their own, and a tag by which a later one takes its place. A program
  whose only effects are requests writes `type Effect = Request` and `run(program, view)`; one
  with effects of its own holds a request in one of them and calls `Request::perform` for it.
- What has an outcome is a call from what performs the program's effects, and the outcome comes
  back as a message: `open_file`, `save_file` and `print`.
- `app(program, view)` describes a program once, and is then `.run()` in its window or
  `.test()` with none.
- `App::identity(id, name)` makes the program known to Windows as one thing, with nothing
  installed. It then runs once, and a later start hands its words to the one that runs
  (`Window::on_launch`); a notification is headed by the program's name, has buttons, and
  starts the program again where it is pressed after the program has ended
  (`Window::on_notification`); the taskbar's button is called by the program's name and lists the
  tasks the window gives (`Window::tasks`); its window opens where she left it, brought into
  sight where the screen it stood on has gone or become smaller; and `folder(id)` is a folder of its
  own under her account. The links a notification and a task start the program by carry a
  secret kept in that folder, so a link anybody else wrote, as a page in a browser can hold
  one, tells the program nothing.
- A window opens with the keyboard on the first thing beneath its title bar, where the program asks
  for nothing. Where the view that holds the keyboard is taken away, the keyboard goes to what
  comes into its place, as to the next line of a bill, and not to the window's first thing.
- `sound(Sound::Error)` has Windows play one of its own sounds, as she has set them.
- `App::square_corners(true)` draws every corner square. On a computer that draws with no
  graphics card Windows keeps some 300 KB for every thing it draws with round corners: three
  hundred buttons held 158 MB there, and 45 MB with square ones. `draws_in_software()` tells
  a program whether it stands on such a computer.
- `App::cost` is told what each drawing cost: how long the program's own drawing, the making of
  what is compared, the comparing and the writing to Windows took, and how many changes were
  written.
- `Window::language` says what language the window's words are in, for a screen reader, and
  lays the window out from the right where that language is written so, its flyouts and dialogs
  too. `languages()` gives
  the languages she has set Windows to, and `collate` orders two words as her language does.
- `Window::placement` and `on_placement` keep where she left the window; `on_size` and
  `on_active` tell how large it is and whether she works in it; `shortcut` gives it a key of its
  own; `title_bar` stands views beside its name; `dialog` asks her a question over its content;
  `waiting` marks the taskbar; `tray` stands an icon beside the clock, and `on_close` lets a
  program stay when its window is shut.
- `pamba_windows::test::Tester` runs a program and its performer with no window, on every
  system, and uses the window as a hand does: `press`, `type_text` and `enter` where the
  keyboard stands, `type_into`, `choose`, `select`, `take`, `drag`, `strike`, `escape`,
  `drop_files`, `drop_text`, `press_notification`, `take_task`, `launch`. A press by a name
  that several things share is refused, and `press_id` presses the one the program names; a
  window's own key is refused while a flyout or a dialog holds the keyboard, as Windows does
  not hear it then.
- A button that is given a `name` still says the words that stand in it, after its name. A button,
  a row and a table's cell with none are called by all that stands in them, a named sign and a
  picture too, and by nothing that is not shown.
- `Outline` is the same reading as a value. `Outline::problems` finds what stops a person, such
  as a control with no name or a width that is no length. `Outline::to_json` and `Outline::perform` hand a window to a model
  and take back what it does, by the messages a press would send.
- `App::log` is handed a `Trouble` for each thing the window met and dealt with, in the words of
  what the program wrote and with the place in its source.
- `pamba-windows` builds on every system. It draws on Windows alone.

**What changed beneath**

- What a drawing takes out is let go once Windows has no more to say of it. A program that took away
  a page while Windows was still drawing it, as one that opens, loads and draws what it loaded,
  could be ended by Windows.
- What arrives from outside the window is drawn as often as the computer can show it, and all that
  came meanwhile is drawn at once. News that came faster than that left Windows no turn to paint:
  the window stood still, held all it had taken away, and could hang or end. What she presses and
  types is taken at once, as before.
- `pamba` is the loop alone again: no dependency. `Program::update` takes the message alone, and
  `Program::Moment` and `Performer::moment` go. A program that needs the time takes it as a
  message, from an effect or a subscription.
- `Pressed` goes, with `early`, `again`, `unseen`, `answered`, `ahead` and `lost`. Every press
  reaches the program, in the order she made them: a program that wants a second press to do
  nothing while the first is being answered says so in `update`.
- No key is taken away for coming soon after a drawing, and no press but one: a pointer's
  press on what has only just come under her hand. She taps a table, a dish arrives where the
  table stood, and the second tap of her double tap would order it; she takes a row away, the
  next slides into its place, and the tap meant for the first takes the second. A thing that
  has come to stand under a mouse, a pen or a finger which has not moved 12 effective pixels
  since takes no press of it until it has stood there six tenths of her double-press time (300
  milliseconds unless she has changed it in Windows). The time runs from when the thing has
  come to stand, which for a thing that travels to its place is the end of its travel, and not
  from the press that brought it. A press that is not taken is seen not to be: a ring opens
  where it fell and is gone in less than half a second (it stands still for that time where she
  has turned animations off), and the program's log is told (`Trouble::PressTooSoon`). What is
  hers is never slowed: the same thing pressed again, however fast and whatever a drawing wrote
  in it, as a button that counts; a pointer that moved on to the thing; what her own wheel
  brought under her pointer; a key beside the one before. The same view sending another kind
  of message, as "Begin" turned "Finished", waits that time too. It holds for a control, for a
  solid of a `scene`, for a `plan`'s own ground, for a menu Windows opens and for a view she
  can carry alike, and a program needs no deafness of its own. A list whose members come and
  go gives each a `key`, by which the row that comes into another's place is known for
  another.
- `lamp(across, deep)` is a pool of light on a scene's ground as a thing of its own: a place,
  how wide and how deep it reaches, a `paint` and a `strength` from 0 to 1, each of which a
  later drawing's change is travelled to. A table that waits on somebody stands in one, a long
  table's is as long as the table. The light that `Solid::lamp` and `Group::lamp` lay about a
  thing is the same light, and it now holds its strength over its middle and falls away evenly
  to its rim, where it died out a little way from its middle before.
- `Solid::exact()` draws a solid in exactly its paint on every face, with no light on it: a
  colour that is itself the fact, as a plate that is up.
- A flat thing of a scene is carried by hand and takes what is carried onto it, as any view:
  the picture in her hand is taken where the scene draws the thing, the place under her hand
  answers before she lets go, and the thing goes back to where the scene draws it. Until now a
  thing of a scene that `carries` dimmed where it stood and nothing came with her hand, since
  Windows does not know where a scene's compositor draws its things.
- Of the flat things of a scene, one that stands higher above its page (`Surface::depth`) is
  painted over one that stands lower, wherever each stands in the scene: a card that has opened
  beside a thing is no longer painted over by a nearer thing's name. Of two that stand as high,
  the nearer is painted over the further, as before.
- A scene's eye is said as a lens: `Scene::lens(angle)` is the angle her eye takes the scene's
  room in from top to bottom, and it holds whatever room the scene is given, so the same place
  is the same picture on a small screen and at 4K. It is 13 degrees where a scene says none, a
  narrow lens from far off, under which uprights stay upright and a room stays a rectangle;
  until now the eye stood forty units off whatever the room, and a place as wide as a house
  came out a trapezoid. At no angle nothing narrows at all. `Scene::eye(pixels)` still says a
  distance outright, and a later drawing that gives another lens or eye is now followed.
- A stop for the keyboard that is a line, no thicker than six effective pixels one way, is its
  own mark: it is filled with the theme's accent while the keyboard stands on it, and not
  otherwise. Windows' own mark about such a stop was a bar nine pixels thick across its whole
  place.
- A scene's shadows no longer turn black where the camera is tipped more than some 56 degrees
  above the ground.
- `time_is(now)` says what time it is by the clock a program trusts: what shows time, a `dial`
  or a `level` of a `Share` of time, `elapsed` and `remaining`, runs by it from then on, and
  goes on between two sayings by the computer's steady clock, which a change of its date and
  its sleep leave alone. A program whose moments are stamped elsewhere, as an order's by an
  office's server, needs it: at an office thirteen days from its computer every ring read
  nought until the time was said. A program that says nothing counts by the computer's clock
  as before. Where a moment shown as passed lies after the time it is, or more is left of a
  stretch than the whole of it, by more than five seconds, the program's log is told once
  (`Trouble::ClockBehind`). In a `Tester` the time stands where the program said it is.
- A view that a drawing moves travels there from where it stood: a row that moves up into the
  place of one taken away, a card that goes to another cell of a grid, a visit that goes to
  another hour. Every view with a `key` does so with nothing said, in a little over a quarter
  of a second, since the window knows it for the same thing; a `motion` says another way, and
  `Motion::still()` that it stands there at once. A view that moves across more than its own
  width and its own height at once, as to another line of a row that wraps, comes into sight
  where it now stands and does not fly across what lies between. Until now only a change of a
  view's `transform` was travelled to, and a view that layout moved stood in its new place at
  once whatever its `motion` said.
- What comes, goes or grows in a drawing leaves the views written after it as they stand: a view with
  no key is known by where the drawing writes it, and an absent `Option` or a longer list moves none
  of the rest. The things of a `scene` are known by their keys too.
- What stands typed in a `number_field` reaches the program before a key of the window's, an answer
  to a dialog or a closing of the window struck without leaving the field.
- What she answers a dialog reaches the program before what she does next. It was told only once the
  dialog's closing movement had ended, so that a key struck straight after the answer came first.
- What she types after an Enter, or after a key the window answers, comes after it. The press is
  stepped, drawn and the keyboard moved before Windows gives the window her next key. Codes sent
  by a scanner, each with Enter, ran together while the program was busy, and always in an
  `AutoSuggestBox`: `a1`, `b2`, `c3` could reach the program as `a1` and `b2c3`.
- An Enter she strikes after typing, before the keyboard has come where a press's step asked
  it, is the press of the field's own `on_submit`. Enter alone, struck before what she opened
  stood, presses nothing and is told through `App::log`.
- `Never` goes: a program with no effect or no subscription names `!`.
- The drawing engine takes a kind of element made by a factory and a setting handed the native
  element, so a capability of Windows is added in one place.

**Moving**

- Delete `type Moment`, the `now` argument of `update`, `Performer::moment`, and the whole
  `impl Pressed`. Write `!` for `Never`.
- `run(program, effects, performer, view)` is `app(program, view).performer(performer)
  .begin_with(effects).run()`, and `.perform(function)` where nothing is subscribed to.
- An effect that only asked the window for the keyboard, or to copy, is a `Request`.
- The vocabulary before this release, with what 0.5.0-alpha.15's section adds to it, is
  `pamba_windows::old`, left out of the documentation and gone before 0.5.0. `old::in_view`
  stands an old drawing in a new view and `old::from_view` the reverse, so a window moves a part
  at a time. A voice note, a received file and a row of acts that folds are reached through `old`
  alone in this release.
- What was `pamba::table`, `pamba::Picture`, `pamba::SentName` and the rest that was no part of
  the loop is no longer in `pamba`.

## 0.5.0-alpha.15

Never published. All of it is in 0.5.0-alpha.16.

Every program with a `TextBox` or an `AutoSuggestBox` should take that release for the first three
faults below. The first two were in every release before it. What the rest names is in
`pamba_windows::old` there.

- A box keeps what a person types, in the order typed, while other news is drawn. Where a drawing
  came between the box's telling its new text and the program's taking it, the program's older text
  was written over the box and the caret moved back, so that 0722555202 could stand as 0720225552
  with nothing told.
- What a person types straight after clicking in a field stands in it, also where the window is busy
  and hears her keys before her click. Her first letters were lost there, some with nothing told.
  Where they cannot be given in the order typed, as with a Backspace among them, or in a
  `PasswordBox`, none is given and `Told::Lost` says how many.
- A click where a person moved her pointer while a drawing was still being laid out is taken. It was
  dropped, since 0.5.0-alpha.1, as a press on something she had not seen, so that a field she clicked
  in did not take the keyboard, and what she typed next went nowhere with nothing told.
- `carrying(child, thing)` draws `child` so that a person carries `thing` by pressing it and
  drawing it away, by Windows' drag and drop. `Carrying::copied` gives another program the words
  and the table of a `Copied` that is not protected, `Carrying::can_carry(false)` keeps it from
  being carried, `Carrying::on_began` tells as a person begins to carry it, and
  `Carrying::on_ended` whether it was taken.
- `taking(child, over, landed)` draws `child` as a place that takes such things. `over` answers each
  move with a `Landing`: what letting go there does, a caption beside the hand, and an outline.
  `Taking::on_rested` tells when a thing is held over the place for Windows' hover time.
- `ListView::on_item_invoked` gives an `ItemInvokedInfo`, the row's `index` and the `modifiers` held.
  It gave an `Option<usize>` before.
- A row that `ListView::virtual_source` builds as a `TextBlock` with no name of its own is named by
  its text to a screen reader. It was named by its place in the list before.
- `TabViewItem::header` takes a view as well as words.
- `canvas_z_index(index)` paints an element over what stands beside it, whatever their order.
- `Window::on_active` tells whether the window is the one a person works in.
- `drawn_size(name)` gives the size a named part of the drawing stands at.
- `ui::raised(depth, content)` stands `content` above what is beneath it, with Windows' shadow, at a
  `Depth`: `Depth::CARD`, `Depth::FORWARD` or `Depth::above(pixels)`.
- `text_scale()` gives the factor a person has set Windows' text size to, from 1 to 2.25.
- A `Table` draws its heads smaller and with no box, marks the head its rows are ordered by with an
  arrow, and keeps 16 pixels between two columns.
- A `Table` she puts in another order goes to its first row. It kept in sight the row that stood
  first before, so that the largest figures, asked for first, stood out of sight. News that moves
  the rows leaves those in sight where they stand.
- A `Table` keeps the row she chose through every order and every change of its rows. It let go of
  it before where the row went out of sight.
- A press on a `Table`'s head orders the rows and opens no menu. It also opened the head's menu
  before, over the first rows. Shift+F10, the menu key, the right button and a long press open it.
- `FillColor::DividerStroke` is Windows' stroke for a line between parts of one thing.
- An `act_row`, a `fact_line`, a `data_table`, a menu of `ShownPicture::menu`, a tip made
  `wide_to_content` and what is `wheeled` stand from the first drawing that holds them, also inside
  a `ScrollViewer` or any control that takes its content in as it is laid out. There they stood only
  once a later drawing changed them.
- A page of many `act_row`s opens faster, and no longer slows every later change in its window. Each
  row searched the whole window as it was drawn and each time anything was laid out. With 200 rows
  on one processor, the page now opens in about 2.5 seconds instead of 11, and a change elsewhere in
  the window shows in about 40 milliseconds instead of 4 to 5 seconds.

## 0.5.0-alpha.14

A program that draws an `act_row` with any act or menu mark `named` should take this release. It
needs no change to take it.

- A press on an `act_row` reaches the act she pressed, and each row shows its own acts. Since
  0.5.0-alpha.2, when a name moved from one row to another between two drawings, or a row's names
  were all new to it, a row could show another row's acts or its own earlier ones, and a press there
  sent the message of an act the program had not drawn there.
- A row of acts, a menu of `ShownPicture::menu` or a `flow` is let go with the page it was drawn on.
  A program kept each one it had drawn until it ended, so its memory grew as a person turned from
  page to page: with `act_row` since 0.5.0-alpha.2, with a picture's menu since 0.5.0-alpha.6, and
  with a compact row or a `flow` since 0.5.0-alpha.9.

API documentation: https://docs.rs/pamba-windows/0.5.0-alpha.14, https://docs.rs/pamba/0.5.0-alpha.14,
https://docs.rs/pamba-host/0.5.0-alpha.14 and https://docs.rs/pamba-windows-reactor/0.5.0-alpha.14.

## 0.5.0-alpha.13

- Text drawn with `TextBlock` or `RichTextBlock` can be selected and copied unless
  `is_text_selection_enabled(false)` is set. It could be only where `is_text_selection_enabled(true)`
  was.
- Text inside a button, a tooltip, a row of a list a person chooses from or opens, the header of a
  field or an `Expander`, or an element with a pointer or double-tap handler cannot be selected,
  also where `is_text_selection_enabled(true)` is set.
- `copies` around an `InfoBar` lets its title and message be selected where a copy that is not
  protected holds them.
- A deck whose front changes before its window is first laid out shows the newest front. It showed
  nothing.

API documentation: https://docs.rs/pamba-windows/0.5.0-alpha.13, https://docs.rs/pamba/0.5.0-alpha.13,
https://docs.rs/pamba-host/0.5.0-alpha.13 and https://docs.rs/pamba-windows-reactor/0.5.0-alpha.13.

## 0.5.0-alpha.12

- `Contrast` holds the theme's colours as the theme pairs them: `page`, a `Page` of `ground`,
  `words`, `link` and `inactive`, and `control` and `highlight`, each a `Pair` of `ground` and
  `words`. `inactive` moves to `page.inactive`, and `selected` and `selected_words` become
  `highlight.ground` and `highlight.words`.
- `Window::on_appearance` is told a contrast theme's change once, in the theme's own colours.
- `ui::landmark(Landmark, name, content)` draws `content` as a region a screen reader finds and
  moves among as a landmark of that name and kind: `Main`, `Navigation`, `Search`, `Form`, or
  `Custom` with the word a screen reader says for it.
- `Copied::plain_rows(heads, rows)` and `Copied::protected_rows(heads, rows)` copy a list or a table
  as text, a line for its heads and one for each row with a tab between cells, and as an HTML table.
- `Table::copied_plain()` and `Table::copied_protected()` make Ctrl+C in a table copy its heads and
  every row in the order she sees them.
- `TabViewItem::icon(icon)` draws a sign before a tab's header.
- `TitleBar::icon` given an icon drawn as a path leaves it undrawn and tells it as `Range::NoPath`.
  It ended the process before.
- `ui::turning(standing, content)` draws a place whose content turns into the next one drawn there
  by Windows' connected animation, or changes at once where her animation effects are off.

API documentation: https://docs.rs/pamba-windows/0.5.0-alpha.12, https://docs.rs/pamba/0.5.0-alpha.12,
https://docs.rs/pamba-host/0.5.0-alpha.12 and https://docs.rs/pamba-windows-reactor/0.5.0-alpha.12.

## 0.5.0-alpha.11

- `dialog::choose(Choice)` asks her to choose among presses in the program's words, one of
  them changing nothing and given by Escape, the close box and Alt+F4, and answers the value of
  her press, or that press's value with the refusal beside it where Windows does not show it.
- `Choice` compiles only once its foremost press is named, by `foremost_unchanged`,
  `foremost_before` or `foremost_after`.
- `Footer` puts a link at a choice's foot whose press runs the program's act and leaves the
  dialog standing.
- `Tone::Warning` shows Windows' warning sign.
- `tell`, `choose` and `progress` show a dialog of Windows' own controls, whose presses a screen
  reader reads as buttons and whose link as a link.
- A press's words are a `PressWords`, which `PressWords::new` refuses as `NoWords` where they
  hold nothing to read; `Told::press` and `Offer::words` take one, and `Press` is removed.
- `progress` takes a `Working`, which names no press.
- `Progress::stoppable(Some(words))` draws a press of those words that asks the work to stop, and
  `stoppable(None)` takes it away; a progress dialog begins with none.
- `Progress::set_words(heading, words)` changes a progress dialog's heading and words while it
  stands, and `Progress::unmeasured()` shows its bar moving without a measure until the next
  `set`.
- A screen reader says a progress dialog's new words once, politely, when `Progress::set_words`
  changes them.
- A progress dialog's keyboard rests on its stop press while one stands, and on the dialog itself
  otherwise, through Tab and Alt+Tab.
- Ctrl+C on a dialog puts its title, heading, words and footer on the clipboard as text.
- `processes::forget_profiles_of(program)` deletes the bounded children's profiles of the program at
  another path, refusing a path that names no file as `ForgetStep::Named`.
- `processes::act_first(variable, also)` also takes each variable of `also` out of the environment,
  and returns a `First` holding whether it acted and each of their values; it took `variable`
  alone and returned `bool`.
- `size_words(bytes)` gives a size in the words File Explorer shows for it, or `Unworded` with
  Windows' code.
- `ListView::virtual_source(source)` builds a list's rows only as Windows shows them, each row
  named as its view is.
- `ui::Table::new(columns, rows, wording)` draws a table Windows reads with its rows, columns and
  heads, asking `Rows` for a row only as Windows shows it.
- A press on a column's head orders the rows by it, ascending, then descending, then in the
  program's order; the head's menu orders them, and widens or narrows the column.
- A table's heads are one Tab stop, crossed by Left, Right, Home and End; Ctrl with Left or Right
  narrows or widens the column.
- `Table::kept` draws the columns as she left them, and `Table::on_columns` tells them each time
  she orders the rows or widens a column.
- `Row::opens` is told when she presses a row, or presses Enter on it.
- `pamba::table` orders rows by a column (`ordered`), lays out the columns' widths (`laid`), keeps
  her order and widths (`Columns`), and writes a copy as tab-separated text or as HTML.
- `table::Wording` holds every word a table says beyond its heads and cells.
- `pamba::chart` lays out bars stacked by kind (`laid`), gives each kind one of six patterns and
  gathers the kinds past six (`gathered`), and draws a pattern's marks as path data (`marks`).
- `data_table(heads, rows)` and `data_list_table(heads, rows)` draw a table of words, the second
  building its rows only as Windows shows them.
- `ListView::header(view)` draws a view above a list's rows, scrolled sideways with them.
- `ListView::on_item_invoked` tells the place of each row she presses or chooses with Enter.
- `ListView::single_selection_follows_focus(false)` lets a list's arrows move the keyboard without
  choosing.
- A press inside a list's item, or inside `ui::content(view)`, takes an access key only where the
  program names one.
- The keyboard a step asks for stays where it arrives when the same drawing changes the row of
  acts that held it, as a form opened from a row's act and taking the accent does.
- `Flyout::on_closed` is called once when a flyout is taken away while it is open.

API documentation: https://docs.rs/pamba-windows/0.5.0-alpha.11, https://docs.rs/pamba/0.5.0-alpha.11,
https://docs.rs/pamba-host/0.5.0-alpha.11 and https://docs.rs/pamba-windows-reactor/0.5.0-alpha.11.

## 0.5.0-alpha.10

- `dropping(child, caption, folder, dropped)` attaches the files dropped on an element, copying
  into `folder` a file dropped with no path of its own.
- `pasting(child, folder, picture_name, pasted)` attaches the files or picture pasted into a text
  box, writing a picture into `folder` as PNG.
- `Unattached` gains `Unwritten`, `Undropped`, `Unkept`, `ClipboardHeld`, `ClipboardRefused` and
  `Unpictured`.
- `Window::needs(Needs::count(n, words))` marks the window's taskbar button with the count and
  flashes it once when the count rises while the window is behind; `Needs::none()` takes the mark
  away.
- Every press, act, menu item and tab takes an access key from its words, unique in its window or
  in the open flyout, menu or dialog that holds it, shown on Alt and told to screen readers; a
  control keeps its letter while it stands, and presses showing the same words take none.
- `access_key('C')` on any control names its letter, and `access_key(None)` gives it none.
- `Slip::AccessKeyTaken` tells of a letter named for a second control of one scope.
- `DragDropAction::pathless_into` copies a dropped file with no path of its own into a folder, and
  `DroppedStorageItem::kept` says how each dropped file came to stand where it is.
- `DataItem::menu(menu)` gives a list item its own menu, opened by the right button anywhere on
  the item, a long press, or Shift+F10 or the menu key while the item holds the keyboard, which
  open it at the item's start.
- Dragging a list item drawn with content to another place no longer ends the program.
- `open_received(bytes, name, done)` writes a file that only the signed-in account reads, marked
  as from the internet, and opens it with the program Windows gives its type after Windows' scan
  and warning; `done` gets `Ok`, a "Cancel" in that warning included, or a `pamba::Unhanded`.
- `forget_received` removes every received file and answers with each folder a program still
  holds.
- `pamba::SentName` makes a sent file's name one Windows writes and shows as it stands.

API documentation: https://docs.rs/pamba-windows/0.5.0-alpha.10, https://docs.rs/pamba/0.5.0-alpha.10,
https://docs.rs/pamba-host/0.5.0-alpha.10 and https://docs.rs/pamba-windows-reactor/0.5.0-alpha.10.

## 0.5.0-alpha.9

- A row of acts' menu mark shows its own name as its tip, where it showed "See more".
- `ui::flow(parts)` lays parts beside one another while a row holds them, as Windows measures
  each, and scrolls across to a part wider than the work.
- `Flow::gaps` sets the room between a flow's parts, and `FlowPart::alone` stands a part on a row
  of its own.
- `pamba::lay` breaks measured parts into rows for a platform's panel.
- `attach_files` shows Windows' open dialog for choosing any number of files and answers each as
  a `pamba::Attachment`, reading none of them.
- `pamba::Attachment` holds a file's name, `Media` by its name, size and `Kept` place; `Kept::open`
  opens it to send, or says `Unkept::Gone` or `Unkept::Changed`.
- `pamba_host::files::standing` reads a file's `Identity` and size without fetching a cloud
  placeholder.
- `TeachingTip::content` gives a teaching tip any view.
- An ask for the keyboard by `focus` waits however long what it names takes to be shown, retried
  as the window lays out and draws.
- An ask is given up where a dialog, flyout, menu, tip or list opened over the window takes the
  keyboard, and where what it names stood able to take the keyboard and Windows refused it twice.
- `Told::Unreached` tells an ask given up as refused, and `Told::Waiting` an ask still waiting two
  seconds after it was carried out.
- `Slip::AskedCannotTake` says a drawing draws what a step asked for so that it cannot take the
  keyboard, with `pamba::CannotTake` saying why.
- `Places::with_retries` is replaced by `Places::retrying`, which keeps an ask until it is carried
  out or given up; `Places::judging` and `Places::cannot_take` read and tell a drawing's asked
  target.
- `WideToContent::wide_to_content` makes a teaching tip as wide and as tall as its content up to
  its window's room.
- `ActRow::compact` draws a row of acts 24 epx high.
- `pamba::fold` gives which of a row's measured acts its width keeps in view beside its menu mark.
- `Flyout::on_opened` and `Flyout::on_closed` are called each time a flyout opens and closes,
  however it closes.

API documentation: https://docs.rs/pamba-windows/0.5.0-alpha.9, https://docs.rs/pamba/0.5.0-alpha.9,
https://docs.rs/pamba-host/0.5.0-alpha.9 and https://docs.rs/pamba-windows-reactor/0.5.0-alpha.9.

## 0.5.0-alpha.8

- `pamba_host::processes::forget_profiles` deletes the profiles Windows keeps for the program's
  bounded children; `Unforgotten` says which step was refused.
- `pamba_host::Refused` says what the platform refused, with its code and its own words.
- `pamba_host::trust::read` reads a file's signature as Windows judges it, fetching nothing, with
  its signer's name and key; `trust::map_as_image` says whether Windows would load the file.
- `pamba_host::processes::answer` starts a program with no window and waits a bound for its end.
- `processes::start_watched` tells its starter when the started program calls
  `processes::act_first`, or ends before it.
- `processes::load_from_system_folder` has later loads search the system folder alone, and
  `processes::critical_errors_to_this_program` keeps Windows' critical-error boxes off her desktop.
- `processes::wait_for_end` waits for a process by its number, and `processes::hand_foreground`
  hands it the right to come to the front.
- `pamba_host::files::replace` moves a file over another while readers that opened it with
  `files::open_shared` hold it; `files::keep_to_her` keeps a folder to her account.
- `pamba_host::dialog::tell` and `dialog::progress` show Windows' task dialog, which needs Common
  Controls 6 in the program's manifest.
- `pamba_host::door::Door` and `door::knock` let a later launch reach the running program and hand
  it the right to come to the front.
- `pamba_host::places` names her programs, Start menu and local data folders, reads the room free
  to her, and writes and reads her Start entry.
- `pamba_host::registry` keeps values under her own hive, and `registry::name_activator` names
  the program Windows starts for a notification.
- `pamba_windows::WindowHandle::close_as_she_does` asks a window to close as her own close does.
- `pamba_windows_build::windowless` marks a program with no window, such as a launcher or a setup,
  to load Windows' Common Controls 6, which its task dialog needs.
- `pamba_windows::ui::wheeled` tells each wheel turned or tilted over an element as a `Wheel`: its
  delta, whether it is horizontal, and the keys held.

API documentation: https://docs.rs/pamba-host/0.5.0-alpha.8,
https://docs.rs/pamba-windows/0.5.0-alpha.8 and https://docs.rs/pamba-windows-build/0.5.0-alpha.8.

## 0.5.0-alpha.7

- `pamba::Voice::read` reads an Ogg Opus voice note from bytes and refuses one it cannot play with
  an `Unplayed`; `Voice::samples` gives its sound from a position at a `Speed`, its pitch kept.
- `voice_note(bytes, name)` draws a voice note in its row, played from its press at the place and
  speed she left it; `on_unheard` tells an `Unheard` where no output takes its sound.
- `larger_picture` plays a moving picture while Windows' animation effects are on, and holds it at
  its first frame otherwise.
- `pamba::Picture::decode_confined` and `Picture::decode_confined_until` decode as
  `Picture::decode` does, in a confined child of the program bounded in memory, work and time;
  `Undecoded::Unanswered` says the child gave no whole answer.
- `pamba::ConfinedFrames::decode` and `Voice::samples_confined` decode a moving picture's frames
  and a voice note's sound in a confined child kept while they play; `ConfinedSamples::rest` lets
  the child go.
- `picture`, `larger_picture`, `voice_note` and a copied picture decode their bytes in such a
  child.
- A program's `main` runs again in each such child up to `run`, which answers the child, as
  `pamba::TASKS` names its tasks, before it opens a window.
- `Copied::plain_picture` and `Copied::protected_picture` take the picture's words, copied as text
  beside it, or alone where the picture is not read.
- `copy(copied, done)` gives `done` what came of the copy on the window's thread, and returns
  nothing; a later copy leaves an earlier one still reading uncalled.
- `pamba_host::processes::Bounded::run` and `Bounded::run_until` run a named task over bytes in a
  copy of the program confined on Windows to an AppContainer of its own with no capabilities,
  bounded by `Bounds` in memory, work and time, and tell how it ended in an `Unanswered`.
- `Bounded::open` starts a child kept over a `Source`, which `Pulled::pull` asks for each answer,
  each bounded alone; a second such child while one stands is refused with
  `Unanswered::Crowded`.
- `processes::serve` and `processes::end_if_served` answer such a task when called first in
  `main`, and only inside its confinement.
- `processes::end_with_this_one` ends every process the program starts when it ends.
- `processes::start_outside` starts a program outside the program's job, which can wait on this
  program through `processes::starter`.
- On Windows a program that starts such children makes two AppContainer profiles for its path,
  which stay until its removal deletes them.

API documentation: https://docs.rs/pamba-windows/0.5.0-alpha.7, https://docs.rs/pamba/0.5.0-alpha.7
and https://docs.rs/pamba-host/0.5.0-alpha.7.

## 0.5.0-alpha.6

- `pamba::Picture::decode` reads a PNG, JPEG or WebP picture from bytes at the size it is shown,
  and refuses one it cannot read with an `Undecoded`.
- `pamba::Frames` gives a moving PNG or WebP picture's frames, each with how long it stands.
- `picture(bytes, words)` draws a picture from bytes in its row, named for a screen reader by
  `words`.
- `larger_picture(bytes, words, close_words, closed)` draws a picture over its pane, fitted, and
  zooms it up to its own size by Ctrl+plus, Ctrl+minus, Ctrl+0, Ctrl and the wheel, or fingers.
- `Copied::plain_picture` and `Copied::protected_picture` copy a picture to the clipboard as a
  bitmap with alpha and as PNG.
- `Uncopied` gains `Picture`, which says a picture's bytes were not read, and is no longer `Copy`.
- `ScrollView::anchored_at_end` opens a scrolling area at its end and follows new content while
  she stands there; `on_at_end` tells whether it stands at its end, and `scroll_to_end_on` scrolls
  there.
- `Sign::tone` draws an act's sign in a colour of its own.
- `focus_with(name, caret)` asks for the keyboard as `focus` does and puts the caret at the
  `Caret` given in a text field.
- `on_key_down` on every element hears a key going down after the controls inside it, where none
  of them took it.

API documentation: https://docs.rs/pamba-windows/0.5.0-alpha.6,
https://docs.rs/pamba/0.5.0-alpha.6 and https://docs.rs/pamba-windows-reactor/0.5.0-alpha.6.

## 0.5.0-alpha.5

- `save_file` shows Windows' dialog for saving a file and gives its callback the path she chose,
  or `None`.
- `open_file` shows Windows' dialog for opening a file and gives its callback the file's path and
  bytes, or `None`; a file larger than `Open::most` is refused as `Unopened::TooLarge`.
- `pamba` adds `Save`, `Open`, `FileType`, `Opened`, `Unchosen` and `Unopened`.
- The act of an `act_row` that holds the keyboard keeps it when the row widens and puts folded
  acts back.
- A screen reader says a foremost act's words where the program gives it no name of its own.

API documentation: https://docs.rs/pamba-windows/0.5.0-alpha.5 and https://docs.rs/pamba/0.5.0-alpha.5.

## 0.5.0-alpha.4

- `slips` and `slips_asking` tell each control a person can reach that has no name a screen
  reader can say, as the new `Slip::Nameless`.
- `Places::name_of` gives the name a drawing gave a control.
- A screen reader says the words of each item of a list drawn from `DataItem`s.

API documentation: https://docs.rs/pamba-windows/0.5.0-alpha.4 and https://docs.rs/pamba/0.5.0-alpha.4.

## 0.5.0-alpha.3

- A control is named by `control.named(name)`, of the new sealed trait `Nameable`, in place of
  `named(name)` and `element_ref`.
- An act, a row, a row's menu mark and a choice group are named by `Act::named`,
  `ActRow::named`, `ActRow::menu_mark` and `ChoiceGroup::named`, in place of their `element_ref`.
- A drawing that takes out the control holding the keyboard leaves the keyboard on the control it
  gives that name, else near where she was, rather than leaving Windows to move it to the
  window's first stop.
- A row of acts that draws anew the act holding the keyboard keeps the keyboard on that act.
- `fact_line(lead, fact, fixed)` draws a fact whole beside its lead where it fits, and beneath it
  where it does not.
- A row of acts starts its acts at its leading edge.
- A beginning Windows refuses at first is asked again until it lands.
- A window whose beginning no drawn control holds gives the keyboard a stop.
- A pointer's press on an act keeps its step's ask for the keyboard after a key struck elsewhere.
- A step's ask that her own move gives up no longer leaves the keyboard on a control its drawing
  takes out.
- A document view that leaves the drawing before its engine is given is told as the new
  `HostingStep::Dropped`, and one whose web view is not found to close as the new `Unclosed`.
- An answer to a document view's ask that comes after it left is told as the new
  `HostingStep::Late`.

API documentation: https://docs.rs/pamba-windows/0.5.0-alpha.3 and https://docs.rs/pamba/0.5.0-alpha.3.

## 0.5.0-alpha.2

- A value a drawing gives that its property cannot take, or that WinUI refuses, is left undrawn
  and told as the new `Slip::Refused`, where it ended the program.
- `slips` and `slips_asking` give each such value a drawing declares.
- `pamba_windows::ui` is the new crate `pamba-windows-reactor`, `windows-reactor` 0.101.0 as Pamba
  carries it; a program that also depends on `windows-reactor` holds its types apart from these.
- `pamba_windows::ui::deck` keeps parts of a program in the window by key and shows the one in
  front.
- A deck carries the keyboard to the last place it held in the part that comes in front, where
  `Deck::brought` moves.
- `Part::of` draws a part from an input, and does not draw a part out of sight again while its
  input is unchanged.
- `Places::named_giving`, `Places::place_giving` and `Places::give_again`, with the new `Giving`,
  give a part's names again without drawing it.
- `Part::begins_at` and `Window::begins_at` name where the keyboard begins.
- A window that first shows with a step's ask waiting, or a beginning stated, gives the keyboard
  there without passing through Windows' first stop.
- Two parts given one key are told as `GivenTwice` to the new `GivenTo::Part`, and a front no part
  has as the new `Slip::FrontNotGiven`.
- A beginning that nothing drawn holds is told as the new `Slip::BeginningNotDrawn`.
- A step's ask for a place the following drawing gives to nothing is told as the new
  `Slip::AskedNotDrawn`.
- `slips_asking` gives the slips of the drawing that follows a step's ask.
- `Places::ask_at` takes where an ask was made, and `Places::reference` gives a name's reference
  in the newest drawing.
- `Act::foremost` draws an act as Windows' accent press.
- `Act::open` marks an act that opens a form as open while its form stands.
- `Act::automation_name` names an act to a screen reader apart from its words.
- `Act::element_ref` gives an act a place for the keyboard, and `ActRow::menu_mark` gives the
  row's menu mark one.
- `ActRow::menu` takes `RowItem`s, so a menu written for 0.5.0-alpha.1 gives each act as
  `act(..).into()`, and gains `separator()` and `submenu(words, acts)`.
- An act's sign is a `Sign`, given as a `Symbol` or `Sign::glyph`, in place of an `Icon`.
- Two acts of a row given the same words, or two marked foremost, are told as `GivenTwice` to the
  new `GivenTo::Act` and `GivenTo::Foremost`.
- A `match` on `GivenTo` takes arms for `Act`, `Foremost` and `Part`.
- A document view tells each step of how Windows hosts it, as the new `Told::Hosting`.
- A document that leaves the drawing closes its web view and its engine.
- Windows' dialogs and message boxes, `tell`'s included, take their current look, and a program
  can call Windows' task dialog.

### Fixes to 0.5.0-alpha.1

- `bring_into_view` brings into view a place the step's own drawing mounts.
- A step's ask for the keyboard holds where its drawing takes out the control that held the
  keyboard.

API documentation: https://docs.rs/pamba-windows/0.5.0-alpha.2 and https://docs.rs/pamba/0.5.0-alpha.2.

## 0.5.0-alpha.1

- `pamba_windows::document` shows a document the program holds, inert: no script runs, nothing
  is fetched and nothing of the program is in its reach.
- `pamba_windows::print` prints the document a drawing shows on the default or a named printer,
  and answers once with what came of it.
- A `Print` sets copies, pages and orientation, and a page past the document's last is refused
  before anything is printed.
- A document prints at its own scale, 1 cm in from each edge, without its backgrounds and without
  an address or date around it.
- `pamba_windows::printers` lists the printers Windows holds.
- `pamba_windows::open_settings(SettingsPage::Printers)` opens Windows' settings for printers.
- `pamba_windows::ui::act_row` draws a row of acts that folds into its own menu the acts its
  width does not hold.
- `pamba_windows::ui::choice_group` offers a group of choices and tells only a choice she made,
  by its value.
- `pamba_windows::copies` lets Ctrl+C or Ctrl+Insert copy a border's first copy where the
  keyboard stands inside it.
- `pamba_windows::copy` takes a `Copied`, plain or protected, in place of a `&str`.
- Asking the keyboard to a place it already stands inside leaves it where it stands.
- A date picker's calendar opens with the keyboard on the day it holds, else on today.
- `DayPicker::today` states the program's today, and gives the picker as a `Dated`.

### Fixes to 0.4.0

- A press she cannot have seen no longer moves the keyboard.
- A finger's or a pen's tap on a check box or a radio button a drawing just put under it takes
  nothing.
- A finger's or a pen's tap on a control a drawing just made under it reaches `unseen`, as a
  mouse's click does.
- A date picker she presses takes the keyboard.
- A press on a menu item that the menu's opening put under her resting pointer comes to nothing.
- A panic in `run` leaves its place and first words in Windows' report of the program's end.

API documentation: https://docs.rs/pamba-windows/0.5.0-alpha.1 and https://docs.rs/pamba/0.5.0-alpha.1.

## 0.4.0

- Pamba is written in Rust, and nothing of the .NET API of 0.1.0 to 0.3.0 carries over.
- Requires Rust 1.100.1 or later.
- `pamba` runs a `Program`'s state, messages and effects in a `Loop`, and `Manual` runs one in a
  test with no window.
- `Places` keeps the controls and places a program names from one drawing to the next.
- `Pressed` states, beside a program's logic, what its presses come to: `answered`, and `again`,
  `early`, `ahead`, `lost` and `unseen` for presses and keys made too soon.
- `Sender::wrapping` gives part of a program a sender for its own messages.
- `pamba-host`'s `session::switch_user` offers to leave the screen to another person where the
  computer allows it.
- `pamba-windows` runs a program in a WinUI 3 window drawn with `windows-reactor` 0.101.0, whose
  controls are under `ui`.
- `pamba-windows-build` stages the Windows App Runtime beside the executable, so a program runs
  where the runtime is not installed.
- `Messages` turns what a control reports into a message of the program's.
- `Messages::press` takes a control's press once, after the fields she typed into before it have
  told the program.
- A press made before what her last press came to is shown goes to `again` or `early`.
- A mouse resting where a drawing puts a control does not press it.
- `named` gives a control a name, and `focus` stands the keyboard on it once the step's drawing
  stands.
- What she types after a press whose step asks the keyboard to a place is typed into that place
  when the keyboard arrives.
- `place` names part of a drawing, `bring_into_view` brings it into view, and `announce` says
  words to a screen reader.
- A field of one line the keyboard comes to by Tab or by `focus` holds its text selected.
- Every element that takes the keyboard is marked as Windows marks a button, whole at a scroller's
  edge.
- `ui::DayPicker` holds a `CalendarDay`, the same day in every time zone, among the `Days` it
  offers.
- `Window::on_appearance` tells the colour mode and contrast theme, and `ui::FillColor` and
  `Appearance` give Windows' theme colours for them.
- `WindowThread` asks work of the window's thread from any thread.
- `WindowHandle::bring_forward` brings the window to the front.
- `copy` puts text on the clipboard.
- `tell` says a word through Windows where WinUI could not start.
- A window whose content does not fill it at first is mended and told as `Unfilled` through
  `Window::on_told`.
- A name a drawing gives twice, or a key given to two children or two menu items, is told as a
  `Slip` with the lines that gave it.
- `slips` gives one drawing's slips with no window.

API documentation: https://docs.rs/pamba-windows/0.4.0, https://docs.rs/pamba/0.4.0 and
https://docs.rs/pamba-host/0.4.0.
