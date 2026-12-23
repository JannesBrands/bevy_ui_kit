//! Regression tests for GitHub issue #65: embedded samples ignored the
//! `theme=dark|light` URL parameter (and the native `--theme` flag).
//!
//! The runtime must pin the requested appearance onto `Md3Theme` /
//! `CupertinoThemeData` before the first frame, so the theme snapshot in
//! `SampleContext` is already right, and nothing afterwards — the
//! platform-brightness syncs fed by window theme changes or the media
//! query — may overwrite the pin. Unknown values keep the default.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    clippy::too_many_lines
)]

#[cfg(any(feature = "runtime-material", feature = "runtime-cupertino"))]
use std::time::Duration;

use bevy::app::App;
#[cfg(feature = "runtime-material")]
use bevy::ecs::message::Messages;
use bevy::prelude::*;
#[cfg(any(feature = "runtime-material", feature = "runtime-cupertino"))]
use bevy::time::TimeUpdateStrategy;
#[cfg(any(feature = "runtime-material", feature = "runtime-cupertino"))]
use bevy::window::{PrimaryWindow, WindowTheme, WindowThemeChanged};

use widget_samples::runtime::{apply_sample_theme, parse_cli_args, parse_query};

fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn query_theme_is_parsed_and_lowercased() {
    let env = parse_query("?sample=material-md3button&theme=Dark");
    assert_eq!(env.sample.as_deref(), Some("material-md3button"));
    assert_eq!(env.theme.as_deref(), Some("dark"));
}

#[test]
fn cli_parses_equals_and_space_forms_in_any_order() {
    let env = parse_cli_args(&args(&["--theme=dark", "--sample=material-md3button"]));
    assert_eq!(env.sample.as_deref(), Some("material-md3button"));
    assert_eq!(env.theme.as_deref(), Some("dark"));

    let env = parse_cli_args(&args(&["--sample", "cupertino-button", "--theme", "light"]));
    assert_eq!(env.sample.as_deref(), Some("cupertino-button"));
    assert_eq!(env.theme.as_deref(), Some("light"));

    let env = parse_cli_args(&args(&["--theme", "DARK"]));
    assert_eq!(env.theme.as_deref(), Some("dark"));
    assert_eq!(env.sample, None);
}

#[test]
fn cli_missing_or_empty_values_keep_the_default() {
    for values in [
        &[][..],
        &["--theme"][..],
        &["--theme="][..],
        &["--sample="][..],
        &["--verbose"][..],
    ] {
        let env = parse_cli_args(&args(values));
        assert_eq!(env.sample, None, "args {values:?} must stay default");
        assert_eq!(env.theme, None, "args {values:?} must stay default");
        assert!(!env.reduced_motion, "args {values:?} must stay default");
    }
}

#[test]
fn apply_without_theme_resources_is_a_noop() {
    // Foundation-only hosts (and bare test apps) have no design-system
    // theme resources; applying must neither panic nor invent one.
    let mut app = App::new();
    apply_sample_theme(app.world_mut(), Some("dark"));
    apply_sample_theme(app.world_mut(), Some("light"));
    apply_sample_theme(app.world_mut(), None);
    app.update();
}

#[cfg(feature = "runtime-material")]
fn material_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
    app.add_plugins(AssetPlugin::default());
    app.add_plugins(bevy::input::InputPlugin);
    app.add_plugins(PickingPlugin);
    app.add_plugins(InteractionPlugin);
    app.add_plugins(bevy::text::TextPlugin);
    app.add_plugins(bevy::ui::UiPlugin);
    app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
    app.add_plugins(bevy_ui_material::Md3Plugin);
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.init_asset::<Mesh>();
    app.init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app
}

#[cfg(feature = "runtime-material")]
fn pin_window_and_media(app: &mut App, is_dark: bool) {
    use bevy_ui_foundation::{MediaQueryData, PlatformBrightness};

    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    if app
        .world()
        .get_resource::<Messages<WindowThemeChanged>>()
        .is_none()
    {
        app.add_message::<WindowThemeChanged>();
    }
    app.world_mut().write_message(WindowThemeChanged {
        window,
        theme: if is_dark {
            WindowTheme::Dark
        } else {
            WindowTheme::Light
        },
    });
    app.world_mut()
        .resource_mut::<MediaQueryData>()
        .platform_brightness = if is_dark {
        PlatformBrightness::Dark
    } else {
        PlatformBrightness::Light
    };
}

