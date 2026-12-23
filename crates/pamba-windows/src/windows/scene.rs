//! A scene in depth as Windows draws it: each thing drawn by a matrix of its own, and the scene
//! turned by her hand.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows_core::{IInspectable, Interface as _, Result};
use windows_reactor::Setting;

use crate::logic::scene::{Matrix, dragged};
use crate::view::Camera;
use crate::windows::drawn::{Ui, bindings, element};

/// Windows' numbers of the arrow keys.
const LEFT: i32 = 37;
const UP: i32 = 38;
const RIGHT: i32 = 39;
const DOWN: i32 = 40;
/// How far one press of an arrow turns a scene, as the drag of so many effective pixels.
const ARROW: f64 = 12.5;

/// The matrix a thing of a scene is drawn by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spotted(pub(crate) Matrix);

/// A thing drawn by a matrix, drawn as layout put it when the setting goes.
pub(crate) struct Drawn(bindings::UIElement);

#[allow(
    clippy::cast_possible_truncation,
    reason = "Windows holds a matrix's numbers as floats"
)]
fn native(matrix: &Matrix) -> bindings::Matrix4x4 {
    let at = |row: usize, column: usize| {
        matrix
            .get(row)
            .and_then(|row| row.get(column))
            .copied()
            .filter(|number| number.is_finite())
            .unwrap_or(0.0) as f32
    };
    bindings::Matrix4x4 {
        M11: at(0, 0),
        M12: at(0, 1),
        M13: at(0, 2),
        M14: at(0, 3),
        M21: at(1, 0),
        M22: at(1, 1),
        M23: at(1, 2),
        M24: at(1, 3),
        M31: at(2, 0),
        M32: at(2, 1),
        M33: at(2, 2),
        M34: at(2, 3),
        M41: at(3, 0),
        M42: at(3, 1),
        M43: at(3, 2),
        M44: at(3, 3),
    }
}

impl Drop for Drawn {
    fn drop(&mut self) {
        let mut plain = [[0.0; 4]; 4];
        for (at, row) in plain.iter_mut().enumerate() {
            if let Some(one) = row.get_mut(at) {
                *one = 1.0;
            }
        }
        let _ = self.0.SetTransformMatrix(native(&plain));
    }
}

impl Setting for Spotted {
    type Held = Option<Drawn>;

    fn apply(&self, native_element: &IInspectable) -> Self::Held {
        let element = element(native_element)?;
        if let Err(refused) = element.SetTransformMatrix(native(&self.0)) {
            crate::windows::told::refused("where a thing of a scene is drawn", &refused);
        }
        Some(Drawn(element))
    }

    // Written over: the matrix that goes would be written back by its drop.
    fn change(&self, native_element: &IInspectable, held: Self::Held) -> Self::Held {
        if let Some(Drawn(element)) = &held {
            if let Err(refused) = element.SetTransformMatrix(native(&self.0)) {
                crate::windows::told::refused("where a thing of a scene is drawn", &refused);
            }
            return held;
        }
        self.apply(native_element)
    }
}

/// What takes the camera she made of a scene.
pub(crate) type Turns = Rc<dyn Fn(Camera)>;

/// What a scene's drawing asks of its ground: the camera it is seen from, and what is told the
/// camera she makes of it.
#[derive(Clone)]
pub(crate) struct Turning {
    pub(crate) camera: Camera,
    pub(crate) turned: Option<Turns>,
}

impl PartialEq for Turning {
    fn eq(&self, other: &Self) -> bool {
        self.camera == other.camera
            && match (&self.turned, &other.turned) {
                (Some(one), Some(other)) => Rc::ptr_eq(one, other),
                (None, None) => true,
                _ => false,
            }
    }
}

/// What a scene keeps with its ground.
pub(crate) struct Ground {
    asked: Rc<RefCell<Turning>>,
    _heard: Vec<windows_core::EventRevoker>,
}

/// A drag under way: the pointer that makes it, where it began, and the camera it began from.
#[derive(Clone, Copy)]
struct Drag {
    pointer: u32,
    from: (f64, f64),
    camera: Camera,
}

/// What each handler of a scene's ground holds.
type Heard = Ui<(
    bindings::UIElement,
    Rc<RefCell<Turning>>,
    Rc<Cell<Option<Drag>>>,
)>;

/// Has what is drawn past the ground's own edge cut there, whatever size the ground is given.
fn cut_at_its_edge(ground: &bindings::UIElement) -> Result<windows_core::EventRevoker> {
    ground
        .cast::<bindings::FrameworkElement>()?
        .SizeChanged(move |sender, changed| {
            let (Some(sender), Some(changed)) = (sender.as_ref(), changed.as_ref()) else {
                return;
            };
            let (Ok(ground), Ok(size)) = (sender.cast::<bindings::UIElement>(), changed.NewSize())
            else {
                return;
            };
            let _ = bindings::RectangleGeometry::new().and_then(|clip| {
                clip.SetRect(bindings::Rect {
                    X: 0.0,
                    Y: 0.0,
                    Width: size.Width,
                    Height: size.Height,
                })?;
                ground.SetClip(&clip)
            });
        })
}

