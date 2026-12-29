//! Checkbox tests, split from `selection`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::time::Duration;

use accesskit::{Action, NodeId, Role, TreeId};
use bevy::a11y::ActionRequest;
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::events::{PointerClick, PointerPress, PointerRelease};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::MinimalPlugins;
use bevy::ui::{BorderRadius, Checkable, Checked, Val};
use bevy::ui_widgets::{Button, ButtonPlugin, Checkbox, CheckboxPlugin, ValueChange};
use bevy_a11y::AccessibilityNode;

use bevy::color::Color;
use bevy::picking::hover::PickingInteraction;
use bevy_ui_cupertino::components::selection::{
    CHECKBOX_RADIUS_DP, CHECKBOX_SIZE_DP, CHECKBOX_TAP_TARGET_DP, CupertinoCheckbox,
    CupertinoCheckboxChanged, CupertinoCheckboxFillColor, CupertinoCheckboxState,
    CupertinoControlPart, CupertinoSelectionPlugin, CupertinoWidgetStates,
};
use bevy_ui_cupertino::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use bevy_ui_cupertino::foundations::theme::{CupertinoTargetPlatform, CupertinoThemeData};
use bevy_ui_cupertino::foundations::{
    CupertinoBgColor, CupertinoBorderColor, CupertinoFoundationsPlugin,
};

use super::common::{
    bevy_driven_app, checkbox_state, node, selection_test_app, spawn_widget, tick,
};
use super::{activate, child_with, collect, collected, hit_data, key, pointer_at, press};

// ── CupertinoCheckbox ────────────────────────────────────────────────

#[test]
fn spawned_checkbox_uses_14dp_box_in_platform_default_target() {
    // CUP-51/Flutter `effectiveSize` (`checkbox.dart:440-449`): 44 dp
    // on iOS/Android, the 14 dp visual size on desktop.
    let expected_target = if cfg!(any(target_os = "ios", target_os = "android")) {
        44.0
    } else {
        14.0
    };
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked().spawn(commands, parent, theme)
    });
    assert_eq!(CHECKBOX_SIZE_DP, 14.0);
    assert_eq!(CHECKBOX_TAP_TARGET_DP, expected_target);
    assert_eq!(CHECKBOX_RADIUS_DP, 4.0);
    assert_eq!(node(&app, checkbox).width, Val::Px(expected_target));
    assert_eq!(node(&app, checkbox).height, Val::Px(expected_target));

    // The builder override wins on any platform (44 dp on desktop).
    let overridden = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked()
            .tap_target_size(44.0)
            .spawn(commands, parent, theme)
    });
    assert_eq!(node(&app, overridden).width, Val::Px(44.0));
    assert_eq!(node(&app, overridden).height, Val::Px(44.0));

    let indicator = child_with(&app, checkbox, CupertinoControlPart::CheckboxIndicator);
    assert_eq!(node(&app, indicator).width, Val::Px(CHECKBOX_SIZE_DP));
    assert_eq!(node(&app, indicator).height, Val::Px(CHECKBOX_SIZE_DP));
    assert_eq!(
        node(&app, indicator).border_radius,
        BorderRadius::all(Val::Px(CHECKBOX_RADIUS_DP))
    );
}

#[test]
fn checkbox_tap_target_follows_runtime_theme_platform() {
    // Flutter picks the tap target from the runtime
    // `defaultTargetPlatform` (`checkbox.dart:440-449`): pinning the
    // theme platform to iOS on this (desktop) host presents the
    // 44 dp mobile target, and a desktop platform the 14 dp target.
    let mut app = selection_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .platform = Some(CupertinoTargetPlatform::Ios);
    let mobile = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked().spawn(commands, parent, theme)
    });
    assert_eq!(node(&app, mobile).width, Val::Px(44.0));
    assert_eq!(node(&app, mobile).height, Val::Px(44.0));

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .platform = Some(CupertinoTargetPlatform::Linux);
    let desktop = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked().spawn(commands, parent, theme)
    });
    assert_eq!(node(&app, desktop).width, Val::Px(14.0));
}

