use super::common::{
    a11y_meta, activate, children_of, current_theme, radio_state, root, test_app, tick,
};

use super::{click_pointer, observe_selection};

use std::assert_matches;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::prelude::Node;

use bevy::ui::{Checked, InteractionDisabled, Val};

use bevy_ui_material::components::selection::toggles::{
    RADIO_BORDER_DP, RADIO_DOT_DP, RADIO_DOT_GAP_DP, RADIO_INNER_DP, RADIO_OUTER_DP,
};
use bevy_ui_material::components::selection::{
    Md3RadioButton, Md3RadioDeselected, Md3RadioGroupState,
};

use bevy_ui_material::core::a11y::Md3A11yToggled;

use bevy_ui_material::core::states::Md3Selected;

use bevy_ui_material::ValueChange;

/// Observes `Md3RadioDeselected` and records the cleared index.
fn observe_radio_deselected(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<usize>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3RadioDeselected>| {
            sink.lock().expect("deselect log").push(event.index);
        });
    events
}

#[test]
fn radio_group_activate_and_native_value_are_exclusive() {
    let mut app = test_app();
    let theme = current_theme(&app);
    let group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(3)))
        .id();

    let mut options = Vec::new();
    for index in 0..3 {
        let option = {
            let mut commands = app.world_mut().commands();
            Md3RadioButton::new(index)
                .label(format!("Option {index}"))
                .spawn(&mut commands, group, &theme)
        };
        options.push(option);
    }
    app.update();

    let selections = observe_selection(&mut app, group);

    activate(&mut app, options[1]);
    assert_eq!(radio_state(&app, group).selected_index, Some(1));
    assert_matches!(app.world().entity(options[1]).get::<Checked>(), Some(_));
    assert!(
        app.world()
            .entity(options[1])
            .get::<Md3Selected>()
            .is_some()
    );
    assert_matches!(app.world().entity(options[0]).get::<Checked>(), None);
    assert_eq!(
        a11y_meta(&app, options[1]).toggled,
        Some(Md3A11yToggled::True)
    );

    // The native radio-group pipeline emits `ValueChange<Entity>` on the group
    // with the button entity as payload
    // (`bevy_ui_widgets-0.20.1/src/radio.rs:303-329`); the crate applies it in
    // `on_radio_group_value_changed` (`toggles.rs:1113-1139`).
    app.world_mut().trigger(ValueChange::<Entity> {
        source: group,
        value: options[2],
        is_final: true,
    });
    app.update();
    let state = radio_state(&app, group);
    assert_eq!(state.selected_index, Some(2));
    assert_eq!(
        (0..3).filter(|index| state.is_selected(*index)).count(),
        1,
        "exactly one option stays active"
    );
    assert_matches!(app.world().entity(options[0]).get::<Checked>(), None);
    assert_matches!(app.world().entity(options[1]).get::<Checked>(), None);
    assert_matches!(app.world().entity(options[2]).get::<Checked>(), Some(_));
    assert_eq!(
        app.world()
            .entity(options[1])
            .get::<Md3Selected>()
            .is_some(),
        false,
        "the previously selected option loses its marker"
    );

    // Re-selecting the active option is a no-op (`toggles.rs:754-760`).
    app.world_mut().trigger(ValueChange::<Entity> {
        source: group,
        value: options[2],
        is_final: true,
    });
    app.update();
    assert_eq!(*selections.lock().expect("selection log"), vec![1, 2]);

    // Out-of-range indices are rejected by `select`.
    app.world_mut().trigger(ValueChange::<Entity> {
        source: group,
        value: Entity::PLACEHOLDER,
        is_final: true,
    });
    app.update();
    assert_eq!(radio_state(&app, group).selected_index, Some(2));
    assert_eq!(selections.lock().expect("selection log").len(), 2);
}

