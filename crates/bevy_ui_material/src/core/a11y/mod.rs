//! Accessibility, focus management, RTL mirroring, text scaling, mobile touch
//! gesture recognition, and IME routing for Material Design 3 widgets.
//!
//! The module has two halves:
//!
//! * Pure, backend-neutral helpers — [`resolve_horizontal_direction`],
//!   [`mirror_edge_insets`], [`mirror_alignment`], [`effective_font_size_px`],
//!   [`effective_motion_duration_secs`], [`classify_touch_gesture`],
//!   [`apply_ime_edit`], and friends — that never touch the ECS and can be
//!   exercised without an `App`.
//! * [`Md3A11yPlugin`], which registers the headless-safe systems that mirror
//!   [`Md3A11yMeta`] and `Md3InteractionState` into `AccessKit` nodes,
//!   enforce the `48 × 48 dp` minimum touch target, keep [`Md3FocusRing`] in
//!   step with keyboard focus, and route `Tab`, arrow, `Enter`, `Space`, and
//!   `Escape` traversal.
//!
//! Nothing here needs a renderer, window, asset server, or GPU, so the whole
//! module runs under `MinimalPlugins`.

mod direction;
mod focus;
mod ime;
mod keyboard_press;
mod meta;
mod systems;
mod tab_stop;
mod touch;

pub use direction::{
    Md3LogicalEdge, Md3PhysicalEdge, effective_font_size_px, effective_line_height_px,
    effective_motion_duration_secs, mirror_alignment, mirror_edge_insets,
    resolve_horizontal_direction, resolve_logical_edge,
};
pub use focus::{
    Md3FocusRing, Md3FocusRingPolicy, Md3FocusTraversal, Md3KeyboardAction, Md3KeyboardActivated,
    Md3KeyboardDismissed, Md3NativeKeyboardActivation, TRAVERSAL_KEYS,
    handle_md3_keyboard_traversal_system, resolve_keyboard_action,
    sync_focus_interaction_state_system, sync_focus_ring_system, sync_focus_ring_visual_system,
};
pub(crate) use focus::{focus_highlight_shown, highlighted_focus};
#[allow(
    deprecated,
    reason = "the deprecated apply_ime_edit shim stays re-exported until its planned 0.2.0 removal (found-text-input WP-5/T17)"
)]
pub use ime::{Md3ImeEdit, Md3ImeRoute, apply_ime_edit, route_ime_edit};
pub(crate) use keyboard_press::Md3KeyboardPress;
pub use meta::{
    FOCUS_RING_OFFSET_DP, FOCUS_RING_WIDTH_DP, MIN_TOUCH_TARGET_DP, Md3A11yMeta, Md3A11yRole,
    Md3A11yToggled, Md3LiveRegion, enforce_min_touch_target, enforce_min_touch_target_with_density,
    min_touch_target_deficit,
};
#[allow(
    deprecated,
    reason = "deprecated alias retained for one cycle (WP-5/A-07); the projection system supersedes it"
)]
pub use systems::{
    Md3A11yPlugin, enforce_min_touch_target_system, project_md3_a11y_meta_system,
    sync_md3_a11y_nodes_system,
};
pub(crate) use tab_stop::{
    park_disabled_tab_stops_system, restore_enabled_tab_stops_system, sync_tab_stop,
};
pub use touch::{
    Md3SwipeAxis, Md3TouchOutcome, Md3TouchThresholds, classify_touch_gesture, is_long_press,
    is_pull_to_refresh, should_swipe_to_dismiss, swipe_dismiss_progress,
};
