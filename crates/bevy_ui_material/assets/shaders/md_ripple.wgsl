//! Material Design 3 state-layer + ripple shader for `Md3RippleMaterial`.
//!
//! Plain WGSL without WESL imports, so Bevy 0.20 can load it directly on
//! native (WGPU) and WebGL2. The file redeclares the default `UiVertexOutput`
//! interface because plain `.wgsl` assets do not get Bevy's shader imports.
//!
//! Rendered layers (back to front):
//!
//! 1. widget base colour (`base_color`),
//! 2. MD3 state layer (`0.08` hover, `0.12` pressed, ...) blended by
//!    `state_alpha`,
//! 3. an aspect-correct splash centred on `ripple_origin` (for
//!    `InkRipple` the CPU feeds Flutter's justified centre there, see
//!    below), selected by `splash_mode`: the `InkRipple` filled disc
//!    (`0.0`, Flutter's `drawCircle`) or the `InkSparkle` soft disc with
//!    white speckles on its ring (`1.0`, ported from Flutter's
//!    `shaders/ink_sparkle.frag`),
//! 4. an asymmetric four-corner rounded-rectangle mask with a one-pixel
//!    analytic anti-aliased edge.
//!
//! Radius and alpha are separate uniforms, mirroring Flutter's separate
//! controllers: `ripple_progress` carries only the radius (the `1 s`
//! unconfirmed `Curves.ease` crawl from 30 % of the target radius, parked
//! at `0.5` while held and through both fade-outs — completing over the
//! remaining `225 ms` fraction after a confirm and then resting at the
//! park while the alpha drains, never sweeping to `1.0` — or the sparkle
//! `_radiusScale`), while `ripple_alpha_progress` carries the fade-in x
//! fade-out alpha (or the sparkle wave-alpha tween sequence), so the
//! `75 ms` fade-in completes well before the radius growth. For
//! `InkRipple` the `ripple_origin` uniform carries the *justified*
//! splash centre (press point lerped to the box centre by the eased
//! radius progress, `ink_ripple.dart:240-244`, computed on the CPU in
//! `Md3RippleState::justified_ripple_origin`); for `InkSparkle` it
//! carries the raw press point and the shader mixes the centre itself.
//!
//! Uniform layout (byte offsets) — keep the Rust `ShaderType` in sync; the
//! automatic `encase`/`ShaderType` layout produces exactly this:
//!
//! ```text
//!  0  base_color             vec4<f32>  16 B
//! 16  state_layer_color      vec4<f32>  16 B
//! 32  state_alpha            f32         4 B
//! 36  <pad>                              4 B  (vec2 alignment)
//! 40  ripple_origin          vec2<f32>   8 B
//! 48  ripple_progress        f32         4 B  (radius progress)
//! 52  ripple_alpha_progress  f32         4 B  (alpha progress)
//! 56  sparkle_alpha_progress f32         4 B  (speckle alpha, sparkle only)
//! 60  splash_mode            f32         4 B  (0 = ripple, 1 = sparkle)
//! 64  splash_alpha           f32         4 B  (press-edge overlay snapshot)
//! 68  sparkle_seed           f32         4 B  (per-press turbulence seed)
//! 72  scale_factor           f32         4 B  (physical px per logical px)
//! 76  <pad>                              4 B  (vec4 alignment)
//! 80  corner_radii_px        vec4<f32>  16 B  (tl, tr, br, bl, physical px)
//! 96  backdrop_color         vec4<f32>  16 B  (surface behind the widget)
//! 112 border_color_left      vec4<f32>  16 B  (paint node's border, per side)
//! 128 border_color_top       vec4<f32>  16 B
//! 144 border_color_right     vec4<f32>  16 B
//! 160 border_color_bottom    vec4<f32>  16 B
//! 176 splash_color           vec4<f32>  16 B
//! 192 splash_origin_px       vec2<f32>   8 B  (absolute press point, physical px)
//! 200 splash_centre_px       vec2<f32>   8 B  (creation-time centre, physical px)
//! 208 backdrop_rect          vec4<f32>  16 B  (min.xy, max.zw; node-top-left px)
//! 224 backdrop_rect_radii    vec4<f32>  16 B  (tl, tr, br, bl, physical px)
//! 240 backdrop_rect_color    vec4<f32>  16 B  (sibling surface behind the node)
//! 256 total                            256 B  (multiple of 16, valid uniform)
//! ```
//!
//! Interop note: `corner_radii_px` is a `vec4<f32>` and must be stored as a
//! 16-byte-aligned field on the Rust side (e.g. `Vec4`). Declaring it as
//! `[f32; 4]` would make `encase` place it at a 4-byte-aligned offset and
//! silently mismatch this layout; use `Vec4` (or `[f32; 4]` behind an explicit
//! 16-byte-aligned wrapper).

