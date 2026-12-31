//! What draws the solids of every lit scene of a program: one thread of its own, which holds
//! the device, each scene's swap chain and what stands in it, and draws a scene again when
//! something of it changed or while its camera is on its way.
//!
//! The window's thread says what stands and from where it is seen ([`Order`]); nothing here
//! waits for it. So a camera on its way is drawn at the speed of the screen whatever the
//! program is doing, and a scene in which nothing changes is not drawn at all.

#![allow(
    unsafe_code,
    reason = "Direct3D is called through COM alone: each call is given what its own page asks"
)]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "Direct3D takes its sizes as 32 bits and its numbers as floats; its flags are \
              declared signed and taken unsigned"
)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TryRecvError};
use std::time::Instant;

use windows_core::{HRESULT, Interface as _, PCSTR, Result, s};

use super::bindings as b;
use super::inks::{self, Inks};
use super::programs;
use crate::logic::lifted::{self, Raised, Rising};
use crate::logic::lit::{self, CORNER, Light, Stands, Takes};
use crate::logic::marks;
use crate::logic::moment::Gait;
use crate::logic::scene::{STEPS, Seen};
use crate::logic::solid::{Mesh, Point};

/// A swap chain on its way from the thread that draws into it to the window's thread, which
/// lays it under the window's own drawing.
pub(super) struct Chain(pub(super) b::IDXGISwapChain1);

// SAFETY: a swap chain of DXGI's is free-threaded: any thread may hold and call it, and no
// two of this crate's call it at once (the window's thread only hands it to the compositor).
unsafe impl Send for Chain {}

/// From where a scene is seen: where its camera rests, and the way it is on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sight {
    pub(crate) rest: Seen,
    /// The camera at each step of its glide, when it set out, and how many seconds the glide
    /// takes: the same steps the compositor moves the scene's flat things by.
    pub(crate) glide: Option<([Seen; STEPS as usize + 1], Instant, f64)>,
    /// The room the scene stands in, in effective pixels.
    pub(crate) room: (f64, f64),
}

impl Sight {
    /// From where the scene is seen now, and whether the camera is still on its way.
    fn now(&self) -> (Seen, bool) {
        let Some((steps, began, lasts)) = &self.glide else {
            return (self.rest, false);
        };
        let elapsed = began.elapsed().as_secs_f64();
        if *lasts <= 0.0 || elapsed >= *lasts {
            return (self.rest, false);
        }
        let through = elapsed / lasts * f64::from(STEPS);
        let step = through.floor();
        let (before, after) = (steps.get(step as usize), steps.get(step as usize + 1));
        match (before, after) {
            (Some(before), Some(after)) => (before.toward(after, through - step), true),
            _ => (self.rest, false),
        }
    }
}

/// The solids of a scene as corners: ten numbers to a corner, three corners to a triangle by
/// their numbers, the triangles of what is solid first and of what is seen through after them.
pub(super) struct Forms {
    pub(super) corners: Vec<f32>,
    pub(super) order: Vec<u32>,
    /// How many numbers of `order` belong to what is solid and throws shade, which come
    /// first, and how many to everything solid.
    pub(super) casts: usize,
    pub(super) solid: usize,
    /// The corners between which everything stands.
    pub(super) least: Point,
    pub(super) most: Point,
}

/// A solid on its way from how it stood to how it stands: drawn by itself until it has come
/// to rest, when the window's thread hands it over with everything that stands still.
pub(super) struct Moving {
    pub(super) mesh: Arc<Mesh>,
    pub(super) from: Stands,
    pub(super) to: Stands,
    pub(super) takes: Takes,
    /// Whether it throws shade.
    pub(super) casts: bool,
    pub(super) way: Way,
}

/// A thing that answers her pointer: the parts of what stands that are of it, each where it
/// begins in the order of corners and how long it is, and how the thing stands, which may be
/// on its way. It is drawn from what stands, so far above where it rests and so much lighter,
/// and nothing of the scene is made anew for it.
pub(super) struct Lifted {
    pub(super) parts: Vec<(u32, u32)>,
    pub(super) rising: Rising,
    /// The edges round its top, where it shows any: two corners to an edge, each where it
    /// stands at rest.
    pub(super) edges: Vec<f32>,
}

/// A thing that answers her pointer as the chip holds it: its edges, and how many corners
/// they are.
struct Risen {
    lifted: Lifted,
    brow: Option<(b::ID3D11Buffer, u32)>,
}

/// A lamp on its way: where it lies, how far it reaches and what it gives, before and after.
pub(super) struct Kindling {
    pub(super) from: ((f64, f64), (f64, f64), [f64; 4]),
    pub(super) to: ((f64, f64), (f64, f64), [f64; 4]),
    /// Whether it stands on the floor above the ground's.
    pub(super) upper: bool,
    pub(super) way: Way,
}

/// When a movement began and how it goes: how many seconds it waits and then takes, by what
/// gait, and how high the way of a place rises at its middle.
#[derive(Clone, Copy)]
pub(super) struct Way {
    pub(super) began: Instant,
    pub(super) after: f64,
    pub(super) lasts: f64,
    pub(super) gait: Gait,
    pub(super) over: f64,
}

impl Way {
    /// How much of the way is made at `now`, and whether it is still on its way.
    fn share(&self, now: Instant) -> (f64, bool) {
        let elapsed = now.saturating_duration_since(self.began).as_secs_f64() - self.after;
        if self.lasts <= 0.0 || elapsed >= self.lasts {
            return (1.0, false);
        }
        (self.gait.share((elapsed / self.lasts).max(0.0)), true)
    }
}

/// How long a scene's light takes to become another, in seconds.
const DAWNS: f64 = 0.6;

/// What the window's thread asks of the thread that draws.
pub(super) enum Order {
    /// A scene begins, `pixels` wide and high: its swap chain is made and handed back.
    Raise {
        scene: u64,
        pixels: (u32, u32),
        made: SyncSender<core::result::Result<Chain, Trouble>>,
    },
    /// The scene's room is now `pixels` wide and high.
    Sized { scene: u64, pixels: (u32, u32) },
    /// What stands in the scene, what of it is on its way, and what of it answers her
    /// pointer.
    Forms {
        scene: u64,
        forms: Forms,
        moving: Vec<Moving>,
        lifted: Vec<Lifted>,
    },
    /// What of the scene answers her pointer now, with everything else as it stood.
    Lifted { scene: u64, lifted: Vec<Lifted> },
    /// What is laid into the picture of its ground: lamps, and shade where things meet their
    /// floors. Four corners to a patch; the patches of the ground's own floor come first in
    /// `order`, `lower` numbers of it, and those of the floor above after them.
    Laid {
        scene: u64,
        corners: Vec<f32>,
        order: Vec<u32>,
        lower: usize,
        /// How high the floor above the ground's lies, where a lamp stands on one.
        upper: Option<f64>,
        /// The lamps that are on their way.
        moving: Vec<Kindling>,
    },
    /// From where it is seen.
    Sight { scene: u64, sight: Box<Sight> },
    /// The light that falls on it, and the light its ground gives back.
    Light {
        scene: u64,
        light: Light,
        ground: Point,
        /// Whether the light becomes this one over a moment, or is this one at once.
        dawns: bool,
    },
    /// What stands flat in it, as it is seen: its words and plain surfaces, each thing where
    /// it stands. A thing that kept its key and stands elsewhere goes there by `way`, where
    /// one is given.
    Marks {
        scene: u64,
        things: Vec<marks::Thing>,
        way: Option<Way>,
    },
    /// The scene is gone.
    Lower { scene: u64 },
}

/// Something Windows refused on the thread that draws, for the window's thread to tell the
/// program: what was asked, Windows' code, and its words.
#[derive(Debug)]
pub(super) struct Trouble {
    pub(super) what: &'static str,
    pub(super) code: i32,
    pub(super) message: String,
}

impl Trouble {
    fn of(what: &'static str, error: &windows_core::Error) -> Self {
        Self {
            what,
            code: error.code().0,
            message: error.message(),
        }
    }
}

/// What every program of a frame is told, as the chip takes it: [`programs::FRAME`].
#[repr(C)]
#[derive(Clone, Copy)]
struct Told {
    to_glass: [f32; 16],
    to_light: [f32; 16],
    towards: [f32; 4],
    key: [f32; 4],
    above: [f32; 4],
    below: [f32; 4],
    plan: [f32; 4],
    has: [f32; 4],
}

/// How many points the picture of the ground is across each of its two halves and down.
const PLAN: u32 = 1024;

/// The device and everything every scene is drawn by.
struct Kit {
    device: b::ID3D11Device,
    context: b::ID3D11DeviceContext,
    factory: b::IDXGIFactory2,
    stand: b::ID3D11VertexShader,
    light: b::ID3D11PixelShader,
    corners: b::ID3D11InputLayout,
    told: b::ID3D11Buffer,
    /// What one part of a picture is told: [`programs::FRAME`], `Part`.
    part: b::ID3D11Buffer,
    faces: b::ID3D11RasterizerState,
    /// What is nearer covers what is further, and is written down as the nearest so far.
    covers: b::ID3D11DepthStencilState,
    /// What is seen through is covered by what is nearer, and covers nothing itself.
    veiled: b::ID3D11DepthStencilState,
    /// What is seen through is laid over what stands behind it as solid as it says.
    through: b::ID3D11BlendState,
    /// The light's own sight of the scene, and what makes it.
    cast: b::ID3D11VertexShader,
    casts: b::ID3D11RasterizerState,
    /// A patch of the picture of the ground, and how patches lie on each other: light is
    /// added, and of shade the darkest is kept.
    lay: b::ID3D11VertexShader,
    patch: b::ID3D11PixelShader,
    laid: b::ID3D11BlendState,
    flat: b::ID3D11RasterizerState,
    /// How the two pictures are read: evenly between their points, and by whether a point
    /// stands nearer to the light than what the light saw there.
    even: b::ID3D11SamplerState,
    nearer: b::ID3D11SamplerState,
    /// How many points the light's own picture is across and down.
    shade: u32,
    /// Whether the computer draws by its processor alone.
    software: bool,
    /// What draws, in the words Windows has for it.
    named: String,
    /// What stands flat in a scene: how a mark's corners are stood and painted, how one is
    /// laid over what is drawn already, as solid as it says and whatever stands nearer; the
    /// picture every run of words is written into, made with the first mark; whether the
    /// computer refused that picture; and what it refused, until the window's thread is told.
    mark: b::ID3D11VertexShader,
    ink: b::ID3D11PixelShader,
    marked: b::ID3D11InputLayout,
    over: b::ID3D11BlendState,
    plain: b::ID3D11DepthStencilState,
    inks: RefCell<Option<Inks>>,
    unwritten: Cell<bool>,
    refused: RefCell<Option<Trouble>>,
}

