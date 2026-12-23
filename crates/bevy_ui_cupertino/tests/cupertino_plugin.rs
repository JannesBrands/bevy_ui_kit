//! Solo-host proof for [`CupertinoPlugin`]: `MinimalPlugins` plus the
//! Cupertino bundle alone (no `Md3Plugin`, no group plugins added by hand)
//! must register the foundation layer and run its systems.
//!
//! The shared harness otherwise builds apps from the group plugins only,
//! so this binary deliberately constructs its app from scratch.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use std::any::TypeId;

use bevy::MinimalPlugins;
use bevy::app::App;
use bevy::ecs::observer::On;
use bevy::input::InputPlugin;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::directional_navigation::DirectionalNavigationPlugin;
use bevy::input_focus::tab_navigation::{TabGroup, TabNavigationPlugin};
use bevy::input_focus::{InputDispatchPlugin, InputFocus, InputFocusPlugin};
use bevy::prelude::Node;
use bevy::time::TimeUpdateStrategy;
use bevy::ui_widgets::{Activate, ButtonPlugin, TextInputPlugin};
use bevy::window::{PrimaryWindow, Window};
use bevy_ui_cupertino::foundation::{EasingCurve, TweenAnimationState, UiFoundationPlugin};
use bevy_ui_cupertino::{CupertinoButton, CupertinoPlugin, CupertinoThemeData};
use bevy_ui_foundation::test_support::unordered_writers;

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use common::{assert_close, tick};

/// Builds the solo-host app: `MinimalPlugins` + `CupertinoPlugin` only, with
/// the clock primed at zero so the first `tick` already advances time.
fn cupertino_only_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.update();
    app
}

/// Spawns a foundation tween primitive (`0 -> 10` over one second).
fn spawn_tween(app: &mut App) -> bevy::ecs::entity::Entity {
    app.world_mut()
        .spawn((
            Node::default(),
            TweenAnimationState::new(0.0, 10.0, 1.0, EasingCurve::Linear),
        ))
        .id()
}

fn tween_value(app: &App, entity: bevy::ecs::entity::Entity) -> f32 {
    app.world()
        .get::<TweenAnimationState>(entity)
        .expect("tween state")
        .value()
}

#[test]
fn cupertino_plugin_alone_runs_foundation_animated_primitives() {
    let mut app = cupertino_only_app();

    // The bundle itself registered the foundation layer.
    assert!(
        app.is_plugin_added::<UiFoundationPlugin>(),
        "CupertinoPlugin must register UiFoundationPlugin"
    );

    let entity = spawn_tween(&mut app);
    assert_close(
        tween_value(&app, entity),
        0.0,
        f32::EPSILON,
        "initial tween",
    );

    // `step_animated_primitives_system` is a foundation system: without the
    // bundle registering `UiFoundationPlugin` this value would stay at 0.
    let mut previous = tween_value(&app, entity);
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(100));
        let value = tween_value(&app, entity);
        assert!(
            value > previous,
            "foundation tween must advance every frame, got {previous} -> {value}"
        );
        assert!(
            value < 10.0,
            "tween must not overshoot its end, got {value}"
        );
        previous = value;
    }

    // Run past the duration: the tween completes at its end value.
    for _ in 0..8 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_close(
        tween_value(&app, entity),
        10.0,
        1e-4,
        "completed tween value",
    );
}

#[test]
fn cupertino_plugin_double_add_stays_idempotent_with_foundation() {
    let mut app = cupertino_only_app();

    // A second add (gallery + harness layering) must not panic, duplicate
    // the foundation registration, or stall the foundation systems.
    app.add_plugins(CupertinoPlugin);
    assert!(app.is_plugin_added::<UiFoundationPlugin>());

    let entity = spawn_tween(&mut app);
    tick(&mut app, Duration::from_millis(250));
    assert!(
        tween_value(&app, entity) > 0.0,
        "foundation tween must still advance after a double add"
    );
}

// ── Plugin contract (A-11): navigation + activation are bundle duties ──
//
// Flutter's focus system is one framework-owned tree
// (`flutter/lib/src/widgets/focus_manager.dart:456,1351`) and its widgets
// are never silently dead (`flutter/lib/src/widgets/binding.dart`). The
// Cupertino mirror: `CupertinoPlugin` registers Bevy's tab/directional
// navigation, input dispatch (with `InputPlugin`) and `ButtonPlugin`
// itself — in `build` and again in `finish` — so a Cupertino-only host
// that adds none of them still tabs and activates by keyboard.

