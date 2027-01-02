//! A program of the crate's own vocabulary, run in the window the engine keeps.

use std::rc::Rc;

use windows_reactor::{SystemBackdrop, WindowConstraints, WindowVisuals};

use crate::app::Fault;
use crate::logic::{Performer, Program};
use crate::window::{Backdrop, Window};
use crate::windows::host::{self, Messages};
use crate::windows::lower::{self, Lowering};

/// How the window stands as Windows draws it: what lies behind its content, the mode it is drawn
/// in, how large it is and may be made, and where it first stands.
fn visuals_of<M>(window: &Window<M>) -> WindowVisuals {
    let mut visuals = WindowVisuals::new().backdrop(match window.backdrop {
        Backdrop::None => SystemBackdrop::None,
        Backdrop::Mica => SystemBackdrop::Mica,
        Backdrop::MicaAlt => SystemBackdrop::MicaAlt,
        Backdrop::Acrylic => SystemBackdrop::Acrylic,
    });
    // The mode she chose for this program, where the program says one: Windows then draws the
    // window's root, its title bar and all it holds in it, and tells the window of it as of a
    // change of its own, so every colour the drawing resolves for a mode follows.
    visuals = visuals.theme(match window.mode {
        Some(crate::view::Mode::Light) => windows_reactor::WindowTheme::Light,
        Some(crate::view::Mode::Dark) => windows_reactor::WindowTheme::Dark,
        None => windows_reactor::WindowTheme::System,
    });
    if let Some((width, height)) = window.size {
        visuals = visuals.client_size(width, height);
    }
    if let Some((width, height)) = window.least {
        visuals = visuals.constraints(WindowConstraints {
            min_width: Some(width),
            min_height: Some(height),
            max_width: None,
            max_height: None,
        });
    }
    // Where the program says nothing of it, a program Windows knows stands where she left it.
    let kept = || crate::windows::known::placement();
    if let Some(placement) = window.placement.or_else(kept) {
        visuals = visuals.initial_placement(windows_reactor::WindowPlacement {
            x: placement.x,
            y: placement.y,
            width: placement.width,
            height: placement.height,
            maximized: placement.maximized,
        });
    }
    visuals
}

/// A window as the engine draws it.
fn lowered<M: 'static>(
    window: Window<M>,
    messages: &Messages<M>,
    told: Option<&windows_reactor::Callback<crate::windows::Told>>,
) -> crate::windows::window::Window {
    lower::begins();
    let lowering = Lowering::new(messages);
    let visuals = visuals_of(&window);
    let mut content = lower::view(window.content, &lowering);
    // What stands in the title bar stands above the content, in Windows' own bar.
    if let Some((middle, end)) = window.bar {
        let bar = windows_reactor::TitleBar::new()
            .title(&*window.title)
            .content(lower::view(middle, &lowering))
            .right_header(lower::view(end, &lowering));
        content = windows_reactor::Grid::new()
            .rows([
                windows_reactor::GridLength::Auto,
                windows_reactor::GridLength::STAR,
            ])
            .keyed_children([
                windows_reactor::KeyedView::new("bar", bar.grid_row(0)),
                windows_reactor::KeyedView::new(
                    "content",
                    windows_reactor::Border::new().grid_row(1).content(content),
                ),
            ])
            .into();
    }
    // A program that states the window's own ground has it drawn beneath everything, in place
    // of Windows' backdrop.
    let ground =
        crate::windows::own::colour(crate::view::ThemeColor::Ground.key(), lower::appearance());
    if let Some(ground) = ground {
        content = windows_reactor::Border::new()
            .background(windows_reactor::Brush::Solid(ground))
            .content(content)
            .into();
    }
    let content = keyed(content, window.shortcuts, lowering.presses());
    let content = squared(content);
    let content = match window.dialog {
        Some(dialog) => asked(content, dialog, &lowering),
        None => content,
    };
    let mut made = crate::windows::window::Window::new(content)
        .title(String::from(window.title))
        .visuals(visuals)
        // The theme's colours are resolved for how Windows draws now, so a change is a drawing.
        .on_appearance(messages.appeared());
    if let Some(placed) = told_placement(window.placed, messages) {
        made = made.on_placement(placed);
    }
    if let Some(sized) = window.sized {
        made =
            made.on_size(messages.callback(move |size: windows_reactor::WindowSize| {
                sized((size.width, size.height))
            }));
    }
    if let Some(active) = window.active {
        made = made.on_active(messages.callback(move |works: bool| active(works)));
    }
    if let Some(told) = told {
        made = made.on_told(told.clone());
    }
    if let Some((count, words)) = window.waiting {
        made = made.needs(crate::windows::Needs::count(count, String::from(words)));
    }
    crate::windows::xaml::speaks(window.language.as_deref());
    stands_around(
        Around {
            close: window.close,
            tray: window.tray,
            notification: window.notification,
            tasks: window.tasks,
            task: window.task,
            launch: window.launch,
        },
        &lowering,
    );
    made
}

