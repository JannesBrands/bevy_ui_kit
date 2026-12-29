//! CUP-01 `CupertinoSwitch` extras tests (wave-31 parity): in-track
//! on/off labels, state-resolved track outline, state-resolved thumb
//! icon, widget-state resolution, and hover/focus repaint.
//!
//! Flutter reference throughout is `cupertino/switch.dart`:
//! `onLabelColor`/`offLabelColor` (`:687-692`), `trackOutlineColor`
//! (`:320`), `trackOutlineWidth` (`:331-353`), and `thumbIcon`
//! (`:355-383`).

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use super::helpers::switch_state;
use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::input_focus::{AutoFocus, FocusCause, InputFocus};
use bevy::picking::cursor::EntityCursor;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::Text;
use bevy::ui::{Display, Val};
use bevy::window::SystemCursorIcon;

use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoStateColor, CupertinoStateNumber, CupertinoStateProperty,
    CupertinoSwitch, CupertinoSwitchState, CupertinoSwitchThumbIcon, CupertinoWidgetStates,
    SWITCH_DEFAULT_OUTLINE_WIDTH_DP, SWITCH_OFF_LABEL_COLOR, SWITCH_OFF_LABEL_PADDING_DP,
    SWITCH_OFF_LABEL_SIZE_DP, SWITCH_ON_LABEL_COLOR, SWITCH_ON_LABEL_PADDING_DP,
    SWITCH_ON_LABEL_WIDTH_DP, SWITCH_THUMB_ICON_COLOR, SWITCH_TRACK_HEIGHT_DP,
    SWITCH_TRACK_OFFSET_DP, SWITCH_TRACK_WIDTH_DP,
};
use bevy_ui_cupertino::foundation::{DragStartBehavior, MouseCursor};
use bevy_ui_cupertino::foundations::{
    CupertinoBgColor, CupertinoBorderColor, CupertinoBrightness, CupertinoColors,
    CupertinoDynamicColor, CupertinoTextColor, CupertinoTextDirection, CupertinoThemeData,
};

use super::child_with;
use std::time::Duration;

use super::activate;
use super::common::{descendants, node, selection_test_app, spawn_widget, theme, tick};
use super::helpers::composite_over;

const ON_LABEL: CupertinoDynamicColor =
    CupertinoDynamicColor::new(Color::srgba(1.0, 0.2, 0.1, 1.0));
const OFF_LABEL: CupertinoDynamicColor =
    CupertinoDynamicColor::new(Color::srgba(0.1, 0.3, 1.0, 1.0));
const OUTLINE: CupertinoDynamicColor = CupertinoDynamicColor::new(Color::srgba(0.2, 0.9, 0.2, 1.0));
const OUTLINE_HOVERED: CupertinoDynamicColor =
    CupertinoDynamicColor::new(Color::srgba(0.9, 0.9, 0.1, 1.0));
const OUTLINE_FOCUSED: CupertinoDynamicColor =
    CupertinoDynamicColor::new(Color::srgba(0.1, 0.9, 0.9, 1.0));
const OUTLINE_DISABLED: CupertinoDynamicColor =
    CupertinoDynamicColor::new(Color::srgba(0.5, 0.5, 0.5, 1.0));
const ICON_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::new(Color::srgba(0.8, 0.1, 0.8, 1.0));

/// Finds the (possibly nested) descendant of `root` carrying `part`.
fn part_descendant(app: &App, root: Entity, part: CupertinoControlPart) -> Entity {
    descendants(app, root)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoControlPart>(*entity)
                .is_some_and(|candidate| *candidate == part)
        })
        .expect("descendant carrying the requested part")
}

/// Reads a `CupertinoBgColor` binding.
fn bg_binding(app: &App, entity: Entity) -> CupertinoDynamicColor {
    app.world()
        .entity(entity)
        .get::<CupertinoBgColor>()
        .expect("bg binding")
        .0
}

/// Reads a `CupertinoBorderColor` binding.
fn border_binding(app: &App, entity: Entity) -> CupertinoDynamicColor {
    app.world()
        .entity(entity)
        .get::<CupertinoBorderColor>()
        .expect("border binding")
        .0
}