#[test]
fn checkbox_pressed_overlay_is_immediate_and_white_by_default() {
    // Flutter: the lone tap recognizer wins its arena by default on
    // pointer down (`gestures/arena.dart` `_resolveByDefault`), so
    // the overlay paints immediately; and it is black only for an
    // explicit light theme brightness — the default theme's
    // brightness is null, so the overlay is white at 15 %
    // (`checkbox.dart:646-648`, `theme.dart:24`).
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::checked().spawn(commands, parent, theme)
    });
    app.update();
    let indicator = child_with(&app, checkbox, CupertinoControlPart::CheckboxIndicator);
    let fill = |app: &App| {
        app.world()
            .get::<CupertinoBgColor>(indicator)
            .expect("indicator fill binding")
            .0
            .color
    };
    assert_eq!(fill(&app), Color::srgba_u8(0, 122, 255, 255));

    press(&mut app, checkbox, 8.0);
    tick(&mut app, Duration::from_millis(10));
    let pressed = fill(&app).to_srgba();
    assert!((pressed.red - 0.15).abs() < 0.01, "red {}", pressed.red);
    assert!(
        (pressed.green - 0.557).abs() < 0.01,
        "green {}",
        pressed.green
    );
    assert!((pressed.blue - 1.0).abs() < 0.01, "blue {}", pressed.blue);
}

#[test]
fn disabled_checked_mark_is_solved_opaque_without_a_dark_joint() {
    // Flutter strokes the check as one path, so the translucent
    // disabled check (black at alpha 64) has one even tone over the
    // white disabled fill: (191,191,191). The kit's two leg capsules
    // overlap at the joint; solving the mark opaque against
    // fill-over-surface keeps legs and joint at that one tone
    // (measured before the solve: legs 224, joint 197).
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::checked()
            .disabled()
            .spawn(commands, parent, theme)
    });
    app.update();
    for part in [
        CupertinoControlPart::CheckboxCheckShort,
        CupertinoControlPart::CheckboxCheckLong,
    ] {
        let stroke = child_with(&app, checkbox, part);
        let binding = app
            .world()
            .get::<CupertinoBgColor>(stroke)
            .expect("stroke fill binding");
        let color = binding.0.color.to_srgba();
        assert!(
            color.alpha > 0.99,
            "mark solved opaque, alpha {}",
            color.alpha
        );
        assert!(
            (color.red - 191.0 / 255.0).abs() < 0.01,
            "red {}",
            color.red
        );
        assert!(
            (color.green - 191.0 / 255.0).abs() < 0.01,
            "green {}",
            color.green
        );
        assert!(
            (color.blue - 191.0 / 255.0).abs() < 0.01,
            "blue {}",
            color.blue
        );
    }
}

#[test]
fn checkbox_pressed_overlay_resolves_the_scoped_theme_brightness() {
    // The overlay keys on the governing theme's raw brightness
    // (Flutter `CupertinoTheme.of`): a checkbox scoped to an
    // explicit-light theme paints the black overlay even though the
    // global theme leaves brightness unset (white overlay).
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::checked().spawn(commands, parent, theme)
    });
    app.update();
    let indicator = child_with(&app, checkbox, CupertinoControlPart::CheckboxIndicator);
    let scope_theme = CupertinoThemeData::default()
        .with_brightness(bevy_ui_cupertino::foundations::CupertinoBrightness::Light);
    let scope = app
        .world_mut()
        .spawn(bevy_ui_cupertino::foundations::colors::CupertinoThemeScope::new(scope_theme))
        .id();
    app.world_mut().entity_mut(checkbox).insert(ChildOf(scope));
    app.update();

    press(&mut app, checkbox, 8.0);
    tick(&mut app, Duration::from_millis(10));
    let fill = app
        .world()
        .get::<CupertinoBgColor>(indicator)
        .expect("indicator fill binding")
        .0
        .color
        .to_srgba();
    // Black at 15 % over active blue (0,122,255) -> (0, 104, 217).
    assert!(fill.red < 0.01, "black overlay red {}", fill.red);
    assert!(
        (fill.green - 104.0 / 255.0).abs() < 0.02,
        "black overlay green {}",
        fill.green
    );
    assert!(
        (fill.blue - 217.0 / 255.0).abs() < 0.02,
        "black overlay blue {}",
        fill.blue
    );
}

