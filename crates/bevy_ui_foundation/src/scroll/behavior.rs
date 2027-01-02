//! Inherited scroll behavior (Flutter `ScrollConfiguration` /
//! `ScrollBehavior`, `widgets/scroll_configuration.dart:73-275,396-417`;
//! found-scroll-sliver SCROLL-02/FEHL-06/WP-2, SCROLL-04/WP-24-8).
//!
//! Flutter resolves `ScrollConfiguration.of(context)`
//! (`widgets/scroll_configuration.dart:407-412`) to the nearest
//! `ScrollConfiguration` ancestor — falling back to a default
//! `ScrollBehavior` — and rebuilds dependents when that ancestor
//! notifies an update (`updateShouldNotify`,
//! `widgets/scroll_configuration.dart:414-417`).
//!
//! The Bevy equivalent keeps both halves: a per-entity
//! [`ScrollBehaviorComponent`] a pane ancestor hosts (the
//! `nearest_media_query` pattern, WP-24-3) and the app-wide
//! [`ScrollBehaviorResource`] fallback registered by
//! `UiFoundationPlugin`. Resolution order for a builder-spawned scroll
//! root:
//!
//! 1. **Builder-explicit** fields win: the per-field calls
//!    (`physics(...)`, `deceleration_rate(...)`, `always_scrollable(...)`,
//!    `physics_policy(...)`) and a passed [`ScrollConfig`] (which replaces
//!    the inherited behavior wholesale, like a nearer `ScrollConfiguration`
//!    in Flutter — including a platform preset config such as
//!    `ScrollConfig::platform(Ios)`, whose physics the constructor already
//!    stamps).
//! 2. **Nearest ancestor**: the [`ScrollBehaviorComponent`] at or above
//!    the root — nearest wins over farther ancestors, and any ancestor
//!    component shadows the resource wholesale (Flutter's nearer
//!    `ScrollConfiguration` does the same).
//! 3. **Resource** fields fill whatever the builder left unset.
//! 4. **Defaults**: without an ancestor or a resource (or with the
//!    default resource) the historical behaviour is preserved exactly —
//!    every device allowed (mouse drags included, a documented deviation
//!    from Flutter's touch-only `dragDevices` default,
//!    `widgets/scroll_configuration.dart:120`) and clamping physics on
//!    every platform. There is deliberately no `cfg(target_os)`
//!    auto-detection in this design-system-agnostic crate; a platform
//!    only ever enters through an explicit [`ScrollPlatform`] value (the
//!    design-system crates expose presets: `material_scroll_behavior()` /
//!    `cupertino_scroll_behavior()`).
//!
//! `spawn_into` only receives `Commands`, so it cannot read either
//! source; [`apply_inherited_scroll_behavior_system`] runs every frame
//! for builder-spawned roots (registered by `UiFoundationPlugin` before
//! the wheel and sync passes) and merges the resolved source into the
//! root's [`ScrollConfig`] component, which the sync pass then
//! materializes onto [`ScrollViewState`] through the usual
//! `Changed<ScrollConfig>` path.
//!
//! Later edits to an ancestor component
//! (its insertion, mutation, reparenting of the root, or removal —
//! which falls back to the resource) and later resource edits therefore
//! propagate live to every inheriting descendant, like Flutter rebuilds
//! after `updateShouldNotify`.
//!
//! Hand-built roots (a bare [`ScrollViewState`] + [`ScrollConfig`] pair a
//! host inserts itself) never opt in — their spawn flags stay unset — so
//! inheritance can never silently rewrite a host-owned configuration.
//! The same holds wholesale for a builder root whose live `ScrollConfig`
//! the host replaced or mutated before the first pass (divergence from
//! the spawn snapshot counts as explicit, WP-2 contract).
//!
//! Directly mutating an inheritable root's `ScrollConfig` *after* the
//! first pass is the Bevy live-edit path: a field group whose value
//! diverges from what the last applied inheritance produced counts as
//! host-owned for as long as it stays diverged, so an ancestor/resource
//! edit never silently overwrites it (while groups the host left alone
//! keep inheriting live).
//!
//! Mutating a group back to its inherited value
//! releases it to inheritance again. For the groups without a builder
//! call (`drag_devices`, pointer-axis modifiers, `platform`, slop
//! overrides, `safe_area`) such a divergence is the only way to own
//! them short of passing a whole config.

use super::config::ScrollConfig;
use super::config::ScrollPlatform;
use super::overscroll_indicator::OverscrollIndicator;
use super::overscroll_indicator::ScrollOverscrollGlowEdge;
use super::overscroll_indicator::spawn_overscroll_indicator;
use super::scrollbar::ScrollViewScrollbarTrack;
use super::scrollbar_spawn::ScrollbarSpec;
use super::state::ScrollViewState;
use super::view::spawn_scrollbars_for_axis;
use crate::layout::SafeAreaNode;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::Commands;
use bevy::ecs::system::Local;
use bevy::ecs::system::Query;
use bevy::ecs::system::Res;
use std::collections::HashMap;

/// Maximum ancestors [`nearest_scroll_behavior`] walks (malformed
/// guard), matching [`crate::media_query::MAX_MEDIA_QUERY_DEPTH`].
pub const MAX_SCROLL_BEHAVIOR_DEPTH: usize = 64;

