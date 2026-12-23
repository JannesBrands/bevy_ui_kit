//! Runtime wiring for the canonical scaffolds (WP-27-3/ADAPT-21).
//!
//! Pane hosts spawn as plain `bevy_ui` flex/grid nodes, display
//! toggling preserves pane entities across relayouts, and detail
//! arguments, focus tracking, and `PopScope` back handling mirror
//! Flutter's `_MasterDetailFlow` (`material/about.dart:1351-1392`
//! and its `_nestedUI`/`_lateralUI` routes at `:1399-1490`).
//!
//! Flutter's flow keeps three pieces of state: the built layout mode
//! (lateral two-pane vs. nested single-pane navigator), a
//! master/detail focus flag, and the arguments of the currently open
//! (or initial) detail page, cached so a relayout can rebuild the
//! detail route with the same arguments.
//!
//! This module mirrors that state on the scaffold entity:
//!
//! * [`Md3CanonicalScaffoldState`] is sync-owned bookkeeping: layout
//!   mode, tracked focused pane, pane host entities, last visibility,
//!   resolved breakpoint, feed columns, and the cached detail
//!   arguments. Hosts read it (the pane entities are where host
//!   content mounts) but normally never insert it.
//! * [`Md3CanonicalPane`] marks each spawned/adopted pane host with
//!   its scaffold owner and [`Md3PaneRole`].
//! * [`Md3DetailArguments`] is the host input carrying the detail
//!   page arguments (Flutter's `openDetailPage(arguments)` /
//!   `settings.arguments`). Pair it with
//!   [`ListDetailScaffold::select_detail`] to open a detail; the sync
//!   caches a clone in the state, so the arguments survive relayouts
//!   (compact → lateral → compact) exactly like
//!   `_cachedDetailArguments` (`about.dart:1358,1366,1372,1416-1422`).
//!
//!   Inserting arguments without selecting a detail only refreshes
//!   the cache — Flutter's `setInitialDetailPage` (`:1371-1374`).
//!
//! Visibility is a `Display` toggle on long-lived pane host entities,
//! never a despawn/respawn: like Flutter's element reconciliation
//! (`layout_builder.dart:247`), a relayout keeps each pane (and the
//! host content mounted under it) alive and only flips
//! `Display::Flex`/`Display::None` (nested) or lays both panes side
//! by side (lateral).
//!
//! Panes may be pre-spawned by the host and adopted through
//! [`Md3CanonicalScaffoldState::with_panes`]; adopted
//! hosts keep their authored `Node` geometry — the sync only writes
//! `display` (and, for the feed grid, the column template).
//!
//! Back handling follows the nested detail route
//! (`about.dart:1456-1469`): in nested mode with a detail open, the
//! detail pane host carries a foundation [`PopScope`] and a blocking
//! [`BlockSemanticsNode`] (Flutter wraps the detail route in
//! `PopScope` + `BlockSemantics`, and the master route in
//! `BlockSemantics` too).
//!
//! A back request ([`bevy_ui_foundation::request_pop`] on the
//! detail pane, e.g. from a back affordance whose visibility
//! mirrors `Md3ListDetailLayout::show_back`) resolves through that
//! guard; [`on_md3_detail_pop_invoked`] then clears the detail selection
//! (Flutter's `focus = _Focus.master` on pop) and the next sync pass
//! restores the list pane.
//!
//! A host-inserted `PopScope { can_pop: false }` vetoes the pop and
//! is never overwritten by the sync. In lateral mode the routes do
//! not exist, so the sync removes the
//! guard and lifts the semantics block.
//!
//! Focus tracking: the tracked pane follows the detail selection
//! (open → secondary, pop/initial → primary), mirroring `_Focus`
//! (`about.dart:1352-1356,1369,1410,1421,1460`).
//!
//! When a relayout hides the pane that currently holds `InputFocus`,
//! focus lands on
//! the first tab-order descendant of the tracked visible pane via
//! the foundation focus navigation (`InputFocus::set` with
//! [`FocusCause::Navigated`], the same restore ADAPT-10 uses for
//! bar↔rail swaps); focus outside the scaffold is never stolen.
//!
//! If the target pane contains no `TabIndex` descendant, focus is left
//! where it is (the foundation focus-excluded sync drops dangling
//! focus into hidden subtrees on its own pass).
//!
//! Thresholds stay the M3 ones of the pure resolves (list/detail
//! docks from medium, `600 dp`); Flutter's `about.dart` flow docks
//! laterally only from `840 dp` (`:1349,1383-1388`). That divergence
//! is ADAPT-17, not part of this runtime wiring, and the mode names
//! here (lateral/nested) follow Flutter's structure at the M3
//! thresholds the existing resolves publish.
//!
//! The sync classifies from each scaffold pane's own measured size
//! or nearest viewport context like the navigation sync does
//! (WP-19-1/ADAPT-01); it needs no theme resource and runs headless.
//!
//! Registered by `Md3CorePlugin` in `UiSystems::PostLayout` directly
//! after the pane-context/navigation syncs, plus the pop observer;
//! standalone registration of
//! [`sync_canonical_scaffolds_system`] (and
//! `app.add_observer(on_md3_detail_pop_invoked)` for back handling)
//! works too.

use bevy_ui_foundation::numeric::positive_or;
use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::ui::{ComputedNode, Display, Node, RepeatedGridTrack, Val};
use bevy_ui_foundation::{BlockSemanticsNode, PopInvoked, PopScope};

use super::sync::{is_at_or_under, measured_pane_context};
use super::{FeedScaffold, ListDetailScaffold, SupportingPaneScaffold};
use crate::foundations::breakpoints::{
    Breakpoint, Md3ViewportContext, Md3ViewportContextComponent, nearest_viewport_context,
};

/// Role of a pane inside a canonical scaffold.
///
/// `Primary` is the list/main/master pane, `Secondary` the
/// detail/supporting pane, `Tertiary` is reserved for three-pane
/// hosts composed by the host (the canonical resolves cap at two
/// panes plus the feed grid).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3PaneRole {
    /// The list/main/master pane.
    #[default]
    Primary,
    /// The detail/supporting pane.
    Secondary,
    /// A third pane (host-composed; canonical syncs manage at most
    /// the primary/secondary pair and the feed grid).
    Tertiary,
}

impl Md3PaneRole {
    const ALL: [Self; 3] = [Self::Primary, Self::Secondary, Self::Tertiary];

    /// Index of this role in the state's pane/visibility arrays.
    const fn index(self) -> usize {
        match self {
            Self::Primary => 0,
            Self::Secondary => 1,
            Self::Tertiary => 2,
        }
    }
}