//!
//! Blending: Flutter blends in sRGB, the render target of Bevy in linear
//! space, where the same alpha looks different. The layers are therefore
//! blended here in sRGB, and what remains for the render target is
//! converted against `backdrop_color`.

struct UiVertexOutput {
    @location(0) uv: vec2<f32>,
    @location(1) border_widths: vec4<f32>,
    @location(2) border_radius_x: vec4<f32>,
    @location(3) border_radius_y: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
    @builtin(position) position: vec4<f32>,
};

struct Md3RippleMaterial {
    base_color: vec4<f32>,
    state_layer_color: vec4<f32>,
    state_alpha: f32,
    ripple_origin: vec2<f32>,
    // Radius progress only: InkRipple eased growth (1 s unconfirmed crawl
    // mapped onto the 0.5 park as 0.5 * (0.30 + 0.70 * eased), resting at
    // the park through both fade-outs), or the InkSparkle _radiusScale.
    // Alpha is separate below.
    ripple_progress: f32,
    // Alpha progress: InkRipple fade-in x fade-out, or the InkSparkle
    // wave-alpha tween sequence.
    ripple_alpha_progress: f32,
    // InkSparkle speckle (_sparkleAlpha) tween sequence; unused for ripple.
    sparkle_alpha_progress: f32,
    // 0.0 = InkRipple wavefront, 1.0 = InkSparkle disc + speckles.
    splash_mode: f32,
    // Press-edge snapshot of the resolved pressed overlay alpha (M3:
    // 0.10). Both splash branches multiply by it, mirroring Flutter,
    // where the ink fades run on the overlay colour's own alpha.
    splash_alpha: f32,
    // Per-press InkSparkle turbulence seed (Flutter: random 0..1000,
    // constant 1337 in tests); offsets the low-frequency noise field.
    sparkle_seed: f32,
    // Physical pixels per logical pixel of the paint node
    // (`1 / inverse_scale_factor`, sanitised on the CPU). `size` below is
    // physical, while Flutter's lengths are logical (`ink_ripple.dart:43-53,155-158`),
    // so the one logical length this shader still evaluates itself — the
    // `+5` final-radius overshoot — is multiplied by this factor.
    scale_factor: f32,
    // (top_left, top_right, bottom_right, bottom_left), in physical
    // pixels: the CPU pre-scales the logical radii by `scale_factor`.
    corner_radii_px: vec4<f32>,
    // Surface that is assumed behind translucent widgets.
    backdrop_color: vec4<f32>,
    // Border colours of the paint node, per side: Bevy paints the border
    // under this material, so ring pixels blend over these, not over
    // `backdrop_color` (see `assumed_dst` below).
    border_color_left: vec4<f32>,
    border_color_top: vec4<f32>,
    border_color_right: vec4<f32>,
    border_color_bottom: vec4<f32>,
    // Splash disc colour, resolved independently at the press edge
    // (pressed overlay / ThemeData.splashColor); only RGB is read, the
    // disc alpha comes from `splash_alpha` × the alpha progress.
    splash_color: vec4<f32>,
    // Absolute sparkle press point and creation-time centre, physical
    // px from the node's top-left (see Md3RipplePressPoint). The
    // sparkle centre mix runs between these absolute points, so a
    // paint node that resizes mid-splash (a closing chip drawer) does
    // not drag the disc.
    splash_origin_px: vec2<f32>,
    splash_centre_px: vec2<f32>,
    // Coloured sibling rect behind this node (min/max corners in
    // physical px from the node's top-left) with per-corner radii
    // and its background colour: pixels inside the rect assume that
    // colour as the blend destination instead of `backdrop_color`
    // (see `assumed_dst`). Zero-area rect / transparent colour
    // disables it.
    backdrop_rect: vec4<f32>,
    backdrop_rect_radii: vec4<f32>,
    backdrop_rect_color: vec4<f32>,
};

