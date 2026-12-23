//! A thing she carries by hand from where it is drawn, and the places that take it.

use std::any::Any;
use std::cell::Cell;
use std::fmt;
use std::rc::Rc;

use windows_reactor::{
    Border, Callback, Canvas, Component, ComponentContext, CornerRadius, Grid, IntoPayloadCallback,
    IntoUnitCallback, PointerEventInfo, ThemeBrush, Thickness, View, ViewContext,
};

use crate::windows::Copied;
use crate::windows::xaml;

/// The start of the tag every element [`carrying`] gives holds, unlike anything a program would
/// write.
pub(crate) const CARRIES: &str = "pamba.carries.";
/// The start of the tag every place [`taking`] gives holds.
pub(crate) const TAKES: &str = "pamba.takes.";

/// How strongly the ground of the outline stands over what is beneath it.
const GROUND: f64 = 0.12;

/// A point of a place, in effective pixels from its top left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    /// From its left edge.
    pub x: f64,
    /// From its top edge.
    pub y: f64,
}

/// A rectangle of a place, in effective pixels from the place's top left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    /// Its left edge, from the place's.
    pub x: f64,
    /// Its top edge, from the place's.
    pub y: f64,
    /// How wide it is.
    pub width: f64,
    /// How high it is.
    pub height: f64,
}

/// A carried thing over a place that may take it.
#[derive(Debug)]
pub struct Over<'a, T> {
    /// What she carries, as [`carrying`] was given it.
    pub thing: &'a T,
    /// Where her pointer is.
    pub at: Spot,
    /// Where the thing's own drawing would stand, held as she took hold of it.
    pub stands: Area,
    /// How wide and how high the place is.
    pub size: (f64, f64),
}

/// What a place answers to a thing carried over it: what letting go there does, with the words
/// shown beside her hand and the outline of where the thing would stand.
#[derive(Clone, Debug, PartialEq)]
pub struct Landing<M> {
    caption: String,
    outline: Option<Area>,
    does: Option<M>,
}

impl<M> Landing<M> {
    /// Letting go here tells `does`, and `caption` says so beside her hand.
    pub fn new(does: M, caption: impl Into<String>) -> Self {
        Self {
            caption: caption.into(),
            outline: None,
            does: Some(does),
        }
    }

    /// Letting go here does nothing, and `caption` says why, beside Windows' own sign that it
    /// cannot be let go.
    pub fn refused(caption: impl Into<String>) -> Self {
        Self {
            caption: caption.into(),
            outline: None,
            does: None,
        }
    }

    /// Outlines `area` of the place while she is over it.
    #[must_use]
    pub fn outline(mut self, area: Area) -> Self {
        self.outline = Some(area);
        self
    }
}

/// A thing held whatever its type, told from another by what it is.
trait Thing: Any {
    fn same(&self, other: &dyn Thing) -> bool;
    fn any(&self) -> &dyn Any;
}

impl<T: PartialEq + 'static> Thing for T {
    fn same(&self, other: &dyn Thing) -> bool {
        other.any().downcast_ref::<T>() == Some(self)
    }

    fn any(&self) -> &dyn Any {
        self
    }
}

/// `child`, which she carries by pressing it and drawing it past Windows' drag distance, or with a
/// finger by Windows' press and hold. A press let go before then falls on `child` as it would
/// have. [`taking`] places of the same window whose `T` is this one's are told of `thing` while she
/// carries it over them.
///
/// Text inside it cannot be selected: a press there carries. In a tab's header, or a row of a list
/// she puts in order, it goes with the tab or the row, which its list still puts in a new place
/// among the others. Another program is given nothing unless [`copied`](Carrying::copied) says
/// what.
///
/// ```no_run
/// use pamba_windows::old::ui::{Area, Border, Landing, Over, TextBlock, View, carrying, taking};
/// use windows_reactor::Callback;
///
/// // In the drawing: a visit she can carry, and a day whose hours are 80 high that takes it.
/// fn visit(id: u32) -> View {
///     carrying(TextBlock::new().text("Amina Said"), id).into()
/// }
///
/// fn day(content: View, moved: Callback<(u32, f64)>) -> View {
///     let over = |over: &Over<'_, u32>| {
///         let hour = (over.stands.y / 80.0).round();
///         let stands = Area { y: hour * 80.0, ..over.stands };
///         Some(Landing::new((*over.thing, hour), format!("Move to {hour}:00")).outline(stands))
///     };
///     taking(content, over, moved).into()
/// }
/// ```
pub fn carrying<T: PartialEq + 'static>(child: impl Into<View>, thing: T) -> Carrying {
    Carrying {
        child: child.into(),
        given: Given {
            thing: Rc::new(thing),
            held: true,
            copied: None,
            began: None,
            ended: None,
        },
    }
}