/// Built layout mode of a canonical scaffold, mirroring Flutter's
/// `_LayoutMode` (`about.dart:1351-1392` flow state).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3CanonicalLayoutMode {
    /// Side-by-side panes (Flutter's lateral `_MasterDetailScaffold`):
    /// list/detail or main/supporting docked next to each other, or a
    /// multi-column feed grid.
    Lateral,
    /// Single-pane presentation (Flutter's nested `Navigator`): only
    /// one pane is laid out — the list by default, the detail as the
    /// top route after an open (with `PopScope` back handling).
    #[default]
    Nested,
}

/// Detail-page arguments carried into a canonical scaffold.
///
/// Flutter passes an opaque `Object` through `openDetailPage` and the
/// route settings (`about.dart:1360-1368,1416-1422`); this wrapper is
/// the ECS carrier: it wraps the payload in an `Arc` (like the
/// foundation's `PopResult`) so clones are cheap and the sync can
/// cache it on the scaffold state across relayouts.
#[derive(Component, Clone)]
pub struct Md3DetailArguments(Arc<dyn Any + Send + Sync>);

impl Md3DetailArguments {
    /// Wraps a concrete detail-arguments payload.
    #[must_use]
    pub fn new<T: Any + Send + Sync>(value: T) -> Self {
        Self(Arc::new(value))
    }

    /// Borrows the payload as `T` when it was created from that type.
    #[must_use]
    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
        self.0.downcast_ref::<T>()
    }

    /// Returns `true` when the payload holds a `T`.
    #[must_use]
    pub fn is<T: Any>(&self) -> bool {
        self.0.is::<T>()
    }
}

impl fmt::Debug for Md3DetailArguments {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Md3DetailArguments")
            .field("type_id", &self.0.type_id())
            .finish()
    }
}

impl PartialEq for Md3DetailArguments {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Marker on a canonical pane host.
///
/// Carries the scaffold entity that owns the pane and the pane's
/// role. Sync-spawned hosts always carry it; hosts adopted through
/// [`Md3CanonicalScaffoldState::with_panes`] gain it on the first
/// sync pass.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3CanonicalPane {
    scaffold: Entity,
    role: Md3PaneRole,
}

impl Md3CanonicalPane {
    /// Marks `entity` as the `role` pane of `scaffold`.
    #[must_use]
    pub const fn new(scaffold: Entity, role: Md3PaneRole) -> Self {
        Self { scaffold, role }
    }

    /// Returns the owning scaffold entity.
    #[must_use]
    pub const fn scaffold(self) -> Entity {
        self.scaffold
    }

    /// Returns this pane's role.
    #[must_use]
    pub const fn role(self) -> Md3PaneRole {
        self.role
    }
}

/// Sync-owned runtime state of a canonical scaffold.
///
/// Appears after the first [`sync_canonical_scaffolds_system`] pass
/// on every scaffold entity carrying a [`ListDetailScaffold`],
/// [`SupportingPaneScaffold`], or [`FeedScaffold`]. Hosts read the
/// pane entities (to mount content under them) and the cached detail
/// arguments; the one host write is adopting pre-spawned panes via
/// [`Self::with_panes`] before the first pass.
#[derive(Component, Debug, Default, Clone, PartialEq)]
pub struct Md3CanonicalScaffoldState {
    mode: Md3CanonicalLayoutMode,
    focused_pane: Md3PaneRole,
    panes: [Option<Entity>; 3],
    visible: [bool; 3],
    breakpoint: Option<Breakpoint>,
    feed_columns: usize,
    feed_column_width_dp: f32,
    supporting_as_sheet: bool,
    cached_detail_arguments: Option<Md3DetailArguments>,
}

impl Md3CanonicalScaffoldState {
    /// Creates an empty state (no panes yet; the sync spawns hosts).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            mode: Md3CanonicalLayoutMode::Nested,
            focused_pane: Md3PaneRole::Primary,
            panes: [None, None, None],
            visible: [false, false, false],
            breakpoint: None,
            feed_columns: 0,
            feed_column_width_dp: 0.0,
            supporting_as_sheet: false,
            cached_detail_arguments: None,
        }
    }

    /// Creates a state adopting host-spawned primary/secondary pane
    /// nodes. The sync preserves these entities (toggling only their
    /// `display`, plus the detail `PopScope`/`BlockSemanticsNode`
    /// wiring) instead of spawning replacement hosts.
    #[must_use]
    pub fn with_panes(primary: Option<Entity>, secondary: Option<Entity>) -> Self {
        Self {
            panes: [primary, secondary, None],
            ..Self::new()
        }
    }

    /// Returns the built layout mode (lateral pair vs. nested
    /// single pane).
    #[must_use]
    pub const fn mode(&self) -> Md3CanonicalLayoutMode {
        self.mode
    }

    /// Returns the tracked focused pane (Flutter's `_Focus`).
    #[must_use]
    pub const fn focused_pane(&self) -> Md3PaneRole {
        self.focused_pane
    }

    /// Returns the pane host entity for `role`, if one is known.
    #[must_use]
    pub const fn pane(&self, role: Md3PaneRole) -> Option<Entity> {
        self.panes[role.index()]
    }

    /// Returns all pane host entities by role.
    #[must_use]
    pub const fn panes(&self) -> [Option<Entity>; 3] {
        self.panes
    }

    /// Returns `true` when the last sync laid out the `role` pane.
    #[must_use]
    pub const fn is_visible(&self, role: Md3PaneRole) -> bool {
        self.visible[role.index()]
    }

    /// Returns the width class the layout was last resolved for.
    #[must_use]
    pub const fn breakpoint(&self) -> Option<Breakpoint> {
        self.breakpoint
    }

    /// Returns the feed column count of the last resolve (`0` before
    /// the first pass, and for non-feed scaffolds).
    #[must_use]
    pub const fn feed_columns(&self) -> usize {
        self.feed_columns
    }

    /// Returns the resolved feed column width in logical pixels.
    #[must_use]
    pub const fn feed_column_width_dp(&self) -> f32 {
        self.feed_column_width_dp
    }

    /// Returns `true` when a supporting pane resolved as a sheet
    /// (compact + open) instead of a docked pane.
    #[must_use]
    pub const fn supporting_as_sheet(&self) -> bool {
        self.supporting_as_sheet
    }

    /// Returns the cached detail arguments (Flutter's
    /// `_cachedDetailArguments`), if a detail page was ever opened
    /// or seeded with [`Md3DetailArguments`].
    #[must_use]
    pub const fn cached_detail_arguments(&self) -> Option<&Md3DetailArguments> {
        self.cached_detail_arguments.as_ref()
    }
}

/// Requests a back pop on a canonical detail pane.
///
/// Thin wrapper over [`bevy_ui_foundation::request_pop`] named for
/// the back affordance of a list-detail scaffold: the request
/// resolves through the detail host's [`PopScope`] (inserted by the
/// sync in nested mode) and [`on_md3_detail_pop_invoked`] clears the
/// detail selection when the pop goes through.
pub fn request_canonical_detail_pop(commands: &mut Commands, detail_pane: Entity) {
    bevy_ui_foundation::request_pop(commands, detail_pane);
}

