//! GPUI-inspired native Bevy ECS reactive bindings.
//!
//! Bindings keep leaf widgets in sync with a [`Resource`] without macros,
//! observers, or an external runtime.
//!
//! Every sync system is change-gated (WP-17/REA-02): bindings run when the
//! bound resource changed, or when the binding itself was just
//! `Added`/`Changed`; settled bindings are not even iterated on idle frames.
//!
//! The [`KeyedList`] row-alive check is the one exception: it runs before
//! that gate so externally despawned rows are noticed even on idle frames.
//!
//! Registration through [`AppReactiveUiExt`] is idempotent (a second call
//! for the same resource registers no duplicate systems), and
//! [`ReactiveEffect`]/[`ReactiveBuilder`] accept an optional `on_dispose`
//! callback that runs exactly once when the binding goes away.
//!
//! - [`ReactiveText`] writes a derived string into [`Text`].
//! - [`ReactiveVisible`] toggles [`Node::display`] from a predicate.
//! - [`ReactiveProgress`] drives [`Node::width`] from a clamped fraction.
//! - [`ReactiveEffect`] runs an arbitrary rebuild callback, the Bevy equivalent of Flutter's
//!   `ListenableBuilder` / `ValueListenableBuilder`.
//! - [`ReactiveBuilder`] returns a UI element for the current resource value (or
//!   [`ReactiveOutput::Keep`] to retain the previous child entity), the widget-returning form
//!   of the same Flutter builders.
//! - [`KeyedList`] reconciles a dynamic child list by stable key while preserving the entities
//!   of rows that survive a change (focus, scroll, and animations stay intact).
//! - [`ValueNotifier`] equality-gates writes so a same-value `set` does not bump the resource
//!   change tick and therefore does not re-run any of the systems above.
//!
//! Register the systems for a resource with [`AppReactiveUiExt::register_reactive_resource`]
//! and [`AppReactiveUiExt::register_keyed_list`].
//!
//! ```ignore
//! app.register_reactive_resource::<MyModel>()
//!     .register_keyed_list::<RowKey, MyModel>();
//! ```

// The module is named after its subject; `ReactiveText`, `ReactiveVisible`, and friends are the
// canonical public binding names for this module, so repetition is intentional.

use crate::numeric::fraction_or;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::Arc;

use bevy::app::{App, Update};
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::query::{Added, Changed, Or};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::{IntoScheduleConfigs, SystemSet};
use bevy::ecs::system::{Commands, ParamSet, Query, Res};
use bevy::ecs::world::DeferredWorld;
use bevy::ui::widget::Text;
use bevy::ui::{Display, Node, Val};

use crate::core::{AnyUiElement, IntoUiElement, current_spawn_direction, with_spawn_direction};
use crate::layout::TextDirection;

/// Type-erased projection from a resource into display text.
pub type TextComputeFn<R> = dyn Fn(&R) -> String + Send + Sync;

/// Type-erased visibility predicate evaluated against a resource.
pub type VisiblePredicateFn<R> = dyn Fn(&R) -> bool + Send + Sync;

/// Type-erased projection from a resource into a progress fraction.
pub type ProgressComputeFn<R> = dyn Fn(&R) -> f32 + Send + Sync;

/// Type-erased function returning the ordered stable keys of a resource-backed list.
pub type KeyExtractFn<K, R> = dyn Fn(&R) -> Vec<K> + Send + Sync;

/// Type-erased rebuild callback for [`ReactiveEffect`].
///
/// Receives the bound resource, [`Commands`], and the effect entity so it can re-spawn child
/// entities (the reactive equivalent of a `ListenableBuilder` rebuild).
pub type ReactiveEffectFn<R> = dyn Fn(&R, &mut Commands, Entity) + Send + Sync;

/// Type-erased dispose callback for [`ReactiveEffect`] / [`ReactiveBuilder`]
/// (WP-17/REA-02).
///
/// Runs exactly once when the binding component is removed from its entity
/// or the entity despawns — the ECS counterpart of Flutter's `State.dispose`
/// for a `ListenableBuilder` subtree. The callback receives the binding
/// entity; it runs inside a Bevy lifecycle hook, so it cannot itself issue
/// commands.
pub type ReactiveDisposeFn = dyn Fn(Entity) + Send + Sync;

/// Type-erased factory that spawns the row entity for one key.
///
/// The factory receives the key, the resource, [`Commands`], and the list container entity so it
/// can spawn and parent the row itself.
pub type KeyedItemBuildFn<K, R> = dyn Fn(&K, &R, &mut Commands, Entity) -> Entity + Send + Sync;

/// Type-erased in-place refresh for a row whose key survives a resource change.
///
/// Receives the key, the resource, [`Commands`], and the surviving row entity; see
/// [`KeyedList::with_update_item`].
pub type KeyedItemUpdateFn<K, R> = dyn Fn(&K, &R, &mut Commands, Entity) + Send + Sync;

