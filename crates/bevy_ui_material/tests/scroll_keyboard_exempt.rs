//! WP-7 follow-up (found-scroll-sliver): the design-system widgets that
//! own arrow keys carry the foundation `KeyboardScrollExempt` marker on
//! their root, so the foundation keyboard-scroll system never scrolls an
//! enclosing `ScrollView` while focus sits inside them. The positive
//! control (focus on the scroll root itself) proves the system is live
//! in the same harness: `ArrowDown` steps `50 px` (`scrollable_helpers`).

#![allow(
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
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::math::Vec2;

use bevy_ui_material::foundation::{
    IntoUiElement, KeyboardScrollExempt, ScrollContentWrapper, ScrollView, ScrollViewState,
};
use bevy_ui_material::{Md3Search, Md3Slider, Md3TextField};

use common::{current_theme, slider_state, test_app_with_keyboard, tick};

fn offset_y(app: &App, root: Entity) -> f32 {
    app.world()
        .entity(root)
        .get::<ScrollViewState>()
        .expect("scroll root state")
        .offset
        .y
}

/// App with a `300x200` scroll root (content `300x1000`) plus its
/// content wrapper, ready to parent a widget under the wrapper.
fn scroll_app() -> (App, Entity, Entity) {
    let mut app = test_app_with_keyboard();
    let root = {
        let mut commands = app.world_mut().commands();
        let root = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        root
    };
    let wrapper = {
        let mut wrappers = app
            .world_mut()
            .query_filtered::<(Entity, &ChildOf), With<ScrollContentWrapper>>();
        wrappers
            .iter(app.world())
            .find_map(|(entity, child_of)| (child_of.parent() == root).then_some(entity))
            .expect("content wrapper")
    };
    (app, root, wrapper)
}

fn focus(app: &mut App, entity: Entity) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
}

/// One `ButtonInput` arrow frame (the foundation keyboard system's
/// input), then settle the `100 ms` programmatic animation.
fn press_arrow_down(app: &mut App) {
    common::press_key(app, KeyCode::ArrowDown);
    tick(app, Duration::from_millis(60));
    tick(app, Duration::from_millis(60));
}

fn assert_exempt_no_scroll(app: &mut App, root: Entity, widget: Entity) {
    assert!(
        app.world()
            .entity(widget)
            .contains::<KeyboardScrollExempt>(),
        "widget root carries the exempt marker"
    );
    focus(app, widget);
    press_arrow_down(app);
    assert_eq!(
        offset_y(app, root),
        0.0,
        "focused exempt subtree never keyboard-scrolls the enclosing view"
    );
}

#[test]
fn md3_text_field_focus_does_not_keyboard_scroll() {
    let (mut app, root, wrapper) = scroll_app();
    let theme = current_theme(&app);
    let mut field = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        commands.entity(wrapper).with_children(|parent| {
            field = Md3TextField::new("Name").spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    assert_exempt_no_scroll(&mut app, root, field);
}

#[test]
fn md3_search_focus_does_not_keyboard_scroll() {
    let (mut app, root, wrapper) = scroll_app();
    let theme = current_theme(&app);
    let mut search = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        commands.entity(wrapper).with_children(|parent| {
            search = Md3Search::new().spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    assert_exempt_no_scroll(&mut app, root, search);
}

#[test]
fn md3_slider_focus_does_not_keyboard_scroll_but_keeps_arrows() {
    let (mut app, root, wrapper) = scroll_app();
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(40.0)
            .spawn(&mut commands, wrapper, &theme)
    };
    app.world_mut().flush();
    assert_exempt_no_scroll(&mut app, root, slider);

    // The arrows still belong to the slider: its focused-input observer
    // steps `5 %` of the range (`40 -> 45`), independent of the
    // `ButtonInput` path the foundation system reads.
    app.world_mut().trigger(FocusedInput::new(
        slider,
        common::keyboard_input(KeyCode::ArrowRight, Key::ArrowRight),
        Entity::PLACEHOLDER,
    ));
    app.update();
    assert_eq!(
        slider_state(&app, slider).value,
        45.0,
        "ArrowRight still steps the focused slider"
    );
    assert_eq!(offset_y(&app, root), 0.0, "and never scrolled the view");
}

#[test]
fn scroll_root_focus_still_keyboard_scrolls_fifty_px() {
    // Positive control: without an exempt subtree the same harness
    // scrolls (WP-7 line step is `50 px`, `scrollable_helpers.dart`).
    let (mut app, root, _wrapper) = scroll_app();
    focus(&mut app, root);
    press_arrow_down(&mut app);
    common::assert_close(offset_y(&app, root), 50.0, 1e-3, "ArrowDown +50px");
}
