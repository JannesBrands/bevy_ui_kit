//! Sheet drag application and drag-end settling (split from
//! `sheet_interaction.rs` for the LOC limit, WP-6).

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items are consumed across the private sheets_carousel/containment modules (fallback observer registration, drag axis/tracker queries)"
)]

use super::sheet_interaction::{detent_for_fraction, sheet_proportional_duration};
use super::sheet_state::{
    Md3SheetAnimationStyle, Md3SheetDetent, Md3SheetDetents, Md3SheetDragAxis, Md3SheetDragTracker,
    Md3SheetRestingDetent, Md3SheetRestingFraction, Md3SheetSizing, Md3SheetState,
    Md3SwipeToDismiss, SHEET_DETENT_DISTANCE_DP, SHEET_DRAG_SLOP_DP, SHEET_FLING_VELOCITY_DP_S,
    sheet_outward_offset,
};
use crate::components::containment::{axis_dominant, drag_axes};
use crate::core::events::{DismissReason, Md3Dismissed};
use crate::core::layout::{Md3LayoutSpec, Md3SizeMode};
use crate::foundations::theme::Md3Theme;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Commands, Query};
use bevy::math::Vec2;
use bevy::picking::events::{PointerDrag, PointerDragEnd};
use bevy::time::Time;
use bevy::ui::{ComputedNode, Node, UiTransform, Val};
use bevy_ui_foundation::numeric::percent_translation;
use bevy_ui_foundation::{
    AnimatedBoxState, AnimatedOpacityState, AnimatedTransformState, PointerSpace, SpringScalar,
    TimedCurve,
};

/// Applies the signed live drag translation to a sheet surface node.
///
/// Mirrors Flutter's `SlideTransition`: the sheet follows the pointer while
/// the gesture is in flight instead of staying frozen until release.
/// `live_dp` is outward-positive, so a bottom sheet moves down, a leading
/// side sheet moves left, and a trailing side
/// sheet moves right.
fn apply_sheet_translation(node: &mut Node, axis: Md3SheetDragAxis, live_dp: f32) {
    let translation = Val::Px(-live_dp);
    if axis.horizontal {
        if axis.outward_sign < 0.0 {
            node.left = translation;
        } else {
            node.right = translation;
        }
    } else {
        node.bottom = translation;
    }
}

/// Restores the docked edge after a drag ends.
pub(super) fn reset_sheet_translation(node: &mut Node, axis: Md3SheetDragAxis) {
    if axis.horizontal {
        if axis.outward_sign < 0.0 {
            node.left = Val::ZERO;
        } else {
            node.right = Val::ZERO;
        }
    } else {
        node.bottom = Val::ZERO;
    }
}

