//! Swipe, pull-to-refresh, and long-press touch gesture classification.

use crate::core::interaction::Md3TouchGestureState;
use bevy::ecs::resource::Resource;
use bevy_ui_foundation::numeric::finite_or;

/// Axis on which a swipe-to-dismiss gesture is evaluated.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SwipeAxis {
    /// Swipe downwards to dismiss (sheets and snackbars).
    #[default]
    Vertical,
    /// Swipe towards the leading or trailing edge to dismiss.
    Horizontal,
}

/// Thresholds for mobile touch gesture recognition.
///
/// All distances are logical pixels and durations are seconds. Hosts may tune
/// the values per platform; the defaults match Material Design 3 guidance for
/// bottom sheets, snackbars, and pull-to-refresh.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Md3TouchThresholds {
    /// Travel required before a swipe dismisses a sheet or snackbar.
    pub swipe_dismiss_dp: f32,
    /// Downward pull required to arm pull-to-refresh.
    pub pull_to_refresh_dp: f32,
    /// Contact time required for a long press.
    pub long_press_secs: f32,
}

impl Default for Md3TouchThresholds {
    fn default() -> Self {
        Self {
            swipe_dismiss_dp: 96.0,
            pull_to_refresh_dp: 64.0,
            long_press_secs: Md3TouchGestureState::LONG_PRESS_SECS,
        }
    }
}

impl Md3TouchThresholds {
    /// Default swipe-to-dismiss distance in logical pixels.
    pub const DEFAULT_SWIPE_DISMISS_DP: f32 = 96.0;
    /// Default pull-to-refresh distance in logical pixels.
    pub const DEFAULT_PULL_TO_REFRESH_DP: f32 = 64.0;

    /// Creates the Material default thresholds.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            swipe_dismiss_dp: Self::DEFAULT_SWIPE_DISMISS_DP,
            pull_to_refresh_dp: Self::DEFAULT_PULL_TO_REFRESH_DP,
            long_press_secs: Md3TouchGestureState::LONG_PRESS_SECS,
        }
    }

    /// Returns a copy with a different swipe-to-dismiss distance.
    ///
    /// Negative or non-finite distances fall back to
    /// [`Self::DEFAULT_SWIPE_DISMISS_DP`].
    #[must_use]
    pub const fn with_swipe_dismiss_dp(mut self, distance_dp: f32) -> Self {
        self.swipe_dismiss_dp = sanitize_threshold(distance_dp, Self::DEFAULT_SWIPE_DISMISS_DP);
        self
    }

    /// Returns a copy with a different pull-to-refresh distance.
    ///
    /// Negative or non-finite distances fall back to
    /// [`Self::DEFAULT_PULL_TO_REFRESH_DP`].
    #[must_use]
    pub const fn with_pull_to_refresh_dp(mut self, distance_dp: f32) -> Self {
        self.pull_to_refresh_dp = sanitize_threshold(distance_dp, Self::DEFAULT_PULL_TO_REFRESH_DP);
        self
    }

    /// Returns a copy with a different long-press duration.
    ///
    /// Negative or non-finite durations fall back to
    /// [`Md3TouchGestureState::LONG_PRESS_SECS`].
    #[must_use]
    pub const fn with_long_press_secs(mut self, duration_secs: f32) -> Self {
        self.long_press_secs =
            sanitize_threshold(duration_secs, Md3TouchGestureState::LONG_PRESS_SECS);
        self
    }
}

/// Sanitises one threshold value: finite non-negative values pass through,
/// everything else falls back to `fallback`.
const fn sanitize_threshold(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        fallback
    }
}

/// Gesture recognised from a tracked pointer contact.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TouchOutcome {
    /// No gesture is in progress.
    #[default]
    Idle,
    /// A short press without movement.
    Tap,
    /// A stationary press held past the long-press threshold.
    LongPress,
    /// Movement past the tap slop that is neither a dismissal nor a pull.
    Drag,
    /// A swipe far enough to dismiss a sheet or snackbar.
    SwipeToDismiss,
    /// A downward pull far enough to trigger a refresh.
    PullToRefresh,
}

/// Returns the dismissal progress of a swipe in `0.0..=1.0`.
///
/// Vertical swipes only count downwards; horizontal swipes count in either
/// direction because the dismiss edge depends on the reading direction.
#[must_use]
pub fn swipe_dismiss_progress(
    gesture: &Md3TouchGestureState,
    axis: Md3SwipeAxis,
    thresholds: &Md3TouchThresholds,
) -> f32 {
    if !gesture.active {
        return 0.0;
    }
    let offset = gesture.drag_offset();
    let distance = match axis {
        Md3SwipeAxis::Vertical => offset.y,
        Md3SwipeAxis::Horizontal => offset.x.abs(),
    };
    let progress = (distance / thresholds.swipe_dismiss_dp.max(1.0)).clamp(0.0, 1.0);
    finite_or(progress, 0.0)
}

/// Returns `true` once a swipe travelled far enough to dismiss.
#[must_use]
pub fn should_swipe_to_dismiss(
    gesture: &Md3TouchGestureState,
    axis: Md3SwipeAxis,
    thresholds: &Md3TouchThresholds,
) -> bool {
    swipe_dismiss_progress(gesture, axis, thresholds) >= 1.0
}

/// Returns `true` once a downward pull armed pull-to-refresh.
///
/// [`classify_touch_gesture`] gives a completed swipe-to-dismiss precedence
/// over an armed pull, so a long downward drag dismisses a sheet instead of
/// refreshing it.
#[must_use]
pub fn is_pull_to_refresh(gesture: &Md3TouchGestureState, thresholds: &Md3TouchThresholds) -> bool {
    gesture.active
        && !gesture.long_press
        && gesture.drag_offset().y >= thresholds.pull_to_refresh_dp.max(1.0)
}

/// Returns `true` while the contact qualifies as a long press.
#[must_use]
pub const fn is_long_press(
    gesture: &Md3TouchGestureState,
    thresholds: &Md3TouchThresholds,
) -> bool {
    gesture.active
        && (gesture.long_press
            || gesture.press_duration_secs >= thresholds.long_press_secs.max(0.0))
}

/// Classifies the current pointer contact into one [`Md3TouchOutcome`].
///
/// More specific gestures win: a completed swipe-to-dismiss outranks
/// pull-to-refresh (an armed pull that keeps travelling becomes a dismissal),
/// a dismissal or pull outranks a plain drag, and a long press outranks a tap.
#[must_use]
pub fn classify_touch_gesture(
    gesture: &Md3TouchGestureState,
    axis: Md3SwipeAxis,
    thresholds: &Md3TouchThresholds,
) -> Md3TouchOutcome {
    if !gesture.active {
        return Md3TouchOutcome::Idle;
    }
    if should_swipe_to_dismiss(gesture, axis, thresholds) {
        return Md3TouchOutcome::SwipeToDismiss;
    }
    if is_pull_to_refresh(gesture, thresholds) {
        return Md3TouchOutcome::PullToRefresh;
    }
    if is_long_press(gesture, thresholds) {
        return Md3TouchOutcome::LongPress;
    }
    if gesture.dragging {
        return Md3TouchOutcome::Drag;
    }
    if gesture.is_tap() {
        return Md3TouchOutcome::Tap;
    }
    Md3TouchOutcome::Idle
}
