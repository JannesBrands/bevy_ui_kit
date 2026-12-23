//! Public drag/pan recognizers for `GestureDetector`/`InkWell` surfaces
//! (G-02/G-03-lite in the parity plan).
//!
//! Flutter builds a drag/pan recognizer only when the matching callback is
//! non-null (`widgets/gesture_detector.dart`); this module follows the same
//! rule. A recognizer family activates only when at least one of its
//! callbacks is registered on [`GestureCallbacks`], and its entity events
//! mirror those callbacks.
//!
//! Registering only an event observer therefore does *not* activate
//! recognition: register the matching callback (a no-op closure is enough)
//! alongside the observer.
//!
//! Four families compete per surface, mirroring Flutter's recognizer set:
//! vertical drag, horizontal drag, generic drag, and pan.
//!
//! Acceptance is kind-aware (Flutter `computeHitSlop` for drag and the
//! directional families, `computePanSlop` for pan; see
//! [`super::gesture_types::compute_slops`]):
//!
//! - The generic and directional recognizers accept past the hit slop
//!   (touch 18 px / mouse 1 px by default); pan accepts past the pan slop
//!   (36 px / 2 px).
//! - Directional families measure axis-filtered travel only
//!   (`_getDeltaForDetails` in `gestures/monodrag.dart` zeroes the cross
//!   axis), so a horizontal drag never accepts on vertical movement. Their
//!   update deltas and release velocities are axis-filtered too, with
//!   `primary_delta` / `primary_velocity` set.
//!
//! Like Flutter's monodrag recognizers, the down callback fires
//! synchronously at press, the start callback fires on the accepting move,
//! and update callbacks start with the *next* move (the accepting move's
//! delta is the slop travel, not an update).
//!
//! Release velocities come from the configured `VelocityTrackerKind`
//! estimate over the tracked absolute-position samples. Single-pointer
//! only: the first pressed pointer owns the recognizers, mirroring
//! Flutter's primary-pointer tracking for drags.
//!
//! Terminal semantics follow Flutter's `_DragState` machine
//! (`didStopTrackingLastPointer`, `gestures/monodrag.dart:759-764`). A
//! recognizer still in the `possible` state (pointer cancelled, released
//! before its slop, or rejected by the arena) fires its cancel callback,
//! while an *accepted* recognizer fires end (with the velocity estimate)
//! on the same terminal events.
//!
//! Acceptance resolves the gesture arena ([`super::gesture_arena`]): a
//! drag-family recognizer that crosses its slop first
//!
//! - wins the pointer and cancels its still-possible sibling families on
//!   the surface,
//! - rejects the tap/long-press members of every competing surface,
//! - stops `PointerDrag` propagation, so ancestors (including enclosing
//!   scroll views) stop receiving samples.
//!
//! An ancestor recognizer starved this way answers the press's
//! release/cancel with its cancel callback.

use super::gesture_arena::{
    ArenaMode, GestureArenaKind, GestureArenaState, arena_mode_or_default, join_drag_family,
};
use super::gesture_core::{GestureCallbacks, GestureState};
use super::gesture_pending::emit_tap_cancel_on_reject;
use super::gesture_types::{
    DragDownDetails, DragDownHandler, DragEndDetails, DragEndHandler, DragStartDetails,
    DragStartHandler, DragUpdateDetails, DragUpdateHandler, GestureConfig, GestureDragCancelled,
    GestureDragDown, GestureDragEnded, GestureDragStarted, GestureDragUpdated,
    GestureHorizontalDragCancelled, GestureHorizontalDragDown, GestureHorizontalDragEnded,
    GestureHorizontalDragStarted, GestureHorizontalDragUpdated, GesturePanCancelled,
    GesturePanDown, GesturePanEnded, GesturePanStarted, GesturePanUpdated, GesturePointerKind,
    GestureSlops, GestureVerticalDragCancelled, GestureVerticalDragDown, GestureVerticalDragEnded,
    GestureVerticalDragStarted, GestureVerticalDragUpdated, TapHandler, gesture_clock, slops_for,
};
use super::pointer_space::SurfaceGeometry;
use crate::core::{MAX_ANCESTOR_WALK, hierarchy_depth};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::math::Vec2;
use bevy::picking::events::{
    PointerCancel, PointerDrag, PointerDragEnd, PointerDragStart, PointerPress, PointerRelease,
};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::time::Time;
use std::sync::Arc;

/// Maximum retained `(time_secs, position)` samples for the release
/// velocity estimate (Flutter's `VelocityTracker._historySize = 20`,
/// `gestures/velocity_tracker.dart`).
const MAX_DRAG_SAMPLES: usize = 20;

/// Lifecycle of one drag-family recognizer for the tracked press,
/// mirroring Flutter's `_DragState` (`gestures/monodrag.dart`): `ready`
/// is [`Self::Idle`] here, then `possible`, then `accepted`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum DragFamilyLifecycle {
    /// The recognizer does not participate in this press (no callback
    /// registered, or the arena already rejected it at press).
    #[default]
    Idle,
    /// Press seen (down fired), arena not yet won (`possible`): a
    /// terminal pointer event or an arena reject fires cancel.
    Possible,
    /// The recognizer accepted (crossed its slop and won the arena): a
    /// terminal pointer event fires end with the velocity estimate.
    Accepted,
    /// Cancel already fired for this press (arena reject while
    /// `possible`); the terminal sweep stays silent for this family.
    Cancelled,
}

