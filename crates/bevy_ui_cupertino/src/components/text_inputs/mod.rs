//! Cupertino text input components.
//!
//! Mirrors Flutter's `cupertino` text-entry family:
//!
//! * [`CupertinoTextField`] (`text_field.dart`) - the rounded hairline field
//!   with placeholder, prefix/suffix overlays, the four
//!   [`CupertinoOverlayVisibilityMode`] clear-button modes,
//!   read-only and disabled states.
//! * [`CupertinoTextFormFieldRow`] (`text_form_field_row.dart`) - the form-row
//!   wrapper with a leading label, static validator and inline error text,
//!   integrated with the shared [`FormFieldState`] primitive.
//! * [`CupertinoSearchTextField`] (`search_field.dart`) - the 36 dp,
//!   9 dp-radius `tertiarySystemFill` search bar with magnifier and clear icons.
//! * [`CupertinoTextSelectionToolbar`] (`text_selection_toolbar.dart`) - the
//!   floating Cut / Copy / Paste / Select All action bar anchored to a rect,
//!   auto-spawned/retired by the WP-23-11 lifecycle pass for live
//!   selections, with the desktop (macOS-style) variant in
//!   [`CupertinoDesktopTextSelectionToolbar`].
//!
//! Every widget is a headless-safe builder: it spawns plain `bevy_ui` nodes and
//! attaches observers, and the semantic events ([`CupertinoTextChanged`],
//! [`CupertinoSubmitted`], [`CupertinoTextSelectionAction`]) are Bevy
//! `EntityEvent`s that hosts (and the interaction driver) observe on the
//! emitting entity.
//!
//! Edit authority follows the installed pipeline (WP-11/A-03). The
//! value entity of every field carries Bevy's native
//! [`bevy::ui_widgets::TextInput`] widget (`#[require(EditableText)]`
//! upstream). When the host runs `TextPlugin` + `TextInputPlugin`, the
//! native `EditableText` is the live editor (keyboard, `IME`,
//! clipboard, pointer caret while its entity is focused) and
//! [`CupertinoTextFieldState`] is its controller projection — the
//! crate equivalent of Flutter's `TextEditingController`
//! (`editable_text.dart:231`): native edits pull into the state in
//! `PostUpdate` ([`project_native_text_edits_system`], after
//! `EditableTextSystems` applies them), programmatic controller
//! writes push into the buffer in `Update`
//! ([`sync_native_text_input_system`]) — ordered phases, no
//! same-frame tie-break — and the Cupertino keyboard engine then
//! only forwards `Enter` (submit) and undo/redo, which upstream
//! does not own. Secure fields keep the buffer masked and scrub
//! native `Copy`/`Cut` edits before application
//! ([`veto_secure_clipboard_edits_system`]). Without the native
//! pipeline (headless `MinimalPlugins` hosts) the state machine
//! itself is the editor through the same `TextEditCore`-backed
//! keyboard engine, and the sync system bridges both directions in
//! `Update`.
//!
//! Validators are the one builder-held closure: the form row stores
//! a cloneable `Arc<dyn Fn>` (WP-11/C59), with the static
//! [`CupertinoValidatorId`] presets and the free function
//! [`validate_text`] retained as the non-capturing alternatives.
//!
//! Host-IME surface, honestly bounded (WP-14/C52 step 6): Bevy has
//! no platform keyboard-type, autocorrect, dictation, suggestion,
//! spell-check, or keyboard-appearance switch (`Ime` carries
//! preedit/commit only), so `keyboard_type`/`autocorrect`/
//! `dictation` are stored host hints this crate never acts on
//! beyond the secure-field autocorrect gate; `enableSuggestions`,
//! `spellCheckConfiguration`, `keyboardAppearance` and
//! `enableInlinePrediction` have no builder at all rather than a
//! fake one. Wired for real (WP-14): the `inputFormatters` chain
//! and `textCapitalization` transform on insert in both paths,
//! `textInputAction` traversal, `selectAllOnFocus`, the
//! `scrollController` binding ([`CupertinoTextFieldScrollBinding`])
//! and the undo-history handle on the state (F7).

