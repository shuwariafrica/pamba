//! A picture whose bytes came from outside the program, read and decoded.
//!
//! PNG, JPEG and WebP are read, each by a decoder that holds no unsafe code. A picture's size is
//! read from its header and refused there when it is larger than [`Picture::MOST_EDGE`] on a side
//! or [`Picture::MOST_PIXELS`] in all, before a pixel is decoded or a buffer for them is made. A
//! picture is decoded to the size it is shown at, never larger than its own, so that one shown
//! small holds only what is shown of it.

use std::error::Error;
use std::fmt;
use std::io::Cursor;
use std::sync::LazyLock;
use std::time::Duration;

use image_webp::{LoopCount, WebPDecoder};
use pamba_host::processes::Unanswered;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

mod confined;

pub use confined::ConfinedFrames;
pub(crate) use confined::{FRAMES, TASK};

/// The most bytes a decoder may take for its own work on one picture, beside the pixels it
/// gives: the pixels of the largest picture read, four bytes each, once again.
const WORK: usize = 4 << 26;

/// The way a picture's bytes are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    /// Portable Network Graphics.
    Png,
    /// JPEG.
    Jpeg,
    /// WebP.
    WebP,
}

impl Format {
    /// The format `bytes` are written in, by the signature they begin with, or `None` where they
    /// begin with none of the three.
    ///
    /// ```
    /// use pamba_windows::logic::Format;
    ///
    /// assert_eq!(Format::of(b"\x89PNG\r\n\x1a\n"), Some(Format::Png));
    /// assert_eq!(Format::of(b"GIF89a"), None);
    /// ```
    #[must_use]
    pub fn of(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else if bytes.get(..4) == Some(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            Some(Self::WebP)
        } else {
            None
        }
    }

    /// The extension a file of the format is named with, without its dot.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::WebP => "webp",
        }
    }

    /// The media type of the format.
    #[must_use]
    pub fn media_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::WebP => "image/webp",
        }
    }
}

/// What a picture's header says of it: its format, and its size as it stands, turned as its
/// writer asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    format: Format,
    width: u32,
    height: u32,
    moving: bool,
}

impl Header {
    /// Reads the header of the picture `bytes` hold, decoding no pixel.
    ///
    /// # Errors
    ///
    /// [`Undecoded`] where the bytes are of no format read here, the picture is larger than is
    /// read, or its header is not as its format writes one.
    pub fn read(bytes: &[u8]) -> Result<Self, Undecoded> {
        let format = Format::of(bytes).ok_or(Undecoded::Unknown)?;
        let (stored, turn, moving) = match format {
            Format::Png => {
                let reader = png_reader(bytes)?;
                let info = reader.info();
                (
                    (info.width, info.height),
                    turn_of(info.exif_metadata.as_deref()),
                    info.animation_control.is_some(),
                )
            }
            Format::Jpeg => {
                let (decoder, size) = jpeg_decoder(bytes)?;
                (size, turn_of(decoder.exif().map(Vec::as_slice)), false)
            }
            Format::WebP => {
                let mut decoder = webp_decoder(bytes)?;
                let turn = turn_of(decoder.exif_metadata().ok().flatten().as_deref());
                (decoder.dimensions(), turn, decoder.is_animated())
            }
        };
        let (width, height) = turn.size(stored);
        Ok(Self {
            format,
            width,
            height,
            moving,
        })
    }

    /// The way the picture is written.
    #[must_use]
    pub fn format(&self) -> Format {
        self.format
    }

    /// Its width in pixels, as it stands.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Its height in pixels, as it stands.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Whether it moves: an animated PNG or WebP. [`Picture::decode`] gives its first frame, and
    /// [`Frames`] plays it.
    #[must_use]
    pub fn moving(&self) -> bool {
        self.moving
    }
}

/// The most a picture is decoded to, in pixels: it keeps its shape, and is made smaller to fit,
/// never larger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fit {
    width: u32,
    height: u32,
}

impl Fit {
    /// The picture at its own size.
    pub const OWN: Self = Self {
        width: u32::MAX,
        height: u32::MAX,
    };

    /// No wider than `width` and no taller than `height`; each is taken as at least one.
    #[must_use]
    pub fn within(width: u32, height: u32) -> Self {
        Self {
            width: width.max(1),
            height: height.max(1),
        }
    }

    /// The size a picture of `width` by `height` is decoded to.
    fn of(self, width: u32, height: u32) -> (u32, u32) {
        if width <= self.width && height <= self.height {
            return (width, height);
        }
        let scale = (f64::from(self.width) / f64::from(width))
            .min(f64::from(self.height) / f64::from(height));
        (shrunk(width, scale), shrunk(height, scale))
    }
}

/// A side of `side` pixels at `scale`, below one, kept to at least one pixel.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the product lies between zero and `side`, a `u32`"
)]
fn shrunk(side: u32, scale: f64) -> u32 {
    ((f64::from(side) * scale).round() as u32).clamp(1, side)
}

/// A decoded picture: its pixels in rows from the top, each from the left, four bytes to a pixel
/// in the order blue, green, red, alpha, each colour already multiplied by its alpha, as Windows
/// draws them.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    format: Format,
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Picture {
    /// The most pixels a side of a picture read here may have.
    pub const MOST_EDGE: u32 = 16_384;

    /// The most pixels a picture read here may have in all: a 64-megapixel camera's whole frame.
    pub const MOST_PIXELS: u64 = 1 << 26;

    /// Decodes the picture `bytes` hold, turned as its writer asked, to `fit`; an animated
    /// picture's first frame.
    ///
    /// ```
    /// use pamba_windows::logic::{Fit, Picture, Undecoded};
    ///
    /// assert_eq!(Picture::decode(b"not a picture", Fit::OWN), Err(Undecoded::Unknown));
    /// ```
    ///
    /// # Errors
    ///
    /// [`Undecoded`] where the bytes are of no format read here, the picture is larger than is
    /// read, its bytes are not as its format writes them, or no memory is left for its pixels.
    pub fn decode(bytes: &[u8], fit: Fit) -> Result<Self, Undecoded> {
        let format = Format::of(bytes).ok_or(Undecoded::Unknown)?;
        let decoded = match format {
            Format::Png => decode_png(bytes)?,
            Format::Jpeg => decode_jpeg(bytes)?,
            Format::WebP => decode_webp(bytes)?,
        };
        Self::shown(format, &decoded, fit)
    }

    /// The picture `decoded` holds, as it stands, at `fit`.
    fn shown(format: Format, decoded: &Decoded, fit: Fit) -> Result<Self, Undecoded> {
        let (width, height) = decoded.turn.size((decoded.width, decoded.height));
        let (width, height) = fit.of(width, height);
        let pixels = decoded
            .shown(width, height)
            .ok_or(Undecoded::NoRoom(format))?;
        Ok(Self {
            format,
            width,
            height,
            pixels,
        })
    }

    /// The way the picture's bytes were written.
    #[must_use]
    pub fn format(&self) -> Format {
        self.format
    }

    /// Its width in pixels, as decoded.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Its height in pixels, as decoded.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Its pixels.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Its pixels, taken.
    #[must_use]
    pub fn into_pixels(self) -> Vec<u8> {
        self.pixels
    }
}

impl fmt::Debug for Picture {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Picture")
            .field("format", &self.format)
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

/// The least a moving picture's frame stands: one written to stand 10 ms or less stands this long,
/// as Chromium and Firefox show it, so that it moves as its sender saw it move.
const LEAST_STAND: Duration = Duration::from_millis(100);

/// How long a frame written to stand `written` stands.
fn standing(written: Duration) -> Duration {
    if written <= Duration::from_millis(10) {
        LEAST_STAND
    } else {
        written
    }
}

/// One frame of a picture, as it stands, with how long it stands before the next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    picture: Picture,
    stands: Duration,
}

impl Frame {
    /// The frame's picture.
    #[must_use]
    pub fn picture(&self) -> &Picture {
        &self.picture
    }

    /// The frame's picture, taken from it.
    #[must_use]
    pub fn into_picture(self) -> Picture {
        self.picture
    }

    /// How long it stands before the next frame. A frame written to stand 10 ms or less stands
    /// 100 ms; a still picture's one frame stands nought, and the last frame given stands on.
    #[must_use]
    pub fn stands(&self) -> Duration {
        self.stands
    }
}

/// A picture's frames, each decoded to its fit as it is asked for.
///
/// A still picture gives one frame. A moving one gives its frames in order, then again from the
/// first, as many times as it is written to play or without end, so that whoever shows it stops
/// asking when it is no longer seen. A frame that does not decode is given as the error, and ends
/// them.
pub struct Frames<B: AsRef<[u8]>> {
    bytes: B,
    format: Format,
    fit: Fit,
    plays: Plays,
    state: State<B>,
}

/// How many plays of a moving picture are left, the one under way among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Plays {
    Endless,
    Left(u32),
}