/// Asserts two dynamic colours agree on the base colour within float noise
/// (endpoint lerps differ from the endpoint constant by a few ulps).
fn assert_color_close(actual: CupertinoDynamicColor, expected: CupertinoDynamicColor) {
    let actual = actual.color.to_srgba();
    let expected = expected.color.to_srgba();
    assert!(
        (actual.red - expected.red).abs() < 1e-6
            && (actual.green - expected.green).abs() < 1e-6
            && (actual.blue - expected.blue).abs() < 1e-6
            && (actual.alpha - expected.alpha).abs() < 1e-6,
        "{actual:?} vs {expected:?}"
    );
}

/// Resolves the thumb icon behind the hover/focus repaint test.
fn icon_property() -> CupertinoStateProperty<CupertinoSwitchThumbIcon> {
    CupertinoStateProperty::fixed(CupertinoSwitchThumbIcon::new("d"))
        .with_hovered(CupertinoSwitchThumbIcon::new("h").color(CupertinoColors::SYSTEM_RED))
        .with_focused(CupertinoSwitchThumbIcon::new("f").color(CupertinoColors::SYSTEM_BLUE))
}

// ── 1. On/off labels ────────────────────────────────────────────────────

#[test]
fn switch_wp31_labels_show_at_full_opacity_with_configured_colors_ltr() {
    let mut app = selection_test_app();
    // On switch: the on (`|`) label sits at full opacity on the left.
    let on_switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true)
            .on_off_labels(true)
            .on_label_color(ON_LABEL)
            .off_label_color(OFF_LABEL)
            .spawn(commands, parent, theme)
    });
    // Off switch: the off (`O`) label sits at full opacity on the right.
    let off_switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false)
            .on_off_labels(true)
            .on_label_color(ON_LABEL)
            .off_label_color(OFF_LABEL)
            .spawn(commands, parent, theme)
    });
    app.update();

    let on_state = switch_state(&app, on_switch);
    assert!(on_state.on_off_labels);
    assert_eq!(on_state.on_label_color, Some(ON_LABEL));
    assert_eq!(on_state.off_label_color, Some(OFF_LABEL));

    let on_label = child_with(&app, on_switch, CupertinoControlPart::SwitchOnLabel);
    assert_eq!(node(&app, on_label).display, Display::Flex);
    assert_eq!(bg_binding(&app, on_label), ON_LABEL);
    assert_eq!(
        node(&app, on_label).left,
        Val::Px(
            SWITCH_ON_LABEL_WIDTH_DP
                .mul_add(-0.5, SWITCH_TRACK_OFFSET_DP + SWITCH_ON_LABEL_PADDING_DP)
        )
    );

    let off_label = child_with(&app, off_switch, CupertinoControlPart::SwitchOffLabel);
    assert_eq!(node(&app, off_label).display, Display::Flex);
    assert_eq!(border_binding(&app, off_label), OFF_LABEL);
    assert_eq!(
        node(&app, off_label).left,
        Val::Px(SWITCH_OFF_LABEL_SIZE_DP.mul_add(
            -0.5,
            SWITCH_TRACK_OFFSET_DP + SWITCH_TRACK_WIDTH_DP - SWITCH_OFF_LABEL_PADDING_DP,
        ))
    );

    // The covered label fades to zero alpha at the opposite end stop.
    let covered_on = child_with(&app, off_switch, CupertinoControlPart::SwitchOnLabel);
    assert_eq!(bg_binding(&app, covered_on), ON_LABEL.scaled_alpha(0.0));
    let covered_off = child_with(&app, on_switch, CupertinoControlPart::SwitchOffLabel);
    assert_eq!(
        border_binding(&app, covered_off),
        OFF_LABEL.scaled_alpha(0.0)
    );
}

#[test]
fn switch_wp31_labels_hidden_by_default() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    app.update();

    let state = switch_state(&app, switch);
    assert!(!state.on_off_labels);
    assert_eq!(state.on_label_color, None);
    assert_eq!(state.off_label_color, None);
    for part in [
        CupertinoControlPart::SwitchOnLabel,
        CupertinoControlPart::SwitchOffLabel,
    ] {
        let label = child_with(&app, switch, part);
        assert_eq!(
            node(&app, label).display,
            Display::None,
            "{part:?} hidden by default"
        );
    }
}

