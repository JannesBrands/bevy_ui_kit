//! WP-7 follow-up (found-scroll-sliver): the Cupertino widgets that own
//! arrow keys carry the foundation `KeyboardScrollExempt` marker on
//! their root, so the foundation keyboard-scroll system never scrolls
//! an enclosing `ScrollView` while focus sits inside them.
//!
//! The positive control (focus on the scroll root itself) proves the
//! system is live in the same harness: `ArrowDown` steps `50 px`
//! (`scrollable_helpers`), the WP-7 line step.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use std::time::Duration;

use bevy::MinimalPlugins;
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::With;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::InputFocus;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::time::{Time, TimeUpdateStrategy, Virtual};

use bevy_ui_cupertino::foundation::{
    IntoUiElement, KeyboardScrollExempt, ScrollContentWrapper, ScrollView, ScrollViewState,
    UiFoundationPlugin,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;
use bevy_ui_cupertino::{
    CupertinoFeedbackPlugin, CupertinoFoundationsPlugin, CupertinoSearchTextField,
    CupertinoSegmentedControl, CupertinoSelectionPlugin, CupertinoSlider,
    CupertinoSlidingSegmentedControl, CupertinoTextField, CupertinoTextInputsPlugin,
};

fn scroll_exempt_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoTextInputsPlugin);
    app.add_plugins(CupertinoSelectionPlugin);
    app.add_plugins(CupertinoFeedbackPlugin);
    if !app.is_plugin_added::<UiFoundationPlugin>() {
        app.add_plugins(UiFoundationPlugin);
    }
    app.init_resource::<ButtonInput<KeyCode>>();
    app.init_resource::<InputFocus>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.update();
    app
}

fn tick(app: &mut App, step: Duration) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
    app.update();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
}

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
    let mut app = scroll_exempt_app();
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

/// First direct child carrying `TabIndex` (the roving segment tab stop;
/// the sliding control's thumb paints before its segments).
fn tab_stop_child(app: &App, control: Entity) -> Entity {
    app.world()
        .get::<Children>(control)
        .expect("segment children")
        .iter()
        .find(|child| app.world().entity(**child).contains::<TabIndex>())
        .copied()
        .expect("segment tab stop")
}

fn theme(app: &App) -> CupertinoThemeData {
    app.world().resource::<CupertinoThemeData>().clone()
}

fn focus(app: &mut App, entity: Entity) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, bevy::input_focus::FocusCause::Navigated);
}

/// One `ButtonInput` arrow frame (the foundation keyboard system's
/// input), then settle the `100 ms` programmatic animation.
fn press_arrow_down(app: &mut App) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ArrowDown);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear_just_pressed(KeyCode::ArrowDown);
    tick(app, Duration::from_millis(60));
    tick(app, Duration::from_millis(60));
}

fn assert_exempt_no_scroll(app: &mut App, root: Entity, exempt_root: Entity, focused: Entity) {
    assert!(
        app.world()
            .entity(exempt_root)
            .contains::<KeyboardScrollExempt>(),
        "widget root carries the exempt marker"
    );
    focus(app, focused);
    press_arrow_down(app);
    assert_eq!(
        offset_y(app, root),
        0.0,
        "focused exempt subtree never keyboard-scrolls the enclosing view"
    );
}

#[test]
fn cupertino_text_field_focus_does_not_keyboard_scroll() {
    let (mut app, root, wrapper) = scroll_app();
    let field = {
        let theme = theme(&app);
        let mut commands = app.world_mut().commands();
        CupertinoTextField::new().spawn(&mut commands, wrapper, &theme)
    };
    app.world_mut().flush();
    assert_exempt_no_scroll(&mut app, root, field, field);
}

#[test]
fn cupertino_search_field_focus_does_not_keyboard_scroll() {
    let (mut app, root, wrapper) = scroll_app();
    let field = {
        let theme = theme(&app);
        let mut commands = app.world_mut().commands();
        CupertinoSearchTextField::new().spawn(&mut commands, wrapper, &theme)
    };
    app.world_mut().flush();
    assert_exempt_no_scroll(&mut app, root, field, field);
}

#[test]
fn cupertino_slider_inner_focus_does_not_keyboard_scroll() {
    let (mut app, root, wrapper) = scroll_app();
    let (slider_root, inner) = {
        let theme = theme(&app);
        let mut commands = app.world_mut().commands();
        let slider_root = CupertinoSlider::new(0.5).spawn(&mut commands, wrapper, &theme);
        app.world_mut().flush();
        let inner = app
            .world()
            .get::<Children>(slider_root)
            .expect("slider inner child")
            .iter()
            .copied()
            .next()
            .expect("slider inner entity");
        (slider_root, inner)
    };
    // Focus sits on the inner track entity; the exempt marker lives on
    // the slider root ancestor the keyboard walk passes through.
    assert_exempt_no_scroll(&mut app, root, slider_root, inner);
}

#[test]
fn cupertino_segmented_focus_does_not_keyboard_scroll() {
    let (mut app, root, wrapper) = scroll_app();
    let (control, segment) = {
        let theme = theme(&app);
        let mut commands = app.world_mut().commands();
        let control = CupertinoSegmentedControl::new([(1, "One"), (2, "Two")], Some(1)).spawn(
            &mut commands,
            wrapper,
            &theme,
        );
        app.world_mut().flush();
        let segment = tab_stop_child(&app, control);
        (control, segment)
    };
    assert_exempt_no_scroll(&mut app, root, control, segment);
}

#[test]
fn cupertino_sliding_segmented_focus_does_not_keyboard_scroll() {
    let (mut app, root, wrapper) = scroll_app();
    let (control, segment) = {
        let theme = theme(&app);
        let mut commands = app.world_mut().commands();
        let control = CupertinoSlidingSegmentedControl::new([(1, "One"), (2, "Two")], Some(1))
            .spawn(&mut commands, wrapper, &theme);
        app.world_mut().flush();
        let segment = tab_stop_child(&app, control);
        (control, segment)
    };
    assert_exempt_no_scroll(&mut app, root, control, segment);
}

#[test]
fn scroll_root_focus_still_keyboard_scrolls_fifty_px() {
    // Positive control: without an exempt subtree the same harness
    // scrolls (WP-7 line step is `50 px`, `scrollable_helpers.dart`).
    let (mut app, root, _wrapper) = scroll_app();
    focus(&mut app, root);
    press_arrow_down(&mut app);
    let offset = offset_y(&app, root);
    assert!(
        (offset - 50.0).abs() < 1e-3,
        "ArrowDown +50px, got {offset}"
    );
}