/// What a [`ReactiveBuilder`] decided for one rebuild pass.
///
/// Mirrors Flutter's `ListenableBuilder` contract, where the builder receives the cached
/// `child` widget (`widgets/value_listenable_builder.dart` › `ListenableBuilder`) and may
/// return that same child so the framework reuses its element and state instead of rebuilding.
pub enum ReactiveOutput {
    /// Spawn the wrapped element as the binding's new child, despawning the
    /// previous spawned root first (WP-17/REA-02: only that root, so siblings
    /// the host added alongside it survive the replacement).
    Spawn(AnyUiElement),
    /// Keep the previous child entity (and any siblings the host added alongside it)
    /// exactly as it is: no despawn, no respawn, so child state (input focus, in-progress
    /// text edits, scroll position, running animations) survives the rebuild. Keeping
    /// when there is no previous child leaves the binding childless.
    Keep,
}

impl ReactiveOutput {
    /// Wraps any element into a [`ReactiveOutput::Spawn`] decision.
    #[must_use]
    pub fn spawn(element: impl IntoUiElement) -> Self {
        Self::Spawn(element.into_any())
    }

    /// Returns `true` when this decision keeps the previous child.
    #[must_use]
    pub const fn is_keep(&self) -> bool {
        matches!(self, Self::Keep)
    }
}

/// Type-erased builder returning a [`ReactiveOutput`] for the current resource value.
///
/// This is the widget-returning counterpart of [`ReactiveEffectFn`]. The first argument is
/// the bound resource and the second is the previous child entity (the root spawned by the
/// last [`ReactiveOutput::Spawn`], or `None` on the first pass) — Flutter's cached `child`
/// slot. Return [`ReactiveOutput::Keep`] to retain that child untouched, or
/// [`ReactiveOutput::Spawn`] to replace the binding's children with the returned element.
pub type ReactiveBuildFn<R> = dyn Fn(&R, Option<Entity>) -> ReactiveOutput + Send + Sync;

/// Declarative text binding that renders `compute(resource)` into [`Text`].
///
/// The owning entity carries [`Text`] (inserted automatically when missing). The string is only
/// written when it actually differs, so downstream text measurement stays idle on no-op frames.
#[derive(Component)]
#[require(Text)]
pub struct ReactiveText<R: Resource> {
    /// Projection from the bound resource into the rendered string.
    pub compute: Arc<TextComputeFn<R>>,
}

impl<R: Resource> ReactiveText<R> {
    /// Creates a text binding from any `Send + Sync` projection.
    #[must_use]
    pub fn new(compute: impl Fn(&R) -> String + Send + Sync + 'static) -> Self {
        Self {
            compute: Arc::new(compute),
        }
    }
}

/// Declarative visibility binding that toggles [`Node::display`] from `predicate(resource)`.
///
/// When the predicate is `false` the node is set to [`Display::None`]; otherwise it is set to
/// [`ReactiveVisible::visible_display`], which defaults to [`Display::Flex`].
#[derive(Component)]
#[require(Node)]
pub struct ReactiveVisible<R: Resource> {
    /// Predicate deciding whether the node participates in layout.
    pub predicate: Arc<VisiblePredicateFn<R>>,
    /// Display mode applied while the predicate is `true`.
    pub visible_display: Display,
}

impl<R: Resource> ReactiveVisible<R> {
    /// Creates a visibility binding from a `Send + Sync` predicate.
    #[must_use]
    pub fn new(predicate: impl Fn(&R) -> bool + Send + Sync + 'static) -> Self {
        Self {
            predicate: Arc::new(predicate),
            visible_display: Display::DEFAULT,
        }
    }

    /// Sets the display mode used while the predicate is `true`.
    #[must_use]
    pub const fn with_display(mut self, display: Display) -> Self {
        self.visible_display = display;
        self
    }
}

/// Declarative progress binding that drives [`Node::width`] from `compute(resource)`.
///
/// The computed fraction is clamped into `0.0..=1.0`; non-finite values become `0.0`. The width is
/// written as a percentage of the parent, and only when it differs from the current value.
#[derive(Component)]
#[require(Node)]
pub struct ReactiveProgress<R: Resource> {
    /// Projection from the bound resource into a progress fraction.
    pub compute: Arc<ProgressComputeFn<R>>,
}

impl<R: Resource> ReactiveProgress<R> {
    /// Creates a progress binding from any `Send + Sync` projection.
    #[must_use]
    pub fn new(compute: impl Fn(&R) -> f32 + Send + Sync + 'static) -> Self {
        Self {
            compute: Arc::new(compute),
        }
    }
}