#[test]
fn checkbox_toggles_and_emits_payload() {
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked().spawn(commands, parent, theme)
    });
    // Semantic/host `Activate` path (Flutter `toggleable.dart:395`): the
    // spawned root carries `Checkbox` but no `Button`, so this `Activate`
    // is the only activation source and must toggle (WP-A02).
    let events = collect::<CupertinoCheckboxChanged>(&mut app, checkbox);

    activate(&mut app, checkbox);
    {
        let state = app
            .world()
            .entity(checkbox)
            .get::<CupertinoCheckboxState>()
            .expect("checkbox state");
        assert_eq!(state.value, Some(true));
    }
    assert_eq!(
        collected(&events),
        vec![CupertinoCheckboxChanged {
            entity: checkbox,
            value: Some(true),
        }]
    );

    activate(&mut app, checkbox);
    assert_eq!(
        collected(&events).last(),
        Some(&CupertinoCheckboxChanged {
            entity: checkbox,
            value: Some(false),
        })
    );
}

#[test]
fn checkbox_tristate_cycles_false_true_none() {
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::checked()
            .tristate(true)
            .spawn(commands, parent, theme)
    });
    // Semantic `Activate` path (see `checkbox_toggles_and_emits_payload`).
    let events = collect::<CupertinoCheckboxChanged>(&mut app, checkbox);

    activate(&mut app, checkbox);
    activate(&mut app, checkbox);
    activate(&mut app, checkbox);

    assert_eq!(
        collected(&events),
        vec![
            CupertinoCheckboxChanged {
                entity: checkbox,
                value: None,
            },
            CupertinoCheckboxChanged {
                entity: checkbox,
                value: Some(false),
            },
            CupertinoCheckboxChanged {
                entity: checkbox,
                value: Some(true),
            },
        ]
    );
}

#[test]
fn checkbox_fill_paints_binary_without_tween() {
    // Flutter's `_CheckboxPainter` paints from the value alone
    // (`checkbox.dart:604-643`): activation lands on the settled
    // active colour immediately, halfway through the retained 200 ms
    // progress curve or not.
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked().spawn(commands, parent, theme)
    });
    // Semantic `Activate` path (see `checkbox_toggles_and_emits_payload`).
    activate(&mut app, checkbox);
    tick(&mut app, Duration::from_millis(100));
    let indicator = child_with(&app, checkbox, CupertinoControlPart::CheckboxIndicator);
    let fill = app
        .world()
        .entity(indicator)
        .get::<CupertinoBgColor>()
        .expect("fill binding")
        .0;
    assert_eq!(
        fill.color,
        CupertinoColors::ACTIVE_BLUE.color,
        "binary paint: settled active colour at mid-progress"
    );
}

#[test]
fn checkbox_paint_tables_by_state_and_appearance() {
    // Colour tables (WP-4, `checkbox.dart:19-47`): spawn the four
    // quadrants and read the bindings back.
    let mut app = selection_test_app();
    let unchecked = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked().spawn(commands, parent, theme)
    });
    let checked = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::checked().spawn(commands, parent, theme)
    });
    let disabled_checked = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::checked()
            .disabled()
            .spawn(commands, parent, theme)
    });
    let disabled_unchecked = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked()
            .disabled()
            .spawn(commands, parent, theme)
    });
    app.update();

    let binding = |app: &App, root: Entity| {
        let indicator = child_with(app, root, CupertinoControlPart::CheckboxIndicator);
        let fill = app
            .world()
            .entity(indicator)
            .get::<CupertinoBgColor>()
            .expect("fill binding")
            .0;
        let border = app
            .world()
            .entity(indicator)
            .get::<CupertinoBorderColor>()
            .expect("border binding")
            .0;
        (fill, border, node(app, indicator).border.left)
    };

    // Unchecked: white fill, default 209-grey border at 1 dp.
    let (fill, border, width) = binding(&app, unchecked);
    assert_eq!(fill, CupertinoColors::WHITE);
    assert_eq!(border.color, Color::srgba_u8(209, 209, 214, 255));
    assert_eq!(width, Val::Px(1.0));
    // Checked: default active fill (dark variant differs per Flutter).
    let (fill, border, width) = binding(&app, checked);
    assert_eq!(fill.color, Color::srgba_u8(0, 122, 255, 255));
    assert_eq!(fill.dark_color, Color::srgba_u8(50, 100, 215, 255));
    assert_eq!(width, Val::Px(0.0));
    let _ = border;
    // Disabled checked: white at 50 % fill, disabled border.
    // Audit B4 deviation: alpha 64/255 instead of Flutter's 13/255 so
    // the border stays visible (>= 1.5 contrast) on a white card.
    let (fill, border, _) = binding(&app, disabled_checked);
    assert_eq!(fill.color, Color::srgba(1.0, 1.0, 1.0, 0.5));
    assert_eq!(border.color, Color::srgba_u8(0, 0, 0, 64));
    // Disabled unchecked: same disabled border table.
    let (_fill, border, width) = binding(&app, disabled_unchecked);
    assert_eq!(border.color, Color::srgba_u8(0, 0, 0, 64));
    assert_eq!(width, Val::Px(1.0));
}

