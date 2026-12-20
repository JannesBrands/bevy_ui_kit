//! Directional (arrow-key) navigation wiring (WP-22-9/F-08).
//!
//! Flutter has one directional authority: `FocusNode.focusInDirection`
//! (`focus_manager.dart:1256`) delegates to the traversal policy's
//! `inDirection` (`focus_traversal.dart:2522` directional action; the
//! geometric pick lives in the `DirectionalFocusTraversalPolicyMixin`
//! band sorts), bound to the arrow keys by default. Bevy's mirror is
//! `bevy_ui::AutoDirectionalNavigator`: a manual
//! `DirectionalNavigationMap` edge wins, otherwise the best geometric
//! candidate among the `AutoDirectionalNavigation` entities is picked
//! live (`bevy_ui`'s `auto_directional_navigation`). Upstream registers
//! no observer for the arrow keys — the map/config resources are all
//! `DirectionalNavigationPlugin` builds — so this module is the one
//! production caller:
//!
//! * [`sync_directional_navigation_map_system`] feeds the map: it
//!   collects the directional stops — every `AutoDirectionalNavigation`
//!   entity plus every `TabIndex >= 0` focus stop (WP-28-1/F-39, so
//!   checkboxes, switches, radios, sliders, text fields, search bars,
//!   and the Cupertino families traverse geometrically without a
//!   per-widget marker; negative `TabIndex` non-traversable stops stay
//!   out) (visible, non-empty, grouped by their propagated target camera —
//!   entities without one form a single flat group, the headless/manual-
//!   geometry shape) into `FocusableArea`s exactly like upstream's
//!   navigator bounds conversion, and calls upstream's
//!   `auto_generate_navigation_edges` per camera group. Manual edges
//!   (host- or widget-inserted `Set`/`Blocked` entries, e.g. the Md3
//!   segmented-button edges) are preserved because generation skips
//!   octants that already carry one. The edges the feed itself added
//!   are tracked in system-local state and reset to `Auto` before a
//!   rebuild triggered by a geometry/membership/config change, so a
//!   moved widget never keeps a stale generated edge — while a host
//!   overwrite of a generated edge (a different target than the
//!   tracked one) survives the rebuild and becomes manual.
//! * [`handle_focus_directional_system`] consumes arrow presses
//!   (message-routed like the tab polling traversal, with bare
//!   `ButtonInput` edges synthesized headlessly). Tier 1 delegates to
//!   `AutoDirectionalNavigator` when the native stack is present
//!   ([`NativeDirectionalNavigationActive`] not explicitly `false` and
//!   the navigator's resources resolvable): manual map edges —
//!   fed ones included — win inside upstream, then the live
//!   geometric candidate; a `Blocked` result is terminal. Tier 2 is
//!   the string scope's geometric pick
//!   ([`FocusScopeState::focus_in_direction`], Flutter's band sorts
//!   over the synced rects) for bound [`super::FocusSurface`]
//!   entities, whose unmarked roots the navigator cannot originate
//!   from; the resulting ID is published to `InputFocus` in the same
//!   pass (the mirror already ran earlier in the registered chain).
//!   A press either tier handled (a move, a block, or a scope
//!   decision at the edge) is recorded in [`FocusKeyFrameState`], the
//!   shared frame state the design crates' keyboard systems consult,
//!   so a press is never stepped twice across foundation and
//!   Md3/Cupertino passes; symmetrically this system stands down for
//!   arrows those passes (or a focus handler / consuming shortcut on
//!   the dispatch bubble) already recorded. Direction mapping here is
//!   physical (`ArrowRight` = [`FocusDirection::Right`]), matching
//!   Flutter's rect-based sorts; the design crates keep their
//!   reading-order mirroring for their own group navigation.
//!
//! Registered by [`super::AppInteractionUiExt::register_interaction_primitives`]:
//! the feed first in the focus chain, the arrow pass after the
//! focus-key/shortcut passes (so their frame marks are fresh in both
//! the dispatch and polling shapes) and before overlay escape. This
//! module is deliberately design-agnostic: it reads no crate-specific
//! resources, so Md3/Cupertino hosts get the same arrow behaviour as
//! foundation-only hosts.

