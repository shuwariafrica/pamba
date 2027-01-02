//! The words of every lit scene, written once each into one picture that the chip reads.
//!
//! Windows' own text layout breaks and shapes a run of words, as it does for every other word
//! in the window, and Windows' own drawing of text writes it, in its colour, into a room of
//! the picture ([`Shelves`] says where). From then on the run is four corners that read that
//! room point for point: a scene of three hundred labels is one drawing, and a label that
//! stands as it stood costs nothing.
//!
//! All of it lives on the thread that draws. A run is told from another by its words, its
//! letters, its colour and the room it is laid out in, at the size of the screen's own points:
//! the same words at another scale are another run.

#![allow(
    unsafe_code,
    reason = "Direct2D and DirectWrite are called through COM alone: each call is given what its own page asks"
)]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "Direct2D takes its sizes as floats and Direct3D its own as 32 bits"
)]

use std::collections::HashMap;

use windows_core::{HRESULT, Interface as _, Result};

use super::bindings as b;
use crate::logic::marks::{Across, Shelves, Words};

/// How many points the picture of words is across and down.
const SIDE: u32 = 2048;

/// Windows' own word for a failure it says no more of.
const E_FAIL: HRESULT = HRESULT(-2_147_467_259);

fn failed() -> windows_core::Error {
    windows_core::Error::from(E_FAIL)
}

/// The letters a run is written in, and how it is laid out in its room.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Letters {
    face: String,
    /// How high they are in the screen's own points, in sixty-fourths of one.
    size: u32,
    weight: u16,
    slanted: bool,
    wraps: bool,
    trims: bool,
    across: Across,
}

/// One run as it is written: its words, its letters, its colour, and the room it is laid out
/// in, in the screen's own points.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Run {
    text: String,
    letters: Letters,
    colour: [u8; 4],
    room: (u32, u32),
}

/// Why a run has no room: the picture is full, and everything in it is to be written anew.
pub(super) struct Full;

/// The picture of words and what writes into it.
pub(super) struct Inks {
    writes: b::IDWriteFactory,
    onto: b::ID2D1RenderTarget,
    brush: b::ID2D1SolidColorBrush,
    _picture: b::ID3D11Texture2D,
    pub(super) reads: b::ID3D11ShaderResourceView,
    shelves: Shelves,
    held: HashMap<Run, (u32, u32, u32, u32)>,
    formats: HashMap<Letters, b::IDWriteTextFormat>,
    /// What is still to be written, each with where it lies, in the order it was asked.
    asked: std::collections::VecDeque<(Run, (u32, u32))>,
    /// How many runs are written for one picture: as many as the computer writes in the
    /// time a picture can spare, reckoned anew from each writing.
    most: usize,
}

/// How long the writing of words may hold one picture up, in seconds: a camera on its way is
/// drawn as often as the screen shows a picture, and words that are new come over the next
/// few pictures where the computer writes slowly.
const SPARE: f64 = 0.005;

/// How much wider than its room a run that ends in an ellipsis is laid out, in the screen's
/// points.
///
/// Its room is as wide as Windows' own text measured the same words, and the two measure a
/// letter's width to within a part of a point of each other. A word that filled its room
/// exactly was then cut: a table's "12" stood on its top as "1…". What truly passes its room
/// still ends in an ellipsis.
fn to_spare(letters: &Letters) -> f32 {
    if letters.trims && !letters.wraps {
        2.0
    } else {
        0.0
    }
}

