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
mod inks;
mod interop;
mod programs;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel, sync_channel};
use std::time::{Duration, Instant};

use windows_core::{HRESULT, IUnknown, Interface as _, Result};
use windows_reactor::Key;

pub(crate) use self::drawer::Sight;
use self::drawer::{Forms, Kindling, Lifted, Moving, Order, Trouble, Way};
use super::composed::bindings as cb;
use super::composed::moving::Travel;
use super::composed::solids::{Around, Body, Lamp, Look, Shape};
use crate::logic::gathered::{Stood, UNTURNED};
use crate::logic::lifted::Answering;
use crate::logic::lit::{self, Light, Patch, Stands, Takes};
use crate::logic::scene::Seen;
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
    /// Whether the computer refused to write words into a scene's picture: Windows' own
    /// elements show every scene's words from then on.
    static UNWRITTEN: Cell<bool> = const { Cell::new(false) };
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
            .map_or_else(Vec::new, |(_, trouble)| trouble.try_iter().collect())
    });
    for trouble in troubles {
        // A picture that could not be drawn is not tried again: from the next drawing on,
        // Windows' own renderer draws this program's scenes.
        if trouble.what == drawer::PICTURE {
            REFUSED.set(true);
        }
        if trouble.what == drawer::WORDS {
            UNWRITTEN.set(true);
        }
        let refused = windows_core::Error::new(HRESULT(trouble.code), trouble.message);
        crate::windows::told::refused(trouble.what, &refused);
    }
}

/// Whether a scene that lies about its solids as `around` says is drawn by this renderer: it
/// has a ground of its own to lie on, no contrast theme asks for a line drawing, and the
/// computer has not refused a device.
pub(crate) fn draws(around: &Around) -> bool {
    around.ground.is_some() && !around.contrast && !REFUSED.get() && !left_to_windows()
}

/// Whether this renderer draws what stands flat in a scene as well, its words and plain
/// surfaces, into the scene's own picture: it does unless the computer refused the picture
/// words are written into, or whoever runs the program has said that Windows' own elements
/// are to show them (the environment's `PAMBA_SCENES_WORDS` is `windows`, to hold the two
/// beside each other).
pub(crate) fn writes() -> bool {
    thread_local! {
        static SAID: bool = std::env::var_os("PAMBA_SCENES_WORDS").is_some_and(|said| said == "windows");
    }
    tell();
    !UNWRITTEN.get() && !SAID.with(|said| *said)
}

/// The window's thread read back what Windows laid out of a scene's flat things, which took
/// it `lasted`: told to whoever asked what the scenes' pictures cost.
pub(crate) fn read_back(lasted: Duration) {
    use std::sync::atomic::Ordering;
    drawer::READS.fetch_add(1, Ordering::Relaxed);
    drawer::READING.fetch_add(
        u64::try_from(lasted.as_micros()).unwrap_or(u64::MAX),
        Ordering::Relaxed,
    );
}

/// Whether whoever runs the program has said that its scenes are to be drawn by Windows' own
/// renderer: the environment's `PAMBA_SCENES` is `windows`. It is there for a computer whose
/// graphics driver draws a scene wrongly, and to hold the two renderers beside each other.
fn left_to_windows() -> bool {
    thread_local! {
        static SAID: bool = std::env::var_os("PAMBA_SCENES").is_some_and(|said| said == "windows");
    }
    SAID.with(|said| *said)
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
/// Has the picture's visual show the swap chain point for point in a room of `room` effective
/// pixels, where each of those is `scale` of the screen's own points.
///
/// The compositor shows a swap chain's picture one of its points to an effective pixel, and
/// does not fit it to the visual it is painted on: at 150 per cent a picture made as large as
/// the screen's own points stood one and a half times too large and ran out of the window at
/// its right and its foot. So the visual is as large as the picture, and is drawn as much
/// smaller as an effective pixel is larger than a point of the screen.
#[allow(
    clippy::cast_possible_truncation,
    reason = "the compositor takes a size and a scale as floats"
)]
fn fit(visual: &cb::Visual, room: (f64, f64), scale: f64) -> Result<()> {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    visual.SetSize(cb::Vector2 {
        X: (room.0 * scale).max(0.0) as f32,
        Y: (room.1 * scale).max(0.0) as f32,
    })?;
    visual.SetScale(cb::Vector3 {
        X: (1.0 / scale) as f32,
        Y: (1.0 / scale) as f32,
        Z: 1.0,
    })
}