use super::focus::{FocusDirection, FocusScopeState};
use super::focus_keys::{FocusKeyFrameState, collect_pressed_key_events};
use super::focus_navigation::NativeDirectionalNavigationActive;
use super::focus_surface::FocusEntityMap;
use bevy::camera::visibility::InheritedVisibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::message::MessageReader;
use bevy::ecs::query::{Or, With};
use bevy::ecs::system::{Local, Query, Res, ResMut};
use bevy::input::ButtonInput;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::FocusCause;
use bevy::input_focus::directional_navigation::{
    AutoNavigationConfig, DirectionalNavigationError, DirectionalNavigationMap, FocusableArea,
    NavNeighbor, NavNeighbors, auto_generate_navigation_edges,
};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::CompassOctant;
use bevy::prelude::Vec2;
use bevy::ui::auto_directional_navigation::{AutoDirectionalNavigation, AutoDirectionalNavigator};
use bevy::ui::{ComputedNode, ComputedUiTargetCamera, UiGlobalTransform};
use std::collections::HashMap;

/// One fed node's identity for the feed's change snapshot: entity,
/// target camera, and the bit patterns of its centre/size (bits, so a
/// `NaN` rect compares stable instead of rebuilding every frame).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FeedSnapshotEntry {
    entity: Entity,
    camera: Option<Entity>,
    position_bits: (u32, u32),
    size_bits: (u32, u32),
}

/// Feed scratch state: the last snapshot/config that triggered a
/// rebuild and the edges that rebuild added, so the next rebuild can
/// reset exactly its own output (see the module docs).
#[derive(Debug, Default)]
pub(super) struct DirectionalFeedState {
    snapshot: Vec<FeedSnapshotEntry>,
    config: Option<AutoNavigationConfig>,
    generated: Vec<(Entity, CompassOctant, Entity)>,
}

/// Rotated bounds of a scaled node size — the same conversion
/// upstream's navigator applies when it builds `FocusableArea`s, so
/// fed edges and live picks agree on rotated widgets.
fn rotated_bounds(size: Vec2, rotation: f32) -> Vec2 {
    if rotation == 0.0 {
        return size;
    }
    let cos_r = rotation.cos().abs();
    let sin_r = rotation.sin().abs();
    Vec2::new(
        size.y.mul_add(sin_r, size.x * cos_r),
        size.y.mul_add(cos_r, size.x * sin_r),
    )
}

