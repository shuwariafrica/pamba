# Pamba

*Pamba* (Swahili: to decorate, to adorn) is a library for writing Windows programs in Rust. You
say what stands in the window and what the program does. Pamba draws it with Windows' own
WinUI 3, and makes every call into Windows so that your program makes none.

> **Status:** pre-release and under active development. The API is not yet stable.

```rust
// On Windows, no console window opens beside the program's own.
#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba_windows::view::{button, column, text};
use pamba_windows::{Fault, Program, Window, run};

struct Counter {
    count: u32,
}

#[derive(Clone)]
enum Message {
    Add,
}

impl Program for Counter {
    type Message = Message;
    type Effect = !;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<!> {
        match message {
            Message::Add => self.count += 1,
        }
        Vec::new()
    }
}

fn view(counter: &Counter) -> Window<Message> {
    Window::new(
        "Counter",
        column((
            text(format!("Pressed {} times", counter.count)),
            button("Press").on_press(Message::Add),
        ))
        .padding(24.0),
    )
}

fn main() -> Result<(), Fault> {
    run(Counter { count: 0 }, view)
}
```

`Cargo.toml` names two crates, and `build.rs` is one line, which puts the Windows App runtime
beside your program so that nothing has to be installed on the computer it runs on:

```toml
[dependencies]
pamba-windows = "0.5.0-alpha.16"

[build-dependencies]
pamba-windows-build = "0.5.0-alpha.16"
```

```rust
fn main() {
    pamba_windows_build::self_contained();
}
```

One thing more makes "nothing has to be installed" true on a Windows 11 as it is first
installed, which does not bring Microsoft's C runtime: the program takes that runtime into
itself. Say so once, in `.cargo/config.toml`; a build without it is told by a warning.

```toml
[target.x86_64-pc-windows-msvc]
rustflags = ["-C", "target-feature=+crt-static"]
```

## A program is three things

| | What it is |
| --- | --- |
| Its state | Any type of yours. |
| `update` | How the state answers a message: something she did, something that arrived. It changes the state and returns the side effects it wants, as values of a type of yours. |
| `view` | What stands in the window for a state: a value, made again after every step. Pamba changes on the screen only what differs. |

Nothing in `update` names a window, a thread or a clock, so each rule of a program is tested by
calling `update` and comparing what it returns. What a program asks of its window is a value
too: `focus(Field::Amount)` sends the keyboard to the view the drawing gave that id, and the
window carries it out by itself.

```rust
impl Program for Till {
    type Message = Message;
    type Effect = Request;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Request> {
        match message {
            // "Pay" opens the payment and sends the keyboard to its amount.
            Message::Pay => {
                self.paying = Some(String::new());
                vec![focus(Field::Amount)]
            }
            // ...
        }
    }
}

assert_eq!(Till::default().update(Message::Pay), [focus(Field::Amount)]);
```

`run(program, view)` is the short form of `app(program, view)`, which describes a program once,
for `main` to run and for a case to test. What the program asks as it starts is said there, such
as a window that opens with the keyboard in its first field:

```rust
fn till() -> App<Till> {
    app(Till::default(), view).begin_with(vec![focus(Field::Code)])
}

fn main() -> Result<(), Fault> {
    till().run()
}
```

A side effect of your own (save this, send that) is a value of a type of yours, carried out by
a function you give `app(..)`, and whatever comes of it comes back as a message:

```rust
enum Effect {
    AskWhichToOpen,
    Write(PathBuf, String),
    Window(Request),
}

fn perform(effect: Effect, messages: &Sender<Message>) {
    match effect {
        // Windows' own dialog, and the file she chose, read whole up to a million bytes.
        Effect::AskWhichToOpen => {
            let open = Open::new(1_000_000).file_type(FileType::new("Prices", ["csv"]));
            open_file(&open, messages, Message::Opened);
        }
        // The disk is waited for off the window's thread.
        Effect::Write(file, lines) => messages.spawn(move || {
            Message::Saved(std::fs::write(file, lines).map_err(|why| why.to_string()))
        }),
        // What the window does by itself, such as `focus` and `quit`.
        Effect::Window(request) => request.perform(),
    }
}

fn main() -> Result<(), Fault> {
    app(Prices::default(), view).perform(perform).run()
}
```