#[test]
fn checkbox_progress_snaps_under_reduced_motion() {
    let mut state = CupertinoCheckboxState::new(Some(false));
    let _ = state.toggle();
    assert!(state.advance(0.001, true));
    assert_eq!(state.progress.value(), 1.0);
}

#[test]
fn checkbox_disabled_emits_nothing() {
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked()
            .disabled()
            .spawn(commands, parent, theme)
    });
    // Semantic `Activate` must be ignored while disabled (see
    // `checkbox_toggles_and_emits_payload`).
    let events = collect::<CupertinoCheckboxChanged>(&mut app, checkbox);

    activate(&mut app, checkbox);

    let state = app
        .world()
        .entity(checkbox)
        .get::<CupertinoCheckboxState>()
        .expect("checkbox state");
    assert_eq!(state.value, Some(false));
    assert_eq!(collected(&events), [] as [CupertinoCheckboxChanged; 0]);
}

// ── CupertinoCheckbox on Bevy Checkbox ───────────────────────────────

/// Synthesizes the pointer sequence a real click produces
/// (`Press` -> `Release` -> `Click`) on a checkbox.
fn click_checkbox(app: &mut App, checkbox: Entity) {
    let pointer = pointer_at(8.0);
    app.world_mut().trigger(PointerPress {
        entity: checkbox,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.world_mut().trigger(PointerRelease {
        entity: checkbox,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.world_mut().trigger(PointerClick {
        entity: checkbox,
        pointer,
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::from_millis(10),
        count: 1,
    });
    app.update();
}

/// Triggers one Bevy `ValueChange<bool>` proposal on a checkbox.
fn trigger_value_change(app: &mut App, checkbox: Entity, value: bool) {
    app.world_mut().trigger(ValueChange {
        source: checkbox,
        value,
        is_final: true,
    });
    app.update();
}

/// Builds an AccessKit `Click` action request for `entity` (Bevy's winit
/// accessibility integration derives the node id from the entity bits).
const fn click_request(entity: Entity) -> ActionRequest {
    ActionRequest(accesskit::ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node: NodeId(entity.to_bits()),
        data: None,
    })
}

#[test]
fn spawned_checkbox_carries_bevy_behavior_components() {
    let mut app = selection_test_app();
    // `CupertinoSelectionPlugin` registered Bevy's `CheckboxPlugin`.
    assert!(app.is_plugin_added::<CheckboxPlugin>());

    let unchecked = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked().spawn(commands, parent, theme)
    });
    let world = app.world().entity(unchecked);
    assert!(world.contains::<Checkbox>());
    assert!(world.contains::<Checkable>());
    // WP-A02: no `Button` on the root (like `Md3Checkbox` and
    // `CupertinoRadioButton`), so `ButtonPlugin` cannot emit a duplicate
    // `Activate` beside `CheckboxPlugin`'s `ValueChange` proposals.
    assert!(!world.contains::<Button>());
    assert!(!world.contains::<Checked>());
    assert_eq!(checkbox_state(&app, unchecked).value, Some(false));

    let checked = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::checked().spawn(commands, parent, theme)
    });
    assert!(app.world().entity(checked).contains::<Checked>());
    assert!(!app.world().entity(checked).contains::<Button>());
    assert_eq!(checkbox_state(&app, checked).value, Some(true));

    // Indeterminate projects to `Checked` absent (Bevy has no mixed
    // state); the Cupertino state keeps `None`.
    let indeterminate = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::indeterminate().spawn(commands, parent, theme)
    });
    let world = app.world().entity(indeterminate);
    assert!(world.contains::<Checkbox>());
    assert!(!world.contains::<Button>());
    assert!(!world.contains::<Checked>());
    assert_eq!(checkbox_state(&app, indeterminate).value, None);
}

