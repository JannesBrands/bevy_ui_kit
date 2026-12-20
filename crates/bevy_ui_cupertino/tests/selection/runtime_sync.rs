//! Runtime-sync tests (cupertino-components WP-3): `disabled` flips
//! after spawn mirror onto `InteractionDisabled`/`UiOpacity`, the tab
//! stop/halo surface, and the accessibility disabled flag in both
//! directions; the slider accessibility node carries the numeric
//! value, percent label, step and actions; slider drags emit exactly
//! one change-started/change-ended pair.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use accesskit::{Action, Role};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::ui::{FlexDirection, InteractionDisabled, Node};
use bevy_a11y::AccessibilityNode;

use bevy_ui_cupertino::components::selection::{
    CupertinoCheckbox, CupertinoCheckboxState, CupertinoControlPart, CupertinoRadio,
    CupertinoRadioGroupState, CupertinoRadioState, CupertinoSegmentedControl,
    CupertinoSegmentedControlState, CupertinoSlider, CupertinoSliderChangeEnded,
    CupertinoSliderChangeStarted, CupertinoSliderState, CupertinoSlidingSegmentedControl,
    CupertinoSlidingSegmentedControlState, CupertinoSwitch, CupertinoSwitchState, RADIO_DOT_DP,
    SWITCH_THUMB_BORDER_DP,
};
use bevy_ui_cupertino::foundation::{SemanticsIncrement, SemanticsSetValue, UiOpacity};
use bevy_ui_cupertino::foundations::theme::CupertinoFocusHalo;

use bevy_ui_cupertino::foundations::colors::CupertinoColors;

use super::common::{node, selection_test_app, spawn_widget, theme};
use super::slider::{fake_slider_layout, slider_inner};
use super::{activate, child_with, collect, collected, press, release};

/// Accessibility disabled flag of `entity` (panics without a node).
fn a11y_disabled(app: &bevy::app::App, entity: Entity) -> bool {
    app.world()
        .entity(entity)
        .get::<AccessibilityNode>()
        .expect("accessibility node")
        .is_disabled()
}

#[test]
fn switch_runtime_disabled_flip_mirrors_surface_and_a11y() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    app.update();
    assert!(
        app.world()
            .entity(switch)
            .get::<InteractionDisabled>()
            .is_none()
    );
    assert!(app.world().entity(switch).get::<UiOpacity>().is_none());
    assert!(app.world().entity(switch).get::<TabIndex>().is_some());
    assert!(!a11y_disabled(&app, switch));

    app.world_mut()
        .get_mut::<CupertinoSwitchState>(switch)
        .expect("switch state")
        .disabled = true;
    app.update();
    app.update();
    // Disabled dim + interaction gate + tab stop/halo removal + a11y flag.
    // CUP-21: the halo lives on the track part, not the root.
    let track = child_with(&app, switch, CupertinoControlPart::SwitchTrack);
    assert!(
        app.world()
            .entity(switch)
            .get::<InteractionDisabled>()
            .is_some()
    );
    assert_eq!(
        app.world()
            .entity(switch)
            .get::<UiOpacity>()
            .expect("dim")
            .0,
        0.5
    );
    assert!(app.world().entity(switch).get::<TabIndex>().is_none());
    assert!(
        app.world()
            .entity(switch)
            .get::<CupertinoFocusHalo>()
            .is_none(),
        "the switch root never carries the halo"
    );
    assert!(
        app.world()
            .entity(track)
            .get::<CupertinoFocusHalo>()
            .is_none(),
        "disabling drops the track halo"
    );
    assert!(a11y_disabled(&app, switch));

    app.world_mut()
        .get_mut::<CupertinoSwitchState>(switch)
        .expect("switch state")
        .disabled = false;
    app.update();
    app.update();
    assert!(
        app.world()
            .entity(switch)
            .get::<InteractionDisabled>()
            .is_none()
    );
    assert!(app.world().entity(switch).get::<UiOpacity>().is_none());
    assert_eq!(
        app.world().entity(switch).get::<TabIndex>(),
        Some(&TabIndex(0))
    );
    let track = child_with(&app, switch, CupertinoControlPart::SwitchTrack);
    assert!(
        app.world()
            .entity(track)
            .get::<CupertinoFocusHalo>()
            .is_some(),
        "re-enabling restores the track halo"
    );
    assert!(!a11y_disabled(&app, switch));
}

