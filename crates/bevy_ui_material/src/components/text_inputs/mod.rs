//! Material Design 3 text input components.
//!
//! The module contains the two official text input widgets:
//!
//! * [`Md3TextField`] — filled and outlined text fields with a floating label,
//!   supporting and error text, prefix/suffix content, a strict character
//!   limit, selection handling, read-only mode, and `IME` composition.
//! * [`Md3Search`] — a search bar and expandable search view with contained or
//!   divided styling, grouped suggestions and results, and focus-driven
//!   expansion. The view panel is rebuilt from state by
//!   `sync_search_view_system`, so opening, closing, filtering, and
//!   highlighting update the rendered tree.
//!
//! Both widgets are backend-neutral state machines. [`Md3TextFieldState`] and
//! [`Md3SearchState`] are the controller projection, the crate equivalent of
//! Flutter's `TextEditingController` (`editable_text.dart:231`), and emit the
//! semantic `Md3TextChanged` / `Md3TextSubmitted` payloads.
//!
//! The builders spawn the default `bevy_ui` visual shell (label/value
//! children, native mirror, observers, and focus ring) on top of that state.
//!
//! The label, hint, hover, error shake, caret blink, and search-view
//! transitions advance from `Time` through [`Md3TextFieldMotion`] and resolve
//! immediately under Reduced Motion; the character counter is not animated.
//!
//! Edit authority follows the installed pipeline (WP-10/A-04). The visual
//! shell attaches the native [`bevy::ui_widgets::TextInput`] widget to the
//! value entity of each field and to the query entity of each search bar.
//!
//! When the host runs `TextPlugin` + `TextInputPlugin`, the native
//! `EditableText` is the live editor (keyboard, clipboard, `IME`, pointer
//! caret) and the Material state is its projection.
//!
//! Native edits pull into the state in `PostUpdate`
//! ([`project_native_text_edits_system`], after `EditableTextSystems` applies
//! them), while programmatic controller writes push into the buffer in
//! `Update` ([`sync_native_text_input_system`]).
//!
//! The phases are ordered with no same-frame tie-break, and the Material
//! keyboard engine then only forwards `Enter` (submit / Next / Previous tab
//! stepping) and search-specific keys.
//!
//! Without the native pipeline (headless `MinimalPlugins` hosts) the state
//! machine itself is the editor and the same two systems bridge both
//! directions in `Update`.
//!
//! Either way the Material contracts (single line, grapheme limit,
//! formatters, counter, masked a11y) are enforced on the native buffer and
//! on the projected value alike.
//!
//! The headless insert pipeline additionally runs the WP-8/T26 preparation
//! (smart dashes/quotes and capitalization, gated off for obscured fields)
//! and, when a `bevy::clipboard::Clipboard` resource is present,
//! copy/cut/paste against it directly (a cut deletes only after the write
//! succeeds).
//!
//! Without the resource the `Md3TextSelectionActionRequested` events remain
//! the host-facing legacy path.
//!
//! Flutter's motion contracts are reproduced time-driven rather than snapped.
//! The floating label scales `1.0 → 0.75` and travels from its inline
//! position to the container edge over `_kTransitionDuration` (167 ms,
//! `input_decorator.dart:40`), and the inline hint fades in over
//! `_kHintFadeTransitionDuration` (20 ms, `input_decorator.dart:63`).
//!
//! The `SearchView` route grows and fades in over `_kOpenViewDuration`
//! (600 ms, `search_anchor.dart:38-48`). Reduced Motion resolves all of them
//! in their end state immediately.

use bevy::app::{App, Plugin, PostUpdate, Update};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::input::ButtonInput;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::InputFocus;

use crate::foundations::theme::sync_theme_colors_system;

use self::a11y_text_actions::handle_md3_text_action_requests;
use self::animation::{
    animate_search_anchor_system, animate_search_view_system, cleanup_search_view_barriers_system,
    sync_search_bar_disabled_system, sync_search_view_system,
};
use self::caret_paint::{blink_text_field_caret_system, sync_headless_field_viewport_system};
use self::decoration::sync_text_field_decoration_system;
use self::enabled_sync::sync_text_field_enabled_system;
use self::focus_ring_sync::sync_text_field_focus_ring_system;
use self::interaction::sync_clear_actions_system;
use self::visual_sync::sync_text_field_affixes_system;
use self::visual_sync_ime::{bridge_ime_state_system, drain_bevy_ime_system};

