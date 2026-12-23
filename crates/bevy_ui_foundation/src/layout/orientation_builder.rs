//! `OrientationBuilder` and `DeviceOrientationBuilder`, equivalent to
//! Flutter's builders in `widgets/orientation_builder.dart` under
//! Bevy's layout model (WP-8/F2).
//!
//! [`OrientationBuilder`] derives the orientation from the incoming
//! *constraints* exactly like Flutter (`constraints.maxWidth >
//! constraints.maxHeight`, fully unbounded ⇒ portrait,
//! `orientation_builder.dart:44-51`). It consumes the same resolved
//! [`BoxConstraints`](super::BoxConstraints) as
//! [`LayoutBuilder`](super::LayoutBuilder) (the reconstructed ancestor
//! interval tightened by the root's own `Node`) and rebuilds only when
//! the orientation flips: extent changes that keep the orientation
//! never re-run the closure.
//!
//! [`DeviceOrientationBuilder`] instead reads the nearest
//! [`MediaQueryData`](crate::MediaQueryData) (`MediaQuery.orientationOf`,
//! `orientation_builder.dart:107-111`). A per-pane
//! [`MediaQueryDataComponent`](crate::MediaQueryDataComponent) shadows
//! the resource.
//!
//! The orientation is derived from the media query's logical size
//! (landscape iff `width > height`, `media_query.dart:913-915`).
//! Bevy/winit reports no device orientation of its own, so the value is
//! host-fed through the media query like every other field (WP-6) —
//! there is no sensor polling.
//!
//! Both builders rebuild in `UiSystems::PostLayout` (registered by
//! `UiFoundationPlugin`) with the one-pass lag documented on
//! [`super::layout_builder`].
//!
//! The canonical spelling is the reusing builder
//! ([`OrientationBuilder::reusing`] /
//! [`DeviceOrientationBuilder::reusing`], ADAPT-09).
//!
//! Like Flutter's `LayoutBuilder`, which retains the child element via
//! `updateChild` on every rebuild (`layout_builder.dart:247`), the
//! closure receives the previous generation's entities and decides
//! itself what survives a flip. A kept child therefore retains its
//! entity — and with it focus, scroll, and text state — across the
//! orientation change.
//!
//! The legacy builders ([`OrientationBuilder::new`] /
//! [`DeviceOrientationBuilder::new`]) keep the historical
//! despawn-then-rebuild behaviour as an explicit opt-out for stateless
//! subtrees that are cheap to respawn wholesale.
//!
//! The direction each pass builds under is resolved per pass like the
//! layout builder's (ADAPT-11). The nearest runtime
//! [`UiDirectionality`](crate::display::UiDirectionality) ancestor wins
//! over the direction captured at spawn (WP-3/C01, kept as the
//! fallback), and the resolved value is re-pushed around every closure
//! call.
//!
//! A resolved-direction change re-runs the closure even at an unchanged
//! orientation (Flutter reads the current inherited `Directionality` at
//! build time, `widgets/basic.dart:202-204`).
//! [`OrientationBuilderNode::force_rebuild`] /
//! [`DeviceOrientationBuilderNode::force_rebuild`] likewise re-run the
//! closure at an unchanged orientation (Flutter's `_needsBuild`,
//! `layout_builder.dart:190-211`).

use std::sync::Arc;

use super::box_constraints::BoxConstraints;
use super::flex::TextDirection;
use super::layout_builder::{
    orientation_from_constraints, resolve_builder_constraints, resolve_builder_direction,
};
use super::runtime_common::{PassThroughNode, ProbeContext};
use super::runtime_flex::{FlexChildKind, FlexContainerNode};
use crate::core::{IntoUiElement, Styled, UiStyle, current_spawn_direction, with_spawn_direction};
use crate::display::UiDirectionality;
use crate::media_query::{
    MediaQueryData, MediaQueryDataComponent, MediaQueryOrientation, nearest_media_query,
};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::ui::{ComputedNode, Node};

/// The orientation builder closure.
///
/// Invoked with the resolved orientation, the builder root entity,
/// and the command buffer to spawn children into (Flutter's
/// `OrientationWidgetBuilder`, `orientation_builder.dart:18`).
pub type OrientationBuilderFn =
    Arc<dyn Fn(MediaQueryOrientation, Entity, &mut Commands) + Send + Sync + 'static>;

/// The device-orientation builder closure; same shape as
/// [`OrientationBuilderFn`], fed from the media query instead of the
/// constraints.
pub type DeviceOrientationBuilderFn = OrientationBuilderFn;

/// The reusing orientation builder closure (ADAPT-09).
///
/// Receives the [`OrientationBuilderContext`] (current orientation,
/// the constraints it derives from, the root, and the previous
/// generation's child entities) plus the command buffer. The
/// previous children are *not* despawned before the call — the
/// closure decides which of them to keep, rebuild, or despawn
/// itself, so state on a kept child (focus, scroll offset, text
/// input) survives the orientation flip.
pub type OrientationBuilderReuseFn =
    Arc<dyn Fn(&OrientationBuilderContext, &mut Commands) + Send + Sync + 'static>;

/// The reusing device-orientation builder closure (ADAPT-09); same
/// shape as [`OrientationBuilderReuseFn`], fed from the media query
/// instead of the constraints.
pub type DeviceOrientationBuilderReuseFn =
    Arc<dyn Fn(&DeviceOrientationBuilderContext, &mut Commands) + Send + Sync + 'static>;