impl Inks {
    /// The picture, empty, on `device`.
    pub(super) fn made(device: &b::ID3D11Device) -> Result<Self> {
        let asked = b::D3D11_TEXTURE2D_DESC {
            Width: SIDE,
            Height: SIDE,
            MipLevels: 1,
            ArraySize: 1,
            Format: b::DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: b::DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: b::D3D11_USAGE_DEFAULT,
            BindFlags: (b::D3D11_BIND_RENDER_TARGET | b::D3D11_BIND_SHADER_RESOURCE) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let (mut picture, mut reads) = (None, None);
        // SAFETY: the picture is asked with a whole description, and read as its own kind.
        let (picture, reads) = unsafe {
            device
                .CreateTexture2D(&raw const asked, None, Some(&raw mut picture))
                .ok()?;
            let picture: b::ID3D11Texture2D = picture.ok_or_else(failed)?;
            device
                .CreateShaderResourceView(&picture, None, Some(&raw mut reads))
                .ok()?;
            (picture, reads.ok_or_else(failed)?)
        };
        let mut drawing = core::ptr::null_mut();
        let (draws, lays) = (b::ID2D1Factory::IID, b::IDWriteFactory::IID);
        // SAFETY: the factory asked for is the one the place written to is read as.
        let drawing: b::ID2D1Factory = unsafe {
            b::D2D1CreateFactory(
                b::D2D1_FACTORY_TYPE_SINGLE_THREADED,
                &raw const draws,
                None,
                &raw mut drawing,
            )
            .ok()?;
            if drawing.is_null() {
                return Err(failed());
            }
            b::ID2D1Factory::from_raw(drawing)
        };
        let surface: b::IDXGISurface = picture.cast()?;
        let onto_as = b::D2D1_RENDER_TARGET_PROPERTIES {
            r#type: b::D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: b::D2D1_PIXEL_FORMAT {
                format: b::DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: b::D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            // The screen's own points: a run is written at the size it is shown.
            dpiX: 96.0,
            dpiY: 96.0,
            usage: b::D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: b::D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let nothing = b::D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        // SAFETY: the surface is the picture's own, the description whole, the colour kept
        // until each call is over.
        let (onto, brush, writes) = unsafe {
            let onto = drawing.CreateDxgiSurfaceRenderTarget(&surface, &raw const onto_as)?;
            // A word over a scene has no one ground behind it to be smoothed against.
            onto.SetTextAntialiasMode(b::D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            onto.BeginDraw();
            onto.Clear(Some(&raw const nothing));
            onto.EndDraw(None, None).ok()?;
            let brush = onto.CreateSolidColorBrush(&raw const nothing, None)?;
            let writes: b::IDWriteFactory =
                b::DWriteCreateFactory(b::DWRITE_FACTORY_TYPE_SHARED, &raw const lays)?.cast()?;
            (onto, brush, writes)
        };
        Ok(Self {
            writes,
            onto,
            brush,
            _picture: picture,
            reads,
            shelves: Shelves::new(SIDE, SIDE),
            held: HashMap::new(),
            formats: HashMap::new(),
            asked: std::collections::VecDeque::new(),
            most: 48,
        })
    }

    /// Where `words`, laid out in a room `room` effective pixels wide and high, lie in the
    /// picture where an effective pixel is `scale` of the screen's points: the left, top,
    /// width and height of their room there. A run not yet written is given its room and
    /// written by the next [`write`](Self::write). None for words that show nothing.
    pub(super) fn lie(
        &mut self,
        words: &Words,
        room: (f64, f64),
        scale: f64,
    ) -> core::result::Result<Option<(u32, u32, u32, u32)>, Full> {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        let points = |of: f64| (of * scale).ceil().clamp(0.0, f64::from(SIDE)) as u32;
        let (wide, high) = (points(room.0), points(room.1));
        if words.text.is_empty() || wide == 0 || high == 0 {
            return Ok(None);
        }
        let part = |of: f64| (of.clamp(0.0, 1.0) * 255.0).round() as u8;
        let [red, green, blue, solid] = words.colour;
        let run = Run {
            text: words.text.clone(),
            letters: Letters {
                face: words.face.clone(),
                size: (words.size * scale * 64.0)
                    .round()
                    .clamp(1.0, 64.0 * 1024.0) as u32,
                weight: words.weight,
                slanted: words.slanted,
                wraps: words.wraps,
                trims: words.trims,
                across: words.across,
            },
            colour: [part(red), part(green), part(blue), part(solid)],
            room: (wide, high),
        };
        if let Some(lies) = self.held.get(&run) {
            return Ok(Some(*lies));
        }
        // A point about each run that nothing is written into: no run reads its neighbour
        // where the two are read between their points.
        let Some((left, top)) = self.shelves.take(wide + 1, high + 1) else {
            return Err(Full);
        };
        let lies = (left, top, wide, high);
        self.held.insert(run.clone(), lies);
        self.asked.push_back((run, (left, top)));
        Ok(Some(lies))
    }

    /// Lets go of every run: the picture is empty again.
    pub(super) fn empty(&mut self) -> Result<()> {
        self.shelves.clear();
        self.held.clear();
        self.asked.clear();
        let nothing = b::D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        // SAFETY: the colour is kept until the call is over.
        unsafe {
            self.onto.BeginDraw();
            self.onto.Clear(Some(&raw const nothing));
            self.onto.EndDraw(None, None).ok()
        }
    }

    /// The side of the picture, for a place in it to be said as a share of it.
    pub(super) const fn side() -> f64 {
        SIDE as f64
    }

    /// The letters of a run as Windows' text layout takes them.
    fn format(&mut self, letters: &Letters) -> Result<b::IDWriteTextFormat> {
        if let Some(held) = self.formats.get(letters) {
            return Ok(held.clone());
        }
        let face: Vec<u16> = letters.face.encode_utf16().chain([0]).collect();
        let locale: [u16; 1] = [0];
        // SAFETY: both names end in a nought and are kept until the call is over; each
        // setting is given a value of its own kind.
        let format = unsafe {
            let format = self.writes.CreateTextFormat(
                face.as_ptr(),
                None::<&b::IDWriteFontCollection>,
                b::DWRITE_FONT_WEIGHT::from(letters.weight.clamp(1, 999)),
                if letters.slanted {
                    b::DWRITE_FONT_STYLE_ITALIC
                } else {
                    b::DWRITE_FONT_STYLE_NORMAL
                },
                b::DWRITE_FONT_STRETCH_NORMAL,
                letters.size as f32 / 64.0,
                locale.as_ptr(),
            )?;
            format
                .SetWordWrapping(if letters.wraps {
                    b::DWRITE_WORD_WRAPPING_WRAP
                } else {
                    b::DWRITE_WORD_WRAPPING_NO_WRAP
                })
                .ok()?;
            format
                .SetTextAlignment(match letters.across {
                    Across::Start => b::DWRITE_TEXT_ALIGNMENT_LEADING,
                    Across::Middle => b::DWRITE_TEXT_ALIGNMENT_CENTER,
                    Across::End => b::DWRITE_TEXT_ALIGNMENT_TRAILING,
                })
                .ok()?;
            if letters.trims {
                let sign = self.writes.CreateEllipsisTrimmingSign(&format)?;
                let trimmed = b::DWRITE_TRIMMING {
                    granularity: b::DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                format.SetTrimming(&raw const trimmed, &sign).ok()?;
            }
            // Letters drawn for their size, as the window's other words are: a family that
            // has a cut for small sizes and one for large gives each run its own.
            if let Ok(newer) = format.cast::<b::IDWriteTextFormat3>() {
                let _ = newer.SetAutomaticFontAxes(b::DWRITE_AUTOMATIC_FONT_AXES_OPTICAL_SIZE);
            }
            format
        };
        self.formats.insert(letters.clone(), format.clone());
        Ok(format)
    }

    /// Whether runs that were given a room are still to be written: a room nothing is written
    /// into yet shows nothing, and the picture that shows it is drawn again.
    pub(super) fn owes(&self) -> bool {
        !self.asked.is_empty()
    }

    /// What the last writing took, by which the next one is given as many runs as a picture
    /// can spare the time for.
    pub(super) fn took(&mut self, wrote: usize, lasted: std::time::Duration) {
        let lasted = lasted.as_secs_f64().max(1e-5);
        let fit = (wrote.max(1) as f64 * SPARE / lasted).round();
        self.most = (fit as usize).clamp(4, 512);
    }

    /// Writes the runs that were given a room and not yet written, the first asked first, as
    /// many as a picture can spare the time for. Says how many were written: Windows' drawing
    /// of text leaves the device set as it pleases, and whoever draws after it sets everything
    /// it draws by anew.
    pub(super) fn write(&mut self) -> Result<usize> {
        if self.asked.is_empty() {
            return Ok(0);
        }
        let many = self.most.min(self.asked.len());
        let asked: Vec<(Run, (u32, u32))> = self.asked.drain(..many).collect();
        let mut laid = Vec::with_capacity(asked.len());
        for (run, at) in asked {
            let format = self.format(&run.letters)?;
            let text: Vec<u16> = run.text.encode_utf16().collect();
            // SAFETY: the words are given with their own length and kept until the call is
            // over.
            let layout = unsafe {
                self.writes.CreateTextLayout(
                    text.as_ptr(),
                    text.len() as u32,
                    &format,
                    run.room.0 as f32 + to_spare(&run.letters),
                    run.room.1 as f32,
                )?
            };
            laid.push((layout, run, at));
        }
        // SAFETY: every layout, colour and rectangle is kept until the call that takes it is
        // over, and each clip that is pushed is taken off again.
        unsafe {
            self.onto.BeginDraw();
            for (layout, run, (left, top)) in &laid {
                let [red, green, blue, solid] = run.colour.map(|part| f32::from(part) / 255.0);
                let colour = b::D2D1_COLOR_F {
                    r: red,
                    g: green,
                    b: blue,
                    a: solid,
                };
                self.brush.SetColor(&raw const colour);
                let room = b::D2D1_RECT_F {
                    left: *left as f32,
                    top: *top as f32,
                    right: (left + run.room.0) as f32,
                    bottom: (top + run.room.1) as f32,
                };
                self.onto
                    .PushAxisAlignedClip(&raw const room, b::D2D1_ANTIALIAS_MODE_ALIASED);
                self.onto.DrawTextLayout(
                    windows_numerics::Vector2 {
                        // What is spared lies evenly about a run in the middle of its room, and
                        // before one that ends at its edge: the letters stand where they did.
                        x: *left as f32
                            - to_spare(&run.letters)
                                * match run.letters.across {
                                    Across::Start => 0.0,
                                    Across::Middle => 0.5,
                                    Across::End => 1.0,
                                },
                        y: *top as f32,
                    },
                    layout,
                    &self.brush,
                    b::D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                );
                self.onto.PopAxisAlignedClip();
            }
            self.onto.EndDraw(None, None).ok()?;
        }
        Ok(laid.len())
    }
}