/// Windows' own word for a failure it says no more of.
const E_FAIL: HRESULT = HRESULT(-2_147_467_259);

fn failed() -> windows_core::Error {
    windows_core::Error::from(E_FAIL)
}

fn size_of_val_u32<T>(of: &[T]) -> u32 {
    u32::try_from(core::mem::size_of_val(of)).unwrap_or(u32::MAX)
}

impl Kit {
    #[allow(
        clippy::too_many_lines,
        reason = "one device: each program, state and sampler it draws by, made once and in order"
    )]
    fn made() -> Result<Self> {
        let levels = [
            b::D3D_FEATURE_LEVEL_11_1,
            b::D3D_FEATURE_LEVEL_11_0,
            b::D3D_FEATURE_LEVEL_10_1,
            b::D3D_FEATURE_LEVEL_10_0,
        ];
        let mut device: Option<b::ID3D11Device> = None;
        let mut context: Option<b::ID3D11DeviceContext> = None;
        // The chip Windows itself draws with; where there is none, Windows gives its own
        // device that draws by the processor.
        let mut made = E_FAIL;
        for (driver, from) in [
            (b::D3D_DRIVER_TYPE_HARDWARE, 0),
            // An older Windows 11 that does not know the newest level refuses the whole list.
            (b::D3D_DRIVER_TYPE_HARDWARE, 1),
            (b::D3D_DRIVER_TYPE_WARP, 1),
        ] {
            let asked = levels.get(from..).unwrap_or(&levels);
            // SAFETY: the list of levels is given with its own length, and each of the two
            // places written to is an `Option` of the interface asked for.
            made = unsafe {
                b::D3D11CreateDevice(
                    None::<&b::IDXGIAdapter>,
                    driver,
                    core::ptr::null_mut(),
                    b::D3D11_CREATE_DEVICE_BGRA_SUPPORT as u32,
                    Some(asked.as_ptr()),
                    asked.len() as u32,
                    b::D3D11_SDK_VERSION as u32,
                    Some(&raw mut device),
                    None,
                    Some(&raw mut context),
                )
            };
            if made.is_ok() {
                break;
            }
        }
        made.ok()?;
        let (device, context) = device.zip(context).ok_or_else(failed)?;
        // SAFETY: each asks an interface of an object that holds it.
        let adapter = unsafe { device.cast::<b::IDXGIDevice>()?.GetAdapter()? };
        let mut described = b::DXGI_ADAPTER_DESC::default();
        // SAFETY: the adapter writes its own description into the place given for one.
        let named = if unsafe { adapter.GetDesc(&raw mut described) }.is_ok() {
            let long = described
                .Description
                .iter()
                .position(|unit| *unit == 0)
                .unwrap_or(described.Description.len());
            String::from_utf16_lossy(described.Description.get(..long).unwrap_or(&[]))
        } else {
            String::new()
        };
        // SAFETY: an adapter's parent is the factory that listed it.
        let factory: b::IDXGIFactory2 = unsafe { adapter.GetParent()? };
        let software = pamba_host::drawing::in_software();
        let stands = programs::made(programs::FORMS, s!("stand"), s!("vs_4_0"))?;
        let lights = programs::made(programs::FORMS, s!("light"), s!("ps_4_0"))?;
        let casting = programs::made(programs::FORMS, s!("cast"), s!("vs_4_0"))?;
        let laying = programs::made(programs::PLAN, s!("lay"), s!("vs_4_0"))?;
        let patching = programs::made(programs::PLAN, s!("patch"), s!("ps_4_0"))?;
        let marking = programs::made(programs::MARKS, s!("mark"), s!("vs_4_0"))?;
        let inking = programs::made(programs::MARKS, s!("ink"), s!("ps_4_0"))?;
        let mut stand = None;
        let mut light = None;
        let mut corners = None;
        let (mut cast, mut lay, mut patch) = (None, None, None);
        let part = |name: PCSTR, format: b::DXGI_FORMAT, at: u32| b::D3D11_INPUT_ELEMENT_DESC {
            SemanticName: name,
            SemanticIndex: 0,
            Format: format,
            InputSlot: 0,
            AlignedByteOffset: at,
            InputSlotClass: b::D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        };
        let parts = [
            part(s!("POSITION"), b::DXGI_FORMAT_R32G32B32_FLOAT, 0),
            part(s!("NORMAL"), b::DXGI_FORMAT_R32G32B32_FLOAT, 12),
            part(s!("COLOR"), b::DXGI_FORMAT_R32G32B32A32_FLOAT, 24),
        ];
        let (mut mark, mut ink, mut marked) = (None, None, None);
        let mark_parts = [
            part(s!("POSITION"), b::DXGI_FORMAT_R32G32_FLOAT, 0),
            part(s!("TEXCOORD"), b::DXGI_FORMAT_R32G32B32A32_FLOAT, 8),
            b::D3D11_INPUT_ELEMENT_DESC {
                SemanticIndex: 1,
                ..part(s!("TEXCOORD"), b::DXGI_FORMAT_R32G32_FLOAT, 24)
            },
            part(s!("COLOR"), b::DXGI_FORMAT_R32G32B32A32_FLOAT, 32),
            b::D3D11_INPUT_ELEMENT_DESC {
                SemanticIndex: 1,
                ..part(s!("COLOR"), b::DXGI_FORMAT_R32G32B32A32_FLOAT, 48)
            },
            b::D3D11_INPUT_ELEMENT_DESC {
                SemanticIndex: 2,
                ..part(s!("TEXCOORD"), b::DXGI_FORMAT_R32G32B32A32_FLOAT, 64)
            },
        ];
        let (code, long) = stands.bytes();
        // SAFETY: each program's bytes are given with their own length and kept until the
        // call is over; the three parts of a corner are named with their count.
        unsafe {
            device
                .CreateVertexShader(
                    code,
                    long,
                    None::<&b::ID3D11ClassLinkage>,
                    Some(&raw mut stand),
                )
                .ok()?;
            device
                .CreateInputLayout(
                    parts.as_ptr(),
                    parts.len() as u32,
                    code,
                    long,
                    Some(&raw mut corners),
                )
                .ok()?;
            let (code, long) = lights.bytes();
            device
                .CreatePixelShader(
                    code,
                    long,
                    None::<&b::ID3D11ClassLinkage>,
                    Some(&raw mut light),
                )
                .ok()?;
            let (code, long) = casting.bytes();
            device
                .CreateVertexShader(
                    code,
                    long,
                    None::<&b::ID3D11ClassLinkage>,
                    Some(&raw mut cast),
                )
                .ok()?;
            let (code, long) = laying.bytes();
            device
                .CreateVertexShader(
                    code,
                    long,
                    None::<&b::ID3D11ClassLinkage>,
                    Some(&raw mut lay),
                )
                .ok()?;
            let (code, long) = patching.bytes();
            device
                .CreatePixelShader(
                    code,
                    long,
                    None::<&b::ID3D11ClassLinkage>,
                    Some(&raw mut patch),
                )
                .ok()?;
            let (code, long) = marking.bytes();
            device
                .CreateVertexShader(
                    code,
                    long,
                    None::<&b::ID3D11ClassLinkage>,
                    Some(&raw mut mark),
                )
                .ok()?;
            device
                .CreateInputLayout(
                    mark_parts.as_ptr(),
                    mark_parts.len() as u32,
                    code,
                    long,
                    Some(&raw mut marked),
                )
                .ok()?;
            let (code, long) = inking.bytes();
            device
                .CreatePixelShader(
                    code,
                    long,
                    None::<&b::ID3D11ClassLinkage>,
                    Some(&raw mut ink),
                )
                .ok()?;
        }
        let mut told = None;
        let told_as = b::D3D11_BUFFER_DESC {
            ByteWidth: core::mem::size_of::<Told>() as u32,
            Usage: b::D3D11_USAGE_DEFAULT,
            BindFlags: b::D3D11_BIND_CONSTANT_BUFFER as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
            StructureByteStride: 0,
        };
        let mut part = None;
        let part_as = b::D3D11_BUFFER_DESC {
            ByteWidth: core::mem::size_of::<[f32; 4]>() as u32,
            ..told_as
        };
        // Everything stands at rest until it is said otherwise.
        let at_rest = [0.0_f32; 4];
        let part_from = b::D3D11_SUBRESOURCE_DATA {
            pSysMem: at_rest.as_ptr().cast(),
            SysMemPitch: 0,
            SysMemSlicePitch: 0,
        };
        let faces_as = b::D3D11_RASTERIZER_DESC {
            FillMode: b::D3D11_FILL_SOLID,
            CullMode: b::D3D11_CULL_BACK,
            // A face is seen from the side where its corners run against the clock.
            FrontCounterClockwise: true.into(),
            DepthBias: 0,
            DepthBiasClamp: 0.0,
            SlopeScaledDepthBias: 0.0,
            // The ground reaches beyond the room the scene is measured by: what lies nearer
            // or further than that room is still drawn, at the room's own edge of depth.
            DepthClipEnable: false.into(),
            ScissorEnable: false.into(),
            MultisampleEnable: true.into(),
            AntialiasedLineEnable: false.into(),
        };
        let depth_as = |writes: bool| b::D3D11_DEPTH_STENCIL_DESC {
            DepthEnable: true.into(),
            DepthWriteMask: if writes {
                b::D3D11_DEPTH_WRITE_MASK_ALL
            } else {
                b::D3D11_DEPTH_WRITE_MASK_ZERO
            },
            DepthFunc: b::D3D11_COMPARISON_LESS_EQUAL,
            ..Default::default()
        };
        let mut through_as = b::D3D11_BLEND_DESC::default();
        if let Some(first) = through_as.RenderTarget.first_mut() {
            *first = b::D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: b::D3D11_BLEND_SRC_ALPHA,
                DestBlend: b::D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: b::D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: b::D3D11_BLEND_ONE,
                DestBlendAlpha: b::D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: b::D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: b::D3D11_COLOR_WRITE_ENABLE_ALL as u8,
            };
        }
        let (mut faces, mut covers, mut veiled, mut through) = (None, None, None, None);
        let (covers_as, veiled_as) = (depth_as(true), depth_as(false));
        // As the light sees it: both sides of every face, pushed a little away from the
        // light by how steeply the face leans from it, so that no face shades itself.
        let casts_as = b::D3D11_RASTERIZER_DESC {
            CullMode: b::D3D11_CULL_NONE,
            DepthBias: 8,
            SlopeScaledDepthBias: 1.6,
            MultisampleEnable: false.into(),
            ..faces_as
        };
        let flat_as = b::D3D11_RASTERIZER_DESC {
            CullMode: b::D3D11_CULL_NONE,
            DepthClipEnable: false.into(),
            MultisampleEnable: false.into(),
            ..faces_as
        };
        let mut laid_as = b::D3D11_BLEND_DESC::default();
        if let Some(first) = laid_as.RenderTarget.first_mut() {
            *first = b::D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: b::D3D11_BLEND_ONE,
                DestBlend: b::D3D11_BLEND_ONE,
                BlendOp: b::D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: b::D3D11_BLEND_ONE,
                DestBlendAlpha: b::D3D11_BLEND_ONE,
                BlendOpAlpha: b::D3D11_BLEND_OP_MAX,
                RenderTargetWriteMask: b::D3D11_COLOR_WRITE_ENABLE_ALL as u8,
            };
        }
        let even_as = b::D3D11_SAMPLER_DESC {
            Filter: b::D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT,
            AddressU: b::D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: b::D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: b::D3D11_TEXTURE_ADDRESS_CLAMP,
            MaxAnisotropy: 1,
            ComparisonFunc: b::D3D11_COMPARISON_NEVER,
            MaxLOD: f32::MAX,
            ..Default::default()
        };
        // Beyond the light's own picture nothing stands between a point and the light.
        let nearer_as = b::D3D11_SAMPLER_DESC {
            Filter: b::D3D11_FILTER_COMPARISON_MIN_MAG_LINEAR_MIP_POINT,
            AddressU: b::D3D11_TEXTURE_ADDRESS_BORDER,
            AddressV: b::D3D11_TEXTURE_ADDRESS_BORDER,
            AddressW: b::D3D11_TEXTURE_ADDRESS_BORDER,
            ComparisonFunc: b::D3D11_COMPARISON_LESS_EQUAL,
            BorderColor: [1.0; 4],
            ..even_as
        };
        let (mut casts, mut flat, mut laid, mut even, mut nearer) = (None, None, None, None, None);
        // A mark's colours come each times how solid it is, so one laid over another, and a
        // run of words over a surface, keep their edges clean.
        let mut over_as = b::D3D11_BLEND_DESC::default();
        if let Some(first) = over_as.RenderTarget.first_mut() {
            *first = b::D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: b::D3D11_BLEND_ONE,
                DestBlend: b::D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: b::D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: b::D3D11_BLEND_ONE,
                DestBlendAlpha: b::D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: b::D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: b::D3D11_COLOR_WRITE_ENABLE_ALL as u8,
            };
        }
        let plain_as = b::D3D11_DEPTH_STENCIL_DESC {
            DepthEnable: false.into(),
            DepthWriteMask: b::D3D11_DEPTH_WRITE_MASK_ZERO,
            DepthFunc: b::D3D11_COMPARISON_ALWAYS,
            ..Default::default()
        };
        let (mut over, mut plain) = (None, None);
        // SAFETY: each is asked with a description of its own kind, and written to an
        // `Option` of the interface asked for.
        unsafe {
            device
                .CreateBuffer(&raw const told_as, None, Some(&raw mut told))
                .ok()?;
            device
                .CreateBuffer(
                    &raw const part_as,
                    Some(&raw const part_from),
                    Some(&raw mut part),
                )
                .ok()?;
            device
                .CreateRasterizerState(&raw const faces_as, Some(&raw mut faces))
                .ok()?;
            device
                .CreateDepthStencilState(&raw const covers_as, Some(&raw mut covers))
                .ok()?;
            device
                .CreateDepthStencilState(&raw const veiled_as, Some(&raw mut veiled))
                .ok()?;
            device
                .CreateBlendState(&raw const through_as, Some(&raw mut through))
                .ok()?;
            device
                .CreateRasterizerState(&raw const casts_as, Some(&raw mut casts))
                .ok()?;
            device
                .CreateRasterizerState(&raw const flat_as, Some(&raw mut flat))
                .ok()?;
            device
                .CreateBlendState(&raw const laid_as, Some(&raw mut laid))
                .ok()?;
            device
                .CreateSamplerState(&raw const even_as, Some(&raw mut even))
                .ok()?;
            device
                .CreateSamplerState(&raw const nearer_as, Some(&raw mut nearer))
                .ok()?;
            device
                .CreateBlendState(&raw const over_as, Some(&raw mut over))
                .ok()?;
            device
                .CreateDepthStencilState(&raw const plain_as, Some(&raw mut plain))
                .ok()?;
        }
        Ok(Self {
            device,
            context,
            factory,
            stand: stand.ok_or_else(failed)?,
            light: light.ok_or_else(failed)?,
            corners: corners.ok_or_else(failed)?,
            told: told.ok_or_else(failed)?,
            part: part.ok_or_else(failed)?,
            faces: faces.ok_or_else(failed)?,
            covers: covers.ok_or_else(failed)?,
            veiled: veiled.ok_or_else(failed)?,
            through: through.ok_or_else(failed)?,
            cast: cast.ok_or_else(failed)?,
            casts: casts.ok_or_else(failed)?,
            lay: lay.ok_or_else(failed)?,
            patch: patch.ok_or_else(failed)?,
            laid: laid.ok_or_else(failed)?,
            flat: flat.ok_or_else(failed)?,
            even: even.ok_or_else(failed)?,
            nearer: nearer.ok_or_else(failed)?,
            // Where the processor alone draws, the light's own picture is a quarter the size.
            shade: if software { 1024 } else { 2048 },
            software,
            named,
            mark: mark.ok_or_else(failed)?,
            ink: ink.ok_or_else(failed)?,
            marked: marked.ok_or_else(failed)?,
            over: over.ok_or_else(failed)?,
            plain: plain.ok_or_else(failed)?,
            inks: RefCell::new(None),
            unwritten: Cell::new(false),
            refused: RefCell::new(None),
        })
    }

    /// A picture `wide` by `high` of `format` that is drawn into as `bound` says and read
    /// afterwards, with what reads it.
    fn picture(
        &self,
        (wide, high): (u32, u32),
        format: b::DXGI_FORMAT,
        bound: i32,
        read_as: b::DXGI_FORMAT,
    ) -> Result<(b::ID3D11Texture2D, b::ID3D11ShaderResourceView)> {
        let asked = b::D3D11_TEXTURE2D_DESC {
            Width: wide,
            Height: high,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: b::DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: b::D3D11_USAGE_DEFAULT,
            BindFlags: (bound | b::D3D11_BIND_SHADER_RESOURCE) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let read = b::D3D11_SHADER_RESOURCE_VIEW_DESC {
            Format: read_as,
            ViewDimension: b::D3D_SRV_DIMENSION_TEXTURE2D,
            Anonymous: b::D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: b::D3D11_TEX2D_SRV {
                    MostDetailedMip: 0,
                    MipLevels: 1,
                },
            },
        };
        let (mut picture, mut reads) = (None, None);
        // SAFETY: the picture is asked with a whole description, and read as its own kind.
        unsafe {
            self.device
                .CreateTexture2D(&raw const asked, None, Some(&raw mut picture))
                .ok()?;
            let picture = picture.ok_or_else(failed)?;
            self.device
                .CreateShaderResourceView(&picture, Some(&raw const read), Some(&raw mut reads))
                .ok()?;
            Ok((picture, reads.ok_or_else(failed)?))
        }
    }

    /// The picture of the ground that lamps are laid into.
    fn plan(&self) -> Result<Lamps> {
        let (picture, reads) = self.picture(
            (PLAN * 2, PLAN),
            b::DXGI_FORMAT_R16G16B16A16_FLOAT,
            b::D3D11_BIND_RENDER_TARGET,
            b::DXGI_FORMAT_R16G16B16A16_FLOAT,
        )?;
        let mut onto = None;
        // SAFETY: a view of a picture this device made to be drawn into.
        unsafe {
            self.device
                .CreateRenderTargetView(&picture, None, Some(&raw mut onto))
                .ok()?;
        }
        Ok(Lamps {
            onto: onto.ok_or_else(failed)?,
            reads,
        })
    }

    /// The light's own picture of the scene, where the computer draws one.
    fn shade(&self) -> Result<Option<Shade>> {
        if self.shade == 0 {
            return Ok(None);
        }
        let (picture, reads) = self.picture(
            (self.shade, self.shade),
            b::DXGI_FORMAT_R32_TYPELESS,
            b::D3D11_BIND_DEPTH_STENCIL,
            b::DXGI_FORMAT_R32_FLOAT,
        )?;
        let deep_as = b::D3D11_DEPTH_STENCIL_VIEW_DESC {
            Format: b::DXGI_FORMAT_D32_FLOAT,
            ViewDimension: b::D3D11_DSV_DIMENSION_TEXTURE2D,
            Flags: 0,
            Anonymous: b::D3D11_DEPTH_STENCIL_VIEW_DESC_0 {
                Texture2D: b::D3D11_TEX2D_DSV { MipSlice: 0 },
            },
        };
        let mut deep = None;
        // SAFETY: a view of a picture this device made to hold depths.
        unsafe {
            self.device
                .CreateDepthStencilView(&picture, Some(&raw const deep_as), Some(&raw mut deep))
                .ok()?;
        }
        Ok(Some(Shade {
            deep: deep.ok_or_else(failed)?,
            reads,
        }))
    }

    /// `corners` and `order` as the chip holds them.
    fn buffers(
        &self,
        corners: &[f32],
        order: &[u32],
    ) -> Result<Option<(b::ID3D11Buffer, b::ID3D11Buffer)>> {
        if corners.is_empty() || order.is_empty() {
            return Ok(None);
        }
        let buffer = |bytes: u32, bound: i32| b::D3D11_BUFFER_DESC {
            ByteWidth: bytes,
            Usage: b::D3D11_USAGE_DEFAULT,
            BindFlags: bound as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
            StructureByteStride: 0,
        };
        let from = |at: *const core::ffi::c_void| b::D3D11_SUBRESOURCE_DATA {
            pSysMem: at,
            SysMemPitch: 0,
            SysMemSlicePitch: 0,
        };
        let (mut held_corners, mut held_order) = (None, None);
        let corners_as = buffer(size_of_val_u32(corners), b::D3D11_BIND_VERTEX_BUFFER);
        let corners_from = from(corners.as_ptr().cast());
        let order_as = buffer(size_of_val_u32(order), b::D3D11_BIND_INDEX_BUFFER);
        let order_from = from(order.as_ptr().cast());
        // SAFETY: each buffer is filled from a slice that is kept until the call is over,
        // within the length the description gives.
        unsafe {
            self.device
                .CreateBuffer(
                    &raw const corners_as,
                    Some(&raw const corners_from),
                    Some(&raw mut held_corners),
                )
                .ok()?;
            self.device
                .CreateBuffer(
                    &raw const order_as,
                    Some(&raw const order_from),
                    Some(&raw mut held_order),
                )
                .ok()?;
        }
        Ok(Some((
            held_corners.ok_or_else(failed)?,
            held_order.ok_or_else(failed)?,
        )))
    }

    /// A swap chain `pixels` wide and high, for the window's compositor to lay under its own
    /// drawing.
    fn chain(&self, pixels: (u32, u32)) -> Result<b::IDXGISwapChain1> {
        let asked = b::DXGI_SWAP_CHAIN_DESC1 {
            Width: pixels.0.max(1),
            Height: pixels.1.max(1),
            Format: b::DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: b::DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: b::DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: b::DXGI_SCALING_STRETCH,
            SwapEffect: b::DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: b::DXGI_ALPHA_MODE_IGNORE,
            Flags: 0,
        };
        // SAFETY: the device is the one the chain is to draw by, and the description is whole.
        unsafe {
            self.factory.CreateSwapChainForComposition(
                &self.device,
                &raw const asked,
                None::<&b::IDXGIOutput>,
            )
        }
    }

    /// What a chain `pixels` wide and high is drawn into: its own picture, and before it one
    /// with several samples to a point, and a depth to each, where the device makes them.
    fn target(&self, chain: &b::IDXGISwapChain1, pixels: (u32, u32)) -> Result<Target> {
        // SAFETY: a chain's first picture is a texture of the device that made the chain.
        let back: b::ID3D11Texture2D = unsafe { chain.GetBuffer(0)? };
        let picture = |format: b::DXGI_FORMAT, samples: u32, bound: i32| b::D3D11_TEXTURE2D_DESC {
            Width: pixels.0.max(1),
            Height: pixels.1.max(1),
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: b::DXGI_SAMPLE_DESC {
                Count: samples,
                Quality: 0,
            },
            Usage: b::D3D11_USAGE_DEFAULT,
            BindFlags: bound as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        for samples in [4, 1] {
            let made = (|| -> Result<Target> {
                let (mut smoothed, mut depth) = (None, None);
                let (mut onto, mut deep) = (None, None);
                let depth_as = picture(
                    b::DXGI_FORMAT_D32_FLOAT,
                    samples,
                    b::D3D11_BIND_DEPTH_STENCIL,
                );
                let smoothed_as = picture(
                    b::DXGI_FORMAT_B8G8R8A8_UNORM,
                    samples,
                    b::D3D11_BIND_RENDER_TARGET,
                );
                // SAFETY: each picture is asked with a whole description, and each view of a
                // picture this device made.
                unsafe {
                    self.device
                        .CreateTexture2D(&raw const depth_as, None, Some(&raw mut depth))
                        .ok()?;
                    let depth = depth.ok_or_else(failed)?;
                    self.device
                        .CreateDepthStencilView(&depth, None, Some(&raw mut deep))
                        .ok()?;
                    if samples > 1 {
                        self.device
                            .CreateTexture2D(&raw const smoothed_as, None, Some(&raw mut smoothed))
                            .ok()?;
                        let smoothed = smoothed.as_ref().ok_or_else(failed)?;
                        self.device
                            .CreateRenderTargetView(smoothed, None, Some(&raw mut onto))
                            .ok()?;
                    } else {
                        self.device
                            .CreateRenderTargetView(&back, None, Some(&raw mut onto))
                            .ok()?;
                    }
                }
                let onto = onto.ok_or_else(failed)?;
                // What is laid over the finished picture is drawn into the chain's own.
                let shown = if samples > 1 {
                    let mut shown = None;
                    // SAFETY: a view of the chain's own picture, which this device made.
                    unsafe {
                        self.device
                            .CreateRenderTargetView(&back, None, Some(&raw mut shown))
                            .ok()?;
                    }
                    shown.ok_or_else(failed)?
                } else {
                    onto.clone()
                };
                Ok(Target {
                    back: back.clone(),
                    smoothed,
                    onto,
                    shown,
                    deep: deep.ok_or_else(failed)?,
                })
            })();
            if made.is_ok() || samples == 1 {
                return made;
            }
        }
        Err(failed())
    }

    /// `forms` as the chip holds them.
    /// What answers her pointer, each thing with its edges as the chip holds them. A thing
    /// whose edges the chip refuses answers without them.
    fn risen(&self, lifted: Vec<Lifted>) -> Vec<Risen> {
        lifted
            .into_iter()
            .map(|lifted| {
                let brow = self.lines(&lifted.edges).ok().flatten();
                Risen { lifted, brow }
            })
            .collect()
    }

    /// `corners` as the chip holds them, with how many they are: what is drawn as lines.
    fn lines(&self, corners: &[f32]) -> Result<Option<(b::ID3D11Buffer, u32)>> {
        let many = (corners.len() / CORNER) as u32;
        if many < 2 {
            return Ok(None);
        }
        let as_corners = b::D3D11_BUFFER_DESC {
            ByteWidth: size_of_val_u32(corners),
            Usage: b::D3D11_USAGE_DEFAULT,
            BindFlags: b::D3D11_BIND_VERTEX_BUFFER as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
            StructureByteStride: 0,
        };
        let from = b::D3D11_SUBRESOURCE_DATA {
            pSysMem: corners.as_ptr().cast(),
            SysMemPitch: 0,
            SysMemSlicePitch: 0,
        };
        let mut held = None;
        // SAFETY: the buffer is filled from a slice that is kept until the call is over,
        // within the length the description gives.
        unsafe {
            self.device
                .CreateBuffer(
                    &raw const as_corners,
                    Some(&raw const from),
                    Some(&raw mut held),
                )
                .ok()?;
        }
        Ok(held.map(|held| (held, many)))
    }

    fn held(&self, forms: &Forms) -> Result<Option<Held>> {
        Ok(self
            .buffers(&forms.corners, &forms.order)?
            .map(|(corners, order)| Held {
                corners,
                order,
                casts: forms.casts.min(forms.order.len()) as u32,
                solid: forms.solid.min(forms.order.len()) as u32,
                all: forms.order.len() as u32,
            }))
    }
}