mod a11y_text_actions;
mod animation;
mod autocomplete;
mod autocomplete_state;
mod caret_paint;
pub(crate) mod decoration;
mod editing_value;
mod enabled_sync;
mod focus_ring_sync;
mod form_field;
mod interaction;
mod keyboard;
mod keyboard_traits;
pub(crate) mod labels;
mod listbox_bridge;
mod markers;
mod motion;
mod native_projection;
mod native_sync;
mod outlined_sync;
mod search_bar;
mod search_bar_constraints;
mod search_bar_style;
mod search_bar_view;
mod search_panel;
mod search_state;
mod selection;
mod text_field;
mod text_field_defaults;
mod text_field_insert_hints;
mod text_field_lines;
mod text_field_pointer;
mod text_state;
mod text_state_ime;
mod text_state_insert;
mod text_state_lines_reveal;
mod text_state_movement;
mod visual_sync;
mod visual_sync_a11y;
mod visual_sync_ime;

pub use animation::animate_text_field_visuals_system;
pub use autocomplete::{Md3Autocomplete, Md3AutocompleteSelected};
pub use autocomplete_state::{
    Md3AutocompleteDirection, Md3AutocompleteState, default_autocomplete_options_builder,
};
pub use decoration::{Md3CounterMode, Md3FloatingLabelBehavior, Md3InputBorder};
pub use form_field::{Md3TextFormField, Md3TextFormFieldState};
pub use interaction::{Md3NativeTextEditingEnabled, advance_text_field_long_press_system};
pub use keyboard::handle_text_field_keyboard_system;
pub use markers::{
    Md3NativeTextInput, Md3SearchBarContainer, Md3SearchBarOverlayColor, Md3SearchClearButton,
    Md3SearchPlaceholderText, Md3SearchQueryText, Md3SearchSuggestionButton, Md3SearchViewBarrier,
    Md3SearchViewDivider, Md3SearchViewIcon, Md3SearchViewPanel, Md3TextFieldCaret,
    Md3TextFieldClearButton, Md3TextFieldCounterText, Md3TextFieldFooterRow,
    Md3TextFieldHoverLayer, Md3TextFieldLabelText, Md3TextFieldNotchSegment,
    Md3TextFieldPlaceholderText, Md3TextFieldPrefixText, Md3TextFieldSelectionBlock,
    Md3TextFieldSuffixText, Md3TextFieldSupportingText, Md3TextFieldValueScrollView,
    Md3TextFieldValueText, Md3TextFieldVariant,
};
pub use motion::{Md3SearchAnchorMotion, Md3SearchViewMotion, Md3TextFieldMotion};
pub use native_projection::project_native_text_edits_system;
use native_projection::sync_autofill_secrets_system;
pub use native_sync::sync_native_text_input_system;
pub use search_bar::Md3Search;
pub use search_bar_constraints::{
    Md3SearchBarWidthConstraints, sync_search_bar_width_constraints_system,
};
pub use search_state::{
    Md3SearchGroup, Md3SearchItem, Md3SearchState, Md3SearchStyle, SEARCH_VIEW_BAR_HEIGHT_DP,
    SEARCH_VIEW_DIVIDER_HEIGHT_DP, SEARCH_VIEW_FULL_SCREEN_BAR_HEIGHT_DP,
    SEARCH_VIEW_MIN_HEIGHT_DP, SEARCH_VIEW_MIN_WIDTH_DP, search_view_full_screen_default,
    search_view_min_width_dp, search_view_resolved_max_width_dp,
};
pub use selection::{
    MD3_SELECTION_TOOLBAR_ANCHOR_GAP_DP, Md3AnchoredSelectionToolbar, Md3SearchTapped,
    Md3TextFieldSecondaryTap, Md3TextFieldTapOutside, Md3TextFieldTapUpOutside, Md3TextFieldTapped,
    Md3TextSelectionAction, Md3TextSelectionActionRequested, Md3TextSelectionToolbar,
    Md3TextSelectionToolbarButton,
};
pub use text_field::Md3TextField;
pub(crate) use text_state::native_editable_text;
pub use text_state::{
    Md3EditingValue, Md3KeyboardType, Md3TextCapitalization, Md3TextFieldState, Md3TextFormatter,
    Md3TextInputAction, Md3TextInputFormatter, digits_only, digits_only_editing, lowercase,
    lowercase_editing, uppercase, uppercase_editing,
};
pub use visual_sync::sync_text_field_visuals_system;

/// Marker resource making [`Md3TextInputsPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct Md3TextInputsRegistered;

/// Registers the live text input editing, native mirror, and visual
/// synchronisation systems.
///
/// The plugin only needs [`InputFocus`] and [`KeyboardInput`] messages; it
/// never requires a renderer, window, or asset server, so it runs under
/// `MinimalPlugins`.
#[derive(Debug, Default, Clone, Copy)]
pub struct Md3TextInputsPlugin;