// `png::Reader` bounds its reader in its own type, so every type holding one carries the bound.
enum State<B: AsRef<[u8]>> {
    Still(Option<Picture>),
    WebP {
        decoder: WebPDecoder<Cursor<B>>,
        canvas: Decoded,
    },
    Png(Box<Apng<B>>),
    Ended,
}

impl<B: AsRef<[u8]> + Clone> Frames<B> {
    /// The frames of the picture `bytes` hold, turned as its writer asked, each decoded to `fit`
    /// as it is asked for; a still picture's one frame is decoded here.
    ///
    /// # Errors
    ///
    /// [`Undecoded`] where the bytes are of no format read here, the picture is larger than is
    /// read, its header is not as its format writes one, no memory is left for its pixels, or,
    /// for a still picture, its bytes are not as its format writes them.
    pub fn decode(bytes: B, fit: Fit) -> Result<Self, Undecoded> {
        let format = Format::of(bytes.as_ref()).ok_or(Undecoded::Unknown)?;
        let moving = match format {
            Format::Jpeg => None,
            Format::Png => {
                Apng::new(bytes.clone())?.map(|(apng, plays)| (plays, State::Png(Box::new(apng))))
            }
            Format::WebP => {
                let mut decoder = webp_decoder(bytes.clone())?;
                if decoder.is_animated() {
                    let plays = match decoder.loop_count() {
                        LoopCount::Forever => Plays::Endless,
                        LoopCount::Times(times) => Plays::Left(u32::from(times.get())),
                    };
                    let canvas = webp_canvas(&mut decoder)?;
                    Some((plays, State::WebP { decoder, canvas }))
                } else {
                    None
                }
            }
        };
        let (plays, state) = match moving {
            Some(moving) => moving,
            None => (
                Plays::Left(1),
                State::Still(Some(Picture::decode(bytes.as_ref(), fit)?)),
            ),
        };
        Ok(Self {
            bytes,
            format,
            fit,
            plays,
            state,
        })
    }

    /// The next frame drawn on the canvas, with how long it was written to stand; `None` at the
    /// end of a play.
    fn step(&mut self) -> Result<Option<Frame>, Undecoded> {
        let (canvas, written) = match &mut self.state {
            State::Still(picture) => {
                return Ok(picture.take().map(|picture| Frame {
                    picture,
                    stands: Duration::ZERO,
                }));
            }
            State::Ended => return Ok(None),
            State::WebP { decoder, canvas } => match decoder.read_frame(&mut canvas.pixels) {
                Ok(milliseconds) => (&*canvas, Duration::from_millis(u64::from(milliseconds))),
                Err(image_webp::DecodingError::NoMoreFrames) => return Ok(None),
                Err(error) => return Err(malformed(Format::WebP)(&error)),
            },
            State::Png(apng) => match apng.next_frame()? {
                Some(written) => (&apng.canvas, written),
                None => return Ok(None),
            },
        };
        Ok(Some(Frame {
            picture: Picture::shown(self.format, canvas, self.fit)?,
            stands: standing(written),
        }))
    }

    /// Begins the next play, where one is left; `false` where none is.
    fn replay(&mut self) -> Result<bool, Undecoded> {
        match self.plays {
            Plays::Left(left) if left <= 1 => return Ok(false),
            Plays::Left(left) => self.plays = Plays::Left(left - 1),
            Plays::Endless => {}
        }
        match &mut self.state {
            State::WebP { decoder, .. } => decoder.reset_animation(),
            State::Png(apng) => apng.restart(self.bytes.clone())?,
            State::Still(_) | State::Ended => return Ok(false),
        }
        Ok(true)
    }
}

impl<B: AsRef<[u8]> + Clone> Iterator for Frames<B> {
    type Item = Result<Frame, Undecoded>;

    fn next(&mut self) -> Option<Self::Item> {
        let next = match self.step() {
            Ok(None) => match self.replay() {
                Ok(true) => self.step(),
                Ok(false) => Ok(None),
                Err(error) => Err(error),
            },
            step => step,
        };
        match next {
            Ok(Some(frame)) => Some(Ok(frame)),
            Ok(None) => {
                self.state = State::Ended;
                None
            }
            Err(error) => {
                self.state = State::Ended;
                Some(Err(error))
            }
        }
    }
}

impl<B: AsRef<[u8]>> fmt::Debug for Frames<B> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Frames")
            .field("format", &self.format)
            .field("fit", &self.fit)
            .field("plays", &self.plays)
            .finish_non_exhaustive()
    }
}

/// Why a picture was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Undecoded {
    /// The bytes are not PNG, JPEG or WebP.
    Unknown,
    /// The picture is larger than [`Picture::MOST_EDGE`] on a side or [`Picture::MOST_PIXELS`]
    /// in all, by its header, and was not decoded.
    TooLarge {
        /// Its format.
        format: Format,
        /// Its width in pixels, as written.
        width: u32,
        /// Its height in pixels, as written.
        height: u32,
    },
    /// The bytes are not as their format writes them, as its decoder said.
    Malformed {
        /// The format their signature named.
        format: Format,
        /// What the decoder said.
        reason: String,
    },
    /// No memory was left for the picture's pixels.
    NoRoom(Format),
    /// The child it was decoded in gave no answer whole, for the reason given.
    Unanswered(Unanswered),
}

impl fmt::Display for Undecoded {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => formatter.write_str("the bytes are not a PNG, JPEG or WebP picture"),
            Self::TooLarge {
                format,
                width,
                height,
            } => write!(
                formatter,
                "the {} picture is {width} by {height} pixels, larger than is read",
                format.extension()
            ),
            Self::Malformed { format, reason } => {
                write!(
                    formatter,
                    "the {} picture is malformed: {reason}",
                    format.extension()
                )
            }
            Self::NoRoom(format) => write!(
                formatter,
                "no memory was left for the {} picture's pixels",
                format.extension()
            ),
            Self::Unanswered(unanswered) => {
                write!(
                    formatter,
                    "the picture's decoding gave no answer: {unanswered}"
                )
            }
        }
    }
}

impl Error for Undecoded {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unanswered(unanswered) => Some(unanswered),
            _ => None,
        }
    }
}

/// Refuses a picture of `width` by `height` that is larger than is read.
fn bounded(format: Format, width: u32, height: u32) -> Result<(), Undecoded> {
    if width == 0 || height == 0 {
        return Err(Undecoded::Malformed {
            format,
            reason: format!("its size is {width} by {height} pixels"),
        });
    }
    if width > Picture::MOST_EDGE
        || height > Picture::MOST_EDGE
        || u64::from(width) * u64::from(height) > Picture::MOST_PIXELS
    {
        return Err(Undecoded::TooLarge {
            format,
            width,
            height,
        });
    }
    Ok(())
}

fn malformed(format: Format) -> impl FnOnce(&dyn fmt::Display) -> Undecoded {
    move |reason| Undecoded::Malformed {
        format,
        reason: reason.to_string(),
    }
}

/// A zeroed buffer of `length` bytes, or `None` where no memory is left for it.
fn zeroed(length: usize) -> Option<Vec<u8>> {
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(length).ok()?;
    buffer.resize(length, 0);
    Some(buffer)
}

fn png_reader<B: AsRef<[u8]>>(bytes: B) -> Result<png::Reader<Cursor<B>>, Undecoded> {
    let wrong = |error: png::DecodingError| malformed(Format::Png)(&error);
    let mut decoder =
        png::Decoder::new_with_limits(Cursor::new(bytes), png::Limits { bytes: WORK });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let info = decoder.read_header_info().map_err(wrong)?;
    bounded(Format::Png, info.width, info.height)?;
    decoder.read_info().map_err(wrong)
}

fn decode_png(bytes: &[u8]) -> Result<Decoded, Undecoded> {
    let wrong = |error: png::DecodingError| malformed(Format::Png)(&error);
    let mut reader = png_reader(bytes)?;
    let turn = turn_of(reader.info().exif_metadata.as_deref());
    past_still_image(&mut reader)?;
    let length = reader
        .output_buffer_size()
        .ok_or(Undecoded::NoRoom(Format::Png))?;
    let mut pixels = zeroed(length).ok_or(Undecoded::NoRoom(Format::Png))?;
    let frame = reader.next_frame(&mut pixels).map_err(wrong)?;
    let layout = png_layout(frame.color_type)?;
    pixels.truncate(frame.buffer_size());
    Ok(Decoded {
        width: frame.width,
        height: frame.height,
        stride: frame.line_size,
        layout,
        turn,
        pixels,
    })
}

/// How a PNG reader set to give eight-bit colour gives a pixel of `color`.
fn png_layout(color: png::ColorType) -> Result<Layout, Undecoded> {
    match color {
        png::ColorType::Grayscale => Ok(Layout::Gray),
        png::ColorType::GrayscaleAlpha => Ok(Layout::GrayAlpha),
        png::ColorType::Rgb => Ok(Layout::Rgb),
        png::ColorType::Rgba => Ok(Layout::Rgba),
        png::ColorType::Indexed => Err(Undecoded::Malformed {
            format: Format::Png,
            reason: "its palette was not expanded".to_owned(),
        }),
    }
}

