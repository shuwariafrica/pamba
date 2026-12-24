//! A press that was not taken, shown where it fell.
//!
//! A press on what had only just come under her pointer does nothing, and a press that does
//! nothing with no sign of it reads as a window that did not hear her. So a ring is drawn where
//! the press fell, in the colour of the window's words: it opens a little and is gone in less
//! than half a second. It is drawn by Windows' compositor over everything else in the window,
//! takes no pointer, and asks nothing of the program. Where she has turned Windows' animations
//! off the ring stands still for that time and is gone.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Duration;

use windows_core::{HSTRING, Interface as _, Result};

use super::bindings as b;
use super::moving::{self, Travel};
use crate::logic::moment::Gait;
use crate::windows::drawn::Ui;

/// How far across the ring is as it appears, in effective pixels.
const ACROSS: f32 = 26.0;
/// How thick its line is.
const LINE: f32 = 2.0;
/// How many times its size it opens to.
const OPENS: f32 = 1.6;
/// How it opens and goes.
const GOES: Travel = Travel {
    lasts: Duration::from_millis(400),
    gait: Gait::SETTLES,
};

thread_local! {
    /// The hearing of each ring's end, by its number: kept until the ring has gone, since a
    /// hearing let go is no longer called.
    static RINGS: RefCell<HashMap<u64, (b::CompositionScopedBatch, windows_core::EventRevoker)>> =
        RefCell::new(HashMap::new());
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// Draws the ring of a press not taken at `at` of the window whose content is `root`.
pub(crate) fn ring(root: &impl windows_core::Interface, at: (f64, f64)) -> Result<()> {
    let root: b::UIElement = root.cast()?;
    let c = b::CompositionTarget::GetCompositorForCurrentThread()?;
    let layer = super::held::layer(&root, &c)?;
    let hue = super::colour::theme(
        crate::view::ThemeColor::Text,
        crate::windows::lower::appearance(),
    );
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "held between nought and one before it is made a byte"
    )]
    let byte = |part: f64| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    let stroke = c.CreateColorBrushWithColor(b::Color {
        A: 255,
        R: byte(hue[0]),
        G: byte(hue[1]),
        B: byte(hue[2]),
    })?;
    // The ring is drawn with room about it for its line, and opens about its middle.
    let whole = ACROSS + 2.0 * LINE;
    let geometry = c.CreateEllipseGeometry()?;
    geometry.SetCenter(b::Vector2 {
        X: whole / 2.0,
        Y: whole / 2.0,
    })?;
    geometry.SetRadius(b::Vector2 {
        X: ACROSS / 2.0,
        Y: ACROSS / 2.0,
    })?;
    let shape = c.CreateSpriteShapeWithGeometry(&geometry)?;
    shape.SetStrokeBrush(&stroke)?;
    shape.SetStrokeThickness(LINE)?;
    let drawn = c.CreateShapeVisual()?;
    drawn.Shapes()?.Append(&shape)?;
    let visual: b::Visual = drawn.cast()?;
    visual.SetSize(b::Vector2 { X: whole, Y: whole })?;
    visual.SetCenterPoint(b::Vector3 {
        X: whole / 2.0,
        Y: whole / 2.0,
        Z: 0.0,
    })?;
    visual.SetOffset(b::Vector3 {
        X: moving::float(at.0) - whole / 2.0,
        Y: moving::float(at.1) - whole / 2.0,
        Z: 0.0,
    })?;
    layer.Children()?.InsertAtTop(&visual)?;
    let object: b::CompositionObject = visual.cast()?;
    let batch = c.CreateScopedBatch(b::CompositionBatchTypes::Animation)?;
    if crate::windows::motion::shown() {
        moving::vector3(
            &c,
            &object,
            "Scale",
            b::Vector3 {
                X: OPENS,
                Y: OPENS,
                Z: 1.0,
            },
            GOES,
        )?;
        moving::scalar(&c, &object, "Opacity", 0.0, GOES)?;
    } else {
        // It stands for its time, and is gone at once at the end of it.
        let stands = c.CreateScalarKeyFrameAnimation()?;
        stands.InsertKeyFrame(0.0, 1.0)?;
        stands.InsertKeyFrame(1.0, 1.0)?;
        let frames: b::KeyFrameAnimation = stands.cast()?;
        frames.SetDuration(b::TimeSpan {
            Duration: i64::try_from(GOES.lasts.as_nanos() / 100).unwrap_or(i64::MAX),
        })?;
        object.StartAnimation(&HSTRING::from("Opacity"), &stands)?;
    }
    batch.End()?;
    let number = NEXT.replace(NEXT.get() + 1);
    let done = Ui::new((layer, visual));
    // Windows calls this once, when the ring has gone.
    let heard = batch.Completed(move |_, _| {
        if let Some((layer, visual)) = done.get() {
            let _ = layer
                .Children()
                .and_then(|children| children.Remove(visual));
        }
        // Its hearing is let go once this call has returned.
        crate::windows::xaml::put(move || {
            RINGS.with_borrow_mut(|rings| rings.remove(&number));
        });
    })?;
    RINGS.with_borrow_mut(|rings| rings.insert(number, (batch, heard)));
    Ok(())
}
