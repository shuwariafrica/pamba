//! A scene's solids as a renderer of Pamba's own draws them: lit by the light the scene has,
//! each throwing its shade on the others, in a picture that Windows lays under everything the
//! window itself draws.
//!
//! **Why a renderer of its own.** Windows' scene renderer ([`super::composed::solids`]) lights
//! every body by one light that stands with her and that nothing changes, lays no shade from
//! one solid on another, and runs no program but its own. This one is Direct3D 11 in a swap
//! chain: what a chip of fifteen years ago and a processor alone both draw, by the drivers
//! every browser has hardened. A swap chain is always beneath what the window's compositor
//! draws and never seen through, which is what a place that fills its room wants: every flat
//! thing of the scene, every word and every press, stays the window's own and lies over it.
//!
//! **Nothing a program says names it.** A scene with a ground of its own is drawn so where
//! the computer gives a device; one with none, one under a contrast theme, and every scene
//! on a computer that gives none is drawn by Windows' scene renderer as before. What stands
//! where, what a press falls on and where a flat thing is placed are reckoned by the same
//! rules for both ([`crate::logic::scene`]), so a scene is one scene whichever draws it.
//!
//! **The drawing is not the window's thread's.** That thread says what stands and from where
//! it is seen; a thread of the renderer's own draws ([`drawer`]). A camera on its way is
//! reckoned there by the steps the compositor moves the flat things by.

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
    reason = "written by Microsoft's generator from Windows' own metadata: see `tools/bind`"
)]
#[rustfmt::skip]
pub(crate) mod bindings;

mod drawer;
mod interop;
mod programs;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel, sync_channel};
use std::time::Duration;

use windows_core::{HRESULT, IUnknown, Interface as _, Result};
use windows_reactor::Key;

pub(crate) use self::drawer::Sight;
use self::drawer::{Forms, Order, Trouble};
use super::composed::bindings as cb;
use super::composed::solids::{Around, Body, Lamp, Look, Shape, scale};
use crate::logic::gathered::{Stood, UNTURNED};
use crate::logic::lit::{self, Light, Patch, Takes};
use crate::logic::solid::{Mesh, Point, Ray};
use crate::view::scene::Form;

thread_local! {
    /// The thread that draws, as the window's thread reaches it: what it is asked through and
    /// what it tells of. Begun with the first lit scene, and gone with the window's thread.
    static DRAWER: RefCell<Option<(Sender<Order>, Receiver<Trouble>)>> = const { RefCell::new(None) };
    /// The number the next scene is known by.
    static NEXT: Cell<u64> = const { Cell::new(1) };
    /// Whether the computer refused a device: nothing is asked of it again.
    static REFUSED: Cell<bool> = const { Cell::new(false) };
}

/// Windows' own word for a failure it says no more of.
const E_FAIL: HRESULT = HRESULT(-2_147_467_259);

fn failed() -> windows_core::Error {
    windows_core::Error::from(E_FAIL)
}

/// What the window's thread asks the thread that draws through, which is begun here where it
/// has not been.
fn orders() -> Result<Sender<Order>> {
    DRAWER.with_borrow_mut(|held| {
        if let Some((orders, _)) = held {
            return Ok(orders.clone());
        }
        let (orders, asked) = channel();
        let (tells, trouble) = channel();
        std::thread::Builder::new()
            .name("pamba scene".to_owned())
            .spawn(move || drawer::run(&asked, &tells))
            .map_err(|_| failed())?;
        *held = Some((orders.clone(), trouble));
        Ok(orders)
    })
}

/// Tells the program whatever the thread that draws was refused since it was last asked.
fn tell() {
    let troubles: Vec<Trouble> = DRAWER.with_borrow(|held| {
        held.as_ref()
            .map(|(_, trouble)| trouble.try_iter().collect())
            .unwrap_or_default()
    });
    for trouble in troubles {
        let refused = windows_core::Error::new(HRESULT(trouble.code), trouble.message);
        crate::windows::told::refused(trouble.what, &refused);
    }
}

