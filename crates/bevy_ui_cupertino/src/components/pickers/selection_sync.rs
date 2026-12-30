//! Wheel selection sync: mirrors foundation scroll state into each
//! wheel adapter and reports selection changes.

use super::{
    Commands, CupertinoDatePickerState, CupertinoPickerSelectedIndex, CupertinoTimerPickerState,
    CupertinoWheelState, CupertinoWheelTarget, Entity, Query, normalize_date_settle,
    report_wheel_change,
};
use bevy::math::Vec2;
use bevy::ui::ComputedNode;
use bevy_ui_foundation::scroll::{FixedExtentSnap, ScrollAxis, ScrollPhysics, ScrollViewState};

// ── Selection sync ────────────────────────────────────────────────────────

/// Mirrors foundation scroll state into each wheel adapter and reports
/// selection changes.
///
/// Per wheel: the drum height is re-measured from `ComputedNode` (C25 — a
/// 150 dp parent re-centres the drum at 75 dp and re-pins the scroll extents
/// so the snap range follows), physics/enabled are kept in step with the
/// adapter, and the adapter caches are refreshed from
/// `ScrollViewState`/`FixedExtentSnap`.
///
/// Index crossings report per `changeReportingBehavior` (haptics unless
/// tap-suppressed), settle edges normalize date columns, and
/// [`CupertinoPickerSelectedIndex`] follows the representative index. Runs
/// after the foundation sync pass in the plugin chain, so same-frame
/// settlements report in the same frame.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive per-wheel sync: measure, mirror, report, settle"
)]
pub(super) fn sync_wheel_selection_system(
    mut wheels: Query<(
        Entity,
        &mut CupertinoWheelState,
        &CupertinoWheelTarget,
        &mut ScrollViewState,
        Option<&mut FixedExtentSnap>,
        Option<&bevy_ui_foundation::ScrollDragTracker>,
        Option<&ComputedNode>,
        Option<&mut CupertinoPickerSelectedIndex>,
    )>,
    mut dates: Query<&mut CupertinoDatePickerState>,
    mut timers: Query<&mut CupertinoTimerPickerState>,
    mut commands: Commands,
) {
    for (
        _entity,
        mut wheel,
        target,
        mut state,
        mut snap_opt,
        tracker,
        computed,
        selected_component,
    ) in &mut wheels
    {
        let count = wheel.item_count();

        // C25: drum height from the laid-out parent extent. Re-pin
        // the scroll extents when it moves so max_offset stays
        // `(count - 1) * extent` under the new viewport. CUP-04:
        // the range is pivot-relative — `min_extent` carries the
        // first row's (negative) pixel offset and the content
        // extent ends at the last row's pixel offset + viewport
        // (identical to the historical values at pivot `0`).
        if let Some(computed) = computed {
            let measured =
                FixedExtentSnap::viewport_extent_from_computed(computed, ScrollAxis::Vertical);
            if measured > 0.0
                && wheel
                    .measured_height_px()
                    .is_none_or(|height| (height - measured).abs() > 0.5)
            {
                wheel.set_measured_height_px(Some(measured));
                state.min_extent.y = wheel.pixel_min_offset();
                let content = if count > 0 {
                    wheel.pixel_max_offset() + measured
                } else {
                    measured
                };
                state.set_extents(
                    Vec2::ZERO.with_y(measured),
                    Vec2::ZERO.with_y(content.max(measured)),
                );
            }
        }

        // Enabled flips keep physics + snap policy in step.
        let expected_physics = if wheel.is_enabled() {
            ScrollPhysics::Bouncing
        } else {
            ScrollPhysics::NeverScrollable
        };
        if state.physics != expected_physics {
            state.physics = expected_physics;
        }
        if let Some(snap) = snap_opt.as_deref_mut()
            && snap.enabled != wheel.is_enabled()
        {
            snap.enabled = wheel.is_enabled();
        }
        let snap = snap_opt
            .as_deref()
            .copied()
            .unwrap_or_else(|| wheel.snap_mirror());

        let dragging = tracker.is_some_and(bevy_ui_foundation::ScrollDragTracker::is_active);
        let moving = state.is_animating()
            || snap.snapping_target().is_some()
            || state.scroll_velocity != Vec2::ZERO
            || dragging;
        let was_moving = wheel.was_moving;
        let previous_selected = wheel.selected_index();

        wheel.apply_scroll_snapshot(&state, &snap, dragging);
        let selected = wheel.selected_index();
        let selected_changed = count > 0 && selected != previous_selected;

        if selected_changed
            && wheel.change_reporting_behavior()
                == super::CupertinoChangeReportingBehavior::OnScrollUpdate
        {
            wheel.mark_reported(selected);
            report_wheel_change(
                *target,
                selected,
                wheel.suppresses_haptics(),
                &mut dates,
                &mut timers,
                &mut commands,
            );
        }
        if !moving
            && wheel.change_reporting_behavior()
                == super::CupertinoChangeReportingBehavior::OnScrollEnd
            && selected != wheel.reported_index()
            && count > 0
        {
            wheel.mark_reported(selected);
            report_wheel_change(
                *target,
                selected,
                wheel.suppresses_haptics(),
                &mut dates,
                &mut timers,
                &mut commands,
            );
        }

        // Settle edge (motion -> idle, or an instant jump): date
        // columns normalize + report once; tap suppression lifts
        // only after this frame's crossings had their chance to
        // report through the suppressed path.
        let settle_edge = (selected_changed || was_moving) && !moving;
        if settle_edge {
            normalize_date_settle(*target, &mut dates, &mut commands);
        }
        if !moving {
            wheel.set_suppress_haptics(false);
        }
        wheel.was_moving = moving;

        if let Some(mut component) = selected_component
            && component.index != selected
        {
            component.index = selected;
        }
    }
}
