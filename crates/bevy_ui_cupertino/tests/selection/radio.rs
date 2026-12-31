//! Radio tests, split from `selection`.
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

use accesskit::Role;
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::Text;
use bevy::ui::{Checked, Node, Val};
use bevy::ui_widgets::RadioGroup;
use bevy_a11y::AccessibilityNode;
use std::time::Duration;

use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoRadio, CupertinoRadioChanged, CupertinoRadioGroupState,
    CupertinoRadioState, RADIO_OUTER_DIAMETER_DP, RADIO_SIZE_DP,
};

use bevy::color::Color;
use bevy_ui_cupertino::foundations::CupertinoBgColor;

use super::common::{node, px, selection_test_app, spawn_widget, theme, tick};
use super::{activate, child_with, collect, collected, press};

// ── CupertinoRadio ───────────────────────────────────────────────────

#[test]
fn radio_pressed_overlay_is_immediate_and_white_by_default() {
    // Flutter: the lone tap recognizer wins its arena by default on
    // pointer down (`gestures/arena.dart` `_resolveByDefault`), so
    // the overlay paints immediately; and it is black only for an
    // explicit light theme brightness — the default theme's
    // brightness is null, so the overlay is white at 15 %
    // (`radio.dart:542-544`, `theme.dart:24`): invisible over the
    // white unselected fill, lightening the blue selected ring to
    // (38, 142, 255).
    let mut app = selection_test_app();
    let radio = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoRadio::new(0)
            .selected(true)
            .spawn(commands, parent, theme)
    });
    app.update();
    let ring = child_with(&app, radio, CupertinoControlPart::RadioRing);
    let fill = |app: &App| {
        app.world()
            .get::<CupertinoBgColor>(ring)
            .expect("ring fill binding")
            .0
            .color
    };
    assert_eq!(fill(&app), Color::srgba_u8(0, 122, 255, 255));

    press(&mut app, radio, 8.0);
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
fn radio_pressed_overlay_resolves_the_scoped_theme_brightness() {
    // The overlay keys on the governing theme's raw brightness
    // (Flutter `CupertinoTheme.of`): a radio scoped to an
    // explicit-light theme paints the black overlay even though the
    // global theme leaves brightness unset (white overlay).
    let mut app = selection_test_app();
    let radio = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoRadio::new(0)
            .selected(true)
            .spawn(commands, parent, theme)
    });
    app.update();
    let ring = child_with(&app, radio, CupertinoControlPart::RadioRing);
    let scope_theme = bevy_ui_cupertino::CupertinoThemeData::default()
        .with_brightness(bevy_ui_cupertino::foundations::CupertinoBrightness::Light);
    let scope = app
        .world_mut()
        .spawn(bevy_ui_cupertino::foundations::colors::CupertinoThemeScope::new(scope_theme))
        .id();
    app.world_mut().entity_mut(radio).insert(ChildOf(scope));
    app.update();

    press(&mut app, radio, 8.0);
    tick(&mut app, Duration::from_millis(10));
    let fill = app
        .world()
        .get::<CupertinoBgColor>(ring)
        .expect("ring fill binding")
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
fn radio_selects_once_and_emits_value() {
    let mut app = selection_test_app();
    let radio = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoRadio::new(7).spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoRadioChanged>(&mut app, radio);

    assert_eq!(RADIO_SIZE_DP, 18.0);
    assert_eq!(node(&app, radio).width, Val::Px(RADIO_SIZE_DP));

    // Flutter paints a 14 dp circle centred in the 18 dp widget.
    let ring = child_with(&app, radio, CupertinoControlPart::RadioRing);
    assert_eq!(node(&app, ring).width, Val::Px(RADIO_OUTER_DIAMETER_DP));
    assert_eq!(node(&app, ring).left, Val::Px(2.0));

    activate(&mut app, radio);
    {
        let state = app
            .world()
            .entity(radio)
            .get::<CupertinoRadioState>()
            .expect("radio state");
        assert!(state.selected);
    }
    assert_eq!(
        collected(&events),
        vec![CupertinoRadioChanged {
            entity: radio,
            value: 7,
        }]
    );

    // Selecting an already selected radio is a no-op.
    activate(&mut app, radio);
    assert_eq!(collected(&events).len(), 1);
}

