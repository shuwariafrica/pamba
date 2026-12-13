//! A picture's pixels shown by XAML, and the larger view of one: Windows' own zoom of the view that
//! holds it, a drag of the mouse that moves it, a press outside the picture, and the picture's menu.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use pamba::Picture;
use windows_core::{EventRevoker, HSTRING, IUnknown, Interface as _, Weak};
use windows_reactor::Callback;

use super::agile::boxed;
use super::bindings::{
    AutomationProperties, BitmapAlphaMode, BitmapPixelFormat, CryptographicBuffer,
    DependencyObject, MenuFlyout, MenuFlyoutItem, MenuFlyoutItemBase, Point, PointerDeviceType,
    PointerEventHandler, PointerRoutedEventArgs, RoutedEventArgs, ScrollView, ScrollingZoomMode,
    SoftwareBitmap, SoftwareBitmapSource, UIElement,
};
use super::{tagged, when_reached};

/// An image source XAML shows `picture` through: a bitmap copied from its pixels, already in the
/// form Windows draws, so that no decoder of Windows reads the picture's bytes.
pub(crate) fn source(picture: &Picture) -> windows_core::Result<IUnknown> {
    let side = |pixels: u32| i32::try_from(pixels).unwrap_or(i32::MAX);
    let buffer = CryptographicBuffer::CreateFromByteArray(picture.pixels())?;
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        side(picture.width()),
        side(picture.height()),
        BitmapAlphaMode::Premultiplied,
    )?;
    let source = SoftwareBitmapSource::new()?;
    // The bitmap is set as the source first stands; nothing waits on it.
    let _setting = source.SetBitmapAsync(&bitmap)?;
    source.cast()
}

/// A step of the larger view's zoom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Zoom {
    /// A quarter larger, up to the picture's own size.
    In,
    /// A fifth smaller, down to its fit.
    Out,
    /// As it fits the view.
    Fit,
}

/// What the larger view's component is told of: the zoom as a share of the picture's own size,
/// once each change of it ends, and a press outside the picture.
pub(crate) struct Told {
    pub(crate) zoomed: Callback<u32>,
    pub(crate) outside: Callback<()>,
}

/// A larger view heard: its scroll view, what its picture is tagged, the picture's size at the
/// zoom of one, where a drag of the mouse last stood, and its hearings, which stop as it goes.
struct Heard {
    view: Weak<ScrollView>,
    picture: Rc<str>,
    size: (f64, f64),
    told: Told,
    dragged: Option<Point>,
    _completed: EventRevoker,
}

thread_local! {
    /// Each larger view heard, by its view's tag.
    static VIEWS: RefCell<HashMap<Rc<str>, Heard>> = RefCell::new(HashMap::new());
}

/// Hears the larger view tagged `tag`, whose picture, tagged `picture`, is `size` effective pixels
/// at its own size: its zoom runs from its fit to that size, and it opens fitted. Waits for the
/// window's root, and does nothing where the view is not drawn by then.
pub(crate) fn hear(tag: Rc<str>, picture: Rc<str>, size: (f64, f64), told: Told) {
    if super::root().is_none() {
        when_reached(move || hear(tag, picture, size, told));
        return;
    }
    let Some(view) = tagged(&tag).and_then(|view| view.cast::<ScrollView>().ok()) else {
        return;
    };
    let heard = tag.to_string();
    let Ok(completed) = view.ZoomCompleted(move |view, _| {
        if let Some(view) = view.as_ref() {
            zoomed(&heard, view);
        }
    }) else {
        return;
    };
    let pointer = |work: fn(&str, &PointerRoutedEventArgs)| {
        let heard = tag.to_string();
        boxed(PointerEventHandler::new(move |_, args| {
            if let Some(args) = args.as_ref() {
                work(&heard, args);
            }
            Ok(())
        }))
    };
    let (Ok(pressed), Ok(moved), Ok(released)) =
        (pointer(pressed), pointer(moved), pointer(released))
    else {
        return;
    };
    let element = view.cast::<UIElement>();
    let events = (
        UIElement::PointerPressedEvent(),
        UIElement::PointerMovedEvent(),
        UIElement::PointerReleasedEvent(),
    );
    if let (Ok(element), (Ok(down), Ok(across), Ok(up))) = (element, events) {
        // Heard whether or not the view took the pointer for itself.
        let _ = element.AddHandler(&down, &pressed, true);
        let _ = element.AddHandler(&across, &moved, true);
        let _ = element.AddHandler(&up, &released, true);
    }
    let Ok(weak) = view.downgrade() else {
        return;
    };
    let _ = view.SetZoomMode(ScrollingZoomMode::Enabled);
    let _ = view.SetMaxZoomFactor(1.0);
    VIEWS.with_borrow_mut(|views| {
        views.insert(
            Rc::clone(&tag),
            Heard {
                view: weak,
                picture,
                size,
                told,
                dragged: None,
                _completed: completed,
            },
        );
    });
    zoom(&tag, Zoom::Fit);
}