/// Writes one pressed keyboard message and runs one frame.
fn press_key(
    app: &mut App,
    window: bevy::ecs::entity::Entity,
    key_code: KeyCode,
    logical_key: Key,
) {
    assert!(
        app.world_mut()
            .write_message(KeyboardInput {
                key_code,
                logical_key,
                state: bevy::input::ButtonState::Pressed,
                text: None,
                repeat: false,
                window,
            })
            .is_some(),
        "keyboard message store must be registered by InputPlugin"
    );
    app.update();
}

/// Counts `Activate` events on `entity` (`ButtonPlugin`'s keyboard output).
fn count_activations(app: &mut App, entity: bevy::ecs::entity::Entity) -> Arc<AtomicUsize> {
    let counter = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&counter);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |_event: On<Activate>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    counter
}

/// Spawns a primary window plus a tab group with two real Cupertino
/// buttons (each carries `Button` + `TabIndex(0)`), before the first
/// update so `Startup` attaches Bevy's tab observer to the window.
/// Returns `(window, first_button, second_button)`.
fn spawn_window_and_buttons(
    app: &mut App,
) -> (
    bevy::ecs::entity::Entity,
    bevy::ecs::entity::Entity,
    bevy::ecs::entity::Entity,
) {
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    // The group carries `Visibility::Visible` like a real UI root.
    let group = app
        .world_mut()
        .spawn((TabGroup::new(0), bevy::prelude::Visibility::Visible))
        .id();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut commands = app.world_mut().commands();
    let first = CupertinoButton::new("First").spawn(&mut commands, group, &theme);
    let second = CupertinoButton::new("Second").spawn(&mut commands, group, &theme);
    app.world_mut().flush();
    // A `MinimalPlugins` harness has no camera/visibility propagation, so
    // the `InheritedVisibility` the button roots require-insert stays at
    // its `false` default — and Bevy's tab gather skips hidden subtrees.
    // Remove it (the foundation tab tests spawn bare entities without
    // `Visibility` for the same reason); a real app's propagation marks
    // the visible UI root's descendants visible.
    for button in [first, second] {
        app.world_mut()
            .entity_mut(button)
            .remove::<bevy::camera::visibility::InheritedVisibility>();
    }
    (window, first, second)
}

#[test]
fn cupertino_only_app_tabs_and_activates_without_host_widget_plugins() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(InputPlugin);
    assert!(
        !app.is_plugin_added::<ButtonPlugin>() && !app.is_plugin_added::<TabNavigationPlugin>(),
        "precondition: the host added neither plugin by hand"
    );
    app.add_plugins(CupertinoPlugin);

    // The bundle itself supplied navigation + dispatch + activation.
    assert!(app.is_plugin_added::<TabNavigationPlugin>());
    assert!(app.is_plugin_added::<DirectionalNavigationPlugin>());
    assert!(app.is_plugin_added::<InputFocusPlugin>());
    assert!(app.is_plugin_added::<InputDispatchPlugin>());
    assert!(app.is_plugin_added::<ButtonPlugin>());

    let (window, first, second) = spawn_window_and_buttons(&mut app);
    let first_activations = count_activations(&mut app, first);
    let second_activations = count_activations(&mut app, second);
    // Runner order: `finish` first, then the first update runs Startup
    // (attaching the tab observer to the window; initial focus resolves
    // to it).
    app.finish();
    app.update();

    // Tab moves focus exactly one stop (window -> first button).
    press_key(&mut app, window, KeyCode::Tab, Key::Tab);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(first),
        "one Tab press must land on the first button"
    );

    // Enter activates the focused button exactly once.
    press_key(&mut app, window, KeyCode::Enter, Key::Enter);
    assert_eq!(first_activations.load(Ordering::SeqCst), 1);
    assert_eq!(second_activations.load(Ordering::SeqCst), 0);

    // A second Tab lands on the second button (no double-step back to
    // the first), and Space activates it.
    press_key(&mut app, window, KeyCode::Tab, Key::Tab);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(second),
        "second Tab press must land on the second button"
    );
    press_key(&mut app, window, KeyCode::Space, Key::Space);
    assert_eq!(second_activations.load(Ordering::SeqCst), 1);
    assert_eq!(first_activations.load(Ordering::SeqCst), 1);
}

