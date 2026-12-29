//! Pointer-drag handling of the Cupertino switch (F-15 split).
//!
//! Split out of `switch.rs` for the 1000-line limit (the Md3
//! `switch_drag.rs` precedent): the drag hysteresis observers
//! (`switch.dart:601-630`), the arena-winning drag commit gate in
//! `finish_switch_press` (CUP-01/WP-23-6 — the `dragged` slop latch
//! and its DragEnd-bound token lifecycle are preserved verbatim),
//! and the press-end observers shared by release and drag end. The
//! native `Checkbox` click ownership lives in `switch.rs`
//! (`on_switch_value_changed`); this module owns only the drag-local
//! state machine a binary `ValueChange<bool>` proposal cannot
//! express.

use super::shared::{PartVisuals, text_direction_scoped};
use super::switch::{
    CupertinoSwitchChanged, CupertinoSwitchState, SWITCH_DRAG_COMMIT_FRACTION,
    SWITCH_DRAG_REVERSE_FRACTION, SWITCH_TRACK_WIDTH_DP, paint_switch, sync_switch_accessibility,
    write_checked,
};
use crate::foundation::{GestureConfig, GesturePointerKind, compute_slops};
use crate::foundations::colors::CupertinoThemeScope;
use crate::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
use crate::foundations::theme::CupertinoThemeData;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::picking::events::{PointerCancel, PointerDrag, PointerDragEnd, PointerRelease};
use bevy::picking::pointer::PointerButton;
use bevy_ui_foundation::{ControlledSync, PointerSpace, SemanticsProperties};

/// Tracks a horizontal switch drag through Flutter's hysteresis
/// thresholds (`switch.dart:601-630`) without committing.
///
/// Flutter model (CUP-05): the cumulative drag fraction only flips
/// the transient `drag_value` at the `0.7`/`0.2` crossings; a crossing
/// ticks Light haptics (`_emitVibration`, `switch.dart:618-620`) and
/// starts the absolute position controller towards the proposed end
/// stop (`forward()`/`reverse()`, `switch.dart:621-625`). The thumb
/// does **not** follow the pointer between crossings — it animates
/// 200 ms from wherever the controller currently is. The committed
/// `value` (and its event) change only when the drag ends
/// (`finish_switch_press`, Flutter's `_handleDragEnd`).
pub(super) fn on_switch_pointer_drag(
    drag: On<PointerDrag>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    config: Option<Res<GestureConfig>>,
    mut switches: Query<(&mut CupertinoSwitchState, &Children)>,
    mut parts: Query<PartVisuals<'_>>,
    part_children: Query<&Children>,
    mut commands: Commands,
    space: PointerSpace,
) {
    if drag.button != PointerButton::Primary {
        return;
    }
    let entity = drag.entity;
    let Ok((mut state, children)) = switches.get_mut(entity) else {
        return;
    };
    if state.disabled || !state.pressed {
        return;
    }
    let rtl = text_direction_scoped(entity, theme.as_deref(), &scopes, &parents).is_rtl();
    let delta = space.to_dp(drag.delta);
    let distance = space.to_dp(drag.distance);
    let mut delta = delta.x / SWITCH_TRACK_WIDTH_DP;
    // iOS mirrors the drag direction in right-to-left locales.
    if rtl {
        delta = -delta;
    }
    state.drag_fraction += delta;
    // CUP-01 arena latch: Flutter's `HorizontalDragGestureRecognizer`
    // accepts (and the competing tap loses) only once the primary
    // travel passes the kind-aware hit slop (`computeHitSlop`:
    // touch `kTouchSlop` 18 dp, mouse the precise 1 dp,
    // `gestures/events.dart:2550-2563`), resolved through the
    // foundation's single slop source ([`compute_slops`] over
    // [`GestureConfig`], the same resolution the foundation drag
    // recognizers use). Sub-slop jitter keeps the press a tap, so
    // the following native click activation toggles. `distance` is
    // Bevy's cumulative travel from the press point, in dp like
    // `delta` above. Once latched the token stays for this
    // press, even if the pointer travels back under the slop.
    let default_config = GestureConfig::default();
    let hit_slop = compute_slops(
        GesturePointerKind::from_pointer_id(drag.pointer.id),
        config.as_deref().unwrap_or(&default_config),
    )
    .hit;
    if distance.x.abs() > hit_slop {
        state.dragged = true;
        // The drag arena win forwards the reaction controller
        // (`_handleDragStart`, `switch.dart:632`), ahead of the tap
        // deadline.
        state.start_press_reaction();
    }

    // Anchor: Flutter compares the transient drag value against the
    // committed widget value (`widget.value != _dragValue`); here the
    // committed value is still the drag-start value because nothing
    // commits mid-drag. The effective threshold sign also comes from
    // that start value.
    let changed_while_dragging = state.value != state.drag_value;
    let threshold = if changed_while_dragging {
        SWITCH_DRAG_REVERSE_FRACTION
    } else {
        SWITCH_DRAG_COMMIT_FRACTION
    };
    let effective = if state.value { -threshold } else { threshold };
    let new_drag_value = state.drag_fraction >= effective;
    if state.drag_value != new_drag_value {
        // Threshold crossing (`switch.dart:618-628`): tick, then run
        // the controller towards the newly proposed end stop. The
        // thumb does not track the pointer — between crossings this
        // observer leaves the controller (and the paint) alone. A
        // crossing also proves the drag won the arena (CUP-01), so
        // latch the token even under an oversized custom slop
        // config whose gate the crossing travel has not passed.
        state.dragged = true;
        state.start_press_reaction();
        state.animate_position_to(new_drag_value);
        state.drag_value = new_drag_value;
        commands.trigger(CupertinoHapticRequested::new(
            entity,
            CupertinoHapticKind::Light,
        ));
        paint_switch(children, &part_children, &state, rtl, &mut parts);
    }
}