#[test]
fn bevy_click_advances_tristate_exactly_once() {
    // Both Bevy plugins live, but the spawn root carries no `Button`
    // (WP-A02), so `ButtonPlugin` emits no `Activate` for this click:
    // `CheckboxPlugin`'s pointer-click `ValueChange` is the sole
    // proposal and one click advances exactly one tri-state step.
    // Bevy-driven shape (see `bevy_driven_app`): input + focused-input
    // dispatch plus `ButtonPlugin`, so Bevy's checkbox observers own
    // pointer/keyboard activation (`CheckboxPlugin` itself is registered
    // by `CupertinoSelectionPlugin`).
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(ButtonPlugin);
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    assert!(app.is_plugin_added::<ButtonPlugin>());
    assert!(app.is_plugin_added::<CheckboxPlugin>());
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::checked()
            .tristate(true)
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoCheckboxChanged>(&mut app, checkbox);
    assert!(app.world().entity(checkbox).contains::<Checked>());

    click_checkbox(&mut app, checkbox);
    assert_eq!(checkbox_state(&app, checkbox).value, None);
    assert!(!app.world().entity(checkbox).contains::<Checked>());
    assert_eq!(
        collected(&events),
        vec![CupertinoCheckboxChanged {
            entity: checkbox,
            value: None,
        }]
    );

    click_checkbox(&mut app, checkbox);
    assert_eq!(checkbox_state(&app, checkbox).value, Some(false));
    assert!(!app.world().entity(checkbox).contains::<Checked>());

    click_checkbox(&mut app, checkbox);
    assert_eq!(checkbox_state(&app, checkbox).value, Some(true));
    assert!(app.world().entity(checkbox).contains::<Checked>());

    let values: Vec<Option<bool>> = collected(&events).iter().map(|event| event.value).collect();
    assert_eq!(values, vec![None, Some(false), Some(true)]);
}

#[test]
fn bevy_space_and_enter_activate_exactly_once() {
    // Bevy-driven shape (see `bevy_driven_app`): input + focused-input
    // dispatch plus `ButtonPlugin`, so Bevy's checkbox observers own
    // pointer/keyboard activation (`CheckboxPlugin` itself is registered
    // by `CupertinoSelectionPlugin`).
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(ButtonPlugin);
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoCheckboxChanged>(&mut app, checkbox);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(checkbox, FocusCause::Navigated);

    // Space: Bevy checkbox proposes `true` via `ValueChange`; with no
    // `Button` on the root there is no duplicate `Activate`. Exactly
    // one advance.
    key(&mut app, KeyCode::Space);
    assert_eq!(checkbox_state(&app, checkbox).value, Some(true));
    assert!(app.world().entity(checkbox).contains::<Checked>());
    assert_eq!(
        collected(&events),
        vec![CupertinoCheckboxChanged {
            entity: checkbox,
            value: Some(true),
        }]
    );

    key(&mut app, KeyCode::Enter);
    assert_eq!(checkbox_state(&app, checkbox).value, Some(false));
    assert!(!app.world().entity(checkbox).contains::<Checked>());
    let values: Vec<Option<bool>> = collected(&events).iter().map(|event| event.value).collect();
    assert_eq!(values, vec![Some(true), Some(false)]);
}

#[test]
fn accessibility_click_request_toggles_cupertino_checkbox_exactly_once() {
    // WP-A02 regression (Flutter `toggleable.dart:395,249-255`): semantics
    // activation shares `_handleTap` with tap. Foundation's a11y bridge
    // (`bevy_ui_foundation/src/a11y/mod.rs:227`) turns an AccessKit
    // `Click` action request into `Activate`; the Cupertino observer must
    // toggle even though the entity carries Bevy `Checkbox`, and the
    // absent `Button` keeps the live `ButtonPlugin` from emitting a
    // second `Activate` for the same activation.
    // Bevy-driven shape (see `bevy_driven_app`): input + focused-input
    // dispatch plus `ButtonPlugin` and `CheckboxPlugin` (the latter
    // registered by `CupertinoSelectionPlugin`).
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(ButtonPlugin);
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    assert!(app.is_plugin_added::<CheckboxPlugin>());
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked().spawn(commands, parent, theme)
    });
    assert!(app.world().entity(checkbox).contains::<Checkbox>());
    assert!(!app.world().entity(checkbox).contains::<Button>());
    let events = collect::<CupertinoCheckboxChanged>(&mut app, checkbox);

    app.world_mut()
        .write_message(click_request(checkbox))
        .expect("ActionRequest message store is registered by the foundation plugin");
    app.update();
    assert_eq!(checkbox_state(&app, checkbox).value, Some(true));
    assert!(app.world().entity(checkbox).contains::<Checked>());
    assert_eq!(
        collected(&events),
        vec![CupertinoCheckboxChanged {
            entity: checkbox,
            value: Some(true),
        }]
    );

    // The request is consumed once: a bare frame must not toggle back or
    // re-emit through the `ControlledSync` pass.
    app.update();
    assert_eq!(checkbox_state(&app, checkbox).value, Some(true));
    assert_eq!(collected(&events).len(), 1);

    // A second request toggles back through the same semantic path.
    app.world_mut()
        .write_message(click_request(checkbox))
        .expect("ActionRequest message store is registered by the foundation plugin");
    app.update();
    assert_eq!(checkbox_state(&app, checkbox).value, Some(false));
    assert!(!app.world().entity(checkbox).contains::<Checked>());
    let values: Vec<Option<bool>> = collected(&events).iter().map(|event| event.value).collect();
    assert_eq!(values, vec![Some(true), Some(false)]);
}

