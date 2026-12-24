//! A view in her hand: a picture of it, hung over everything else in the window, that Windows'
//! compositor moves with her pointer.
//!
//! The picture is the view's own drawing, taken live by the compositor, so nothing is drawn
//! again for it. Its place is an expression over where her pointer stands, which the compositor
//! reckons at every frame by itself: the window's thread writes nothing while she moves, and
//! what she holds keeps up with her hand however busy the program is. The view dims where it
//! stood, so she sees where the thing came from. When she lets go the picture travels to
//! where the thing lands, or back to where it came from, and is taken away.
//!
//! **What the place under her hand answers** is drawn here too: the room the thing would stand
//! in is outlined, and the outline travels from one place the thing may stand to the next as
//! she moves; what letting go would mean, or why the thing cannot stand here, is said in words
//! beside her hand, which the compositor moves with her pointer as it moves the picture.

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
const TAKES: Travel = Travel::of(std::time::Duration::from_millis(160), Gait::SETTLES);
/// How a thing let go travels to where it lands, or back.
const LANDS: Travel = Travel::of(std::time::Duration::from_millis(260), Gait::Spring(0.82));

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

/// The layer over all of `root`: what is in her hand, and what is shown where her pointer
/// stands, is drawn in it. A window has one, since its root holds one such visual.
pub(crate) fn layer(root: &b::UIElement, compositor: &b::Compositor) -> Result<b::ContainerVisual> {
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
    /// Something took it and said where it will stand: its top left corner there, in the
    /// window. The picture travels into that place.
    Lands((f64, f64)),
}

/// How far beneath the thing in her hand the words beside it stand.
const BENEATH: f64 = 8.0;
/// How an outline goes from one place the thing may stand to the next.
const SNAPS: Travel = Travel::of(std::time::Duration::from_millis(140), Gait::SETTLES);

fn colour(of: [f64; 4], solid: f64) -> b::Color {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "held between nought and one before it is made a byte"
    )]
    let byte = |part: f64| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    b::Color {
        A: byte(of[3] * solid),
        R: byte(of[0]),
        G: byte(of[1]),
        B: byte(of[2]),
    }
}

/// What a place answers, as it is shown now.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    room: (f64, f64, f64, f64),
    says: Option<Box<str>>,
    refused: bool,
    /// Whether the place named the room, and it is not the whole of the place.
    placed: bool,
}

/// The room a thing would stand in, outlined over the window.
struct Outline {
    visual: b::Visual,
    geometry: b::CompositionRoundedRectangleGeometry,
    stroke: b::CompositionColorBrush,
    fill: b::CompositionColorBrush,
}

/// Words beside her hand.
struct Tag {
    popup: b::Popup,
    ground: b::Border,
    words: b::TextBlock,
    /// Where her pointer stands, kept for as long as the words follow it.
    _pointer: Option<b::CompositionPropertySet>,
}

impl Drop for Tag {
    fn drop(&mut self) {
        let _ = self.popup.SetIsOpen(false);
    }
}

/// Words on a small ground over everything else in the window, at a place of it: what a scene
/// says of a rectangle she pulls out, beside her hand. They are gone when this is let go.
pub(crate) struct Said(Tag);

impl Said {
    /// `words` at `at` of the window that `within` stands in.
    pub(crate) fn beside(within: &b::UIElement, at: (f64, f64), words: &str) -> Result<Self> {
        use crate::view::ThemeColor;
        let appearance = crate::windows::lower::appearance();
        let brush = |color: ThemeColor| -> Result<b::SolidColorBrush> {
            let brush = b::SolidColorBrush::new()?;
            let of = crate::windows::composed::colour::theme(color, appearance);
            brush.SetColor(colour(of, 1.0))?;
            Ok(brush)
        };
        let written = b::TextBlock::new()?;
        written.SetFontSize(12.0)?;
        written.SetForeground(&brush(ThemeColor::OnAccent)?)?;
        let ground = b::Border::new()?;
        ground.SetChild(&written)?;
        ground.SetPadding(b::Thickness {
            Left: 8.0,
            Top: 3.0,
            Right: 8.0,
            Bottom: 4.0,
        })?;
        ground.SetBackground(&brush(ThemeColor::Accent)?)?;
        let element: b::UIElement = ground.cast()?;
        // Her pointer passes through them to what stands beneath.
        element.SetIsHitTestVisible(false)?;
        let popup = b::Popup::new()?;
        popup
            .cast::<b::UIElement>()?
            .SetXamlRoot(&within.XamlRoot()?)?;
        popup.SetChild(&element)?;
        b::ElementCompositionPreview::SetIsTranslationEnabled(&element, true)?;
        let said = Self(Tag {
            popup,
            ground,
            words: written,
            _pointer: None,
        });
        said.say(at, words)?;
        said.0.popup.SetIsOpen(true)?;
        Ok(said)
    }