/// The context a [`OrientationBuilderReuseFn`] receives on every
/// accepted rebuild.
#[derive(Debug, Clone, Copy)]
pub struct OrientationBuilderContext<'a> {
    /// The orientation derived from the constraints for this pass.
    pub orientation: MediaQueryOrientation,
    /// The constraints the orientation derives from.
    pub constraints: BoxConstraints,
    /// The builder root entity to parent children under.
    pub root: Entity,
    /// The previous generation's child entities (empty on the first
    /// build). These entities still exist: the closure may keep,
    /// modify, or despawn them through `Commands`.
    pub previous_children: &'a [Entity],
    /// The text direction this pass builds under (see the module
    /// docs): the nearest runtime `UiDirectionality` ancestor,
    /// falling back to the spawn-captured direction.
    pub direction: Option<TextDirection>,
}

/// The context a [`DeviceOrientationBuilderReuseFn`] receives on
/// every accepted rebuild.
#[derive(Debug, Clone, Copy)]
pub struct DeviceOrientationBuilderContext<'a> {
    /// The media-query orientation for this pass.
    pub orientation: MediaQueryOrientation,
    /// The builder root entity to parent children under.
    pub root: Entity,
    /// The previous generation's child entities (empty on the first
    /// build). These entities still exist: the closure may keep,
    /// modify, or despawn them through `Commands`.
    pub previous_children: &'a [Entity],
    /// The text direction this pass builds under (see the module
    /// docs): the nearest runtime `UiDirectionality` ancestor,
    /// falling back to the spawn-captured direction.
    pub direction: Option<TextDirection>,
}

/// The closure an [`OrientationBuilder`] runs on rebuilds.
///
/// Either the legacy despawn-then-build callback, or the reusing
/// callback that receives the previous generation (see
/// [`OrientationBuilderContext`]).
#[derive(Clone)]
pub enum OrientationBuilderCallback {
    /// Legacy: despawn the previous children, then run the closure.
    Legacy(OrientationBuilderFn),
    /// Reusing: keep the previous children alive and let the closure
    /// decide over them.
    Reusing(OrientationBuilderReuseFn),
}

impl OrientationBuilderCallback {
    /// Whether this is the reusing (entity-preserving) callback.
    #[must_use]
    pub const fn is_reusing(&self) -> bool {
        matches!(self, Self::Reusing(_))
    }

    /// Whether both callbacks are the same `Arc` instance (callback
    /// replacement detection, the `LayoutBuilder` rule).
    fn same_instance(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Legacy(a), Self::Legacy(b)) => Arc::ptr_eq(a, b),
            (Self::Reusing(a), Self::Reusing(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl std::fmt::Debug for OrientationBuilderCallback {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Legacy(_) => formatter.write_str("Legacy(<closure>)"),
            Self::Reusing(_) => formatter.write_str("Reusing(<closure>)"),
        }
    }
}

/// The closure a [`DeviceOrientationBuilder`] runs on rebuilds.
///
/// Either the legacy despawn-then-build callback, or the reusing
/// callback that receives the previous generation (see
/// [`DeviceOrientationBuilderContext`]).
#[derive(Clone)]
pub enum DeviceOrientationBuilderCallback {
    /// Legacy: despawn the previous children, then run the closure.
    Legacy(DeviceOrientationBuilderFn),
    /// Reusing: keep the previous children alive and let the closure
    /// decide over them.
    Reusing(DeviceOrientationBuilderReuseFn),
}

impl DeviceOrientationBuilderCallback {
    /// Whether this is the reusing (entity-preserving) callback.
    #[must_use]
    pub const fn is_reusing(&self) -> bool {
        matches!(self, Self::Reusing(_))
    }

    /// Whether both callbacks are the same `Arc` instance (callback
    /// replacement detection, the `LayoutBuilder` rule).
    fn same_instance(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Legacy(a), Self::Legacy(b)) => Arc::ptr_eq(a, b),
            (Self::Reusing(a), Self::Reusing(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl std::fmt::Debug for DeviceOrientationBuilderCallback {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Legacy(_) => formatter.write_str("Legacy(<closure>)"),
            Self::Reusing(_) => formatter.write_str("Reusing(<closure>)"),
        }
    }
}

/// Live state of an [`OrientationBuilder`]: its closure plus the
/// orientation (and constraints) it last built for.
#[derive(bevy::ecs::component::Component, Clone)]
pub struct OrientationBuilderNode {
    /// The rebuild callback (legacy despawn or reusing).
    pub callback: OrientationBuilderCallback,
    /// Orientation the builder last ran with; `None` until the first build.
    pub last_orientation: Option<MediaQueryOrientation>,
    /// Constraints the builder last ran with (bookkeeping for hosts;
    /// the gate itself compares orientations only).
    pub last_constraints: Option<BoxConstraints>,
    /// Children the previous rebuild replaced.
    pub built_children: Vec<Entity>,
    /// Ambient text direction captured at spawn (WP-3/C01); `None`
    /// outside any [`Directionality`](super::Directionality).
    ///
    /// The per-pass fallback (ADAPT-11): the system resolves the
    /// effective direction as the nearest runtime
    /// [`UiDirectionality`](crate::display::UiDirectionality) ancestor
    /// at or above this root, then this field.
    pub direction: Option<TextDirection>,
    /// The resolved direction the last build ran under (ADAPT-11);
    /// a change re-runs the builder even at an unchanged orientation.
    ///
    /// Added by WP-20-1: external struct literals for this component
    /// must set the field (or use [`Self::new`]).
    pub last_direction: Option<TextDirection>,
    /// Host bump counter for [`Self::force_rebuild`].
    pub rebuild_generation: u64,
    /// The [`Self::rebuild_generation`] value the last build consumed.
    pub last_rebuild_generation: u64,
    /// The callback instance the last build ran with (identity forces
    /// a rebuild on replacement, ADAPT-07).
    pub last_built_builder: Option<OrientationBuilderCallback>,
}

impl OrientationBuilderNode {
    /// Creates live state from a legacy orientation builder closure
    /// (despawn + rebuild on every flip).
    #[must_use]
    pub fn new(builder: OrientationBuilderFn) -> Self {
        Self {
            callback: OrientationBuilderCallback::Legacy(builder),
            last_orientation: None,
            last_constraints: None,
            built_children: Vec::new(),
            direction: None,
            last_direction: None,
            rebuild_generation: 0,
            last_rebuild_generation: 0,
            last_built_builder: None,
        }
    }