@group(1) @binding(0)
var<uniform> material: Md3RippleMaterial;

fn to_srgb(linear: vec3<f32>) -> vec3<f32> {
    let c = clamp(linear, vec3<f32>(0.0), vec3<f32>(1.0));
    let high = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, c * 12.92, c <= vec3<f32>(0.0031308));
}

fn to_linear(srgb: vec3<f32>) -> vec3<f32> {
    let c = clamp(srgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, c / 12.92, c <= vec3<f32>(0.04045));
}

// Colour and alpha for linear blending that give the same result over the
// assumed destination `dst` (linear) as blending `srgb` with `alpha` in
// sRGB. The alpha is the smallest one that can reach the wanted colour in
// every channel.
fn for_linear_target(srgb: vec3<f32>, alpha: f32, dst: vec3<f32>) -> vec4<f32> {
    if (alpha <= 0.0 || alpha >= 1.0) {
        return vec4<f32>(to_linear(srgb), alpha);
    }
    let backdrop = clamp(dst, vec3<f32>(0.001), vec3<f32>(0.999));
    let wanted = to_linear(mix(to_srgb(backdrop), srgb, alpha));
    let darker = (backdrop - wanted) / backdrop;
    let lighter = (wanted - backdrop) / (vec3<f32>(1.0) - backdrop);
    let needed = max(darker, lighter);
    let linear_alpha = clamp(max(max(needed.r, needed.g), needed.b), 0.001, 1.0);
    let colour = (wanted - backdrop * (1.0 - linear_alpha)) / linear_alpha;
    return vec4<f32>(clamp(colour, vec3<f32>(0.0), vec3<f32>(1.0)), linear_alpha);
}

// CSS-like corner shrink so neighbouring radii never overlap, which would
// make the signed distance blow up along the shared edge.
fn clamp_corner_radii(size: vec2<f32>, radii: vec4<f32>) -> vec4<f32> {
    let limit = max(min(size.x, size.y) * 0.5, 0.0);
    var r = clamp(radii, vec4<f32>(0.0), vec4<f32>(limit));

    let top = r.x + r.y;
    let right = r.y + r.z;
    let bottom = r.w + r.z;
    let left = r.x + r.w;

    var shrink = 1.0;
    if (top > 0.0) {
        shrink = min(shrink, size.x / top);
    }
    if (bottom > 0.0) {
        shrink = min(shrink, size.x / bottom);
    }
    if (left > 0.0) {
        shrink = min(shrink, size.y / left);
    }
    if (right > 0.0) {
        shrink = min(shrink, size.y / right);
    }
    return r * shrink;
}

// Signed distance to a box with independent corner radii, `p` centred on the
// box. `radii` is (top_left, top_right, bottom_right, bottom_left) in pixels.
fn sd_rounded_box_asymmetric(
    p: vec2<f32>,
    half_size: vec2<f32>,
    radii: vec4<f32>,
) -> f32 {
    var pair: vec2<f32>;
    if (p.x > 0.0) {
        // Right half: (top_right, bottom_right).
        pair = vec2<f32>(radii.y, radii.z);
    } else {
        // Left half: (top_left, bottom_left).
        pair = vec2<f32>(radii.x, radii.w);
    }
    // UV space is y-down, so p.y < 0 is the top edge.
    let radius = select(pair.y, pair.x, p.y < 0.0);

    let q = abs(p) - half_size + vec2<f32>(radius);
    let outside = length(max(q, vec2<f32>(0.0)));
    return min(max(q.x, q.y), 0.0) + outside - radius;
}

