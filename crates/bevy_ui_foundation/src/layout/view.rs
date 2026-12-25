//! Per-window view roots: [`View`], [`ViewCollection`], and
//! [`ViewAnchor`], equivalent to Flutter's `View`/`ViewCollection`/
//! `ViewAnchor` (`widgets/view.dart:92,704,741`) under Bevy's ECS
//! model (WP-27-2/ADAPT-19).
//!
//! Flutter's `View` bootstraps a render tree into one `FlutterView`
//! and wraps the child in `MediaQuery.fromView`, a focus scope
//! (`FocusTraversalGroup` + external `FocusScopeNode` attached to
//! the root scope, `view.dart:308-325`), and the `_ViewScope`
//! inherited widget behind `View.of`/`View.maybeOf`
//! (`view.dart:167-223`).
//!
//! Bevy needs no second renderer for this: `bevy_ui` already renders
//! per window, and the per-window [`MediaQueryDataComponent`] sync
//! (WP-24-3) already derives each window's media values.
//!
//! [`View`] is the missing *subtree* piece: a wrapper node bound to
//! one window [`Entity`] whose [`MediaQueryDataComponent`] the sync
//! derives from that window (logical size/ratio from its [`Window`],
//! mirror fields from the [`MediaQueryData`] resource, insets through
//! the WP-1 mirror rule via `basis_and_transient`).
//!
//! So [`crate::media_query::nearest_media_query`] resolves the bound
//! window's values for the whole subtree.
//!
//! The wrapper also carries a Bevy [`TabGroup`] — the per-entity
//! focus-scope container — and the sync forwards focus in both
//! directions like Flutter's `_ViewState` (`view.dart:260-300`).
//!
//! The platform gaining focus focuses the first stop in the subtree,
//! the platform losing it parks focus (clears [`InputFocus`] when it
//! points inside).
//!
//! Scope focus gained while the platform window is unfocused is
//! recorded as a focus request on [`ViewNode::focus_requested`]
//! (Bevy's `Window` has no request-focus API the foundation could call
//! headlessly, so the host/winit layer owns that last step).
//!
//! Binding is by reference, not by parenting: Bevy UI roots are
//! parentless `Node` entities, so a view wrapper is *not* moved
//! under its window entity (that would hide it from layout).
//!
//! The binding resolves through [`ViewNode::window`], then the nearest
//! [`Window`] ancestor, then the primary window — the same
//! resolution order the media-query syncs use.
//!
//! Descendants find their context through the nearest-walk lookups
//! ([`maybe_view_of`], [`view_context_of`], and the spawn-parent
//! pair [`view_for_spawn_parent`]/[`window_for_spawn_parent`],
//! the `theme_for_spawn_parent` pattern of WP-26-11) instead of a
//! widget-tree inherited lookup.
//!
//! Flutter's direction-aware platform focus events
//! (`ViewFocusDirection.forward/backward/undefined`,
//! `view.dart:283-293`) have no Bevy source: winit reports only
//! focused/unfocused, carried by [`Window::focused`].
//!
//! The sync therefore forwards the *forward* case (first stop) on a gain,
//! treats its first observation of a window as a baseline (no
//! synthetic gain event, so spawning a view in an already-focused
//! window never steals focus), and runs headlessly with no window
//! at all (media publish falls back to the resource/defaults,
//! focus forwarding is inert).

use super::safe_area::{SafeAreaInsets, ViewInsets, ViewPaddingInsets};
use crate::core::MAX_ANCESTOR_WALK;
use crate::core::{
    AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle, self_and_ancestors,
};
use crate::input::soft_keyboard::SoftKeyboardActive;
use crate::media_query::{MAX_MEDIA_QUERY_DEPTH, MediaQueryData, MediaQueryDataComponent};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::ecs::world::World;
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::ui::{FlexDirection, Val};
use bevy::window::{PrimaryWindow, Window};
use std::collections::HashSet;

/// Live configuration/state of a [`View`] wrapper (Flutter's
/// `_ViewState`, `view.dart:240-300`, in component form).
///
/// Hand-spawning this component on a node is the raw-view
/// equivalent: the sync publishes the bound window's media query
/// and focus scope onto it exactly as for a builder-spawned
/// [`View`].
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct ViewNode {
    /// Window entity this subtree renders into (`FlutterView`).
    /// `None` resolves at sync time: nearest [`Window`] ancestor,
    /// then the primary window.
    pub window: Option<Entity>,
    /// Tab-group order spawned on the wrapper (the focus scope's
    /// `TabGroup::order`); `0` matches the root group every view
    /// scope attaches beside in Flutter (`view.dart:318`).
    pub tab_group_order: i32,
    /// Whether the wrapper's focus scope traps traversal
    /// (`TabGroup::modal`, the modal `FocusTraversalGroup` case).
    pub modal: bool,
    /// Platform focus last observed for the bound window
    /// (`Window::focused`); `None` until the first sync, which
    /// records the baseline without forwarding (see the module
    /// docs).
    pub last_platform_focus: Option<bool>,
    /// Whether [`InputFocus`] last pointed at the wrapper or one
    /// of its descendants (Flutter's `_scopeNode.hasFocus`).
    pub focus_within: bool,
    /// Scope focus gained while the platform window was unfocused
    /// (Flutter's `_scopeFocusChangeListener` requesting platform
    /// focus, `view.dart:260-271`); cleared when the platform
    /// window reports focus. The host/winit layer owns acting on
    /// it — Bevy exposes no foundation-callable focus request.
    pub focus_requested: bool,
}