/// Moves an animated PNG's reader past a still image written apart from its frames, for readers
/// that do not play them, so that the next image read is the first frame played. One with no
/// frames is left at its still image.
fn past_still_image<B: AsRef<[u8]>>(reader: &mut png::Reader<Cursor<B>>) -> Result<(), Undecoded> {
    let info = reader.info();
    if info
        .animation_control
        .is_some_and(|control| control.num_frames > 0)
        && info.frame_control.is_none()
    {
        reader
            .next_frame_info()
            .map_err(|error| malformed(Format::Png)(&error))?;
    }
    Ok(())
}

/// A JPEG decoder over bytes in memory.
type Jpeg<'a> = JpegDecoder<Cursor<&'a [u8]>>;

fn jpeg_decoder(bytes: &[u8]) -> Result<(Jpeg<'_>, (u32, u32)), Undecoded> {
    let wrong = malformed(Format::Jpeg);
    // A JPEG's sides are written in 16 bits: the decoder's own bound is lifted, and the picture is
    // bounded here by its header, as every format is. RGBA is the one form the decoder gives from
    // every colour form it reads, grey and CMYK among them.
    let options = DecoderOptions::default()
        .set_max_width(usize::from(u16::MAX))
        .set_max_height(usize::from(u16::MAX))
        .jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(Cursor::new(bytes), options);
    decoder.decode_headers().map_err(|error| wrong(&error))?;
    let info = decoder.info().ok_or_else(|| Undecoded::Malformed {
        format: Format::Jpeg,
        reason: "it has no frame header".to_owned(),
    })?;
    let size = (u32::from(info.width), u32::from(info.height));
    bounded(Format::Jpeg, size.0, size.1)?;
    Ok((decoder, size))
}

fn decode_jpeg(bytes: &[u8]) -> Result<Decoded, Undecoded> {
    let (mut decoder, (width, height)) = jpeg_decoder(bytes)?;
    let turn = turn_of(decoder.exif().map(Vec::as_slice));
    let layout = match decoder.output_colorspace() {
        Some(ColorSpace::RGBA) => Layout::Rgba,
        Some(ColorSpace::RGB) => Layout::Rgb,
        Some(ColorSpace::Luma) => Layout::Gray,
        Some(ColorSpace::LumaA) => Layout::GrayAlpha,
        other => {
            return Err(Undecoded::Malformed {
                format: Format::Jpeg,
                reason: format!("its colours are given as {other:?}"),
            });
        }
    };
    let length = decoder
        .output_buffer_size()
        .ok_or(Undecoded::NoRoom(Format::Jpeg))?;
    let mut pixels = zeroed(length).ok_or(Undecoded::NoRoom(Format::Jpeg))?;
    decoder
        .decode_into(&mut pixels)
        .map_err(|error| malformed(Format::Jpeg)(&error))?;
    Ok(Decoded {
        width,
        height,
        stride: usize::try_from(width)
            .unwrap_or(usize::MAX)
            .saturating_mul(layout.bytes()),
        layout,
        turn,
        pixels,
    })
}

fn webp_decoder<B: AsRef<[u8]>>(bytes: B) -> Result<WebPDecoder<Cursor<B>>, Undecoded> {
    let mut decoder =
        WebPDecoder::new(Cursor::new(bytes)).map_err(|error| malformed(Format::WebP)(&error))?;
    let (width, height) = decoder.dimensions();
    bounded(Format::WebP, width, height)?;
    decoder.set_memory_limit(WORK);
    Ok(decoder)
}

fn decode_webp(bytes: &[u8]) -> Result<Decoded, Undecoded> {
    let mut decoder = webp_decoder(bytes)?;
    let turn = turn_of(decoder.exif_metadata().ok().flatten().as_deref());
    let (width, height) = decoder.dimensions();
    let layout = if decoder.has_alpha() {
        Layout::Rgba
    } else {
        Layout::Rgb
    };
    let length = decoder
        .output_buffer_size()
        .ok_or(Undecoded::NoRoom(Format::WebP))?;
    let mut pixels = zeroed(length).ok_or(Undecoded::NoRoom(Format::WebP))?;
    decoder
        .read_image(&mut pixels)
        .map_err(|error| malformed(Format::WebP)(&error))?;
    Ok(Decoded {
        width,
        height,
        stride: usize::try_from(width)
            .unwrap_or(usize::MAX)
            .saturating_mul(layout.bytes()),
        layout,
        turn,
        pixels,
    })
}

/// How a decoder gives a pixel's bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    Gray,
    GrayAlpha,
    Rgb,
    Rgba,
}

impl Layout {
    fn bytes(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }

    /// A pixel's red, green, blue and alpha, from its bytes.
    fn rgba(self, pixel: &[u8]) -> [u8; 4] {
        let at = |index: usize| pixel.get(index).copied().unwrap_or(0);
        match self {
            Self::Gray => [at(0), at(0), at(0), 255],
            Self::GrayAlpha => [at(0), at(0), at(0), at(1)],
            Self::Rgb => [at(0), at(1), at(2), 255],
            Self::Rgba => [at(0), at(1), at(2), at(3)],
        }
    }
}

/// How a picture's stored pixels are turned to stand as its writer asked: EXIF's orientation, one
/// to eight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Turn(u16);

impl Turn {
    /// Whether the picture's sides change places.
    fn crosswise(self) -> bool {
        self.0 >= 5
    }

    /// The size of a picture stored at `stored`, as it stands.
    fn size(self, (width, height): (u32, u32)) -> (u32, u32) {
        if self.crosswise() {
            (height, width)
        } else {
            (width, height)
        }
    }

    /// The stored pixel shown at `(x, y)` of a picture stored `width` by `height`.
    fn stored(self, (x, y): (u32, u32), (width, height): (u32, u32)) -> (u32, u32) {
        let right = |at: u32| width.saturating_sub(1).saturating_sub(at);
        let bottom = |at: u32| height.saturating_sub(1).saturating_sub(at);
        match self.0 {
            2 => (right(x), y),
            3 => (right(x), bottom(y)),
            4 => (x, bottom(y)),
            5 => (y, x),
            6 => (y, bottom(x)),
            7 => (right(y), bottom(x)),
            8 => (right(y), x),
            _ => (x, y),
        }
    }
}

/// The turn EXIF's `exif` asks for, or none where it names none: TIFF's header and its first
/// directory's orientation entry, with or without the `Exif` marker before them.
fn turn_of(exif: Option<&[u8]>) -> Turn {
    exif.and_then(|exif| {
        let tiff = exif.strip_prefix(b"Exif\0\0").unwrap_or(exif);
        let big = match tiff.get(..4)? {
            b"MM\0*" => true,
            b"II*\0" => false,
            _ => return None,
        };
        let word = |at: usize| -> Option<u16> {
            let bytes: [u8; 2] = tiff.get(at..at.checked_add(2)?)?.try_into().ok()?;
            Some(if big {
                u16::from_be_bytes(bytes)
            } else {
                u16::from_le_bytes(bytes)
            })
        };
        let long = |at: usize| -> Option<usize> {
            let bytes: [u8; 4] = tiff.get(at..at.checked_add(4)?)?.try_into().ok()?;
            usize::try_from(if big {
                u32::from_be_bytes(bytes)
            } else {
                u32::from_le_bytes(bytes)
            })
            .ok()
        };
        let directory = long(4)?;
        let entries = word(directory)?;
        (0..usize::from(entries)).find_map(|entry| {
            let at = directory
                .checked_add(2)?
                .checked_add(entry.checked_mul(12)?)?;
            // Tag 0x0112, a SHORT (type 3) of count 1, whose value stands first in its four bytes.
            (word(at)? == 0x0112 && word(at + 2)? == 3)
                .then(|| word(at + 8))
                .flatten()
                .filter(|turn| (1..=8).contains(turn))
        })
    })
    .map_or(Turn(1), Turn)
}

/// A picture's pixels as its decoder gave them.
struct Decoded {
    width: u32,
    height: u32,
    stride: usize,
    layout: Layout,
    turn: Turn,
    pixels: Vec<u8>,
}

/// What a byte of sRGB colour is in linear light, from nought to one.
static LINEAR: LazyLock<[f32; 256]> = LazyLock::new(|| {
    let mut table = [0.0; 256];
    for (byte, linear) in (0_u8..=255).zip(table.iter_mut()) {
        let encoded = f32::from(byte) / 255.0;
        *linear = if encoded <= 0.040_45 {
            encoded / 12.92
        } else {
            ((encoded + 0.055) / 1.055).powf(2.4)
        };
    }
    table
});

/// What the sRGB byte `byte` is in linear light, from nought to one.
fn linear(byte: u8) -> f32 {
    LINEAR.get(usize::from(byte)).copied().unwrap_or(0.0)
}

/// A linear-light value from nought to one, in sRGB, from nought to one.
fn encoded(linear: f32) -> f32 {
    if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    }
}