/// One drag-recognizer family tracked by [`DragGestureState`], in
/// Flutter's `GestureDetector` construction order (vertical, horizontal,
/// then the two-axis families).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum DragFamily {
    /// Vertical drag recognizer (`on_vertical_drag_*` callbacks).
    Vertical,
    /// Horizontal drag recognizer (`on_horizontal_drag_*` callbacks).
    Horizontal,
    /// Generic two-axis drag recognizer (`on_drag_*` callbacks).
    Drag,
    /// Pan recognizer (`on_pan_*` callbacks), using the pan slop.
    Pan,
}

impl DragFamily {
    /// All families in acceptance/down emission order.
    const ALL: [Self; 4] = [Self::Vertical, Self::Horizontal, Self::Drag, Self::Pan];

    /// The arena kind this family competes as.
    const fn arena_kind(self) -> GestureArenaKind {
        match self {
            Self::Vertical => GestureArenaKind::VerticalDrag,
            Self::Horizontal => GestureArenaKind::HorizontalDrag,
            Self::Drag => GestureArenaKind::Drag,
            Self::Pan => GestureArenaKind::Pan,
        }
    }

    /// Whether any callback of this family is registered (Flutter builds
    /// the recognizer only then).
    fn active(self, callbacks: Option<&GestureCallbacks>) -> bool {
        match self {
            Self::Vertical => vertical_family_active(callbacks),
            Self::Horizontal => horizontal_family_active(callbacks),
            Self::Drag => drag_family_active(callbacks),
            Self::Pan => pan_family_active(callbacks),
        }
    }

    /// Zeroes the cross axis for directional families (Flutter's
    /// `_getDeltaForDetails`); identity for the two-axis families.
    const fn axis_filter(self, value: Vec2) -> Vec2 {
        match self {
            Self::Vertical => Vec2::new(0.0, value.y),
            Self::Horizontal => Vec2::new(value.x, 0.0),
            Self::Drag | Self::Pan => value,
        }
    }

    /// Primary-axis component (`primaryDelta`/`primaryVelocity`):
    /// `Some` only for the directional families.
    const fn primary(self, value: Vec2) -> Option<f32> {
        match self {
            Self::Vertical => Some(value.y),
            Self::Horizontal => Some(value.x),
            Self::Drag | Self::Pan => None,
        }
    }

    /// Whether travel from the press origin accepts this family:
    /// axis-filtered displacement past the hit slop for the directional
    /// and generic drag families, Euclidean past the pan slop for pan
    /// (Flutter's `hasSufficientGlobalDistanceToAccept` per subclass).
    fn exceeds_slop(self, distance: Vec2, slops: GestureSlops) -> bool {
        match self {
            Self::Vertical => distance.y.abs() > slops.hit,
            Self::Horizontal => distance.x.abs() > slops.hit,
            Self::Drag => distance.length() > slops.hit,
            Self::Pan => distance.length() > slops.pan,
        }
    }
}

/// Drag/pan recognizer tracking state for one gesture surface.
///
/// Attached next to [`super::gesture_core::GestureState`] by the surface
/// spawn path; the fields describe the *current* primary-pointer drag
/// (pending, accepted, or idle). Read them to paint drag feedback without
/// re-deriving slop acceptance.
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the accepted flags mirror Flutter's per-recognizer public state and the sibling lifecycles; grouping them would break downstream field access"
)]
pub struct DragGestureState {
    /// Pointer owning the current drag/pan tracking, if a primary press
    /// is being tracked.
    pub primary_pointer: Option<PointerId>,
    /// Global/screen position where the tracked press started.
    pub press_position: Vec2,
    /// Global/screen position of the most recent tracked sample.
    pub last_position: Vec2,
    /// Device kind of the tracked pointer (drives slop resolution).
    pub kind: GesturePointerKind,
    /// Whether the generic drag recognizer accepted this press.
    pub drag_accepted: bool,
    /// Whether the pan recognizer accepted this press.
    pub pan_accepted: bool,
    /// Whether the horizontal drag recognizer accepted this press.
    pub horizontal_accepted: bool,
    /// Whether the vertical drag recognizer accepted this press.
    pub vertical_accepted: bool,
    /// Lifecycle of the generic drag recognizer for this press.
    pub drag_lifecycle: DragFamilyLifecycle,
    /// Lifecycle of the pan recognizer for this press.
    pub pan_lifecycle: DragFamilyLifecycle,
    /// Lifecycle of the horizontal drag recognizer for this press.
    pub horizontal_lifecycle: DragFamilyLifecycle,
    /// Lifecycle of the vertical drag recognizer for this press.
    pub vertical_lifecycle: DragFamilyLifecycle,
    /// Whether Bevy's backend drag-start already fired for this press.
    pub backend_drag_started: bool,
    /// `(time_secs, absolute position)` samples, oldest first, capped at
    /// the 20-sample tracker history; feeds the release velocity estimate.
    pub samples: Vec<(f32, Vec2)>,
}

impl Default for DragGestureState {
    fn default() -> Self {
        Self {
            primary_pointer: None,
            press_position: Vec2::ZERO,
            last_position: Vec2::ZERO,
            kind: GesturePointerKind::Unknown,
            drag_accepted: false,
            pan_accepted: false,
            horizontal_accepted: false,
            vertical_accepted: false,
            drag_lifecycle: DragFamilyLifecycle::Idle,
            pan_lifecycle: DragFamilyLifecycle::Idle,
            horizontal_lifecycle: DragFamilyLifecycle::Idle,
            vertical_lifecycle: DragFamilyLifecycle::Idle,
            backend_drag_started: false,
            samples: Vec::new(),
        }
    }
}

