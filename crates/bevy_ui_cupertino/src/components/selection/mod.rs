//! Cupertino selection and control widgets.
//!
//! Mirrors Flutter's `cupertino/switch.dart`, `checkbox.dart`, `radio.dart`,
//! `slider.dart`, `segmented_control.dart`, `sliding_segmented_control.dart`,
//! and `menu_anchor.dart`:
//!
//! * [`CupertinoSwitch`] - 59x39 dp `iOS` switch with a 51x31 dp track, a 28 dp
//!   white thumb that stretches 7 dp towards the target edge while held, and
//!   tap plus horizontal drag (mirrored in RTL). Emits
//!   [`CupertinoSwitchChanged`].
//! * [`CupertinoCheckbox`] - 14x14 dp rounded-square checkbox with a 4 dp
//!   radius inside a 44 dp tap target, tri-state values, and configurable
//!   active/check/fill colours. Emits [`CupertinoCheckboxChanged`].
//! * [`CupertinoRadio`] - 18x18 dp circular radio with an optional `macOS`
//!   checkmark style. Emits [`CupertinoRadioChanged`].
//! * [`CupertinoSlider`] - 28 dp elevated thumb, 2 dp track, blue active fill,
//!   continuous and discrete (`divisions`) values, pointer drag, track click,
//!   and keyboard arrows. Emits [`CupertinoSliderChanged`].
//! * [`CupertinoSegmentedControl`] - classic bordered `iOS` segmented control.
//! * [`CupertinoSlidingSegmentedControl`] - rounded pill track with a sliding
//!   elevated thumb driven by a critically damped spring (stiffness
//!   503.551, damping 44.8799), following drags directly and committing on
//!   release. Both segmented controls emit [`CupertinoSegmentedChanged`].
//! * [`CupertinoMenuAnchor`] - anchored `iOS` popover menu built on the
//!   [`OverlayPortal`] primitive. Selecting an item emits
//!   [`CupertinoMenuSelected`].
//!
//! Every widget follows the same shape: a builder struct with chainable
//! configuration and a [`spawn`](CupertinoSwitch::spawn) method that inserts the
//! visual tree, the interaction state, and the entity observers.
//!
//! Semantic colours go through the `CupertinoBgColor`, `CupertinoBorderColor`,
//! and `CupertinoTextColor` foundations bindings so a runtime theme change
//! re-resolves them; disabled widgets carry `InteractionDisabled` and never
//! emit an event.
//!
//! [`CupertinoSelectionPlugin`] registers the animation and keyboard systems.
//! The whole module runs headless under `MinimalPlugins` without a renderer,
//! window, or asset server.

mod checkbox;
mod checkbox_paint;
mod menu;
mod radio;
mod segmented;
mod segmented_observers;
mod segmented_paint;
mod segmented_shared;
mod shared;
mod slider;
mod sliding_segmented;
mod switch;
mod switch_drag;
mod switch_visuals;
#[cfg(test)]
mod test_support;
mod width_sync;