#[test]
fn accessibility_click_request_is_ignored_when_disabled() {
    // WP-A02: the semantic path obeys the same disabled guard as tap
    // (Flutter `toggleable.dart:249-251`, `isInteractive`): neither an
    // AccessKit `Click` request nor a directly triggered host `Activate`
    // toggles a disabled checkbox, even with `CheckboxPlugin` live.
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(ButtonPlugin);
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked()
            .disabled()
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoCheckboxChanged>(&mut app, checkbox);

    app.world_mut()
        .write_message(click_request(checkbox))
        .expect("ActionRequest message store is registered by the foundation plugin");
    app.update();
    assert_eq!(checkbox_state(&app, checkbox).value, Some(false));
    assert!(!app.world().entity(checkbox).contains::<Checked>());
    assert_eq!(collected(&events), [] as [CupertinoCheckboxChanged; 0]);

    activate(&mut app, checkbox);
    assert_eq!(checkbox_state(&app, checkbox).value, Some(false));
    assert!(!app.world().entity(checkbox).contains::<Checked>());
    assert_eq!(collected(&events), [] as [CupertinoCheckboxChanged; 0]);
}

#[test]
fn bevy_value_change_proposals_advance_tri_state_once() {
    // Mapping table (proposal value is the binary flip from the projected
    // `Checked`; Cupertino advances its cycle once and writes back the
    // corrected projection):
    //   None x true        -> Some(false)  (Bevy's "on" corrected to off)
    //   Some(false) x true -> Some(true)
    //   Some(true) x true  -> None         (tristate; value not an absolute set)
    //   None x false       -> Some(false)
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::indeterminate().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoCheckboxChanged>(&mut app, checkbox);

    trigger_value_change(&mut app, checkbox, true);
    assert_eq!(checkbox_state(&app, checkbox).value, Some(false));
    assert!(!app.world().entity(checkbox).contains::<Checked>());

    trigger_value_change(&mut app, checkbox, true);
    assert_eq!(checkbox_state(&app, checkbox).value, Some(true));
    assert!(app.world().entity(checkbox).contains::<Checked>());

    trigger_value_change(&mut app, checkbox, true);
    assert_eq!(checkbox_state(&app, checkbox).value, None);
    assert!(!app.world().entity(checkbox).contains::<Checked>());

    trigger_value_change(&mut app, checkbox, false);
    assert_eq!(checkbox_state(&app, checkbox).value, Some(false));
    assert!(!app.world().entity(checkbox).contains::<Checked>());

    let values: Vec<Option<bool>> = collected(&events).iter().map(|event| event.value).collect();
    assert_eq!(values, vec![Some(false), Some(true), None, Some(false)]);
}

