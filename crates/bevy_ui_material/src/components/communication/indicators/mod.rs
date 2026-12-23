//! Material Design 3 status indicators: badges, progress, and loading.
//!
//! Every type in this module is backend-neutral. Builders produce plain state
//! components that an active `bevy_ui` backend can translate into layout nodes.
//!
//! Animation state is advanced by the systems in the parent module. The
//! wavy-dot and indeterminate-circular painters register their own frame
//! systems lazily the first time such an indicator is spawned, so the state
//! machines also run without a renderer.

mod badge;
mod constants;
pub(crate) mod loading;
pub(crate) mod loading_geometry;
pub(crate) mod progress;
pub(crate) mod progress_nodes;
pub(crate) mod progress_painters;
mod progress_state;
mod wave;

pub use badge::{
    Md3Badge, Md3BadgeAlignment, Md3BadgePhysicalCorner, Md3BadgeState, badge_count_label,
    badge_count_label_with_max, truncate_badge_label,
};
pub use constants::{
    CIRCULAR_INDETERMINATE_DURATION_SECS, CIRCULAR_INDETERMINATE_ROTATION_SECS,
    CIRCULAR_PROGRESS_SIZE_2024_DP, CIRCULAR_PROGRESS_SIZE_DP, CIRCULAR_PROGRESS_STROKE_DP,
    CIRCULAR_TRACK_PADDING_2024_DP, DEFAULT_BADGE_MAX_COUNT, DEFAULT_TRACK_GAP_DP,
    DEFAULT_TRACK_HEIGHT_DP, FOUR_COLOR_TOKENS, INDETERMINATE_DURATION_SECS, LARGE_BADGE_SIZE_DP,
    LINEAR_TRACK_RADIUS_2024_DP, LOADING_ORB_CENTRELINE_RADIUS_DP,
    LOADING_ORB_ROTATION_PERIOD_SECS, LOADING_ORB_ROTATION_SPEED_RAD_PER_SEC, LOADING_ORB_SIZE_DP,
    LOADING_ORB_STROKE_DP, LOADING_SHAPE_CYCLE, MAX_BADGE_LABEL_CHARS, MAX_TRACK_HEIGHT_DP,
    MIN_TRACK_HEIGHT_DP, SMALL_BADGE_DIAMETER_DP, TRACK_GAP_RAMP_THRESHOLD, WAVE_DOT_DIAMETER_DP,
    WAVE_DURATION_SECS, WAVE_HEAD_DOT_DIAMETER_DP, WAVE_INDETERMINATE_FILL_DURATION_SECS,
    WAVE_WAVELENGTH_DP,
};
pub use loading::{Md3LoadingIndicator, Md3LoadingIndicatorState, Md3LoadingIndicatorVariant};
pub use loading_geometry::{
    LOADING_ARC_SEGMENTS, LOADING_ARC_SWEEP_DEGREES, loading_eased_progress,
    loading_morph_centreline_radius, loading_shader_progress, loading_shape_radius_factor,
};
pub use progress::Md3ProgressIndicator;
pub use progress_nodes::{Md3ProgressCircularWaveDot, Md3ProgressWaveDot};
pub use progress_state::{
    Md3ProgressEndStop, Md3ProgressKind, Md3ProgressShape, Md3ProgressState, Md3ProgressStrokeAlign,
};
pub use wave::{
    circular_wave_radius_dp, linear_wave_y_dp, spawn_circular_wave_dots, spawn_linear_wave_dots,
};

#[allow(
    unused_imports,
    reason = "crate-internal re-export consumed through the indicators facade by the sibling indicator modules"
)]
pub(crate) use loading::{Md3LoadingArcTick, Md3LoadingOrbNode, sync_loading_arc_ticks_system};
#[allow(
    unused_imports,
    reason = "crate-internal re-export consumed through the indicators facade by the sibling indicator modules"
)]
pub(crate) use loading_geometry::CIRCULAR_WAVE_DOT_COUNT;
#[allow(
    unused_imports,
    reason = "crate-internal re-export consumed through the indicators facade by the sibling indicator modules"
)]
pub(crate) use loading_geometry::{loading_arc_window, loading_morph_visual};
pub(crate) use progress::circular_arc_border_with_stroke;
#[allow(
    unused_imports,
    reason = "crate-internal re-export consumed through the indicators facade by the sibling indicator modules"
)]
pub(crate) use progress_nodes::{
    ArcTickGeometry, arc_tick_geometry_at_centre, spawn_arc_tick, uniform_arc_tick_geometry,
};
#[allow(
    unused_imports,
    reason = "crate-internal re-export consumed through the indicators facade by the sibling indicator modules"
)]
pub(crate) use progress_nodes::{
    CIRCULAR_PROGRESS_SEGMENTS, Md3ProgressArcTick, Md3ProgressEndStopNode, Md3ProgressFillNode,
    Md3ProgressRingNode, Md3ProgressTrackSegmentNode, Md3ProgressTrackTick,
    circular_arc_tick_visible, circular_arc_tick_visible_arc, circular_reduced_motion_arc,
    fast_out_slow_in,
};
pub(crate) use progress_painters::{
    Md3ProgressRuntimeRegistered, animate_indeterminate_rings_system, linear_track_segment_insets,
    mirror_progress_segment, progress_fill_segment, sync_circular_wave_dots_system,
    sync_progress_wave_nodes_system,
};