/// Spawn-time builder markers deciding resource inheritance (WP-2).
///
/// Recorded by the `ScrollView`/`VirtualListView`/`VirtualGridView`
/// spawns on [`ScrollViewState`] (private: hosts never set these — the
/// builder calls are the public API):
///
/// * `inheritable` — the root came from a builder spawn (hand-built
///   states leave this `false` and are never touched);
/// * `applied` — the first inheritance pass already ran for this root
///   (the pass itself is live since WP-24-8; `applied` only gates the
///   pre-first-pass host-control check);
/// * `host_controlled` — the host replaced/mutated the live config
///   before the first pass (WP-2): the root is detached from
///   inheritance for good;
/// * `config_explicit` — `.scroll_config(...)` was called (the passed
///   config replaces the inherited one wholesale);
/// * `physics_explicit` / `deceleration_explicit` /
///   `always_scrollable_explicit` / `physics_policy_explicit` — the
///   matching builder call was used;
/// * `scrollbar_explicit` — a scrollbar builder call
///   (`show_scrollbar`/`thumb_visibility`/`track_visibility`) was used.
/// * `overscroll_explicit` — an overscroll-indicator builder call
///   (`overscroll_indicator`/`overscroll_glow_color`) was used
///   (WP-24-9): the resource's switch does not overwrite it.
/// * `drag_devices_explicit` / `pointer_axis_modifiers_explicit` /
///   `platform_explicit` / `slops_explicit` / `safe_area_explicit` —
///   no builder call stamps these (only a passed whole config does,
///   which `config_explicit` already covers wholesale); they exist so
///   the live pass can carry a *host divergence* on those groups into
///   the merge (WP-24-8, see the module docs). Spawn leaves them
///   `false`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent spawn-time builder markers mirroring the fluent builder calls they record"
)]
pub(super) struct ScrollBehaviorSpawnFlags {
    /// The root was spawned by a scroll builder (inheritance opt-in).
    pub(super) inheritable: bool,
    /// The first inheritance pass already ran for this root.
    pub(super) applied: bool,
    /// The host took wholesale control before the first pass (WP-2):
    /// inheritance never touches this root again.
    pub(super) host_controlled: bool,
    /// `.scroll_config(...)` was called at spawn.
    pub(super) config_explicit: bool,
    /// `.physics(...)` was called at spawn.
    pub(super) physics_explicit: bool,
    /// `.deceleration_rate(...)` was called at spawn.
    pub(super) deceleration_explicit: bool,
    /// `.always_scrollable(...)` was called at spawn.
    pub(super) always_scrollable_explicit: bool,
    /// `.physics_policy(...)` was called at spawn.
    pub(super) physics_policy_explicit: bool,
    /// A scrollbar builder call was used at spawn.
    pub(super) scrollbar_explicit: bool,
    /// An overscroll-indicator builder call was used at spawn
    /// (WP-24-9).
    pub(super) overscroll_explicit: bool,
    /// A direction builder call (`reverse(...)` /
    /// `axis_direction(...)`) was used at spawn (WP-3/SCROLL-04):
    /// the resource's `reverse`/`axis_direction` fields do not
    /// overwrite the builder's direction decision.
    pub(super) direction_explicit: bool,
    /// A `keyboard_dismiss_behavior(...)` builder call was used at
    /// spawn (WP-5/FEHL-09): the resource's dismiss behavior does not
    /// overwrite the builder's decision.
    pub(super) keyboard_dismiss_explicit: bool,
    /// Host-owned drag devices (WP-24-8 divergence marker; see the
    /// struct docs). Spawn leaves this `false`.
    pub(super) drag_devices_explicit: bool,
    /// Host-owned multi-touch drag strategy (SCROLL-05/WP-29-1
    /// divergence marker; see the struct docs). Spawn leaves this
    /// `false`.
    pub(super) multitouch_drag_explicit: bool,
    /// Host-owned pointer-axis modifiers (WP-24-8; see the struct docs).
    pub(super) pointer_axis_modifiers_explicit: bool,
    /// Host-owned platform stamp (WP-24-8; see the struct docs).
    pub(super) platform_explicit: bool,
    /// Host-owned slop overrides (WP-24-8; the six per-kind slops merge
    /// as one group, like the direction pair does).
    pub(super) slops_explicit: bool,
    /// Host-owned safe-area decision (WP-24-8; see the struct docs).
    pub(super) safe_area_explicit: bool,
}

impl ScrollBehaviorSpawnFlags {
    /// Gives a list, grid or sliver view the physics Flutter's
    /// `ScrollView` picks when none are set (`scroll_view.dart`): a
    /// vertical primary one, or one without a controller, accepts a drag
    /// even when its content fits. Ambient behaviour composes under it,
    /// so it is not inherited away.
    pub(super) const fn flutter_scroll_view_default(
        &mut self,
        config: &mut ScrollConfig,
        vertical: bool,
        primary_or_uncontrolled: bool,
    ) {
        if vertical && primary_or_uncontrolled && !self.config_explicit && !self.physics_explicit {
            config.always_scrollable = true;
            self.always_scrollable_explicit = true;
        }
    }

    /// Spawn markers for a builder root (WP-2): `inheritable` set, not
    /// yet applied, with the per-field explicit markers recorded from
    /// the builder calls. A passed `ScrollConfig` counts explicit for
    /// every field (it replaces the resource wholesale); the
    /// `Option`-shaped builder fields pass their `is_some()` marker.
    #[allow(
        clippy::fn_params_excessive_bools,
        reason = "spawn-time builder markers threaded into one constructor"
    )]
    pub(super) const fn for_builder(
        config_explicit: bool,
        physics_explicit: bool,
        deceleration_explicit: bool,
        always_scrollable_explicit: bool,
        physics_policy_explicit: bool,
        scrollbar_explicit: bool,
        direction_explicit: bool,
        keyboard_dismiss_explicit: bool,
        overscroll_explicit: bool,
    ) -> Self {
        Self {
            inheritable: true,
            applied: false,
            host_controlled: false,
            config_explicit,
            physics_explicit,
            deceleration_explicit,
            always_scrollable_explicit,
            physics_policy_explicit,
            scrollbar_explicit,
            direction_explicit,
            keyboard_dismiss_explicit,
            overscroll_explicit,
            drag_devices_explicit: false,
            multitouch_drag_explicit: false,
            pointer_axis_modifiers_explicit: false,
            platform_explicit: false,
            slops_explicit: false,
            safe_area_explicit: false,
        }
    }
}

