//! Pointer-drag observers that drive scroll views from drags.

use super::config::AxisDirection;
use super::config::MultitouchDragStrategy;
use super::config::ScrollConfig;
use super::config::ScrollViewKeyboardDismissBehavior;
use super::constants::MAX_HIERARCHY_DEPTH;
use super::drag::ScrollDragTracker;
use super::drag::ScrollPanTracker;
use super::drag::adjust_for_drag_start_threshold;
use super::drag::clear_drag_tracking;
use super::drag::finalize_scroll_drag;
use super::drag::lose_carried_momentum_if_stationary;
use super::keyboard::KeyboardScrollExempt;
use super::nested::NestedScrollCoordinator;
use super::nested::NestedScrollSnapshot;
use super::nested::distribute;
use super::physics::ScrollAxis;
use super::scrollbar::ScrollViewScrollbarTrack;
use super::state::ScrollViewState;
use crate::core::hierarchy_depth;
use crate::input::CompetingEventKeys;
use crate::input::DismissDirection;
use crate::input::DismissibleState;
use crate::input::DragGestureState;
use crate::input::GestureArenaKind;
use crate::input::GestureArenaState;
use crate::input::GestureConfig;
use crate::input::GesturePointerKind;
use crate::input::GestureState;
use crate::input::PointerSpace;
use crate::input::ScaleGestureState;
use crate::input::TapSlopTracker;
use crate::input::VelocityTrackerKind;
use crate::input::compute_slops;
use crate::input::tap_slop::cancel_tap_presses_below_root;
use crate::motion::UiMotionConfig;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::observer::{ObservedBy, Observer};
use bevy::ecs::query::{Or, With};
use bevy::ecs::system::Commands;
use bevy::ecs::system::Query;
use bevy::ecs::system::Res;
use bevy::ecs::system::ResMut;
use bevy::input_focus::InputFocus;
use bevy::math::Vec2;
use bevy::picking::events::PointerCancel;
use bevy::picking::events::PointerDrag;
use bevy::picking::events::PointerDragEnd;
use bevy::picking::events::PointerDragStart;
use bevy::picking::events::PointerPress;
use bevy::picking::events::PointerRelease;
use bevy::picking::events::PointerState;
use bevy::picking::pointer::PointerButton;
use bevy::picking::pointer::PointerId;
use bevy::time::Time;
use bevy::ui_widgets::Scrollbar;
use bevy::ui_widgets::ScrollbarThumb as UiScrollbarThumb;

/// Whether a drag that started on `source` may drive the scroll view at
/// `root`: the ancestor walk from the press target must reach `root` without
/// crossing an entity that owns the drag itself — a dismissible row *on the
/// scroll axis* (a horizontal `Dismissible` inside a vertical view keeps
/// its horizontal drags while vertical drags still scroll, matching
/// Flutter's axis-competing recognizers; a [`ScrollAxis::Both`] view is
/// blocked by any dismiss direction), a nested scroll view's root (the
/// innermost view wins, as in Flutter's arena), or the built-in scrollbar
/// track/thumb (the native thumb drag owns the position). `root` itself
/// always passes (presses on empty viewport).
///
/// Since found-scroll-sliver WP-5 the outer views stay inactive here on
/// purpose: the innermost view owns the drag gesture for its whole
/// lifetime (at its edge the delta clamps/absorbs there and is never
/// forwarded to an ancestor mid-gesture), so the outer root needs no
/// tracker activity of its own. Discrete wheel notches are separate
/// events and keep their ancestor chaining in the wheel system.
///
/// Widgets that merely observe presses/taps/hover/activation along the path
/// (`InkWell` and `GestureDetector` surfaces, buttons, list tiles, MD3
/// `Activate` handlers) deliberately do **not** block: Flutter's tap
/// recognizers lose the arena to the scrollable's drag recognizer past the
/// slop, and widgets with a genuine drag claim (`bevy_ui_widgets` sliders and
/// text inputs) stop `PointerDragStart` propagation before it can reach the
/// root observer. The previous any-observer (`ObservedBy`) guard blocked
/// every drag that started on interactive content, which in a real gallery
/// is most of the scrollable surface.
fn drag_source_reaches_scroll_view(
    source: Entity,
    root: Entity,
    scroll_axis: ScrollAxis,
    parents: &Query<&ChildOf>,
    dismissibles: &Query<&DismissibleState>,
    nested_roots: &Query<(), With<ScrollDragTracker>>,
    tracks: &Query<(), With<ScrollViewScrollbarTrack>>,
    bars: &Query<(), With<Scrollbar>>,
    thumbs: &Query<(), With<UiScrollbarThumb>>,
) -> bool {
    let mut current = source;
    for _ in 0..MAX_HIERARCHY_DEPTH {
        if current == root {
            return true;
        }
        // A dismissible blocks only drags along its own axis (see the doc
        // comment); perpendicular dismissibles let the scroll view track
        // the drag, and their own observers still receive it.
        if let Ok(dismissible) = dismissibles.get(current) {
            let blocks = match scroll_axis {
                ScrollAxis::Vertical => dismissible.direction.is_vertical(),
                ScrollAxis::Horizontal => dismissible.direction.is_horizontal(),
                ScrollAxis::Both => dismissible.direction != DismissDirection::None,
            };
            if blocks {
                return false;
            }
        }
        // `Scrollbar` (the native track widget, also used by host-built
        // cupertino tracks without our marker) owns thumb drags too.
        if nested_roots.contains(current)
            || tracks.contains(current)
            || bars.contains(current)
            || thumbs.contains(current)
        {
            return false;
        }
        let Ok(parent) = parents.get(current) else {
            return false;
        };
        current = parent.parent();
    }
    false
}

