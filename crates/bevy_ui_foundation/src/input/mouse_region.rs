//! Hover mouse region and window cursor resolution.

use super::gesture_core::{
    GestureDetectorMarker, GestureState, HitTestBehavior, HoverHandler, MouseCursor, TapHandler,
};
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle, hierarchy_depth};
use bevy::app::App;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Local, Query, Res};
use bevy::math::Vec2;
use bevy::picking::cursor::{CursorIconPlugin, EntityCursor};
use bevy::picking::events::{PointerMove, PointerOut, PointerOver};
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::PointerId;
use bevy::window::{CursorIcon, SystemCursorIcon, Window};
use std::fmt;
use std::sync::Arc;

/// Upper bound on the cursor-resolution ancestor walks in this module;
/// a corrupted hierarchy cycle stops after this many steps instead of
/// looping forever. Deliberately much smaller than
/// [`crate::core::MAX_ANCESTOR_WALK`]: cursor hunting only needs the
/// handful of ancestors that can plausibly own a hovered region.
const MAX_CURSOR_WALK: usize = 64;

/// Whether Bevy's picking [`CursorIconPlugin`] is registered in this app
/// (WP-27-1/F-27).
///
/// The plugin is the workspace's canonical cursor owner: it reads
/// [`EntityCursor`] components off hovered entities (walking ancestors) and
/// writes the window [`CursorIcon`] in `PreUpdate` (`PickingSystems::Last`),
/// with the host's [`DefaultCursor`](bevy::picking::cursor::DefaultCursor) as
/// the no-hover fallback.
///
/// The design-crate bundles register it (guarded, full-stack only) next to
/// `PointerFocusPlugin`; a host may also add it directly. While this probe is
/// on, the foundation [`sync_mouse_region_cursor_system`] and the Material
/// backend's interaction sync *stamp* [`EntityCursor`] instead of writing the
/// window themselves, so exactly one writer owns the window cursor. While it
/// is off (headless hosts, foundation-only apps) those systems keep their
/// legacy direct window writes, unchanged.
///
/// Latched exactly like [`super::NativeTabNavigationActive`]: seeded by
/// [`crate::UiFoundationPlugin`] / `register_interaction_primitives`,
/// re-evaluated in `finish` (and by the design bundles after they register the
/// plugin), and upgraded at `Startup` when the plugin's `DefaultCursor`
/// resource is present.
///
/// The resource is absent when the cursor system is used standalone without
/// either registration; it then keeps the legacy direct writer
/// (headless-first default).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NativeCursorIconActive(pub bool);

/// Re-evaluates [`NativeCursorIconActive`] against the app's current
/// plugin set and inserts it.
///
/// Called from [`crate::UiFoundationPlugin`]'s `build` and again from
/// its `finish`, from `register_interaction_primitives` (plus the
/// probe-refresh plugin that registration installs, whose `finish`
/// covers hosts that add `CursorIconPlugin` afterwards without the
/// foundation plugin), and by the design-crate bundles after they
/// register `CursorIconPlugin` themselves. Idempotent: the resource
/// is simply overwritten with the current answer.
pub fn refresh_native_cursor_icon_active(app: &mut App) {
    app.insert_resource(NativeCursorIconActive(
        app.is_plugin_added::<CursorIconPlugin>(),
    ));
}

/// Callbacks attached to a [`MouseRegion`].
#[derive(Component, Clone, Default)]
pub struct MouseRegionCallbacks {
    /// Pointer entered the region.
    pub on_enter: Option<Arc<TapHandler>>,
    /// Pointer left the region.
    pub on_exit: Option<Arc<TapHandler>>,
    /// Pointer moved within the region; receives the pointer position.
    pub on_hover: Option<Arc<HoverHandler>>,
}

