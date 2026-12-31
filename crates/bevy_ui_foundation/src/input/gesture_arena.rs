//! Gesture arena (ArenaLight): one winner per pointer across recognizer
//! families and nested surfaces.
//!
//! Flutter resolves competing recognizers in a `GestureArenaManager`
//! (`gestures/arena.dart:117-179`): every recognizer in the hit-test path
//! joins the arena for its pointer when the pointer goes down, the arena
//! closes after the down dispatch, explicit accepts (a drag crossing its
//! slop, a long press reaching its deadline) win immediately, rejects
//! remove members, a hold (the double-tap recognizer waiting out
//! `kDoubleTapTimeout`, `gestures/multitap.dart:330`) delays the sweep,
//! and the sweep at pointer-up gives the win to the first remaining
//! member. Exactly one member accepts per pointer; everyone else is
//! rejected (`gestures/arena.dart:157-179,226-292`).
//!
//! This module is the ECS adaptation of that manager. Transport stays
//! Bevy's: recognizer observers report candidate/accept/reject to the
//! [`GestureArenaState`] resource instead of firing their terminal
//! callbacks unconditionally, and a winning recognizer calls
//! `On::propagate(false)` on the Bevy pointer event so ancestors (and
//! with them enclosing scroll views) stop receiving that sample. The
//! existing per-surface state machines in `gesture_core`,
//! `gesture_pending`, `gesture_drag`, and `scale_gesture` keep their
//! timing/slop behavior; the arena only arbitrates *which* family's
//! callbacks may fire.
//!
//! `ArenaLight` deviations from Flutter, all deliberate:
//!
//! * Resolution is synchronous inside the accepting observer (Bevy
//!   dispatches a pointer event to descendants before ancestors, so the
//!   hit-test order Flutter relies on is the observer order). The
//!   open/close phases of `arena.dart` are modelled in the pure state
//!   machine ([`GestureArenaState::close`]) but observers resolve
//!   explicit accepts immediately, recording an eager winner while the
//!   arena is still open.
//! * Membership is descendant-first by construction: members are inserted
//!   sorted by hierarchy depth (deeper surfaces first), so the sweep's
//!   first tap-family member is the innermost surface even when Bevy's
//!   picking backend delivers press/release events to hovered entities
//!   in hash order rather than hit-test order.
//! * Secondary/tertiary taps join as button-keyed tap members
//!   (WP-27-1/GEST-12): Flutter's single `TapGestureRecognizer` handles
//!   all three buttons (`gestures/tap.dart`), gating each button on
//!   callback presence in `isPointerAllowed`. Here a secondary (right)
//!   press joins [`GestureArenaKind::SecondaryTap`] and a tertiary
//!   (middle) press joins [`GestureArenaKind::TertiaryTap`] — only when
//!   that button has callbacks — so a non-primary press competes in the
//!   same per-pointer arena (nested surfaces sweep-resolve to the
//!   deepest tap-family member) instead of firing unconditionally.
//! * Scroll views *are* members (WP-25-9/GEST-12), per axis since
//!   WP-27-1: Flutter's `Scrollable` builds a
//!   `VerticalDragGestureRecognizer` for a vertical viewport and a
//!   `HorizontalDragGestureRecognizer` for a horizontal one
//!   (`widgets/scrollable.dart`, `_gestureRecognizers`), so the scroll
//!   root joins as [`GestureArenaKind::VerticalScrollDrag`] or
//!   [`GestureArenaKind::HorizontalScrollDrag`] matching its axis (a
//!   [`crate::scroll::ScrollAxis::Both`] view keeps the aggregated
//!   pan-like [`GestureArenaKind::ScrollDrag`] member). The root accepts
//!   at its own axis-filtered slop break through
//!   [`GestureArenaState::resolve_accepted`], so axis competition (a
//!   vertical child drag against horizontal scrolling) is decided by
//!   which axis-keyed member exists and accepts — not by slop timing
//!   alone — and the loser neither scrolls nor flings.
//! * [`ArenaMode::Team`] groups the listed kinds of one surface: an
//!   accept by any grouped kind resolves the arena for the whole surface
//!   (the first listed kind is the captain and receives the winner
//!   credit, mirroring `GestureArenaTeam.captain` in
//!   `gestures/team.dart:139-162`), while the accepting kind's own
//!   callbacks are the ones that fire.

use super::gesture_types::GestureCallbacks;
use super::scale_gesture::scale_family_active;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EventKey;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::ecs::world::World;
use bevy::picking::pointer::PointerId;
use bevy::platform::collections::HashMap;

/// One recognizer family competing in a [`GestureArenaState`] arena.
///
/// Mirrors the recognizers `GestureDetector` builds for its callbacks
/// (`widgets/gesture_detector.dart`, recognizers are added in tap,
/// double-tap, long-press, drag/pan, scale order).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum GestureArenaKind {
    /// `TapGestureRecognizer`: wins by sweep at pointer-up when still a
    /// member (Flutter's tap recognizer never self-resolves on up; the
    /// arena sweep in `gestures/arena.dart:157-179` picks it).
    #[default]
    Tap,
    /// Secondary-button (right) variant of `TapGestureRecognizer`
    /// (Flutter's `onSecondaryTap*`, `gestures/tap.dart`): a non-primary
    /// press joins this button-keyed member (only when a secondary
    /// callback is registered, mirroring `isPointerAllowed`) and it
    /// competes in the same per-pointer arena, sweeping at
    /// secondary release/click like the primary tap (WP-27-1/GEST-12).
    SecondaryTap,
    /// Tertiary-button (middle) variant of `TapGestureRecognizer`
    /// (Flutter's `onTertiaryTap*`, `gestures/tap.dart`): the
    /// middle-button counterpart of [`Self::SecondaryTap`], joined at a
    /// tertiary press when a tertiary callback is registered.
    TertiaryTap,
    /// `DoubleTapGestureRecognizer`: holds the arena after the first tap
    /// (`gestures/multitap.dart:330`) and accepts on the second tap.
    DoubleTap,
    /// `LongPressGestureRecognizer`: accepts at its deadline
    /// (`kLongPressTimeout`, `gestures/constants.dart:29`).
    LongPress,
    /// Vertical drag recognizer (`onVerticalDrag*`): accepts past the
    /// hit slop on axis-filtered vertical travel only (Flutter's
    /// `VerticalDragGestureRecognizer`, `gestures/monodrag.dart`).
    VerticalDrag,
    /// Horizontal drag recognizer (`onHorizontalDrag*`): accepts past
    /// the hit slop on axis-filtered horizontal travel only (Flutter's
    /// `HorizontalDragGestureRecognizer`, `gestures/monodrag.dart`).
    HorizontalDrag,
    /// Generic drag recognizer (`onDrag*`): accepts past the hit slop.
    Drag,
    /// Pan recognizer (`onPan*`): accepts past the pan slop.
    Pan,
    /// `ScaleGestureRecognizer`: accepts past the scale slop or the
    /// 1.05 span-ratio band (`gestures/scale.dart:740-755`).
    Scale,
    /// A scrollable's drag recognizer (Flutter builds it per scroll
    /// axis in `ScrollableState._gestureRecognizers`,
    /// `widgets/scrollable.dart`): joins at press on the scroll root
    /// and accepts at the view's slop break (WP-25-9/GEST-12). Kept
    /// distinct from the surface families above so a root carrying
    /// both a `GestureDetector` drag and its own scroll drag (or a
    /// sliver root) competes with two identifiable members. Since
    /// WP-27-1 single-axis views join with the axis-specific
    /// [`Self::VerticalScrollDrag`] / [`Self::HorizontalScrollDrag`]
    /// members; this aggregated kind remains for `Both`-axis views
    /// (pan-slop break on either axis).
    ScrollDrag,
    /// Vertical scrollable's drag recognizer (Flutter's
    /// `VerticalDragGestureRecognizer` built by `Scrollable` for a
    /// vertical viewport, `widgets/scrollable.dart`): the scroll root
    /// joins with this axis-keyed member at press and accepts past
    /// its hit slop on axis-filtered vertical travel only
    /// (WP-27-1/GEST-12).
    VerticalScrollDrag,
    /// Horizontal scrollable's drag recognizer (Flutter's
    /// `HorizontalDragGestureRecognizer` built by `Scrollable` for a
    /// horizontal viewport): the horizontal counterpart of
    /// [`Self::VerticalScrollDrag`].
    HorizontalScrollDrag,
}