/// Accumulates an in-flight pointer drag into the sheet state.
///
/// The drag handle is a decorative `Pickable::IGNORE` child
/// (`flutter_parity_containment.rs` pins that), so the pickable target is the
/// sheet surface itself; pointer events from the handle bubble up to the
/// surface observer. The function now also writes the live translation onto
/// the surface `Node` and records the measured height for the proportional
/// dismiss threshold (M1.1/M1.3).
pub(super) fn apply_sheet_drag_event(
    sheet: Entity,
    drag: &PointerDrag,
    space: &PointerSpace<'_>,
    time: Option<&Time>,
    sheets: &mut Query<(
        &mut Md3SheetState,
        &Md3SheetDragAxis,
        Option<&mut Md3SheetDragTracker>,
    )>,
    nodes: &mut Query<&mut Node>,
    computed: &Query<&ComputedNode>,
) -> bool {
    let Ok((mut state, axis, mut tracker)) = sheets.get_mut(sheet) else {
        return false;
    };
    let axis = *axis;
    // Direction dominance: a bottom sheet only consumes vertical-primary
    // drags and a side sheet only horizontal-primary ones. Cross-axis
    // travel beyond the tap slop is not consumed (and not recorded), so a
    // vertical scroll over a side sheet — or a horizontal swipe over a
    // bottom sheet — leaves the sheet untouched.
    let distance = space.to_dp(drag.distance);
    let (primary_dp, cross_dp) = drag_axes(distance, axis.horizontal);
    if !axis_dominant(primary_dp, cross_dp) {
        return false;
    }
    if let Ok(measured) = computed.get(sheet) {
        let scale = measured.inverse_scale_factor();
        state.set_sheet_height(measured.size().y * scale);
        // Store the side sheet's full (Expanded) width: the measured width
        // is detent-scaled, so divide the fraction back out.
        let fraction = state.extent_fraction();
        if fraction > 0.0 {
            state.set_sheet_width(measured.size().x * scale / fraction);
        }
    }
    let outward_dp = axis.project(space.to_dp(drag.delta));
    // Flutter's vertical drag recognizer debits the travel up to
    // acceptance: movement only starts translating the sheet on the
    // segment after the accumulated travel first exceeds the touch
    // slop (`onlyAcceptDragOnThreshold`, `bottom_sheet.dart:1455`).
    // Bevy's first `PointerDrag` delta carries the whole pre-acceptance
    // travel, so the tracker holds it back until acceptance lands.
    let applied_dp = if let Some(tracker) = tracker.as_deref_mut() {
        tracker.raw_offset_dp += outward_dp;
        if tracker.accepted_base_dp.is_some() {
            outward_dp
        } else {
            if tracker.raw_offset_dp.abs() > SHEET_DRAG_SLOP_DP {
                tracker.accepted_base_dp = Some(tracker.raw_offset_dp);
            }
            0.0
        }
    } else {
        outward_dp
    };
    // Track the live offset in both directions: inward travel pulls the
    // surface back toward its docked edge, so the dismissal threshold must see
    // the current offset, not the largest offset seen during the gesture.
    state.apply_drag(applied_dp);
    let mut live_dp = 0.0;
    if let Some(mut tracker) = tracker {
        if applied_dp < 0.0 {
            tracker.inward_dp += applied_dp;
        } else {
            tracker.inward_dp = 0.0;
        }
        // Flutter's `BottomSheet`/`Drawer` can only be dragged toward their
        // docked edge while open: the surface itself never leaves its resting
        // position and must not be pulled further open than it already is.
        // Clamp the live translation at the docked edge (outward >= 0), so a
        // bottom sheet only moves down and a side sheet only moves outward.
        // Side sheets still record inward travel for their detent extension;
        // bottom sheets ignore upward travel on release as well.
        tracker.live_offset_dp = (tracker.live_offset_dp + applied_dp).max(0.0);
        live_dp = tracker.live_offset_dp;
        if let Some(time) = time {
            tracker.velocity.record(outward_dp, time.delta_secs());
        }
    }
    if let Ok(mut node) = nodes.get_mut(sheet) {
        apply_sheet_translation(&mut node, axis, live_dp);
    }
    true
}

/// Converts the live pixel drag offset into the fractional slide offset.
///
/// During a drag the surface follows the pointer through its docked-edge
/// inset (`Node.bottom`/`left`/`right`); the timed settle/exit animations
/// run on the fractional [`UiTransform`] offset instead. Converting in the
/// release frame (edge inset back to zero, transform offset set to
/// `live / extent`) keeps the rendered position identical and lets the
/// animation continue from exactly where the pointer left it — no teleport.
fn convert_live_drag_to_slide(
    sheet: Entity,
    axis: Md3SheetDragAxis,
    live_dp: f32,
    extent_dp: f32,
    nodes: &mut Query<&mut Node>,
    transforms: &mut Query<&mut AnimatedTransformState>,
    ui_transforms: &mut Query<&mut UiTransform>,
) -> f32 {
    if let Ok(mut node) = nodes.get_mut(sheet) {
        reset_sheet_translation(&mut node, axis);
    }
    let fraction = if extent_dp > 0.0 {
        (live_dp / extent_dp).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let offset = sheet_outward_offset(axis) * fraction;
    if let Ok(mut transform) = transforms.get_mut(sheet) {
        transform.offset_x = Some(SpringScalar::new(offset.x));
        transform.offset_y = Some(SpringScalar::new(offset.y));
        transform.offset_x_timed = None;
        transform.offset_y_timed = None;
        transform.timed_pending = false;
    }
    if let Ok(mut ui) = ui_transforms.get_mut(sheet) {
        ui.translation = percent_translation(offset.x, offset.y).translation;
    }
    fraction
}

/// Outcome of one [`finish_sheet_drag`] settlement.
///
/// `settled` is `false` only when the call was a no-op (no sheet state, or
/// the tracker's `active` flag already consumed by the sibling settle
/// path); callers key the typed drag-ended event and the propagation
/// stop off it so exactly one settlement reports per gesture.
/// `is_closing` mirrors Flutter's `BottomSheetDragEndHandler(details,
/// isClosing:)` (`bottom_sheet.dart:320`): the release is dismissing the
/// sheet.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct SheetDragFinish {
    /// The gesture was settled by this call.
    pub(super) settled: bool,
    /// The sheet consumed the drag end (axis-dominant, or dismissing).
    pub(super) consumed: bool,
    /// The settle dismisses the sheet (`isClosing`).
    pub(super) is_closing: bool,
}