impl fmt::Debug for MouseRegionCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MouseRegionCallbacks")
            .field("has_on_enter", &self.on_enter.is_some())
            .field("has_on_exit", &self.on_exit.is_some())
            .field("has_on_hover", &self.on_hover.is_some())
            .finish()
    }
}

/// Hover state tracked on a [`MouseRegion`] entity.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct MouseRegionState {
    /// Whether a pointer currently hovers the region.
    pub hovered: bool,
    /// Last pointer position within the region, in screen pixels.
    pub position: Vec2,
    /// Cursor request published while hovered.
    pub cursor: MouseCursor,
}

/// Emitted on a [`MouseRegion`] when a pointer enters it.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MouseRegionEntered {
    /// The hovered region.
    pub entity: Entity,
}

/// Emitted on a [`MouseRegion`] when a pointer leaves it.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MouseRegionExited {
    /// The region the pointer left.
    pub entity: Entity,
}

/// Emitted on a [`MouseRegion`] when a pointer moves within it.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct MouseRegionHovered {
    /// The hovered region.
    pub entity: Entity,
    /// Pointer position in screen pixels.
    pub position: Vec2,
}

/// Hover surface, modeled on Flutter's `MouseRegion`.
///
/// Publishes enter / exit / hover callbacks plus [`MouseRegionState`]. The
/// cursor request is exposed as data ([`MouseCursor`]) and resolved by
/// [`sync_mouse_region_cursor_system`] (registered by
/// [`crate::input::AppInteractionUiExt::register_interaction_primitives`]).
///
/// Hovered regions are considered in hit order (front-most first, from the
/// picking [`HoverMap`]; hierarchy depth is only the no-hit-data fallback).
/// Each walks up its ancestors, and the first non-deferred cursor wins
/// (Flutter's first-non-deferred rule, `services/mouse_cursor.dart:71-73`).
///
/// With Bevy's [`CursorIconPlugin`] registered (the [`NativeCursorIconActive`]
/// probe) the winning region carries an [`EntityCursor`] stamp and the plugin
/// owns the window write. Without it the sync writes the window directly, and
/// leaving the region restores the platform default either way.
///
/// `opaque` defaults to `true`, matching Flutter's `MouseRegion`: the region
/// blocks entities below it. `opaque(false)` maps to
/// [`HitTestBehavior::Translucent`].
///
/// This is the correct mapping, not a conflation: Flutter's `MouseRegion.opaque`
/// steers exactly this hit-test blocking (`RenderMouseRegion`,
/// `rendering/proxy_box.dart`), while hover tracking itself is independent of
/// the flag in both frameworks.
pub struct MouseRegion {
    /// Layout and visual style of the region node.
    style: UiStyle,
    /// Children spawned inside the region.
    children: Vec<AnyUiElement>,
    /// Callbacks attached to the spawned region.
    callbacks: MouseRegionCallbacks,
    /// Cursor requested while hovered.
    cursor: MouseCursor,
    /// Whether the region blocks entities below it.
    opaque: bool,
    /// Explicit hit-test override (Flutter's `hitTestBehavior`).
    hit_test_behavior: Option<HitTestBehavior>,
}

