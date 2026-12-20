//! Selection reporting and the picker controller handle (WP-3).
//!
//! The foundation `ScrollViewState`/`FixedExtentSnap` pair owns the
//! offset; this module owns what a selection *means* for the owning
//! widget: translating index crossings into the semantic change
//! event of the picker/date/timer family, the Selection haptic tick
//! (suppressed during tap-to-scroll flights, C33), date settle
//! normalization, and the `jumpToItem`/`animateToItem` controller
//! helpers hosts drive spawned wheels through (C28, Flutter's
//! `FixedExtentScrollController`,
//! `widgets/list_wheel_scroll_view.dart:278-303`).

use super::{
    Commands, CupertinoDatePickerState, CupertinoPickerChanged, CupertinoTimerPickerState,
    CupertinoWheelKind, CupertinoWheelState, CupertinoWheelTarget, EasingCurve, Query,
};
use crate::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
use bevy::math::Vec2;
use bevy_ui_foundation::{FixedExtentSnap, ScrollViewState};

/// `jumpToItem` controller handle for a spawned wheel.
///
/// Jumps the foundation scroll state to `index` instantly
/// (representative resolved by the snap policy). Returns the applied
/// offset. The selection sync reports the crossing on the next frame.
pub fn jump_picker_to_item(
    state: &mut ScrollViewState,
    snap: &FixedExtentSnap,
    index: i64,
) -> Vec2 {
    snap.jump_to_item(state, index)
}

/// `animateToItem` controller handle for a spawned wheel: animates
/// the foundation scroll state to `index` over `duration_secs`.
/// Returns the target offset handed to `animate_to`.
pub fn animate_picker_to_item(
    state: &mut ScrollViewState,
    snap: &FixedExtentSnap,
    index: i64,
    duration_secs: f32,
    curve: EasingCurve,
) -> Vec2 {
    snap.animate_to_item(state, index, duration_secs, curve)
}

/// Tap-to-item controller: animates to `index` over the Cupertino
/// 300 ms `easeInOut` tap timing and suppresses Selection haptics
/// for the crossings the flight passes (Flutter suppresses the tick
/// during `_handleChildTap` scrolls, C33) until the selection sync
/// observes the settle.
pub(super) fn tap_picker_to_item(
    wheel: &mut CupertinoWheelState,
    state: &mut ScrollViewState,
    snap: &FixedExtentSnap,
    index: i64,
) {
    wheel.set_suppress_haptics(true);
    let _ = animate_picker_to_item(
        state,
        snap,
        index,
        super::WHEEL_TAP_TO_ITEM_DURATION_SECS,
        EasingCurve::EaseInOut,
    );
}

/// Applies settle-time normalization for a date column that just
/// stopped (WP-12 C28): clamps to min/max or the month end, reports
/// the normalized value once, and ticks Selection. No-op for other
/// wheel kinds or already-valid values.
pub(super) fn normalize_date_settle(
    target: CupertinoWheelTarget,
    dates: &mut Query<&mut CupertinoDatePickerState>,
    commands: &mut Commands,
) {
    if !matches!(target.kind, CupertinoWheelKind::DateColumn(_)) {
        return;
    }
    if let Ok(mut state) = dates.get_mut(target.owner)
        && state.normalize_at_settle().is_some()
    {
        commands.trigger(CupertinoHapticRequested::new(
            target.owner,
            CupertinoHapticKind::Selection,
        ));
        commands.trigger(state.changed_event(target.owner));
    }
}

/// Emits the semantic event of a wheel selection change to its
/// owning widget, ticking Selection haptics on the crossing unless
/// `suppress_haptics` is set (tap-to-scroll, C33).
pub(super) fn report_wheel_change(
    target: CupertinoWheelTarget,
    index: usize,
    suppress_haptics: bool,
    dates: &mut Query<&mut CupertinoDatePickerState>,
    timers: &mut Query<&mut CupertinoTimerPickerState>,
    commands: &mut Commands,
) {
    // Flutter `picker.dart:268-276`: crossing onto a new item ticks
    // Selection. Callers only invoke this on an actual index edge
    // (drag/scroll/keyboard/momentum all gate on the index
    // changing), so the tick can never fire per frame; for date/timer
    // columns it fires only when the column value actually changed.
    // Tap-to-scroll flights suppress it (C33).
    let tick = |commands: &mut Commands| {
        if !suppress_haptics {
            commands.trigger(CupertinoHapticRequested::new(
                target.owner,
                CupertinoHapticKind::Selection,
            ));
        }
    };
    match target.kind {
        CupertinoWheelKind::Picker => {
            tick(commands);
            commands.trigger(CupertinoPickerChanged {
                entity: target.owner,
                index,
            });
        }
        CupertinoWheelKind::DateColumn(column) => {
            if let Ok(mut state) = dates.get_mut(target.owner)
                && state.set_column_index(column, index).is_some()
            {
                tick(commands);
                commands.trigger(state.changed_event(target.owner));
            }
        }
        CupertinoWheelKind::TimerColumn(column) => {
            if let Ok(mut state) = timers.get_mut(target.owner)
                && state.set_column_index(column, index).is_some()
            {
                tick(commands);
                commands.trigger(state.changed_event(target.owner));
            }
        }
    }
}