/// App-wide scroll behavior inherited by builder-spawned scroll roots
/// (Flutter `ScrollConfiguration`/`ScrollBehavior`,
/// `widgets/scroll_configuration.dart:73-275`; SCROLL-02/WP-2).
///
/// Insert it (or let a design-system preset build it — e.g.
/// `material_scroll_behavior()` in `bevy_ui_material`,
/// `cupertino_scroll_behavior()` in `bevy_ui_cupertino`) and every
/// [`super::view::ScrollView`]/[`super::virtual_list::VirtualListView`]/
/// [`super::virtual_grid::VirtualGridView`] root that did not set the
/// corresponding builder field inherits from it — unless a nearer
/// [`ScrollBehaviorComponent`] ancestor shadows it (see the module docs
/// for the resolution order).
///
/// The default resource is exactly
/// [`ScrollConfig::default`] with the two switches unset, so an app that
/// never touches the resource sees no behaviour change (the plugin
/// initializes it, and applying the default to a default spawn is a
/// no-op).
#[derive(Resource, Debug, Clone, PartialEq, Default)]
pub struct ScrollBehaviorResource {
    /// Inherited per-view configuration (`ScrollBehavior.axisDirection` /
    /// `physics` / `dragDevices` / `pointerAxisModifiers`, …): physics
    /// (with its policy chain), deceleration rate, platform, drag
    /// devices, axis modifiers, reverse, always-scrollable, slop
    /// overrides, and safe-area.
    ///
    /// Applied per field unless the builder
    /// set that field explicitly (see the module docs); `shrink_wrap`
    /// is the one exception — it is a spawn-time layout decision (the
    /// root size is already built) and is never inherited.
    pub config: ScrollConfig,
    /// Whether builder-silent roots get a built-in scrollbar overlay
    /// (Flutter `ScrollBehavior.scrollbars`, `copyWith(scrollbars:)`,
    /// `widgets/scroll_configuration.dart:85-105`; FEHL-06 theme part).
    ///
    /// `None` (the default) keeps the per-view builder decision.
    /// `Some(true)` spawns the default-spec overlay on roots whose
    /// builder never touched the scrollbar; `Some(false)` removes a
    /// builder-silent overlay (builder roots spawn one only through an
    /// explicit scrollbar call, which always wins, so in practice this
    /// is a no-op safeguard).
    ///
    /// Note the foundation deviation from
    /// Flutter: overlays are per-view opt-ins here, never automatic
    /// desktop chrome.
    pub scrollbars: Option<bool>,
    /// Whether overscroll indicators may paint (Flutter
    /// `ScrollBehavior.overscroll` / `overscrollIndicator`,
    /// `copyWith(overscroll:)`,
    /// `widgets/scroll_configuration.dart:85-105,178-195`;
    /// WP-24-9/SCROLL-02).
    ///
    /// Live since WP-24-9: on builder-silent roots `Some(true)`
    /// spawns the default glow spec ([`OverscrollIndicator::glow_default`],
    /// Flutter's base-behavior glow) and `Some(false)` removes an
    /// inherited one again — fed by the same
    /// [`super::notifications::ScrollNotification::Overscroll`]
    /// emissions (signed excess + hit velocity) the indicator
    /// curves consume, with both edges exposed on the state via
    /// `leading_overscroll()`/`trailing_overscroll()` (WP-8/S-02).
    ///
    /// A per-view builder spec always wins; `None` (the default)
    /// keeps whatever the per-view builder picked (no indicator
    /// unless opted in). Design crates may stamp their own mode/
    /// color as the root spec instead of relying on this switch.
    pub overscroll: Option<bool>,
}

impl ScrollBehaviorResource {
    /// Creates a resource inheriting `config` (both switches unset).
    #[must_use]
    pub const fn new(config: ScrollConfig) -> Self {
        Self {
            config,
            scrollbars: None,
            overscroll: None,
        }
    }

    /// Creates a resource for a platform preset (`ScrollBehavior`
    /// platform physics, `widgets/scroll_configuration.dart:227-257`):
    /// the config is exactly [`ScrollConfig::platform`].
    #[must_use]
    pub fn platform(platform: ScrollPlatform) -> Self {
        Self::new(ScrollConfig::platform(platform))
    }

    /// Sets the scrollbar overlay switch (see the field docs).
    #[must_use]
    pub const fn with_scrollbars(mut self, scrollbars: bool) -> Self {
        self.scrollbars = Some(scrollbars);
        self
    }

    /// Sets the overscroll-indicator switch (see the field docs).
    #[must_use]
    pub const fn with_overscroll(mut self, overscroll: bool) -> Self {
        self.overscroll = Some(overscroll);
        self
    }

    /// Sets the inherited config (`copyWith`-style replacement of the
    /// whole [`ScrollConfig`]).
    #[must_use]
    pub fn with_config(mut self, config: ScrollConfig) -> Self {
        self.config = config;
        self
    }
}