#[cfg(feature = "runtime-material")]
#[test]
fn material_theme_pin_survives_updates_and_window_changes() {
    use bevy_ui_material::{Md3Theme, ResolvedTheme, ThemeMode};

    for (requested, expected_mode, expected_resolved, opposite_is_dark) in [
        ("dark", ThemeMode::Dark, ResolvedTheme::Dark, false),
        ("light", ThemeMode::Light, ResolvedTheme::Light, true),
    ] {
        let mut app = material_app();
        apply_sample_theme(app.world_mut(), Some(requested));

        let theme = app.world().resource::<Md3Theme>();
        assert_eq!(theme.mode, expected_mode, "{requested} must pin the mode");
        assert_eq!(theme.resolved(), expected_resolved);
        assert_eq!(theme.is_dark(), expected_resolved.is_dark());

        // The opposite platform appearance arrives the way a real
        // host delivers it: a window theme change plus the media
        // query flip the material projection sync mirrors into
        // `system_is_dark`. An explicit mode must not follow it.
        pin_window_and_media(&mut app, opposite_is_dark);
        app.update();
        app.update();
        app.update();

        let theme = app.world().resource::<Md3Theme>();
        assert_eq!(theme.mode, expected_mode, "{requested} pin must survive");
        assert_eq!(theme.resolved(), expected_resolved);
        assert_eq!(theme.is_dark(), expected_resolved.is_dark());
    }
}

#[cfg(feature = "runtime-material")]
#[test]
fn material_unknown_theme_keeps_the_default() {
    use bevy_ui_material::{Md3Theme, ThemeMode};

    for requested in [None, Some("sepia"), Some("system"), Some("")] {
        let mut app = material_app();
        apply_sample_theme(app.world_mut(), requested);
        app.update();
        assert_eq!(
            app.world().resource::<Md3Theme>().mode,
            ThemeMode::System,
            "{requested:?} must keep the default mode"
        );
    }
}

#[cfg(feature = "runtime-cupertino")]
fn cupertino_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(AssetPlugin::default());
    app.init_asset::<Font>();
    app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
    app.insert_resource(Assets::<Mesh>::default());
    app.insert_resource(Assets::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>::default());
    app.add_plugins(bevy_ui_cupertino::CupertinoPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app
}

#[cfg(feature = "runtime-cupertino")]
#[test]
fn cupertino_theme_pin_survives_updates_and_window_changes() {
    use bevy_ui_cupertino::{
        CupertinoBgColor, CupertinoBrightness, CupertinoColors, CupertinoThemeData,
    };

    for (requested, expected, opposite, expected_blue) in [
        (
            "dark",
            CupertinoBrightness::Dark,
            WindowTheme::Light,
            Color::srgb_u8(10, 132, 255),
        ),
        (
            "light",
            CupertinoBrightness::Light,
            WindowTheme::Dark,
            Color::srgb_u8(0, 122, 255),
        ),
    ] {
        let mut app = cupertino_app();
        apply_sample_theme(app.world_mut(), Some(requested));

        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let binding = app
            .world_mut()
            .spawn((
                CupertinoBgColor(CupertinoColors::SYSTEM_BLUE),
                BackgroundColor(Color::NONE),
            ))
            .id();

        app.update();
        app.update();

        let theme = app.world().resource::<CupertinoThemeData>();
        assert_eq!(
            theme.brightness_override(),
            Some(expected),
            "{requested} must pin the brightness override"
        );
        assert_eq!(theme.resolved_brightness(), expected);
        assert_eq!(
            app.world().get::<BackgroundColor>(binding).map(|bg| bg.0),
            Some(expected_blue),
            "{requested} must resolve bound colours in the pinned appearance"
        );

        // The opposite OS appearance must not unpin the override:
        // the platform sync only writes its private cache.
        app.world_mut().write_message(WindowThemeChanged {
            window,
            theme: opposite,
        });
        app.update();
        app.update();

        let theme = app.world().resource::<CupertinoThemeData>();
        assert_eq!(theme.brightness_override(), Some(expected));
        assert_eq!(theme.resolved_brightness(), expected);
        assert_eq!(
            app.world().get::<BackgroundColor>(binding).map(|bg| bg.0),
            Some(expected_blue)
        );
    }
}

#[cfg(feature = "runtime-cupertino")]
#[test]
fn cupertino_unknown_theme_keeps_the_default() {
    use bevy_ui_cupertino::CupertinoThemeData;

    for requested in [None, Some("sepia"), Some("system"), Some("")] {
        let mut app = cupertino_app();
        apply_sample_theme(app.world_mut(), requested);
        app.update();
        assert_eq!(
            app.world()
                .resource::<CupertinoThemeData>()
                .brightness_override(),
            None,
            "{requested:?} must keep following the platform"
        );
    }
}
