//! Frame systems shared by the selection category.
//!
//! The selection components need three kinds of per-frame work:
//!
//! * advancing the checkbox / switch / chip transitions ([`MotionTokens`]),
//! * repainting toggles, sliders, menus, and dropdowns after their state
//!   was mutated by code (the `Changed` sync systems), and
//! * repainting calendars and dials after their state was mutated by code.
//!
//! [`Md3SelectionPlugin`] registers all of them in `PostUpdate`, exactly
//! once per [`World`]: the marker resource makes the plugin idempotent
//! (its `is_unique` is `false`, mirroring [`Md3NavigationPlugin`]), so
//! hosts may add it alongside or inside a bundle that already carries it.
//!
//! The systems are inert without selection entities and need no renderer,
//! window, or asset server, so the plugin runs under `MinimalPlugins`.
//!
//! [`MotionTokens`]: crate::foundations::motion::MotionTokens
//! [`Md3MenuState::open`]: crate::components::selection::Md3MenuState::open
//! [`Md3NavigationPlugin`]: crate::components::navigation::Md3NavigationPlugin

use bevy::app::{App, Plugin, PostUpdate};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ui_widgets::MenuFocusSystem;

use super::{pickers, sliders_menus, toggles};

/// Marker resource that makes [`Md3SelectionPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct Md3SelectionRuntimeRegistered;

/// Registers the selection frame systems.
///
/// The plugin is the single registration point for the category: toggle
/// `Changed` syncs (direct state mutation repaints without events,
/// exactly like the slider/menu/picker syncs), transition advances, and
/// the menu/dropdown/picker visual syncs.
///
/// Registering it twice — or after a bundle already added it — is a no-op;
/// the systems themselves stay inert on worlds without selection entities.
#[derive(Debug, Default, Clone, Copy)]
pub struct Md3SelectionPlugin;

impl Plugin for Md3SelectionPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app
            .world()
            .contains_resource::<Md3SelectionRuntimeRegistered>()
        {
            return;
        }
        app.add_systems(
            PostUpdate,
            (
                toggles::advance_selection_transitions_system,
                toggles::advance_toggle_reactions_system
                    .after(toggles::advance_selection_transitions_system),
                toggles::sync_checkbox_state_system,
                toggles::sync_switch_state_system,
                toggles::sync_radio_group_state_system,
                toggles::sync_chip_state_system,
                // Chip-local select/drawer controllers run after the
                // shared transition and chip sync wrote the same nodes.
                toggles::advance_chip_selection_system
                    .after(toggles::advance_selection_transitions_system)
                    .after(toggles::sync_chip_state_system),
                // The shape-side lerp starts in the chip sync above and
                // paints after it in the same frame.
                toggles::advance_chip_border_transition_system
                    .after(toggles::sync_chip_state_system),
                // Deferred shadow suppression settles after the ripple
                // update (Update schedule) advanced elevation this frame.
                toggles::advance_chip_shadow_suppression_system
                    .after(toggles::advance_chip_border_transition_system),
                sliders_menus::sync_slider_native_value_system,
                sliders_menus::advance_slider_value_indicators_system,
                sliders_menus::sync_slider_track_geometry_system
                    .after(sliders_menus::advance_slider_value_indicators_system),
                // WP-A01: the menu display sync mirrors `Md3MenuState.open`
                // into `MenuFocusState::Opening` before native
                // `menu_acquire_focus` (the `MenuFocusSystem` set) consumes
                // it in the same `PostUpdate`, so an opened popup focuses
                // its first row and settles on `Open` within one frame.
                sliders_menus::sync_menu_display_system.before(MenuFocusSystem),
                // WP-8/T08: row highlight fills (selected/initial/search)
                // repaint on their own conflict-free pass.
                sliders_menus::sync_menu_highlight_system
                    .after(sliders_menus::sync_menu_display_system),
                sliders_menus::sync_submenu_panels_system
                    .after(sliders_menus::sync_menu_display_system),
                // WP-27-2/F35: hover-open delay countdowns for submenu
                // rows; expiry opens through the same panel path.
                sliders_menus::advance_submenu_hover_timers_system
                    .after(sliders_menus::sync_submenu_panels_system),
                // The caret rotation reads the transition progress the menu
                // display system just advanced this frame.
                sliders_menus::sync_dropdown_menu_state_system
                    .after(sliders_menus::sync_menu_display_system),
                // WP-8/T24: the dropdown-button trigger's expanded flag
                // and caret mirror the menu open state each frame.
                sliders_menus::sync_dropdown_button_state_system
                    .after(sliders_menus::sync_menu_display_system),
                pickers::sync_date_picker_visuals_system,
                pickers::sync_time_picker_visuals_system,
            ),
        );
        // Registered separately: the tuple above is at the 16-system
        // limit. Keyboard activations must not raise the chip press
        // elevation (Flutter `_isTapping` is pointer-only).
        app.add_systems(
            PostUpdate,
            toggles::sync_chip_keyboard_elevation_system.after(toggles::sync_chip_state_system),
        );
        // WP-A01/WP-21-3: outside-press close for every popup kind
        // (Flutter `TapRegion.onTapOutside`, `menu_anchor.dart:3867`);
        // the native `MenuPlugin` focus-loss close stays as the
        // keyboard-driven path (Tab away, explicit clear).
        // WP-26-9/MAT-18: dropdown form-field validation passes,
        // after the dropdown state syncs they read.
        app.add_systems(
            PostUpdate,
            (
                sliders_menus::sync_dropdown_menu_form_field_system
                    .after(sliders_menus::sync_dropdown_menu_state_system),
                sliders_menus::sync_dropdown_button_form_field_system
                    .after(sliders_menus::sync_dropdown_button_state_system),
            ),
        );
        app.add_observer(sliders_menus::on_menu_pointer_press_outside);
        app.init_resource::<Md3SelectionRuntimeRegistered>();
    }
}