fn hear(
    ground: &bindings::UIElement,
    asked: &Rc<RefCell<Turning>>,
) -> Result<Vec<windows_core::EventRevoker>> {
    let drag = Rc::new(Cell::new(None));
    let held = || -> Heard { Ui::new((ground.clone(), Rc::clone(asked), Rc::clone(&drag))) };
    let at = |ground: &bindings::UIElement, args: &bindings::PointerRoutedEventArgs| {
        let point = args.GetCurrentPoint(ground).ok()?;
        let position = point.Position().ok()?;
        let pointer = args.Pointer().ok()?.PointerId().ok()?;
        Some((pointer, (f64::from(position.X), f64::from(position.Y))))
    };
    let down = held();
    let pressed = ground.PointerPressed(move |_, args| {
        let (Some((ground, asked, drag)), Some(args)) = (down.get(), args.as_ref()) else {
            return;
        };
        let asked = asked.borrow();
        if asked.turned.is_none() {
            return;
        }
        let Some((pointer, from)) = at(ground, args) else {
            return;
        };
        if args
            .Pointer()
            .and_then(|pointer| ground.CapturePointer(&pointer))
            .unwrap_or(false)
        {
            drag.set(Some(Drag {
                pointer,
                from,
                camera: asked.camera,
            }));
            // The keyboard comes to what she took hold of, so that the arrows go on from it.
            let _ = ground.Focus(bindings::FocusState::Pointer);
            let _ = args.SetHandled(true);
        }
    })?;
    let moving = held();
    let moved = ground.PointerMoved(move |_, args| {
        let (Some((ground, asked, drag)), Some(args)) = (moving.get(), args.as_ref()) else {
            return;
        };
        let (Some(under), Some((pointer, now))) = (drag.get(), at(ground, args)) else {
            return;
        };
        if under.pointer != pointer {
            return;
        }
        let turned = asked.borrow().turned.clone();
        if let Some(turned) = turned {
            turned(dragged(
                under.camera,
                (now.0 - under.from.0, now.1 - under.from.1),
            ));
        }
    })?;
    let up = held();
    let released = ground.PointerReleased(move |_, args| {
        let (Some((ground, _, drag)), Some(args)) = (up.get(), args.as_ref()) else {
            return;
        };
        if drag.take().is_some()
            && let Ok(pointer) = args.Pointer()
        {
            let _ = ground.ReleasePointerCapture(&pointer);
        }
    })?;
    let lost = held();
    let let_go = ground.PointerCaptureLost(move |_, _| {
        if let Some((_, _, drag)) = lost.get() {
            drag.set(None);
        }
    })?;
    let keyed = held();
    let key = ground.KeyDown(move |_, key| {
        let (Some((_, asked, _)), Some(key)) = (keyed.get(), key.as_ref()) else {
            return;
        };
        let by = match key.Key().map(|key| key.0) {
            Ok(LEFT) => (ARROW, 0.0),
            Ok(RIGHT) => (-ARROW, 0.0),
            Ok(UP) => (0.0, ARROW),
            Ok(DOWN) => (0.0, -ARROW),
            _ => return,
        };
        let (camera, turned) = {
            let asked = asked.borrow();
            (asked.camera, asked.turned.clone())
        };
        if let Some(turned) = turned {
            let _ = key.SetHandled(true);
            turned(dragged(camera, by));
        }
    })?;
    let sized = cut_at_its_edge(ground)?;
    Ok(vec![pressed, moved, released, let_go, key, sized])
}

impl Setting for Turning {
    type Held = Option<Ground>;

    fn apply(&self, native_element: &IInspectable) -> Self::Held {
        let ground = element(native_element)?;
        let asked = Rc::new(RefCell::new(self.clone()));
        let readied = (|| -> Result<Vec<windows_core::EventRevoker>> {
            // A ground with nothing drawn on it takes no pointer.
            let clear = bindings::SolidColorBrush::new()?;
            clear.SetColor(bindings::Color {
                A: 0,
                R: 0,
                G: 0,
                B: 0,
            })?;
            native_element
                .cast::<bindings::Panel>()?
                .SetBackground(&clear)?;
            ground.SetIsTabStop(self.turned.is_some())?;
            ground.SetUseSystemFocusVisuals(true)?;
            hear(&ground, &asked)
        })();
        let heard = match readied {
            Ok(heard) => heard,
            Err(refused) => {
                crate::windows::told::refused("a scene's hearing of her hand", &refused);
                Vec::new()
            }
        };
        Some(Ground {
            asked,
            _heard: heard,
        })
    }

    // The ground goes on hearing her: only the camera and what is told are given anew.
    fn change(&self, native_element: &IInspectable, held: Self::Held) -> Self::Held {
        let Some(ground) = held else {
            return self.apply(native_element);
        };
        ground.asked.replace(self.clone());
        if let Some(element) = element(native_element) {
            let _ = element.SetIsTabStop(self.turned.is_some());
        }
        Some(ground)
    }
}
