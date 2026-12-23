//! Cupertino feedback and scrolling components.
//!
//! Mirrors Flutter's `cupertino` feedback family:
//!
//! * [`CupertinoActivityIndicator`] (`activity_indicator.dart`) - the radial
//!   eight-tick spinner with `radius` (10 dp default), `animating`, and the
//!   determinate `progress` mode used by pull-to-refresh. Rotation is state
//!   advanced by [`step_activity_indicators_system`] (one revolution per
//!   1000 ms) and frozen under Reduced Motion.
//! * [`CupertinoScrollbar`] (`scrollbar.dart`, `thumb_painter.dart`) - an iOS
//!   overlay around [`ScrollView`] with a 3 dp resting / 8 dp dragged stadium
//!   thumb, `250 ms` fade, `1200 ms` time-to-fade, and thumb dragging through
//!   the foundation physics (`apply_user_offset`, rubber-band, release
//!   fling; WP-23-9/CUP-05).
//! * [`CupertinoSliverRefreshControl`] (`refresh.dart`) - pull-to-refresh state
//!   machine that drives the activity indicator from determinate progress to
//!   the spinning refresh state and emits [`CupertinoRefreshTriggered`] once
//!   per pull.
//!
//!   The sliver render protocol is unavailable in this crate, so the control
//!   is an absolute overlay bound to a foundation scroll view with
//!   [`CupertinoSliverRefreshControl::scroll_entity`]: the view's leading
//!   overscroll feeds the pull extent and its drag end releases it (see the
//!   type docs). Unbound controls keep the legacy subtree-drag fallback
//!   (deprecated).
//!
//! The plugin is headless-safe: it needs no renderer, window, asset server, or
//! `TimePlugin` (time-driven systems take `Option<Res<Time>>` and hold their
//! frame when no clock exists).

use bevy::app::{App, Plugin, Update};
use bevy::color::{Alpha, Color};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::Without;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::{BVec2, Rot2};
use bevy::picking::Pickable;
use bevy::picking::events::{PointerDrag, PointerDragEnd};
use bevy::prelude::EntityEvent;
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, FlexDirection, IgnoreScroll, JustifyContent, Node,
    Overflow, PositionType, RelativeCursorPosition, UiTransform, Val, ZIndex,
};
use bevy::ui_widgets::ScrollbarDragState;
use bevy_ui_foundation::UiOpacity;

use crate::foundation::{IntoUiElement, ParentElement, ScrollAxis, ScrollView, UiMotionConfig};
use crate::foundations::colors::CupertinoDynamicColor;
use crate::foundations::theme::CupertinoThemeData;
use crate::foundations::theme::sync_cupertino_theme_colors_system;
use crate::{f32_to_usize, usize_to_f32};

mod activity_indicator;
mod refresh;
mod scrollbar;

pub use self::activity_indicator::{
    ACTIVITY_INDICATOR_DEFAULT_RADIUS_DP, ACTIVITY_INDICATOR_REVOLUTION_SECS,
    ACTIVITY_INDICATOR_TICK_COLOR, ACTIVITY_INDICATOR_TICK_COUNT, CupertinoActivityIndicator,
    CupertinoActivityIndicatorState, CupertinoActivityTick, CupertinoLinearActivityIndicator,
    CupertinoLinearActivityIndicatorBar, CupertinoLinearActivityIndicatorState,
    CupertinoLinearActivityIndicatorTrack, LINEAR_ACTIVITY_INDICATOR_DEFAULT_HEIGHT_DP,
    step_activity_indicators_system, sync_activity_indicator_ticks_system,
    sync_cupertino_linear_activity_indicators_system,
};
pub use self::refresh::{
    CupertinoRefreshControlState, CupertinoRefreshIndicator, CupertinoRefreshIndicatorMode,
    CupertinoRefreshTriggered, CupertinoSliverRefreshControl, REFRESH_ACTIVITY_INDICATOR_MARGIN_DP,
    REFRESH_ACTIVITY_INDICATOR_RADIUS_DP, REFRESH_INACTIVE_RESET_OVERSCROLL_FRACTION,
    REFRESH_INDICATOR_EXTENT_DP, REFRESH_RETRACT_SPRING_DAMPING, REFRESH_RETRACT_SPRING_STIFFNESS,
    REFRESH_TRIGGER_PULL_DISTANCE_DP, step_cupertino_refresh_controls_system,
};
pub use bevy_ui_foundation::ScrollbarVisibilityMode;

pub use self::scrollbar::{
    CupertinoScrollbar, CupertinoScrollbarThumb, CupertinoScrollbarTrack,
    CupertinoScrollbarVisibility, SCROLLBAR_COLOR, SCROLLBAR_CROSS_AXIS_MARGIN_DP,
    SCROLLBAR_DEFAULT_RADIUS_DP, SCROLLBAR_DRAGGED_RADIUS_DP, SCROLLBAR_DRAGGED_THICKNESS_DP,
    SCROLLBAR_FADE_DURATION_SECS, SCROLLBAR_MAIN_AXIS_MARGIN_DP,
    SCROLLBAR_MIN_OVERSCROLL_LENGTH_DP, SCROLLBAR_MIN_THUMB_LENGTH_DP,
    SCROLLBAR_RESIZE_DURATION_SECS, SCROLLBAR_THICKNESS_DP, SCROLLBAR_TIME_TO_FADE_SECS,
    cupertino_scroll_behavior, cupertino_scroll_config, ease_in_out, fast_out_slow_in,
    sync_cupertino_scrollbars_system,
};

// ---------------------------------------------------------------------------
// Plugin
// ---------------------------------------------------------------------------

/// Marker making [`CupertinoFeedbackPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct CupertinoFeedbackRegistered;

/// Registers the Cupertino feedback and scrolling systems.
///
/// Initialises the Cupertino theme and motion configuration when missing,
/// so it runs under `MinimalPlugins`. Thumb dragging needs no native
/// `ScrollbarPlugin` (WP-23-9/CUP-05): the foundation thumb-drag
/// observers are registered per thumb at spawn.
#[derive(Default)]
pub struct CupertinoFeedbackPlugin;

impl Plugin for CupertinoFeedbackPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app
            .world()
            .contains_resource::<CupertinoFeedbackRegistered>()
        {
            return;
        }
        app.init_resource::<CupertinoThemeData>()
            .init_resource::<UiMotionConfig>()
            .init_resource::<bevy::ui::UiScale>();
        app.add_systems(
            Update,
            (
                step_cupertino_refresh_controls_system,
                step_activity_indicators_system,
                sync_activity_indicator_ticks_system,
                sync_cupertino_linear_activity_indicators_system
                    .before(sync_cupertino_theme_colors_system),
                sync_cupertino_scrollbars_system,
            )
                .chain(),
        )
        .init_resource::<CupertinoFeedbackRegistered>();
    }
}