#[test]
fn radio_checkmark_style_swaps_the_dot_for_a_glyph() {
    let mut app = selection_test_app();
    let radio = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoRadio::new(3)
            .selected(true)
            .use_checkmark_style()
            .spawn(commands, parent, theme)
    });
    let dot = child_with(&app, radio, CupertinoControlPart::RadioDot);
    assert_eq!(node(&app, dot).width, Val::Px(0.0));

    let glyph = child_with(&app, radio, CupertinoControlPart::RadioGlyph);
    assert_eq!(
        app.world()
            .entity(glyph)
            .get::<Text>()
            .expect("glyph text")
            .0,
        "\u{2713}"
    );
}

#[test]
fn radio_dot_is_fixed_595_binary() {
    // Flutter paints the dot at the fixed `_kInnerRadius` diameter
    // (5.95 dp) from the value alone (`radio.dart:514-545`) — no
    // growth tween (WP-4 binary paint).
    let mut app = selection_test_app();
    let radio = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoRadio::new(5).spawn(commands, parent, theme)
    });
    let dot = child_with(&app, radio, CupertinoControlPart::RadioDot);

    activate(&mut app, radio);
    tick(&mut app, Duration::from_millis(100));
    assert!(
        (px(node(&app, dot).height) - 5.95).abs() < 0.01,
        "binary dot height at mid-progress: {}",
        px(node(&app, dot).height)
    );

    tick(&mut app, Duration::from_millis(100));
    assert!((px(node(&app, dot).height) - 5.95).abs() < 0.01);
}

