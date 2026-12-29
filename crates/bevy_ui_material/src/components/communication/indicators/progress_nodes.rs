//! Status indicators: badges, progress, and loading.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use crate::{f32_to_usize, usize_to_f32};
use std::f32::consts::TAU;

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Commands, EntityCommands};
use bevy::math::{Rot2, Vec2};
use bevy::picking::Pickable;
use bevy::prelude::Visibility;
use bevy::ui::{BackgroundColor, BorderRadius, Node, PositionType, UiTransform, Val};

use crate::foundations::color::SemanticToken;
use crate::foundations::theme::ThemeBackgroundColor;

/// Marker for the primary fill child of a linear progress track.
///
/// `sync_progress_fill_nodes_system` reads the owning `Md3ProgressState`
/// through [`ChildOf`] and writes the fill width,
/// so the painted node follows the animated state without a gallery-side bridge.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3ProgressFillNode {
    /// Zero-based bar index; indeterminate tracks spawn two staggered bars.
    pub bar: u8,
}

/// Marker for a circular progress ring spawned by `Md3ProgressIndicator`.
///
/// Every ring paints its arc with [`Md3ProgressArcTick`] children. Determinate
/// rings switch on the ticks below their value; indeterminate rings animate a
/// moving head/tail span with the lazily registered
/// `animate_indeterminate_rings_system`.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3ProgressRingNode;

/// One painted step of a determinate circular progress arc.
///
/// The tick nodes are invisible while indeterminate and switched on
/// individually by `sync_progress_ring_nodes_system`. `index` is the clockwise
/// cell from the top; boundary ticks are trimmed to the exact painted
/// interval by the painters (`arc_tick_geometry_for_interval`), so the
/// sweep follows Flutter's `sweepAngle = value * 2π`
/// (`progress_indicator.dart`, `_CircularProgressIndicatorPainter`) at the
/// exact angles instead of snapping to whole ticks.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3ProgressArcTick {
    /// Zero-based clockwise position around the ring.
    pub index: usize,
}

/// Marker for one dot of a sampled sine wavy linear track.
///
/// A regular dot keeps its horizontal position and only follows the vertical
/// wave `y = amplitude * sin(x / wavelength * τ + phase * τ)`. The head dot
/// ([`Self::is_head_dot`]) instead sits at the current fill value and follows
/// it horizontally.
///
/// A lazily registered frame system rewrites `Node::top` (and the head dot's
/// `Node::left`) from the owning `Md3ProgressState`, so the crest travels
/// along the track without respawning the dots.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Md3ProgressWaveDot {
    /// Horizontal position of the dot centre in device-independent pixels.
    pub x_dp: f32,
    /// Vertical centre line of the track in device-independent pixels.
    pub center_dp: f32,
    /// Diameter of the dot in device-independent pixels.
    pub dot_dp: f32,
    /// Wavelength of the sine in device-independent pixels.
    pub wavelength_dp: f32,
    /// Full track width in device-independent pixels.
    pub track_width_dp: f32,
    /// Whether this dot is the thicker head dot at the current value.
    pub is_head_dot: bool,
}

/// Marker for one dot of a wavy circular ring.
///
/// Regular dots sit at `index / CIRCULAR_WAVE_DOT_COUNT` of the ring; the stop
/// dot ([`Self::is_stop_dot`]) instead sits at the owning state's current
/// value.
///
/// The `PostUpdate` painter (`sync_circular_wave_dots_system`) rewrites each
/// dot's position from the shared wave radius
/// `base_radius + amplitude * sin(5θ + phase * τ)` and its active/inactive
/// paint from the owning `Md3ProgressState`.
///
/// The scallop therefore travels around the ring while indeterminate and
/// stands still (phase zero) when determinate or under Reduced Motion.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Md3ProgressCircularWaveDot {
    /// Zero-based dot position around the ring (`0..CIRCULAR_WAVE_DOT_COUNT`).
    pub index: usize,
    /// Diameter of the dot in device-independent pixels.
    pub dot_dp: f32,
    /// Whether this dot is the accessible stop dot at the current value.
    pub is_stop_dot: bool,
}

/// Number of ticks used to paint a circular arc.
///
/// 48 steps give a 7.5° angular resolution. Each tick is a square segment
/// centred on its cell and trimmed to the painted interval (see
/// [`arc_tick_geometry_for_interval`]), so the arc start, arc end and stroke
/// caps land on the exact Flutter angles instead of snapping to whole ticks
/// or overshooting by a pill-shaped tick end.
pub(crate) const CIRCULAR_PROGRESS_SEGMENTS: usize = 48;