    /// Other words, at another place of the window.
    pub(crate) fn say(&self, place: (f64, f64), words: &str) -> Result<()> {
        self.0.words.SetText(&text(words))?;
        self.0
            .ground
            .cast::<b::UIElement>()?
            .SetTranslation(at((place.0 + 16.0, place.1 + 18.0)))
    }
}

/// What is drawn of a place's answer while she carries.
#[derive(Default)]
struct Answered {
    outline: Option<Outline>,
    tag: Option<Tag>,
    shown: Option<Shown>,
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
    /// How far from her pointer the words beside her hand begin, to the right and down: at
    /// the left edge of the thing she holds, just beneath it, clear of it wherever she took
    /// hold.
    beside: (f64, f64),
    /// Whether the compositor moves the picture by itself.
    follows: bool,
    /// Where her pointer stands, as Windows gives it to its compositor: kept for as long as
    /// the picture follows it, since Windows gives it no further once it is let go of.
    pointer: RefCell<Option<b::CompositionPropertySet>>,
    /// Whether the picture is on its way to where it lands, and is taken away when it comes.
    landing: std::cell::Cell<bool>,
    /// What the place under her hand answers, as it is drawn.
    answered: RefCell<Answered>,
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
        let picture: b::Visual = sprite.cast()?;
        picture.SetSize(size)?;
        // What is in her hand is solid: a ground that lets the page through, as a card's does,
        // would let whatever she carries it over show through its words. So the picture
        // stands on the window's own ground, which also casts its shadow.
        let page = crate::windows::composed::colour::theme(
            crate::view::ThemeColor::Ground,
            crate::windows::lower::appearance(),
        );
        let backing = c.CreateSpriteVisual()?;
        backing.SetBrush(&c.CreateColorBrushWithColor(colour(page, 1.0))?)?;
        let shadow = c.CreateDropShadow()?;
        shadow.SetBlurRadius(0.0)?;
        shadow.SetOpacity(0.0)?;
        shadow.SetColor(b::Color {
            A: 255,
            R: 0,
            G: 0,
            B: 0,
        })?;
        backing.SetShadow(&shadow)?;
        let backing: b::Visual = backing.cast()?;
        backing.SetSize(size)?;
        let whole = c.CreateContainerVisual()?;
        whole.Children()?.InsertAtTop(&backing)?;
        whole.Children()?.InsertAtTop(&picture)?;
        let ghost: b::Visual = whole.cast()?;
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
            beside: (
                -grip.0,
                f64::from(size.Y) * f64::from(LIFTED) - grip.1 + BENEATH,
            ),
            follows,
            pointer: RefCell::new(None),
            landing: std::cell::Cell::new(false),
            answered: RefCell::new(Answered::default()),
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
    /// it by itself, the picture is placed there, and the words beside her hand with it.
    pub(crate) fn moved(&self, pointer: (f64, f64)) {
        if !self.follows {
            let _ = self
                .ghost
                .SetOffset(at((pointer.0 - self.grip.0, pointer.1 - self.grip.1)));
            if let Some(tag) = &self.answered.borrow().tag {
                let _ = tag.ground.cast::<b::UIElement>().and_then(|ground| {
                    ground
                        .SetTranslation(at((pointer.0 + self.beside.0, pointer.1 + self.beside.1)))
                });
            }
        }
    }

    /// What the place under her hand answers of the thing, with her pointer at `pointer` in
    /// the window: the room it would stand in is outlined, and what the place says stands
    /// beside her hand. With no answer, neither is drawn.
    pub(crate) fn answer(
        &self,
        over: Option<&crate::windows::accepting::Over>,
        pointer: (f64, f64),
    ) {
        let wanted = over.map(|over| Shown {
            room: over.room,
            says: over.says.clone(),
            refused: over.refused,
            placed: over.placed,
        });
        if self.answered.borrow().shown == wanted {
            return;
        }
        if let Err(refused) = self.show(wanted.as_ref(), pointer) {
            crate::windows::told::refused("what a place answers of a thing carried", &refused);
        }
        self.answered.borrow_mut().shown = wanted;
    }