#[test]
fn radio_group_checked_state_is_projected_and_moves_exclusively() {
    let mut app = selection_test_app();
    let theme = theme(&app);
    let (owner, members) = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let row = commands
            .spawn(Node {
                flex_direction: bevy::ui::FlexDirection::Row,
                ..Node::default()
            })
            .id();
        commands.entity(row).insert(ChildOf(parent));
        let members = [10, 20, 30]
            .into_iter()
            .map(|value| {
                CupertinoRadio::new(value)
                    .selected(value == 10)
                    .spawn(&mut commands, row, &theme)
            })
            .collect::<Vec<_>>();
        app.world_mut().flush();
        (row, members)
    };
    app.update();

    // The `Checked` projection is the source Bevy's `UiPlugin`
    // accessibility observers map to `toggled` in a full host (those
    // observers are crate-private to `bevy_ui` and absent from this
    // `MinimalPlugins` harness, where `toggled()` stays unset); the
    // headless contract is the `RadioButton` role plus exactly one
    // `Checked` member.
    let projected = |app: &App, members: &[Entity]| {
        members
            .iter()
            .map(|member| {
                let entity = app.world().entity(*member);
                let node = entity
                    .get::<AccessibilityNode>()
                    .expect("radio member accessibility node");
                assert_eq!(node.role(), Role::RadioButton);
                entity.contains::<Checked>()
            })
            .collect::<Vec<_>>()
    };

    assert!(
        app.world().entity(owner).contains::<RadioGroup>(),
        "the group owner carries Bevy's RadioGroup"
    );
    assert_eq!(
        projected(&app, &members),
        vec![true, false, false],
        "exactly the selected member carries Checked"
    );

    activate(&mut app, members[1]);
    assert_eq!(
        projected(&app, &members),
        vec![false, true, false],
        "activating a sibling moves Checked exclusively"
    );
    assert_eq!(
        app.world()
            .entity(owner)
            .get::<CupertinoRadioGroupState>()
            .expect("group state")
            .selected_value,
        Some(20)
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one table over both directions and both arrow keys, each on a fresh app"
)]
fn radio_arrows_follow_radio_group_reading_order_in_ltr_and_rtl() {
    // #375 guard: Flutter's `RadioGroup` shortcuts are
    // unconditional (`radio_group.dart:97-100`): Right/Down select
    // next, Left/Up previous, in both reading directions. The kit
    // radio handler already matches; this pins it in LTR and RTL.
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput, NativeKey};
    use bevy::input_focus::{FocusedInput, InputFocus};

    for direction in [
        bevy_ui_cupertino::foundations::theme::CupertinoTextDirection::Ltr,
        bevy_ui_cupertino::foundations::theme::CupertinoTextDirection::Rtl,
    ] {
        let mut app = selection_test_app();
        app.world_mut()
            .resource_mut::<bevy_ui_cupertino::foundations::theme::CupertinoThemeData>()
            .direction = direction;
        let theme = theme(&app);
        let (owner, members) = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            let row = commands
                .spawn(Node {
                    flex_direction: bevy::ui::FlexDirection::Row,
                    ..Node::default()
                })
                .id();
            commands.entity(row).insert(ChildOf(parent));
            let members = [10, 20, 30]
                .into_iter()
                .map(|value| {
                    CupertinoRadio::new(value).selected(value == 10).spawn(
                        &mut commands,
                        row,
                        &theme,
                    )
                })
                .collect::<Vec<_>>();
            app.world_mut().flush();
            (row, members)
        };
        app.update();
        let checked = |app: &App| {
            members
                .iter()
                .map(|member| app.world().entity(*member).contains::<Checked>())
                .collect::<Vec<_>>()
        };
        let key_on = |app: &mut App, entity: Entity, key_code: KeyCode| {
            app.world_mut().trigger(FocusedInput::new(
                entity,
                KeyboardInput {
                    key_code,
                    logical_key: Key::Unidentified(NativeKey::Unidentified),
                    state: ButtonState::Pressed,
                    text: None,
                    repeat: false,
                    window: Entity::PLACEHOLDER,
                },
                Entity::PLACEHOLDER,
            ));
            app.update();
            app.update();
        };
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(members[0], bevy::input_focus::FocusCause::Navigated);
        key_on(&mut app, members[0], KeyCode::ArrowRight);
        assert_eq!(
            checked(&app),
            vec![false, true, false],
            "ArrowRight selects next in {direction:?}"
        );
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(members[1]));
        assert_eq!(
            app.world()
                .entity(owner)
                .get::<CupertinoRadioGroupState>()
                .expect("group state")
                .selected_value,
            Some(20)
        );
    }

    // ArrowLeft from the first member wraps to the last, in both
    // directions (fresh app per press, like the unit test in
    // `radio/mod.rs`).
    for direction in [
        bevy_ui_cupertino::foundations::theme::CupertinoTextDirection::Ltr,
        bevy_ui_cupertino::foundations::theme::CupertinoTextDirection::Rtl,
    ] {
        let mut app = selection_test_app();
        app.world_mut()
            .resource_mut::<bevy_ui_cupertino::foundations::theme::CupertinoThemeData>()
            .direction = direction;
        let theme = theme(&app);
        let members = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            let row = commands.spawn(Node::default()).id();
            commands.entity(row).insert(ChildOf(parent));
            let members = [10, 20, 30]
                .into_iter()
                .map(|value| {
                    CupertinoRadio::new(value).selected(value == 10).spawn(
                        &mut commands,
                        row,
                        &theme,
                    )
                })
                .collect::<Vec<_>>();
            app.world_mut().flush();
            members
        };
        app.update();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(members[0], bevy::input_focus::FocusCause::Navigated);
        app.world_mut().trigger(FocusedInput::new(
            members[0],
            KeyboardInput {
                key_code: KeyCode::ArrowLeft,
                logical_key: Key::Unidentified(NativeKey::Unidentified),
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            },
            Entity::PLACEHOLDER,
        ));
        app.update();
        app.update();
        assert_eq!(
            members
                .iter()
                .map(|member| app.world().entity(*member).contains::<Checked>())
                .collect::<Vec<_>>(),
            vec![false, false, true],
            "ArrowLeft wraps to last in {direction:?}"
        );
    }
}