impl GestureArenaKind {
    /// Whether this kind participates in the tap sweep (the families the
    /// sweep at pointer-up can pick: the primary tap, its
    /// secondary/tertiary button-keyed variants, and double-tap).
    #[must_use]
    pub const fn is_tap_family(self) -> bool {
        matches!(
            self,
            Self::Tap | Self::SecondaryTap | Self::TertiaryTap | Self::DoubleTap
        )
    }

    /// Whether this kind is a scroll-root member (the aggregated
    /// `Both`-axis drag or one of the per-axis variants).
    #[must_use]
    pub const fn is_scroll_family(self) -> bool {
        matches!(
            self,
            Self::ScrollDrag | Self::VerticalScrollDrag | Self::HorizontalScrollDrag
        )
    }

    /// Resolution rank within one surface (the same-depth tie-break in
    /// [`GestureArenaState::add_member_at_depth`]): the order
    /// `GestureDetector` builds its recognizers in (the secondary and
    /// tertiary taps are the same tap recognizer's button variants, so
    /// they rank with the tap, ahead of double-tap).
    const fn resolution_order(self) -> u8 {
        match self {
            Self::Tap => 0,
            Self::SecondaryTap => 1,
            Self::TertiaryTap => 2,
            Self::DoubleTap => 3,
            Self::LongPress => 4,
            Self::VerticalDrag => 5,
            Self::HorizontalDrag => 6,
            Self::Drag => 7,
            Self::Pan => 8,
            Self::Scale => 9,
            Self::ScrollDrag => 10,
            Self::VerticalScrollDrag => 11,
            Self::HorizontalScrollDrag => 12,
        }
    }
}

/// How one surface's recognizers enter the arena; set with
/// `GestureDetector::arena_mode` / `InkWell::arena_mode` and spawned as a
/// component only when not [`ArenaMode::Exclusive`].
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ArenaMode {
    /// Each recognizer family competes on its own; the first explicit
    /// accept (or the tap sweep) wins and rejects the rest. This is
    /// Flutter's default for a plain `GestureDetector`.
    #[default]
    Exclusive,
    /// The surface claims the arena at pointer-press (Flutter's
    /// `EagerGestureRecognizer`, `gestures/eager.dart:19-30`, resolves
    /// accepted in `addAllowedPointer`), so ancestors and competing
    /// families lose before any slop is crossed.
    EagerWinner,
    /// The listed kinds compete as a team (Flutter's
    /// `GestureArenaTeam`, `gestures/team.dart:139-162`): an accept by
    /// any listed kind resolves the arena for this surface, and the
    /// first listed kind (the captain) receives the winner credit.
    Team(Vec<GestureArenaKind>),
}

impl ArenaMode {
    /// Whether this mode claims the arena eagerly at press.
    #[must_use]
    pub const fn is_eager(&self) -> bool {
        matches!(self, Self::EagerWinner)
    }

    /// The team captain for `kind`: the first listed kind when this mode
    /// is a [`ArenaMode::Team`] listing `kind`, else `None`.
    #[must_use]
    pub fn team_captain_for(&self, kind: GestureArenaKind) -> Option<GestureArenaKind> {
        match self {
            Self::Team(kinds) if kinds.contains(&kind) => kinds.first().copied(),
            _ => None,
        }
    }
}

/// The [`ArenaMode`] registered on `entity`, or the default
/// ([`ArenaMode::Exclusive`]) when the surface carries none — the
/// shared press-observer lookup (surfaces only spawn the component
/// when non-default, so absence means exclusive).
#[must_use]
pub(super) fn arena_mode_or_default(modes: &Query<&ArenaMode>, entity: Entity) -> ArenaMode {
    modes.get(entity).ok().cloned().unwrap_or_default()
}

/// One arena membership: `kind` of `entity`, inserted at hierarchy
/// `depth` (deeper surfaces sort first, matching Flutter's hit-test
/// order), optionally grouped in a team whose captain is
/// `team_captain`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureArenaMember {
    entity: Entity,
    kind: GestureArenaKind,
    depth: usize,
    team_captain: Option<GestureArenaKind>,
}

impl GestureArenaMember {
    /// Creates a member. Crate-private construction: hosts read members
    /// back through [`GestureArenaState`].
    pub(crate) const fn new(
        entity: Entity,
        kind: GestureArenaKind,
        depth: usize,
        team_captain: Option<GestureArenaKind>,
    ) -> Self {
        Self {
            entity,
            kind,
            depth,
            team_captain,
        }
    }

    /// The surface entity this member belongs to.
    #[must_use]
    pub const fn entity(&self) -> Entity {
        self.entity
    }

    /// The recognizer family of this member.
    #[must_use]
    pub const fn kind(&self) -> GestureArenaKind {
        self.kind
    }

    /// The team captain kind when this member competes in a team.
    #[must_use]
    pub const fn team_captain(&self) -> Option<GestureArenaKind> {
        self.team_captain
    }
}

/// Per-pointer arena state: the ordered members plus the resolution
/// bookkeeping of `gestures/arena.dart` (`eagerWinner`, `isHeld`,
/// `hasPendingSweep`).
#[derive(Debug)]
struct PointerArena {
    members: Vec<GestureArenaMember>,
    open: bool,
    eager_winner: Option<GestureArenaMember>,
    winner: Option<GestureArenaMember>,
    accepted_by: Option<GestureArenaMember>,
    held_by: Option<GestureArenaMember>,
    pending_sweep: bool,
    idle_frames: u32,
}

impl Default for PointerArena {
    fn default() -> Self {
        Self {
            members: Vec::new(),
            open: true,
            eager_winner: None,
            winner: None,
            accepted_by: None,
            held_by: None,
            pending_sweep: false,
            idle_frames: 0,
        }
    }
}

impl PointerArena {
    /// Creates an empty arena in the open state.
    fn new() -> Self {
        Self::default()
    }

    /// Resets the idle frame counter after arena activity, delaying the
    /// stale-arena reaping in [`update_gesture_arenas_system`].
    const fn touch(&mut self) {
        self.idle_frames = 0;
    }

    /// Finds the member for `(entity, kind)` when it joined this arena.
    fn find(&self, entity: Entity, kind: GestureArenaKind) -> Option<GestureArenaMember> {
        self.members
            .iter()
            .copied()
            .find(|member| member.entity == entity && member.kind == kind)
    }

    /// The member credited with the win for `member`: the team captain
    /// member of the same surface when the accepter competes in a team
    /// whose captain is present, else the accepter itself.
    fn credit(&self, member: GestureArenaMember) -> GestureArenaMember {
        member
            .team_captain
            .and_then(|captain| self.find(member.entity, captain))
            .unwrap_or(member)
    }

    /// Whether `(entity, kind)` may emit its terminal callbacks (the
    /// per-arena form of [`GestureArenaState::emission_allowed`]).
    fn emission_allowed(&self, entity: Entity, kind: GestureArenaKind) -> bool {
        let Some(member) = self.find(entity, kind) else {
            // Passive observer (no family callback, hence no member):
            // never gated by the arena.
            return true;
        };
        // Emission rights belong to the accepter. A team captain credited
        // with the win (`winner`) without accepting gains no callbacks.
        self.accepted_by.map_or_else(
            || {
                self.winner == Some(member)
                    || (self.winner.is_none() && self.eager_winner.is_none())
            },
            |accepter| accepter == member,
        )
    }
}

/// The gesture arena: one `PointerArena` per pointer id, mirroring
/// `GestureArenaManager`'s per-pointer map (`gestures/arena.dart:118`).
///
/// Registered by
/// [`crate::input::AppInteractionUiExt::register_interaction_primitives`]
/// next to [`super::gesture_core::GestureConfig`]; the recognizer
/// observers in this crate are its only writers in production. Resolved
/// arenas are replaced lazily by the next press for the same pointer
/// (see `add_member_at_depth`), and
/// [`update_gesture_arenas_system`] reaps empty/stale arenas so the map
/// stays bounded by live pointers.
#[derive(Resource, Debug, Default)]
pub struct GestureArenaState {
    arenas: HashMap<PointerId, PointerArena>,
}