/// Feeds `auto_generate_navigation_edges` output for every directional
/// stop into the [`DirectionalNavigationMap`] (WP-22-9/F-08,
/// WP-28-1/F-39).
///
/// Stops are `AutoDirectionalNavigation`-marked entities and every
/// `TabIndex >= 0` stop without a marker.
///
/// Probe-gated like the tab engine (WP-22-1/F-01): while
/// [`NativeDirectionalNavigationActive`] is explicitly `false` the
/// feed stands down; an absent probe (system registered standalone)
/// leaves the resource checks in charge. Missing map/config resources
/// are a no-op. Rebuilds run only when the marked set's geometry
/// (centre, size, target camera), membership, or the
/// `AutoNavigationConfig` changed since the last rebuild — idle
/// frames never touch the map.
#[allow(
    clippy::redundant_pub_crate,
    reason = "re-exported through the input module like the sibling focus systems; the private module alone does not surface it there"
)]
#[allow(
    private_interfaces,
    reason = "the Local feed state is a crate-private scratch type of this registered system, like the Md3 keyboard probes"
)]
pub fn sync_directional_navigation_map_system(
    probe: Option<Res<NativeDirectionalNavigationActive>>,
    mut map: Option<ResMut<DirectionalNavigationMap>>,
    config: Option<Res<AutoNavigationConfig>>,
    nodes: Query<
        (
            Entity,
            &ComputedUiTargetCamera,
            &ComputedNode,
            &UiGlobalTransform,
            &InheritedVisibility,
            Option<&AutoDirectionalNavigation>,
            Option<&TabIndex>,
        ),
        Or<(With<AutoDirectionalNavigation>, With<TabIndex>)>,
    >,
    mut state: Local<DirectionalFeedState>,
) {
    if probe.is_some_and(|probe| !probe.0) {
        return;
    }
    let (Some(map), Some(config)) = (map.as_deref_mut(), config.as_deref()) else {
        return;
    };
    // Collect this frame's areas grouped by target camera, mirroring
    // upstream's bounds conversion (hidden/zero-size nodes skipped).
    let mut snapshot: Vec<FeedSnapshotEntry> = Vec::new();
    let mut groups: Vec<(Option<Entity>, Vec<FocusableArea>)> = Vec::new();
    for (entity, target_camera, computed, transform, visibility, marker, tab_index) in &nodes {
        // WP-28-1/F-39: all sequential focus stops participate in the
        // geometric traversal, not only explicitly marked roots.
        // Negative `TabIndex` values are Flutter's non-traversable
        // (`skipTraversal`) stops and stay out unless a host marked the
        // entity explicitly.
        if marker.is_none() && tab_index.is_none_or(|index| index.0 < 0) {
            continue;
        }
        if computed.is_empty() || !visibility.get() {
            continue;
        }
        let camera = target_camera.get();
        let inverse = computed.inverse_scale_factor();
        let (scale, rotation, translation) = transform.to_scale_angle_translation();
        let position = translation * inverse;
        let size = rotated_bounds(computed.size() * inverse * scale, rotation);
        snapshot.push(FeedSnapshotEntry {
            entity,
            camera,
            position_bits: (position.x.to_bits(), position.y.to_bits()),
            size_bits: (size.x.to_bits(), size.y.to_bits()),
        });
        let area = FocusableArea {
            entity,
            position,
            size,
        };
        match groups
            .iter_mut()
            .find(|(group_camera, _)| *group_camera == camera)
        {
            Some((_, areas)) => areas.push(area),
            None => groups.push((camera, vec![area])),
        }
    }
    snapshot.sort_by_key(|entry| entry.entity.to_bits());
    let config_unchanged = state
        .config
        .as_ref()
        .is_some_and(|previous| previous == config);
    if snapshot == state.snapshot && config_unchanged {
        return;
    }
    // Reset only the edges the previous rebuild generated, and only
    // where the map still holds exactly that generated target: a host
    // overwrite (manual edge) or block inserted since then survives.
    for (source, octant, target) in state.generated.drain(..) {
        if map.get_neighbor(source, octant) == NavNeighbor::Set(target)
            && let Some(neighbors) = map.neighbors.get_mut(&source)
        {
            neighbors.neighbors[octant.to_index()] = NavNeighbor::Auto;
        }
    }
    // Neighbours before generation, per source entity, so the diff
    // below records exactly the newly generated edges as tracked.
    let mut before: HashMap<Entity, NavNeighbors> = HashMap::new();
    for area in groups.iter().flat_map(|(_, areas)| areas) {
        if let Some(neighbors) = map.get_neighbors(area.entity) {
            before.insert(area.entity, neighbors.clone());
        }
    }
    for (_, areas) in &groups {
        auto_generate_navigation_edges(map, areas, config);
    }
    for area in groups.iter().flat_map(|(_, areas)| areas) {
        let prior = before.get(&area.entity);
        if let Some(neighbors) = map.get_neighbors(area.entity) {
            for octant_index in 0..neighbors.neighbors.len() {
                let Some(octant) = CompassOctant::from_index(octant_index) else {
                    continue;
                };
                let now = neighbors.get(octant);
                let was = prior.map_or(NavNeighbor::Auto, |prior| prior.get(octant));
                if was != now
                    && let NavNeighbor::Set(target) = now
                {
                    state.generated.push((area.entity, octant, target));
                }
            }
        }
    }
    state.snapshot = snapshot;
    state.config = Some(config.clone());
}

