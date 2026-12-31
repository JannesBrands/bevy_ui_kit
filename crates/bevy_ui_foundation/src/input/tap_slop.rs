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
    PointerCancel, PointerDrag, PointerPress, PointerRelease, PointerState,
};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::ui::Pressed;
use bevy::ui_widgets::ActivateOnPress;

use super::gesture_types::{GestureConfig, K_TOUCH_SLOP};
use super::pointer_space::PointerSpace;

/// Opt-in marker: this entity's tap is cancelled once its press moves
/// past the touch slop (see the module docs). Host widgets built on
/// stock buttons may insert it to get Flutter's tap rule.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TapSlopGuard;

/// Per-entity tap-slop state, written by the global pointer observers
/// shipped with the foundation plugin.
///
/// `owner` is the pointer whose press is being tracked (first primary
/// press wins; presses from other pointers never reset it).
/// `exceeded` latches when that press travelled past the slop; it is
/// cleared on release, cancel, or the next press. Interaction-state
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
pub fn cancel_tap_press(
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

/// Cancels the tap of `pointer` below `root` (exclusive).
///
/// The scroll-arena loss Flutter applies when a scroll drag is
/// accepted: every tap recognizer on the path loses.
pub fn cancel_tap_presses_below_root(
    commands: &mut Commands,
    mut pointer_state: Option<&mut PointerState>,
    parents: &Query<&ChildOf>,
    trackers: &mut Query<&mut TapSlopTracker>,
    source: Entity,
    root: Entity,
    pointer: PointerId,
) {
    let mut current = source;
    for _ in 0..64 {
        if current == root {
            break;
        }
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

/// Arms the tracker of a marked entity for a new primary press.
///
/// A press from a second pointer while one is tracked, a non-primary
/// button, and `ActivateOnPress` surfaces (which legitimately fire on
/// press) never disturb the running press.
pub fn on_tap_slop_pointer_press(
    press: On<PointerPress>,
    mut guards: Query<(&TapSlopGuard, &mut TapSlopTracker)>,
    activate_on_press: Query<(), With<ActivateOnPress>>,
    mut pointer_state: Option<ResMut<PointerState>>,
) {
    if activate_on_press.get(press.entity).is_ok() {
        return;
    }
    if press.button != PointerButton::Primary {
        // The tap recognizer never tracks this press; its release must
        // not synthesize a click on the marked entity.
        if guards.get(press.entity).is_ok() {
            remove_pressing_entry(
                pointer_state.as_deref_mut(),
                press.pointer.id,
                press.button,
                press.entity,
            );
        }
        return;
    }
    let Ok((_, mut tracker)) = guards.get_mut(press.entity) else {
        return;
    };
    if tracker.owner.is_some_and(|owner| owner != press.pointer.id) {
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
pub fn on_tap_slop_pointer_drag(
    drag: On<PointerDrag>,
    space: PointerSpace,
    config: Option<Res<GestureConfig>>,
    mut guards: Query<(&TapSlopGuard, &mut TapSlopTracker)>,
    activate_on_press: Query<(), With<ActivateOnPress>>,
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
}

/// Clears the tracked press of the releasing pointer.
pub fn on_tap_slop_pointer_release(
    release: On<PointerRelease>,
    mut trackers: Query<&mut TapSlopTracker, With<TapSlopGuard>>,
) {
    if release.button != PointerButton::Primary {
        return;
    }
    if let Ok(mut tracker) = trackers.get_mut(release.entity)
        && tracker.owner == Some(release.pointer.id)
    {
        *tracker = TapSlopTracker::default();
    }
}

/// Clears the tracked press of the cancelled pointer, like release.
pub fn on_tap_slop_pointer_cancel(
    cancel: On<PointerCancel>,
    mut trackers: Query<&mut TapSlopTracker, With<TapSlopGuard>>,
) {
    if let Ok(mut tracker) = trackers.get_mut(cancel.entity)
        && tracker.owner == Some(cancel.pointer.id)
    {
        *tracker = TapSlopTracker::default();
    }
}
