use super::common::{children_of, current_theme, root, settle, test_app};

use bevy::ecs::entity::Entity;

use bevy_ui_material::components::selection::{Md3Slider, Md3SliderState};

/// Ports `slider_test.dart` -> 'Slider take on discrete values'.
#[test]
fn slider_snaps_to_divisions() {
    let mut state = Md3SliderState::new();
    state.set_bounds(0.0, 100.0);
    state.steps = Some(10);
    assert!((state.set_value(43.0) - 40.0).abs() < 1e-3);
    assert!((state.set_value(96.0) - 100.0).abs() < 1e-3);
    assert_eq!(state.steps, Some(10));
    assert_eq!(state.stops().len(), 11);
}

/// Ports `slider_test.dart` -> 'The initial value should respect the discrete
/// value'.
#[test]
fn slider_initial_value_is_not_snapped() {
    let slider = Md3Slider::new().steps(Some(4)).value(0.2);
    assert!((slider.state().value - 0.2).abs() < 1e-3);
}

/// Ports `range_slider_test.dart` ->
/// 'Range Slider thumbs can be dragged to the min and max (continuous LTR)'.
#[test]
fn range_slider_keeps_handle_order() {
    let mut state = Md3SliderState::range();
    state.set_bounds(0.0, 100.0);
    assert!((state.set_value(20.0) - 20.0).abs() < 1e-3);
    assert!((state.set_range_end(80.0) - 80.0).abs() < 1e-3);
    // MAT-03: the 2023 separation (8 dp over the 192 dp default track,
    // 100 * 8/192 = 4.1667) clamps symmetrically — the lower handle
    // stops at `end - separation`, not at the upper handle itself.
    assert!((state.set_value(95.0) - 75.8333).abs() < 1e-3);
    assert!((state.set_range_end(90.0) - 90.0).abs() < 1e-3);
    // And the upper handle clamps at `value + separation`
    // (75.8333 + 4.1667 = 80).
    assert!((state.set_range_end(50.0) - 80.0).abs() < 1e-3);

    let event = state.changed_event(Entity::PLACEHOLDER, true);
    let range_end = event.range_end.expect("range end");
    assert!((range_end - 80.0).abs() < 1e-3);
}

/// Ports `range_slider_test.dart` -> 'Range Slider Semantics - ltr'.
#[test]
fn range_slider_renders_two_handles() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 10.0)
            .value(2.0)
            .range_end(8.0)
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    // Flutter: inactive track + active track + lower handle + upper handle.
    // The Rust slider additionally spawns an overlay halo paint node under
    // the primary thumb (Flutter paints the overlay inside the thumb) and
    // an invisible 48 dp measure thumb for the native inset mapping, so
    // both are excluded from the structural count.
    let structural = children_of(&app, entity)
        .into_iter()
        .filter(|child| {
            let world = app.world();
            let is_overlay = world
                .get::<bevy_ui_material::components::selection::sliders_menus::Md3SliderOverlay>(
                    *child,
                )
                .is_some();
            let is_measure = world.get::<bevy::ui_widgets::SliderThumb>(*child).is_some()
                && world
                    .get::<bevy::prelude::Node>(*child)
                    .is_some_and(|node| node.width == bevy::prelude::Val::Px(48.0));
            !is_overlay && !is_measure
        })
        .count();
    assert_eq!(structural, 4);
}
