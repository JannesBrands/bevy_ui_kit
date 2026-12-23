//! Status indicators: badges, progress, and loading.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use crate::usize_to_f32;
use std::f32::consts::TAU;

use bevy::math::Vec2;

use crate::effects::Md3ShapeMorphState;
use crate::foundations::motion::EasingToken;
use crate::foundations::shape::MorphShapeId;

use super::constants::{LOADING_ORB_CENTRELINE_RADIUS_DP, LOADING_ORB_SIZE_DP};
use bevy_ui_foundation::numeric::{fraction_or, lerp};

/// Number of ticks used to paint the loading arc.
///
/// Mirrors `CIRCULAR_PROGRESS_SEGMENTS` (48): the ticks overlap into the
/// continuous stroke instead of reading as isolated dots.
pub const LOADING_ARC_SEGMENTS: usize = 48;

/// Tangential width of one loading arc tick in device-independent pixels.
///
/// Wider than the `1.6 dp` tick pitch at the `28 dp` orb so neighbouring ticks
/// overlap into one stroke, like the circular progress ticks.
const LOADING_ARC_TICK_WIDTH_DP: f32 = 4.5;

/// Extra tangential length added to a morphing loading tick's chord width.
///
/// Tick width is `(chord + overlap).max(LOADING_ARC_TICK_WIDTH_DP)`: the
/// overlap (plus the rounded caps) bridges adjacent ticks along steep parts
/// of the morph curve so the stroke stays continuous instead of tearing
/// into stair-stepped dashes.
const LOADING_ARC_TICK_OVERLAP_DP: f32 = 1.0;

/// Number of dots painting an Expressive wavy circular ring.
///
/// Mirrors the Flutter gallery reference ring (`communication.dart`): 24
/// scalloped dots around the circle.
pub(crate) const CIRCULAR_WAVE_DOT_COUNT: usize = 24;

/// Number of radial lobes in the wavy circular radius wave (`sin(5θ)`),
/// mirroring the gallery reference ring.
pub(super) const CIRCULAR_WAVE_LOBES: f32 = 5.0;

/// Nominal track width in `dp` sampled by a wavy linear `Md3ProgressIndicator::spawn`.
///
/// A spawned linear track is `100 %` wide, so its pixel width is only known
/// after layout. Dots are sampled at this gallery reference width (180 dp,
/// 45 dots) and the frame painter rescales them to the track's computed
/// layout width every frame (see `sync_progress_wave_nodes_system`).
pub(super) const WAVY_LINEAR_NOMINAL_WIDTH_DP: f32 = 180.0;

/// Number of dots sampled across [`WAVY_LINEAR_NOMINAL_WIDTH_DP`] at spawn.
pub(super) const WAVY_LINEAR_NOMINAL_DOT_COUNT: usize = 45;

/// Painted sweep of the loading arc in degrees (the open gap is `62°`).
///
/// Frozen-frame source: `_kBorderRingSweep = 298 / 360`
/// (`communication.dart:13`); live, the same window rotates with the orb.
pub const LOADING_ARC_SWEEP_DEGREES: f32 = 298.0;

/// Returns the static `(start, sweep)` a loading orb paints.
///
/// Clockwise from the top (the tick convention of
/// `circular_arc_tick_visible_arc`), Flutter's frozen specimen leaves the
/// `62°` gap centred on the bottom edge: the `298°` arc runs from `211°`
/// through the top to `149°` (`_kLoadingGapRotation`,
/// `communication.dart:22-26`, applied at `:1141-1144`).
///
/// Unlike the former border ring, whose rounded corners bled into the open
/// quarter and tapered the arc ends, tick visibility reproduces that footprint
/// exactly.
pub(crate) fn loading_arc_window() -> (f32, f32) {
    let sweep = TAU * (LOADING_ARC_SWEEP_DEGREES / 360.0);
    let gap = TAU - sweep;
    (gap.mul_add(0.5, std::f32::consts::PI), sweep)
}