/// What is told where the window stands, as it opens and whenever she moves or sizes it: the
/// program, where it asked, and what keeps the standing of a program Windows knows for its
/// next start.
fn told_placement<M: 'static>(
    placed: Option<crate::view::SendsOf<crate::window::Placement, M>>,
    messages: &Messages<M>,
) -> Option<windows_reactor::Callback<windows_reactor::WindowPlacement>> {
    let of = |at: windows_reactor::WindowPlacement| crate::window::Placement {
        x: at.x,
        y: at.y,
        width: at.width,
        height: at.height,
        maximized: at.maximized,
    };
    let placed = placed.map(|placed| {
        messages.callback(move |at: windows_reactor::WindowPlacement| placed(of(at)))
    });
    if !crate::windows::known::known() {
        return placed;
    }
    Some(windows_reactor::Callback::new(
        move |at: windows_reactor::WindowPlacement| {
            crate::windows::known::placed(of(at));
            if let Some(placed) = &placed {
                placed.call(at);
            }
        },
    ))
}

/// What a window's drawing says of what stands around it.
struct Around<M> {
    close: Option<crate::view::Sends<M>>,
    tray: Option<crate::window::Tray<M>>,
    notification: Option<crate::view::SendsOf<String, M>>,
    tasks: Vec<(Box<str>, Box<str>)>,
    task: Option<crate::view::SendsOf<String, M>>,
    launch: Option<crate::view::SendsOf<Vec<String>, M>>,
}

/// Says what stands around the window, as this drawing has it: what her closing it comes to,
/// the icon beside the clock, the tasks at its taskbar button, and what her press of a
/// notification, her taking of a task and a later start of the program come to.
fn stands_around<M: 'static>(around: Around<M>, lowering: &Lowering<M>) {
    use crate::view::menu::MenuLine;
    use crate::windows::around::{Declared, Line, Tray};
    fn lines<M>(
        given: Vec<MenuLine<M>>,
        under: &str,
        does: &dyn Fn(crate::view::Sends<M>) -> Rc<dyn Fn()>,
        into: &mut Vec<Line>,
    ) {
        for line in given {
            match line {
                MenuLine::Item {
                    words,
                    press,
                    irreversible,
                } => {
                    // Windows' own menu there draws words alone, so what is said of the act
                    // stands among them.
                    let words = match irreversible {
                        Some(cannot) => format!("{words}: {cannot}").into(),
                        None => words,
                    };
                    into.push(Line::Act(format!("{under}{words}"), press.map(does)));
                }
                MenuLine::Separator => into.push(Line::Separator),
                // Windows' own menu of an icon is one list: an act inside another's stands
                // after it, called by both.
                MenuLine::Submenu {
                    words,
                    lines: inner,
                } => {
                    lines(inner, &format!("{under}{words}: "), does, into);
                }
            }
        }
    }
    let Around {
        close,
        tray,
        notification,
        tasks,
        task,
        launch,
    } = around;
    let pressed = lowering.presses();
    let does = move |sends: crate::view::Sends<M>| -> Rc<dyn Fn()> {
        let pressed = Rc::clone(&pressed);
        Rc::new(move || pressed(sends()))
    };
    // What comes with words of its own is told with them.
    let said = |sends: crate::view::SendsOf<String, M>| -> Rc<dyn Fn(String)> {
        let pressed = lowering.presses();
        Rc::new(move |carried| pressed(sends(carried)))
    };
    crate::windows::around::declare(Declared {
        close: close.map(&does),
        notification: notification.map(&said),
        task: task.map(&said),
        tasks: tasks
            .into_iter()
            .map(|(carried, words)| (String::from(carried), String::from(words)))
            .collect(),
        launch: launch.map(|sends| -> Rc<dyn Fn(Vec<String>)> {
            let pressed = lowering.presses();
            Rc::new(move |given| pressed(sends(given)))
        }),
        tray: tray.map(|tray| {
            let mut menu = Vec::new();
            lines(tray.menu.lines, "", &does, &mut menu);
            Tray {
                tooltip: String::from(tray.tooltip),
                press: tray.press.map(&does),
                menu,
            }
        }),
    });
}