/// Which canonical scaffold a planned sync belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CanonicalKind {
    ListDetail,
    Supporting,
    Feed,
}

/// The per-scaffold resolution a sync pass applies.
#[derive(Debug, Clone, Copy)]
struct ResolvedKind {
    mode: Md3CanonicalLayoutMode,
    focused_pane: Md3PaneRole,
    visible: [bool; 3],
    managed_roles: usize,
    supporting_as_sheet: bool,
    feed_columns: usize,
    feed_column_width_dp: f32,
    feed_spacing_dp: f32,
}

/// One scaffold's sync plan: resolution plus the pane bookkeeping
/// read in the read-only first pass.
#[derive(Debug)]
struct PlannedCanonical {
    entity: Entity,
    resolved: ResolvedKind,
    breakpoint: Breakpoint,
    previous: Option<Md3CanonicalScaffoldState>,
    panes: [Option<Entity>; 3],
    pane_marked: [bool; 3],
    detail_arguments: Option<Md3DetailArguments>,
    secondary_pop_scope: bool,
}

/// Resolves the pane arrangement for one scaffold `kind` against its
/// measured/nearest `context`. Pure value logic over the existing
/// canonical resolves — the visibility/mode/focus facts the runtime
/// hosts and `PopScope` wiring consume.
fn resolve_kind(
    kind: CanonicalKind,
    list_detail: Option<ListDetailScaffold>,
    supporting: Option<SupportingPaneScaffold>,
    feed: Option<FeedScaffold>,
    context: &Md3ViewportContext,
) -> (ResolvedKind, Breakpoint) {
    match kind {
        CanonicalKind::ListDetail => {
            let layout = list_detail.unwrap_or_default().resolve(context);
            let mode = if layout.panes.count() >= 2 {
                Md3CanonicalLayoutMode::Lateral
            } else {
                Md3CanonicalLayoutMode::Nested
            };
            // `_Focus`: opening a detail tracks the detail pane
            // (`about.dart:1369` lateral, route push nested); an
            // unselected detail tracks the master pane.
            let focused_pane = if list_detail.is_some_and(|s| s.detail_selected) {
                Md3PaneRole::Secondary
            } else {
                Md3PaneRole::Primary
            };
            (
                ResolvedKind {
                    mode,
                    focused_pane,
                    visible: [layout.list_visible, layout.detail_visible, false],
                    managed_roles: 2,
                    supporting_as_sheet: false,
                    feed_columns: 0,
                    feed_column_width_dp: 0.0,
                    feed_spacing_dp: 0.0,
                },
                layout.breakpoint,
            )
        }
        CanonicalKind::Supporting => {
            let layout = supporting.unwrap_or_default().resolve(context);
            let mode = if layout.supporting_visible {
                Md3CanonicalLayoutMode::Lateral
            } else {
                Md3CanonicalLayoutMode::Nested
            };
            let focused_pane = if layout.supporting_visible {
                Md3PaneRole::Secondary
            } else {
                Md3PaneRole::Primary
            };
            (
                ResolvedKind {
                    mode,
                    focused_pane,
                    visible: [layout.main_visible, layout.supporting_visible, false],
                    managed_roles: 2,
                    supporting_as_sheet: layout.supporting_as_sheet,
                    feed_columns: 0,
                    feed_column_width_dp: 0.0,
                    feed_spacing_dp: 0.0,
                },
                layout.breakpoint,
            )
        }
        CanonicalKind::Feed => {
            let feed_scaffold = feed.unwrap_or_default();
            let layout = feed_scaffold.resolve(context);
            let spacing = feed_scaffold.spacing_dp;
            (
                ResolvedKind {
                    mode: if layout.columns > 1 {
                        Md3CanonicalLayoutMode::Lateral
                    } else {
                        Md3CanonicalLayoutMode::Nested
                    },
                    focused_pane: Md3PaneRole::Primary,
                    visible: [true, false, false],
                    managed_roles: 1,
                    supporting_as_sheet: false,
                    feed_columns: layout.columns,
                    feed_column_width_dp: layout.column_width_dp,
                    feed_spacing_dp: positive_or(spacing, 0.0),
                },
                layout.breakpoint,
            )
        }
    }
}

/// The flex node of a spawned list/detail or main/supporting pane
/// host: equal-share flexible panes the host root lays out in a row.
/// Adopted host nodes keep their authored geometry instead (the sync
/// only rewrites `display` on those).
fn pane_node(visible: bool) -> Node {
    Node {
        display: if visible {
            Display::Flex
        } else {
            Display::None
        },
        flex_direction: bevy::ui::FlexDirection::Column,
        flex_grow: 1.0,
        flex_shrink: 1.0,
        flex_basis: Val::Px(0.0),
        min_width: Val::Px(0.0),
        min_height: Val::Px(0.0),
        ..Node::default()
    }
}

/// The grid node of a spawned feed host: `columns` flexible tracks
/// (the `bevy_ui` grid the resolved [`super::Md3FeedLayout`] describes)
/// with the resolved spacing as the column gap.
fn feed_track(columns: usize) -> RepeatedGridTrack {
    // Feed resolves clamp columns to `1..=3`, so the conversion fits.
    let repetition = u16::try_from(columns.max(1)).unwrap_or(1);
    RepeatedGridTrack::flex(repetition, 1.0)
}

/// Builds the grid `Node` for a spawned feed host.
///
/// Uses `Display::Grid` at full width, with `columns` flexible tracks
/// from `feed_track` and `spacing_dp` as the column gap.
fn feed_node(columns: usize, spacing_dp: f32) -> Node {
    Node {
        display: Display::Grid,
        width: Val::Percent(100.0),
        grid_template_columns: vec![feed_track(columns)],
        column_gap: Val::Px(spacing_dp),
        ..Node::default()
    }
}

/// Spawns one pane host under `scaffold` and returns its entity id.
/// Commands flush later; the reserved id is stable across relayouts.
fn spawn_pane_host(
    plan: &PlannedCanonical,
    role: Md3PaneRole,
    nested_detail_top: bool,
    commands: &mut Commands,
) -> Option<Entity> {
    let mut spawned: Option<Entity> = None;
    let visible = plan.resolved.visible[role.index()];
    let marker = Md3CanonicalPane::new(plan.entity, role);
    commands.entity(plan.entity).with_children(|parent| {
        let node = if plan.resolved.feed_columns > 0 && role == Md3PaneRole::Primary {
            feed_node(plan.resolved.feed_columns, plan.resolved.feed_spacing_dp)
        } else {
            pane_node(visible)
        };
        spawned = Some(parent.spawn((node, marker)).id());
    });
    let host = spawned?;
    if role == Md3PaneRole::Secondary && nested_detail_top {
        // The nested detail route (`about.dart:1456-1469`): PopScope
        // back guard + semantics block, from the first pass on.
        commands
            .entity(host)
            .insert((PopScope::new(), BlockSemanticsNode::new(true)));
    }
    Some(host)
}