/// What a scene is drawn into.
struct Target {
    back: b::ID3D11Texture2D,
    /// The picture with several samples to a point, where there is one.
    smoothed: Option<b::ID3D11Texture2D>,
    onto: b::ID3D11RenderTargetView,
    /// The chain's own picture, as what is laid over the finished one is drawn into it.
    shown: b::ID3D11RenderTargetView,
    deep: b::ID3D11DepthStencilView,
}

/// A flat thing of a scene as it is drawn: its marks, and where it comes from while it is on
/// its way to where it stands.
struct Marked {
    thing: marks::Thing,
    from: Option<((f64, f64, f64), Way)>,
}

impl Marked {
    /// Where it stands at `now`, and whether it is still on its way.
    fn place_at(&self, now: Instant) -> ((f64, f64, f64), bool) {
        let to = self.thing.place;
        match &self.from {
            Some((from, way)) => {
                let (share, goes) = way.share(now);
                let mix = |from: f64, to: f64| from + (to - from) * share;
                (
                    (mix(from.0, to.0), mix(from.1, to.1), mix(from.2, to.2)),
                    goes,
                )
            }
            None => (to, false),
        }
    }
}

/// A scene's solids as the chip holds them.
struct Held {
    corners: b::ID3D11Buffer,
    order: b::ID3D11Buffer,
    casts: u32,
    solid: u32,
    all: u32,
}

