//! Sleep/wake for settled ripples (#369).
//!
//! `update_md3_ripple_materials_system` used to rebuild a complete
//! input fingerprint per ripple per frame to discover that nothing
//! had changed, and it mutably borrowed every `Md3RippleState` on
//! the way, marking resting ripples changed forever. A settled
//! ripple now sleeps instead: the update system inserts
//! [`Md3RippleAsleep`] after its last full paint and its main query
//! skips sleeping ripples entirely, so an idle frame touches none
//! of their components. This module's wake system runs before the
//! update system and removes the marker again when any input the
//! paint depends on changed since the ripple fell asleep:
//!
//! * its own components (ripple/interaction/fade/stacked/gesture/
//!   elevation/palette state, paint redirects, factory, splash
//!   snapshots, `Pressed`/`Md3Disabled` markers, material node,
//!   border, computed node, global transform, elevation level,
//!   picking interaction), including their removals;
//! * ancestor inputs on the owner or paint entity chain
//!   ([`UiOpacity`], backdrop `BackgroundColor`, [`ThemeContext`],
//!   [`ThemeScope`], reparenting or detaching [`ChildOf`]) — only
//!   the ripples below a changed ancestor wake;
//! * the backdrop-rect source's colour/layout when it moved;
//! * global resources ([`Md3Theme`], touch thresholds,
//!   transitional theme/scheme, pointer-focus policy, first
//!   appearance of the material storage) — these wake every
//!   ripple, but only on the frames they actually change;
//! * an external edit of the ripple's material asset (its own
//!   writes are counted in [`Md3RippleMaterialSelfWrites`] and do
//!   not self-wake).

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::material::Md3RippleMaterial;
use super::state::{
    Md3RippleBackdropRect, Md3RipplePaintTarget, Md3RippleSparkleSeed, Md3RippleSplashAlpha,
    Md3RippleState, Md3SplashFactory,
};
use crate::components::actions::buttons::Md3ActionPaintedSurface;
use crate::core::a11y::Md3TouchThresholds;
use crate::core::interaction::{Md3InteractionState, Md3TouchGestureState};
use crate::core::states::Md3Disabled;
use crate::effects::highlights::Md3StackedHighlights;
use crate::effects::state_layer::{
    Md3ActionPaletteTransition, Md3BaseElevation, Md3StateLayerFade,
};
use crate::foundations::elevation::{ThemeElevation, ThemeShadowColor};
use crate::foundations::theme::{MAX_THEME_CONTEXT_DEPTH, Md3Theme, ThemeContext};
use crate::foundations::theme_scope::{ScopedThemeQueries, ThemeScope};
use crate::foundations::theme_transition::Md3TransitionalScheme;
use bevy::asset::{AssetEvent, AssetId, Assets};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::message::MessageReader;
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut, SystemParam};
use bevy::picking::hover::PickingInteraction;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::ui::{BackgroundColor, BorderColor, ComputedNode, Pressed, UiGlobalTransform};
use bevy_ui_foundation::display::UiOpacity;
use bevy_ui_foundation::self_and_ancestors;

/// Sleep marker for a settled ripple.
///
/// Inserted by the update system once the last full paint is on
/// the material. Sleeping ripples are excluded from the update
/// query and cost nothing per frame;
/// [`wake_md3_ripples_system`] removes the marker when an input
/// changes. New ripples start awake (no marker).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Md3RippleAsleep;

/// Per-asset records the update system leaves for the wake system.
///
/// How many `Modified` asset events its own writes caused (so
/// they are not mistaken for external edits), and the material
/// as last painted (the fallback comparison for apps without an
/// `AssetPlugin` flushing asset events into `Messages`).
/// Registered by the core plugin; when absent (hand-rolled
/// registrations), asset edits conservatively wake every
/// sleeping ripple once, which repaints nothing (the update
/// system's equality guard) and settles again.
#[derive(Resource, Debug, Default)]
pub struct Md3RippleMaterialSelfWrites {
    /// Own writes not yet consumed as asset events, per asset.
    pub(crate) writes: HashMap<AssetId<Md3RippleMaterial>, u32>,
    /// Uniform bits as last painted by the update system, per asset.
    pub(crate) expected: HashMap<AssetId<Md3RippleMaterial>, [u32; 62]>,
    /// Heartbeat: incremented by the wake system on every run.
    /// The update system only lets a ripple sleep while this is
    /// non-zero, so a hand-rolled registration of the update
    /// system without the wake system never strands a sleeping
    /// ripple that nothing would wake again.
    pub(crate) wake_runs: u64,
}