impl Plugin for Md3TextInputsPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    #[allow(
        clippy::too_many_lines,
        reason = "single cohesive system-registration block for the text-input plugin chain"
    )]
    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<Md3TextInputsRegistered>() {
            return;
        }
        // WP-18/F-04: the autocomplete pane's pointer commits ride
        // upstream's ListBox click observer. `ListBoxPlugin` only
        // registers observers (no renderer/window), so — like the
        // foundation's guarded `ButtonPlugin` (WP-1) — it is added
        // unconditionally here rather than only under the full
        // Ui+Picking+Window condition in `Md3CorePlugin::finish`;
        // headless hosts driving `PointerClick` manually get the
        // same commit path. Guarded so hosts that already added it
        // (or add the core plugin first) never double-register.
        if !app.is_plugin_added::<bevy::ui_widgets::ListBoxPlugin>() {
            app.add_plugins(bevy::ui_widgets::ListBoxPlugin);
        }
        // Bevy `Ime` + synthesised-delta stores for the headless IME
        // drain (WP-5/T17), registered guarded so a live winit store
        // is never replaced.
        if !app
            .world()
            .contains_resource::<bevy::ecs::message::Messages<bevy::window::Ime>>()
        {
            app.add_message::<bevy::window::Ime>();
        }
        if !app
            .world()
            .contains_resource::<bevy::ecs::message::Messages<
                bevy_ui_foundation::TextEditingDeltaApplied,
            >>()
        {
            app.add_message::<bevy_ui_foundation::TextEditingDeltaApplied>();
        }
        // WP-9/T28: the a11y text-action handler reads Bevy's
        // `ActionRequest` stream; register its store guarded so
        // text-input-only hosts (without `UiFoundationPlugin`)
        // still dispatch instead of panicking on a missing store.
        if !app
            .world()
            .contains_resource::<bevy::ecs::message::Messages<bevy::a11y::ActionRequest>>()
        {
            app.add_message::<bevy::a11y::ActionRequest>();
        }
        // WP-A03/A03: the foundation's single native-editing probe
        // (aliased as `Md3NativeTextEditingEnabled`); refreshed again
        // in `finish` below against the final plugin set.
        bevy_ui_foundation::refresh_native_text_input_active(app);
        // WP-6/MAT-03: global tap-outside observers — registered
        // here so every host running the text-inputs plugin gets
        // `Md3TextFieldTapOutside`/`Md3TextFieldTapUpOutside` for
        // its focused fields without per-field wiring. Since
        // md-inputs WP-28-1/MAT-25 the tap-down observer also
        // applies Flutter's default unfocus (per-field
        // `unfocus_on_tap_outside`, desktop default on).
        app.add_observer(text_field_pointer::on_text_field_tap_outside)
            .add_observer(text_field_pointer::on_text_field_press_focus)
            .add_observer(text_field_pointer::on_text_field_tap_up_outside)
            // WP-28-1/F-19-Rest: outside presses on unrelated widgets
            // dismiss any open search view (the synthetic-event half of
            // Flutter's route barrier; real picking hits the barrier).
            .add_observer(search_panel::on_search_pointer_press_outside);
        app
            .init_resource::<bevy_ui_foundation::TextEditShortcutProfile>()
            .init_resource::<search_panel::Md3SearchViewRouteCounter>()
            .init_resource::<InputFocus>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<KeyboardInput>()
            .add_systems(
                Update,
                (
                    // Enabled markers first: the dedicated derivation
                    // refreshes the disabled markers and tab stops from
                    // `Md3TextFieldState::enabled`, and the keyboard/
                    // clear/native paths below gate on those markers —
                    // a runtime `enabled` flip must block input in the
                    // same frame.
                    sync_text_field_enabled_system,
                    // WP-22-5/F-03: after the foundation handler/
                    // shortcut passes so their frame-state marks are
                    // fresh on the polling path too.
                    handle_text_field_keyboard_system
                        .after(bevy_ui_foundation::handle_focus_keys_system)
                        .after(bevy_ui_foundation::handle_shortcuts_system)
                        // WP-29-1 text-edit ownership: the field consumes
                        // arrow keys (recording them in the shared frame
                        // state) before generic focus traversal / the
                        // foundation directional pass can step focus away.
                        .before(crate::core::a11y::handle_md3_keyboard_traversal_system)
                        .before(bevy_ui_foundation::handle_focus_directional_system),
                    sync_native_text_input_system,
                    bridge_ime_state_system,
                    // Visuals after the input mutations: typing, native
                    // projection, and the IME bridge edit the state in
                    // this chain, and the counter/display text must paint
                    // those edits in the same frame, not one frame late.
                    // The owner's focus flag must also be refreshed
                    // before the ring system samples it, because a
                    // native focus target only reaches the owner through
                    // this mapping.
                    sync_text_field_visuals_system
                        .after(crate::core::a11y::sync_focus_interaction_state_system)
                        .after(sync_theme_colors_system)
                        .before(crate::core::a11y::sync_focus_ring_system),
                    // Ring suppression follows the same resolved
                    // borders the visual sync just painted, ahead of
                    // the shared ring sync that reads the marker.
                    sync_text_field_focus_ring_system
                        .before(crate::core::a11y::sync_focus_ring_system),
                    sync_text_field_affixes_system,
                    sync_text_field_decoration_system,
                    form_field::sync_text_form_field_system,
                    // The clear actions read the refreshed focus/value state.
                    sync_clear_actions_system,
                    sync_search_bar_width_constraints_system,
                    sync_search_bar_disabled_system,
                    advance_text_field_long_press_system,
                    sync_search_view_system,
                    autocomplete::sync_autocomplete_system,
                    blink_text_field_caret_system,
                )
                    .chain(),
            )
            // Headless Bevy-`Ime` drain (WP-5/T17), registered after
            // the chain (its tuple is at arity) but ordered after the
            // keyboard dispatch so commits land after same-frame
            // keystrokes; native-owned widgets are gated inside.
            .add_systems(
                Update,
                drain_bevy_ime_system.after(handle_text_field_keyboard_system),
            )
            // WP-11/M02: anchored selection toolbar portals open
            // with their owner's selection (after the caret paint
            // pass settles the same frame's selection geometry).
            .add_systems(
                Update,
                selection::sync_md3_anchored_toolbars_system
                    .after(blink_text_field_caret_system),
            )
            // WP-9/T28: assistive-technology text actions land on
            // the controller states before the native-buffer push
            // in the chain above, so native hosts mirror them into
            // `EditableText` in the same frame.
            .add_systems(
                Update,
                handle_md3_text_action_requests.before(sync_native_text_input_system),
            )
            // Pull phase (WP-10/A-04): native edits land in `PostUpdate`
            // (`apply_text_edits` in `EditableTextSystems`); projecting them
            // right after keeps the controller state in the same frame,
            // ahead of the next `Update` push. Headless hosts have no
            // `TextPlugin` set registered and the system early-returns on
            // the probe, so registering it unconditionally is safe.
            .add_systems(
                PostUpdate,
                project_native_text_edits_system.after(bevy::text::EditableTextSystems),
            )
            .add_systems(
                PostUpdate,
                sync_autofill_secrets_system
                    .in_set(bevy_ui_foundation::AutofillSystems)
                    .after(project_native_text_edits_system),
            )
            // md-inputs WP-7/T09: headless single-line fields must
            // not also carry Bevy's native viewport reveal (the
            // render extraction would subtract it on top of the
            // Md3 scroll offset). Pin it to zero after the edit
            // application and the editable-text layout pass that
            // reveal it, so the pin is the last viewport write
            // before render extraction; native hosts early-return.
            .add_systems(
                PostUpdate,
                sync_headless_field_viewport_system
                    .after(bevy::text::EditableTextSystems)
                    .after(bevy::ui::UiSystems::PostLayout),
            )
            // The transition writes interpolated text colours, so it must run
            // after the token mirror and after the target-state visual sync.
            .add_systems(
                Update,
                (
                    animate_text_field_visuals_system
                        .after(sync_text_field_visuals_system)
                        .after(sync_theme_colors_system),
                    // The search-view fade writes `ThemeColorAlpha` values the
                    // theme sync applies; running after it keeps the fade from
                    // being overwritten in the same frame.
                    animate_search_view_system
                        .after(sync_search_view_system)
                        .after(sync_theme_colors_system),
                    animate_search_anchor_system.after(sync_theme_colors_system),
                    cleanup_search_view_barriers_system.after(animate_search_view_system),
                )
                    .chain(),
            )
            // Outlined label/notch geometry copies the container's
            // lerped border paint, so it runs after the transition.
            .add_systems(
                Update,
                outlined_sync::sync_outlined_text_field_system
                    .after(animate_text_field_visuals_system),
            );
        app.init_resource::<Md3TextInputsRegistered>();
    }

    /// Re-evaluates the native-editing probe against the final plugin set.
    ///
    /// `build` runs when this plugin is added, which is too early to know
    /// whether the host will still add `DefaultPlugins` (and thus
    /// `TextPlugin`/`TextInputPlugin`) afterwards — latching there
    /// permanently kept native editing disabled for such hosts. `finish`
    /// runs after every plugin is built, so the probe follows the final
    /// plugin set in either registration order.
    fn finish(&self, app: &mut App) {
        bevy_ui_foundation::refresh_native_text_input_active(app);
    }
}
