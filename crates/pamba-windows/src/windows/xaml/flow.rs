//! A flow's panel: WinUI's panel composed from Rust, whose measure asks each part its desired size
//! and decides the rows against the width the work offers, and whose arrange places them.
#![allow(
    unsafe_code,
    clippy::inline_always,
    reason = "the vtables and casts `implement` writes for the panel's overrides, which Windows calls"
)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use crate::logic::{Gaps, Measured, lay};
use windows_core::{IInspectable, IUnknownImpl as _, Interface as _, Result, implement};

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    dead_code,
    elided_lifetimes_in_paths,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    trivial_casts,
    unreachable_pub,
    unsafe_code,
    reason = "written by Microsoft's generator from XAML's own metadata: see `tools/bind`"
)]
#[rustfmt::skip]
pub(crate) mod bindings;

use bindings::{
    AutomationProperties, Border, Control, FrameworkElement, IFrameworkElementOverrides,
    IFrameworkElementOverrides_Impl, Panel, Rect, ScrollViewer, Size, Thickness, UIElement,
};

/// What a flow's drawing gives its panel: the gaps, and which of its parts stand alone.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Spacing {
    pub(crate) gaps: Gaps,
    pub(crate) alone: Rc<[bool]>,
}

thread_local! {
    /// Each panel that watches its scroller, by its tag, held weakly. The window's content alone is not searched for it: what
    /// stands in a card that hangs over the window is no part of that, and there a row of names stood on one line with
    /// the last of them cut.
    static PANELS: RefCell<HashMap<String, windows_core::Weak<UIElement>>> =
        RefCell::new(HashMap::new());
}

thread_local! {
    /// Each flow standing in the window, by the tag its panel carries as its automation id.
    static FLOWS: RefCell<HashMap<Rc<str>, Spacing>> = RefCell::new(HashMap::new());
}

/// The flow tagged `tag` is drawn with `spacing`: where that differs from what its panel last
/// laid by, the panel is measured again.
pub(crate) fn given(tag: &Rc<str>, spacing: Spacing) {
    let changed = FLOWS.with_borrow_mut(|flows| {
        if flows.get(tag) == Some(&spacing) {
            false
        } else {
            flows.insert(Rc::clone(tag), spacing);
            true
        }
    });
    if changed && let Some(panel) = super::tagged(tag) {
        let _ = panel
            .cast::<UIElement>()
            .and_then(|panel| panel.InvalidateMeasure());
    }
}

/// The flow tagged `tag` has gone with its drawing.
pub(crate) fn gone(tag: &str) {
    FLOWS.with_borrow_mut(|flows| {
        flows.remove(tag);
    });
    PANELS.with_borrow_mut(|panels| {
        panels.remove(tag);
    });
}

/// A panel for a flow, for the reactor to make each flow it draws as.
pub(crate) fn composed() -> Result<IInspectable> {
    Panel::compose(Flowing {
        places: Mutex::new(Vec::new()),
        watching: AtomicBool::new(false),
    })?
    .cast()
}

#[implement(IFrameworkElementOverrides, Compose = true)]
struct Flowing {
    /// Where measure placed each part, which arrange keeps: WinUI arranges a panel at no less than
    /// its desired width, which may pass the work's.
    places: Mutex<Vec<(f32, f32)>>,
    /// Whether the panel watches its scroller's width.
    watching: AtomicBool,
}

impl Flowing_Impl {
    fn panel(&self) -> Result<Panel> {
        self.to_object().cast()
    }
}

/// The spacing given the flow whose panel is `panel`; none where its drawing has given none yet.
fn spacing(panel: &Panel) -> Spacing {
    AutomationProperties::GetAutomationId(panel)
        .ok()
        .and_then(|tag| FLOWS.with_borrow(|flows| flows.get(tag.as_str()).cloned()))
        .unwrap_or_else(|| Spacing {
            gaps: Gaps {
                across: 0.0,
                down: 0.0,
            },
            alone: Rc::from([]),
        })
}

/// Across a thickness.
fn across(thickness: Thickness) -> f64 {
    thickness.left + thickness.right
}