use bevy::app::{App, Plugin, PostUpdate, Update};
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::MessageReader;
use bevy::ecs::observer::On;
use bevy::ecs::query::{With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Query, Res, ResMut, SystemParam};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::Rot2;
use bevy::picking::Pickable;
use bevy::picking::events::PointerClick;
use bevy::prelude::EntityEvent;
use bevy::text::{FontSize, Justify, TextColor, TextFont, TextLayout};
use bevy::time::Time;
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, ComputedNode, Display, FlexDirection,
    JustifyContent, Node, PositionType, UiRect, UiTransform, Val, Val2,
};
use bevy::ui_widgets::Activate;
use bevy_ui_foundation::{EasingCurve, TimedCurve, UiOpacity};

use crate::foundation::{FormFieldNativeTextInputDelegated, FormFieldState};
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::icons::CupertinoIcon;
use crate::foundations::theme::{
    CupertinoBgColor, CupertinoTextColor, CupertinoTextDirection, CupertinoThemeData,
};
use crate::{f32_to_u32, u32_to_f32};

mod a11y_text_actions;
mod constants;
mod form_field;
mod keyboard;
mod native_projection;
mod search_field;
mod search_scroll;
mod state;
mod state_selection;
#[cfg(test)]
mod test_support;
mod text_field;
mod text_field_handles;
mod text_field_magnifier;
mod text_field_paint;
mod text_field_pointer;
mod text_field_scroll;
mod text_field_stack;
mod text_field_sync;
mod toolbar;
mod toolbar_lifecycle;