#[test]
fn switch_wp31_label_positions_swap_in_rtl() {
    let mut app = selection_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = CupertinoTextDirection::Rtl;
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true)
            .on_off_labels(true)
            .spawn(commands, parent, theme)
    });
    app.update();

    let on_label = child_with(&app, switch, CupertinoControlPart::SwitchOnLabel);
    let off_label = child_with(&app, switch, CupertinoControlPart::SwitchOffLabel);
    assert_eq!(node(&app, on_label).display, Display::Flex);
    assert_eq!(node(&app, off_label).display, Display::Flex);
    // RTL mirrors both labels (`switch.dart:1204-1217`): on-label right,
    // off-label left — the exact swap of the LTR geometry above.
    assert_eq!(
        node(&app, on_label).left,
        Val::Px(SWITCH_ON_LABEL_WIDTH_DP.mul_add(
            -0.5,
            SWITCH_TRACK_OFFSET_DP + SWITCH_TRACK_WIDTH_DP - SWITCH_ON_LABEL_PADDING_DP,
        ))
    );
    assert_eq!(
        node(&app, off_label).left,
        Val::Px(
            SWITCH_OFF_LABEL_SIZE_DP
                .mul_add(-0.5, SWITCH_TRACK_OFFSET_DP + SWITCH_OFF_LABEL_PADDING_DP)
        )
    );
}

// ── 2. Track outline ────────────────────────────────────────────────────

#[test]
fn switch_wp31_track_outline_fixed_color_and_width_paint_on_track() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false)
            .track_outline_color(CupertinoStateColor::fixed(OUTLINE))
            .track_outline_width(CupertinoStateNumber::fixed(3.0))
            .spawn(commands, parent, theme)
    });
    app.update();

    let track = child_with(&app, switch, CupertinoControlPart::SwitchTrack);
    let border = node(&app, track).border;
    assert_eq!(border.left, Val::Px(3.0));
    assert_eq!(border.top, Val::Px(3.0));
    assert_eq!(border.right, Val::Px(3.0));
    assert_eq!(border.bottom, Val::Px(3.0));
    assert_eq!(border_binding(&app, track), OUTLINE);

    let state = switch_state(&app, switch);
    assert_eq!(
        state.resolved_track_outline(state.widget_states()),
        (Some(OUTLINE), 3.0)
    );

    // A colour without a width resolves the 2 dp default
    // (`switch.dart:1285`); no colour at all paints no outline.
    let mut app = selection_test_app();
    let colored = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false)
            .track_outline_color(CupertinoStateColor::fixed(OUTLINE))
            .spawn(commands, parent, theme)
    });
    let plain = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    app.update();
    let colored_track = child_with(&app, colored, CupertinoControlPart::SwitchTrack);
    assert_eq!(
        node(&app, colored_track).border.left,
        Val::Px(SWITCH_DEFAULT_OUTLINE_WIDTH_DP)
    );
    assert_eq!(border_binding(&app, colored_track), OUTLINE);
    let plain_track = child_with(&app, plain, CupertinoControlPart::SwitchTrack);
    assert_eq!(node(&app, plain_track).border.left, Val::Px(0.0));
    assert_eq!(
        border_binding(&app, plain_track),
        CupertinoDynamicColor::new(Color::NONE)
    );
}

#[test]
fn switch_wp31_track_outline_resolves_disabled_state() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true)
            .track_outline_color(
                CupertinoStateColor::fixed(OUTLINE).with_disabled(OUTLINE_DISABLED),
            )
            .track_outline_width(CupertinoStateNumber::fixed(3.0).with_disabled(1.0))
            .spawn(commands, parent, theme)
    });
    app.update();
    let track = child_with(&app, switch, CupertinoControlPart::SwitchTrack);
    assert_eq!(border_binding(&app, track), OUTLINE);
    assert_eq!(node(&app, track).border.left, Val::Px(3.0));

    app.world_mut()
        .get_mut::<CupertinoSwitchState>(switch)
        .expect("switch state")
        .disabled = true;
    app.update();

    let state = switch_state(&app, switch);
    assert_eq!(
        state.resolved_track_outline(state.widget_states()),
        (Some(OUTLINE_DISABLED), 1.0)
    );
    assert_eq!(border_binding(&app, track), OUTLINE_DISABLED);
    assert_eq!(node(&app, track).border.left, Val::Px(1.0));
}

// ── 3. Thumb icon ───────────────────────────────────────────────────────

