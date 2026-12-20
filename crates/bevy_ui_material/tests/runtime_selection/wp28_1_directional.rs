//! WP-28-1/F-39: geometric directional navigation reaches every
//! `TabIndex >= 0` family without an explicit per-widget marker —
//! checkbox, switch, radio, slider, text field, and search bar.
//!
//! Flutter traverses all focus nodes in `FocusNode.focusInDirection`
//! (`focus_manager.dart:1256`); the foundation feed now includes every
//! sequential focus stop, so one `ArrowRight` from a neighboring stop reaches
//! each family root through the generated map edge.

use super::common::{current_theme, press_key_chord, root, spawn_ui, test_app_with_keyboard};

use bevy::app::App;
use bevy::camera::visibility::InheritedVisibility;
use bevy::ecs::entity::Entity;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::directional_navigation::{DirectionalNavigationMap, NavNeighbor};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::{CompassOctant, Vec2};
use bevy::ui::{ComputedNode, ComputedUiTargetCamera, UiGlobalTransform};

use bevy_ui_material::components::selection::{Md3Checkbox, Md3RadioButton, Md3Slider, Md3Switch};
use bevy_ui_material::components::text_inputs::{Md3Search, Md3TextField};
use bevy_ui_material::foundations::theme::Md3Theme;

fn fake_geometry(app: &mut App, entity: Entity, center: Vec2, size: Vec2) {
    app.world_mut().entity_mut(entity).insert((
        ComputedUiTargetCamera::default(),
        ComputedNode {
            size,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_translation(center),
        InheritedVisibility::VISIBLE,
    ));
}

/// Spawns a plain `TabIndex(0)` origin left of `target`, seeds both
/// entities' headless geometry, asserts the fed map edge and one
/// `ArrowRight` reaches `target`.
#[allow(
    clippy::expect_used,
    reason = "test assertion on seeded headless geometry and fed navigation"
)]
fn assert_arrow_reaches(app: &mut App, target: Entity, label: &str) {
    fake_geometry(app, target, Vec2::new(200.0, 40.0), Vec2::new(48.0, 48.0));
    let origin = app
        .world_mut()
        .spawn((
            TabIndex(0),
            ComputedUiTargetCamera::default(),
            ComputedNode {
                size: Vec2::new(48.0, 48.0),
                ..ComputedNode::default()
            },
            UiGlobalTransform::from_translation(Vec2::new(40.0, 40.0)),
            InheritedVisibility::VISIBLE,
        ))
        .id();
    app.update();
    app.update();

    assert!(
        app.world()
            .get::<TabIndex>(target)
            .is_some_and(|index| index.0 >= 0),
        "{label}: family root carries a sequential TabIndex stop"
    );
    let map = app.world().resource::<DirectionalNavigationMap>();
    assert_eq!(
        map.get_neighbor(origin, CompassOctant::East),
        NavNeighbor::Set(target),
        "{label}: feed generates the East edge to the unmarked TabIndex stop"
    );

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(origin, FocusCause::Navigated);
    app.update();
    press_key_chord(app, KeyCode::ArrowRight, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(target),
        "{label}: one ArrowRight reaches the family stop"
    );
}

fn spawn_widget(
    app: &mut App,
    spawn: impl FnOnce(&mut bevy::ecs::system::Commands<'_, '_>, Entity, &Md3Theme) -> Entity,
) -> Entity {
    let parent = root(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    let entity = spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    entity
}

#[test]
fn arrow_navigation_reaches_checkbox_switch_radio_and_slider() {
    let mut app = test_app_with_keyboard();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Checkbox::new().spawn(commands, parent, theme)
    });
    assert_arrow_reaches(&mut app, checkbox, "checkbox");

    let mut app = test_app_with_keyboard();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Switch::new(false).spawn(commands, parent, theme)
    });
    assert_arrow_reaches(&mut app, switch, "switch");

    let mut app = test_app_with_keyboard();
    let radio = spawn_widget(&mut app, |commands, parent, theme| {
        Md3RadioButton::new(0)
            .selected(true)
            .spawn(commands, parent, theme)
    });
    assert_arrow_reaches(&mut app, radio, "radio");

    let mut app = test_app_with_keyboard();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Slider::new().spawn(commands, parent, theme)
    });
    assert_arrow_reaches(&mut app, slider, "slider");
}

#[test]
fn arrow_navigation_reaches_text_field_and_search_bar() {
    let mut app = test_app_with_keyboard();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").spawn(parent, theme)
    });
    assert_arrow_reaches(&mut app, field, "text field");

    let mut app = test_app_with_keyboard();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new().spawn(parent, theme)
    });
    assert_arrow_reaches(&mut app, search, "search bar");
}

#[test]
fn disabled_toggle_is_not_fed_as_a_directional_stop() {
    let mut app = test_app_with_keyboard();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let disabled_checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new()
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    assert!(
        app.world().get::<TabIndex>(disabled_checkbox).is_none(),
        "disabled checkbox has no TabIndex stop"
    );
    fake_geometry(
        &mut app,
        disabled_checkbox,
        Vec2::new(200.0, 40.0),
        Vec2::new(48.0, 48.0),
    );
    let origin = app
        .world_mut()
        .spawn((
            TabIndex(0),
            ComputedUiTargetCamera::default(),
            ComputedNode {
                size: Vec2::new(48.0, 48.0),
                ..ComputedNode::default()
            },
            UiGlobalTransform::from_translation(Vec2::new(40.0, 40.0)),
            InheritedVisibility::VISIBLE,
        ))
        .id();
    app.update();
    app.update();
    let map = app.world().resource::<DirectionalNavigationMap>();
    assert!(
        map.get_neighbor(origin, CompassOctant::East) != NavNeighbor::Set(disabled_checkbox),
        "a disabled toggle never becomes an arrow target"
    );
}