impl DragGestureState {
    /// Whether a primary press is currently being tracked for drag/pan.
    #[must_use]
    pub const fn is_tracking(&self) -> bool {
        self.primary_pointer.is_some()
    }

    /// Displacement from the press origin to the most recent sample.
    #[must_use]
    pub fn distance_from_press(&self) -> Vec2 {
        self.last_position - self.press_position
    }

    /// Clears all tracking after release/cancel.
    pub fn clear(&mut self) {
        self.primary_pointer = None;
        self.press_position = Vec2::ZERO;
        self.last_position = Vec2::ZERO;
        self.kind = GesturePointerKind::Unknown;
        self.drag_accepted = false;
        self.pan_accepted = false;
        self.horizontal_accepted = false;
        self.vertical_accepted = false;
        self.drag_lifecycle = DragFamilyLifecycle::Idle;
        self.pan_lifecycle = DragFamilyLifecycle::Idle;
        self.horizontal_lifecycle = DragFamilyLifecycle::Idle;
        self.vertical_lifecycle = DragFamilyLifecycle::Idle;
        self.backend_drag_started = false;
        self.samples.clear();
    }

    /// Starts tracking `pointer` at `position`/`now_secs`.
    fn begin(&mut self, pointer: PointerId, position: Vec2, now_secs: f32) {
        self.clear();
        self.primary_pointer = Some(pointer);
        self.press_position = position;
        self.last_position = position;
        self.kind = GesturePointerKind::from_pointer_id(pointer);
        self.samples.push((now_secs, position));
    }

    /// Lifecycle of `family` for the tracked press.
    const fn lifecycle(&self, family: DragFamily) -> DragFamilyLifecycle {
        match family {
            DragFamily::Vertical => self.vertical_lifecycle,
            DragFamily::Horizontal => self.horizontal_lifecycle,
            DragFamily::Drag => self.drag_lifecycle,
            DragFamily::Pan => self.pan_lifecycle,
        }
    }

    /// Moves `family` to `lifecycle`, keeping the `*_accepted` flags in
    /// sync (`Accepted` is the only accepting state).
    fn set_lifecycle(&mut self, family: DragFamily, lifecycle: DragFamilyLifecycle) {
        let accepted = lifecycle == DragFamilyLifecycle::Accepted;
        match family {
            DragFamily::Vertical => {
                self.vertical_lifecycle = lifecycle;
                self.vertical_accepted = accepted;
            }
            DragFamily::Horizontal => {
                self.horizontal_lifecycle = lifecycle;
                self.horizontal_accepted = accepted;
            }
            DragFamily::Drag => {
                self.drag_lifecycle = lifecycle;
                self.drag_accepted = accepted;
            }
            DragFamily::Pan => {
                self.pan_lifecycle = lifecycle;
                self.pan_accepted = accepted;
            }
        }
    }

    /// Appends a sample, keeping the newest [`MAX_DRAG_SAMPLES`].
    fn push_sample(&mut self, now_secs: f32, position: Vec2) {
        self.samples.push((now_secs, position));
        while self.samples.len() > MAX_DRAG_SAMPLES {
            self.samples.remove(0);
        }
    }
}

/// Whether the generic drag recognizer is active (any drag callback set,
/// including down/cancel alone — Flutter's construction rule).
fn drag_family_active(callbacks: Option<&GestureCallbacks>) -> bool {
    callbacks.is_some_and(|callbacks| {
        callbacks.on_drag_down.is_some()
            || callbacks.on_drag_start.is_some()
            || callbacks.on_drag_update.is_some()
            || callbacks.on_drag_end.is_some()
            || callbacks.on_drag_cancel.is_some()
    })
}

/// Whether the pan recognizer is active (any pan callback set).
fn pan_family_active(callbacks: Option<&GestureCallbacks>) -> bool {
    callbacks.is_some_and(|callbacks| {
        callbacks.on_pan_down.is_some()
            || callbacks.on_pan_start.is_some()
            || callbacks.on_pan_update.is_some()
            || callbacks.on_pan_end.is_some()
            || callbacks.on_pan_cancel.is_some()
    })
}

/// Whether the horizontal drag recognizer is active.
fn horizontal_family_active(callbacks: Option<&GestureCallbacks>) -> bool {
    callbacks.is_some_and(|callbacks| {
        callbacks.on_horizontal_drag_down.is_some()
            || callbacks.on_horizontal_drag_start.is_some()
            || callbacks.on_horizontal_drag_update.is_some()
            || callbacks.on_horizontal_drag_end.is_some()
            || callbacks.on_horizontal_drag_cancel.is_some()
    })
}

/// Whether the vertical drag recognizer is active.
fn vertical_family_active(callbacks: Option<&GestureCallbacks>) -> bool {
    callbacks.is_some_and(|callbacks| {
        callbacks.on_vertical_drag_down.is_some()
            || callbacks.on_vertical_drag_start.is_some()
            || callbacks.on_vertical_drag_update.is_some()
            || callbacks.on_vertical_drag_end.is_some()
            || callbacks.on_vertical_drag_cancel.is_some()
    })
}