impl GestureArenaState {
    /// Adds `member = (entity, kind)` at depth 0 to `pointer`'s arena,
    /// opening a fresh arena when the previous one for this pointer was
    /// already resolved (the next press after a settled gesture).
    pub fn add_member(&mut self, pointer: PointerId, entity: Entity, kind: GestureArenaKind) {
        self.add_member_at_depth(pointer, entity, kind, 0, None);
    }

    /// Adds a member at a hierarchy `depth`, keeping the list sorted
    /// descendant-first (deeper surfaces come earlier; same-depth
    /// members are ordered by kind — the surface's tap, double-tap,
    /// long-press, drag/pan, scale order — regardless of observer
    /// execution order, which Bevy dispatches in reverse registration
    /// order for same-entity press observers).
    ///
    /// Joining an arena that already has a winner starts a fresh arena
    /// for the pointer (a new press after the previous gesture
    /// settled); joining a held arena (a second tap during a double-tap
    /// hold) keeps the held members.
    pub(crate) fn add_member_at_depth(
        &mut self,
        pointer: PointerId,
        entity: Entity,
        kind: GestureArenaKind,
        depth: usize,
        team_captain: Option<GestureArenaKind>,
    ) {
        let arena = self.arenas.entry(pointer).or_default();
        if arena.winner.is_some() {
            *arena = PointerArena::new();
        }
        arena.touch();
        if arena.find(entity, kind).is_some() {
            return;
        }
        let member = GestureArenaMember::new(entity, kind, depth, team_captain);
        let position = arena
            .members
            .iter()
            .position(|existing| {
                existing.depth < depth
                    || (existing.depth == depth
                        && existing.kind.resolution_order() > kind.resolution_order())
            })
            .unwrap_or(arena.members.len());
        arena.members.insert(position, member);
    }

    /// Members of `pointer`'s arena in resolution order (empty when the
    /// pointer has no arena).
    #[must_use]
    pub fn members(&self, pointer: PointerId) -> &[GestureArenaMember] {
        self.arenas
            .get(&pointer)
            .map_or(&[], |arena| &arena.members)
    }

    /// The credited winner of `pointer`'s arena, once resolved.
    #[must_use]
    pub fn winner(&self, pointer: PointerId) -> Option<GestureArenaMember> {
        self.arenas.get(&pointer).and_then(|arena| arena.winner)
    }

    /// The member that accepted (for a team win this is the accepting
    /// kind, while [`Self::winner`] carries the captain credit).
    #[must_use]
    pub fn accepted_by(&self, pointer: PointerId) -> Option<GestureArenaMember> {
        self.arenas
            .get(&pointer)
            .and_then(|arena| arena.accepted_by)
    }

    /// Whether `(entity, kind)` is a member of `pointer`'s arena.
    #[must_use]
    pub fn is_member(&self, pointer: PointerId, entity: Entity, kind: GestureArenaKind) -> bool {
        self.arenas
            .get(&pointer)
            .is_some_and(|arena| arena.find(entity, kind).is_some())
    }

    /// Whether `pointer`'s arena is currently held (a double-tap hold);
    /// the sweep is delayed until [`Self::release_hold`].
    #[must_use]
    pub fn is_held(&self, pointer: PointerId) -> bool {
        self.arenas
            .get(&pointer)
            .is_some_and(|arena| arena.held_by.is_some())
    }

    /// Whether `(entity, kind)` may emit its terminal callbacks in
    /// `pointer`'s arena: members may emit while unresolved or when they
    /// are the recorded accepter/winner/eager winner; non-members are
    /// passive observers and are never gated.
    #[must_use]
    pub fn emission_allowed(
        &self,
        pointer: PointerId,
        entity: Entity,
        kind: GestureArenaKind,
    ) -> bool {
        self.arenas
            .get(&pointer)
            .is_none_or(|arena| arena.emission_allowed(entity, kind))
    }

    /// Whether `(entity, kind)` is a member that has lost `pointer`'s
    /// arena (another member accepted, eagerly or finally).
    #[must_use]
    pub fn is_rejected(&self, pointer: PointerId, entity: Entity, kind: GestureArenaKind) -> bool {
        self.is_member(pointer, entity, kind) && !self.emission_allowed(pointer, entity, kind)
    }

    /// Records an explicit accept by `(entity, kind)` (drag/pan/scale
    /// slop crossed, long-press deadline, double-tap confirmed, eager
    /// press claim): while the arena is open this records the eager
    /// winner (`gestures/arena.dart:235-236`), after close it resolves
    /// in the member's favor immediately (`:237-240`). Returns whether
    /// this accept is the effective one; a member already rejected
    /// returns `false` and changes nothing.
    pub fn resolve_accepted(
        &mut self,
        pointer: PointerId,
        entity: Entity,
        kind: GestureArenaKind,
    ) -> bool {
        let Some(arena) = self.arenas.get_mut(&pointer) else {
            return true;
        };
        let Some(member) = arena.find(entity, kind) else {
            return true;
        };
        arena.touch();
        if arena.accepted_by == Some(member) {
            return true;
        }
        if arena.winner.is_some() || arena.eager_winner.is_some() {
            return false;
        }
        arena.accepted_by = Some(member);
        if arena.open {
            arena.eager_winner = Some(member);
        } else {
            arena.winner = Some(arena.credit(member));
        }
        true
    }

    /// Whether [`Self::resolve_accepted`] for `(entity, kind)` in
    /// `pointer`'s arena would succeed right now, without recording
    /// anything. Mirrors the accept preconditions exactly (no arena or
    /// no member is ungated; an existing accepter/winner/eager winner
    /// rejects). Multi-pointer recognizers (scale) check every arena
    /// first so a rejection in one arena marks none of them.
    #[must_use]
    pub(crate) fn would_resolve_accepted(
        &self,
        pointer: PointerId,
        entity: Entity,
        kind: GestureArenaKind,
    ) -> bool {
        let Some(arena) = self.arenas.get(&pointer) else {
            return true;
        };
        let Some(member) = arena.find(entity, kind) else {
            return true;
        };
        if arena.accepted_by == Some(member) {
            return true;
        }
        arena.winner.is_none() && arena.eager_winner.is_none()
    }

    /// Removes `(entity, kind)` from `pointer`'s arena (its recognizer
    /// rejected itself or lost): a member that already won cannot be
    /// rejected. Removing the holder releases the hold and runs a
    /// pending sweep. Returns whether a member was removed.
    pub fn reject(&mut self, pointer: PointerId, entity: Entity, kind: GestureArenaKind) -> bool {
        let Some(arena) = self.arenas.get_mut(&pointer) else {
            return false;
        };
        let Some(member) = arena.find(entity, kind) else {
            return false;
        };
        if arena.accepted_by == Some(member) || arena.winner == Some(member) {
            return false;
        }
        arena.touch();
        if arena.eager_winner == Some(member) {
            arena.eager_winner = None;
            arena.accepted_by = None;
        }
        let was_holder = arena.held_by == Some(member);
        if was_holder {
            arena.held_by = None;
        }
        arena.members.retain(|existing| *existing != member);
        if was_holder && arena.pending_sweep {
            arena.pending_sweep = false;
            sweep_arena(arena);
        }
        if arena.members.is_empty() && arena.winner.is_none() {
            self.arenas.remove(&pointer);
        }
        true
    }

    /// Closes `pointer`'s arena to new members (`gestures/arena.dart:134-142`):
    /// resolves the eager winner when one was recorded, otherwise the
    /// sole remaining member by default (`:268-279`). Returns the winner
    /// when the arena resolved.
    pub fn close(&mut self, pointer: PointerId) -> Option<GestureArenaMember> {
        let arena = self.arenas.get_mut(&pointer)?;
        arena.touch();
        arena.open = false;
        if let Some(winner) = arena.winner {
            return Some(winner);
        }
        if let Some(eager) = arena.eager_winner {
            let winner = arena.credit(eager);
            arena.winner = Some(winner);
            return Some(winner);
        }
        if arena.members.len() == 1 {
            let member = arena.members[0];
            arena.accepted_by = Some(member);
            arena.winner = Some(arena.credit(member));
            return arena.winner;
        }
        if arena.members.is_empty() {
            self.arenas.remove(&pointer);
        }
        None
    }

