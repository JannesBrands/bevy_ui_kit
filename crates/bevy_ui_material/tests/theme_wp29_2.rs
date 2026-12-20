//! WP-29-2 / MAT-06: `WidgetStateProperty` resolver parity.
//!
//! Covers the composed constraint predicates (`and`/`or`/`not`/`any`),
//! the `scrolledUnder` interaction flag and marker consumption, the
//! `resolveWith` closure resolver, and arbitrary `Color` / `MouseCursor`
//! resolution including the backend window cursor write. Flutter
//! references: `widgets/widget_state.dart:49-131,168-225,231-233,
//! 375-386,821-858`.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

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
use common::{spawn_widget, test_app};

use bevy::picking::hover::PickingInteraction;
use bevy::window::{CursorIcon, SystemCursorIcon, Window};
use bevy_ui_foundation::{MouseCursor, WidgetState, WidgetStatesConstraint};

use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::Md3CommonButton;
use bevy_ui_material::core::interaction::{Md3InteractionState, Md3MouseCursor, Md3ScrolledUnder};
use bevy_ui_material::foundations::button_style::Md3ButtonStyle;
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::state_property::{Md3StateProperty, Md3StateResolver};

#[test]
fn scrolled_under_marker_feeds_flag_and_resolvers() {
    let mut app = test_app();
    let entity = app.world_mut().spawn(Md3InteractionState::new()).id();
    assert!(
        !app.world()
            .get::<Md3InteractionState>(entity)
            .expect("state")
            .scrolled_under
    );

    app.world_mut().entity_mut(entity).insert(Md3ScrolledUnder);
    app.update();
    let state = *app
        .world()
        .get::<Md3InteractionState>(entity)
        .expect("state");
    assert!(
        state.scrolled_under,
        "the marker mirrors into Md3InteractionState::scrolled_under"
    );
    assert!(
        state.widget_states().contains(WidgetState::ScrolledUnder),
        "the aggregated WidgetStates exposes the flag"
    );

    // Field-slot sugar resolves the `scrolled_under` slot
    // (`WidgetState.scrolledUnder`, widget_state.dart:201-205).
    let property = Md3StateProperty::constant(SemanticToken::Surface)
        .with_scrolled_under(SemanticToken::SurfaceContainerHigh);
    assert_eq!(
        property.resolve(state),
        Some(&SemanticToken::SurfaceContainerHigh)
    );

    // Composed constraint rules resolve over the same live flag.
    let resolver = Md3StateResolver::from_map([
        (
            WidgetState::ScrolledUnder & !WidgetState::Disabled,
            SemanticToken::SurfaceContainerHighest,
        ),
        (WidgetStatesConstraint::any(), SemanticToken::Surface),
    ]);
    assert_eq!(
        resolver.resolve(state),
        Some(SemanticToken::SurfaceContainerHighest)
    );

    // Removing the marker clears the flag again (surface returned to top).
    app.world_mut()
        .entity_mut(entity)
        .remove::<Md3ScrolledUnder>();
    app.update();
    let cleared = *app
        .world()
        .get::<Md3InteractionState>(entity)
        .expect("state");
    assert!(
        !cleared.scrolled_under,
        "removing the marker clears the interaction flag"
    );
    assert_eq!(
        property.resolve(cleared),
        Some(&SemanticToken::Surface),
        "the default slot takes over when no longer scrolled under"
    );

    // A marker-only entity gets the aggregated state created for it.
    let marker_only = app.world_mut().spawn(Md3ScrolledUnder).id();
    app.update();
    app.update();
    assert!(
        app.world()
            .get::<Md3InteractionState>(marker_only)
            .is_some_and(|state| state.scrolled_under),
        "marker-only surfaces still expose the scrolled-under flag"
    );
}

