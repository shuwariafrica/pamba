//! A view in her hand: a picture of it, hung over everything else in the window, that Windows'
//! compositor moves with her pointer.
//!
//! The picture is the view's own drawing, taken live by the compositor, so nothing is drawn
//! again for it. Its place is an expression over where her pointer stands, which the compositor
//! reckons at every frame by itself: the window's thread writes nothing while she moves, and
//! what she holds keeps up with her hand however busy the program is. The view dims where it
//! stood, so she sees where the thing came from. When she lets go the picture travels to
//! where the thing lands, or back to where it came from, and is taken away.

use std::cell::RefCell;
use std::collections::HashMap;

use windows_core::{HSTRING, IInspectable, Interface as _, Result};

use super::bindings as b;
use super::moving::{self, Travel, float};
use crate::logic::moment::Gait;
use crate::windows::drawn::Ui;

/// How much of a view is seen where it stood while she carries it.
const LEFT_BEHIND: f64 = 0.32;
/// How many times its size a thing in her hand is drawn.
const LIFTED: f32 = 1.03;
/// How a thing comes into her hand and leaves it.
const TAKES: Travel = Travel {
    lasts: std::time::Duration::from_millis(160),
    gait: Gait::SETTLES,
};
/// How a thing let go travels to where it lands, or back.
const LANDS: Travel = Travel {
    lasts: std::time::Duration::from_millis(260),
    gait: Gait::Spring(0.82),
};

thread_local! {
    /// What a window's root holds for things in her hand, by the root's identity: made the
    /// first time something is taken in that window, and kept.
    static LAYERS: RefCell<HashMap<usize, b::ContainerVisual>> = RefCell::new(HashMap::new());
    /// The hearing of each landing under way, by its number: kept until the landing has ended,
    /// since a hearing let go is no longer called.
    static LANDINGS: RefCell<HashMap<u64, (b::CompositionScopedBatch, windows_core::EventRevoker)>> =
        RefCell::new(HashMap::new());
    static NEXT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn text(words: &str) -> HSTRING {
    HSTRING::from(words)
}

fn at(point: (f64, f64)) -> b::Vector3 {
    b::Vector3 {
        X: float(point.0),
        Y: float(point.1),
        Z: 0.0,
    }
}

/// The layer over all of `root`.
fn layer(root: &b::UIElement, compositor: &b::Compositor) -> Result<b::ContainerVisual> {
    let known = root
        .cast::<windows_core::IUnknown>()
        .map_or(0, |unknown| unknown.as_raw() as usize);
    if let Some(layer) = LAYERS.with_borrow(|layers| layers.get(&known).cloned()) {
        return Ok(layer);
    }
    let layer = compositor.CreateContainerVisual()?;
    layer
        .cast::<b::Visual>()?
        .SetRelativeSizeAdjustment(b::Vector2 { X: 1.0, Y: 1.0 })?;
    b::ElementCompositionPreview::SetElementChildVisual(root, &layer)?;
    LAYERS.with_borrow_mut(|layers| layers.insert(known, layer.clone()));
    Ok(layer)
}

/// What becomes of a thing she lets go of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Fate {
    /// Nothing took it: it goes back to where it came from.
    Back,
    /// Something took it, and the next drawing stands it where that says.
    Taken,
}

/// A view in her hand.
pub(crate) struct Held {
    compositor: b::Compositor,
    layer: b::ContainerVisual,
    ghost: b::Visual,
    shadow: b::DropShadow,
    root: b::UIElement,
    element: b::UIElement,
    /// Where in the view she took hold.
    grip: (f64, f64),
    /// Whether the compositor moves the picture by itself.
    follows: bool,
    /// Where her pointer stands, as Windows gives it to its compositor: kept for as long as
    /// the picture follows it, since Windows gives it no further once it is let go of.
    pointer: RefCell<Option<b::CompositionPropertySet>>,
    /// Whether the picture is on its way to where it lands, and is taken away when it comes.
    landing: std::cell::Cell<bool>,
}