#[test]
fn checkbox_runtime_disabled_flip_mirrors_surface_and_a11y() {
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked().spawn(commands, parent, theme)
    });
    app.update();
    assert!(!a11y_disabled(&app, checkbox));

    app.world_mut()
        .get_mut::<CupertinoCheckboxState>(checkbox)
        .expect("checkbox state")
        .disabled = true;
    app.update();
    app.update();
    assert!(
        app.world()
            .entity(checkbox)
            .get::<InteractionDisabled>()
            .is_some()
    );
    // WP-4: disabled checkbox colours paint explicitly (no opacity dim).
    assert!(app.world().entity(checkbox).get::<UiOpacity>().is_none());
    assert!(app.world().entity(checkbox).get::<TabIndex>().is_none());
    assert!(a11y_disabled(&app, checkbox));

    app.world_mut()
        .get_mut::<CupertinoCheckboxState>(checkbox)
        .expect("checkbox state")
        .disabled = false;
    app.update();
    app.update();
    assert!(
        app.world()
            .entity(checkbox)
            .get::<InteractionDisabled>()
            .is_none()
    );
    assert!(app.world().entity(checkbox).get::<UiOpacity>().is_none());
    assert_eq!(
        app.world().entity(checkbox).get::<TabIndex>(),
        Some(&TabIndex(0))
    );
    assert!(!a11y_disabled(&app, checkbox));
}

#[test]
fn radio_runtime_disabled_flip_mirrors_member_surface() {
    let mut app = selection_test_app();
    let theme = theme(&app);
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn(Node::default()).id();
    let owner = commands
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            ..Node::default()
        })
        .id();
    commands.entity(owner).insert(ChildOf(parent));
    let radio = CupertinoRadio::new(7).spawn(&mut commands, owner, &theme);
    app.world_mut().flush();
    app.update();
    app.update();
    assert!(!a11y_disabled(&app, radio));

    app.world_mut()
        .get_mut::<CupertinoRadioState>(radio)
        .expect("radio state")
        .disabled = true;
    app.update();
    app.update();
    assert!(
        app.world()
            .entity(radio)
            .get::<InteractionDisabled>()
            .is_some()
    );
    // WP-4: disabled radio colours paint explicitly (no opacity dim).
    assert!(app.world().entity(radio).get::<UiOpacity>().is_none());
    assert!(app.world().entity(radio).get::<TabIndex>().is_none());
    assert!(a11y_disabled(&app, radio));

    app.world_mut()
        .get_mut::<CupertinoRadioState>(radio)
        .expect("radio state")
        .disabled = false;
    app.update();
    app.update();
    assert!(
        app.world()
            .entity(radio)
            .get::<InteractionDisabled>()
            .is_none()
    );
    assert!(app.world().entity(radio).get::<UiOpacity>().is_none());
    // CUP-15: with no selection, the sole (first enabled) member is
    // the group's tab stop, so re-enabling restores `TabIndex(0)`.
    assert_eq!(
        app.world().entity(radio).get::<TabIndex>(),
        Some(&TabIndex(0))
    );
    assert!(!a11y_disabled(&app, radio));
}

#[test]
fn slider_runtime_disabled_and_value_sync_to_a11y() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.42).spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    app.update();
    app.update();
    let node = app
        .world()
        .entity(inner)
        .get::<AccessibilityNode>()
        .expect("slider a11y node");
    assert_eq!(node.role(), Role::Slider);
    // Flutter `describeSemanticsConfiguration` (`slider.dart:608-622`):
    // numeric value, percent label, step 0.1 (continuous), actions.
    assert_eq!(node.numeric_value(), Some(f64::from(0.42f32)));
    assert_eq!(node.min_numeric_value(), Some(0.0));
    assert_eq!(node.max_numeric_value(), Some(1.0));
    assert_eq!(node.value(), Some("42%"));
    assert_eq!(node.numeric_value_step(), Some(f64::from(0.1f32)));
    assert!(node.supports_action(Action::Increment));
    assert!(node.supports_action(Action::Decrement));
    assert!(node.supports_action(Action::SetValue));
    assert!(!node.is_disabled());

    // Runtime value mutation reaches the a11y node.
    app.world_mut()
        .get_mut::<CupertinoSliderState>(slider)
        .expect("slider state")
        .set_value(0.5);
    app.update();
    app.update();
    let node = app
        .world()
        .entity(inner)
        .get::<AccessibilityNode>()
        .expect("slider a11y node");
    assert_eq!(node.numeric_value(), Some(0.5));
    assert_eq!(node.value(), Some("50%"));

    // Runtime disable gates interaction, tab stop, a11y flag and actions.
    app.world_mut()
        .get_mut::<CupertinoSliderState>(slider)
        .expect("slider state")
        .disabled = true;
    app.update();
    app.update();
    assert!(
        app.world()
            .entity(inner)
            .get::<InteractionDisabled>()
            .is_some()
    );
    assert!(app.world().entity(inner).get::<TabIndex>().is_none());
    let node = app
        .world()
        .entity(inner)
        .get::<AccessibilityNode>()
        .expect("slider a11y node");
    assert!(node.is_disabled());
    assert!(!node.supports_action(Action::Increment));

    app.world_mut()
        .get_mut::<CupertinoSliderState>(slider)
        .expect("slider state")
        .disabled = false;
    app.update();
    app.update();
    assert!(
        app.world()
            .entity(inner)
            .get::<InteractionDisabled>()
            .is_none()
    );
    assert_eq!(
        app.world().entity(inner).get::<TabIndex>(),
        Some(&TabIndex(0))
    );
    let node = app
        .world()
        .entity(inner)
        .get::<AccessibilityNode>()
        .expect("slider a11y node");
    assert!(!node.is_disabled());
    assert!(node.supports_action(Action::Increment));
}

