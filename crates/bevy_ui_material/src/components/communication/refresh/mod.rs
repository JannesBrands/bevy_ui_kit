//! Material Design 3 pull-to-refresh indicator.
//!
//! [`Md3RefreshIndicatorState`] models the drag/arm/refresh state machine of
//! Flutter's `RefreshIndicator` (`material/refresh_indicator.dart`):
//!
//! * a pull is normalized against `25 %` of the scrollable extent
//!   (`_kDragContainerExtentPercentage`),
//! * the painted indicator travels up to `1.5 ×` its displacement
//!   (`_kDragSizeFactorLimit`),
//! * releasing past the threshold arms the refresh exactly once, then the
//!   indicator snaps back to its displacement over `150 ms`
//!   (`_kIndicatorSnapDuration`, the `snap` status),
//! * the refreshing indicator spins on the circular indeterminate cycle while
//!   the refresh future is pending, and settles scale+fade over `200 ms`
//!   (`_kIndicatorScaleDuration`, the `done`/`canceled` statuses) after
//!   [`Md3RefreshIndicatorState::finish_refresh`] or
//!   [`Md3RefreshIndicatorState::cancel_pull`], keeping its ring angle.
//!
//! [`Md3RefreshIndicator::spawn`] paints the `40 dp` elevated surface with the
//! `2.5 dp` primary ring used by `RefreshProgressIndicator`.

mod geometry;
mod spawn;
mod state;
mod systems;

pub use geometry::{
    REFRESH_ARROWHEAD_BARS, REFRESH_ARROWHEAD_BASE_DP, REFRESH_ARROWHEAD_HEIGHT_DP,
    REFRESH_ARROWHEAD_SIZE_DP, REFRESH_CANCEL_DURATION_SECS, REFRESH_CIRCULAR_ROTATION_SECS,
    REFRESH_CIRCULAR_SWEEP_DURATION_SECS, REFRESH_DISPLACEMENT_DP, REFRESH_DONE_DURATION_SECS,
    REFRESH_DRAG_CONTAINER_EXTENT_FRACTION, REFRESH_DRAG_SIZE_FACTOR_LIMIT,
    REFRESH_INDICATOR_SIZE_DP, REFRESH_REST_POSITION_VALUE, REFRESH_RING_STROKE_DP,
    REFRESH_SETTLE_DURATION_SECS, REFRESH_SNAP_DURATION_SECS, REFRESH_SPIN_SPEED_RAD_PER_SEC,
    refresh_arrowhead_bars, refresh_arrowhead_points, refresh_arrowhead_scale,
};
pub use spawn::{
    Md3RefreshArcTick, Md3RefreshArrowNode, Md3RefreshIndicator, Md3RefreshIndicatorNode,
    Md3RefreshRingNode,
};
pub use state::{
    Md3RefreshIndicatorState, Md3RefreshPhase, Md3RefreshRequested, Md3RefreshTriggerMode,
};
pub use systems::{
    advance_refresh_indicators_system, emit_refresh_requests_system,
    sync_refresh_indicator_nodes_system,
};