/// The down handler registered for `family`, if any.
fn family_down_handler(
    callbacks: Option<&GestureCallbacks>,
    family: DragFamily,
) -> Option<&Arc<DragDownHandler>> {
    let callbacks = callbacks?;
    match family {
        DragFamily::Vertical => callbacks.on_vertical_drag_down.as_ref(),
        DragFamily::Horizontal => callbacks.on_horizontal_drag_down.as_ref(),
        DragFamily::Drag => callbacks.on_drag_down.as_ref(),
        DragFamily::Pan => callbacks.on_pan_down.as_ref(),
    }
}

/// The start handler registered for `family`, if any.
fn family_start_handler(
    callbacks: Option<&GestureCallbacks>,
    family: DragFamily,
) -> Option<&Arc<DragStartHandler>> {
    let callbacks = callbacks?;
    match family {
        DragFamily::Vertical => callbacks.on_vertical_drag_start.as_ref(),
        DragFamily::Horizontal => callbacks.on_horizontal_drag_start.as_ref(),
        DragFamily::Drag => callbacks.on_drag_start.as_ref(),
        DragFamily::Pan => callbacks.on_pan_start.as_ref(),
    }
}

/// The update handler registered for `family`, if any.
fn family_update_handler(
    callbacks: Option<&GestureCallbacks>,
    family: DragFamily,
) -> Option<&Arc<DragUpdateHandler>> {
    let callbacks = callbacks?;
    match family {
        DragFamily::Vertical => callbacks.on_vertical_drag_update.as_ref(),
        DragFamily::Horizontal => callbacks.on_horizontal_drag_update.as_ref(),
        DragFamily::Drag => callbacks.on_drag_update.as_ref(),
        DragFamily::Pan => callbacks.on_pan_update.as_ref(),
    }
}

/// The end handler registered for `family`, if any.
fn family_end_handler(
    callbacks: Option<&GestureCallbacks>,
    family: DragFamily,
) -> Option<&Arc<DragEndHandler>> {
    let callbacks = callbacks?;
    match family {
        DragFamily::Vertical => callbacks.on_vertical_drag_end.as_ref(),
        DragFamily::Horizontal => callbacks.on_horizontal_drag_end.as_ref(),
        DragFamily::Drag => callbacks.on_drag_end.as_ref(),
        DragFamily::Pan => callbacks.on_pan_end.as_ref(),
    }
}

/// The cancel handler registered for `family`, if any.
fn family_cancel_handler(
    callbacks: Option<&GestureCallbacks>,
    family: DragFamily,
) -> Option<&Arc<TapHandler>> {
    let callbacks = callbacks?;
    match family {
        DragFamily::Vertical => callbacks.on_vertical_drag_cancel.as_ref(),
        DragFamily::Horizontal => callbacks.on_horizontal_drag_cancel.as_ref(),
        DragFamily::Drag => callbacks.on_drag_cancel.as_ref(),
        DragFamily::Pan => callbacks.on_pan_cancel.as_ref(),
    }
}

/// Whether the arena would let `family` emit for this press: families
/// join the arena at press, and a family already rejected there (an
/// earlier accepter on this pointer) never enters the `possible` state,
/// so it fires neither down nor cancel. Without an arena resource every
/// active family is possible.
fn family_possible(
    arena: Option<&GestureArenaState>,
    pointer: PointerId,
    entity: Entity,
    family: DragFamily,
    active: bool,
) -> bool {
    active && arena.is_none_or(|arena| arena.emission_allowed(pointer, entity, family.arena_kind()))
}

/// Fires the down callback/event of every family that just entered the
/// `possible` state (Flutter's `_checkDown` at pointer-add time).
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive down emission over the observer inputs"
)]
fn emit_family_downs(
    state: &DragGestureState,
    callbacks: Option<&GestureCallbacks>,
    entity: Entity,
    surfaces: &SurfaceGeometry,
    commands: &mut Commands,
) {
    let local = surfaces.local_position(entity, state.press_position);
    let details = DragDownDetails {
        global_position: state.press_position,
        local_position: local,
    };
    for family in DragFamily::ALL {
        if state.lifecycle(family) != DragFamilyLifecycle::Possible {
            continue;
        }
        if let Some(callback) = family_down_handler(callbacks, family) {
            callback(entity, details);
        }
        match family {
            DragFamily::Vertical => {
                commands.trigger(GestureVerticalDragDown {
                    entity,
                    global_position: details.global_position,
                    local_position: details.local_position,
                });
            }
            DragFamily::Horizontal => {
                commands.trigger(GestureHorizontalDragDown {
                    entity,
                    global_position: details.global_position,
                    local_position: details.local_position,
                });
            }
            DragFamily::Drag => {
                commands.trigger(GestureDragDown {
                    entity,
                    global_position: details.global_position,
                    local_position: details.local_position,
                });
            }
            DragFamily::Pan => {
                commands.trigger(GesturePanDown {
                    entity,
                    global_position: details.global_position,
                    local_position: details.local_position,
                });
            }
        }
    }
}

/// Cancels one `possible` family (Flutter's `_checkCancel`): marks it
/// [`DragFamilyLifecycle::Cancelled`] so the terminal sweep stays silent,
/// then fires the cancel callback/event. Callers assert the family is
/// `possible`; other lifecycles are left untouched.
fn emit_family_cancel(
    state: &mut DragGestureState,
    family: DragFamily,
    callbacks: Option<&GestureCallbacks>,
    entity: Entity,
    commands: &mut Commands,
) {
    if state.lifecycle(family) != DragFamilyLifecycle::Possible {
        return;
    }
    state.set_lifecycle(family, DragFamilyLifecycle::Cancelled);
    if let Some(callback) = family_cancel_handler(callbacks, family) {
        callback(entity);
    }
    match family {
        DragFamily::Vertical => {
            commands.trigger(GestureVerticalDragCancelled { entity });
        }
        DragFamily::Horizontal => {
            commands.trigger(GestureHorizontalDragCancelled { entity });
        }
        DragFamily::Drag => {
            commands.trigger(GestureDragCancelled { entity });
        }
        DragFamily::Pan => {
            commands.trigger(GesturePanCancelled { entity });
        }
    }
}

