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
) -> crate::windows::window::Window {
    let lowering = Lowering::new(messages.did(), messages.pressed());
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
    crate::windows::window::Window::new(lower::view(window.content, &lowering))
        .title(String::from(window.title))
        .visuals(visuals)
        // The theme's colours are resolved for how Windows draws now, so a change is a drawing.
        .on_appearance(messages.appeared())
}

pub(crate) fn run<P, W, V>(
    program: P,
    effects: Vec<P::Effect>,
    performer: W,
    view: V,
) -> Result<(), Fault>
where
    P: Program + 'static,
    P::Message: Send + 'static,
    W: Performer<P> + 'static,
    V: Fn(&P) -> Window<P::Message> + 'static,
{
    let view = Rc::new(view);
    let timed = crate::windows::times::asked();
    host::run(program, effects, performer, move |program, messages| {
        if timed {
            let began = std::time::Instant::now();
            let drawn = view(program);
            crate::windows::times::note("drawn", began.elapsed(), 0);
            let began = std::time::Instant::now();
            let lowered = lowered(drawn, messages);
            crate::windows::times::note("lowered", began.elapsed(), 0);
            lowered
        } else {
            lowered(view(program), messages)
        }
    })
    .map_err(|fault| Fault::Windows {
        code: fault.code,
        message: fault.message,
    })
}