/// One painted step of the inactive circular track.
///
/// Determinate post-2023 rings (and determinate rings with an explicit
/// track colour) spawn these next to the primary arc ticks: they paint the
/// `secondaryContainer` track Flutter draws behind the value arc
/// (`circularTrackColor`, `progress_indicator.dart:1590,724-751`), staying
/// hidden inside the value arc and across the track gap.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3ProgressTrackTick {
    /// Zero-based clockwise position around the ring.
    pub index: usize,
}

/// One painted segment of the inactive linear track.
///
/// Post-2023 linear indicators paint the track in segments that start after
/// the fill plus the ramped track gap (`progress_indicator.dart:266-348`)
/// instead of one full-width background: determinates own segment `0`
/// (`value..1`), indeterminates own the three segments flanking the two
/// staggered bars (`0`, `1`, `2` in paint order).
///
/// The runtime fill painter rewrites the segment insets from the owning state
/// every frame.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3ProgressTrackSegmentNode {
    /// Zero-based segment index; determinates use `0` only.
    pub segment: u8,
}

/// Marker for the accessible stop dot spawned by `Md3ProgressIndicator`.
///
/// The dot is a child of the track (linear) or ring (circular) and carries the
/// public `Md3ProgressEndStop` component so callers can identify it.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3ProgressEndStopNode;

/// Overlap factor for [`arc_tick_width_dp`]: neighbouring square ticks
/// overlap by this factor so rasterisation cannot open a hairline seam
/// between coincident outer corners. The protrusion past the shared cell
/// boundary is ~0.06 dp at the default geometry and invisible.
const ARC_TICK_OVERLAP: f32 = 1.05;

/// Tangential width of one full-cell arc tick in device-independent pixels.
///
/// The width is derived from the centreline radius and stroke so the outer
/// corners of neighbouring ticks meet at their shared cell boundary:
/// `2 * (radius + stroke / 2) * tan(step / 2)`, times [`ARC_TICK_OVERLAP`].
/// At the 36 dp default ring (radius 18 dp, stroke 4 dp, 48 segments) that is
/// ≈2.75 dp — the chord pitch, not a fixed 5 dp pill. A fixed width either
/// beaded (pill ends bulging past every joint, and 2.5 dp lobes past the arc
/// start/end) at the default size or left isolated dots on larger rings.
pub(crate) fn arc_tick_width_dp(radius_dp: f32, stroke_dp: f32, segments: usize) -> f32 {
    let outer = stroke_dp.max(0.0).mul_add(0.5, radius_dp.max(0.0)) * 2.0;
    let half_step = std::f32::consts::PI / usize_to_f32(segments.max(1));
    outer * half_step.tan() * ARC_TICK_OVERLAP
}

/// Angular extension of a stroke cap past an arc endpoint, in radians.
///
/// Flutter's square cap (indeterminate 2023) extends the stroke by half the
/// stroke width along the path (`progress_indicator.dart:754-757`); the
/// post-2023 round cap extends by the same amount (a semicircle). The kit
/// paints both as a flat extension of the trimmed interval — the corner
/// difference is sub-pixel at the default size — so both share this value.
/// Determinate 2023 butt caps extend by `0`.
pub(crate) fn arc_cap_extension_radians(radius_dp: f32, stroke_dp: f32, extend: bool) -> f32 {
    if extend && radius_dp.is_finite() && radius_dp > 0.0 && stroke_dp.is_finite() {
        (stroke_dp.max(0.0) * 0.5) / radius_dp
    } else {
        0.0
    }
}

/// Returns `true` when tick `index` belongs to a determinate `value` arc.
pub(crate) fn circular_arc_tick_visible(index: usize, value: Option<f32>) -> bool {
    value.is_some_and(|value| {
        let visible =
            f32_to_usize((value.clamp(0.0, 1.0) * usize_to_f32(CIRCULAR_PROGRESS_SEGMENTS)).ceil());
        index < visible
    })
}