#[test]
fn radio_direct_checked_swap_and_group_write_sync_both_ways() {
    let mut app = selection_test_app();
    let theme = theme(&app);
    let (owner, members) = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let row = commands
            .spawn(Node {
                flex_direction: bevy::ui::FlexDirection::Row,
                ..Node::default()
            })
            .id();
        commands.entity(row).insert(ChildOf(parent));
        let members = [10, 20]
            .into_iter()
            .map(|value| {
                CupertinoRadio::new(value)
                    .selected(value == 10)
                    .spawn(&mut commands, row, &theme)
            })
            .collect::<Vec<_>>();
        app.world_mut().flush();
        (row, members)
    };
    app.update();
    let selected_flags = |app: &App| {
        members
            .iter()
            .map(|member| {
                app.world()
                    .entity(*member)
                    .get::<CupertinoRadioState>()
                    .expect("radio state")
                    .selected
            })
            .collect::<Vec<_>>()
    };
    let first_events = collect::<CupertinoRadioChanged>(&mut app, members[0]);
    let second_events = collect::<CupertinoRadioChanged>(&mut app, members[1]);

    // External native change: swap `Checked` directly (host data
    // binding). The group follows exactly once and emits once for the
    // newly checked member (a second frame must not re-emit).
    app.world_mut().entity_mut(members[1]).insert(Checked);
    app.world_mut().entity_mut(members[0]).remove::<Checked>();
    app.update();
    app.update();
    assert_eq!(selected_flags(&app), vec![false, true]);
    assert_eq!(
        app.world()
            .entity(owner)
            .get::<CupertinoRadioGroupState>()
            .expect("group state")
            .selected_value,
        Some(20)
    );
    assert!(app.world().entity(members[1]).contains::<Checked>());
    assert!(!app.world().entity(members[0]).contains::<Checked>());
    assert_eq!(
        collected(&second_events),
        vec![CupertinoRadioChanged {
            entity: members[1],
            value: 20,
        }]
    );

    // Programmatic own write: the group selection moves the members and
    // their `Checked` projection must follow, without emitting.
    if let Some(mut group) = app.world_mut().get_mut::<CupertinoRadioGroupState>(owner) {
        let _ = group.select_value(10);
    }
    app.update();
    app.update();
    assert_eq!(selected_flags(&app), vec![true, false]);
    assert_eq!(
        app.world()
            .entity(owner)
            .get::<CupertinoRadioGroupState>()
            .expect("group state")
            .selected_value,
        Some(10)
    );
    assert!(app.world().entity(members[0]).contains::<Checked>());
    assert!(!app.world().entity(members[1]).contains::<Checked>());
    assert_eq!(collected(&first_events), [] as [CupertinoRadioChanged; 0]);
    assert_eq!(collected(&second_events).len(), 1);
}

#[test]
fn radio_disabled_emits_nothing() {
    let mut app = selection_test_app();
    let radio = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoRadio::new(1)
            .disabled()
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoRadioChanged>(&mut app, radio);

    activate(&mut app, radio);

    let state = app
        .world()
        .entity(radio)
        .get::<CupertinoRadioState>()
        .expect("radio state");
    assert!(!state.selected);
    assert_eq!(collected(&events), [] as [CupertinoRadioChanged; 0]);
}

#[test]
fn radio_label_builder_sets_the_accessibility_label() {
    let mut app = selection_test_app();
    let radio = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoRadio::new(7)
            .label("Choice seven")
            .spawn(commands, parent, theme)
    });
    app.update();
    let node = app
        .world()
        .get::<AccessibilityNode>(radio)
        .expect("radio accessibility node");
    assert_eq!(node.role(), Role::RadioButton);
    assert_eq!(node.label(), Some("Choice seven"));
}