/// Applies the nested-detail `PopScope`/`BlockSemantics` wiring of
/// `_detailPageRoute` (`about.dart:1456-1469`) to an existing detail
/// host: present (and blocking) exactly while the detail is the top
/// nested route.
///
/// A host-set `PopScope { can_pop: false }` veto is preserved while
/// nested — the sync only inserts a missing guard and removes it when
/// the route no longer exists (lateral mode).
#[allow(
    clippy::too_many_arguments,
    reason = "one sync pass over one planned pane needs its role facts and the three wiring queries"
)]
fn sync_detail_route_wiring(
    plan: &PlannedCanonical,
    detail_pane: Entity,
    nested_detail_top: bool,
    blockers: &mut Query<&mut BlockSemanticsNode>,
    commands: &mut Commands,
) {
    if nested_detail_top {
        if !plan.secondary_pop_scope {
            commands.entity(detail_pane).insert(PopScope::new());
        }
        match blockers.get_mut(detail_pane) {
            Ok(mut blocker) => {
                if !blocker.blocking {
                    blocker.blocking = true;
                }
            }
            Err(_) => {
                commands
                    .entity(detail_pane)
                    .insert(BlockSemanticsNode::new(true));
            }
        }
    } else {
        if plan.secondary_pop_scope {
            commands.entity(detail_pane).remove::<PopScope>();
        }
        if let Ok(mut blocker) = blockers.get_mut(detail_pane)
            && blocker.blocking
        {
            blocker.blocking = false;
        }
    }
}

/// Finds the first tab-order descendant (or the host itself) of
/// `pane`, for the focus landing of a relayout.
fn first_focusable_in(
    pane: Entity,
    parents: &Query<&ChildOf>,
    focusables: &Query<Entity, With<TabIndex>>,
) -> Option<Entity> {
    focusables
        .iter()
        .find(|&candidate| is_at_or_under(candidate, pane, parents))
}

/// Moves focus onto the tracked visible pane when a relayout hid the
/// pane holding it (see the module docs). Focus outside the
/// scaffold, or inside a still-visible pane, is left alone.
#[allow(
    clippy::too_many_arguments,
    reason = "the landing check needs the plan, the recorded panes, and the focus/hierarchy queries"
)]
fn land_focus_on_visible_pane(
    plan: &PlannedCanonical,
    panes: [Option<Entity>; 3],
    input_focus: &mut Option<ResMut<InputFocus>>,
    parents: &Query<&ChildOf>,
    focusables: &Query<Entity, With<TabIndex>>,
) {
    let transition = plan
        .previous
        .as_ref()
        .is_none_or(|previous| previous.visible != plan.resolved.visible);
    if !transition {
        return;
    }
    let Some(focus) = input_focus.as_deref_mut() else {
        return;
    };
    let Some(current) = focus.get() else {
        return;
    };
    let hidden_holder = Md3PaneRole::ALL.iter().copied().find(|&role| {
        !plan.resolved.visible[role.index()]
            && panes[role.index()].is_some_and(|pane| is_at_or_under(current, pane, parents))
    });
    if hidden_holder.is_none() {
        return;
    }
    let tracked = plan.resolved.focused_pane;
    if !plan.resolved.visible[tracked.index()] {
        return;
    }
    let Some(target_pane) = panes[tracked.index()] else {
        return;
    };
    if let Some(target) = first_focusable_in(target_pane, parents, focusables) {
        focus.set(target, FocusCause::Navigated);
    }
}

/// Keeps canonical scaffold pane hosts spawned and laid out for the
/// current pane context (see the module docs).
///
/// Registered by `Md3CorePlugin` in `UiSystems::PostLayout` after
/// [`sync_adaptive_pane_contexts_system`](super::sync_adaptive_pane_contexts_system)
/// and the navigation sync (ADAPT-10 scheduling).
///
/// Every entity carrying exactly one of [`ListDetailScaffold`],
/// [`SupportingPaneScaffold`], or [`FeedScaffold`] is a canonical
/// scaffold (an entity carrying several resolves as list/detail
/// first — hosts attach one).
///
/// The pattern resolves from the scaffold entity's own measured size
/// when it has one, else the nearest component context, else the
/// viewport resource; scaffolds with none of those are skipped
/// silently (headless hosts may apply the pure resolves manually).
///
/// Writes are equality-guarded: unchanged layouts touch no `Node`,
/// state, or guard components.
#[allow(
    clippy::too_many_arguments,
    reason = "system functions take their ECS params as separate arguments; the count mirrors the navigation sync"
)]
pub fn sync_canonical_scaffolds_system(
    viewport: Option<Res<Md3ViewportContext>>,
    contexts: Query<&Md3ViewportContextComponent>,
    parents: Query<&ChildOf>,
    computed: Query<&ComputedNode>,
    pane_markers: Query<(Entity, &Md3CanonicalPane)>,
    mut pane_nodes: Query<&mut Node>,
    scopes: Query<&PopScope>,
    mut blockers: Query<&mut BlockSemanticsNode>,
    focusables: Query<Entity, With<TabIndex>>,
    mut input_focus: Option<ResMut<InputFocus>>,
    scaffolds: Query<(
        Entity,
        Option<&ListDetailScaffold>,
        Option<&SupportingPaneScaffold>,
        Option<&FeedScaffold>,
        Option<&Md3CanonicalScaffoldState>,
        Option<&Md3DetailArguments>,
    )>,
    mut commands: Commands,
) {
    let plans = plan_canonical_scaffolds(
        viewport,
        &contexts,
        &parents,
        &computed,
        &pane_markers,
        &pane_nodes,
        &scopes,
        &scaffolds,
    );
    apply_canonical_plans(
        plans,
        &mut pane_nodes,
        &mut blockers,
        &focusables,
        &parents,
        &mut input_focus,
        &mut commands,
    );
}