#[test]
fn switch_wp31_thumb_icon_fixed_shows_glyph_and_color() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false)
            .thumb_icon(CupertinoStateProperty::fixed(
                CupertinoSwitchThumbIcon::new("x").color(ICON_COLOR),
            ))
            .spawn(commands, parent, theme)
    });
    app.update();

    let icon = part_descendant(&app, switch, CupertinoControlPart::SwitchThumbIcon);
    assert_eq!(node(&app, icon).display, Display::Flex);
    assert_eq!(
        app.world()
            .entity(icon)
            .get::<Text>()
            .expect("thumb icon text")
            .0
            .as_str(),
        "x"
    );
    assert_eq!(
        app.world()
            .entity(icon)
            .get::<CupertinoTextColor>()
            .expect("thumb icon text-colour binding")
            .0,
        ICON_COLOR
    );
    assert_eq!(
        app.world()
            .entity(icon)
            .get::<bevy::text::TextColor>()
            .expect("thumb icon text colour")
            .0,
        theme(&app).resolved_color(&ICON_COLOR)
    );
    assert_eq!(
        switch_state(&app, switch).resolved_thumb_icon(),
        Some(CupertinoSwitchThumbIcon::new("x").color(ICON_COLOR))
    );
}

#[test]
fn switch_wp31_thumb_icon_resolves_selected_vs_default_at_spawn() {
    let property = CupertinoStateProperty::fixed(CupertinoSwitchThumbIcon::new("o"))
        .with_selected(CupertinoSwitchThumbIcon::new("x"));
    let mut app = selection_test_app();
    let off = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false)
            .thumb_icon(property)
            .spawn(commands, parent, theme)
    });
    let on = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true)
            .thumb_icon(property)
            .spawn(commands, parent, theme)
    });
    app.update();

    for (switch, glyph) in [(off, "o"), (on, "x")] {
        let icon = part_descendant(&app, switch, CupertinoControlPart::SwitchThumbIcon);
        assert_eq!(node(&app, icon).display, Display::Flex);
        assert_eq!(
            app.world()
                .entity(icon)
                .get::<Text>()
                .expect("thumb icon text")
                .0
                .as_str(),
            glyph
        );
        // No explicit icon colour: the black default paints
        // (`switch.dart:733`).
        assert_eq!(
            app.world()
                .entity(icon)
                .get::<CupertinoTextColor>()
                .expect("thumb icon text-colour binding")
                .0,
            SWITCH_THUMB_ICON_COLOR
        );
    }
}

#[test]
fn switch_wp31_thumb_icon_hidden_by_default() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true).spawn(commands, parent, theme)
    });
    app.update();

    let icon = part_descendant(&app, switch, CupertinoControlPart::SwitchThumbIcon);
    assert_eq!(node(&app, icon).display, Display::None);
    assert_eq!(
        app.world()
            .entity(icon)
            .get::<Text>()
            .expect("thumb icon text")
            .0
            .as_str(),
        ""
    );
    assert_eq!(switch_state(&app, switch).thumb_icon, None);
    assert_eq!(switch_state(&app, switch).resolved_thumb_icon(), None);
}

// ── 4. State resolution (unit level) ────────────────────────────────────

#[test]
fn switch_wp31_widget_states_flags_union_contains_without() {
    use CupertinoWidgetStates as S;
    assert!(S::NONE.is_empty());
    assert!(!S::NONE.contains(S::SELECTED));

    let all = S::SELECTED | S::HOVERED | S::FOCUSED | S::DISABLED | S::PRESSED;
    for flag in [S::SELECTED, S::HOVERED, S::FOCUSED, S::DISABLED, S::PRESSED] {
        assert!(all.contains(flag), "{flag:?} set in the union");
    }
    assert!(!all.is_empty());
    assert_eq!(
        all.without(S::DISABLED | S::PRESSED),
        S::SELECTED | S::HOVERED | S::FOCUSED
    );
    assert_eq!(S::NONE.union(S::HOVERED), S::HOVERED);

    let mut accumulating = S::NONE;
    accumulating |= S::PRESSED;
    assert_eq!(accumulating, S::PRESSED);

    // The switch state maps its fields onto the flags, with `selected`
    // forced by the committed value (or the explicit override).
    let mut state = CupertinoSwitchState::new(true);
    assert_eq!(state.widget_states(), S::SELECTED);
    assert!(!state.widget_states_for(false).contains(S::SELECTED));
    state.hovered = true;
    state.focused = true;
    state.disabled = true;
    state.pressed = true;
    let states = state.widget_states();
    for flag in [S::SELECTED, S::HOVERED, S::FOCUSED, S::DISABLED, S::PRESSED] {
        assert!(states.contains(flag), "state flag {flag:?}");
    }
    let mut off = CupertinoSwitchState::new(false);
    assert_eq!(off.widget_states(), S::NONE);
    off.hovered = true;
    assert_eq!(off.widget_states(), S::HOVERED);
    assert_eq!(off.widget_states_for(true), S::SELECTED | S::HOVERED);
}