    /// Sweeps `pointer`'s arena at pointer-up (`gestures/arena.dart:157-179`):
    /// while held, the sweep is postponed (`pending_sweep`); otherwise
    /// the eager winner or the first remaining member wins.
    pub fn sweep(&mut self, pointer: PointerId) -> Option<GestureArenaMember> {
        let arena = self.arenas.get_mut(&pointer)?;
        arena.touch();
        if arena.winner.is_some() {
            return arena.winner;
        }
        if arena.held_by.is_some() {
            arena.pending_sweep = true;
            return None;
        }
        sweep_arena(arena)
    }

    /// The tap sweep used at pointer release/activation: `Tap` and
    /// `DoubleTap` recognizers do not self-accept on up in Flutter, so
    /// the first remaining tap-family member (deepest surface first)
    /// wins the sweep. While the arena is held by this surface (its
    /// double-tap member) the tap-up may still emit (the double-tap
    /// window decides the activation later); held by another surface
    /// this tap is rejected. Non-members
    /// are ungated. Returns whether the tap may proceed.
    pub fn sweep_tap(
        &mut self,
        pointer: PointerId,
        entity: Entity,
        kind: GestureArenaKind,
    ) -> bool {
        let Some(arena) = self.arenas.get_mut(&pointer) else {
            return true;
        };
        let Some(member) = arena.find(entity, kind) else {
            return true;
        };
        arena.touch();
        if arena.accepted_by == Some(member) {
            return true;
        }
        if arena.winner.is_some() || arena.eager_winner.is_some() {
            return false;
        }
        if let Some(holder) = arena.held_by {
            if holder.entity == member.entity {
                return true;
            }
            arena.members.retain(|existing| *existing != member);
            return false;
        }
        let first_tap = arena
            .members
            .iter()
            .copied()
            .find(|candidate| candidate.kind.is_tap_family());
        match first_tap {
            Some(first) if first == member => {
                arena.open = false;
                arena.accepted_by = Some(member);
                arena.winner = Some(arena.credit(member));
                true
            }
            Some(_) => {
                arena.members.retain(|existing| *existing != member);
                false
            }
            None => true,
        }
    }

    /// Holds `pointer`'s arena for `(entity, kind)` (the double-tap
    /// recognizer's first-tap hold, `gestures/multitap.dart:330`): the
    /// sweep is delayed until [`Self::release_hold`].
    pub fn hold(&mut self, pointer: PointerId, entity: Entity, kind: GestureArenaKind) {
        if let Some(arena) = self.arenas.get_mut(&pointer)
            && let Some(member) = arena.find(entity, kind)
        {
            arena.touch();
            arena.held_by = Some(member);
        }
    }

    /// Releases `pointer`'s hold; a sweep postponed by the hold runs now
    /// (`gestures/arena.dart:211-221`).
    pub fn release_hold(&mut self, pointer: PointerId) -> Option<GestureArenaMember> {
        let arena = self.arenas.get_mut(&pointer)?;
        arena.touch();
        arena.held_by = None;
        if arena.pending_sweep {
            arena.pending_sweep = false;
            return sweep_arena(arena);
        }
        arena.winner
    }

    /// Finishes `pointer`'s arena for a terminal recognizer: `won`
    /// closes the arena (resolving the recorded accept), otherwise the
    /// member rejects itself. Used at drag/scale end and release.
    pub fn finish_pointer(
        &mut self,
        pointer: PointerId,
        entity: Entity,
        kind: GestureArenaKind,
        won: bool,
    ) {
        if won {
            let _ = self.close(pointer);
        } else {
            self.reject(pointer, entity, kind);
        }
    }

    /// Removes `pointer`'s arena outright.
    pub fn clear_pointer(&mut self, pointer: PointerId) {
        self.arenas.remove(&pointer);
    }

    /// Finds the arena (and member) for `(entity, kind)` across pointers;
    /// used by paths whose event carries no pointer id (`Activate`).
    /// A tap-family member lives in at most one arena at a time (its
    /// primary pointer's); scale members live in one arena per tracked
    /// pointer — callers that need every arena use
    /// [`Self::finish_for_entity`].
    #[must_use]
    pub fn member_for_entity(
        &self,
        entity: Entity,
        kind: GestureArenaKind,
    ) -> Option<(PointerId, GestureArenaMember)> {
        self.arenas
            .iter()
            .find_map(|(pointer, arena)| arena.find(entity, kind).map(|member| (*pointer, member)))
    }

    /// Whether `(entity, kind)` may emit, scanning its arena (see
    /// [`Self::member_for_entity`]); non-members are ungated.
    #[must_use]
    pub fn emission_allowed_for_entity(&self, entity: Entity, kind: GestureArenaKind) -> bool {
        self.member_for_entity(entity, kind)
            .is_none_or(|(pointer, _)| self.emission_allowed(pointer, entity, kind))
    }

    /// Whether `(entity, kind)` is a member that has lost its arena.
    #[must_use]
    pub fn is_rejected_for_entity(&self, entity: Entity, kind: GestureArenaKind) -> bool {
        self.member_for_entity(entity, kind)
            .is_some_and(|(pointer, _)| self.is_rejected(pointer, entity, kind))
    }

    /// The member that accepted in `(entity, kind)`'s arena, when any.
    #[must_use]
    pub fn accepted_by_for_entity(
        &self,
        entity: Entity,
        kind: GestureArenaKind,
    ) -> Option<GestureArenaMember> {
        let (pointer, _) = self.member_for_entity(entity, kind)?;
        self.accepted_by(pointer)
    }

    /// [`Self::resolve_accepted`] scanned by entity.
    pub fn resolve_accepted_for_entity(&mut self, entity: Entity, kind: GestureArenaKind) -> bool {
        self.member_for_entity(entity, kind)
            .is_none_or(|(pointer, _)| self.resolve_accepted(pointer, entity, kind))
    }

    /// Resolves a double-tap acceptance for `entity`, superseding a
    /// same-surface tap sweep win.
    ///
    /// Bevy's multi-click counter can confirm a double tap without a
    /// second press joining the arena (synthetic `PointerClick` streams,
    /// and backends that deliver the click before the press observer
    /// runs): the first tap may already have won the sweep at release.
    /// Flutter's multitap recognizer supersedes its own tap recognizer
    /// on the second tap (`gestures/multitap.dart`), so a resolved arena
    /// whose accepter is this entity's `Tap` member transfers to its
    /// `DoubleTap` member. Any other accepter (another surface, a drag,
    /// a long press) still vetoes. Non-members are ungated. Returns
    /// whether the double tap may emit.
    pub fn resolve_double_tap_for_entity(&mut self, entity: Entity) -> bool {
        let Some((pointer, member)) = self.member_for_entity(entity, GestureArenaKind::DoubleTap)
        else {
            return true;
        };
        let Some(arena) = self.arenas.get_mut(&pointer) else {
            return true;
        };
        arena.touch();
        if arena.accepted_by == Some(member) {
            return true;
        }
        let supersede_tap = arena.accepted_by.is_some_and(|accepter| {
            accepter.entity() == entity && accepter.kind() == GestureArenaKind::Tap
        });
        if (arena.winner.is_some() || arena.eager_winner.is_some()) && !supersede_tap {
            return false;
        }
        arena.accepted_by = Some(member);
        if supersede_tap || !arena.open {
            arena.eager_winner = None;
            arena.winner = Some(arena.credit(member));
            arena.open = false;
        } else {
            arena.eager_winner = Some(member);
        }
        if arena
            .held_by
            .is_some_and(|holder| holder.entity() == entity)
        {
            arena.held_by = None;
            arena.pending_sweep = false;
        }
        true
    }

    /// [`Self::sweep_tap`] scanned by entity (the `Activate` path carries
    /// no pointer id).
    pub fn sweep_tap_for_entity(&mut self, entity: Entity, kind: GestureArenaKind) -> bool {
        self.member_for_entity(entity, kind)
            .is_none_or(|(pointer, _)| self.sweep_tap(pointer, entity, kind))
    }

    /// [`Self::release_hold`] scanned by entity.
    pub fn release_hold_for_entity(&mut self, entity: Entity, kind: GestureArenaKind) {
        if let Some((pointer, _)) = self.member_for_entity(entity, kind) {
            self.release_hold(pointer);
        }
    }

