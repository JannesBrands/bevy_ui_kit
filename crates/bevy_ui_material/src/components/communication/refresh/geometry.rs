//! Refresh indicator constants and Flutter arc geometry.
//!
//! All formulas mirror `refresh_indicator.dart` and the refresh painter in
//! `progress_indicator.dart`: a clip box of `(displacement + 49) * f` holds
//! the 41 dp circle at its bottom edge, and the arc follows the indeterminate
//! head/tail phases seeded by the determinate pull value.

use bevy_ui_foundation::numeric::fraction_or;
use std::f32::consts::{PI, TAU};

use super::super::indicators::{
    CIRCULAR_INDETERMINATE_DURATION_SECS, CIRCULAR_INDETERMINATE_ROTATION_SECS,
};
use bevy_ui_foundation::scroll::fast_out_slow_in;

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
/// Flutter's `_RefreshProgressIndicatorState._indicatorSize` is `41.0`.
pub const REFRESH_INDICATOR_SIZE_DP: f32 = 41.0;

/// Margin around the refresh surface in device-independent pixels.
///
/// `RefreshProgressIndicator.indicatorMargin` defaults to `4.0` on all sides.
pub const REFRESH_INDICATOR_MARGIN_DP: f32 = 4.0;

/// Default elevation of the refresh surface in `dp`.
///
/// `RefreshProgressIndicator.elevation` defaults to `2.0`.
pub const REFRESH_ELEVATION_DP: f32 = 2.0;

/// Stroke width of the refresh ring in device-independent pixels.
///
/// `RefreshProgressIndicator.defaultStrokeWidth` is `2.5`.
pub const REFRESH_RING_STROKE_DP: f32 = 2.5;

/// Side of the arc box in device-independent pixels: the 41 dp circle minus
/// the `12 dp` padding on both sides.
pub const REFRESH_ARC_BOX_DP: f32 = REFRESH_INDICATOR_SIZE_DP - 24.0;

/// Side of the painted arc node in device-independent pixels.
///
/// Larger than the 17 dp Flutter paint box: the stroke extends `1.25 dp`
/// past the box edge and the arrowhead's outer corner sits `13.5 dp` from
/// the centre, so a 17 dp quad would clip both.
pub const REFRESH_ARC_NODE_DP: f32 = 28.0;

/// Centreline radius of the refresh arc in device-independent pixels.
///
/// The stroke is centred on the edge of the 17 dp arc box, so the radius is
/// half the box.
pub const REFRESH_ARC_RADIUS_DP: f32 = REFRESH_ARC_BOX_DP * 0.5;

/// Full-size arrowhead radius in device-independent pixels:
/// `2 * strokeWidth` (`progress_indicator.dart:1263`).
pub const REFRESH_ARROWHEAD_RADIUS_DP: f32 = 2.0 * REFRESH_RING_STROKE_DP;

/// Radial base width of the full-size arrowhead triangle in `dp`
/// (`2 * arrowheadRadius`).
pub const REFRESH_ARROWHEAD_BASE_DP: f32 = 2.0 * REFRESH_ARROWHEAD_RADIUS_DP;

/// Tangential height of the full-size arrowhead triangle in `dp` (one
/// arrowhead radius past the arc end).
pub const REFRESH_ARROWHEAD_HEIGHT_DP: f32 = REFRESH_ARROWHEAD_RADIUS_DP;

/// Height of the clip box in `dp` for position-controller value `pos`.
///
/// `(displacement + 49) * pos * 1.5`, where `49` is the 41 dp circle plus
/// its two `4 dp` margins. Flutter's `SizeTransition` sizes its padded
/// child (displacement padding plus the 49 dp indicator) by the factor.
#[must_use]
pub fn refresh_clip_height_dp(displacement_dp: f32, pos: f32) -> f32 {
    let outer = 2.0f32.mul_add(
        REFRESH_INDICATOR_MARGIN_DP,
        displacement_dp + REFRESH_INDICATOR_SIZE_DP,
    );
    outer * fraction_or(pos, 0.0) * REFRESH_DRAG_SIZE_FACTOR_LIMIT
}

/// Top of the painted circle in `dp`, measured from the host's leading edge.
///
/// The circle hangs at the bottom edge of the clip box with its margin, so
/// its top is `edge_offset + clip_height - (margin + size)`: at rest
/// (factor 1) that is `44 dp` at the defaults, armed (factor 1.5) `88.5 dp`.
#[must_use]
pub fn refresh_circle_top_dp(displacement_dp: f32, edge_offset_dp: f32, pos: f32) -> f32 {
    refresh_clip_height_dp(displacement_dp, pos) + edge_offset_dp
        - (REFRESH_INDICATOR_MARGIN_DP + REFRESH_INDICATOR_SIZE_DP)
}