const fn hovered_wins(states: CupertinoWidgetStates) -> Option<i32> {
    if states.contains(CupertinoWidgetStates::HOVERED) {
        Some(99)
    } else {
        None
    }
}

#[test]
fn switch_wp31_state_property_priority_disabled_pressed_hovered_focused_selected() {
    use CupertinoWidgetStates as S;
    // Priority: disabled > pressed > hovered > focused > selected > default.
    let property = CupertinoStateProperty::fixed(0)
        .with_selected(1)
        .with_focused(2)
        .with_hovered(3)
        .with_pressed(4)
        .with_disabled(5);
    assert_eq!(property.resolve(S::NONE), Some(0));
    assert_eq!(property.resolve(S::SELECTED), Some(1));
    assert_eq!(property.resolve(S::SELECTED | S::FOCUSED), Some(2));
    assert_eq!(
        property.resolve(S::SELECTED | S::FOCUSED | S::HOVERED),
        Some(3)
    );
    assert_eq!(
        property.resolve(S::SELECTED | S::FOCUSED | S::HOVERED | S::PRESSED),
        Some(4)
    );
    assert_eq!(
        property.resolve(S::SELECTED | S::FOCUSED | S::HOVERED | S::PRESSED | S::DISABLED),
        Some(5)
    );
    // A missing state entry falls through to the next priority tier.
    let sparse = CupertinoStateProperty::fixed(0).with_disabled(5);
    assert_eq!(
        sparse.resolve(S::SELECTED | S::PRESSED | S::DISABLED),
        Some(5)
    );
    assert_eq!(sparse.resolve(S::SELECTED | S::PRESSED), Some(0));
    // An entirely unset property resolves to `None` (caller defaults).
    assert_eq!(
        CupertinoStateProperty::<i32>::new().resolve(S::SELECTED | S::HOVERED),
        None
    );
    // A `resolveWith` callback returning `Some` outranks every tier;
    // returning `None` falls through to the entries below.
    let resolved = CupertinoStateProperty::resolve_with(hovered_wins)
        .with_default(7)
        .with_hovered(3);
    assert_eq!(resolved.resolve(S::HOVERED | S::DISABLED), Some(99));
    assert_eq!(resolved.resolve(S::NONE), Some(7));
}

#[test]
fn switch_wp31_state_resolution_helpers_on_a_bare_state() {
    // Label colours: defaults, configured values, alpha scaling.
    let mut state = CupertinoSwitchState::new(false);
    assert_eq!(state.on_label_color_at(1.0), SWITCH_ON_LABEL_COLOR);
    assert_eq!(state.off_label_color_at(1.0), SWITCH_OFF_LABEL_COLOR);
    state.on_label_color = Some(ON_LABEL);
    state.off_label_color = Some(OFF_LABEL);
    assert_eq!(state.on_label_color_at(1.0), ON_LABEL);
    assert_eq!(state.off_label_color_at(1.0), OFF_LABEL);
    assert_eq!(state.on_label_color_at(0.0), ON_LABEL.scaled_alpha(0.0));
    assert_eq!(state.off_label_color_at(0.5), OFF_LABEL.scaled_alpha(0.5));

    // Track outline: no colour resolves to no outline regardless of
    // width; a colour without a width takes the 2 dp default; a
    // non-positive/non-finite width collapses to zero.
    assert_eq!(
        state.resolved_track_outline(CupertinoWidgetStates::NONE),
        (None, 0.0)
    );
    state.track_outline_width = Some(CupertinoStateNumber::fixed(9.0));
    assert_eq!(
        state.resolved_track_outline(CupertinoWidgetStates::NONE),
        (None, 0.0)
    );
    state.track_outline_color = Some(CupertinoStateColor::fixed(OUTLINE));
    state.track_outline_width = None;
    assert_eq!(
        state.resolved_track_outline(CupertinoWidgetStates::NONE),
        (Some(OUTLINE), SWITCH_DEFAULT_OUTLINE_WIDTH_DP)
    );
    state.track_outline_width = Some(CupertinoStateNumber::fixed(0.0));
    assert_eq!(
        state.resolved_track_outline(CupertinoWidgetStates::NONE),
        (Some(OUTLINE), 0.0)
    );
    state.track_outline_width = Some(CupertinoStateNumber::fixed(f32::NAN));
    assert_eq!(
        state.resolved_track_outline(CupertinoWidgetStates::NONE),
        (Some(OUTLINE), 0.0)
    );

    // Thumb icon: resolution follows the *painted* position side, so
    // the selected icon appears once the controller settles on.
    state.thumb_icon = Some(
        CupertinoStateProperty::fixed(CupertinoSwitchThumbIcon::new("o"))
            .with_selected(CupertinoSwitchThumbIcon::new("x")),
    );
    assert_eq!(
        state.resolved_thumb_icon(),
        Some(CupertinoSwitchThumbIcon::new("o"))
    );
    assert!(state.toggle());
    assert!(state.advance(0.1, false));
    assert!(state.advance(0.1, false));
    assert_eq!(
        state.resolved_thumb_icon(),
        Some(CupertinoSwitchThumbIcon::new("x"))
    );
}