/// The per-entity component form of [`ScrollBehaviorResource`]
/// (Flutter's `ScrollConfiguration` widget, WP-24-8/SCROLL-04).
///
/// Hosted by a pane ancestor so every inheriting scroll root below it
/// resolves this behavior instead of the app-wide resource (Flutter's
/// `ScrollConfiguration` widget,
/// `widgets/scroll_configuration.dart:396-402`).
///
/// The wrapper exists because Bevy 0.20 enforces singletons for
/// `derive(Resource)` types (see the `MediaQueryData` docs in
/// `crate::media_query`): the resource singleton and the per-entity
/// values must be distinct types.
///
/// [`nearest_scroll_behavior`] unwraps
/// this component, so consumers read plain [`ScrollBehaviorResource`]
/// values either way. Insert it on any ancestor entity (a pane, a
/// scaffold section, the scroll root itself); the live inheritance
/// pass picks edits up on the next frame.
#[derive(Debug, Clone, PartialEq, Component)]
pub struct ScrollBehaviorComponent(pub ScrollBehaviorResource);

impl ScrollBehaviorComponent {
    /// Creates the component form of `behavior`.
    #[must_use]
    pub const fn new(behavior: ScrollBehaviorResource) -> Self {
        Self(behavior)
    }

    /// Creates a component for a platform preset
    /// ([`ScrollBehaviorResource::platform`]).
    #[must_use]
    pub fn platform(platform: ScrollPlatform) -> Self {
        Self(ScrollBehaviorResource::platform(platform))
    }

    /// Returns the inner behavior.
    #[must_use]
    pub fn into_inner(self) -> ScrollBehaviorResource {
        self.0
    }
}