/// Whether a scene that lies about its solids as `around` says is drawn by this renderer: it
/// has a ground of its own to lie on, no contrast theme asks for a line drawing, and the
/// computer has not refused a device.
pub(crate) fn draws(around: &Around) -> bool {
    around.ground.is_some() && !around.contrast && !REFUSED.get()
}

/// How many of the screen's own points a room of `room` effective pixels is, where each
/// effective pixel is `scale` of them.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a room is some thousands of points across, and never less than none"
)]
fn pixels(room: (f64, f64), scale: f64) -> (u32, u32) {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let of = |length: f64| (length.max(0.0) * scale).round().clamp(0.0, 16_384.0) as u32;
    (of(room.0), of(room.1))
}

/// How many of the screen's own points an effective pixel is where `host` stands.
fn scale_of(host: &cb::UIElement) -> f64 {
    host.XamlRoot()
        .and_then(|root| root.RasterizationScale())
        .unwrap_or(1.0)
}

/// What Pamba's own renderer holds of a scene, on the window's thread.
pub(crate) struct Solids {
    scene: u64,
    orders: Sender<Order>,
    host: cb::UIElement,
    /// Kept so that the picture stands while the scene does.
    _visual: cb::Visual,
    pixels: (u32, u32),
    standing: Vec<Body>,
    lamps: Rc<[Lamp]>,
    around: Around,
    light: Light,
    forms: HashMap<Shape, Rc<Mesh>>,
    /// The thing her pointer stands on.
    mark: Option<Key>,
    /// The rectangle she is pulling out on the ground, and what it is drawn in.
    pulled: Option<(((f64, f64), (f64, f64)), [f64; 4])>,
}