#[test]
fn slider_semantics_actions_step_by_unit_and_divisions() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.4).spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    app.update();

    // Continuous: one increment is exactly the 0.1 adjustment unit.
    app.world_mut().trigger(SemanticsIncrement {
        entity: inner,
        value: None,
    });
    app.update();
    let value = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state")
        .value;
    assert!((value - 0.5).abs() < 1e-6, "increment by 0.1: {value}");

    app.world_mut().trigger(SemanticsSetValue {
        entity: inner,
        numeric_value: Some(0.9),
        text_value: None,
    });
    app.update();
    let value = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state")
        .value;
    assert!((value - 0.9).abs() < 1e-6, "set value: {value}");

    // Discrete: one increment is exactly one division (range/5 = 0.2).
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .divisions(5)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    app.update();
    app.world_mut().trigger(SemanticsIncrement {
        entity: inner,
        value: None,
    });
    app.update();
    let value = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state")
        .value;
    assert!((value - 0.2).abs() < 1e-6, "one division: {value}");
}

#[test]
fn slider_drag_emits_one_change_started_and_ended_pair() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    fake_slider_layout(&mut app, slider);
    let started = collect::<CupertinoSliderChangeStarted>(&mut app, slider);
    let ended = collect::<CupertinoSliderChangeEnded>(&mut app, slider);

    // Thumb press (centre 22 at value 0) starts the interaction.
    press(&mut app, inner, 22.0);
    assert_eq!(
        collected(&started),
        vec![CupertinoSliderChangeStarted {
            entity: slider,
            value: 0.0,
        }]
    );
    assert_eq!(collected(&ended), [] as [CupertinoSliderChangeEnded; 0]);

    release(&mut app, inner);
    assert_eq!(
        collected(&ended),
        vec![CupertinoSliderChangeEnded {
            entity: slider,
            value: 0.0,
        }]
    );
    assert_eq!(collected(&started).len(), 1, "exactly one start per drag");
}

#[test]
fn segmented_runtime_disabled_flips_root_and_segment_surfaces() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSegmentedControl::new([(0, "One"), (1, "Two")], Some(0))
            .spawn(commands, parent, theme)
    });
    app.update();
    assert!(
        app.world()
            .entity(control)
            .get::<InteractionDisabled>()
            .is_none()
    );

    app.world_mut()
        .get_mut::<CupertinoSegmentedControlState>(control)
        .expect("segmented state")
        .disabled = true;
    app.update();
    app.update();
    assert!(
        app.world()
            .entity(control)
            .get::<InteractionDisabled>()
            .is_some()
    );
    // WP-2: disabled segments paint the explicit disabled colours.
    assert!(app.world().entity(control).get::<UiOpacity>().is_none());

    app.world_mut()
        .get_mut::<CupertinoSegmentedControlState>(control)
        .expect("segmented state")
        .disabled = false;
    app.update();
    app.update();
    assert!(
        app.world()
            .entity(control)
            .get::<InteractionDisabled>()
            .is_none()
    );
    assert!(app.world().entity(control).get::<UiOpacity>().is_none());
}

#[test]
fn sliding_segmented_runtime_disabled_flips_root_surface_and_a11y() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "B")], Some(10))
            .width(176.0)
            .spawn(commands, parent, theme)
    });
    app.update();
    assert!(
        app.world()
            .entity(control)
            .get::<InteractionDisabled>()
            .is_none()
    );

    app.world_mut()
        .get_mut::<CupertinoSlidingSegmentedControlState>(control)
        .expect("sliding state")
        .disabled = true;
    app.update();
    app.update();
    assert!(
        app.world()
            .entity(control)
            .get::<InteractionDisabled>()
            .is_some()
    );
    // WP-2: disabled labels paint explicitly (no root opacity dim).
    assert!(app.world().entity(control).get::<UiOpacity>().is_none());

    app.world_mut()
        .get_mut::<CupertinoSlidingSegmentedControlState>(control)
        .expect("sliding state")
        .disabled = false;
    app.update();
    app.update();
    assert!(
        app.world()
            .entity(control)
            .get::<InteractionDisabled>()
            .is_none()
    );
    assert!(app.world().entity(control).get::<UiOpacity>().is_none());
}

