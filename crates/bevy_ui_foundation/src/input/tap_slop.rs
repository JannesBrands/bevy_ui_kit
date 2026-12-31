//! Tap-slop cancellation for marked tappable widgets (#386).
//!
//! Flutter's tap recognizers reject a press that moves past the touch
//! slop (18 dp by default, `gestures/constants.dart` › `kTouchSlop`,
//! applied in `PrimaryPointerGestureRecognizer.handleEvent`,
//! `gestures/recognizer.dart`) — before or after acceptance, and moving
//! back does not revive it. Bevy's picking backend has no such gate: it
//! emits `PointerClick` on release whenever the press target is still
//! hovered, however far the pointer travelled.
//!
//! The cancellation therefore happens where the click is created: the
//! global `PointerDrag` observer below removes the press target's entry
//! from picking's `pressing` map (the backend only synthesizes a click
//! for entities still present there, `events.rs` release branch), and
//! removes the stock `Pressed` marker so stock button surfaces (which
//! gate activation on it) stay safe even when press, move and release
//! reach picking in a single frame. Dragging state is untouched, so
//! `PointerDrag`/`PointerDragEnd` keep flowing to drag recognizers and
//! scroll views. Widgets opt in with [`TapSlopGuard`]; unmarked widgets
//! keep their own rules (`CupertinoButton`'s bounds rule, sliders,
//! switches' drags). Scroll acceptance cancels the same way for every
//! entity below the scroll root, marked or not — see
//! `scroll::observers`.
//!
//! No frame system is involved: work happens only inside pointer-event
//! observers, so a settled scene does no per-frame allocation or writes.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::picking::events::{
    PointerCancel, PointerDrag, PointerDragEnd, PointerPress, PointerRelease, PointerState,
};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::ui::Pressed;
use bevy::ui_widgets::{ActivateOnPress, Button};

use crate::core::MAX_ANCESTOR_WALK;

use super::gesture_types::{GestureConfig, K_TOUCH_SLOP};
use super::pointer_space::PointerSpace;

/// Opt-in marker: this entity's tap is cancelled once its press moves
/// past the touch slop (see the module docs). Host widgets built on
/// stock buttons may insert it to get Flutter's tap rule.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[require(TapSlopTracker)]
pub struct TapSlopGuard;

/// Per-entity tap-slop state, written by the global pointer observers
/// shipped with the foundation plugin.
///
/// `owner` is the pointer whose press is being tracked (first primary
/// press wins; presses from other pointers never reset it). It is
/// cleared on release, cancel and drag-end — picking only delivers
/// release to hovered entities, so a stale owner is also detected
/// against `PointerState` at the next press.
/// `exceeded` latches when that press travelled past the slop and
/// deliberately survives the release: clearing it there could let the
/// pressed look flash back for a frame while `PickingInteraction`
/// still says `Pressed`. It resets at the next press. Interaction-state
/// derivation reads the latch to drop the pressed look at the crossing
/// moment.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TapSlopTracker {
    /// Pointer owning the tracked press, if any.
    pub owner: Option<PointerId>,
    /// Whether the tracked press already travelled past the slop.
    pub exceeded: bool,
}

/// Resolves the tap slop in dp: the configured `touch_slop_dp`
/// (Flutter's `DeviceGestureSettings.touchSlop`, 18 dp by default),
/// sanitised like `compute_slops`. The tap slop does not depend on the
/// pointer kind — Flutter's precise-pointer constants feed drag
/// acceptance, not tap rejection (`_defaultTouchSlop`,
/// `gestures/recognizer.dart:668`).
const fn tap_slop_dp(config: Option<&GestureConfig>) -> f32 {
    match config {
        Some(config) if config.touch_slop_dp.is_finite() && config.touch_slop_dp >= 0.0 => {
            config.touch_slop_dp
        }
        _ => K_TOUCH_SLOP,
    }
}

/// Drops one pointer's `pressing` entry for `entity` (and nothing
/// else): used for presses this tap recognizer never tracked — a
/// second finger while a first press owns the tracker, or a
/// non-primary button — whose release must not synthesize a click.
fn remove_pressing_entry(
    pointer_state: Option<&mut PointerState>,
    pointer: PointerId,
    button: PointerButton,
    entity: Entity,
) {
    if let Some(state) = pointer_state {
        state.get_mut(pointer, button).pressing.remove(&entity);
    }
}

/// Cancels the tap of one press target for `pointer`.
///
/// Drops its entry from picking's `pressing` map (so no `PointerClick`
/// is synthesized for it on release) and removes the stock `Pressed`
/// marker (so stock button surfaces cannot activate even when the
/// click was already queued in the same picking run). The `dragging`
/// map is left alone, so drag and drag-end delivery are unaffected.
/// Callers latch [`TapSlopTracker::exceeded`] through their own query.
pub(crate) fn cancel_tap_press(
    commands: &mut Commands,
    pointer_state: Option<&mut PointerState>,
    entity: Entity,
    pointer: PointerId,
) {
    remove_pressing_entry(pointer_state, pointer, PointerButton::Primary, entity);
    commands.entity(entity).remove::<Pressed>();
}