/// Lookups for the once-per-drag competition scan (#380, #390).
///
/// Covers entity observers on the hit path and the foundation-visible
/// interactive components that work through global observers or
/// systems instead of competing recognizers, plus the gesture
/// arena and the competing-event-key cache. Shared with the
/// Dismissible and (from the material crate) carousel drags so
/// every drag decides contestedness the same way.
#[derive(bevy::ecs::system::SystemParam)]
pub struct DragCompetition<'w, 's> {
    arena: Option<ResMut<'w, GestureArenaState>>,
    keys: Option<Res<'w, CompetingEventKeys>>,
    parents: Query<'w, 's, &'static ChildOf>,
    nested_roots: Query<'w, 's, (), With<ScrollDragTracker>>,
    observed: Query<'w, 's, &'static ObservedBy>,
    observers: Query<'w, 's, &'static Observer>,
    /// Dismissible rows on the path (checked separately from the
    /// rest of the competitor set so a scan rooted at the row
    /// itself does not self-contest, #390).
    dismissibles: Query<'w, 's, (), With<DismissibleState>>,
    competitors: Query<
        'w,
        's,
        (),
        Or<(
            With<GestureState>,
            With<DragGestureState>,
            With<ScaleGestureState>,
            With<bevy::ui_widgets::Button>,
            With<bevy::ui_widgets::Checkbox>,
            With<bevy::ui_widgets::RadioButton>,
            With<bevy::ui_widgets::Slider>,
            With<Scrollbar>,
            With<bevy::ui_widgets::ScrollbarThumb>,
            With<bevy::ui_widgets::MenuItem>,
            With<bevy::ui_widgets::TextInput>,
            With<bevy::text::EditableText>,
            // The legacy button marker (`DeprecatedInteraction`, the
            // type behind the deprecated `bevy::ui::Interaction`
            // alias): legacy `bevy::ui::widget::Button` surfaces
            // listen through systems on `Changed<Interaction>`, not
            // entity observers, so the descriptor scan cannot see
            // them. `Hovered`/`PickingInteraction` stay excluded:
            // picking presence states every hit node carries.
            With<bevy::ui::DeprecatedInteraction>,
        )>,
    >,
}

/// Whether a drag starting at `hit` is uncontested (#380): nothing
/// on the hit path — from `hit` up through `root` and its
/// ancestors — listens to the pointer in a way that competes with
/// this scroll view's drag recognizer.
///
/// Decided once per drag at drag start; any doubt reads as contested
/// (the previous discard-the-slop behaviour): a broken or over-deep
/// path, an observer entity that cannot be read, a missing
/// [`CompetingEventKeys`] set, or [`ScrollConfig::always_keep_slop`].
/// Hover-only observers (over/out/enter/leave/move/scroll) never
/// contest. The root's own registered drag observers are exempt on
/// the root itself (their event types are the set's scroll-own
/// subset); a root observer for any other competing event (a host
/// click handler on the root entity) still contests. Arena
/// membership is consulted too: any member that is not this root's
/// scroll member contests (nested scroll roots, foundation gesture
/// surfaces).
fn drag_is_uncontested(
    hit: Entity,
    root: Entity,
    pointer_id: PointerId,
    competition: &DragCompetition<'_, '_>,
) -> bool {
    let Some(keys) = competition.keys.as_deref() else {
        return false;
    };
    if let Some(arena) = competition.arena.as_deref()
        && arena
            .members(pointer_id)
            .iter()
            .any(|member| !(member.entity() == root && member.kind().is_scroll_family()))
    {
        return false;
    }
    // The walk continues past `root` to the top of the hierarchy:
    // ancestors above the root (an outer scroll root, a wrapping
    // gesture surface) compete in Flutter's arena too, and in a real
    // pointer stream their press-time arena join already says so —
    // the walk keeps the answer correct for drag streams that reach
    // drag-start without a preceding press dispatch.
    let mut current = hit;
    let mut seen_root = false;
    for _ in 0..MAX_HIERARCHY_DEPTH {
        let is_root = current == root;
        seen_root |= is_root;
        if !is_root && competition.nested_roots.contains(current) {
            return false;
        }
        if competition.competitors.contains(current) {
            return false;
        }
        if !is_root && competition.dismissibles.contains(current) {
            return false;
        }
        if let Ok(observed) = competition.observed.get(current) {
            for observer_entity in observed.get() {
                let Ok(observer) = competition.observers.get(*observer_entity) else {
                    return false;
                };
                for key in observer.descriptor().event_keys() {
                    if keys.sees_competing(*key) && !(is_root && keys.is_scroll_own(*key)) {
                        return false;
                    }
                }
            }
        }
        let Ok(parent) = competition.parents.get(current) else {
            // Reached the top: uncontested only when the root was on
            // the path (a broken path below it stays contested).
            return seen_root;
        };
        current = parent.parent();
    }
    false
}

impl DragCompetition<'_, '_> {
    /// Whether a drag starting at `hit` on `root` is uncontested.
    /// Call once per drag, at drag start; any doubt reads as
    /// contested.
    #[must_use]
    pub fn is_uncontested(&self, hit: Entity, root: Entity, pointer_id: PointerId) -> bool {
        drag_is_uncontested(hit, root, pointer_id, self)
    }
}

/// Keyboard dismissal at drag start (WP-5/FEHL-09): with
/// [`ScrollViewKeyboardDismissBehavior::OnDrag`], clears Bevy's
/// [`InputFocus`] authority when a drag begins scrolling `root`.
///
/// Only focus inside `root` is dismissed, and never when the focused
/// entity sits under a [`KeyboardScrollExempt`] subtree (text fields
/// and sliders own their keyboard). The focus-scope authority is
/// deliberately not written (see the enum docs in
/// [`super::config`]).
fn dismiss_keyboard_on_drag(
    root: Entity,
    behavior: ScrollViewKeyboardDismissBehavior,
    input_focus: &mut Option<ResMut<InputFocus>>,
    parents: &Query<&ChildOf>,
    exempt: &Query<(), With<KeyboardScrollExempt>>,
) {
    if behavior != ScrollViewKeyboardDismissBehavior::OnDrag {
        return;
    }
    let Some(focus) = input_focus.as_deref_mut() else {
        return;
    };
    let Some(focused) = focus.get() else {
        return;
    };
    let mut current = focused;
    for _ in 0..MAX_HIERARCHY_DEPTH {
        if exempt.contains(current) {
            return;
        }
        if current == root {
            focus.clear();
            return;
        }
        match parents.get(current) {
            Ok(child_of) => current = child_of.parent(),
            Err(_) => return,
        }
    }
}

