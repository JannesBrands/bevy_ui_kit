//! Plugin-contract proof for [`UiFoundationPlugin`]: activation must not
//! be silently dead when the host forgets Bevy's `ButtonPlugin` — on
//! either registration path.
//!
//! Flutter registers its framework machinery internally
//! (`flutter/lib/src/widgets/binding.dart`); the foundation mirror is that
//! `UiFoundationPlugin` registers `ButtonPlugin` itself (guarded, in
//! `build` and again in `finish`) for hosts' own native `Button`
//! spawns. [`GestureDetector`] surfaces spawn no `Button` since
//! WP-22-2/F-02 and carry their own `Pressed`/`Activate` observers;
//! the second test pins that the surface therefore activates even in
//! a stack where the host never thought about `ButtonPlugin`.
//!
//! WP-22-8/F-04 extends the same contract to the documented
//! standalone path: hosts that call
//! `register_interaction_primitives()` directly (building their own
//! plugin stack) get the guarded `ButtonPlugin` registration too, so
//! a native `Button`'s pointer click and focused Enter/Space press
//! still become `Activate` (Flutter: `cupertino/button.dart:419-421`
//! fires `onPressed` from the tap handler;
//! `widgets/gesture_detector.dart:224` is the `GestureDetector` whose
//! recognizers drive taps) instead of staying silently dead while
//! tap-up still fires.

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

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::observer::On;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input::{ButtonState, InputPlugin};
use bevy::input_focus::directional_navigation::DirectionalNavigationPlugin;
use bevy::input_focus::pointer_focus::PointerFocusPlugin;
use bevy::input_focus::tab_navigation::TabNavigationPlugin;
use bevy::input_focus::{InputDispatchPlugin, InputFocus, InputFocusPlugin};
use bevy::math::Vec2;
use bevy::picking::cursor::CursorIconPlugin;
use bevy::picking::events::{Pointer, PointerClick, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::MinimalPlugins;
use bevy::ui::Pressed;
use bevy::ui_widgets::{Activate, Button as UiButton, ButtonPlugin};
use bevy::window::{PrimaryWindow, Window};
use bevy_ui_foundation::input::{
    AppInteractionUiExt as _, GestureActivated, NativeCursorIconActive,
    NativeDirectionalNavigationActive, NativeInputDispatchActive, NativeTabNavigationActive,
};
use bevy_ui_foundation::prelude::GestureDetector;
use bevy_ui_foundation::{IntoUiElement, UiFoundationPlugin};

fn pointer() -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position: Vec2::new(8.0, 8.0),
        },
    )
}

#[test]
fn foundation_plugin_alone_registers_button_plugin() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    assert!(
        !app.is_plugin_added::<ButtonPlugin>(),
        "precondition: the host did not add ButtonPlugin"
    );

    app.add_plugins(UiFoundationPlugin);
    // Runner order: `finish` re-checks the registration after `build`.
    app.finish();
    app.update();

    assert!(
        app.is_plugin_added::<ButtonPlugin>(),
        "UiFoundationPlugin must register ButtonPlugin itself"
    );
}

/// WP-27-1/F-23: pointer focus is framework machinery — the
/// foundation plugin registers `PointerFocusPlugin` itself (guarded,
/// `build` + `finish`), so a bare foundation host gets click-to-focus
/// for its `TabIndex` surfaces (natively adopted form fields carry
/// `TabIndex(-1)`) without the Md3/Cupertino bundles, which
/// previously were the only registrants.
#[test]
fn foundation_plugin_alone_registers_pointer_focus_plugin() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    assert!(
        !app.is_plugin_added::<PointerFocusPlugin>(),
        "precondition: the host did not add PointerFocusPlugin"
    );

    app.add_plugins(UiFoundationPlugin);
    app.finish();
    app.update();

    assert!(
        app.is_plugin_added::<PointerFocusPlugin>(),
        "UiFoundationPlugin must register PointerFocusPlugin itself (F-23)"
    );

    // Guarded: a host that added it first keeps exactly one
    // registration (a duplicate would not panic — the plugin is not
    // unique — but would double-register its observers).
    let mut host_app = App::new();
    host_app.add_plugins((MinimalPlugins, PointerFocusPlugin));
    host_app.add_plugins(UiFoundationPlugin);
    host_app.finish();
    host_app.update();
    assert!(host_app.is_plugin_added::<PointerFocusPlugin>());
}