    /// [`Self::hold`] scanned by entity.
    pub fn hold_for_entity(&mut self, entity: Entity, kind: GestureArenaKind) -> bool {
        self.member_for_entity(entity, kind)
            .is_some_and(|(pointer, _)| {
                self.hold(pointer, entity, kind);
                true
            })
    }

    /// Settles the arena after a held single tap flushed as the
    /// activation: releases this entity's hold, rejects its
    /// double-tap/long-press members, and resolves the tap when it is
    /// the first tap-family member (the timeout arm of Flutter's
    /// multitap reset, `gestures/multitap.dart:309-325`).
    pub fn settle_tap_flush_for_entity(&mut self, entity: Entity) {
        let Some((pointer, _)) = self
            .member_for_entity(entity, GestureArenaKind::Tap)
            .or_else(|| self.member_for_entity(entity, GestureArenaKind::DoubleTap))
        else {
            return;
        };
        let Some(arena) = self.arenas.get_mut(&pointer) else {
            return;
        };
        arena.touch();
        if arena.held_by.is_some_and(|holder| holder.entity == entity) {
            arena.held_by = None;
        }
        arena.pending_sweep = false;
        arena
            .members
            .retain(|member| member.entity != entity || member.kind == GestureArenaKind::Tap);
        if arena.winner.is_none() && arena.eager_winner.is_none() {
            let first_tap = arena
                .members
                .iter()
                .copied()
                .find(|candidate| candidate.kind.is_tap_family());
            if let Some(first) = first_tap
                && first.entity == entity
                && first.kind == GestureArenaKind::Tap
            {
                arena.open = false;
                arena.accepted_by = Some(first);
                arena.winner = Some(arena.credit(first));
            }
        }
    }

    /// [`Self::finish_pointer`] for every arena holding `(entity, kind)`
    /// (scale members compete in one arena per tracked pointer).
    pub fn finish_for_entity(&mut self, entity: Entity, kind: GestureArenaKind, won: bool) {
        let pointers: Vec<PointerId> = self
            .arenas
            .iter()
            .filter(|(_, arena)| arena.find(entity, kind).is_some())
            .map(|(pointer, _)| *pointer)
            .collect();
        for pointer in pointers {
            self.finish_pointer(pointer, entity, kind, won);
        }
    }

    /// Number of live per-pointer arenas.
    #[must_use]
    pub fn arena_count(&self) -> usize {
        self.arenas.len()
    }
}

/// The event keys whose entity observers compete with a scroll drag
/// for the pointer (#380), plus the subset the scroll drag observers
/// themselves register on a scroll root.
///
/// Filled once at interaction-registration time
/// ([`super::register::AppInteractionUiExt::register_interaction_primitives`]
/// path) from the world's event registry: a scroll drag consults the
/// set to learn whether anything on the hit→root path listens for
/// press/release/click/drag/cancel/activation events (hover-only
/// observers — over/out/enter/leave/move/scroll — are deliberately
/// absent). Event keys are world-local component ids, so the set is
/// computed per app, never shared across worlds.
#[derive(Resource, Debug, Default)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the gesture_arena module is private; the pub(crate) re-export in input is the crate-internal path, and no public re-export exists"
)]
pub(crate) struct CompetingEventKeys {
    competing: Vec<EventKey>,
    scroll_own: Vec<EventKey>,
}

impl CompetingEventKeys {
    /// Whether `key` belongs to an event family that competes with a
    /// scroll drag (press/release/click/drag/cancel/activation).
    pub(crate) fn sees_competing(&self, key: EventKey) -> bool {
        self.competing.contains(&key)
    }

    /// Whether `key` is one of the event types the scroll drag
    /// observers themselves register on a scroll root (exempted on
    /// the root itself during the competition walk).
    pub(crate) fn is_scroll_own(&self, key: EventKey) -> bool {
        self.scroll_own.contains(&key)
    }
}

/// Registers (or looks up) the competing/own event keys on `world`
/// and returns the filled [`CompetingEventKeys`] set. Called once at
/// interaction registration, while `&mut World` is still available.
pub(super) fn register_competing_event_keys(world: &mut World) -> CompetingEventKeys {
    use bevy::picking::events::{
        PointerCancel, PointerClick, PointerDrag, PointerDragDrop, PointerDragEnd,
        PointerDragEnter, PointerDragLeave, PointerDragOver, PointerDragStart, PointerPress,
        PointerRelease,
    };
    let competing = vec![
        world.register_event_key::<PointerPress>(),
        world.register_event_key::<PointerRelease>(),
        world.register_event_key::<PointerClick>(),
        world.register_event_key::<PointerDragStart>(),
        world.register_event_key::<PointerDrag>(),
        world.register_event_key::<PointerDragEnd>(),
        world.register_event_key::<PointerDragEnter>(),
        world.register_event_key::<PointerDragOver>(),
        world.register_event_key::<PointerDragLeave>(),
        world.register_event_key::<PointerDragDrop>(),
        world.register_event_key::<PointerCancel>(),
        // No pan-zoom pointer events exist in bevy 0.20.1 (trackpad
        // pan arrives as pixel-wheel pan gestures), so there is no
        // pan-zoom key to register here.
        world.register_event_key::<bevy::ui_widgets::Activate>(),
        world.register_event_key::<super::gesture_types::GestureActivated>(),
    ];
    let scroll_own = vec![
        world.register_event_key::<PointerPress>(),
        world.register_event_key::<PointerRelease>(),
        world.register_event_key::<PointerDragStart>(),
        world.register_event_key::<PointerDrag>(),
        world.register_event_key::<PointerDragEnd>(),
        world.register_event_key::<PointerCancel>(),
    ];
    CompetingEventKeys {
        competing,
        scroll_own,
    }
}

/// Runs the sweep on an arena known to be unheld and unresolved: the
/// eager winner credited, else the first remaining member.
fn sweep_arena(arena: &mut PointerArena) -> Option<GestureArenaMember> {
    if let Some(winner) = arena.winner {
        return Some(winner);
    }
    let credited = arena
        .eager_winner
        .or_else(|| arena.members.first().copied())?;
    if arena.accepted_by.is_none() {
        arena.accepted_by = arena.eager_winner.or(Some(credited));
    }
    arena.open = false;
    arena.winner = Some(arena.credit(credited));
    arena.winner
}

/// Joins the tap-family members of one surface at primary press:
/// `Tap` when a tap callback is registered, `DoubleTap` when
/// `on_double_tap` is, `LongPress` when a long-press callback is —
/// Flutter builds recognizers only for non-null callbacks
/// (`widgets/gesture_detector.dart`). Returns whether an
/// [`ArenaMode::EagerWinner`] claim resolved (the caller stops the
/// press event's propagation).
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive press-time join over the observer inputs"
)]
pub(super) fn join_tap_family(
    arena: &mut GestureArenaState,
    pointer: PointerId,
    entity: Entity,
    depth: usize,
    mode: &ArenaMode,
    callbacks: Option<&GestureCallbacks>,
) -> bool {
    let Some(callbacks) = callbacks else {
        return false;
    };
    let mut first_joined: Option<GestureArenaKind> = None;
    let mut join = |kind: GestureArenaKind| {
        arena.add_member_at_depth(pointer, entity, kind, depth, mode.team_captain_for(kind));
        if first_joined.is_none() {
            first_joined = Some(kind);
        }
    };
    if callbacks.on_tap.is_some()
        || callbacks.on_tap_down.is_some()
        || callbacks.on_tap_up.is_some()
        || callbacks.on_tap_cancel.is_some()
    {
        join(GestureArenaKind::Tap);
    }
    if callbacks.on_double_tap.is_some() {
        join(GestureArenaKind::DoubleTap);
    }
    if callbacks.on_long_press.is_some()
        || callbacks.on_long_press_move.is_some()
        || callbacks.on_long_press_up.is_some()
    {
        join(GestureArenaKind::LongPress);
    }
    claim_eager(arena, pointer, entity, mode, first_joined)
}