#[test]
fn cupertino_and_bevy_checked_sync_both_ways() {
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoCheckboxChanged>(&mut app, checkbox);

    // Programmatic Cupertino write (`set_checked`) flows into `Checked`
    // on the next frame, without emitting.
    app.world_mut()
        .get_mut::<CupertinoCheckboxState>(checkbox)
        .expect("checkbox state mut")
        .set_checked(Some(true));
    app.update();
    assert!(app.world().entity(checkbox).contains::<Checked>());
    assert_eq!(collected(&events), [] as [CupertinoCheckboxChanged; 0]);

    // A direct field write to indeterminate removes the projection but
    // keeps the tri-state value (no quantization to `Some(false)`).
    app.world_mut()
        .get_mut::<CupertinoCheckboxState>(checkbox)
        .expect("checkbox state mut")
        .value = None;
    app.update();
    assert_eq!(checkbox_state(&app, checkbox).value, None);
    assert!(!app.world().entity(checkbox).contains::<Checked>());
    assert_eq!(collected(&events), [] as [CupertinoCheckboxChanged; 0]);

    // The pure-state `toggle()` cycle likewise only re-projects.
    let toggled = app
        .world_mut()
        .get_mut::<CupertinoCheckboxState>(checkbox)
        .expect("checkbox state mut")
        .toggle();
    assert_eq!(toggled, Some(false));
    app.update();
    assert_eq!(checkbox_state(&app, checkbox).value, Some(false));
    assert!(!app.world().entity(checkbox).contains::<Checked>());
    assert_eq!(collected(&events), [] as [CupertinoCheckboxChanged; 0]);

    // A direct Bevy-side `Checked` insert (host data binding) flows back
    // into the Cupertino state and emits like any other change.
    app.world_mut().entity_mut(checkbox).insert(Checked);
    app.update();
    assert_eq!(checkbox_state(&app, checkbox).value, Some(true));
    assert_eq!(
        collected(&events),
        vec![CupertinoCheckboxChanged {
            entity: checkbox,
            value: Some(true),
        }]
    );

    // Removing `Checked` quantizes to `Some(false)` and emits.
    app.world_mut().entity_mut(checkbox).remove::<Checked>();
    app.update();
    assert_eq!(checkbox_state(&app, checkbox).value, Some(false));
    let values: Vec<Option<bool>> = collected(&events).iter().map(|event| event.value).collect();
    assert_eq!(values, vec![Some(true), Some(false)]);
}

#[test]
fn checkbox_both_sides_moving_to_same_value_emits_nothing() {
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoCheckboxChanged>(&mut app, checkbox);

    // Own programmatic write and a native `Checked` insert in the same
    // frame agree: the state follows exactly once and nothing emits.
    app.world_mut()
        .get_mut::<CupertinoCheckboxState>(checkbox)
        .expect("checkbox state mut")
        .set_checked(Some(true));
    app.world_mut().entity_mut(checkbox).insert(Checked);
    app.update();
    app.update();
    assert_eq!(checkbox_state(&app, checkbox).value, Some(true));
    assert!(app.world().entity(checkbox).contains::<Checked>());
    assert_eq!(collected(&events), [] as [CupertinoCheckboxChanged; 0]);

    // Same agreement in the downward direction.
    app.world_mut()
        .get_mut::<CupertinoCheckboxState>(checkbox)
        .expect("checkbox state mut")
        .set_checked(Some(false));
    app.world_mut().entity_mut(checkbox).remove::<Checked>();
    app.update();
    app.update();
    assert_eq!(checkbox_state(&app, checkbox).value, Some(false));
    assert!(!app.world().entity(checkbox).contains::<Checked>());
    assert_eq!(collected(&events), [] as [CupertinoCheckboxChanged; 0]);
}

#[test]
fn checkbox_disabled_freezes_bevy_sync() {
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked()
            .disabled()
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoCheckboxChanged>(&mut app, checkbox);

    // Neither a Bevy proposal nor a direct `Checked` insert moves a
    // disabled checkbox.
    trigger_value_change(&mut app, checkbox, true);
    app.world_mut().entity_mut(checkbox).insert(Checked);
    app.update();
    assert_eq!(checkbox_state(&app, checkbox).value, Some(false));
    assert_eq!(collected(&events), [] as [CupertinoCheckboxChanged; 0]);

    // The pending divergence applies once re-enabled (Bevy side first).
    app.world_mut()
        .get_mut::<CupertinoCheckboxState>(checkbox)
        .expect("checkbox state mut")
        .disabled = false;
    app.update();
    assert_eq!(checkbox_state(&app, checkbox).value, Some(true));
    assert!(app.world().entity(checkbox).contains::<Checked>());
    assert_eq!(
        collected(&events),
        vec![CupertinoCheckboxChanged {
            entity: checkbox,
            value: Some(true),
        }]
    );
}

