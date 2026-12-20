//! Overlay entries: the host entry list, per-entry lifecycle flags, and the
//! separate overlay child a portal can mount its content in
//! (WP-12/FOK-08, Flutter's `OverlayEntry`/`OverlayState`,
//! `widgets/overlay.dart:111-252,755-859`).

use super::super::overlay_anchor::OverlayHost;
use crate::layout::{FocusExcluded, TickerModeNode};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query};
use bevy::picking::Pickable;
use bevy::ui::{Display, Node};
use bevy_a11y::AccessibilityNode;
use std::collections::HashMap;
use std::sync::Arc;

/// Lifecycle flags of one mounted overlay entry (Flutter's `OverlayEntry`,
/// `widgets/overlay.dart:111-252`).
///
/// Mount the component on an entry entity and register the entity with its
/// [`OverlayHost`] via
/// [`OverlayHost::insert_entry`](super::super::overlay_anchor::OverlayHost::insert_entry);
/// [`sync_overlay_host_entries_system`] then keeps the host's `Children`
/// order equal to the entry list and consumes [`Self::needs_build`] marks.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct OverlayEntry {
    /// Whether this entry occludes the whole overlay (Flutter's `opaque`,
    /// default `false`, `overlay.dart:120,145-155`): when the topmost
    /// opaque entry is reached walking the host list top-down, every entry
    /// below it leaves the stage — non-`maintain_state` entries are
    /// skipped (hidden, unpickable, excluded from focus and semantics)
    /// and `maintain_state` entries stay built with their tickers paused
    /// (`overlay.dart:901-925,420-422`); see
    /// [`sync_overlay_host_entries_system`].
    pub opaque: bool,
    /// Whether the entry's built state survives hiding (Flutter's
    /// `maintainState`, default `false`, `overlay.dart:163-176`): with
    /// `false`, hiding a portal discards its overlay child (see
    /// [`super::sync_overlay_portals_system`]); with `true` the child is
    /// kept and only hidden.
    pub maintain_state: bool,
    /// Dirty flag set by [`Self::mark_needs_build`] and cleared by
    /// [`sync_overlay_host_entries_system`] once the entry list is applied
    /// (Flutter's `markNeedsBuild`, `overlay.dart:249-252`).
    pub needs_build: bool,
}

impl OverlayEntry {
    /// Creates an entry with Flutter's defaults (`opaque: false`,
    /// `maintainState: false`).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            opaque: false,
            maintain_state: false,
            needs_build: false,
        }
    }

    /// Sets whether the entry occludes the whole overlay.
    #[must_use]
    pub const fn opaque(mut self, opaque: bool) -> Self {
        self.opaque = opaque;
        self
    }

    /// Sets whether the entry's built state survives hiding.
    #[must_use]
    pub const fn maintain_state(mut self, maintain_state: bool) -> Self {
        self.maintain_state = maintain_state;
        self
    }

    /// Marks the entry dirty so the next
    /// [`sync_overlay_host_entries_system`] applies it (Flutter's
    /// `markNeedsBuild`, `overlay.dart:249-252`).
    ///
    /// Flutter re-invokes the entry's `builder` closure at this point. The
    /// ECS equivalent is imperative: the flag is the build request hosts
    /// observe (their own systems rebuild entry content in response);
    /// clearing it here only records that the foundation applied the entry
    /// list, it does not re-run host content builders.
    pub const fn mark_needs_build(&mut self) {
        self.needs_build = true;
    }
}

/// Runtime record of an entry occluded by the first opaque entry above
/// it (WP-23-4/OV-01, Flutter's `OverlayState.build` skip,
/// `widgets/overlay.dart:901-925`).
///
/// [`sync_overlay_host_entries_system`] stamps this on entries below the
/// topmost opaque entry and removes it — restoring every overwritten
/// component — once the entry is back onstage or leaves the host list.
/// The `previous_*` fields are the values captured when the occlusion
/// started (later external writes to `Display`/`Pickable` while occluded
/// are adopted as the new restore values, so a portal opened under an
/// opaque entry still restores to visible when the occlusion lifts).
/// Hosts should not insert or mutate this component by hand.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each bool records one independent override fact of the occlusion runtime record; an enum would hide which components were overridden"
)]
pub struct OverlayOccludedNode {
    /// Whether the occluded entry maintains its built state
    /// (`OverlayEntry::maintain_state` at occlusion time).
    pub maintain_state: bool,
    /// `Node::display` before occlusion (`None` when the entry has no
    /// `Node`).
    pub previous_display: Option<Display>,
    /// `Pickable` before occlusion (`None` when absent).
    pub previous_pickable: Option<Pickable>,
    /// [`TickerModeNode`] before occlusion (`None` when absent).
    pub previous_ticker: Option<TickerModeNode>,
    /// Whether occlusion forced `Display::None` (skipped entries only).
    pub display_overridden: bool,
    /// Whether occlusion forced `Pickable::IGNORE`.
    pub pickable_overridden: bool,
    /// Whether occlusion forced `TickerModeNode { enabled: false }`.
    pub ticker_overridden: bool,
    /// Whether occlusion set the accessibility hidden flag (skipped
    /// entries only; a pre-existing hidden flag is left alone).
    pub accessibility_hidden_by_occlusion: bool,
    /// Whether occlusion added [`FocusExcluded`] (absent at capture).
    pub focus_excluded_by_occlusion: bool,
}