fn scale_of(host: &cb::UIElement) -> f64 {
    host.XamlRoot()
        .and_then(|root| root.RasterizationScale())
        .unwrap_or(1.0)
}

/// A rectangle on the ground by two of its corners, each so far to her right and towards
/// her, and what it is drawn in.
type Pulled = (((f64, f64), (f64, f64)), [f64; 4]);

/// What Pamba's own renderer holds of a scene, on the window's thread.
pub(crate) struct Solids {
    scene: u64,
    orders: Sender<Order>,
    host: cb::UIElement,
    /// Kept so that the picture stands while the scene does.
    visual: cb::Visual,
    pixels: (u32, u32),
    standing: Vec<Body>,
    lamps: Rc<[Lamp]>,
    around: Around,
    light: Light,
    forms: HashMap<Shape, Rc<Mesh>>,
    /// What answers her pointer: the thing it stands on, and those still going back.
    answering: Answering<Key>,
    /// The parts of what stands that are of each thing that takes a press: where each
    /// begins in the order of corners the thread that draws was last handed, and how long
    /// it is.
    parts: HashMap<Key, Vec<(u32, u32)>>,
    /// The edges round the top of each form a thing that answered her pointer was made of,
    /// about the form's own middle at a size of one.
    brows: HashMap<Shape, Rc<[(Point, Point)]>>,
    /// The rectangle she is pulling out on the ground, and what it is drawn in.
    pulled: Option<Pulled>,
    /// The solids that are on their way, and the lamps.
    apart: HashMap<Key, Apart>,
    kindling: HashMap<Key, Kindled>,
    /// The forms of what is on its way, as the thread that draws holds them.
    shared: HashMap<Shape, Arc<Mesh>>,
    /// Whether a drawing has stood here before: the first stands at once.
    stood: bool,
    /// What stands flat in the scene, as the thread that draws was last told it.
    marks: Vec<crate::logic::marks::Thing>,
}

/// A solid on its way: from how it stood to how it stands, or sinking away.
struct Apart {
    mesh: Arc<Mesh>,
    from: Stands,
    to: Stands,
    takes: Takes,
    casts: bool,
    way: Way,
    /// When it has come to rest.
    until: Instant,
    /// Whether it is going from the scene, and is gone when it has come to rest.
    going: bool,
}

impl Apart {
    /// How it stands at `now`.
    fn stands(&self, now: Instant) -> Stands {
        let elapsed = now.saturating_duration_since(self.way.began).as_secs_f64() - self.way.after;
        if self.way.lasts <= 0.0 || elapsed >= self.way.lasts {
            return self.to;
        }
        let share = self.way.gait.share((elapsed / self.way.lasts).max(0.0));
        self.from.toward(&self.to, share, self.way.over)
    }
}

/// A lamp on its way: from what it gave to what it gives, or going out.
struct Kindled {
    from: ((f64, f64), (f64, f64), [f64; 4]),
    to: ((f64, f64), (f64, f64), [f64; 4]),
    high: f64,
    way: Way,
    until: Instant,
    going: bool,
}

/// How `look` stands.
fn stands_of(look: &Look) -> Stands {
    Stands {
        scale: look.scale(),
        turn: look.turn,
        place: [look.place.0, look.place.1, look.place.2],
        colour: look.colour,
    }
}

/// How `look` takes its paint, under a light whose curve is `film` a film's.
fn takes_of(look: &Look, film: f64) -> Takes {
    match (look.glows, look.exact) {
        (Some(times), _) => Takes::Glows(times, film),
        (None, true) => Takes::Exactly(film),
        (None, false) => Takes::Light,
    }
}

/// Whether `look` throws shade.
fn shades(look: &Look) -> bool {
    look.casts && !look.floor && !look.exact && look.colour[3] >= 1.0
}

/// `look` sunk into the floor it stands on: next to no height, its foot where it was. What
/// is new rises from this, and what goes sinks to it.
fn sunk(look: &Look) -> Stands {
    let stands = stands_of(look);
    let foot = look.middle().1 - look.reach().1;
    let [wide, high, deep] = stands.scale;
    let [x, y, z] = stands.place;
    Stands {
        scale: [wide, high * 0.02, deep],
        place: [x, foot + (y - foot) * 0.02, z],
        ..stands
    }
}

