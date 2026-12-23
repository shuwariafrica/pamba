//! Holds what an [`Outline`] says of each kind of view against what UI Automation, by which a screen reader reads a
//! window, reads of the elements Windows shows for it.
//!
//! ```text
//! accessibility [the file the report is written to]
//! ```
//!
//! It opens one window, draws in it each of the [`cases`] in turn, reads the window as a screen reader does and says
//! where the two differ. It ends with 0 where nothing does and 1 where anything does. It needs a signed-in desktop: a
//! session with none, such as one over ssh, shows no window to read.
//!
//! A kind of view is held by adding a case that draws it. On a system that is not Windows it prints the outline of
//! each.
//!
//! [`Outline`]: pamba_windows::Outline

mod cases;
#[cfg(any(windows, test))]
mod compared;

#[cfg(windows)]
mod read;
#[cfg(windows)]
mod shown;

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(not(windows))]
fn main() {
    for case in cases::ALL {
        let drawn = (case.view)();
        println!("{}\n{}", case.name, pamba_windows::Outline::of_view(&drawn));
    }
}