/// Occlusion classification of one host entry for one sync pass
/// (mirrors the `onstage` walk in `overlay.dart:905-924`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum OverlayOcclusionKind {
    /// At or above the first opaque entry from the top: fully staged.
    Onstage,
    /// Below the first opaque entry without `maintain_state`: skipped.
    Skipped,
    /// Below the first opaque entry with `maintain_state`: built, paused.
    Maintained,
}

/// Restores every component [`OverlayOccludedNode`] overrode and drops
/// the marker (the inverse of the apply pass in
/// [`sync_overlay_host_entries_system`]).
#[allow(
    clippy::too_many_arguments,
    reason = "one restore pass over the five overridden components; each query mirrors one component"
)]
fn restore_overlay_occlusion(
    entity: Entity,
    marker: OverlayOccludedNode,
    nodes: &mut Query<&mut Node>,
    pickables: &mut Query<&mut Pickable>,
    tickers: &mut Query<&mut TickerModeNode>,
    accessibility_nodes: &mut Query<&mut AccessibilityNode>,
    commands: &mut Commands,
) {
    if marker.display_overridden
        && let Some(previous) = marker.previous_display
        && let Ok(mut node) = nodes.get_mut(entity)
    {
        node.display = previous;
    }
    if marker.pickable_overridden {
        match marker.previous_pickable {
            Some(previous) => match pickables.get_mut(entity) {
                Ok(mut pickable) => {
                    *pickable = previous;
                }
                Err(_) => {
                    commands.entity(entity).insert(previous);
                }
            },
            None => {
                commands.entity(entity).remove::<Pickable>();
            }
        }
    }
    if marker.ticker_overridden {
        match marker.previous_ticker {
            Some(previous) => match tickers.get_mut(entity) {
                Ok(mut ticker) => {
                    *ticker = previous;
                }
                Err(_) => {
                    commands.entity(entity).insert(previous);
                }
            },
            None => {
                commands.entity(entity).remove::<TickerModeNode>();
            }
        }
    }
    if marker.focus_excluded_by_occlusion {
        commands.entity(entity).remove::<FocusExcluded>();
    }
    if marker.accessibility_hidden_by_occlusion
        && let Ok(mut node) = accessibility_nodes.get_mut(entity)
        && node.0.is_hidden()
    {
        node.0.clear_hidden();
    }
    commands.entity(entity).remove::<OverlayOccludedNode>();
}

/// Marks an entity as the separate overlay child of a portal root.
///
/// WP-12/FOK-08: the portal root stays the scrim/controller entity while
/// this child carries the built content, so hiding with
/// `maintain_state == false` can discard the child's state without
/// despawning the portal itself.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PortalOverlayChild(pub Entity);

/// Rebuild closure for a portal's separate overlay child.
///
/// Flutter's `OverlayEntry.builder` (`overlay.dart:127-128`): called with
/// the new overlay child entity whenever
/// [`super::sync_overlay_portals_system`] (re)mounts it. Stored on the
/// portal root by `OverlayPortalBuilder::overlay_child_builder`.
#[derive(Component, Clone)]
pub struct OverlayChildBuilder(pub Arc<dyn Fn(&mut Commands, Entity) + Send + Sync>);

impl std::fmt::Debug for OverlayChildBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OverlayChildBuilder")
            .finish_non_exhaustive()
    }
}

