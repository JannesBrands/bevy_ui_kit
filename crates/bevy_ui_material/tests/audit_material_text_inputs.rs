//! Audit regression tests for batch 25 (Material text inputs, MD3-T01..T05).
//!
//! These tests encode the expectations documented for the text-input
//! widgets (`docs/src/material/md3textfield.md`, `md3textformfield.md`,
//! `md3search.md`) and Flutter's `InputDecorator`/`SearchBar` semantics.
//! The B25-01/B25-02/B25-05/B25-08 cases are shared-code handoffs: they
//! fail against the current `bevy_ui_material` implementation and are
//! kept red until the shared fixes land (see the fix report).
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::expect_used)]
#![allow(clippy::panic)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::{FlexDirection, Node, Val, Visibility};
use bevy::ui::{ComputedNode, UiGlobalTransform, widget::Text};
use bevy_ui_foundation::AutovalidateMode;

use bevy_ui_material::components::text_inputs::{
    Md3Search, Md3SearchPlaceholderText, Md3SearchQueryText, Md3TextField, Md3TextFieldFooterRow,
    Md3TextFieldPlaceholderText, Md3TextFieldState, Md3TextFieldSupportingText,
    Md3TextFieldValueText, Md3TextFieldVariant, Md3TextFormField,
};
use common::{current_theme, settle, spawn_ui, test_app, test_app_with_ui, tick};

/// Every descendant of `root` in depth-first order.
fn descendants(app: &App, root: Entity) -> Vec<Entity> {
    let world = app.world();
    let mut collected = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        let Some(list) = world.entity(entity).get::<Children>() else {
            continue;
        };
        for child in list.iter().copied() {
            collected.push(child);
            stack.push(child);
        }
    }
    collected
}

/// First descendant of `root` carrying marker `M`.
fn find_marked<M: Component>(app: &App, root: Entity) -> Option<Entity> {
    descendants(app, root)
        .into_iter()
        .find(|entity| app.world().entity(*entity).get::<M>().is_some())
}

/// Laid-out logical rect of `entity` under a real `UiPlugin` layout.
fn laid_out_rect(app: &App, entity: Entity) -> bevy::math::Rect {
    let entity_ref = app.world().entity(entity);
    let computed = entity_ref.get::<ComputedNode>().expect("computed node");
    let inverse = computed.inverse_scale_factor;
    let centre = entity_ref
        .get::<UiGlobalTransform>()
        .expect("global transform")
        .translation
        * inverse;
    bevy::math::Rect::from_center_size(centre, computed.size() * inverse)
}

fn require_username(value: &str) -> Option<String> {
    let valid = !value.is_empty()
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
    (!valid).then(|| "Use letters, numbers, or underscores".to_owned())
}

/// B25-05 (High): a validation or forced error must be *rendered* in the
/// field's error decoration, not only stored in `Md3TextFieldState`.
#[test]
fn b25_05_form_field_error_text_is_rendered() {
    let mut app = test_app();

    let always = spawn_ui(&mut app, |parent, theme| {
        Md3TextFormField::new("Username")
            .value("Ada Lovelace")
            .validator(require_username)
            .autovalidate(AutovalidateMode::Always)
            .spawn(parent, theme)
    });
    let forced = spawn_ui(&mut app, |parent, theme| {
        Md3TextFormField::new("Seat")
            .value("A1")
            .force_error_text("This seat is already taken")
            .spawn(parent, theme)
    });
    settle(&mut app);
    settle(&mut app);
    settle(&mut app);

    for (field, expected) in [
        (always, "Use letters, numbers, or underscores"),
        (forced, "This seat is already taken"),
    ] {
        let state = app
            .world()
            .entity(field)
            .get::<Md3TextFieldState>()
            .expect("field state");
        assert_eq!(
            state.error_text, expected,
            "precondition: the sync stored the error text in the state"
        );

        let supporting =
            find_marked::<Md3TextFieldSupportingText>(&app, field).unwrap_or_else(|| {
                panic!(
                    "expected a rendered Md3TextFieldSupportingText node containing {expected:?} \
                 (B25-05: the error decoration is never spawned for Md3TextFormField)"
                )
            });
        let text = app
            .world()
            .entity(supporting)
            .get::<Text>()
            .expect("supporting text node");
        assert_eq!(text.0, expected, "rendered error text must match the state");
        assert_ne!(
            app.world().entity(supporting).get::<Visibility>().copied(),
            Some(Visibility::Hidden),
            "rendered error text must not be hidden"
        );
    }
}

