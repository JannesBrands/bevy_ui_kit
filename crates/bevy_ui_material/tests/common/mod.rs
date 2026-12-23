//! Shared headless-test harness for the Material Design 3 integration suites.
//!
//! Included into each test crate with
//! `#[path = "common/mod.rs"] mod common;` (this directory is not a Cargo
//! target). The deterministic clock is explicit: [`tick`] advances exactly
//! one `ManualDuration` step and then freezes the clock again (see
//! `test_app`). Pointer-driving/event-observing helpers live in the
//! [`input`] submodule and navigation-inspection helpers in [`nav`]; both are
//! re-exported here so `common::click_pointer`-style paths keep working.
//!
//! The plugin-agnostic helpers (clock stepping, entity/component readers,
//! pointer and keyboard drivers, assertion utilities) live in
//! `bevy_ui_foundation::test_support` (feature `test-support`, enabled by
//! this crate's dev-dependency) and are re-exported here; only the
//! MD3-specific helpers (app constructors, theme-bound spawners, state
//! snapshots, token readers) stay in this module. [`component`],
//! [`assert_close`], and [`px`] keep thin local wrappers so their
//! historical names, messages, and `#[track_caller]` locations hold.

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::system::Commands;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::prelude::MinimalPlugins;
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::ui::Node;
use bevy::ui::Val;

use bevy_ui_material::Md3MaterialTapTargetSize;
use bevy_ui_material::Md3Plugin;
use bevy_ui_material::Md3RippleState;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::Md3VisualDensity;
use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::communication::{
    Md3BadgeState, Md3CommunicationPlugin, Md3LoadingIndicatorState, Md3ProgressState,
    Md3TooltipState,
};
use bevy_ui_material::components::containment::{
    Md3ContainmentPlugin, Md3ModalScrim, Md3SheetState,
};
use bevy_ui_material::components::selection::{
    Md3CheckboxState, Md3ChipState, Md3MenuState, Md3RadioGroupState, Md3SliderState,
    Md3SwitchState,
};
use bevy_ui_material::components::text_inputs::{Md3SearchState, Md3TextFieldState};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yPlugin};
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::core::interaction::{Md3InteractionState, Md3TouchGestureState};
use bevy_ui_material::foundations::theme::{
    ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor,
};

mod input;
mod nav;
pub(crate) mod shared;

// Each suite uses only the helpers it needs; the blanket re-export keeps
// every `common::…` path available in every binary.
#[allow(unused_imports)]
pub(crate) use input::{
    click_pointer, click_pointer_no_press, collect, observe_activate,
    observe_carousel_index_changed, observe_dismissed, observe_menu_cancelled, observe_menu_opened,
    observe_selection, observe_text_changed, observe_text_submitted, observe_toggled,
    press_pointer, release_pointer,
};
#[allow(unused_imports)]
pub(crate) use nav::{
    destinations, indicator_left_px, indicator_of, navigation_items, scrims, tab_items,
};
// Plugin-agnostic helpers delegated to the foundation test support.
#[allow(unused_imports)]
pub(crate) use bevy_ui_foundation::test_support::{
    assert_percent, assert_px, children_of, close_enough, color_close, find_text, has_text,
    hit_data, keyboard_input, percent, pointer, pointer_at, press_key, press_key_chord, press_keys,
    press_logical_key, pump, root, settle, spawn_parent, text_content, tick, tick_n, type_text,
    write_key,
};

/// Resolves the painted inner surface of an action root (see
/// `Md3ActionPaintedSurface`, md-buttons WP-2): the pickable root carries
/// only the tap-target footprint, every painted value (background, border,
/// elevation, radius, node geometry) lives on its centred inner child.
/// Entities without the marker resolve to themselves, so non-action
/// widgets (chips, segments) keep their historical addressing.
pub(crate) fn painted_of(app: &App, entity: Entity) -> Entity {
    app.world()
        .get::<bevy_ui_material::Md3ActionPaintedSurface>(entity)
        .map_or(entity, |marker| marker.painted)
}