    /// Creates live state from a reusing orientation builder closure:
    /// previous children survive a flip unless the closure removes
    /// them (ADAPT-09).
    #[must_use]
    pub fn reusing(builder: OrientationBuilderReuseFn) -> Self {
        Self {
            callback: OrientationBuilderCallback::Reusing(builder),
            last_orientation: None,
            last_constraints: None,
            built_children: Vec::new(),
            direction: None,
            last_direction: None,
            rebuild_generation: 0,
            last_rebuild_generation: 0,
            last_built_builder: None,
        }
    }

    /// Whether the callback is the reusing (entity-preserving) one.
    #[must_use]
    pub const fn is_reusing(&self) -> bool {
        self.callback.is_reusing()
    }

    /// Requests a rebuild on the next system pass even if the
    /// orientation is unchanged.
    pub const fn force_rebuild(&mut self) {
        self.rebuild_generation = self.rebuild_generation.wrapping_add(1);
    }
}

impl std::fmt::Debug for OrientationBuilderNode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OrientationBuilderNode")
            .field("callback", &self.callback)
            .field("last_orientation", &self.last_orientation)
            .field("last_constraints", &self.last_constraints)
            .field("built_children", &self.built_children)
            .field("direction", &self.direction)
            .field("last_direction", &self.last_direction)
            .field("rebuild_generation", &self.rebuild_generation)
            .field("last_rebuild_generation", &self.last_rebuild_generation)
            .field("last_built_builder", &self.last_built_builder.is_some())
            .finish()
    }
}

/// Builds its children from the parent widget's orientation.
///
/// Equivalent to Flutter's `OrientationBuilder`
/// (`orientation_builder.dart:32-58`): the orientation is width vs
/// height of the incoming constraints, and the closure runs on the
/// first frame and again only when it flips — a resize that keeps the
/// orientation (most of a drag) never respawns the subtree.
pub struct OrientationBuilder {
    style: UiStyle,
    callback: OrientationBuilderCallback,
}

impl OrientationBuilder {
    /// Creates an orientation builder root running `builder` with the
    /// orientation derived from its incoming constraints.
    ///
    /// The legacy path: every flip (and every forced/direction
    /// rebuild) despawns the previous children first, so child state
    /// does not survive the flip. Prefer [`Self::reusing`] — the
    /// canonical path for adaptive/stateful subtrees (ADAPT-09) —
    /// to keep child entities (and their state) across flips.
    #[must_use]
    pub fn new(
        builder: impl Fn(MediaQueryOrientation, Entity, &mut Commands) + Send + Sync + 'static,
    ) -> Self {
        Self {
            style: UiStyle::default(),
            callback: OrientationBuilderCallback::Legacy(Arc::new(builder)),
        }
    }

    /// Creates an orientation builder from a shared legacy closure.
    #[must_use]
    pub fn from_arc(builder: OrientationBuilderFn) -> Self {
        Self {
            style: UiStyle::default(),
            callback: OrientationBuilderCallback::Legacy(builder),
        }
    }

    /// Creates an orientation builder whose closure keeps previous
    /// children.
    ///
    /// On a flip the closure receives an [`OrientationBuilderContext`]
    /// with the previous generation's entities and decides itself what
    /// survives (ADAPT-09). A child left untouched keeps its entity —
    /// focus, scroll, and text state included — across the flip, like
    /// Flutter's retained child element (`layout_builder.dart:247`).
    #[must_use]
    pub fn reusing(
        builder: impl Fn(&OrientationBuilderContext, &mut Commands) + Send + Sync + 'static,
    ) -> Self {
        Self {
            style: UiStyle::default(),
            callback: OrientationBuilderCallback::Reusing(Arc::new(builder)),
        }
    }

    /// Creates a reusing orientation builder from a shared closure.
    #[must_use]
    pub fn reusing_from_arc(builder: OrientationBuilderReuseFn) -> Self {
        Self {
            style: UiStyle::default(),
            callback: OrientationBuilderCallback::Reusing(builder),
        }
    }
}

impl std::fmt::Debug for OrientationBuilder {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OrientationBuilder")
            .field("style", &self.style)
            .finish_non_exhaustive()
    }
}

impl Styled for OrientationBuilder {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl IntoUiElement for OrientationBuilder {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self { style, callback } = self;
        let root = style.spawn_node_entity(commands, parent);
        let mut node = match callback {
            OrientationBuilderCallback::Legacy(builder) => OrientationBuilderNode::new(builder),
            OrientationBuilderCallback::Reusing(builder) => {
                OrientationBuilderNode::reusing(builder)
            }
        };
        node.direction = current_spawn_direction();
        commands.entity(root).insert(node);
        root
    }
}

