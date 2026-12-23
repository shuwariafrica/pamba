//! An element stood above what is beneath it: Windows draws its own shadow for it, deeper the
//! higher it stands, so what is in front is seen to be in front.
//!
//! Depth is for what a person holds or what has come forward over her work: a card she is filling
//! in, a thing she carries. It says one thing, so a program gives it one meaning and uses it for
//! nothing else. Windows draws the shadow itself, from its own light, in every colour mode; under a
//! contrast theme it draws none, and what is raised keeps its edge.

use std::cell::Cell;
use std::rc::Rc;

use windows_reactor::{Border, Component, ComponentContext, View, ViewContext};

/// How far a raised element stands above what is beneath it, in effective pixels. Windows' own
/// surfaces stand at these: a card at rest a little, a flyout or a dialog more.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Depth(f32);

impl Depth {
    /// A card that stands just above the page: something of hers that is in hand.
    pub const CARD: Self = Self(8.0);
    /// What has come forward over the work: a thing she carries, a part opened over the rest.
    pub const FORWARD: Self = Self(32.0);

    /// `above` effective pixels above what is beneath, held between nought and Windows' highest
    /// surface, a dialog's 128.
    #[must_use]
    pub fn above(above: f64) -> Self {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "held between nought and 128 before it is narrowed"
        )]
        Self(if above.is_finite() {
            above.clamp(0.0, 128.0) as f32
        } else {
            0.0
        })
    }
}

/// What a drawing gives a raised place.
#[derive(Clone, PartialEq)]
struct Given {
    depth: Depth,
    content: View,
}

/// `content` stood `depth` above what is beneath it, with Windows' own shadow beneath it. It
/// takes the room `content` takes and moves nothing: only how it is drawn changes. Give `content`
/// its own ground and edge, since a shadow is drawn for what has a face.
///
/// ```no_run
/// use pamba_windows::old::ui::{Border, Depth, TextBlock, ThemeBrush, View, raised};
///
/// // In the drawing: a card she is filling in, above the page it was opened from.
/// fn in_hand() -> View {
///     raised(
///         Depth::CARD,
///         Border::new()
///             .background(ThemeBrush::CardBackground)
///             .content(TextBlock::new().text("New request")),
///     )
/// }
/// ```
#[must_use]
pub fn raised(depth: Depth, content: impl Into<View>) -> View {
    View::component::<Raised>(Given {
        depth,
        content: content.into(),
    })
}

thread_local! {
    static RAISED: Cell<u64> = const { Cell::new(0) };
}

struct Raised {
    /// The tag the layer finds the place by, its own for its life.
    tag: Rc<str>,
}

impl Component for Raised {
    type Input = Given;
    type Message = ();

    fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let nth = RAISED.get();
        RAISED.set(nth.wrapping_add(1));
        Self {
            tag: Rc::from(format!("pamba-windows-raised-{nth}")),
        }
    }

    fn view(&self, given: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let (tag, depth) = (Rc::clone(&self.tag), given.depth);
        // Once the drawing stands: it may have put another element in the content's place.
        context.use_effect("pamba-windows: what is raised", given.clone(), move || {
            crate::windows::xaml::raise(&tag, depth.0);
            None
        });
        Border::new()
            .automation_id(&*self.tag)
            .content(given.content.clone())
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::Depth;

    #[test]
    fn a_depth_stands_between_nought_and_a_dialogs_whatever_is_asked() {
        assert_eq!(Depth::above(8.0), Depth::CARD);
        assert_eq!(Depth::above(-1.0), Depth(0.0));
        assert_eq!(Depth::above(500.0), Depth(128.0));
        assert_eq!(Depth::above(f64::NAN), Depth(0.0));
        assert_eq!(Depth::above(f64::INFINITY), Depth(0.0));
    }
}