/// Returns the outline-radius factor of one loading shape at `angle`.
///
/// `angle` is radians clockwise from the orb's top (the tick convention). The
/// factors normalize each shape's shader edge distance (`md_shape_morph.wgsl`)
/// onto the circle radius.
///
/// The cookie has six soft lobes (scallop edge `0.68 + 0.045·cos(6θ)`, for
/// [`MorphShapeId::Cookie6Sided`]) and the clover four lobes (edge
/// `0.46 + 0.26·|cos(2θ)|`, lobes on the axes). Every other shape paints the
/// plain circle; the loading cycle only uses the three shapes above.
#[must_use]
pub fn loading_shape_radius_factor(shape: MorphShapeId, angle: f32) -> f32 {
    match shape {
        MorphShapeId::Cookie6Sided => 0.045f32.mul_add((6.0 * angle).cos(), 0.68) / 0.70,
        MorphShapeId::Clover4Leaf => 0.26f32.mul_add((2.0 * angle).cos().abs(), 0.46) / 0.70,
        _ => 1.0,
    }
}

/// Returns the centreline radius in `dp` the morphing outline paints at
/// `angle` (radians clockwise from the top).
///
/// The from/to shape factors interpolate with the same eased progress as
/// [`loading_eased_progress`], so the fallback ticks and the shader uniform
/// cannot drift. This replaces the former corner-radius-only suggestion,
/// which left a plain ring whose open bottom quarter widened and narrowed
/// with the radius instead of morphing shapes.
#[must_use]
pub fn loading_morph_centreline_radius(morph: &Md3ShapeMorphState, angle: f32) -> f32 {
    let eased = loading_eased_progress(morph);
    let factor = lerp(
        loading_shape_radius_factor(morph.from_shape, angle),
        loading_shape_radius_factor(morph.to_shape, angle),
        eased,
    );
    LOADING_ORB_CENTRELINE_RADIUS_DP * factor
}

/// Returns the eased morph progress the fallback renderer paints.
///
/// The tick painter samples this over the raw morph progress
/// ([`EasingToken::Standard`]) to interpolate the outline radius between
/// the from/to shapes (see [`loading_morph_centreline_radius`]).
#[must_use]
pub fn loading_eased_progress(morph: &Md3ShapeMorphState) -> f32 {
    EasingToken::Standard.sample(fraction_or(morph.progress, 0.0))
}

/// Returns the morph progress to write into the shape-morph shader uniform.
///
/// This is the same [`EasingToken::Standard`] sampling
/// [`loading_eased_progress`] applies to the fallback, so the GPU shader and
/// the `bevy_ui` fallback morph in lockstep instead of the shader running
/// linearly.
///
/// The uniform writer lives in `crate::effects::shape_morph`
/// (`update_md3_shape_morph_materials_system` writes the raw
/// `morph.progress` today); this helper is the single sampling point that
/// writer should consume.
#[must_use]
pub fn loading_shader_progress(morph: &Md3ShapeMorphState) -> f32 {
    loading_eased_progress(morph)
}

/// Returns the painted `(radius_dp, scale, rotation_offset_rad)` of a loading
/// shape morph.
///
/// Retained for the plugin orb writer in `mod.rs`
/// (`advance_loading_orb_nodes_system`), which still mirrors the morph onto
/// the orb container's corner radius/rotation.
///
/// The painted outline itself is owned by the tick painter below
/// ([`loading_morph_centreline_radius`]): the former corner-radius-only morph
/// left a plain `bevy_ui` border ring whose open bottom quarter bled shut at
/// `14 dp` and widened as the radius shrank, a squashing ring rather than the
/// morphing outline Flutter paints.
///
/// A scale pulse would still read as squashing, so scale stays neutral.
pub(crate) fn loading_morph_visual(morph: &Md3ShapeMorphState) -> (f32, f32, f32) {
    let eased = loading_eased_progress(morph);
    let radius = lerp(
        loading_shape_radius(morph.from_shape),
        loading_shape_radius(morph.to_shape),
        eased,
    );
    (radius, 1.0, morph.rotation_rad)
}