/// Live state of a [`DeviceOrientationBuilder`]: its closure plus the
/// media-query orientation it last built for.
#[derive(bevy::ecs::component::Component, Clone)]
pub struct DeviceOrientationBuilderNode {
    /// The rebuild callback (legacy despawn or reusing).
    pub callback: DeviceOrientationBuilderCallback,
    /// Orientation the builder last ran with; `None` until the first build.
    pub last_orientation: Option<MediaQueryOrientation>,
    /// Children the previous rebuild replaced.
    pub built_children: Vec<Entity>,
    /// Ambient text direction captured at spawn (WP-3/C01); `None`
    /// outside any [`Directionality`](super::Directionality).
    ///
    /// The per-pass fallback (ADAPT-11): the system resolves the
    /// effective direction as the nearest runtime
    /// [`UiDirectionality`](crate::display::UiDirectionality) ancestor
    /// at or above this root, then this field.
    pub direction: Option<TextDirection>,
    /// The resolved direction the last build ran under (ADAPT-11);
    /// a change re-runs the builder even at an unchanged orientation.
    ///
    /// Added by WP-20-1: external struct literals for this component
    /// must set the field (or use [`Self::new`]).
    pub last_direction: Option<TextDirection>,
    /// Host bump counter for [`Self::force_rebuild`].
    pub rebuild_generation: u64,
    /// The [`Self::rebuild_generation`] value the last build consumed.
    pub last_rebuild_generation: u64,
    /// The callback instance the last build ran with (identity forces
    /// a rebuild on replacement, ADAPT-07).
    pub last_built_builder: Option<DeviceOrientationBuilderCallback>,
}

impl DeviceOrientationBuilderNode {
    /// Creates live state from a legacy device-orientation builder
    /// closure (despawn + rebuild on every flip).
    #[must_use]
    pub fn new(builder: DeviceOrientationBuilderFn) -> Self {
        Self {
            callback: DeviceOrientationBuilderCallback::Legacy(builder),
            last_orientation: None,
            built_children: Vec::new(),
            direction: None,
            last_direction: None,
            rebuild_generation: 0,
            last_rebuild_generation: 0,
            last_built_builder: None,
        }
    }

    /// Creates live state from a reusing device-orientation builder
    /// closure: previous children survive a flip unless the closure
    /// removes them (ADAPT-09).
    #[must_use]
    pub fn reusing(builder: DeviceOrientationBuilderReuseFn) -> Self {
        Self {
            callback: DeviceOrientationBuilderCallback::Reusing(builder),
            last_orientation: None,
            built_children: Vec::new(),
            direction: None,
            last_direction: None,
            rebuild_generation: 0,
            last_rebuild_generation: 0,
            last_built_builder: None,
        }
    }

    /// Whether the callback is the reusing (entity-preserving) one.
    #[must_use]
    pub const fn is_reusing(&self) -> bool {
        self.callback.is_reusing()
    }

    /// Requests a rebuild on the next system pass even if the
    /// orientation is unchanged.
    pub const fn force_rebuild(&mut self) {
        self.rebuild_generation = self.rebuild_generation.wrapping_add(1);
    }
}

impl std::fmt::Debug for DeviceOrientationBuilderNode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DeviceOrientationBuilderNode")
            .field("callback", &self.callback)
            .field("last_orientation", &self.last_orientation)
            .field("built_children", &self.built_children)
            .field("direction", &self.direction)
            .field("last_direction", &self.last_direction)
            .field("rebuild_generation", &self.rebuild_generation)
            .field("last_rebuild_generation", &self.last_rebuild_generation)
            .field("last_built_builder", &self.last_built_builder.is_some())
            .finish()
    }
}

/// Builds its children from the *device* (media-query) orientation.
///
/// Equivalent to Flutter's `DeviceOrientationBuilder`
/// (`orientation_builder.dart:97-112`): the orientation comes from
/// [`nearest_media_query`] (a per-pane
/// [`MediaQueryDataComponent`] shadows the resource), falling back to
/// the [`MediaQueryData`] resource and finally to portrait defaults.
/// The closure runs on the first frame and again only when that
/// orientation flips, when the resolved direction changes
/// (ADAPT-11), when forced, or when the closure is replaced.
pub struct DeviceOrientationBuilder {
    style: UiStyle,
    callback: DeviceOrientationBuilderCallback,
}

impl DeviceOrientationBuilder {
    /// Creates a device-orientation builder root running `builder`
    /// with the media-query orientation.
    ///
    /// The legacy path: every flip (and every forced/direction
    /// rebuild) despawns the previous children first, so child state
    /// does not survive the flip. Prefer [`Self::reusing`] — the
    /// canonical path for adaptive/stateful subtrees (ADAPT-09) —
    /// to keep child entities (and their state) across flips.
    #[must_use]
    pub fn new(
        builder: impl Fn(MediaQueryOrientation, Entity, &mut Commands) + Send + Sync + 'static,
    ) -> Self {
        Self {
            style: UiStyle::default(),
            callback: DeviceOrientationBuilderCallback::Legacy(Arc::new(builder)),
        }
    }

    /// Creates a device-orientation builder from a shared legacy
    /// closure.
    #[must_use]
    pub fn from_arc(builder: DeviceOrientationBuilderFn) -> Self {
        Self {
            style: UiStyle::default(),
            callback: DeviceOrientationBuilderCallback::Legacy(builder),
        }
    }

    /// Creates a device-orientation builder whose closure keeps
    /// previous children.
    ///
    /// On a flip the closure receives a
    /// [`DeviceOrientationBuilderContext`] with the previous
    /// generation's entities and decides itself what survives
    /// (ADAPT-09). A child left untouched keeps its entity — focus,
    /// scroll, and text state included — across the flip, like
    /// Flutter's retained child element (`layout_builder.dart:247`).
    #[must_use]
    pub fn reusing(
        builder: impl Fn(&DeviceOrientationBuilderContext, &mut Commands) + Send + Sync + 'static,
    ) -> Self {
        Self {
            style: UiStyle::default(),
            callback: DeviceOrientationBuilderCallback::Reusing(Arc::new(builder)),
        }
    }

    /// Creates a reusing device-orientation builder from a shared
    /// closure.
    #[must_use]
    pub fn reusing_from_arc(builder: DeviceOrientationBuilderReuseFn) -> Self {
        Self {
            style: UiStyle::default(),
            callback: DeviceOrientationBuilderCallback::Reusing(builder),
        }
    }
}