impl MouseRegion {
    /// Creates a hover region with a default (transparent) style and opaque hit
    /// testing, and no callbacks.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle::default(),
            children: Vec::new(),
            callbacks: MouseRegionCallbacks::default(),
            cursor: MouseCursor::Defer,
            opaque: true,
            hit_test_behavior: None,
        }
    }

    /// Sets the cursor requested while the region is hovered.
    #[must_use]
    pub fn cursor(mut self, cursor: impl Into<MouseCursor>) -> Self {
        self.cursor = cursor.into();
        self
    }

    /// Sets whether the region blocks entities below it (Flutter's `opaque`).
    #[must_use]
    pub const fn opaque(mut self, opaque: bool) -> Self {
        self.opaque = opaque;
        self
    }

    /// Overrides the hit-test behavior directly (Flutter's `hitTestBehavior`).
    #[must_use]
    pub const fn hit_test_behavior(mut self, behavior: HitTestBehavior) -> Self {
        self.hit_test_behavior = Some(behavior);
        self
    }

    /// Invoked when a pointer enters the region.
    #[must_use]
    pub fn on_enter(mut self, callback: impl Fn(Entity) + Send + Sync + 'static) -> Self {
        self.callbacks.on_enter = Some(Arc::new(callback));
        self
    }

    /// Invoked when a pointer leaves the region.
    #[must_use]
    pub fn on_exit(mut self, callback: impl Fn(Entity) + Send + Sync + 'static) -> Self {
        self.callbacks.on_exit = Some(Arc::new(callback));
        self
    }

    /// Invoked with the pointer position whenever it moves over the region.
    #[must_use]
    pub fn on_hover(mut self, callback: impl Fn(Entity, Vec2) + Send + Sync + 'static) -> Self {
        self.callbacks.on_hover = Some(Arc::new(callback));
        self
    }

    /// Resolves the effective hit-test behavior.
    fn behavior(&self) -> HitTestBehavior {
        self.hit_test_behavior.unwrap_or(if self.opaque {
            HitTestBehavior::Opaque
        } else {
            HitTestBehavior::Translucent
        })
    }
}

impl Default for MouseRegion {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for MouseRegion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MouseRegion")
            .field("style", &self.style)
            .field("cursor", &self.cursor)
            .field("opaque", &self.opaque)
            .finish_non_exhaustive()
    }
}