/// The width the rows of `panel`, measured at `available`, hold. A scroller measures what it holds
/// at no bound across; inside one, it is the width of the scroller's view less each margin,
/// border and padding between the scroller and the panel, as the scroller was last laid out, and
/// the panel watches the scroller so that it lays again when that width changes. Before the
/// scroller has been laid out at all, every part stands on one row until it has.
fn work_width(this: &Flowing_Impl, panel: &Panel, available: f32) -> f32 {
    if available.is_finite() {
        return available;
    }
    let mut taken = 0.0_f64;
    let mut at = panel
        .cast::<FrameworkElement>()
        .and_then(|panel| panel.Parent());
    // A scroller stands within a few elements of what it holds; a bound keeps the walk short.
    for _ in 0..8 {
        let Ok(element) = at.clone() else {
            break;
        };
        if let Ok(scroller) = element.cast::<ScrollViewer>() {
            watch(this, panel, &scroller);
            let view = scroller.ViewportWidth().unwrap_or(0.0);
            if view <= 0.0 {
                break;
            }
            #[allow(
                clippy::cast_possible_truncation,
                reason = "a width on the screen is far inside an `f32`'s range"
            )]
            let left = (view - taken) as f32;
            return left.max(0.0);
        }
        let Ok(framed) = element.cast::<FrameworkElement>() else {
            break;
        };
        taken += framed.Margin().map_or(0.0, across)
            + element.cast::<Control>().map_or_else(
                |_| {
                    element.cast::<Border>().map_or(0.0, |border| {
                        border.Padding().map_or(0.0, across)
                            + border.BorderThickness().map_or(0.0, across)
                    })
                },
                |control| {
                    control.Padding().map_or(0.0, across)
                        + control.BorderThickness().map_or(0.0, across)
                },
            );
        at = framed.Parent();
    }
    f32::INFINITY
}

/// Has `panel` measured again whenever the width of `scroller` changes: its own measure, at no
/// bound, never changes with it. Done once for a panel; the handler finds the panel in
/// [`PANELS`], so the scroller keeps nothing of it alive.
fn watch(this: &Flowing_Impl, panel: &Panel, scroller: &ScrollViewer) {
    let Ok(tag) = AutomationProperties::GetAutomationId(panel) else {
        return;
    };
    if tag.is_empty() || this.watching.swap(true, Ordering::Relaxed) {
        return;
    }
    if let Ok(scroller) = scroller.cast::<super::bindings::UIElement>() {
        super::onward::hands_on(&scroller);
    }
    if let Ok(held) = panel
        .cast::<UIElement>()
        .and_then(|panel| panel.downgrade())
    {
        PANELS.with_borrow_mut(|panels| panels.insert(tag.to_string(), held));
    }
    let watched = scroller.cast::<FrameworkElement>().and_then(|scroller| {
        scroller.SizeChanged(move |_, changed| {
            let widened = changed.as_ref().is_some_and(|changed| {
                let (was, now) = (changed.PreviousSize(), changed.NewSize());
                !matches!((was, now), (Ok(was), Ok(now)) if (was.width - now.width).abs() < 0.5)
            });
            if !widened {
                return;
            }
            let panel = PANELS.with_borrow(|panels| panels.get(tag.as_str())?.upgrade());
            if let Some(panel) = panel {
                let _ = panel.InvalidateMeasure();
            }
        })
    });
    // The handler lives as long as the scroller, and the panel stands inside it.
    if let Ok(revoker) = watched {
        super::kept(revoker);
    }
}

impl IFrameworkElementOverrides_Impl for Flowing_Impl {
    fn MeasureOverride(&self, available: &Size) -> Result<Size> {
        let panel = self.panel()?;
        let spacing = spacing(&panel);
        let children = panel.Children()?;
        let mut parts = Vec::new();
        for index in 0..children.Size()? {
            let child = children.GetAt(index)?;
            child.Measure(Size {
                width: f32::INFINITY,
                height: f32::INFINITY,
            })?;
            let size = child.DesiredSize()?;
            let part = Measured::new(size.width, size.height);
            let alone = usize::try_from(index)
                .ok()
                .and_then(|index| spacing.alone.get(index).copied())
                .unwrap_or(false);
            parts.push(if alone { part.alone() } else { part });
        }
        let laid = lay(
            &parts,
            work_width(self, &panel, available.width),
            spacing.gaps,
        );
        *self.places.lock().unwrap_or_else(PoisonError::into_inner) = laid.places;
        Ok(Size {
            width: laid.width,
            height: laid.height,
        })
    }

    fn ArrangeOverride(&self, room: &Size) -> Result<Size> {
        let panel = self.panel()?;
        let children = panel.Children()?;
        let places = self.places.lock().unwrap_or_else(PoisonError::into_inner);
        for (index, &(x, y)) in (0..children.Size()?).zip(places.iter()) {
            let child = children.GetAt(index)?;
            let size = child.DesiredSize()?;
            child.Arrange(Rect {
                x,
                y,
                width: size.width,
                height: size.height,
            })?;
        }
        Ok(*room)
    }

    fn OnApplyTemplate(&self) -> Result<()> {
        Ok(())
    }

    // A panel has no visual states to go to.
    fn GoToElementStateCore(
        &self,
        _state: &windows_core::HSTRING,
        _transitions: bool,
    ) -> Result<bool> {
        Ok(false)
    }
}