/// Spawns the separate overlay child of `portal` (entry flags plus the
/// [`PortalOverlayChild`] link) and returns its entity. Caller fills the
/// content in.
pub(super) fn spawn_overlay_child(
    commands: &mut Commands,
    portal: Entity,
    maintain_state: bool,
    open: bool,
) -> Entity {
    let display = if open { Display::Flex } else { Display::None };
    commands
        .spawn((
            Node {
                display,
                ..Default::default()
            },
            // Flutter's `OverlayEntry` defaults (`overlay.dart:119-120`):
            // `opaque: false` — a portal's overlay child does not claim to
            // occlude the host on its own; hosts mark the entry opaque
            // explicitly when their content covers the whole overlay.
            OverlayEntry::new().maintain_state(maintain_state),
            PortalOverlayChild(portal),
            ChildOf(portal),
        ))
        .id()
}

/// Mirrors every [`OverlayHost`]'s entry list into its `Children` Z-order
/// and applies overlay occlusion (Flutter's `OverlayState` rebuild +
/// build skip, `overlay.dart:771-859,901-925`).
///
/// Occlusion walks each host's entries top-down: entries at or above the
/// first [`OverlayEntry::opaque`] one stay onstage; below it,
/// `maintain_state == false` entries are skipped — `Display::None`,
/// `Pickable::IGNORE`, [`FocusExcluded`], a paused
/// [`TickerModeNode`], and a hidden accessibility node (Flutter does not
/// build them at all) — while `maintain_state == true` entries stay built
/// and laid out but paused, unpickable, and unfocusable, with their
/// tickers disabled (`TickerMode(enabled: false)`,
/// `overlay.dart:420-422,914-923`). Entries without an [`OverlayEntry`]
/// component use Flutter's defaults (`opaque: false`,
/// `maintain_state: false`). Every override is recorded in an
/// [`OverlayOccludedNode`] marker at occlusion time and restored when the
/// entry returns onstage or leaves the host list; external writes to
/// `Display`/`Pickable` while occluded are adopted as the new restore
/// values (see the marker docs).
///
/// Z-order: entries that are not (yet) children of the host are left out
/// of the `Children` reorder — mounting an entity under the host is the
/// caller's spawn choice — and children that are not entries keep their
/// relative order after the entries. Occlusion applies to every mounted
/// entry regardless of its `ChildOf` parent.
#[allow(
    clippy::too_many_arguments,
    reason = "one sync pass over the host list plus the five occluded components; grouping the queries would hide the per-component restore handling"
)]
#[allow(
    clippy::too_many_lines,
    reason = "one gated pass: classifying every host top-down, mirroring Z-order, and applying/restoring occlusions share the resolved queries and writes"
)]
pub fn sync_overlay_host_entries_system(
    mut commands: Commands,
    hosts: Query<(Entity, &OverlayHost, Option<&Children>)>,
    mut entries: Query<&mut OverlayEntry>,
    mut nodes: Query<&mut Node>,
    mut pickables: Query<&mut Pickable>,
    mut tickers: Query<&mut TickerModeNode>,
    mut accessibility_nodes: Query<&mut AccessibilityNode>,
    focus_excluded: Query<(), With<FocusExcluded>>,
    occluded: Query<(Entity, &OverlayOccludedNode)>,
) {
    // Classify every mounted entry top-down (Flutter's `onstage` walk,
    // `overlay.dart:905-924`): the first opaque entry from the top is
    // the last onstage one.
    let mut desired: HashMap<Entity, OverlayOcclusionKind> = HashMap::new();
    for (host_entity, host, children) in &hosts {
        for entry in host.entries() {
            if let Ok(mut entry) = entries.get_mut(*entry)
                && entry.needs_build
            {
                entry.needs_build = false;
            }
        }
        let mut onstage = true;
        for entry in host.entries().iter().rev() {
            let flags = entries
                .get_mut(*entry)
                .map_or_else(|_| OverlayEntry::default(), |held| *held);
            let kind = if onstage {
                OverlayOcclusionKind::Onstage
            } else if flags.maintain_state {
                OverlayOcclusionKind::Maintained
            } else {
                OverlayOcclusionKind::Skipped
            };
            desired.insert(*entry, kind);
            if onstage && flags.opaque {
                onstage = false;
            }
        }
        if let Some(children) = children {
            let current: Vec<Entity> = children.iter().copied().collect();
            let mut ordered: Vec<Entity> = host
                .entries()
                .iter()
                .copied()
                .filter(|entry| current.contains(entry))
                .collect();
            let non_entries: Vec<Entity> = current
                .iter()
                .copied()
                .filter(|child| !ordered.contains(child))
                .collect();
            ordered.extend(non_entries);
            if ordered != current {
                commands.entity(host_entity).replace_children(&ordered);
            }
        }
    }

    let existing: HashMap<Entity, OverlayOccludedNode> = occluded
        .iter()
        .map(|(entity, marker)| (entity, *marker))
        .collect();
    // Entries back onstage (or gone from every host list) restore to
    // their captured pre-occlusion components.
    for (entity, marker) in &existing {
        if matches!(
            desired.get(entity),
            None | Some(OverlayOcclusionKind::Onstage)
        ) {
            restore_overlay_occlusion(
                *entity,
                *marker,
                &mut nodes,
                &mut pickables,
                &mut tickers,
                &mut accessibility_nodes,
                &mut commands,
            );
        }
    }
    // Entries below the first opaque entry apply (or keep) their
    // occlusion for this pass.
    for (entity, kind) in &desired {
        let entity = *entity;
        let kind = *kind;
        if kind == OverlayOcclusionKind::Onstage {
            continue;
        }
        let prior = existing.get(&entity).copied();
        let mut marker = prior.unwrap_or_else(|| OverlayOccludedNode {
            maintain_state: kind == OverlayOcclusionKind::Maintained,
            previous_display: nodes.get_mut(entity).ok().map(|node| node.display),
            previous_pickable: pickables.get_mut(entity).ok().map(|held| *held),
            previous_ticker: tickers.get_mut(entity).ok().map(|held| *held),
            display_overridden: false,
            pickable_overridden: false,
            ticker_overridden: false,
            accessibility_hidden_by_occlusion: false,
            focus_excluded_by_occlusion: focus_excluded.get(entity).is_err(),
        });
        if prior.is_some() {
            // Adopt external writes made while occluded as the new
            // restore values before re-applying our overrides, so a
            // portal opened under an opaque entry restores its current
            // display/pickability when the occlusion lifts.
            if kind == OverlayOcclusionKind::Skipped
                && marker.display_overridden
                && let Ok(node) = nodes.get_mut(entity)
                && node.display != Display::None
            {
                marker.previous_display = Some(node.display);
            }
            if marker.pickable_overridden {
                let current = pickables.get_mut(entity).ok().map(|held| *held);
                if current != marker.previous_pickable && current != Some(Pickable::IGNORE) {
                    marker.previous_pickable = current;
                }
            }
        }
        // A skipped -> maintained transition first gives back the
        // display and accessibility overrides of the skipped form.
        if kind == OverlayOcclusionKind::Maintained && marker.display_overridden {
            if let Some(previous) = marker.previous_display
                && let Ok(mut node) = nodes.get_mut(entity)
            {
                node.display = previous;
            }
            marker.display_overridden = false;
        }
        if kind == OverlayOcclusionKind::Maintained && marker.accessibility_hidden_by_occlusion {
            if let Ok(mut node) = accessibility_nodes.get_mut(entity)
                && node.0.is_hidden()
            {
                node.0.clear_hidden();
            }
            marker.accessibility_hidden_by_occlusion = false;
        }
        marker.maintain_state = kind == OverlayOcclusionKind::Maintained;
        if kind == OverlayOcclusionKind::Skipped {
            if let Ok(mut node) = nodes.get_mut(entity) {
                if node.display != Display::None {
                    node.display = Display::None;
                }
                marker.display_overridden = true;
            }
            if let Ok(mut node) = accessibility_nodes.get_mut(entity) {
                if !node.0.is_hidden() {
                    node.0.set_hidden();
                    marker.accessibility_hidden_by_occlusion = true;
                }
            } else {
                let mut fresh = AccessibilityNode::default();
                fresh.0.set_hidden();
                commands.entity(entity).insert(fresh);
                marker.accessibility_hidden_by_occlusion = true;
            }
        }
        match pickables.get_mut(entity) {
            Ok(mut pickable) => {
                *pickable = Pickable::IGNORE;
            }
            Err(_) => {
                commands.entity(entity).insert(Pickable::IGNORE);
            }
        }
        marker.pickable_overridden = true;
        match tickers.get_mut(entity) {
            Ok(mut ticker) => {
                ticker.enabled = false;
            }
            Err(_) => {
                commands
                    .entity(entity)
                    .insert(TickerModeNode { enabled: false });
            }
        }
        marker.ticker_overridden = true;
        if focus_excluded.get(entity).is_err() {
            commands.entity(entity).insert(FocusExcluded);
            marker.focus_excluded_by_occlusion = true;
        }
        if prior != Some(marker) {
            commands.entity(entity).insert(marker);
        }
    }
}
