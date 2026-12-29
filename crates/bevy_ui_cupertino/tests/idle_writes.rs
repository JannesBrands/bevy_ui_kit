//! Regression tests for issue #203: idle controls, text fields, and pages
//! must not mark components as changed if nothing changes.

#![allow(clippy::expect_used)]

#[allow(dead_code, clippy::redundant_pub_crate)]
#[path = "common/mod.rs"]
mod common;
use common::{
    actions_test_app, entities, navigation_test_app, pickers_test_app, selection_test_app,
    spawn_widget, text_inputs_test_app,
};

use bevy::app::{App, Last};
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::prelude::{BackgroundColor, Node, TextColor};
use bevy::ui::{ScrollPosition, UiTransform};
use bevy_ui_cupertino::components::navigation::{
    CupertinoPageTransition, CupertinoPageTransitionMode,
};
use bevy_ui_cupertino::components::pickers::{
    CupertinoDatePicker, CupertinoDatePickerMode, CupertinoDateTime,
};
use bevy_ui_cupertino::components::text_inputs::CupertinoOverlayVisibilityMode;
use bevy_ui_cupertino::foundation::UiOpacity;
use bevy_ui_cupertino::{
    CupertinoActivityIndicator, CupertinoButton, CupertinoCheckbox, CupertinoRadio,
    CupertinoSegmentedControl, CupertinoSlider, CupertinoSlidingSegmentedControl, CupertinoSwitch,
    CupertinoTextField, CupertinoTextFieldState,
};
use bevy_ui_foundation::SemanticsProperties;

/// Number of components the last frame marked as changed.
#[derive(Resource, Default)]
struct Marked(usize);

/// Counts every changed `T` of one frame.
fn count<T: Component>(changed: Query<(), Changed<T>>, mut marked: ResMut<Marked>) {
    marked.0 += changed.iter().count();
}

/// Lets the app settle and asserts that an idle frame marks no `T`.
fn assert_idle<T: Component>(mut app: App, name: &str) {
    app.init_resource::<Marked>().add_systems(Last, count::<T>);
    for _ in 0..6 {
        app.update();
    }
    assert!(!entities::<T>(&mut app).is_empty(), "{name}: no component");
    app.world_mut().resource_mut::<Marked>().0 = 0;
    app.update();
    assert_eq!(app.world().resource::<Marked>().0, 0, "{name}");
}

#[test]
fn idle_controls_do_not_mark_their_semantics() {
    for name in [
        "switch",
        "checkbox",
        "radio",
        "segmented",
        "sliding segmented",
        "slider",
    ] {
        let mut app = selection_test_app();
        spawn_widget(&mut app, |commands, parent, theme| match name {
            "switch" => CupertinoSwitch::new(true).spawn(commands, parent, theme),
            "checkbox" => CupertinoCheckbox::checked().spawn(commands, parent, theme),
            "radio" => CupertinoRadio::new(1).spawn(commands, parent, theme),
            "segmented" => CupertinoSegmentedControl::new([(1, "A"), (2, "B")], Some(1))
                .spawn(commands, parent, theme),
            "sliding segmented" => {
                CupertinoSlidingSegmentedControl::new([(1, "A"), (2, "B")], Some(1))
                    .spawn(commands, parent, theme)
            }
            _ => CupertinoSlider::new(0.5).spawn(commands, parent, theme),
        });
        assert_idle::<SemanticsProperties>(app, name);
    }
}

/// Builds an app with an unfocused text field, so its caret is hidden by a
/// zero opacity.
fn text_field_app() -> App {
    let mut app = text_inputs_test_app();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .placeholder("Name")
            .spawn(commands, parent, theme)
    });
    app
}

#[test]
fn idle_date_pickers_do_not_mark_their_semantics() {
    let mut app = pickers_test_app();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoDatePicker::new(
            CupertinoDatePickerMode::Date,
            CupertinoDateTime::new(2024, 1, 15, 0, 0, 0),
        )
        .spawn(commands, parent, theme)
    });
    assert_idle::<SemanticsProperties>(app, "date picker");
}

#[test]
fn a_blinking_caret_does_not_mark_the_semantics_of_the_clear_button() {
    let mut app = text_inputs_test_app();
    let field = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("Name")
            .clear_button_mode(CupertinoOverlayVisibilityMode::Always)
            .spawn(commands, parent, theme)
    });
    app.init_resource::<Marked>()
        .add_systems(Last, count::<SemanticsProperties>);
    for _ in 0..6 {
        app.update();
    }
    app.world_mut().resource_mut::<Marked>().0 = 0;
    // The caret changes the state of the field on every frame.
    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(field)
        .expect("field state")
        .set_changed();
    app.update();
    assert_eq!(app.world().resource::<Marked>().0, 0);
}

#[test]
fn idle_text_fields_do_not_mark_colours_or_the_scroll_position() {
    assert_idle::<BackgroundColor>(text_field_app(), "background");
    assert_idle::<TextColor>(text_field_app(), "text colour");
    assert_idle::<ScrollPosition>(text_field_app(), "scroll position");
}

#[test]
fn settled_pages_do_not_mark_their_transform() {
    let mut app = navigation_test_app();
    let below = app
        .world_mut()
        .spawn((
            Node::default(),
            UiTransform::default(),
            CupertinoPageTransition::settled(None, CupertinoPageTransitionMode::Slide),
        ))
        .id();
    let transition =
        CupertinoPageTransition::settled(Some(below), CupertinoPageTransitionMode::Slide);
    app.world_mut()
        .spawn((Node::default(), UiTransform::default(), transition));
    assert_idle::<UiTransform>(app, "pages");
}

/// A settled tinted button (scaffold-solved fill, clamped label)
/// and a settled activity indicator (scaffold-solved ticks) must
/// not mark their painted components on idle frames: the solves
/// run at spawn/theme-change/fade-advance only.
#[test]
fn idle_tinted_button_and_activity_ticks_mark_nothing() {
    fn tinted_button_app() -> App {
        let mut app = actions_test_app();
        spawn_widget(&mut app, |commands, parent, theme| {
            CupertinoButton::tinted("Save").spawn(commands, parent, theme)
        });
        app
    }
    assert_idle::<BackgroundColor>(tinted_button_app(), "tinted button background");
    assert_idle::<UiOpacity>(tinted_button_app(), "tinted button opacity");
    assert_idle::<Node>(tinted_button_app(), "tinted button node");

    let mut app = text_inputs_test_app();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoActivityIndicator::new().spawn(commands, parent, theme)
    });
    assert_idle::<BackgroundColor>(app, "activity tick backgrounds");
}