/// Presence/tick locals of the wake system: which global inputs
/// existed at the previous run, so insertions and removals of the
/// optional resources wake sleeping ripples exactly once.
#[derive(Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag mirrors one independent optional global input's presence"
)]
pub struct RippleWakeLocals {
    had_theme: bool,
    had_transitional_theme: bool,
    had_transitional_scheme: bool,
    had_pointer_focus: bool,
    had_thresholds: bool,
    had_materials: bool,
}

/// Bundled change-detection queries of the wake system (the
/// system already sits at Bevy's function-parameter limit once
/// the scoped-theme bundle is counted).
#[derive(SystemParam)]
pub struct RippleWakeQueries<'w, 's> {
    sleeping: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3RippleState,
            Option<&'static Md3RipplePaintTarget>,
            Option<&'static Md3ActionPaintedSurface>,
        ),
        bevy::ecs::query::With<Md3RippleAsleep>,
    >,
    paint_parts: Query<
        'w,
        's,
        (
            Option<&'static Md3RippleSplashAlpha>,
            Option<&'static Md3RippleSparkleSeed>,
            Option<&'static Md3RippleBackdropRect>,
        ),
    >,
    material_nodes:
        Query<'w, 's, &'static bevy::ui_render::prelude::MaterialNode<Md3RippleMaterial>>,
    asset_events: Option<MessageReader<'w, 's, AssetEvent<Md3RippleMaterial>>>,
    changed_ripple_state: Query<'w, 's, Entity, Changed<Md3RippleState>>,
    changed_interaction: Query<'w, 's, Entity, Changed<Md3InteractionState>>,
    changed_fade: Query<'w, 's, Entity, Changed<Md3StateLayerFade>>,
    changed_stacked: Query<'w, 's, Entity, Changed<Md3StackedHighlights>>,
    changed_gesture: Query<'w, 's, Entity, Changed<Md3TouchGestureState>>,
    changed_base_elevation: Query<'w, 's, Entity, Changed<Md3BaseElevation>>,
    changed_elevation_transition:
        Query<'w, 's, Entity, Changed<super::elevation::Md3ElevationTransition>>,
    changed_palette: Query<'w, 's, Entity, Changed<Md3ActionPaletteTransition>>,
    changed_paint_target: Query<'w, 's, Entity, Changed<Md3RipplePaintTarget>>,
    changed_painted_surface: Query<'w, 's, Entity, Changed<Md3ActionPaintedSurface>>,
    changed_splash_factory: Query<'w, 's, Entity, Changed<Md3SplashFactory>>,
    changed_splash_alpha: Query<'w, 's, Entity, Changed<Md3RippleSplashAlpha>>,
    changed_sparkle_seed: Query<'w, 's, Entity, Changed<Md3RippleSparkleSeed>>,
    changed_backdrop_rect: Query<'w, 's, Entity, Changed<Md3RippleBackdropRect>>,
    changed_pressed: Query<'w, 's, Entity, Changed<Pressed>>,
    changed_disabled: Query<'w, 's, Entity, Changed<Md3Disabled>>,
    changed_border: Query<'w, 's, Entity, Changed<BorderColor>>,
    changed_computed: Query<'w, 's, Entity, Changed<ComputedNode>>,
    changed_global_transform: Query<'w, 's, Entity, Changed<UiGlobalTransform>>,
    changed_material_node:
        Query<'w, 's, Entity, Changed<bevy::ui_render::prelude::MaterialNode<Md3RippleMaterial>>>,
    changed_background: Query<'w, 's, Entity, Changed<BackgroundColor>>,
    changed_elevation_level: Query<'w, 's, Entity, Changed<ThemeElevation>>,
    changed_picking: Query<'w, 's, Entity, Changed<PickingInteraction>>,
    changed_shadow_color: Query<'w, 's, Entity, Changed<ThemeShadowColor>>,
    changed_opacity: Query<'w, 's, Entity, Changed<UiOpacity>>,
    changed_context: Query<'w, 's, Entity, Changed<ThemeContext>>,
    changed_scope: Query<'w, 's, Entity, Changed<ThemeScope>>,
    changed_parent: Query<'w, 's, Entity, Changed<ChildOf>>,
    removed_interaction: RemovedComponents<'w, 's, Md3InteractionState>,
    removed_fade: RemovedComponents<'w, 's, Md3StateLayerFade>,
    removed_stacked: RemovedComponents<'w, 's, Md3StackedHighlights>,
    removed_gesture: RemovedComponents<'w, 's, Md3TouchGestureState>,
    removed_base_elevation: RemovedComponents<'w, 's, Md3BaseElevation>,
    removed_elevation_transition:
        RemovedComponents<'w, 's, super::elevation::Md3ElevationTransition>,
    removed_palette: RemovedComponents<'w, 's, Md3ActionPaletteTransition>,
    removed_paint_target: RemovedComponents<'w, 's, Md3RipplePaintTarget>,
    removed_painted_surface: RemovedComponents<'w, 's, Md3ActionPaintedSurface>,
    removed_splash_factory: RemovedComponents<'w, 's, Md3SplashFactory>,
    removed_splash_alpha: RemovedComponents<'w, 's, Md3RippleSplashAlpha>,
    removed_sparkle_seed: RemovedComponents<'w, 's, Md3RippleSparkleSeed>,
    removed_backdrop_rect: RemovedComponents<'w, 's, Md3RippleBackdropRect>,
    removed_pressed: RemovedComponents<'w, 's, Pressed>,
    removed_disabled: RemovedComponents<'w, 's, Md3Disabled>,
    removed_border: RemovedComponents<'w, 's, BorderColor>,
    removed_computed: RemovedComponents<'w, 's, ComputedNode>,
    removed_global_transform: RemovedComponents<'w, 's, UiGlobalTransform>,
    removed_material_node:
        RemovedComponents<'w, 's, bevy::ui_render::prelude::MaterialNode<Md3RippleMaterial>>,
    removed_background: RemovedComponents<'w, 's, BackgroundColor>,
    removed_elevation_level: RemovedComponents<'w, 's, ThemeElevation>,
    removed_picking: RemovedComponents<'w, 's, PickingInteraction>,
    removed_shadow_color: RemovedComponents<'w, 's, ThemeShadowColor>,
    removed_opacity: RemovedComponents<'w, 's, UiOpacity>,
    removed_context: RemovedComponents<'w, 's, ThemeContext>,
    removed_scope: RemovedComponents<'w, 's, ThemeScope>,
    removed_parent: RemovedComponents<'w, 's, ChildOf>,
}