use self::a11y_text_actions::handle_cupertino_text_action_requests;
pub use self::constants::{
    CARET_BLINK_CYCLE_SECS, CARET_HEIGHT_BONUS_DP, CARET_HEIGHT_DP, CARET_WIDTH_DP,
    CLEAR_BUTTON_COLOR, SEARCH_FIELD_BORDER_RADIUS_DP, SEARCH_FIELD_HEIGHT_DP,
    SEARCH_FIELD_ICON_SIZE_DP, SEARCH_FIELD_MAX_PREFIX_ICON_SIZE_DP, SEARCH_FIELD_PADDING_X_DP,
    SEARCH_FIELD_PADDING_Y_DP, SEARCH_FIELD_PREFIX_INSET_DP, SEARCH_FIELD_SUFFIX_INSET_DP,
    TEXT_FIELD_BACKGROUND_COLOR, TEXT_FIELD_BORDER_COLOR, TEXT_FIELD_BORDER_RADIUS_DP,
    TEXT_FIELD_BORDER_WIDTH_DP, TEXT_FIELD_CLEAR_BUTTON_PADDING_DP, TEXT_FIELD_CLEAR_ICON_SIZE_DP,
    TEXT_FIELD_DISABLED_BACKGROUND_COLOR, TEXT_FIELD_FONT_SIZE_DP, TEXT_FIELD_LINE_HEIGHT_FACTOR,
    TEXT_FIELD_MIN_HEIGHT_DP, TEXT_FIELD_PADDING_DP, TEXT_FIELD_PREFIX_BOX_DP,
    TEXT_MAGNIFIER_ABOVE_FOCAL_POINT_DP, TEXT_MAGNIFIER_BORDER_WIDTH_DP,
    TEXT_MAGNIFIER_DRAG_ANIMATION_SECS, TEXT_MAGNIFIER_DRAG_RESISTANCE,
    TEXT_MAGNIFIER_ELLIPSE_RADIUS_X_DP, TEXT_MAGNIFIER_ELLIPSE_RADIUS_Y_DP,
    TEXT_MAGNIFIER_HEIGHT_DP, TEXT_MAGNIFIER_HIDE_BELOW_THRESHOLD_DP,
    TEXT_MAGNIFIER_HORIZONTAL_EDGE_PADDING_DP, TEXT_MAGNIFIER_IN_OUT_ANIMATION_SECS,
    TEXT_MAGNIFIER_WIDTH_DP, TEXT_SELECTION_DESKTOP_TOOLBAR_BACKGROUND_COLOR,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BLUR_SIGMA, TEXT_SELECTION_DESKTOP_TOOLBAR_BORDER_COLOR,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_FONT_SIZE_DP,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_BOTTOM_DP,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_TOP_DP,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_X_DP,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PRESSED_OPACITY,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_RADIUS_DP, TEXT_SELECTION_DESKTOP_TOOLBAR_PADDING_DP,
    TEXT_SELECTION_DESKTOP_TOOLBAR_RADIUS_DP, TEXT_SELECTION_DESKTOP_TOOLBAR_SATURATION_BOOST,
    TEXT_SELECTION_DESKTOP_TOOLBAR_SCREEN_PADDING_DP, TEXT_SELECTION_DESKTOP_TOOLBAR_SHADOW_COLOR,
    TEXT_SELECTION_DESKTOP_TOOLBAR_WIDTH_DP, TEXT_SELECTION_HANDLE_HALF_STROKE_DP,
    TEXT_SELECTION_HANDLE_OVERLAP_DP, TEXT_SELECTION_HANDLE_RADIUS_DP,
    TEXT_SELECTION_HIGHLIGHT_ALPHA, TEXT_SELECTION_TOOLBAR_ANCHOR_GAP_DP,
    TEXT_SELECTION_TOOLBAR_ARROW_HEIGHT_DP, TEXT_SELECTION_TOOLBAR_BACKGROUND_COLOR,
    TEXT_SELECTION_TOOLBAR_BUTTON_HEIGHT_DP, TEXT_SELECTION_TOOLBAR_BUTTON_PADDING_X_DP,
    TEXT_SELECTION_TOOLBAR_BUTTON_PADDING_Y_DP, TEXT_SELECTION_TOOLBAR_DIVIDER_COLOR,
    TEXT_SELECTION_TOOLBAR_ENTRY_SCALE, TEXT_SELECTION_TOOLBAR_FONT_SIZE_DP,
    TEXT_SELECTION_TOOLBAR_LETTER_SPACING_DP, TEXT_SELECTION_TOOLBAR_PRESSED_COLOR,
    TEXT_SELECTION_TOOLBAR_RADIUS_DP, TEXT_SELECTION_TOOLBAR_SCREEN_PADDING_DP,
    TEXT_SELECTION_TOOLBAR_TEXT_COLOR, TEXT_SELECTION_TOOLBAR_TRANSITION_SECS, hairline_width_dp,
    ios_caret_opacity_at, solved_alpha_on_backdrop, solved_exact_on_backdrop,
};
use self::form_field::on_text_submitted_validate;
pub use self::form_field::{
    CupertinoTextFormFieldErrorText, CupertinoTextFormFieldOrder, CupertinoTextFormFieldRow,
    CupertinoTextFormFieldRowState, CupertinoTextFormFieldSaved, CupertinoValidatorId,
    sync_text_form_fields_system, validate_text,
};
pub use self::keyboard::handle_text_input_keyboard_system;
use self::native_projection::sync_autofill_secrets_system;
pub use self::native_projection::{
    CupertinoNativeTextInput, project_native_text_edits_system, sync_native_text_input_system,
    veto_secure_clipboard_edits_system,
};
/// Whether Bevy's native `EditableText` pipeline is installed.
///
/// WP-A03/A03: a compatibility alias for the foundation's single
/// probe resource ([`bevy_ui_foundation::NativeTextInputActive`]) —
/// the Cupertino plugin refreshes that one latch through
/// [`bevy_ui_foundation::refresh_native_text_input_active`] instead
/// of re-probing `TextPlugin && TextInputPlugin` itself. Prefer the
/// foundation name in new code; the alias keeps existing hosts (and
/// their `resource::<CupertinoNativeTextEditingEnabled>()` reads)
/// working.
pub type CupertinoNativeTextEditingEnabled = bevy_ui_foundation::NativeTextInputActive;
pub use self::search_field::{
    CupertinoSearchSuffixTapBehavior, CupertinoSearchTextField, CupertinoSearchTextFieldIcon,
    CupertinoSearchTextFieldRoot,
};
pub use self::search_scroll::{
    CupertinoSearchScrollLink, SEARCH_SCROLL_FADE_THRESHOLD, search_scroll_fade_extent,
    sync_search_scroll_fade_system,
};
pub use self::state::{
    CupertinoClearButtonMode, CupertinoEditingComplete, CupertinoKeyboardType,
    CupertinoOverlayVisibilityMode, CupertinoSearchSuffixTapped, CupertinoSubmitted,
    CupertinoTapOutside, CupertinoTextAlign, CupertinoTextCapitalization, CupertinoTextChanged,
    CupertinoTextFieldState, CupertinoTextInputAction, CupertinoTextSelectionAction,
    CupertinoTextSelectionActionKind,
};
use self::text_field::{
    CLEAR_BUTTON_ACCESSIBILITY_LABEL, CupertinoTextFieldAccessibilityLabel,
    CupertinoTextFieldAutofocusRequest, CupertinoTextFieldLocalizedClearLabel,
    on_text_field_activate, on_text_field_click, spawn_clear_button, spawn_text_node,
    text_field_semantics, text_justify,
};
pub use self::text_field::{
    CupertinoTextField, CupertinoTextFieldBorderWidth, CupertinoTextFieldCaret,
    CupertinoTextFieldClearButton, CupertinoTextFieldPlaceholderText, CupertinoTextFieldPrefixText,
    CupertinoTextFieldRoot, CupertinoTextFieldSuffixText, CupertinoTextFieldSurface,
    CupertinoTextFieldValueText, CupertinoTextFormFieldLink,
};
pub use self::text_field_handles::{
    CupertinoSelectionHandleKind, CupertinoTextFieldSelectionHandle,
    CupertinoTextFieldSelectionHandlePart, cupertino_selection_handle_insets,
    cupertino_selection_handle_size,
};
pub use self::text_field_magnifier::{
    CupertinoTextMagnifier, CupertinoTextMagnifierContent, cupertino_magnifier_focal_adjustment_y,
    cupertino_magnifier_focal_point, cupertino_magnifier_in_out_translation_y,
    cupertino_magnifier_lens_center_y, cupertino_magnifier_position,
    cupertino_magnifier_should_hide,
};
use self::text_field_pointer::{
    on_text_field_magnifier_cancel, on_text_field_magnifier_drag_end, on_text_field_pointer_drag,
    on_text_field_pointer_press, on_text_field_secondary_press, on_text_field_tap_outside,
};
use self::text_field_scroll::sync_text_field_caret_scroll_system;
pub use self::text_field_stack::{
    CupertinoTextFieldScrollBinding, CupertinoTextFieldScrollView, CupertinoTextFieldStack,
    CupertinoTextFieldUndoController,
};
pub use self::text_field_sync::{
    sync_text_field_accessibility_system, sync_text_field_visuals_system,
};
pub use self::toolbar::{
    CupertinoTextSelectionToolbar, CupertinoTextSelectionToolbarButton,
    CupertinoTextSelectionToolbarButtonState, CupertinoTextSelectionToolbarDivider,
    CupertinoTextSelectionToolbarRoot, CupertinoTextSelectionToolbarState,
    step_text_field_carets_system, step_text_selection_toolbars_system,
};
pub use self::toolbar_lifecycle::{
    CupertinoDesktopTextSelectionMenuOpen, CupertinoDesktopTextSelectionToolbar,
    CupertinoTextSelectionFormFactor, CupertinoTextSelectionToolbarAuto,
    CupertinoTextSelectionToolbarDismissed, cupertino_desktop_toolbar_origin,
    cupertino_desktop_toolbar_saturation_matrix, cupertino_text_selection_toolbar_should_show,
    sync_text_selection_toolbar_lifecycle_system,
};