/// Cancels a tap recognizer outright (the slop crossing).
///
/// Like [`cancel_tap_press`] for the owning pointer, plus the entity's
/// entry under every other pointer — Flutter's recognizer tracks one
/// primary pointer and is dead once rejected, so a second finger's
/// release must not activate either.
fn cancel_tap_recognizer(
    commands: &mut Commands,
    pointer_state: Option<&mut PointerState>,
    entity: Entity,
) {
    if let Some(state) = pointer_state {
        for ((_id, button), button_state) in &mut state.pointer_buttons {
            if *button == PointerButton::Primary {
                button_state.pressing.remove(&entity);
            }
        }
    }
    commands.entity(entity).remove::<Pressed>();
}

/// Cancels the tap of `pointer` from `source` to the top of the
/// hierarchy.
///
/// The scroll-arena loss Flutter applies when a scroll drag is accepted:
/// every tap recognizer on the path loses, including tappables above
/// the scroll root (a card containing the list). Bounded by
/// [`MAX_ANCESTOR_WALK`].
pub(crate) fn cancel_tap_presses_to_top(
    commands: &mut Commands,
    mut pointer_state: Option<&mut PointerState>,
    parents: &Query<&ChildOf>,
    trackers: &mut Query<&mut TapSlopTracker>,
    source: Entity,
    pointer: PointerId,
) {
    let mut current = source;
    for _ in 0..MAX_ANCESTOR_WALK {
        cancel_tap_press(commands, pointer_state.as_deref_mut(), current, pointer);
        if let Ok(mut tracker) = trackers.get_mut(current)
            && (tracker.owner != Some(pointer) || !tracker.exceeded)
        {
            tracker.owner = Some(pointer);
            tracker.exceeded = true;
        }
        let Ok(parent) = parents.get(current) else {
            break;
        };
        current = parent.parent();
    }
}

/// Whether `owner` still tracks a live press on `entity`: the picking
/// backend still holds the entity in that pointer's `pressing` or
/// `dragging` map. A release outside the widget delivers no
/// `PointerRelease` to it, so a stored owner alone proves nothing.
/// Without a `PointerState` resource (headless event drivers) the
/// stored owner is trusted as-is.
fn owner_is_live(pointer_state: Option<&PointerState>, entity: Entity, owner: PointerId) -> bool {
    let Some(state) = pointer_state else {
        return true;
    };
    let Some(buttons) = state.get(owner, PointerButton::Primary) else {
        return false;
    };
    buttons.pressing.contains_key(&entity) || buttons.dragging.contains_key(&entity)
}

/// Whether an entity between the hit leaf and the marked widget (both
/// exclusive of the marked widget) is a tappable with its own rule —
/// an unmarked stock `Button` or a foundation `GestureDetector` surface
/// such as a `CupertinoButton`. Marked widgets share this rule and do
/// not count. In Flutter the outer tap loses while such an inner tap
/// keeps its own recognizer's verdict.
fn has_own_rule_tappable_between(
    parents: &Query<&ChildOf>,
    guards: &Query<(), With<TapSlopGuard>>,
    buttons: &Query<(), With<Button>>,
    detectors: &Query<(), With<super::GestureDetectorMarker>>,
    leaf: Entity,
    marked: Entity,
) -> bool {
    let mut current = leaf;
    for _ in 0..MAX_ANCESTOR_WALK {
        if current == marked {
            return false;
        }
        if guards.get(current).is_err()
            && (buttons.get(current).is_ok() || detectors.get(current).is_ok())
        {
            return true;
        }
        let Ok(parent) = parents.get(current) else {
            return false;
        };
        current = parent.parent();
    }
    false
}