/// Builds the sync plan for every canonical scaffold.
///
/// This read-only pass discovers pane hosts from `Md3CanonicalPane`
/// markers, resolves each scaffold's layout and context, and prefers
/// recorded or adopted hosts over discovered ones when they still
/// exist as `Node`s.
///
/// Each plan also carries the resolved visibility, the detail
/// arguments to cache, and whether the secondary pane already has a
/// `PopScope`.
#[allow(
    clippy::too_many_arguments,
    reason = "the read-only planning pass borrows the same ECS params the system owns"
)]
fn plan_canonical_scaffolds(
    viewport: Option<Res<Md3ViewportContext>>,
    contexts: &Query<&Md3ViewportContextComponent>,
    parents: &Query<&ChildOf>,
    computed: &Query<&ComputedNode>,
    pane_markers: &Query<(Entity, &Md3CanonicalPane)>,
    pane_nodes: &Query<&mut Node>,
    scopes: &Query<&PopScope>,
    scaffolds: &Query<(
        Entity,
        Option<&ListDetailScaffold>,
        Option<&SupportingPaneScaffold>,
        Option<&FeedScaffold>,
        Option<&Md3CanonicalScaffoldState>,
        Option<&Md3DetailArguments>,
    )>,
) -> Vec<PlannedCanonical> {
    // Discovered hosts (marker-owned) by scaffold and role.
    let mut discovered: HashMap<Entity, [Option<Entity>; 3]> = HashMap::new();
    for (host, marker) in pane_markers.iter() {
        let entry = discovered.entry(marker.scaffold()).or_default();
        entry[marker.role().index()] = Some(host);
    }

    // First pass (read-only): plan per scaffold.
    let mut plans: Vec<PlannedCanonical> = Vec::new();
    for (entity, list_detail, supporting, feed, state, arguments) in scaffolds.iter() {
        let kind = if list_detail.is_some() {
            CanonicalKind::ListDetail
        } else if supporting.is_some() {
            CanonicalKind::Supporting
        } else if feed.is_some() {
            CanonicalKind::Feed
        } else {
            continue;
        };
        let base_context = nearest_viewport_context(entity, contexts, parents)
            .or_else(|| viewport.as_deref().cloned());
        let Some(context) = measured_pane_context(entity, computed, base_context) else {
            continue;
        };
        let (resolved, breakpoint) = resolve_kind(
            kind,
            list_detail.copied(),
            supporting.copied(),
            feed.copied(),
            &context,
        );
        let previous = state.cloned();
        let recorded = previous
            .as_ref()
            .map_or([None, None, None], |state| state.panes);
        let found = discovered.get(&entity).copied().unwrap_or_default();
        let mut panes: [Option<Entity>; 3] = [None, None, None];
        let mut pane_marked = [false, false, false];
        for role in Md3PaneRole::ALL {
            let index = role.index();
            // Recorded/adopted hosts win over discovered ones; either
            // must still exist as a UI node to be toggled.
            let candidate = recorded[index]
                .filter(|host| pane_nodes.contains(*host))
                .or_else(|| found[index].filter(|host| pane_nodes.contains(*host)));
            panes[index] = candidate;
            pane_marked[index] = candidate.is_some_and(|host| found[index] == Some(host));
        }
        let secondary = panes[Md3PaneRole::Secondary.index()];
        plans.push(PlannedCanonical {
            entity,
            resolved,
            breakpoint,
            previous,
            panes,
            pane_marked,
            detail_arguments: arguments
                .cloned()
                .or_else(|| state.and_then(|state| state.cached_detail_arguments.clone())),
            secondary_pop_scope: secondary.is_some_and(|host| scopes.get(host).is_ok()),
        });
    }

    plans
}

/// Applies the planned canonical scaffold layouts.
///
/// For each managed pane role, this marks or spawns the host, toggles
/// its `Display` (or rewrites the feed grid tracks and gap), wires
/// the nested detail `PopScope` and semantics block, and lands focus
/// on the visible pane.
///
/// It then inserts the new `Md3CanonicalScaffoldState` when it
/// differs from the previous state. `Node` and state writes are
/// equality-guarded, so unchanged layouts stay untouched.
#[allow(
    clippy::too_many_arguments,
    reason = "the applying pass mutates the node/blocker queries the system owns"
)]
fn apply_canonical_plans(
    plans: Vec<PlannedCanonical>,
    pane_nodes: &mut Query<&mut Node>,
    blockers: &mut Query<&mut BlockSemanticsNode>,
    focusables: &Query<Entity, With<TabIndex>>,
    parents: &Query<&ChildOf>,
    input_focus: &mut Option<ResMut<InputFocus>>,
    commands: &mut Commands,
) {
    // Command buffers keep this borrow-free apart from the deliberate
    // `Node`/`BlockSemanticsNode` writes.
    // apart from the deliberate `Node`/`BlockSemanticsNode` writes.
    for plan in plans {
        let nested_detail_top = plan.resolved.mode == Md3CanonicalLayoutMode::Nested
            && plan.resolved.visible[Md3PaneRole::Secondary.index()];
        let mut panes = plan.panes;
        for role in Md3PaneRole::ALL
            .iter()
            .copied()
            .take(plan.resolved.managed_roles)
        {
            let index = role.index();
            let visible = plan.resolved.visible[index];
            match panes[index] {
                Some(host) => {
                    if !plan.pane_marked[index] {
                        commands
                            .entity(host)
                            .insert(Md3CanonicalPane::new(plan.entity, role));
                    }
                    if let Ok(mut node) = pane_nodes.get_mut(host) {
                        if plan.resolved.feed_columns > 0 && role == Md3PaneRole::Primary {
                            // ADAPT-28: equality-guarded writes so an
                            // unchanged layout never dirties the pane
                            // `Node` (the module's read-only policy).
                            let tracks = vec![feed_track(plan.resolved.feed_columns)];
                            let gap = Val::Px(plan.resolved.feed_spacing_dp);
                            if node.display != Display::Grid {
                                node.display = Display::Grid;
                            }
                            if node.grid_template_columns != tracks {
                                node.grid_template_columns = tracks;
                            }
                            if node.column_gap != gap {
                                node.column_gap = gap;
                            }
                        } else {
                            let display = if visible {
                                Display::Flex
                            } else {
                                Display::None
                            };
                            if node.display != display {
                                node.display = display;
                            }
                        }
                    }
                }
                None => {
                    if let Some(host) = spawn_pane_host(&plan, role, nested_detail_top, commands) {
                        panes[index] = Some(host);
                    }
                }
            }
        }

        if let Some(detail) = panes[Md3PaneRole::Secondary.index()] {
            sync_detail_route_wiring(&plan, detail, nested_detail_top, blockers, commands);
        }

        land_focus_on_visible_pane(&plan, panes, input_focus, parents, focusables);

        let next = Md3CanonicalScaffoldState {
            mode: plan.resolved.mode,
            focused_pane: plan.resolved.focused_pane,
            panes,
            visible: plan.resolved.visible,
            breakpoint: Some(plan.breakpoint),
            feed_columns: plan.resolved.feed_columns,
            feed_column_width_dp: plan.resolved.feed_column_width_dp,
            supporting_as_sheet: plan.resolved.supporting_as_sheet,
            cached_detail_arguments: plan.detail_arguments.clone(),
        };
        if plan.previous.as_ref() != Some(&next) {
            commands.entity(plan.entity).insert(next);
        }
    }
}