/// The arena kind a scroll root competes as for `axis` (WP-27-1):
/// Flutter's `Scrollable` builds a `VerticalDragGestureRecognizer`
/// for a vertical viewport and a `HorizontalDragGestureRecognizer`
/// for a horizontal one (`widgets/scrollable.dart`,
/// `_gestureRecognizers`), so single-axis roots join with the
/// per-axis member and axis competition is decided by which
/// axis-keyed member exists; a `Both` view keeps the aggregated
/// pan-like [`GestureArenaKind::ScrollDrag`] member (WP-25-9).
const fn scroll_arena_kind(axis: ScrollAxis) -> GestureArenaKind {
    match axis {
        ScrollAxis::Vertical => GestureArenaKind::VerticalScrollDrag,
        ScrollAxis::Horizontal => GestureArenaKind::HorizontalScrollDrag,
        ScrollAxis::Both => GestureArenaKind::ScrollDrag,
    }
}

/// Whether another arena member (a child drag recognizer, a long
/// press, …) already accepted `pointer`'s arena instead of this
/// scroll root's per-axis member for `axis`
/// (WP-25-9/GEST-12, per-axis since WP-27-1): the scroll drag then
/// neither applies offsets nor seeds a fling at release.
fn scroll_lost_arena(
    arena: Option<&GestureArenaState>,
    pointer: PointerId,
    root: Entity,
    axis: ScrollAxis,
) -> bool {
    let own_kind = scroll_arena_kind(axis);
    arena.is_some_and(|arena| {
        arena
            .accepted_by(pointer)
            .is_some_and(|accepter| accepter.entity() != root || accepter.kind() != own_kind)
    })
}

/// Joins this root's per-axis scroll arena member for `axis`
/// (idempotent: a press join and a drag-start adoption join for the
/// same pointer collapse into one member, inserted depth-sorted so
/// same-sample ties favour the deeper surface).
fn join_scroll_arena(
    arena: &mut GestureArenaState,
    pointer: PointerId,
    root: Entity,
    axis: ScrollAxis,
    parents: &Query<&ChildOf>,
) {
    arena.add_member_at_depth(
        pointer,
        root,
        scroll_arena_kind(axis),
        hierarchy_depth(parents, root, MAX_HIERARCHY_DEPTH),
        None,
    );
}

