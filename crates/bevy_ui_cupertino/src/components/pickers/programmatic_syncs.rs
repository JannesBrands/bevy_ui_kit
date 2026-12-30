//! Programmatic date/timer column syncs: animate wheels toward the
//! owner state through the foundation snap policy.

use super::{
    Changed, CupertinoDateColumn, CupertinoDatePickerState, CupertinoTimerPickerState,
    CupertinoWheelKind, CupertinoWheelState, CupertinoWheelTarget,
    DATE_COLUMN_SCROLL_DURATION_SECS, EasingCurve, Entity, Query, animate_picker_to_item,
};
use bevy_ui_foundation::scroll::{FixedExtentSnap, ScrollViewState};

// ── Programmatic column syncs ─────────────────────────────────────────────

/// Animates one column wheel toward `desired` when it is not already
/// there or heading there (shared by the date/timer syncs).
fn animate_column_toward(
    wheel: &CupertinoWheelState,
    state: &mut ScrollViewState,
    snap: &FixedExtentSnap,
    dragging: bool,
    desired: usize,
    duration_secs: f32,
    curve: EasingCurve,
) {
    if dragging || wheel.item_count() == 0 {
        return;
    }
    let Ok(desired_i) = i64::try_from(desired) else {
        return;
    };
    // A wheel already flying programmatically must not be retargeted
    // by the crossings of its own flight: each crossing reports into
    // the owner state, making the *intermediate* index the desired
    // one for a frame. When the wheel's current selection already
    // equals that intermediate desire, the running flight (started
    // for the final target) owns the wheel — the pre-WP-3 guard.
    if state.is_animating() && wheel.selected_index() == desired {
        return;
    }
    let current_logical = snap.logical_index_for_offset(state.offset.y);
    let desired_logical = snap.nearest_representative_index(desired_i, current_logical);
    let desired_px = snap.offset_for_index(desired_logical);
    if state.is_animating()
        && let Some(target) = state.animation_target()
        && (target.y - desired_px).abs() <= wheel.item_extent() / 2.0
    {
        return;
    }
    if !state.is_animating()
        && snap.snapping_target().is_none()
        && (state.offset.y - desired_px).abs() <= wheel.item_extent() / 2.0
    {
        return;
    }
    let _ = animate_picker_to_item(state, snap, desired_i, duration_secs, curve);
}

/// Animates date-picker column wheels toward a programmatically changed
/// [`CupertinoDatePickerState`] (200 ms `easeInOut`; meridiem 300 ms
/// `easeOut`). Wheels that caused the change already sit on the new index
/// and are left alone, as are wheels mid-drag.
///
/// The day column's weekday prefixes (`show_day_of_week`) are computed
/// from the selected year/month at spawn, so a month/year edit also
/// regenerates the day wheel's materialized labels and semantics
/// labels (Flutter rebuilds the day column for the new month);
/// without the weekday the plain day numbers compare equal and no
/// write lands.
pub(super) fn sync_date_column_programmatic_system(
    owners: Query<(Entity, &CupertinoDatePickerState), Changed<CupertinoDatePickerState>>,
    mut wheels: Query<(
        &mut CupertinoWheelState,
        &CupertinoWheelTarget,
        &mut ScrollViewState,
        &FixedExtentSnap,
        Option<&bevy_ui_foundation::ScrollDragTracker>,
    )>,
) {
    for (owner, state) in &owners {
        for (mut wheel, target, mut scroll, snap, tracker) in &mut wheels {
            if target.owner != owner {
                continue;
            }
            let CupertinoWheelKind::DateColumn(column) = target.kind else {
                continue;
            };
            if column == CupertinoDateColumn::Day && wheel.label_provider.is_none() {
                let labels = state.column_labels(column);
                if wheel.labels != labels {
                    wheel.labels.clone_from(&labels);
                    wheel
                        .semantics_labels
                        .clone_from(&state.column_semantics_labels(column));
                }
            }
            let Some(desired) = state.selected_index(column) else {
                continue;
            };
            let (duration, curve) = state.column_scroll_animation(column);
            animate_column_toward(
                &wheel,
                &mut scroll,
                snap,
                tracker.is_some_and(bevy_ui_foundation::ScrollDragTracker::is_active),
                desired,
                duration,
                curve,
            );
        }
    }
}

/// Animates timer-picker column wheels toward a programmatically changed
/// [`CupertinoTimerPickerState`] (200 ms `easeInOut`, like the date
/// columns). This is the mirror of
/// [`sync_date_column_programmatic_system`]: without it,
/// `set_duration_secs` would update the state while the wheels stayed
/// parked on the old duration. Wheels that caused the change already sit
/// on the new index and are left alone, as are wheels mid-drag.
pub(super) fn sync_timer_column_programmatic_system(
    owners: Query<(Entity, &CupertinoTimerPickerState), Changed<CupertinoTimerPickerState>>,
    mut wheels: Query<(
        &CupertinoWheelState,
        &CupertinoWheelTarget,
        &mut ScrollViewState,
        &FixedExtentSnap,
        Option<&bevy_ui_foundation::ScrollDragTracker>,
    )>,
) {
    for (owner, state) in &owners {
        for (wheel, target, mut scroll, snap, tracker) in &mut wheels {
            if target.owner != owner {
                continue;
            }
            let CupertinoWheelKind::TimerColumn(column) = target.kind else {
                continue;
            };
            let Some(desired) = state.selected_index(column) else {
                continue;
            };
            animate_column_toward(
                wheel,
                &mut scroll,
                snap,
                tracker.is_some_and(bevy_ui_foundation::ScrollDragTracker::is_active),
                desired,
                DATE_COLUMN_SCROLL_DURATION_SECS,
                EasingCurve::EaseInOut,
            );
        }
    }
}

// ── Fonts & tab stops ─────────────────────────────────────────────────────