/// WP-27-1/F-23 standalone half: `register_interaction_primitives()`
/// registers `PointerFocusPlugin` itself too, so own-stack hosts get
/// pointer focus without `UiFoundationPlugin`.
#[test]
fn standalone_primitives_alone_register_pointer_focus_plugin() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    assert!(
        !app.is_plugin_added::<PointerFocusPlugin>(),
        "precondition: the host did not add PointerFocusPlugin"
    );

    let _ = app.register_interaction_primitives();
    let _ = app.register_interaction_primitives();
    app.finish();
    app.update();

    assert!(
        app.is_plugin_added::<PointerFocusPlugin>(),
        "standalone register_interaction_primitives must register PointerFocusPlugin itself (F-23)"
    );
}

/// WP-27-1/F-23 probe half (finish path): a host that registers the
/// interaction primitives *before* adding the native plugins must
/// still end with true probes — the seed-time latches froze `false`
/// on the standalone path (no `UiFoundationPlugin::finish` there).
/// The probe-refresh plugin installed by the standalone registration
/// re-evaluates every probe in its own `finish`.
#[test]
fn probes_refresh_when_native_plugins_added_after_primitives() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    let _ = app.register_interaction_primitives();
    app.update();
    assert_eq!(
        app.world().resource::<NativeTabNavigationActive>(),
        &NativeTabNavigationActive(false),
        "precondition: seed-time latch is false without the native stack"
    );

    app.add_plugins((
        InputPlugin,
        InputFocusPlugin,
        InputDispatchPlugin,
        TabNavigationPlugin,
        DirectionalNavigationPlugin,
        CursorIconPlugin,
    ));
    app.finish();
    app.update();

    assert_eq!(
        app.world().resource::<NativeTabNavigationActive>(),
        &NativeTabNavigationActive(true),
        "tab probe re-evaluates after late registration"
    );
    assert_eq!(
        app.world().resource::<NativeInputDispatchActive>(),
        &NativeInputDispatchActive(true),
        "dispatch probe re-evaluates after late registration"
    );
    assert_eq!(
        app.world().resource::<NativeDirectionalNavigationActive>(),
        &NativeDirectionalNavigationActive(true),
        "directional probe re-evaluates after late registration"
    );
    assert_eq!(
        app.world().resource::<NativeCursorIconActive>(),
        &NativeCursorIconActive(true),
        "cursor-icon probe re-evaluates after late registration (F-27)"
    );
}

/// WP-27-1/F-23 probe half (Startup path): even without any
/// `finish` call, the resource-backed probes upgrade at `Startup`
/// from the resources their plugins initialise
/// (`DirectionalNavigationMap`/`AutoNavigationConfig`,
/// `DefaultCursor`) — the second chance for hand-rolled
/// `App::update` loops on the standalone path.
#[test]
fn resource_backed_probes_upgrade_at_startup_without_finish() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    let _ = app.register_interaction_primitives();
    app.add_plugins((DirectionalNavigationPlugin, CursorIconPlugin));
    // Deliberately no `app.finish()`: only `Startup` may upgrade.
    app.update();

    assert_eq!(
        app.world().resource::<NativeDirectionalNavigationActive>(),
        &NativeDirectionalNavigationActive(true),
        "Startup upgrade sees the late directional stack"
    );
    assert_eq!(
        app.world().resource::<NativeCursorIconActive>(),
        &NativeCursorIconActive(true),
        "Startup upgrade sees the late CursorIconPlugin (F-27)"
    );
}