impl ViewNode {
    /// Creates an inheriting view node (window resolved by the
    /// sync), non-modal tab group order `0`, no focus state seen.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            window: None,
            tab_group_order: 0,
            modal: false,
            last_platform_focus: None,
            focus_within: false,
            focus_requested: false,
        }
    }

    /// Returns a copy bound to `window`.
    #[must_use]
    pub const fn with_window(mut self, window: Entity) -> Self {
        self.window = Some(window);
        self
    }

    /// Returns a copy with the focus-scope tab-group order set.
    #[must_use]
    pub const fn with_tab_group_order(mut self, order: i32) -> Self {
        self.tab_group_order = order;
        self
    }

    /// Returns a copy with the modal focus-scope flag set.
    #[must_use]
    pub const fn with_modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }
}

impl Default for ViewNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Marker bookkeeping for a [`ViewAnchor`] wrapper: how many side
/// views the anchor's `view` slot spawned under it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ViewAnchorNode {
    /// Number of side-view roots the `view` slot spawned.
    pub side_view_count: usize,
}

impl ViewAnchorNode {
    /// Creates the marker for `side_view_count` side views.
    #[must_use]
    pub const fn new(side_view_count: usize) -> Self {
        Self { side_view_count }
    }
}

/// The resolved view context of an entity (Flutter's `View.of`
/// result in ECS form): the nearest [`View`] wrapper at or above
/// the entity and the window that subtree renders into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ViewContext {
    /// Nearest [`ViewNode`] wrapper at or above the entity.
    pub view: Option<Entity>,
    /// Window the entity renders into: the nearest view's bound
    /// window when it sets one, else the nearest [`Window`]
    /// ancestor.
    pub window: Option<Entity>,
}

/// Bootstraps a subtree rendered into one window (Flutter's
/// `View`, `view.dart:92-328`).
///
/// The wrapper node is bound to a window [`Entity`] whose media
/// query and focus scope derive from that window (see the module
/// docs). It spawns full-size, carrying [`ViewNode`], a
/// placeholder [`MediaQueryDataComponent`] (published from the
/// bound window by the first [`sync_view_wrappers_system`] run),
/// and the focus-scope [`TabGroup`]. Children spawn under the
/// wrapper unchanged, so `nearest_media_query` and the view
/// lookups resolve the bound window for the whole subtree.
///
/// Each window should host one `View` subtree at a time (Flutter
/// enforces this with a `GlobalObjectKey` per view,
/// `view.dart:61-66`); the binding is by reference here, so two
/// wrappers bound to the same window both publish the same media
/// query — harmless, but a host bug worth avoiding.
pub struct View {
    style: UiStyle,
    node: ViewNode,
    children: Vec<AnyUiElement>,
}

impl View {
    /// Creates a view bound to `window` (Flutter's
    /// `View(view: ..., child: ...)`), filling its parent.
    #[must_use]
    pub fn new(window: Entity) -> Self {
        let mut view = Self::inheriting();
        view.node.window = Some(window);
        view
    }

    /// Creates a view whose window resolves at sync time (nearest
    /// [`Window`] ancestor, then the primary window) — for hosts
    /// that parent the subtree under their window entity.
    #[must_use]
    pub fn inheriting() -> Self {
        Self {
            style: UiStyle {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..UiStyle::default()
            },
            node: ViewNode::new(),
            children: Vec::new(),
        }
    }

    /// Returns the nearest view `entity` would render into — see
    /// [`maybe_view_of`].
    #[must_use]
    pub fn maybe_of(
        entity: Entity,
        views: &Query<&ViewNode>,
        parents: &Query<&ChildOf>,
    ) -> Option<Entity> {
        maybe_view_of(entity, views, parents)
    }

    /// Returns the nearest view `entity` renders into — see
    /// [`view_of`].
    #[must_use]
    pub fn of(
        entity: Entity,
        views: &Query<&ViewNode>,
        parents: &Query<&ChildOf>,
    ) -> Option<Entity> {
        view_of(entity, views, parents)
    }

    /// Binds the view to `window`, replacing any previous binding.
    #[must_use]
    pub const fn window(mut self, window: Entity) -> Self {
        self.node.window = Some(window);
        self
    }

    /// Sets or clears the bound window (`None` restores sync-time
    /// resolution).
    #[must_use]
    pub const fn window_opt(mut self, window: Option<Entity>) -> Self {
        self.node.window = window;
        self
    }

    /// Sets the focus scope's tab-group order (default `0`, the
    /// root group every Flutter view scope attaches beside).
    #[must_use]
    pub const fn tab_group_order(mut self, order: i32) -> Self {
        self.node.tab_group_order = order;
        self
    }

    /// Sets whether the focus scope traps traversal (modal tab
    /// group; default `false`).
    #[must_use]
    pub const fn modal_tab_group(mut self, modal: bool) -> Self {
        self.node.modal = modal;
        self
    }
}

impl Default for View {
    /// The inheriting view (see [`View::inheriting`]).
    fn default() -> Self {
        Self::inheriting()
    }
}