/// What [`carrying`] gives: an element she can carry.
#[derive(Clone, Debug, PartialEq)]
pub struct Carrying {
    child: View,
    given: Given,
}

/// What an element she can carry holds.
#[derive(Clone)]
pub(crate) struct Given {
    thing: Rc<dyn Thing>,
    /// Whether she can carry it now.
    held: bool,
    copied: Option<Copied>,
    began: Option<Callback<()>>,
    ended: Option<Callback<bool>>,
}

impl PartialEq for Given {
    fn eq(&self, other: &Self) -> bool {
        self.thing.same(&*other.thing)
            && self.held == other.held
            && self.copied == other.copied
            && self.began == other.began
            && self.ended == other.ended
    }
}

impl fmt::Debug for Given {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Given")
            .field("held", &self.held)
            .field("copied", &self.copied)
            .field("began", &self.began)
            .field("ended", &self.ended)
            .finish_non_exhaustive()
    }
}

impl Given {
    pub(crate) fn thing(&self) -> &dyn Any {
        self.thing.any()
    }

    pub(crate) const fn held(&self) -> bool {
        self.held
    }

    /// What another program is given: the copy, unless it is protected.
    pub(crate) fn out(&self) -> Option<&Copied> {
        self.copied.as_ref().filter(|copied| !copied.is_protected())
    }

    pub(crate) fn began(&self) -> Option<&Callback<()>> {
        self.began.as_ref()
    }

    pub(crate) fn ended(&self) -> Option<&Callback<bool>> {
        self.ended.as_ref()
    }
}

impl Carrying {
    /// Where `false`, a press drawn away carries nothing, as while no place takes it: the element
    /// stays as it is drawn.
    #[must_use]
    pub const fn can_carry(mut self, can: bool) -> Self {
        self.given.held = can;
        self
    }

    /// Let go over another program, gives it `copied`'s words, and its rows as a table. A
    /// protected copy is not given.
    #[must_use]
    pub fn copied(mut self, copied: Copied) -> Self {
        self.given.copied = Some(copied);
        self
    }

    /// Tells `began` as she begins to carry it.
    #[must_use]
    pub fn on_began(mut self, began: impl IntoUnitCallback) -> Self {
        self.given.began = Some(began.into_unit_callback());
        self
    }

    /// Tells `ended` once she lets go or gives up, by Escape too, and whether a place, its own list
    /// or another program took what she carried.
    #[must_use]
    pub fn on_ended(mut self, ended: impl IntoPayloadCallback<bool>) -> Self {
        self.given.ended = Some(ended.into_payload_callback());
        self
    }
}

impl From<Carrying> for View {
    fn from(carrying: Carrying) -> Self {
        View::component::<Carried>(carrying)
    }
}

thread_local! {
    static NUMBERED: Cell<u64> = const { Cell::new(0) };
}

fn numbered() -> u64 {
    let number = NUMBERED.get();
    NUMBERED.set(number.wrapping_add(1));
    number
}

/// The element she can carry, as drawn: a border the layer finds by its own tag as she presses it.
struct Carried {
    tag: Rc<str>,
}

impl Drop for Carried {
    fn drop(&mut self) {
        xaml::carry::uncarried(&self.tag);
    }
}

impl Component for Carried {
    type Input = Carrying;
    type Message = ();

    fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        Self {
            tag: Rc::from(format!("{CARRIES}{}", numbered())),
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let (tag, given) = (Rc::clone(&self.tag), input.given.clone());
        context.use_effect(
            "pamba-windows: a thing to carry",
            input.given.clone(),
            move || {
                xaml::carry::carried(tag, given);
                None
            },
        );
        // Heard so that text inside it is not selected by the press that carries it.
        Border::new()
            .automation_id(&*self.tag)
            .on_pointer_pressed(|_: PointerEventInfo| {})
            .content(input.child.clone())
            .into()
    }
}