#[test]
fn gesture_detector_activates_without_host_button_plugin() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, UiFoundationPlugin));
    app.update();

    let activations = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&activations);
    let detector = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.world_mut()
        .entity_mut(detector)
        .observe(move |_event: On<Activate>| {
            counter.fetch_add(1, Ordering::SeqCst);
        });

    // A real press/click the way Bevy's pointer backend delivers it:
    // the surface's own press observer must insert `Pressed` and its
    // click observer must emit `Activate`. (This used to require the
    // foundation-registered `ButtonPlugin` for the `Button` the
    // surface spawned; WP-22-2 moved both effects onto the surface.)
    app.world_mut().trigger(PointerPress {
        entity: detector,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: bevy::picking::backend::HitData::new(detector, 0.0, None, None),
        count: 1,
    });
    app.world_mut().flush();
    assert!(
        app.world().get::<Pressed>(detector).is_some(),
        "the surface press observer must insert Pressed"
    );

    app.world_mut().trigger(PointerClick {
        entity: detector,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: bevy::picking::backend::HitData::new(detector, 0.0, None, None),
        duration: Duration::from_millis(50),
        count: 1,
    });
    app.update();
    assert_eq!(
        activations.load(Ordering::SeqCst),
        1,
        "the surface click observer must emit exactly one Activate per click"
    );
}

/// WP-22-8/F-04: the standalone path registers `ButtonPlugin` itself.
///
/// `register_interaction_primitives()` is the documented entry for
/// hosts building their own plugin stack ("headless apps that build
/// their own plugin stack", `input/register.rs`); before this fix it
/// registered no `ButtonPlugin`, so hosts' own native `Button`
/// spawns stayed silently dead there while the `UiFoundationPlugin`
/// path worked. Registration is guarded (a host that already added
/// `ButtonPlugin` never double-registers) and idempotent (a second
/// primitives call is a no-op via the registration marker).
#[test]
fn standalone_primitives_alone_register_button_plugin() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    assert!(
        !app.is_plugin_added::<ButtonPlugin>(),
        "precondition: the host did not add ButtonPlugin"
    );

    let _ = app.register_interaction_primitives();
    let _ = app.register_interaction_primitives();
    app.finish();
    app.update();

    assert!(
        app.is_plugin_added::<ButtonPlugin>(),
        "standalone register_interaction_primitives must register ButtonPlugin itself"
    );

    // Guarded: a host that added ButtonPlugin first keeps exactly
    // the one registration (a duplicate unique plugin would panic).
    let mut host_app = App::new();
    host_app.add_plugins((MinimalPlugins, ButtonPlugin));
    let _ = host_app.register_interaction_primitives();
    host_app.finish();
    host_app.update();
    assert!(
        host_app.is_plugin_added::<ButtonPlugin>(),
        "host-added ButtonPlugin must survive the guarded registration"
    );
}

/// WP-22-8/F-04 pointer half: on the standalone path a host's own
/// native `Button` spawn gets `Pressed` on press and exactly one
/// `Activate` on a primary click from `ButtonPlugin`'s observers —
/// the Bevy shape of Flutter's `CupertinoButton._handleTap` firing
/// `onPressed` (`cupertino/button.dart:419-421`).
#[test]
fn standalone_native_button_activates_on_pointer_click() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    let _ = app.register_interaction_primitives();
    app.update();

    let activations = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&activations);
    let button = app.world_mut().spawn(UiButton).id();
    app.world_mut()
        .entity_mut(button)
        .observe(move |_event: On<Activate>| {
            counter.fetch_add(1, Ordering::SeqCst);
        });

    app.world_mut().trigger(PointerPress {
        entity: button,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: bevy::picking::backend::HitData::new(button, 0.0, None, None),
        count: 1,
    });
    app.world_mut().flush();
    assert!(
        app.world().get::<Pressed>(button).is_some(),
        "ButtonPlugin's press observer must insert Pressed on the standalone path"
    );

    app.world_mut().trigger(PointerClick {
        entity: button,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: bevy::picking::backend::HitData::new(button, 0.0, None, None),
        duration: Duration::from_millis(50),
        count: 1,
    });
    app.update();
    assert_eq!(
        activations.load(Ordering::SeqCst),
        1,
        "ButtonPlugin's click observer must emit exactly one Activate per click"
    );
}

