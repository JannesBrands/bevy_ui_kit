//! Circular arc shader for `Md3CircularArcMaterial`.
//!
//! Draws a stroked circular arc with square, butt or round caps and, when
//! the arrowhead radius is positive, a filled triangular arrowhead at the
//! arc end. Angles are radians clockwise from `+x` in screen space (y
//! down). The arc is the centreline band between its angular ends:
//! square caps add a rectangle at each end in the endpoint tangent/normal
//! frame whose outer edge is a straight line perpendicular to the tangent,
//! half a stroke past the centreline endpoint, so the arc spans exactly
//! `start - cap` to `start + sweep + cap` (for a near-zero sweep only a
//! stroke-by-stroke square remains); butt caps add nothing; round caps add
//! a half-stroke disc at each centreline endpoint. Distances are SDFs
//! antialiased over one screen pixel (`fwidth`), so the single quad paints
//! one continuous stroke with no seams to blend twice.
//!
//! Uniform layout (keep the Rust struct in sync):
//! ```text
//!  0  colour                      vec4<f32>  16 B
//! 16  start_sweep_radius_stroke   vec4<f32>  16 B (start, sweep, radius_dp, stroke_dp)
//! 32  arrow_size                  vec4<f32>  16 B (arrowhead_radius_dp, node_size_dp, 0, 0)
//! 48  padding                     vec4<f32>  16 B (0, 0, cap_mode, 0; 0 square, 1 butt, 2 round)
//! 64  total                       64 B
//! ```

struct UiVertexOutput {
    @location(0) uv: vec2<f32>,
    @location(1) border_widths: vec4<f32>,
    @location(2) border_radius_x: vec4<f32>,
    @location(3) border_radius_y: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
    @builtin(position) position: vec4<f32>,
};

struct Md3CircularArcMaterial {
    colour: vec4<f32>,
    start_sweep_radius_stroke: vec4<f32>,
    arrow_size: vec4<f32>,
    padding: vec4<f32>,
};

@group(1) @binding(0)
var<uniform> material: Md3CircularArcMaterial;

const TAU: f32 = 6.283185307179586;

fn rect_sdf(local: vec2<f32>, half_extents: vec2<f32>) -> f32 {
    let q = abs(local) - half_extents;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
}

fn segment_distance(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

fn triangle_distance(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> f32 {
    let d = min(
        segment_distance(p, a, b),
        min(segment_distance(p, b, c), segment_distance(p, c, a)),
    );
    // Inside test: all three edge crosses share a sign (either winding).
    let s0 = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let s1 = (c.x - b.x) * (p.y - b.y) - (c.y - b.y) * (p.x - b.x);
    let s2 = (a.x - c.x) * (p.y - c.y) - (a.y - c.y) * (p.x - c.x);
    let inside = (s0 >= 0.0 && s1 >= 0.0 && s2 >= 0.0)
        || (s0 <= 0.0 && s1 <= 0.0 && s2 <= 0.0);
    return select(d, -d, inside);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let size = max(in.size, vec2<f32>(1.0, 1.0));
    let node_dp = material.arrow_size.y;
    let scale = select(1.0, size.x / node_dp, node_dp > 0.5);
    let p = in.uv * size - size * 0.5;
    // Screen-space derivative footprint, computed before any branch: about
    // one physical pixel at 1:1, giving a one-pixel antialiasing band.
    let aa = length(vec2<f32>(fwidth(p.x), fwidth(p.y)));

    let start = material.start_sweep_radius_stroke.x;
    let sweep = clamp(material.start_sweep_radius_stroke.y, 0.0, TAU);
    let radius = material.start_sweep_radius_stroke.z * scale;
    let stroke = material.start_sweep_radius_stroke.w * scale;
    let half_stroke = stroke * 0.5;
    let arrow_radius = material.arrow_size.x * scale;

    var d = 1.0e6;

    if (sweep > 0.0 && radius > 0.0) {
        // Angular sector band, plus a square-cap rectangle centred on
        // each centreline endpoint (half a stroke each way along the
        // tangent and the radius): the rectangle's outer edge is the flat
        // cap, and centring it on the endpoint overlaps the sector so no
        // seam shows where they join.
        let theta = atan2(p.y, p.x);
        let rel = theta - start;
        let rel_wrapped = rel - floor(rel / TAU) * TAU;
        let band = abs(length(p) - radius) - half_stroke;
        var tang = 0.0;
        if (rel_wrapped <= sweep) {
            tang = -min(rel_wrapped, sweep - rel_wrapped) * radius;
        } else {
            let to_end = theta - (start + sweep);
            let to_end_wrapped = to_end - floor(to_end / TAU) * TAU;
            let back = start - theta;
            let back_wrapped = back - floor(back / TAU) * TAU;
            tang = min(to_end_wrapped, back_wrapped) * radius;
        }
        var arc_d = max(band, tang);

        // Cap mode rides in padding.z (0 square — the refresh default —
        // 1 butt, 2 round). Square adds the endpoint rectangles, round
        // adds endpoint discs, butt adds nothing (flat radial cap edges
        // from the sector band alone).
        let cap_mode = material.padding.z;
        let u0 = vec2<f32>(cos(start), sin(start));
        let q0 = p - u0 * radius;
        let end = start + sweep;
        let u1 = vec2<f32>(cos(end), sin(end));
        let q1 = p - u1 * radius;
        if (cap_mode < 0.5) {
            let t0 = vec2<f32>(-u0.y, u0.x);
            let r0 = rect_sdf(
                vec2<f32>(dot(q0, t0), dot(q0, u0)),
                vec2<f32>(half_stroke, half_stroke),
            );
            let t1 = vec2<f32>(-u1.y, u1.x);
            let r1 = rect_sdf(
                vec2<f32>(dot(q1, t1), dot(q1, u1)),
                vec2<f32>(half_stroke, half_stroke),
            );
            arc_d = min(arc_d, min(r0, r1));
        } else if (cap_mode > 1.5) {
            arc_d = min(arc_d, min(length(q0) - half_stroke, length(q1) - half_stroke));
        }
        d = arc_d;
    }

    if (arrow_radius > 0.0 && radius > 0.0) {
        // Filled triangle at the arc end: inner and outer base corners one
        // arrowhead radius either side of the centreline point, apex one
        // arrowhead radius tangentially past it.
        let end = start + sweep;
        let u = vec2<f32>(cos(end), sin(end));
        let t = vec2<f32>(-u.y, u.x);
        let inner = u * (radius - arrow_radius);
        let outer = u * (radius + arrow_radius);
        let apex = u * radius + t * arrow_radius;
        d = min(d, triangle_distance(p, inner, outer, apex));
    }

    let cover = 1.0 - smoothstep(-0.5 * aa, 0.5 * aa, d);
    let alpha = material.colour.a * cover;
    if (alpha <= 0.001) {
        discard;
    }
    return vec4<f32>(material.colour.rgb, alpha);
}