#[test]
fn switch_wp31_active_and_inactive_color_aliases_equal_the_track_colors() {
    let active = CupertinoColors::SYSTEM_RED;
    let inactive = CupertinoColors::SYSTEM_BLUE;
    let mut app = selection_test_app();
    let aliased = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true)
            .active_color(active)
            .inactive_color(inactive)
            .spawn(commands, parent, theme)
    });
    let canonical = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true)
            .active_track_color(active)
            .inactive_track_color(inactive)
            .spawn(commands, parent, theme)
    });
    let aliased_off = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false)
            .active_color(active)
            .inactive_color(inactive)
            .spawn(commands, parent, theme)
    });
    app.update();

    for switch in [aliased, canonical] {
        let state = switch_state(&app, switch);
        assert_eq!(state.active_track_color, active);
        assert_eq!(state.inactive_track_color, inactive);
        let track = child_with(&app, switch, CupertinoControlPart::SwitchTrack);
        assert_color_close(bg_binding(&app, track), active);
    }
    let off_state = switch_state(&app, aliased_off);
    assert_eq!(off_state.active_track_color, active);
    assert_eq!(off_state.inactive_track_color, inactive);
    let off_track = child_with(&app, aliased_off, CupertinoControlPart::SwitchTrack);
    assert_color_close(bg_binding(&app, off_track), inactive);
}

// ── 5. Hover/focus state updates repaint outline and icon ───────────────

#[test]
fn switch_wp31_hover_and_focus_update_state_and_repaint_outline_and_icon() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false)
            .track_outline_color(
                CupertinoStateColor::fixed(OUTLINE)
                    .with_hovered(OUTLINE_HOVERED)
                    .with_focused(OUTLINE_FOCUSED),
            )
            .track_outline_width(
                CupertinoStateNumber::fixed(3.0)
                    .with_hovered(4.0)
                    .with_focused(6.0),
            )
            .thumb_icon(icon_property())
            .spawn(commands, parent, theme)
    });
    app.update();
    let track = child_with(&app, switch, CupertinoControlPart::SwitchTrack);
    let icon = part_descendant(&app, switch, CupertinoControlPart::SwitchThumbIcon);
    let icon_glyph = |app: &App| {
        app.world()
            .entity(icon)
            .get::<Text>()
            .expect("thumb icon text")
            .0
            .clone()
    };
    let icon_color = |app: &App| {
        app.world()
            .entity(icon)
            .get::<CupertinoTextColor>()
            .expect("thumb icon text-colour binding")
            .0
    };

    let state = switch_state(&app, switch);
    assert!(!state.hovered && !state.focused);
    assert_eq!(border_binding(&app, track), OUTLINE);
    assert_eq!(node(&app, track).border.left, Val::Px(3.0));
    assert_eq!(icon_glyph(&app), "d");
    assert_eq!(icon_color(&app), SWITCH_THUMB_ICON_COLOR);

    // Hover: hovered flag flips and the hovered outline/icon repaint.
    app.world_mut()
        .entity_mut(switch)
        .insert(PickingInteraction::Hovered);
    app.update();
    let state = switch_state(&app, switch);
    assert!(state.hovered && !state.focused);
    assert_eq!(border_binding(&app, track), OUTLINE_HOVERED);
    assert_eq!(node(&app, track).border.left, Val::Px(4.0));
    assert_eq!(icon_glyph(&app), "h");
    assert_eq!(icon_color(&app), CupertinoColors::SYSTEM_RED);

    // Focus joins hover: hovered still outranks focused per property.
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(switch, FocusCause::Navigated);
    app.update();
    let state = switch_state(&app, switch);
    assert!(state.hovered && state.focused);
    assert_eq!(border_binding(&app, track), OUTLINE_HOVERED);
    assert_eq!(node(&app, track).border.left, Val::Px(4.0));
    assert_eq!(icon_glyph(&app), "h");

    // Pointer leaves, focus stays: focused outline/icon repaint.
    app.world_mut()
        .entity_mut(switch)
        .insert(PickingInteraction::None);
    app.update();
    let state = switch_state(&app, switch);
    assert!(!state.hovered && state.focused);
    assert_eq!(border_binding(&app, track), OUTLINE_FOCUSED);
    assert_eq!(node(&app, track).border.left, Val::Px(6.0));
    assert_eq!(icon_glyph(&app), "f");
    assert_eq!(icon_color(&app), CupertinoColors::SYSTEM_BLUE);

    // Focus released: both flags clear and the defaults repaint.
    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    let state = switch_state(&app, switch);
    assert!(!state.hovered && !state.focused);
    assert_eq!(border_binding(&app, track), OUTLINE);
    assert_eq!(node(&app, track).border.left, Val::Px(3.0));
    assert_eq!(icon_glyph(&app), "d");
    assert_eq!(icon_color(&app), SWITCH_THUMB_ICON_COLOR);
}