/// `colour` multiplied by `alpha`, each a byte, rounded.
fn premultiplied(colour: u8, alpha: u8) -> u8 {
    u8::try_from((u32::from(colour) * u32::from(alpha) + 127) / 255).unwrap_or(u8::MAX)
}

/// A value from nought to one as a byte.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is clamped to a byte's range first"
)]
fn byte(value: f32) -> u8 {
    (value * 255.0).round().clamp(0.0, 255.0) as u8
}

impl Decoded {
    /// The stored pixel at `(x, y)`: red, green, blue and alpha.
    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let bytes = self.layout.bytes();
        let start = usize::try_from(y)
            .ok()
            .and_then(|y| y.checked_mul(self.stride))
            .zip(usize::try_from(x).ok().and_then(|x| x.checked_mul(bytes)))
            .and_then(|(row, column)| row.checked_add(column));
        start
            .and_then(|start| self.pixels.get(start..start.checked_add(bytes)?))
            .map_or([0; 4], |pixel| self.layout.rgba(pixel))
    }

    /// The pixels shown at `width` by `height`, turned, in Windows' premultiplied blue, green,
    /// red and alpha; or `None` where no memory is left for them.
    fn shown(&self, width: u32, height: u32) -> Option<Vec<u8>> {
        let (full_width, full_height) = self.turn.size((self.width, self.height));
        if (width, height) == (full_width, full_height) {
            self.whole()
        } else {
            self.averaged(width, height)
        }
    }

    /// Every pixel, turned, each colour multiplied by its alpha as it is written.
    fn whole(&self) -> Option<Vec<u8>> {
        let (width, height) = self.turn.size((self.width, self.height));
        let length = usize::try_from(u64::from(width) * u64::from(height) * 4).ok()?;
        let mut out = Vec::new();
        out.try_reserve_exact(length).ok()?;
        for y in 0..height {
            for x in 0..width {
                let (sx, sy) = self.turn.stored((x, y), (self.width, self.height));
                let [red, green, blue, alpha] = self.at(sx, sy);
                out.extend_from_slice(&[
                    premultiplied(blue, alpha),
                    premultiplied(green, alpha),
                    premultiplied(red, alpha),
                    alpha,
                ]);
            }
        }
        Some(out)
    }

    /// The picture made smaller to `width` by `height` as it stands: each pixel shown is the mean,
    /// in linear light and weighted by alpha, of the stored pixels it covers, part pixels by the
    /// part covered.
    fn averaged(&self, width: u32, height: u32) -> Option<Vec<u8>> {
        // The stored picture is averaged to the size it takes before it is turned, so that the
        // work is over the stored rows, then the few pixels shown are turned.
        let (stored_width, stored_height) = self.turn.size((width, height));
        let columns = spans(self.width, stored_width);
        let mut rows: Vec<Vec<(usize, f32)>> = Vec::new();
        rows.try_reserve_exact(usize::try_from(self.height).ok()?)
            .ok()?;
        rows.resize(usize::try_from(self.height).ok()?, Vec::new());
        for (shown, span) in spans(self.height, stored_height).into_iter().enumerate() {
            for (y, weight) in span {
                rows.get_mut(usize::try_from(y).ok()?)?
                    .push((shown, weight));
            }
        }
        let across = usize::try_from(stored_width).ok()?;
        let cells = across.checked_mul(usize::try_from(stored_height).ok()?)?;
        let mut sums = Vec::new();
        sums.try_reserve_exact(cells).ok()?;
        sums.resize(cells, [0.0_f32; 4]);
        // One stored row at a time is averaged across, then added to each row shown it falls in.
        let mut row_sums = vec![[0.0_f32; 4]; across];
        for (y, parts) in (0..self.height).zip(&rows) {
            if parts.is_empty() {
                continue;
            }
            for (column, sum) in columns.iter().zip(row_sums.iter_mut()) {
                *sum = [0.0; 4];
                for &(x, weight) in column {
                    let [red, green, blue, alpha] = self.at(x, y);
                    let alpha = f32::from(alpha) / 255.0;
                    let covered = weight * alpha;
                    let [red_sum, green_sum, blue_sum, alpha_sum] = sum;
                    *red_sum += linear(red) * covered;
                    *green_sum += linear(green) * covered;
                    *blue_sum += linear(blue) * covered;
                    *alpha_sum += covered;
                }
            }
            for &(shown, weight) in parts {
                let start = shown.checked_mul(across)?;
                let cells = sums.get_mut(start..start.checked_add(across)?)?;
                for (cell, sum) in cells.iter_mut().zip(&row_sums) {
                    for (total, part) in cell.iter_mut().zip(sum) {
                        *total += part * weight;
                    }
                }
            }
        }
        let length = cells.checked_mul(4)?;
        let mut out = Vec::new();
        out.try_reserve_exact(length).ok()?;
        for y in 0..height {
            for x in 0..width {
                let (sx, sy) = self.turn.stored((x, y), (stored_width, stored_height));
                let at = usize::try_from(sy)
                    .ok()?
                    .checked_mul(across)?
                    .checked_add(usize::try_from(sx).ok()?)?;
                let [red, green, blue, alpha] = sums.get(at).copied().unwrap_or([0.0; 4]);
                if alpha <= 0.0 {
                    out.extend_from_slice(&[0; 4]);
                    continue;
                }
                let alpha = byte(alpha);
                let shown = |linear: f32| {
                    premultiplied(
                        byte(encoded((linear / f32::from(alpha) * 255.0).min(1.0))),
                        alpha,
                    )
                };
                out.extend_from_slice(&[shown(blue), shown(green), shown(red), alpha]);
            }
        }
        Some(out)
    }
}

/// For each of `shown` pixels a side of `source` pixels is made smaller to, the stored pixels it
/// covers, each with the part of the shown pixel it gives: whole ones, and part ones at each end.
fn spans(source: u32, shown: u32) -> Vec<Vec<(u32, f32)>> {
    let scale = f64::from(source) / f64::from(shown.max(1));
    (0..shown)
        .map(|index| {
            let start = f64::from(index) * scale;
            let end = (f64::from(index) + 1.0) * scale;
            (whole(start.floor())..whole(end.ceil()).min(source))
                .filter_map(|stored| {
                    let covered = end.min(f64::from(stored) + 1.0) - start.max(f64::from(stored));
                    #[allow(
                        clippy::cast_possible_truncation,
                        reason = "a part of one pixel, from nought to one"
                    )]
                    let part = (covered / scale) as f32;
                    (part > 0.0).then_some((stored, part))
                })
                .collect()
        })
        .collect()
}

/// A whole, non-negative number of pixels held as an `f64`, as a `u32`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the number is whole and lies between nought and a side's pixels, a `u32`"
)]
fn whole(pixels: f64) -> u32 {
    pixels.max(0.0) as u32
}

/// A moving WebP's canvas, which its decoder draws each frame on whole.
fn webp_canvas<B: AsRef<[u8]>>(decoder: &mut WebPDecoder<Cursor<B>>) -> Result<Decoded, Undecoded> {
    let turn = turn_of(decoder.exif_metadata().ok().flatten().as_deref());
    let (width, height) = decoder.dimensions();
    let layout = if decoder.has_alpha() {
        Layout::Rgba
    } else {
        Layout::Rgb
    };
    let length = decoder
        .output_buffer_size()
        .ok_or(Undecoded::NoRoom(Format::WebP))?;
    Ok(Decoded {
        width,
        height,
        stride: usize::try_from(width)
            .unwrap_or(usize::MAX)
            .saturating_mul(layout.bytes()),
        layout,
        turn,
        pixels: zeroed(length).ok_or(Undecoded::NoRoom(Format::WebP))?,
    })
}

/// A moving PNG under way: its reader, the canvas its frames are drawn on, and what the frame
/// last drawn asks to be done with its place before the next.
struct Apng<B: AsRef<[u8]>> {
    reader: png::Reader<Cursor<B>>,
    canvas: Decoded,
    frame: Vec<u8>,
    frames: u32,
    left: u32,
    last: Option<Disposal>,
}

/// The place a frame was drawn in, what is done with it before the next frame, and what it held
/// before, for a frame that puts it back.
struct Disposal {
    place: Place,
    then: png::DisposeOp,
    before: Vec<u8>,
}

/// A frame's place on its canvas, in pixels.
#[derive(Debug, Clone, Copy)]
struct Place {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

impl Place {
    /// The place `width` by `height` at `(x, y)`, where it lies within a canvas `across` by
    /// `down`.
    fn within(
        (x, y): (u32, u32),
        (width, height): (u32, u32),
        (across, down): (u32, u32),
    ) -> Option<Self> {
        (x.checked_add(width)? <= across && y.checked_add(height)? <= down).then_some(Self {
            x: usize::try_from(x).ok()?,
            y: usize::try_from(y).ok()?,
            width: usize::try_from(width).ok()?,
            height: usize::try_from(height).ok()?,
        })
    }

