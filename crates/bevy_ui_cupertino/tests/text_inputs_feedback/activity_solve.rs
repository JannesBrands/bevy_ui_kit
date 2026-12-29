//! Activity-indicator scaffold-solve tests, split from
//! `text_inputs_feedback::feedback`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::ui::BackgroundColor;

use bevy_ui_cupertino::components::feedback::{
    CupertinoActivityIndicator, CupertinoActivityIndicatorState, CupertinoActivityTick,
};
use bevy_ui_cupertino::foundations::CupertinoBrightness;
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use super::EPS;
use super::common::{component_of, spawn_widget, text_inputs_test_app};
use super::feedback::solved_default_tick_alpha;

/// Collects `(index, colour)` for every tick of one activity indicator.
fn tick_colors(app: &mut bevy::app::App, owner: Entity) -> Vec<(usize, bevy::color::Color)> {
    let mut query = app
        .world_mut()
        .query::<(&CupertinoActivityTick, &BackgroundColor)>();
    let world = app.world();
    let mut ticks: Vec<(usize, bevy::color::Color)> = query
        .iter(world)
        .filter(|(tick, _)| tick.owner == owner)
        .map(|(tick, background)| (tick.index, background.0))
        .collect();
    ticks.sort_by_key(|(index, _)| *index);
    ticks
}

/// Default ticks re-solve against the scaffold in every appearance;
/// an explicit host colour stays verbatim at its nominal alpha.
#[test]
fn activity_indicator_ticks_solve_per_brightness_and_keep_explicit_colour_verbatim() {
    let mut app = text_inputs_test_app();
    let explicit = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoActivityIndicator::new()
            .color(CupertinoColors::SYSTEM_RED)
            .spawn(commands, parent, theme)
    });
    app.update();
    let explicit_state = component_of::<CupertinoActivityIndicatorState>(&app, explicit);
    for (index, color) in tick_colors(&mut app, explicit) {
        assert!(
            (color.alpha() - explicit_state.tick_alpha(index)).abs() < EPS,
            "explicit tick {index} alpha {} != nominal {}",
            color.alpha(),
            explicit_state.tick_alpha(index)
        );
    }

    let indicator = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoActivityIndicator::new().spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .brightness = Some(CupertinoBrightness::Dark);
    app.update();
    let dark_theme = app.world().resource::<CupertinoThemeData>().clone();
    let dark_state = component_of::<CupertinoActivityIndicatorState>(&app, indicator);
    for (index, color) in tick_colors(&mut app, indicator) {
        let expected = solved_default_tick_alpha(&dark_theme, dark_state.tick_alpha(index));
        assert!(
            (color.alpha() - expected).abs() < 0.002,
            "dark tick {index}: alpha {} != solved {expected}",
            color.alpha()
        );
    }
}