#[test]
fn cupertino_finish_adds_input_dispatch_when_input_plugin_arrives_late() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoPlugin);
    assert!(
        app.is_plugin_added::<TabNavigationPlugin>(),
        "tab navigation registers in build even without InputPlugin"
    );
    assert!(
        !app.is_plugin_added::<InputDispatchPlugin>(),
        "dispatch must wait for InputPlugin (its message stores)"
    );

    app.add_plugins(InputPlugin);
    let (window, first, second) = spawn_window_and_buttons(&mut app);
    let first_activations = count_activations(&mut app, first);
    let _ = second;
    // Runner order: `finish` (adds dispatch now that `InputPlugin`
    // exists) before the first update's Startup.
    app.finish();
    app.update();
    assert!(
        app.is_plugin_added::<InputDispatchPlugin>(),
        "finish must add InputDispatchPlugin once InputPlugin exists"
    );

    press_key(&mut app, window, KeyCode::Tab, Key::Tab);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(first));
    press_key(&mut app, window, KeyCode::Enter, Key::Enter);
    assert_eq!(first_activations.load(Ordering::SeqCst), 1);
}

#[test]
fn cupertino_minimal_only_app_registers_navigation_but_not_full_widgets() {
    let mut app = cupertino_only_app();
    app.finish();

    assert!(app.is_plugin_added::<TabNavigationPlugin>());
    assert!(app.is_plugin_added::<DirectionalNavigationPlugin>());
    assert!(app.is_plugin_added::<InputFocusPlugin>());
    assert!(app.is_plugin_added::<ButtonPlugin>());
    assert!(
        !app.is_plugin_added::<InputDispatchPlugin>(),
        "no InputPlugin in a MinimalPlugins host, so no dispatch"
    );
    assert!(
        !app.is_plugin_added::<TextInputPlugin>(),
        "full widgets stay opt-in via the Ui+picking+window stack"
    );
}

/// Adds the full-app slice (`UiPlugin` + picking + window + text + input)
/// but *not* `UiWidgetsPlugins`: any widget plugin present afterwards
/// came from the Cupertino bundle.
fn add_full_slice(app: &mut App) {
    use bevy::asset::AssetApp as _;

    app.add_plugins((
        bevy::asset::AssetPlugin::default(),
        InputPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        bevy::window::WindowPlugin::default(),
    ));
    app.init_asset::<bevy::image::Image>();
    app.init_asset::<bevy::image::TextureAtlasLayout>();
}

#[test]
fn cupertino_before_full_slice_adds_full_widgets_in_finish() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoPlugin);
    add_full_slice(&mut app);
    app.finish();
    app.update();

    assert!(app.is_plugin_added::<TextInputPlugin>());
    assert!(app.is_plugin_added::<bevy::ui_widgets::ListBoxPlugin>());
    assert!(app.is_plugin_added::<bevy::ui_widgets::MenuPlugin>());
    assert!(app.is_plugin_added::<bevy::ui_widgets::DialogPlugin>());
    assert!(app.is_plugin_added::<bevy::input_focus::pointer_focus::PointerFocusPlugin>());
    assert!(
        app.is_plugin_added::<bevy::picking::cursor::CursorIconPlugin>(),
        "WP-27-1/F-27: the bundle registers the canonical EntityCursor consumer"
    );
    assert_eq!(
        app.world()
            .resource::<bevy_ui_foundation::NativeCursorIconActive>(),
        &bevy_ui_foundation::NativeCursorIconActive(true),
        "the cursor probe reflects the bundle's registration"
    );
}

#[test]
fn full_slice_before_cupertino_adds_full_widgets() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    add_full_slice(&mut app);
    app.add_plugins(CupertinoPlugin);
    app.finish();
    app.update();

    assert!(app.is_plugin_added::<TextInputPlugin>());
    assert!(app.is_plugin_added::<TabNavigationPlugin>());
    assert!(app.is_plugin_added::<ButtonPlugin>());
}

/// Every system that writes a colour token runs before the colour sync, so
/// a new token is painted in the same frame.
#[test]
fn colour_tokens_are_written_before_the_colour_sync() {
    let mut app = cupertino_only_app();
    let unordered = unordered_writers(
        &mut app,
        bevy_ui_cupertino::foundations::theme::sync_cupertino_theme_colors_system,
        &[
            TypeId::of::<bevy_ui_cupertino::CupertinoBgColor>(),
            TypeId::of::<bevy_ui_cupertino::CupertinoBorderColor>(),
            TypeId::of::<bevy_ui_cupertino::CupertinoTextColor>(),
            TypeId::of::<bevy_ui_cupertino::CupertinoIconColor>(),
        ],
    );
    assert!(unordered.is_empty(), "{unordered:#?}");
}