#[test]
fn selection_plugin_does_not_double_register_checkbox_plugin() {
    // Hosts that add Bevy's `CheckboxPlugin` themselves (e.g. via
    // `UiWidgetsPlugins`) before `CupertinoSelectionPlugin` must not hit
    // Bevy's duplicate-plugin panic: the Cupertino plugin guards with
    // `is_plugin_added`.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CheckboxPlugin);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoSelectionPlugin);

    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::indeterminate().spawn(commands, parent, theme)
    });
    let world = app.world().entity(checkbox);
    assert!(world.contains::<Checkbox>());
    assert!(!world.contains::<Checked>());
    assert_eq!(checkbox_state(&app, checkbox).value, None);
}

#[test]
fn checkbox_label_builder_sets_the_accessibility_label() {
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked()
            .label("I agree")
            .spawn(commands, parent, theme)
    });
    app.update();
    let node = app
        .world()
        .get::<AccessibilityNode>(checkbox)
        .expect("checkbox accessibility node");
    assert_eq!(node.role(), Role::CheckBox);
    assert_eq!(node.label(), Some("I agree"));
}

// ── CUP-02: state-resolved fillColor ─────────────────────────────────

#[test]
fn checkbox_fill_color_property_resolves_widget_states() {
    let selected = CupertinoDynamicColor::new(Color::srgba_u8(10, 20, 30, 255));
    let hovered = CupertinoDynamicColor::new(Color::srgba_u8(40, 50, 60, 255));
    let focused = CupertinoDynamicColor::new(Color::srgba_u8(70, 80, 90, 255));
    let disabled = CupertinoDynamicColor::new(Color::srgba_u8(100, 110, 120, 128));
    let property = CupertinoCheckboxFillColor::fixed(CupertinoColors::WHITE)
        .with_selected(selected)
        .with_hovered(hovered)
        .with_focused(focused)
        .with_disabled(disabled);
    assert_eq!(
        property.resolve(CupertinoWidgetStates::SELECTED),
        Some(selected)
    );
    let states = CupertinoWidgetStates::SELECTED | CupertinoWidgetStates::HOVERED;
    assert_eq!(property.resolve(states), Some(hovered));
    assert_eq!(
        property.resolve(CupertinoWidgetStates::HOVERED | CupertinoWidgetStates::FOCUSED),
        Some(hovered),
        "hovered outranks focused"
    );
    assert_eq!(
        property.resolve(CupertinoWidgetStates::SELECTED | CupertinoWidgetStates::DISABLED),
        Some(disabled),
        "disabled outranks selected"
    );
    assert_eq!(
        CupertinoCheckboxFillColor::new().resolve(CupertinoWidgetStates::SELECTED),
        None,
        "unset property falls back to checkbox defaults"
    );

    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::checked()
            .fill_color_property(property)
            .spawn(commands, parent, theme)
    });
    app.update();
    let indicator = child_with(&app, checkbox, CupertinoControlPart::CheckboxIndicator);
    let fill = |app: &App| {
        app.world()
            .get::<CupertinoBgColor>(indicator)
            .expect("fill binding")
            .0
    };
    assert_eq!(fill(&app), selected, "selected state resolves fillColor");

    app.world_mut()
        .entity_mut(checkbox)
        .insert(PickingInteraction::Hovered);
    app.update();
    assert_eq!(fill(&app), hovered, "hovered state resolves fillColor");

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(checkbox, FocusCause::Navigated);
    app.update();
    assert_eq!(fill(&app), hovered, "hovered still outranks focused");

    app.world_mut()
        .entity_mut(checkbox)
        .insert(PickingInteraction::None);
    app.update();
    assert_eq!(fill(&app), focused, "focused state resolves fillColor");

    app.world_mut()
        .get_mut::<CupertinoCheckboxState>(checkbox)
        .expect("checkbox state")
        .disabled = true;
    app.update();
    assert_eq!(fill(&app), disabled, "disabled state resolves fillColor");

    // Without a fillColor property, the legacy fill_color field remains the
    // unchecked fallback and active_color the selected fallback.
    let legacy = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked()
            .fill_color(selected)
            .spawn(commands, parent, theme)
    });
    app.update();
    let legacy_indicator = child_with(&app, legacy, CupertinoControlPart::CheckboxIndicator);
    assert_eq!(
        app.world()
            .get::<CupertinoBgColor>(legacy_indicator)
            .expect("fill binding")
            .0,
        selected
    );
}