/// Lets go of the larger view tagged `tag`.
pub(crate) fn forget(tag: &str) {
    VIEWS.with_borrow_mut(|views| views.remove(tag));
}

/// The zoom at which a picture of `size` fits a view of `viewport`, never above its own size.
fn fit((width, height): (f64, f64), (across, down): (f64, f64)) -> f32 {
    let fit = (across / width).min(down / height).min(1.0);
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a share between nought and one is far inside an `f32`'s range"
    )]
    if fit.is_finite() && fit > 0.0 {
        fit as f32
    } else {
        1.0
    }
}

/// Zooms the larger view tagged `tag` by `step`, about its middle.
pub(crate) fn zoom(tag: &str, step: Zoom) {
    let found = VIEWS.with_borrow(|views| {
        views
            .get(tag)
            .and_then(|heard| Some((heard.view.upgrade()?, heard.size)))
    });
    let Some((view, size)) = found else {
        return;
    };
    let viewport = (
        view.ViewportWidth().unwrap_or(0.0),
        view.ViewportHeight().unwrap_or(0.0),
    );
    let least = fit(size, viewport);
    let _ = view.SetMinZoomFactor(f64::from(least));
    let now = view.ZoomFactor().unwrap_or(least);
    let to = match step {
        Zoom::In => (now * 1.25).min(1.0),
        Zoom::Out => (now / 1.25).max(least),
        Zoom::Fit => least,
    };
    let _ = view.ZoomTo(to, None);
}

/// Tells the view's component the zoom a change of it ended at, as a share of the picture's own
/// size.
fn zoomed(tag: &str, view: &ScrollView) {
    let Ok(factor) = view.ZoomFactor() else {
        return;
    };
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a zoom between nought and one, as a hundredth, is a small whole number"
    )]
    let share = (f64::from(factor) * 100.0).round().max(0.0) as u32;
    let told = VIEWS.with_borrow(|views| views.get(tag).map(|heard| heard.told.zoomed.clone()));
    if let Some(told) = told {
        told.call(share);
    }
}

/// A press on the view: outside the picture it is told; with the mouse's main button on the
/// picture, a drag begins, and the view takes the pointer until it is let go.
fn pressed(tag: &str, args: &PointerRoutedEventArgs) {
    let on_picture = VIEWS.with_borrow(|views| {
        let heard = views.get(tag)?;
        let source = args
            .cast::<RoutedEventArgs>()
            .ok()?
            .OriginalSource()
            .ok()?
            .cast::<DependencyObject>()
            .ok()?;
        Some(AutomationProperties::GetAutomationId(&source).is_ok_and(|id| id == *heard.picture))
    });
    match on_picture {
        Some(false) => {
            let told =
                VIEWS.with_borrow(|views| views.get(tag).map(|heard| heard.told.outside.clone()));
            if let Some(told) = told {
                told.call(());
            }
        }
        Some(true) => {
            let mouse = args
                .Pointer()
                .and_then(|pointer| pointer.PointerDeviceType())
                .is_ok_and(|kind| kind == PointerDeviceType::Mouse);
            let main = args
                .GetCurrentPoint(None)
                .and_then(|point| point.Properties())
                .and_then(|properties| properties.IsLeftButtonPressed())
                .unwrap_or(false);
            let Ok(at) = args
                .GetCurrentPoint(None)
                .and_then(|point| point.Position())
            else {
                return;
            };
            if mouse && main {
                VIEWS.with_borrow_mut(|views| {
                    if let Some(heard) = views.get_mut(tag) {
                        heard.dragged = Some(at);
                        if let (Some(view), Ok(pointer)) = (heard.view.upgrade(), args.Pointer()) {
                            let _ = view
                                .cast::<UIElement>()
                                .and_then(|element| element.CapturePointer(&pointer));
                        }
                    }
                });
            }
        }
        None => {}
    }
}

