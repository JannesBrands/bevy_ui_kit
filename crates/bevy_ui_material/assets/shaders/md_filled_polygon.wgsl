//! Filled-polygon shader for `Md3FilledPolygonMaterial`.
//!
//! Draws a closed polygon given as up to 192 points (96 `vec4` uniforms,
//! two points each) in a solid fill colour. The fragment computes the
//! signed distance to the closed polygon (minimum segment distance with
//! an even-odd inside test) and antialiases over about one physical
//! pixel. Fragments outside the bounding circle are discarded early.
//!
//! Uniform layout (keep the Rust struct in sync):
//! ```text
//!  0  colour     vec4<f32>       16 B
//! 16  params     vec4<f32>       16 B (bound_radius_dp, node_size_dp, point_count, 0)
//! 32  points     array<vec4,96>  1536 B (point pairs, dp relative to centre)
//! 1568 padding   vec4<f32>       16 B
//! 1584 total                     (multiple of 16)
//! ```

struct UiVertexOutput {
    @location(0) uv: vec2<f32>,
    @location(1) border_widths: vec4<f32>,
    @location(2) border_radius_x: vec4<f32>,
    @location(3) border_radius_y: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
    @builtin(position) position: vec4<f32>,
};

struct Md3FilledPolygonMaterial {
    colour: vec4<f32>,
    params: vec4<f32>,
    points: array<vec4<f32>, 96>,
    padding: vec4<f32>,
};

@group(1) @binding(0)
var<uniform> material: Md3FilledPolygonMaterial;

fn point_at(index: i32, scale: f32) -> vec2<f32> {
    let pair = material.points[index / 2];
    if (index % 2 == 0) {
        return pair.xy * scale;
    }
    return pair.zw * scale;
}

fn segment_distance(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    // Neighbouring points may coincide while a corner is still folded.
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1.0e-12), 0.0, 1.0);
    return length(pa - ba * h);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let size = max(in.size, vec2<f32>(1.0, 1.0));
    let node_dp = material.params.y;
    let scale = select(1.0, size.x / node_dp, node_dp > 0.5);
    let p = in.uv * size - size * 0.5;
    // Derivative footprint, computed before any branch.
    let aa = length(vec2<f32>(fwidth(p.x), fwidth(p.y)));

    if (length(p) > material.params.x * scale + aa) {
        discard;
    }

    let count = i32(material.params.z + 0.5);
    var d = 1.0e9;
    var inside = false;
    for (var i = 0; i < 192; i++) {
        if (i >= count) {
            break;
        }
        let j = (i + count - 1) % count;
        let a = point_at(i, scale);
        let b = point_at(j, scale);
        d = min(d, segment_distance(p, b, a));
        if ((a.y > p.y) != (b.y > p.y)) {
            let x_intersect = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if (p.x < x_intersect) {
                inside = !inside;
            }
        }
    }

    let signed = select(d, -d, inside);
    let cover = 1.0 - smoothstep(-0.5 * aa, 0.5 * aa, signed);
    let alpha = material.colour.a * cover;
    if (alpha <= 0.001) {
        discard;
    }
    return vec4<f32>(material.colour.rgb, alpha);
}