pub use self::checkbox::{
    CHECKBOX_BORDER_DP, CHECKBOX_DEFAULT_ACTIVE_COLOR, CHECKBOX_DEFAULT_BORDER_COLOR,
    CHECKBOX_DEFAULT_CHECK_COLOR, CHECKBOX_DISABLED_BORDER_COLOR, CHECKBOX_DISABLED_CHECK_COLOR,
    CHECKBOX_FOCUS_HALO_INFLATE_DP, CHECKBOX_GLYPH_DP, CHECKBOX_PRESSED_OVERLAY_OPACITY,
    CHECKBOX_RADIUS_DP, CHECKBOX_SIZE_DP, CHECKBOX_STROKE_DP, CHECKBOX_TAP_TARGET_DP,
    CupertinoCheckbox, CupertinoCheckboxChanged, CupertinoCheckboxFillColor,
    CupertinoCheckboxState, CupertinoStateColor, CupertinoStateNumber, CupertinoStateProperty,
    CupertinoWidgetStates, checkbox_tap_target_dp,
};
pub use self::menu::{
    CupertinoMenuAnchor, CupertinoMenuAnchorState, CupertinoMenuCheckGlyph, CupertinoMenuOwner,
    CupertinoMenuSelected, MENU_ANCHOR_FORWARD_DAMPING, MENU_ANCHOR_FORWARD_DURATION_SECS,
    MENU_ANCHOR_FORWARD_STIFFNESS, MENU_ANCHOR_REVERSE_DAMPING, MENU_ANCHOR_REVERSE_DURATION_SECS,
    MENU_ANCHOR_REVERSE_STIFFNESS, MENU_ATTACHMENT_OFFSET_DP, MENU_DEFAULT_WIDTH_DP, MENU_FONT_DP,
    MENU_ITEM_HEIGHT_DP, MENU_ITEM_LETTER_SPACING_DP, MENU_ITEM_TEXT_COLOR,
    MENU_LARGE_TEXT_MIN_NORMALIZED, MENU_OVERLAY_PADDING_DP, MENU_PANEL_PADDING_DP,
    MENU_PANEL_RADIUS_DP, MENU_TABLET_WIDTH_THRESHOLD_DP, MENU_TRIGGER_HEIGHT_DP,
    MENU_TYPE_AHEAD_TIMEOUT_SECS, MENU_WIDTH_IOS_ACCESSIBLE_DP, MENU_WIDTH_IPAD_ACCESSIBLE_DP,
    MENU_WIDTH_IPAD_DP, cupertino_menu_large_text_enabled, cupertino_menu_width_dp,
};
pub use self::radio::{
    CupertinoRadio, CupertinoRadioChanged, CupertinoRadioGroup, CupertinoRadioGroupState,
    CupertinoRadioState, RADIO_BORDER_DP, RADIO_CHECKMARK_DP, RADIO_DEFAULT_ACTIVE_COLOR,
    RADIO_DEFAULT_BORDER_COLOR, RADIO_DEFAULT_FILL_COLOR, RADIO_DISABLED_BORDER_COLOR,
    RADIO_DISABLED_FILL_COLOR, RADIO_DOT_DP, RADIO_FOCUS_HALO_STROKE_WIDTH_DP,
    RADIO_OUTER_DIAMETER_DP, RADIO_OUTER_RADIUS_DP, RADIO_PRESSED_OVERLAY_OPACITY, RADIO_SIZE_DP,
};
pub use self::segmented::{
    CupertinoSegmentFade, CupertinoSegmentedChanged, CupertinoSegmentedControl,
    CupertinoSegmentedControlState, SEGMENTED_CONTROL_BORDER_DP,
    SEGMENTED_CONTROL_DISABLED_TEXT_COLOR, SEGMENTED_CONTROL_FADE_SECS, SEGMENTED_CONTROL_FONT_DP,
    SEGMENTED_CONTROL_MIN_HEIGHT_DP, SEGMENTED_CONTROL_PADDING_DP, SEGMENTED_CONTROL_RADIUS_DP,
};
pub(crate) use self::shared::pointer_local;
pub use self::shared::{CupertinoControlPart, TOGGLEABLE_ANIMATION_SECS};
// `reduced_motion` is not re-exported here: the single implementation in
// `crate::components::shared` is the canonical path for every group.
pub use self::slider::{
    CupertinoSlider, CupertinoSliderChangeEnded, CupertinoSliderChangeStarted,
    CupertinoSliderChanged, CupertinoSliderState, SLIDER_DEFAULT_WIDTH_DP,
    SLIDER_DISCRETE_ANIMATION_SECS, SLIDER_HEIGHT_DP, SLIDER_KEYBOARD_ADJUSTMENT_UNIT,
    SLIDER_PADDING_DP, SLIDER_THUMB_DIAMETER_DP, SLIDER_TRACK_HEIGHT_DP,
    SLIDER_VELOCITY_THRESHOLD_EXTENTS_PER_SEC,
};
pub use self::sliding_segmented::{
    CupertinoSlidingSegmentedControl, CupertinoSlidingSegmentedControlState,
    SLIDING_SEGMENTED_ANIMATION_SECS, SLIDING_SEGMENTED_CONTENT_PRESSED_MIN_OPACITY,
    SLIDING_SEGMENTED_DEFAULT_THUMB_COLOR, SLIDING_SEGMENTED_DEFAULT_WIDTH_DP,
    SLIDING_SEGMENTED_DISABLED_CONTENT_COLOR, SLIDING_SEGMENTED_FONT_DP,
    SLIDING_SEGMENTED_FONT_WEIGHT, SLIDING_SEGMENTED_HIGHLIGHTED_FONT_WEIGHT,
    SLIDING_SEGMENTED_MIN_HEIGHT_DP, SLIDING_SEGMENTED_MIN_PADDING_DP,
    SLIDING_SEGMENTED_MOMENTARY_MAX_SCALE, SLIDING_SEGMENTED_OPACITY_ANIMATION_SECS,
    SLIDING_SEGMENTED_PADDING_DP, SLIDING_SEGMENTED_PRESSED_SCALE, SLIDING_SEGMENTED_RADIUS_DP,
    SLIDING_SEGMENTED_SEPARATOR_COLOR, SLIDING_SEGMENTED_SEPARATOR_INSET_DP,
    SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP, SLIDING_SEGMENTED_SPRING_DAMPING,
    SLIDING_SEGMENTED_SPRING_STIFFNESS, SLIDING_SEGMENTED_THUMB_INSET_DP,
    SLIDING_SEGMENTED_THUMB_RADIUS_DP, SLIDING_SEGMENTED_TOUCH_Y_DISTANCE_THRESHOLD,
    SLIDING_SEGMENTED_VERTICAL_PADDING_DP, SLIDING_SEGMENTED_WEIGHT_ANIMATION_SECS,
    SlidingSegmentMeasureProbe, SlidingSegmentPulse, SlidingSegmentThumbSpring,
    sliding_segment_momentary_pulse,
};
pub use self::switch::{
    CupertinoSwitch, CupertinoSwitchChanged, CupertinoSwitchState, SWITCH_ANIMATION_SECS,
    SWITCH_DRAG_COMMIT_FRACTION, SWITCH_DRAG_REVERSE_FRACTION, SWITCH_FOCUS_HALO_INFLATE_DP,
    SWITCH_HEIGHT_DP, SWITCH_INACTIVE_TRACK, SWITCH_REACTION_SECS, SWITCH_THUMB_BORDER_COLOR,
    SWITCH_THUMB_BORDER_DP, SWITCH_THUMB_DIAMETER_DP, SWITCH_THUMB_INSET_DP,
    SWITCH_THUMB_STRETCH_DP, SWITCH_THUMB_STRETCHED_DIAMETER_DP, SWITCH_TRACK_HEIGHT_DP,
    SWITCH_TRACK_OFFSET_DP, SWITCH_TRACK_WIDTH_DP, SWITCH_WIDTH_DP, switch_active_track_color,
    switch_thumb_color_at, switch_thumb_geometry, switch_track_color_at,
};
pub use self::switch_visuals::{
    CupertinoSwitchThumbIcon, SWITCH_DEFAULT_OUTLINE_WIDTH_DP, SWITCH_OFF_LABEL_COLOR,
    SWITCH_OFF_LABEL_PADDING_DP, SWITCH_OFF_LABEL_SIZE_DP, SWITCH_ON_LABEL_COLOR,
    SWITCH_ON_LABEL_HEIGHT_DP, SWITCH_ON_LABEL_PADDING_DP, SWITCH_ON_LABEL_WIDTH_DP,
    SWITCH_THUMB_ICON_COLOR, SWITCH_THUMB_ICON_SIZE_DP,
};