#[test]
fn md3_mouse_cursor_component_writes_window_cursor_per_state() {
    // Headless host (no `CursorIconPlugin`): the backend writes the
    // resolved cursor onto the window's `CursorIcon` (MAT-18).
    let mut app = test_app();
    let window = app.world_mut().spawn(Window::default()).id();
    let cursor_of = |app: &bevy::app::App| {
        app.world()
            .get::<CursorIcon>(window)
            .expect("window cursor")
            .clone()
    };
    app.update();

    // Field-slot cursor property: arbitrary `MouseCursor::System` values.
    let hovered_entity = app
        .world_mut()
        .spawn((
            PickingInteraction::Hovered,
            Md3InteractionState::new(),
            Md3MouseCursor::new(
                Md3StateProperty::constant(MouseCursor::click())
                    .with_hovered(MouseCursor::System(SystemCursorIcon::Grab))
                    .with_pressed(MouseCursor::System(SystemCursorIcon::Grabbing))
                    .with_disabled(MouseCursor::System(SystemCursorIcon::NotAllowed)),
            ),
        ))
        .id();
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::Grab),
        "hovered resolves the hovered cursor property slot"
    );

    app.world_mut()
        .entity_mut(hovered_entity)
        .insert(PickingInteraction::Pressed);
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::Grabbing),
        "pressed wins over hovered in the cursor property"
    );

    app.world_mut()
        .entity_mut(hovered_entity)
        .insert(PickingInteraction::None);
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::default()),
        "leaving the widget restores the default cursor"
    );

    // `resolveWith` closure resolver stored in the ECS component: the
    // closure reads the live hovered flag without allocation.
    let closure_entity = app
        .world_mut()
        .spawn((
            PickingInteraction::Hovered,
            Md3InteractionState::new(),
            Md3MouseCursor::new(Md3StateResolver::resolve_with(|state| {
                if state.disabled {
                    Some(MouseCursor::System(SystemCursorIcon::NotAllowed))
                } else if state.hovered {
                    Some(MouseCursor::System(SystemCursorIcon::Crosshair))
                } else {
                    None
                }
            })),
        ))
        .id();
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::Crosshair),
        "resolve_with closure cursor reaches the window"
    );

    // An explicit cursor property beats the marker-derived button cursor.
    let marker_entity = app
        .world_mut()
        .spawn((
            PickingInteraction::Hovered,
            Md3InteractionState::new(),
            bevy::ui_widgets::Button,
            Md3MouseCursor::new(Md3StateProperty::constant(MouseCursor::System(
                SystemCursorIcon::Help,
            ))),
        ))
        .id();
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::Help),
        "explicit Md3MouseCursor wins over the button marker pointer cursor"
    );

    app.world_mut()
        .entity_mut(closure_entity)
        .insert(PickingInteraction::None);
    app.world_mut()
        .entity_mut(marker_entity)
        .insert(PickingInteraction::None);
    app.update();
}

#[test]
fn button_style_mouse_cursor_publishes_component_and_drives_cursor() {
    let mut app = test_app();
    let window = app.world_mut().spawn(Window::default()).id();
    let theme = app.world().resource::<Md3Theme>().clone();
    let style = Md3ButtonStyle::empty().mouse_cursor(Md3StateProperty::constant(
        MouseCursor::System(SystemCursorIcon::Pointer),
    ));
    let button = spawn_widget(&mut app, |commands, parent, _| {
        Md3CommonButton::new("Edit")
            .style(style)
            .spawn(commands, parent, &theme)
    });
    assert!(
        app.world().get::<Md3MouseCursor>(button).is_some(),
        "ButtonStyle.mouseCursor is published as Md3MouseCursor on the root"
    );
    app.world_mut()
        .entity_mut(button)
        .insert(PickingInteraction::Hovered);
    app.update();
    assert_eq!(
        app.world()
            .get::<CursorIcon>(window)
            .expect("window cursor"),
        &CursorIcon::System(SystemCursorIcon::Pointer),
        "styled button cursor resolves through the backend sync"
    );
}

#[test]
fn arbitrary_color_state_resolution_matches_flutter_widget_state_color() {
    // `WidgetStateColor`: arbitrary `Color` literals resolve per state,
    // including the scrolled-under slot and a `resolveWith` callback.
    let red = bevy::color::Color::srgb(0.9, 0.1, 0.1);
    let blue = bevy::color::Color::srgb(0.1, 0.1, 0.9);
    let green = bevy::color::Color::srgb(0.1, 0.9, 0.1);
    let field = Md3StateProperty::constant(blue)
        .with_hovered(red)
        .with_scrolled_under(green);
    let hovered = Md3InteractionState {
        hovered: true,
        ..Md3InteractionState::new()
    };
    let scrolled = Md3InteractionState {
        scrolled_under: true,
        ..Md3InteractionState::new()
    };
    assert_eq!(field.resolve(hovered), Some(&red));
    assert_eq!(field.resolve(scrolled), Some(&green));

    let closure = Md3StateResolver::resolve_with(move |state| {
        if state.pressed && !state.disabled {
            Some(red)
        } else {
            None
        }
    });
    let pressed = Md3InteractionState {
        pressed: true,
        ..Md3InteractionState::new()
    };
    let disabled_pressed = Md3InteractionState {
        pressed: true,
        disabled: true,
        ..Md3InteractionState::new()
    };
    assert_eq!(closure.resolve(pressed), Some(red));
    assert_eq!(
        closure.resolve(disabled_pressed),
        None,
        "pressed & ~disabled predicate rejects disabled presses"
    );
}
