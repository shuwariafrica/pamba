//! A program of the crate's own vocabulary, run in the window the engine keeps.

use std::rc::Rc;

use windows_reactor::{SystemBackdrop, WindowConstraints, WindowVisuals};

use crate::app::Fault;
use crate::logic::{Performer, Program};
use crate::window::{Backdrop, Window};
use crate::windows::host::{self, Messages};
use crate::windows::lower::{self, Lowering};

/// A window as the engine draws it.
fn lowered<M: 'static>(
    window: Window<M>,
    messages: &Messages<M>,
    told: Option<&windows_reactor::Callback<crate::windows::Told>>,
) -> crate::windows::window::Window {
    lower::begins();
    let lowering = Lowering::new(messages);
    let mut visuals = WindowVisuals::new().backdrop(match window.backdrop {
        Backdrop::None => SystemBackdrop::None,
        Backdrop::Mica => SystemBackdrop::Mica,
        Backdrop::MicaAlt => SystemBackdrop::MicaAlt,
        Backdrop::Acrylic => SystemBackdrop::Acrylic,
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
    if let Some(placement) = window.placement {
        visuals = visuals.initial_placement(windows_reactor::WindowPlacement {
            x: placement.x,
            y: placement.y,
            width: placement.width,
            height: placement.height,
            maximized: placement.maximized,
        });
    }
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
    let content = keyed(content, window.shortcuts, lowering.presses());
    let content = match window.dialog {
        Some(dialog) => asked(content, dialog, &lowering),
        None => content,
    };
    let mut made = crate::windows::window::Window::new(content)
        .title(String::from(window.title))
        .visuals(visuals)
        // The theme's colours are resolved for how Windows draws now, so a change is a drawing.
        .on_appearance(messages.appeared());
    if let Some(placed) = window.placed {
        made = made.on_placement(
            messages.callback(move |at: windows_reactor::WindowPlacement| {
                placed(crate::window::Placement {
                    x: at.x,
                    y: at.y,
                    width: at.width,
                    height: at.height,
                    maximized: at.maximized,
                })
            }),
        );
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
    made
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
    let mut made = ContentDialog::new()
        .is_open(true)
        .title(&*dialog.title)
        .content(lower::view(dialog.content, lowering))
        .close_button_text(&*dialog.close.0)
        .default_button(if dialog.primary.is_some() {
            ContentDialogButton::Primary
        } else {
            ContentDialogButton::Close
        });
    if let Some((words, press)) = &dialog.primary {
        made = made
            .primary_button_text(&**words)
            .is_primary_button_enabled(press.is_some());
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

pub(crate) fn run<P, W, V>(
    program: P,
    effects: Vec<P::Effect>,
    performer: W,
    view: V,
    log: Option<crate::app::Log>,
) -> Result<(), Fault>
where
    P: Program + 'static,
    P::Message: Send + 'static,
    W: Performer<P> + 'static,
    V: Fn(&P) -> Window<P::Message> + 'static,
{
    let view = Rc::new(view);
    let timed = crate::windows::times::asked();
    // One callback for the window's life: each thing it finds, as a line of words.
    let told = log.map(|log| {
        windows_reactor::Callback::new(move |told: crate::windows::Told| log(&told.to_string()))
    });
    host::run(program, effects, performer, move |program, messages| {
        if timed {
            let began = std::time::Instant::now();
            let drawn = view(program);
            crate::windows::times::note("drawn", began.elapsed(), 0);
            let began = std::time::Instant::now();
            let lowered = lowered(drawn, messages, told.as_ref());
            crate::windows::times::note("lowered", began.elapsed(), 0);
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