/// Cancels every still-`possible` sibling of the accepting `winner`
/// (the arena reject Flutter delivers via `rejectGesture` when a member
/// accepts). The winner itself is already `Accepted`, never `Possible`.
fn emit_sibling_cancels(
    state: &mut DragGestureState,
    callbacks: Option<&GestureCallbacks>,
    entity: Entity,
    commands: &mut Commands,
) {
    for family in DragFamily::ALL {
        emit_family_cancel(state, family, callbacks, entity, commands);
    }
}

/// Fires the start callback/event of an accepting `family`.
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive start emission over the observer inputs"
)]
fn emit_family_start(
    family: DragFamily,
    callbacks: Option<&GestureCallbacks>,
    entity: Entity,
    details: &DragStartDetails,
    commands: &mut Commands,
) {
    if let Some(callback) = family_start_handler(callbacks, family) {
        callback(entity, *details);
    }
    match family {
        DragFamily::Vertical => {
            commands.trigger(GestureVerticalDragStarted {
                entity,
                global_position: details.global_position,
                local_position: details.local_position,
                kind: details.kind,
                source_timestamp_secs: details.source_timestamp_secs,
            });
        }
        DragFamily::Horizontal => {
            commands.trigger(GestureHorizontalDragStarted {
                entity,
                global_position: details.global_position,
                local_position: details.local_position,
                kind: details.kind,
                source_timestamp_secs: details.source_timestamp_secs,
            });
        }
        DragFamily::Drag => {
            commands.trigger(GestureDragStarted {
                entity,
                global_position: details.global_position,
                local_position: details.local_position,
                kind: details.kind,
                source_timestamp_secs: details.source_timestamp_secs,
            });
        }
        DragFamily::Pan => {
            commands.trigger(GesturePanStarted {
                entity,
                global_position: details.global_position,
                local_position: details.local_position,
                kind: details.kind,
                source_timestamp_secs: details.source_timestamp_secs,
            });
        }
    }
}

/// Fires the update callback/event of an accepted `family` moved.
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive update emission over the observer inputs"
)]
fn emit_family_update(
    family: DragFamily,
    callbacks: Option<&GestureCallbacks>,
    entity: Entity,
    details: &DragUpdateDetails,
    commands: &mut Commands,
) {
    if let Some(callback) = family_update_handler(callbacks, family) {
        callback(entity, *details);
    }
    match family {
        DragFamily::Vertical => {
            commands.trigger(GestureVerticalDragUpdated {
                entity,
                global_position: details.global_position,
                local_position: details.local_position,
                delta: details.delta,
                source_timestamp_secs: details.source_timestamp_secs,
            });
        }
        DragFamily::Horizontal => {
            commands.trigger(GestureHorizontalDragUpdated {
                entity,
                global_position: details.global_position,
                local_position: details.local_position,
                delta: details.delta,
                source_timestamp_secs: details.source_timestamp_secs,
            });
        }
        DragFamily::Drag => {
            commands.trigger(GestureDragUpdated {
                entity,
                global_position: details.global_position,
                local_position: details.local_position,
                delta: details.delta,
                source_timestamp_secs: details.source_timestamp_secs,
            });
        }
        DragFamily::Pan => {
            commands.trigger(GesturePanUpdated {
                entity,
                global_position: details.global_position,
                local_position: details.local_position,
                delta: details.delta,
                source_timestamp_secs: details.source_timestamp_secs,
            });
        }
    }
}

/// Fires the end callback/event of an accepted `family` whose press ended.
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive end emission over the observer inputs"
)]
fn emit_family_end(
    family: DragFamily,
    callbacks: Option<&GestureCallbacks>,
    entity: Entity,
    details: &DragEndDetails,
    commands: &mut Commands,
) {
    if let Some(callback) = family_end_handler(callbacks, family) {
        callback(entity, *details);
    }
    match family {
        DragFamily::Vertical => {
            commands.trigger(GestureVerticalDragEnded {
                entity,
                global_position: details.global_position,
                local_position: details.local_position,
                velocity: details.velocity,
            });
        }
        DragFamily::Horizontal => {
            commands.trigger(GestureHorizontalDragEnded {
                entity,
                global_position: details.global_position,
                local_position: details.local_position,
                velocity: details.velocity,
            });
        }
        DragFamily::Drag => {
            commands.trigger(GestureDragEnded {
                entity,
                global_position: details.global_position,
                local_position: details.local_position,
                velocity: details.velocity,
            });
        }
        DragFamily::Pan => {
            commands.trigger(GesturePanEnded {
                entity,
                global_position: details.global_position,
                local_position: details.local_position,
                velocity: details.velocity,
            });
        }
    }
}

/// Settles the arena memberships of a terminated press: accepted
/// families close their arena (resolving the recorded win), the rest
/// reject themselves. `accepted` is indexed like [`DragFamily::ALL`].
fn finish_drag_arena(
    arena: &mut GestureArenaState,
    pointer: PointerId,
    entity: Entity,
    accepted: [bool; 4],
) {
    for (family, won) in DragFamily::ALL.into_iter().zip(accepted) {
        arena.finish_pointer(pointer, entity, family.arena_kind(), won);
    }
}