impl std::fmt::Debug for DeviceOrientationBuilder {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DeviceOrientationBuilder")
            .field("style", &self.style)
            .finish_non_exhaustive()
    }
}

impl Styled for DeviceOrientationBuilder {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl IntoUiElement for DeviceOrientationBuilder {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self { style, callback } = self;
        let root = style.spawn_node_entity(commands, parent);
        let mut node = match callback {
            DeviceOrientationBuilderCallback::Legacy(builder) => {
                DeviceOrientationBuilderNode::new(builder)
            }
            DeviceOrientationBuilderCallback::Reusing(builder) => {
                DeviceOrientationBuilderNode::reusing(builder)
            }
        };
        node.direction = current_spawn_direction();
        commands.entity(root).insert(node);
        root
    }
}

/// Whether a rebuild was forced by generation bump or callback
/// replacement (shared by both orientation systems, ADAPT-07).
const fn forced_rebuild(generation: u64, last_generation: u64, replaced: bool) -> bool {
    replaced || generation != last_generation
}

/// Rebuilds [`OrientationBuilder`] subtrees on an orientation flip.
///
/// Registered by `UiFoundationPlugin` in `UiSystems::PostLayout` next
/// to [`update_layout_builders_system`](super::update_layout_builders_system),
/// which shares the constraint resolution. A resolved-direction
/// change (ADAPT-11) also rebuilds, at an unchanged orientation.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system parameters are injected by position; grouping them would invent a throwaway config type"
)]
pub fn update_orientation_builders_system(
    parents: Query<&ChildOf>,
    computed: Query<&ComputedNode>,
    children: Query<&Children>,
    directions: Query<&UiDirectionality>,
    mut builders: Query<(Entity, &mut OrientationBuilderNode)>,
    nodes: Query<&mut Node>,
    flex_containers: Query<&FlexContainerNode>,
    flex_children: Query<&FlexChildKind>,
    pass_throughs: Query<&PassThroughNode>,
    mut commands: Commands,
    context: ProbeContext,
) {
    for (entity, mut node) in &mut builders {
        let constraints = resolve_builder_constraints(
            entity,
            &parents,
            &children,
            &computed,
            &nodes,
            &flex_containers,
            &flex_children,
            &pass_throughs,
            context.viewport_for(entity),
        );
        let orientation = orientation_from_constraints(&constraints);
        // ADAPT-11: per-pass direction (nearest runtime ancestor over
        // the spawn capture); a change re-runs at unchanged orientation.
        let direction = resolve_builder_direction(entity, &directions, &parents, node.direction);
        let direction_changed = node.last_orientation.is_some() && node.last_direction != direction;
        let replaced = node
            .last_built_builder
            .as_ref()
            .is_none_or(|last| !last.same_instance(&node.callback));
        let forced = direction_changed
            || forced_rebuild(
                node.rebuild_generation,
                node.last_rebuild_generation,
                replaced,
            );
        if !forced && node.last_orientation == Some(orientation) {
            continue;
        }
        let previous: Vec<Entity> = children.get(entity).map_or_else(
            |_| Vec::new(),
            |children| children.iter().copied().collect(),
        );
        let callback = node.callback.clone();
        node.last_orientation = Some(orientation);
        node.last_constraints = Some(constraints);
        node.last_direction = direction;
        node.last_rebuild_generation = node.rebuild_generation;
        node.last_built_builder = Some(node.callback.clone());
        match callback {
            OrientationBuilderCallback::Legacy(builder) => {
                for child in &previous {
                    commands.entity(*child).despawn();
                }
                node.built_children = previous;
                with_spawn_direction(direction, || {
                    builder(orientation, entity, &mut commands);
                });
            }
            OrientationBuilderCallback::Reusing(builder) => {
                node.built_children = Vec::new();
                let context = OrientationBuilderContext {
                    orientation,
                    constraints,
                    root: entity,
                    previous_children: &previous,
                    direction,
                };
                with_spawn_direction(direction, || {
                    builder(&context, &mut commands);
                });
            }
        }
    }
}

