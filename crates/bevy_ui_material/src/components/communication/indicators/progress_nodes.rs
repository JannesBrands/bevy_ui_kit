//! Status indicators: badges, progress, and loading.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::math::Vec2;
use bevy::ui::{Node, Val};

use crate::effects::circular_arc::{Md3ArcCapMode, Md3CircularArcPaint};
use crate::foundations::color::SemanticToken;

use super::progress_state::Md3ProgressState;

/// Marker for the primary fill child of a linear progress track.
///
/// `sync_progress_fill_nodes_system` reads the owning `Md3ProgressState`
/// through [`bevy::ecs::hierarchy::ChildOf`] and writes the fill width,
/// so the painted node follows the animated state without a gallery-side bridge.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3ProgressFillNode {
    /// Zero-based bar index; indeterminate tracks spawn two staggered bars.
    pub bar: u8,
}

/// Marker for a circular progress ring spawned by `Md3ProgressIndicator`.
///
/// Every ring paints its arc as one continuous [`Md3CircularArcPaint`]
/// layer: the determinate painter follows the value, the indeterminate
/// painter animates the moving head/tail span. A single shader quad per
/// layer means no segment joints, no beaded edges and no double-blended
/// overlaps, matching Flutter's one `drawArc` stroke
/// (`progress_indicator.dart`, `_CircularProgressIndicatorPainter`).
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3ProgressRingNode;

/// Marker for the primary arc layer of a circular progress ring.
///
/// The layer node carries one [`Md3CircularArcPaint`] for the value arc;
/// both painters rewrite it (diff-gated) from the owning
/// `Md3ProgressState`.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3ProgressArcLayer;

/// Marker for the inactive-track layer of a circular progress ring.
///
/// Determinate post-2023 rings (and determinate rings with an explicit
/// track colour) spawn this below the primary arc layer: it paints the
/// `secondaryContainer` track Flutter draws behind the value arc
/// (`circularTrackColor`, `progress_indicator.dart:1590,724-751`), staying
/// hidden inside the value arc and across the track gap.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3ProgressTrackLayer;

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

/// Builds the paint of one circular arc layer from the owning state.
///
/// Angles here are clockwise from the top of the ring, matching Flutter's
/// `arcStart` offset from `-π / 2` (`progress_indicator.dart:708`); the
/// shader's angles run clockwise from `+x`, hence the `-π / 2` shift. The
/// layer node box must cover the outer stroke radius plus the widest cap
/// reach (a square-cap corner sits at most `radius + stroke` from the
/// centre), so `node_size_dp` is `2 * (radius + stroke)`.
pub(crate) fn progress_arc_paint(
    state: &Md3ProgressState,
    start_from_top: f32,
    sweep: f32,
    cap_mode: Md3ArcCapMode,
    token: SemanticToken,
    color_override: Option<Color>,
) -> Md3CircularArcPaint {
    let radius = state.effective_centreline_radius_dp();
    let stroke = state.effective_stroke_width_dp();
    Md3CircularArcPaint {
        start_radians: start_from_top - FRAC_PI_2,
        sweep_radians: sweep.clamp(0.0, TAU),
        arrowhead_radius_dp: 0.0,
        alpha: 1.0,
        radius_dp: radius,
        stroke_dp: stroke,
        node_size_dp: (radius + stroke) * 2.0,
        background_token: None,
        cap_mode,
        token,
        color_override,
    }
}

/// Centres one arc layer node on the ring centre at the paint's node size,
/// changing only the fields that differ so a settled ring stays untouched.
pub(crate) fn sync_progress_arc_layer_node(
    node: &mut Node,
    centre: Vec2,
    paint: &Md3CircularArcPaint,
) {
    let size = Val::Px(paint.node_size_dp);
    if node.width != size {
        node.width = size;
    }
    if node.height != size {
        node.height = size;
    }
    let left = Val::Px(paint.node_size_dp.mul_add(-0.5, centre.x));
    if node.left != left {
        node.left = left;
    }
    let top = Val::Px(paint.node_size_dp.mul_add(-0.5, centre.y));
    if node.top != top {
        node.top = top;
    }
}

/// Flutter's `Curves.fastOutSlowIn` (`Cubic(0.4, 0.0, 0.2, 1.0)`).
///
/// The circular indeterminate head and tail sweeps use this curve inside their
/// `Interval` halves (`progress_indicator.dart:1060-1065`). Re-export of
/// the canonical foundation implementation, whose non-finite-to-`0.0` and
/// finite-clamping edge behaviour matches the
/// `EasingCurve::FastOutSlowIn` delegation it replaces.
pub(crate) use bevy_ui_foundation::scroll::fast_out_slow_in;
