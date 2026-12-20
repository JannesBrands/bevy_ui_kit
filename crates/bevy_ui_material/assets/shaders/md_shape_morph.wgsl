//! Material Design 3 expressive shape-morph shader for
//! `Md3ShapeMorphMaterial`.
//!
//! Plain WGSL (no WESL imports) so Bevy 0.20 can load it on native (WGPU) and
//! WebGL2. The default `UiVertexOutput` interface is redeclared locally.
//!
//! The shader renders a signed-distance shape that morphs between two members
//! of the M3 expressive shape vocabulary, filled with `fill_color`, plus an
//! optional wavy "progress track" band hugging the outline in `track_color`.
//! Set `track_color.a = 0.0` to hide the track entirely.
//!
//! Shape ids (`from_shape` / `to_shape`):
//!
//! | id | shape                         |
//! |----|-------------------------------|
//! | 0  | Circle                        |
//! | 1  | Pill (stadium)                |
//! | 2  | Rounded square                |
//! | 3  | Scallop / cookie              |
//! | 4  | Burst / star                  |
//! | 5  | Clover                        |
//! | 6  | Pentagon                      |
//! | 7  | Soft burst                    |
//! | 8  | Triangle (regular 3-gon)      |
//! | 9  | Diamond (rhombus)             |
//! | 10 | Hexagon (regular 6-gon)       |
//! | 11 | Heptagon (regular 7-gon)      |
//! | 12 | Octagon (regular 8-gon)       |
//!
//! Ids 0–7 are the original family assignments and are preserved exactly;
//! ids 8–12 were added later. Of the new families, the Rust
//! `morph_shape_shader_id` mapping currently emits only 8 (Triangle /
//! PixelTriangle) and 9 (Diamond); 10–12 are reserved shader families
//! with no `MorphShapeId` mapping yet (the 35-shape vocabulary has no
//! plain hexagon/heptagon/octagon — its Cookie6/7/12Sided shapes are
//! scalloped and stay on family 3, and Gem stays aliased to 6).
//!
//! `progress` is the morph factor `0..1`; `rotation_rad` rotates the shape in
//! UV space. `wave_amplitude` is expressed in fractions of the widget's
//! shorter half extent (~`0.0..0.05`), `wave_phase` animates the track wave.
//!
//! Uniform layout (byte offsets) — keep the Rust `ShaderType` in sync; the
//! automatic `encase`/`ShaderType` layout matches this exactly:
//!
//! ```text
//!  0  fill_color      vec4<f32>  16 B
//! 16  track_color     vec4<f32>  16 B
//! 32  from_shape      u32         4 B
//! 36  to_shape        u32         4 B
//! 40  progress        f32         4 B
//! 44  rotation_rad    f32         4 B
//! 48  wave_amplitude  f32         4 B
//! 52  wave_phase      f32         4 B
//! 56  <padding>       vec2<f32>   8 B  (rounds the struct to 64 B)
//! 64  total                      64 B  (multiple of 16, valid uniform)
//! ```
//!
//! Interop note: the trailing padding exists only so the WGSL struct size is a
//! multiple of 16 bytes. A Rust `#[derive(ShaderType)]` struct without an
//! explicit padding field still lays out identically, because `encase` rounds
//! its struct size up to the 16-byte alignment of the leading `vec4`s.

struct UiVertexOutput {
    @location(0) uv: vec2<f32>,
    @location(1) border_widths: vec4<f32>,
    @location(2) border_radius_x: vec4<f32>,
    @location(3) border_radius_y: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
    @builtin(position) position: vec4<f32>,
};

struct Md3ShapeMorphMaterial {
    fill_color: vec4<f32>,
    track_color: vec4<f32>,
    from_shape: u32,
    to_shape: u32,
    progress: f32,
    rotation_rad: f32,
    wave_amplitude: f32,
    wave_phase: f32,
    // Explicit padding: WGSL requires uniform struct sizes to be a multiple
    // of 16 bytes, and the Rust `ShaderType` rounds up to 64 bytes as well.
    _padding: vec2<f32>,
};

@group(1) @binding(0)
var<uniform> material: Md3ShapeMorphMaterial;

const TAU: f32 = 6.283185307179586;