// --- Bevy border coverage (`bevy_ui_render::ui.wesl`, `draw_uinode_border`)
// Bevy paints the node's border ring under this material, so the framebuffer
// under a ring pixel holds the border colour (anti-aliased over the
// backdrop), not `backdrop_color`. Reproducing Bevy's coverage here lets
// `assumed_dst` pick the destination the linear blend actually lands on —
// Flutter paints the border behind the ink for buttons
// (`borderOnForeground: false`) and blends ink over it in sRGB, sparkles
// included.

// Radius of the corner closest to `point` (per-corner x/y radii).
fn bevy_select_corner_radius(point: vec2<f32>, radii_x: vec4<f32>, radii_y: vec4<f32>) -> vec2<f32> {
    let rxs = select(radii_x.xy, radii_x.wz, 0.0 < point.y);
    let rys = select(radii_y.xy, radii_y.wz, 0.0 < point.y);
    return vec2<f32>(select(rxs.x, rxs.y, 0.0 < point.x), select(rys.x, rys.y, 0.0 < point.x));
}

fn bevy_distance_to_ellipse_approx(p: vec2<f32>, inv_radii_sq: vec2<f32>, scale: f32) -> f32 {
    let p_r = p * inv_radii_sq;
    let g = dot(p, p_r) - scale;
    let d_g = (1.0 + scale) * p_r;
    return g * inverseSqrt(dot(d_g, d_g));
}

fn bevy_sd_rounded_box(point: vec2<f32>, size: vec2<f32>, radii_x: vec4<f32>, radii_y: vec4<f32>) -> f32 {
    let radius = bevy_select_corner_radius(point, radii_x, radii_y);
    let corner_to_point = abs(point) - 0.5 * size;
    let straight_distance = max(corner_to_point.x, corner_to_point.y);
    if min(radius.x, radius.y) <= 0.0 {
        return straight_distance;
    }
    let q = corner_to_point + radius;
    let edge_distance = max(q.x - radius.x, q.y - radius.y);
    let inv_radii_sq = 1.0 / (radius * radius);
    let corner_distance = bevy_distance_to_ellipse_approx(q, inv_radii_sq, 1.0);
    return select(edge_distance, corner_distance, q.x > 0.0 && q.y > 0.0);
}

fn bevy_sd_inset_rounded_box(
    point: vec2<f32>,
    size: vec2<f32>,
    radii_x: vec4<f32>,
    radii_y: vec4<f32>,
    inset: vec4<f32>,
) -> f32 {
    let inner_size = size - inset.xy - inset.zw;
    let inner_center = inset.xy + 0.5 * inner_size - 0.5 * size;
    let inner_point = point - inner_center;
    var rx = radii_x;
    var ry = radii_y;
    rx.x = rx.x - inset.x;
    ry.x = ry.x - inset.y;
    rx.y = rx.y - inset.z;
    ry.y = ry.y - inset.y;
    rx.z = rx.z - inset.z;
    ry.z = ry.z - inset.w;
    rx.w = rx.w - inset.x;
    ry.w = ry.w - inset.w;
    let half_size = inner_size * 0.5;
    rx = min(max(rx, vec4<f32>(0.0)), vec4<f32>(half_size.x));
    ry = min(max(ry, vec4<f32>(0.0)), vec4<f32>(half_size.y));
    let is_zero_radius = min(rx, ry) <= vec4<f32>(0.0);
    rx = select(rx, vec4<f32>(0.0), is_zero_radius);
    ry = select(ry, vec4<f32>(0.0), is_zero_radius);
    return bevy_sd_rounded_box(inner_point, inner_size, rx, ry);
}