/// Completes a detail pop (`PopScope` back).
///
/// A `PopInvoked` with `did_pop` set on a canonical detail pane
/// clears the owner's detail selection and tracked focus (Flutter:
/// `focus = _Focus.master`, `about.dart:1458-1462`). The cached
/// detail arguments intentionally survive — Flutter keeps
/// `_cachedDetailArguments` for the next lateral rebuild
/// (`:1366,1467`). A vetoed pop (`did_pop: false`) changes nothing.
///
/// Registered by `Md3CorePlugin`; hosts registering
/// [`sync_canonical_scaffolds_system`] standalone add it with
/// `app.add_observer(on_md3_detail_pop_invoked)`.
pub fn on_md3_detail_pop_invoked(
    invoked: On<PopInvoked>,
    panes: Query<&Md3CanonicalPane>,
    mut scaffolds: Query<&mut ListDetailScaffold>,
    mut states: Query<&mut Md3CanonicalScaffoldState>,
) {
    if !invoked.did_pop {
        return;
    }
    let Ok(pane) = panes.get(invoked.entity) else {
        return;
    };
    if pane.role() != Md3PaneRole::Secondary {
        return;
    }
    let scaffold = pane.scaffold();
    if let Ok(mut list_detail) = scaffolds.get_mut(scaffold) {
        list_detail.clear_detail();
    }
    if let Ok(mut state) = states.get_mut(scaffold) {
        state.focused_pane = Md3PaneRole::Primary;
    }
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    reason = "WP-27-3 runtime regressions: entity/state lookups are hard test failures, not production panics"
)]
mod tests {
    use super::{
        Md3CanonicalLayoutMode, Md3CanonicalPane, Md3CanonicalScaffoldState, Md3DetailArguments,
        Md3PaneRole, on_md3_detail_pop_invoked, request_canonical_detail_pop,
        sync_canonical_scaffolds_system,
    };
    use crate::adaptive::{FeedScaffold, ListDetailScaffold, SupportingPaneScaffold};
    use crate::foundations::breakpoints::Md3ViewportContext;
    use bevy::app::{App, Update};
    use bevy::ecs::entity::Entity;
    use bevy::ecs::query::Changed;
    use bevy::ecs::schedule::IntoScheduleConfigs;
    use bevy::ecs::system::{Query, ResMut};
    use bevy::input_focus::tab_navigation::TabIndex;
    use bevy::input_focus::{FocusCause, InputFocus};
    use bevy::ui::{Display, Node, RepeatedGridTrack, Val};
    use bevy_ui_foundation::{AppInteractionUiExt, BlockSemanticsNode, PopInvoked, PopScope};

    const COMPACT: f32 = 400.0;
    const WIDE: f32 = 1000.0;

    fn test_app(width_dp: f32) -> (App, Entity) {
        let mut app = App::new();
        app.init_resource::<InputFocus>();
        app.insert_resource(Md3ViewportContext::new(width_dp, 800.0));
        app.add_observer(on_md3_detail_pop_invoked);
        let _ = app.register_interaction_primitives();
        app.add_systems(Update, sync_canonical_scaffolds_system);
        let scaffold = app
            .world_mut()
            .spawn((ListDetailScaffold::new(), Node::default()))
            .id();
        (app, scaffold)
    }

    fn state_of(app: &App, scaffold: Entity) -> Md3CanonicalScaffoldState {
        app.world()
            .get::<Md3CanonicalScaffoldState>(scaffold)
            .cloned()
            .unwrap_or_default()
    }

    fn display_of(app: &App, entity: Entity) -> Display {
        app.world()
            .get::<Node>(entity)
            .map_or(Display::None, |node| node.display)
    }

    fn set_width(app: &mut App, width_dp: f32) {
        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .update_from_size(width_dp, 800.0);
    }

    /// Spawns a tab-focusable button under `parent` and returns it.
    fn button_under(app: &mut App, parent: Entity) -> Entity {
        let mut commands = app.world_mut().commands();
        let button = commands.spawn((Node::default(), TabIndex(0))).id();
        commands.entity(parent).add_child(button);
        app.world_mut().flush();
        button
    }

    #[test]
    fn list_detail_sync_spawns_hosts_and_toggles_display_across_relayout() {
        let (mut app, scaffold) = test_app(COMPACT);
        app.update();
        let state = state_of(&app, scaffold);
        let list = state.pane(Md3PaneRole::Primary).expect("list host");
        let detail = state.pane(Md3PaneRole::Secondary).expect("detail host");
        assert_eq!(state.mode(), Md3CanonicalLayoutMode::Nested);
        assert_eq!(display_of(&app, list), Display::Flex);
        assert_eq!(display_of(&app, detail), Display::None);
        assert_eq!(
            app.world().get::<Md3CanonicalPane>(detail).copied(),
            Some(Md3CanonicalPane::new(scaffold, Md3PaneRole::Secondary))
        );

        // Open the detail (compact): panes swap visibility, the host
        // entities are the same ones, and the detail route gains its
        // PopScope + semantics block.
        app.world_mut()
            .entity_mut(scaffold)
            .get_mut::<ListDetailScaffold>()
            .expect("scaffold")
            .select_detail();
        app.world_mut()
            .entity_mut(scaffold)
            .insert(Md3DetailArguments::new(42_u32));
        app.update();
        let state = state_of(&app, scaffold);
        assert_eq!(state.pane(Md3PaneRole::Primary), Some(list));
        assert_eq!(state.pane(Md3PaneRole::Secondary), Some(detail));
        assert_eq!(display_of(&app, list), Display::None);
        assert_eq!(display_of(&app, detail), Display::Flex);
        assert_eq!(state.focused_pane(), Md3PaneRole::Secondary);
        assert!(
            app.world().get::<PopScope>(detail).is_some(),
            "nested detail route carries PopScope"
        );
        assert_eq!(
            app.world()
                .get::<BlockSemanticsNode>(detail)
                .map(|blocker| blocker.blocking),
            Some(true),
            "nested detail route blocks the master semantics"
        );

        // Widen to lateral: both panes show, the route wiring lifts,
        // entities and cached arguments survive the relayout.
        set_width(&mut app, WIDE);
        app.update();
        let state = state_of(&app, scaffold);
        assert_eq!(state.mode(), Md3CanonicalLayoutMode::Lateral);
        assert_eq!(state.pane(Md3PaneRole::Primary), Some(list));
        assert_eq!(state.pane(Md3PaneRole::Secondary), Some(detail));
        assert_eq!(display_of(&app, list), Display::Flex);
        assert_eq!(display_of(&app, detail), Display::Flex);
        assert!(
            app.world().get::<PopScope>(detail).is_none(),
            "lateral detail has no pop route"
        );
        assert_eq!(
            app.world()
                .get::<BlockSemanticsNode>(detail)
                .map(|blocker| blocker.blocking),
            Some(false),
            "lateral detail does not block semantics"
        );
        assert_eq!(
            state
                .cached_detail_arguments()
                .and_then(|args| args.downcast_ref::<u32>()),
            Some(&42),
            "detail arguments survive the relayout"
        );

        // Shrink back: the same hosts toggle again, arguments intact.
        set_width(&mut app, COMPACT);
        app.update();
        let state = state_of(&app, scaffold);
        assert_eq!(state.pane(Md3PaneRole::Secondary), Some(detail));
        assert_eq!(display_of(&app, detail), Display::Flex);
        assert_eq!(
            state
                .cached_detail_arguments()
                .and_then(|args| args.downcast_ref::<u32>()),
            Some(&42)
        );
    }