impl Solids {
    /// Begins a scene on `host`, in a room `room` effective pixels wide and high: its picture
    /// is laid under whatever the window draws on `host` and after it.
    pub(crate) fn raise(
        compositor: &cb::Compositor,
        host: &cb::UIElement,
        room: (f64, f64),
    ) -> Result<Self> {
        let orders = orders()?;
        let scene = NEXT.get();
        NEXT.set(scene + 1);
        let pixels = pixels(room, scale_of(host));
        let (made, chain) = sync_channel(1);
        orders
            .send(Order::Raise {
                scene,
                pixels,
                made,
            })
            .map_err(|_| failed())?;
        let chain = match chain.recv() {
            Ok(Ok(chain)) => chain,
            Ok(Err(trouble)) => {
                // A computer that gives no device gives none at the next asking either.
                REFUSED.set(true);
                return Err(windows_core::Error::new(
                    HRESULT(trouble.code),
                    trouble.message,
                ));
            }
            Err(_) => return Err(failed()),
        };
        let visual = (|| -> Result<cb::Visual> {
            let door: interop::ICompositorSwapChainInterop = compositor.cast()?;
            let unknown: IUnknown = chain.0.cast()?;
            let mut surface = core::ptr::null_mut();
            #[allow(
                unsafe_code,
                reason = "the compositor is handed the swap chain it is to show and gives a surface for it"
            )]
            let surface: cb::ICompositionSurface = unsafe {
                door.CreateCompositionSurfaceForSwapChain(unknown.as_raw(), &raw mut surface)
                    .ok()?;
                if surface.is_null() {
                    return Err(failed());
                }
                cb::ICompositionSurface::from_raw(surface)
            };
            let brush = compositor.CreateSurfaceBrushWithSurface(&surface)?;
            brush.SetStretch(cb::CompositionStretch::Fill)?;
            let sprite = compositor.CreateSpriteVisual()?;
            sprite.SetBrush(&brush)?;
            let visual: cb::Visual = sprite.cast()?;
            // As large as the element it lies on, whatever size that is given.
            visual.SetRelativeSizeAdjustment(cb::Vector2 { X: 1.0, Y: 1.0 })?;
            cb::ElementCompositionPreview::SetElementChildVisual(host, &visual)?;
            Ok(visual)
        })();
        let visual = match visual {
            Ok(visual) => visual,
            Err(refused) => {
                let _ = orders.send(Order::Lower { scene });
                return Err(refused);
            }
        };
        Ok(Self {
            scene,
            orders,
            host: host.clone(),
            _visual: visual,
            pixels,
            standing: Vec::new(),
            lamps: Rc::from([]),
            around: Around {
                ground: None,
                shade: [0.0, 0.0, 0.0, 0.16],
                contrast: false,
                line: 0.0,
                mark: [1.0, 1.0, 1.0, 0.2],
                reach: 0.0,
                light: Light::default(),
            },
            light: Light::default(),
            forms: HashMap::new(),
            mark: None,
            pulled: None,
        })
    }

    fn ask(&self, order: Order) {
        // The thread that draws is gone only with the program.
        let _ = self.orders.send(order);
        tell();
    }

    /// The solids a drawing gives, with what lies about them.
    pub(crate) fn set(
        &mut self,
        given: &[Body],
        lamps: &Rc<[Lamp]>,
        around: Around,
    ) -> Option<Duration> {
        self.lamps = Rc::clone(lamps);
        self.around = around;
        self.light = around.light;
        self.standing = given.to_vec();
        let ground = around.ground.unwrap_or([0.0, 0.0, 0.0, 1.0]);
        let [red, green, blue, _] = ground;
        self.ask(Order::Light {
            scene: self.scene,
            light: self.light,
            ground: [lit::light(red), lit::light(green), lit::light(blue)],
        });
        self.gather();
        None
    }

    /// From where the scene is seen.
    pub(crate) fn seen(&self, sight: Sight) {
        self.ask(Order::Sight {
            scene: self.scene,
            sight,
        });
    }

    /// The scene's room is now `room` effective pixels wide and high.
    pub(crate) fn sized(&mut self, room: (f64, f64)) {
        let pixels = pixels(room, scale_of(&self.host));
        if pixels != self.pixels {
            self.pixels = pixels;
            self.ask(Order::Sized {
                scene: self.scene,
                pixels,
            });
        }
    }

    fn form(&mut self, look: &Look) -> Rc<Mesh> {
        let shape = Shape::of(&look.form);
        Rc::clone(
            self.forms
                .entry(shape.clone())
                .or_insert_with(|| shape.mesh(&look.form)),
        )
    }

    /// Everything that stands is made corners again and handed to the thread that draws,
    /// with what is laid into the picture of the ground: each lamp, and the shade where each
    /// thing meets its floor.
    fn gather(&mut self) {
        let mut corners: Vec<f32> = Vec::new();
        // What throws shade, what is solid and throws none, and what is seen through.
        let (mut casts, mut solid, mut pale): (Vec<u32>, Vec<u32>, Vec<u32>) =
            (Vec::new(), Vec::new(), Vec::new());
        let mut least = [f64::INFINITY; 3];
        let mut most = [f64::NEG_INFINITY; 3];
        let mut reach = |middle: (f64, f64, f64), half: (f64, f64, f64)| {
            let ends = [
                (middle.0 - half.0, middle.0 + half.0),
                (middle.1 - half.1, middle.1 + half.1),
                (middle.2 - half.2, middle.2 + half.2),
            ];
            for ((low, high), (least, most)) in
                ends.into_iter().zip(least.iter_mut().zip(&mut most))
            {
                *least = least.min(low);
                *most = most.max(high);
            }
        };
        // The floor above the ground's is where the lowest lamp that stands on one lies.
        let upper = self
            .lamps
            .iter()
            .map(|lamp| lamp.high)
            .filter(|high| *high >= lit::UPPER_FROM)
            .fold(None, |lowest: Option<f64>, high| {
                Some(lowest.map_or(high, |lowest| lowest.min(high)))
            });
        // Whether a thing whose foot stands so high reads the upper floor, and how far its
        // foot stands above the floor it reads.
        let floor_of = |foot: f64| match upper {
            Some(upper) if foot >= upper - lit::BENEATH_UPPER => (true, foot - upper),
            _ => (false, foot),
        };
        let (mut laid, mut lower, mut higher): (Vec<f32>, Vec<u32>, Vec<u32>) =
            (Vec::new(), Vec::new(), Vec::new());
        for lamp in self.lamps.iter() {
            let order = if floor_of(lamp.high).0 {
                &mut higher
            } else {
                &mut lower
            };
            lit::lay(
                &mut laid,
                order,
                lamp.at,
                lamp.reach,
                Patch::Lamp(lamp.colour),
            );
        }
        let standing = std::mem::take(&mut self.standing);
        for body in &standing {
            let look = &body.look;
            if look.colour[3] <= 0.0 {
                continue;
            }
            let mesh = self.form(look);
            let takes = match (look.glows, look.exact) {
                (Some(times), _) => Takes::Glows(times),
                (None, true) => Takes::Exactly(1.0),
                (None, false) => Takes::Light,
            };
            let shades = look.casts && !look.floor && !look.exact && look.colour[3] >= 1.0;
            let order = if look.colour[3] < 1.0 {
                &mut pale
            } else if shades {
                &mut casts
            } else {
                &mut solid
            };
            lit::stand(
                &mut corners,
                order,
                &mesh,
                scale(&look.form),
                look.turn,
                [look.place.0, look.place.1, look.place.2],
                look.colour,
                takes,
            );
            let (middle, half) = (look.middle(), look.reach());
            reach(middle, half);
            if shades {
                let (above_ground, above) = floor_of(middle.1 - half.1);
                let dark = lit::shade_under(above);
                if dark > 0.02 {
                    let round = matches!(
                        look.form,
                        Form::Cylinder(..) | Form::Ball(_) | Form::Cone(..) | Form::Ring(..)
                    );
                    lit::lay(
                        &mut laid,
                        if above_ground {
                            &mut higher
                        } else {
                            &mut lower
                        },
                        (middle.0, middle.2),
                        (half.0 + 0.14, half.2 + 0.14),
                        Patch::Shade {
                            dark,
                            round,
                            soft: 0.6,
                        },
                    );
                }
            }
        }
        if least.iter().chain(&most).any(|part| !part.is_finite()) {
            (least, most) = ([-1.0, 0.0, -1.0], [1.0, 1.0, 1.0]);
        }
        // The ground itself, far beyond everything that stands on it: it takes the lamps
        // and the shade like any floor, and is no part of what the scene is measured by.
        if let Some(ground) = self.around.ground {
            let [lx, _, lz] = least;
            let [mx, _, mz] = most;
            let beyond = ((mx - lx).max(mz - lz) * 4.0).max(40.0);
            lit::stand(
                &mut corners,
                &mut solid,
                &sheet(),
                [mx - lx + 2.0 * beyond, 1.0, mz - lz + 2.0 * beyond],
                UNTURNED,
                [f64::midpoint(lx, mx), -0.02, f64::midpoint(lz, mz)],
                ground,
                Takes::Light,
            );
        }
        // The thing her pointer stands on wears a light sheet, a hair larger than itself.
        if let Some(marked) = self.mark.clone() {
            for body in &standing {
                let look = &body.look;
                if body.thing.as_ref().unwrap_or(&body.key) != &marked || look.colour[3] <= 0.0 {
                    continue;
                }
                let mesh = self.form(look);
                let [wide, high, deep] = scale(&look.form);
                lit::stand(
                    &mut corners,
                    &mut pale,
                    &mesh,
                    [wide * 1.012, high * 1.012, deep * 1.012],
                    look.turn,
                    [look.place.0, look.place.1, look.place.2],
                    self.around.mark,
                    Takes::Exactly(1.0),
                );
            }
        }
        if let Some(((one, other), colour)) = self.pulled {
            lit::stand(
                &mut corners,
                &mut pale,
                &sheet(),
                [
                    (other.0 - one.0).abs().max(0.001),
                    1.0,
                    (other.1 - one.1).abs().max(0.001),
                ],
                UNTURNED,
                [
                    f64::midpoint(one.0, other.0),
                    0.02,
                    f64::midpoint(one.1, other.1),
                ],
                colour,
                Takes::Exactly(1.0),
            );
        }
        self.standing = standing;
        let (casting, solids) = (casts.len(), casts.len() + solid.len());
        casts.extend(solid);
        casts.extend(pale);
        self.ask(Order::Forms {
            scene: self.scene,
            forms: Forms {
                corners,
                order: casts,
                casts: casting,
                solid: solids,
                least,
                most,
            },
        });
        let below = lower.len();
        lower.extend(higher);
        self.ask(Order::Laid {
            scene: self.scene,
            corners: laid,
            order: lower,
            lower: below,
            upper,
        });
    }

    /// Lays the rectangle she pulls out on the ground between two corners, each so far to her
    /// right and towards her in the scene's units, in `colour`; or takes it away, with none.
    pub(crate) fn pulled(&mut self, corners: Option<((f64, f64), (f64, f64))>, colour: [f64; 4]) {
        let pulled = corners.map(|corners| (corners, colour));
        if pulled != self.pulled {
            self.pulled = pulled;
            self.gather();
        }
    }

    /// The solid that stands first on `ray`, in the scene's units: its place among those that
    /// stand, where it takes a press. A solid that takes none still hides what stands behind
    /// it.
    pub(crate) fn under(&mut self, ray: &Ray) -> Option<usize> {
        let mut nearest: Option<(usize, f64)> = None;
        let looks: Vec<(Look, bool)> = self
            .standing
            .iter()
            .map(|body| (body.look.clone(), body.by_top))
            .collect();
        for (number, (look, by_top)) in looks.iter().enumerate() {
            let mesh = self.form(look);
            let stood = Stood {
                mesh: &mesh,
                scale: scale(&look.form),
                turn: look.turn,
                place: [look.place.0, look.place.1, look.place.2],
            };
            let met = if *by_top {
                stood.met_on_top_by(ray)
            } else {
                stood.met_by(ray)
            };
            if let Some(far) = met
                && nearest.is_none_or(|(_, held)| far < held)
            {
                nearest = Some((number, far));
            }
        }
        let (number, _) = nearest?;
        self.standing
            .get(number)
            .is_some_and(|body| body.press.is_some())
            .then_some(number)
    }

    /// What tells the thing the solid at `number` is, or is a part of, from every other thing
    /// of the scene.
    pub(crate) fn thing_of(&self, number: usize) -> u64 {
        let mut hasher = DefaultHasher::new();
        if let Some(body) = self.standing.get(number) {
            body.thing.as_ref().unwrap_or(&body.key).hash(&mut hasher);
        }
        hasher.finish()
    }

    /// What her press on the solid at `number` does.
    pub(crate) fn press_of(&self, number: usize) -> Option<Rc<dyn Fn()>> {
        self.standing
            .get(number)
            .and_then(|body| body.press.clone())
    }

    /// Marks the thing the solid at `number` is, or is a part of, as the one her pointer
    /// stands on, and unmarks the one it stood on.
    pub(crate) fn point_at(&mut self, number: Option<usize>) {
        let thing = number
            .and_then(|number| self.standing.get(number))
            .map(|body| body.thing.clone().unwrap_or_else(|| body.key.clone()));
        if thing != self.mark {
            self.mark = thing;
            self.gather();
        }
    }

    /// The scene is gone: its picture is taken off the element it lay on, and the thread that
    /// draws lets go of what it held of it.
    pub(crate) fn take_down(&mut self) {
        if let Err(refused) =
            cb::ElementCompositionPreview::SetElementChildVisual(&self.host, None::<&cb::Visual>)
        {
            crate::windows::told::refused("a scene's picture taken away", &refused);
        }
        self.ask(Order::Lower { scene: self.scene });
    }
}

/// A flat square of side one on the ground about its own middle, looking up.
fn sheet() -> Mesh {
    let mut mesh = Mesh::default();
    let corner = |x: f64, z: f64| -> Point { [x, 0.0, z] };
    mesh.points.extend([
        corner(-0.5, 0.5),
        corner(0.5, 0.5),
        corner(0.5, -0.5),
        corner(-0.5, -0.5),
    ]);
    mesh.normals.extend([[0.0, 1.0, 0.0]; 4]);
    mesh.order.extend([0, 1, 2, 0, 2, 3]);
    mesh
}