impl std::ops::Deref for ScrollBehaviorComponent {
    type Target = ScrollBehaviorResource;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for ScrollBehaviorComponent {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl From<ScrollBehaviorResource> for ScrollBehaviorComponent {
    fn from(behavior: ScrollBehaviorResource) -> Self {
        Self::new(behavior)
    }
}

/// Finds the nearest [`ScrollBehaviorResource`] at or above `entity`.
///
/// The walk unwraps the [`ScrollBehaviorComponent`] an ancestor hosts
/// — the Bevy form of Flutter's `ScrollConfiguration.of(context)`
/// (`widgets/scroll_configuration.dart:407-412`, WP-24-8/SCROLL-04).
///
/// The walk starts at the entity itself and follows [`ChildOf`]
/// upwards for at most [`MAX_SCROLL_BEHAVIOR_DEPTH`] links, mirroring
/// `nearest_media_query`; `None` means no ancestor carries a component
/// value and the caller uses the [`ScrollBehaviorResource`] resource
/// (Flutter's default-`ScrollBehavior` fallback).
#[must_use]
pub fn nearest_scroll_behavior(
    entity: Entity,
    behaviors: &Query<&ScrollBehaviorComponent>,
    parents: &Query<&ChildOf>,
) -> Option<ScrollBehaviorResource> {
    let mut current = Some(entity);
    for _ in 0..=MAX_SCROLL_BEHAVIOR_DEPTH {
        let node = current?;
        if let Ok(value) = behaviors.get(node) {
            return Some(value.0.clone());
        }
        current = parents.get(node).ok().map(ChildOf::parent);
    }
    None
}

/// Merges the resource config into a spawned root's config (pure).
///
/// A passed builder config (`config_explicit`) replaces the inherited
/// behavior wholesale. Otherwise each resource field fills in except
/// the ones the builder set explicitly; a resource physics policy
/// folds its `base` into `physics` exactly like the spawn resolution
/// does (unless the builder set physics).
///
/// `shrink_wrap` is never inherited (spawn-time layout, see the type
/// docs).
fn merged_inherited_config(
    current: &ScrollConfig,
    inherited: &ScrollConfig,
    flags: ScrollBehaviorSpawnFlags,
) -> ScrollConfig {
    if flags.config_explicit {
        return current.clone();
    }
    let mut merged = current.clone();
    if !flags.physics_policy_explicit {
        merged.physics_policy.clone_from(&inherited.physics_policy);
        if !flags.physics_explicit {
            merged.physics = inherited
                .physics_policy
                .as_ref()
                .map_or(inherited.physics, |policy| policy.base);
        }
    }
    if !flags.deceleration_explicit {
        merged.deceleration_rate = inherited.deceleration_rate;
    }
    if !flags.always_scrollable_explicit {
        merged.always_scrollable = inherited.always_scrollable;
    }
    if !flags.drag_devices_explicit {
        merged.drag_devices = inherited.drag_devices;
    }
    if !flags.multitouch_drag_explicit {
        merged.multitouch_drag_strategy = inherited.multitouch_drag_strategy;
    }
    if !flags.pointer_axis_modifiers_explicit {
        merged
            .pointer_axis_modifiers
            .clone_from(&inherited.pointer_axis_modifiers);
    }
    if !flags.direction_explicit {
        merged.reverse = inherited.reverse;
        merged.axis_direction = inherited.axis_direction;
    }
    if !flags.keyboard_dismiss_explicit {
        merged.keyboard_dismiss_behavior = inherited.keyboard_dismiss_behavior;
    }
    if !flags.platform_explicit {
        merged.platform = inherited.platform;
    }
    if !flags.slops_explicit {
        merged.mouse_hit_slop_px = inherited.mouse_hit_slop_px;
        merged.mouse_pan_slop_px = inherited.mouse_pan_slop_px;
        merged.touch_hit_slop_px = inherited.touch_hit_slop_px;
        merged.touch_pan_slop_px = inherited.touch_pan_slop_px;
        merged.pen_hit_slop_px = inherited.pen_hit_slop_px;
        merged.pen_pan_slop_px = inherited.pen_pan_slop_px;
    }
    if !flags.safe_area_explicit {
        merged.safe_area = inherited.safe_area;
    }
    merged
}

/// Widens the spawn-time markers with host-owned groups (WP-24-8).
///
/// `expected` is what inheritance alone would have produced from the
/// spawn snapshot under `previous` (the source last applied); any
/// group where the live `current` config diverges from it was edited
/// directly on the root's [`ScrollConfig`] component since, so it
/// counts as explicit for this merge.
///
/// Groups the host left alone keep
/// the spawn markers, so ancestor/resource edits keep propagating to
/// them live. A passed whole config (`config_explicit`) needs no
/// widening — the merge returns the live config untouched either way.
fn effective_inheritance_flags(
    current: &ScrollConfig,
    spawn: &ScrollConfig,
    previous: &ScrollBehaviorResource,
    flags: ScrollBehaviorSpawnFlags,
) -> ScrollBehaviorSpawnFlags {
    let mut effective = flags;
    if flags.config_explicit {
        return effective;
    }
    let expected = merged_inherited_config(spawn, &previous.config, flags);
    if current.physics != expected.physics {
        effective.physics_explicit = true;
    }
    if current.physics_policy != expected.physics_policy {
        effective.physics_policy_explicit = true;
    }
    if current.deceleration_rate != expected.deceleration_rate {
        effective.deceleration_explicit = true;
    }
    if current.always_scrollable != expected.always_scrollable {
        effective.always_scrollable_explicit = true;
    }
    if current.drag_devices != expected.drag_devices {
        effective.drag_devices_explicit = true;
    }
    if current.multitouch_drag_strategy != expected.multitouch_drag_strategy {
        effective.multitouch_drag_explicit = true;
    }
    if current.pointer_axis_modifiers != expected.pointer_axis_modifiers {
        effective.pointer_axis_modifiers_explicit = true;
    }
    if current.reverse != expected.reverse || current.axis_direction != expected.axis_direction {
        effective.direction_explicit = true;
    }
    if current.keyboard_dismiss_behavior != expected.keyboard_dismiss_behavior {
        effective.keyboard_dismiss_explicit = true;
    }
    if current.platform != expected.platform {
        effective.platform_explicit = true;
    }
    if current.mouse_hit_slop_px != expected.mouse_hit_slop_px
        || current.mouse_pan_slop_px != expected.mouse_pan_slop_px
        || current.touch_hit_slop_px != expected.touch_hit_slop_px
        || current.touch_pan_slop_px != expected.touch_pan_slop_px
        || current.pen_hit_slop_px != expected.pen_hit_slop_px
        || current.pen_pan_slop_px != expected.pen_pan_slop_px
    {
        effective.slops_explicit = true;
    }
    if current.safe_area != expected.safe_area {
        effective.safe_area_explicit = true;
    }
    effective
}

/// Reconciles the inherited scrollbars switch for one root
/// (extracted from [`apply_inherited_scroll_behavior_system`]):
/// spawns/despawns the default overlay on builder-silent roots.
/// Returns the root's next `show_scrollbar` value when it changed.
#[allow(
    clippy::too_many_arguments,
    reason = "reconcile inputs (root, switch, reused track lookup) threaded into one helper"
)]
#[allow(
    clippy::implicit_hasher,
    reason = "the track lookup is the inheritance pass's system-private scratch map"
)]
fn reconcile_inherited_scrollbars(
    commands: &mut Commands,
    entity: Entity,
    axis: super::physics::ScrollAxis,
    offset: bevy::math::Vec2,
    switch: Option<bool>,
    tracks: &Query<(Entity, &ChildOf), With<ScrollViewScrollbarTrack>>,
    tracks_by_root: &mut HashMap<Entity, Vec<Entity>>,
    tracks_built: &mut bool,
) -> Option<bool> {
    let switch = switch?;
    if !*tracks_built {
        tracks_by_root.clear();
        for (track, child_of) in tracks.iter() {
            tracks_by_root
                .entry(child_of.parent())
                .or_default()
                .push(track);
        }
        *tracks_built = true;
    }
    let root_tracks = tracks_by_root.get(&entity);
    match switch {
        true if root_tracks.is_none_or(Vec::is_empty) => {
            let spec = ScrollbarSpec::new().show_scrollbar(true);
            spawn_scrollbars_for_axis(commands, entity, axis, &spec, offset);
            Some(true)
        }
        false => {
            let root_tracks = root_tracks?;
            for track in root_tracks {
                commands.entity(*track).despawn();
            }
            Some(false)
        }
        true => None,
    }
}