/// `content` with `dialog` asked over it: Windows' own dialog, which takes the keyboard and keeps
/// it until she answers.
fn asked<M: 'static>(
    content: windows_reactor::View,
    dialog: crate::window::Dialog<M>,
    lowering: &Lowering<M>,
) -> windows_reactor::View {
    use windows_reactor::{
        ContentDialog, ContentDialogButton, ContentDialogExt as _, ContentDialogResult,
    };
    let asks = match &dialog.irreversible {
        Some(cannot) => lower::cannot_be_undone(dialog.content, cannot),
        None => dialog.content,
    };
    let mut made = ContentDialog::new()
        .is_open(true)
        .title(&*dialog.title)
        .content(lower::view(asks, lowering))
        .close_button_text(&*dialog.close.0)
        // Enter never takes what cannot be undone: the keyboard begins on the way out.
        .default_button(if dialog.primary.is_some() && dialog.irreversible.is_none() {
            ContentDialogButton::Primary
        } else {
            ContentDialogButton::Close
        });
    if let Some((words, press)) = &dialog.primary {
        made = made
            .primary_button_text(&**words)
            .is_primary_button_enabled(press.is_some());
    }
    if let Some(cannot) = &dialog.irreversible {
        made = made.primary_button_irreversible(cannot);
    }
    if let Some((words, press)) = &dialog.secondary {
        made = made
            .secondary_button_text(&**words)
            .is_secondary_button_enabled(press.is_some());
    }
    let pressed = lowering.presses();
    let (primary, secondary, close) = (
        dialog.primary.and_then(|(_, press)| press),
        dialog.secondary.and_then(|(_, press)| press),
        dialog.close.1,
    );
    made = made.on_closed(windows_reactor::Callback::new(
        move |answer: ContentDialogResult| {
            let sends = match answer {
                ContentDialogResult::Primary => primary.as_ref(),
                ContentDialogResult::Secondary => secondary.as_ref(),
                // Her Escape, and the press that puts the dialog down.
                _ => Some(&close),
            };
            if let Some(sends) = sends {
                pressed(sends());
            }
        },
    ));
    content.content_dialog(made)
}

/// `content` as it is drawn where the program asked for square corners: every control in it
/// reads square corners from the theme (see `lower::plain`). What stands in a popup of its
/// own, as a flyout or a picker's list does, reads the theme's own. Elsewhere, `content`.
fn squared(content: windows_reactor::View) -> windows_reactor::View {
    if !lower::plain() {
        return content;
    }
    let square = windows_reactor::CornerRadius::uniform(0.0);
    windows_reactor::Border::new()
        .resource_overrides(
            windows_reactor::ResourceOverrides::new()
                .set("ControlCornerRadius", square)
                .set("OverlayCornerRadius", square),
        )
        .content(content)
        .into()
}

/// `content` with the window's own keys heard before whatever holds the keyboard hears them.
fn keyed<M: 'static>(
    content: windows_reactor::View,
    shortcuts: Vec<(crate::view::Shortcut, crate::view::Sends<M>)>,
    pressed: Rc<dyn Fn(M)>,
) -> windows_reactor::View {
    if shortcuts.is_empty() {
        return content;
    }
    windows_reactor::Border::new()
        .on_preview_key_down(windows_reactor::RoutedCallback::new(
            move |key: windows_reactor::KeyEventInfo| {
                use windows_reactor::InputModifiers as Held;
                if key.status.was_down {
                    return false;
                }
                let held = |which| key.modifiers.contains(which);
                let struck = shortcuts.iter().find(|(shortcut, _)| {
                    shortcut.key.code() == Some(key.key.0)
                        && shortcut.ctrl == held(Held::CONTROL)
                        && shortcut.shift == held(Held::SHIFT)
                        && shortcut.alt == held(Held::ALT)
                });
                match struck {
                    Some((_, sends)) => {
                        crate::windows::xaml::typing::taken();
                        pressed(sends());
                        true
                    }
                    None => false,
                }
            },
        ))
        .content(content)
        .into()
}

/// Puts `text` on the clipboard for the window, and tells the window's log where it could not.
pub(crate) fn copy(text: String, private: bool) {
    use crate::windows::clipboard::Copied;
    let copied = if private {
        Copied::protected(text)
    } else {
        Copied::plain(text)
    };
    crate::windows::clipboard::copy(&copied, |done| {
        if let Err(uncopied) = done {
            crate::windows::told::now(crate::windows::Told::Unwritten(
                crate::windows::told::Unwritten {
                    what: "what was copied to the clipboard",
                    code: 0,
                    message: uncopied.to_string(),
                },
            ));
        }
    });
}