/// The picture of the ground that lamps are laid into: what draws into it, and what reads it.
struct Lamps {
    onto: b::ID3D11RenderTargetView,
    reads: b::ID3D11ShaderResourceView,
}

/// The light's own picture of the scene.
struct Shade {
    deep: b::ID3D11DepthStencilView,
    reads: b::ID3D11ShaderResourceView,
}

/// What is laid into a scene's picture of the ground, as the chip holds it.
struct Patches {
    corners: b::ID3D11Buffer,
    order: b::ID3D11Buffer,
    lower: u32,
    all: u32,
}

/// One scene.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each says of one picture whether it is to be made again"
)]
struct Scene {
    chain: b::IDXGISwapChain1,
    pixels: (u32, u32),
    target: Option<Target>,
    held: Option<Held>,
    reach: (Point, Point),
    sight: Option<Sight>,
    light: Light,
    ground: Point,
    /// Whether something of it changed since it was last drawn.
    stale: bool,
    /// The picture of its ground: what is laid into it, the ground it covers now, and
    /// whether it is to be made again.
    patches: Option<Patches>,
    upper: Option<f64>,
    lamps: Option<Lamps>,
    plan: Option<lit::Plan>,
    relay: bool,
    /// The light's own picture, and whether it is to be made again.
    shade: Option<Shade>,
    recast: bool,
    /// What is on its way, as it was last drawn, and whether all of it has been drawn where
    /// it comes to rest.
    moving: Vec<Moving>,
    moved: Option<Held>,
    kindling: Vec<Kindling>,
    kindled: Option<Patches>,
    arrived: bool,
    /// What answers her pointer, and whether all of it has been drawn where it comes to rest.
    lifted: Vec<Risen>,
    risen: bool,
    /// The light it had, and since when it is becoming the light it has.
    dawning: Option<(Light, Instant)>,
    /// The way to the light that the light's own picture was last made from.
    cast_from: Point,
    /// What stands flat in it, and whether words of it are still to be written.
    marks: Vec<Marked>,
    owed: Cell<bool>,
}