/// Reconciles the inherited overscroll switch for one root
/// (extracted from [`apply_inherited_scroll_behavior_system`];
/// WP-24-9/SCROLL-02): `Some(true)` spawns the default glow spec
/// on builder-silent roots without one, `Some(false)` removes an
/// *inherited* spec (and its edges) again; host-owned specs
/// (builder call or directly inserted component) are never
/// touched.
///
/// Returns the root's next inherited flag.
#[allow(
    clippy::too_many_arguments,
    reason = "reconcile inputs (root, switch, reused edge lookup) threaded into one helper"
)]
#[allow(
    clippy::implicit_hasher,
    reason = "the edge lookup is the inheritance pass's system-private scratch map"
)]
fn reconcile_inherited_overscroll(
    commands: &mut Commands,
    entity: Entity,
    axis: super::physics::ScrollAxis,
    spec_present: bool,
    inherited: bool,
    switch: Option<bool>,
    glow_edges: &Query<(Entity, &ChildOf), With<ScrollOverscrollGlowEdge>>,
    glow_by_root: &mut HashMap<Entity, Vec<Entity>>,
    glow_built: &mut bool,
) -> bool {
    let Some(switch) = switch else {
        return inherited;
    };
    if !*glow_built {
        glow_by_root.clear();
        for (edge, child_of) in glow_edges.iter() {
            glow_by_root
                .entry(child_of.parent())
                .or_default()
                .push(edge);
        }
        *glow_built = true;
    }
    let root_edges = glow_by_root.get(&entity);
    match (switch, inherited, spec_present) {
        (true, false, false) if root_edges.is_none_or(Vec::is_empty) => {
            spawn_overscroll_indicator(commands, entity, axis, OverscrollIndicator::glow_default());
            true
        }
        (false, true, _) => {
            if let Some(root_edges) = root_edges {
                for edge in root_edges {
                    commands.entity(*edge).despawn();
                }
            }
            commands.entity(entity).remove::<OverscrollIndicator>();
            false
        }
        _ => inherited,
    }
}