// ── Mouse cursor / drag behaviour / autofocus plumbing ──────────────────

#[test]
fn switch_wp31_mouse_cursor_drag_behavior_and_autofocus_are_stored() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false)
            .mouse_cursor(MouseCursor::click())
            .drag_start_behavior(DragStartBehavior::Down)
            .autofocus(true)
            .spawn(commands, parent, theme)
    });
    let plain = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    app.update();

    let state = switch_state(&app, switch);
    assert_eq!(state.mouse_cursor, Some(MouseCursor::click()));
    assert_eq!(state.drag_start_behavior, DragStartBehavior::Down);
    assert_eq!(
        app.world().get::<EntityCursor>(switch),
        Some(&EntityCursor::System(SystemCursorIcon::Pointer))
    );
    // The headless harness registers no `InputFocusPlugin`, so the
    // autofocus request lands as the `AutoFocus` marker itself.
    assert!(app.world().get::<AutoFocus>(switch).is_some());

    let plain_state = switch_state(&app, plain);
    assert_eq!(plain_state.mouse_cursor, None);
    assert_eq!(plain_state.drag_start_behavior, DragStartBehavior::Start);
    assert!(app.world().get::<EntityCursor>(plain).is_none());
    assert!(app.world().get::<AutoFocus>(plain).is_none());
}

#[test]
fn switch_thumb_lives_under_track_clip_node() {
    // Flutter clips the canvas to the track rect before painting the
    // thumb shadow (`switch.dart` `_paintTrackWith` ends in
    // `canvas.clipRRect(trackRRect)`): the kit thumb (with its
    // BoxShadow) therefore sits under a track-sized clip node.
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    app.update();
    let thumb = child_with(&app, switch, CupertinoControlPart::SwitchThumb);
    let mut ancestor = thumb;
    let clip = loop {
        let parent = app
            .world()
            .get::<bevy::ecs::hierarchy::ChildOf>(ancestor)
            .map(|child_of| child_of.0)
            .expect("thumb has a clip parent");
        let part = app
            .world()
            .get::<CupertinoControlPart>(parent)
            .copied()
            .expect("ancestor carries a part");
        if part == CupertinoControlPart::SwitchTrackClip {
            break parent;
        }
        ancestor = parent;
    };
    let clip_node = node(&app, clip);
    assert_eq!(clip_node.width, Val::Px(SWITCH_TRACK_WIDTH_DP));
    assert_eq!(clip_node.height, Val::Px(SWITCH_TRACK_HEIGHT_DP));
    assert_eq!(clip_node.overflow, bevy::ui::Overflow::clip());
}