/// Returns a clone of the *painted* UI node of `entity` (see
/// [`painted_of`]): action tests historically read the painted geometry
/// (padding, minima, width) off the root, which was the painted surface
/// before the WP-2 footprint split.
pub(crate) fn node(app: &App, entity: Entity) -> Node {
    let painted = painted_of(app, entity);
    app.world()
        .get::<Node>(painted)
        .expect("entity should have a Node")
        .clone()
}

/// Returns the column wrapper row under a text-field entity
/// (B25-01). The field's direct children also carry the anchored
/// selection-toolbar portal, so the wrapper is located by its
/// 100 %-width column node rather than by position.
fn text_field_wrapper(app: &App, field: Entity) -> Entity {
    children_of(app, field)
        .into_iter()
        .find(|child| {
            app.world().get::<Node>(*child).is_some_and(|node| {
                node.width == Val::Percent(100.0)
                    && node.flex_direction == bevy::ui::FlexDirection::Column
            })
        })
        .expect("text field wrapper row")
}

/// Returns the decorated container child of a text-field entity
/// (B25-01): the field entity is the column wrapper (constraints,
/// border colour mirrors), its wrapper row's first child is the
/// `Md3TextFieldContainer` shell carrying border/padding/radius,
/// fill, and their theme bindings. The container marker itself is
/// crate-private, so tests locate the shell structurally.
pub(crate) fn text_field_container(app: &App, field: Entity) -> Entity {
    let wrapper = text_field_wrapper(app, field);
    children_of(app, wrapper)
        .into_iter()
        .next()
        .expect("text field container")
}

/// Builds a headless app (`MinimalPlugins` + `Md3Plugin`) whose clock is
/// frozen at zero duration: `app.update()` alone never advances animations,
/// only [`tick`] / [`pump`] move time.
pub(crate) fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    // `MinimalPlugins` lacks the camera/visibility plugins a full app
    // gets from `DefaultPlugins`; without propagation every UI row's
    // `InheritedVisibility` stays at its `false` default and native
    // menu focus acquisition (`menu_acquire_focus`) can never gather
    // the rows (WP-A01). The plugin is pure ECS and headless-safe; its
    // bounds systems only need the two (empty, mesh-free) asset stores
    // a render app registers, inserted directly to keep this harness
    // asset-server-free.
    app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
    app.insert_resource(bevy::asset::Assets::<bevy::mesh::Mesh>::default());
    app.insert_resource(bevy::asset::Assets::<
        bevy::mesh::skinning::SkinnedMeshInverseBindposes,
    >::default());
    app.add_plugins(Md3Plugin);
    pin_standard_density_theme(&mut app);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app
}

/// Pins the pre-WP-3 standard-density theme for the integration suites.
///
/// WP-3 made `Md3Theme::default()` platform-adaptive (compact +
/// shrink-wrap on desktop, like Flutter's `ThemeData`). The geometry
/// suites below pin Flutter's standard-density sizes, so the harness
/// pins `STANDARD` density + padded tap target explicitly — independent
/// of the host platform. Suites that exercise density itself override
/// the theme resource after construction (see `a11y_rtl_and_touch` and
/// `runtime_actions::common_buttons::compact_density_…`).
pub(crate) fn pin_standard_density_theme(app: &mut App) {
    let mut theme = Md3Theme::default();
    theme.visual_density = Md3VisualDensity::STANDARD;
    theme.material_tap_target_size = Md3MaterialTapTargetSize::Padded;
    app.insert_resource(theme);
}

/// Builds a deterministic app whose clock advances by `step` on *every*
/// `update()` (the persistent-step pattern the containment suite uses).
pub(crate) fn test_app_with_step(step: Duration) -> App {
    let mut app = test_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
    app
}

/// Deterministic app plus the accessibility plugin (guarded, as before).
pub(crate) fn test_app_with_a11y() -> App {
    let mut app = test_app();
    if !app.is_plugin_added::<Md3A11yPlugin>() {
        app.add_plugins(Md3A11yPlugin);
    }
    app
}