/// WP-22-8/F-04 keyboard half: on the standalone path (dispatch
/// stack present, no `UiFoundationPlugin`) a focused native `Button`
/// turns Enter and Space presses into exactly one `Activate` each
/// via `ButtonPlugin`'s `FocusedInput` observer — the tap-equivalent
/// activation Flutter's button semantics fire on keyboard activation
/// (`cupertino/button.dart:419-421`, `_handleTap`).
#[test]
fn standalone_native_button_activates_on_enter_and_space() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        InputPlugin,
        InputFocusPlugin,
        InputDispatchPlugin,
    ));
    let _ = app.register_interaction_primitives();
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.update();
    assert!(
        app.is_plugin_added::<ButtonPlugin>(),
        "standalone path must register ButtonPlugin for keyboard activation"
    );

    let activations = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&activations);
    let button = app.world_mut().spawn(UiButton).id();
    app.world_mut()
        .entity_mut(button)
        .observe(move |_event: On<Activate>| {
            counter.fetch_add(1, Ordering::SeqCst);
        });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(button, bevy::input_focus::FocusCause::Navigated);
    app.update();

    for (key_code, logical_key) in [
        (KeyCode::Enter, Key::Enter),
        (KeyCode::Space, Key::Character(" ".into())),
    ] {
        app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
    }
    assert_eq!(
        activations.load(Ordering::SeqCst),
        2,
        "focused Enter and Space must each emit exactly one Activate"
    );
}

/// WP-22-8/F-04 tap half: on the standalone path a `GestureDetector`
/// surface fires its `on_tap` callback and `GestureActivated`
/// exactly once per primary click (Flutter's `GestureDetector` tap
/// recognizer, `widgets/gesture_detector.dart:224`) — the
/// `ButtonPlugin` the standalone registration now brings must not
/// double-fire surfaces, which carry no native `Button` since
/// WP-22-2/F-02.
#[test]
fn standalone_gesture_detector_tap_fires_on_tap_once() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    let _ = app.register_interaction_primitives();
    app.update();

    let taps = Arc::new(AtomicUsize::new(0));
    let tap_counter = Arc::clone(&taps);
    let activated = Arc::new(AtomicUsize::new(0));
    let activated_counter = Arc::clone(&activated);
    let detector = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new()
            .on_tap(move |_entity| {
                tap_counter.fetch_add(1, Ordering::SeqCst);
            })
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.world_mut()
        .entity_mut(detector)
        .observe(move |_event: On<GestureActivated>| {
            activated_counter.fetch_add(1, Ordering::SeqCst);
        });

    app.world_mut().trigger(PointerPress {
        entity: detector,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: bevy::picking::backend::HitData::new(detector, 0.0, None, None),
        count: 1,
    });
    app.world_mut().flush();
    app.world_mut().trigger(PointerClick {
        entity: detector,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: bevy::picking::backend::HitData::new(detector, 0.0, None, None),
        duration: Duration::from_millis(50),
        count: 1,
    });
    app.update();
    assert_eq!(
        taps.load(Ordering::SeqCst),
        1,
        "standalone on_tap must fire exactly once per click"
    );
    assert_eq!(
        activated.load(Ordering::SeqCst),
        1,
        "standalone GestureActivated must fire exactly once per click"
    );
}
