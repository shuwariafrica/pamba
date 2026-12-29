//! The small programs a graphics chip draws a scene's solids by, as text, and Windows' own
//! compiler asked to make them.
//!
//! They are written for the fourth model of such programs, which every chip that draws
//! Windows 11 takes and the processor does too where there is no chip.

use windows_core::{PCSTR, Result};

use super::bindings as b;

/// What every program of a frame is told: how a point of the scene comes to the glass, and
/// the light that falls on the scene.
pub(super) const FRAME: &str = r"
cbuffer Frame : register(b0) {
    // A point of the scene, in its own units, to the room it is drawn in.
    row_major float4x4 to_glass;
    // The way to the light that throws shade.
    float4 towards;
    // What that light gives a face that looks at it, and by how much the sum is opened up.
    float4 key;
    // What the sky gives a face that looks up, and one that looks down.
    float4 above;
    float4 below;
};
";

/// A solid's corners: stood where they stand, each lit by the key and the sky where light
/// falls on it, and the sum turned into what a screen shows.
pub(super) const FORMS: &str = r"
struct Corner {
    float3 at : POSITION;
    float3 looks : NORMAL;
    float4 paint : COLOR;
};

struct Drawn {
    float4 on_glass : SV_Position;
    float3 looks : NORMAL;
    float4 paint : COLOR;
};

Drawn stand(Corner corner) {
    Drawn drawn;
    drawn.on_glass = mul(float4(corner.at, 1.0), to_glass);
    drawn.looks = corner.looks;
    drawn.paint = corner.paint;
    return drawn;
}

// What a screen shows of light: steep from the dark, bent over towards white.
float3 shown(float3 light) {
    float3 x = max(light * 0.6, 0.0);
    float3 bent = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
    return pow(saturate(bent), 1.0 / 2.2);
}

float4 light(Drawn drawn) : SV_Target {
    float3 looks = drawn.looks;
    float3 given = drawn.paint.rgb;
    // A corner that looks nowhere takes no light: it gives its own.
    if (dot(looks, looks) > 0.25) {
        looks = normalize(looks);
        float3 falls = key.rgb * saturate(dot(looks, towards.xyz))
            + lerp(below.rgb, above.rgb, 0.5 + 0.5 * looks.y);
        given *= falls * key.a;
    }
    float3 colour = shown(given);
    // Half a step of a screen's own, a point: without it a dark ground shows bands.
    float grain = frac(52.9829189 * frac(dot(drawn.on_glass.xy, float2(0.06711056, 0.00583715))));
    colour += (grain - 0.5) / 255.0;
    return float4(colour, drawn.paint.a);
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
            (self.0.GetBufferPointer().cast_const(), self.0.GetBufferSize())
        }
    }
}

/// Has Windows' compiler make the program `entry` of `text` for `model`: `vs_4_0` for one
/// that stands corners, `ps_4_0` for one that paints. What the compiler says of a text it
/// refuses goes with the refusal.
pub(super) fn made(text: &str, entry: PCSTR, model: PCSTR) -> Result<Made> {
    let whole = format!("{FRAME}{text}");
    let mut code: Option<b::ID3D10Blob> = None;
    let mut said: Option<b::ID3D10Blob> = None;
    // Strict, and as quick a program as the compiler makes.
    const STRICT: u32 = 1 << 11;
    const QUICKEST: u32 = 1 << 15;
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