/// Registers drag/pan tracking at primary press.
///
/// Only the first pointer is tracked; a press while another pointer owns
/// the recognizer is ignored (Flutter's primary-pointer rule for drags).
pub(super) fn on_drag_gesture_pointer_press(
    mut press: On<PointerPress>,
    time: Option<Res<Time>>,
    mut states: Query<&mut DragGestureState>,
    callbacks: Query<&GestureCallbacks>,
    parents: Query<&ChildOf>,
    modes: Query<&ArenaMode>,
    surfaces: SurfaceGeometry,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    let entity = press.entity;
    let callbacks_ref = callbacks.get(entity).ok();
    let vertical_active = vertical_family_active(callbacks_ref);
    let horizontal_active = horizontal_family_active(callbacks_ref);
    let drag_active = drag_family_active(callbacks_ref);
    let pan_active = pan_family_active(callbacks_ref);
    if !vertical_active && !horizontal_active && !drag_active && !pan_active {
        return;
    }
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    if state.primary_pointer.is_some() {
        return;
    }
    let mut possible = [vertical_active, horizontal_active, drag_active, pan_active];
    if let Some(arena) = arena.as_deref_mut() {
        let mode = arena_mode_or_default(&modes, entity);
        let eager = join_drag_family(
            arena,
            press.pointer.id,
            entity,
            hierarchy_depth(&parents, entity, MAX_ANCESTOR_WALK),
            &mode,
            drag_active,
            pan_active,
            horizontal_active,
            vertical_active,
        );
        if eager {
            press.propagate(false);
        }
        for (index, family) in DragFamily::ALL.iter().enumerate() {
            possible[index] = family_possible(
                Some(arena),
                press.pointer.id,
                entity,
                *family,
                possible[index],
            );
        }
        if !possible.iter().any(|is_possible| *is_possible) {
            return;
        }
    }
    let (_, now) = gesture_clock(time.as_deref());
    state.begin(press.pointer.id, press.pointer.position, now);
    for (family, is_possible) in DragFamily::ALL.iter().zip(possible) {
        if is_possible {
            state.set_lifecycle(*family, DragFamilyLifecycle::Possible);
        }
    }
    emit_family_downs(&state, callbacks_ref, entity, &surfaces, &mut commands);
}

/// Marks the backend drag-start for the tracked pointer (adoption path for
/// synthetic streams that start at `PointerDragStart` without a press).
pub(super) fn on_drag_gesture_drag_start(
    mut start: On<PointerDragStart>,
    time: Option<Res<Time>>,
    mut states: Query<&mut DragGestureState>,
    callbacks: Query<&GestureCallbacks>,
    parents: Query<&ChildOf>,
    modes: Query<&ArenaMode>,
    surfaces: SurfaceGeometry,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    if start.button != PointerButton::Primary {
        return;
    }
    let entity = start.entity;
    let callbacks_ref = callbacks.get(entity).ok();
    let vertical_active = vertical_family_active(callbacks_ref);
    let horizontal_active = horizontal_family_active(callbacks_ref);
    let drag_active = drag_family_active(callbacks_ref);
    let pan_active = pan_family_active(callbacks_ref);
    if !vertical_active && !horizontal_active && !drag_active && !pan_active {
        return;
    }
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    let mut possible = [vertical_active, horizontal_active, drag_active, pan_active];
    if state.primary_pointer.is_none()
        && let Some(arena) = arena.as_deref_mut()
    {
        let mode = arena_mode_or_default(&modes, entity);
        let eager = join_drag_family(
            arena,
            start.pointer.id,
            entity,
            hierarchy_depth(&parents, entity, MAX_ANCESTOR_WALK),
            &mode,
            drag_active,
            pan_active,
            horizontal_active,
            vertical_active,
        );
        if eager {
            start.propagate(false);
        }
        for (index, family) in DragFamily::ALL.iter().enumerate() {
            possible[index] = family_possible(
                Some(arena),
                start.pointer.id,
                entity,
                *family,
                possible[index],
            );
        }
        if !possible.iter().any(|is_possible| *is_possible) {
            return;
        }
    }
    let (_, now) = gesture_clock(time.as_deref());
    match state.primary_pointer {
        None => {
            state.begin(start.pointer.id, start.pointer.position, now);
            for (family, is_possible) in DragFamily::ALL.iter().zip(possible) {
                if is_possible {
                    state.set_lifecycle(*family, DragFamilyLifecycle::Possible);
                }
            }
            emit_family_downs(&state, callbacks_ref, entity, &surfaces, &mut commands);
        }
        Some(id) if id != start.pointer.id => return,
        _ => {}
    }
    state.backend_drag_started = true;
}