impl Scene {
    fn moving(&self) -> bool {
        self.sight.as_ref().is_some_and(|sight| sight.now().1)
            || !self.arrived
            || !self.risen
            || self.dawning.is_some()
            || self.marks.iter().any(|marked| marked.from.is_some())
            || self.owed.get()
    }

    /// The light that falls on the scene now: the one it has, or one between that and the
    /// one it had, while it dawns.
    fn light_now(&mut self) -> Light {
        let Some((was, since)) = self.dawning else {
            return self.light;
        };
        let through = since.elapsed().as_secs_f64() / DAWNS;
        if through >= 1.0 {
            self.dawning = None;
            return self.light;
        }
        was.toward(&self.light, through * through * (3.0 - 2.0 * through))
    }

    /// Makes what is on its way corners for where each stands at this moment.
    fn carry(&mut self, device: &Kit) -> Result<()> {
        if self.arrived {
            return Ok(());
        }
        let now = Instant::now();
        let mut still = false;
        if self.moving.is_empty() {
            self.moved = None;
        } else {
            let mut corners: Vec<f32> = Vec::new();
            let (mut casts, mut solid, mut pale): (Vec<u32>, Vec<u32>, Vec<u32>) =
                (Vec::new(), Vec::new(), Vec::new());
            for moving in &self.moving {
                let (share, goes) = moving.way.share(now);
                still |= goes;
                let stands = moving.from.toward(&moving.to, share, moving.way.over);
                let [_, _, _, how_solid] = stands.colour;
                let order = if how_solid < 1.0 {
                    &mut pale
                } else if moving.casts {
                    &mut casts
                } else {
                    &mut solid
                };
                lit::stand(&mut corners, order, &moving.mesh, &stands, moving.takes);
            }
            let (casting, solids) = (casts.len(), casts.len() + solid.len());
            casts.extend(solid);
            casts.extend(pale);
            self.moved = device
                .buffers(&corners, &casts)?
                .map(|(corners, order)| Held {
                    corners,
                    order,
                    casts: casting as u32,
                    solid: solids as u32,
                    all: casts.len() as u32,
                });
            // Where the chip draws, what is carried throws its shade as it goes.
            if casting > 0 && !device.software {
                self.recast = true;
            }
        }
        if self.kindling.is_empty() {
            if self.kindled.take().is_some() {
                self.relay = true;
            }
        } else {
            let mut corners: Vec<f32> = Vec::new();
            let (mut lower, mut upper): (Vec<u32>, Vec<u32>) = (Vec::new(), Vec::new());
            for lamp in &self.kindling {
                let (share, goes) = lamp.way.share(now);
                still |= goes;
                let mix = |from: f64, to: f64| from + (to - from) * share;
                let (from_at, from_reach, from_colour) = lamp.from;
                let (to_at, to_reach, to_colour) = lamp.to;
                let [r, g, b, a] = from_colour;
                let [r2, g2, b2, a2] = to_colour;
                lit::lay(
                    &mut corners,
                    if lamp.upper { &mut upper } else { &mut lower },
                    (mix(from_at.0, to_at.0), mix(from_at.1, to_at.1)),
                    (mix(from_reach.0, to_reach.0), mix(from_reach.1, to_reach.1)),
                    lit::Patch::Lamp([mix(r, r2), mix(g, g2), mix(b, b2), mix(a, a2)]),
                );
            }
            let below = lower.len();
            lower.extend(upper);
            self.kindled = device
                .buffers(&corners, &lower)?
                .map(|(corners, order)| Patches {
                    corners,
                    order,
                    lower: below as u32,
                    all: lower.len() as u32,
                });
            self.relay = true;
        }
        self.arrived = !still;
        Ok(())
    }

