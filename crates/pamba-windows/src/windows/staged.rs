//! A scene as the engine holds it: one component whose stage lasts as long as the scene stands
//! in the window, so that a drawing changes what stands on the stage and never the stage.

use std::rc::Rc;

use windows_reactor::{
    Border, Canvas, Component, ComponentContext, Grid, HorizontalAlignment, Key, KeyedView,
    SettingExt as _, Thickness, VerticalAlignment, View, ViewContext,
};

use crate::logic::scene::Seen;
use crate::view::{Camera, Stance};
use crate::windows::composed::solids::{Around, Body, Lamp};
use crate::windows::composed::stage::{AROUND, Bodies, Ground, OneStop, Stage, Stood, Told};

/// One flat thing of a scene, as a drawing gives it.
#[derive(Clone, PartialEq)]
pub(crate) struct Flat {
    pub(crate) key: Key,
    pub(crate) drawn: View,
    /// Where its centre stands, in the scene's units.
    pub(crate) place: (f64, f64, f64),
    pub(crate) stance: Stance,
    /// How wide and high it says it is, in effective pixels.
    pub(crate) size: (f64, f64),
    /// Whether it lies on the ground beneath the solids.
    pub(crate) under: bool,
    /// Whether her pointer passes through it to what stands behind.
    pub(crate) passes: bool,
    /// Whether one that faces her is drawn as large as the scene is, and not at its own size.
    pub(crate) scaled: bool,
    /// How far above its page it stands: what stands higher is painted over what stands
    /// lower, whichever is nearer her in the scene.
    pub(crate) forward: i32,
    /// How it gives way where it would lie over another flat thing, where it says.
    pub(crate) gives: Option<crate::logic::marks::GivesWay>,
}

/// What a drawing gives a scene.
#[derive(Clone)]
pub(crate) struct Given {
    pub(crate) flats: Vec<Flat>,
    pub(crate) bodies: Rc<[Body]>,
    /// The lights on the ground about what calls.
    pub(crate) lamps: Rc<[Lamp]>,
    pub(crate) camera: Camera,
    pub(crate) unit: f64,
    pub(crate) told: Option<Told>,
    pub(crate) still: bool,
    /// Whether her hand moves across it by a plain drag, though it is seen through a camera.
    pub(crate) crosses: bool,
    /// The room at the scene's sides that other things stand over: left, top, right, bottom.
    pub(crate) clear: (f64, f64, f64, f64),
    /// What lies beneath and about the solids.
    pub(crate) around: Around,
    /// From where her eye sees the scene.
    pub(crate) eye: crate::logic::scene::Eye,
    /// How many equal parts of a turn the scene comes to rest on, where it says.
    pub(crate) rests: Option<u32>,
    /// The corners between which everything stands, where the scene fits its room.
    pub(crate) reach: Option<([f64; 3], [f64; 3])>,
    /// What is told the room the scene stands in and its measure there.
    pub(crate) viewed: Option<crate::windows::composed::stage::Viewed>,
    /// What is told that the camera has come to rest.
    pub(crate) arrived: Option<crate::windows::composed::stage::Arrived>,
    /// How the scene is brought to another camera, where the program says.
    pub(crate) brought: Option<crate::windows::composed::moving::Travel>,
    /// What the scene is called.
    pub(crate) name: Option<Rc<str>>,
    /// What the camera holds in sight, where the scene says.
    pub(crate) frames: Option<crate::logic::scene::Framed>,
    /// How far up the glass each unit of height is drawn, where the scene is seen as a plan.
    pub(crate) rise: Option<f64>,
    /// How many of its things a list of views gave with no key.
    pub(crate) unkeyed: usize,
    /// What a rectangle she pulls out on the ground says and sends, where the scene takes one.
    pub(crate) span: Option<crate::windows::composed::stage::Spans>,
}

impl PartialEq for Given {
    // A drawing's closures are made anew each time, so two drawings are never taken for one:
    // the engine compares what the scene's view gives.
    fn eq(&self, _other: &Self) -> bool {
        false
    }
}