/// The way a movement that begins at `now` goes, as `travel` says.
fn way_of(travel: Travel, now: Instant) -> Way {
    Way {
        began: now,
        after: travel.after.as_secs_f64(),
        lasts: travel.lasts.as_secs_f64(),
        gait: travel.gait,
        over: travel.over,
    }
}

/// When a thing that travels as `travel` says from `now` has come to rest.
fn rest_of(travel: Travel, now: Instant) -> Instant {
    now + travel.whole() + Duration::from_millis(40)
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
            fit(&visual, room, scale_of(host))?;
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
            visual,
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
                lit: false,
            },
            light: Light::default(),
            forms: HashMap::new(),
            answering: Answering::default(),
            parts: HashMap::new(),
            brows: HashMap::new(),
            pulled: None,
            apart: HashMap::new(),
            kindling: HashMap::new(),
            shared: HashMap::new(),
            stood: false,
            marks: Vec::new(),
        })
    }

    fn ask(&self, order: Order) {
        // The thread that draws is gone only with the program.
        let _ = self.orders.send(order);
        tell();
    }

    /// The solids a drawing gives, with what lies about them. Gives how long it is until
    /// something that travels has come to rest and [`settle`](Self::settle) is to be called.
    #[allow(
        clippy::too_many_lines,
        reason = "one drawing held against the one before: each solid, then each lamp"
    )]
    #[allow(
        clippy::float_cmp,
        reason = "what a drawing gives is held against what the drawing before gave: the same number is the same"
    )]
    pub(crate) fn set(
        &mut self,
        given: &[Body],
        lamps: &Rc<[Lamp]>,
        around: Around,
    ) -> Option<Duration> {
        // A drawing that gives what already stands asks nothing of the thread that draws: no
        // solid is made corners again, nothing is handed to the chip, and no picture is drawn.
        // A program draws its whole window after every step, and most steps change nothing of
        // a scene; what a press on each solid does is made anew by every drawing and is all
        // that is taken from this one. (Until this was held, every step of a program had every
        // solid of every scene made corners again and the scene drawn, whatever the step was.)
        let stands = self.stood
            && self.around == around
            && *self.lamps == **lamps
            && self.standing.len() == given.len()
            && self.standing.iter().zip(given).all(|(stood, given)| {
                stood.key == given.key
                    && stood.thing == given.thing
                    && stood.by_top == given.by_top
                    && stood.lift == given.lift
                    && stood.look == given.look
            });
        if stands {
            for (stood, given) in self.standing.iter_mut().zip(given) {
                stood.press.clone_from(&given.press);
                stood.pointed.clone_from(&given.pointed);
            }
            self.lamps = Rc::clone(lamps);
            return self.next_rest();
        }
        // Nothing moves for somebody who has turned Windows' animations off, and the first
        // drawing stands at once.
        let moves = crate::windows::motion::shown() && self.stood;
        let now = Instant::now();
        let before: HashMap<Key, Look> = std::mem::take(&mut self.standing)
            .into_iter()
            .map(|body| (body.key, body.look))
            .collect();
        for body in given {
            let look = &body.look;
            if look.colour[3] <= 0.0 || look.floor {
                // Nothing of it is drawn, or it is part of the ground, which lies anew.
                self.apart.remove(&body.key);
                continue;
            }
            let was = before.get(&body.key).filter(|was| was.colour[3] > 0.0);
            // How it would travel is no part of how it stands.
            let changed = was.is_some_and(|was| {
                Look {
                    travel: look.travel,
                    ..was.clone()
                } != *look
            });
            let same_form = was.is_none_or(|was| Shape::of(&was.form) == Shape::of(&look.form));
            let on_way = self.apart.get(&body.key).map(|apart| apart.stands(now));
            match look.travel {
                Some(travel) if moves && same_form && (changed || was.is_none()) => {
                    // From where it stands at this moment, which may be on its way; from the
                    // floor, where it is new.
                    let from = on_way
                        .or_else(|| was.map(stands_of))
                        .unwrap_or_else(|| sunk(look));
                    let mesh = self.shared_form(look);
                    self.apart.insert(
                        body.key.clone(),
                        Apart {
                            mesh,
                            from,
                            to: stands_of(look),
                            takes: takes_of(look, around.light.film),
                            casts: shades(look),
                            way: way_of(travel, now),
                            until: rest_of(travel, now),
                            going: false,
                        },
                    );
                }
                // On its way already, to where it is still sent.
                _ if on_way.is_some()
                    && !changed
                    && self.apart.get(&body.key).is_some_and(|apart| !apart.going) => {}
                _ => {
                    self.apart.remove(&body.key);
                }
            }
        }
        // What is no longer given sinks away, or is gone at once.
        let given_keys: std::collections::HashSet<&Key> =
            given.iter().map(|body| &body.key).collect();
        for (key, look) in &before {
            if given_keys.contains(key) || look.colour[3] <= 0.0 || look.floor {
                continue;
            }
            match look.travel {
                Some(travel) if moves && look.colour[3] >= 1.0 => {
                    let from = self
                        .apart
                        .get(key)
                        .map_or_else(|| stands_of(look), |apart| apart.stands(now));
                    let mesh = self.shared_form(look);
                    self.apart.insert(
                        key.clone(),
                        Apart {
                            mesh,
                            from,
                            to: sunk(look),
                            takes: takes_of(look, around.light.film),
                            casts: false,
                            way: way_of(travel, now),
                            until: rest_of(travel, now),
                            going: true,
                        },
                    );
                }
                _ => {
                    self.apart.remove(key);
                }
            }
        }
        // The lamps likewise: one that gives another light comes to it, a new one comes
        // up from nothing, and one that is gone goes out.
        let dark = |colour: [f64; 4]| {
            let [red, green, blue, _] = colour;
            [red, green, blue, 0.0]
        };
        for lamp in lamps.iter() {
            let was = self.lamps.iter().find(|was| was.key == lamp.key);
            let same = was.is_some_and(|was| {
                was.at == lamp.at && was.reach == lamp.reach && was.colour == lamp.colour
            });
            match lamp.travel {
                Some(travel) if moves && !same => {
                    let to = (lamp.at, lamp.reach, lamp.colour);
                    let from = was.map_or((lamp.at, lamp.reach, dark(lamp.colour)), |was| {
                        (was.at, was.reach, was.colour)
                    });
                    self.kindling.insert(
                        lamp.key.clone(),
                        Kindled {
                            from,
                            to,
                            high: lamp.high,
                            way: way_of(travel, now),
                            until: rest_of(travel, now),
                            going: false,
                        },
                    );
                }
                _ if same && self.kindling.get(&lamp.key).is_some_and(|lamp| !lamp.going) => {}
                _ => {
                    self.kindling.remove(&lamp.key);
                }
            }
        }
        for was in self.lamps.iter() {
            if lamps.iter().any(|lamp| lamp.key == was.key) {
                continue;
            }
            match was.travel {
                Some(travel) if moves => {
                    self.kindling.insert(
                        was.key.clone(),
                        Kindled {
                            from: (was.at, was.reach, was.colour),
                            to: (was.at, was.reach, dark(was.colour)),
                            high: was.high,
                            way: way_of(travel, now),
                            until: rest_of(travel, now),
                            going: true,
                        },
                    );
                }
                _ => {
                    self.kindling.remove(&was.key);
                }
            }
        }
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
            dawns: moves,
        });
        self.stood = true;
        self.gather();
        self.next_rest()
    }

    /// How long it is until the next thing that travels has come to rest.
    fn next_rest(&self) -> Option<Duration> {
        let now = Instant::now();
        self.apart
            .values()
            .map(|apart| apart.until)
            .chain(self.kindling.values().map(|lamp| lamp.until))
            .min()
            .map(|until| until.saturating_duration_since(now))
    }

    /// What has come to rest stands with everything else again, and what has gone is taken
    /// away. Gives how long it is until the next comes to rest.
    pub(crate) fn settle(&mut self) -> Option<Duration> {
        let now = Instant::now();
        let (solids, lamps) = (self.apart.len(), self.kindling.len());
        self.apart.retain(|_, apart| apart.until > now);
        self.kindling.retain(|_, lamp| lamp.until > now);
        if self.apart.len() != solids || self.kindling.len() != lamps {
            self.gather();
        }
        self.next_rest()
    }

    /// The form of `look` as the thread that draws may hold it.
    fn shared_form(&mut self, look: &Look) -> Arc<Mesh> {
        let shape = Shape::of(&look.form);
        Arc::clone(
            self.shared
                .entry(shape.clone())
                .or_insert_with(|| Arc::new((*shape.mesh(&look.form)).clone())),
        )
    }

    /// From where the scene is seen.
    /// What stands flat in the scene, as it is seen now: drawn into the scene's own picture
    /// from here on. A thing that kept its key and stands elsewhere than it did travels
    /// there, unless she has turned Windows' animations off.
    pub(crate) fn marked(&mut self, things: Vec<crate::logic::marks::Thing>) {
        if things == self.marks {
            return;
        }
        self.marks.clone_from(&things);
        let way = crate::windows::motion::shown().then(|| way_of(Travel::USUAL, Instant::now()));
        self.ask(Order::Marks {
            scene: self.scene,
            things,
            way,
        });
    }

    pub(crate) fn seen(&self, sight: &Sight) {
        self.ask(Order::Sight {
            scene: self.scene,
            sight: Box::new(*sight),
        });
    }

    /// The scene's room is now `room` effective pixels wide and high.
    pub(crate) fn sized(&mut self, room: (f64, f64)) {
        if let Err(refused) = fit(&self.visual, room, scale_of(&self.host)) {
            crate::windows::told::refused("a scene's picture given its room", &refused);
        }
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
    #[allow(
        clippy::too_many_lines,
        reason = "one gathering: lamps, solids, the ground, and what lies over them, in order"
    )]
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
            // A lamp on its way is laid by the thread that draws, where it is at each moment.
            if self.kindling.contains_key(&lamp.key) {
                continue;
            }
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
        // Where the corners of each thing that takes a press lie: which of the three orders,
        // from where in it, and how many.
        let mut of_things: Vec<(&Key, usize, usize, usize)> = Vec::new();
        for body in &standing {
            let look = &body.look;
            let (middle, half) = (look.middle(), look.reach());
            // What is on its way is still measured with what stands.
            if look.colour[3] > 0.0 {
                reach(middle, half);
            }
            if look.colour[3] <= 0.0 || self.apart.contains_key(&body.key) {
                continue;
            }
            let mesh = self.form(look);
            let takes = takes_of(look, self.light.film);
            let shades = shades(look);
            let (which, order) = if look.colour[3] < 1.0 {
                (2, &mut pale)
            } else if shades {
                (0, &mut casts)
            } else {
                (1, &mut solid)
            };
            let from = order.len();
            lit::stand(
                &mut corners,
                order,
                &mesh,
                &Stands {
                    scale: look.scale(),
                    turn: look.turn,
                    place: [look.place.0, look.place.1, look.place.2],
                    colour: look.colour,
                },
                takes,
            );
            if body.press.is_some() {
                let thing = body.thing.as_ref().unwrap_or(&body.key);
                of_things.push((thing, which, from, order.len() - from));
            }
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
                        (half.0 + 0.14 * look.size, half.2 + 0.14 * look.size),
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
                &Stands {
                    scale: [mx - lx + 2.0 * beyond, 1.0, mz - lz + 2.0 * beyond],
                    turn: UNTURNED,
                    place: [f64::midpoint(lx, mx), -0.02, f64::midpoint(lz, mz)],
                    colour: ground,
                },
                Takes::Light,
            );
        }
        if let Some(((one, other), colour)) = self.pulled {
            lit::stand(
                &mut corners,
                &mut pale,
                &sheet(),
                &Stands {
                    scale: [
                        (other.0 - one.0).abs().max(0.001),
                        1.0,
                        (other.1 - one.1).abs().max(0.001),
                    ],
                    turn: UNTURNED,
                    place: [
                        f64::midpoint(one.0, other.0),
                        0.02,
                        f64::midpoint(one.1, other.1),
                    ],
                    colour,
                },
                Takes::Exactly(self.light.film),
            );
        }
        let (casting, solids) = (casts.len(), casts.len() + solid.len());
        // The three orders are handed over as one: what throws shade, what is solid, what is
        // seen through.
        let mut parts: HashMap<Key, Vec<(u32, u32)>> = HashMap::new();
        for (thing, which, from, long) in of_things {
            let before = match which {
                0 => 0,
                1 => casting,
                _ => solids,
            };
            if let (Ok(begins), Ok(long)) = (u32::try_from(before + from), u32::try_from(long))
                && long > 0
            {
                parts.entry(thing.clone()).or_default().push((begins, long));
            }
        }
        self.parts = parts;
        self.standing = standing;
        let lifted = self.lifted();
        casts.extend(solid);
        casts.extend(pale);
        let moving = self
            .apart
            .values()
            .map(|apart| Moving {
                mesh: Arc::clone(&apart.mesh),
                from: apart.from,
                to: apart.to,
                takes: apart.takes,
                casts: apart.casts,
                way: apart.way,
            })
            .collect();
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
            moving,
            lifted,
        });
        let below = lower.len();
        lower.extend(higher);
        let kindling = self
            .kindling
            .values()
            .map(|lamp| Kindling {
                from: lamp.from,
                to: lamp.to,
                upper: floor_of(lamp.high).0,
                way: lamp.way,
            })
            .collect();
        self.ask(Order::Laid {
            scene: self.scene,
            corners: laid,
            order: lower,
            lower: below,
            upper,
            moving: kindling,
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

    /// The solid her press on `ray` falls on, in the scene's units: its place among those
    /// that stand. A solid that takes no press still hides what stands behind it; a part of
    /// the ground that takes none lies on the ground beneath it, and her press is that
    /// ground's ([`pressed`](crate::logic::solid::pressed)).
    pub(crate) fn under(&mut self, ray: &Ray) -> Option<usize> {
        // Asked at every move of her pointer: what stands is read where it is kept, and
        // nothing of it is copied.
        let standing = std::mem::take(&mut self.standing);
        let mut met: Vec<(f64, bool, bool)> = Vec::with_capacity(standing.len());
        for body in &standing {
            let look = &body.look;
            let mesh = self.form(look);
            let stood = Stood {
                mesh: &mesh,
                scale: look.scale(),
                turn: look.turn,
                place: [look.place.0, look.place.1, look.place.2],
            };
            let far = if body.by_top {
                stood.met_on_top_by(ray)
            } else {
                stood.met_by(ray)
            };
            met.push((
                far.unwrap_or(f64::INFINITY),
                look.floor,
                body.press.is_some(),
            ));
        }
        self.standing = standing;
        crate::logic::solid::pressed(met)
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

    /// What is told that her pointer rests on the thing the solid at `number` is, or is a part
    /// of.
    pub(crate) fn pointed_of(&self, number: usize) -> Option<Rc<dyn Fn(bool)>> {
        self.standing
            .get(number)
            .and_then(|body| body.pointed.clone())
    }

    /// What answers her pointer at this moment, as the thread that draws takes it: each
    /// thing with the parts of what stands that are of it.
    fn lifted(&mut self) -> Vec<Lifted> {
        let all: Vec<(Key, crate::logic::lifted::Rising)> = self
            .answering
            .all()
            .map(|(thing, rising)| (thing.clone(), *rising))
            .collect();
        all.into_iter()
            .filter_map(|(thing, rising)| {
                let parts = self.parts.get(&thing)?.clone();
                let edged = rising.from.edge > 0.0 || rising.to.edge > 0.0;
                Some(Lifted {
                    parts,
                    rising,
                    edges: if edged {
                        self.brow_of(&thing)
                    } else {
                        Vec::new()
                    },
                })
            })
            .collect()
    }

    /// The edges round the top of each great solid of `thing` that stands (one that takes
    /// a third of the ground the greatest of them takes, or more), as corners the thread that
    /// draws takes: two to an edge, each where it stands in the scene.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a graphics chip holds its numbers as floats"
    )]
    fn brow_of(&mut self, thing: &Key) -> Vec<f32> {
        let looks: Vec<Look> = self
            .standing
            .iter()
            .filter(|body| {
                body.thing.as_ref().unwrap_or(&body.key) == thing
                    && body.look.colour[3] >= 1.0
                    && !body.look.floor
            })
            .map(|body| body.look.clone())
            .collect();
        // A thing of many solids shows the edges of its great forms and not of every peg: a
        // table's top, and not the seat under each guest.
        let ground = |look: &Look| {
            let reach = look.reach();
            reach.0 * reach.2
        };
        let greatest = looks.iter().map(ground).fold(0.0_f64, f64::max);
        let mut corners = Vec::new();
        for look in looks.iter().filter(|look| ground(look) * 3.0 >= greatest) {
            let shape = Shape::of(&look.form);
            let known = self.brows.get(&shape).map(Rc::clone);
            let brow = known.unwrap_or_else(|| {
                let brow: Rc<[(Point, Point)]> =
                    crate::logic::lifted::brow(&self.form(look)).into();
                self.brows.insert(shape, Rc::clone(&brow));
                brow
            });
            let (scale, place) = (look.scale(), look.place);
            let stood = |at: Point| {
                let [x, y, z] = crate::logic::gathered::turned(
                    look.turn,
                    [at[0] * scale[0], at[1] * scale[1], at[2] * scale[2]],
                );
                [place.0 + x, place.1 + y, place.2 + z]
            };
            // An edge is of its solid's own paint and lit as the solid's top is: a corner
            // that takes the scene's light looks up, and one that stands in exactly its
            // paint looks nowhere.
            let takes = takes_of(look, self.light.film);
            let looks = if matches!(takes, Takes::Light) {
                [0.0_f32, 1.0, 0.0]
            } else {
                [0.0; 3]
            };
            let paint = lit::given(look.colour, takes).map(|part| part as f32);
            for (from, to) in brow.iter() {
                for at in [stood(*from), stood(*to)] {
                    corners.extend(at.map(|part| part as f32));
                    corners.extend(looks);
                    corners.extend(paint);
                    corners.push(1.0);
                }
            }
        }
        corners
    }

    /// How many effective pixels one of the scene's units is where `thing` stands, as `seen`
    /// sees the scene, and how high the thing is; no height where every solid of it is part
    /// of the ground.
    fn measured(&self, thing: &Key, seen: &Seen) -> (f64, Option<f64>) {
        let (mut foot, mut head) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut at, mut stands) = ((0.0, 0.0, 0.0), false);
        let mut many = 0.0;
        for body in &self.standing {
            let look = &body.look;
            if body.thing.as_ref().unwrap_or(&body.key) != thing || look.colour[3] <= 0.0 {
                continue;
            }
            let (middle, half) = (look.middle(), look.reach());
            at = (at.0 + middle.0, at.1 + middle.1, at.2 + middle.2);
            many += 1.0;
            if !look.floor {
                stands = true;
                foot = foot.min(middle.1 - half.1);
                head = head.max(middle.1 + half.1);
            }
        }
        if many <= 0.0 {
            return (0.0, None);
        }
        let middle = (at.0 / many, at.1 / many, at.2 / many);
        let unit = seen.scale(middle).map_or(0.0, |by| by * seen.unit());
        (unit, stands.then(|| (head - foot).max(0.0)))
    }

    /// Her pointer stands on the thing the solid at `number` is, or is a part of, or on none:
    /// that thing answers as it says ([`crate::view::Lift`]), and the one her pointer stood
    /// on goes back. Nothing of the scene is made anew for it: the thread that draws is told
    /// which parts of what stands are to stand otherwise, and carries them there.
    pub(crate) fn point_at(&mut self, number: Option<usize>, seen: &Seen) {
        let moves = crate::windows::motion::shown();
        let pointed = number
            .and_then(|number| self.standing.get(number))
            .filter(|body| body.press.is_some())
            .map(|body| {
                let thing = body.thing.clone().unwrap_or_else(|| body.key.clone());
                let (unit, high) = self.measured(&thing, seen);
                (thing, body.lift.over(unit, high, moves), body.lift)
            });
        if self.answering.point(pointed, Instant::now()) {
            let lifted = self.lifted();
            self.ask(Order::Lifted {
                scene: self.scene,
                lifted,
            });
        }
    }

    /// She pressed the thing her pointer stands on, or let it go again: it goes down a hair
    /// beneath where it rests, and comes back.
    pub(crate) fn pressed(&mut self, down: bool, seen: &Seen) {
        let moves = crate::windows::motion::shown();
        let to = match (down, self.answering.pointed().cloned()) {
            (true, Some(thing)) => {
                let (unit, high) = self.measured(&thing, seen);
                let lift = self
                    .standing
                    .iter()
                    .find(|body| body.thing.as_ref().unwrap_or(&body.key) == &thing)
                    .map(|body| body.lift);
                match lift {
                    Some(lift) => Some(lift.pressed(unit, high, moves)),
                    None => return,
                }
            }
            (true, None) => return,
            (false, _) => None,
        };
        if self.answering.press(to, Instant::now()) {
            let lifted = self.lifted();
            self.ask(Order::Lifted {
                scene: self.scene,
                lifted,
            });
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