#[test]
fn radio_disabled_group_and_option_gates() {
    let mut app = test_app();
    let theme = current_theme(&app);

    let disabled_group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(2).with_disabled()))
        .id();
    let group_option = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(1).spawn(&mut commands, disabled_group, &theme)
    };

    let enabled_group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(2)))
        .id();
    let disabled_option = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(1)
            .disabled()
            .spawn(&mut commands, enabled_group, &theme)
    };
    app.update();

    let group_selections = observe_selection(&mut app, disabled_group);
    activate(&mut app, group_option);
    app.world_mut().trigger(ValueChange::<Entity> {
        source: disabled_group,
        value: group_option,
        is_final: true,
    });
    app.update();
    assert_eq!(radio_state(&app, disabled_group).selected_index, None);
    assert!(group_selections.lock().expect("selection log").is_empty());

    // Pointer and keyboard input both go through bevy's radio observers, which
    // gate on `InteractionDisabled` (`radio.rs:200-228`).
    assert!(
        app.world()
            .entity(disabled_option)
            .get::<InteractionDisabled>()
            .is_some()
    );
    let option_selections = observe_selection(&mut app, enabled_group);
    click_pointer(&mut app, disabled_option);
    assert_eq!(radio_state(&app, enabled_group).selected_index, None);
    assert!(option_selections.lock().expect("selection log").is_empty());

    // The native `ValueChange<Entity>` path re-checks the option's own flags,
    // so a directly delivered group event cannot select a disabled option
    // either (`radio_defaults_m3.g.dart:20-40`).
    app.world_mut().trigger(ValueChange::<Entity> {
        source: enabled_group,
        value: disabled_option,
        is_final: true,
    });
    app.update();
    assert_eq!(
        radio_state(&app, enabled_group).selected_index,
        None,
        "a disabled option is not selectable through the native value change"
    );
    assert!(option_selections.lock().expect("selection log").is_empty());

    // The semantic path is gated the same way: `on_radio_button_activated`
    // rejects disabled options before selecting (`toggles.rs`).
    let activate_group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(2)))
        .id();
    let activate_option = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(1)
            .disabled()
            .spawn(&mut commands, activate_group, &theme)
    };
    app.update();
    let activate_selections = observe_selection(&mut app, activate_group);
    activate(&mut app, activate_option);
    assert_eq!(
        radio_state(&app, activate_group).selected_index,
        None,
        "a disabled option is not selectable through `Activate`"
    );
    assert!(
        activate_selections
            .lock()
            .expect("selection log")
            .is_empty()
    );
}

// ---------------------------------------------------------------------------
// Radio indicator geometry
// ---------------------------------------------------------------------------