`examples/prices` is that program whole: a file opened, changed, saved and printed, and a question
before unsaved work is lost. Work that should stop when the state no longer wants it, such as a
connection or a clock, is a subscription the state holds, run by a
[`Performer`](https://docs.rs/pamba-windows/latest/pamba_windows/trait.Performer.html), whose page
writes a clock out.

## What stands in a window

A view is plain data. A press, a typed letter and a chosen row each carry the message they
send. Every view takes the same things: its size and place, the name a screen reader says, a
tooltip, a menu, an id the program asks the keyboard to, a transform and movement. Any of them
can stand in Windows' light mode or its dark one whatever the window is in (`mode`): a sheet of
paper on a dark ground has Windows' own field and its own colours as light draws them. And the
whole window stands in the mode she chose for this program, where the program lets her choose
(`Window::mode`), whatever she has set Windows to.

| | |
| --- | --- |
| Words | `text`, with Windows' own steps of type |
| What she presses | `button` (standard, accent, subtle, bare), `toggle_button`, `link`, `Menu` |
| What she types | `text_field` (label, placeholder, what is wrong beneath it, what it offers), `secret_field`, `number_field`, `date_field` |
| What she sets | `checkbox`, `switch`, `choice`, `picker`, `slider` |
| What she reads at a glance | `progress`, `icon`, `badge`, `picture`, `notice`, `divider` |
| What shows a fact live | `level` and `dial`, a bar and a ring of how much there is; `figure`, a number that runs to its new value; `elapsed` and `remaining`, words that tell time by themselves |
| Where things stand | `row`, `column`, `grid`, `layers`, `spacer`, `scroll`, `surface`, `card`, `expander`, `tabs`, `split` with an edge she moves |
| Many rows | `list` and `table`: only the rows in sight are built, so a hundred thousand cost what the screen holds |
| What you draw | `shape` over a `Path` (lines, curves, arcs, rings), filled or stroked with a colour, a colour of Windows' theme or a `Gradient` |
| Things placed by measure | `plan`: hours across and lanes down, a room in metres; she moves and scales it by wheel, touchpad and finger |
| Things placed in depth | `scene`: a place seen as a plan with height, or under a camera she turns and draws near in. Solids (`block`, `cylinder`, `ball`, `cone`, `ring`, `arc` for a part of one, `prism`, and `solid` for any form you make or bring) take its light and cast their shade on its ground and on each other; the scene says its `light`, so the same place is pale at noon and dim under its lamps at night; `lamp` lights whatever stands in its pool, and a solid that `glows` is brighter than white; `group` makes one thing of several; a solid or a group that takes a press answers her pointer by itself, rising a little with the edges round its top in the light, at the speed of the screen however busy the program is (`lifts` says otherwise); every other view stands among them, pressed, carried and read aloud like any other, and the words and plain surfaces among them are drawn into the scene's own picture, so a name keeps to its thing while the camera travels. Words of things that stand close together never lie over one another: a view says how it `gives_way`, upward on a hair or out of sight, and the scene lays them once her eye rests. `Framing` answers how large a thing will stand at a place before the scene is drawn, so that each says as much as it has room for; `on_seen` gives the same for wherever her own hand has left the camera, so that things say more as she draws near to them; and `on_rest` tells the program that the camera has arrived, so that her eye sets out at her press and what is costly to make follows. A scene that stands behind her work is a `backdrop`: her tickets over the kitchen they are for, a form over the room it is about. Its solids are seen under its light and nothing of it is pressed, reached by keys or read aloud, so the same scene is worked in one moment and stands behind her work the next, written once. It fits the room it is given under a lens that holds at every size, and is drawn the same where Windows draws in software. A scene that says no camera is a plan with height (`oblique`), as a place is drawn that is pressed all day: from straight above, each thing where it is and as large as it is wherever it stands, its height drawn up the glass |
| A document | `document`: shown as its author wrote it, able to do nothing, and printed |

**What comes and goes moves nothing else.** A row and a column take a tuple of views, an `Option` of
one, or many by `each(..)`. Each is known by where the drawing writes it, so a notice that appears
above a field leaves her typing in it. What `each` gives can change its order, so each of those
takes a `key`, and a view with a key is seen to go where a later drawing moves it, with nothing
said of how:

```rust
column((
    said.map(|said| notice(Severity::Success, "Saved", said)),
    each(lines.iter().map(|line| text(&line.name).key(line.number))),
    text_field(&typed).label("One more").on_change(Message::Typed),
))
```

Any view can be taken hold of and moved (`on_drag`), or carried onto another (`carries`,
`accepts`, and `accepts_at` where it matters where on the other she let go). The place answers
before she lets go: where the thing would stand is outlined and follows her hand, what that
means is said beside it ("10:45 with Rama"), and a place that cannot take it says why. Any view takes files and words from outside the program, dropped on it or pasted
with the keyboard in it (`accepts_files`, `accepts_text`), and has a small panel stood beside it
while the program's state says so (`flyout`). Around the content, `Window` has a title bar of its own, keys, a dialog, a mark on
the taskbar, an icon beside the clock, and a place to stand again where she left it.

**What cannot be undone is said once, of the act**, on a button, in a menu or in a dialog:

```rust
Dialog::new("Delete Asha?", "Her visits go with her.", "Keep", Message::Keep)
    .irreversible("Delete", "This cannot be undone", Message::Delete)
```

It is then drawn as such, by a sign and not by colour alone, a screen reader says so, and the
keyboard begins on "Keep": Enter alone never deletes her.

What you draw yourself is pressed, reached by Tab and read aloud like anything else, because
each thing in a plan or a scene is a view. Colours of Windows' theme follow light, dark and a
contrast theme. A program with a look of its own states its colours for the theme's keys once,
for light and for dark, and how round its corners are (`app(..).theme(Theme::new().color(..))`):
its own views and Windows' controls are then drawn in them, and a contrast theme still stands
over both. A colour that belongs to one thing, as the stone of a floor, is said for both modes
where it is used (`Paint::colors(light, dark)`), so a place is a place by night too. Under a
contrast theme a scene is a line drawing in the theme's colours: each solid by its edges, what
stood out filled, what calls in a ring. Nothing moves for somebody who has turned Windows' animations off. And what the
window moves by itself, it moves only while an eye could follow: a program that draws many
times a second has each change stand at once, calm to look at and light on an old computer.

## Testing

A rule is a call of `update`. The window is tested as a hand uses it, with no window, on any
system the program's rules build on:

```rust
use pamba_windows::test::Tester;

let mut till = Tester::new(Till::default(), view);
till.press("Pay")?;
till.type_text("500")?; // goes where the program sent the keyboard, or fails saying why
till.enter()?;
assert!(till.says("Taken today: 500"));
assert_eq!(till.problems(), []); // nothing she reaches is without a name
```

`Outline` is the same reading as a value: each thing in the window in the order it is read,
with its name, what it holds and what can be done to it. It is what a test presses, what a
screen reader is held against, and what a program hands a model that acts for somebody:
`Outline::to_json` writes what stands and what each thing takes, `Act::from_json` reads what
the model answers, and `Outline::perform` makes of it the messages her own hand would send.
There is one way into a program.

The same `app(..)` that `main` runs is what a case tests, with `app(..).test()`.

## Beyond the window, and when something goes wrong

What a program asks of its window is a value `update` returns: `focus`, `scroll_to`,
`announce`, `copy`, and `hide`, `show`, `quit` and `notify` for a program that stays beside
the clock when its window is shut and tells her of something while she works elsewhere.

**A program whose times come from elsewhere says what time it is there.** A ring that shows
how long an order has waited is reckoned on the computer at the counter, and that computer's
clock may be minutes or days out. `time_is(now)` says the time by the clock the program trusts,
as often as it hears it, and every ring, bar and count of minutes runs by it from then on. A
program that says nothing counts by the computer's clock, and its log is told where the window
can see that the two stand apart. What
has an outcome is a call from what performs the program's effects, and the outcome comes back
as a message: `print`, `open_file`, `save_file`.

**Windows knows a program that says who it is**, and nothing has to be installed for that:

```rust
fn main() -> Result<(), Fault> {
    app(Orders::default(), view)
        .identity("africa.example.orders", "Orders")
        .run()
}
```

It then runs once: started again, the one that runs comes to the front and is told the words of
the later start (`Window::on_launch`). A `Notification` is headed by its name and has buttons,
and a press on one starts the program again if it has ended; what was pressed comes back as the
words the program gave it (`Window::on_notification`). Its button on the taskbar lists the
tasks the window gives (`Window::tasks`).

**A program that speaks several languages** keeps its words as a trait with a type for each
language, so the compiler holds every language to every word. `languages()` gives the languages
she has set Windows to, `Window::language("sw")` says which one the window is drawn in, for a
screen reader and for a language written from the right, and `collate` orders two words as her
language does. `examples/till` speaks English and Kiswahili.

**On a computer with no graphics card**, as a virtual machine or a desk reached from afar,
Windows keeps a picture for every round corner it draws, and a window of many things holds
three times as much. `draws_in_software()` tells a program that it stands on one, and
`app(..).square_corners(true)` draws every corner square.

**What things cost**, measured on 24 December 2026 with optimised builds at 1920 by 1080, each
once. *In software* is a Windows 11 with no graphics card, 8 processors; *on a card* is an RTX
4070 Laptop GPU through a Remote Desktop session. No small Intel chip has been measured yet,
and it will cost more than the card and less than software.

| What stands in the window | Memory it holds | Of one processor at rest | Of one processor while it changes |
| --- | --- | --- | --- |
| A rail of forty orders: some 130 presses, forty rings that run by the clock | 75 MB in software, 116 MB on a card | 0.2 % | 1 % as an order changes every two seconds |
| A board of two hundred cards, each a figure, a bar and a drawn line | 172 MB in software, 137 MB on a card | 0.0 to 0.2 % | 10 % in software as twenty readings arrive a second |
| A floor of thirty tables as a scene: some 250 solids, 70 flat things, lamps | 186 MB on a card | 0.0 % | not measured |
| A store of two hundred bays as a scene: some 1,700 solids, 200 presses | 193 MB on a card | 0.0 % | not measured |

A window in which nothing changes draws nothing. A solid costs next to nothing more once one
of its paint stands; a thing that takes a press or the keyboard costs an element of Windows'
own, and where Windows draws with no graphics card every round corner costs a picture, so
`app(..).square_corners(true)` matters most there.

**What each drawing cost** is told to `app(..).cost(..)`: how long the program's own drawing,
the comparing and the writing to Windows took, and how many changes were written. A program
logs the slow ones, so a window that is slow at a customer's says where.

What a window meets as it runs and deals with (an id asked for that the drawing gave to no
view, a value Windows refuses, keys that reached no field) is handed to the program as a
`Trouble` through `app(..).log(..)`, in the words of what the program wrote and with the line
of its source where that is known. The window stands.

## Crates

| Crate | Builds on | What it is |
| --- | --- | --- |
| `pamba-windows` | every system; draws on Windows | A Windows program: what stands in its window, how it is run, and how it is tested. It gives `pamba`'s names again, so a Windows program names this crate alone. |
| `pamba` | every system | A program's rules apart from any platform, and the loop that runs them. No dependency and no `unsafe`. A crate that holds only rules names this one. |
| `pamba-windows-build` | every system | What a Windows program's build script calls. |
| `pamba-host` | every system | What a program asks of its computer with no window: its places on disk, other processes, one running instance. |

The examples under `examples/` are whole programs: `counter` (a first window), `form` (questions
that depend on her answers), `prices` (a file opened, changed, saved and printed), `till` (the
keyboard sent where the next thing goes), `receive` (a delivery counted in by a scanner, code
after code), `draft` (files and words dropped or pasted from outside), `rows` (a hundred thousand
rows found in, ordered, chosen and copied), `desk` (a working window whole: a list beside what it
shows, tabs, a dialog), `board` (jobs carried from lane to lane), `day` (a day drawn as time),
`drawn` (shapes, depth and movement), `figures` (a board of two hundred live figures, twenty
changing each second, the one that is wrong standing forward), `floor` (a scene in depth with
live figures), `store` (two
hundred bays as a place: found in, turned, drawn near and pressed), `model` (a form another
program modelled, brought as it is, each part pressed and named), `house` (rooms as one lit
place: people walk to where the hour has them, and a room says more the larger it stands),
`tables` (a floor of thirty tables as one lit place: one opens into all that happens at it, two
are pushed together by hand), `evening` (a dining room from noon to night: the same paints
throughout, and only the light changes), `kitchen` (an evening's rail of forty orders that goes on by
itself: every plate in full and pressed where it stands, what came back standing forward),
`sell` (a counter of goods chosen by a quick hand: each a pile as high as what is left, pressed
where it stands), `yard` (pallets stacked in a yard, as a plan: a stack pressed by its top, its
top pallet lifted over the others to the dock), `tanks` (something drawn by the program itself: glass tanks with what they
hold seen through them, the one too warm in a light, its cooling pressed where it stands) and
`inbox` (a
program that is there when its window is shut, and tells her when something comes).

## Verifying a release

Each release is signed with Pamba's own key, whose fingerprint is

```
7C96D0926D61D7F76544BD010E0E86A8608B7CC5
```

[SECURITY.md](https://github.com/shuwariafrica/pamba/blob/main/SECURITY.md) checks a release against it, with a
GitHub login or without one.

## Licence

Apache License 2.0