/// The mouse moved while a drag stands: the view moves the other way by as much.
fn moved(tag: &str, args: &PointerRoutedEventArgs) {
    let Ok(at) = args
        .GetCurrentPoint(None)
        .and_then(|point| point.Position())
    else {
        return;
    };
    let view = VIEWS.with_borrow_mut(|views| {
        let heard = views.get_mut(tag)?;
        let from = heard.dragged.replace(at)?;
        Some((heard.view.upgrade()?, from))
    });
    if let Some((view, from)) = view {
        let _ = view.ScrollBy(f64::from(from.X - at.X), f64::from(from.Y - at.Y));
    }
}

/// The mouse let go: the drag ends.
fn released(tag: &str, args: &PointerRoutedEventArgs) {
    let view = VIEWS.with_borrow_mut(|views| {
        let heard = views.get_mut(tag)?;
        heard.dragged.take()?;
        heard.view.upgrade()
    });
    if let (Some(view), Ok(pointer)) = (view, args.Pointer()) {
        let _ = view
            .cast::<UIElement>()
            .and_then(|element| element.ReleasePointerCapture(&pointer));
    }
}

/// Gives the element tagged `tag` a menu of `items`, each its words and what its press tells.
/// Waits for the window's root, and does nothing where the element is not drawn by then.
/// A picture's menu: each item's words, and what choosing it tells.
pub(crate) type Acts = Rc<[(Rc<str>, Callback<()>)]>;

pub(crate) fn menu(tag: Rc<str>, items: Acts) {
    if super::root().is_none() {
        when_reached(move || menu(tag, items));
        return;
    }
    let Some(element) = tagged(&tag) else {
        return;
    };
    let made = || -> windows_core::Result<MenuFlyout> {
        let menu = MenuFlyout::new()?;
        let list = menu.Items()?;
        for (index, (words, _)) in items.iter().enumerate() {
            let item = MenuFlyoutItem::new()?;
            item.SetText(&HSTRING::from(&**words))?;
            let tag = tag.to_string();
            // The item lives as long as its menu, and the handler with it.
            std::mem::forget(item.Click(move |_, _| {
                chosen(&tag, index);
            })?);
            list.Append(&item.cast::<MenuFlyoutItemBase>()?)?;
        }
        Ok(menu)
    };
    if let Ok(menu) = made() {
        let _ = element.SetContextFlyout(&menu);
        MENUS.with_borrow_mut(|menus| menus.insert(tag, items));
    }
}

thread_local! {
    /// What each menu's items tell, by the tag of the element it is given to.
    static MENUS: RefCell<HashMap<Rc<str>, Acts>> =
        RefCell::new(HashMap::new());
}

/// The item at `index` of the menu of the element tagged `tag` was pressed.
fn chosen(tag: &str, index: usize) {
    let told = MENUS.with_borrow(|menus| {
        menus
            .get(tag)
            .and_then(|items| items.get(index).map(|(_, told)| told.clone()))
    });
    if let Some(told) = told {
        told.call(());
    }
}

/// Lets go of the menu given to the element tagged `tag`.
pub(crate) fn forget_menu(tag: &str) {
    MENUS.with_borrow_mut(|menus| menus.remove(tag));
}