fn rotate2(p: vec2<f32>, angle: f32) -> vec2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
}

// `p` is centred on the box; `half_extents` and `radius` share its unit.
fn sd_rounded_box(p: vec2<f32>, half_extents: vec2<f32>, radius: f32) -> f32 {
    let r = clamp(radius, 0.0, min(half_extents.x, half_extents.y));
    let q = abs(p) - half_extents + vec2<f32>(r);
    let outside = length(max(q, vec2<f32>(0.0)));
    return min(max(q.x, q.y), 0.0) + outside - r;
}

// Circle: plain radial distance.
fn sd_circle(q: vec2<f32>) -> f32 {
    return length(q) - 0.70;
}

// Pill / stadium.
fn sd_pill(q: vec2<f32>) -> f32 {
    return sd_rounded_box(q, vec2<f32>(0.78, 0.40), 0.40);
}

// Rounded square (M3 "square" shape family).
fn sd_rounded_square(q: vec2<f32>) -> f32 {
    return sd_rounded_box(q, vec2<f32>(0.60, 0.60), 0.19);
}

// Scalloped edge (cookie): radial edge with six soft inward-flowing lobes,
// matching Rust's `MorphShapeId::Cookie6Sided` (`0.68 + 0.045·cos(6θ)`).
fn sd_scallop(q: vec2<f32>) -> f32 {
    let theta = atan2(q.y, q.x);
    let edge = 0.68 + 0.045 * cos(6.0 * theta);
    return length(q) - edge;
}

// Burst / star: sharpened alternation between inner and outer radius.
fn sd_burst(q: vec2<f32>) -> f32 {
    let theta = atan2(q.y, q.x);
    let lobe = pow(max(0.0, 0.5 + 0.5 * cos(9.0 * theta)), 2.4);
    let edge = mix(0.46, 0.80, lobe);
    return length(q) - edge;
}

// Clover: four rounded lobes with creased valleys.
fn sd_clover(q: vec2<f32>) -> f32 {
    let theta = atan2(q.y, q.x);
    let edge = 0.46 + 0.26 * abs(cos(2.0 * theta));
    return length(q) - edge;
}

// Regular polygon, approximate signed distance. A vertex points along +x.
fn sd_ngon(q: vec2<f32>, sides: f32, circumradius: f32) -> f32 {
    let sector = TAU / sides;
    let theta = atan2(q.y, q.x);
    // Angular offset from the nearest edge normal.
    let phase = (fract(theta / sector) - 0.5) * sector;
    let inradius = circumradius * cos(0.5 * sector);
    return length(q) * cos(phase) - inradius;
}

fn sd_pentagon(q: vec2<f32>) -> f32 {
    return sd_ngon(q, 5.0, 0.76);
}

// Regular triangle. `sd_ngon` puts a vertex along +x; rotating the sample
// point by +90 degrees puts that vertex along -y (up in uv space, where
// +y runs down the quad), matching the upright M3 triangle.
fn sd_triangle(q: vec2<f32>) -> f32 {
    return sd_ngon(rotate2(q, 1.5707963267948966), 3.0, 0.80);
}

// Regular hexagon / heptagon / octagon. Same `sd_ngon` orientation as the
// pentagon (a vertex along +x) so the polygon families stay consistent
// with each other; no Rust `MorphShapeId` maps to these ids yet.
fn sd_hexagon(q: vec2<f32>) -> f32 {
    return sd_ngon(q, 6.0, 0.76);
}

fn sd_heptagon(q: vec2<f32>) -> f32 {
    return sd_ngon(q, 7.0, 0.76);
}

fn sd_octagon(q: vec2<f32>) -> f32 {
    return sd_ngon(q, 8.0, 0.76);
}

// Distance from `p` to the segment `a`-`b` (standard clamped projection).
fn sd_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

