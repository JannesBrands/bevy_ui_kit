//! Corner-cutout occluder shader for `ClipRRect` rounded clipping.
//!
//! Plain WGSL without WESL imports, mirroring the Md3 ripple shader: the
//! default `UiVertexOutput` interface is redeclared because plain `.wgsl`
//! assets do not get Bevy's shader imports.
//!
//! Each occluder quad covers one corner square `[0, radius]^2` of the clip
//! rectangle. Fragments inside the quarter circle around `corner_center`
//! (the arc centre, inset by the radius from both edges) become transparent so
//! the clipped children show through. Fragments outside the arc paint the
//! backdrop colour, cutting the corner along the rounded edge with a
//! one-pixel analytic anti-aliased transition.
//!
//! Uniform layout (byte offsets) — keep the Rust `ShaderType` in sync:
//!
//! ```text
//!  0  color          vec4<f32>  16 B
//! 16  radius_px      f32         4 B
//! 20  <pad>                      4 B  (vec2 alignment)
//! 24  corner_center  vec2<f32>   8 B
//! 32  total                       32 B
//! ```

struct UiVertexOutput {
    @location(0) uv: vec2<f32>,
    @location(1) border_widths: vec4<f32>,
    @location(2) border_radius_x: vec4<f32>,
    @location(3) border_radius_y: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
    @builtin(position) position: vec4<f32>,
};

struct ClipCornerMaterial {
    color: vec4<f32>,
    radius_px: f32,
    corner_center: vec2<f32>,
};

@group(1) @binding(0)
var<uniform> material: ClipCornerMaterial;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    // `size` is in physical pixels, the uniforms are logical: the quad is
    // one radius wide, which gives the scale between the two.
    let scale = in.size.x / material.radius_px;
    let pos = in.uv * in.size;
    let distance = length(pos - material.corner_center * scale);
    let radius = in.size.x;
    // Outside the arc: paint the backdrop. Inside: fully transparent so the
    // clipped children beneath show (the rounded-rect interior).
    let alpha = smoothstep(radius - 0.75, radius + 0.75, distance);
    return vec4<f32>(material.color.rgb, material.color.a * alpha);
}
