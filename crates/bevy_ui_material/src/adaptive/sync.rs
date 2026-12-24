//! Runtime wiring for the adaptive scaffolds: per-pane viewport
//! contexts derived from measured pane sizes, plus the spawns, swaps,
//! and selection-preserving updates of the concrete bar/rail subtree.
//!
//! Pane contexts (WP-19-1/ADAPT-01): Flutter classifies adaptive
//! layouts from the pane's own `LayoutBuilder` constraints
//! (`material/about.dart:1383-1391`), not from the window.
//!
//! [`sync_adaptive_pane_contexts_system`] is the ECS-native
//! equivalent: registered in `UiSystems::PostLayout` by
//! `Md3CorePlugin`, it derives a [`Md3ViewportContextComponent`]
//! from each scaffold pane's measured `ComputedNode` content box
//! (every entity carrying a canonical scaffold or an
//! [`AdaptiveNavigationScaffold`]) and publishes it on the pane
//! entity, where `nearest_viewport_context` finds it ahead of the
//! window resource.
//!
//! A `500 dp` pane in a `1600 dp` window therefore resolves compact,
//! and a window resize that leaves the pane size unchanged cannot
//! reclassify it.
//!
//! The measured *size* wins over a manually inserted component
//! context on the same entity, but a manual context's
//! insets/display features are preserved
//! (WP-25-1/ADAPT-23); contexts the sync derives itself are marked
//! [`Md3AutoPaneViewportContext`] so inset consumers skip them and
//! keep the window insets (see that type).
//!
//! Panes without a positive, finite measurement (pre-layout zero
//! placeholder, no `Node`) keep whatever context they already
//! resolve to.
//!
//! The host hangs two components on a navigation scaffold entity —
//! the scaffold itself ([`AdaptiveNavigationScaffold`], destination
//! count + initial selection) and [`AdaptiveNavigationDestinations`]
//! (the destination data the concrete bar/rail builders consume) —
//! plus optionally an ancestral [`Md3ViewportContextComponent`] for
//! pane-scoped sizing.
//!
//! [`sync_adaptive_navigation_system`] then resolves the pattern from
//! the scaffold entity's own measured size when it has one (which
//! also covers hosts that register this system without the pane
//! sync), else the nearest component context (resource fallback),
//! applies the ±24 dp hysteresis, and:
//!
//! * spawns the bar/rail child on first sight (initial selection from
//!   the scaffold),
//! * swaps collapsed ↔ expanded rails in place by flipping the rail's
//!   expanded flag, so the existing 200 ms surface transition animates,
//! * hard-swaps bar ↔ rail otherwise (despawn + spawn, no crossfade),
//!   carrying the live selection from the old child's
//!   `Md3NavigationState` into the new surface and restoring keyboard
//!   focus to the same destination index on the new surface when the
//!   focused entity lived inside the swapped-out child (ADAPT-10).
//!
//! The spawned root carries [`AdaptiveNavigationChild`] with the active
//! pattern, and the scaffold entity carries
//! [`AdaptiveNavigationPatternState`] (previous pattern + child entity)
//! so hosts and tests can observe the swap without tree walks.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{Or, With};
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::Vec2;
use bevy::ui::ComputedNode;

use super::{
    AdaptiveNavigationScaffold, FeedScaffold, ListDetailScaffold, Md3NavigationPattern,
    SupportingPaneScaffold,
};
use crate::components::navigation::destinations::{
    Md3NavigationBar, Md3NavigationDestination, Md3NavigationItem, Md3NavigationRail,
    Md3NavigationState,
};
use crate::foundations::breakpoints::{
    Md3AutoPaneViewportContext, Md3ViewportContext, Md3ViewportContextComponent,
    nearest_viewport_context,
};
use crate::foundations::theme::Md3Theme;

/// Destination data a wired [`AdaptiveNavigationScaffold`] spawns from.
///
/// Attach alongside the scaffold on the host entity;
/// [`sync_adaptive_navigation_system`] clones it into the concrete
/// bar/rail builders whenever a surface is (re)spawned.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct AdaptiveNavigationDestinations(pub Vec<Md3NavigationDestination>);

impl AdaptiveNavigationDestinations {
    /// Creates the component from destination data.
    #[must_use]
    pub const fn new(destinations: Vec<Md3NavigationDestination>) -> Self {
        Self(destinations)
    }

    /// Returns the destination data.
    #[must_use]
    pub fn destinations(&self) -> &[Md3NavigationDestination] {
        &self.0
    }
}

/// Pattern/child bookkeeping the sync system maintains on the scaffold
/// entity. Hosts normally never insert this; it appears after the
/// first sync run.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AdaptiveNavigationPatternState {
    pattern: Option<Md3NavigationPattern>,
    child: Option<Entity>,
    /// Deferred destination-index focus restore (ADAPT-10): the
    /// destination index the focused entity had on the swapped-out
    /// surface plus that entity itself. Set by a bar↔rail swap,
    /// completed by the next sync pass once the spawned surface has
    /// flushed, then cleared.
    pending_focus: Option<(usize, Entity)>,
}

impl AdaptiveNavigationPatternState {
    /// Creates a fresh state with no pattern or child yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pattern: None,
            child: None,
            pending_focus: None,
        }
    }

    /// Returns the pattern the child was spawned/resolved for.
    #[must_use]
    pub const fn pattern(self) -> Option<Md3NavigationPattern> {
        self.pattern
    }

    /// Returns the spawned bar/rail root entity, if any.
    #[must_use]
    pub const fn child(self) -> Option<Entity> {
        self.child
    }

    /// Returns the destination index a pending focus restore (see
    /// the field docs) will target, if any.
    #[must_use]
    pub const fn pending_focus_index(self) -> Option<usize> {
        match self.pending_focus {
            Some((index, _focused)) => Some(index),
            None => None,
        }
    }
}