    #[test]
    fn pop_scope_back_pops_the_detail_and_veto_keeps_it() {
        let (mut app, scaffold) = test_app(COMPACT);
        app.update();
        let detail = state_of(&app, scaffold)
            .pane(Md3PaneRole::Secondary)
            .expect("detail host");
        app.world_mut()
            .entity_mut(scaffold)
            .get_mut::<ListDetailScaffold>()
            .expect("scaffold")
            .select_detail();
        app.update();
        assert_eq!(display_of(&app, detail), Display::Flex);

        // Veto: a host PopScope(false) survives sync passes and the
        // pop request reports did_pop=false — detail stays open.
        app.world_mut()
            .entity_mut(detail)
            .insert(PopScope::new().can_pop(false));
        app.update();
        request_pop_through(&mut app, detail);
        assert!(
            app.world()
                .get::<ListDetailScaffold>(scaffold)
                .is_some_and(|s| s.detail_selected),
            "vetoed pop keeps the detail selected"
        );
        assert_eq!(display_of(&app, detail), Display::Flex);

        // Allow: PopScope(true) pops the detail route — selection
        // clears, tracked focus returns to master, list shows again,
        // cached arguments remain for the next lateral rebuild.
        app.world_mut().entity_mut(detail).insert(PopScope::new());
        app.world_mut()
            .entity_mut(scaffold)
            .insert(Md3DetailArguments::new("item-7".to_owned()));
        app.update();
        request_pop_through(&mut app, detail);
        let list_detail = app
            .world()
            .get::<ListDetailScaffold>(scaffold)
            .copied()
            .unwrap_or_default();
        assert!(!list_detail.detail_selected, "pop cleared the selection");
        let state = state_of(&app, scaffold);
        assert_eq!(state.focused_pane(), Md3PaneRole::Primary);
        assert_eq!(
            state
                .cached_detail_arguments()
                .and_then(|args| args.downcast_ref::<String>())
                .map(String::as_str),
            Some("item-7"),
            "cached arguments survive the pop"
        );
        let list = state.pane(Md3PaneRole::Primary).expect("list host");
        assert_eq!(display_of(&app, list), Display::Flex);
        assert_eq!(display_of(&app, detail), Display::None);
    }

    fn request_pop_through(app: &mut App, detail: Entity) {
        {
            let mut commands = app.world_mut().commands();
            request_canonical_detail_pop(&mut commands, detail);
        }
        app.world_mut().flush();
        app.update();
    }

    #[test]
    fn focus_lands_on_the_visible_pane_when_relayout_hides_its_holder() {
        let (mut app, scaffold) = test_app(COMPACT);
        app.update();
        let state = state_of(&app, scaffold);
        let list = state.pane(Md3PaneRole::Primary).expect("list host");
        let detail = state.pane(Md3PaneRole::Secondary).expect("detail host");
        let list_button = button_under(&mut app, list);
        let detail_button = button_under(&mut app, detail);
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(list_button, FocusCause::Navigated);

        // Open the detail: the list pane hides, focus must land on
        // the detail pane's focusable.
        app.world_mut()
            .entity_mut(scaffold)
            .get_mut::<ListDetailScaffold>()
            .expect("scaffold")
            .select_detail();
        app.update();
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(detail_button),
            "focus landed on the visible detail pane"
        );