/// Live inheritance pass (WP-2/SCROLL-02, WP-24-8/SCROLL-04).
///
/// Merges the resolved inherited behavior — the nearest
/// [`ScrollBehaviorComponent`] ancestor, else the app-wide
/// [`ScrollBehaviorResource`] — into every builder-spawned scroll
/// root, before the wheel/sync passes read its [`ScrollConfig`] this
/// frame.
///
/// The pass is live: it re-resolves the source every frame, so
/// ancestor insertion/mutation/removal, reparenting and resource edits
/// propagate to inheriting descendants (materialized through the usual
/// `Changed<ScrollConfig>` path in
/// [`super::sync::sync_scroll_views_system`]).
///
/// Registered by `UiFoundationPlugin` ahead of
/// [`super::wheel::handle_mouse_wheel_scroll_system`] and
/// [`super::sync::sync_scroll_views_system`].
///
/// Roots whose builder set a
/// field explicitly keep it (merge rule: `merged_inherited_config`),
/// as do field groups the host diverged directly on the live component
/// (`effective_inheritance_flags`); the `scrollbars` switch
/// spawns/removes the default overlay on builder-silent roots, the
/// `overscroll` switch spawns/removes the default glow spec the
/// same way (WP-24-9), and the inheritable root's `SafeAreaNode`
/// follows the merged `safe_area`.
///
/// Hand-built roots (no `inheritable` flag), host-controlled roots and
/// roots without a [`ScrollConfig`] component are skipped; while no
/// source exists at all (no ancestor component and no resource) a root
/// stays pending, and once a source was applied its removal reverts
/// the root to the default behavior instead of freezing stale values.
#[allow(
    clippy::implicit_hasher,
    reason = "the Local HashMap is system-private scratch state, not a caller-facing hasher-generic API"
)]
pub fn apply_inherited_scroll_behavior_system(
    behavior: Option<Res<ScrollBehaviorResource>>,
    mut commands: Commands,
    mut views: Query<(
        Entity,
        &mut ScrollViewState,
        &mut ScrollConfig,
        Option<&OverscrollIndicator>,
    )>,
    behaviors: Query<&ScrollBehaviorComponent>,
    parents: Query<&ChildOf>,
    safe_nodes: Query<(), With<SafeAreaNode>>,
    tracks: Query<(Entity, &ChildOf), With<ScrollViewScrollbarTrack>>,
    glow_edges: Query<(Entity, &ChildOf), With<ScrollOverscrollGlowEdge>>,
    // Reused track lookup, built lazily on the first builder-silent
    // root whose source sets the scrollbars switch (frames with
    // nothing to reconcile pay no hierarchy walk or allocation) and
    // cleared between frames.
    mut tracks_by_root: Local<HashMap<Entity, Vec<Entity>>>,
    // Reused glow-edge lookup, built lazily like the track one when
    // a source sets the overscroll switch.
    mut glow_by_root: Local<HashMap<Entity, Vec<Entity>>>,
) {
    let mut tracks_built = false;
    let mut glow_built = false;
    for (entity, mut state, mut config, indicator_spec) in &mut views {
        let flags = state.behavior_spawn;
        if !flags.inheritable || flags.host_controlled {
            continue;
        }
        let previous = state.behavior_last_inherited.clone();
        // Resolution: nearest ancestor component wins wholesale, then
        // the app-wide resource, then (only after a source was once
        // applied) the default behavior a removed source reverts to.
        let resolved = nearest_scroll_behavior(entity, &behaviors, &parents)
            .or_else(|| behavior.as_deref().cloned())
            .or_else(|| previous.is_some().then(ScrollBehaviorResource::default));
        let Some(resolved) = resolved else {
            continue;
        };
        if previous.is_none() && !flags.applied {
            // A host that replaced/mutated the live `ScrollConfig`
            // between spawn and this first pass has taken manual
            // control (the divergence from the spawn snapshot is the
            // signal — change detection alone cannot tell a spawn
            // insert from a host insert on the first frame): detach
            // the root from inheritance for good (WP-2 contract).
            let host_controlled = state
                .behavior_spawn_config
                .as_ref()
                .is_some_and(|spawn_config| spawn_config != &*config);
            if host_controlled {
                state.behavior_spawn.host_controlled = true;
                state.behavior_spawn.applied = true;
                continue;
            }
        }
        let effective = previous.as_ref().map_or(flags, |previous| {
            let spawn = state
                .behavior_spawn_config
                .clone()
                .unwrap_or_else(|| (*config).clone());
            effective_inheritance_flags(&config, &spawn, previous, flags)
        });
        let merged = merged_inherited_config(&config, &resolved.config, effective);
        let merged_safe_area = merged.safe_area;
        if merged != *config {
            *config = merged;
        }
        // The root's `SafeAreaNode` follows the merged decision live
        // (insert on first inheritance or on a true flip, remove when
        // the merged decision turns false). Inheritable roots only
        // ever carry the node from this decision (spawn inserts it
        // from the spawn config's identical field), so reconciling
        // presence cannot fight a hand-placed node elsewhere.
        let has_safe_node = safe_nodes.contains(entity);
        if merged_safe_area && !has_safe_node {
            commands.entity(entity).insert(SafeAreaNode::new());
        } else if !merged_safe_area && has_safe_node {
            commands.entity(entity).remove::<SafeAreaNode>();
        }
        if !flags.scrollbar_explicit
            && let Some(show) = reconcile_inherited_scrollbars(
                &mut commands,
                entity,
                state.axis,
                state.offset,
                resolved.scrollbars,
                &tracks,
                &mut tracks_by_root,
                &mut tracks_built,
            )
            && state.show_scrollbar != show
        {
            state.show_scrollbar = show;
        }
        // Overscroll switch (WP-24-9/SCROLL-02): mirrors the
        // scrollbar reconcile above; see
        // `reconcile_inherited_overscroll`.
        if !flags.overscroll_explicit {
            let inherited = state.overscroll_indicator.inherited;
            let next = reconcile_inherited_overscroll(
                &mut commands,
                entity,
                state.axis,
                indicator_spec.is_some(),
                inherited,
                resolved.overscroll,
                &glow_edges,
                &mut glow_by_root,
                &mut glow_built,
            );
            if next != inherited {
                state.overscroll_indicator.inherited = next;
            }
        }
        // Bookkeeping writes are equality-gated normal writes
        // (ARCH-FND-01): this pass runs before `sync_scroll_views_system`
        // every frame, so an unconditional write would read as an
        // external change to the sync pass on every idle frame.
        if !state.behavior_spawn.applied {
            state.behavior_spawn.applied = true;
        }
        let inherited = Some(resolved);
        if state.behavior_last_inherited != inherited {
            state.behavior_last_inherited = inherited;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scroll::ScrollDecelerationRate;
    use crate::scroll::ScrollDragDevices;
    use crate::scroll::ScrollPhysics;
    use crate::scroll::ScrollPhysicsPolicy;

    fn flags() -> ScrollBehaviorSpawnFlags {
        ScrollBehaviorSpawnFlags {
            inheritable: true,
            ..ScrollBehaviorSpawnFlags::default()
        }
    }

    #[test]
    fn default_resource_is_todays_default_config() {
        // WP-2 step 1: the default resource must be verhaltensneutral —
        // exactly `ScrollConfig::default()`, both switches unset.
        let resource = ScrollBehaviorResource::default();
        assert_eq!(resource.config, ScrollConfig::default());
        assert_eq!(resource.scrollbars, None);
        assert_eq!(resource.overscroll, None);
        // Applying it to a default spawn changes nothing.
        let merged = merged_inherited_config(&ScrollConfig::default(), &resource.config, flags());
        assert_eq!(merged, ScrollConfig::default());
    }

    #[test]
    fn platform_resource_carries_the_preset_physics() {
        // `ScrollConfig::platform` mapping (Flutter
        // `widgets/scroll_configuration.dart:227-257`): iOS bouncing,
        // macOS bouncing/fast, everything else clamping.
        let ios = ScrollBehaviorResource::platform(ScrollPlatform::Ios);
        assert_eq!(ios.config.physics, ScrollPhysics::Bouncing);
        assert_eq!(ios.config.platform, Some(ScrollPlatform::Ios));
        let macos = ScrollBehaviorResource::platform(ScrollPlatform::MacOs);
        assert_eq!(macos.config.deceleration_rate, ScrollDecelerationRate::Fast);
        let android = ScrollBehaviorResource::platform(ScrollPlatform::Android);
        assert_eq!(android.config.physics, ScrollPhysics::Clamping);
    }

    #[test]
    fn explicit_builder_fields_beat_the_resource_per_field() {
        let inherited =
            ScrollConfig::platform(ScrollPlatform::Ios).with_drag_devices(ScrollDragDevices::TOUCH);
        let mut explicit = flags();
        explicit.physics_explicit = true;
        explicit.deceleration_explicit = true;
        let mut current = ScrollConfig::default().with_physics(ScrollPhysics::Clamping);
        current.deceleration_rate = ScrollDecelerationRate::Fast;
        let merged = merged_inherited_config(&current, &inherited, explicit);
        assert_eq!(merged.physics, ScrollPhysics::Clamping);
        assert_eq!(merged.deceleration_rate, ScrollDecelerationRate::Fast);
        // Fields the builder did not set still inherit.
        assert_eq!(merged.drag_devices, ScrollDragDevices::TOUCH);
        assert_eq!(merged.platform, Some(ScrollPlatform::Ios));
    }

    #[test]
    fn passed_config_replaces_the_resource_wholesale() {
        let inherited =
            ScrollConfig::platform(ScrollPlatform::Ios).with_drag_devices(ScrollDragDevices::TOUCH);
        let mut explicit = flags();
        explicit.config_explicit = true;
        let current = ScrollConfig::default().with_drag_devices(ScrollDragDevices::MOUSE);
        let merged = merged_inherited_config(&current, &inherited, explicit);
        assert_eq!(merged, current);
    }

    #[test]
    fn resource_policy_folds_its_base_into_physics() {
        // Spawn fold parity (WP-1): a resource policy's base becomes the
        // config physics so `effective_physics` resolves against the
        // physics that actually runs.
        let policy = ScrollPhysicsPolicy::from_physics(ScrollPhysics::Bouncing)
            .with_always_scrollable(true)
            .with_min_fling_distance(36.0);
        let inherited = ScrollConfig::default().with_physics_policy(policy.clone());
        let merged = merged_inherited_config(&ScrollConfig::default(), &inherited, flags());
        assert_eq!(merged.physics, ScrollPhysics::Bouncing);
        assert_eq!(merged.physics_policy, Some(policy));
        assert!(merged.effective_physics().always_scrollable);
        assert_eq!(merged.effective_physics().min_fling_distance, Some(36.0));

        // An explicit builder physics outranks the policy base while the
        // policy overrides still inherit (spawn parity).
        let mut explicit = flags();
        explicit.physics_explicit = true;
        let current = ScrollConfig::default().with_physics(ScrollPhysics::NeverScrollable);
        let merged = merged_inherited_config(&current, &inherited, explicit);
        assert_eq!(merged.physics, ScrollPhysics::NeverScrollable);
        assert_eq!(
            merged.physics_policy,
            Some(
                ScrollPhysicsPolicy::from_physics(ScrollPhysics::Bouncing)
                    .with_always_scrollable(true)
                    .with_min_fling_distance(36.0)
            )
        );
    }

    #[test]
    fn host_divergence_marks_only_the_touched_group() {
        // WP-24-8: a direct edit of the live component owns its field
        // group against later inheritance; untouched groups keep
        // inheriting, and editing back releases the group.
        let previous = ScrollBehaviorResource::platform(ScrollPlatform::Ios);
        let spawn = ScrollConfig::default();
        let mut current = merged_inherited_config(&spawn, &previous.config, flags());
        current.reverse = true;
        let effective = effective_inheritance_flags(&current, &spawn, &previous, flags());
        assert!(effective.direction_explicit);
        assert!(!effective.physics_explicit);
        assert!(!effective.physics_policy_explicit);
        assert!(!effective.drag_devices_explicit);
        assert!(!effective.platform_explicit);

        // The next source (Android) folds into the unowned groups
        // while the owned direction stays at the host's value.
        let next = ScrollBehaviorResource::platform(ScrollPlatform::Android);
        let merged = merged_inherited_config(&current, &next.config, effective);
        assert_eq!(merged.physics, ScrollPhysics::Clamping);
        assert_eq!(merged.platform, Some(ScrollPlatform::Android));
        assert!(merged.reverse, "host-owned direction survives");

        // Release: back at the inherited value, nothing is owned.
        current.reverse = false;
        let released = effective_inheritance_flags(&current, &spawn, &previous, flags());
        assert!(!released.direction_explicit);
        let merged = merged_inherited_config(&current, &next.config, released);
        assert!(!merged.reverse);
    }

    #[test]
    fn nearest_scroll_behavior_finds_the_closest_ancestor() {
        // WP-24-8: `ScrollConfiguration.of(context)` semantics — the
        // walk is self-inclusive, nearest wins, no ancestor is `None`
        // (the caller's resource fallback in Flutter is the default
        // `ScrollBehavior`, `scroll_configuration.dart:407-412`).
        use std::sync::{Arc, Mutex};

        let mut app = bevy::app::App::new();
        let outer = app
            .world_mut()
            .spawn(ScrollBehaviorComponent::platform(ScrollPlatform::Android))
            .id();
        let inner = app
            .world_mut()
            .spawn((
                ScrollBehaviorComponent::platform(ScrollPlatform::Ios),
                ChildOf(outer),
            ))
            .id();
        let child = publish_child(&mut app, inner);
        let outer_child = publish_child(&mut app, outer);
        let orphan = app.world_mut().spawn_empty().id();
        let found: Arc<Mutex<Vec<Option<ScrollBehaviorResource>>>> =
            Arc::new(Mutex::new(Vec::new()));
        let found_in_system = Arc::clone(&found);
        app.add_systems(
            bevy::app::Update,
            move |behaviors: Query<&ScrollBehaviorComponent>, parents: Query<&ChildOf>| {
                let mut found = found_in_system
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                found.push(nearest_scroll_behavior(child, &behaviors, &parents));
                found.push(nearest_scroll_behavior(outer_child, &behaviors, &parents));
                found.push(nearest_scroll_behavior(inner, &behaviors, &parents));
                found.push(nearest_scroll_behavior(orphan, &behaviors, &parents));
            },
        );
        app.update();
        let found = found
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert_eq!(
            found[0],
            Some(ScrollBehaviorResource::platform(ScrollPlatform::Ios)),
            "nearest (inner) ancestor wins"
        );
        assert_eq!(
            found[1],
            Some(ScrollBehaviorResource::platform(ScrollPlatform::Android)),
            "outer ancestor for its direct subtree"
        );
        assert_eq!(
            found[2],
            Some(ScrollBehaviorResource::platform(ScrollPlatform::Ios)),
            "the walk includes the entity itself"
        );
        assert_eq!(found[3], None, "no ancestor component anywhere");
    }

    fn publish_child(app: &mut bevy::app::App, parent: Entity) -> Entity {
        app.world_mut().spawn(ChildOf(parent)).id()
    }
}