use bevy::app::{App, Plugin, Update};
use bevy::ecs::message::Messages;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::InputFocus;
use bevy::picking::hover::PointerCaptureMap;
use bevy::ui::UiScale;
use bevy::ui_widgets::{CheckboxPlugin, MenuPlugin, RadioGroupPlugin, SliderPlugin};

#[allow(
    unused_imports,
    reason = "`OverlayPortal` is named only by the module doc link at the top of this file"
)]
use crate::foundation::{OverlayPortal, handle_overlay_escape_system};
use crate::foundations::theme::sync_cupertino_theme_colors_system;

/// Marker resource making [`CupertinoSelectionPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct CupertinoSelectionRegistered;

/// Registers the Cupertino selection and control widgets.
///
/// Adds the switch and sliding-thumb animation systems, the slider
/// keyboard handler, and the menu `Escape` handler. The plugin is
/// idempotent.
///
/// Portal positioning for anchored menus is registered by the
/// foundation layer's `register_interaction_primitives` (via
/// `UiFoundationPlugin` or `CupertinoActionsPlugin`), not here:
/// registering it again would run it twice per frame without the
/// ordering edges of the first registration.
///
/// Hosts still add `bevy_ui_widgets::ButtonPlugin` (or `DefaultPlugins`)
/// for pointer and Enter/Space activation of the underlying button
/// widgets.
///
/// Also registers Bevy's `SliderPlugin`, guarded by `is_plugin_added`
/// because `SliderPlugin` is unique and Bevy panics on a duplicate add.
/// It also initializes the `UiScale`/`PointerCaptureMap` resources its
/// observers require.
///
/// Slider keyboard input arrives as `FocusedInput<KeyboardInput>` from
/// `InputDispatchPlugin` (registered by the full
/// [`CupertinoPlugin`](crate::CupertinoPlugin) bundle when `InputPlugin`
/// is present, or by the host, before *or* after this plugin).
///
/// Bevy's slider observer owns `ArrowLeft`/`ArrowRight`/`Home`/`End` and
/// the slider's entity observer owns `ArrowUp`/`ArrowDown`/`PageUp`/
/// `PageDown`, so no key ever steps twice and no runtime dispatch probe
/// is needed.
///
/// Do not add `bevy_ui_widgets::slider_self_update` for Cupertino
/// sliders: the slider's own `ValueChange` observer performs the
/// mirrored, quantized write-back, per the foundation `ControlledSync`
/// bridge contract.
///
/// Bevy's `Slider` component stays mounted on the inner track entity in
/// both directions; RTL is a value-space mirror at the observer boundary,
/// not a component gate (see `slider::rtl`).
///
/// Also registers Bevy's `CheckboxPlugin`, guarded by
/// `is_plugin_added` for the same uniqueness reason: `CheckboxPlugin`
/// does not override `is_unique`, so a duplicate add panics. Hosts that
/// already added it via `UiWidgetsPlugins`/`DefaultPlugins` keep theirs
/// and must not add it again afterwards.
///
/// No extra resources are needed: its observers take `InputFocus`
/// optionally.
///
/// While a spawned checkbox carries Bevy's `Checkbox` component, Bevy
/// owns click and `Space`/`Enter` activation (its `ValueChange<bool>`
/// proposals advance the Cupertino tri-state exactly once).
///
/// The root carries no `Button`, so `ButtonPlugin` emits no duplicate
/// `Activate` and Cupertino's `Activate` observer serves semantic/host
/// activation (including accessibility `Click` requests) on the same
/// entities.
///
/// Do not add `bevy_ui_widgets::checkbox_self_update` for Cupertino
/// checkboxes: the checkbox's own `ValueChange` observer performs the
/// corrected write-back.
///
/// Unlike the slider, keyboard delegation needs no runtime dispatch
/// probe: Bevy fully owns `Space`/`Enter` via focused-input dispatch, and
/// Cupertino keeps no checkbox keyboard path to fall back.
///
/// Also registers Bevy's `MenuPlugin`, guarded by `is_plugin_added` for
/// the same uniqueness reason (WP-25-7/F-11). `MenuPlugin` does not
/// override `is_unique` either, and `Md3CorePlugin` registers it
/// headless-safe the same way.
///
/// The Cupertino menu anchor composes on it: the panel carries
/// `MenuPopup`, rows carry only `UiMenuItem`, and a panel-local
/// `On<MenuEvent>` bridge applies selection/close to the anchor state.
///
/// The native plugin owns arrow/Home/End navigation, Enter/Space/click
/// activation, Escape and focus-loss close; Cupertino keeps only paint,
/// springs, swipe-enter haptics and type-ahead locally.
///
/// `InputFocus` is initialized here because the native menu systems
/// require the resource (no-op when the host already supplied it, e.g.
/// via `InputFocusPlugin`).
#[derive(Default)]
pub struct CupertinoSelectionPlugin;