    /// The canvas bytes of each of its rows, on a canvas of `stride` bytes to a row.
    fn rows(self, stride: usize) -> impl Iterator<Item = std::ops::Range<usize>> {
        (self.y..self.y + self.height).map(move |row| {
            let start = row * stride + self.x * 4;
            start..start + self.width * 4
        })
    }
}

impl<B: AsRef<[u8]>> Apng<B> {
    /// The moving PNG `bytes` hold, with its plays, or `None` where it does not move.
    fn new(bytes: B) -> Result<Option<(Self, Plays)>, Undecoded> {
        let mut reader = png_reader(bytes)?;
        let Some(control) = reader
            .info()
            .animation_control
            .filter(|control| control.num_frames > 0)
        else {
            return Ok(None);
        };
        let turn = turn_of(reader.info().exif_metadata.as_deref());
        past_still_image(&mut reader)?;
        let (width, height) = reader.info().size();
        let no_room = Undecoded::NoRoom(Format::Png);
        let frame = reader
            .output_buffer_size()
            .and_then(zeroed)
            .ok_or_else(|| no_room.clone())?;
        let stride = usize::try_from(width)
            .ok()
            .and_then(|width| width.checked_mul(4))
            .ok_or_else(|| no_room.clone())?;
        let pixels = usize::try_from(height)
            .ok()
            .and_then(|height| height.checked_mul(stride))
            .and_then(zeroed)
            .ok_or(no_room)?;
        let plays = match control.num_plays {
            0 => Plays::Endless,
            plays => Plays::Left(plays),
        };
        Ok(Some((
            Self {
                reader,
                canvas: Decoded {
                    width,
                    height,
                    stride,
                    layout: Layout::Rgba,
                    turn,
                    pixels,
                },
                frame,
                frames: control.num_frames,
                left: control.num_frames,
                last: None,
            },
            plays,
        )))
    }

    /// Begins its frames again from the first, on a clear canvas.
    fn restart(&mut self, bytes: B) -> Result<(), Undecoded> {
        let mut reader = png_reader(bytes)?;
        past_still_image(&mut reader)?;
        self.reader = reader;
        self.canvas.pixels.fill(0);
        self.left = self.frames;
        self.last = None;
        Ok(())
    }

    /// Draws the next frame on the canvas as its control asks, and gives how long it was written
    /// to stand; `None` where the play has given every frame.
    fn next_frame(&mut self) -> Result<Option<Duration>, Undecoded> {
        let wrong = |reason: &str| Undecoded::Malformed {
            format: Format::Png,
            reason: reason.to_owned(),
        };
        if self.left == 0 {
            return Ok(None);
        }
        if let Some(last) = self.last.take() {
            last.undo(&mut self.canvas);
        }
        let drawn = self
            .reader
            .next_frame(&mut self.frame)
            .map_err(|error| malformed(Format::Png)(&error))?;
        let control = self
            .reader
            .info()
            .frame_control
            .ok_or_else(|| wrong("a frame has no control"))?;
        let layout = png_layout(drawn.color_type)?;
        let place = Place::within(
            (control.x_offset, control.y_offset),
            (drawn.width, drawn.height),
            (self.canvas.width, self.canvas.height),
        )
        .ok_or_else(|| wrong("a frame lies outside the picture"))?;
        let then = control.dispose_op;
        let mut before = Vec::new();
        if then == png::DisposeOp::Previous {
            for row in place.rows(self.canvas.stride) {
                let held = self
                    .canvas
                    .pixels
                    .get(row)
                    .ok_or_else(|| wrong("a frame lies outside the picture"))?;
                before
                    .try_reserve(held.len())
                    .map_err(|_| Undecoded::NoRoom(Format::Png))?;
                before.extend_from_slice(held);
            }
        }
        let bytes = layout.bytes();
        for (row, target) in place.rows(self.canvas.stride).enumerate() {
            let source = row
                .checked_mul(drawn.line_size)
                .and_then(|start| self.frame.get(start..)?.get(..place.width * bytes));
            let (Some(source), Some(target)) = (source, self.canvas.pixels.get_mut(target)) else {
                return Err(wrong("a frame is shorter than its place"));
            };
            for (source, target) in source
                .chunks_exact(bytes)
                .zip(target.as_chunks_mut::<4>().0)
            {
                let source = layout.rgba(source);
                *target = match control.blend_op {
                    png::BlendOp::Source => source,
                    png::BlendOp::Over => over(source, *target),
                };
            }
        }
        self.last = Some(Disposal {
            place,
            then,
            before,
        });
        self.left -= 1;
        // A delay written over nought hundredths is read as hundredths, as APNG writes it.
        let over_seconds = match control.delay_den {
            0 => 100,
            den => u64::from(den),
        };
        Ok(Some(Duration::from_nanos(
            u64::from(control.delay_num) * 1_000_000_000 / over_seconds,
        )))
    }
}

impl Disposal {
    /// Does to the canvas what the frame drawn last asked of its place.
    fn undo(self, canvas: &mut Decoded) {
        match self.then {
            png::DisposeOp::None => {}
            png::DisposeOp::Background => {
                for row in self.place.rows(canvas.stride) {
                    if let Some(row) = canvas.pixels.get_mut(row) {
                        row.fill(0);
                    }
                }
            }
            png::DisposeOp::Previous => {
                let width = self.place.width * 4;
                for (row, before) in self
                    .place
                    .rows(canvas.stride)
                    .zip(self.before.chunks_exact(width.max(1)))
                {
                    if let Some(row) = canvas.pixels.get_mut(row) {
                        row.copy_from_slice(before);
                    }
                }
            }
        }
    }
}

/// `source` laid over `target`, each red, green, blue and alpha with no colour multiplied by its
/// alpha, as PNG blends them.
fn over(source: [u8; 4], target: [u8; 4]) -> [u8; 4] {
    let [.., source_alpha] = source;
    let [.., target_alpha] = target;
    if source_alpha == u8::MAX || target_alpha == 0 {
        return source;
    }
    if source_alpha == 0 {
        return target;
    }
    let source_alpha = f32::from(source_alpha) / 255.0;
    let target_alpha = f32::from(target_alpha) / 255.0 * (1.0 - source_alpha);
    let alpha = source_alpha + target_alpha;
    let mixed = |source: u8, target: u8| {
        byte((f32::from(source) * source_alpha + f32::from(target) * target_alpha) / 255.0 / alpha)
    };
    let [red, green, blue, _] = source;
    let [under_red, under_green, under_blue, _] = target;
    [
        mixed(red, under_red),
        mixed(green, under_green),
        mixed(blue, under_blue),
        byte(alpha),
    ]
}

#[cfg(test)]
pub(crate) mod tests {
    use std::time::Duration;

    use super::{Fit, Format, Frames, Header, Picture, Turn, Undecoded, turn_of};

    /// IEEE CRC-32, which PNG's chunks carry.
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = u32::MAX;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    /// A PNG's signature and header alone, of an eight-bit RGBA picture `width` by `height`.
    fn png_header(width: u32, height: u32) -> Vec<u8> {
        let mut chunk = b"IHDR".to_vec();
        chunk.extend_from_slice(&width.to_be_bytes());
        chunk.extend_from_slice(&height.to_be_bytes());
        chunk.extend_from_slice(&[8, 6, 0, 0, 0]);
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend_from_slice(&13_u32.to_be_bytes());
        bytes.extend_from_slice(&chunk);
        bytes.extend_from_slice(&crc32(&chunk).to_be_bytes());
        bytes
    }

    /// A PNG of `width` by `height` in `color` at eight bits, of `data`, with `palette` where given.
    fn png(
        width: u32,
        height: u32,
        color: png::ColorType,
        data: &[u8],
        palette: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        if let Some(palette) = palette {
            encoder.set_palette(palette.to_vec());
        }
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
        bytes
    }

    /// A lossless WebP of `width` by `height` RGBA `data`, with `exif` where given.
    fn webp(width: u32, height: u32, data: &[u8], exif: Option<&[u8]>) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = image_webp::WebPEncoder::new(&mut bytes);
        if let Some(exif) = exif {
            encoder.set_exif_metadata(exif.to_vec());
        }
        encoder
            .encode(data, width, height, image_webp::ColorType::Rgba8)
            .unwrap();
        bytes
    }

    /// Bits written most significant first, an 0xFF byte followed by a zero, as JPEG's scan
    /// writes them.
    #[derive(Default)]
    struct Bits {
        bytes: Vec<u8>,
        held: u32,
        count: u32,
    }

    impl Bits {
        fn put(&mut self, value: u32, length: u32) {
            for bit in (0..length).rev() {
                self.held = (self.held << 1) | ((value >> bit) & 1);
                self.count += 1;
                if self.count == 8 {
                    let byte = u8::try_from(self.held).unwrap();
                    self.bytes.push(byte);
                    if byte == 0xFF {
                        self.bytes.push(0);
                    }
                    self.held = 0;
                    self.count = 0;
                }
            }
        }

        fn finish(mut self) -> Vec<u8> {
            while self.count != 0 {
                self.put(1, 1);
            }
            self.bytes
        }
    }