/// Wakes sleeping ripples whose inputs changed.
///
/// Runs immediately before `update_md3_ripple_materials_system`
/// (see the module docs for the input inventory); on idle frames
/// every `Changed` scan is empty, no ripple is visited beyond
/// the sleeping query's archetypes, and nothing is written.
#[allow(
    clippy::too_many_lines,
    reason = "one collect step per wake input type, grouped so each input's destination set stays auditable"
)]
pub fn wake_md3_ripples_system(
    theme: Option<Res<Md3Theme>>,
    thresholds: Option<Res<Md3TouchThresholds>>,
    materials: Option<Res<Assets<Md3RippleMaterial>>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    transitional_scheme: Option<Res<Md3TransitionalScheme>>,
    mut self_writes: Option<ResMut<Md3RippleMaterialSelfWrites>>,
    mut locals: Local<RippleWakeLocals>,
    mut commands: Commands,
    mut queries: RippleWakeQueries<'_, '_>,
) {
    // Heartbeat for the update system's sleep gate (see
    // `Md3RippleMaterialSelfWrites::wake_runs`).
    if let Some(writes) = self_writes.as_deref_mut() {
        writes.wake_runs += 1;
    }
    // Global inputs: insertion, removal, change, or a running
    // transition blend wakes every sleeping ripple this frame.
    let mut wake_all = false;
    let has_thresholds = thresholds.is_some();
    wake_all |= has_thresholds != locals.had_thresholds
        || thresholds
            .as_ref()
            .is_some_and(bevy::ecs::change_detection::DetectChanges::is_changed);
    locals.had_thresholds = has_thresholds;
    let has_theme = theme.is_some();
    wake_all |= has_theme != locals.had_theme
        || theme
            .as_ref()
            .is_some_and(bevy::ecs::change_detection::DetectChanges::is_changed);
    locals.had_theme = has_theme;
    let materials_appeared = materials.is_some() && !locals.had_materials;
    locals.had_materials = materials.is_some();
    wake_all |= materials_appeared;
    let transitional = scoped_theme.transitional.as_ref();
    // A running transition republishes through `ResMut` every
    // frame, so its change tick suffices; a merely published
    // (static) transitional theme must let ripples sleep again.
    wake_all |= transitional.is_some() != locals.had_transitional_theme
        || transitional.is_some_and(bevy::ecs::change_detection::DetectChanges::is_changed);
    locals.had_transitional_theme = transitional.is_some();
    let scheme = transitional_scheme.as_ref();
    wake_all |= scheme.is_some() != locals.had_transitional_scheme
        || scheme.is_some_and(bevy::ecs::change_detection::DetectChanges::is_changed);
    locals.had_transitional_scheme = scheme.is_some();
    let pointer_focus = scoped_theme.pointer_focus.as_ref();
    wake_all |= pointer_focus.is_some() != locals.had_pointer_focus
        || pointer_focus.is_some_and(bevy::ecs::change_detection::DetectChanges::is_changed);
    locals.had_pointer_focus = pointer_focus.is_some();

    // Per-entity inputs: entities whose own/painted components
    // changed (`dirty`) and ancestor-scope inputs (`ancestors`,
    // matched by walking) since the previous wake run. Removed
    // components count the same as changed ones.
    let mut dirty: HashSet<Entity> = HashSet::default();
    let mut ancestors: HashSet<Entity> = HashSet::default();
    macro_rules! collect {
        ($query:expr, $set:expr) => {
            $set.extend($query.iter())
        };
    }
    collect!(queries.changed_ripple_state, dirty);
    collect!(queries.changed_interaction, dirty);
    collect!(queries.changed_fade, dirty);
    collect!(queries.changed_stacked, dirty);
    collect!(queries.changed_gesture, dirty);
    collect!(queries.changed_base_elevation, dirty);
    collect!(queries.changed_elevation_transition, dirty);
    collect!(queries.changed_palette, dirty);
    collect!(queries.changed_paint_target, dirty);
    collect!(queries.changed_painted_surface, dirty);
    collect!(queries.changed_splash_factory, dirty);
    collect!(queries.changed_splash_alpha, dirty);
    collect!(queries.changed_sparkle_seed, dirty);
    collect!(queries.changed_backdrop_rect, dirty);
    collect!(queries.changed_pressed, dirty);
    collect!(queries.changed_disabled, dirty);
    collect!(queries.changed_border, dirty);
    collect!(queries.changed_computed, dirty);
    collect!(queries.changed_global_transform, dirty);
    collect!(queries.changed_material_node, dirty);
    collect!(queries.changed_background, dirty);
    collect!(queries.changed_background, ancestors);
    collect!(queries.changed_elevation_level, dirty);
    collect!(queries.changed_picking, dirty);
    collect!(queries.changed_shadow_color, dirty);
    collect!(queries.changed_opacity, ancestors);
    collect!(queries.changed_context, ancestors);
    collect!(queries.changed_scope, ancestors);
    collect!(queries.changed_parent, ancestors);
    macro_rules! collect_removed {
        ($removed:expr, $set:expr) => {
            $set.extend($removed.read())
        };
    }
    collect_removed!(queries.removed_interaction, dirty);
    collect_removed!(queries.removed_fade, dirty);
    collect_removed!(queries.removed_stacked, dirty);
    collect_removed!(queries.removed_gesture, dirty);
    collect_removed!(queries.removed_base_elevation, dirty);
    collect_removed!(queries.removed_elevation_transition, dirty);
    collect_removed!(queries.removed_palette, dirty);
    collect_removed!(queries.removed_paint_target, dirty);
    collect_removed!(queries.removed_painted_surface, dirty);
    collect_removed!(queries.removed_splash_factory, dirty);
    collect_removed!(queries.removed_splash_alpha, dirty);
    collect_removed!(queries.removed_sparkle_seed, dirty);
    collect_removed!(queries.removed_backdrop_rect, dirty);
    collect_removed!(queries.removed_pressed, dirty);
    collect_removed!(queries.removed_disabled, dirty);
    collect_removed!(queries.removed_border, dirty);
    collect_removed!(queries.removed_computed, dirty);
    collect_removed!(queries.removed_global_transform, dirty);
    collect_removed!(queries.removed_material_node, dirty);
    collect_removed!(queries.removed_background, dirty);
    collect_removed!(queries.removed_background, ancestors);
    collect_removed!(queries.removed_elevation_level, dirty);
    collect_removed!(queries.removed_picking, dirty);
    collect_removed!(queries.removed_shadow_color, dirty);
    collect_removed!(queries.removed_opacity, ancestors);
    collect_removed!(queries.removed_context, ancestors);
    collect_removed!(queries.removed_scope, ancestors);
    collect_removed!(queries.removed_parent, ancestors);

    // External material edits: `Modified` events the update
    // system did not cause itself (counted in self_writes).
    // Without an `AssetPlugin` no events are flushed into
    // `Messages`; the reader is then `None` and the fallback
    // below compares each sleeping ripple's asset against the
    // last painted snapshot whenever the storage tick moved.
    let mut edited_materials: HashSet<AssetId<Md3RippleMaterial>> = HashSet::default();
    let messages_active = queries.asset_events.is_some();
    if let Some(reader) = queries.asset_events.as_mut() {
        for event in reader.read() {
            let AssetEvent::Modified { id } = event else {
                continue;
            };
            if let Some(writes) = self_writes.as_deref_mut()
                && let Some(count) = writes.writes.get_mut(id)
                && *count > 0
            {
                *count -= 1;
                continue;
            }
            edited_materials.insert(*id);
        }
    }
    let assets_changed = !messages_active
        && materials
            .as_ref()
            .is_some_and(bevy::ecs::change_detection::DetectChanges::is_changed);
    if assets_changed && self_writes.is_none() {
        wake_all = true;
    }

    if !wake_all
        && dirty.is_empty()
        && ancestors.is_empty()
        && edited_materials.is_empty()
        && !assets_changed
    {
        return;
    }

    for (entity, _, paint_target, painted_surface) in &queries.sleeping {
        let paint_entity = paint_target.map_or(entity, |target| target.0);
        let edited = assets_changed
            && queries.material_nodes.get(paint_entity).is_ok_and(|node| {
                let id = node.id();
                match (
                    self_writes
                        .as_deref()
                        .and_then(|writes| writes.expected.get(&id)),
                    materials.as_deref().and_then(|assets| assets.get(id)),
                ) {
                    (Some(expected), Some(actual)) => {
                        super::idle::material_bits(actual) != *expected
                    }
                    (Some(_), None) => false,
                    _ => true,
                }
            });
        let wake = wake_all
            || edited
            || dirty.contains(&entity)
            || dirty.contains(&paint_entity)
            || painted_surface.is_some_and(|surface| dirty.contains(&surface.painted))
            || (!edited_materials.is_empty()
                && queries
                    .material_nodes
                    .get(paint_entity)
                    .is_ok_and(|node| edited_materials.contains(&node.id())))
            || (!dirty.is_empty()
                && queries
                    .paint_parts
                    .get(paint_entity)
                    .ok()
                    .and_then(|parts| parts.2.copied())
                    .is_some_and(|marker| dirty.contains(&marker.source)))
            || (!ancestors.is_empty()
                && (self_and_ancestors(entity, &scoped_theme.parents)
                    .take(MAX_THEME_CONTEXT_DEPTH)
                    .any(|node| ancestors.contains(&node))
                    || self_and_ancestors(paint_entity, &scoped_theme.parents)
                        .take(MAX_THEME_CONTEXT_DEPTH)
                        .any(|node| ancestors.contains(&node))));
        if wake {
            commands.entity(entity).remove::<Md3RippleAsleep>();
        }
    }
}