/// Ends the tracked press at `position`/`now` with Flutter's terminal
/// semantics (`didStopTrackingLastPointer`,
/// `gestures/monodrag.dart:759-764`).
///
/// An accepted family fires end with the configured tracker estimate
/// (axis-filtered for the directional families), a still-`possible` family
/// fires cancel, and an `Idle`/`Cancelled` family stays silent.
///
/// Used identically by drag-end, release, and pointer-cancel: in Flutter all
/// three funnel through `_giveUpPointer` into the same state-machine branch.
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive end-of-press emission over the observer inputs"
)]
fn emit_drag_terminal(
    state: &mut DragGestureState,
    callbacks: Option<&GestureCallbacks>,
    entity: Entity,
    position: Vec2,
    now_secs: f32,
    tracker_kind: crate::input::VelocityTrackerKind,
    surfaces: &SurfaceGeometry,
    commands: &mut Commands,
) {
    if position != state.last_position {
        state.push_sample(now_secs, position);
    }
    let velocity =
        crate::scroll::estimate_velocity_with_kind(&state.samples, now_secs, tracker_kind).velocity;
    let local = surfaces.local_position(entity, position);
    for family in DragFamily::ALL {
        match state.lifecycle(family) {
            DragFamilyLifecycle::Accepted => {
                let details = DragEndDetails {
                    global_position: position,
                    local_position: local,
                    velocity: family.axis_filter(velocity),
                    primary_velocity: family.primary(velocity),
                };
                emit_family_end(family, callbacks, entity, &details, commands);
            }
            DragFamilyLifecycle::Possible => {
                emit_family_cancel(state, family, callbacks, entity, commands);
            }
            DragFamilyLifecycle::Idle | DragFamilyLifecycle::Cancelled => {}
        }
    }
}

/// Advances drag-family acceptance and updates from `PointerDrag` samples.
///
/// The start fires on the accepting move; updates fire from the next move
/// on, carrying the displacement since the previous sample (axis-filtered
/// for the directional families).
///
/// All families compete in the gesture arena: the first to cross its
/// (axis-filtered) slop wins the pointer, its still-possible siblings on the
/// surface are cancelled, and the tap/long-press members of every competing
/// surface are rejected (a surface registering several families sees one
/// lifecycle, like Flutter).
///
/// A family whose acceptance the arena refuses was rejected while
/// `possible` and is cancelled here.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive drag-sample state machine over the observer inputs"
)]
pub(super) fn on_drag_gesture_drag(
    mut drag: On<PointerDrag>,
    time: Option<Res<Time>>,
    config: Option<Res<GestureConfig>>,
    mut states: Query<&mut DragGestureState>,
    mut gestures: Query<&mut GestureState>,
    callbacks: Query<&GestureCallbacks>,
    parents: Query<&ChildOf>,
    modes: Query<&ArenaMode>,
    surfaces: SurfaceGeometry,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    if drag.button != PointerButton::Primary {
        return;
    }
    let entity = drag.entity;
    let callbacks_ref = callbacks.get(entity).ok();
    let vertical_active = vertical_family_active(callbacks_ref);
    let horizontal_active = horizontal_family_active(callbacks_ref);
    let drag_active = drag_family_active(callbacks_ref);
    let pan_active = pan_family_active(callbacks_ref);
    if !vertical_active && !horizontal_active && !drag_active && !pan_active {
        return;
    }
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    let (now_f64, now_secs) = gesture_clock(time.as_deref());
    let position = drag.pointer.position;
    match state.primary_pointer {
        None => {
            // Adoption path for synthetic streams whose first sample is a
            // drag event: the press origin is approximated as
            // position − backend distance.
            let origin = position - drag.distance;
            state.begin(drag.pointer.id, origin, now_secs);
            state.backend_drag_started = true;
            state.push_sample(now_secs, position);
            if let Some(arena) = arena.as_deref_mut() {
                let mode = arena_mode_or_default(&modes, entity);
                join_drag_family(
                    arena,
                    drag.pointer.id,
                    entity,
                    hierarchy_depth(&parents, entity, MAX_ANCESTOR_WALK),
                    &mode,
                    drag_active,
                    pan_active,
                    horizontal_active,
                    vertical_active,
                );
            }
            for family in DragFamily::ALL {
                if family.active(callbacks_ref) {
                    state.set_lifecycle(family, DragFamilyLifecycle::Possible);
                }
            }
            emit_family_downs(&state, callbacks_ref, entity, &surfaces, &mut commands);
        }
        Some(id) if id != drag.pointer.id => return,
        _ => {
            state.backend_drag_started = true;
        }
    }
    let delta = position - state.last_position;
    let distance = position - state.press_position;
    let lifecycles_before = DragFamily::ALL.map(|family| state.lifecycle(family));
    state.push_sample(now_secs, position);
    state.last_position = position;

    let slops = slops_for(config.as_deref(), state.kind);
    let local = surfaces.local_position(entity, position);
    for (index, family) in DragFamily::ALL.iter().copied().enumerate() {
        if lifecycles_before[index] != DragFamilyLifecycle::Possible
            || !family.exceeds_slop(distance, slops)
        {
            continue;
        }
        let allowed = arena.as_deref_mut().is_none_or(|arena| {
            arena.resolve_accepted(drag.pointer.id, entity, family.arena_kind())
        });
        if allowed {
            state.set_lifecycle(family, DragFamilyLifecycle::Accepted);
            let details = DragStartDetails {
                global_position: position,
                local_position: local,
                kind: state.kind,
                source_timestamp_secs: now_f64,
            };
            emit_family_start(family, callbacks_ref, entity, &details, &mut commands);
            drag.propagate(false);
            // The arena reject for the still-possible siblings on this
            // surface: each answers with its cancel (Flutter's
            // `rejectGesture` in the `possible` state). Ancestors
            // starved by the propagation stop above keep their pending
            // lifecycles and cancel at the press's terminal event.
            emit_sibling_cancels(&mut state, callbacks_ref, entity, &mut commands);
            if let (Some(callbacks_ref), Ok(mut gesture_state)) =
                (callbacks_ref, gestures.get_mut(entity))
            {
                emit_tap_cancel_on_reject(&mut gesture_state, callbacks_ref, entity, &mut commands);
            }
        } else {
            // The arena refused this family while it was still
            // `possible` (another member accepted first): cancel, do
            // not silently drop the press.
            emit_family_cancel(&mut state, family, callbacks_ref, entity, &mut commands);
        }
    }
    for (index, family) in DragFamily::ALL.iter().copied().enumerate() {
        if lifecycles_before[index] != DragFamilyLifecycle::Accepted {
            continue;
        }
        drag.propagate(false);
        let filtered = family.axis_filter(delta);
        let details = DragUpdateDetails {
            global_position: position,
            local_position: local,
            delta: filtered,
            primary_delta: family.primary(delta),
            source_timestamp_secs: now_f64,
        };
        emit_family_update(family, callbacks_ref, entity, &details, &mut commands);
    }
}