    fn segment(marker: u8, body: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0xFF, marker];
        bytes.extend_from_slice(&u16::try_from(body.len() + 2).unwrap().to_be_bytes());
        bytes.extend_from_slice(body);
        bytes
    }

    /// A baseline JPEG of `blocks_across` by `blocks_down` eight-pixel blocks, each component of
    /// each block one flat `value(x, y, component)`, of one component (grey) or three (YCbCr,
    /// none subsampled), with an EXIF segment of `exif` where given. Every coefficient but the
    /// first of a block is nought, and every quantiser one, so that a block decodes to its value.
    fn jpeg(
        (blocks_across, blocks_down): (u16, u16),
        components: u8,
        value: impl Fn(u16, u16, u8) -> u8,
        exif: Option<&[u8]>,
        size: Option<(u16, u16)>,
    ) -> Vec<u8> {
        let (width, height) = size.unwrap_or((blocks_across * 8, blocks_down * 8));
        let mut bytes = vec![0xFF, 0xD8];
        if let Some(exif) = exif {
            let mut body = b"Exif\0\0".to_vec();
            body.extend_from_slice(exif);
            bytes.extend(segment(0xE1, &body));
        }
        let mut quantisers = vec![0];
        quantisers.extend([1; 64]);
        bytes.extend(segment(0xDB, &quantisers));
        let mut frame = vec![8];
        frame.extend_from_slice(&height.to_be_bytes());
        frame.extend_from_slice(&width.to_be_bytes());
        frame.push(components);
        for id in 1..=components {
            frame.extend_from_slice(&[id, 0x11, 0]);
        }
        bytes.extend(segment(0xC0, &frame));
        // DC: the standard luminance table, a category per code.
        let mut dc = vec![0x00, 0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
        dc.extend(0..=11);
        bytes.extend(segment(0xC4, &dc));
        // AC: one code, '0', for the end of the block.
        let mut ac = vec![0x10, 1];
        ac.extend([0; 15]);
        ac.push(0x00);
        bytes.extend(segment(0xC4, &ac));
        let mut scan = vec![components];
        for id in 1..=components {
            scan.extend_from_slice(&[id, 0x00]);
        }
        scan.extend_from_slice(&[0, 63, 0]);
        bytes.extend(segment(0xDA, &scan));
        let codes: [(u32, u32); 12] = [
            (0b00, 2),
            (0b010, 3),
            (0b011, 3),
            (0b100, 3),
            (0b101, 3),
            (0b110, 3),
            (0b1110, 4),
            (0b1_1110, 5),
            (0b11_1110, 6),
            (0b111_1110, 7),
            (0b1111_1110, 8),
            (0b1_1111_1110, 9),
        ];
        let mut bits = Bits::default();
        let mut before = vec![0_i32; usize::from(components)];
        if size.is_none() {
            for y in 0..blocks_down {
                for x in 0..blocks_across {
                    for (component, before) in (0..components).zip(before.iter_mut()) {
                        let dc = 8 * (i32::from(value(x, y, component)) - 128);
                        let change = dc - *before;
                        *before = dc;
                        let category = 32 - change.unsigned_abs().leading_zeros();
                        let (code, length) = codes[usize::try_from(category).unwrap()];
                        bits.put(code, length);
                        let magnitude = if change < 0 { change - 1 } else { change };
                        bits.put(magnitude.cast_unsigned() & ((1 << category) - 1), category);
                        bits.put(0, 1);
                    }
                }
            }
        }
        bytes.extend(bits.finish());
        bytes.extend_from_slice(&[0xFF, 0xD9]);
        bytes
    }

    /// TIFF's header and one directory holding orientation `turn`, written big-endian.
    fn exif(turn: u16) -> Vec<u8> {
        let mut bytes = b"MM\0*\0\0\0\x08\0\x01".to_vec();
        bytes.extend_from_slice(&[0x01, 0x12, 0, 3, 0, 0, 0, 1]);
        bytes.extend_from_slice(&turn.to_be_bytes());
        bytes.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        bytes
    }

    fn pixel(picture: &Picture, x: u32, y: u32) -> [u8; 4] {
        let at = usize::try_from((y * picture.width() + x) * 4).unwrap();
        picture.pixels()[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn bytes_of_no_format_read_here_are_unknown() {
        for bytes in [&b""[..], b"GIF89a\x01\x00\x01\x00", b"RIFF\0\0\0\0WAVE"] {
            assert_eq!(Header::read(bytes), Err(Undecoded::Unknown));
            assert_eq!(Picture::decode(bytes, Fit::OWN), Err(Undecoded::Unknown));
        }
    }

    #[test]
    fn a_picture_wider_or_taller_than_the_most_is_refused_from_its_header() {
        let most = Picture::MOST_EDGE;
        for (width, height) in [(most + 1, 1), (1, most + 1)] {
            let refused = Some(Undecoded::TooLarge {
                format: Format::Png,
                width,
                height,
            });
            assert_eq!(Header::read(&png_header(width, height)).err(), refused);
            assert_eq!(
                Picture::decode(&png_header(width, height), Fit::OWN).err(),
                refused
            );
        }
        // At the most, the header passes, and the picture's missing data is what refuses it.
        let at_most = Picture::decode(&png_header(most, 1), Fit::OWN);
        assert!(
            matches!(
                at_most,
                Err(Undecoded::Malformed {
                    format: Format::Png,
                    ..
                })
            ),
            "{at_most:?}"
        );
    }

    #[test]
    fn a_picture_of_more_pixels_than_the_most_is_refused_from_its_header() {
        assert_eq!(u64::from(8192_u32 * 8192), Picture::MOST_PIXELS);
        assert_eq!(
            Picture::decode(&png_header(8193, 8192), Fit::OWN),
            Err(Undecoded::TooLarge {
                format: Format::Png,
                width: 8193,
                height: 8192
            })
        );
        let at_most = Picture::decode(&png_header(8192, 8192), Fit::OWN);
        assert!(
            matches!(
                at_most,
                Err(Undecoded::Malformed {
                    format: Format::Png,
                    ..
                })
            ),
            "{at_most:?}"
        );
    }

    #[test]
    fn a_jpeg_or_webp_larger_than_the_most_is_refused_from_its_header() {
        let jpeg = jpeg((1, 1), 1, |_, _, _| 0, None, Some((20_000, 8)));
        let refused = Some(Undecoded::TooLarge {
            format: Format::Jpeg,
            width: 20_000,
            height: 8,
        });
        assert_eq!(Header::read(&jpeg).err(), refused);
        assert_eq!(Picture::decode(&jpeg, Fit::OWN).err(), refused);
        // A lossless WebP's header: 16,384 by 16,384, more pixels than the most.
        let mut webp = b"RIFF".to_vec();
        webp.extend_from_slice(&17_u32.to_le_bytes());
        webp.extend_from_slice(b"WEBPVP8L");
        webp.extend_from_slice(&5_u32.to_le_bytes());
        webp.push(0x2F);
        webp.extend_from_slice(&(16_383_u32 | (16_383 << 14)).to_le_bytes());
        webp.push(0);
        assert_eq!(
            Picture::decode(&webp, Fit::OWN),
            Err(Undecoded::TooLarge {
                format: Format::WebP,
                width: 16_384,
                height: 16_384
            })
        );
    }

    #[test]
    fn bytes_cut_short_are_malformed_in_the_format_they_begin_as() {
        let png = png(2, 2, png::ColorType::Rgba, &[7; 16], None);
        let jpeg = jpeg(
            (2, 2),
            3,
            |x, y, c| u8::try_from(x * 40 + y * 20).unwrap() + c,
            None,
            None,
        );
        let webp = webp(2, 2, &[7; 16], None);
        for (bytes, format) in [
            (png, Format::Png),
            (jpeg, Format::Jpeg),
            (webp, Format::WebP),
        ] {
            let cut = &bytes[..bytes.len() * 2 / 3];
            let decoded = Picture::decode(cut, Fit::OWN);
            assert!(
                matches!(&decoded, Err(Undecoded::Malformed { format: f, .. }) if *f == format),
                "{format:?}: {decoded:?}"
            );
        }
    }

    #[test]
    fn a_png_decodes_to_blue_green_red_alpha_each_colour_multiplied_by_its_alpha() {
        let bytes = png(
            2,
            1,
            png::ColorType::Rgba,
            &[200, 100, 50, 128, 10, 20, 30, 255],
            None,
        );
        let picture = Picture::decode(&bytes, Fit::OWN).unwrap();
        assert_eq!(
            (picture.format(), picture.width(), picture.height()),
            (Format::Png, 2, 1)
        );
        assert_eq!(picture.pixels(), [25, 50, 100, 128, 30, 20, 10, 255]);
    }

    #[test]
    fn a_png_of_grey_or_a_palette_decodes_to_its_colours() {
        let grey = png(
            2,
            1,
            png::ColorType::GrayscaleAlpha,
            &[255, 255, 90, 0],
            None,
        );
        assert_eq!(
            Picture::decode(&grey, Fit::OWN).unwrap().pixels(),
            [255, 255, 255, 255, 0, 0, 0, 0]
        );
        let indexed = png(
            2,
            1,
            png::ColorType::Indexed,
            &[1, 0],
            Some(&[10, 20, 30, 40, 50, 60]),
        );
        assert_eq!(
            Picture::decode(&indexed, Fit::OWN).unwrap().pixels(),
            [60, 50, 40, 255, 30, 20, 10, 255]
        );
    }

    #[test]
    fn a_webp_with_alpha_decodes_to_blue_green_red_alpha() {
        let bytes = webp(1, 1, &[200, 100, 50, 128], None);
        assert_eq!(
            Picture::decode(&bytes, Fit::OWN).unwrap().pixels(),
            [25, 50, 100, 128]
        );
    }

    #[test]
    fn a_colour_jpeg_decodes_to_blue_green_red_opaque() {
        // Y 128, Cb 128, Cr 200: a red, by JFIF's conversion red 229, green 77, blue 128.
        let bytes = jpeg(
            (1, 1),
            3,
            |_, _, c| [128, 128, 200][usize::from(c)],
            None,
            None,
        );
        let picture = Picture::decode(&bytes, Fit::OWN).unwrap();
        let [blue, green, red, alpha] = pixel(&picture, 3, 3);
        for (got, wanted) in [(red, 229), (green, 77), (blue, 128)] {
            assert!(
                got.abs_diff(wanted) <= 2,
                "{:?} against red 229, green 77, blue 128",
                [red, green, blue]
            );
        }
        assert_eq!(alpha, 255);
    }

    #[test]
    fn a_picture_is_never_made_larger_than_its_own_size() {
        let bytes = png(4, 2, png::ColorType::Rgba, &[9; 32], None);
        let picture = Picture::decode(&bytes, Fit::within(100, 100)).unwrap();
        assert_eq!((picture.width(), picture.height()), (4, 2));
    }

    #[test]
    fn a_picture_keeps_its_shape_as_it_is_made_to_fit() {
        let bytes = png(
            400,
            100,
            png::ColorType::Rgba,
            &vec![9; 400 * 100 * 4],
            None,
        );
        for (fit, size) in [
            ((100, 100), (100, 25)),
            ((100, 10), (40, 10)),
            ((1, 1), (1, 1)),
        ] {
            let picture = Picture::decode(&bytes, Fit::within(fit.0, fit.1)).unwrap();
            assert_eq!((picture.width(), picture.height()), size, "within {fit:?}");
            assert_eq!(
                picture.pixels().len(),
                usize::try_from(size.0 * size.1 * 4).unwrap()
            );
        }
    }

    #[test]
    fn pixels_made_one_are_averaged_in_linear_light() {
        // Black and white, half each: half the light, which sRGB writes as 188, not 128.
        let bytes = png(
            2,
            2,
            png::ColorType::Rgba,
            &[
                0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255,
            ],
            None,
        );
        let picture = Picture::decode(&bytes, Fit::within(1, 1)).unwrap();
        assert_eq!(picture.pixels(), [188, 188, 188, 255]);
    }

    #[test]
    fn a_transparent_pixel_gives_its_mean_no_colour() {
        let bytes = png(
            2,
            1,
            png::ColorType::Rgba,
            &[255, 0, 0, 255, 0, 255, 0, 0],
            None,
        );
        let picture = Picture::decode(&bytes, Fit::within(1, 1)).unwrap();
        assert_eq!(picture.pixels(), [0, 0, 128, 128]);
    }

    #[test]
    fn a_part_pixel_covered_counts_for_the_part() {
        // Black, white, black made two: each shown pixel is one and a half stored ones, so the
        // white middle gives half of itself to each, a third of each one's light (sRGB 156).
        // Counted whole it would give two thirds (213).
        let bytes = png(
            3,
            1,
            png::ColorType::Rgba,
            &[0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255],
            None,
        );
        let picture = Picture::decode(&bytes, Fit::within(2, 1)).unwrap();
        assert_eq!(picture.pixels(), [156, 156, 156, 255, 156, 156, 156, 255]);
    }

    #[test]
    fn a_jpeg_stands_as_its_exif_turn_asks() {
        // Stored 16 by 8: a dark block left, a light block right. Orientation 6 asks for it turned
        // a quarter clockwise, so it stands 8 by 16, dark above.
        let dark_left = |x: u16, _: u16, _: u8| if x == 0 { 0 } else { 255 };
        let bytes = jpeg((2, 1), 1, dark_left, Some(&exif(6)), None);
        let header = Header::read(&bytes).unwrap();
        assert_eq!((header.width(), header.height()), (8, 16));
        let picture = Picture::decode(&bytes, Fit::OWN);
        let picture = picture.unwrap_or_else(|error| panic!("{error}"));
        assert_eq!((picture.width(), picture.height()), (8, 16));
        assert_eq!(pixel(&picture, 4, 2), [0, 0, 0, 255]);
        assert_eq!(pixel(&picture, 4, 13), [255, 255, 255, 255]);
        // Made smaller, it is turned the same way.
        let small = Picture::decode(&bytes, Fit::within(4, 8)).unwrap();
        assert_eq!((small.width(), small.height()), (4, 8));
        assert_eq!(pixel(&small, 2, 1), [0, 0, 0, 255]);
        assert_eq!(pixel(&small, 2, 6), [255, 255, 255, 255]);
        // With no turn asked, it stands as stored.
        let unturned = Picture::decode(&jpeg((2, 1), 1, dark_left, None, None), Fit::OWN).unwrap();
        assert_eq!((unturned.width(), unturned.height()), (16, 8));
    }

    #[test]
    fn a_webp_stands_as_its_exif_turn_asks() {
        // Stored 2 by 1, red then blue; orientation 3 turns it half round: blue then red.
        let bytes = webp(2, 1, &[255, 0, 0, 255, 0, 0, 255, 255], Some(&exif(3)));
        assert_eq!(
            Picture::decode(&bytes, Fit::OWN).unwrap().pixels(),
            [255, 0, 0, 255, 0, 0, 255, 255]
        );
    }

    #[test]
    fn every_turn_places_each_stored_corner_where_exif_says() {
        // The stored top-left corner of a 3 by 2 picture, shown at each orientation.
        let shown = [
            (0, 0),
            (2, 0),
            (2, 1),
            (0, 1),
            (0, 0),
            (1, 0),
            (1, 2),
            (0, 2),
        ];
        for (turn, at) in (1..=8).zip(shown) {
            let turn = Turn(turn);
            let size = turn.size((3, 2));
            assert_eq!(turn.stored(at, (3, 2)), (0, 0), "orientation {}", turn.0);
            assert_eq!(size, if turn.0 >= 5 { (2, 3) } else { (3, 2) });
        }
    }

    #[test]
    fn exif_is_read_for_its_turn_in_either_byte_order_and_nothing_else() {
        assert_eq!(turn_of(Some(&exif(6))), Turn(6));
        let mut marked = b"Exif\0\0".to_vec();
        marked.extend(exif(8));
        assert_eq!(turn_of(Some(&marked)), Turn(8));
        let little = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x03\0\0\0\0\0\0\0";
        assert_eq!(turn_of(Some(little)), Turn(3));
        for unread in [
            exif(0),
            exif(9),
            exif(6)[..12].to_vec(),
            b"XX\0*".to_vec(),
            Vec::new(),
        ] {
            assert_eq!(turn_of(Some(&unread)), Turn(1), "{unread:?}");
        }
        assert_eq!(turn_of(None), Turn(1));
    }

    /// One frame of a moving picture as a fixture writes it: its place `(x, y, width, height)`,
    /// its delay over a second as `(numerator, denominator)`, what is done with its place after it
    /// (APNG's dispose), whether it is laid over what is under it (APNG's blend), and its RGBA
    /// pixels.
    struct Written<'a> {
        place: (u32, u32, u32, u32),
        delay: (u16, u16),
        then: png::DisposeOp,
        over: bool,
        rgba: &'a [u8],
    }

    /// A moving PNG `width` by `height` of `frames`, played `plays` times (nought: without end),
    /// with a still image of `still` written apart from them where given.
    fn apng(
        width: u32,
        height: u32,
        plays: u32,
        frames: &[Written<'_>],
        still: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .set_animated(u32::try_from(frames.len()).unwrap(), plays)
            .unwrap();
        encoder.set_sep_def_img(still.is_some()).unwrap();
        let mut writer = encoder.write_header().unwrap();
        if let Some(still) = still {
            writer.write_image_data(still).unwrap();
        }
        for frame in frames {
            let (x, y, across, down) = frame.place;
            writer.set_frame_dimension(across, down).unwrap();
            writer.set_frame_position(x, y).unwrap();
            writer
                .set_frame_delay(frame.delay.0, frame.delay.1)
                .unwrap();
            writer.set_dispose_op(frame.then).unwrap();
            writer
                .set_blend_op(if frame.over {
                    png::BlendOp::Over
                } else {
                    png::BlendOp::Source
                })
                .unwrap();
            writer.write_image_data(frame.rgba).unwrap();
        }
        writer.finish().unwrap();
        bytes
    }

    /// A RIFF chunk of `fourcc` holding `body`, padded to an even length.
    fn riff_chunk(fourcc: [u8; 4], body: &[u8]) -> Vec<u8> {
        let mut chunk = fourcc.to_vec();
        chunk.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
        chunk.extend_from_slice(body);
        if body.len() % 2 == 1 {
            chunk.push(0);
        }
        chunk
    }

    /// Three little-endian bytes of `value`.
    fn three(value: u32) -> [u8; 3] {
        let [a, b, c, _] = value.to_le_bytes();
        [a, b, c]
    }

    /// A moving WebP `width` by `height`, played `plays` times (nought: without end), of frames
    /// each covering the whole canvas, of `(milliseconds, RGBA pixels)`, each drawn over nothing.
    pub(crate) fn moving_webp(
        width: u32,
        height: u32,
        plays: u16,
        frames: &[(u32, &[u8])],
    ) -> Vec<u8> {
        let mut vp8x = vec![0b0001_0010, 0, 0, 0];
        vp8x.extend_from_slice(&three(width - 1));
        vp8x.extend_from_slice(&three(height - 1));
        let mut anim = vec![0; 4];
        anim.extend_from_slice(&plays.to_le_bytes());
        let mut body = b"WEBP".to_vec();
        body.extend(riff_chunk(*b"VP8X", &vp8x));
        body.extend(riff_chunk(*b"ANIM", &anim));
        for &(milliseconds, rgba) in frames {
            // A still WebP's image chunk, after its twelve bytes of RIFF header.
            let still = webp(width, height, rgba, None);
            let mut anmf = [three(0), three(0), three(width - 1), three(height - 1)].concat();
            anmf.extend_from_slice(&three(milliseconds));
            anmf.push(0b10);
            anmf.extend_from_slice(&still[12..]);
            body.extend(riff_chunk(*b"ANMF", &anmf));
        }
        riff_chunk(*b"RIFF", &body)
    }

    /// Each frame's pixels and how long it stands, as many as `frames` gives up to ten.
    fn played<B: AsRef<[u8]> + Clone>(
        frames: Frames<B>,
    ) -> Vec<Result<(Vec<u8>, Duration), Undecoded>> {
        frames
            .take(10)
            .map(|frame| frame.map(|frame| (frame.picture().pixels().to_vec(), frame.stands())))
            .collect()
    }

    pub(crate) const RED: [u8; 4] = [255, 0, 0, 255];
    pub(crate) const BLUE: [u8; 4] = [0, 0, 255, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const WHITE: [u8; 4] = [255, 255, 255, 255];

    /// Pixels in Windows' order, blue, green, red and alpha, of opaque RGBA `pixels`.
    fn shown(pixels: &[[u8; 4]]) -> Vec<u8> {
        pixels
            .iter()
            .flat_map(|&[red, green, blue, alpha]| [blue, green, red, alpha])
            .collect()
    }

    fn milliseconds(count: u64) -> Duration {
        Duration::from_millis(count)
    }

    #[test]
    fn a_moving_webp_plays_its_frames_for_their_delays_as_many_times_as_it_is_written_to() {
        let bytes = moving_webp(
            2,
            1,
            2,
            &[
                (40, &[RED, RED].concat()),
                (10, &[BLUE, BLUE].concat()),
                (11, &[GREEN, GREEN].concat()),
            ],
        );
        let play = [
            Ok((shown(&[RED, RED]), milliseconds(40))),
            // Written to stand 10 ms: it stands 100 ms. Written 11 ms: it stands 11 ms.
            Ok((shown(&[BLUE, BLUE]), milliseconds(100))),
            Ok((shown(&[GREEN, GREEN]), milliseconds(11))),
        ];
        assert_eq!(
            played(Frames::decode(bytes.as_slice(), Fit::OWN).unwrap()),
            [play.clone(), play].concat()
        );
    }

    #[test]
    fn a_moving_png_draws_each_frame_on_its_canvas_as_its_control_asks() {
        let half_green = [0, 255, 0, 128];
        let bytes = apng(
            2,
            1,
            1,
            &[
                Written {
                    place: (0, 0, 2, 1),
                    delay: (1, 25),
                    then: png::DisposeOp::None,
                    over: false,
                    rgba: &[RED, RED].concat(),
                },
                // Put back after it stands: the next frame finds red under its place again.
                Written {
                    place: (1, 0, 1, 1),
                    delay: (3, 0),
                    then: png::DisposeOp::Previous,
                    over: false,
                    rgba: &BLUE,
                },
                // Laid over the red, then cleared.
                Written {
                    place: (0, 0, 1, 1),
                    delay: (1, 100),
                    then: png::DisposeOp::Background,
                    over: true,
                    rgba: &half_green,
                },
                Written {
                    place: (1, 0, 1, 1),
                    delay: (11, 1000),
                    then: png::DisposeOp::None,
                    over: false,
                    rgba: &WHITE,
                },
            ],
            None,
        );
        assert_eq!(
            played(Frames::decode(bytes.as_slice(), Fit::OWN).unwrap()),
            [
                Ok((shown(&[RED, RED]), milliseconds(40))),
                // Three over nought hundredths of a second.
                Ok((shown(&[RED, BLUE]), milliseconds(30))),
                // Half green over red: the red halved and the green half, opaque.
                Ok((
                    [[0, 128, 127, 255], [0, 0, 255, 255]].concat(),
                    milliseconds(100)
                )),
                Ok((
                    [[0, 0, 0, 0], [255, 255, 255, 255]].concat(),
                    milliseconds(11)
                )),
            ]
        );
    }

    #[test]
    fn each_play_of_a_moving_png_begins_on_a_clear_canvas() {
        let frame = |rgba, over| Written {
            place: (0, 0, 1, 1),
            delay: (1, 10),
            then: png::DisposeOp::None,
            over,
            rgba,
        };
        let half_green = [0, 255, 0, 128];
        let bytes = apng(
            1,
            1,
            2,
            &[frame(&half_green, true), frame(&RED, false)],
            None,
        );
        // Half green over nothing, as blue, green, red and alpha with green halved; laid over
        // the red the first play left, it would be opaque.
        let play = [
            Ok((vec![0, 128, 0, 128], milliseconds(100))),
            Ok((shown(&[RED]), milliseconds(100))),
        ];
        assert_eq!(
            played(Frames::decode(bytes.as_slice(), Fit::OWN).unwrap()),
            [play.clone(), play].concat()
        );
    }

    #[test]
    fn a_moving_png_stands_at_its_first_frame_not_at_a_still_image_written_apart() {
        let bytes = apng(
            1,
            1,
            1,
            &[Written {
                place: (0, 0, 1, 1),
                delay: (1, 10),
                then: png::DisposeOp::None,
                over: false,
                rgba: &RED,
            }],
            Some(&WHITE),
        );
        assert!(Header::read(&bytes).unwrap().moving());
        assert_eq!(
            Picture::decode(&bytes, Fit::OWN).unwrap().pixels(),
            shown(&[RED])
        );
        assert_eq!(
            played(Frames::decode(bytes.as_slice(), Fit::OWN).unwrap()),
            [Ok((shown(&[RED]), milliseconds(100)))]
        );
    }

    #[test]
    fn a_still_picture_gives_one_frame() {
        let bytes = png(1, 1, png::ColorType::Rgba, &GREEN, None);
        assert_eq!(
            played(Frames::decode(bytes.as_slice(), Fit::OWN).unwrap()),
            [Ok((shown(&[GREEN]), Duration::ZERO))]
        );
    }

    #[test]
    fn a_moving_picture_written_to_play_without_end_plays_on() {
        let bytes = moving_webp(1, 1, 0, &[(50, &RED), (50, &BLUE)]);
        assert_eq!(
            played(Frames::decode(bytes.as_slice(), Fit::OWN).unwrap()).len(),
            10
        );
    }

    #[test]
    fn a_frame_that_does_not_decode_is_given_as_the_error_and_ends_the_frames() {
        let frame = |rgba| Written {
            place: (0, 0, 1, 1),
            delay: (1, 10),
            then: png::DisposeOp::None,
            over: false,
            rgba,
        };
        let whole = apng(1, 1, 0, &[frame(&RED), frame(&BLUE)], None);
        // Cut inside the second frame's data, which follows the first's `fdAT` or `IDAT`.
        let cut = &whole[..whole.len() - 16];
        let frames = played(Frames::decode(cut, Fit::OWN).unwrap());
        assert_eq!(frames.len(), 2, "{frames:?}");
        assert_eq!(
            frames.first(),
            Some(&Ok((shown(&[RED]), milliseconds(100))))
        );
        assert!(
            matches!(
                frames.get(1),
                Some(Err(Undecoded::Malformed {
                    format: Format::Png,
                    ..
                }))
            ),
            "{frames:?}"
        );
    }
}
