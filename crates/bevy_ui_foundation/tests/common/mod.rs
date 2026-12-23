//! Shared headless test harness for the `bevy_ui_foundation` integration
//! tests: app constructors, deterministic clock stepping, and small
//! entity/component readers.
//!
//! Each integration test crate includes this module with
//! `#[path = "common/mod.rs"] mod common;`, so the helpers compile once per
//! test crate. The constructors preserve, per test file, the exact plugin
//! set that file used before the helpers were shared: [`test_app`] is the
//! plain `MinimalPlugins + UiFoundationPlugin` bundle and
//! [`test_app_with_ui`] is the real-`UiPlugin` layout bundle.
//!
//! The plugin-agnostic helpers ([`tick`], [`node`], [`children_of`],
//! [`text_content`], [`component_of`], [`assert_close`], [`px`], and
//! friends) live in `bevy_ui_foundation::test_support` (feature
//! `test-support`, enabled by this crate's dev-dependency on itself);
//! they are re-exported here so every `common::…` path keeps working.

use std::time::Duration;

use bevy::MinimalPlugins;
use bevy::app::App;
use bevy::asset::AssetApp as _;
use bevy::input::mouse::MouseWheel;
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy_ui_foundation::UiFoundationPlugin;
use bevy_ui_foundation::input::AppInteractionUiExt as _;

// Each suite uses only the helpers it needs; the blanket re-export keeps
// every `common::…` path available in every binary.
#[allow(unused_imports)]
pub(crate) use bevy_ui_foundation::test_support::{
    angle_close, assert_close, assert_point_close, children_of, component_of, computed_size,
    global_centre, node, px, spawn_root, text_content,
};

pub(crate) mod shared;

/// Builds a headless app with `MinimalPlugins` and [`UiFoundationPlugin`].
pub(crate) fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, UiFoundationPlugin));
    app
}

/// Builds a headless app with Bevy's real `UiPlugin` layout in `PostUpdate`,
/// so `ComputedNode` sizes and `UiGlobalTransform`s come from Taffy instead
/// of values faked by the test. `UiPlugin`'s text/picking/focus systems read
/// the asset, input, and picking stores even for text-free trees, and the
/// empty image/atlas stores are registered like a full app would.
pub(crate) fn test_app_with_ui() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        bevy::input::InputPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        UiFoundationPlugin,
    ));
    app.init_asset::<bevy::image::Image>();
    app.init_asset::<bevy::image::TextureAtlasLayout>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    // Prime every system once against the empty world.
    app.update();
    app
}

/// Builds the scroll/virtualization app: [`test_app`] plus the `MouseWheel`
/// message store the wheel system reads, a frozen zero clock (animations
/// only advance through [`tick`]), a 60 s virtual-delta clamp, and one
/// priming update so `Time<Real>` reports the first explicit tick in full.
pub(crate) fn scroll_test_app() -> App {
    let mut app = test_app();
    app.add_message::<MouseWheel>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.update();
    app
}

/// Builds the gesture app: [`test_app`] (whose `UiFoundationPlugin`
/// registers Bevy's `ButtonPlugin` itself — adding it again here would
/// panic as a duplicate unique plugin), the foundation interaction
/// primitives, and a deterministic 100 ms frame step.
pub(crate) fn gesture_test_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, UiFoundationPlugin));
    let _ = app.register_interaction_primitives();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    app
}

/// Advances `app` by exactly `secs` for one frame, then freezes the clock
/// again so later bare `update()` calls see a zero delta.
pub(crate) fn tick(app: &mut App, secs: f32) {
    bevy_ui_foundation::test_support::tick_secs(app, secs);
}