impl Drop for Held {
    /// A thing that goes while she holds it, as where its view is taken out of the drawing,
    /// leaves no picture behind.
    fn drop(&mut self) {
        if !self.landing.get() {
            self.gone();
        }
    }
}

impl Held {
    /// Takes `element` into her hand, held at `grip` of it, her pointer now at `pointer` in the
    /// window. `follows` says whether the compositor is given her pointer to follow: where it
    /// is not, [`moved`](Self::moved) places the picture.
    pub(crate) fn take(
        element: &IInspectable,
        grip: (f64, f64),
        pointer: (f64, f64),
        follows: bool,
    ) -> Result<Self> {
        let element: b::UIElement = element.cast()?;
        let root = element.XamlRoot()?.Content()?;
        let source = b::ElementCompositionPreview::GetElementVisual(&element)?;
        let c = source.cast::<b::CompositionObject>()?.Compositor()?;
        let size = element.ActualSize()?;
        let picture = c.CreateVisualSurface()?;
        picture.SetSourceVisual(&source)?;
        picture.SetSourceSize(size)?;
        let brush = c.CreateSurfaceBrushWithSurface(&picture.cast::<b::ICompositionSurface>()?)?;
        brush.SetStretch(b::CompositionStretch::Fill)?;
        let sprite = c.CreateSpriteVisual()?;
        sprite.SetBrush(&brush)?;
        let shadow = c.CreateDropShadow()?;
        shadow.SetBlurRadius(0.0)?;
        shadow.SetOpacity(0.0)?;
        shadow.SetColor(b::Color {
            A: 255,
            R: 0,
            G: 0,
            B: 0,
        })?;
        sprite.SetShadow(&shadow)?;
        let ghost: b::Visual = sprite.cast()?;
        ghost.SetSize(size)?;
        ghost.SetCenterPoint(at(grip))?;
        ghost.SetOffset(at((pointer.0 - grip.0, pointer.1 - grip.1)))?;
        let layer = layer(&root, &c)?;
        layer.Children()?.InsertAtTop(&ghost)?;
        let held = Self {
            compositor: c,
            layer,
            ghost,
            shadow,
            root,
            element,
            grip,
            follows,
            pointer: RefCell::new(None),
            landing: std::cell::Cell::new(false),
        };
        if follows {
            held.follow()?;
        }
        held.element.SetOpacity(LEFT_BEHIND)?;
        held.lift(true)?;
        Ok(held)
    }

    /// Has the compositor place the picture by her pointer from now on.
    fn follow(&self) -> Result<()> {
        let pointer = b::ElementCompositionPreview::GetPointerPositionPropertySet(&self.root)?;
        let follows = self
            .compositor
            .CreateExpressionAnimationWithExpression(&text(
                "Vector3(p.Position.X - g.X, p.Position.Y - g.Y, 0)",
            ))?;
        let animation: b::CompositionAnimation = follows.cast()?;
        animation.SetReferenceParameter(&text("p"), &pointer)?;
        animation.SetVector2Parameter(
            &text("g"),
            b::Vector2 {
                X: float(self.grip.0),
                Y: float(self.grip.1),
            },
        )?;
        self.ghost
            .cast::<b::CompositionObject>()?
            .StartAnimation(&text("Offset"), &follows)?;
        *self.pointer.borrow_mut() = Some(pointer);
        Ok(())
    }

    /// Her pointer now stands at `pointer` in the window: where the compositor does not follow
    /// it by itself, the picture is placed there.
    pub(crate) fn moved(&self, pointer: (f64, f64)) {
        if !self.follows {
            let _ = self
                .ghost
                .SetOffset(at((pointer.0 - self.grip.0, pointer.1 - self.grip.1)));
        }
    }