/// Joins the button-keyed secondary-tap member of one surface at a
/// secondary (right-button) press, when any secondary callback is
/// registered (Flutter's recognizer-existence gate,
/// `TapGestureRecognizer.isPointerAllowed` in `gestures/tap.dart`).
/// Returns whether an [`ArenaMode::EagerWinner`] claim resolved (the
/// caller stops the press event's propagation).
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive press-time join over the observer inputs"
)]
pub(super) fn join_secondary_tap_member(
    arena: &mut GestureArenaState,
    pointer: PointerId,
    entity: Entity,
    depth: usize,
    mode: &ArenaMode,
    callbacks: Option<&GestureCallbacks>,
) -> bool {
    let Some(callbacks) = callbacks else {
        return false;
    };
    let active = callbacks.on_secondary_tap.is_some()
        || callbacks.on_secondary_tap_down.is_some()
        || callbacks.on_secondary_tap_up.is_some()
        || callbacks.on_secondary_tap_cancel.is_some();
    if !active {
        return false;
    }
    arena.add_member_at_depth(
        pointer,
        entity,
        GestureArenaKind::SecondaryTap,
        depth,
        mode.team_captain_for(GestureArenaKind::SecondaryTap),
    );
    claim_eager(
        arena,
        pointer,
        entity,
        mode,
        Some(GestureArenaKind::SecondaryTap),
    )
}

/// Joins the button-keyed tertiary-tap member of one surface at a
/// tertiary (middle-button) press, when any tertiary callback is
/// registered; see [`join_secondary_tap_member`].
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive press-time join over the observer inputs"
)]
pub(super) fn join_tertiary_tap_member(
    arena: &mut GestureArenaState,
    pointer: PointerId,
    entity: Entity,
    depth: usize,
    mode: &ArenaMode,
    callbacks: Option<&GestureCallbacks>,
) -> bool {
    let Some(callbacks) = callbacks else {
        return false;
    };
    let active = callbacks.on_tertiary_tap.is_some()
        || callbacks.on_tertiary_tap_down.is_some()
        || callbacks.on_tertiary_tap_up.is_some()
        || callbacks.on_tertiary_tap_cancel.is_some();
    if !active {
        return false;
    }
    arena.add_member_at_depth(
        pointer,
        entity,
        GestureArenaKind::TertiaryTap,
        depth,
        mode.team_captain_for(GestureArenaKind::TertiaryTap),
    );
    claim_eager(
        arena,
        pointer,
        entity,
        mode,
        Some(GestureArenaKind::TertiaryTap),
    )
}

/// Joins the button-keyed tap member for a non-primary press:
/// [`GestureArenaKind::SecondaryTap`] routes to
/// [`join_secondary_tap_member`], [`GestureArenaKind::TertiaryTap`]
/// to [`join_tertiary_tap_member`]; any other kind joins nothing.
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive press-time join over the observer inputs"
)]
pub(super) fn join_button_tap_member(
    arena: &mut GestureArenaState,
    pointer: PointerId,
    entity: Entity,
    depth: usize,
    mode: &ArenaMode,
    kind: GestureArenaKind,
    callbacks: Option<&GestureCallbacks>,
) -> bool {
    match kind {
        GestureArenaKind::SecondaryTap => {
            join_secondary_tap_member(arena, pointer, entity, depth, mode, callbacks)
        }
        GestureArenaKind::TertiaryTap => {
            join_tertiary_tap_member(arena, pointer, entity, depth, mode, callbacks)
        }
        _ => false,
    }
}

/// Joins the drag-family members (vertical, horizontal, generic drag,
/// pan) of one surface at press (and on the backend-drag adoption
/// path); see [`join_tap_family`].
#[allow(
    clippy::too_many_arguments,
    clippy::fn_params_excessive_bools,
    reason = "one cohesive press-time join over the observer inputs; the four bools are the independent per-family activity flags"
)]
pub(super) fn join_drag_family(
    arena: &mut GestureArenaState,
    pointer: PointerId,
    entity: Entity,
    depth: usize,
    mode: &ArenaMode,
    drag_active: bool,
    pan_active: bool,
    horizontal_active: bool,
    vertical_active: bool,
) -> bool {
    // Join order mirrors Flutter's `GestureDetector` recognizer
    // construction (`widgets/gesture_detector.dart`): vertical drag,
    // horizontal drag, then the two-axis families. The first joined
    // kind is the eager claimant on `EagerWinner` surfaces; surfaces
    // without directional callbacks keep their previous claimant.
    let mut first_joined = None;
    for (kind, active) in [
        (GestureArenaKind::VerticalDrag, vertical_active),
        (GestureArenaKind::HorizontalDrag, horizontal_active),
        (GestureArenaKind::Drag, drag_active),
        (GestureArenaKind::Pan, pan_active),
    ] {
        if active {
            arena.add_member_at_depth(pointer, entity, kind, depth, mode.team_captain_for(kind));
            if first_joined.is_none() {
                first_joined = Some(kind);
            }
        }
    }
    claim_eager(arena, pointer, entity, mode, first_joined)
}

/// Joins the scale member of one surface at press; see
/// [`join_tap_family`].
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive press-time join over the observer inputs"
)]
pub(super) fn join_scale_member(
    arena: &mut GestureArenaState,
    pointer: PointerId,
    entity: Entity,
    depth: usize,
    mode: &ArenaMode,
    callbacks: Option<&GestureCallbacks>,
) -> bool {
    if !scale_family_active(callbacks) {
        return false;
    }
    arena.add_member_at_depth(
        pointer,
        entity,
        GestureArenaKind::Scale,
        depth,
        mode.team_captain_for(GestureArenaKind::Scale),
    );
    claim_eager(arena, pointer, entity, mode, Some(GestureArenaKind::Scale))
}

/// The eager claim shared by the join helpers: an
/// [`ArenaMode::EagerWinner`] surface resolves its first joined member
/// accepted at press (never into an arena held by an earlier tap).
fn claim_eager(
    arena: &mut GestureArenaState,
    pointer: PointerId,
    entity: Entity,
    mode: &ArenaMode,
    first_joined: Option<GestureArenaKind>,
) -> bool {
    if !mode.is_eager() || arena.is_held(pointer) {
        return false;
    }
    first_joined.is_some_and(|kind| arena.resolve_accepted(pointer, entity, kind))
}

/// Reaps arenas that can no longer change.
///
/// Empty arenas go immediately, resolved arenas after a grace window
/// (a late `Activate` for the settled press may still consult them),
/// and stale unresolved arenas whose pointer never released. Held
/// arenas stay while their holder's single tap is still pending in
/// `GestureState`.
///
/// Arenas whose member recognizer accepted and is still tracking
/// (drag/pan accepted flags, an accepted scale run, an active long
/// press, an active scroll drag/hold) are touched every frame instead
/// of ageing out: accepted emissions only poll the `&self`
/// [`GestureArenaState::emission_allowed`]
/// getter, which cannot touch, so without this the frame-counted TTL
/// would reap the arena of a long stationary drag mid-gesture and
/// leave it ungated. The pending-tap entity scan only runs when some
/// arena is actually held.
pub fn update_gesture_arenas_system(
    mut arena: ResMut<GestureArenaState>,
    states: Query<(Entity, &super::gesture_core::GestureState)>,
    drag_states: Query<(Entity, &super::gesture_drag::DragGestureState)>,
    scale_states: Query<(Entity, &super::scale_gesture::ScaleGestureState)>,
    scroll_states: Query<(Entity, &crate::scroll::ScrollDragTracker)>,
) {
    if arena.arenas.is_empty() {
        return;
    }
    let any_held = arena.arenas.values().any(|entry| entry.held_by.is_some());
    let pending_tap_entities: bevy::ecs::entity::EntityHashSet = if any_held {
        states
            .iter()
            .filter(|(_, state)| state.pending_tap_deadline.is_some())
            .map(|(entity, _)| entity)
            .collect()
    } else {
        std::iter::empty().collect()
    };
    let mut active_accepted: std::collections::HashSet<(Entity, GestureArenaKind)> =
        std::collections::HashSet::new();
    for (entity, state) in &states {
        if state.long_press_active {
            active_accepted.insert((entity, GestureArenaKind::LongPress));
        }
    }
    for (entity, drag) in &drag_states {
        if drag.drag_accepted {
            active_accepted.insert((entity, GestureArenaKind::Drag));
        }
        if drag.pan_accepted {
            active_accepted.insert((entity, GestureArenaKind::Pan));
        }
        if drag.horizontal_accepted {
            active_accepted.insert((entity, GestureArenaKind::HorizontalDrag));
        }
        if drag.vertical_accepted {
            active_accepted.insert((entity, GestureArenaKind::VerticalDrag));
        }
    }
    for (entity, scale) in &scale_states {
        if scale.accepted {
            active_accepted.insert((entity, GestureArenaKind::Scale));
        }
    }
    // WP-25-9/GEST-12 (+WP-27-1 per-axis kinds): a scroll root's
    // scroll member competes like the surface families — while its
    // drag/hold tracks, the arena stays touched so a long stationary
    // scroll drag is not reaped mid-gesture. All three scroll kinds
    // are touched: this set only keeps arenas alive, and the tracker
    // does not carry the view axis.
    for (entity, tracker) in &scroll_states {
        if tracker.is_active() {
            active_accepted.insert((entity, GestureArenaKind::ScrollDrag));
            active_accepted.insert((entity, GestureArenaKind::VerticalScrollDrag));
            active_accepted.insert((entity, GestureArenaKind::HorizontalScrollDrag));
        }
    }
    arena.arenas.retain(|_, entry| {
        entry.idle_frames = entry.idle_frames.saturating_add(1);
        if entry.members.is_empty() && entry.winner.is_none() {
            return false;
        }
        let holder_pending = entry
            .held_by
            .is_some_and(|holder| pending_tap_entities.contains(&holder.entity));
        if holder_pending {
            return true;
        }
        if entry
            .members
            .iter()
            .any(|member| active_accepted.contains(&(member.entity(), member.kind())))
        {
            entry.touch();
        }
        if entry.winner.is_some() {
            return entry.idle_frames <= ARENA_RESOLVED_TTL_FRAMES;
        }
        entry.idle_frames <= ARENA_STALE_FRAMES
    });
}