/// Maps an arrow key to the physical [`FocusDirection`] of
/// [`FocusScopeState::focus_in_direction`] — Flutter's rect-based
/// directional sorts are physical (`focus_traversal.dart:874-898`).
const fn arrow_focus_direction(key: KeyCode) -> Option<FocusDirection> {
    match key {
        KeyCode::ArrowUp => Some(FocusDirection::Up),
        KeyCode::ArrowDown => Some(FocusDirection::Down),
        KeyCode::ArrowLeft => Some(FocusDirection::Left),
        KeyCode::ArrowRight => Some(FocusDirection::Right),
        _ => None,
    }
}

/// Maps an arrow key to the physical [`CompassOctant`] upstream's
/// navigator expects (east is screen-right in UI coordinates).
const fn arrow_octant(key: KeyCode) -> Option<CompassOctant> {
    match arrow_focus_direction(key) {
        Some(FocusDirection::Up) => Some(CompassOctant::North),
        Some(FocusDirection::Down) => Some(CompassOctant::South),
        Some(FocusDirection::Left) => Some(CompassOctant::West),
        Some(FocusDirection::Right) => Some(CompassOctant::East),
        None => None,
    }
}

/// Arrow-key consumption pass (WP-22-9/F-08).
///
/// Tier 1 delegates to `AutoDirectionalNavigator`, tier 2 to the
/// string scope's `focus_in_direction` for bound surfaces; see the
/// module docs for the tier order, the frame-state consumption
/// contract, and the registration slot.
///
/// Message-routed like [`super::handle_focus_traversal_system`]:
/// pressed `KeyboardInput` events drive the pass, with bare
/// `ButtonInput` press edges synthesized in headless shapes with no
/// message this frame. Tolerant of every missing resource: without
/// `InputFocus`/map/config the navigator param is `None` and only the
/// scope tier can run; without a scope/map only the navigator tier.
#[allow(
    clippy::redundant_pub_crate,
    reason = "re-exported through the input module like the sibling focus systems; the private module alone does not surface it there"
)]
pub fn handle_focus_directional_system(
    mut messages: Option<MessageReader<KeyboardInput>>,
    keyboard: Option<Res<ButtonInput<KeyCode>>>,
    mut scope: Option<ResMut<FocusScopeState>>,
    map: Option<Res<FocusEntityMap>>,
    probe: Option<Res<NativeDirectionalNavigationActive>>,
    mut frame: Option<ResMut<FocusKeyFrameState>>,
    mut navigator: Option<AutoDirectionalNavigator<'_, '_>>,
) {
    let events = collect_pressed_key_events(&mut messages, keyboard.as_deref());
    let mut arrow_keys: Vec<KeyCode> = Vec::new();
    for event in &events {
        if arrow_octant(event.key_code).is_some() {
            arrow_keys.push(event.key_code);
        }
    }
    if arrow_keys.is_empty() {
        return;
    }
    // The navigator tier stands down only on an explicitly-off probe;
    // an absent probe leaves resource presence in charge (standalone
    // registration), mirroring the tab-rank sync's gate.
    let navigator_live = probe.is_none_or(|probe| probe.0);
    for key in arrow_keys {
        // A handler, a consuming shortcut, or an earlier keyboard
        // pass this frame already owned the press (the shared frame
        // state — no per-widget guard).
        if frame
            .as_deref()
            .is_some_and(|frame| frame.stops(key) || frame.shortcut_consumed(key))
        {
            continue;
        }
        let (Some(direction), Some(octant)) = (arrow_focus_direction(key), arrow_octant(key))
        else {
            continue;
        };
        if let Some(scope) = scope.as_deref_mut() {
            // Keyboard traversal shows the indicator (Flutter switches
            // the highlight mode on the key event itself).
            scope.focus_visible = true;
        }
        let mut handled = false;
        // Tier 1: upstream navigator (manual/fed map edges first,
        // then the live geometric candidate). `Blocked` is terminal:
        // an explicit block is a navigation result, not a miss.
        if navigator_live && let Some(navigator) = navigator.as_mut() {
            match navigator.navigate(octant) {
                Ok(_) | Err(DirectionalNavigationError::BlockedNavigation { .. }) => {
                    handled = true;
                }
                Err(
                    DirectionalNavigationError::NoNeighborInDirection { .. }
                    | DirectionalNavigationError::NoFocus,
                ) => {}
            }
        }
        // Tier 2: the string scope's geometric pick, only when the
        // current focus is actually a bound surface — an unbound
        // widget's arrow press (a slider, a text caret) must never be
        // stolen into the scope. In scope-only headless shapes (no
        // `InputFocus` yet) the scope's own focused ID is the origin.
        if !handled && let (Some(scope), Some(map)) = (scope.as_deref_mut(), map.as_deref()) {
            let scope_entity = scope.focused_id().and_then(|id| map.entity_of(id));
            let bound = navigator
                .as_mut()
                .and_then(AutoDirectionalNavigator::input_focus)
                .map_or_else(
                    || scope_entity.is_some(),
                    |current| scope_entity == Some(current),
                );
            if bound {
                let _ = scope.focus_in_direction(direction);
                // Publish in the same pass: the mirror already ran
                // earlier in the registered chain. The navigator owns
                // `InputFocus` here (its absence means no such
                // resource to publish to; the mirror follows next
                // frame in that shape).
                if let Some(navigator) = navigator.as_mut() {
                    match scope.focused_id().and_then(|id| map.entity_of(id)) {
                        Some(entity) => {
                            navigator
                                .manual_directional_navigation
                                .focus
                                .set(entity, FocusCause::Navigated);
                        }
                        None => navigator.manual_directional_navigation.focus.clear(),
                    }
                }
                handled = true;
            }
        }
        if handled && let Some(frame) = frame.as_deref_mut() {
            frame.mark_stopped(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        arrow_focus_direction, arrow_octant, handle_focus_directional_system,
        sync_directional_navigation_map_system,
    };
    use crate::core::IntoUiElement;
    use crate::input::focus_surface::FocusSurface;
    use crate::input::{FocusDirection, FocusScopeState, NativeDirectionalNavigationActive};
    use bevy::app::App;
    use bevy::camera::visibility::InheritedVisibility;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use bevy::input::{ButtonInput, ButtonState};
    use bevy::input_focus::directional_navigation::DirectionalNavigationPlugin;
    use bevy::input_focus::{FocusCause, InputFocus};
    use bevy::math::CompassOctant;
    use bevy::prelude::{MinimalPlugins, Vec2};
    use bevy::ui::auto_directional_navigation::AutoDirectionalNavigation;
    use bevy::ui::{ComputedNode, ComputedUiTargetCamera, UiGlobalTransform};
    use bevy::window::{PrimaryWindow, Window};

    /// Writes one keyboard message and runs one frame.
    #[allow(
        clippy::expect_used,
        reason = "test helper asserts the InputPlugin message store exists"
    )]
    fn send_key(app: &mut App, window: Entity, key_code: KeyCode, state: ButtonState) {
        let logical_key = match key_code {
            KeyCode::ArrowUp => Key::ArrowUp,
            KeyCode::ArrowDown => Key::ArrowDown,
            KeyCode::ArrowLeft => Key::ArrowLeft,
            KeyCode::ArrowRight => Key::ArrowRight,
            _ => Key::Tab,
        };
        app.world_mut()
            .write_message(KeyboardInput {
                key_code,
                logical_key,
                state,
                text: None,
                repeat: false,
                window,
            })
            .expect("keyboard message store registered by InputPlugin");
        app.update();
    }

    /// One full key tap (release first so edges re-fire).
    fn tap_key(app: &mut App, window: Entity, key_code: KeyCode) {
        send_key(app, window, key_code, ButtonState::Released);
        send_key(app, window, key_code, ButtonState::Pressed);
    }

    /// One marked node faked at `center` with the given `size`
    /// (headless geometry: no `UiPlugin` layout pass runs).
    fn marked_node(app: &mut App, center: Vec2, size: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                AutoDirectionalNavigation::default(),
                ComputedUiTargetCamera::default(),
                ComputedNode {
                    size,
                    ..ComputedNode::default()
                },
                UiGlobalTransform::from_translation(center),
                InheritedVisibility::VISIBLE,
            ))
            .id()
    }

    /// 2×2 grid in upstream's `auto_generate_navigation_edges` test
    /// geometry (centres at the four corners): the fed map carries
    /// the same neighbours upstream asserts there — East/West along
    /// rows, South/North along columns, `SouthEast` diagonal — and a
    /// manual edge inserted before a rebuild survives it, while a
    /// moved node gets fresh generated edges (no stale Set).
    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on the fed navigation map"
    )]
    fn feed_populates_map_preserves_manual_edges_and_rebuilds_on_move() {
        use bevy::input_focus::directional_navigation::{DirectionalNavigationMap, NavNeighbor};

        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::input::InputPlugin,
            DirectionalNavigationPlugin,
            crate::UiFoundationPlugin,
        ));
        let size = Vec2::new(50.0, 50.0);
        let top_left = marked_node(&mut app, Vec2::new(25.0, 25.0), size);
        let top_right = marked_node(&mut app, Vec2::new(125.0, 25.0), size);
        let bottom_left = marked_node(&mut app, Vec2::new(25.0, 125.0), size);
        let bottom_right = marked_node(&mut app, Vec2::new(125.0, 125.0), size);
        app.update();
        assert_eq!(
            app.world().resource::<NativeDirectionalNavigationActive>(),
            &NativeDirectionalNavigationActive(true),
            "the directional plugin latched the probe on"
        );

        let map = app.world().resource::<DirectionalNavigationMap>();
        assert_eq!(
            map.get_neighbor(top_left, CompassOctant::East),
            NavNeighbor::Set(top_right),
            "fed East edge matches upstream's grid expectation"
        );
        assert_eq!(
            map.get_neighbor(top_left, CompassOctant::South),
            NavNeighbor::Set(bottom_left),
            "fed South edge matches upstream's grid expectation"
        );
        assert_eq!(
            map.get_neighbor(top_left, CompassOctant::SouthEast),
            NavNeighbor::Set(bottom_right),
            "fed diagonal edge matches upstream's grid expectation"
        );
        assert_eq!(
            map.get_neighbor(bottom_right, CompassOctant::North),
            NavNeighbor::Set(top_right),
        );
        assert_eq!(
            map.get_neighbor(bottom_right, CompassOctant::West),
            NavNeighbor::Set(bottom_left),
        );

        // Manual override: a host edge inserted after the feed must
        // survive the rebuild a geometry change triggers (move the
        // top-right node far east so the rebuild really runs).
        app.world_mut()
            .resource_mut::<DirectionalNavigationMap>()
            .add_edge(top_left, bottom_right, CompassOctant::East);
        app.world_mut()
            .entity_mut(top_right)
            .insert(UiGlobalTransform::from_translation(Vec2::new(400.0, 25.0)));
        app.update();
        let map = app.world().resource::<DirectionalNavigationMap>();
        assert_eq!(
            map.get_neighbor(top_left, CompassOctant::East),
            NavNeighbor::Set(bottom_right),
            "manual edge overrides the generated one across rebuilds"
        );
        assert_eq!(
            map.get_neighbor(bottom_left, CompassOctant::East),
            NavNeighbor::Set(bottom_right),
            "unrelated generated edges stay generated (no stale target)"
        );
    }

    /// Probe explicitly off: the feed stands down even with map and
    /// config present, and the map stays manual-only.
    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on the unfed navigation map"
    )]
    fn feed_stands_down_when_probe_off() {
        use bevy::input_focus::directional_navigation::{
            AutoNavigationConfig, DirectionalNavigationMap,
        };

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(NativeDirectionalNavigationActive(false));
        app.init_resource::<DirectionalNavigationMap>();
        app.init_resource::<AutoNavigationConfig>();
        let left = marked_node(&mut app, Vec2::new(25.0, 25.0), Vec2::new(50.0, 50.0));
        let right = marked_node(&mut app, Vec2::new(125.0, 25.0), Vec2::new(50.0, 50.0));
        app.world_mut()
            .run_system_once(sync_directional_navigation_map_system)
            .expect("feed system runs with the probe off");
        assert!(
            app.world()
                .resource::<DirectionalNavigationMap>()
                .get_neighbors(left)
                .is_none(),
            "probe off: no edges fed for {left:?}"
        );
        assert!(
            app.world()
                .resource::<DirectionalNavigationMap>()
                .get_neighbors(right)
                .is_none(),
            "probe off: no edges fed for {right:?}"
        );
    }

    /// Arrow mapping is physical (Flutter's rect sorts,
    /// `focus_traversal.dart:874-898`): Right/East for `ArrowRight`.
    #[test]
    fn arrow_mapping_is_physical() {
        assert_eq!(
            arrow_focus_direction(KeyCode::ArrowRight),
            Some(FocusDirection::Right)
        );
        assert_eq!(arrow_octant(KeyCode::ArrowRight), Some(CompassOctant::East));
        assert_eq!(arrow_octant(KeyCode::ArrowUp), Some(CompassOctant::North));
        assert_eq!(arrow_focus_direction(KeyCode::Tab), None);
    }

    /// Scope tier production path (`focus_in_direction` gets its
    /// caller): bound surfaces in a 2×2 rect grid navigate
    /// geometrically — Down picks the in-band rect below, Right the
    /// one beside it — and stop at the edge (Flutter's default
    /// `directionalTraversalEdgeBehavior: stop`,
    /// `focus_manager.dart:1366`) instead of wrapping.
    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned surface focus state"
    )]
    fn arrow_system_navigates_bound_surfaces_and_stops_at_edge() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::input::InputPlugin,
            DirectionalNavigationPlugin,
            crate::UiFoundationPlugin,
        ));
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let spawn = |app: &mut App, id: &str| {
            let mut commands = app.world_mut().commands();
            let entity = FocusSurface::new(id).spawn_into(&mut commands, None);
            app.world_mut().flush();
            entity
        };
        let top_left = spawn(&mut app, "top-left");
        let top_right = spawn(&mut app, "top-right");
        let bottom_left = spawn(&mut app, "bottom-left");
        let bottom_right = spawn(&mut app, "bottom-right");
        app.update();
        // Host-supplied rects (the registration pass ran above; no
        // ComputedNode stands in to overwrite them).
        {
            let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
            scope.set_rect("top-left", Vec2::new(0.0, 0.0), Vec2::new(50.0, 50.0));
            scope.set_rect("top-right", Vec2::new(100.0, 0.0), Vec2::new(50.0, 50.0));
            scope.set_rect("bottom-left", Vec2::new(0.0, 100.0), Vec2::new(50.0, 50.0));
            scope.set_rect(
                "bottom-right",
                Vec2::new(100.0, 100.0),
                Vec2::new(50.0, 50.0),
            );
        }
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(top_left, FocusCause::Navigated);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("top-left"),
            "the mirror synced the scope origin"
        );

        let press = |app: &mut App, key: KeyCode| tap_key(app, window, key);
        press(&mut app, KeyCode::ArrowDown);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(bottom_left),
            "ArrowDown lands on the in-band rect below (focus_in_direction)"
        );
        press(&mut app, KeyCode::ArrowRight);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(bottom_right),
            "ArrowRight lands on the rect beside it"
        );
        press(&mut app, KeyCode::ArrowDown);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(bottom_right),
            "at the bottom edge directional traversal stops (no wrap)"
        );
        press(&mut app, KeyCode::ArrowUp);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(top_right),
            "ArrowUp returns to the in-band rect above"
        );
    }

    /// Navigator tier production path: marked (but unbound) nodes
    /// navigate through `AutoDirectionalNavigator` — the fed map edge
    /// wins inside upstream — exactly one step per press.
    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned marked-node focus"
    )]
    fn arrow_system_navigates_marked_nodes_via_navigator() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::input::InputPlugin,
            DirectionalNavigationPlugin,
            crate::UiFoundationPlugin,
        ));
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let size = Vec2::new(50.0, 50.0);
        let left = marked_node(&mut app, Vec2::new(25.0, 25.0), size);
        let right = marked_node(&mut app, Vec2::new(125.0, 25.0), size);
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(left, FocusCause::Navigated);
        app.update();
        tap_key(&mut app, window, KeyCode::ArrowRight);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(right),
            "one ArrowRight press steps exactly once via the navigator tier"
        );
    }

    /// WP-28-1/F-39: every `TabIndex >= 0` focus stop joins the fed
    /// geometric traversal without needing an explicit
    /// `AutoDirectionalNavigation` marker; a negative `TabIndex`
    /// (`skipTraversal`) stays out of the map.
    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on the fed navigation map and tab stops"
    )]
    fn feed_includes_tab_index_stops_and_skips_negative_indices() {
        use bevy::input_focus::directional_navigation::{DirectionalNavigationMap, NavNeighbor};
        use bevy::input_focus::tab_navigation::TabIndex;

        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::input::InputPlugin,
            DirectionalNavigationPlugin,
            crate::UiFoundationPlugin,
        ));
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let spawn_tab = |app: &mut App, center: Vec2, index: i32| {
            app.world_mut()
                .spawn((
                    TabIndex(index),
                    ComputedUiTargetCamera::default(),
                    ComputedNode {
                        size: Vec2::new(50.0, 50.0),
                        ..ComputedNode::default()
                    },
                    UiGlobalTransform::from_translation(center),
                    InheritedVisibility::VISIBLE,
                ))
                .id()
        };
        let left = spawn_tab(&mut app, Vec2::new(25.0, 25.0), 0);
        let right = spawn_tab(&mut app, Vec2::new(125.0, 25.0), 0);
        let skipped = spawn_tab(&mut app, Vec2::new(25.0, 125.0), -1);
        app.update();

        let map = app.world().resource::<DirectionalNavigationMap>();
        assert_eq!(
            map.get_neighbor(left, CompassOctant::East),
            NavNeighbor::Set(right),
            "unmarked TabIndex stops get fed East edges"
        );
        assert!(
            map.get_neighbors(skipped).is_none(),
            "TabIndex(-1) is not a traversable directional stop"
        );

        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(left, FocusCause::Navigated);
        app.update();
        tap_key(&mut app, window, KeyCode::ArrowRight);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(right),
            "one ArrowRight reaches an unmarked TabIndex stop"
        );
    }

    /// The arrow system tolerates a bare headless world (no scope,
    /// map, or navigator resources): pressed arrows are drained and
    /// nothing panics.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "test assertion that the arrow system runs headless"
    )]
    fn arrow_system_tolerates_missing_resources() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<ButtonInput<KeyCode>>();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowDown);
        app.world_mut()
            .run_system_once(handle_focus_directional_system)
            .expect("arrow system tolerates missing resources");
    }
}