/// WP-3/R1: Flutter paints a 16 dp rect with a centred 2 dp stroke —
/// effective outer Ø18, dot Ø9 (`_kOuterRadius`/`_kInnerRadius`,
/// `radio.dart:31-32`), leaving 2.5 dp of `primary` space per side in
/// the border-box ring.
#[test]
fn radio_indicator_geometry_is_pixel_exact_and_concentric() {
    assert!((RADIO_OUTER_DP - 18.0).abs() < f32::EPSILON);
    assert!((RADIO_BORDER_DP - 2.0).abs() < f32::EPSILON);
    assert!((RADIO_INNER_DP - 14.0).abs() < f32::EPSILON);
    assert!((RADIO_DOT_DP - 9.0).abs() < f32::EPSILON);
    assert!((RADIO_DOT_GAP_DP - 2.5).abs() < f32::EPSILON);

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let radio = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0)
            .selected(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let ring = children_of(&app, radio)[0];
    let ring_node = app.world().get::<Node>(ring).expect("radio ring node");
    assert_eq!(ring_node.width, Val::Px(RADIO_OUTER_DP));
    assert_eq!(ring_node.height, Val::Px(RADIO_OUTER_DP));
    assert_eq!(ring_node.border, bevy::ui::UiRect::all(Val::Px(2.0)));
    assert_eq!(
        ring_node.border_radius,
        bevy::ui::BorderRadius::all(Val::Px(RADIO_OUTER_DP / 2.0))
    );
    assert_eq!(ring_node.margin, bevy::ui::UiRect::ZERO);
    assert_eq!(ring_node.padding, bevy::ui::UiRect::ZERO);
    assert_eq!(ring_node.justify_content, bevy::ui::JustifyContent::Center);
    assert_eq!(ring_node.align_items, bevy::ui::AlignItems::Center);

    let dot = children_of(&app, ring)[0];
    let dot_node = app.world().get::<Node>(dot).expect("radio dot node");
    assert_eq!(dot_node.width, Val::Px(RADIO_DOT_DP));
    assert_eq!(dot_node.height, Val::Px(RADIO_DOT_DP));
    assert_eq!(dot_node.margin, bevy::ui::UiRect::ZERO);
    assert_eq!(dot_node.padding, bevy::ui::UiRect::ZERO);
    assert_eq!(dot_node.justify_self, bevy::ui::JustifySelf::Center);
    assert_eq!(dot_node.align_self, bevy::ui::AlignSelf::Center);
    assert_eq!(dot_node.min_width, Val::Px(0.0));
    assert_eq!(dot_node.min_height, Val::Px(0.0));
    // WP-3/R1: 18 dp border-box - 2 * 2 dp stroke - 9 dp dot = 5 dp split
    // symmetrically into two 2.5 dp gaps.
    let face = RADIO_OUTER_DP - 2.0 * RADIO_BORDER_DP;
    let gap = (face - dot_node_width(dot_node)) / 2.0;
    assert!((gap - 2.5).abs() < f32::EPSILON);

    // The 200 ms scale keeps the dot concentric on every intermediate frame:
    // resizing it must never introduce a margin offset.
    let mut group_state = Md3RadioGroupState::new(2);
    assert!(group_state.select(0));
    let group = app.world_mut().spawn((Node::default(), group_state)).id();
    let first = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0)
            .selected(true)
            .spawn(&mut commands, group, &theme)
    };
    let second = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(1).spawn(&mut commands, group, &theme)
    };
    app.update();
    let second_dot = children_of(&app, children_of(&app, second)[0])[0];
    assert_eq!(
        app.world().get::<Node>(second_dot).expect("idle dot").width,
        Val::Px(0.0)
    );

    activate(&mut app, second);
    assert_eq!(radio_state(&app, group).selected_index, Some(1));
    tick(&mut app, Duration::from_millis(50));
    let mid = app.world().get::<Node>(second_dot).expect("scaled dot");
    let mid_width = dot_node_width(mid);
    assert!(
        mid_width > 0.0 && mid_width < RADIO_DOT_DP,
        "the dot grows through the 200 ms transition, got {mid_width} dp"
    );
    assert_eq!(mid.margin, bevy::ui::UiRect::ZERO);
    assert_eq!(mid.padding, bevy::ui::UiRect::ZERO);
    assert_eq!(mid.align_self, bevy::ui::AlignSelf::Center);
    assert_eq!(mid.justify_self, bevy::ui::JustifySelf::Center);
    assert_eq!(
        mid.border_radius,
        bevy::ui::BorderRadius::all(Val::Px(mid_width / 2.0)),
        "the dot stays a circle while it scales"
    );

    // The retired dot shrinks symmetrically too.
    let first_dot = children_of(&app, children_of(&app, first)[0])[0];
    tick(&mut app, Duration::from_millis(50));
    let retiring = app.world().get::<Node>(first_dot).expect("retiring dot");
    assert!(dot_node_width(retiring) < RADIO_DOT_DP);
    assert_eq!(retiring.margin, bevy::ui::UiRect::ZERO);
    assert_eq!(retiring.align_self, bevy::ui::AlignSelf::Center);
    assert_eq!(retiring.justify_self, bevy::ui::JustifySelf::Center);
}