    fn show(&self, wanted: Option<&Shown>, pointer: (f64, f64)) -> Result<()> {
        let mut answered = self.answered.borrow_mut();
        // A place that only says the thing cannot stand here, and names no room, is not
        // outlined: the words say it, and the whole place in the colour of what is wrong
        // would shout it.
        let outlined = wanted.filter(|wanted| !wanted.refused || wanted.placed);
        match outlined {
            Some(wanted) => self.outline(&mut answered, wanted)?,
            None => {
                if let Some(outline) = answered.outline.take() {
                    let _ = self
                        .layer
                        .Children()
                        .and_then(|children| children.Remove(&outline.visual));
                }
            }
        }
        let says = wanted.and_then(|wanted| {
            let says = wanted.says.as_deref().filter(|says| !says.is_empty())?;
            Some((says, wanted.refused))
        });
        if let Some((says, refused)) = says {
            return self.say(&mut answered, says, refused, pointer);
        }
        answered.tag = None;
        Ok(())
    }

    /// Outlines the room `wanted` names: where one is outlined already, the outline goes from
    /// that place to this.
    fn outline(&self, answered: &mut Answered, wanted: &Shown) -> Result<()> {
        use crate::view::ThemeColor;
        let c = &self.compositor;
        let hue = crate::windows::composed::colour::theme(
            if wanted.refused {
                ThemeColor::Critical
            } else {
                ThemeColor::Accent
            },
            crate::windows::lower::appearance(),
        );
        let filled = if wanted.refused { 0.0 } else { 0.1 };
        let (left, top, wide, high) = wanted.room;
        let size = b::Vector2 {
            X: float(wide.max(2.0)),
            Y: float(high.max(2.0)),
        };
        let inner = b::Vector2 {
            X: float((wide - 2.0).max(0.0)),
            Y: float((high - 2.0).max(0.0)),
        };
        if let Some(outline) = &answered.outline {
            if crate::windows::motion::shown() {
                moving::vector3(c, &outline.visual.cast()?, "Offset", at((left, top)), SNAPS)?;
                moving::vector2(c, &outline.visual.cast()?, "Size", size, SNAPS)?;
                moving::vector2(c, &outline.geometry.cast()?, "Size", inner, SNAPS)?;
            } else {
                outline.visual.SetOffset(at((left, top)))?;
                outline.visual.SetSize(size)?;
                outline.geometry.SetSize(inner)?;
            }
            outline.stroke.SetColor(colour(hue, 1.0))?;
            return outline.fill.SetColor(colour(hue, filled));
        }
        let geometry = c.CreateRoundedRectangleGeometry()?;
        geometry.SetSize(inner)?;
        geometry.SetOffset(b::Vector2 { X: 1.0, Y: 1.0 })?;
        let round = if crate::windows::lower::plain() {
            0.0
        } else {
            3.0
        };
        geometry.SetCornerRadius(b::Vector2 { X: round, Y: round })?;
        let stroke = c.CreateColorBrushWithColor(colour(hue, 1.0))?;
        let fill = c.CreateColorBrushWithColor(colour(hue, filled))?;
        let shape = c.CreateSpriteShapeWithGeometry(&geometry)?;
        shape.SetStrokeBrush(&stroke)?;
        shape.SetStrokeThickness(2.0)?;
        shape.SetFillBrush(&fill)?;
        let drawn = c.CreateShapeVisual()?;
        drawn.Shapes()?.Append(&shape)?;
        let visual: b::Visual = drawn.cast()?;
        visual.SetOffset(at((left, top)))?;
        visual.SetSize(size)?;
        // Beneath the picture in her hand.
        self.layer.Children()?.InsertAtBottom(&visual)?;
        answered.outline = Some(Outline {
            visual,
            geometry,
            stroke,
            fill,
        });
        Ok(())
    }

    /// Says `says` beside her hand: what letting go would mean, or, where the place `refused`
    /// the thing, why it cannot stand here.
    fn say(
        &self,
        answered: &mut Answered,
        says: &str,
        refused: bool,
        pointer: (f64, f64),
    ) -> Result<()> {
        use crate::view::ThemeColor;
        let appearance = crate::windows::lower::appearance();
        // What cannot be is told by a sign before the words, and not by its colour alone.
        let written = if refused {
            format!("\u{2715}  {says}")
        } else {
            says.to_owned()
        };
        let brush = |color: ThemeColor| -> Result<b::SolidColorBrush> {
            let brush = b::SolidColorBrush::new()?;
            let of = crate::windows::composed::colour::theme(color, appearance);
            brush.SetColor(colour(of, 1.0))?;
            Ok(brush)
        };
        let (ground, edge, ink) = if refused {
            (ThemeColor::Card, ThemeColor::Critical, ThemeColor::Text)
        } else {
            (ThemeColor::Accent, ThemeColor::Accent, ThemeColor::OnAccent)
        };
        if answered.tag.is_none() {
            answered.tag = Some(self.tag(pointer)?);
        }
        if let Some(tag) = &answered.tag {
            tag.words.SetText(&text(&written))?;
            tag.words.SetForeground(&brush(ink)?)?;
            tag.ground.SetBackground(&brush(ground)?)?;
            tag.ground.SetBorderBrush(&brush(edge)?)?;
        }
        Ok(())
    }