/// Returns `true` when tick `index`'s cell intersects an arbitrary arc.
///
/// The indeterminate circular animation has a moving start and sweep instead of
/// the fixed `0..value` determinate span. `start` and `sweep` are measured in
/// radians clockwise from the top of the ring, which matches the tick layout in
/// `spawn_circular_arc_ticks`. A tick is visible when its cell
/// `[index * step, (index + 1) * step]` overlaps `[start, start + sweep]`
/// (modulo one turn) with positive length.
///
/// This only seeds the spawn frame; the runtime painters trim each tick to
/// the exact interval through [`arc_tick_geometry_for_interval`], including
/// the square-cap extension that paints a collapsed sweep as a small square
/// dot at its start (`progress_indicator.dart:754-757`), so the ring never
/// vanishes outright while the head and tail meet.
pub(crate) fn circular_arc_tick_visible_arc(index: usize, start: f32, sweep: f32) -> bool {
    let step = TAU / usize_to_f32(CIRCULAR_PROGRESS_SEGMENTS);
    let cell_start = usize_to_f32(index) * step;
    let cell_end = cell_start + step;
    let arc_start = start.rem_euclid(TAU);
    let arc_end = arc_start + sweep;
    // Unwrapped overlap, plus the wrap-around copy shifted by one turn.
    let overlaps = |a: f32, b: f32| cell_start < b && a < cell_end && b - a > 0.0;
    overlaps(arc_start, arc_end) || overlaps(arc_start - TAU, arc_end - TAU)
}

/// Returns the static `(start, sweep)` an indeterminate ring paints under
/// Reduced Motion instead of the moving Flutter arc.
///
/// The pair reproduces the frozen reference frame the Flutter gallery paints
/// for the same state: a determinate `298 / 360` sweep
/// (`_kBorderRingSweep`, `communication.dart:13`) rotated by
/// `-2π * 59 / 360` (`_kFlatRingGapRotation`, `communication.dart:20`, applied
/// at `communication.dart:415-425`).
///
/// Clockwise from the top that is a start of `301°` and a sweep of `298°`,
/// leaving the `62°` gap centred on the left edge of the ring.
pub(crate) fn circular_reduced_motion_arc() -> (f32, f32) {
    (TAU * (301.0 / 360.0), TAU * (298.0 / 360.0))
}

/// Geometry of one painted arc tick, shared by the progress ring and the
/// loading orb spawns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ArcTickGeometry {
    /// Tick centre in container coordinates.
    pub centre: Vec2,
    /// Tangent rotation of the tick in radians.
    pub angle_radians: f32,
    /// Tangential tick width in density-independent pixels.
    pub width_dp: f32,
    /// Radial tick height (the stroke width) in density-independent pixels.
    pub stroke_dp: f32,
}

/// Geometry of the full cell of tick `index` on an arc with an explicit
/// centre point and centreline radius.
///
/// The tick centre sits at the cell middle, `(index + 0.5) * step`, so a
/// full cell spans exactly `[index * step, (index + 1) * step]` clockwise
/// from the top: the first tick starts at the top (no paint before the arc
/// start, matching Flutter's butt cap) instead of straddling it.
///
/// Progress rings place the tick centre at
/// `circularTrackPadding + size / 2` (Flutter wraps the ring box in that
/// padding, `progress_indicator.dart:1183-1185`) and paint at the
/// alignment-shifted centreline radius (see
/// `Md3ProgressState::effective_centreline_radius_dp`).
pub(crate) fn arc_tick_geometry_at_centre(
    index: usize,
    segments: usize,
    centre_offset: Vec2,
    radius_dp: f32,
    stroke_dp: f32,
    width_dp: f32,
) -> ArcTickGeometry {
    let step = TAU / usize_to_f32(segments.max(1));
    let angle = (usize_to_f32(index) + 0.5) * step;
    let (sin, cos) = angle.sin_cos();
    ArcTickGeometry {
        centre: Vec2::new(
            radius_dp.mul_add(sin, centre_offset.x),
            radius_dp.mul_add(-cos, centre_offset.y),
        ),
        angle_radians: angle,
        width_dp,
        stroke_dp,
    }
}