// Diamond / rhombus with vertices (0, +-b) and (+-a, 0): the exact
// distance to the nearest of the four edges, negated inside the rhombus
// (|x|/a + |y|/b <= 1), then offset by a small rounding radius so the
// corners soften like the rounded M3 Diamond instead of ending in sharp
// points. For a convex polygon this offset is the standard round-join
// expansion; the a/b extents below already discount it.
fn sd_diamond(q: vec2<f32>) -> f32 {
    let a = 0.62;
    let b = 0.78;
    let top: vec2<f32> = vec2<f32>(0.0, b);
    let right: vec2<f32> = vec2<f32>(a, 0.0);
    let bottom: vec2<f32> = vec2<f32>(0.0, -b);
    let left: vec2<f32> = vec2<f32>(-a, 0.0);
    let edge = min(
        min(sd_segment(q, top, right), sd_segment(q, right, bottom)),
        min(sd_segment(q, bottom, left), sd_segment(q, left, top)),
    );
    let inside = abs(q.x) / a + abs(q.y) / b <= 1.0;
    let signed = select(edge, -edge, inside);
    return signed - 0.06;
}

// Soft burst: many low-amplitude, rounded lobes.
fn sd_soft_burst(q: vec2<f32>) -> f32 {
    let theta = atan2(q.y, q.x);
    let lobe = pow(max(0.0, 0.5 + 0.5 * cos(12.0 * theta)), 1.4);
    let edge = mix(0.58, 0.76, lobe);
    return length(q) - edge;
}

// Evaluates the selected shape in the shape's local (already rotated) frame.
fn shape_distance(shape: u32, q: vec2<f32>) -> f32 {
    if (shape == 1u) {
        return sd_pill(q);
    }
    if (shape == 2u) {
        return sd_rounded_square(q);
    }
    if (shape == 3u) {
        return sd_scallop(q);
    }
    if (shape == 4u) {
        return sd_burst(q);
    }
    if (shape == 5u) {
        return sd_clover(q);
    }
    if (shape == 6u) {
        return sd_pentagon(q);
    }
    if (shape == 7u) {
        return sd_soft_burst(q);
    }
    if (shape == 8u) {
        return sd_triangle(q);
    }
    if (shape == 9u) {
        return sd_diamond(q);
    }
    if (shape == 10u) {
        return sd_hexagon(q);
    }
    if (shape == 11u) {
        return sd_heptagon(q);
    }
    if (shape == 12u) {
        return sd_octagon(q);
    }
    return sd_circle(q);
}

// Straight-alpha source-over compositing (Bevy UI uses alpha blending).
fn alpha_over(src: vec4<f32>, dst: vec4<f32>) -> vec4<f32> {
    let a = src.a + dst.a * (1.0 - src.a);
    let rgb = (src.rgb * src.a + dst.rgb * dst.a * (1.0 - src.a)) / max(a, 0.0001);
    return vec4<f32>(rgb, a);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let size = max(in.size, vec2<f32>(1.0, 1.0));
    let half_size = size * 0.5;
    // Uniform scale keeps every shape aspect-correct inside the widget.
    let scale = max(min(half_size.x, half_size.y), 0.5);

    let p = in.uv * size - half_size;
    let q = rotate2(p / scale, -material.rotation_rad);

    // Morph between the two distance fields; smoothstep softens both ends.
    let t = smoothstep(0.0, 1.0, clamp(material.progress, 0.0, 1.0));
    let distance_from = shape_distance(material.from_shape, q);
    let distance_to = shape_distance(material.to_shape, q);
    let distance_px = mix(distance_from, distance_to, t) * scale;

    // One-pixel analytic anti-aliased fill edge.
    let fill_mask = 1.0 - smoothstep(-1.0, 1.0, distance_px);

    // Optional wavy progress track: a band offset outside the shape outline.
    let theta = atan2(q.y, q.x);
    let wave_px = material.wave_amplitude * scale * sin(6.0 * theta + material.wave_phase);
    let gap_px = max(scale * 0.06, 1.5);
    let width_px = max(scale * 0.075, 2.0);
    let band_inner = gap_px + wave_px;
    let band_outer = gap_px + width_px + wave_px;

    let band = smoothstep(band_inner - 0.75, band_inner + 0.75, distance_px)
        * (1.0 - smoothstep(band_outer - 0.75, band_outer + 0.75, distance_px));

    let fill = vec4<f32>(material.fill_color.rgb, material.fill_color.a * fill_mask);
    let track = vec4<f32>(material.track_color.rgb, material.track_color.a * band);
    let color = alpha_over(fill, track);
    if (color.a <= 0.001) {
        discard;
    }
    return color;
}
