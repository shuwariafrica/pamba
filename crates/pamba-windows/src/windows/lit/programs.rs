//! The small programs a graphics chip draws a scene's solids by, as text, and Windows' own
//! compiler asked to make them.
//!
//! They are written for the fourth model of such programs, which every chip that draws
//! Windows 11 takes and the processor does too where there is no chip.

use windows_core::{PCSTR, Result};

use super::bindings as b;

/// What every program of a frame is told: how a point of the scene comes to the glass and to
/// the light's own sight, the light that falls on the scene, and where the picture of the
/// ground lies that lamps are laid into.
pub(super) const FRAME: &str = r"
cbuffer Frame : register(b0) {
    // A point of the scene, in its own units, to the room it is drawn in.
    row_major float4x4 to_glass;
    // The same point as the light that throws shade sees it.
    row_major float4x4 to_light;
    // The way to that light; and how much of what its lamps give the scene takes.
    float4 towards;
    // What that light gives a face that looks at it; and by how much the sum is opened up.
    float4 key;
    // What the sky gives a face that looks up; and from what height a surface reads the
    // lamps of the floor above the ground's.
    float4 above;
    // What the sky gives a face that looks down; and how high that upper floor lies.
    float4 below;
    // The ground the picture of lamps covers: its far left corner, and one over how far it
    // reaches to her right and towards her.
    float4 plan;
    // One over the side of the light's own picture, nought where there is none; one where
    // a picture of lamps is laid; one while the scene itself is drawn; and how much of the
    // way from light to what a screen shows is a film's curve.
    float4 has;
};

// What one part of a picture is told beside that: how far the thing it is of stands above
// where it rests; how much of the way to white its top is shown; and, where the part is the
// light on a thing's edges, how solid that light is. Nought for everything that stands at
// rest.
cbuffer Part : register(b1) {
    float4 lifted;
};

struct Corner {
    float3 at : POSITION;
    float3 looks : NORMAL;
    float4 paint : COLOR;
};
";

/// A solid's corners: stood where they stand, each lit by the key where nothing shades it, by
/// the sky, and by the lamps laid about it, and the sum turned into what a screen shows.
pub(super) const FORMS: &str = r"
Texture2D lamps : register(t0);
SamplerState even : register(s0);
Texture2D shaded : register(t1);
SamplerComparisonState nearer : register(s1);

struct Drawn {
    float4 on_glass : SV_Position;
    float3 looks : NORMAL;
    float4 paint : COLOR;
    float3 at : TEXCOORD0;
};

Drawn stand(Corner corner) {
    Drawn drawn;
    // A thing that answers her pointer is drawn so far above where it stands, and is lit
    // as it stands: it reads the lamps and the shade of its own place.
    drawn.on_glass = mul(float4(corner.at + float3(0.0, lifted.x, 0.0), 1.0), to_glass);
    // The light on an edge lies a hair nearer to her than the faces that meet there.
    drawn.on_glass.z -= lifted.z > 0.0 ? 0.0004 * drawn.on_glass.w : 0.0;
    drawn.looks = corner.looks;
    drawn.paint = corner.paint;
    drawn.at = corner.at;
    return drawn;
}

// The same corner as the light sees it: what stands nearest to the light is all it keeps.
float4 cast(Corner corner) : SV_Position {
    return mul(float4(corner.at, 1.0), to_light);
}

// What a screen shows of light. As a film shows it: steep from the dark, bent over towards
// white. Or as it is reckoned: what a screen holds of exactly that light, and never more
// than white. And between the two, while one light becomes another.
float3 shown(float3 light) {
    float3 x = max(light * 0.6, 0.0);
    float3 bent = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
    float3 film = pow(saturate(bent), 1.0 / 2.2);
    float3 held = saturate(light);
    float3 plain = lerp(held * 12.92, 1.055 * pow(held, 1.0 / 2.4) - 0.055, step(0.0031308, held));
    return lerp(plain, film, has.w);
}

// How much of the key reaches a point: all of it where nothing stands between, by nine
// looks about the point so that a shade's edge is soft.
float reached(float3 at, float3 looks) {
    if (has.x <= 0.0) {
        return 1.0;
    }
    // A hair off the surface, so that a face does not shade itself.
    float4 seen = mul(float4(at + looks * 0.04, 1.0), to_light);
    float2 on = float2(seen.x * 0.5 + 0.5, 0.5 - seen.y * 0.5);
    float sum = 0.0;
    for (int across = -1; across <= 1; across++) {
        for (int down = -1; down <= 1; down++) {
            // What lies beyond the light's own sight stands in the light.
            sum += shaded.SampleCmpLevelZero(
                nearer, on + float2(across, down) * has.x * 1.4, min(seen.z, 1.0) - 0.0012);
        }
    }
    return sum / 9.0;
}