/// Marker on the spawned bar/rail root recording its active pattern.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdaptiveNavigationChild(pub Md3NavigationPattern);

/// One planned sync action for a scaffold entity.
struct PlannedSwap {
    entity: Entity,
    pattern: Md3NavigationPattern,
    previous: Option<Md3NavigationPattern>,
    child: Option<Entity>,
    selected_index: usize,
    pending_focus: Option<(usize, Entity)>,
    destinations: Vec<Md3NavigationDestination>,
}

/// Logical-pixel content-box size of a measured pane, if the
/// measurement is usable as a pane size.
///
/// Mirrors the foundation `LayoutBuilder` rule
/// (`layout/layout_builder.rs`, `apply_own_node`): a zero or
/// non-finite component is the pre-layout placeholder Bevy inserts
/// with every `Node` spawn (or a hidden subtree), not a measurement,
/// so either axis failing the check makes the whole measurement
/// unusable and the pane keeps its previous context.
///
/// Physical pixels convert through the node's inverse scale factor,
/// exactly like the backend measured-size sync.
fn logical_pane_size(computed: &ComputedNode) -> Option<Vec2> {
    let content = computed.content_box();
    let inverse = computed.inverse_scale_factor();
    let width = content.width() * inverse;
    let height = content.height() * inverse;
    (width.is_finite() && width > 0.0 && height.is_finite() && height > 0.0)
        .then_some(Vec2::new(width, height))
}

/// Derives the per-pane context for a measured `size`
/// (WP-19-1/ADAPT-01).
///
/// The pane dimensions use the base context's device pixel ratio,
/// with zero insets. The measured box is already deflated by
/// ancestor padding, so the window's safe-area/view insets must not
/// be subtracted a second time from the pane width (re-audit
/// ADAPT-03).
///
/// Display features are likewise not inherited (WP-24-10/ADAPT-03):
/// their bounds are window-absolute, while the measured pane box
/// already *is* the usable sub-rect (a `DisplayFeatureSubScreen`
/// wrapper narrows the pane to one sub-screen before layout), so
/// carrying them would re-apply the hinge inside pane coordinates.
///
/// Without a base the ratio defaults to `1.0`.
fn derived_pane_context(size: Vec2, base: Option<&Md3ViewportContext>) -> Md3ViewportContext {
    let ratio = base.map_or(1.0, Md3ViewportContext::effective_device_pixel_ratio);
    Md3ViewportContext::new(size.x, size.y).with_device_pixel_ratio(ratio)
}

/// The pane-local context for `entity` (WP-19-1/ADAPT-01): its own
/// measured size derived via [`derived_pane_context`] when it has a
/// usable measurement, else the `base` context (nearest component
/// ancestor, else window resource) unchanged.
pub(super) fn measured_pane_context(
    entity: Entity,
    computed: &Query<&ComputedNode>,
    base: Option<Md3ViewportContext>,
) -> Option<Md3ViewportContext> {
    computed
        .get(entity)
        .ok()
        .and_then(logical_pane_size)
        .map(|size| derived_pane_context(size, base.as_ref()))
        .or(base)
}

/// Depth cap for the focus-restore ancestor walks (ADAPT-10):
/// navigation subtrees are a handful of levels deep; the cap only
/// bounds corrupted hierarchies.
const MAX_FOCUS_WALK: usize = 64;

/// Whether `entity` is `ancestor` itself or lives underneath it.
pub(super) fn is_at_or_under(entity: Entity, ancestor: Entity, parents: &Query<&ChildOf>) -> bool {
    let mut current = entity;
    for _ in 0..=MAX_FOCUS_WALK {
        if current == ancestor {
            return true;
        }
        match parents.get(current) {
            Ok(parent) => current = parent.parent(),
            Err(_) => return false,
        }
    }
    false
}

/// Destination index of the nearest [`Md3NavigationItem`] at or
/// above `entity`, if any (the focusable destination item owns
/// focus today; icon/label descendants resolve through it too).
fn destination_index_at_or_above(
    entity: Entity,
    parents: &Query<&ChildOf>,
    items: &Query<(Entity, &Md3NavigationItem)>,
) -> Option<usize> {
    let mut current = entity;
    for _ in 0..=MAX_FOCUS_WALK {
        if let Ok((_entity, item)) = items.get(current) {
            return Some(item.index);
        }
        match parents.get(current) {
            Ok(parent) => current = parent.parent(),
            Err(_) => return None,
        }
    }
    None
}

/// The destination index `focused` had inside the surface rooted at
/// `old_child` (ADAPT-10): its own destination item index when it
/// sits on (or under) one, else the live selection when focus was
/// inside the surface but not on a destination, else `None` (focus
/// lives elsewhere and a swap must not move it).
fn focused_destination_index(
    focused: Entity,
    old_child: Entity,
    selected_index: usize,
    parents: &Query<&ChildOf>,
    items: &Query<(Entity, &Md3NavigationItem)>,
) -> Option<usize> {
    if !is_at_or_under(focused, old_child, parents) {
        return None;
    }
    Some(destination_index_at_or_above(focused, parents, items).unwrap_or(selected_index))
}

