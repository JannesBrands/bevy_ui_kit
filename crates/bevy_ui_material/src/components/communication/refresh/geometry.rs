//! Refresh indicator constants and arrowhead/arc geometry.

use std::f32::consts::TAU;

use super::super::indicators::{
    CIRCULAR_INDETERMINATE_DURATION_SECS, CIRCULAR_INDETERMINATE_ROTATION_SECS,
};
use crate::usize_to_f32;

/// Default distance from the leading edge at which the armed indicator rests.
///
/// Flutter defaults `RefreshIndicator.displacement` to `40.0`.
pub const REFRESH_DISPLACEMENT_DP: f32 = 40.0;

/// Fraction of the scrollable extent a full pull covers.
///
/// Flutter's `_kDragContainerExtentPercentage`.
pub const REFRESH_DRAG_CONTAINER_EXTENT_FRACTION: f32 = 0.25;

/// Largest painted travel as a multiple of the displacement.
///
/// Flutter's `_kDragSizeFactorLimit`.
pub const REFRESH_DRAG_SIZE_FACTOR_LIMIT: f32 = 1.5;

/// Diameter of the refresh surface in device-independent pixels.
///
/// `RefreshProgressIndicator` uses a `41 dp` indicator plus a `4 dp` margin;
/// the crate rounds that to a `40 dp` surface.
pub const REFRESH_INDICATOR_SIZE_DP: f32 = 40.0;

/// Stroke width of the refresh ring in device-independent pixels.
///
/// `RefreshProgressIndicator.defaultStrokeWidth` is `2.5`.
pub const REFRESH_RING_STROKE_DP: f32 = 2.5;

/// Tangential width of one refresh arc tick in device-independent pixels
/// (mirrors the circular progress tick recipe at this stroke width).
pub(super) const REFRESH_ARC_TICK_WIDTH_DP: f32 = 4.0;

/// Returns the `(start, sweep)` of the painted refresh arc, clockwise from
/// the top like the circular progress ticks.
///
/// The arc sweeps `270°` with its `90°` gap centred just past the bottom:
/// the leading (arrowhead) end sits at screen `59°` (`90° - 31°`, the former
/// border-ring leading end), i.e. `149°` clockwise from the top, so the tail
/// starts at `239°`. Tick visibility reproduces that window exactly; the
/// former border ring's rounded corners bled into the open quarter and
/// nearly closed the gap.
pub(super) fn refresh_ring_arc_window() -> (f32, f32) {
    (TAU * (239.0 / 360.0), TAU * (270.0 / 360.0))
}

/// Legacy side length of the refresh arrowhead *square* in device-independent
/// pixels.
///
/// The crate no longer paints this shape: a square node rotated 45° reads as
/// a square blob, not the filled triangle Flutter's
/// `_RefreshProgressIndicatorPainter.paintArrowhead` draws (see
/// [`REFRESH_ARROWHEAD_BASE_DP`]). Kept at `7.0` for source compatibility;
/// the gallery's hand-spawned static preview
/// (`examples/gallery/communication.rs`) still references it and must migrate
/// to the triangle bars of [`refresh_arrowhead_bars`].
pub const REFRESH_ARROWHEAD_SIZE_DP: f32 = 7.0;

/// Radial base width of the refresh arrowhead triangle in device-independent
/// pixels: `2 * arrowheadRadius` with
/// `arrowheadRadius = 2 * strokeWidth * arrowheadScale`.
///
/// (`progress_indicator.dart:1263`, `10 dp` at the `2.5 dp` default stroke
/// and full `arrowheadScale`).
pub const REFRESH_ARROWHEAD_BASE_DP: f32 = 4.0 * REFRESH_RING_STROKE_DP;

/// Tangential height of the refresh arrowhead triangle in device-independent
/// pixels.
///
/// The apex is displaced one `arrowheadRadius` (`5 dp` at the defaults)
/// tangentially past the arc end (`progress_indicator.dart:1261-1262`).
pub const REFRESH_ARROWHEAD_HEIGHT_DP: f32 = 2.0 * REFRESH_RING_STROKE_DP;

/// Number of filled bars composing the painted arrowhead triangle.
///
/// `bevy_ui` has no triangle path, so the filled triangle is stacked from
/// bars parallel to its radial base, each `BASE / bars` thick tangentially
/// and narrowing toward the apex (see [`refresh_arrowhead_bars`]).
pub const REFRESH_ARROWHEAD_BARS: usize = 5;

/// Returns Flutter's arrowhead growth factor for a determinate `value`:
/// `Interval(0.1, 0.33)` (`progress_indicator.dart:1357,1428-1430`), linear.
///
/// The arrowhead is invisible below `0.1`, fully grown from `0.33` on.
#[must_use]
pub fn refresh_arrowhead_scale(value: f32) -> f32 {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((clamped - 0.1) / (0.33 - 0.1)).clamp(0.0, 1.0)
}