/// Rebuilds [`DeviceOrientationBuilder`] subtrees on a flip.
///
/// The orientation is read every pass through
/// [`nearest_media_query`] — the walk is depth-capped, and the
/// orientation comparison gates all spawning, so steady-state frames
/// only pay the walk.
///
/// Registered by `UiFoundationPlugin` in `UiSystems::PostLayout`,
/// after the media-query sync has published this frame's
/// window/resource values. A resolved-direction change (ADAPT-11,
/// nearest runtime ancestor over the spawn capture) also rebuilds, at
/// an unchanged orientation.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system parameters are injected by position; grouping them would invent a throwaway config type"
)]
pub fn update_device_orientation_builders_system(
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    directions: Query<&UiDirectionality>,
    media_components: Query<&MediaQueryDataComponent>,
    media: Option<Res<MediaQueryData>>,
    mut builders: Query<(Entity, &mut DeviceOrientationBuilderNode)>,
    mut commands: Commands,
) {
    for (entity, mut node) in &mut builders {
        let data = nearest_media_query(entity, &media_components, &parents)
            .or_else(|| media.as_deref().cloned())
            .unwrap_or_default();
        let orientation = data.orientation();
        // ADAPT-11: per-pass direction (nearest runtime ancestor over
        // the spawn capture); a change re-runs at unchanged orientation.
        let direction = resolve_builder_direction(entity, &directions, &parents, node.direction);
        let direction_changed = node.last_orientation.is_some() && node.last_direction != direction;
        let replaced = node
            .last_built_builder
            .as_ref()
            .is_none_or(|last| !last.same_instance(&node.callback));
        let forced = direction_changed
            || forced_rebuild(
                node.rebuild_generation,
                node.last_rebuild_generation,
                replaced,
            );
        if !forced && node.last_orientation == Some(orientation) {
            continue;
        }
        let previous: Vec<Entity> = children.get(entity).map_or_else(
            |_| Vec::new(),
            |children| children.iter().copied().collect(),
        );
        let callback = node.callback.clone();
        node.last_orientation = Some(orientation);
        node.last_direction = direction;
        node.last_rebuild_generation = node.rebuild_generation;
        node.last_built_builder = Some(node.callback.clone());
        match callback {
            DeviceOrientationBuilderCallback::Legacy(builder) => {
                for child in &previous {
                    commands.entity(*child).despawn();
                }
                node.built_children = previous;
                with_spawn_direction(direction, || {
                    builder(orientation, entity, &mut commands);
                });
            }
            DeviceOrientationBuilderCallback::Reusing(builder) => {
                node.built_children = Vec::new();
                let context = DeviceOrientationBuilderContext {
                    orientation,
                    root: entity,
                    previous_children: &previous,
                    direction,
                };
                with_spawn_direction(direction, || {
                    builder(&context, &mut commands);
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DeviceOrientationBuilderNode, OrientationBuilder, OrientationBuilderNode,
        update_device_orientation_builders_system, update_orientation_builders_system,
    };
    use crate::core::{IntoUiElement, current_spawn_direction};
    use crate::display::UiDirectionality;
    use crate::layout::TextDirection;
    use crate::media_query::{MediaQueryData, MediaQueryDataComponent, MediaQueryOrientation};
    use bevy::app::{App, Update};
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::system::Commands;
    use bevy::math::Vec2;
    use bevy::ui::{Node, Val};
    use std::sync::{Arc, Mutex};

    #[allow(
        clippy::expect_used,
        reason = "test mutex poison is a hard test failure"
    )]
    fn orientation_log() -> (
        Arc<Mutex<Vec<MediaQueryOrientation>>>,
        Arc<dyn Fn(MediaQueryOrientation, Entity, &mut Commands) + Send + Sync>,
    ) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let log_in_builder = Arc::clone(&log);
        let builder: Arc<dyn Fn(MediaQueryOrientation, Entity, &mut Commands) + Send + Sync> =
            Arc::new(move |orientation, _root, _commands| {
                log_in_builder.lock().expect("test mutex").push(orientation);
            });
        (log, builder)
    }

    #[allow(
        clippy::expect_used,
        reason = "test mutex poison is a hard test failure"
    )]
    fn orientation_direction_log() -> (
        Arc<Mutex<Vec<(MediaQueryOrientation, Option<TextDirection>)>>>,
        Arc<dyn Fn(MediaQueryOrientation, Entity, &mut Commands) + Send + Sync>,
    ) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let log_in_builder = Arc::clone(&log);
        let builder: Arc<dyn Fn(MediaQueryOrientation, Entity, &mut Commands) + Send + Sync> =
            Arc::new(move |orientation, _root, _commands| {
                log_in_builder
                    .lock()
                    .expect("test mutex")
                    .push((orientation, current_spawn_direction()));
            });
        (log, builder)
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "WP-8 orientation regression: log lock poison is a hard test failure"
    )]
    fn orientation_builder_unbounded_is_portrait_and_flip_rebuilds_once() {
        // Flutter `orientation_builder.dart:44-51`: fully unbounded
        // constraints prefer portrait; only a maxima flip rebuilds.
        let (log, builder) = orientation_log();
        let mut app = App::new();
        app.add_systems(Update, update_orientation_builders_system);
        {
            let mut commands = app.world_mut().commands();
            OrientationBuilder::from_arc(builder).spawn_into(&mut commands, None);
        }
        app.world_mut().flush();
        app.update();
        assert_eq!(
            log.lock().expect("test mutex").as_slice(),
            [MediaQueryOrientation::Portrait],
            "unbounded constraints are portrait"
        );

        // A definite landscape parent flips exactly once; a further
        // landscape resize is silent.
        let parent = app
            .world_mut()
            .spawn(Node {
                width: Val::Px(400.0),
                height: Val::Px(300.0),
                ..Default::default()
            })
            .id();
        let (log2, builder2) = orientation_log();
        app.world_mut().spawn((
            ChildOf(parent),
            Node::default(),
            OrientationBuilderNode::new(builder2),
        ));
        app.update();
        assert_eq!(
            log2.lock().expect("test mutex").as_slice(),
            [MediaQueryOrientation::Landscape]
        );
        if let Some(mut style) = app.world_mut().entity_mut(parent).get_mut::<Node>() {
            style.width = Val::Px(420.0);
        }
        app.update();
        assert_eq!(
            log2.lock().expect("test mutex").len(),
            1,
            "same-orientation resize does not rebuild"
        );
        if let Some(mut style) = app.world_mut().entity_mut(parent).get_mut::<Node>() {
            style.height = Val::Px(500.0);
        }
        app.update();
        assert_eq!(
            log2.lock().expect("test mutex").as_slice(),
            [
                MediaQueryOrientation::Landscape,
                MediaQueryOrientation::Portrait
            ],
            "the flip rebuilds exactly once with the new orientation"
        );
        let _ = &log;
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "WP-8 device-orientation regression: log lock poison is a hard test failure"
    )]
    fn device_orientation_builder_tracks_resource_then_pane_shadow() {
        // `orientation_builder.dart:107-111`: orientation from
        // `MediaQuery.orientationOf` — the nearest component shadows
        // the resource (pane shadowing, WP-6).
        let (log, builder) = orientation_log();
        let mut app = App::new();
        app.add_systems(Update, update_device_orientation_builders_system);
        app.insert_resource(MediaQueryData::new(Vec2::new(800.0, 600.0), 1.0));
        let root = app
            .world_mut()
            .spawn(DeviceOrientationBuilderNode::new(builder))
            .id();
        app.update();
        assert_eq!(
            log.lock().expect("test mutex").as_slice(),
            [MediaQueryOrientation::Landscape],
            "resource size 800x600 is landscape (media_query.dart:913-915)"
        );

        // Resource flips to portrait.
        app.insert_resource(MediaQueryData::new(Vec2::new(600.0, 800.0), 1.0));
        app.update();
        assert_eq!(
            log.lock().expect("test mutex").as_slice(),
            [
                MediaQueryOrientation::Landscape,
                MediaQueryOrientation::Portrait
            ]
        );

        // A pane component on the builder root shadows the resource.
        app.world_mut()
            .entity_mut(root)
            .insert(MediaQueryDataComponent::new(MediaQueryData::new(
                Vec2::new(900.0, 400.0),
                1.0,
            )));
        app.update();
        assert_eq!(
            log.lock().expect("test mutex").as_slice(),
            [
                MediaQueryOrientation::Landscape,
                MediaQueryOrientation::Portrait,
                MediaQueryOrientation::Landscape
            ],
            "nearest component wins over the resource"
        );

        // Steady state: no further rebuilds; force_rebuild re-runs.
        app.update();
        assert_eq!(log.lock().expect("test mutex").len(), 3);
        if let Some(mut node) = app
            .world_mut()
            .entity_mut(root)
            .get_mut::<DeviceOrientationBuilderNode>()
        {
            node.force_rebuild();
        }
        app.update();
        assert_eq!(log.lock().expect("test mutex").len(), 4);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-11 orientation regression: log lock poison is a hard test failure"
    )]
    fn orientation_builder_runtime_direction_toggle_rebuilds_at_same_orientation() {
        // ADAPT-11 (`widgets/basic.dart:202-204`): the direction is
        // read at build time, so toggling the runtime ancestor
        // re-runs the builder under the new direction even though
        // the constraint orientation (400x300 landscape) is unchanged
        // — the spawn capture alone would stay stale LTR.
        let (log, builder) = orientation_direction_log();
        let mut app = App::new();
        app.add_systems(Update, update_orientation_builders_system);
        let parent = app
            .world_mut()
            .spawn((
                Node {
                    width: Val::Px(400.0),
                    height: Val::Px(300.0),
                    ..Default::default()
                },
                UiDirectionality::ltr(),
            ))
            .id();
        app.world_mut().spawn((
            ChildOf(parent),
            Node::default(),
            OrientationBuilderNode::new(builder),
        ));
        app.update();
        assert_eq!(
            log.lock().expect("test mutex").as_slice(),
            [(MediaQueryOrientation::Landscape, Some(TextDirection::Ltr))],
            "first build resolves the LTR ancestor (400>300 landscape)"
        );
        app.update();
        assert_eq!(log.lock().expect("test mutex").len(), 1, "steady state");

        if let Some(mut direction) = app
            .world_mut()
            .entity_mut(parent)
            .get_mut::<UiDirectionality>()
        {
            *direction = UiDirectionality::rtl();
        }
        app.update();
        assert_eq!(
            log.lock().expect("test mutex").as_slice(),
            [
                (MediaQueryOrientation::Landscape, Some(TextDirection::Ltr)),
                (MediaQueryOrientation::Landscape, Some(TextDirection::Rtl)),
            ],
            "the RTL toggle re-runs at an unchanged orientation, under RTL"
        );
        app.update();
        assert_eq!(log.lock().expect("test mutex").len(), 2, "settled again");
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-11 device-orientation regression: log lock poison is a hard test failure"
    )]
    fn device_orientation_builder_runtime_direction_toggle_rebuilds_at_same_orientation() {
        // ADAPT-11 device twin: the media-query orientation stays
        // landscape (800x600, `media_query.dart:913-915`) while the
        // runtime direction toggles — the builder must still re-run
        // under the new direction.
        let (log, builder) = orientation_direction_log();
        let mut app = App::new();
        app.add_systems(Update, update_device_orientation_builders_system);
        app.insert_resource(MediaQueryData::new(Vec2::new(800.0, 600.0), 1.0));
        let parent = app
            .world_mut()
            .spawn((Node::default(), UiDirectionality::ltr()))
            .id();
        app.world_mut()
            .spawn((ChildOf(parent), DeviceOrientationBuilderNode::new(builder)));
        app.update();
        assert_eq!(
            log.lock().expect("test mutex").as_slice(),
            [(MediaQueryOrientation::Landscape, Some(TextDirection::Ltr))],
            "first build resolves the LTR ancestor over the resource"
        );
        app.update();
        assert_eq!(log.lock().expect("test mutex").len(), 1, "steady state");

        if let Some(mut direction) = app
            .world_mut()
            .entity_mut(parent)
            .get_mut::<UiDirectionality>()
        {
            *direction = UiDirectionality::rtl();
        }
        app.update();
        assert_eq!(
            log.lock().expect("test mutex").as_slice(),
            [
                (MediaQueryOrientation::Landscape, Some(TextDirection::Ltr)),
                (MediaQueryOrientation::Landscape, Some(TextDirection::Rtl)),
            ],
            "the RTL toggle re-runs at an unchanged orientation, under RTL"
        );
        app.update();
        assert_eq!(log.lock().expect("test mutex").len(), 2, "settled again");
    }

    #[derive(bevy::ecs::component::Component)]
    struct OrientationKeepMarker;

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-09 reusing regression: builder root access is a hard test failure"
    )]
    fn reusing_orientation_builder_keeps_child_state_and_focus_across_flip() {
        // ADAPT-09 (`layout_builder.dart:247` element retention): a
        // reusing builder's kept child survives an orientation flip
        // with its entity, marker, scroll offset, and keyboard focus
        // intact — Flutter's `updateChild` retention, ECS-spelled.
        use bevy::ecs::hierarchy::Children;
        use bevy::input_focus::{FocusCause, InputFocus};
        use bevy::ui::ScrollPosition;

        let mut app = App::new();
        app.init_resource::<InputFocus>();
        app.add_systems(Update, update_orientation_builders_system);
        let parent = app
            .world_mut()
            .spawn(Node {
                width: Val::Px(400.0),
                height: Val::Px(300.0),
                ..Default::default()
            })
            .id();
        let root = app
            .world_mut()
            .spawn((
                ChildOf(parent),
                Node::default(),
                OrientationBuilderNode::reusing(Arc::new(|ctx, commands| {
                    if ctx.previous_children.is_empty() {
                        commands.spawn((
                            ChildOf(ctx.root),
                            Node::default(),
                            OrientationKeepMarker,
                            ScrollPosition(Vec2::new(5.0, 42.0)),
                        ));
                    }
                    // Otherwise keep the previous generation untouched.
                })),
            ))
            .id();
        app.update();
        let child = app
            .world()
            .get::<Children>(root)
            .expect("builder root has children")
            .iter()
            .next()
            .copied()
            .expect("one built child");
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(child, FocusCause::Navigated);

        // Flip landscape -> portrait (400x300 -> 400x500).
        if let Some(mut style) = app.world_mut().entity_mut(parent).get_mut::<Node>() {
            style.height = Val::Px(500.0);
        }
        app.update();

        let kept: Vec<Entity> = app
            .world()
            .get::<Children>(root)
            .expect("builder root has children")
            .iter()
            .copied()
            .collect();
        assert_eq!(kept, [child], "kept child entity survived the flip");
        assert!(
            app.world().get::<OrientationKeepMarker>(child).is_some(),
            "marker component survived the flip"
        );
        assert_eq!(
            app.world()
                .get::<ScrollPosition>(child)
                .map(|position| position.0),
            Some(Vec2::new(5.0, 42.0)),
            "scroll offset survived the flip"
        );
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(child),
            "keyboard focus stayed on the kept child"
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-09 legacy counter-probe: builder root access is a hard test failure"
    )]
    fn legacy_orientation_builder_despawns_children_on_flip() {
        // ADAPT-09 opt-out counter-probe: the legacy builder keeps
        // the historical despawn-then-rebuild behaviour, so the
        // flipped subtree is a fresh entity.
        use bevy::ecs::hierarchy::Children;

        let mut app = App::new();
        app.add_systems(Update, update_orientation_builders_system);
        let parent = app
            .world_mut()
            .spawn(Node {
                width: Val::Px(400.0),
                height: Val::Px(300.0),
                ..Default::default()
            })
            .id();
        let root = app
            .world_mut()
            .spawn((
                ChildOf(parent),
                Node::default(),
                OrientationBuilderNode::new(Arc::new(|_orientation, root, commands| {
                    commands.spawn((ChildOf(root), Node::default(), OrientationKeepMarker));
                })),
            ))
            .id();
        app.update();
        let first_child = app
            .world()
            .get::<Children>(root)
            .expect("builder root has children")
            .iter()
            .next()
            .copied()
            .expect("one built child");

        if let Some(mut style) = app.world_mut().entity_mut(parent).get_mut::<Node>() {
            style.height = Val::Px(500.0);
        }
        app.update();

        let rebuilt_child = app
            .world()
            .get::<Children>(root)
            .expect("builder root has children")
            .iter()
            .next()
            .copied()
            .expect("one rebuilt child");
        assert_ne!(
            rebuilt_child, first_child,
            "legacy path respawns its children (documented opt-out)"
        );
        assert!(
            app.world()
                .get::<OrientationKeepMarker>(first_child)
                .is_none(),
            "the previous generation was despawned"
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-09 device reusing regression: builder root access is a hard test failure"
    )]
    fn reusing_device_orientation_builder_keeps_child_state_and_focus_across_flip() {
        // ADAPT-09 device twin: the media-query orientation flip
        // (800x600 landscape -> 600x800 portrait) keeps the reusing
        // builder's child entity, state, and focus.
        use bevy::ecs::hierarchy::Children;
        use bevy::input_focus::{FocusCause, InputFocus};
        use bevy::ui::ScrollPosition;

        let mut app = App::new();
        app.init_resource::<InputFocus>();
        app.add_systems(Update, update_device_orientation_builders_system);
        app.insert_resource(MediaQueryData::new(Vec2::new(800.0, 600.0), 1.0));
        let root = app
            .world_mut()
            .spawn(DeviceOrientationBuilderNode::reusing(Arc::new(
                |ctx, commands| {
                    if ctx.previous_children.is_empty() {
                        commands.spawn((
                            ChildOf(ctx.root),
                            Node::default(),
                            OrientationKeepMarker,
                            ScrollPosition(Vec2::new(7.0, 42.0)),
                        ));
                    }
                    // Otherwise keep the previous generation untouched.
                },
            )))
            .id();
        app.update();
        let child = app
            .world()
            .get::<Children>(root)
            .expect("builder root has children")
            .iter()
            .next()
            .copied()
            .expect("one built child");
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(child, FocusCause::Navigated);

        app.insert_resource(MediaQueryData::new(Vec2::new(600.0, 800.0), 1.0));
        app.update();

        let kept: Vec<Entity> = app
            .world()
            .get::<Children>(root)
            .expect("builder root has children")
            .iter()
            .copied()
            .collect();
        assert_eq!(kept, [child], "kept child entity survived the flip");
        assert!(
            app.world().get::<OrientationKeepMarker>(child).is_some(),
            "marker component survived the flip"
        );
        assert_eq!(
            app.world()
                .get::<ScrollPosition>(child)
                .map(|position| position.0),
            Some(Vec2::new(7.0, 42.0)),
            "scroll offset survived the flip"
        );
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(child),
            "keyboard focus stayed on the kept child"
        );
    }
}
