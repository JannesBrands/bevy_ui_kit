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
//! 112 total                            112 B  (multiple of 16, valid uniform)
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
// backdrop as blending `srgb` with `alpha` in sRGB. The alpha is the smallest
// one that can reach the wanted colour in every channel.
fn for_linear_target(srgb: vec3<f32>, alpha: f32) -> vec4<f32> {
    if (alpha <= 0.0 || alpha >= 1.0) {
        return vec4<f32>(to_linear(srgb), alpha);
    }
    let backdrop = clamp(material.backdrop_color.rgb, vec3<f32>(0.001), vec3<f32>(0.999));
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
    let progress = clamp(material.ripple_progress, 0.0, 1.0);
    let alpha_progress = clamp(material.ripple_alpha_progress, 0.0, 1.0);
    // Splash strength is the press-edge snapshot of the resolved pressed
    // overlay alpha (Flutter fades the overlay colour itself), not a
    // shader constant: M3 surfaces paint at 0.10, and a custom
    // Md3StateLayerFade::pressed_alpha moves the splash with it.
    let splash_alpha = clamp(material.splash_alpha, 0.0, 1.0);

    let ripple_rgb = layer;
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
        let centre_px = mix(origin_px, vec2<f32>(0.0), clamp(progress * 2.0, 0.0, 1.0));
        let centre_distance = length(p - centre_px);
        // _targetRadius is (farthest-corner distance / 2) * 2.3
        // (`ink_sparkle.dart:119-121,182`), i.e. 1.15 * diagonal.
        let sparkle_max_radius = length(size) * 1.15;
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
        let target_radius = length(size) * 0.5;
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

    color = for_linear_target(color.rgb, clamp(color.a, 0.0, 1.0));
    return vec4<f32>(color.rgb, color.a * mask);
}