        // Focus outside the scaffold is never stolen by a relayout.
        let outside = app.world_mut().spawn_empty().id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(outside, FocusCause::Navigated);
        set_width(&mut app, COMPACT);
        app.world_mut()
            .entity_mut(scaffold)
            .get_mut::<ListDetailScaffold>()
            .expect("scaffold")
            .clear_detail();
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(outside));
    }

    #[test]
    fn supporting_pane_sync_docks_and_sheets_with_the_resolve() {
        let mut app = App::new();
        app.insert_resource(Md3ViewportContext::new(COMPACT, 800.0));
        app.add_systems(Update, sync_canonical_scaffolds_system);
        let scaffold = app
            .world_mut()
            .spawn((
                SupportingPaneScaffold::with_supporting_open(true),
                Node::default(),
            ))
            .id();
        app.update();
        let state = state_of(&app, scaffold);
        let main = state.pane(Md3PaneRole::Primary).expect("main host");
        let supporting = state.pane(Md3PaneRole::Secondary).expect("supporting host");
        assert!(
            state.supporting_as_sheet(),
            "compact open resolves as sheet"
        );
        assert_eq!(display_of(&app, main), Display::Flex);
        assert_eq!(display_of(&app, supporting), Display::None);

        set_width(&mut app, WIDE);
        app.update();
        let state = state_of(&app, scaffold);
        assert_eq!(state.pane(Md3PaneRole::Secondary), Some(supporting));
        assert!(!state.supporting_as_sheet());
        assert_eq!(display_of(&app, supporting), Display::Flex);
        assert_eq!(state.focused_pane(), Md3PaneRole::Secondary);
    }

    #[test]
    fn feed_sync_spawns_one_grid_host_and_retemplates_columns() {
        let mut app = App::new();
        app.insert_resource(Md3ViewportContext::new(COMPACT, 800.0));
        app.add_systems(Update, sync_canonical_scaffolds_system);
        let scaffold = app
            .world_mut()
            .spawn((FeedScaffold::new().with_spacing(16.0), Node::default()))
            .id();
        app.update();
        let state = state_of(&app, scaffold);
        let grid = state.pane(Md3PaneRole::Primary).expect("feed host");
        assert_eq!(state.feed_columns(), 1);
        let node = app.world().get::<Node>(grid).cloned().unwrap_or_default();
        assert_eq!(node.display, Display::Grid);
        assert_eq!(
            node.grid_template_columns,
            vec![RepeatedGridTrack::flex(1, 1.0)]
        );

        // 1000 dp / expanded resolves two columns on the same host.
        set_width(&mut app, WIDE);
        app.update();
        let state = state_of(&app, scaffold);
        assert_eq!(state.pane(Md3PaneRole::Primary), Some(grid));
        assert_eq!(state.feed_columns(), 2);
        let node = app.world().get::<Node>(grid).cloned().unwrap_or_default();
        assert_eq!(
            node.grid_template_columns,
            vec![RepeatedGridTrack::flex(2, 1.0)]
        );
        assert_eq!(node.column_gap, Val::Px(16.0));
        assert!((state.feed_column_width_dp() - (1000.0 - 16.0) / 2.0).abs() < 0.01);

        // Extra-large: three columns, still the same host entity.
        set_width(&mut app, 1700.0);
        app.update();
        let state = state_of(&app, scaffold);
        assert_eq!(state.pane(Md3PaneRole::Primary), Some(grid));
        assert_eq!(state.feed_columns(), 3);
        let node = app.world().get::<Node>(grid).cloned().unwrap_or_default();
        assert_eq!(
            node.grid_template_columns,
            vec![RepeatedGridTrack::flex(3, 1.0)]
        );
    }

    #[test]
    fn adopted_panes_are_preserved_and_only_display_is_toggled() {
        let mut app = App::new();
        app.insert_resource(Md3ViewportContext::new(COMPACT, 800.0));
        app.add_systems(Update, sync_canonical_scaffolds_system);
        let scaffold = app.world_mut().spawn(Node::default()).id();
        let (list, detail) = {
            let mut commands = app.world_mut().commands();
            let mut pair = (Entity::PLACEHOLDER, Entity::PLACEHOLDER);
            commands.entity(scaffold).with_children(|parent| {
                pair.0 = parent
                    .spawn(Node {
                        width: Val::Px(320.0),
                        ..Node::default()
                    })
                    .id();
                pair.1 = parent.spawn(Node::default()).id();
            });
            app.world_mut().flush();
            pair
        };
        app.world_mut().entity_mut(scaffold).insert((
            ListDetailScaffold::with_detail(true),
            Md3CanonicalScaffoldState::with_panes(Some(list), Some(detail)),
        ));
        app.update();
        let state = state_of(&app, scaffold);
        assert_eq!(state.pane(Md3PaneRole::Primary), Some(list));
        assert_eq!(state.pane(Md3PaneRole::Secondary), Some(detail));
        // Compact + selected: list hidden, authored width untouched.
        let list_node = app.world().get::<Node>(list).cloned().unwrap_or_default();
        assert_eq!(list_node.display, Display::None);
        assert_eq!(list_node.width, Val::Px(320.0));
        assert_eq!(
            app.world().get::<Md3CanonicalPane>(list).copied(),
            Some(Md3CanonicalPane::new(scaffold, Md3PaneRole::Primary)),
            "adopted pane gains the marker"
        );
    }

    #[test]
    fn detail_arguments_cache_without_selection_like_set_initial_page() {
        // `setInitialDetailPage` caches only: no selection, focus
        // stays on master, args are there for the lateral rebuild.
        let (mut app, scaffold) = test_app(WIDE);
        app.world_mut()
            .entity_mut(scaffold)
            .insert(Md3DetailArguments::new(7_u16));
        app.update();
        let state = state_of(&app, scaffold);
        assert_eq!(state.focused_pane(), Md3PaneRole::Primary);
        assert_eq!(
            state
                .cached_detail_arguments()
                .and_then(|args| args.downcast_ref::<u16>()),
            Some(&7)
        );
        set_width(&mut app, COMPACT);
        app.update();
        let state = state_of(&app, scaffold);
        assert_eq!(
            state
                .cached_detail_arguments()
                .and_then(|args| args.downcast_ref::<u16>()),
            Some(&7),
            "initial arguments survive lateral -> nested"
        );
    }

    #[test]
    fn pop_observer_ignores_non_detail_and_vetoed_invocations() {
        // Direct PopInvoked delivery (bypassing the foundation pop
        // resolution): only a did_pop on the detail pane clears.
        let (mut app, scaffold) = test_app(COMPACT);
        app.update();
        let state = state_of(&app, scaffold);
        let list = state.pane(Md3PaneRole::Primary).expect("list host");
        let detail = state.pane(Md3PaneRole::Secondary).expect("detail host");
        app.world_mut()
            .entity_mut(scaffold)
            .get_mut::<ListDetailScaffold>()
            .expect("scaffold")
            .select_detail();
        app.update();

        trigger_pop(&mut app, detail, false);
        assert!(
            app.world()
                .get::<ListDetailScaffold>(scaffold)
                .is_some_and(|s| s.detail_selected),
            "vetoed invocation leaves the selection"
        );
        trigger_pop(&mut app, list, true);
        assert!(
            app.world()
                .get::<ListDetailScaffold>(scaffold)
                .is_some_and(|s| s.detail_selected),
            "a pop on the master pane is not a detail pop"
        );
        trigger_pop(&mut app, detail, true);
        assert!(
            !app.world()
                .get::<ListDetailScaffold>(scaffold)
                .is_some_and(|s| s.detail_selected),
            "detail pop_invoked clears the selection"
        );
    }

    fn trigger_pop(world_app: &mut App, entity: Entity, did_pop: bool) {
        {
            let mut commands = world_app.world_mut().commands();
            commands.trigger(PopInvoked {
                entity,
                did_pop,
                result: None,
            });
        }
        world_app.world_mut().flush();
    }

    #[derive(bevy::ecs::resource::Resource, Default)]
    struct ChangedNodeLog(Vec<Entity>);

    fn record_changed_nodes(
        changed: Query<Entity, Changed<Node>>,
        mut log: ResMut<ChangedNodeLog>,
    ) {
        log.0 = changed.iter().collect();
    }

    #[test]
    fn canonical_sync_touches_no_node_when_the_layout_is_unchanged() {
        // ADAPT-28: the apply pass must not dirty pane `Node`s on a
        // steady frame — the module docs promise unchanged layouts touch
        // no `Node` (display/grid/column_gap writes are equality-guarded).
        let mut app = App::new();
        app.init_resource::<InputFocus>();
        app.insert_resource(Md3ViewportContext::new(WIDE, 800.0));
        app.init_resource::<ChangedNodeLog>();
        app.add_systems(
            Update,
            (sync_canonical_scaffolds_system, record_changed_nodes).chain(),
        );
        let scaffold = app
            .world_mut()
            .spawn((ListDetailScaffold::new(), Node::default()))
            .id();
        app.update();
        let state = state_of(&app, scaffold);
        let list = state.pane(Md3PaneRole::Primary).expect("list host");
        assert!(
            app.world().resource::<ChangedNodeLog>().0.contains(&list),
            "spawn frame writes the pane host"
        );

        app.update();
        assert!(
            app.world().resource::<ChangedNodeLog>().0.is_empty(),
            "steady frame must leave every Node untouched"
        );
        app.update();
        assert!(
            app.world().resource::<ChangedNodeLog>().0.is_empty(),
            "subsequent frames stay clean"
        );
    }
}