/// Returns the width of a dot node, whether it is selected or retired.
fn dot_node_width(node: &Node) -> f32 {
    match node.width {
        Val::Px(width) => width,
        other => panic!("expected a px dot width, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Slider
// ---------------------------------------------------------------------------

#[test]
fn radio_dot_scales_through_the_two_hundred_millisecond_transition() {
    let mut app = test_app();
    let theme = current_theme(&app);
    let mut group_state = Md3RadioGroupState::new(2);
    group_state.selected_index = Some(0);
    let parent = app.world_mut().spawn((Node::default(), group_state)).id();
    let first = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0)
            .selected(true)
            .spawn(&mut commands, parent, &theme)
    };
    let second = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(1).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let second_dot = children_of(&app, children_of(&app, second)[0])[0];
    assert_eq!(
        app.world().get::<Node>(second_dot).expect("idle dot").width,
        Val::Px(0.0),
        "an unselected radio has no dot"
    );

    activate(&mut app, second);
    assert_eq!(radio_state(&app, parent).selected_index, Some(1));
    tick(&mut app, Duration::from_millis(100));
    let mid = match app.world().get::<Node>(second_dot).expect("dot").width {
        Val::Px(width) => width,
        other => panic!("unexpected width {other:?}"),
    };
    assert!(
        mid > 0.0 && mid < 9.0,
        "the dot grows through the 200 ms transition, got {mid}"
    );
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        app.world()
            .get::<Node>(second_dot)
            .expect("settled dot")
            .width,
        Val::Px(9.0),
        "the settled dot is Ø9 (Flutter `2 * _kInnerRadius`)"
    );
    let first_dot = children_of(&app, children_of(&app, first)[0])[0];
    assert_eq!(
        app.world()
            .get::<Node>(first_dot)
            .expect("retired dot")
            .width,
        Val::Px(0.0)
    );
}

#[test]
fn toggleable_radio_clears_on_reactivation_and_custom_dot_stays_centered() {
    let mut app = test_app();
    let theme = current_theme(&app);
    let group = app
        .world_mut()
        .spawn((
            Node::default(),
            Md3RadioGroupState::new(2).with_toggleable(),
        ))
        .id();
    let first = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0)
            .selected(true)
            .inner_radius(6.0)
            .spawn(&mut commands, group, &theme)
    };
    let second = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(1).spawn(&mut commands, group, &theme)
    };
    app.update();

    // `Radio.innerRadius` is a radius: 6 dp becomes a 12 dp dot inside the
    // 14 dp inner face (Ø18 ring minus the 2 dp stroke), leaving a
    // symmetric 1 dp gap on every side.
    let first_dot = children_of(&app, children_of(&app, first)[0])[0];
    let dot = app.world().get::<Node>(first_dot).expect("custom dot");
    assert_eq!(dot.width, Val::Px(12.0));
    assert_eq!(dot.height, Val::Px(12.0));
    assert_eq!(dot.margin, bevy::ui::UiRect::ZERO);
    assert_eq!(dot.padding, bevy::ui::UiRect::ZERO);
    assert!(((RADIO_INNER_DP - 12.0) / 2.0 - 1.0).abs() < f32::EPSILON);

    let deselected = observe_radio_deselected(&mut app, group);
    activate(&mut app, second);
    assert_eq!(radio_state(&app, group).selected_index, Some(1));

    // A toggleable group clears its value when the selected option is
    // activated again, like Flutter's `Radio.toggleable` calling
    // `onChanged(null)`.
    activate(&mut app, second);
    assert_eq!(radio_state(&app, group).selected_index, None);
    assert_eq!(*deselected.lock().expect("deselect log"), vec![1]);

    tick(&mut app, Duration::from_millis(250));
    let second_dot = children_of(&app, children_of(&app, second)[0])[0];
    for dot in [first_dot, second_dot] {
        assert_eq!(
            app.world().get::<Node>(dot).expect("retired dot").width,
            Val::Px(0.0),
            "a cleared group scales both dots out"
        );
    }
}