float4 light(Drawn drawn) : SV_Target {
    // The light on the edges of what her pointer stands on is light and nothing else.
    if (lifted.z > 0.0) {
        return float4(1.0, 1.0, 1.0, lifted.z);
    }
    float3 looks = drawn.looks;
    float3 given = drawn.paint.rgb;
    // How much of the light her pointer brings a face takes: one that looks up all of it,
    // one that looks sideways none, so that a thing's top answers and its sides stay its own.
    float taken = 1.0;
    // A corner that looks nowhere takes no light: it gives its own.
    if (dot(looks, looks) > 0.25) {
        looks = normalize(looks);
        float up = max(looks.y, 0.0);
        taken = smoothstep(0.35, 0.9, up);
        // The floor it stands on: the ground's, or the one above it.
        bool upper = drawn.at.y > above.a;
        float high = drawn.at.y - (upper ? below.a : 0.0);
        float4 laid = float4(0.0, 0.0, 0.0, 0.0);
        if (has.y > 0.5) {
            float2 on = (drawn.at.xz - plan.xy) * plan.zw;
            if (all(on >= 0.0) && all(on <= 1.0)) {
                // Two halves side by side, and never a look across the seam between them.
                on.x = (clamp(on.x, 0.001, 0.999) + (upper ? 1.0 : 0.0)) * 0.5;
                laid = lamps.Sample(even, on);
            }
        }
        // Shade where a thing meets its floor: on faces that look up and lie near the floor.
        float met = 1.0 - laid.a * up * (1.0 - smoothstep(0.25, 0.8, high));
        float3 falls = key.rgb * saturate(dot(looks, towards.xyz)) * reached(drawn.at, looks)
                * lerp(1.0, met, 0.55)
            + lerp(below.rgb, above.rgb, 0.5 + 0.5 * looks.y) * met;
        // A lamp lights what stands in its pool up to a person's height, a face that looks
        // up the most; and the air itself a little, so that a pool is seen on a dark floor.
        float within = 1.0 - smoothstep(1.5, 2.9, high);
        float3 lamp = laid.rgb * within * towards.w * lerp(1.0, met, 0.35);
        given = (given * falls + given * lamp * lerp(0.42, 1.0, up) + lamp * 0.035 * up) * key.a;
    }
    float3 colour = shown(given);
    // What her pointer stands on is shown lighter, whatever light it stands in.
    colour = lerp(colour, float3(1.0, 1.0, 1.0), saturate(lifted.y * taken));
    // Half a step of a screen's own, a point: without it a dark ground shows bands.
    float grain = frac(52.9829189 * frac(dot(drawn.on_glass.xy, float2(0.06711056, 0.00583715))));
    colour += (grain - 0.5) / 255.0;
    return float4(colour, drawn.paint.a);
}
";

/// A patch of the picture of the ground: a lamp's light, added to what lies there, or the
/// shade where a thing meets its floor, of which the darkest is kept.
pub(super) const PLAN: &str = r"
struct Laid {
    float4 on_plan : SV_Position;
    float3 within : NORMAL;
    float4 paint : COLOR;
    float soft : TEXCOORD0;
};

Laid lay(Corner corner) {
    Laid laid;
    float2 at = (corner.at.xy - plan.xy) * plan.zw;
    laid.on_plan = float4(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.5, 1.0);
    laid.within = corner.looks;
    laid.paint = corner.paint;
    laid.soft = corner.at.z;
    return laid;
}

float4 patch(Laid laid) : SV_Target {
    float2 within = laid.within.xy;
    if (laid.within.z < 0.5) {
        // A lamp: a bright heart, a long soft skirt, nothing at its rim.
        float out_of = saturate(length(within));
        float back = 1.0 - out_of;
        float soft = back * back * (3.0 - 2.0 * back);
        float falls = soft * soft * (0.4 + 0.6 / (0.25 + 3.0 * out_of * out_of)) * 0.62;
        return float4(laid.paint.rgb * falls, 0.0);
    }
    float out_of = laid.within.z < 1.5 ? length(within) : max(abs(within.x), abs(within.y));
    float edge = 1.0 - smoothstep(1.0 - laid.soft, 1.0, out_of);
    return float4(0.0, 0.0, 0.0, laid.paint.a * edge);
}
";