/// Arms the tracker of a marked entity for a new primary press.
///
/// A press from a second pointer while one is tracked, a non-primary
/// button, and `ActivateOnPress` surfaces (which legitimately fire on
/// press) never disturb the running press. A stored owner whose press
/// is no longer in picking's `pressing`/`dragging` maps (the release
/// happened outside the widget, so no release reached it) is stale:
/// the new press takes over instead of being read as a second finger.
pub(crate) fn on_tap_slop_pointer_press(
    press: On<PointerPress>,
    mut guards: Query<(&TapSlopGuard, &mut TapSlopTracker)>,
    activate_on_press: Query<(), With<ActivateOnPress>>,
    mut pointer_state: Option<ResMut<PointerState>>,
) {
    if press.button != PointerButton::Primary || activate_on_press.get(press.entity).is_ok() {
        return;
    }
    let live_other_owner = {
        let Ok((_, tracker)) = guards.get(press.entity) else {
            return;
        };
        tracker.owner.filter(|&owner| {
            owner != press.pointer.id
                && owner_is_live(pointer_state.as_deref(), press.entity, owner)
        })
    };
    if live_other_owner.is_some() {
        // A second finger. Drop only its own pressing entry so its
        // release cannot activate; the running press is untouched.
        remove_pressing_entry(
            pointer_state.as_deref_mut(),
            press.pointer.id,
            PointerButton::Primary,
            press.entity,
        );
        return;
    }
    let Ok((_, mut tracker)) = guards.get_mut(press.entity) else {
        return;
    };
    if tracker.owner != Some(press.pointer.id) || tracker.exceeded {
        tracker.owner = Some(press.pointer.id);
        tracker.exceeded = false;
    }
}

/// Cancels a marked entity's tap past the tap slop.
///
/// The drag distance is measured from the press position by the picking
/// backend, so no origin has to be stored; it is converted to logical
/// pixels (dp) scale-aware through [`PointerSpace`].
#[allow(
    clippy::too_many_arguments,
    reason = "observer system params mirror the other global pointer observers"
)]
pub(crate) fn on_tap_slop_pointer_drag(
    drag: On<PointerDrag>,
    space: PointerSpace,
    config: Option<Res<GestureConfig>>,
    mut guards: Query<(&TapSlopGuard, &mut TapSlopTracker)>,
    activate_on_press: Query<(), With<ActivateOnPress>>,
    parents: Query<&ChildOf>,
    guard_markers: Query<(), With<TapSlopGuard>>,
    buttons: Query<(), With<Button>>,
    detectors: Query<(), With<super::GestureDetectorMarker>>,
    mut pointer_state: Option<ResMut<PointerState>>,
    mut commands: Commands,
) {
    if drag.button != PointerButton::Primary || activate_on_press.get(drag.entity).is_ok() {
        return;
    }
    let Ok((_, mut tracker)) = guards.get_mut(drag.entity) else {
        return;
    };
    if tracker.owner != Some(drag.pointer.id) || tracker.exceeded {
        return;
    }
    if space.to_dp(drag.distance).length() <= tap_slop_dp(config.as_deref()) {
        return;
    }
    tracker.exceeded = true;
    cancel_tap_recognizer(&mut commands, pointer_state.as_deref_mut(), drag.entity);
    // The pressing entry belongs to the hit leaf, which may sit below
    // the marked widget (pickable host content inside a tile): drop
    // it too, unless an own-rule tappable sits between leaf and marked
    // widget — that inner tap keeps its own recognizer's verdict.
    let leaf = drag.original_event_target();
    if leaf != drag.entity
        && !has_own_rule_tappable_between(
            &parents,
            &guard_markers,
            &buttons,
            &detectors,
            leaf,
            drag.entity,
        )
    {
        remove_pressing_entry(
            pointer_state.as_deref_mut(),
            drag.pointer.id,
            PointerButton::Primary,
            leaf,
        );
    }
}

/// Clears the tracked press of the releasing pointer.
pub(crate) fn on_tap_slop_pointer_release(
    release: On<PointerRelease>,
    mut trackers: Query<&mut TapSlopTracker, With<TapSlopGuard>>,
) {
    if release.button != PointerButton::Primary {
        return;
    }
    if let Ok(mut tracker) = trackers.get_mut(release.entity)
        && tracker.owner == Some(release.pointer.id)
    {
        // Owner only: the exceeded latch survives until the next press
        // so the pressed look cannot flash back while picking still
        // reports the press (see TapSlopTracker docs).
        tracker.owner = None;
    }
}

/// Clears the tracked press of the cancelled pointer, like release.
pub(crate) fn on_tap_slop_pointer_cancel(
    cancel: On<PointerCancel>,
    mut trackers: Query<&mut TapSlopTracker, With<TapSlopGuard>>,
) {
    if let Ok(mut tracker) = trackers.get_mut(cancel.entity)
        && tracker.owner == Some(cancel.pointer.id)
    {
        tracker.owner = None;
    }
}

/// Clears the tracked press owner at drag end (the latch survives
/// until the next press, like release).
pub(crate) fn on_tap_slop_pointer_drag_end(
    drag_end: On<PointerDragEnd>,
    mut trackers: Query<&mut TapSlopTracker, With<TapSlopGuard>>,
) {
    if drag_end.button != PointerButton::Primary {
        return;
    }
    if let Ok(mut tracker) = trackers.get_mut(drag_end.entity)
        && tracker.owner == Some(drag_end.pointer.id)
    {
        tracker.owner = None;
    }
}
