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
/// position from the top, so `ceil(value * CIRCULAR_PROGRESS_SEGMENTS)` ticks
/// approximate the Flutter `sweepAngle = value * 2π`
/// (`progress_indicator.dart`, `_CircularProgressIndicatorPainter`).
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

/// Number of ticks used to paint a determinate circular arc.
///
/// 48 steps give a 2.1° angular resolution, which renders a smooth ring at the
/// 36 dp default size while staying cheap enough for headless scenes.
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

/// Tangential width of one arc tick in device-independent pixels.
///
/// The 48 ticks sit `2.1 px` apart at the `36 dp` ring radius. A `5 dp` tick is
/// wider than that pitch, so neighbouring ticks overlap into the continuous
/// stroke Flutter's `_CircularProgressIndicatorPainter` draws instead of
/// reading as isolated dots.
pub(super) const ARC_TICK_WIDTH_DP: f32 = 5.0;

/// Returns `true` when tick `index` belongs to a determinate `value` arc.
pub(crate) fn circular_arc_tick_visible(index: usize, value: Option<f32>) -> bool {
    value.is_some_and(|value| {
        let visible =
            f32_to_usize((value.clamp(0.0, 1.0) * usize_to_f32(CIRCULAR_PROGRESS_SEGMENTS)).ceil());
        index < visible
    })
}

/// Returns `true` when tick `index` falls inside an arbitrary arc.
///
/// The indeterminate circular animation has a moving start and sweep instead of
/// the fixed `0..value` determinate span. `start` and `sweep` are measured in
/// radians clockwise from the top of the ring, which matches the tick layout in
/// `spawn_circular_arc_ticks`.
///
/// When the sweep collapses below one tick step, the tick nearest the arc
/// start stays visible: Flutter's default square stroke cap paints a short
/// arc as a small square dot at its start
/// (`progress_indicator.dart:754-757`), so the ring must never vanish
/// outright while the head and tail meet.
pub(crate) fn circular_arc_tick_visible_arc(index: usize, start: f32, sweep: f32) -> bool {
    let step = TAU / usize_to_f32(CIRCULAR_PROGRESS_SEGMENTS);
    let tick = (usize_to_f32(index) + 0.5) * step;
    let relative = (tick - start).rem_euclid(TAU);
    relative <= sweep
        || (sweep < step && (relative <= step * 0.5 || relative >= step.mul_add(-0.5, TAU)))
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

/// Geometry of one painted arc tick, shared by the progress ring, the
/// loading orb, and the refresh ring spawns.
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

/// Geometry of tick `index` on a uniform circular arc.
pub(crate) fn uniform_arc_tick_geometry(
    index: usize,
    segments: usize,
    size_dp: f32,
    stroke_dp: f32,
    width_dp: f32,
) -> ArcTickGeometry {
    arc_tick_geometry_at_centre(
        index,
        segments,
        Vec2::splat(size_dp / 2.0),
        (size_dp - stroke_dp) / 2.0,
        stroke_dp,
        width_dp,
    )
}

/// Geometry of tick `index` on an arc with an explicit centre point and
/// centreline radius.
///
/// This is the `strokeAlign`-aware form of
/// [`uniform_arc_tick_geometry`]: progress rings place the tick centre at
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
    let angle = usize_to_f32(index) / usize_to_f32(segments.max(1)) * TAU;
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

/// Spawns one arc tick node with the shared recipe.
///
/// Every circular indicator (progress ring, loading orb, refresh ring)
/// paints its arc as tangent-rotated tick children of a container; this
/// helper owns that node recipe (absolute position centred on the tick
/// centre, pill radius, rotation, pick-ignore) while each caller supplies
/// its geometry, colour, optional theme binding, and its marker component
/// through `mark`.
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
            border_radius: BorderRadius::all(Val::Px(geometry.width_dp * 0.5)),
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