/// Ends a switch press: commits a drag that ended on the other
/// value (Flutter's `_handleDragEnd` calls `onChanged` only here,
/// `switch.dart:634-649`), restores the resting thumb width, and
/// resets the drag bookkeeping. A plain tap (no drag movement)
/// commits nothing here — the native click activation toggles it
/// (`ValueChange` from `CheckboxPlugin`, or a semantic `Activate`).
///
/// Shared by the release and drag-end observers below. Bevy targets
/// `PointerRelease` at the entities hovered in the previous frame,
/// so a drag released outside the switch bounds (the normal case
/// once the thumb travel passes the commit threshold) never reaches
/// this observer; `PointerDragEnd` instead targets the press entity
/// wherever the pointer ends, mirroring Flutter's drag recognizer
/// committing on release anywhere. The `pressed` guard makes the
/// second of the pair a no-op, so a release landing back inside
/// still commits exactly once.
///
/// `keep_drag_token` distinguishes the two finishers (CUP-01): the
/// release finisher keeps the arena token so the click activation
/// still swallows after an arena-winning drag whichever side of
/// this finish the backend delivers it on (the commit gate above
/// is order-independent; the token is consumed by that click
/// activation whenever it lands). A drag-end finish means the
/// release landed outside — no click activation follows — so the
/// token is cleared here instead of going stale and swallowing a
/// later keyboard/semantics activation.
fn finish_switch_press(
    entity: Entity,
    theme: Option<&CupertinoThemeData>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    keep_drag_token: bool,
    mut switches: Query<(
        &mut CupertinoSwitchState,
        &Children,
        Option<&mut SemanticsProperties>,
        Option<&mut ControlledSync<bool>>,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    part_children: Query<&Children>,
    mut commands: Commands,
) {
    let Ok((mut state, children, mut accessibility, sync)) = switches.get_mut(entity) else {
        return;
    };
    if !state.pressed {
        return;
    }
    let rtl = text_direction_scoped(entity, theme, &scopes, &parents).is_rtl();
    state.pressed = false;
    state.cancel_press_reaction();
    state.begin_reaction(0.0);
    // Commit gate (CUP-01): the drag commits only when its proposed
    // value diverged from the press-start value *and* the committed
    // value is still that start value. Bevy's picking backend
    // dispatches the click activation before this release finish
    // (`PointerClick` -> `ValueChange`/`Activate` ->
    // `PointerRelease` -> `PointerDragEnd`): a tap's click activation
    // has then already flipped `value` away from `drag_start_value`,
    // while an arena-winning drag's click activation was swallowed
    // (value untouched), so the drag commit below fires. The same
    // gate reads correctly when the click activation arrives after
    // the finish (harness order): the tap has not toggled yet and
    // its drag value never diverged.
    if state.drag_value == state.drag_start_value || state.value != state.drag_start_value {
        // No drag divergence (a plain or sub-slop tap is toggled by
        // the native click activation) or the drag ended back on the
        // start value: animate to the committed end stop only.
        state.animate_to_value();
        paint_switch(children, &part_children, &state, rtl, &mut parts);
    } else {
        // `set_value` retargets the position controller (already
        // running towards this stop since the threshold crossing)
        // and commits the value — Flutter's `_handleDragEnd` calls
        // `onChanged` here (`switch.dart:634-649`) without a further
        // vibration: the crossing already ticked in the drag
        // observer, and only the tap path (`_handleChanged`,
        // `switch.dart:651-656`) ticks at commit time.
        let committed = state.drag_value;
        let _ = state.set_value(committed);
        paint_switch(children, &part_children, &state, rtl, &mut parts);
        write_checked(&mut commands, entity, committed);
        if let Some(mut sync) = sync {
            sync.adopt(committed);
        }
        sync_switch_accessibility(accessibility.as_mut(), committed, state.disabled);
        commands.trigger(CupertinoSwitchChanged {
            entity,
            value: committed,
        });
    }
    state.drag_value = state.value;
    state.drag_fraction = 0.0;
    if !keep_drag_token {
        state.dragged = false;
    }
}

/// Ends a switch press released over the switch (see
/// [`finish_switch_press`] for the commit semantics).
pub(super) fn on_switch_pointer_release(
    release: On<PointerRelease>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    switches: Query<(
        &mut CupertinoSwitchState,
        &Children,
        Option<&mut SemanticsProperties>,
        Option<&mut ControlledSync<bool>>,
    )>,
    parts: Query<PartVisuals<'_>>,
    part_children: Query<&Children>,
    commands: Commands,
) {
    if release.button != PointerButton::Primary {
        return;
    }
    // Inside release: keep the arena token for the click activation
    // (it swallows and clears it whenever the backend delivers it
    // around this finish).
    finish_switch_press(
        release.entity,
        theme.as_deref(),
        scopes,
        parents,
        true,
        switches,
        parts,
        part_children,
        commands,
    );
}

/// Ends a switch drag wherever the pointer was released (see
/// [`finish_switch_press`]): the drag-end counterpart of the
/// release observer, covering releases outside the switch bounds.
pub(super) fn on_switch_pointer_drag_end(
    end: On<PointerDragEnd>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    switches: Query<(
        &mut CupertinoSwitchState,
        &Children,
        Option<&mut SemanticsProperties>,
        Option<&mut ControlledSync<bool>>,
    )>,
    parts: Query<PartVisuals<'_>>,
    part_children: Query<&Children>,
    commands: Commands,
) {
    if end.button != PointerButton::Primary {
        return;
    }
    // Drag-end finish = release outside the switch: no click
    // activation follows, so the arena token is cleared here (CUP-01).
    finish_switch_press(
        end.entity,
        theme.as_deref(),
        scopes,
        parents,
        false,
        switches,
        parts,
        part_children,
        commands,
    );
}

/// Cancels a switch press without committing the dragged value:
/// the thumb animates back to the committed end stop.
pub(super) fn on_switch_pointer_cancel(
    cancel: On<PointerCancel>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut switches: Query<(&mut CupertinoSwitchState, &Children)>,
    mut parts: Query<PartVisuals<'_>>,
    part_children: Query<&Children>,
) {
    let Ok((mut state, children)) = switches.get_mut(cancel.entity) else {
        return;
    };
    if !state.pressed {
        return;
    }
    state.pressed = false;
    state.cancel_press_reaction();
    state.begin_reaction(0.0);
    state.drag_value = state.value;
    state.drag_fraction = 0.0;
    // No click activation follows a cancel; clear the arena token so it
    // cannot swallow a later activation (CUP-01).
    state.dragged = false;
    state.animate_to_value();
    paint_switch(
        children,
        &part_children,
        &state,
        text_direction_scoped(cancel.entity, theme.as_deref(), &scopes, &parents).is_rtl(),
        &mut parts,
    );
}