use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusedInput, InputFocus};

/// A radio group exposes exactly one tab stop (the selected option), and
/// arrow keys move both the selection and the stop/focus to the next
/// option, wrapping at the ends.
#[test]
fn radio_group_arrow_keys_single_tab_stop() {
    let mut app = test_app();
    let theme = current_theme(&app);
    let mut group_state = Md3RadioGroupState::new(3);
    group_state.selected_index = Some(0);
    let group = app.world_mut().spawn((Node::default(), group_state)).id();
    let mut options = Vec::new();
    for index in 0..3 {
        let option = {
            let mut commands = app.world_mut().commands();
            Md3RadioButton::new(index)
                .selected(index == 0)
                .spawn(&mut commands, group, &theme)
        };
        options.push(option);
    }
    app.update();

    let tab_stops = |app: &App| -> Vec<Entity> {
        options
            .iter()
            .copied()
            .filter(|option| {
                app.world()
                    .get::<bevy::input_focus::tab_navigation::TabIndex>(*option)
                    .is_some()
            })
            .collect()
    };
    assert_eq!(
        tab_stops(&app),
        vec![options[0]],
        "exactly one tab stop in the group (the selected option)"
    );

    if app.world().contains_resource::<InputFocus>() {
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(options[0], bevy::input_focus::FocusCause::Navigated);
    }
    let press_arrow = |app: &mut App, key_code: KeyCode, logical: Key, focused: Entity| {
        app.world_mut().trigger(FocusedInput::new(
            focused,
            super::common::keyboard_input(key_code, logical),
            Entity::PLACEHOLDER,
        ));
        app.update();
    };

    press_arrow(&mut app, KeyCode::ArrowDown, Key::ArrowDown, options[0]);
    assert_eq!(radio_state(&app, group).selected_index, Some(1));
    assert_eq!(
        tab_stops(&app),
        vec![options[1]],
        "the single tab stop follows the arrow selection"
    );
    if app.world().contains_resource::<InputFocus>() {
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(options[1]),
            "focus moves with the selection"
        );
    }

    press_arrow(&mut app, KeyCode::ArrowRight, Key::ArrowRight, options[1]);
    assert_eq!(radio_state(&app, group).selected_index, Some(2));
    assert_eq!(tab_stops(&app), vec![options[2]]);

    // Wrapping past the last option returns to the first.
    press_arrow(&mut app, KeyCode::ArrowDown, Key::ArrowDown, options[2]);
    assert_eq!(radio_state(&app, group).selected_index, Some(0));
    assert_eq!(tab_stops(&app), vec![options[0]]);

    // ArrowUp from the first wraps backward to the last.
    press_arrow(&mut app, KeyCode::ArrowUp, Key::ArrowUp, options[0]);
    assert_eq!(radio_state(&app, group).selected_index, Some(2));
    assert_eq!(tab_stops(&app), vec![options[2]]);
}

