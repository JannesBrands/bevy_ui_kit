//! Material Design 3 common buttons and icon buttons.
//!
//! Both widgets follow the crate's three-layer wiring contract:
//!
//! * **Layer 1** — a headless `bevy_ui_widgets::Button` outer footprint
//!   node (the pickable 48 dp tap target) plus `Md3InteractionState`,
//!   `Md3A11yMeta`, and the [`Md3ButtonMarker`]; the painted surface is
//!   its centred, `Pickable::IGNORE` child named by
//!   [`Md3ActionPaintedSurface`], exactly like Flutter's painted
//!   `Material` inside `_InputPadding`
//!   (`button_style_button.dart:578-613`).
//! * **Layer 2** — `ThemeBackgroundColor`, `ThemeBorderColor`,
//!   `ThemeElevation`, and the label/icon `ThemeTextColor` bindings on
//!   the painted surface (and its text children), plus
//!   `ThemeTextColor`/`ThemeTypography`/`ThemeShape` ancestor bindings
//!   on the root, that the theme sync systems resolve.
//! * **Layer 3** — `Md3RippleState` and `Md3ShapeMorphState` on the root
//!   for the expressive press and toggle animations; the ripple
//!   material paints on the painted surface via `Md3RipplePaintTarget`.
//!
//! Toggle buttons attach an entity-scoped `Activate` observer that flips the
//! selected state and emits `Md3Toggled`. Non-toggle buttons rely on the
//! stock `Activate` event so consumers stay compatible with plain
//! `bevy_ui_widgets` widgets.

mod common;
mod content_sync;
mod extended_fab_sync;
pub(crate) mod footprint;
mod icon_actions;
pub(crate) mod icon_button;
mod icon_types;
mod live_layout;
mod palette;
mod style;
mod style_live;
pub(crate) mod surface;
mod systems;
mod types;

pub use style::Md3ButtonStyle;

pub(crate) use common::sync_disabled_markers;
pub use common::{
    CommonButton, Md3CommonButton, md_elevated_button, md_filled_button, md_outlined_button,
    md_text_button, md_tonal_button,
};
pub(crate) use extended_fab_sync::{apply_extended_fab_state, sync_extended_fab_system};
pub use icon_actions::md_icon_button;
pub use icon_button::{IconButton, Md3IconButton};
pub use icon_types::{Md3IconButtonConstraints, Md3IconButtonVariant, Md3IconButtonWidth};
pub(crate) use palette::on_action_keyboard_activated;
pub(crate) use style_live::sync_button_style_state_system;
pub use surface::{Md3ActionPaintedSurface, Md3ButtonIcon, Md3ButtonMarker};
pub(crate) use systems::{
    Md3ActionSyncRegistered, apply_fab_menu_open_state, ensure_action_sync_runtime,
    sync_common_button_system, sync_fab_menu_system, sync_fab_menu_tab_stops, sync_fab_system,
    sync_icon_button_system,
};
pub use systems::{
    OutlinedBorderFingerprint, sync_action_hover_elevations_system,
    sync_outlined_button_focus_borders_system,
};
pub use types::{
    MIN_ACTION_TARGET_DP, Md3ActionShape, Md3ButtonShape, Md3ButtonSize, Md3ButtonVariant,
    Md3HoverElevation, Md3IconAlignment, Md3TapTargetSize, ToggleState, scaled_icon_gap_dp,
    scaled_stage_dp,
};

#[allow(
    unused_imports,
    reason = "crate-internal facade re-export for the sibling button modules: tooltip attachment (`icon_button`) and surface spawn helpers (`surface`)"
)]
pub(crate) use footprint::{
    action_node, resolve_tap_target_size, standard_tap_footprint_dp, tap_footprint_dp,
    tap_target_material,
};
#[allow(
    unused_imports,
    reason = "crate-internal facade re-export for the sibling button modules: tooltip attachment (`icon_button`) and surface spawn helpers (`surface`)"
)]
pub(crate) use icon_button::{
    Md3ActionTooltipText, attach_action_tooltip, attach_action_tooltip_anchored,
};
#[allow(
    unused_imports,
    reason = "crate-internal facade re-export for the sibling button modules and the FAB spawn, which name the return type of `spawn_action_parts`"
)]
pub(crate) use surface::{
    ActionColors, ActionSurface, Md3EnableFeedback, SpawnedAction, md3_icon_glyph,
    on_action_long_press_feedback_requested, spawn_action_icon, spawn_action_label,
    spawn_action_parts,
};