/// Captures the pending focus restore for a swap (ADAPT-10): the
/// destination index the currently focused entity had inside the
/// surface rooted at `plan.child`, before that surface despawns. A
/// still-pending restore from a rapid double swap carries over when
/// focus itself no longer resolves inside the old surface.
fn capture_restore_focus(
    plan: &PlannedSwap,
    input_focus: Option<&ResMut<InputFocus>>,
    parents: &Query<&ChildOf>,
    items: &Query<(Entity, &Md3NavigationItem)>,
) -> Option<(usize, Entity)> {
    plan.child.and_then(|old_child| {
        let focused = input_focus.and_then(|focus| focus.get());
        focused
            .and_then(|focused_entity| {
                focused_destination_index(
                    focused_entity,
                    old_child,
                    plan.selected_index,
                    parents,
                    items,
                )
                .map(|index| (index, focused_entity))
            })
            .or(plan.pending_focus)
    })
}

/// Finds the rendered destination entity for `index` inside the
/// surface rooted at `child`, if the surface has flushed already.
fn find_destination_entity(
    child: Entity,
    index: usize,
    parents: &Query<&ChildOf>,
    items: &Query<(Entity, &Md3NavigationItem)>,
) -> Option<Entity> {
    items.iter().find_map(|(entity, item)| {
        (item.index == index && is_at_or_under(entity, child, parents)).then_some(entity)
    })
}

/// Clears the pending focus restore recorded on `plan`'s scaffold.
fn clear_pending_focus(plan: &PlannedSwap, commands: &mut Commands) {
    commands
        .entity(plan.entity)
        .insert(AdaptiveNavigationPatternState {
            pattern: Some(plan.pattern),
            child: plan.child,
            pending_focus: None,
        });
}

/// Completes a deferred ADAPT-10 focus restore on an unchanged
/// pattern: the swap pass spawned the new surface through the
/// deferred command queue, so the destination entities only become
/// queryable on a later pass. Restores focus to the same destination
/// index on the new surface, but only when focus was actually lost
/// across the swap (nowhere, or still pointing at the despawned
/// entity) — a focus the host deliberately moved meanwhile is never
/// stolen.
///
/// Gives up (and clears) when there is no [`InputFocus`] resource,
/// when the destination list is empty, when focus moved elsewhere on
/// purpose, or when the target destination is missing after the new
/// surface has flushed. A shrunk list clamps to the last destination.
fn complete_pending_focus(
    plan: &PlannedSwap,
    input_focus: &mut Option<ResMut<InputFocus>>,
    parents: &Query<&ChildOf>,
    items: &Query<(Entity, &Md3NavigationItem)>,
    commands: &mut Commands,
) {
    let Some((index, previous_focused)) = plan.pending_focus else {
        return;
    };
    let Some(child) = plan.child else {
        return;
    };
    let Some(focus) = input_focus.as_deref_mut() else {
        clear_pending_focus(plan, commands);
        return;
    };
    let focus_lost = focus
        .get()
        .is_none_or(|current| current == previous_focused);
    if !focus_lost {
        clear_pending_focus(plan, commands);
        return;
    }
    let count = plan.destinations.len();
    if count == 0 {
        clear_pending_focus(plan, commands);
        return;
    }
    let target_index = index.min(count - 1);
    if let Some(target) = find_destination_entity(child, target_index, parents, items) {
        focus.set(target, FocusCause::Navigated);
        clear_pending_focus(plan, commands);
    } else if items
        .iter()
        .any(|(entity, _item)| is_at_or_under(entity, child, parents))
    {
        // The surface has flushed but the index is gone (the
        // destination list shrank): give up instead of retrying
        // forever. No flushed destination at all keeps the pending
        // restore for the next pass.
        clear_pending_focus(plan, commands);
    }
}

/// Spawns the concrete bar/rail surface for `plan` under the
/// scaffold entity, returning the spawned root entity.
fn spawn_navigation_surface(
    plan: &PlannedSwap,
    theme: &Md3Theme,
    commands: &mut Commands,
) -> Option<Entity> {
    let mut spawned: Option<Entity> = None;
    let destinations = plan.destinations.clone();
    let selected_index = plan.selected_index;
    commands.entity(plan.entity).with_children(|parent| {
        let entity = match plan.pattern {
            Md3NavigationPattern::Bar => Md3NavigationBar::new(destinations)
                .selected_index(selected_index)
                .spawn(parent, theme),
            Md3NavigationPattern::CollapsedRail => Md3NavigationRail::new(destinations)
                .selected_index(selected_index)
                .expanded(false)
                .spawn(parent, theme),
            Md3NavigationPattern::ExpandedRail => Md3NavigationRail::new(destinations)
                .selected_index(selected_index)
                .expanded(true)
                .spawn(parent, theme),
        };
        spawned = Some(entity);
    });
    spawned
}

