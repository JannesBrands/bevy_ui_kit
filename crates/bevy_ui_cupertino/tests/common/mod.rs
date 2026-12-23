//! Shared headless test harness for the `bevy_ui_cupertino` integration tests:
//! app constructors, deterministic clock stepping, and small
//! entity/component readers.
//!
//! Each integration test crate includes this module with
//! `#[path = "common/mod.rs"] mod common;`, so the helpers compile once per
//! test crate. There is no single Cupertino plugin bundle every file used,
//! so each component group gets its own constructor preserving the exact
//! plugin set and clock setup that file had before the helpers were shared.
//!
//! The plugin-agnostic helpers ([`tick`], [`node`], [`children_of`],
//! [`text_content`], [`component_of`], [`assert_close`], [`px`], the
//! descendant/entity collectors, and the pointer drivers) live in
//! `bevy_ui_foundation::test_support` (feature `test-support`, enabled by
//! this crate's dev-dependency); they are re-exported here so every
//! `common::…` path keeps working. The pointer helpers
//! ([`click_pointer`], [`press_pointer`], [`pointer`], …) are the same
//! plugin-agnostic drivers the MD3 harness re-exports.

use std::time::Duration;

use bevy::MinimalPlugins;
use bevy::app::App;
use bevy::asset::AssetApp as _;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::image::{Image, TextureAtlasLayout};
use bevy::input::InputPlugin;
use bevy::input_focus::{InputDispatchPlugin, InputFocusPlugin};
use bevy::prelude::Node;
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::window::{PrimaryWindow, Window};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;
use bevy_ui_cupertino::{
    CupertinoActionsPlugin, CupertinoButtonState, CupertinoCheckboxState,
    CupertinoContextMenuState, CupertinoFeedbackPlugin, CupertinoFoundationsPlugin,
    CupertinoNavigationPlugin, CupertinoPickersPlugin, CupertinoSelectionPlugin,
    CupertinoTextInputsPlugin, CupertinoWheelState,
};

// Each suite uses only the helpers it needs; the blanket re-export keeps
// every `common::…` path available in every binary.
#[allow(unused_imports)]
pub(crate) use bevy_ui_foundation::test_support::{
    assert_close, children_of, click_pointer, click_pointer_no_press, collect, component_of,
    computed_size, descendants, descendants_with, entities, find_component, find_descendant_with,
    global_centre, hit_data, marker_count, node, pointer, pointer_at, press_pointer, px,
    release_pointer, root, single, text_child, text_content, texts_under, tick,
};

pub(crate) mod shared;

/// Builds the actions app: foundations + actions plugin, frozen zero clock.
pub(crate) fn actions_test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoActionsPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app
}

/// Builds the containment app: foundations + containment plugin, frozen
/// zero clock.
pub(crate) fn containment_test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(bevy_ui_cupertino::CupertinoContainmentPlugin);
    // A zero clock at creation consumes Bevy's first-update zero delta, so
    // the first `tick` after spawning already advances animations.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app
}

/// Builds the navigation app: foundations + navigation plugin, frozen zero
/// clock primed against the empty world.
pub(crate) fn navigation_test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoNavigationPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    // `Time<Virtual>` clamps a single delta to 250 ms by default; the
    // navigation tests advance larger holds in one step.
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    // Prime the `Time<Real>` baseline so every later tick is exact.
    app.update();
    app
}

/// Builds the pickers app: foundations + pickers plugin, frozen zero clock.
///
/// Since WP-3 the pickers plugin guarded-registers
/// `UiFoundationPlugin`, so wheel drags/wheel-input run through the
/// foundation scroll stack; the `MouseWheel` message store is
/// registered here because `MinimalPlugins` carries no input plugin.
pub(crate) fn pickers_test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoPickersPlugin);
    app.add_message::<bevy::input::mouse::MouseWheel>();
    // A zero clock keeps pointer-driven drags from turning into momentum
    // flings; momentum is exercised directly on `CupertinoWheelState`.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app
}

/// Adds visibility propagation, which `MinimalPlugins` lacks.
///
/// Without it every UI row's `InheritedVisibility` stays at its
/// `false` default and native menu focus acquisition
/// (`menu_acquire_focus`, WP-25-7/F-11) can never gather the menu
/// rows — the Md3 harness documents the same requirement. The plugin
/// is pure ECS and headless-safe; its bounds systems only need the
/// two (empty, mesh-free) asset stores a render app registers.
pub(crate) fn add_visibility_propagation(app: &mut App) {
    app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
    app.insert_resource(bevy::asset::Assets::<bevy::mesh::Mesh>::default());
    app.insert_resource(bevy::asset::Assets::<
        bevy::mesh::skinning::SkinnedMeshInverseBindposes,
    >::default());
}