impl Styled for View {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for View {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for View {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            node,
            children,
        } = self;
        let root = style.spawn_node_entity(commands, parent);
        let tab_group = TabGroup {
            order: node.tab_group_order,
            modal: node.modal,
        };
        commands.entity(root).insert((
            node,
            MediaQueryDataComponent::new(MediaQueryData::default()),
            tab_group,
        ));
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// A collection of sibling [`View`]s (Flutter's `ViewCollection`,
/// `view.dart:704-714`).
///
/// Transparent, like [`super::Directionality`]: it spawns no node
/// of its own, so each child (typically a [`View`]) keeps the
/// parent the collection was spawned under and binds its own
/// window. The collection itself binds nothing.
#[derive(Default)]
pub struct ViewCollection {
    children: Vec<AnyUiElement>,
}

impl ViewCollection {
    /// Creates an empty collection; add views with
    /// [`ParentElement::child`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for ViewCollection {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for ViewCollection {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self { children } = self;
        let mut root: Option<Entity> = None;
        for child in children {
            let entity = child.spawn_into(commands, parent);
            if root.is_none() {
                root = Some(entity);
            }
        }
        // Childless collection: a plain node so callers still get
        // a root entity (the `Directionality` pattern).
        root.unwrap_or_else(|| UiStyle::default().spawn_node_entity(commands, parent))
    }
}

/// Decorates a child with a side view (Flutter's `ViewAnchor`,
/// `view.dart:741-768`).
///
/// The `child` slot renders into the surrounding view (inherited
/// context unchanged), while each [`ViewAnchor::view`] slot entry
/// renders into its own bound window. The side views spawn as
/// children of the anchor wrapper, so the
/// hierarchy keeps the anchor relationship; nearest-wins lookup
/// keeps them independent — `maybe_view_of` on a side-view leaf
/// returns the side view, and `nearest_media_query` resolves the
/// side window's component, never the surrounding view's.
///
/// Flutter additionally wraps the slot in a `LookupBoundary`
/// (`view.dart:764`); the foundation has no lookup-boundary type,
/// so inherited contexts other than view/media query (theme,
/// directionality) are *not* hidden from the side subtree — a
/// documented divergence.
pub struct ViewAnchor {
    style: UiStyle,
    children: Vec<AnyUiElement>,
    views: Vec<AnyUiElement>,
}

impl ViewAnchor {
    /// Creates an anchor with no side view yet; add one or more
    /// with [`ViewAnchor::view`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a side view to the `view` slot (Flutter's
    /// `ViewAnchor.view`, typically a [`View`] or a
    /// [`ViewCollection`]). Repeated calls append sibling side
    /// views under the same anchor.
    #[must_use]
    pub fn view(mut self, view: impl IntoUiElement) -> Self {
        self.views.push(view.into_any());
        self
    }
}

impl Default for ViewAnchor {
    /// An unstyled anchor with neither slot filled.
    fn default() -> Self {
        Self {
            style: UiStyle::default(),
            children: Vec::new(),
            views: Vec::new(),
        }
    }
}

impl Styled for ViewAnchor {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for ViewAnchor {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for ViewAnchor {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            children,
            views,
        } = self;
        let root = style.spawn_node_entity(commands, parent);
        commands
            .entity(root)
            .insert(ViewAnchorNode::new(views.len()));
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        for view in views {
            view.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Returns the nearest [`ViewNode`] wrapper at or above `entity`
/// (Flutter's `View.maybeOf`, `view.dart:167-169`), bounded by
/// [`MAX_MEDIA_QUERY_DEPTH`] like `nearest_media_query`.
///
/// The entity itself is visited first, then its `ChildOf`
/// ancestors. Nested views shadow outer ones — a side view's
/// subtree resolves to the side view, never the surrounding one.
#[must_use]
pub fn maybe_view_of(
    entity: Entity,
    views: &Query<&ViewNode>,
    parents: &Query<&ChildOf>,
) -> Option<Entity> {
    let mut current = Some(entity);
    for _ in 0..=MAX_MEDIA_QUERY_DEPTH {
        let node = current?;
        if views.get(node).is_ok() {
            return Some(node);
        }
        current = parents.get(node).ok().map(ChildOf::parent);
    }
    None
}

/// Returns the nearest [`ViewNode`] wrapper at or above `entity`,
/// Flutter's `View.of` (`view.dart:190-223`).
///
/// Flutter throws when no view ancestor exists; the ECS lookup
/// cannot throw without panicking, so this returns the same
/// `Option` as [`maybe_view_of`] — callers that require a view
/// match on `Some` (the `theme_for_spawn_parent` fallback shape).
#[must_use]
pub fn view_of(
    entity: Entity,
    views: &Query<&ViewNode>,
    parents: &Query<&ChildOf>,
) -> Option<Entity> {
    maybe_view_of(entity, views, parents)
}

/// Returns the nearest ancestor-or-self carrying a [`Window`]
/// component (the window-hosted shape: a subtree parented under
/// its window entity), bounded by [`MAX_MEDIA_QUERY_DEPTH`].
#[must_use]
pub fn nearest_window_entity(
    entity: Entity,
    windows: &Query<&Window>,
    parents: &Query<&ChildOf>,
) -> Option<Entity> {
    let mut current = Some(entity);
    for _ in 0..=MAX_MEDIA_QUERY_DEPTH {
        let node = current?;
        if windows.get(node).is_ok() {
            return Some(node);
        }
        current = parents.get(node).ok().map(ChildOf::parent);
    }
    None
}

/// Resolves the [`ViewContext`] of `entity`: the nearest view
/// (see [`maybe_view_of`]) and its window.
///
/// The window is the view's explicit binding when it sets one,
/// else the nearest [`Window`] ancestor of `entity`. Outside
/// every view the window still resolves from the ancestor walk
/// alone, and fully headless entities resolve to
/// `ViewContext::default()` (both `None`).
#[must_use]
pub fn view_context_of(
    entity: Entity,
    views: &Query<&ViewNode>,
    windows: &Query<&Window>,
    parents: &Query<&ChildOf>,
) -> ViewContext {
    let view = maybe_view_of(entity, views, parents);
    let window = view
        .and_then(|view_entity| views.get(view_entity).ok().and_then(|node| node.window))
        .or_else(|| nearest_window_entity(entity, windows, parents));
    ViewContext { view, window }
}

/// Resolves the view a spawn under `parent` renders into (the
/// `theme_for_spawn_parent` pattern, WP-26-11): the nearest
/// [`ViewNode`] at or above `parent`, or `None` outside every
/// view (headless-safe).
#[must_use]
pub fn view_for_spawn_parent(world: &World, parent: Entity) -> Option<Entity> {
    let mut current = parent;
    for _ in 0..MAX_MEDIA_QUERY_DEPTH {
        let Ok(entity_ref) = world.get_entity(current) else {
            break;
        };
        if entity_ref.get::<ViewNode>().is_some() {
            return Some(current);
        }
        let Some(parent_ref) = entity_ref.get::<ChildOf>() else {
            break;
        };
        current = parent_ref.parent();
    }
    None
}

/// Resolves the window a spawn under `parent` renders into: the
/// nearest view's explicit binding when one is met first, else
/// the nearest [`Window`] ancestor-or-self, else `None`
/// (headless-safe).
///
/// The spawn-parent companion of [`view_context_of`] for builders
/// receiving a `World` (a `ChildSpawnerCommands` cannot read
/// ancestors).
#[must_use]
pub fn window_for_spawn_parent(world: &World, parent: Entity) -> Option<Entity> {
    let mut current = parent;
    for _ in 0..MAX_MEDIA_QUERY_DEPTH {
        let Ok(entity_ref) = world.get_entity(current) else {
            break;
        };
        if let Some(node) = entity_ref.get::<ViewNode>()
            && let Some(window) = node.window
        {
            return Some(window);
        }
        if entity_ref.get::<Window>().is_some() {
            return Some(current);
        }
        let Some(parent_ref) = entity_ref.get::<ChildOf>() else {
            break;
        };
        current = parent_ref.parent();
    }
    None
}

/// Returns `true` when `entity` is `ancestor` or one of its
/// descendants (bounded by [`MAX_ANCESTOR_WALK`]).
fn entity_is_within(entity: Entity, ancestor: Entity, parents: &Query<&ChildOf>) -> bool {
    self_and_ancestors(entity, parents).any(|node| node == ancestor)
}

/// Finds the first sequential focus stop at or below `root` in
/// pre-order (parent before children, siblings in spawn order),
/// skipping nested [`ViewNode`] subtrees (their own sync forwards
/// their focus). Flutter's forward entry is
/// `findFirstFocus(ignoreCurrentFocus: true)`
/// (`view.dart:287`) under the reading-order policy; without
/// geometry the Bevy walk uses hierarchy order, and only
/// `TabIndex >= 0` entities count as stops.
fn first_focus_stop(
    root: Entity,
    children: &Query<&Children>,
    tab_indices: &Query<&TabIndex>,
    nested_views: &HashSet<Entity>,
) -> Option<Entity> {
    let mut visited = 0_usize;
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        visited += 1;
        if visited > MAX_ANCESTOR_WALK {
            break;
        }
        if entity != root && nested_views.contains(&entity) {
            continue;
        }
        if tab_indices.get(entity).is_ok_and(|index| index.0 >= 0) {
            return Some(entity);
        }
        if let Ok(children) = children.get(entity) {
            for child in children.iter().rev() {
                stack.push(*child);
            }
        }
    }
    None
}

/// Resolves the window a view syncs against: the explicit binding
/// (when it still names a [`Window`] entity other than the
/// wrapper itself), else the nearest [`Window`] ancestor, else
/// the primary window.
fn resolve_sync_window(
    node: &ViewNode,
    view_entity: Entity,
    parents: &Query<&ChildOf>,
    windows: &Query<&Window>,
    primary: &Query<Entity, With<PrimaryWindow>>,
) -> Option<Entity> {
    if let Some(window) = node.window
        && window != view_entity
        && windows.get(window).is_ok()
    {
        return Some(window);
    }
    nearest_window_entity(view_entity, windows, parents)
        .filter(|window| *window != view_entity)
        .or_else(|| primary.iter().next())
}

/// Derives a bound window's media query (Flutter's
/// `MediaQueryData.fromView`, `media_query.dart:324-375`): size
/// and ratio from the window itself, the host-fed mirror fields
/// from the [`MediaQueryData`] resource when present, and the
/// inset groups through the shared WP-1 mirror rule — the same
/// derivation [`crate::media_query::sync_media_query_window_components_system`]
/// publishes onto the window entity, recomputed here so the view
/// sync needs no second component query.
fn media_for_window(
    window: &Window,
    resource: Option<&MediaQueryData>,
    basis: Option<SafeAreaInsets>,
    transient: Option<SafeAreaInsets>,
) -> MediaQueryData {
    let from_view = MediaQueryData::from_window(window);
    let mut data = resource.cloned().unwrap_or_else(|| from_view.clone());
    data.size = from_view.size;
    data.device_pixel_ratio = from_view.device_pixel_ratio;
    if let Some(basis) = basis {
        data.view_padding = basis;
    }
    if let Some(transient) = transient {
        data.view_insets = transient;
    }
    data.sanitized()
}

/// Maintains every [`View`] wrapper and forwards its focus.
///
/// Publishes the bound window's [`MediaQueryDataComponent`],
/// keeps the focus-scope [`TabGroup`] present, and forwards focus
/// between the platform window and the subtree (see the module
/// docs for the exact rules).
///
/// Registered by `UiFoundationPlugin` in `Update` directly after
/// [`crate::media_query::sync_media_query_window_components_system`]
/// and before the safe-area walk, so descendants read this frame's per-view
/// values. Hosts scheduling by hand should use the same order.
/// Runs every pass with equality-guarded writes (the
/// display-feature resolve shape): view wrappers are few, and
/// resource/inset changes have no single broadcast query to gate
/// on. Without a bound window — or without the resource — the
/// publish degrades to the window's own values or the existing
/// component, so the system is inert headlessly.
pub fn sync_view_wrappers_system(
    mut commands: Commands,
    mut views: Query<(
        Entity,
        &mut ViewNode,
        Option<&mut MediaQueryDataComponent>,
        Option<&TabGroup>,
    )>,
    windows: Query<&Window>,
    primary_windows: Query<Entity, With<PrimaryWindow>>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    tab_indices: Query<&TabIndex>,
    media: Option<Res<MediaQueryData>>,
    legacy_insets: Option<Res<SafeAreaInsets>>,
    view_padding_res: Option<Res<ViewPaddingInsets>>,
    view_insets_res: Option<Res<ViewInsets>>,
    mut input_focus: Option<ResMut<InputFocus>>,
    soft_keyboard: Option<Res<SoftKeyboardActive>>,
) {
    let soft_keyboard_active = soft_keyboard.is_some_and(|active| active.0);
    let (basis, transient) = crate::media_query::basis_and_transient(
        legacy_insets.as_deref(),
        view_padding_res.as_deref(),
        view_insets_res.as_deref(),
    );
    let resource = media.as_deref();
    // Nested-view set for the focus-stop walk, collected before
    // the mutable iteration borrows the query.
    let view_entities: HashSet<Entity> = views.iter().map(|(entity, ..)| entity).collect();

    for (entity, mut node, mut component, tab_group) in &mut views {
        let window_entity =
            resolve_sync_window(&node, entity, &parents, &windows, &primary_windows);
        let window = window_entity.and_then(|window| windows.get(window).ok());

        // Media publish: from the bound window when one resolves,
        // else the resource mirrors, else the existing component
        // (sanitised), else Flutter's defaults — so a bare
        // hand-spawned `ViewNode` still gains its component.
        let desired = window.map_or_else(
            || {
                resource.map_or_else(
                    || {
                        component
                            .as_deref()
                            .map_or_else(MediaQueryData::default, |existing| {
                                existing.0.clone().sanitized()
                            })
                    },
                    |resource| resource.clone().sanitized(),
                )
            },
            |window| media_for_window(window, resource, basis, transient),
        );
        match component.as_mut() {
            Some(existing) => {
                if existing.0 != desired {
                    existing.0 = desired;
                }
            }
            None => {
                commands
                    .entity(entity)
                    .insert(MediaQueryDataComponent::new(desired));
            }
        }
        if tab_group.is_none() {
            commands.entity(entity).insert(TabGroup {
                order: node.tab_group_order,
                modal: node.modal,
            });
        }

        // Focus forwarding. `scope_has_focus` is sampled per view
        // (an earlier view's gain this frame already moved focus).
        let platform_focus = window.map(|window| window.focused);
        let scope_has_focus = input_focus
            .as_deref()
            .and_then(InputFocus::get)
            .is_some_and(|focused| entity_is_within(focused, entity, &parents));
        let mut focus_within = scope_has_focus;
        match platform_focus {
            Some(true) => {
                if node.focus_requested {
                    node.focus_requested = false;
                }
                if node.last_platform_focus == Some(false)
                    && let Some(stop) =
                        first_focus_stop(entity, &children, &tab_indices, &view_entities)
                    && let Some(focus) = input_focus.as_deref_mut()
                {
                    // Platform gained (forward): enter the scope at
                    // its first stop (`view.dart:286-293`).
                    focus.set(stop, FocusCause::Navigated);
                    focus_within = true;
                }
                if node.last_platform_focus != Some(true) {
                    node.last_platform_focus = Some(true);
                }
            }
            // The hidden input of the on-screen keyboard has the focus of the
            // browser instead of the canvas: the app still has the focus.
            Some(false) if soft_keyboard_active => {}
            Some(false) => {
                if node.last_platform_focus == Some(true) && scope_has_focus {
                    // Platform lost: park focus at the root scope
                    // (`view.dart:294-299`) — no entity focused.
                    if let Some(focus) = input_focus.as_deref_mut() {
                        focus.clear();
                    }
                    focus_within = false;
                }
                let requested = scope_has_focus && focus_within;
                if node.focus_requested != requested {
                    node.focus_requested = requested;
                }
                if node.last_platform_focus != Some(false) {
                    node.last_platform_focus = Some(false);
                }
            }
            None => {}
        }
        if node.focus_within != focus_within {
            node.focus_within = focus_within;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        View, ViewAnchor, ViewAnchorNode, ViewCollection, ViewContext, ViewNode, maybe_view_of,
        nearest_window_entity, sync_view_wrappers_system, view_context_of, view_for_spawn_parent,
        view_of, window_for_spawn_parent,
    };
    use crate::core::{IntoUiElement, ParentElement};
    use crate::input::soft_keyboard::SoftKeyboardActive;
    use crate::layout::{SizedBox, ViewInsets, ViewPaddingInsets};
    use crate::media_query::{
        MediaQueryData, MediaQueryDataComponent, PlatformBrightness, nearest_media_query,
        sync_media_query_system, sync_media_query_window_components_system,
    };
    use bevy::app::{App, Update};
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::{ChildOf, Children};
    use bevy::ecs::schedule::IntoScheduleConfigs;
    use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
    use bevy::input_focus::{FocusCause, InputFocus};
    use bevy::math::Vec2;
    use bevy::prelude::MinimalPlugins;
    use bevy::window::{PrimaryWindow, Window};
    use std::sync::{Arc, Mutex};

    fn test_window(logical_width: f32, logical_height: f32, scale_factor: f32) -> Window {
        let mut window = Window::default();
        window.resolution.set_scale_factor(scale_factor);
        window.resolution.set(logical_width, logical_height);
        window
    }

    fn view_app() -> App {
        let mut app = App::new();
        app.insert_resource(MediaQueryData::default())
            .insert_resource(crate::layout::SafeAreaInsets::default())
            .insert_resource(ViewPaddingInsets::default())
            .insert_resource(ViewInsets::default())
            .init_resource::<InputFocus>()
            .add_systems(
                Update,
                (
                    sync_media_query_system,
                    sync_media_query_window_components_system,
                    sync_view_wrappers_system,
                )
                    .chain(),
            );
        app
    }

    fn spawn_builder(app: &mut App, builder: impl IntoUiElement, parent: Option<Entity>) -> Entity {
        let mut commands = app.world_mut().commands();
        let root = builder.spawn_into(&mut commands, parent);
        app.world_mut().flush();
        root
    }

    fn first_child(app: &App, parent: Entity) -> Option<Entity> {
        app.world()
            .get::<Children>(parent)
            .and_then(|children| children.first().copied())
    }

    fn wrapper_media(app: &App, root: Entity) -> Option<MediaQueryData> {
        app.world()
            .get::<MediaQueryDataComponent>(root)
            .map(|component| component.0.clone())
    }

    fn node_flags(app: &App, root: Entity) -> Option<(Option<bool>, bool, bool)> {
        app.world().get::<ViewNode>(root).map(|node| {
            (
                node.last_platform_focus,
                node.focus_within,
                node.focus_requested,
            )
        })
    }

    #[test]
    fn view_publishes_media_query_from_its_bound_window() {
        // Flutter `View` + `MediaQuery.fromView` (`view.dart:308`):
        // the subtree reads the bound window's size/ratio, never
        // the primary resource's.
        let mut app = view_app();
        let primary = app
            .world_mut()
            .spawn((test_window(800.0, 600.0, 2.0), PrimaryWindow))
            .id();
        let secondary = app.world_mut().spawn(test_window(400.0, 300.0, 1.0)).id();
        let root = spawn_builder(&mut app, View::new(secondary).child(SizedBox::new()), None);
        assert_ne!(primary, secondary);
        app.update();

        let data = wrapper_media(&app, root).unwrap_or_default();
        assert_eq!(data.size, Vec2::new(400.0, 300.0));
        assert_eq!(data.device_pixel_ratio, 1.0);
        assert_eq!(
            app.world().resource::<MediaQueryData>().size,
            Vec2::new(800.0, 600.0),
            "the resource still follows the primary window"
        );

        // Resizing the bound window republish­es in place.
        if let Some(mut window) = app.world_mut().get_mut::<Window>(secondary) {
            window.resolution.set(500.0, 350.0);
        }
        app.update();
        let data = wrapper_media(&app, root).unwrap_or_default();
        assert_eq!(data.size, Vec2::new(500.0, 350.0));
        assert_eq!(
            app.world().resource::<MediaQueryData>().size,
            Vec2::new(800.0, 600.0),
            "a secondary resize never rewrites the primary resource"
        );
    }

    #[test]
    fn view_derives_mirrors_and_insets_without_the_window_sync() {
        // Standalone scheduling: no window-component sync runs, so
        // the wrapper derives size/ratio from the `Window`, the
        // host-fed mirrors (scaler/brightness) from the resource,
        // and padding through the WP-1 mirror rule.
        let mut app = App::new();
        app.insert_resource(
            MediaQueryData::default().with_platform_brightness(PlatformBrightness::Dark),
        )
        .insert_resource(ViewPaddingInsets::new(0.0, 0.0, 34.0, 0.0))
        .insert_resource(ViewInsets::new(0.0, 0.0, 300.0, 0.0))
        .add_systems(Update, sync_view_wrappers_system);
        app.world_mut().resource_mut::<MediaQueryData>().text_scaler =
            crate::display::TextScaler::linear(2.0);
        let window = app.world_mut().spawn(test_window(640.0, 480.0, 1.5)).id();
        let root = spawn_builder(&mut app, View::new(window).child(SizedBox::new()), None);
        app.update();

        let data = wrapper_media(&app, root).unwrap_or_default();
        assert_eq!(data.size, Vec2::new(640.0, 480.0));
        assert_eq!(data.device_pixel_ratio, 1.5);
        assert_eq!(data.text_scaler, crate::display::TextScaler::linear(2.0));
        assert_eq!(data.platform_brightness, PlatformBrightness::Dark);
        assert_eq!(data.view_padding.bottom, 34.0);
        assert_eq!(data.view_insets.bottom, 300.0);
        assert_eq!(data.padding().bottom, 0.0);
    }

    #[test]
    fn view_of_and_context_resolve_nearest_view_and_window() {
        // Flutter `View.of`/`maybeOf` (`view.dart:167-223`): the
        // nearest view wins; the context window is that view's
        // binding, falling back to the nearest `Window` ancestor
        // outside every view.
        let mut app = App::new();
        let primary = app
            .world_mut()
            .spawn((test_window(800.0, 600.0, 2.0), PrimaryWindow))
            .id();
        let secondary = app.world_mut().spawn(test_window(400.0, 300.0, 1.0)).id();
        let outer = app
            .world_mut()
            .spawn(ViewNode::new().with_window(primary))
            .id();
        let inner = app
            .world_mut()
            .spawn((ViewNode::new().with_window(secondary), ChildOf(outer)))
            .id();
        let leaf = app.world_mut().spawn(ChildOf(inner)).id();
        let outer_leaf = app.world_mut().spawn(ChildOf(outer)).id();
        let window_child = app.world_mut().spawn(ChildOf(primary)).id();
        let stray = app.world_mut().spawn_empty().id();

        let found: Arc<Mutex<Vec<(Option<Entity>, ViewContext, Option<Entity>)>>> =
            Arc::new(Mutex::new(Vec::new()));
        let found_in_system = Arc::clone(&found);
        app.add_systems(
            Update,
            move |views: bevy::ecs::system::Query<&ViewNode>,
                  windows: bevy::ecs::system::Query<&Window>,
                  parents: bevy::ecs::system::Query<&ChildOf>| {
                let mut found = found_in_system
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                for entity in [leaf, outer_leaf, window_child, stray] {
                    found.push((
                        view_of(entity, &views, &parents),
                        view_context_of(entity, &views, &windows, &parents),
                        nearest_window_entity(entity, &windows, &parents),
                    ));
                }
            },
        );
        app.update();
        let found = found
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert_eq!(found.len(), 4);
        // Nested leaf: the inner (secondary) view shadows the outer.
        assert_eq!(found[0].0, Some(inner));
        assert_eq!(
            found[0].1,
            ViewContext {
                view: Some(inner),
                window: Some(secondary),
            }
        );
        assert_eq!(found[0].2, None, "no Window ancestor in the chain");
        // Outer leaf: the primary view.
        assert_eq!(found[1].0, Some(outer));
        assert_eq!(
            found[1].1,
            ViewContext {
                view: Some(outer),
                window: Some(primary),
            }
        );
        // Under the window entity itself: no view, window resolves.
        assert_eq!(
            found[1].2, None,
            "the outer view chain has no Window ancestor"
        );
        assert_eq!(
            found[2].1,
            ViewContext {
                view: None,
                window: Some(primary),
            }
        );
        assert_eq!(found[2].2, Some(primary));
        // Stray headless entity: nothing resolves, nothing panics.
        assert_eq!(found[3].0, None);
        assert_eq!(found[3].1, ViewContext::default());

        // Spawn-parent resolution (the `theme_for_spawn_parent`
        // pattern) reads the live hierarchy through the `World`.
        let world = app.world();
        assert_eq!(view_for_spawn_parent(world, leaf), Some(inner));
        assert_eq!(view_for_spawn_parent(world, outer_leaf), Some(outer));
        assert_eq!(view_for_spawn_parent(world, stray), None);
        assert_eq!(window_for_spawn_parent(world, leaf), Some(secondary));
        assert_eq!(window_for_spawn_parent(world, outer_leaf), Some(primary));
        assert_eq!(window_for_spawn_parent(world, window_child), Some(primary));
        assert_eq!(window_for_spawn_parent(world, stray), None);
    }

    #[test]
    fn view_collection_spawns_sibling_views_without_a_node() {
        // `ViewCollection` (`view.dart:704-714`): transparent —
        // each child `View` binds its own window under the same
        // parent, and the returned root is the first view.
        let mut app = view_app();
        let primary = app
            .world_mut()
            .spawn((test_window(800.0, 600.0, 2.0), PrimaryWindow))
            .id();
        let secondary = app.world_mut().spawn(test_window(400.0, 300.0, 1.0)).id();
        let host = app.world_mut().spawn_empty().id();
        let first = spawn_builder(
            &mut app,
            ViewCollection::new()
                .child(View::new(primary).child(SizedBox::new()))
                .child(View::new(secondary).child(SizedBox::new())),
            Some(host),
        );
        app.update();

        let children = app
            .world()
            .get::<Children>(host)
            .map_or_default(|children| children.to_vec());
        assert_eq!(children.len(), 2, "both views hang under the host");
        assert_eq!(Some(first), children.first().copied());
        let sizes: Vec<Vec2> = children
            .iter()
            .map(|entity| wrapper_media(&app, *entity).map_or(Vec2::ZERO, |data| data.size))
            .collect();
        assert_eq!(
            sizes,
            vec![Vec2::new(800.0, 600.0), Vec2::new(400.0, 300.0)]
        );

        // An empty collection still returns a plain root node.
        let empty_root = spawn_builder(&mut app, ViewCollection::new(), Some(host));
        assert!(app.world().get::<bevy::ui::Node>(empty_root).is_some());
    }

    #[test]
    fn view_anchor_keeps_child_in_outer_view_and_side_view_separate() {
        // `ViewAnchor` (`view.dart:741-768`): the child slot keeps
        // the surrounding view's context; the `view` slot resolves
        // to its own bound window (nearest-wins).
        let mut app = view_app();
        let primary = app
            .world_mut()
            .spawn((test_window(800.0, 600.0, 2.0), PrimaryWindow))
            .id();
        let secondary = app.world_mut().spawn(test_window(400.0, 300.0, 1.0)).id();
        let outer = spawn_builder(&mut app, View::new(primary).child(SizedBox::new()), None);
        let anchor = spawn_builder(
            &mut app,
            ViewAnchor::new()
                .child(SizedBox::new())
                .view(View::new(secondary).child(SizedBox::new())),
            Some(outer),
        );
        let main_child = first_child(&app, anchor);
        let side_root = app
            .world()
            .get::<Children>(anchor)
            .and_then(|children| children.get(1).copied());
        let side_leaf = side_root.and_then(|root| first_child(&app, root));
        app.update();

        assert_eq!(
            app.world()
                .get::<ViewAnchorNode>(anchor)
                .map(|node| node.side_view_count),
            Some(1)
        );
        assert_eq!(
            main_child.and_then(|leaf| wrapper_media(&app, leaf)),
            None,
            "the main child carries no media of its own (inherits nearest)"
        );
        let side_size = side_root
            .and_then(|root| wrapper_media(&app, root))
            .map(|data| data.size);
        assert_eq!(side_size, Some(Vec2::new(400.0, 300.0)));

        // Nearest-walk proof for both leaves.
        assert!(
            main_child.is_some() && side_leaf.is_some(),
            "anchor slots spawned"
        );
        let (Some(main_leaf), Some(side_leaf)) = (main_child, side_leaf) else {
            return;
        };
        let found: Arc<Mutex<Vec<(Option<Entity>, Option<MediaQueryData>)>>> =
            Arc::new(Mutex::new(Vec::new()));
        let found_in_system = Arc::clone(&found);
        app.add_systems(
            Update,
            move |views: bevy::ecs::system::Query<&ViewNode>,
                  media: bevy::ecs::system::Query<&MediaQueryDataComponent>,
                  parents: bevy::ecs::system::Query<&ChildOf>| {
                let mut found = found_in_system
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                for entity in [main_leaf, side_leaf] {
                    found.push((
                        maybe_view_of(entity, &views, &parents),
                        nearest_media_query(entity, &media, &parents),
                    ));
                }
            },
        );
        app.update();
        let found = found
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert_eq!(
            found[0].0,
            Some(outer),
            "main child stays in the outer view"
        );
        assert_eq!(
            found[0].1.as_ref().map(|data| data.size),
            Some(Vec2::new(800.0, 600.0))
        );
        assert_eq!(found[1].0, side_root, "side leaf resolves to the side view");
        assert_eq!(
            found[1].1.as_ref().map(|data| data.size),
            Some(Vec2::new(400.0, 300.0))
        );
    }

    #[test]
    fn view_forwards_platform_focus_gain_loss_and_scope_requests() {
        // Flutter `_ViewState` (`view.dart:260-300`): platform gain
        // enters at the first stop, platform loss parks focus, and
        // scope focus while unfocused records a focus request.
        let mut app = view_app();
        let primary = app
            .world_mut()
            .spawn((test_window(800.0, 600.0, 2.0), PrimaryWindow))
            .id();
        let root = spawn_builder(&mut app, View::new(primary).child(SizedBox::new()), None);
        let stop1 = app.world_mut().spawn((TabIndex(0), ChildOf(root))).id();
        let stop2 = app.world_mut().spawn((TabIndex(0), ChildOf(root))).id();
        set_window_focused(&mut app, primary, true);
        app.update();
        // First observation is the baseline: no synthetic gain, so
        // spawning a view in a focused window steals nothing.
        assert_eq!(node_flags(&app, root), Some((Some(true), false, false)));
        assert_eq!(app.world().resource::<InputFocus>().get(), None);

        // Loss while unfocused, then the scope gains focus inside:
        // the request is recorded (`focus_requested`), focus stays.
        set_window_focused(&mut app, primary, false);
        app.update();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(stop2, FocusCause::Navigated);
        app.update();
        assert_eq!(node_flags(&app, root), Some((Some(false), true, true)));
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(stop2));

        // Gain (forward): focus enters at the first stop and the
        // request clears.
        set_window_focused(&mut app, primary, true);
        app.update();
        assert_eq!(node_flags(&app, root), Some((Some(true), true, false)));
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(stop1));

        // Loss: focus parks at the root scope (cleared).
        set_window_focused(&mut app, primary, false);
        app.update();
        assert_eq!(node_flags(&app, root), Some((Some(false), false, false)));
        assert_eq!(app.world().resource::<InputFocus>().get(), None);
    }

