//! Material Design 3 action components.
//!
//! The action family covers common buttons, icon buttons, button groups, split
//! buttons, segmented buttons, toggle buttons, FABs, extended FABs, and the FAB menu. Every
//! builder performs the crate's three-layer wiring and spawns headless-safe
//! entities, so the same code path runs with or without a renderer.
//!
//! # Theme and runtime-layout contract
//!
//! Colours are theme-bound mirrors: mutating the effective theme (global
//! resource replacement, scope, or transitional theme) or the action spec
//! refreshes them through the runtime sync systems, including concrete
//! disabled/style colours that have no theme token.
//!
//! Density/tap-target geometry (`ButtonStyle.visualDensity`,
//! `materialTapTargetSize`) is bound through
//! [`Md3ThemeGeometryBinding`](crate::Md3ThemeGeometryBinding)
//! on common (fixed-size included), icon (constrained included), FAB,
//! segmented, toggle-button, and chip roots, so runtime theme changes
//! rewrite the density/tap-target minima and footprint in place.
//!
//! Live layout refreshed on spec or theme changes: common and icon button
//! padding/RTL mirroring/content gap/label typography/icon sizes, common
//! tier and fixed-size bounds, extended-FAB size/icon-size/padding/
//! typography/content gap, and segmented group geometry (density,
//! tap-target, direction, and text scale trigger an in-place group rebuild).
//!
//! Remaining spawn-time snapshots: explicit per-widget geometry such as
//! `Fab` diameters/corner radii, `IconButton` painted-size and padding
//! overrides, chip visual height (only its height/padding floor follows
//! density/tap-target), and flat style colour overrides documented as
//! snapshots.

use bevy::app::{App, Last, Plugin, PostUpdate};
use bevy::ecs::resource::Resource;

pub mod buttons;
pub mod fab;
mod fab_extended;
pub mod fab_menu;
pub(crate) mod fab_theme;
pub mod groups;

/// Marker resource making [`Md3ActionsPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct Md3ActionsRegistered;

/// Registers the action-family `Changed` sync systems.
///
/// This is the primary registration path for the runtime syncs the
/// builders previously registered lazily at spawn time
/// (`ensure_action_sync_runtime` in `buttons/systems.rs` remains as a
/// warned fallback for hosts that never add this plugin).
///
/// Performance and ordering are unchanged: the same nine systems run in
/// `PostUpdate`, and the FAB-menu tab-stop reconciliation in `Last`,
/// exactly as the lazy paths scheduled them. Adding the plugin twice
/// registers the systems exactly once.
#[derive(Debug, Default, Clone, Copy)]
pub struct Md3ActionsPlugin;

impl Plugin for Md3ActionsPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<Md3ActionsRegistered>() {
            return;
        }
        // Exactly one registration: the lazy spawn-time fallback
        // (`ensure_action_sync_runtime`) shares the
        // `Md3ActionSyncRegistered` marker, so whichever path runs first
        // sets it and the other stands down. Registering the syncs twice
        // would repaint twice per frame (duplicate tooltip bubbles,
        // palette commands landing on children the first run despawned).
        if !app
            .world()
            .contains_resource::<buttons::Md3ActionSyncRegistered>()
        {
            app.add_systems(
                PostUpdate,
                (
                    buttons::sync_common_button_system,
                    buttons::sync_icon_button_system,
                    buttons::sync_button_style_state_system,
                    buttons::sync_fab_system,
                    buttons::sync_extended_fab_system,
                    buttons::sync_fab_menu_system,
                    fab_menu::sync_fab_menu_labels_system,
                    groups::sync_segmented_button_system,
                    groups::sync_split_button_system,
                    groups::sync_toggle_buttons_system,
                ),
            );
            app.init_resource::<buttons::Md3ActionSyncRegistered>();
        }
        if !app
            .world()
            .contains_resource::<fab_menu::Md3FabMenuTabStopSyncRegistered>()
        {
            app.add_systems(Last, fab_menu::reconcile_fab_menu_tab_stops_system);
            app.init_resource::<fab_menu::Md3FabMenuTabStopSyncRegistered>();
        }
        app.init_resource::<Md3ActionsRegistered>();
    }
}

pub use buttons::{
    CommonButton, IconButton, MIN_ACTION_TARGET_DP, Md3ActionPaintedSurface, Md3ActionShape,
    Md3ButtonIcon, Md3ButtonMarker, Md3ButtonShape, Md3ButtonSize, Md3ButtonStyle,
    Md3ButtonVariant, Md3CommonButton, Md3HoverElevation, Md3IconAlignment, Md3IconButton,
    Md3IconButtonConstraints, Md3IconButtonVariant, Md3IconButtonWidth, Md3TapTargetSize,
    ToggleState, md_elevated_button, md_filled_button, md_icon_button, md_outlined_button,
    md_text_button, md_tonal_button,
};
pub use fab::{
    ExtendedFab, Fab, Md3ExtendedFab, Md3ExtendedFabSize, Md3Fab, Md3FabColor, Md3FabSize, md_fab,
};
pub use fab_menu::{
    FabMenu, Md3FabMenu, Md3FabMenuAction, Md3FabMenuClose, Md3FabMenuEntry, Md3FabMenuState,
    Md3FabMenuTrigger,
};
pub use groups::{
    ButtonGroup, Md3ButtonGroup, Md3ButtonGroupEntry, Md3ButtonGroupState, Md3ExpandedInsets,
    Md3Segment, Md3SegmentItem, Md3SegmentedButton, Md3SegmentedButtonState, Md3SegmentedDirection,
    Md3SegmentedStyle, Md3SplitButton, Md3SplitButtonState, Md3ToggleButtonCell,
    Md3ToggleButtonItem, Md3ToggleButtons, SEGMENTED_BUTTON_TOUCH_TARGET_DP,
    SEGMENTED_BUTTON_VISUAL_HEIGHT_DP, SEGMENTED_MIN_WIDTH_DP, SegmentedButton, SplitButton,
    ToggleButtons, md_connected_button_group, md_segmented_button, md_toggle_buttons,
};