/// Generic reactive rebuild effect, the Bevy equivalent of Flutter's
/// `ListenableBuilder` / `ValueListenableBuilder`.
///
/// The callback runs once when the binding is added and again whenever the bound resource
/// changes. Use it for subtrees that cannot be expressed as a leaf binding: it receives
/// [`Commands`] and the effect entity, so it can despawn and re-spawn children.
///
/// ```ignore
/// commands.spawn((
///     Node::default(),
///     ReactiveEffect::<MyModel>::new(|model, commands, entity| {
///         commands.entity(entity).despawn_children();
///         // spawn rows derived from `model`
///     }),
/// ));
/// ```
#[derive(Component)]
#[component(
    on_remove = dispose_reactive_effect::<R>,
    on_despawn = dispose_reactive_effect::<R>
)]
pub struct ReactiveEffect<R: Resource> {
    /// Callback invoked with the resource, commands, and the effect entity.
    pub run: Arc<ReactiveEffectFn<R>>,
    /// Optional dispose callback (WP-17/REA-02), run exactly once when the
    /// binding is removed or its entity despawns; see
    /// [`ReactiveEffect::with_on_dispose`]. `None` (the default) runs nothing.
    pub dispose: Option<Arc<ReactiveDisposeFn>>,
    /// Ambient text direction captured by [`Self::new`] from the spawn
    /// stack, re-pushed around every callback run by
    /// `sync_reactive_effects_system` (WP-3/C01:
    /// [`Directionality`](crate::layout::Directionality) is a spawn-time
    /// context, so deferred callbacks must re-establish it). `None` when
    /// created outside any `Directionality` scope.
    pub direction: Option<TextDirection>,
}

impl<R: Resource> ReactiveEffect<R> {
    /// Creates an effect from a `Send + Sync` rebuild callback.
    ///
    /// Captures the ambient spawn direction at construction time; build
    /// the binding inside the spawn subtree it belongs to (or override
    /// with [`Self::with_direction`]).
    #[must_use]
    pub fn new(run: impl Fn(&R, &mut Commands, Entity) + Send + Sync + 'static) -> Self {
        Self {
            run: Arc::new(run),
            dispose: None,
            direction: current_spawn_direction(),
        }
    }

    /// Overrides the captured ambient spawn direction (`None` clears it,
    /// falling back to the surrounding spawn context at run time).
    #[must_use]
    pub const fn with_direction(mut self, direction: Option<TextDirection>) -> Self {
        self.direction = direction;
        self
    }

    /// Installs the dispose callback run exactly once when this binding is
    /// removed or its entity despawns (WP-17/REA-02), receiving the binding
    /// entity — the ECS counterpart of Flutter's `State.dispose` cleanup for
    /// the effect subtree (unsubscribe, release handles, …).
    #[must_use]
    pub fn with_on_dispose(mut self, dispose: impl Fn(Entity) + Send + Sync + 'static) -> Self {
        self.dispose = Some(Arc::new(dispose));
        self
    }
}

/// `on_remove`/`on_despawn` hook firing a [`ReactiveEffect`]'s dispose
/// callback (WP-17/REA-02).
///
/// The callback is `take`n out of the component, so whichever hook path a
/// removal takes (remove vs. despawn, possibly both), it runs exactly once.
fn dispose_reactive_effect<R: Resource>(mut world: DeferredWorld, context: HookContext) {
    let entity = context.entity;
    let Some(mut effect) = world.get_mut::<ReactiveEffect<R>>(entity) else {
        return;
    };
    if let Some(dispose) = effect.dispose.take() {
        dispose(entity);
    }
}

/// Declarative widget-returning rebuild binding.
///
/// Unlike [`ReactiveEffect`], the callback returns a [`ReactiveOutput`]
/// instead of mutating the subtree through [`Commands`].
///
/// It receives the previous child entity exactly like Flutter's
/// `ListenableBuilder` receives its cached `child`
/// (`builder(context, child)`), and decides per pass.
///
/// [`ReactiveOutput::Keep`] reuses that child (state intact), while
/// [`ReactiveOutput::Spawn`] despawns the previous spawned root
/// (WP-17/REA-02: only that root, never host-added siblings) and spawns
/// the returned element.
#[derive(Component)]
#[component(
    on_remove = dispose_reactive_builder::<R>,
    on_despawn = dispose_reactive_builder::<R>
)]
pub struct ReactiveBuilder<R: Resource> {
    /// Decision callback evaluated with the bound resource and the previous child, if any.
    pub build: Arc<ReactiveBuildFn<R>>,
    /// Optional dispose callback (WP-17/REA-02), run exactly once when the
    /// binding is removed or its entity despawns; see
    /// [`ReactiveBuilder::with_on_dispose`]. `None` (the default) runs nothing.
    pub dispose: Option<Arc<ReactiveDisposeFn>>,
    /// Root entity of the most recent [`ReactiveOutput::Spawn`] pass
    /// (sync-owned; hosts should not edit it). This is the entity the next
    /// `Spawn` despawns and the next pass passes back as `previous`
    /// (WP-17/REA-02).
    pub spawned_root: Option<Entity>,
    /// Ambient text direction captured by [`Self::new`] from the spawn
    /// stack, re-pushed by `sync_reactive_builders_system` around both the
    /// decision callback and the [`ReactiveOutput::Spawn`] element's
    /// `spawn_into` (WP-3/C01). `None` when created outside any
    /// [`Directionality`](crate::layout::Directionality) scope.
    pub direction: Option<TextDirection>,
}