/// Ends the tracked press on `PointerDragEnd`: accepted families fire
/// end, still-possible families fire cancel (Flutter's terminal state
/// machine for the pointer-up/drag-end funnel).
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive end-of-press emission over the observer inputs"
)]
pub(super) fn on_drag_gesture_drag_end(
    end: On<PointerDragEnd>,
    time: Option<Res<Time>>,
    config: Option<Res<GestureConfig>>,
    mut states: Query<&mut DragGestureState>,
    callbacks: Query<&GestureCallbacks>,
    surfaces: SurfaceGeometry,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    if end.button != PointerButton::Primary {
        return;
    }
    let entity = end.entity;
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    if state.primary_pointer != Some(end.pointer.id) {
        return;
    }
    let (_, now_secs) = gesture_clock(time.as_deref());
    let tracker_kind = config
        .as_deref()
        .map_or(crate::input::VelocityTrackerKind::LeastSquares, |config| {
            config.velocity_tracker_kind
        });
    let was_accepted =
        DragFamily::ALL.map(|family| state.lifecycle(family) == DragFamilyLifecycle::Accepted);
    emit_drag_terminal(
        &mut state,
        callbacks.get(entity).ok(),
        entity,
        end.pointer.position,
        now_secs,
        tracker_kind,
        &surfaces,
        &mut commands,
    );
    if let Some(arena) = arena.as_deref_mut() {
        finish_drag_arena(arena, end.pointer.id, entity, was_accepted);
    }
    state.clear();
}

/// Ends the tracked press on release when no `PointerDragEnd` arrived
/// (an intermediate widget can swallow it): accepted families fire end,
/// a still-possible press fires cancel — Flutter's drag recognizer
/// answers a below-slop release with `onCancel`, not silence
/// (`monodrag.dart:759-764`), unlike the tap recognizer.
pub(super) fn on_drag_gesture_pointer_release(
    release: On<PointerRelease>,
    time: Option<Res<Time>>,
    config: Option<Res<GestureConfig>>,
    mut states: Query<&mut DragGestureState>,
    callbacks: Query<&GestureCallbacks>,
    surfaces: SurfaceGeometry,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    if release.button != PointerButton::Primary {
        return;
    }
    let entity = release.entity;
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    if state.primary_pointer != Some(release.pointer.id) {
        return;
    }
    let (_, now_secs) = gesture_clock(time.as_deref());
    let tracker_kind = config
        .as_deref()
        .map_or(crate::input::VelocityTrackerKind::LeastSquares, |config| {
            config.velocity_tracker_kind
        });
    let was_accepted =
        DragFamily::ALL.map(|family| state.lifecycle(family) == DragFamilyLifecycle::Accepted);
    emit_drag_terminal(
        &mut state,
        callbacks.get(entity).ok(),
        entity,
        release.pointer.position,
        now_secs,
        tracker_kind,
        &surfaces,
        &mut commands,
    );
    if let Some(arena) = arena.as_deref_mut() {
        finish_drag_arena(arena, release.pointer.id, entity, was_accepted);
    }
    state.clear();
}

/// Terminates the tracked press on `PointerCancel` with Flutter's
/// state-machine split (`gestures/monodrag.dart:759-764,902-906`): a
/// still-`possible` family fires cancel, an accepted family fires end
/// with the tracker velocity estimate — never the inverse.
pub(super) fn on_drag_gesture_pointer_cancel(
    cancel: On<PointerCancel>,
    time: Option<Res<Time>>,
    config: Option<Res<GestureConfig>>,
    mut states: Query<&mut DragGestureState>,
    callbacks: Query<&GestureCallbacks>,
    surfaces: SurfaceGeometry,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    let entity = cancel.entity;
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    if state.primary_pointer != Some(cancel.pointer.id) {
        return;
    }
    let (_, now_secs) = gesture_clock(time.as_deref());
    let tracker_kind = config
        .as_deref()
        .map_or(crate::input::VelocityTrackerKind::LeastSquares, |config| {
            config.velocity_tracker_kind
        });
    let was_accepted =
        DragFamily::ALL.map(|family| state.lifecycle(family) == DragFamilyLifecycle::Accepted);
    emit_drag_terminal(
        &mut state,
        callbacks.get(entity).ok(),
        entity,
        cancel.pointer.position,
        now_secs,
        tracker_kind,
        &surfaces,
        &mut commands,
    );
    if let Some(arena) = arena.as_deref_mut() {
        finish_drag_arena(arena, cancel.pointer.id, entity, was_accepted);
    }
    state.clear();
}