/// Deterministic app plus the communication plugin (guarded, as before).
pub(crate) fn test_app_with_communication() -> App {
    let mut app = test_app();
    if !app.is_plugin_added::<Md3CommunicationPlugin>() {
        app.add_plugins(Md3CommunicationPlugin);
    }
    app
}

/// Builds a headless app with Bevy's real `UiPlugin` layout in `PostUpdate`
/// (port of the foundation suite's `test_app_with_ui`), so `ComputedNode`
/// sizes and `UiGlobalTransform`s come from Taffy instead of faked values.
/// `UiPlugin`'s text/picking/focus systems read the asset, input, and
/// picking stores even for text-free trees, and the empty image/atlas
/// stores are registered like a full app would. The clock stays frozen at
/// zero duration (one priming update primes the real-clock baseline), so
/// layout is real while animation time remains test-controlled.
pub(crate) fn test_app_with_ui() -> App {
    use bevy::asset::AssetApp as _;
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        // Same WP-A01 harness note as `test_app`: propagation needs the
        // two mesh asset stores (inserted below via `init_asset`).
        bevy::camera::visibility::VisibilityPlugin,
        bevy::asset::AssetPlugin::default(),
        bevy::input::InputPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        Md3Plugin,
    ));
    pin_standard_density_theme(&mut app);
    app.init_asset::<bevy::image::Image>();
    app.init_asset::<bevy::image::TextureAtlasLayout>();
    app.init_asset::<bevy::mesh::Mesh>();
    app.init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    // Prime every system once against the empty world.
    app.update();
    app
}

/// Deterministic app with a real `ButtonInput<KeyCode>` buffer for the
/// keyboard-traversal tests (the a11y system tolerates a missing buffer, but
/// those tests need to press keys through it).
pub(crate) fn test_app_with_keyboard() -> App {
    let mut app = test_app();
    app.init_resource::<ButtonInput<KeyCode>>();
    app
}

/// Deterministic app for suites that jump the clock by more than the
/// default 250 ms virtual clamp: raises `Time<Virtual>`'s max delta and
/// primes the real-clock baseline with one zero-duration update, so every
/// following [`pump`] is exact.
pub(crate) fn test_app_with_raised_clamp() -> App {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.update();
    app
}

/// Deterministic containment app: a persistent-step clock plus the
/// containment plugin (guarded, as before).
pub(crate) fn test_app_containment(step: Duration) -> App {
    let mut app = test_app_with_step(step);
    if !app.is_plugin_added::<Md3ContainmentPlugin>() {
        app.add_plugins(Md3ContainmentPlugin);
    }
    app
}

/// Returns a snapshot (clone) of the active theme.
pub(crate) fn current_theme(app: &App) -> Md3Theme {
    app.world().resource::<Md3Theme>().clone()
}

/// Spawns a builder-produced widget under a fresh root node and flushes the
/// deferred commands (no frame is run).
pub(crate) fn spawn_ui(
    app: &mut App,
    spawn: impl FnOnce(&mut ChildSpawnerCommands<'_>, &Md3Theme) -> Entity,
) -> Entity {
    let theme = current_theme(app);
    let mut entity = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        commands.entity(parent).with_children(|children| {
            entity = spawn(children, &theme);
        });
    }
    app.world_mut().flush();
    entity
}