// ---------------------------------------------------------------------------
// Plugin
// ---------------------------------------------------------------------------

/// Marker making [`CupertinoTextInputsPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct CupertinoTextInputsRegistered;

/// Registers the Cupertino text input observers and systems.
///
/// Initialises [`InputFocus`], the `KeyboardInput` message buffer, and the
/// Cupertino theme when the host has not provided them, so the plugin runs
/// under `MinimalPlugins` without a window, renderer, or asset server.
/// Also registers Bevy's `ButtonPlugin` when the host has not (the
/// navigation plugin's guard pattern), which the selection-toolbar
/// buttons' `Activate` delivery depends on. The native-editing probe
/// ([`CupertinoNativeTextEditingEnabled`]) is evaluated here and again
/// in `finish`, so hosts that add `TextPlugin`/`TextInputPlugin`
/// (directly or via `DefaultPlugins`) after this plugin still end up
/// with the native editor live (WP-11/A-03, the WP-1/A-02 latch fix
/// applied to Cupertino).
#[derive(Default)]
pub struct CupertinoTextInputsPlugin;

impl Plugin for CupertinoTextInputsPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app
            .world()
            .contains_resource::<CupertinoTextInputsRegistered>()
        {
            return;
        }
        if !app.is_plugin_added::<bevy::ui_widgets::ButtonPlugin>() {
            app.add_plugins(bevy::ui_widgets::ButtonPlugin);
        }
        // Synthesised IME-commit deltas (found-text-input WP-5/T17),
        // registered guarded so a live store is never replaced.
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
        // (aliased as `CupertinoNativeTextEditingEnabled`), refreshed
        // again in `finish` against the final plugin set.
        bevy_ui_foundation::refresh_native_text_input_active(app);
        app.init_resource::<InputFocus>()
            .init_resource::<bevy_ui_foundation::TextEditShortcutProfile>()
            .init_resource::<CupertinoThemeData>()
            .add_message::<KeyboardInput>()
            .add_observer(on_text_submitted_validate)
            // WP-14/C52: global press observer emitting
            // `CupertinoTapOutside` for the focused field only
            // (notification; never a focus move of its own).
            .add_observer(on_text_field_tap_outside)
            // Two chained groups (an 8-tuple exceeds Bevy's chain
            // arity): the editing pass first — keyboard dispatch,
            // then the native push/bridge, so a same-frame state edit
            // mirrors into the buffer before the visual passes read
            // the state — then the remaining passes after it.
            .add_systems(
                Update,
                (
                    // WP-22-5/F-03: after the foundation handler/
                    // shortcut passes so their frame-state marks are
                    // fresh on the polling path too.
                    handle_text_input_keyboard_system
                        .after(bevy_ui_foundation::handle_focus_keys_system)
                        .after(bevy_ui_foundation::handle_shortcuts_system)
                        // WP-29-1 text-edit ownership: the field consumes
                        // arrow keys (recording them in the shared frame
                        // state) before generic Tab/arrow focus traversal /
                        // the foundation directional pass can step focus.
                        .before(crate::handle_cupertino_tab_fallback_system)
                        .before(bevy_ui_foundation::handle_focus_directional_system),
                    sync_native_text_input_system,
                )
                    .chain(),
            )
            // WP-9/T28: assistive-technology text actions land on
            // the controller states before the native-buffer push
            // above, so native hosts mirror them into
            // `EditableText` in the same frame.
            .add_systems(
                Update,
                handle_cupertino_text_action_requests.before(sync_native_text_input_system),
            )
            .add_systems(
                Update,
                (
                    sync_text_form_fields_system,
                    sync_text_field_visuals_system,
                    sync_text_field_accessibility_system,
                    step_text_field_carets_system,
                    sync_search_scroll_fade_system,
                    sync_text_field_caret_scroll_system,
                    // WP-23-11/CUP-07: spawn/retire the auto
                    // selection toolbar from the live selection
                    // before its fade step runs.
                    sync_text_selection_toolbar_lifecycle_system,
                    step_text_selection_toolbars_system,
                )
                    .chain()
                    .after(sync_native_text_input_system)
                    // Colour bindings written here show in the same frame.
                    .before(crate::foundations::theme::sync_cupertino_theme_colors_system)
                    // Toolbar/label/caret colours written above must be
                    // visible to the same frame's opacity propagation
                    // (deterministic order on single- and multi-threaded
                    // executors alike).
                    .before(bevy_ui_foundation::OpacityPropagationSet),
            )
            // Secure veto (WP-11/A-03): scrub queued native Copy/Cut
            // edits on secure buffers immediately before upstream
            // applies them. Headless hosts have no
            // `EditableTextSystems` set registered; ordering against
            // it is still accepted and the veto is inert without
            // queued native edits.
            .add_systems(
                PostUpdate,
                veto_secure_clipboard_edits_system.before(bevy::text::EditableTextSystems),
            )
            // Pull phase (WP-11/A-03): native edits land in PostUpdate
            // (`apply_text_edits` in `EditableTextSystems`);
            // projecting them right after keeps the controller state
            // in the same frame, ahead of the next Update push.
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
            .init_resource::<CupertinoTextInputsRegistered>();
    }

    /// Re-evaluates the native-editing probe against the final plugin set.
    ///
    /// `build` runs when this plugin is added, which is too early to
    /// know whether the host will still add `TextPlugin` /
    /// `TextInputPlugin` afterwards — latching there permanently
    /// disabled native editing for such hosts. `finish` runs after
    /// every plugin is built, so the probe follows the final plugin
    /// set in either registration order (mirrors the Md3 WP-1 fix).
    fn finish(&self, app: &mut App) {
        bevy_ui_foundation::refresh_native_text_input_active(app);
    }
}