    /// Sets the corners and their order that the next drawing draws.
    ///
    /// # Safety
    /// Both buffers are of `device`.
    unsafe fn corners(device: &Kit, corners: &b::ID3D11Buffer, order: &b::ID3D11Buffer) {
        let context = &device.context;
        let held = [Some(corners.clone())];
        let (stride, from) = ([(CORNER * 4) as u32], [0_u32]);
        let told = [Some(device.told.clone()), Some(device.part.clone())];
        // SAFETY: each array is given with its own count and kept until the call is over.
        unsafe {
            context.IASetInputLayout(&device.corners);
            context.IASetPrimitiveTopology(b::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.IASetVertexBuffers(
                0,
                1,
                Some(held.as_ptr()),
                Some(stride.as_ptr()),
                Some(from.as_ptr()),
            );
            context.IASetIndexBuffer(order, b::DXGI_FORMAT_R32_UINT, 0);
            context.VSSetConstantBuffers(0, 2, Some(told.as_ptr()));
            context.PSSetConstantBuffers(0, 2, Some(told.as_ptr()));
        }
    }

    /// How each thing that answers her pointer stands at `now`, part by part; lets go of what
    /// has come back to rest, and keeps whether anything is still on its way.
    fn lifted_at(&mut self, now: Instant) -> Vec<((u32, u32), Raised)> {
        let mut still = false;
        let mut stands = Vec::new();
        self.lifted.retain(|risen| {
            let (raised, goes) = risen.lifted.rising.at(now);
            still |= goes;
            if raised != Raised::REST {
                stands.extend(risen.lifted.parts.iter().map(|part| (*part, raised)));
            }
            goes || risen.lifted.rising.to != Raised::REST
        });
        self.risen = !still;
        stands
    }

    /// Draws the edges round the top of each thing that answers her pointer, as that thing
    /// stands at `now`: a line along each edge in its solid's own paint, taking so much more
    /// light than its top, a hair proud of the faces that meet there.
    ///
    /// # Safety
    /// The programs, the states and what a picture is told are set as for what is seen
    /// through.
    unsafe fn brows(&self, device: &Kit, now: Instant) {
        let context = &device.context;
        for risen in &self.lifted {
            let Some((corners, many)) = &risen.brow else {
                continue;
            };
            let (raised, _) = risen.lifted.rising.at(now);
            if raised.edge <= 0.0 {
                continue;
            }
            let held = [Some(corners.clone())];
            let (stride, from) = ([(CORNER * 4) as u32], [0_u32]);
            let told = [raised.rise as f32, 0.0, raised.edge as f32, 0.0];
            // SAFETY: each array is given with its own count and kept until the call is
            // over; the corners drawn are as many as the buffer holds.
            unsafe {
                context.IASetInputLayout(&device.corners);
                context.IASetPrimitiveTopology(b::D3D_PRIMITIVE_TOPOLOGY_LINELIST);
                context.IASetVertexBuffers(
                    0,
                    1,
                    Some(held.as_ptr()),
                    Some(stride.as_ptr()),
                    Some(from.as_ptr()),
                );
                context.UpdateSubresource(&device.part, 0, None, told.as_ptr().cast(), 0, 0);
                context.Draw(*many, 0);
            }
        }
    }

    /// Draws the corners from `from` up to `to` of what stands: each part of a thing that
    /// answers her pointer as that thing stands, and everything else at rest.
    ///
    /// # Safety
    /// The buffers that hold those corners are set, and are of `device`.
    unsafe fn parts(device: &Kit, from: u32, to: u32, lifted: &[((u32, u32), Raised)]) {
        let context = &device.context;
        for (begins, long, raised) in lifted::parts(from, to, lifted) {
            let told = [raised.rise as f32, raised.light as f32, 0.0, 0.0];
            // SAFETY: what is told is read within its own size; the corners drawn lie
            // within the buffers set.
            unsafe {
                context.UpdateSubresource(&device.part, 0, None, told.as_ptr().cast(), 0, 0);
                context.DrawIndexed(long, begins, 0);
            }
        }
    }

    /// Lays the lamps and the shade of things on their floors into the picture of the
    /// ground, each half by itself.
    fn lay(&self, device: &Kit, lamps: &Lamps) {
        let context = &device.context;
        let half = |left: f32| b::D3D11_VIEWPORT {
            TopLeftX: left,
            TopLeftY: 0.0,
            Width: PLAN as f32,
            Height: PLAN as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        // SAFETY: every state, buffer and view named is of this device and kept until the
        // picture is drawn; each array is given with its own count.
        unsafe {
            let none = [None::<b::ID3D11ShaderResourceView>, None];
            context.PSSetShaderResources(0, 2, Some(none.as_ptr()));
            let onto = [Some(lamps.onto.clone())];
            context.OMSetRenderTargets(1, Some(onto.as_ptr()), None::<&b::ID3D11DepthStencilView>);
            context.ClearRenderTargetView(&lamps.onto, [0.0_f32; 4].as_ptr());
            context.VSSetShader(&device.lay, None, 0);
            context.PSSetShader(&device.patch, None, 0);
            context.RSSetState(&device.flat);
            context.OMSetDepthStencilState(None::<&b::ID3D11DepthStencilState>, 0);
            context.OMSetBlendState(&device.laid, None, u32::MAX);
            let (left, right) = (half(0.0), half(PLAN as f32));
            for patches in self.patches.iter().chain(&self.kindled) {
                Self::corners(device, &patches.corners, &patches.order);
                if patches.lower > 0 {
                    context.RSSetViewports(1, Some(&raw const left));
                    context.DrawIndexed(patches.lower, 0, 0);
                }
                if patches.all > patches.lower {
                    context.RSSetViewports(1, Some(&raw const right));
                    context.DrawIndexed(patches.all - patches.lower, patches.lower, 0);
                }
            }
        }
    }

    /// Draws the scene as the light that throws shade sees it: how near to the light the
    /// nearest thing stands, at every point of the light's own picture.
    fn cast(&self, device: &Kit, shade: &Shade) {
        let context = &device.context;
        let whole = b::D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: device.shade as f32,
            Height: device.shade as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        // SAFETY: as in `lay`.
        unsafe {
            let none = [None::<b::ID3D11ShaderResourceView>, None];
            context.PSSetShaderResources(0, 2, Some(none.as_ptr()));
            context.OMSetRenderTargets(0, None, &shade.deep);
            context.ClearDepthStencilView(&shade.deep, b::D3D11_CLEAR_DEPTH as u32, 1.0, 0);
            context.VSSetShader(&device.cast, None, 0);
            context.PSSetShader(None::<&b::ID3D11PixelShader>, None, 0);
            context.RSSetState(&device.casts);
            context.RSSetViewports(1, Some(&raw const whole));
            context.OMSetDepthStencilState(&device.covers, 0);
            context.OMSetBlendState(None::<&b::ID3D11BlendState>, None, u32::MAX);
            for held in self.held.iter().chain(&self.moved) {
                if held.casts > 0 {
                    Self::corners(device, &held.corners, &held.order);
                    context.DrawIndexed(held.casts, 0, 0);
                }
            }
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one picture: what it is told, and its three passes in order"
    )]
    #[allow(
        clippy::float_cmp,
        reason = "the way to the light is held against the way the light's picture was made from"
    )]
    fn draw(&mut self, device: &Kit) -> Result<Option<std::time::Duration>> {
        let began = Instant::now();
        self.stale = false;
        let Some(sight) = self.sight else {
            return Ok(None);
        };
        if self.pixels.0 == 0 || self.pixels.1 == 0 {
            return Ok(None);
        }
        if self.target.is_none() {
            self.target = Some(device.target(&self.chain, self.pixels)?);
        }
        if self.lamps.is_none() {
            self.lamps = Some(device.plan()?);
            self.relay = true;
        }
        if self.shade.is_none() && device.shade > 0 {
            self.shade = device.shade()?;
            self.recast = true;
        }
        self.carry(device)?;
        let lifted = self.lifted_at(began);
        // A flat thing that has come to where it stands is at rest from this picture on.
        for marked in &mut self.marks {
            if marked
                .from
                .as_ref()
                .is_some_and(|(_, way)| !way.share(began).1)
            {
                marked.from = None;
            }
        }
        let light = self.light_now();
        if light.towards != self.cast_from {
            self.cast_from = light.towards;
            self.recast = true;
        }
        let (seen, moving) = sight.now();
        let (least, most) = self.reach;
        // The ground the picture of lamps covers: what the camera holds in sight where it
        // rests and, while it is on its way, where it set out from as well, so that nothing
        // she can see on the way lies outside it.
        let sights: Vec<Seen> = match &sight.glide {
            Some((steps, ..)) if moving => steps
                .first()
                .copied()
                .into_iter()
                .chain([sight.rest])
                .collect(),
            _ => vec![sight.rest],
        };
        let wanted = lit::Plan::under(&sights, sight.room, least, most, self.upper);
        if self.plan.is_none_or(|plan| !plan.near(&wanted)) {
            self.plan = Some(wanted);
            self.relay = true;
        }
        let plan = self.plan.unwrap_or(wanted);
        let towards = crate::logic::solid::unit(light.towards);
        // The light sees everything that stands, and the ground about it.
        let [lx, _, lz] = least;
        let [mx, my, mz] = most;
        let to_light = lit::seen_by_light(towards, [lx, -0.1, lz], [mx, my + 0.1, mz]);
        let wide = |of: Point, last: f64| {
            let [one, two, three] = of;
            [one as f32, two as f32, three as f32, last as f32]
        };
        let (reads_from, upper_at) = plan.upper.map_or((f64::from(f32::MAX), 0.0), |upper| {
            (upper - lit::BENEATH_UPPER, upper)
        });
        let mut told = Told {
            to_glass: lit::numbers(&lit::drawn_by(&seen, sight.room, least, most)),
            to_light: lit::numbers(&to_light),
            towards: wide(towards, light.lamps),
            key: wide(light.key, light.exposure),
            above: wide(light.above, reads_from),
            below: wide(light.below, upper_at),
            plan: [
                plan.corner.0 as f32,
                plan.corner.1 as f32,
                (1.0 / plan.size.0) as f32,
                (1.0 / plan.size.1) as f32,
            ],
            has: [
                if self.shade.is_some() {
                    1.0 / device.shade.max(1) as f32
                } else {
                    0.0
                },
                1.0,
                0.0,
                light.film.clamp(0.0, 1.0) as f32,
            ],
        };
        // The ground beyond everything that stands, as open ground lies in this light.
        let [_, up, _] = towards;
        let open = |ground: f64, key: f64, above: f64| {
            lit::shown_by(
                ground * (key * up.max(0.0) + above),
                light.exposure,
                light.film,
            ) as f32
        };
        let [gr, gg, gb] = self.ground;
        let [kr, kg, kb] = light.key;
        let [ar, ag, ab] = light.above;
        let clear = [open(gr, kr, ar), open(gg, kg, ag), open(gb, kb, ab), 1.0];
        let context = &device.context;
        let view = b::D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: self.pixels.0 as f32,
            Height: self.pixels.1 as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        // SAFETY: what is told is read within its own size.
        let tell = |told: &Told| unsafe {
            context.UpdateSubresource(
                &device.told,
                0,
                None,
                core::ptr::from_ref(told).cast(),
                0,
                0,
            );
        };
        tell(&told);
        if self.relay
            && let Some(lamps) = &self.lamps
        {
            self.lay(device, lamps);
            self.relay = false;
        }
        if self.recast
            && let Some(shade) = &self.shade
        {
            self.cast(device, shade);
            self.recast = false;
        }
        let Some(target) = &self.target else {
            return Ok(None);
        };
        told.has[2] = 1.0;
        tell(&told);
        // SAFETY: every state, buffer and view named is of this device and kept until the
        // frame is drawn; each array is given with its own count.
        unsafe {
            let onto = [Some(target.onto.clone())];
            context.OMSetRenderTargets(1, Some(onto.as_ptr()), &target.deep);
            context.RSSetViewports(1, Some(&raw const view));
            context.ClearRenderTargetView(&target.onto, clear.as_ptr());
            context.ClearDepthStencilView(&target.deep, b::D3D11_CLEAR_DEPTH as u32, 1.0, 0);
            let reads = [
                self.lamps.as_ref().map(|lamps| lamps.reads.clone()),
                self.shade.as_ref().map(|shade| shade.reads.clone()),
            ];
            let by = [Some(device.even.clone()), Some(device.nearer.clone())];
            context.PSSetShaderResources(0, 2, Some(reads.as_ptr()));
            context.PSSetSamplers(0, 2, Some(by.as_ptr()));
            context.VSSetShader(&device.stand, None, 0);
            context.PSSetShader(&device.light, None, 0);
            context.RSSetState(&device.faces);
            // Everything solid, what stands and what is on its way; and then, over all of
            // it, everything that is seen through.
            context.OMSetDepthStencilState(&device.covers, 0);
            context.OMSetBlendState(None::<&b::ID3D11BlendState>, None, u32::MAX);
            // What answers her pointer is of what stands; what is on its way answers
            // nothing until it has come to rest.
            let none: &[((u32, u32), Raised)] = &[];
            for (held, lifted) in [(&self.held, lifted.as_slice()), (&self.moved, none)] {
                if let Some(held) = held
                    && held.solid > 0
                {
                    Self::corners(device, &held.corners, &held.order);
                    Self::parts(device, 0, held.solid, lifted);
                }
            }
            context.OMSetDepthStencilState(&device.veiled, 0);
            context.OMSetBlendState(&device.through, None, u32::MAX);
            for (held, lifted) in [(&self.held, lifted.as_slice()), (&self.moved, none)] {
                if let Some(held) = held
                    && held.all > held.solid
                {
                    Self::corners(device, &held.corners, &held.order);
                    Self::parts(device, held.solid, held.all, lifted);
                }
            }
            self.brows(device, began);
            if let Some(smoothed) = &target.smoothed {
                context.ResolveSubresource(
                    &target.back,
                    0,
                    smoothed,
                    0,
                    b::DXGI_FORMAT_B8G8R8A8_UNORM,
                );
            }
            // What stands flat, over all of it and in the same picture: a word is where its
            // thing is at every picture.
            if !self.marks.is_empty()
                && !device.unwritten.get()
                && let Err(refused) = self.mark(device, target, &seen, moving, sight.room)
            {
                device.unwritten.set(true);
                *device.refused.borrow_mut() = Some(Trouble::of(WORDS, &refused));
            }
            // Everything asked of the chip is handed over before the picture is timed.
            context.Flush();
            let made = began.elapsed();
            // Shown at the screen's next picture: while a camera is on its way this is what
            // paces the drawing.
            self.chain.Present(1, 0).ok()?;
            Ok(Some(made))
        }
    }

