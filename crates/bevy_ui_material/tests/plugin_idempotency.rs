//! Plugin idempotency for the Material Design 3 bundle and category plugins.
//!
//! Every test runs headless (`MinimalPlugins`, no renderer): adding any
//! `Md3*Plugin` twice — directly, through the [`Md3Plugin`] bundle, or in
//! either order against a sub-plugin — must be a no-op instead of panicking
//! on Bevy's unique-plugin registry or registering systems twice. The
//! progress-phase test doubles as a duplication check: a twice-registered
//! `advance_progress_indicators_system` would advance the phase by twice
//! the frame delta.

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

use common::{assert_close, progress_state, spawn_widget, test_app_with_step};

use std::time::Duration;

use std::any::TypeId;

use bevy::app::App;
use bevy::prelude::MinimalPlugins;
use bevy::time::TimeUpdateStrategy;

use bevy::ui_widgets::TextInputPlugin;

use bevy_ui_foundation::test_support::unordered_writers;
use bevy_ui_material::components::communication::{Md3CommunicationPlugin, Md3ProgressIndicator};
use bevy_ui_material::components::text_inputs::Md3NativeTextEditingEnabled;
use bevy_ui_material::{
    Md3A11yPlugin, Md3BevyUiPlugin, Md3ContainmentPlugin, Md3CorePlugin, Md3NavigationPlugin,
    Md3Plugin, Md3TextInputsPlugin,
};

/// Adds the slice of a full app that `DefaultPlugins` contributes to the
/// text-editing probe and the full-widget decision: asset/input/picking/
/// text/UI/window plugins, but *not* `UiWidgetsPlugins` — adding
/// `TextInputPlugin` in that state can only come from the Md3 plugins.
/// (The empty image/atlas stores mirror `test_app_with_ui`.)
fn add_full_slice(app: &mut App) {
    use bevy::asset::AssetApp as _;

    app.add_plugins((
        bevy::asset::AssetPlugin::default(),
        bevy::input::InputPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        bevy::window::WindowPlugin::default(),
    ));
    app.init_asset::<bevy::image::Image>();
    app.init_asset::<bevy::image::TextureAtlasLayout>();
}

/// Reads the native-editing probe (panics when no Md3 plugin inserted it).
fn native_editing_enabled(app: &App) -> bool {
    app.world().resource::<Md3NativeTextEditingEnabled>().0
}

/// Builds a bare headless app with a frozen clock and no MD3 plugin yet.
fn bare_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app
}

fn update_twice(app: &mut App) {
    app.update();
    app.update();
}

#[test]
fn md3_plugin_double_add_registers_progress_systems_once() {
    // `test_app_with_step` already carries one `Md3Plugin`; the two extra
    // registrations must be no-ops.
    let mut app = test_app_with_step(Duration::from_millis(100));
    app.add_plugins(Md3Plugin);
    app.add_plugins(Md3Plugin);
    // Prime the virtual clock baseline: the first frame after installing a
    // persistent step reports a zero delta, so the measured frames below
    // are the second and third updates.
    app.update();

    let track = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .indeterminate()
            .spawn(commands, parent, theme)
    });
    assert_eq!(progress_state(&app, track).phase, 0.0);

    // One 100 ms frame advances the 1.8 s indeterminate cycle exactly once;
    // a duplicated communication plugin would read `0.2 / 1.8` here.
    app.update();
    assert_close(
        progress_state(&app, track).phase,
        0.1 / 1.8,
        1.0e-4,
        "progress phase after one 100 ms frame",
    );
    app.update();
    assert_close(
        progress_state(&app, track).phase,
        0.2 / 1.8,
        1.0e-4,
        "progress phase after two 100 ms frames",
    );
}

#[test]
fn core_and_bundle_compose_in_both_orders() {
    let mut core_first = bare_app();
    core_first.add_plugins(Md3CorePlugin);
    core_first.add_plugins(Md3Plugin);
    core_first.add_plugins(Md3Plugin);
    update_twice(&mut core_first);
    assert!(core_first.is_plugin_added::<Md3CorePlugin>());
    assert!(core_first.is_plugin_added::<Md3NavigationPlugin>());
    assert!(core_first.is_plugin_added::<Md3CommunicationPlugin>());

    let mut bundle_first = bare_app();
    bundle_first.add_plugins(Md3Plugin);
    bundle_first.add_plugins(Md3CorePlugin);
    bundle_first.add_plugins(Md3CorePlugin);
    update_twice(&mut bundle_first);
    assert!(bundle_first.is_plugin_added::<Md3CorePlugin>());
    assert!(bundle_first.is_plugin_added::<Md3NavigationPlugin>());
    assert!(bundle_first.is_plugin_added::<Md3TextInputsPlugin>());
}

#[test]
fn bevy_ui_backend_plugin_composes_with_bundle_in_both_orders() {
    let mut bundle_first = bare_app();
    bundle_first.add_plugins(Md3Plugin);
    bundle_first.add_plugins(Md3BevyUiPlugin);
    bundle_first.add_plugins(Md3BevyUiPlugin);
    update_twice(&mut bundle_first);
    assert!(bundle_first.is_plugin_added::<Md3BevyUiPlugin>());

    let mut backend_first = bare_app();
    backend_first.add_plugins(Md3BevyUiPlugin);
    backend_first.add_plugins(Md3Plugin);
    backend_first.add_plugins(Md3BevyUiPlugin);
    update_twice(&mut backend_first);
    assert!(backend_first.is_plugin_added::<Md3BevyUiPlugin>());
    assert!(backend_first.is_plugin_added::<Md3CorePlugin>());
}