#[test]
fn solved_track_colour_lands_on_flutters_srgb_blend_over_the_scaffold() {
    // The inactive track is translucent secondarySystemFill
    // (alpha 40/255) over the scaffold. Flutter blends in sRGB:
    // (234,234,235) over white, (38,38,41) over black in the dark
    // variant. The kit solves the binding colour per variant
    // (exact solve for the theme default) so Bevy's linear
    // compositing lands on those bytes — unsolved it lands on 240.
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    app.update();
    let track = child_with(&app, switch, CupertinoControlPart::SwitchTrack);
    let binding = app
        .world()
        .get::<CupertinoBgColor>(track)
        .expect("track colour binding")
        .0;
    let light = composite_over(binding.color, Color::WHITE);
    assert!(
        (0..3).all(|i| light[i].abs_diff(234) <= 1 || (i == 2 && light[i].abs_diff(235) <= 1)),
        "light solved track over white: {light:?}"
    );
    let dark = composite_over(binding.dark_color, Color::BLACK);
    assert!(
        dark[0].abs_diff(38) <= 1 && dark[1].abs_diff(38) <= 1 && dark[2].abs_diff(41) <= 1,
        "dark solved track over black: {dark:?}"
    );

    // Mid-animation: the lerped translucent colour solves against
    // the scaffold too, landing on Flutter's sRGB composite of the
    // raw lerp at the same eased position.
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    app.update();
    activate(&mut app, switch);
    tick(&mut app, Duration::from_millis(100));
    let state = app
        .world()
        .entity(switch)
        .get::<CupertinoSwitchState>()
        .expect("switch state")
        .clone();
    let t = state.position_value();
    assert!((t - 0.8024).abs() < 0.01, "ease midpoint: {t}");
    let theme = CupertinoThemeData::default();
    let inactive = theme.resolved_color(&state.inactive_track_color).to_srgba();
    let active = theme.resolved_color(&state.active_track_color).to_srgba();
    let lerped = [
        f32::mul_add(active.red - inactive.red, t, inactive.red),
        f32::mul_add(active.green - inactive.green, t, inactive.green),
        f32::mul_add(active.blue - inactive.blue, t, inactive.blue),
    ];
    let alpha = f32::mul_add(active.alpha - inactive.alpha, t, inactive.alpha);
    // Flutter composite over opaque white, in 0..1 space:
    // out = fg*alpha + 1*(1-alpha), then scaled to 0..255.
    let expected: [f32; 3] = [
        lerped[0].mul_add(alpha, 1.0 - alpha) * 255.0,
        lerped[1].mul_add(alpha, 1.0 - alpha) * 255.0,
        lerped[2].mul_add(alpha, 1.0 - alpha) * 255.0,
    ];
    let track = child_with(&app, switch, CupertinoControlPart::SwitchTrack);
    let binding = app
        .world()
        .get::<CupertinoBgColor>(track)
        .expect("track colour binding")
        .0;
    let got = composite_over(binding.color, Color::WHITE);
    for i in 0..3 {
        assert!(
            (f32::from(got[i]) - expected[i]).abs() <= 2.0,
            "mid-toggle solved track channel {i}: got {got:?}, flutter {expected:?}"
        );
    }
}
#[test]
fn switch_track_follows_runtime_theme() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let track = child_with(&app, switch, CupertinoControlPart::SwitchTrack);
    // The binding is the sRGB-exact solve of secondarySystemFill
    // (alpha 40) over the white scaffold: its linear composite over
    // white lands on Flutter's (234,234,235), not the raw fill.
    let background = app
        .world()
        .entity(track)
        .get::<bevy::ui::BackgroundColor>()
        .expect("track background")
        .0;
    let light = composite_over(background, Color::WHITE);
    assert!(
        (0..3).all(|i| light[i].abs_diff(234) <= 1 || (i == 2 && light[i].abs_diff(235) <= 1)),
        "light track over white: {light:?}"
    );

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .brightness = Some(CupertinoBrightness::Dark);
    app.update();
    let background = app
        .world()
        .entity(track)
        .get::<bevy::ui::BackgroundColor>()
        .expect("track background")
        .0;
    // Dark variant (alpha 81) solved over the black scaffold:
    // Flutter's sRGB composite is (38,38,41).
    let dark = composite_over(background, Color::BLACK);
    assert!(
        dark[0].abs_diff(38) <= 1 && dark[1].abs_diff(38) <= 1 && dark[2].abs_diff(41) <= 1,
        "dark track over black: {dark:?}"
    );
}