    /// The corners of everything that stands flat in the scene, each where it is drawn at
    /// `now` as `seen` sees the scene: every surface, and every run of words where it lies
    /// in the picture `inks` writes them into. `travels` says that the camera is on its way:
    /// nothing is then held to whole points, so that nothing steps.
    fn marked(
        &self,
        inks: &mut Inks,
        seen: &Seen,
        travels: bool,
        room: (f64, f64),
        now: Instant,
    ) -> Result<(Vec<f32>, Vec<u32>)> {
        let by = marks::scale(room, self.pixels);
        let (wide, high) = (f64::from(self.pixels.0), f64::from(self.pixels.1));
        let whole = Inks::side();
        let (mut corners, mut order): (Vec<f32>, Vec<u32>) = (Vec::new(), Vec::new());
        // Where the picture of words has no room left it is emptied, and everything this
        // picture shows is written into it anew: once.
        for again in [false, true] {
            corners.clear();
            order.clear();
            let mut full = false;
            'things: for marked in &self.marks {
                let (stands, going) = marked.place_at(now);
                let rests = !(travels || going);
                let Some(at) = marks::stands_at(seen, stands, room, self.pixels, rests) else {
                    continue;
                };
                for mark in &marked.thing.marks {
                    let (left, top, across, down) = mark.room;
                    let mut corner = (at.0 + left * by.0, at.1 + top * by.1);
                    if rests {
                        corner = (corner.0.round(), corner.1.round());
                    }
                    let reach = (across * by.0, down * by.1);
                    // What lies wholly outside the picture is neither written nor drawn.
                    if corner.0 > wide
                        || corner.1 > high
                        || corner.0 + reach.0 < 0.0
                        || corner.1 + reach.1 < 0.0
                    {
                        continue;
                    }
                    match &mark.shown {
                        marks::Shown::Plate(plate) => marks::lay(
                            &mut corners,
                            &mut order,
                            corner,
                            reach,
                            self.pixels,
                            marks::Paint::Plate {
                                plate: *plate,
                                seen: 1.0,
                                by: by.0,
                            },
                        ),
                        marks::Shown::Words(words) => match inks.lie(words, (across, down), by.0) {
                            Ok(Some((x, y, w, h))) => {
                                let (x, y, w, h) =
                                    (f64::from(x), f64::from(y), f64::from(w), f64::from(h));
                                marks::lay(
                                    &mut corners,
                                    &mut order,
                                    corner,
                                    (w, h),
                                    self.pixels,
                                    marks::Paint::Words {
                                        lie: (
                                            x / whole,
                                            y / whole,
                                            (x + w) / whole,
                                            (y + h) / whole,
                                        ),
                                        seen: 1.0,
                                    },
                                );
                            }
                            Ok(None) => {}
                            Err(inks::Full) => {
                                full = true;
                                break 'things;
                            }
                        },
                    }
                }
            }
            if !full {
                break;
            }
            if !again {
                inks.empty()?;
            }
        }
        Ok((corners, order))
    }

    /// Draws what stands flat in the scene over its finished picture, in one drawing: the
    /// words read from the one picture they are written into. A run that is new is written
    /// first, as many as this picture can spare the time for.
    fn mark(
        &self,
        device: &Kit,
        target: &Target,
        seen: &Seen,
        travels: bool,
        room: (f64, f64),
    ) -> Result<()> {
        let mut held = device.inks.borrow_mut();
        if held.is_none() {
            *held = Some(Inks::made(&device.device)?);
        }
        let Some(inks) = held.as_mut() else {
            return Ok(());
        };
        let (corners, order) = self.marked(inks, seen, travels, room, Instant::now())?;
        let context = &device.context;
        let writing = Instant::now();
        let wrote = inks.write()?;
        if wrote > 0 {
            // What Windows' drawing of text asked of the chip is done before it is timed.
            // SAFETY: the device's own context, which this thread alone calls.
            unsafe { context.Flush() };
            let lasted = writing.elapsed();
            inks.took(wrote, lasted);
            WRITTEN.fetch_add(wrote as u64, Ordering::Relaxed);
            WRITING.fetch_add(lasted.as_micros() as u64, Ordering::Relaxed);
        }
        MARKS.store((order.len() / 6) as u64, Ordering::Relaxed);
        // A run that is not written yet shows nothing: the picture is drawn again for it.
        self.owed.set(inks.owes());
        let Some((held_corners, held_order)) = device.buffers(&corners, &order)? else {
            return Ok(());
        };
        let view = b::D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: self.pixels.0 as f32,
            Height: self.pixels.1 as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        // SAFETY: every state, buffer and view named is of this device and kept until the
        // marks are drawn; each array is given with its own count.
        unsafe {
            // Windows' drawing of text leaves the device as it pleases: everything a mark is
            // drawn by is set anew, and the next picture sets everything of its own.
            if wrote > 0 {
                context.ClearState();
            }
            let onto = [Some(target.shown.clone())];
            context.OMSetRenderTargets(1, Some(onto.as_ptr()), None::<&b::ID3D11DepthStencilView>);
            context.RSSetViewports(1, Some(&raw const view));
            let buffers = [Some(held_corners)];
            let (stride, from) = ([(marks::CORNER * 4) as u32], [0_u32]);
            context.IASetInputLayout(&device.marked);
            context.IASetPrimitiveTopology(b::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.IASetVertexBuffers(
                0,
                1,
                Some(buffers.as_ptr()),
                Some(stride.as_ptr()),
                Some(from.as_ptr()),
            );
            context.IASetIndexBuffer(&held_order, b::DXGI_FORMAT_R32_UINT, 0);
            context.VSSetShader(&device.mark, None, 0);
            context.PSSetShader(&device.ink, None, 0);
            let reads = [Some(inks.reads.clone())];
            let evenly = [Some(device.even.clone())];
            context.PSSetShaderResources(0, 1, Some(reads.as_ptr()));
            context.PSSetSamplers(0, 1, Some(evenly.as_ptr()));
            context.RSSetState(&device.flat);
            context.OMSetDepthStencilState(&device.plain, 0);
            context.OMSetBlendState(&device.over, None, u32::MAX);
            context.DrawIndexed(order.len() as u32, 0, 0);
            // The picture of words is let go: it is written into before it is next read.
            let none = [None::<b::ID3D11ShaderResourceView>];
            context.PSSetShaderResources(0, 1, Some(none.as_ptr()));
        }
        Ok(())
    }

    /// The scene's room is `pixels` wide and high from now on.
    fn sized(&mut self, device: &Kit, pixels: (u32, u32)) -> Result<()> {
        if pixels == self.pixels {
            return Ok(());
        }
        self.pixels = pixels;
        // A chain's pictures are let go before it is given another size.
        self.target = None;
        // SAFETY: nothing holds the chain's pictures any longer.
        unsafe {
            device
                .context
                .OMSetRenderTargets(0, None, None::<&b::ID3D11DepthStencilView>);
            device.context.Flush();
            self.chain
                .ResizeBuffers(
                    0,
                    pixels.0.max(1),
                    pixels.1.max(1),
                    b::DXGI_FORMAT_UNKNOWN,
                    0,
                )
                .ok()?;
        }
        self.stale = true;
        Ok(())
    }
}

/// What a program's scenes' words cost since it was last told, for whoever asks what its
/// pictures cost: how many marks the last picture held, how many runs of words were written
/// and how many millionths of a second that took, and how often the window's thread read
/// back what Windows laid out, with how long that took it.
pub(super) static MARKS: AtomicU64 = AtomicU64::new(0);
pub(super) static WRITTEN: AtomicU64 = AtomicU64::new(0);
pub(super) static WRITING: AtomicU64 = AtomicU64::new(0);
pub(super) static READS: AtomicU64 = AtomicU64::new(0);
pub(super) static READING: AtomicU64 = AtomicU64::new(0);

/// What the pictures of a program's scenes cost, written to a file for whoever asks: the
/// environment's `PAMBA_SCENES_COST` names the file. A line for the device, then one for each
/// second in which anything was drawn: how many pictures, how long lay between two, and how
/// long this thread took to hand one over to the chip. Where a camera is on its way the
/// pictures should come as often as the screen shows one; where they come less often, the
/// computer cannot carry the scene. What the chip itself spent is not in it: read that from
/// outside, as Task Manager does.
struct Tally {
    file: std::path::PathBuf,
    /// Whether the device has been named in the file.
    named: bool,
    /// When this run of pictures began, how many there were, how long they took to make in
    /// all and at the most, when the last was made, and the longest between two.
    since: Instant,
    pictures: u32,
    making: std::time::Duration,
    slowest: std::time::Duration,
    last: Option<Instant>,
    apart: std::time::Duration,
    longest: std::time::Duration,
}

impl Tally {
    fn asked() -> Option<Self> {
        let file = std::env::var_os("PAMBA_SCENES_COST")?;
        let now = Instant::now();
        Some(Self {
            file: file.into(),
            named: false,
            since: now,
            pictures: 0,
            making: std::time::Duration::ZERO,
            slowest: std::time::Duration::ZERO,
            last: None,
            apart: std::time::Duration::ZERO,
            longest: std::time::Duration::ZERO,
        })
    }