impl<R: Resource> ReactiveBuilder<R> {
    /// Creates a builder binding from a `Send + Sync` decision callback.
    ///
    /// Captures the ambient spawn direction at construction time; build
    /// the binding inside the spawn subtree it belongs to (or override
    /// with [`Self::with_direction`]). This is the capture point for the
    /// deferred `spawn_into` in `sync_reactive_builders_system`
    /// (WP-3, `reactive.rs` spawn path).
    #[must_use]
    pub fn new(
        build: impl Fn(&R, Option<Entity>) -> ReactiveOutput + Send + Sync + 'static,
    ) -> Self {
        Self {
            build: Arc::new(build),
            dispose: None,
            spawned_root: None,
            direction: current_spawn_direction(),
        }
    }

    /// Overrides the captured ambient spawn direction (`None` clears it,
    /// falling back to the surrounding spawn context at run time).
    #[must_use]
    pub const fn with_direction(mut self, direction: Option<TextDirection>) -> Self {
        self.direction = direction;
        self
    }

    /// Installs the dispose callback run exactly once when this binding is
    /// removed or its entity despawns (WP-17/REA-02), receiving the binding
    /// entity — the ECS counterpart of Flutter's `State.dispose` cleanup for
    /// the built subtree.
    #[must_use]
    pub fn with_on_dispose(mut self, dispose: impl Fn(Entity) + Send + Sync + 'static) -> Self {
        self.dispose = Some(Arc::new(dispose));
        self
    }
}

/// `on_remove`/`on_despawn` hook firing a [`ReactiveBuilder`]'s dispose
/// callback (WP-17/REA-02); see [`dispose_reactive_effect`] for the
/// exactly-once mechanics.
fn dispose_reactive_builder<R: Resource>(mut world: DeferredWorld, context: HookContext) {
    let entity = context.entity;
    let Some(mut builder) = world.get_mut::<ReactiveBuilder<R>>(entity) else {
        return;
    };
    if let Some(dispose) = builder.dispose.take() {
        dispose(entity);
    }
}

/// Equality-gated [`Resource`] wrapper: the value-notifier half of Flutter's
/// `ValueNotifier<T>` (re-exported from `package:listen` by
/// `packages/flutter/lib/foundation.dart`).
///
/// Plain resources re-run every reactive system on *any* mutable touch,
/// because Bevy's change detection cannot tell a same-value write from a
/// real change. Routing writes through [`ValueNotifier::set`] fixes that:
/// when the new value equals the current one the write is dropped
/// *without* a mutable dereference, so the change tick is not bumped.
///
/// Effects, builders, and keyed lists therefore stay idle on a same-value
/// write, exactly like Flutter's notify-on-change-only setter. A genuinely
/// different value is stored and flagged changed exactly once.
///
/// ```ignore
/// fn apply_count(mut count: ResMut<ValueNotifier<Counter>>) {
///     // No-op (no tick bump, no effect rerun) while `next` equals the current value.
///     ValueNotifier::set(&mut count, next);
/// }
/// ```
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct ValueNotifier<T: PartialEq + Resource> {
    value: T,
}

impl<T: PartialEq + Resource> ValueNotifier<T> {
    /// Creates a notifier holding `value`.
    #[must_use]
    pub const fn new(value: T) -> Self {
        Self { value }
    }

    /// Returns the current value.
    #[must_use]
    pub const fn get(&self) -> &T {
        &self.value
    }

    /// Consumes the notifier, returning the wrapped value.
    #[must_use]
    pub fn into_inner(self) -> T {
        self.value
    }

    /// Replaces the value through a change-detection smart pointer, flagging a change
    /// only on a real difference.
    ///
    /// Accepts any `DetectChangesMut<Inner = Self>` — a system's `ResMut<Self>` or the
    /// `Mut<Self>` from `World::resource_mut`.
    ///
    /// The equality check runs on `bypass_change_detection()`, so a same-value `set`
    /// never takes the mutable dereference that would bump the change tick (a smart
    /// pointer's `DerefMut` is what marks its inner value changed).
    ///
    /// Returns `true` when the value was replaced and the resource was flagged changed;
    /// `false` when nothing happened.
    pub fn set<V: DetectChangesMut<Inner = Self>>(notifier: &mut V, value: T) -> bool {
        if *notifier.bypass_change_detection().get() == value {
            return false;
        }
        notifier.bypass_change_detection().value = value;
        notifier.set_changed();
        true
    }