/// Geometry of tick `index` trimmed to its intersection with the painted
/// interval `[interval_start, interval_end]` (unwrapped radians clockwise
/// from the top), or `None` when the tick's cell misses the interval.
///
/// Interior ticks keep their full cell; the ticks straddling the arc start
/// and end shrink to the exact painted sub-span, centred on its middle
/// angle with the tangential width [`arc_tick_width_dp`] derives for that
/// span. The result is one continuous stroke with flat radial caps at the
/// interval ends — Flutter's butt cap for a determinate 2023 arc, or the
/// square-cap extension when the caller extends the interval by
/// [`arc_cap_extension_radians`] — instead of 48 pill segments whose lobes
/// overshoot every joint and both caps (measured: ink to −8° before the top
/// and 3° past the 216° end of a 0.6 determinate ring at the 36 dp default).
pub(crate) fn arc_tick_geometry_for_interval(
    index: usize,
    segments: usize,
    interval_start: f32,
    interval_end: f32,
    centre_offset: Vec2,
    radius_dp: f32,
    stroke_dp: f32,
) -> Option<ArcTickGeometry> {
    if !(radius_dp.is_finite() && radius_dp > 0.0) || interval_end <= interval_start {
        return None;
    }
    let segments = segments.max(1);
    let step = TAU / usize_to_f32(segments);
    let cell_start = usize_to_f32(index) * step;
    let cell_end = cell_start + step;
    // The interval may sit before 0 or past one turn (cap extensions, the
    // indeterminate wrap); try the cell shifted by a full turn each way.
    let mut painted = None;
    for shift in [-TAU, 0.0, TAU] {
        let start = (cell_start + shift).max(interval_start);
        let end = (cell_end + shift).min(interval_end);
        if end - start > f32::EPSILON {
            painted = Some((start, end));
            break;
        }
    }
    let (start, end) = painted?;
    let mid = f32::midpoint(start, end);
    let (sin, cos) = mid.sin_cos();
    let outer = stroke_dp.max(0.0).mul_add(0.5, radius_dp) * 2.0;
    Some(ArcTickGeometry {
        centre: Vec2::new(
            radius_dp.mul_add(sin, centre_offset.x),
            radius_dp.mul_add(-cos, centre_offset.y),
        ),
        angle_radians: mid,
        width_dp: outer * ((end - start) * 0.5).tan() * ARC_TICK_OVERLAP,
        stroke_dp,
    })
}

/// Writes one tick's geometry into its `Node`/`UiTransform`, changing only
/// the fields that differ so unchanged ticks stay untouched.
///
/// The node box is centred on the tick centre before rotation (the spawn
/// recipe in [`spawn_arc_tick`]), so `left`/`top` are the centre minus half
/// the tangential width / stroke.
pub(crate) fn apply_arc_tick_geometry(
    node: &mut Node,
    transform: &mut UiTransform,
    geometry: &ArcTickGeometry,
) {
    let left = Val::Px(geometry.width_dp.mul_add(-0.5, geometry.centre.x));
    if node.left != left {
        node.left = left;
    }
    let top = Val::Px(geometry.stroke_dp.mul_add(-0.5, geometry.centre.y));
    if node.top != top {
        node.top = top;
    }
    let width = Val::Px(geometry.width_dp);
    if node.width != width {
        node.width = width;
    }
    let height = Val::Px(geometry.stroke_dp);
    if node.height != height {
        node.height = height;
    }
    let rotation = Rot2::radians(geometry.angle_radians);
    if transform.rotation != rotation {
        transform.rotation = rotation;
    }
}

/// Spawns one arc tick node with the shared recipe.
///
/// Every circular indicator (progress ring, loading orb, refresh ring)
/// paints its arc as tangent-rotated tick children of a container; this
/// helper owns that node recipe (absolute position centred on the tick
/// centre, square corners so neighbouring segments merge into one stroke,
/// rotation, pick-ignore) while each caller supplies its geometry, colour,
/// optional theme binding, and its marker component through `mark`.
pub(crate) fn spawn_arc_tick<F>(
    commands: &mut Commands,
    parent: Entity,
    geometry: ArcTickGeometry,
    color: Color,
    token: Option<SemanticToken>,
    visible: bool,
    mark: F,
) -> Entity
where
    F: FnOnce(EntityCommands<'_>) -> EntityCommands<'_>,
{
    let mut tick = commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(geometry.width_dp.mul_add(-0.5, geometry.centre.x)),
            top: Val::Px(geometry.stroke_dp.mul_add(-0.5, geometry.centre.y)),
            width: Val::Px(geometry.width_dp),
            height: Val::Px(geometry.stroke_dp),
            // Square corners: a pill radius bulged past every joint and
            // both arc caps (the beaded edge); flat chords merge into the
            // continuous stroke Flutter's `drawArc` paints.
            border_radius: BorderRadius::all(Val::Px(0.0)),
            ..Node::default()
        },
        UiTransform::from_rotation(Rot2::radians(geometry.angle_radians)),
        BackgroundColor(color),
        if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        },
        Pickable::IGNORE,
        ChildOf(parent),
    ));
    if let Some(token) = token {
        tick.insert(ThemeBackgroundColor::new(token));
    }
    mark(tick).id()
}

/// Flutter's `Curves.fastOutSlowIn` (`Cubic(0.4, 0.0, 0.2, 1.0)`).
///
/// The circular indeterminate head and tail sweeps use this curve inside their
/// `Interval` halves (`progress_indicator.dart:1060-1065`). Re-export of
/// the canonical foundation implementation, whose non-finite-to-`0.0` and
/// finite-clamping edge behaviour matches the
/// `EasingCurve::FastOutSlowIn` delegation it replaces.
pub(crate) use bevy_ui_foundation::scroll::fast_out_slow_in;
