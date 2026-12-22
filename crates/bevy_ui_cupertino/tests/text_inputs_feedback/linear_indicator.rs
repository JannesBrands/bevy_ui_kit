//! Linear activity indicator colour-binding tests, split from
//! `feedback` for the per-file LOC limit.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::ui::{BackgroundColor, Node};

use bevy_ui_cupertino::components::feedback::{
    CupertinoLinearActivityIndicator, CupertinoLinearActivityIndicatorBar,
    CupertinoLinearActivityIndicatorTrack,
};
use bevy_ui_cupertino::foundations::colors::{CupertinoBrightness, CupertinoColors};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use super::common::{single, spawn_widget, text_inputs_test_app};

#[test]
fn linear_activity_indicator_follows_a_brightness_switch() {
    let mut app = text_inputs_test_app();
    let _root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoLinearActivityIndicator::new(0.5).spawn(commands, parent, theme)
    });
    app.update();
    let bar = single::<CupertinoLinearActivityIndicatorBar>(&mut app);
    let track = single::<CupertinoLinearActivityIndicatorTrack>(&mut app);
    let light = app.world().resource::<CupertinoThemeData>().clone();
    assert_eq!(
        app.world().get::<BackgroundColor>(bar).unwrap().0,
        light.resolved_color(&CupertinoColors::ACTIVE_BLUE),
        "light bar colour at spawn"
    );

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .brightness = Some(CupertinoBrightness::Dark);
    app.update();
    app.update();

    let dark = app.world().resource::<CupertinoThemeData>().clone();
    assert_eq!(
        app.world().get::<BackgroundColor>(bar).unwrap().0,
        dark.resolved_color(&CupertinoColors::ACTIVE_BLUE),
        "the bar follows the dark brightness without a respawn or a state edit"
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(track).unwrap().0,
        dark.resolved_color(&CupertinoColors::SYSTEM_FILL),
        "the track follows the dark brightness too"
    );
}

#[test]
fn linear_activity_indicator_resolves_colours_through_a_theme_scope() {
    let mut app = text_inputs_test_app();
    let global = app.world().resource::<CupertinoThemeData>().clone();
    let mut dark = global.clone();
    dark.brightness = Some(CupertinoBrightness::Dark);
    let parent = app
        .world_mut()
        .spawn((
            Node::default(),
            bevy_ui_cupertino::foundations::colors::CupertinoThemeScope::new(dark.clone()),
        ))
        .id();
    {
        let mut commands = app.world_mut().commands();
        CupertinoLinearActivityIndicator::new(0.5).spawn(&mut commands, parent, &global);
    }
    app.world_mut().flush();
    app.update();
    app.update();
    let bar = single::<CupertinoLinearActivityIndicatorBar>(&mut app);
    let track = single::<CupertinoLinearActivityIndicatorTrack>(&mut app);
    assert_eq!(
        app.world().get::<BackgroundColor>(bar).unwrap().0,
        dark.resolved_color(&CupertinoColors::ACTIVE_BLUE),
        "the scoped dark snapshot wins over the light global theme"
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(track).unwrap().0,
        dark.resolved_color(&CupertinoColors::SYSTEM_FILL),
        "the scoped track colour follows the snapshot too"
    );
}