    /// Replaces the value on a plain `&mut` holder, returning `true` on a real difference.
    ///
    /// Prefer [`Self::set`] inside systems: obtaining this `&mut` from a `ResMut` has
    /// already bumped the tick via `DerefMut`, so the gate here can only skip the store,
    /// not the notification. This form suits non-resource holders (owned state, tests).
    pub fn set_value(&mut self, value: T) -> bool {
        if self.value == value {
            return false;
        }
        self.value = value;
        true
    }
}

impl<T: PartialEq + Resource> std::ops::Deref for ValueNotifier<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.value
    }
}

/// Dynamic list bound to a resource and reconciled by stable key.
///
/// [`items`](Self::items) maps every live key to its row entity and [`order`](Self::order) stores
/// the key order currently applied to the container's children. Reconciliation despawns rows for
/// removed keys, spawns rows only for new keys, and reorders the surviving entities, so existing
/// rows keep their state (focus, scroll position, running animations).
///
/// The component belongs on the list container entity. That container is treated as owned by the
/// list: its `Children` are replaced with exactly the row
/// entities.
#[derive(Component)]
pub struct KeyedList<K, R>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    R: Resource,
{
    /// Row entity currently materialized for each live key.
    pub items: HashMap<K, Entity>,
    /// Key order most recently applied to the container's children.
    pub order: Vec<K>,
    /// Function returning the desired keys, in display order.
    pub extract_keys: Arc<KeyExtractFn<K, R>>,
    /// Factory building the row entity for a key that is not materialized yet.
    pub build_item: Arc<KeyedItemBuildFn<K, R>>,
    /// Optional in-place refresh for rows whose key survives a resource change; `None`
    /// (the default) keeps the previous behaviour where surviving rows are never refreshed.
    pub update_item: Option<Arc<KeyedItemUpdateFn<K, R>>>,
    /// Ambient text direction captured by [`Self::new`] from the spawn
    /// stack, re-pushed by `sync_keyed_list_system` around the row factory
    /// and refresh calls (WP-3/C01, same deferred-spawn rule as
    /// [`ReactiveBuilder::direction`]). `None` when created outside any
    /// [`Directionality`](crate::layout::Directionality) scope.
    pub direction: Option<TextDirection>,
    /// Whether the list has completed its first reconciliation pass.
    initialized: bool,
}