/// What the layer beneath tells, in the words of what a program wrote.
fn trouble(told: crate::windows::Told) -> crate::Trouble {
    use crate::Trouble;
    use crate::logic::{CannotTake, GivenTo, Slip};
    use crate::windows::Told;
    match told {
        Told::Slip(Slip::AskedNotDrawn(asked)) => Trouble::IdNotDrawn {
            id: asked.name,
            asked_at: asked.at.to_string(),
        },
        Told::Slip(Slip::AskedCannotTake(asked)) => Trouble::CannotFocus {
            id: asked.name,
            asked_at: asked.at.to_string(),
            why: match asked.why {
                CannotTake::Disabled { .. } => "it is not available now".to_owned(),
                CannotTake::OutOfSight { .. } => "it is out of sight".to_owned(),
                _ => "nothing in it takes the keyboard".to_owned(),
            },
        },
        Told::Slip(Slip::GivenTwice(twice))
            if matches!(twice.to, GivenTo::Control | GivenTo::Place) =>
        {
            Trouble::IdTwice {
                id: twice.name,
                first_at: twice.first.to_string(),
                again_at: twice.again.to_string(),
            }
        }
        // A length the vocabulary itself did not draw, told by the place it was said at.
        Told::Slip(Slip::Refused(refused)) if refused.element == lower::A_VIEW => {
            Trouble::NoLength {
                what: refused.property,
                value: refused.value,
                said_at: refused.at,
            }
        }
        Told::Slip(Slip::Refused(refused)) => Trouble::Refused {
            what: format!("{} {}", refused.element, refused.property),
            value: refused.value,
            why: refused.why,
        },
        Told::Slip(Slip::Nameless(nameless)) => Trouble::Nameless {
            what: nameless.control,
            within: nameless.at,
        },
        Told::Lost(lost) => Trouble::KeysLost {
            keys: lost.lost.keys,
            enter: lost.lost.taking,
            meant_for: lost.place,
        },
        Told::TooSoon(soon) => Trouble::PressTooSoon {
            on: soon.on.unwrap_or_else(|| "something".to_owned()),
            stood_ms: u64::try_from(soon.stood.as_millis()).unwrap_or(u64::MAX),
        },
        Told::ClockBehind(by) => Trouble::ClockBehind {
            by_seconds: by.as_secs(),
        },
        Told::Unwritten(unwritten) => Trouble::Windows {
            what: unwritten.what.to_owned(),
            code: unwritten.code,
            message: unwritten.message,
        },
        other => Trouble::Other(other.to_string()),
    }
}

pub(crate) fn run<P, W, V>(
    program: P,
    effects: Vec<P::Effect>,
    performer: W,
    view: V,
    said: crate::app::Said<'_>,
) -> Result<(), Fault>
where
    P: Program + 'static,
    P::Message: Send + 'static,
    W: Performer<P> + 'static,
    V: Fn(&P) -> Window<P::Message> + 'static,
{
    let crate::app::Said {
        log,
        costs,
        identity,
        square,
        theme,
    } = said;
    // A program Windows knows by an identity runs once: a later start hands its words to the
    // one that runs, and ends here.
    if let Some(identity) = identity
        && matches!(
            crate::windows::known::begin(identity),
            crate::windows::known::Begun::Handed
        )
    {
        return Ok(());
    }
    lower::draw_plainly(square);
    crate::windows::own::state(theme);
    let view = Rc::new(view);
    let timed = crate::windows::times::asked(costs);
    // One callback for the window's life: each thing it finds, in the vocabulary's words.
    let told = log.map(|log| {
        windows_reactor::Callback::new(move |told: crate::windows::Told| log(&trouble(told)))
    });
    host::run(program, effects, performer, move |program, messages| {
        // The program's own colours stand in the application's resources before anything is
        // drawn by them.
        crate::windows::own::take_in();
        if timed {
            let began = std::time::Instant::now();
            let drawn = view(program);
            crate::windows::times::drew(began.elapsed());
            let began = std::time::Instant::now();
            let lowered = lowered(drawn, messages, told.as_ref());
            crate::windows::times::lowered(began.elapsed());
            lowered
        } else {
            lowered(view(program), messages, told.as_ref())
        }
    })
    .map_err(|fault| Fault::Windows {
        code: fault.code,
        message: fault.message,
    })
}