    /// Lifts the picture off the glass, or sets it down: a little larger over a shadow, or its
    /// own size over none.
    fn lift(&self, up: bool) -> Result<()> {
        let size = if up { LIFTED } else { 1.0 };
        let scale = b::Vector3 {
            X: size,
            Y: size,
            Z: 1.0,
        };
        let (soft, seen, down) = if up {
            (28.0, 0.3, 10.0)
        } else {
            (0.0, 0.0, 0.0)
        };
        let fall = b::Vector3 {
            X: 0.0,
            Y: down,
            Z: 0.0,
        };
        if !crate::windows::motion::shown() {
            self.ghost.SetScale(scale)?;
            self.shadow.SetBlurRadius(soft)?;
            self.shadow.SetOpacity(seen)?;
            return self.shadow.SetOffset(fall);
        }
        let c = &self.compositor;
        moving::vector3(c, &self.ghost.cast()?, "Scale", scale, TAKES)?;
        let shadow: b::CompositionObject = self.shadow.cast()?;
        moving::scalar(c, &shadow, "BlurRadius", soft, TAKES)?;
        moving::scalar(c, &shadow, "Opacity", seen, TAKES)?;
        moving::vector3(c, &shadow, "Offset", fall, TAKES)
    }

    /// She has let go with her pointer at `pointer` in the window: the picture travels to what
    /// `fate` says and is taken away, and the view is seen again where layout has it.
    pub(crate) fn let_go(self, pointer: (f64, f64), fate: Fate) {
        if let Err(refused) = self.land(pointer, fate) {
            crate::windows::told::refused("a thing let go of", &refused);
            self.landing.set(false);
        }
    }

    fn land(&self, pointer: (f64, f64), fate: Fate) -> Result<()> {
        let object: b::CompositionObject = self.ghost.cast()?;
        // It stands where her hand left it, whatever the compositor last reckoned.
        object.StopAnimation(&text("Offset"))?;
        self.ghost
            .SetOffset(at((pointer.0 - self.grip.0, pointer.1 - self.grip.1)))?;
        // Where it goes back to is where layout has the view now. Where something took it,
        // where it will stand is the next drawing's to say: the picture goes out where her
        // hand left it, and the view is seen at once wherever it now stands.
        let back = match fate {
            Fate::Back => self
                .element
                .TransformToVisual(&self.root)
                .and_then(|to_root| to_root.TransformPoint(b::Point { X: 0.0, Y: 0.0 }))
                .ok()
                .map(|corner| (f64::from(corner.X), f64::from(corner.Y))),
            Fate::Taken => None,
        };
        if !crate::windows::motion::shown() {
            return Ok(());
        }
        let c = &self.compositor;
        let batch = c.CreateScopedBatch(b::CompositionBatchTypes::Animation)?;
        self.lift(false)?;
        if let Some(back) = back {
            moving::vector3(c, &object, "Offset", at(back), LANDS)?;
        } else {
            moving::scalar(c, &object, "Opacity", 0.0, TAKES)?;
            let _ = self.element.SetOpacity(1.0);
        }
        batch.End()?;
        let number = NEXT.replace(NEXT.get() + 1);
        let done = Ui::new((self.layer.clone(), self.ghost.clone(), self.element.clone()));
        // Windows calls this once, when the last of the movements has ended.
        let heard = batch.Completed(move |_, _| {
            if let Some((layer, ghost, element)) = done.get() {
                let _ = layer.Children().and_then(|children| children.Remove(ghost));
                let _ = element.SetOpacity(1.0);
            }
            // Its hearing is let go once this call has returned.
            crate::windows::xaml::put(move || {
                LANDINGS.with_borrow_mut(|landings| landings.remove(&number));
            });
        })?;
        self.landing.set(true);
        LANDINGS.with_borrow_mut(|landings| landings.insert(number, (batch, heard)));
        Ok(())
    }

    /// Takes the picture away at once and shows the view again.
    fn gone(&self) {
        let _ = self
            .layer
            .Children()
            .and_then(|children| children.Remove(&self.ghost));
        let _ = self.element.SetOpacity(1.0);
    }
}