    #[test]
    fn an_open_on_screen_keyboard_keeps_the_focus() {
        let mut app = view_app();
        let primary = app
            .world_mut()
            .spawn((test_window(800.0, 600.0, 2.0), PrimaryWindow))
            .id();
        let root = spawn_builder(&mut app, View::new(primary).child(SizedBox::new()), None);
        let stop1 = app.world_mut().spawn((TabIndex(0), ChildOf(root))).id();
        let _stop2 = app.world_mut().spawn((TabIndex(0), ChildOf(root))).id();

        set_window_focused(&mut app, primary, true);
        app.update();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(stop1, FocusCause::Navigated);
        app.update();

        app.world_mut().insert_resource(SoftKeyboardActive(true));
        set_window_focused(&mut app, primary, false);
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(stop1));

        // Without the keyboard, the app has lost the focus.
        app.world_mut().insert_resource(SoftKeyboardActive(false));
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), None);
    }

    fn set_window_focused(app: &mut App, window: Entity, focused: bool) {
        if let Some(mut value) = app.world_mut().get_mut::<Window>(window) {
            value.focused = focused;
        }
    }

    #[test]
    fn view_wrapper_is_headless_safe_and_bare_nodes_get_published() {
        // No window, no resource, no `InputFocus`: the sync is
        // inert beyond publishing defaults, and a hand-spawned
        // bare `ViewNode` gains its component + tab group.
        let mut app = App::new();
        app.add_systems(Update, sync_view_wrappers_system);
        let root = spawn_builder(&mut app, View::inheriting().child(SizedBox::new()), None);
        let bare = app.world_mut().spawn(ViewNode::new()).id();
        app.update();
        app.update();

        assert!(wrapper_media(&app, root).is_some());
        assert!(app.world().get::<TabGroup>(root).is_some());
        assert_eq!(node_flags(&app, root), Some((None, false, false)));
        assert!(wrapper_media(&app, bare).is_some());
        let bare_group = app.world().get::<TabGroup>(bare);
        assert_eq!(bare_group.map(|group| group.order), Some(0));
        assert_eq!(bare_group.map(|group| group.modal), Some(false));
    }

    #[test]
    fn view_builders_round_trip_node_and_tab_group_configuration() {
        let node = ViewNode::new().with_tab_group_order(2).with_modal(true);
        assert_eq!(node.tab_group_order, 2);
        assert!(node.modal);
        assert_eq!(node.window, None);

        let mut app = App::new();
        let window = app.world_mut().spawn(test_window(320.0, 240.0, 1.0)).id();
        let root = spawn_builder(
            &mut app,
            View::new(window)
                .window_opt(None)
                .tab_group_order(3)
                .modal_tab_group(true)
                .child(SizedBox::new()),
            None,
        );
        let group = app.world().get::<TabGroup>(root);
        assert_eq!(
            group.map(|group| (group.order, group.modal)),
            Some((3, true))
        );
        let spawned = app.world().get::<ViewNode>(root);
        assert_eq!(spawned.map(|node| node.window), Some(None));
        assert_eq!(spawned.map(|node| node.tab_group_order), Some(3));

        // Default is the inheriting view.
        let default_view = View::default();
        let root = spawn_builder(&mut app, default_view, None);
        assert!(app.world().get::<ViewNode>(root).is_some());
        assert_eq!(
            app.world().get::<ViewNode>(root).map(|node| node.window),
            Some(None)
        );
    }

    #[test]
    fn plugin_publishes_view_media_from_the_primary_window() {
        // End-to-end through `UiFoundationPlugin`: the view sync
        // runs after the window-component sync in the same frame.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let window = app
            .world_mut()
            .spawn((test_window(1024.0, 768.0, 2.0), PrimaryWindow))
            .id();
        let root = spawn_builder(&mut app, View::new(window).child(SizedBox::new()), None);
        app.update();
        app.update();
        let data = wrapper_media(&app, root).unwrap_or_default();
        assert_eq!(data.size, Vec2::new(1024.0, 768.0));
        assert_eq!(data.device_pixel_ratio, 2.0);
        assert!(app.world().get::<TabGroup>(root).is_some());
    }
}