// The linear destination the GPU blend lands on at this pixel: the backdrop,
// replaced by the node's own border colour inside the border ring (with
// Bevy's anti-aliased coverage, and the nearest side's colour at corners).
fn assumed_dst(in: UiVertexOutput, p: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    var backdrop = material.backdrop_color.rgb;
    // A coloured sibling rect painted behind this node (the switch
    // track under its reaction disc): inside the rect the framebuffer
    // holds the sibling colour, outside it the plain backdrop. The
    // rect edge blends over one pixel like the node mask.
    let rect = material.backdrop_rect;
    let rect_size = rect.zw - rect.xy;
    let rect_alpha = clamp(material.backdrop_rect_color.a, 0.0, 1.0);
    if (rect_alpha > 0.0 && rect_size.x > 0.0 && rect_size.y > 0.0) {
        let centre = (rect.xy + rect.zw) * 0.5;
        let q = p + size * 0.5 - centre;
        let radii = clamp_corner_radii(rect_size, material.backdrop_rect_radii);
        let distance = sd_rounded_box_asymmetric(q, rect_size * 0.5, radii);
        let coverage = 1.0 - smoothstep(-1.0, 1.0, distance);
        backdrop = mix(backdrop, material.backdrop_rect_color.rgb, coverage * rect_alpha);
    }
    // Border widths (left, top, right, bottom) in physical px.
    let widths = in.border_widths;
    if (max(max(widths.x, widths.y), max(widths.z, widths.w)) <= 0.0) {
        return backdrop;
    }
    let outer_sd = bevy_sd_rounded_box(p, size, in.border_radius_x, in.border_radius_y);
    let inner_sd = bevy_sd_inset_rounded_box(p, size, in.border_radius_x, in.border_radius_y, widths);
    let border_distance = max(outer_sd, -inner_sd);
    let t = select(1.0 - step(0.0, border_distance), clamp(0.5 - border_distance, 0.0, 1.0), outer_sd < inner_sd);
    if (t <= 0.0) {
        return backdrop;
    }
    // Nearest side wins, mirroring `nearest_border_active`.
    let uv_point = p + size * 0.5;
    let dist = vec4<f32>(
        uv_point.x / max(widths.x, 0.0001),
        uv_point.y / max(widths.y, 0.0001),
        (size.x - uv_point.x) / max(widths.z, 0.0001),
        (size.y - uv_point.y) / max(widths.w, 0.0001),
    );
    var border = material.border_color_left;
    var nearest = dist.x;
    if (widths.y > 0.0 && dist.y < nearest) {
        nearest = dist.y;
        border = material.border_color_top;
    }
    if (widths.z > 0.0 && dist.z < nearest) {
        nearest = dist.z;
        border = material.border_color_right;
    }
    if (widths.w > 0.0 && dist.w < nearest) {
        border = material.border_color_bottom;
    }
    let a = clamp(border.a * t, 0.0, 1.0);
    return mix(backdrop, border.rgb, a);
}

// Pseudorandom triangle noise, ported from Flutter's
// `shaders/ink_sparkle.frag` (`triangle_noise`).
fn triangle_noise(n_in: vec2<f32>) -> f32 {
    var n = fract(n_in * vec2<f32>(5.3987, 5.4421));
    n += vec2<f32>(dot(n.yx, n.xy + vec2<f32>(21.5351, 14.3137)));
    let xy = n.x * n.y;
    return fract(xy * 95.4307) + fract(xy * 75.04961) - 1.0;
}

fn sparkle_threshold(v: f32, low: f32, high: f32) -> f32 {
    return step(low, v) * (1.0 - step(high, v));
}

