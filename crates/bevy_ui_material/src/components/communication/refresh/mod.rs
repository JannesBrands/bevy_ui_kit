//! Material Design 3 pull-to-refresh indicator.
//!
//! [`Md3RefreshIndicatorState`] models the drag/arm/refresh state machine of
//! Flutter's `RefreshIndicator` (`material/refresh_indicator.dart`):
//!
//! * a pull is normalized against `25 %` of the scrollable extent,
//! * the position controller drives a clip box of `(displacement + 49) * f`
//!   (`f = pos * 1.5`) starting at the edge offset; the 41 dp circle hangs
//!   at its bottom edge and is clipped above the edge,
//! * releasing past the threshold snaps to the displacement over `150 ms`,
//! * refreshing continues the indeterminate arc cycle seeded by the pull
//!   (`p = 0.5`, `r = 0.29995` at the snap end, so there is no jump), with
//!   the additional rotation of the last value and no arrowhead,
//! * `done` scales the circle from 1 to 0 over `200 ms` without fading,
//! * `cancelled` retreats the position to 0 over `200 ms`.
//!
//! Only the arc and arrowhead fade (`alpha = min(pos * 1.5, 1)`); the
//! circle and its shadow stay opaque. [`Md3RefreshIndicator::spawn`]
//! returns the surface entity carrying the state, inside a clip-box parent.

mod geometry;
mod spawn;
mod state;
mod systems;

pub use geometry::{
    REFRESH_ARC_BOX_DP, REFRESH_ARC_NODE_DP, REFRESH_ARC_RADIUS_DP, REFRESH_ARROWHEAD_BASE_DP,
    REFRESH_ARROWHEAD_HEIGHT_DP, REFRESH_ARROWHEAD_RADIUS_DP, REFRESH_CANCEL_DURATION_SECS,
    REFRESH_CIRCULAR_ROTATION_SECS, REFRESH_CIRCULAR_SWEEP_DURATION_SECS, REFRESH_DISPLACEMENT_DP,
    REFRESH_DONE_DURATION_SECS, REFRESH_DRAG_CONTAINER_EXTENT_FRACTION,
    REFRESH_DRAG_SIZE_FACTOR_LIMIT, REFRESH_ELEVATION_DP, REFRESH_INDICATOR_MARGIN_DP,
    REFRESH_INDICATOR_SIZE_DP, REFRESH_REST_POSITION_VALUE, REFRESH_RING_STROKE_DP,
    REFRESH_SETTLE_DURATION_SECS, REFRESH_SNAP_DURATION_SECS, REFRESH_SPIN_SPEED_RAD_PER_SEC,
    refresh_additional_rotation, refresh_arc_window, refresh_arrowhead_scale,
    refresh_circle_top_dp, refresh_clip_height_dp, refresh_determinate_value, refresh_interval,
};
pub use spawn::{
    Md3RefreshClipNode, Md3RefreshIndicator, Md3RefreshIndicatorNode, Md3RefreshRingNode,
};
pub use state::{
    Md3RefreshIndicatorState, Md3RefreshPhase, Md3RefreshRequested, Md3RefreshTriggerMode,
};
pub use systems::{
    advance_refresh_indicators_system, emit_refresh_requests_system,
    sync_refresh_indicator_nodes_system,
};