impl<K, R> KeyedList<K, R>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    R: Resource,
{
    /// Creates an empty keyed list from a key function and a row factory.
    #[must_use]
    pub fn new(
        extract_keys: impl Fn(&R) -> Vec<K> + Send + Sync + 'static,
        build_item: impl Fn(&K, &R, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self {
            items: HashMap::new(),
            order: Vec::new(),
            extract_keys: Arc::new(extract_keys),
            build_item: Arc::new(build_item),
            update_item: None,
            direction: current_spawn_direction(),
            initialized: false,
        }
    }

    /// Installs the in-place refresh run for surviving rows on each resource change.
    ///
    /// Without it (the default, and the pre-WP-12 behaviour) a surviving row is
    /// only ever reordered, so its content goes stale when the data behind its
    /// key changes — the Bevy gap versus Flutter, where a reused element
    /// receives new widget data and rebuilds (`widgets/framework.dart` ›
    /// `didUpdateWidget` + `build` on reuse).
    ///
    /// With it, [`sync_keyed_list_system`] calls the callback once per surviving
    /// key (after removed rows are despawned, before children are reordered);
    /// newly built rows are not refreshed because `build_item` already received
    /// the current resource. The row entity never changes, so focus, scroll, and
    /// animations survive the refresh.
    #[must_use]
    pub fn with_update_item(
        mut self,
        update_item: impl Fn(&K, &R, &mut Commands, Entity) + Send + Sync + 'static,
    ) -> Self {
        self.update_item = Some(Arc::new(update_item));
        self
    }

    /// Overrides the captured ambient spawn direction (`None` clears it,
    /// falling back to the surrounding spawn context at run time).
    #[must_use]
    pub const fn with_direction(mut self, direction: Option<TextDirection>) -> Self {
        self.direction = direction;
        self
    }

    /// Returns the number of materialized rows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` when no row is materialized.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns the row entity materialized for `key`, if any.
    #[must_use]
    pub fn entity_for(&self, key: &K) -> Option<Entity> {
        self.items.get(key).copied()
    }
}

/// Synchronizes every [`ReactiveText`] when its resource changed or the binding was just
/// added/changed (WP-17/REA-02).
///
/// The initial pass is driven by [`Added`]/[`Changed`], so a binding attached (or replaced)
/// after the resource was last touched still renders once immediately, without iterating
/// settled bindings on idle frames.
pub fn sync_reactive_text_system<R: Resource>(
    res: Option<Res<R>>,
    // `ParamSet` (WP-17/REA-02): the `Changed` filter advances its tick
    // while iterating, which conflicts with a sibling data query on the
    // same component (B0001); the set makes the accesses sequential — the
    // fresh entities are collected first, then the data query runs.
    mut params: ParamSet<
        '_,
        '_,
        (
            Query<Entity, Or<(Added<ReactiveText<R>>, Changed<ReactiveText<R>>)>>,
            Query<(Entity, &ReactiveText<R>, &mut Text)>,
        ),
    >,
) {
    let Some(res) = res else {
        return;
    };
    let changed = res.is_changed();
    if !changed && params.p0().is_empty() {
        return;
    }
    let fresh_entities: HashSet<Entity> = if changed {
        HashSet::new()
    } else {
        params.p0().iter().collect()
    };

    for (entity, binding, mut text) in &mut params.p1() {
        if !changed && !fresh_entities.contains(&entity) {
            continue;
        }
        let value = (binding.compute)(&res);
        if text.0 != value {
            text.0 = value;
        }
    }
}

/// Synchronizes every [`ReactiveVisible`] when its resource changed or the binding was just
/// added/changed (WP-17/REA-02; see [`sync_reactive_text_system`]).
pub fn sync_reactive_visible_system<R: Resource>(
    res: Option<Res<R>>,
    mut params: ParamSet<
        '_,
        '_,
        (
            Query<Entity, Or<(Added<ReactiveVisible<R>>, Changed<ReactiveVisible<R>>)>>,
            Query<(Entity, &ReactiveVisible<R>, &mut Node)>,
        ),
    >,
) {
    let Some(res) = res else {
        return;
    };
    let changed = res.is_changed();
    if !changed && params.p0().is_empty() {
        return;
    }
    let fresh_entities: HashSet<Entity> = if changed {
        HashSet::new()
    } else {
        params.p0().iter().collect()
    };

    for (entity, binding, mut node) in &mut params.p1() {
        if !changed && !fresh_entities.contains(&entity) {
            continue;
        }
        let display = if (binding.predicate)(&res) {
            binding.visible_display
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
}

/// Synchronizes every [`ReactiveProgress`] when its resource changed or the binding was just
/// added/changed (WP-17/REA-02; see [`sync_reactive_text_system`]).
pub fn sync_reactive_progress_system<R: Resource>(
    res: Option<Res<R>>,
    mut params: ParamSet<
        '_,
        '_,
        (
            Query<Entity, Or<(Added<ReactiveProgress<R>>, Changed<ReactiveProgress<R>>)>>,
            Query<(Entity, &ReactiveProgress<R>, &mut Node)>,
        ),
    >,
) {
    let Some(res) = res else {
        return;
    };
    let changed = res.is_changed();
    if !changed && params.p0().is_empty() {
        return;
    }
    let fresh_entities: HashSet<Entity> = if changed {
        HashSet::new()
    } else {
        params.p0().iter().collect()
    };

    for (entity, binding, mut node) in &mut params.p1() {
        if !changed && !fresh_entities.contains(&entity) {
            continue;
        }
        let raw = (binding.compute)(&res);
        let fraction = fraction_or(raw, 0.0);
        let width = Val::Percent(fraction * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
}

/// Synchronizes every [`ReactiveEffect`] when its resource changed or the effect was just
/// added/changed (WP-17/REA-02).
///
/// The callback runs for every effect entity on each change, giving it full control over
/// the subtree (despawn / spawn children) — the Bevy equivalent of rebuilding a
/// `ListenableBuilder` subtree. On frames where the resource did not change, only
/// just-added/changed effects run, so a new binding's initial pass never re-triggers the
/// settled ones (Flutter dirties only the subtree whose listenable fired).
pub fn sync_reactive_effects_system<R: Resource>(
    res: Option<Res<R>>,
    mut params: ParamSet<
        '_,
        '_,
        (
            Query<Entity, Or<(Added<ReactiveEffect<R>>, Changed<ReactiveEffect<R>>)>>,
            Query<(Entity, &ReactiveEffect<R>)>,
        ),
    >,
    mut commands: Commands,
) {
    let Some(res) = res else {
        return;
    };
    let changed = res.is_changed();
    if !changed && params.p0().is_empty() {
        return;
    }
    let fresh_entities: HashSet<Entity> = if changed {
        HashSet::new()
    } else {
        params.p0().iter().collect()
    };

    for (entity, effect) in params.p1().iter() {
        if !changed && !fresh_entities.contains(&entity) {
            continue;
        }
        // Re-push the direction captured at binding creation (WP-3/C01):
        // the effect spawns deferred children outside any spawn recursion.
        with_spawn_direction(effect.direction, || {
            (effect.run)(&res, &mut commands, entity);
        });
    }
}

/// Synchronizes every [`ReactiveBuilder`] when its resource changed or the binding was just
/// added/changed (WP-17/REA-02).
///
/// Each run passes the binding's previous child (the root of the last spawn, if any and
/// still alive) to the builder, mirroring Flutter's `ListenableBuilder` cached `child`.
/// On [`ReactiveOutput::Keep`] the children are left untouched, so child state (input
/// focus, in-progress text edits, scroll position, running animations) survives; on
/// [`ReactiveOutput::Spawn`] only the previous spawned root is despawned — siblings the
/// host added alongside it are preserved — and the returned element is spawned in its
/// place. On frames where the resource did not change, only just-added/changed bindings
/// run.
pub fn sync_reactive_builders_system<R: Resource>(
    res: Option<Res<R>>,
    mut params: ParamSet<
        '_,
        '_,
        (
            Query<Entity, Or<(Added<ReactiveBuilder<R>>, Changed<ReactiveBuilder<R>>)>>,
            Query<(Entity, &mut ReactiveBuilder<R>)>,
        ),
    >,
    mut commands: Commands,
) {
    let Some(res) = res else {
        return;
    };
    let changed = res.is_changed();
    if !changed && params.p0().is_empty() {
        return;
    }
    let fresh_entities: HashSet<Entity> = if changed {
        HashSet::new()
    } else {
        params.p0().iter().collect()
    };

    for (entity, mut binding) in &mut params.p1() {
        if !changed && !fresh_entities.contains(&entity) {
            continue;
        }
        // The tracked previous root counts only while it still exists (the
        // host may have despawned it externally); a dead tracked root reads
        // as "no previous child", exactly like a first pass.
        let previous = binding
            .spawned_root
            .filter(|root| commands.get_entity(*root).is_ok());
        // Re-push the direction captured at binding creation (WP-3/C01)
        // around both the decision callback and the deferred `spawn_into`
        // below, so the spawned element resolves start/end under the same
        // ambient direction as its binding subtree.
        let spawned = with_spawn_direction(binding.direction, || {
            match (binding.build)(&res, previous) {
                ReactiveOutput::Keep => None,
                ReactiveOutput::Spawn(element) => {
                    if let Some(previous_root) = previous {
                        commands.entity(previous_root).try_despawn();
                    }
                    Some(element.spawn_into(&mut commands, Some(entity)))
                }
            }
        });
        if let Some(root) = spawned {
            // Bypass change detection: recording the swap must not mark the
            // binding `Changed`, or the fresh-binding cut above would
            // re-trigger this builder on the next idle frame (WP-17/REA-02).
            binding.bypass_change_detection().spawned_root = Some(root);
        }
    }
}

/// Reconciles every [`KeyedList`] on the first pass and whenever its resource changed.
///
/// Keys are deduplicated while preserving first-seen order. Rows of removed keys
/// are despawned, rows of new keys are built exactly once, and surviving rows are
/// refreshed in place through the optional `update_item` callback (see
/// [`KeyedList::with_update_item`]) and merely reordered.
///
/// Before the changed gate, rows that were despawned externally are detected on
/// every frame (whenever the list holds any row) and rebuilt instead of being
/// reused, so a stray `despawn` cannot leave dangling child references in the
/// container even on frames where the resource itself did not change.
pub fn sync_keyed_list_system<K, R>(
    res: Option<Res<R>>,
    mut commands: Commands,
    mut lists: Query<(Entity, &mut KeyedList<K, R>)>,
) where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    R: Resource,
{
    let Some(res) = res else {
        return;
    };
    let resource_changed = res.is_changed();

    for (list_entity, mut list) in &mut lists {
        // Alive check before the changed gate: an externally despawned row must be
        // noticed (and rebuilt below) even when the resource is untouched this frame.
        // Only dead rows are extracted here — live rows for keys the resource no longer
        // lists are the changed pass's business and stay put until it runs.
        let dead_removed = if list.items.is_empty() {
            false
        } else {
            let removed_dead: Vec<Entity> = list
                .items
                .extract_if(|_, entity| commands.get_entity(*entity).is_err())
                .map(|(_, entity)| entity)
                .collect();
            !removed_dead.is_empty()
        };

        if !resource_changed && list.initialized && !dead_removed {
            continue;
        }

        let keys = (list.extract_keys)(&res);
        let build_item = Arc::clone(&list.build_item);
        let update_item = list.update_item.clone();

        let mut ordered_keys = Vec::with_capacity(keys.len());
        let mut live_keys = HashSet::with_capacity(keys.len());
        for key in keys {
            if live_keys.insert(key.clone()) {
                ordered_keys.push(key);
            }
        }

        let mut structure_changed = list.order != ordered_keys || dead_removed;
        // Rows surviving this pass, snapshotted before removals/builds mutate `items`:
        // exactly the keys that already have a live entity and remain desired.
        let survivors: Vec<(K, Entity)> = ordered_keys
            .iter()
            .filter_map(|key| list.items.get(key).map(|entity| (key.clone(), *entity)))
            .collect();
        // `items` only holds rows built in earlier passes; rows built below are inserted
        // after this pass, so every entry here must still exist in the world. Collected
        // first because `extract_if`'s closure borrows `commands` while it iterates.
        let removed: Vec<Entity> = list
            .items
            .extract_if(|key, entity| {
                let alive = commands.get_entity(*entity).is_ok();
                !(alive && live_keys.contains(key))
            })
            .map(|(_, entity)| entity)
            .collect();
        structure_changed |= !removed.is_empty();
        for entity in removed {
            commands.entity(entity).try_despawn();
        }

        // Refresh survivors with the new data (entity unchanged); rows rebuilt after an
        // external despawn are built fresh below and were not part of this pass's resource
        // change, so they are not double-fed through the updater.
        if resource_changed && let Some(update_item) = &update_item {
            for (key, entity) in &survivors {
                with_spawn_direction(list.direction, || {
                    update_item(key, &res, &mut commands, *entity);
                });
            }
        }

        for key in &ordered_keys {
            let direction = list.direction;
            if let Entry::Vacant(entry) = list.items.entry(key.clone()) {
                let entity = with_spawn_direction(direction, || {
                    build_item(key, &res, &mut commands, list_entity)
                });
                entry.insert(entity);
                structure_changed = true;
            }
        }

        if structure_changed {
            let entities: Vec<Entity> = ordered_keys
                .iter()
                .filter_map(|key| list.items.get(key).copied())
                .collect();
            commands.entity(list_entity).replace_children(&entities);
            list.order = ordered_keys;
        }

        list.initialized = true;
    }
}

/// System set containing every reactive sync system registered through
/// [`AppReactiveUiExt::register_reactive_resource`] and
/// [`AppReactiveUiExt::register_keyed_list`].
///
/// Order the set `.after(...)` any system that despawns and respawns whole
/// subtrees in the same frame (e.g. a preview rebuild on theme change).
///
/// Effect closures queue deferred [`Commands`] against their entities, and
/// with the sync point an `.after(...)` ordering inserts, the sync systems
/// only ever observe the freshly spawned entities — never entities that a
/// same-frame rebuild has already despawned.
#[derive(Debug, Hash, PartialEq, Eq, Clone, SystemSet)]
pub struct ReactiveSyncSet;

/// Idempotency marker for [`AppReactiveUiExt::register_reactive_resource`]
/// (WP-17/REA-02): one per bound resource type `R`, so registering the same
/// resource twice adds the sync systems once, not twice (duplicate systems
/// would run every effect/builder twice per change). A main-world-only
/// marker: in a sub-app the registration is naturally per-`App`.
#[derive(Resource)]
struct ReactiveResourceRegistered<R: Resource>(std::marker::PhantomData<R>);

/// Idempotency marker for [`AppReactiveUiExt::register_keyed_list`]
/// (WP-17/REA-02); see [`ReactiveResourceRegistered`].
#[derive(Resource)]
struct KeyedListRegistered<K, R>(std::marker::PhantomData<(K, R)>);

/// Registers the reactive sync systems for additional resources and keyed lists.
pub trait AppReactiveUiExt {
    /// Adds [`sync_reactive_text_system`], [`sync_reactive_visible_system`],
    /// [`sync_reactive_progress_system`], [`sync_reactive_effects_system`], and
    /// [`sync_reactive_builders_system`] for `R` to [`Update`].
    ///
    /// Idempotent (WP-17/REA-02): registering the same `R` again on the same
    /// [`App`] is a no-op instead of stacking duplicate systems.
    #[must_use]
    fn register_reactive_resource<R: Resource>(&mut self) -> &mut Self;

    /// Adds [`sync_keyed_list_system`] for the `(K, R)` pair to [`Update`].
    ///
    /// Idempotent (WP-17/REA-02): registering the same `(K, R)` pair again
    /// on the same [`App`] is a no-op.
    #[must_use]
    fn register_keyed_list<K, R>(&mut self) -> &mut Self
    where
        K: Eq + Hash + Clone + Send + Sync + 'static,
        R: Resource;
}

impl AppReactiveUiExt for App {
    fn register_reactive_resource<R: Resource>(&mut self) -> &mut Self {
        if self
            .world_mut()
            .contains_resource::<ReactiveResourceRegistered<R>>()
        {
            return self;
        }
        self.world_mut()
            .insert_resource(ReactiveResourceRegistered::<R>(std::marker::PhantomData));
        self.add_systems(
            Update,
            (
                sync_reactive_text_system::<R>,
                sync_reactive_visible_system::<R>,
                sync_reactive_progress_system::<R>,
                sync_reactive_effects_system::<R>,
                sync_reactive_builders_system::<R>,
            )
                .in_set(ReactiveSyncSet),
        )
    }

    fn register_keyed_list<K, R>(&mut self) -> &mut Self
    where
        K: Eq + Hash + Clone + Send + Sync + 'static,
        R: Resource,
    {
        if self
            .world_mut()
            .contains_resource::<KeyedListRegistered<K, R>>()
        {
            return self;
        }
        self.world_mut()
            .insert_resource(KeyedListRegistered::<K, R>(std::marker::PhantomData));
        self.add_systems(
            Update,
            sync_keyed_list_system::<K, R>.in_set(ReactiveSyncSet),
        )
    }
}