impl Styled for MouseRegion {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for MouseRegion {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for MouseRegion {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let behavior = self.behavior();
        let Self {
            style,
            children,
            callbacks,
            cursor,
            ..
        } = self;
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert((
            behavior.pickable(),
            behavior,
            MouseRegionState {
                hovered: false,
                position: Vec2::ZERO,
                cursor,
            },
            callbacks,
        ));
        commands.entity(root).observe(on_mouse_region_over);
        commands.entity(root).observe(on_mouse_region_out);
        commands.entity(root).observe(on_mouse_region_move);
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Records hover and fires `on_enter`.
fn on_mouse_region_over(
    over: On<PointerOver>,
    mut regions: Query<(&mut MouseRegionState, &MouseRegionCallbacks)>,
    mut commands: Commands,
) {
    // A `MouseRegion` reacts only to pointers that can hover; a finger
    // entering the region is a press, never a hover.
    if over.pointer.id.is_touch() {
        return;
    }
    let entity = over.entity;
    let Ok((mut state, callbacks)) = regions.get_mut(entity) else {
        return;
    };
    state.position = over.pointer.position;
    if state.hovered {
        return;
    }
    state.hovered = true;
    if let Some(callback) = &callbacks.on_enter {
        callback(entity);
    }
    commands.trigger(MouseRegionEntered { entity });
}

/// Clears hover and fires `on_exit`.
fn on_mouse_region_out(
    out: On<PointerOut>,
    mut regions: Query<(&mut MouseRegionState, &MouseRegionCallbacks)>,
    mut commands: Commands,
) {
    // A finger leaving never clears hover: touch pointers never set it
    // (see `on_mouse_region_over`), and a touch sliding off must not
    // take a simultaneous mouse hover down with it.
    if out.pointer.id.is_touch() {
        return;
    }
    let entity = out.entity;
    // `PointerOut` bubbles to ancestors (bevy_picking `PointerTraversal`):
    // leaving a nested region must not clear this region's hover while the
    // pointer is still inside it. Only an event originally targeting this
    // entity clears its hover.
    if out.original_event_target() != entity {
        return;
    }
    let Ok((mut state, callbacks)) = regions.get_mut(entity) else {
        return;
    };
    if !state.hovered {
        return;
    }
    state.hovered = false;
    if let Some(callback) = &callbacks.on_exit {
        callback(entity);
    }
    commands.trigger(MouseRegionExited { entity });
}

/// Updates the hover position and fires `on_hover`.
fn on_mouse_region_move(
    move_event: On<PointerMove>,
    mut regions: Query<(&mut MouseRegionState, &MouseRegionCallbacks)>,
    mut commands: Commands,
) {
    if move_event.pointer.id.is_touch() {
        return;
    }
    let entity = move_event.entity;
    let Ok((mut state, callbacks)) = regions.get_mut(entity) else {
        return;
    };
    state.position = move_event.pointer.position;
    if let Some(callback) = &callbacks.on_hover {
        callback(entity, state.position);
    }
    commands.trigger(MouseRegionHovered {
        entity,
        position: state.position,
    });
}

/// Resolves the cursor claimed by the hovered [`MouseRegion`]s, if any.
///
/// Hovered regions are considered in hit order — front-most first, by the
/// picking [`HoverMap`]'s per-entity hit depth for the mouse pointer.
///
/// The UI backend assigns increasing depth from front to back along its render
/// stack, so the smallest depth is the front-most hit (WP-27-1/F-27 replaces
/// the former hierarchy-depth proxy, which misordered overlapping sibling
/// subtrees).
///
/// Each candidate walks up its ancestors: the first region requesting a system
/// cursor wins, while [`MouseCursor::Defer`] regions fall through to the region
/// behind them — Flutter's first-non-deferred rule
/// (`services/mouse_cursor.dart:71-73`). Returns the claiming region and its
/// icon. `None` means no hovered region claims a cursor, so other cursor owners
/// keep theirs.
///
/// When no hit data exists at all (headless hosts driving `PointerOver` by
/// hand, unit tests), candidates fall back to deepest-first hierarchy order —
/// the pre-F-27 behaviour, kept only as the no-backend tie-break.
fn resolve_mouse_region_cursor(
    regions: &Query<(Entity, &MouseRegionState)>,
    parents: &Query<&ChildOf>,
    hover_map: Option<&HoverMap>,
) -> Option<(Entity, SystemCursorIcon)> {
    let mut candidates: Vec<Entity> = regions
        .iter()
        .filter_map(|(entity, state)| state.hovered.then_some(entity))
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let mouse_hits = hover_map.and_then(|map| map.get(&PointerId::Mouse));
    let hits_with_data =
        mouse_hits.filter(|hits| candidates.iter().any(|entity| hits.contains_key(entity)));
    if let Some(hits) = hits_with_data {
        candidates.sort_by(|left, right| {
            let depth_of = |entity: &Entity| hits.get(entity).map_or(f32::MAX, |hit| hit.depth);
            depth_of(left)
                .partial_cmp(&depth_of(right))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    } else {
        candidates.sort_by_key(|entity| {
            std::cmp::Reverse(hierarchy_depth(parents, *entity, MAX_CURSOR_WALK))
        });
    }
    for candidate in candidates {
        let mut current = candidate;
        for _ in 0..=MAX_CURSOR_WALK {
            if let Ok((_, state)) = regions.get(current)
                && let Some(icon) = state.cursor.system()
            {
                return Some((current, icon));
            }
            let Ok(parent) = parents.get(current) else {
                break;
            };
            current = parent.parent();
        }
    }
    None
}

/// Writes `icon` onto every window whose current system cursor differs,
/// leaving host-installed custom cursors untouched.
fn apply_window_cursor_icon(
    commands: &mut Commands,
    windows: &Query<(Entity, Option<&CursorIcon>), With<Window>>,
    icon: SystemCursorIcon,
) {
    for (window, current) in windows.iter() {
        // `as_system` is `None` for a host-installed custom cursor, which
        // must never be clobbered.
        let needs_write =
            current.is_none_or(|cursor| cursor.as_system().is_some_and(|current| *current != icon));
        if needs_write {
            commands.entity(window).insert(CursorIcon::System(icon));
        }
    }
}

/// Drives the cursor from hovered [`MouseRegion`]s and bare
/// [`crate::input::GestureDetector`]s, mirroring Flutter's `MouseCursorManager` fallback.
///
/// Flutter's `GestureDetector` has no cursor property
/// (`widgets/gesture_detector.dart`), so hovering one leaves the basic arrow in
/// place, while an enclosing `MouseRegion(cursor: …)` still applies (the
/// detector contributes no cursor candidate of its own).
///
/// This system runs in `Update` — after design-system backends that resolve
/// cursors in `PreUpdate` (for example the Material backend, which reads the
/// `Button` every gesture surface spawns and would otherwise hand a bare
/// detector the pointing-hand cursor) and before the winit backend consumes
/// [`CursorIcon`] in `Last`.
///
/// It only writes when a hovered region claims a cursor, when a bare detector
/// is hovered (basic arrow), or when a previously owned cursor's hover ended
/// (restore the default). Every other hover keeps the cursor its owner already
/// resolved.
///
/// Canonical owner (WP-27-1/F-27): while the [`NativeCursorIconActive`] probe
/// reports Bevy's [`CursorIconPlugin`] registered, this system never touches
/// the window. It stamps [`EntityCursor`] onto the claiming region (or the
/// hovered bare detector, with the default icon) and removes its own stamp when
/// the claim ends, leaving the single window write to the plugin.
///
/// A stamp is only removed while it still matches the one this system wrote, so
/// a host or design-backend stamp on the same entity is never clobbered on
/// removal (the claiming frame itself overwrites, exactly like the legacy
/// window write did). With the probe off or absent the legacy direct window
/// writer below keeps foundation-only and headless hosts working unchanged.
#[allow(
    clippy::too_many_arguments,
    reason = "one system bundling the region/detector/window queries, the cursor-plugin probe, and the hover map; each parameter is one distinct input"
)]
pub fn sync_mouse_region_cursor_system(
    mut commands: Commands,
    mut owned_cursor: Local<Option<SystemCursorIcon>>,
    mut stamped_cursor: Local<Option<(Entity, SystemCursorIcon)>>,
    cursor_plugin: Option<Res<NativeCursorIconActive>>,
    hover_map: Option<Res<HoverMap>>,
    regions: Query<(Entity, &MouseRegionState)>,
    detectors: Query<(Entity, &GestureState), With<GestureDetectorMarker>>,
    parents: Query<&ChildOf>,
    windows: Query<(Entity, Option<&CursorIcon>), With<Window>>,
    entity_cursors: Query<&EntityCursor>,
) {
    let hovered_detector = detectors
        .iter()
        .find_map(|(entity, state)| state.hovered.then_some(entity));
    let resolved = resolve_mouse_region_cursor(&regions, &parents, hover_map.as_deref())
        .or_else(|| hovered_detector.map(|entity| (entity, SystemCursorIcon::default())));
    if cursor_plugin.is_some_and(|probe| probe.0) {
        if *stamped_cursor != resolved {
            if let Some((stamped_entity, stamped_icon)) = stamped_cursor.take()
                && entity_cursors
                    .get(stamped_entity)
                    .is_ok_and(|cursor| *cursor == EntityCursor::System(stamped_icon))
            {
                commands.entity(stamped_entity).remove::<EntityCursor>();
            }
            if let Some((entity, icon)) = resolved {
                commands.entity(entity).insert(EntityCursor::System(icon));
                *stamped_cursor = Some((entity, icon));
            }
        }
        return;
    }
    let Some((_, icon)) = resolved else {
        if owned_cursor.take().is_some() {
            apply_window_cursor_icon(&mut commands, &windows, SystemCursorIcon::default());
        }
        return;
    };
    *owned_cursor = Some(icon);
    apply_window_cursor_icon(&mut commands, &windows, icon);
}