    /// Words on a small ground over everything else in the window, which follow her pointer.
    fn tag(&self, pointer: (f64, f64)) -> Result<Tag> {
        let words = b::TextBlock::new()?;
        words.SetFontSize(12.0)?;
        let ground = b::Border::new()?;
        ground.SetChild(&words)?;
        ground.SetPadding(b::Thickness {
            Left: 8.0,
            Top: 3.0,
            Right: 8.0,
            Bottom: 4.0,
        })?;
        ground.SetBorderThickness(b::Thickness {
            Left: 1.0,
            Top: 1.0,
            Right: 1.0,
            Bottom: 1.0,
        })?;
        let round = if crate::windows::lower::plain() {
            0.0
        } else {
            3.0
        };
        ground.SetCornerRadius(b::CornerRadius {
            TopLeft: round,
            TopRight: round,
            BottomRight: round,
            BottomLeft: round,
        })?;
        let element: b::UIElement = ground.cast()?;
        // Her pointer passes through them to what stands beneath.
        element.SetIsHitTestVisible(false)?;
        let popup = b::Popup::new()?;
        popup
            .cast::<b::UIElement>()?
            .SetXamlRoot(&self.element.XamlRoot()?)?;
        popup.SetChild(&element)?;
        b::ElementCompositionPreview::SetIsTranslationEnabled(&element, true)?;
        element.SetTranslation(at((pointer.0 + self.beside.0, pointer.1 + self.beside.1)))?;
        let mut followed = None;
        if self.follows {
            let pointer = b::ElementCompositionPreview::GetPointerPositionPropertySet(&self.root)?;
            let follows = self
                .compositor
                .CreateExpressionAnimationWithExpression(&text(&format!(
                    "Vector3(p.Position.X + ({:.2}), p.Position.Y + ({:.2}), 0)",
                    self.beside.0, self.beside.1
                )))?;
            let animation: b::CompositionAnimation = follows.cast()?;
            animation.SetReferenceParameter(&text("p"), &pointer)?;
            animation.SetTarget(&text("Translation"))?;
            element.StartAnimation(&follows.cast::<b::ICompositionAnimationBase>()?)?;
            followed = Some(pointer);
        }
        popup.SetIsOpen(true)?;
        Ok(Tag {
            popup,
            ground,
            words,
            _pointer: followed,
        })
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
        // What the place answered is no longer asked.
        let _ = self.show(None, pointer);
        self.answered.borrow_mut().shown = None;
        let object: b::CompositionObject = self.ghost.cast()?;
        // It stands where her hand left it, whatever the compositor last reckoned.
        object.StopAnimation(&text("Offset"))?;
        self.ghost
            .SetOffset(at((pointer.0 - self.grip.0, pointer.1 - self.grip.1)))?;
        // Where it goes back to is where layout has the view now. Where something took it,
        // where it will stand is the next drawing's to say: the picture goes out where her
        // hand left it, and the view is seen at once wherever it now stands.
        let back = match fate {
            // A thing of a scene goes back to where the scene draws it.
            Fate::Back => self
                .element
                .ActualSize()
                .ok()
                .and_then(|size| {
                    super::stage::on_glass(&self.element, (f64::from(size.X), f64::from(size.Y)))
                })
                .map(|(left, top, _, _)| (left, top))
                .or_else(|| {
                    self.element
                        .TransformToVisual(&self.root)
                        .and_then(|to_root| to_root.TransformPoint(b::Point { X: 0.0, Y: 0.0 }))
                        .ok()
                        .map(|corner| (f64::from(corner.X), f64::from(corner.Y)))
                }),
            // The place said where it will stand: it travels into that place.
            Fate::Lands(corner) => Some(corner),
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
        let _ = self.show(None, (0.0, 0.0));
        let _ = self
            .layer
            .Children()
            .and_then(|children| children.Remove(&self.ghost));
        let _ = self.element.SetOpacity(1.0);
    }
}