/// Returns Flutter's arrowhead growth factor for a determinate `value`:
/// `Interval(0.1, 0.33)`, linear.
#[must_use]
pub fn refresh_arrowhead_scale(value: f32) -> f32 {
    let clamped = fraction_or(value, 0.0);
    ((clamped - 0.1) / (0.33 - 0.1)).clamp(0.0, 1.0)
}

/// The determinate arc value for position-controller value `pos`:
/// Flutter's `_threeQuarterTween` (`0.75 * pos`).
#[must_use]
pub fn refresh_determinate_value(pos: f32) -> f32 {
    fraction_or(pos, 0.0) * 0.75
}

/// Additional canvas rotation in radians for a determinate (or last) value:
/// `PI * TweenSequence(value)`, from `-0.1` to `-0.2` (weight `0.33`), then
/// `-0.2` to `1.35`.
#[must_use]
pub fn refresh_additional_rotation(value: f32) -> f32 {
    let value = fraction_or(value, 0.0);
    let turns = if value < 0.33 {
        -0.1 - 0.1 * value / 0.33
    } else {
        -0.2 + 1.55 * (value - 0.33) / 0.67
    };
    PI * turns
}

/// Returns `(start, sweep)` in radians for the indeterminate arc at sweep
/// phase `p` and revolution phase `r`, with the head lengthened by `1.05`.
///
/// `start` excludes the additional rotation; callers add
/// [`refresh_additional_rotation`]. Mirrors `_CircularProgressIndicatorPainter`
/// (`progress_indicator.dart:679-687`) with the refresh head factor.
#[must_use]
pub fn refresh_arc_window(p: f32, r: f32) -> (f32, f32) {
    let p = fraction_or(p, 0.0);
    let r = fraction_or(r, 0.0);
    let head = 1.05 * fast_out_slow_in(interval(p, 0.0, 0.5));
    let tail = fast_out_slow_in(interval(p, 0.5, 1.0));
    let start = (p * 0.5).mul_add(PI, r.mul_add(TAU, (tail * 1.5).mul_add(PI, -PI * 0.5)));
    let sweep = ((head - tail) * 1.5 * PI).max(0.001);
    (start, sweep)
}

/// `Interval(begin, end)` with no curve, clamped to `0..=1`.
#[must_use]
pub fn refresh_interval(value: f32, begin: f32, end: f32) -> f32 {
    interval(value, begin, end)
}

fn interval(value: f32, begin: f32, end: f32) -> f32 {
    let value = fraction_or(value, 0.0);
    ((value - begin) / (end - begin)).clamp(0.0, 1.0)
}

/// Duration of the circular arc sweep cycle the refresh ring reuses, in
/// seconds (`1333 ms`, `_kIndeterminateCircularDuration` per path).
pub const REFRESH_CIRCULAR_SWEEP_DURATION_SECS: f32 = CIRCULAR_INDETERMINATE_DURATION_SECS;

/// Duration of one full revolution of the refreshing ring, in seconds
/// (`2222 ms`, `_kIndeterminateCircularDuration / _rotationCount`).
pub const REFRESH_CIRCULAR_ROTATION_SECS: f32 = CIRCULAR_INDETERMINATE_ROTATION_SECS;

/// Angular speed of the refreshing ring in radians per second.
pub const REFRESH_SPIN_SPEED_RAD_PER_SEC: f32 = TAU / REFRESH_CIRCULAR_ROTATION_SECS;

/// Duration of the snap animation from the armed drag position to the resting
/// displacement, in seconds (`_kIndicatorSnapDuration = 150 ms`).
pub const REFRESH_SNAP_DURATION_SECS: f32 = 0.15;

/// Duration of the scale-out after the refresh completes, in seconds
/// (`_kIndicatorScaleDuration = 200 ms`, the `done` status). The circle
/// scales from 1 to 0 without fading.
pub const REFRESH_DONE_DURATION_SECS: f32 = 0.2;

/// Duration of the retreat after a pull is cancelled, in seconds
/// (`_kIndicatorScaleDuration = 200 ms`, the `canceled` status). The
/// position controller animates back to 0 over this time.
pub const REFRESH_CANCEL_DURATION_SECS: f32 = 0.2;

/// Duration of the settle-back animation after a cancelled or finished pull.
///
/// Kept for compatibility: this is the `200 ms` done/cancel duration above.
pub const REFRESH_SETTLE_DURATION_SECS: f32 = REFRESH_DONE_DURATION_SECS;

/// Resting value of Flutter's `_positionController` once armed+snapped.
///
/// The snap animates the controller to `1.0 / _kDragSizeFactorLimit` so the
/// painted position factor (`value × 1.5`) rests at exactly `1.0`.
pub const REFRESH_REST_POSITION_VALUE: f32 = 1.0 / REFRESH_DRAG_SIZE_FACTOR_LIMIT;