/// Frames a resolved arena is kept for late-arriving activations
/// (roughly two seconds at 60 fps; the double-tap window is 300 ms).
const ARENA_RESOLVED_TTL_FRAMES: u32 = 120;
/// Frames an unreleased arena survives without any join/resolve/reject.
const ARENA_STALE_FRAMES: u32 = 600;

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "pure arena state-machine assertions"
    )]

    use super::{ArenaMode, GestureArenaKind, GestureArenaState};
    use bevy::ecs::entity::Entity;
    use bevy::ecs::world::World;
    use bevy::picking::pointer::PointerId;

    fn entities(count: usize) -> Vec<Entity> {
        let mut world = World::new();
        (0..count).map(|_| world.spawn_empty().id()).collect()
    }

    /// Flutter `gestures/arena.dart:157-179`: the sweep gives the win to
    /// the first member that did not reject itself.
    #[test]
    fn sweep_first_remaining_member_wins() {
        let [first, second] = entities(2).try_into().unwrap();
        let mut arena = GestureArenaState::default();
        let pointer = PointerId::Mouse;
        arena.add_member(pointer, first, GestureArenaKind::Drag);
        arena.add_member(pointer, second, GestureArenaKind::Tap);
        arena.close(pointer);
        assert!(arena.reject(pointer, first, GestureArenaKind::Drag));
        let winner = arena.sweep(pointer).expect("sweep resolves");
        assert_eq!(winner.entity(), second);
        assert_eq!(winner.kind(), GestureArenaKind::Tap);
    }

    /// Flutter `gestures/arena.dart:235-236,262-265`: accepting while
    /// open records an eager winner, resolved in its favor at close.
    #[test]
    fn eager_winner_resolves_at_close() {
        let [first, second] = entities(2).try_into().unwrap();
        let mut arena = GestureArenaState::default();
        let pointer = PointerId::Mouse;
        arena.add_member(pointer, first, GestureArenaKind::Tap);
        arena.add_member(pointer, second, GestureArenaKind::Drag);
        assert!(arena.resolve_accepted(pointer, second, GestureArenaKind::Drag));
        assert!(!arena.resolve_accepted(pointer, first, GestureArenaKind::Tap));
        let winner = arena.close(pointer).expect("eager winner closes");
        assert_eq!(winner.kind(), GestureArenaKind::Drag);
    }

    /// Flutter `gestures/arena.dart:193-221`: a held arena postpones
    /// the sweep until released, then the pending sweep runs.
    #[test]
    fn hold_delays_sweep_until_release() {
        let [first, second] = entities(2).try_into().unwrap();
        let mut arena = GestureArenaState::default();
        let pointer = PointerId::Mouse;
        arena.add_member(pointer, first, GestureArenaKind::DoubleTap);
        arena.add_member(pointer, second, GestureArenaKind::Tap);
        arena.hold(pointer, first, GestureArenaKind::DoubleTap);
        assert_eq!(arena.sweep(pointer), None, "held sweep is postponed");
        arena.reject(pointer, first, GestureArenaKind::DoubleTap);
        // The holder rejecting itself releases the hold; the pending
        // sweep resolves the remaining member.
        let winner = arena.winner(pointer).expect("pending sweep resolved");
        assert_eq!(winner.entity(), second);
    }

    /// Descendant-first insertion: a deeper surface added after its
    /// ancestor still sweeps first (hit-test order).
    #[test]
    fn deeper_member_sweeps_before_added_ancestor() {
        let [outer, inner] = entities(2).try_into().unwrap();
        let mut arena = GestureArenaState::default();
        let pointer = PointerId::Mouse;
        arena.add_member_at_depth(pointer, outer, GestureArenaKind::Tap, 0, None);
        arena.add_member_at_depth(pointer, inner, GestureArenaKind::Tap, 2, None);
        assert!(!arena.sweep_tap(pointer, outer, GestureArenaKind::Tap));
        assert!(arena.sweep_tap(pointer, inner, GestureArenaKind::Tap));
        assert_eq!(
            arena.winner(pointer).expect("winner").entity(),
            inner,
            "innermost tap wins the sweep"
        );
    }

    /// Team captain credit (`gestures/team.dart:139-162`): the captain
    /// is credited when a teammate accepts, the accepter keeps the
    /// emission rights for its own callbacks.
    #[test]
    fn team_captain_receives_winner_credit() {
        let [surface] = entities(1).try_into().unwrap();
        let mut arena = GestureArenaState::default();
        let pointer = PointerId::Mouse;
        let mode = ArenaMode::Team(vec![GestureArenaKind::Drag, GestureArenaKind::Tap]);
        for kind in [GestureArenaKind::Tap, GestureArenaKind::Drag] {
            arena.add_member_at_depth(pointer, surface, kind, 0, mode.team_captain_for(kind));
        }
        assert!(arena.resolve_accepted(pointer, surface, GestureArenaKind::Tap));
        let winner = arena.close(pointer).expect("closed");
        assert_eq!(winner.kind(), GestureArenaKind::Drag, "captain credited");
        assert_eq!(
            arena.accepted_by(pointer).expect("accepter").kind(),
            GestureArenaKind::Tap
        );
        assert!(arena.emission_allowed(pointer, surface, GestureArenaKind::Tap));
        assert!(!arena.emission_allowed(pointer, surface, GestureArenaKind::Drag));
    }

    /// A resolved arena is replaced by the next press for the pointer.
    #[test]
    fn resolved_arena_replaced_on_next_press() {
        let [first] = entities(1).try_into().unwrap();
        let mut arena = GestureArenaState::default();
        let pointer = PointerId::Mouse;
        arena.add_member(pointer, first, GestureArenaKind::Tap);
        assert!(arena.sweep_tap(pointer, first, GestureArenaKind::Tap));
        assert!(arena.winner(pointer).is_some());
        arena.add_member(pointer, first, GestureArenaKind::Drag);
        assert_eq!(
            arena.members(pointer).len(),
            1,
            "fresh arena, old members gone"
        );
        assert_eq!(arena.members(pointer)[0].kind(), GestureArenaKind::Drag);
        assert!(arena.winner(pointer).is_none());
    }

    /// A double tap supersedes the same surface's tap sweep win
    /// (Flutter's multitap recognizer beats its own tap recognizer on
    /// the second tap, `gestures/multitap.dart`), but never another
    /// surface's win.
    #[test]
    fn double_tap_supersedes_same_surface_tap_sweep_only() {
        let [surface, other] = entities(2).try_into().unwrap();
        let pointer = PointerId::Mouse;

        let mut arena = GestureArenaState::default();
        arena.add_member(pointer, surface, GestureArenaKind::Tap);
        arena.add_member(pointer, surface, GestureArenaKind::DoubleTap);
        assert!(arena.sweep_tap(pointer, surface, GestureArenaKind::Tap));
        assert!(arena.resolve_double_tap_for_entity(surface));
        assert_eq!(
            arena.winner(pointer).expect("winner").kind(),
            GestureArenaKind::DoubleTap
        );

        let mut arena = GestureArenaState::default();
        arena.add_member_at_depth(pointer, surface, GestureArenaKind::DoubleTap, 2, None);
        arena.add_member_at_depth(pointer, other, GestureArenaKind::Tap, 0, None);
        // Not first tap-family member, so start from an explicit accept
        // by the other surface instead of a sweep.
        assert!(arena.resolve_accepted(pointer, other, GestureArenaKind::Tap));
        assert!(
            !arena.resolve_double_tap_for_entity(surface),
            "another surface's win vetoes the double tap"
        );
    }

    /// WP-25-9/GEST-12: a child drag and the enclosing scroll root's
    /// `ScrollDrag` member compete in one arena — whoever crosses its
    /// slop first (or, deepest-first, on the same sample) resolves
    /// accepted and the other is refused, in both directions.
    #[test]
    fn child_drag_and_scroll_drag_compete_by_accept_order() {
        let [root, child] = entities(2).try_into().unwrap();
        let pointer = PointerId::Mouse;

        // Child crosses first: the scroll accept is refused.
        let mut arena = GestureArenaState::default();
        arena.add_member_at_depth(pointer, root, GestureArenaKind::ScrollDrag, 0, None);
        arena.add_member_at_depth(pointer, child, GestureArenaKind::VerticalDrag, 2, None);
        assert!(arena.resolve_accepted(pointer, child, GestureArenaKind::VerticalDrag));
        assert!(
            !arena.resolve_accepted(pointer, root, GestureArenaKind::ScrollDrag),
            "scroll loses after the child accepted"
        );
        assert!(!arena.emission_allowed(pointer, root, GestureArenaKind::ScrollDrag));
        assert!(arena.is_rejected(pointer, root, GestureArenaKind::ScrollDrag));
        assert_eq!(
            arena.members(pointer)[0].kind(),
            GestureArenaKind::VerticalDrag,
            "deeper member orders first regardless of join order"
        );

        // Scroll crosses first (its slop broke on an earlier sample):
        // the child drag accept is refused.
        let mut arena = GestureArenaState::default();
        arena.add_member_at_depth(pointer, child, GestureArenaKind::Pan, 2, None);
        arena.add_member_at_depth(pointer, root, GestureArenaKind::ScrollDrag, 0, None);
        assert!(arena.resolve_accepted(pointer, root, GestureArenaKind::ScrollDrag));
        assert!(
            !arena.resolve_accepted(pointer, child, GestureArenaKind::Pan),
            "child drag loses after the scroll accepted"
        );
        assert!(arena.emission_allowed(pointer, root, GestureArenaKind::ScrollDrag));
        assert!(arena.is_rejected(pointer, child, GestureArenaKind::Pan));
    }

    /// WP-27-1/GEST-12: secondary/tertiary presses join button-keyed
    /// tap members that compete in the pointer's arena — nested
    /// secondary taps sweep-resolve to the deepest member
    /// (`gestures/arena.dart:157-179`), and an accepted drag rejects
    /// the tertiary sweep.
    #[test]
    fn button_keyed_taps_compete_in_arena() {
        let [outer, inner] = entities(2).try_into().unwrap();
        let pointer = PointerId::Mouse;

        let mut arena = GestureArenaState::default();
        arena.add_member_at_depth(pointer, outer, GestureArenaKind::SecondaryTap, 0, None);
        arena.add_member_at_depth(pointer, inner, GestureArenaKind::SecondaryTap, 2, None);
        assert!(
            !arena.sweep_tap(pointer, outer, GestureArenaKind::SecondaryTap),
            "outer secondary tap loses the sweep to the deeper member"
        );
        assert!(arena.sweep_tap(pointer, inner, GestureArenaKind::SecondaryTap));
        let winner = arena.winner(pointer).expect("sweep winner");
        assert_eq!(winner.entity(), inner);
        assert_eq!(winner.kind(), GestureArenaKind::SecondaryTap);

        let [root, child] = entities(2).try_into().unwrap();
        let mut arena = GestureArenaState::default();
        arena.add_member_at_depth(pointer, root, GestureArenaKind::TertiaryTap, 0, None);
        arena.add_member_at_depth(pointer, child, GestureArenaKind::Drag, 2, None);
        assert!(arena.resolve_accepted(pointer, child, GestureArenaKind::Drag));
        assert!(
            !arena.sweep_tap(pointer, root, GestureArenaKind::TertiaryTap),
            "tertiary tap loses after the drag accepted"
        );
        assert!(arena.is_rejected(pointer, root, GestureArenaKind::TertiaryTap));
    }

    /// WP-27-1/GEST-12: a horizontal scroll root competes as the
    /// per-axis `HorizontalScrollDrag` member (Flutter builds a
    /// `HorizontalDragGestureRecognizer` for horizontal viewports,
    /// `widgets/scrollable.dart`): a vertical child drag and the
    /// horizontal scroll accept in slop order against each other,
    /// and no vertical/aggregated scroll member exists for the root.
    #[test]
    fn per_axis_scroll_member_competes_with_child_drag() {
        let [root, child] = entities(2).try_into().unwrap();
        let pointer = PointerId::Mouse;

        let mut arena = GestureArenaState::default();
        arena.add_member_at_depth(
            pointer,
            root,
            GestureArenaKind::HorizontalScrollDrag,
            0,
            None,
        );
        arena.add_member_at_depth(pointer, child, GestureArenaKind::VerticalDrag, 2, None);
        assert!(arena.is_member(pointer, root, GestureArenaKind::HorizontalScrollDrag));
        assert!(!arena.is_member(pointer, root, GestureArenaKind::VerticalScrollDrag));
        assert!(!arena.is_member(pointer, root, GestureArenaKind::ScrollDrag));
        assert_eq!(
            arena.members(pointer)[0].kind(),
            GestureArenaKind::VerticalDrag,
            "deeper member orders first regardless of join order"
        );
        // Horizontal scroll accepts first (its axis-filtered slop
        // broke): the vertical child drag is refused.
        assert!(arena.resolve_accepted(pointer, root, GestureArenaKind::HorizontalScrollDrag));
        assert!(
            !arena.resolve_accepted(pointer, child, GestureArenaKind::VerticalDrag),
            "vertical child loses after the horizontal scroll accepted"
        );
        assert!(arena.is_rejected(pointer, child, GestureArenaKind::VerticalDrag));

        // Vertical child accepts first: the horizontal scroll member
        // is refused and rejected.
        let mut arena = GestureArenaState::default();
        arena.add_member_at_depth(
            pointer,
            root,
            GestureArenaKind::HorizontalScrollDrag,
            0,
            None,
        );
        arena.add_member_at_depth(pointer, child, GestureArenaKind::VerticalDrag, 2, None);
        assert!(arena.resolve_accepted(pointer, child, GestureArenaKind::VerticalDrag));
        assert!(
            !arena.resolve_accepted(pointer, root, GestureArenaKind::HorizontalScrollDrag),
            "horizontal scroll loses after the vertical child accepted"
        );
        assert!(arena.is_rejected(pointer, root, GestureArenaKind::HorizontalScrollDrag));
    }

    /// Non-members are passive: never gated, never rejected.
    #[test]
    fn non_member_is_ungated() {
        let [first, other] = entities(2).try_into().unwrap();
        let mut arena = GestureArenaState::default();
        let pointer = PointerId::Mouse;
        arena.add_member(pointer, first, GestureArenaKind::Tap);
        assert!(arena.resolve_accepted(pointer, first, GestureArenaKind::Tap));
        assert!(arena.emission_allowed(pointer, other, GestureArenaKind::Tap));
        assert!(!arena.is_rejected(pointer, other, GestureArenaKind::Tap));
        assert!(!arena.is_rejected_for_entity(other, GestureArenaKind::Tap));
    }
}