/// Publishes a per-pane [`Md3ViewportContextComponent`] derived
/// from each scaffold pane's measured size (WP-19-1/ADAPT-01).
///
/// Registered by `Md3CorePlugin` in `UiSystems::PostLayout`, after
/// Bevy's layout pass produced the `ComputedNode` measurements this
/// system reads — the same post-layout slot the foundation
/// `LayoutBuilder` uses.
///
/// Every entity carrying a canonical scaffold
/// ([`ListDetailScaffold`], [`SupportingPaneScaffold`],
/// [`FeedScaffold`]) or an [`AdaptiveNavigationScaffold`] is a
/// pane: its content-box size becomes its context component (see
/// `derived_pane_context`), shadowing the window resource for
/// `nearest_viewport_context` walks from the pane subtree.
///
/// Writes are equality-guarded, so an unchanged pane size produces
/// no change churn, and a window-only resize never rewrites the
/// pane context.
///
/// Panes with no usable measurement (see `logical_pane_size`) are
/// skipped and keep their manual or inherited context.
///
/// Inset transparency (WP-25-1/ADAPT-23): a context derived here
/// carries zero insets for classification only, so it is published
/// together with an [`Md3AutoPaneViewportContext`] marker — inset
/// consumers (the safe-area fold) skip marked contexts and resolve
/// the window insets instead, exactly like Flutter's
/// `LayoutBuilder` leaves `MediaQuery.padding` untouched for the
/// pane subtree.
///
/// A manually inserted component context on the pane (spawn-time or
/// replacing the marked value later) is never overwritten wholesale:
/// only its size follows the measurement, its insets/features
/// survive, and a stale marker is removed.
pub fn sync_adaptive_pane_contexts_system(
    viewport: Option<Res<Md3ViewportContext>>,
    contexts: Query<&Md3ViewportContextComponent>,
    auto_contexts: Query<&Md3AutoPaneViewportContext>,
    parents: Query<&ChildOf>,
    computed: Query<&ComputedNode>,
    panes: Query<
        Entity,
        Or<(
            With<ListDetailScaffold>,
            With<SupportingPaneScaffold>,
            With<FeedScaffold>,
            With<AdaptiveNavigationScaffold>,
        )>,
    >,
    mut commands: Commands,
) {
    for entity in &panes {
        let Some(size) = computed.get(entity).ok().and_then(logical_pane_size) else {
            continue;
        };
        let existing = contexts.get(entity).ok().map(|context| context.0.clone());
        let marker = auto_contexts.get(entity).ok().cloned();
        // A component is manual when it has no marker, or when it
        // no longer equals the snapshot the marker last published
        // (the host replaced the auto value since). Manual contexts
        // keep their insets/features; only the size is measured.
        let manual = match (&existing, &marker) {
            (Some(current), Some(mark)) if *current == *mark.derived() => None,
            (Some(current), _) => Some(current.clone()),
            (None, _) => None,
        };
        if let Some(manual) = manual {
            let mut candidate = manual.clone();
            candidate.update_from_size(size.x, size.y);
            let mut commands_entity = commands.entity(entity);
            if candidate != manual {
                commands_entity.insert(Md3ViewportContextComponent(candidate));
            }
            if marker.is_some() {
                commands_entity.remove::<Md3AutoPaneViewportContext>();
            }
            continue;
        }
        let base = nearest_viewport_context(entity, &contexts, &parents)
            .or_else(|| viewport.as_deref().cloned());
        let derived = derived_pane_context(size, base.as_ref());
        if existing.as_ref() == Some(&derived) && marker.is_some() {
            continue;
        }
        commands.entity(entity).insert((
            Md3ViewportContextComponent(derived.clone()),
            Md3AutoPaneViewportContext::new(derived),
        ));
    }
}