// White speckle pattern, ported from `sparkle()` in `ink_sparkle.frag`.
// `t` shifts the threshold bands per press and over time.
fn sparkle_noise(uv: vec2<f32>, t: f32) -> f32 {
    let n = triangle_noise(uv);
    var s = sparkle_threshold(n, 0.0, 0.05);
    s += sparkle_threshold(n + sin(3.14159265 * (t + 0.35)), 0.1, 0.15);
    s += sparkle_threshold(n + sin(3.14159265 * (t + 0.7)), 0.2, 0.25);
    s += sparkle_threshold(n + sin(3.14159265 * (t + 1.05)), 0.3, 0.35);
    return clamp(s, 0.0, 1.0) * 0.55;
}

// Remainder that follows the sign of the divisor, like `mod` in GLSL.
fn floor_mod(x: vec2<f32>, y: vec2<f32>) -> vec2<f32> {
    return x - y * floor(x / y);
}

// One rotated grid of soft circles (`circle_grid` in `ink_sparkle.frag`).
fn circle_grid(uv: vec2<f32>, circle: vec2<f32>, angle: f32, cell: f32) -> f32 {
    let scale = 0.8;
    let rotation = vec2<f32>(cos(angle), sin(angle));
    let offset = circle - uv;
    let rotated = vec2<f32>(
        rotation.x * offset.x + rotation.y * offset.y,
        rotation.x * offset.y - rotation.y * offset.x,
    ) + circle;
    let p = floor_mod(rotated, vec2<f32>(cell)) / scale;
    let centre = cell / scale * 0.5;
    let radius = 0.65 * centre;
    let blur_half = radius * 25.0;
    let distance = length(p - vec2<f32>(centre)) / radius;
    return 1.0 - smoothstep(1.0 - blur_half, 1.0 + blur_half, distance);
}