/// Builds the selection app: foundations + selection plugin, frozen zero
/// clock primed against the empty world.
pub(crate) fn selection_test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    add_visibility_propagation(&mut app);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoSelectionPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    // `Time<Virtual>` clamps a single delta to 250 ms by default; the
    // selection tests advance larger holds in one step.
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    // Prime the `Time<Real>` baseline so every later tick is exact.
    app.update();
    app
}

/// Builds a headless app with Bevy's real `UiPlugin` layout in
/// `PostUpdate`, so `ComputedNode` sizes and `UiGlobalTransform`s come
/// from Taffy instead of values faked by the test (ported from the
/// foundation harness's `test_app_with_ui`, plus the Cupertino
/// foundations/selection plugins the selection tests drive).
/// `UiPlugin`'s text/picking/focus systems read the asset, input, and
/// picking stores even for text-free trees, and the empty
/// image/atlas stores are registered like a full app would.
///
/// Only the selection test crate uses the real-layout harness today;
/// the allow keeps the other crates that include this module warning-free.
#[allow(
    dead_code,
    reason = "real-layout harness used by the selection slider test only"
)]
pub(crate) fn test_app_with_ui() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        InputPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        bevy_ui_cupertino::foundation::UiFoundationPlugin,
        CupertinoFoundationsPlugin,
        CupertinoSelectionPlugin,
    ));
    add_visibility_propagation(&mut app);
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    // Prime every system once against the empty world.
    app.update();
    app
}

/// Builds the app shape a real host with `DefaultPlugins` has: input and
/// focused-input dispatch registered, a spawned primary window, and one
/// priming update. `add_plugins` supplies the suite's component plugins
/// (and any extras such as `ButtonPlugin`) in the order that suite
/// registered them historically. Returns the primary window entity.
///
/// The spawned primary window also registers Bevy's `Window` component
/// type, which pointer-event traversal queries need: in a bare
/// `MinimalPlugins` harness that never spawns or queries a `Window`, the
/// traversal fetch fails at the first hop (verified against
/// `bevy_ui_widgets` 0.20.1's own tab tests, which spawn the same
/// window). Real hosts register `Window` through
/// `WindowPlugin`/`DefaultPlugins`, so this is a harness-only concern.
pub(crate) fn bevy_driven_app(add_plugins: impl FnOnce(&mut App)) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins((InputPlugin, InputFocusPlugin, InputDispatchPlugin));
    add_plugins(&mut app);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.update();
    (app, window)
}

/// Builds the text-inputs/feedback app: foundations + both component
/// plugins, frozen zero clock primed against the empty world.
pub(crate) fn text_inputs_test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoTextInputsPlugin);
    app.add_plugins(CupertinoFeedbackPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    // `Time<Virtual>` clamps a single delta to 250 ms by default; the
    // scrollbar and refresh tests advance larger holds in one step.
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    // Prime the `Time<Real>` baseline so every later tick is exact.
    app.update();
    app
}

/// Returns a snapshot of the active theme.
#[must_use]
pub(crate) fn theme(app: &App) -> CupertinoThemeData {
    app.world().resource::<CupertinoThemeData>().clone()
}

/// Spawns a widget under a fresh root node and flushes deferred commands.
pub(crate) fn spawn_widget<T>(
    app: &mut App,
    spawn: impl FnOnce(&mut Commands, Entity, &CupertinoThemeData) -> T,
) -> T {
    let theme = theme(app);
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn(Node::default()).id();
    let result = spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    result
}

/// Reads the press state of a button.
#[must_use]
#[allow(clippy::expect_used)]
pub(crate) fn button_state(app: &App, entity: Entity) -> CupertinoButtonState {
    *app.world()
        .get::<CupertinoButtonState>(entity)
        .expect("button state")
}

/// Reads the context-menu state of `menu`.
#[must_use]
#[allow(clippy::expect_used)]
pub(crate) fn menu_state(app: &App, menu: Entity) -> CupertinoContextMenuState {
    *app.world()
        .get::<CupertinoContextMenuState>(menu)
        .expect("context menu state")
}

/// Returns the checkbox state of `entity`.
#[must_use]
pub(crate) fn checkbox_state(app: &App, entity: Entity) -> CupertinoCheckboxState {
    component_of::<CupertinoCheckboxState>(app, entity)
}

/// Returns the wheel state attached to `entity`.
#[must_use]
#[allow(clippy::expect_used)]
pub(crate) fn wheel(app: &App, entity: Entity) -> &CupertinoWheelState {
    app.world()
        .entity(entity)
        .get::<CupertinoWheelState>()
        .expect("wheel state")
}
