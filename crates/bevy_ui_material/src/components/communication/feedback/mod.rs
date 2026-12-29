//! Material Design 3 feedback surfaces: snackbars and tooltips.
//!
//! [`Md3SnackbarQueue`] is a backend-neutral resource that owns the FIFO of
//! transient snackbars. [`Md3TooltipState`] models the hover and long-press
//! timers for plain and rich tooltips. Both expose the semantic colour roles
//! of the active `Md3ColorScheme`
//! so a backend never hard-codes a colour.

mod snackbar;
mod snackbar_queue;
mod tooltip;
mod tooltip_state;

pub use crate::core::events::{DismissReason, Md3Dismissed};
pub use snackbar::{
    DEFAULT_SNACKBAR_DURATION_SECS, FAST_OUT_SLOW_IN_CURVE, Md3Snackbar, Md3SnackbarAction,
    Md3SnackbarBehavior, Md3SnackbarDismissDirection, SNACKBAR_ACTION_MIN_WIDTH_DP,
    SNACKBAR_ACTION_PAINTED_HEIGHT_DP, SNACKBAR_CLOSE_GLYPH, SNACKBAR_CORNER_RADIUS_DP,
    SNACKBAR_FADE_IN_CURVE, SNACKBAR_FIXED_HORIZONTAL_PADDING_DP,
    SNACKBAR_FLOATING_HORIZONTAL_PADDING_DP, SNACKBAR_FLOATING_INSET_DP, SNACKBAR_HEIGHT_CURVE,
    SNACKBAR_SWIPE_THRESHOLD_FRACTION, SNACKBAR_TRANSITION_DURATION_SECS,
    SNACKBAR_VERTICAL_PADDING_DP, fast_out_slow_in,
};
pub use snackbar_queue::{
    Md3EnterExitCurve, Md3SnackbarActionButton, Md3SnackbarBehaviorTag, Md3SnackbarClipContent,
    Md3SnackbarClipWrapper, Md3SnackbarCloseButton, Md3SnackbarEntry, Md3SnackbarQueue,
    Md3SnackbarShown, Md3SnackbarTrailingRow, Md3SnackbarTransition, Md3StandaloneDismissed,
    Md3StandaloneSnackbar, SNACKBAR_ACTION_OVERFLOW_THRESHOLD, advance_snackbar_transitions_system,
    despawn_exited_standalone_snackbars_system, emit_snackbar_shown_system,
    sync_snackbar_disabled_action_system, sync_snackbar_transition_nodes_system,
};
pub use tooltip::{
    Md3Tooltip, Md3TooltipFeedbackRequested, Md3TooltipSurface, Md3TooltipTriggerMode,
    Md3TooltipTriggered, Md3TooltipVisibility, dismiss_all_tooltips, emit_tooltip_triggered_system,
};
pub use tooltip_state::{
    DEFAULT_TOOLTIP_EXIT_DURATION_SECS, DEFAULT_TOOLTIP_HOVER_DELAY_SECS,
    DEFAULT_TOOLTIP_LONG_PRESS_DELAY_SECS, DEFAULT_TOOLTIP_SHOW_DURATION_SECS, Md3TooltipAction,
    Md3TooltipContent, Md3TooltipState, TOOLTIP_BACKGROUND_ALPHA, TOOLTIP_DARK_BACKGROUND,
    TOOLTIP_DESKTOP_FONT_SIZE_SP, TOOLTIP_DESKTOP_HORIZONTAL_PADDING_DP,
    TOOLTIP_DESKTOP_MIN_HEIGHT_DP, TOOLTIP_ENTER_FADE_SECS, TOOLTIP_EXIT_FADE_SECS,
    TOOLTIP_LIGHT_BACKGROUND, TOOLTIP_TOUCH_FONT_SIZE_SP, TOOLTIP_TOUCH_HORIZONTAL_PADDING_DP,
    TOOLTIP_TOUCH_MIN_HEIGHT_DP, TOOLTIP_VERTICAL_PADDING_DP, TOOLTIP_VIEWPORT_MARGIN_DP,
    resolve_touch_profile, tooltip_portal_main_axis_offset,
};