/// A scene's words and plain surfaces, drawn over its solids in the same picture: each a
/// rectangle that stands in the picture's own measure. A run of words reads its room of the
/// picture of words point for point; a surface is filled within its rounded edge, which is
/// reckoned at every point so that it is smooth at any size, with a line inside that edge.
pub(super) const MARKS: &str = r"
Texture2D written : register(t0);
SamplerState even : register(s0);

struct Marked {
    float2 at : POSITION;
    // Where in its own room a point lies, from the room's middle; and how far the room reaches.
    float4 within : TEXCOORD0;
    float2 lies : TEXCOORD1;
    float4 fill : COLOR0;
    float4 edge : COLOR1;
    // How round its corners are, how thick its line, and whether it is words.
    float4 how : TEXCOORD2;
};

struct Inked {
    float4 on_glass : SV_Position;
    float4 within : TEXCOORD0;
    float2 lies : TEXCOORD1;
    float4 fill : COLOR0;
    float4 edge : COLOR1;
    float4 how : TEXCOORD2;
};

Inked mark(Marked marked) {
    Inked inked;
    inked.on_glass = float4(marked.at, 0.0, 1.0);
    inked.within = marked.within;
    inked.lies = marked.lies;
    inked.fill = marked.fill;
    inked.edge = marked.edge;
    inked.how = marked.how;
    return inked;
}

float4 ink(Inked inked) : SV_Target {
    float4 words = written.Sample(even, inked.lies);
    // How far a point lies outside the rounded edge, in the picture's points.
    float2 beyond = abs(inked.within.xy) - inked.within.zw + inked.how.x;
    float out_of = length(max(beyond, 0.0)) + min(max(beyond.x, beyond.y), 0.0) - inked.how.x;
    float covered = saturate(0.5 - out_of);
    float inside = inked.how.y > 0.0 ? saturate(0.5 - (out_of + inked.how.y)) : 1.0;
    float4 surface = lerp(inked.edge, inked.fill, inside) * covered;
    return inked.how.z > 0.5 ? words * inked.fill.a : surface;
}
";

/// A program as Windows' compiler made it.
pub(super) struct Made(b::ID3D10Blob);

impl Made {
    /// Where its bytes lie and how many there are, for as long as it is kept.
    pub(super) fn bytes(&self) -> (*const core::ffi::c_void, usize) {
        #[allow(
            unsafe_code,
            reason = "a blob says where its own bytes lie and how many there are"
        )]
        unsafe {
            (
                self.0.GetBufferPointer().cast_const(),
                self.0.GetBufferSize(),
            )
        }
    }
}

/// What the compiler is asked for: a strict reading, and as quick a program as it makes.
const STRICT: u32 = 1 << 11;
const QUICKEST: u32 = 1 << 15;

/// Has Windows' compiler make the program `entry` of `text` for `model`: `vs_4_0` for one
/// that stands corners, `ps_4_0` for one that paints. What the compiler says of a text it
/// refuses goes with the refusal.
pub(super) fn made(text: &str, entry: PCSTR, model: PCSTR) -> Result<Made> {
    let whole = format!("{FRAME}{text}");
    let mut code: Option<b::ID3D10Blob> = None;
    let mut said: Option<b::ID3D10Blob> = None;
    #[allow(
        unsafe_code,
        reason = "the compiler reads the text within the length given and writes two blobs"
    )]
    let compiled = unsafe {
        b::D3DCompile(
            whole.as_ptr().cast(),
            whole.len(),
            PCSTR::null(),
            None,
            None::<&b::ID3DInclude>,
            entry,
            model,
            STRICT | QUICKEST,
            0,
            &raw mut code,
            &raw mut said,
        )
    };
    if compiled.is_err() {
        // What the compiler said of the text goes with the refusal.
        let words = said.as_ref().map_or_else(String::new, |said| {
            #[allow(
                unsafe_code,
                reason = "a blob says where its own bytes lie and how many there are"
            )]
            let bytes = unsafe {
                core::slice::from_raw_parts(
                    said.GetBufferPointer().cast::<u8>(),
                    said.GetBufferSize(),
                )
            };
            String::from_utf8_lossy(bytes)
                .trim_end_matches('\0')
                .trim()
                .to_owned()
        });
        return Err(windows_core::Error::new(compiled, words));
    }
    code.map(Made)
        .ok_or_else(|| windows_core::Error::from(windows_core::HRESULT(E_FAIL)))
}

/// Windows' own word for a failure it says no more of.
const E_FAIL: i32 = -2_147_467_259;