/// Keeps wired adaptive scaffolds spawned for the current viewport.
///
/// Runs in `Md3CorePlugin` in `UiSystems::PostLayout` directly after
/// [`sync_adaptive_pane_contexts_system`] (ADAPT-10), so a pane
/// resize swaps the surface in the same pass that publishes the new
/// pane context instead of one frame later. Standalone registration
/// in any schedule keeps working (the pane context then just comes
/// from the measured size read directly, as before).
///
/// The pattern resolves from, in order:
///
/// * the scaffold entity's own measured pane size, when it carries
///   a usable `ComputedNode` measurement,
/// * else the nearest component context ancestor,
/// * else the viewport resource.
///
/// This is the same derivation (WP-19-1/ADAPT-01) that
/// [`sync_adaptive_pane_contexts_system`] publishes as a component,
/// read directly here so hosts registering this system standalone
/// get pane-local classification too.
///
/// Scaffolds without a [`Md3Theme`] resource, or with neither a
/// measurement nor a component context ancestor nor the viewport
/// resource, are skipped silently (headless hosts may drive the
/// pattern manually instead).
///
/// Destination counts outside the M3 ranges (bar `3..=5`, rail
/// `3..=7`) still spawn — clamped by the builders — with a warning.
pub fn sync_adaptive_navigation_system(
    theme: Option<Res<Md3Theme>>,
    viewport: Option<Res<Md3ViewportContext>>,
    contexts: Query<&Md3ViewportContextComponent>,
    parents: Query<&ChildOf>,
    computed: Query<&ComputedNode>,
    states: Query<&Md3NavigationState>,
    items: Query<(Entity, &Md3NavigationItem)>,
    mut input_focus: Option<ResMut<InputFocus>>,
    scaffolds: Query<(
        Entity,
        &AdaptiveNavigationScaffold,
        &AdaptiveNavigationDestinations,
        Option<&AdaptiveNavigationPatternState>,
    )>,
    mut commands: Commands,
) {
    let Some(theme) = theme.as_deref() else {
        return;
    };

    // First pass (read-only): plan per scaffold. Selection is read from
    // the live child state when one exists so runtime changes survive
    // swaps; the scaffold's configured index is only the initial value.
    let mut plans: Vec<PlannedSwap> = Vec::new();
    for (entity, scaffold, destinations, state) in &scaffolds {
        let base_context = nearest_viewport_context(entity, &contexts, &parents)
            .or_else(|| viewport.as_deref().cloned());
        // WP-19-1/ADAPT-01: the scaffold entity's own measured pane
        // size outranks ancestor/resource contexts (see
        // `measured_pane_context`).
        let context = measured_pane_context(entity, &computed, base_context);
        let Some(context) = context else {
            continue;
        };
        let (previous, child, pending_focus) = state.map_or((None, None, None), |state| {
            (state.pattern, state.child, state.pending_focus)
        });
        let pattern = AdaptiveNavigationScaffold::pattern_for_with_hysteresis(previous, &context);
        let layout = scaffold.resolve(&context);
        let live_selected = child
            .and_then(|child| states.get(child).ok())
            .map(|state| state.selected_index);
        let selected_index = live_selected.unwrap_or(layout.selected_index);
        plans.push(PlannedSwap {
            entity,
            pattern,
            previous,
            child,
            selected_index,
            pending_focus,
            destinations: destinations.0.clone(),
        });
    }

    // Second pass: apply. Command buffers keep this borrow-free.
    for plan in plans {
        let count = plan.destinations.len();
        let supported = match plan.pattern {
            Md3NavigationPattern::Bar => Md3NavigationBar::supports_count(count),
            Md3NavigationPattern::CollapsedRail | Md3NavigationPattern::ExpandedRail => {
                Md3NavigationRail::supports_count(count)
            }
        };
        if !supported {
            bevy::log::warn!(
                "AdaptiveNavigationScaffold: {count} destinations outside the supported range for {:?}",
                plan.pattern
            );
        }

        let rail_to_rail = plan.previous.is_some_and(|previous| {
            previous.is_rail() && plan.pattern.is_rail() && previous != plan.pattern
        });
        if rail_to_rail
            && let Some(child) = plan.child
            && let Ok(state) = states.get(child).cloned().map(|mut state| {
                state.rail_expanded = plan.pattern.is_expanded_rail();
                state
            })
        {
            // In-place expansion flip: the rail's existing surface
            // transition (200 ms, reduced-motion snap) animates width
            // and labels; selection is untouched by construction.
            commands
                .entity(child)
                .insert((state, AdaptiveNavigationChild(plan.pattern)));
            commands
                .entity(plan.entity)
                .insert(AdaptiveNavigationPatternState {
                    pattern: Some(plan.pattern),
                    child: Some(child),
                    pending_focus: plan.pending_focus,
                });
            continue;
        }

        if plan.previous == Some(plan.pattern) && plan.child.is_some() {
            // ADAPT-10: complete a focus restore deferred from an
            // earlier swap (its surface has flushed by now), then stay.
            complete_pending_focus(&plan, &mut input_focus, &parents, &items, &mut commands);
            continue;
        }

        // ADAPT-10 focus capture, before the old surface despawns.
        let restore_focus = capture_restore_focus(&plan, input_focus.as_ref(), &parents, &items);

        if let Some(old_child) = plan.child {
            commands.entity(old_child).despawn();
        }
        let pattern = plan.pattern;
        let spawned = spawn_navigation_surface(&plan, theme, &mut commands);
        if let Some(child) = spawned {
            commands
                .entity(child)
                .insert(AdaptiveNavigationChild(pattern));
        }
        commands
            .entity(plan.entity)
            .insert(AdaptiveNavigationPatternState {
                pattern: Some(pattern),
                child: spawned,
                pending_focus: restore_focus,
            });
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AdaptiveNavigationChild, AdaptiveNavigationDestinations, AdaptiveNavigationPatternState,
        AdaptiveNavigationScaffold, sync_adaptive_navigation_system,
        sync_adaptive_pane_contexts_system,
    };
    use crate::adaptive::{
        FeedScaffold, ListDetailScaffold, Md3PaneLayout, SupportingPaneScaffold,
    };
    use crate::components::navigation::destinations::{
        Md3NavigationDestination, Md3NavigationItem, Md3NavigationState,
    };
    use crate::core::assets::Md3IconId;
    use crate::foundations::breakpoints::{
        Breakpoint, Md3AutoPaneViewportContext, Md3ViewportContext, Md3ViewportContextComponent,
        SafeAreaInsets,
    };
    use crate::foundations::theme::Md3Theme;
    use bevy::app::{App, Update};
    use bevy::ecs::entity::Entity;
    use bevy::ecs::schedule::IntoScheduleConfigs;
    use bevy::math::Vec2;
    use bevy::ui::ComputedNode;

    /// A measured pane: a `ComputedNode` carrying the laid-out size
    /// (physical == logical at the default inverse scale factor 1).
    fn measured(width: f32, height: f32) -> ComputedNode {
        ComputedNode {
            size: Vec2::new(width, height),
            ..ComputedNode::default()
        }
    }

    fn destinations(count: usize) -> Vec<Md3NavigationDestination> {
        (0..u32::try_from(count).unwrap_or(0))
            .map(|id| Md3NavigationDestination::new(id, format!("Tab {id}"), Md3IconId::Home))
            .collect()
    }

    fn test_app(width_dp: f32, height_dp: f32) -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(Md3Theme::default())
            .insert_resource(Md3ViewportContext::new(width_dp, height_dp))
            .add_systems(Update, sync_adaptive_navigation_system);
        let scaffold = app
            .world_mut()
            .spawn((
                AdaptiveNavigationScaffold::new(3).with_selected_index(1),
                AdaptiveNavigationDestinations::new(destinations(3)),
            ))
            .id();
        (app, scaffold)
    }

    fn child_pattern(app: &App, scaffold: Entity) -> Option<crate::adaptive::Md3NavigationPattern> {
        let state = app
            .world()
            .get::<AdaptiveNavigationPatternState>(scaffold)?;
        let child = state.child()?;
        app.world()
            .get::<AdaptiveNavigationChild>(child)
            .map(|marker| marker.0)
    }

    fn child_selected(app: &App, scaffold: Entity) -> Option<usize> {
        let state = app
            .world()
            .get::<AdaptiveNavigationPatternState>(scaffold)?;
        let child = state.child()?;
        app.world()
            .get::<Md3NavigationState>(child)
            .map(|state| state.selected_index)
    }

    #[test]
    fn scaffold_spawns_bar_then_swaps_to_rail_preserving_selection() {
        let (mut app, scaffold) = test_app(400.0, 800.0);
        app.update();
        assert_eq!(
            child_pattern(&app, scaffold),
            Some(crate::adaptive::Md3NavigationPattern::Bar)
        );
        assert_eq!(child_selected(&app, scaffold), Some(1));

        // Runtime selection moves, then a resize to expanded-rail width
        // swaps the surface and carries the live selection across.
        let child = app
            .world()
            .get::<AdaptiveNavigationPatternState>(scaffold)
            .and_then(|state| state.child())
            .unwrap_or(Entity::PLACEHOLDER);
        app.world_mut()
            .entity_mut(child)
            .insert(Md3NavigationState::new(2));
        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .update_from_size(900.0, 800.0);
        app.update();
        assert_eq!(
            child_pattern(&app, scaffold),
            Some(crate::adaptive::Md3NavigationPattern::ExpandedRail)
        );
        assert_eq!(child_selected(&app, scaffold), Some(2));

        // Collapsed->expanded style flip in place: shrinking to medium
        // keeps the same child entity with the rail un-expanded.
        let rail_child = app
            .world()
            .get::<AdaptiveNavigationPatternState>(scaffold)
            .and_then(|state| state.child());
        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .update_from_size(700.0, 800.0);
        app.update();
        assert_eq!(
            child_pattern(&app, scaffold),
            Some(crate::adaptive::Md3NavigationPattern::CollapsedRail)
        );
        assert_eq!(child_selected(&app, scaffold), Some(2));
        let flipped = app
            .world()
            .get::<AdaptiveNavigationPatternState>(scaffold)
            .and_then(|state| state.child());
        assert_eq!(flipped, rail_child);
    }

    #[test]
    fn pane_contexts_derive_from_the_measured_pane_not_the_window() {
        // WP-19-1/ADAPT-01 acceptance: a 500 dp pane in a 1600 dp
        // window resolves compact (Flutter classifies from the
        // pane's `LayoutBuilder` constraints,
        // `material/about.dart:1383-1391`), and a window resize
        // that leaves the pane size unchanged does not reclassify it.
        let mut app = App::new();
        app.insert_resource(Md3ViewportContext::new(1600.0, 900.0).with_device_pixel_ratio(2.0))
            .add_systems(Update, sync_adaptive_pane_contexts_system);
        let pane = app
            .world_mut()
            .spawn((
                ListDetailScaffold::new(),
                SupportingPaneScaffold::with_supporting_open(true),
                FeedScaffold::new(),
                measured(500.0, 800.0),
            ))
            .id();

        app.update();
        let derived = app
            .world()
            .get::<Md3ViewportContextComponent>(pane)
            .map(|context| context.0.clone());
        assert!(
            derived.is_some(),
            "pane context derived from the measured size"
        );
        let derived = derived.unwrap_or_default();
        assert_eq!(derived.width_dp, 500.0);
        assert_eq!(derived.height_dp, 800.0);
        assert_eq!(derived.device_pixel_ratio, 2.0, "ratio inherited");
        assert_eq!(derived.width_breakpoint(), Breakpoint::Compact);
        assert_eq!(
            ListDetailScaffold::new().resolve(&derived).panes,
            Md3PaneLayout::SINGLE
        );
        assert!(
            SupportingPaneScaffold::with_supporting_open(true)
                .resolve(&derived)
                .supporting_as_sheet
        );
        assert_eq!(FeedScaffold::new().resolve(&derived).columns, 1);

        // Window-only resize: the pane size is unchanged, so its
        // classification must not move.
        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .update_from_size(700.0, 900.0);
        app.update();
        let derived = app
            .world()
            .get::<Md3ViewportContextComponent>(pane)
            .map(|context| context.0.clone());
        assert!(derived.is_some(), "pane context survives the window resize");
        let derived = derived.unwrap_or_default();
        assert_eq!(derived.width_dp, 500.0);
        assert_eq!(derived.width_breakpoint(), Breakpoint::Compact);

        // A real pane resize does reclassify.
        app.world_mut()
            .entity_mut(pane)
            .insert(measured(1600.0, 900.0));
        app.update();
        let derived = app
            .world()
            .get::<Md3ViewportContextComponent>(pane)
            .map(|context| context.0.clone());
        assert!(derived.is_some(), "pane context follows the pane resize");
        let derived = derived.unwrap_or_default();
        assert_eq!(derived.width_dp, 1600.0);
        assert_eq!(
            ListDetailScaffold::new().resolve(&derived).panes,
            Md3PaneLayout::TWO
        );
    }

    #[test]
    fn pane_contexts_skip_unmeasured_panes_and_keep_manual_contexts() {
        // A zero `ComputedNode` is Bevy's pre-layout placeholder,
        // not a measurement (the foundation `LayoutBuilder` rule):
        // manual component contexts survive untouched, and panes
        // without one stay without a derived context.
        let mut app = App::new();
        app.insert_resource(Md3ViewportContext::new(1600.0, 900.0))
            .add_systems(Update, sync_adaptive_pane_contexts_system);
        let manual = Md3ViewportContext::new(700.0, 800.0);
        let with_manual = app
            .world_mut()
            .spawn((
                ListDetailScaffold::new(),
                Md3ViewportContextComponent(manual.clone()),
                ComputedNode::default(),
            ))
            .id();
        let unmeasured = app
            .world_mut()
            .spawn((ListDetailScaffold::new(), ComputedNode::default()))
            .id();

        app.update();

        assert_eq!(
            app.world()
                .get::<Md3ViewportContextComponent>(with_manual)
                .cloned(),
            Some(Md3ViewportContextComponent(manual))
        );
        assert!(
            app.world()
                .get::<Md3ViewportContextComponent>(unmeasured)
                .is_none()
        );
    }

    #[test]
    fn auto_pane_contexts_are_marked_and_manual_pane_insets_survive() {
        // WP-25-1/ADAPT-23: a context the sync derives itself is
        // marked transparent for inset resolution, while a manual
        // pane context keeps its insets — only its size follows the
        // measurement (the manual value used to be overwritten
        // wholesale, insets included).
        let mut app = App::new();
        app.insert_resource(
            Md3ViewportContext::new(1600.0, 900.0)
                .with_safe_area(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0)),
        )
        .add_systems(Update, sync_adaptive_pane_contexts_system);
        let auto_pane = app
            .world_mut()
            .spawn((ListDetailScaffold::new(), measured(500.0, 800.0)))
            .id();
        let manual_pane = app
            .world_mut()
            .spawn((
                ListDetailScaffold::new(),
                Md3ViewportContextComponent(
                    Md3ViewportContext::new(700.0, 800.0)
                        .with_safe_area(SafeAreaInsets::new(0.0, 0.0, 10.0, 0.0)),
                ),
                measured(500.0, 800.0),
            ))
            .id();

        app.update();

        let auto = app
            .world()
            .get::<Md3ViewportContextComponent>(auto_pane)
            .map_or_default(|context| context.0.clone());
        assert_eq!(auto.safe_area.bottom, 0.0, "auto contexts stay inset-free");
        assert!(
            app.world()
                .get::<Md3AutoPaneViewportContext>(auto_pane)
                .is_some(),
            "the auto-derived context is marked transparent for insets"
        );

        let manual = app
            .world()
            .get::<Md3ViewportContextComponent>(manual_pane)
            .map_or_default(|context| context.0.clone());
        assert_eq!(manual.width_dp, 500.0, "the measured size still wins");
        assert_eq!(
            manual.safe_area.bottom, 10.0,
            "the manual pane inset survives the derivation"
        );
        assert_eq!(manual.view_padding_basis().bottom, 10.0);
        assert!(
            app.world()
                .get::<Md3AutoPaneViewportContext>(manual_pane)
                .is_none(),
            "manual contexts are inset hosts, never marked"
        );
    }

    #[test]
    fn manual_replacement_of_an_auto_pane_context_clears_the_marker() {
        // A host inserting a fresh component over a marked auto
        // context takes the pane over: the next sync keeps the
        // manual insets, refreshes only the size, and removes the
        // stale marker so the pane hosts its insets again.
        let mut app = App::new();
        app.insert_resource(Md3ViewportContext::new(1600.0, 900.0))
            .add_systems(Update, sync_adaptive_pane_contexts_system);
        let pane = app
            .world_mut()
            .spawn((ListDetailScaffold::new(), measured(500.0, 800.0)))
            .id();
        app.update();
        assert!(
            app.world()
                .get::<Md3AutoPaneViewportContext>(pane)
                .is_some(),
            "auto-derived on the first sync"
        );

        app.world_mut()
            .entity_mut(pane)
            .insert(Md3ViewportContextComponent(
                Md3ViewportContext::new(700.0, 800.0)
                    .with_safe_area(SafeAreaInsets::new(0.0, 0.0, 12.0, 0.0)),
            ));
        app.update();

        let context = app
            .world()
            .get::<Md3ViewportContextComponent>(pane)
            .map_or_default(|context| context.0.clone());
        assert_eq!(context.width_dp, 500.0, "size follows the measurement");
        assert_eq!(context.safe_area.bottom, 12.0, "manual insets win");
        assert!(
            app.world()
                .get::<Md3AutoPaneViewportContext>(pane)
                .is_none(),
            "the stale auto marker is cleared"
        );
    }

    #[test]
    fn navigation_pattern_follows_the_measured_pane_over_the_window() {
        // WP-19-1/ADAPT-01 for the wired scaffold: the measured
        // 500 dp pane gets the bar inside a 1600 dp window, a
        // window-only resize cannot reclassify it, and only a real
        // pane resize swaps the surface.
        use crate::adaptive::Md3NavigationPattern;

        let mut app = App::new();
        app.insert_resource(Md3Theme::default())
            .insert_resource(Md3ViewportContext::new(1600.0, 900.0))
            .add_systems(
                Update,
                (
                    sync_adaptive_pane_contexts_system,
                    sync_adaptive_navigation_system,
                )
                    .chain(),
            );
        let scaffold = app
            .world_mut()
            .spawn((
                AdaptiveNavigationScaffold::new(3),
                AdaptiveNavigationDestinations::new(destinations(3)),
                measured(500.0, 800.0),
            ))
            .id();

        app.update();
        assert_eq!(
            child_pattern(&app, scaffold),
            Some(Md3NavigationPattern::Bar)
        );

        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .update_from_size(900.0, 800.0);
        app.update();
        assert_eq!(
            child_pattern(&app, scaffold),
            Some(Md3NavigationPattern::Bar),
            "window-only resize must not reclassify the pane"
        );

        app.world_mut()
            .entity_mut(scaffold)
            .insert(measured(900.0, 800.0));
        app.update();
        assert_eq!(
            child_pattern(&app, scaffold),
            Some(Md3NavigationPattern::ExpandedRail)
        );
    }

    /// The rendered destination entity for `index` inside the
    /// surface rooted at `child`, if one exists.
    fn destination_entity(app: &mut App, child: Entity, index: usize) -> Option<Entity> {
        use bevy::ecs::hierarchy::ChildOf;

        let candidates: Vec<(Entity, usize)> = {
            let mut query = app.world_mut().query::<(Entity, &Md3NavigationItem)>();
            query
                .iter(app.world())
                .map(|(entity, item)| (entity, item.index))
                .collect()
        };
        candidates.into_iter().find_map(|(entity, item_index)| {
            if item_index != index {
                return None;
            }
            let mut current = entity;
            for _ in 0..64 {
                if current == child {
                    return Some(entity);
                }
                match app.world().get::<ChildOf>(current) {
                    Some(parent) => current = parent.parent(),
                    None => return None,
                }
            }
            None
        })
    }

    fn scaffold_child(app: &App, scaffold: Entity) -> Option<Entity> {
        app.world()
            .get::<AdaptiveNavigationPatternState>(scaffold)
            .and_then(|state| state.child())
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-10 focus-restore regression: destination lookup is a hard test failure"
    )]
    fn bar_rail_swap_restores_focus_by_destination_index() {
        // ADAPT-10 (navigation_rail.dart:420-424): focus on bar
        // destination 2 (selection is 1) survives the bar->rail swap
        // on rail destination 2 — by destination index, not by
        // selection — while the live selection still carries over.
        use bevy::input_focus::{FocusCause, InputFocus};

        let (mut app, scaffold) = test_app(400.0, 800.0);
        app.world_mut().init_resource::<InputFocus>();
        app.update();
        let old_child = scaffold_child(&app, scaffold).expect("bar spawned");
        let old_target = destination_entity(&mut app, old_child, 2).expect("bar destination 2");
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(old_target, FocusCause::Navigated);

        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .update_from_size(900.0, 800.0);
        app.update();
        app.update();

        assert_eq!(
            child_pattern(&app, scaffold),
            Some(crate::adaptive::Md3NavigationPattern::ExpandedRail)
        );
        assert_eq!(
            child_selected(&app, scaffold),
            Some(1),
            "selection still carries over untouched"
        );
        let new_child = scaffold_child(&app, scaffold).expect("rail spawned");
        let new_target = destination_entity(&mut app, new_child, 2).expect("rail destination 2");
        assert_ne!(new_target, old_target, "the swap spawned a fresh surface");
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(new_target),
            "focus restored to destination 2 on the rail"
        );
        assert_eq!(
            app.world()
                .get::<AdaptiveNavigationPatternState>(scaffold)
                .and_then(|state| state.pending_focus_index()),
            None,
            "the pending restore completed and cleared"
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-10 outside-focus regression: background lookup is a hard test failure"
    )]
    fn bar_rail_swap_leaves_outside_focus_alone() {
        // ADAPT-10: focus that never lived inside the swapped-out
        // surface is not moved by the swap's restore machinery.
        use bevy::input_focus::{FocusCause, InputFocus};

        let (mut app, scaffold) = test_app(400.0, 800.0);
        app.world_mut().init_resource::<InputFocus>();
        let outside = app.world_mut().spawn_empty().id();
        app.update();
        assert!(scaffold_child(&app, scaffold).is_some(), "bar spawned");
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(outside, FocusCause::Navigated);

        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .update_from_size(900.0, 800.0);
        app.update();
        app.update();
        app.update();

        assert_eq!(
            child_pattern(&app, scaffold),
            Some(crate::adaptive::Md3NavigationPattern::ExpandedRail)
        );
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(outside),
            "outside focus untouched by the swap"
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "ADAPT-10 same-pass regression: pane lookup is a hard test failure"
    )]
    fn pane_and_navigation_sync_in_the_same_post_layout_pass() {
        // ADAPT-10 scheduling (the plugin's registration shape): the
        // navigation sync chained after the pane sync in one
        // PostLayout pass swaps the surface in the very frame the
        // pane measurement lands — no extra frame where the fresh
        // pane context still shows the old pattern.
        use bevy::app::PostUpdate;
        use bevy::ecs::schedule::IntoScheduleConfigs;
        use bevy::ui::UiSystems;

        let mut app = App::new();
        app.insert_resource(Md3Theme::default())
            .insert_resource(Md3ViewportContext::new(1600.0, 900.0))
            .add_systems(
                PostUpdate,
                sync_adaptive_pane_contexts_system
                    .in_set(UiSystems::PostLayout)
                    .after(bevy::ui::widget::text_system),
            )
            .add_systems(
                PostUpdate,
                sync_adaptive_navigation_system
                    .in_set(UiSystems::PostLayout)
                    .after(sync_adaptive_pane_contexts_system),
            );
        let scaffold = app
            .world_mut()
            .spawn((
                AdaptiveNavigationScaffold::new(3),
                AdaptiveNavigationDestinations::new(destinations(3)),
                measured(500.0, 800.0),
            ))
            .id();

        app.update();
        assert_eq!(
            child_pattern(&app, scaffold),
            Some(crate::adaptive::Md3NavigationPattern::Bar)
        );

        app.world_mut()
            .entity_mut(scaffold)
            .insert(measured(900.0, 800.0));
        app.update();
        let pane_width = app
            .world()
            .get::<Md3ViewportContextComponent>(scaffold)
            .map(|context| context.0.width_dp);
        assert_eq!(pane_width, Some(900.0), "pane context republished");
        assert_eq!(
            child_pattern(&app, scaffold),
            Some(crate::adaptive::Md3NavigationPattern::ExpandedRail),
            "surface swapped in the same pass as the pane context"
        );
    }
}