#[test]
fn every_category_plugin_can_be_added_twice() {
    let mut core = bare_app();
    core.add_plugins(Md3CorePlugin);
    core.add_plugins(Md3CorePlugin);
    update_twice(&mut core);

    let mut a11y = bare_app();
    a11y.add_plugins(Md3A11yPlugin);
    a11y.add_plugins(Md3A11yPlugin);
    update_twice(&mut a11y);

    let mut navigation = bare_app();
    navigation.add_plugins(Md3NavigationPlugin);
    navigation.add_plugins(Md3NavigationPlugin);
    update_twice(&mut navigation);

    let mut text_inputs = bare_app();
    text_inputs.add_plugins(Md3TextInputsPlugin);
    text_inputs.add_plugins(Md3TextInputsPlugin);
    update_twice(&mut text_inputs);

    let mut containment = bare_app();
    containment.add_plugins(Md3ContainmentPlugin);
    containment.add_plugins(Md3ContainmentPlugin);
    update_twice(&mut containment);

    let mut communication = bare_app();
    communication.add_plugins(Md3CommunicationPlugin);
    communication.add_plugins(Md3CommunicationPlugin);
    update_twice(&mut communication);

    let mut backend = bare_app();
    backend.add_plugins(Md3BevyUiPlugin);
    backend.add_plugins(Md3BevyUiPlugin);
    update_twice(&mut backend);
}

// ── Native text-editing probe (A-02) ────────────────────────────────────
//
// Flutter keeps one `TextEditingController` as the editing owner
// (`flutter/lib/src/widgets/editable_text.dart:231`). The Md3 probe must
// follow the *final* plugin set: hosts that add `(Md3Plugin,
// DefaultPlugins)` in that order used to latch `false` in `build` and
// keep native editing disabled for the app's lifetime, even though
// `Md3CorePlugin::finish` added `TextInputPlugin` afterwards.

#[test]
fn md3_before_full_slice_probe_is_true_after_finish() {
    let mut app = bare_app();
    app.add_plugins(Md3Plugin);
    add_full_slice(&mut app);
    // The event-loop runner calls `finish` once all plugins are built;
    // headless tests must call it explicitly (`update` alone does not).
    app.finish();
    update_twice(&mut app);

    assert!(
        app.is_plugin_added::<TextInputPlugin>(),
        "Md3CorePlugin::finish must add TextInputPlugin in a full app"
    );
    assert!(
        native_editing_enabled(&app),
        "probe must be re-evaluated in finish, not latched in build"
    );
}

#[test]
fn full_slice_before_md3_probe_is_true_after_finish() {
    let mut app = bare_app();
    add_full_slice(&mut app);
    app.add_plugins(Md3Plugin);
    app.finish();
    update_twice(&mut app);

    assert!(app.is_plugin_added::<TextInputPlugin>());
    assert!(
        native_editing_enabled(&app),
        "reverse registration order must end with the probe enabled"
    );
}

#[test]
fn minimal_only_probe_stays_false_without_text_input_plugin() {
    let mut app = bare_app();
    app.add_plugins(Md3Plugin);
    update_twice(&mut app);

    assert!(
        !app.is_plugin_added::<TextInputPlugin>(),
        "headless hosts keep the pure-state editor (no TextInputPlugin)"
    );
    assert!(
        !native_editing_enabled(&app),
        "headless hosts keep the Material keyboard editor"
    );
}

#[test]
fn text_inputs_plugin_alone_reprobes_in_finish() {
    let mut app = bare_app();
    app.add_plugins(Md3TextInputsPlugin);
    add_full_slice(&mut app);
    app.add_plugins(TextInputPlugin);
    app.finish();
    update_twice(&mut app);

    assert!(
        native_editing_enabled(&app),
        "Md3TextInputsPlugin::finish must refresh the probe on its own"
    );
}

#[test]
fn core_plugin_finish_refreshes_probe_as_defense_in_depth() {
    // Without `Md3TextInputsPlugin` in the bundle at all, the core
    // plugin's finish must still publish the correct probe after adding
    // `TextInputPlugin` itself.
    let mut app = bare_app();
    app.add_plugins(Md3CorePlugin);
    add_full_slice(&mut app);
    app.finish();
    update_twice(&mut app);

    assert!(app.is_plugin_added::<TextInputPlugin>());
    assert!(
        native_editing_enabled(&app),
        "Md3CorePlugin::finish must refresh Md3NativeTextEditingEnabled"
    );
}

/// Every system that writes a colour token runs before the colour sync, so
/// a new token is painted in the same frame.
#[test]
fn colour_tokens_are_written_before_the_colour_sync() {
    let mut app = common::test_app();
    let unordered = unordered_writers(
        &mut app,
        bevy_ui_material::sync_theme_colors_system,
        &[
            TypeId::of::<bevy_ui_material::ThemeBackgroundColor>(),
            TypeId::of::<bevy_ui_material::ThemeBorderColor>(),
            TypeId::of::<bevy_ui_material::ThemeTextColor>(),
            TypeId::of::<bevy_ui_material::ThemeIconColor>(),
            TypeId::of::<bevy_ui_material::ThemeColorAlpha>(),
        ],
    );
    assert!(unordered.is_empty(), "{unordered:#?}");
}