/// B25-01 (Low): supporting/error text and the counter belong *below* the
/// decorated container (Flutter `InputDecorator`), not inside its
/// filled/outlined shell.
#[test]
fn b25_01_supporting_text_sits_below_the_container_not_inside_it() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Price")
            .value("12.00")
            .supporting_text("Tax excluded")
            .spawn(parent, theme)
    });
    settle(&mut app);

    // Precondition: the field entity itself is the decorated shell.
    assert!(
        app.world()
            .entity(field)
            .get::<bevy::ui::BorderColor>()
            .is_some(),
        "precondition: the field entity carries the shell border"
    );

    let footer = find_marked::<Md3TextFieldFooterRow>(&app, field)
        .expect("footer row for a field with supporting text");
    let parent = app
        .world()
        .entity(footer)
        .get::<ChildOf>()
        .expect("footer parent")
        .parent();
    assert_ne!(
        parent, field,
        "B25-01: the footer row must not be a child of the bordered shell \
         (helper/error/counter text sits below the container in Flutter)"
    );
}

/// B25-02 (Medium): the placeholder of an empty, focused text field must
/// start at the same x as the value text, not at the right edge.
#[test]
fn b25_02_text_field_placeholder_starts_at_the_value_x() {
    let mut app = test_app_with_ui();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(320.0),
            height: Val::Px(240.0),
            flex_direction: FlexDirection::Column,
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let mut field = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        commands.entity(parent).with_children(|children| {
            field = Md3TextField::new("Email")
                .variant(Md3TextFieldVariant::Outlined)
                .placeholder("ada@example.com")
                .spawn(children, &theme);
        });
    }
    app.world_mut().flush();

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    tick(&mut app, Duration::from_millis(300));
    tick(&mut app, Duration::from_millis(300));
    app.update();
    app.update();

    let placeholder =
        find_marked::<Md3TextFieldPlaceholderText>(&app, field).expect("placeholder text node");
    let value = find_marked::<Md3TextFieldValueText>(&app, field).expect("value text node");
    let placeholder_rect = laid_out_rect(&app, placeholder);
    let value_rect = laid_out_rect(&app, value);
    assert!(
        placeholder_rect.min.x <= value_rect.min.x + 2.0,
        "B25-02: placeholder must start at the value x ({}), got {} \
         (value rect {value_rect:?}, placeholder rect {placeholder_rect:?})",
        value_rect.min.x,
        placeholder_rect.min.x,
    );
}

/// B25-08 (Medium): the placeholder of an empty search bar must start at
/// the same x as the query text, not at the right edge of the bar.
#[test]
fn b25_08_search_placeholder_starts_at_the_query_x() {
    let mut app = test_app_with_ui();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(360.0),
            height: Val::Px(240.0),
            flex_direction: FlexDirection::Column,
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let mut search = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        commands.entity(parent).with_children(|children| {
            search = Md3Search::new()
                .placeholder("Search components")
                .spawn(children, &theme);
        });
    }
    app.world_mut().flush();

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(search, FocusCause::Navigated);
    tick(&mut app, Duration::from_millis(300));
    app.update();
    app.update();

    let placeholder = find_marked::<Md3SearchPlaceholderText>(&app, search)
        .expect("search placeholder text node");
    let query = find_marked::<Md3SearchQueryText>(&app, search).expect("search query text node");
    let placeholder_rect = laid_out_rect(&app, placeholder);
    let query_rect = laid_out_rect(&app, query);
    assert!(
        placeholder_rect.min.x <= query_rect.min.x + 2.0,
        "B25-08: search placeholder must start at the query x ({}), got {} \
         (query rect {query_rect:?}, placeholder rect {placeholder_rect:?})",
        query_rect.min.x,
        placeholder_rect.min.x,
    );
}