/// Returns the `(tangential_offset_dp, radial_length_dp)` of each filled bar
/// of the refresh arrowhead, base slice first.
///
/// Bar `i` covers the tangential slice `[i, i + 1)` dp past the arc end for
/// the default `5 dp` height; lengths follow the triangle cross-section
/// `BASE * (1 - (i + 0.5) / bars)` (`9, 7, 5, 3, 1` dp at full scale).
/// Scaling for a partial [`refresh_arrowhead_scale`] is applied by the
/// painted container's transform, not here.
#[must_use]
pub fn refresh_arrowhead_bars() -> [(f32, f32); REFRESH_ARROWHEAD_BARS] {
    let mut bars = [(0.0, 0.0); REFRESH_ARROWHEAD_BARS];
    let thickness = REFRESH_ARROWHEAD_HEIGHT_DP / usize_to_f32(REFRESH_ARROWHEAD_BARS);
    for (index, bar) in bars.iter_mut().enumerate() {
        let centre = usize_to_f32(index) + 0.5;
        *bar = (
            usize_to_f32(index) * thickness,
            REFRESH_ARROWHEAD_BASE_DP * (1.0 - centre / usize_to_f32(REFRESH_ARROWHEAD_BARS)),
        );
    }
    bars
}

/// Returns the refresh arrowhead triangle's `(inner, outer, apex)` points in
/// ring-local coordinates, mirroring
/// `_RefreshProgressIndicatorPainter.paintArrowhead`
/// (`progress_indicator.dart:1252-1278`).
///
/// `end_angle` is the arc end in screen coordinates (from `+x`, `y` down);
/// `u = (cos, sin)` is its radial unit and `(-sin, cos)` the clockwise
/// tangent. The base corners sit one `arrowheadRadius * scale` either side
/// of the centreline point at `ring_dp / 2 - stroke / 2`; the apex is one
/// `arrowheadRadius * scale` tangentially past it. There is no rear vertex:
/// the painted shape is a triangle, unlike the former rotated square node.
#[must_use]
pub fn refresh_arrowhead_points(ring_dp: f32, end_angle: f32, scale: f32) -> [(f32, f32); 3] {
    let scale = if scale.is_finite() {
        scale.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let radius = ring_dp * 0.5;
    let centreline = REFRESH_RING_STROKE_DP.mul_add(-0.5, radius);
    let arrowhead_radius = REFRESH_ARROWHEAD_HEIGHT_DP * scale;
    let (sin, cos) = end_angle.sin_cos();
    let inner = (
        f32::mul_add(cos, centreline - arrowhead_radius, radius),
        f32::mul_add(sin, centreline - arrowhead_radius, radius),
    );
    let outer = (
        f32::mul_add(cos, centreline + arrowhead_radius, radius),
        f32::mul_add(sin, centreline + arrowhead_radius, radius),
    );
    let apex = (
        f32::mul_add(
            sin,
            -arrowhead_radius,
            f32::mul_add(cos, centreline, radius),
        ),
        f32::mul_add(cos, arrowhead_radius, f32::mul_add(sin, centreline, radius)),
    );
    [(inner.0, inner.1), (outer.0, outer.1), (apex.0, apex.1)]
}

/// Duration of the circular arc sweep cycle the refresh ring reuses, in
/// seconds (`1333 ms`, `_kIndeterminateCircularDuration`).
pub const REFRESH_CIRCULAR_SWEEP_DURATION_SECS: f32 = CIRCULAR_INDETERMINATE_DURATION_SECS;

/// Duration of one full revolution of the refreshing ring, in seconds
/// (`2222 ms`, `_kIndeterminateCircularDuration / _rotationCount`).
pub const REFRESH_CIRCULAR_ROTATION_SECS: f32 = CIRCULAR_INDETERMINATE_ROTATION_SECS;

/// Angular speed of the refreshing ring in radians per second.
///
/// Flutter's `RefreshProgressIndicator` in the `refresh`/`done` statuses is an
/// indeterminate `CircularProgressIndicator`, so the ring completes one
/// revolution per [`REFRESH_CIRCULAR_ROTATION_SECS`] while its arc sweep
/// repeats every [`REFRESH_CIRCULAR_SWEEP_DURATION_SECS`]; the state tracks
/// both phases alongside [`Md3RefreshIndicatorState::spin_radians`](super::state::Md3RefreshIndicatorState::spin_radians).
pub const REFRESH_SPIN_SPEED_RAD_PER_SEC: f32 = TAU / REFRESH_CIRCULAR_ROTATION_SECS;

/// Duration of the snap animation from the armed drag position to the resting
/// displacement, in seconds (`_kIndicatorSnapDuration = 150 ms`).
pub const REFRESH_SNAP_DURATION_SECS: f32 = 0.15;

/// Duration of the scale/fade-out after the refresh completes, in seconds
/// (`_kIndicatorScaleDuration = 200 ms`, the `done` status).
pub const REFRESH_DONE_DURATION_SECS: f32 = 0.2;

/// Duration of the position fade-out after a pull is cancelled, in seconds
/// (`_kIndicatorScaleDuration = 200 ms`, the `canceled` status).
pub const REFRESH_CANCEL_DURATION_SECS: f32 = 0.2;

/// Duration of the settle-back animation after a cancelled or finished pull.
///
/// Kept for compatibility: this is the `200 ms` done/cancel duration above.
pub const REFRESH_SETTLE_DURATION_SECS: f32 = REFRESH_DONE_DURATION_SECS;

/// Resting value of Flutter's `_positionController` once armed+snapped.
///
/// The snap animates the controller to `1.0 / _kDragSizeFactorLimit` so the
/// painted position factor (`value × 1.5`) rests at exactly `1.0`, i.e. at
/// `displacement`.
pub const REFRESH_REST_POSITION_VALUE: f32 = 1.0 / REFRESH_DRAG_SIZE_FACTOR_LIMIT;