/// A scene standing in a window.
pub(crate) struct Staged {
    /// Its stage; none where Windows gave no compositor, and the scene is then drawn once for
    /// the camera each drawing gives.
    stage: Option<Rc<Stage>>,
    /// How many things a list gave with no key at the drawing before, and whether the program
    /// has been told that their number changed.
    unkeyed: std::cell::Cell<(Option<usize>, bool)>,
}

impl Staged {
    /// Tells the program's log, once, where things that a list gave with no key are another
    /// number than at the drawing before: each is then taken for another.
    fn tell_unkeyed(&self, given: &Given) {
        let (before, told) = self.unkeyed.get();
        let changed =
            before.is_some_and(|were| were != given.unkeyed && were.min(given.unkeyed) > 0);
        if changed && !told {
            crate::windows::told::now(crate::windows::Told::Unkeyed(
                crate::windows::told::Unkeyed {
                    scene: given.name.as_deref().map(str::to_owned),
                    were: before.unwrap_or(0),
                    are: given.unkeyed,
                },
            ));
        }
        self.unkeyed.set((Some(given.unkeyed), told || changed));
    }
}

impl Component for Staged {
    type Input = Given;
    type Message = ();

    fn create(given: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        Self {
            stage: Stage::new(given.camera, given.unit, given.eye, given.rise),
            unkeyed: std::cell::Cell::new((None, false)),
        }
    }

    fn view(&self, given: &Self::Input, _context: &mut ViewContext<Self>) -> View {
        self.tell_unkeyed(given);
        let half = AROUND / 2.0;
        // Where no stage stands the room is not known: the eye stands where it does then.
        let seen = Seen::new(given.camera, given.unit)
            .seen_from(Some(given.eye.pixels(0.0, given.unit)))
            .oblique(given.rise);
        let (mut under, mut over) = (Vec::new(), Vec::new());
        for flat in &given.flats {
            // A canvas alone lets a thing be larger than its room uncut.
            let thing = Grid::new()
                .width(AROUND)
                .height(AROUND)
                .canvas_left(-half)
                .canvas_top(-half)
                .is_hit_test_visible(!flat.passes)
                .children([flat.drawn.clone()])
                .setting(Stood {
                    stage: self.stage.clone(),
                    place: flat.place,
                    stance: flat.stance,
                    size: flat.size,
                    scaled: flat.scaled,
                    forward: flat.forward,
                    gives: flat.gives,
                    seen,
                });
            let keyed = KeyedView::new(flat.key.clone(), thing);
            if flat.under {
                under.push(keyed);
            } else {
                over.push(keyed);
            }
        }
        let (left, top, right, bottom) = given.clear;
        let room = Thickness::new(left, top, right, bottom);
        let centre = |things: Vec<KeyedView>| -> View {
            Canvas::new()
                .width(0.0)
                .height(0.0)
                .margin(room)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .keyed_children(things)
                .setting(OneStop)
        };
        let mut layers = vec![KeyedView::new("under", centre(under))];
        if let Some(stage) = &self.stage {
            layers.push(KeyedView::new(
                "solids",
                Border::new()
                    .margin(room)
                    .is_hit_test_visible(false)
                    .setting(Bodies {
                        stage: Rc::clone(stage),
                        given: Rc::clone(&given.bodies),
                        lamps: Rc::clone(&given.lamps),
                        around: given.around,
                    }),
            ));
        }
        layers.push(KeyedView::new("over", centre(over)));
        let ground = Grid::new().keyed_children(layers);
        match &self.stage {
            Some(stage) => ground.setting(Ground {
                stage: Rc::clone(stage),
                camera: given.camera,
                told: given.told.clone(),
                still: given.still,
                crosses: given.crosses,
                clear: given.clear,
                eye: given.eye,
                rests: given.rests,
                reach: given.reach,
                viewed: given.viewed.clone(),
                arrived: given.arrived.clone(),
                brought: given.brought,
                name: given.name.clone(),
                frames: given.frames,
                rise: given.rise,
                span: given.span.clone(),
            }),
            None => ground.into(),
        }
    }
}