/// What a place answers, whatever its types: what is shown, and what letting go does.
pub(crate) struct Answer {
    pub(crate) caption: String,
    pub(crate) outline: Option<Area>,
    pub(crate) does: Option<Box<dyn FnOnce()>>,
}

/// Asks a place of a thing at a spot of it, standing at an area of it, the place being of a size.
type Asked = dyn Fn(&dyn Any, Spot, Area, (f64, f64)) -> Option<Answer>;

/// `child`, a place that takes the things [`carrying`] gave a `T`. At each move of one over it
/// `over` is asked, and answers what letting go there would do; `None` leaves the thing to a place
/// around this one. The answer's caption stands beside her hand and its outline over `child`, in
/// the frame of the move, with no drawing of the program's. As she lets go `over` is asked once
/// more, and `landed` is told what it says letting go does.
///
/// `over` is asked many times a second, so it reads what the drawing holds and does no work of its
/// own. A place takes a thing only where `child` takes the pointer: an element with no background
/// takes it over its content alone. Held near the edge of an area that scrolls, the thing scrolls
/// it.
pub fn taking<T: 'static, M: 'static>(
    child: impl Into<View>,
    over: impl Fn(&Over<'_, T>) -> Option<Landing<M>> + 'static,
    landed: impl IntoPayloadCallback<M>,
) -> Taking {
    let landed = landed.into_payload_callback();
    let asked = move |thing: &dyn Any, at: Spot, stands: Area, size: (f64, f64)| {
        let thing = thing.downcast_ref::<T>()?;
        let landing = over(&Over {
            thing,
            at,
            stands,
            size,
        })?;
        let landed = landed.clone();
        let does = landing.does.map(|does| {
            let done: Box<dyn FnOnce()> = Box::new(move || landed.call(does));
            done
        });
        Some(Answer {
            caption: landing.caption,
            outline: landing.outline,
            does,
        })
    };
    Taking {
        child: child.into(),
        place: Place {
            asked: Rc::new(asked),
            rested: None,
        },
    }
}

/// What [`taking`] gives: a place that takes what she carries.
#[derive(Clone, Debug, PartialEq)]
pub struct Taking {
    child: View,
    place: Place,
}

/// What a place holds.
#[derive(Clone)]
pub(crate) struct Place {
    asked: Rc<Asked>,
    rested: Option<Callback<()>>,
}

impl PartialEq for Place {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.asked, &other.asked) && self.rested == other.rested
    }
}

impl fmt::Debug for Place {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Place")
            .field("rested", &self.rested)
            .finish_non_exhaustive()
    }
}

impl Place {
    pub(crate) fn ask(
        &self,
        thing: &dyn Any,
        at: Spot,
        stands: Area,
        size: (f64, f64),
    ) -> Option<Answer> {
        (self.asked)(thing, at, stands, size)
    }

    pub(crate) fn rested(&self) -> Option<&Callback<()>> {
        self.rested.as_ref()
    }
}

impl Taking {
    /// Tells `rested` once she has held a thing over the place for Windows' hover time, whether or
    /// not the place would take it, and once more each time she comes back to it: what the place
    /// opens onto can be shown while she goes on carrying.
    #[must_use]
    pub fn on_rested(mut self, rested: impl IntoUnitCallback) -> Self {
        self.place.rested = Some(rested.into_unit_callback());
        self
    }
}

impl From<Taking> for View {
    fn from(taking: Taking) -> Self {
        View::component::<Took>(taking)
    }
}

/// The place as drawn: a border the layer finds by its own tag, and over its content the outline,
/// which the layer alone moves and shows.
struct Took {
    tag: Rc<str>,
    outline: Rc<str>,
}

impl Drop for Took {
    fn drop(&mut self) {
        xaml::carry::untaken(&self.tag);
    }
}

impl Component for Took {
    type Input = Taking;
    type Message = ();

    fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let number = numbered();
        Self {
            tag: Rc::from(format!("{TAKES}{number}")),
            outline: Rc::from(format!("pamba.lands.{number}")),
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let (tag, outline) = (Rc::clone(&self.tag), Rc::clone(&self.outline));
        let place = input.place.clone();
        context.use_effect(
            "pamba-windows: a place that takes",
            input.place.clone(),
            move || {
                xaml::carry::taken(tag, outline, place);
                None
            },
        );
        // The accent as words take it, which under a contrast theme is the colour of words: the
        // accent as a ground is the window's own colour there.
        let outline = Border::new()
            .automation_id(&*self.outline)
            .is_hit_test_visible(false)
            .width(0.0)
            .height(0.0)
            .corner_radius(CornerRadius::uniform(4.0))
            .border_brush(ThemeBrush::AccentText)
            .border_thickness(Thickness::uniform(0.0))
            .content(
                Border::new()
                    .background(ThemeBrush::AccentText)
                    .opacity(GROUND),
            );
        Border::new()
            .automation_id(&*self.tag)
            // Within a canvas, which asks no room, so the outline never moves what it stands over.
            .content(Grid::new().children([
                input.child.clone(),
                Canvas::new()
                    .is_hit_test_visible(false)
                    .children([View::from(outline)])
                    .into(),
            ]))
            .into()
    }
}

/// How far a pointer pressed at `from` moves, along either axis, before it carries: past `least`,
/// in the same pixels.
pub(crate) fn drawn_away(from: Spot, to: Spot, least: (f64, f64)) -> bool {
    (to.x - from.x).abs() > least.0 || (to.y - from.y).abs() > least.1
}

/// How far from an edge of an area that scrolls a held thing scrolls it, in effective pixels.
const EDGE: f64 = 40.0;
/// The most one step scrolls, at the edge itself.
const STEP: f64 = 24.0;

/// How far one step scrolls an area `long`, with her pointer at `at` along it: back near its
/// start, on near its end, the faster the nearer. An area with no middle left between its two
/// edges does not scroll.
pub(crate) fn scrolled(at: f64, long: f64) -> f64 {
    if long < 3.0 * EDGE || at < 0.0 || at > long {
        0.0
    } else if at < EDGE {
        -STEP * (EDGE - at) / EDGE
    } else if at > long - EDGE {
        STEP * (at - (long - EDGE)) / EDGE
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_carries_only_once_it_is_drawn_past_windows_distance() {
        let from = Spot { x: 10.0, y: 10.0 };
        let least = (4.0, 4.0);
        assert!(!drawn_away(from, Spot { x: 14.0, y: 6.0 }, least));
        assert!(drawn_away(from, Spot { x: 5.5, y: 10.0 }, least));
        assert!(drawn_away(from, Spot { x: 10.0, y: 14.5 }, least));
    }

    #[test]
    fn a_thing_held_near_an_edge_scrolls_towards_it_and_faster_the_nearer() {
        assert!((scrolled(0.0, 600.0) + STEP).abs() < f64::EPSILON);
        assert!((scrolled(600.0, 600.0) - STEP).abs() < f64::EPSILON);
        assert!(scrolled(590.0, 600.0) > scrolled(570.0, 600.0));
        for still in [
            scrolled(300.0, 600.0),
            scrolled(-1.0, 600.0),
            scrolled(5.0, 100.0),
        ] {
            assert!(still.abs() < f64::EPSILON);
        }
    }

    #[test]
    fn a_place_is_asked_only_of_the_kind_of_thing_it_takes_and_lets_go_what_it_answered() {
        let told = Rc::new(Cell::new(None));
        let landed = Rc::clone(&told);
        let place = taking(
            Border::new(),
            |over: &Over<'_, u32>| Some(Landing::new(*over.thing + 1, "Add")),
            Callback::new(move |did: u32| landed.set(Some(did))),
        )
        .place;
        let ask =
            |thing: &dyn Any| place.ask(thing, Spot::default(), Area::default(), (100.0, 100.0));
        assert!(ask(&"a word").is_none());
        let does = ask(&7_u32).and_then(|answer| answer.does);
        assert_eq!(told.get(), None, "asked, nothing is done");
        if let Some(does) = does {
            does();
        }
        assert_eq!(told.get(), Some(8));
    }

    #[test]
    fn a_thing_that_cannot_be_carried_now_is_told_from_one_that_can() {
        let given = |can| carrying(Border::new(), 1).can_carry(can).given;
        assert!(carrying(Border::new(), 1).given.held());
        assert!(!given(false).held());
        assert_ne!(given(false), given(true));
    }

    #[test]
    fn a_protected_copy_is_not_given_to_another_program() {
        let given = |copied| carrying(Border::new(), 1).copied(copied).given;
        assert!(given(Copied::plain("Soap")).out().is_some());
        assert!(given(Copied::protected("0712 345 678")).out().is_none());
    }
}