/// Registers drag scrolling on a scroll view root (see [`ScrollDragTracker`]).
///
/// Called from [`super::view::ScrollView`] and [`super::virtual_list::VirtualListView`] spawning,
/// and exported for design-system crates that hand-build scroll roots
/// (Material's `TabBarView` pager and list/dialog/drawer/menu panels,
/// md-nav WP-14 / found-scroll-sliver WP-13), so every spawned view drags
/// and flings like Flutter's `Scrollable`: kind-aware slop (touch 18 px
/// hit / 36 px pan for `Both`, mouse 1 px / 2 px), `applyUserOffset`
/// physics while dragging, and a fling-gated ballistic release.
///
/// Arena membership (WP-25-9/GEST-12, per-axis since WP-27-1): the
/// root joins the gesture arena with its axis-keyed scroll member
/// ([`GestureArenaKind::VerticalScrollDrag`] /
/// [`GestureArenaKind::HorizontalScrollDrag`], aggregated
/// [`GestureArenaKind::ScrollDrag`] for `Both` views) at press (and
/// on the drag-start adoption path), and its first offset-applying
/// sample must `resolve_accepted` — a child drag recognizer that
/// crossed its (axis-filtered) slop on an earlier (or the same)
/// sample has already accepted and starved this observer by
/// propagation, and a scroll slop break on an earlier sample accepts
/// here and refuses the child's later accept. The loser applies
/// nothing and seeds no fling.
#[allow(
    clippy::too_many_lines,
    reason = "registers the cohesive press/drag/release/cancel observer set for one scroll root"
)]
pub fn register_scroll_drag_observers(commands: &mut Commands, root: Entity) {
    commands
        .entity(root)
        .insert((ScrollDragTracker::default(), ScrollPanTracker::default()));

    // Pointer-down hold (Flutter's `HoldScrollActivity`): a primary press
    // that reaches this view freezes any active fling/animation immediately
    // — before any drag slop — so a tap on a coasting list stops it dead
    // instead of letting it coast until the drag recognizer wins past the
    // slop. The captured velocity is stashed for bouncing carried momentum
    // in case the press turns into a drag; a press released without
    // dragging discards it (see the release observer / sync watchdog).
    let press_root = root;
    commands.entity(root).observe(
        move |press: On<PointerPress>,
              configs: Query<&ScrollConfig>,
              mut states: Query<&mut ScrollViewState>,
              mut trackers: Query<&mut ScrollDragTracker>,
              parents: Query<&ChildOf>,
              dismissibles: Query<&DismissibleState>,
              nested_roots: Query<(), With<ScrollDragTracker>>,
              tracks: Query<(), With<ScrollViewScrollbarTrack>>,
              bars: Query<(), With<Scrollbar>>,
              thumbs: Query<(), With<UiScrollbarThumb>>,
              mut arena: Option<ResMut<GestureArenaState>>| {
            if press.button != PointerButton::Primary {
                return;
            }
            // Device filter (WP-4 `dragDevices`): a press from a device
            // this view does not accept never starts a hold.
            let press_kind = GesturePointerKind::from_pointer_id(press.pointer.id);
            let strategy = match configs.get(press_root) {
                Ok(config) => {
                    if !config.allows_pointer_kind(press_kind) {
                        return;
                    }
                    config.multitouch_drag_strategy
                }
                Err(_) => MultitouchDragStrategy::Ignore,
            };
            // A second pointer must not disturb an active drag/hold
            // under the legacy ignore strategy. Flutter strategies
            // track it so it can join the gesture (accepted at once
            // once the drag is scrolling, otherwise at drag-start).
            if strategy == MultitouchDragStrategy::Ignore
                && trackers
                    .get_mut(press_root)
                    .is_ok_and(|tracker| tracker.is_active())
            {
                return;
            }
            let (scroll_axis, allows_user_scrolling) = match states.get_mut(press_root) {
                Ok(state) => (state.axis, state.physics.allows_user_scrolling()),
                Err(_) => return,
            };
            if !allows_user_scrolling {
                return;
            }
            if !drag_source_reaches_scroll_view(
                press.original_event_target(),
                press_root,
                scroll_axis,
                &parents,
                &dismissibles,
                &nested_roots,
                &tracks,
                &bars,
                &thumbs,
            ) {
                return;
            }
            let Ok(mut state) = states.get_mut(press_root) else {
                return;
            };
            let Ok(mut tracker) = trackers.get_mut(press_root) else {
                return;
            };
            if tracker.holding {
                // The hold belongs to its first pointer; a second
                // pointer is only tracked until a drag starts.
                if strategy != MultitouchDragStrategy::Ignore {
                    tracker.track_pointer(press.pointer.id);
                }
                return;
            }
            if tracker.active {
                tracker.track_pointer(press.pointer.id);
                if tracker.scrolling {
                    if let Some(arena) = arena.as_deref_mut() {
                        join_scroll_arena(
                            arena,
                            press.pointer.id,
                            press_root,
                            scroll_axis,
                            &parents,
                        );
                        if !arena.resolve_accepted(
                            press.pointer.id,
                            press_root,
                            scroll_arena_kind(scroll_axis),
                        ) {
                            return;
                        }
                    }
                    tracker.accept_pointer(press.pointer.id);
                }
                return;
            }
            // Arena membership (WP-25-9/GEST-12, per-axis WP-27-1):
            // join before the hold freezes the view, so competing
            // child drag recognizers and this scroll recognizer
            // resolve in one arena.
            if let Some(arena) = arena.as_deref_mut() {
                join_scroll_arena(arena, press.pointer.id, press_root, scroll_axis, &parents);
            }
            let hold = state.hold();
            tracker.held_velocity = hold.held_velocity();
            tracker.carried_velocity = Vec2::new(
                state.physics.carried_momentum(hold.held_velocity().x),
                state.physics.carried_momentum(hold.held_velocity().y),
            );
            tracker.holding = true;
            tracker.hold_pointer_id = Some(press.pointer.id);
            tracker.saw_pointer_down = false;
            tracker.tracked_pointers.clear();
            tracker.track_pointer(press.pointer.id);
        },
    );

    let start_root = root;
    commands.entity(root).observe(
        move |start: On<PointerDragStart>,
              time: Option<Res<Time>>,
              configs: Query<&ScrollConfig>,
              config: Option<Res<GestureConfig>>,
              motion: Option<Res<UiMotionConfig>>,
              mut states: Query<&mut ScrollViewState>,
              mut trackers: Query<&mut ScrollDragTracker>,
              parents: Query<&ChildOf>,
              dismissibles: Query<&DismissibleState>,
              nested_roots: Query<(), With<ScrollDragTracker>>,
              tracks: Query<(), With<ScrollViewScrollbarTrack>>,
              bars: Query<(), With<Scrollbar>>,
              thumbs: Query<(), With<UiScrollbarThumb>>,
              mut competition: DragCompetition<'_, '_>| {
            if start.button != PointerButton::Primary {
                return;
            }
            // Device filter (WP-4 `dragDevices`).
            let start_kind = GesturePointerKind::from_pointer_id(start.pointer.id);
            if let Ok(view_config) = configs.get(start_root)
                && !view_config.allows_pointer_kind(start_kind)
            {
                return;
            }
            let now = time.as_deref().map_or_default(Time::elapsed_secs);
            let reduced_motion = motion.is_some_and(|motion| motion.reduced_motion);
            let strategy = configs
                .get(start_root)
                .map_or(MultitouchDragStrategy::Ignore, |view_config| {
                    view_config.multitouch_drag_strategy
                });
            // Legacy ignore keeps the single-pointer guard. Flutter
            // strategies accept an additional pointer into an active
            // drag (latest pointer becomes the newest accepted one),
            // or let a held pointer's drag start accept the pressed
            // pointers together.
            if strategy == MultitouchDragStrategy::Ignore {
                if trackers.get_mut(start_root).is_ok_and(|tracker| {
                    (tracker.active && tracker.pointer_id != start.pointer.id)
                        || (tracker.holding && tracker.hold_pointer_id != Some(start.pointer.id))
                }) {
                    return;
                }
            } else if trackers.get(start_root).is_ok_and(|tracker| tracker.active) {
                let already_accepted = trackers
                    .get(start_root)
                    .is_ok_and(|tracker| tracker.is_pointer_accepted(start.pointer.id));
                let restart = trackers.get(start_root).is_ok_and(|tracker| {
                    tracker.pointer_id == start.pointer.id && tracker.accepted_pointers.len() <= 1
                });
                if already_accepted && !restart {
                    return;
                }
                if !already_accepted {
                    let scroll_axis = match states.get_mut(start_root) {
                        Ok(state) => state.axis,
                        Err(_) => return,
                    };
                    if !drag_source_reaches_scroll_view(
                        start.original_event_target(),
                        start_root,
                        scroll_axis,
                        &parents,
                        &dismissibles,
                        &nested_roots,
                        &tracks,
                        &bars,
                        &thumbs,
                    ) {
                        return;
                    }
                    let Ok(mut tracker) = trackers.get_mut(start_root) else {
                        return;
                    };
                    let Ok(state) = states.get_mut(start_root) else {
                        return;
                    };
                    if !state.physics.allows_user_scrolling() {
                        return;
                    }
                    if let Some(arena) = competition.arena.as_deref_mut() {
                        join_scroll_arena(
                            arena,
                            start.pointer.id,
                            start_root,
                            scroll_axis,
                            &parents,
                        );
                        if tracker.scrolling
                            && !arena.resolve_accepted(
                                start.pointer.id,
                                start_root,
                                scroll_arena_kind(scroll_axis),
                            )
                        {
                            return;
                        }
                    }
                    tracker.track_pointer(start.pointer.id);
                    tracker.ensure_pointer_track(start.pointer.id, now);
                    tracker.accept_pointer(start.pointer.id);
                    return;
                }
            }
            // Velocity held by a preceding pointer-down hold (the hold
            // already zeroed `scroll_velocity`); under Flutter
            // strategies another pressed pointer may turn it into a
            // drag.
            let held = trackers
                .get(start_root)
                .ok()
                .filter(|tracker| {
                    tracker.holding
                        && (tracker.hold_pointer_id == Some(start.pointer.id)
                            || strategy != MultitouchDragStrategy::Ignore)
                })
                .map(|tracker| {
                    (
                        tracker.hold_pointer_id,
                        tracker.saw_pointer_down,
                        tracker.held_velocity,
                    )
                });
            let held_velocity = held.map(|(_, _, velocity)| velocity);
            // A new drag finalizes a previous drag whose `PointerDragEnd`
            // never reached this root (an intermediate widget stopped its
            // propagation), so one swallowed release cannot wedge the view
            // until the next press.
            let previous_active = trackers.get(start_root).is_ok_and(|tracker| tracker.active);
            if previous_active
                && let (Ok(mut state), Ok(mut tracker)) =
                    (states.get_mut(start_root), trackers.get_mut(start_root))
            {
                finalize_scroll_drag(
                    &mut state,
                    &mut tracker,
                    start.pointer.id,
                    now,
                    reduced_motion,
                );
            }
            let scroll_axis = match states.get_mut(start_root) {
                Ok(state) => state.axis,
                Err(_) => return,
            };
            if !drag_source_reaches_scroll_view(
                start.original_event_target(),
                start_root,
                scroll_axis,
                &parents,
                &dismissibles,
                &nested_roots,
                &tracks,
                &bars,
                &thumbs,
            ) {
                return;
            }
            let Ok(mut tracker) = trackers.get_mut(start_root) else {
                return;
            };
            let Ok(mut state) = states.get_mut(start_root) else {
                return;
            };
            if !state.physics.allows_user_scrolling() {
                return;
            }
            // Measured fits-content views reject the drag (unless
            // `always_scrollable`) so children keep the gesture; unmeasured
            // views keep the historical permissive behaviour, which
            // `apply_user_offset` still gates per axis.
            if state.has_measured_extents() && !state.should_accept_user_offset() {
                return;
            }
            // Arena adoption join (WP-25-9/GEST-12, per-axis WP-27-1)
            // for synthetic streams that reach drag-start without a
            // press observer having run; idempotent after a press join.
            if let Some(arena) = competition.arena.as_deref_mut() {
                join_scroll_arena(arena, start.pointer.id, start_root, scroll_axis, &parents);
            }
            let carried_from = held_velocity.unwrap_or(state.scroll_velocity);
            tracker.carried_velocity = Vec2::new(
                state.physics.carried_momentum(carried_from.x),
                state.physics.carried_momentum(carried_from.y),
            );
            // The drag replaces any running activity (its velocity is held
            // for bouncing carried momentum, captured above).
            state.stop_momentum();
            state.animation = None;
            tracker.active = true;
            tracker.holding = false;
            tracker.hold_pointer_id = None;
            tracker.held_velocity = Vec2::ZERO;
            let initial_pointers = if strategy == MultitouchDragStrategy::Ignore {
                vec![start.pointer.id]
            } else {
                let mut pointers = tracker.tracked_pointers.clone();
                if !pointers.contains(&start.pointer.id) {
                    pointers.push(start.pointer.id);
                }
                pointers
            };
            let held_pointer =
                held.map(|(pointer, saw, _)| (pointer.unwrap_or(start.pointer.id), saw));
            tracker.begin_drag_pointers(&initial_pointers, now, held_pointer);
            tracker.tracked_pointers.clone_from(&initial_pointers);
            // #380: decide once per drag whether anything on the
            // hit→root path competes for this pointer. Uncontested
            // drags follow the finger from the first sample (the
            // lone-recognizer arena win in Flutter); contested drags
            // keep the discard-the-slop acceptance below. The arena
            // join above has already run, so membership is complete.
            tracker.uncontested = !configs
                .get(start_root)
                .is_ok_and(|view_config| view_config.always_keep_slop)
                && competition.is_uncontested(
                    start.original_event_target(),
                    start_root,
                    start.pointer.id,
                );
            // Capture this drag's resolved fling gate + velocity strategy
            // (kind-aware hit slop, Flutter `computeHitSlop` in
            // `isFlingGesture`) so the release finalize — including the
            // sync watchdog's — uses the same values the accept used.
            let kind = GesturePointerKind::from_pointer_id(start.pointer.id);
            let default_config = GestureConfig::default();
            let slops = compute_slops(kind, config.as_deref().unwrap_or(&default_config));
            // Per-view slop overrides (WP-4) layer over the gesture
            // resolution; absent config keeps the resolved values.
            let (hit_slop, _pan_slop) = configs
                .get(start_root)
                .ok()
                .map_or((slops.hit, slops.pan), |view_config| {
                    view_config.resolve_slops(kind, slops.hit, slops.pan)
                });
            tracker.fling_min_distance = hit_slop;
            // Capture the drag-start motion threshold the drag begins
            // with (SCROLL-03: Flutter's `ScrollDragController` is
            // constructed with the physics' threshold and starts
            // accumulating from zero — `widgets/scroll_activity.dart:263-273`).
            // Only bouncing (or an explicit policy override) sets one.
            tracker.drag_start_threshold = state.effective_drag_start_threshold();
            tracker.offset_since_stop = if tracker.drag_start_threshold.is_some() {
                [Some(0.0), Some(0.0)]
            } else {
                [None, None]
            };
            tracker.velocity_tracker_kind = config
                .as_deref()
                .map_or(VelocityTrackerKind::LeastSquares, |config| {
                    config.velocity_tracker_kind
                });
            tracker.saw_pointer_down = false;
            tracker.scrolling = false;
            tracker.pending = Vec2::ZERO;
            tracker.last_non_stationary_secs = now;
        },
    );

    let drag_root = root;
    commands.entity(root).observe(
        move |mut drag: On<PointerDrag>,
              time: Option<Res<Time>>,
              configs: Query<&ScrollConfig>,
              config: Option<Res<GestureConfig>>,
              mut input_focus: Option<ResMut<InputFocus>>,
              mut states: Query<&mut ScrollViewState>,
              mut trackers: Query<&mut ScrollDragTracker>,
              parents: Query<&ChildOf>,
              coordinators: Query<&NestedScrollCoordinator>,
              exempt: Query<(), With<KeyboardScrollExempt>>,
              mut arena: Option<ResMut<GestureArenaState>>,
              mut pointer_state: Option<ResMut<PointerState>>,
              mut tap_trackers: Query<&mut TapSlopTracker>,
              mut commands: Commands,
              space: PointerSpace| {
            if drag.button != PointerButton::Primary {
                return;
            }
            let distance = space.to_dp(drag.distance);
            let delta = space.to_dp(drag.delta);
            let Ok(mut tracker) = trackers.get_mut(drag_root) else {
                return;
            };
            if !tracker.active {
                return;
            }
            let now = time.as_deref().map_or_default(Time::elapsed_secs);
            let strategy = configs
                .get(drag_root)
                .map_or(MultitouchDragStrategy::Ignore, |view_config| {
                    view_config.multitouch_drag_strategy
                });
            let pointer_id = drag.pointer.id;
            match strategy {
                MultitouchDragStrategy::Ignore => {
                    if tracker.pointer_id != pointer_id {
                        return;
                    }
                }
                MultitouchDragStrategy::LatestPointer => {
                    if tracker.pointer_id != pointer_id {
                        // Flutter feeds the per-pointer velocity
                        // tracker even while `latestPointer` ignores the
                        // movement of non-active pointers.
                        if tracker.is_pointer_accepted(pointer_id) {
                            tracker.push_pointer_sample(pointer_id, now, distance);
                        }
                        return;
                    }
                }
                MultitouchDragStrategy::AverageBoundaryPointers
                | MultitouchDragStrategy::SumAllPointers => {
                    if !tracker.is_pointer_accepted(pointer_id) {
                        return;
                    }
                }
            }
            // S-13: a stillness of over 20 ms before this event loses
            // the carried momentum irreversibly, even though this very
            // event moves again (checked before `last_non_stationary_secs`
            // updates below).
            let _ = lose_carried_momentum_if_stationary(&mut tracker, now);
            if delta != Vec2::ZERO {
                tracker.last_non_stationary_secs = now;
            }
            tracker.push_pointer_sample(pointer_id, now, distance);

            // Slop stays aligned with the gesture layer and is kind-aware
            // (Flutter `computeHitSlop`/`computePanSlop`): a mouse drag
            // accepts past 1 px, a touch drag past the configured touch
            // slop (18 px by default). Single-axis views break on the hit
            // slop; a `Both` view behaves like Flutter's pan recognizer
            // and breaks on the pan slop (36 px touch / 2 px mouse).
            let kind = GesturePointerKind::from_pointer_id(drag.pointer.id);
            let default_config = GestureConfig::default();
            let slops = compute_slops(kind, config.as_deref().unwrap_or(&default_config));
            // Per-view slop overrides (WP-4) layer over the gesture
            // resolution (mouse keeps its 1 px precise default unless
            // the view overrides it).
            let (hit_slop, pan_slop) = configs
                .get(drag_root)
                .ok()
                .map_or((slops.hit, slops.pan), |view_config| {
                    view_config.resolve_slops(kind, slops.hit, slops.pan)
                });
            let Ok(state) = states.get_mut(drag_root) else {
                return;
            };
            let multitouch_delta =
                tracker.resolve_multitouch_delta(strategy, state.axis, pointer_id, delta, now);
            let was_scrolling = tracker.scrolling;
            let applied_pointer = if tracker.scrolling {
                multitouch_delta
            } else {
                tracker.pending += delta;
                // Directional (per-axis) slop, like Flutter's axis-locked
                // drag recognizers: perpendicular travel does not break
                // slop on a single-axis view. `Both` breaks on either axis
                // at the pan slop.
                //
                // Two acceptance shapes:
                //
                // * Uncontested (#380): the lone recognizer already won
                //   the arena at touch down, so the first nonzero axis
                //   travel breaks immediately and ships the full pending
                //   travel — nothing was ever discarded. Axis filtering
                //   still applies (perpendicular travel never applies on
                //   a single-axis view).
                // * Contested (#384): `DragStartBehavior.start` — the
                //   acceptance sample applies nothing: all pending travel
                //   accumulated up to and including the crossing sample
                //   is discarded (`gestures/monodrag.dart` `_checkDrag`
                //   shifts the initial position by the pending offset
                //   and emits no update), and only later increments
                //   apply. Measured in Flutter over a button: one 80 px
                //   move applies 0, ten 8 px moves apply 56 (acceptance
                //   at 24 px), mouse ten 8 px moves apply 72.
                let (triggered, applied) = if tracker.uncontested {
                    match state.axis {
                        ScrollAxis::Vertical => (
                            tracker.pending.y.abs() > 0.0,
                            Vec2::new(0.0, tracker.pending.y),
                        ),
                        ScrollAxis::Horizontal => (
                            tracker.pending.x.abs() > 0.0,
                            Vec2::new(tracker.pending.x, 0.0),
                        ),
                        ScrollAxis::Both => (tracker.pending != Vec2::ZERO, tracker.pending),
                    }
                } else {
                    let triggered = match state.axis {
                        ScrollAxis::Vertical => tracker.pending.y.abs() > hit_slop,
                        ScrollAxis::Horizontal => tracker.pending.x.abs() > hit_slop,
                        ScrollAxis::Both => {
                            tracker.pending.x.abs() > pan_slop || tracker.pending.y.abs() > pan_slop
                        }
                    };
                    // A zero resolved slop is the `DragStartBehavior.down`
                    // emulation (the Cupertino picker wheels configure
                    // zero slop so the first update carries the full
                    // displacement): replay the whole pending travel
                    // instead of discarding it.
                    let applied = match state.axis {
                        ScrollAxis::Vertical if hit_slop <= 0.0 => {
                            Vec2::new(0.0, tracker.pending.y)
                        }
                        ScrollAxis::Horizontal if hit_slop <= 0.0 => {
                            Vec2::new(tracker.pending.x, 0.0)
                        }
                        ScrollAxis::Both if pan_slop <= 0.0 => tracker.pending,
                        _ => Vec2::ZERO,
                    };
                    (triggered, applied)
                };
                if !triggered {
                    return;
                }
                // Arena accept (WP-25-9/GEST-12, per-axis WP-27-1):
                // the (axis-filtered) slop break is this recognizer's
                // accept moment. A member that already accepted (a
                // child drag on an earlier or the same sample — its
                // observer ran first and, when it accepted, stopped
                // this event before it could reach here) refuses; the
                // scroll then applies nothing on this or any later
                // sample of the press.
                if let Some(arena) = arena.as_deref_mut() {
                    let arena_kind = scroll_arena_kind(state.axis);
                    if !arena.resolve_accepted(drag.pointer.id, drag_root, arena_kind) {
                        return;
                    }
                    // Flutter's recognizer resolves all its arena
                    // entries on acceptance: every accepted pointer's
                    // scroll member accepts together.
                    for other in tracker.accepted_pointers.clone() {
                        if other != drag.pointer.id {
                            let _ = arena.resolve_accepted(other, drag_root, arena_kind);
                        }
                    }
                }
                // The drag won the arena: every tap below the root
                // loses (#386), marked or not.
                cancel_tap_presses_below_root(
                    &mut commands,
                    pointer_state.as_deref_mut(),
                    &parents,
                    &mut tap_trackers,
                    drag.original_event_target(),
                    drag_root,
                    drag.pointer.id,
                );
                tracker.scrolling = true;
                tracker.pending = Vec2::ZERO;
                applied
            };
            tracker.record_multitouch_delta(strategy, pointer_id, delta);

            // Drag-start motion threshold (SCROLL-03, bouncing only by
            // default): throttle the post-slop delta before it applies —
            // while accumulating travel applies nothing, the breaking
            // delta eases in at threshold / 3, and a >24 px delta passes
            // whole (Flutter `_adjustForScrollStartThreshold` runs in
            // pointer space, before its reverse negation, exactly here).
            // A fully throttled delta applies nothing this event, like
            // Flutter's early return on a zero adjusted offset.
            let applied_pointer =
                adjust_for_drag_start_threshold(&mut tracker, applied_pointer, now);
            if applied_pointer == Vec2::ZERO {
                return;
            }
            // Accepted scroll drags starve ancestor recognizers of
            // this sample; ancestor scroll views never take over the
            // gesture either (their own observers stay inactive and no
            // leftover is forwarded mid-drag).
            if tracker.scrolling {
                drag.propagate(false);
            }
            // Keyboard dismissal (WP-5/FEHL-09): the first event that
            // actually applies a drag offset is the scroll-start the
            // `onDrag` behavior keys on (Flutter's drag-details
            // scroll update). Later events of the same drag leave
            // focus alone.
            if !was_scrolling {
                let behavior = configs
                    .get(drag_root)
                    .map_or(ScrollViewKeyboardDismissBehavior::Manual, |view_config| {
                        view_config.keyboard_dismiss_behavior
                    });
                dismiss_keyboard_on_drag(drag_root, behavior, &mut input_focus, &parents, &exempt);
            }

            // Pointer moving up/left (negative delta) scrolls the content
            // forward (positive offset delta) on a normal direction; a
            // reversed direction flips the sign (WP-4 `reverse`, F-03 —
            // unified on `AxisDirection` in WP-3/SCROLL-04).
            let direction = configs.get(drag_root).map_or_else(
                |_| AxisDirection::from_axis_and_reverse(state.axis, false),
                |config| config.axis_direction_for(state.axis),
            );
            // Per-axis aware (issue #46): two-dimensional roots sign
            // each component by its own axis direction.
            let offset_delta = state.pointer_offset_delta(direction, applied_pointer);
            let source_directions = state.direction_pair(direction);
            // Coordinator distribution (WP-10/SCROLL-07): when this
            // drag root is a `NestedScrollCoordinator` inner, the
            // whole delta distributes through the coordinator table
            // (header collapses towards the end before the inners
            // scroll; inners scroll back towards the start before the
            // header expands); otherwise the single-view path below
            // keeps the gesture owned by this view. This view's tracker
            // stays leading either way; the release velocity crossing
            // the inner/outer boundary is the ballistic handoff's job
            // (`nested_ballistic`).
            if let Some(coordinator) = coordinators
                .iter()
                .find(|coordinator| coordinator.is_inner(drag_root))
                .map(|coordinator| (*coordinator).clone())
            {
                let snapshots: Vec<(Entity, NestedScrollSnapshot)> =
                    std::iter::once(coordinator.outer)
                        .chain(coordinator.inners.iter().copied())
                        .filter_map(|member| {
                            states
                                .get_mut(member)
                                .ok()
                                .map(|state| (member, NestedScrollSnapshot::from_state(&state)))
                        })
                        .collect();
                for (member, allocation) in distribute(offset_delta, &coordinator, &snapshots) {
                    let Ok(mut member_state) = states.get_mut(member) else {
                        continue;
                    };
                    if !member_state.physics.allows_user_scrolling()
                        || !member_state.should_accept_user_offset()
                    {
                        continue;
                    }
                    let member_direction = configs.get(member).map_or_else(
                        |_| AxisDirection::from_axis_and_reverse(member_state.axis, false),
                        |config| config.axis_direction_for(member_state.axis),
                    );
                    let requested = member_state.offset_delta_from(
                        source_directions,
                        member_direction,
                        allocation,
                    );
                    let _ = member_state.apply_user_offset(requested);
                }
            } else {
                let Ok(mut state) = states.get_mut(drag_root) else {
                    return;
                };
                // A continuous drag gesture that started on this view stays
                // owned by it for its whole lifetime: when the view reaches
                // its extent edge the excess is absorbed/clamped here and is
                // never handed to an ancestor view mid-gesture (the parent's
                // scrollbar must not take over a gesture that was scrolling
                // the child). Wheel notches remain separate events and keep
                // their own ancestor chain.
                let _ = state.apply_user_offset(offset_delta);
            }
        },
    );

    let end_root = root;
    commands.entity(root).observe(
        move |end: On<PointerDragEnd>,
              time: Option<Res<Time>>,
              configs: Query<&ScrollConfig>,
              motion: Option<Res<UiMotionConfig>>,
              mut states: Query<&mut ScrollViewState>,
              mut trackers: Query<&mut ScrollDragTracker>,
              mut arena: Option<ResMut<GestureArenaState>>| {
            if end.button != PointerButton::Primary {
                return;
            }
            let Ok(mut tracker) = trackers.get_mut(end_root) else {
                return;
            };
            let strategy = configs
                .get(end_root)
                .map_or(MultitouchDragStrategy::Ignore, |view_config| {
                    view_config.multitouch_drag_strategy
                });
            let pointer = end.pointer.id;
            if strategy == MultitouchDragStrategy::Ignore {
                // A drag-end from another pointer must not finalize (and
                // fling) the drag this pointer is driving, nor clear a
                // press-hold owned by another pointer.
                if (tracker.active && tracker.pointer_id != pointer)
                    || (tracker.holding && tracker.hold_pointer_id != Some(pointer))
                {
                    return;
                }
            } else if tracker.active {
                if !tracker.is_pointer_accepted(pointer) {
                    return;
                }
            } else if !(tracker.holding && tracker.hold_pointer_id == Some(pointer)) {
                return;
            }
            let Ok(mut state) = states.get_mut(end_root) else {
                return;
            };
            let now = time.as_deref().map_or_default(Time::elapsed_secs);
            let reduced_motion = motion.is_some_and(|motion| motion.reduced_motion);
            // Arena finish (WP-25-9/GEST-12, per-axis WP-27-1): a
            // drag that lost the arena to another member (its samples
            // may still have accumulated travel) clears without
            // seeding a fling; the scroll member then finishes
            // rejected, while a won scroll drag closes the arena in
            // its favour.
            let lost = scroll_lost_arena(arena.as_deref(), pointer, end_root, state.axis);
            let won = tracker.scrolling && !lost;
            let multi_pointer = strategy != MultitouchDragStrategy::Ignore && tracker.active;
            tracker.untrack_pointer(pointer);
            if multi_pointer {
                tracker.remove_accepted_pointer(pointer);
                if tracker.accepted_pointers.is_empty() {
                    if lost {
                        clear_drag_tracking(&mut tracker);
                    } else {
                        finalize_scroll_drag(
                            &mut state,
                            &mut tracker,
                            pointer,
                            now,
                            reduced_motion,
                        );
                    }
                }
            } else if lost {
                clear_drag_tracking(&mut tracker);
            } else {
                finalize_scroll_drag(&mut state, &mut tracker, pointer, now, reduced_motion);
            }
            if let Some(arena) = arena.as_deref_mut() {
                arena.finish_pointer(pointer, end_root, scroll_arena_kind(state.axis), won);
            }
        },
    );

    // Release of a press that never became a drag: end the hold and
    // discard the held velocity, so a tap on a coasting list stays stopped
    // (velocity remains zero; an out-of-range bouncing offset then settles
    // through the sync pass exactly like `goBallistic(0)`). Active drags
    // are left to `PointerDragEnd` / the sync watchdog, which seed the
    // fling. When an intermediate widget (a `Button`) swallows this
    // release before it reaches the root, the sync-pass watchdog performs
    // the same release from `ButtonInput`/`Touches` instead.
    let release_root = root;
    commands.entity(root).observe(
        move |release: On<PointerRelease>,
              time: Option<Res<Time>>,
              configs: Query<&ScrollConfig>,
              motion: Option<Res<UiMotionConfig>>,
              mut trackers: Query<&mut ScrollDragTracker>,
              mut states: Query<&mut ScrollViewState>,
              mut arena: Option<ResMut<GestureArenaState>>| {
            if release.button != PointerButton::Primary {
                return;
            }
            let Ok(mut tracker) = trackers.get_mut(release_root) else {
                return;
            };
            let strategy = configs
                .get(release_root)
                .map_or(MultitouchDragStrategy::Ignore, |view_config| {
                    view_config.multitouch_drag_strategy
                });
            let pointer = release.pointer.id;
            tracker.untrack_pointer(pointer);
            if strategy != MultitouchDragStrategy::Ignore && tracker.active {
                if !tracker.is_pointer_accepted(pointer) {
                    return;
                }
                let Ok(mut state) = states.get_mut(release_root) else {
                    return;
                };
                let axis = state.axis;
                let now = time.as_deref().map_or_default(Time::elapsed_secs);
                let reduced_motion = motion.is_some_and(|motion| motion.reduced_motion);
                let lost = scroll_lost_arena(arena.as_deref(), pointer, release_root, axis);
                let won = tracker.scrolling && !lost;
                tracker.remove_accepted_pointer(pointer);
                if tracker.accepted_pointers.is_empty() {
                    if lost {
                        clear_drag_tracking(&mut tracker);
                    } else {
                        finalize_scroll_drag(
                            &mut state,
                            &mut tracker,
                            pointer,
                            now,
                            reduced_motion,
                        );
                    }
                }
                if let Some(arena) = arena.as_deref_mut() {
                    arena.finish_pointer(pointer, release_root, scroll_arena_kind(axis), won);
                }
                return;
            }
            if !tracker.holding || tracker.active || tracker.hold_pointer_id != Some(pointer) {
                return;
            }
            tracker.holding = false;
            tracker.hold_pointer_id = None;
            tracker.held_velocity = Vec2::ZERO;
            tracker.saw_pointer_down = false;
            // The press never dragged: reject the scroll arena
            // member so the next press starts from a clean arena
            // (WP-25-9/GEST-12, per-axis WP-27-1).
            if let Some(arena) = arena.as_deref_mut() {
                let kind = states
                    .get(release_root)
                    .map_or(GestureArenaKind::ScrollDrag, |state| {
                        scroll_arena_kind(state.axis)
                    });
                arena.finish_pointer(pointer, release_root, kind, false);
            }
        },
    );

    let cancel_root = root;
    commands.entity(root).observe(
        move |cancel: On<PointerCancel>,
              configs: Query<&ScrollConfig>,
              mut trackers: Query<&mut ScrollDragTracker>,
              states: Query<&ScrollViewState>,
              mut arena: Option<ResMut<GestureArenaState>>| {
            let Ok(mut tracker) = trackers.get_mut(cancel_root) else {
                return;
            };
            let strategy = configs
                .get(cancel_root)
                .map_or(MultitouchDragStrategy::Ignore, |view_config| {
                    view_config.multitouch_drag_strategy
                });
            let pointer = cancel.pointer.id;
            let multi_active = strategy != MultitouchDragStrategy::Ignore && tracker.active;
            if multi_active {
                if !tracker.is_pointer_accepted(pointer) {
                    return;
                }
            } else {
                if tracker.active && tracker.pointer_id != pointer {
                    return;
                }
                if tracker.holding && tracker.hold_pointer_id.is_some_and(|id| id != pointer) {
                    return;
                }
            }
            tracker.untrack_pointer(pointer);
            // Flutter cancels to `goBallistic(0)`: no fling, but a
            // rubber-banded overscroll still springs back (the sync pass
            // settles out-of-range positions once the hold is cleared).
            // Arena finish (WP-25-9/GEST-12, per-axis WP-27-1): an
            // accepted scroll drag closes the arena in its favour,
            // any other outcome rejects this member.
            let axis = states
                .get(cancel_root)
                .map_or(ScrollAxis::Both, |state| state.axis);
            let won = tracker.scrolling
                && !scroll_lost_arena(arena.as_deref(), pointer, cancel_root, axis);
            if multi_active {
                tracker.remove_accepted_pointer(pointer);
                if tracker.accepted_pointers.is_empty() {
                    clear_drag_tracking(&mut tracker);
                }
            } else {
                clear_drag_tracking(&mut tracker);
            }
            if let Some(arena) = arena.as_deref_mut() {
                arena.finish_pointer(pointer, cancel_root, scroll_arena_kind(axis), won);
            }
        },
    );
}