    fn write(&self, line: &str) {
        use std::io::Write as _;
        // A file that cannot be written costs the program nothing: the figures are lost.
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file)
        {
            let _ = writeln!(file, "{line}");
        }
    }

    /// One picture was drawn, which took `made` to make.
    fn drew(&mut self, device: &Kit, made: std::time::Duration) {
        let now = Instant::now();
        if !self.named {
            self.named = true;
            self.write(&format!(
                "{}{}; the light's own picture {} points across",
                device.named,
                if device.software {
                    " (draws by the processor alone)"
                } else {
                    ""
                },
                device.shade
            ));
        }
        // A picture that comes long after the one before begins a run of its own.
        let gap = self.last.map(|last| now.duration_since(last));
        if gap.is_none_or(|gap| gap.as_millis() > 250) {
            self.told();
            self.since = now;
        } else if let Some(gap) = gap {
            self.apart += gap;
            self.longest = self.longest.max(gap);
        }
        self.last = Some(now);
        self.pictures += 1;
        self.making += made;
        self.slowest = self.slowest.max(made);
        if now.duration_since(self.since).as_millis() >= 1000 {
            self.told();
            self.since = now;
        }
    }

    /// Writes the run so far, where it holds more than a picture, and begins another.
    fn told(&mut self) {
        if self.pictures > 1 {
            let each = |whole: std::time::Duration, of: u32| {
                whole.as_secs_f64() * 1000.0 / f64::from(of.max(1))
            };
            let ms = |one: std::time::Duration| one.as_secs_f64() * 1000.0;
            let (written, reads) = (
                WRITTEN.swap(0, Ordering::Relaxed),
                READS.swap(0, Ordering::Relaxed),
            );
            let thousandths = |millionths: u64| millionths as f64 / 1000.0;
            let (writing, reading) = (
                thousandths(WRITING.swap(0, Ordering::Relaxed)),
                thousandths(READING.swap(0, Ordering::Relaxed)),
            );
            self.write(&format!(
                "{} pictures; {:.1} ms between two, {:.1} the longest; {:.1} ms of this thread to hand one over, {:.1} the most; {} marks, {written} runs of words written in {writing:.1} ms; what Windows laid out read {reads} times in {reading:.1} ms of the window's thread",
                self.pictures,
                each(self.apart, self.pictures - 1),
                ms(self.longest),
                each(self.making, self.pictures),
                ms(self.slowest),
                MARKS.load(Ordering::Relaxed),
            ));
        }
        self.pictures = 0;
        self.making = std::time::Duration::ZERO;
        self.slowest = std::time::Duration::ZERO;
        self.apart = std::time::Duration::ZERO;
        self.longest = std::time::Duration::ZERO;
    }
}

/// What a picture that could not be drawn is told as.
pub(super) const PICTURE: &str = "a scene's picture";

/// What words that could not be written into a scene's picture are told as: the scene's
/// solids are drawn on, and Windows' own elements show its words again.
pub(super) const WORDS: &str = "a scene's words";

/// Draws until the window's thread is gone: `orders` is what it asks, and `trouble` what it
/// is told of.
pub(super) fn run(orders: &Receiver<Order>, trouble: &Sender<Trouble>) {
    let mut tally = Tally::asked();
    let mut device: Option<Kit> = None;
    let mut scenes: HashMap<u64, Scene> = HashMap::new();
    loop {
        let busy = scenes.values().any(|scene| scene.stale || scene.moving());
        // With nothing to draw, the thread sleeps until it is asked something.
        let first = if busy {
            match orders.try_recv() {
                Ok(order) => Some(order),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return,
            }
        } else {
            match orders.recv() {
                Ok(order) => Some(order),
                Err(_) => return,
            }
        };
        // Everything asked so far is taken before anything is drawn: ten changes are one
        // picture.
        let mut next = first;
        while let Some(order) = next {
            take(order, &mut device, &mut scenes, trouble);
            next = orders.try_recv().ok();
        }
        let Some(device) = &device else {
            continue;
        };
        for scene in scenes.values_mut() {
            if !(scene.stale || scene.moving()) {
                continue;
            }
            match scene.draw(device) {
                Ok(Some(made)) => {
                    if let Some(tally) = &mut tally {
                        tally.drew(device, made);
                    }
                    if let Some(refused) = device.refused.borrow_mut().take() {
                        let _ = trouble.send(refused);
                    }
                }
                Ok(None) => {}
                Err(refused) => {
                    let _ = trouble.send(Trouble::of(PICTURE, &refused));
                    // Not tried again until something of it changes.
                    scene.sight = None;
                }
            }
        }
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one arm for each thing the window's thread asks, each a few lines"
)]
fn take(
    order: Order,
    device: &mut Option<Kit>,
    scenes: &mut HashMap<u64, Scene>,
    trouble: &Sender<Trouble>,
) {
    match order {
        Order::Raise {
            scene,
            pixels,
            made,
        } => {
            if device.is_none() {
                match Kit::made() {
                    Ok(made) => *device = Some(made),
                    Err(refused) => {
                        let _ = made.send(Err(Trouble::of("a scene's device", &refused)));
                        return;
                    }
                }
            }
            let Some(held) = device.as_ref() else {
                return;
            };
            match held.chain(pixels) {
                Ok(chain) => {
                    scenes.insert(
                        scene,
                        Scene {
                            chain: chain.clone(),
                            pixels,
                            target: None,
                            held: None,
                            reach: ([0.0; 3], [0.0; 3]),
                            sight: None,
                            light: Light::default(),
                            ground: [0.0; 3],
                            stale: false,
                            patches: None,
                            upper: None,
                            lamps: None,
                            plan: None,
                            relay: false,
                            shade: None,
                            recast: false,
                            moving: Vec::new(),
                            moved: None,
                            kindling: Vec::new(),
                            kindled: None,
                            arrived: true,
                            lifted: Vec::new(),
                            risen: true,
                            dawning: None,
                            cast_from: [0.0; 3],
                            marks: Vec::new(),
                            owed: Cell::new(false),
                        },
                    );
                    let _ = made.send(Ok(Chain(chain)));
                }
                Err(refused) => {
                    let _ = made.send(Err(Trouble::of("a scene's swap chain", &refused)));
                }
            }
        }
        Order::Sized { scene, pixels } => {
            if let (Some(device), Some(scene)) = (device.as_ref(), scenes.get_mut(&scene))
                && let Err(refused) = scene.sized(device, pixels)
            {
                let _ = trouble.send(Trouble::of("a scene's size", &refused));
            }
        }
        Order::Forms {
            scene,
            forms,
            moving,
            lifted,
        } => {
            if let (Some(device), Some(scene)) = (device.as_ref(), scenes.get_mut(&scene)) {
                match device.held(&forms) {
                    Ok(held) => {
                        scene.held = held;
                        scene.reach = (forms.least, forms.most);
                        scene.moving = moving;
                        scene.arrived = false;
                        scene.lifted = device.risen(lifted);
                        scene.risen = false;
                        scene.stale = true;
                        scene.recast = true;
                    }
                    Err(refused) => {
                        let _ = trouble.send(Trouble::of("a scene's solids", &refused));
                    }
                }
            }
        }
        Order::Lifted { scene, lifted } => {
            if let (Some(device), Some(scene)) = (device.as_ref(), scenes.get_mut(&scene)) {
                scene.lifted = device.risen(lifted);
                scene.risen = false;
                scene.stale = true;
            }
        }
        Order::Laid {
            scene,
            corners,
            order,
            lower,
            upper,
            moving,
        } => {
            if let (Some(device), Some(scene)) = (device.as_ref(), scenes.get_mut(&scene)) {
                match device.buffers(&corners, &order) {
                    Ok(held) => {
                        scene.patches = held.map(|(corners, held_order)| Patches {
                            corners,
                            order: held_order,
                            lower: lower.min(order.len()) as u32,
                            all: order.len() as u32,
                        });
                        scene.upper = upper;
                        scene.kindling = moving;
                        scene.arrived = false;
                        scene.relay = true;
                        scene.stale = true;
                    }
                    Err(refused) => {
                        let _ = trouble.send(Trouble::of("a scene's lamps", &refused));
                    }
                }
            }
        }
        Order::Sight { scene, sight } => {
            if let Some(scene) = scenes.get_mut(&scene) {
                scene.sight = Some(*sight);
                scene.stale = true;
            }
        }
        Order::Light {
            scene,
            light,
            ground,
            dawns,
        } => {
            if let Some(scene) = scenes.get_mut(&scene) {
                if light != scene.light {
                    // From the light it has at this moment, which may itself be on its way.
                    let now = scene.light_now();
                    scene.dawning = (dawns && scene.sight.is_some()).then(|| (now, Instant::now()));
                    scene.light = light;
                }
                scene.ground = ground;
                scene.stale = true;
            }
        }
        Order::Marks { scene, things, way } => {
            if let Some(scene) = scenes.get_mut(&scene) {
                let now = Instant::now();
                let mut before: HashMap<u64, Marked> = std::mem::take(&mut scene.marks)
                    .into_iter()
                    .map(|marked| (marked.thing.key, marked))
                    .collect();
                scene.marks = things
                    .into_iter()
                    .map(|thing| {
                        let from = before.remove(&thing.key).and_then(|was| {
                            if was.thing.place == thing.place {
                                // Still on the way it was on, or at rest where it rests.
                                was.from
                            } else {
                                // From where it stands at this moment, which may itself be
                                // on a way.
                                way.map(|way| (was.place_at(now).0, way))
                            }
                        });
                        Marked { thing, from }
                    })
                    .collect();
                scene.stale = true;
            }
        }
        Order::Lower { scene } => {
            scenes.remove(&scene);
        }
    }
}