/// Three-way bridge: an own selection write made before the `PostUpdate`
/// sync turns a stale native group payload (still at the consensus) into a
/// repaint-only no-op; a genuine native move then wins exactly once, and a
/// programmatic own write follows into every button's `Checked` silently.
#[test]
fn radio_three_way_own_write_and_stale_native_payload() {
    let mut app = test_app();
    let theme = current_theme(&app);
    let group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(3)))
        .id();

    let mut options = Vec::new();
    for index in 0..3 {
        let option = {
            let mut commands = app.world_mut().commands();
            Md3RadioButton::new(index).spawn(&mut commands, group, &theme)
        };
        options.push(option);
    }
    app.update();
    let selections = observe_selection(&mut app, group);

    // Establish consensus Some(0) through the semantic activation path.
    activate(&mut app, options[0]);
    assert_eq!(radio_state(&app, group).selected_index, Some(0));
    assert_eq!(*selections.lock().expect("selection log"), vec![0]);

    // Own write lands before any frame sync; a stale group payload for the
    // consensus option must not revert it.
    let moved = app
        .world_mut()
        .get_mut::<Md3RadioGroupState>(group)
        .expect("radio group state")
        .select(2);
    assert!(moved);
    app.world_mut().trigger(ValueChange::<Entity> {
        source: group,
        value: options[0],
        is_final: true,
    });
    app.update();
    assert_eq!(
        radio_state(&app, group).selected_index,
        Some(2),
        "the stale native payload does not overwrite the own write"
    );
    assert_matches!(app.world().entity(options[2]).get::<Checked>(), Some(_));
    assert_eq!(
        *selections.lock().expect("selection log"),
        vec![0],
        "a stale payload emits no `Md3SelectionChanged`"
    );

    // A genuine native move wins exactly once.
    app.world_mut().trigger(ValueChange::<Entity> {
        source: group,
        value: options[1],
        is_final: true,
    });
    app.update();
    assert_eq!(radio_state(&app, group).selected_index, Some(1));
    assert_matches!(app.world().entity(options[1]).get::<Checked>(), Some(_));
    assert_matches!(app.world().entity(options[2]).get::<Checked>(), None);
    assert_eq!(
        *selections.lock().expect("selection log"),
        vec![0, 1],
        "the native move emits exactly one event"
    );

    // A programmatic own write follows into the buttons' `Checked` silently.
    let moved = app
        .world_mut()
        .get_mut::<Md3RadioGroupState>(group)
        .expect("radio group state")
        .select(2);
    assert!(moved);
    app.update();
    assert_matches!(app.world().entity(options[2]).get::<Checked>(), Some(_));
    assert_matches!(app.world().entity(options[1]).get::<Checked>(), None);
    assert_eq!(
        selections.lock().expect("selection log").len(),
        2,
        "programmatic own writes stay event-free"
    );
}

/// Smoke: `md_radio_button` spawns its root state with the requested index.
#[test]
fn md_radio_button_wrapper_spawns_root_state() {
    use bevy_ui_material::components::selection::{Md3RadioButtonState, md_radio_button};

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let radio = {
        let mut commands = app.world_mut().commands();
        md_radio_button(&mut commands, parent, &theme, 2, true)
    };
    app.update();
    let state = app
        .world()
        .entity(radio)
        .get::<Md3RadioButtonState>()
        .expect("md_radio_button root state");
    assert_eq!(state.index, 2);
}

/// Regression (Bug 1): a disabled group must not deselect through the
/// per-button toggleable path. `apply_radio_activation` used to call
/// `group.clear()` directly, bypassing the `disabled` check inside
/// `activate` — and the per-button markers the callers gate on only
/// propagate in `PostUpdate`, so disabling the group and activating its
/// selected toggleable button in the same frame cleared the selection.
#[test]
fn disabled_group_toggleable_button_does_not_deselect() {
    let mut app = test_app();
    let theme = current_theme(&app);
    let group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(2)))
        .id();
    let mut options = Vec::new();
    for index in 0..2 {
        let mut commands = app.world_mut().commands();
        let option = Md3RadioButton::new(index)
            .selected(index == 1)
            .toggleable(true)
            .spawn(&mut commands, group, &theme);
        options.push(option);
    }
    app.update();
    assert_eq!(radio_state(&app, group).selected_index, Some(1));
    let deselected = observe_radio_deselected(&mut app, group);

    // Disable the group and activate the selected toggleable button in
    // the same frame (no update in between to propagate markers).
    app.world_mut()
        .get_mut::<Md3RadioGroupState>(group)
        .expect("group state")
        .disabled = true;
    activate(&mut app, options[1]);

    assert_eq!(
        radio_state(&app, group).selected_index,
        Some(1),
        "a disabled group keeps its selection"
    );
    assert!(
        deselected.lock().expect("deselect log").is_empty(),
        "no Md3RadioDeselected fires for a disabled group"
    );
}