impl Plugin for CupertinoSelectionPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app
            .world()
            .contains_resource::<CupertinoSelectionRegistered>()
        {
            return;
        }
        // Focused-input dispatch reads `KeyboardInput` messages; register
        // the message in headless apps that do not add `InputPlugin` so a
        // host-added `InputDispatchPlugin` has a store to read.
        if !app.world().contains_resource::<Messages<KeyboardInput>>() {
            app.add_message::<KeyboardInput>();
        }
        // Bevy slider behavior. `SliderPlugin` is unique:
        // Bevy panics when the same plugin type is added twice, so hosts
        // that already added it via `UiWidgetsPlugins`/`DefaultPlugins`
        // keep theirs and hosts that add it afterwards must not — see the
        // plugin docs. Its press/drag observers require `UiScale` and
        // `PointerCaptureMap`, which minimal/headless hosts may lack, so
        // initialize both (no-ops when the host already supplied them).
        if !app.is_plugin_added::<SliderPlugin>() {
            app.add_plugins(SliderPlugin);
        }
        // Bevy checkbox behavior. `CheckboxPlugin` is unique the same way
        // (default `is_unique`, no override in `bevy_ui_widgets` 0.20.1):
        // guard with `is_plugin_added` so hosts that already added it via
        // `UiWidgetsPlugins`/`DefaultPlugins` keep theirs.
        if !app.is_plugin_added::<CheckboxPlugin>() {
            app.add_plugins(CheckboxPlugin);
        }
        // Bevy radio-group behavior. `RadioGroupPlugin` is unique the same
        // way (default `is_unique`): guard with `is_plugin_added` so hosts
        // that already added it via `UiWidgetsPlugins`/`DefaultPlugins`
        // keep theirs. While a spawned radio carries Bevy's `RadioButton`
        // component, Bevy owns click and `Space`/`Enter` activation plus
        // group arrow keys (its `ValueChange<Entity>` proposals are applied
        // by the radio group observer exactly once; see `radio.rs`). Do not
        // add `bevy_ui_widgets::radio_self_update` for Cupertino radios (the
        // group observer performs the corrected `Checked` write-back).
        if !app.is_plugin_added::<RadioGroupPlugin>() {
            app.add_plugins(RadioGroupPlugin);
        }
        // Bevy menu behavior (WP-25-7/F-11): unique the same way, so
        // guard with `is_plugin_added`. Headless-safe like the Md3
        // registration (observer-only uptake plus PostUpdate focus
        // systems over `MenuPopup` queries); the native systems
        // require the `InputFocus` resource, initialized below.
        if !app.is_plugin_added::<MenuPlugin>() {
            app.add_plugins(MenuPlugin);
        }
        app.init_resource::<InputFocus>();
        app.init_resource::<UiScale>()
            .init_resource::<PointerCaptureMap>();
        app.add_systems(
            Update,
            (
                // Escape rides the foundation portal handler
                // (`dismiss_on_escape: true`); the menu step/sync
                // translate the hide into the reverse close. The
                // explicit edges keep that translation in the same
                // frame the handler hid the portal (the context-menu
                // pattern in `components::actions`): without them the
                // scheduler may run the handler last, re-hiding the
                // portal the step just re-showed for its reverse run.
                menu::sync_cupertino_menu_anchor_system.after(handle_overlay_escape_system),
                menu::sync_cupertino_menu_size_system,
                width_sync::sync_cupertino_control_width_system,
                switch::step_cupertino_switch_system,
                checkbox::step_cupertino_checkbox_system,
                checkbox::sync_cupertino_checkbox_bevy_system,
                radio::step_cupertino_radio_system,
                radio::sync_cupertino_radio_bevy_system,
                slider::step_cupertino_slider_system,
                slider::sync_cupertino_slider_bevy_system,
                segmented::step_cupertino_classic_segment_system,
                sliding_segmented::step_cupertino_sliding_segment_system,
                menu::step_cupertino_menu_anchor_system.after(handle_overlay_escape_system),
            )
                // The widgets write colour bindings, so this order shows
                // a new colour in the same frame.
                .before(sync_cupertino_theme_colors_system),
        );
        app.init_resource::<CupertinoSelectionRegistered>();
    }
}