/// Computes the viewport fraction remaining after an outward drag.
///
/// A measured bottom sheet's `extent_dp` is the height of the current
/// detent, so `live_dp / extent_dp` is the fraction of the *sheet* dragged
/// off-screen; multiplying by `previous_fraction` converts it to a viewport
/// fraction. Side sheets store their full expanded width as `extent_dp`, so
/// their ratio is already a viewport fraction and is used unchanged. When
/// no extent was measured (`extent_dp <= 0.0`), fall back to twice the live
/// drag (with a tiny floor so a zero drag cannot divide by zero) and use the
/// ratio unchanged, preserving the previous unmeasured behaviour.
#[must_use]
fn current_fraction_after_drag(
    previous_fraction: f32,
    live_dp: f32,
    extent_dp: f32,
    is_bottom: bool,
) -> f32 {
    let settle_extent = if extent_dp > 0.0 {
        extent_dp
    } else {
        live_dp.max(1.0) * 2.0
    };
    let sheet_fraction = live_dp / settle_extent;
    let viewport_delta = if is_bottom && extent_dp > 0.0 {
        sheet_fraction * previous_fraction
    } else {
        sheet_fraction
    };
    (previous_fraction - viewport_delta).clamp(0.0, 1.0)
}

/// Settles a finished sheet drag: dismiss, expand, collapse, or settle back.
///
/// Mirrors Flutter's `_handleDragEnd` (`bottom_sheet.dart:290-322`): a
/// release velocity past [`SHEET_FLING_VELOCITY_DP_S`] (700 dp/s, estimated
/// over the last drag events) flings the sheet, a release below half extent
/// settles it open, and crossing the close-progress threshold dismisses it.
/// The crate's extra Expanded detent steps down on an outward fling instead
/// of dismissing outright. Whatever the outcome, the surface animates from
/// its release position over a remaining-distance-proportional duration —
/// the drag offset is never teleported to zero. Detent height changes
/// tween the surface height in pixels and restore the percentage layout on
/// completion (see [`on_md3_sheet_transition_completed`]).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive widget visual synchronisation step"
)]
pub(super) fn finish_sheet_drag(
    sheet: Entity,
    end: &PointerDragEnd,
    space: &PointerSpace<'_>,
    theme: Option<&Md3Theme>,
    animation_style: Option<Md3SheetAnimationStyle>,
    sheets: &mut Query<(
        &mut Md3SheetState,
        &Md3SwipeToDismiss,
        &Md3SheetDragAxis,
        Option<&mut Md3SheetDragTracker>,
        Option<&Md3SheetDetents>,
        Option<&Md3SheetSizing>,
    )>,
    nodes: &mut Query<&mut Node>,
    specs: &mut Query<&mut Md3LayoutSpec>,
    transforms: &mut Query<&mut AnimatedTransformState>,
    opacities: &mut Query<&mut AnimatedOpacityState>,
    boxes: &mut Query<&mut AnimatedBoxState>,
    ui_transforms: &mut Query<&mut UiTransform>,
    computed: &Query<&ComputedNode>,
    commands: &mut Commands,
) -> SheetDragFinish {
    let Ok((mut state, gesture, axis, tracker, detents, sizing)) = sheets.get_mut(sheet) else {
        return SheetDragFinish::default();
    };
    let detents: Option<Vec<f32>> = detents.map(|detents| detents.fractions.clone());
    let content_sized = sizing.is_some_and(|sizing| sizing.is_content());
    // Exactly-once settlement: the first drag-end handler to arrive clears
    // the flag; a second arrival (sheet observer after the fallback, or
    // vice versa) is a no-op and consumes nothing.
    let (last_inward_dp, velocity, live_dp, tracker_active) = match &tracker {
        Some(tracker) => (
            tracker.inward_dp,
            tracker.velocity.velocity_dp_s,
            tracker.live_offset_dp,
            tracker.active,
        ),
        None => (0.0, 0.0, state.drag_offset, true),
    };
    if !tracker_active {
        return SheetDragFinish::default();
    }
    if let Some(mut tracker) = tracker {
        tracker.active = false;
    }
    if let Ok(measured) = computed.get(sheet) {
        let scale = measured.inverse_scale_factor();
        state.set_sheet_height(measured.size().y * scale);
        let fraction = state.extent_fraction();
        if fraction > 0.0 {
            state.set_sheet_width(measured.size().x * scale / fraction);
        }
    }
    let axis = *axis;
    let gesture = *gesture;
    // Direction dominance on the whole gesture: a cross-axis-dominant
    // release settles back to the previous detent and is not consumed.
    let distance = space.to_dp(end.distance);
    let (primary_dp, cross_dp) = drag_axes(distance, axis.horizontal);
    let dominant = axis_dominant(primary_dp, cross_dp);
    let directional_dp = axis.project(distance);
    // The converted distance is the total from the gesture start; if the last travel
    // was inward, use that continuous segment for the detent decision instead
    // of a net distance that could have been cancelled by an earlier drag.
    let detent_delta_dp = if last_inward_dp < 0.0 {
        last_inward_dp
    } else {
        directional_dp
    };
    let previous_detent = state.detent;
    let extent_dp = state.dismiss_extent_dp();
    let can_dismiss = state.dismissible && gesture.enabled;
    let by_distance = live_dp >= gesture.resolved_distance_threshold(extent_dp);
    let by_velocity = velocity >= gesture.velocity_threshold_dp_s;
    let fling_out = velocity >= SHEET_FLING_VELOCITY_DP_S;
    // An inward fling (velocity <= -700 dp/s) is not an expand signal on its
    // own in legacy mode: it is how a dragged-out sheet returns to its
    // resting detent (Flutter `forward()` to value 1). With configured
    // detent fractions an inward fling steps to the next higher snap
    // point instead (WP-6, F-07).
    let fling_in = velocity <= -SHEET_FLING_VELOCITY_DP_S;
    let is_bottom = state.kind.is_bottom();
    let previous_fraction = if detents.is_some() {
        state.extent_fraction()
    } else {
        previous_detent.height_fraction()
    };

    // Outcome: (is_dismissal, target detent, target fraction). Flutter's
    // BottomSheet only moves toward the docked edge and release either
    // dismisses or settles back open; it never steps to another detent.
    // Side sheets are a crate extension and keep their detent stepping.
    let (dismiss, target_detent, target_fraction) = if !dominant {
        (false, previous_detent, previous_fraction)
    } else if let Some(fractions) = &detents {
        // Explicit multi-detent extension (not Flutter's default
        // BottomSheet drag): snap by release position or fling direction.
        let current_fraction =
            current_fraction_after_drag(previous_fraction, live_dp, extent_dp, is_bottom);
        let dismiss_now = can_dismiss
            && (by_distance
                || (fling_out
                    && fractions
                        .iter()
                        .all(|fraction| *fraction >= current_fraction - f32::EPSILON)));
        if dismiss_now {
            (true, Md3SheetDetent::Hidden, 0.0)
        } else {
            let target = if fling_out {
                fractions
                    .iter()
                    .copied()
                    .rfind(|fraction| *fraction < current_fraction - f32::EPSILON)
                    .unwrap_or(previous_fraction)
            } else if fling_in {
                fractions
                    .iter()
                    .copied()
                    .find(|fraction| *fraction > current_fraction + f32::EPSILON)
                    .unwrap_or(previous_fraction)
            } else {
                fractions
                    .iter()
                    .copied()
                    .min_by(|a, b| {
                        (a - current_fraction)
                            .abs()
                            .partial_cmp(&(b - current_fraction).abs())
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .unwrap_or(previous_fraction)
            };
            if target <= 0.0 && can_dismiss {
                (true, Md3SheetDetent::Hidden, 0.0)
            } else {
                (false, detent_for_fraction(target), target)
            }
        }
    } else if is_bottom {
        // Flutter `_handleDragEnd`: outward fling past 700 dp/s or travel
        // past half the sheet height dismisses; otherwise settle back open.
        if can_dismiss && (by_distance || by_velocity) {
            (true, Md3SheetDetent::Hidden, 0.0)
        } else {
            (false, previous_detent, previous_fraction)
        }
    } else if can_dismiss && by_distance {
        (true, Md3SheetDetent::Hidden, 0.0)
    } else if detent_delta_dp <= -SHEET_DETENT_DISTANCE_DP {
        (false, Md3SheetDetent::Expanded, 1.0)
    } else if can_dismiss && by_velocity {
        (true, Md3SheetDetent::Hidden, 0.0)
    } else if detent_delta_dp >= SHEET_DETENT_DISTANCE_DP
        && previous_detent == Md3SheetDetent::Expanded
    {
        (false, Md3SheetDetent::Collapsed, 0.5)
    } else {
        (false, previous_detent, previous_fraction)
    };

    let reduced_motion = theme.is_some_and(|theme| theme.reduced_motion);
    let animation_style = animation_style.unwrap_or_default();
    let enter_secs = animation_style.resolved_enter_duration_secs();
    let enter_curve = animation_style.resolved_enter_curve();
    // Fallback extent for the fraction when layout never measured the sheet
    // (headless hosts): settle/settle-out still animate, just against a
    // nominal extent instead of staying frozen at the release offset.
    let settle_extent_dp = if extent_dp > 0.0 {
        extent_dp
    } else {
        live_dp.max(1.0) * 2.0
    };
    let fraction = convert_live_drag_to_slide(
        sheet,
        axis,
        live_dp,
        settle_extent_dp,
        nodes,
        transforms,
        ui_transforms,
    );
    state.detent = target_detent;
    state.fraction = target_fraction;
    state.drag_offset = 0.0;
    let settled = *state;

    if dismiss {
        // Preserve the detent the sheet was resting at before the swipe for
        // `open_sheet`; the dismissal observer runs the proportional exit
        // from the converted slide offset.
        if !previous_detent.is_hidden() {
            commands
                .entity(sheet)
                .insert(Md3SheetRestingDetent(previous_detent))
                .insert(Md3SheetRestingFraction::new(previous_fraction));
        }
        commands.trigger(Md3Dismissed {
            entity: sheet,
            reason: DismissReason::Swipe,
        });
        return SheetDragFinish {
            settled: true,
            consumed: true,
            is_closing: true,
        };
    }

    // Settle back to the docked edge over the remaining fraction of the
    // enter duration (never a teleport), and restore full opacity if the
    // drag grabbed the sheet mid-entry.
    let duration_secs = sheet_proportional_duration(enter_secs, fraction, reduced_motion);
    if fraction > f32::EPSILON
        && let Ok(mut transform) = transforms.get_mut(sheet)
    {
        transform.set_timed_offset(Vec2::ZERO, duration_secs, enter_curve);
    }
    if let Ok(mut opacity) = opacities.get_mut(sheet)
        && opacity.value() < 0.999
    {
        opacity.set_timed(1.0, duration_secs, enter_curve);
    }

    // Detent resize: tween the pixel height when the current height is
    // known, otherwise apply the percentage detent immediately. Side
    // sheets apply their detent width fraction on settle (see
    // `sync_sheet_detent_visuals`). Content-sized sheets keep their
    // auto extent regardless of the snap outcome.
    let resized = (target_fraction - previous_fraction).abs() > f32::EPSILON;
    if !is_bottom && resized && !content_sized {
        sync_sheet_detent_visuals(settled, target_fraction, content_sized, sheet, nodes, specs);
    }
    if is_bottom && resized && !content_sized {
        let current_height_px = state.sheet_height_dp;
        let animated_height =
            current_height_px > 0.0 && previous_fraction > 0.0 && boxes.get(sheet).is_ok();
        if animated_height {
            let target_height_px = current_height_px * target_fraction / previous_fraction;
            let resize_fraction = (target_fraction - previous_fraction).abs();
            let resize_duration =
                sheet_proportional_duration(enter_secs, resize_fraction, reduced_motion);
            if let Ok(mut animated_box) = boxes.get_mut(sheet) {
                animated_box.height_timed = Some(TimedCurve::new(
                    current_height_px,
                    target_height_px,
                    resize_duration,
                    enter_curve,
                ));
                animated_box.height = None;
                animated_box.timed_pending = true;
            }
            if let Ok(mut node) = nodes.get_mut(sheet) {
                node.height = Val::Px(current_height_px);
            }
        } else {
            sync_sheet_detent_visuals(settled, target_fraction, content_sized, sheet, nodes, specs);
        }
    }
    SheetDragFinish {
        settled: true,
        consumed: dominant,
        is_closing: false,
    }
}

/// Mirrors the current detent into the sheet surface layout.
pub(super) fn sync_sheet_detent_visuals(
    state: Md3SheetState,
    effective_fraction: f32,
    content_sized: bool,
    sheet: Entity,
    nodes: &mut Query<&mut Node>,
    specs: &mut Query<&mut Md3LayoutSpec>,
) {
    if state.kind.is_bottom() {
        if content_sized {
            if let Ok(mut node) = nodes.get_mut(sheet) {
                node.height = Val::Auto;
            }
            if let Ok(mut spec) = specs.get_mut(sheet) {
                spec.height = Md3SizeMode::Fit;
            }
            return;
        }
        let height = Val::Percent(effective_fraction * 100.0);
        if let Ok(mut node) = nodes.get_mut(sheet) {
            node.height = height;
        }
        if let Ok(mut spec) = specs.get_mut(sheet) {
            spec.height = Md3SizeMode::Percent(effective_fraction * 100.0);
        }
        return;
    }
    if content_sized {
        if let Ok(mut node) = nodes.get_mut(sheet) {
            node.width = Val::Auto;
        }
        if let Ok(mut spec) = specs.get_mut(sheet) {
            spec.width = Md3SizeMode::Fit;
        }
        return;
    }
    // Side-sheet detent parity: the width resolves as the same fraction of
    // the sheet's full width that a bottom sheet applies to its height.
    let width_dp = state.sheet_width_dp * effective_fraction;
    if width_dp <= 0.0 {
        return;
    }
    if let Ok(mut node) = nodes.get_mut(sheet) {
        node.width = Val::Px(width_dp);
    }
    if let Ok(mut spec) = specs.get_mut(sheet) {
        spec.width = Md3SizeMode::Fixed(width_dp);
    }
}

#[cfg(test)]
mod tests {
    use super::current_fraction_after_drag;

    #[test]
    fn measured_bottom_sheet_at_half_detent_deducts_viewport_fraction() {
        // 400 dp sheet at 0.5 of an 800 dp viewport: dragging 80 dp is
        // 0.2 of the sheet but only 0.1 of the viewport, leaving 0.40.
        let result = current_fraction_after_drag(0.5, 80.0, 400.0, true);
        assert!((result - 0.40).abs() < 1e-6, "got {result}");
    }

    #[test]
    fn measured_bottom_sheet_at_full_detent_deducts_viewport_fraction() {
        let result = current_fraction_after_drag(1.0, 200.0, 800.0, true);
        assert!((result - 0.75).abs() < 1e-6, "got {result}");
    }

    #[test]
    fn measured_side_sheet_deducts_full_width_fraction() {
        // Side sheets store the full expanded width, so 80 dp of 800 dp is
        // already 0.1 of the viewport.
        let result = current_fraction_after_drag(0.5, 80.0, 800.0, false);
        assert!((result - 0.40).abs() < 1e-6, "got {result}");
    }

    #[test]
    fn unmeasured_bottom_sheet_uses_fallback_extent() {
        // No measured extent: the fallback extent is twice the live drag,
        // so 80 dp deducts 0.5 from the full detent.
        let result = current_fraction_after_drag(1.0, 80.0, 0.0, true);
        assert!((result - 0.5).abs() < 1e-6, "got {result}");
    }
}