/// Corner radius used to suggest one Expressive loading shape.
const fn loading_shape_radius(shape: MorphShapeId) -> f32 {
    match shape {
        MorphShapeId::Circle => 14.0,
        MorphShapeId::Cookie6Sided => 11.0,
        MorphShapeId::Clover4Leaf => 9.0,
        _ => 12.0,
    }
}

/// Returns the loading-outline point at `angle` (radians clockwise from top).
///
/// `p(θ) = centre + r(θ)·(sin θ, -cos θ)` where `r(θ)` is the morph
/// centreline radius ([`loading_morph_centreline_radius`]), or the plain
/// circle radius under Reduced Motion / without a morph.
pub(super) fn loading_curve_point(
    morph: Option<&Md3ShapeMorphState>,
    reduced_motion: bool,
    angle: f32,
) -> Vec2 {
    let radius = match morph {
        Some(morph) if !reduced_motion => loading_morph_centreline_radius(morph, angle),
        _ => LOADING_ORB_CENTRELINE_RADIUS_DP,
    };
    let center = LOADING_ORB_SIZE_DP * 0.5;
    Vec2::new(
        f32::mul_add(radius, angle.sin(), center),
        f32::mul_add(radius, -angle.cos(), center),
    )
}

/// Returns `(centre, tangent_angle, width_dp)` for loading tick `index`.
///
/// The centre is the actual curve point at the tick angle; the tangent is the
/// chord direction between the curve points at the neighbouring half-step
/// angles (`index ± 0.5`), and the width is that chord length plus
/// [`LOADING_ARC_TICK_OVERLAP_DP`], floored at [`LOADING_ARC_TICK_WIDTH_DP`].
///
/// Aligning each tick to the curve tangent (instead of the circle tangent) is
/// what keeps steep morph slopes from tearing into jagged, stair-stepped
/// dashes: for example the `Clover4Leaf` radius drops from 12.6 dp to 8.05 dp
/// over 45°. Consecutive ticks now form a smooth, continuous, gapless stroke
/// along the curve for Circle, `Cookie6Sided`, and `Clover4Leaf`.
///
/// Under Reduced Motion the curve is the plain circle, the tangent reduces to
/// the tick angle, and the chord-plus-overlap is below the width floor, so the
/// geometry is exactly the former circle placement.
pub(super) fn loading_tick_geometry(
    morph: Option<&Md3ShapeMorphState>,
    reduced_motion: bool,
    index: usize,
) -> (Vec2, f32, f32) {
    let step = TAU / usize_to_f32(LOADING_ARC_SEGMENTS);
    let angle = usize_to_f32(index) * step;
    let prev = loading_curve_point(morph, reduced_motion, step.mul_add(-0.5, angle));
    let next = loading_curve_point(morph, reduced_motion, step.mul_add(0.5, angle));
    let centre = loading_curve_point(morph, reduced_motion, angle);
    let delta = next - prev;
    let tangent = delta.y.atan2(delta.x);
    let width = (delta.length() + LOADING_ARC_TICK_OVERLAP_DP).max(LOADING_ARC_TICK_WIDTH_DP);
    (centre, tangent, width)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn morph_to(to_shape: MorphShapeId, progress: f32) -> Md3ShapeMorphState {
        Md3ShapeMorphState {
            from_shape: MorphShapeId::Circle,
            to_shape,
            progress,
            ..Md3ShapeMorphState::default()
        }
    }

    /// During the steep `Clover4Leaf` morph the ticks must follow the curve:
    /// tangent deviates from the plain circle tangent and every tick width
    /// covers the distance to the next tick centre (no gaps/tearing).
    #[test]
    fn loading_tick_geometry_aligns_to_clover_curve_without_gaps() {
        for progress in [0.5, 1.0] {
            let morph = morph_to(MorphShapeId::Clover4Leaf, progress);
            let mut max_deviation = 0.0_f32;
            for index in 0..LOADING_ARC_SEGMENTS {
                let (centre, tangent, width) = loading_tick_geometry(Some(&morph), false, index);
                let next_index = (index + 1) % LOADING_ARC_SEGMENTS;
                let (next_centre, _, _) = loading_tick_geometry(Some(&morph), false, next_index);
                let segment_distance = centre.distance(next_centre);
                assert!(
                    width >= segment_distance,
                    "progress {progress} tick {index}: width {width} < segment distance {segment_distance}"
                );
                let angle = usize_to_f32(index) / usize_to_f32(LOADING_ARC_SEGMENTS) * TAU;
                let deviation = (tangent - angle).abs();
                let deviation = deviation.min(TAU - deviation);
                max_deviation = max_deviation.max(deviation);
            }
            assert!(
                max_deviation > 0.15,
                "progress {progress}: clover tangent should deviate from circle tangent, max {max_deviation}"
            );
        }
    }

    /// Mid-morph `Cookie6Sided` ticks also stay gapless along the curve.
    #[test]
    fn loading_tick_geometry_aligns_to_cookie_curve_without_gaps() {
        let morph = morph_to(MorphShapeId::Cookie6Sided, 1.0);
        for index in 0..LOADING_ARC_SEGMENTS {
            let (centre, _, width) = loading_tick_geometry(Some(&morph), false, index);
            let next_index = (index + 1) % LOADING_ARC_SEGMENTS;
            let (next_centre, _, _) = loading_tick_geometry(Some(&morph), false, next_index);
            assert!(
                width >= centre.distance(next_centre),
                "tick {index}: width {width} < segment distance {}",
                centre.distance(next_centre)
            );
        }
    }

    /// Under Reduced Motion the geometry is exactly the plain circle:
    /// tangent equals the tick angle and width is the fixed tick width.
    #[test]
    fn loading_tick_geometry_reduces_to_circle_under_reduced_motion() {
        let morph = morph_to(MorphShapeId::Clover4Leaf, 1.0);
        let center = LOADING_ORB_SIZE_DP * 0.5;
        for index in 0..LOADING_ARC_SEGMENTS {
            let (centre, tangent, width) = loading_tick_geometry(Some(&morph), true, index);
            let angle = usize_to_f32(index) / usize_to_f32(LOADING_ARC_SEGMENTS) * TAU;
            let deviation = (tangent - angle).abs();
            let deviation = deviation.min(TAU - deviation);
            assert!(
                deviation < 1e-3,
                "tick {index}: tangent {tangent} != angle {angle}"
            );
            assert!(
                (width - LOADING_ARC_TICK_WIDTH_DP).abs() < 1e-4,
                "tick {index}: width {width} != {LOADING_ARC_TICK_WIDTH_DP}"
            );
            let radius = (centre - Vec2::splat(center)).length();
            assert!(
                (radius - LOADING_ORB_CENTRELINE_RADIUS_DP).abs() < 1e-3,
                "tick {index}: radius {radius}"
            );
        }
    }

    /// The shader scallop and the Rust radius factor both use six lobes.
    #[test]
    fn cookie_radius_factor_has_six_lobes() {
        let at = |angle: f32| loading_shape_radius_factor(MorphShapeId::Cookie6Sided, angle);
        // cos(6θ) peaks at θ = 0, 60°, 120° ... and troughs halfway between.
        assert!(at(0.0) > at(std::f32::consts::FRAC_PI_6));
        assert!((at(0.0) - at(TAU / 6.0)).abs() < 1e-5);
        assert!((at(0.0) - at(TAU / 3.0)).abs() < 1e-5);
    }
}