// Slow variation of the speckles (`turbulence` in `ink_sparkle.frag`). The
// circles and angles are the uniforms of `ink_sparkle.dart`.
fn sparkle_turbulence(uv: vec2<f32>, phase: f32) -> f32 {
    let pi = 3.14159265;
    let scaled = uv * 0.8;
    let turn = phase * pi * 0.0078125;
    let circle1 = vec2<f32>(0.75) + phase * 0.01 * vec2<f32>(cos(0.825), sin(0.825));
    let circle2 = vec2<f32>(0.3) - phase * 0.0066 * vec2<f32>(cos(0.675), sin(0.675));
    let circle3 = vec2<f32>(1.5) - phase * 0.0066 * vec2<f32>(cos(0.525), sin(0.525));
    let grid1 = circle_grid(scaled, circle1, turn + 1.7 * pi, 0.17);
    let grid2 = circle_grid(scaled, circle2, 2.0 * pi - turn, 0.2);
    let grid3 = circle_grid(scaled, circle3, turn + 2.75 * pi, 0.275);
    let value = (grid1 * grid1 + grid2 - grid3) * 0.5;
    return clamp(0.45 + 0.8 * value, 0.0, 1.0);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let size = max(in.size, vec2<f32>(1.0, 1.0));
    let half_size = size * 0.5;
    let p = in.uv * size - half_size;

    let radii = clamp_corner_radii(size, material.corner_radii_px);
    let distance = sd_rounded_box_asymmetric(p, half_size, radii);
    // One-pixel soft edge.
    let mask = 1.0 - smoothstep(-1.0, 1.0, distance);
    if (mask <= 0.001) {
        discard;
    }

    // Base colour plus MD3 state layer, composited source-over: the layer
    // tints an opaque base by `state` and paints at `state` alpha over a
    // transparent base (outlined/text buttons). Mixing toward the layer
    // colour and then also diluting by the same alpha would make the hover
    // wash on transparent surfaces vanish below one byte.
    let base = vec4<f32>(to_srgb(material.base_color.rgb), material.base_color.a);
    let layer = to_srgb(material.state_layer_color.rgb);
    let state = clamp(material.state_alpha, 0.0, 1.0);
    let base_a = clamp(base.a, 0.0, 1.0);
    let state_a = base_a + state * (1.0 - base_a);
    let state_rgb = select(
        base.rgb,
        (layer * state + base.rgb * base_a * (1.0 - state)) / max(state_a, 0.0001),
        state_a > 0.0001,
    );
    var color = vec4<f32>(state_rgb, state_a);

    // Splash, evaluated in pixel space so it stays circular for any aspect.
    // Radius (`ripple_progress`) and alpha (`ripple_alpha_progress`) are
    // separate uniforms with separate Flutter clocks: the 75 ms fade-in
    // completes while the 1 s radius crawl is still running.
    let origin_px = material.ripple_origin * size - half_size;
    let ripple_distance = length(p - origin_px);
    // Creation-time paint size (physical px): both factories capture
    // their target radius from the reference box at splash creation
    // (`ink_sparkle.dart:119-121`, `ink_ripple.dart:141`), so a paint
    // node that later resizes keeps the creation radius. The CPU feeds
    // the current half size as the fallback centre, making this the
    // current size whenever no absolute press point was stamped.
    let creation_size = select(
        size,
        material.splash_centre_px * 2.0,
        length(material.splash_centre_px) > 0.0,
    );
    let progress = clamp(material.ripple_progress, 0.0, 1.0);
    let alpha_progress = clamp(material.ripple_alpha_progress, 0.0, 1.0);
    // Splash strength is the press-edge snapshot of the resolved pressed
    // overlay alpha (Flutter fades the overlay colour itself), not a
    // shader constant: M3 surfaces paint at 0.10, and a custom
    // Md3StateLayerFade::pressed_alpha moves the splash with it.
    let splash_alpha = clamp(material.splash_alpha, 0.0, 1.0);

    let ripple_rgb = to_srgb(material.splash_color.rgb);
    var ripple_alpha = 0.0;
    // White speckle layer (InkSparkle only); Flutter's sparkles are always
    // white (`ink_sparkle.dart`: "The sparkles are always white").
    var sparkle_alpha = 0.0;

    if (material.splash_mode > 0.5) {
        // InkSparkle (`ink_sparkle.dart`, `shaders/ink_sparkle.frag`): a
        // soft filled disc whose centre lerps from the touch point to the
        // widget centre as the radius grows. The centre progress is
        // `clamp(2 * radius_scale)` — the 50/50 centre TweenSequence
        // animated by _radiusScale (`ink_sparkle.dart:145-149`).
        // Absolute mix between the creation-time press point and the
        // creation-time centre (`ink_sparkle.dart:141-149`), converted
        // into this shader's centred coordinates against the *current*
        // half size: a paint node that resized since creation keeps
        // Flutter's absolute centre instead of drifting with its uv.
        let centre_px = mix(
            material.splash_origin_px,
            material.splash_centre_px,
            clamp(progress * 2.0, 0.0, 1.0),
        ) - half_size;
        let centre_distance = length(p - centre_px);
        // _targetRadius is (farthest-corner distance / 2) * 2.3
        // (`ink_sparkle.dart:119-121,182`), i.e. 1.15 * diagonal of the
        // creation-time size.
        let sparkle_max_radius = length(creation_size) * 1.15;
        let sparkle_radius = max(progress * sparkle_max_radius, 0.001);
        // soft_circle with blur 1.0: alpha falls between 0.5R and 1.5R.
        let disc = 1.0 - smoothstep(0.5, 1.5, centre_distance / sparkle_radius);
        ripple_alpha = disc * alpha_progress * splash_alpha;

        // soft_ring around the disc edge, thickness 0.05 * max radius
        // (`ink_sparkle.frag:100`), carries the speckles.
        let thickness = 0.05 * sparkle_max_radius;
        let outer_ratio = centre_distance / max(sparkle_radius + thickness, 0.001);
        let inner_ratio = centre_distance / max(sparkle_radius - thickness, 0.001);
        let outer = 1.0 - smoothstep(0.5, 1.5, outer_ratio);
        let inner = 1.0 - smoothstep(0.5, 1.5, inner_ratio);
        let ring = clamp(outer - inner, 0.0, 1.0);

        // Lengths in `ink_sparkle.dart` are logical pixels, the noise
        // density is 2.1 of them per widget size.
        let logical_size = size / material.scale_factor;
        // Exact pixel centres like `FlutterFragCoord`: the noise is so
        // sensitive that interpolation rounding in `uv` moves every speckle.
        let logical_p = (floor(p + half_size) + 0.5) / material.scale_factor;
        let uv = logical_p / logical_size;
        let density_uv = uv - floor_mod(logical_p, vec2<f32>(2.1) / logical_size);
        let phase = material.sparkle_seed + progress;
        sparkle_alpha = sparkle_noise(density_uv, phase / 1000.0) * ring
            * sparkle_turbulence(uv, phase)
            * clamp(material.sparkle_alpha_progress, 0.0, 1.0);
    } else {
        // InkRipple: Flutter paints a *filled disc* (`drawCircle`,
        // `ink_well.dart:156`) of radius `lerp(0.30 * target, target + 5)`
        // through `Curves.ease` (`ink_ripple.dart:157-158`), where the
        // target is the half-diagonal (`_getTargetRadius`,
        // `ink_ripple.dart:50-52`). The CPU instead feeds progress on the
        // 0.5-park scale (`0.5 * (0.30 + 0.70 * eased)`, resting at the
        // park through both fade-outs), so invert that mapping here to
        // recover the exact eased fraction and evaluate Flutter's pixel
        // radius — the previous `progress * (length(size) + 4)` mapping
        // capped the held disc ~3 px short of Flutter's `target + 5`
        // (and, combined with the old fade-out sweep to progress 1.0,
        // overshot it by up to ~2x during the drain). This space is
        // physical pixels (`size`), so the target half-diagonal needs no
        // conversion, but Flutter's logical `+5` overshoot scales by
        // `scale_factor` (physical px per logical px) — at a window
        // scale of 2 the final disc sits 10 physical px past the target,
        // covering every corner by the same logical `+5` Flutter
        // guarantees. `ripple_distance` is measured from `ripple_origin`,
        // which the CPU feeds as the justified centre (press lerp
        // box-centre by the same eased fraction,
        // `ink_ripple.dart:240-244`). The idle sentinel progress 1.0
        // clamps to the final radius at alpha 0. Hard disc edge with a
        // 1 px anti-aliased falloff, matching canvas `drawCircle`; faded
        // by the separate alpha uniform (75 ms in, 150-375 ms out).
        let target_radius = length(creation_size) * 0.5;
        let eased = clamp((progress / 0.5 - 0.30) / 0.70, 0.0, 1.0);
        let radius = mix(
            0.30 * target_radius,
            target_radius + 5.0 * material.scale_factor,
            eased,
        );
        let edge = 1.0;
        let wave = 1.0 - smoothstep(radius - edge, radius + edge, ripple_distance);
        ripple_alpha = wave * alpha_progress * splash_alpha;
    }

    // Splash tint composited over the base+state colour the same way, so
    // press splashes stay visible on transparent surfaces too.
    let ripple_a = color.a + ripple_alpha * (1.0 - color.a);
    let splash_rgb = select(
        color.rgb,
        (ripple_rgb * ripple_alpha + color.rgb * color.a * (1.0 - ripple_alpha)) / max(ripple_a, 0.0001),
        ripple_a > 0.0001,
    );
    color = vec4<f32>(splash_rgb, ripple_a);

    // White speckles over the disc, again source-over.
    if (sparkle_alpha > 0.001) {
        let speckled_a = color.a + sparkle_alpha * (1.0 - color.a);
        let white_over = vec3<f32>(1.0) * sparkle_alpha
            + color.rgb * color.a * (1.0 - sparkle_alpha);
        let speckled_rgb = white_over / max(speckled_a, 0.0001);
        color = vec4<f32>(speckled_rgb, speckled_a);
    }

    color = for_linear_target(color.rgb, clamp(color.a, 0.0, 1.0), assumed_dst(in, p, size));
    return vec4<f32>(color.rgb, color.a * mask);
}