#[test]
fn radio_toggleable_activation_clears_group_selection() {
    let mut app = selection_test_app();
    let theme = theme(&app);
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn(Node::default()).id();
    let owner = commands
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            ..Node::default()
        })
        .id();
    commands.entity(owner).insert(ChildOf(parent));
    let first = CupertinoRadio::new(10)
        .selected(true)
        .spawn(&mut commands, owner, &theme);
    let second = CupertinoRadio::new(20)
        .toggleable(true)
        .spawn(&mut commands, owner, &theme);
    app.world_mut().flush();
    app.update();
    app.update();

    activate(&mut app, second);
    assert!(
        app.world()
            .entity(second)
            .get::<CupertinoRadioState>()
            .expect("radio state")
            .selected
    );
    // Activating the selected toggleable radio clears the selection.
    activate(&mut app, second);
    assert!(
        !app.world()
            .entity(second)
            .get::<CupertinoRadioState>()
            .expect("radio state")
            .selected
    );
    assert!(
        !app.world()
            .entity(first)
            .get::<CupertinoRadioState>()
            .expect("radio state")
            .selected
    );
    assert_eq!(
        app.world()
            .entity(owner)
            .get::<CupertinoRadioGroupState>()
            .expect("group state")
            .selected_value,
        None
    );
}

#[test]
fn radio_paint_is_binary_with_fixed_dot_and_half_border() {
    let mut app = selection_test_app();
    let theme = theme(&app);
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn(Node::default()).id();
    let owner = commands
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            ..Node::default()
        })
        .id();
    commands.entity(owner).insert(ChildOf(parent));
    let selected = CupertinoRadio::new(1)
        .selected(true)
        .spawn(&mut commands, owner, &theme);
    let unselected = CupertinoRadio::new(2).spawn(&mut commands, owner, &theme);
    app.world_mut().flush();
    app.update();

    // Fixed dot: 5.95 dp (`2 * _kInnerRadius`), binary paint.
    assert_eq!(RADIO_DOT_DP, 5.95);
    let dot = child_with(&app, selected, CupertinoControlPart::RadioDot);
    assert_eq!(node(&app, dot).width, bevy::ui::Val::Px(RADIO_DOT_DP));
    // Unchecked ring border is the 0.5 dp approximation of the 0.3 stroke.
    let ring = child_with(&app, unselected, CupertinoControlPart::RadioRing);
    assert_eq!(node(&app, ring).border.left, bevy::ui::Val::Px(0.5));
}

#[test]
fn switch_focus_color_paints_track_ring_and_thumb_has_half_border() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false)
            .focus_color(CupertinoColors::SYSTEM_RED)
            .spawn(commands, parent, theme)
    });
    app.update();

    // Thumb carries the 0.5 dp `0x0A000000` outline.
    let thumb = child_with(&app, switch, CupertinoControlPart::SwitchThumb);
    assert_eq!(
        node(&app, thumb).border.left,
        bevy::ui::Val::Px(SWITCH_THUMB_BORDER_DP)
    );
    assert_eq!(SWITCH_THUMB_BORDER_DP, 0.5);

    // CUP-21: the explicit focus colour paints verbatim as the 3.5
    // track ring while keyboard-focused (Flutter strokes the track
    // inflated by 1.75, `switch.dart:1291-1298`), never as a root
    // border — the root node border stays 0.
    app.world_mut()
        .resource_mut::<bevy::input_focus::InputFocus>()
        .set(switch, bevy::input_focus::FocusCause::Navigated);
    app.world_mut()
        .resource_mut::<bevy::input_focus::InputFocusVisible>()
        .0 = true;
    app.update();
    let track = child_with(&app, switch, CupertinoControlPart::SwitchTrack);
    let outline = app
        .world()
        .entity(track)
        .get::<bevy::ui::Outline>()
        .expect("track focus outline");
    let theme = theme(&app);
    assert_eq!(outline.width, bevy::ui::Val::Px(3.5));
    assert_eq!(
        outline.color,
        theme.resolved_color(&CupertinoColors::SYSTEM_RED)
    );
    assert_eq!(node(&app, switch).border.top, bevy::ui::Val::Px(0.0));
}