/// Like [`spawn_ui`], then runs one frame.
pub(crate) fn spawn_ui_frame(
    app: &mut App,
    spawn: impl FnOnce(&mut ChildSpawnerCommands<'_>, &Md3Theme) -> Entity,
) -> Entity {
    let entity = spawn_ui(app, spawn);
    app.update();
    entity
}

/// Spawns a root node, runs `spawn` for its children, runs one frame, and
/// returns the root.
pub(crate) fn spawn_tree(
    app: &mut App,
    spawn: impl FnOnce(&mut ChildSpawnerCommands<'_>),
) -> Entity {
    let root = {
        let mut commands = app.world_mut().commands();
        let root = commands.spawn(Node::default()).id();
        commands.entity(root).with_children(spawn);
        root
    };
    app.update();
    root
}

/// Like [`spawn_tree`], but `spawn` also receives the active theme and
/// returns nothing (the `layout_geometry` shape).
pub(crate) fn spawn_tree_with_theme(
    app: &mut App,
    spawn: impl FnOnce(&mut ChildSpawnerCommands<'_>, &Md3Theme),
) -> Entity {
    let theme = current_theme(app);
    let root = {
        let mut commands = app.world_mut().commands();
        let root = commands.spawn(Node::default()).id();
        commands
            .entity(root)
            .with_children(|parent| spawn(parent, &theme));
        root
    };
    app.update();
    root
}

/// Spawns `widget` under a fresh `Node` parent and flushes deferred commands
/// (no frame is run; the `runtime_communication` shape).
pub(crate) fn spawn_widget(
    app: &mut App,
    widget: impl FnOnce(&mut Commands<'_, '_>, Entity, &Md3Theme) -> Entity,
) -> Entity {
    let theme = current_theme(app);
    let parent = app.world_mut().spawn(Node::default()).id();
    let entity = {
        let mut commands = app.world_mut().commands();
        widget(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    entity
}

/// Like [`spawn_widget`], then runs one frame (the
/// `flutter_parity_communication` shape).
pub(crate) fn spawn_widget_frame(
    app: &mut App,
    widget: impl FnOnce(&mut Commands<'_, '_>, Entity, &Md3Theme) -> Entity,
) -> Entity {
    let entity = spawn_widget(app, widget);
    app.update();
    entity
}

/// Returns a clone of component `T` on `entity`.
pub(crate) fn component<T: Component + Clone>(app: &App, entity: Entity) -> T {
    bevy_ui_foundation::test_support::component_of(app, entity)
}

/// Triggers the semantic `Activate` event and runs one frame.
pub(crate) fn activate(app: &mut App, entity: Entity) {
    app.world_mut().trigger(Activate { entity });
    app.update();
}

/// Asserts `actual` is within `tol` of `expected`.
#[track_caller]
pub(crate) fn assert_close(actual: f32, expected: f32, tol: f32, msg: &str) {
    assert!(
        close_enough(actual, expected, tol),
        "{msg}: expected {expected} +/- {tol}, got {actual}"
    );
}

/// Extracts the numeric payload of a `Val::Px`.
#[track_caller]
pub(crate) fn px(val: Val) -> f32 {
    bevy_ui_foundation::test_support::px(val)
}

/// Returns the modal scrim that targets `target`.
pub(crate) fn scrim_for(app: &mut App, target: Entity) -> Entity {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Md3ModalScrim)>();
    let world = &*world;
    query
        .iter(world)
        .find_map(|(entity, scrim)| (scrim.target == target).then_some(entity))
        .expect("modal scrim for target")
}

/// Returns a snapshot of the checkbox state of `entity`.
pub(crate) fn checkbox_state(app: &App, entity: Entity) -> Md3CheckboxState {
    component(app, entity)
}

/// Returns a snapshot of the switch state of `entity`.
pub(crate) fn switch_state(app: &App, entity: Entity) -> Md3SwitchState {
    component(app, entity)
}

/// Returns a snapshot of the chip state of `entity`.
pub(crate) fn chip_state(app: &App, entity: Entity) -> Md3ChipState {
    component(app, entity)
}

/// Returns a snapshot of the slider state of `entity`.
pub(crate) fn slider_state(app: &App, entity: Entity) -> Md3SliderState {
    component(app, entity)
}

/// Returns a snapshot of the radio-group state of `entity`.
pub(crate) fn radio_state(app: &App, entity: Entity) -> Md3RadioGroupState {
    component(app, entity)
}

/// Returns a snapshot of the menu state of `entity`.
pub(crate) fn menu_state(app: &App, entity: Entity) -> Md3MenuState {
    component(app, entity)
}

/// Returns a snapshot of the progress-indicator state of `entity`.
pub(crate) fn progress_state(app: &App, entity: Entity) -> Md3ProgressState {
    component(app, entity)
}

/// Returns a snapshot of the loading-indicator state of `entity`.
pub(crate) fn loading_state(app: &App, entity: Entity) -> Md3LoadingIndicatorState {
    component(app, entity)
}

/// Returns a snapshot of the badge state of `entity`.
pub(crate) fn badge_state(app: &App, entity: Entity) -> Md3BadgeState {
    component(app, entity)
}

/// Returns a snapshot of the tooltip state of `entity`.
pub(crate) fn tooltip_state(app: &App, entity: Entity) -> Md3TooltipState {
    component(app, entity)
}

/// Returns a copy of the sheet state of `entity`.
pub(crate) fn sheet_state(app: &App, entity: Entity) -> Md3SheetState {
    component(app, entity)
}

/// Returns a snapshot of the text-field state of `entity`.
pub(crate) fn field_state(app: &App, entity: Entity) -> Md3TextFieldState {
    component(app, entity)
}

/// Returns a snapshot of the search state of `entity`.
pub(crate) fn search_state(app: &App, entity: Entity) -> Md3SearchState {
    component(app, entity)
}

/// Returns a copy of the interaction state of `entity`.
pub(crate) fn interaction(app: &App, entity: Entity) -> Md3InteractionState {
    component(app, entity)
}

/// Returns a copy of the touch-gesture state of `entity`.
pub(crate) fn gesture(app: &App, entity: Entity) -> Md3TouchGestureState {
    component(app, entity)
}

/// Returns a copy of the ripple state of `entity`.
pub(crate) fn ripple(app: &App, entity: Entity) -> Md3RippleState {
    component(app, entity)
}

/// Returns a snapshot of the accessibility metadata of `entity`.
pub(crate) fn a11y_meta(app: &App, entity: Entity) -> Md3A11yMeta {
    component(app, entity)
}

/// Returns the background token bound to the painted surface of `entity`
/// (see [`painted_of`]), if any.
pub(crate) fn background_token(app: &App, entity: Entity) -> Option<SemanticToken> {
    let painted = painted_of(app, entity);
    app.world()
        .get::<ThemeBackgroundColor>(painted)
        .map(|c| c.0)
}

/// Returns the text token bound to `entity`, if any.
pub(crate) fn text_token(app: &App, entity: Entity) -> Option<SemanticToken> {
    app.world().get::<ThemeTextColor>(entity).map(|c| c.0)
}

/// Returns the border token bound to the painted surface of `entity`
/// (see [`painted_of`]), if any.
pub(crate) fn border_token(app: &App, entity: Entity) -> Option<SemanticToken> {
    let painted = painted_of(app, entity);
    app.world().get::<ThemeBorderColor>(painted).map(|c| c.0)
}

/// Installs the bundled Inter font for all text, so that a test with a
/// real layout shapes glyphs. The registry needs it too: the typography
/// sync binds its handles, whose files are not loaded in tests.
pub(crate) fn install_test_font(app: &mut App) {
    use bevy::asset::{AssetId, Assets};
    use bevy::text::Font;
    use bevy_ui_material::core::assets::{Md3FontFamily, Md3FontRegistry};

    let font =
        Font::from_bytes(include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec());
    let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
    let _ = fonts.insert(AssetId::default(), font.clone());
    let inter = fonts.add(font);
    let family = Md3FontFamily::new()
        .with_regular(inter.clone())
        .with_medium(inter.clone())
        .with_bold(inter.clone());
    app.insert_resource(bevy_ui_material::Md3TextFontOverride::new(inter));
    app.insert_resource(
        Md3FontRegistry::new()
            .with_plain(family.clone())
            .with_brand(family),
    );
}
