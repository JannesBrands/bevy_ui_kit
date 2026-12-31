//! Sliding segmented pointer/keyboard observers and the step system:
//! the Flutter drag model (`started_on_selected`, highlight commit,
//! 50 dp Y-threshold abort), activation, roving arrow keys, and the
//! per-frame spring/focus/a11y sync. Split from `sliding_segmented`
//! for the LOC limit (the slider `inner.rs` precedent).
//!
//! Since the F-16/WP-26-10 consolidation the sliding control rides
//! Bevy's `RadioGroup` exactly like the classic control: the root
//! carries `bevy_ui_widgets::RadioGroup`, every segment carries
//! `RadioButton` (not `Button`), and Bevy's `RadioGroupPlugin`
//! proposals (`ValueChange<Entity>` from pointer clicks, focused
//! `Space`/`Enter`, and group-focused arrows/`Home`/`End`) are
//! applied by the single [`apply_sliding_segment_selection`]
//! routine below. The segment `Activate` observer remains the
//! semantic-activation path (assistive technologies, host code,
//! tests) and funnels into the same routine; `RadioButton` emits
//! no automatic `Activate`, so the two paths can never
//! double-fire. What stays Cupertino-owned is the Flutter
//! recognizer-team drag on the root/segments: press/drag track the
//! highlight and the release (or an outside-release drag end)
//! commits it — the click proposal a tap also produces is
//! arbitrated against that commit (see the momentary dedup token
//! lifecycle on the state), never a second emission.

use super::super::segmented_shared::{
    CupertinoSegmentLabels, CupertinoSegmentedChanged, index_of_segment_value, roving_next_index,
    segment_tab_stop_index, sync_segment_accessibility, sync_segment_accessibility_children,
    sync_segment_focus_surface,
};
use super::super::shared::{
    CupertinoControlPart, PartVisuals, apply_radio_checked_projection, pointer_local,
    pointer_local_x, step_context, sync_disabled_surface, text_direction_scoped,
};
use super::paint::{SlidingSegmentContentVisuals, paint_sliding_segments};
use super::{
    CupertinoSlidingSegmentedControlState, SLIDING_SEGMENTED_FONT_DP,
    SLIDING_SEGMENTED_PRESSED_SCALE, SLIDING_SEGMENTED_TOUCH_Y_DISTANCE_THRESHOLD,
    SLIDING_SEGMENTED_VERTICAL_PADDING_DP,
};
use crate::components::shared::{
    TextScaleInputs, effective_letter_spacing, effective_text_style, project_text_font,
    rtl_row_direction, scaled_size_for_factor, style_binding_color,
};
use crate::foundation::UiMotionConfig;
use crate::foundations::colors::CupertinoThemeScope;
use crate::foundations::font_registry::CupertinoFontRegistry;
use crate::foundations::theme::{CupertinoBgColor, CupertinoThemeData};
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::ecs::world::World;
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::math::Vec2;
use bevy::picking::events::{
    PointerCancel, PointerDrag, PointerDragEnd, PointerPress, PointerRelease,
};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::BackgroundColor;
use bevy::text::{LetterSpacing, LineHeight};
use bevy::time::Time;
use bevy::ui::{Checked, ComputedNode, InteractionDisabled, Node, UiGlobalTransform};
use bevy::ui_widgets::{Activate, ValueChange};
use bevy_ui_foundation::{PointerSpace, SemanticsProperties};

/// Exclusive Bevy `Checked` projection over the sliding segments:
/// the selected segment carries `Checked`, every sibling loses it
/// (momentary mode carries none — it has no persistent selection).
/// The shared core is [`apply_radio_checked_projection`].
fn apply_sliding_checked_projection(
    commands: &mut Commands,
    children: &Children,
    segments_q: &Query<&CupertinoControlPart>,
    selected_value: Option<u32>,
) {
    let members: Vec<(Entity, bool)> = children
        .iter()
        .copied()
        .filter_map(|child| match segments_q.get(child) {
            Ok(CupertinoControlPart::SlidingSegment(candidate)) => {
                Some((child, selected_value == Some(*candidate)))
            }
            _ => None,
        })
        .collect();
    apply_radio_checked_projection(commands, members);
}

/// Applies a sliding-segment selection (or a momentary emission) to
/// the state, thumb paint, accessibility, and Bevy `Checked`
/// projection, emitting `CupertinoSegmentedChanged` exactly once
/// per genuine selection move.
///
/// This is the sliding analogue of the classic control's
/// `apply_cupertino_segment_selection` (`segmented_observers.rs`):
/// one routine behind the Bevy `RadioGroup` proposal path
/// (`semantic = false`) and the semantic `Activate` path
/// (`semantic = true`). The flag matters only in momentary mode:
///
/// * a proposal (`semantic = false`) that arrives while a pointer
///   press cycle is still open is the click paired with that
///   cycle — Bevy dispatches `PointerClick` before
///   `PointerRelease`, and the release/drag-end finish owns the
///   momentary emission, so the proposal is swallowed; a proposal
///   right after a release emission (token still set, same batch)
///   is swallowed and consumes the token;
/// * a semantic `Activate` (`semantic = true`) always emits in
///   momentary mode: a `RadioButton` emits no automatic
///   `Activate`, so every `Activate` reaching here is a genuine
///   assistive-technology/host activation and must never be eaten
///   by the dedup token (F-16).
///
/// Disabled segments (whole-control or per-segment) reject every
/// path, matching the state gate both observers relied on before
/// the consolidation.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for segment/group/paint/a11y"
)]
fn apply_sliding_segment_selection(
    root: Entity,
    winner: Entity,
    rtl: bool,
    semantic: bool,
    segments_q: &Query<&CupertinoControlPart>,
    controls: &mut Query<(
        &mut CupertinoSlidingSegmentedControlState,
        Option<&CupertinoSegmentLabels>,
        &Children,
    )>,
    parts: &mut Query<PartVisuals<'_>>,
    content: &mut Query<SlidingSegmentContentVisuals<'_>>,
    clip_children: &Query<&Children>,
    segment_a11y: Query<(&CupertinoControlPart, Option<&mut SemanticsProperties>)>,
    commands: &mut Commands,
) -> bool {
    let Ok(part) = segments_q.get(winner) else {
        return false;
    };
    let CupertinoControlPart::SlidingSegment(value) = *part else {
        return false;
    };
    let Ok((mut state, labels, children)) = controls.get_mut(root) else {
        return false;
    };
    if state.is_segment_disabled(value) {
        return false;
    }
    if state.is_momentary {
        // Momentary segments fire the event without a persistent
        // selection (no thumb paints, no `Checked`).
        if !semantic {
            if state.pressed || state.dragging {
                // Click proposal paired with the still-open press
                // cycle: the release/drag-end finish emits.
                return false;
            }
            if state.momentary_press_emitted {
                // Click proposal paired with a just-finished release
                // in the same dispatch batch: consumed, no re-fire.
                state.momentary_press_emitted = false;
                return false;
            }
        }
        commands.trigger(CupertinoSegmentedChanged {
            entity: root,
            value,
        });
        return true;
    }
    if !state.select_value(value) {
        return false;
    }
    paint_sliding_segments(children, &state, rtl, parts, content, clip_children);
    // Exclusive `Checked` projection (Bevy `RadioButton` state).
    apply_sliding_checked_projection(commands, children, segments_q, state.selected_value());
    sync_segment_accessibility_children(
        children,
        &state.values,
        state.selected_index,
        labels,
        segment_a11y,
        |part| match part {
            CupertinoControlPart::SlidingSegment(value) => Some(*value),
            _ => None,
        },
        |candidate| state.is_segment_disabled(candidate),
    );
    if let Some(event) = state.changed_event(root) {
        commands.trigger(event);
    }
    true
}

/// Applies Bevy-originated `ValueChange<Entity>` proposals to the
/// sliding group.
///
/// Bevy's radio observers never mutate `Checked` themselves; they
/// propose the clicked/keyboard-selected member here (pointer click
/// on a `RadioButton`, focused `Space`/`Enter` on a segment, and
/// arrows/`Home`/`End` while the `RadioGroup` root itself is
/// focused). Non-momentary proposals apply through
/// [`apply_sliding_segment_selection`]; a proposal paired with an
/// in-flight pointer press is arbitrated there against the
/// release commit (a tap's click selects first and the release
/// finish then no-ops, so exactly one event fires; a thumb drag's
/// release over another segment has no click proposal at all and
/// commits from the drag state). This observer supersedes Bevy's
/// `radio_self_update` helper — registering both would race two
/// `Checked` writes, so hosts must not add it for Cupertino
/// sliding segmented controls.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for segment/group/paint/a11y"
)]
pub(super) fn on_sliding_segment_group_value_change(
    change: On<ValueChange<Entity>>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    segments_q: Query<&CupertinoControlPart>,
    mut controls: Query<(
        &mut CupertinoSlidingSegmentedControlState,
        Option<&CupertinoSegmentLabels>,
        &Children,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    mut content: Query<SlidingSegmentContentVisuals<'_>>,
    clip_children: Query<&Children>,
    segment_a11y: Query<(&CupertinoControlPart, Option<&mut SemanticsProperties>)>,
    mut commands: Commands,
) {
    let _ = apply_sliding_segment_selection(
        change.source,
        change.value,
        text_direction_scoped(change.source, theme.as_deref(), &scopes, &parents).is_rtl(),
        false,
        &segments_q,
        &mut controls,
        &mut parts,
        &mut content,
        &clip_children,
        segment_a11y,
        &mut commands,
    );
}

/// Selects a sliding segment on semantic activation.
///
/// The segment carries `RadioButton`, not `Button`, so Bevy emits
/// no automatic `Activate` for clicks or focused keys (those flow
/// through `ValueChange<Entity>` instead); this observer serves
/// host-triggered semantic activation (assistive technologies,
/// tests) and applies the selection — or, in momentary mode, the
/// emission — exactly like the native path via
/// [`apply_sliding_segment_selection`], without consulting the
/// momentary dedup token (F-16: a keyboard/semantic `Activate` is
/// never the paired click duplicate).
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for segment/group/paint/a11y"
)]
pub(super) fn on_sliding_segment_activate(
    activate: On<Activate>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    segments_q: Query<&CupertinoControlPart>,
    mut controls: Query<(
        &mut CupertinoSlidingSegmentedControlState,
        Option<&CupertinoSegmentLabels>,
        &Children,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    mut content: Query<SlidingSegmentContentVisuals<'_>>,
    clip_children: Query<&Children>,
    segment_a11y: Query<(&CupertinoControlPart, Option<&mut SemanticsProperties>)>,
    mut commands: Commands,
) {
    let entity = activate.entity;
    let Ok(parent) = parents.get(entity) else {
        return;
    };
    let _ = apply_sliding_segment_selection(
        parent.parent(),
        entity,
        text_direction_scoped(parent.parent(), theme.as_deref(), &scopes, &parents).is_rtl(),
        true,
        &segments_q,
        &mut controls,
        &mut parts,
        &mut content,
        &clip_children,
        segment_a11y,
        &mut commands,
    );
}

/// Whether a drag update has left the control rect by more than the
/// 50 dp threshold (`_hasDraggedTooFar`,
/// `sliding_segmented_control.dart:676-688`): the L2 distance from the
/// closest rect point exceeds 50.
fn has_dragged_too_far(local: Vec2, size: Vec2) -> bool {
    let excess_x = size
        .x
        .mul_add(-0.5, size.x.mul_add(-0.5, local.x).abs())
        .max(0.0);
    let excess_y = size
        .y
        .mul_add(-0.5, size.y.mul_add(-0.5, local.y).abs())
        .max(0.0);
    excess_y.mul_add(excess_y, excess_x * excess_x) > SLIDING_SEGMENTED_TOUCH_Y_DISTANCE_THRESHOLD
}

/// Drags across sliding segments (Flutter's `onUpdate` model).
///
/// A drag that started on the highlighted segment (`isThumbDragging`)
/// moves the highlight segment by segment — the thumb *springs* to
/// the highlighted rect, it does not follow the pointer — and commits
/// on release. A drag that started elsewhere only tracks the pressed
/// segment (aborting past the 50 dp threshold), committing that
/// segment on release. Drags that started on, or move onto, a
/// disabled segment are ignored.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for root/segment entities"
)]
pub(super) fn on_sliding_segment_drag(
    drag: On<PointerDrag>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    mut controls: Query<(
        &mut CupertinoSlidingSegmentedControlState,
        &Children,
        Option<&ComputedNode>,
        Option<&UiGlobalTransform>,
    )>,
    parents: Query<&ChildOf>,
    mut parts: Query<PartVisuals<'_>>,
    mut content: Query<SlidingSegmentContentVisuals<'_>>,
    clip_children: Query<&Children>,
    space: PointerSpace,
) {
    if drag.button != PointerButton::Primary {
        return;
    }
    let entity = sliding_root_for(drag.entity, controls.contains(drag.entity), &parents);
    let Ok((mut state, children, computed, transform)) = controls.get_mut(entity) else {
        return;
    };
    if state.disabled {
        return;
    }
    let rtl = text_direction_scoped(entity, theme.as_deref(), &scopes, &parents).is_rtl();
    let position = space.to_dp(drag.pointer.position);
    let x = pointer_local_x(position, computed, transform);
    // A drag delivered without a preceding press (headless triggers)
    // initializes the press state at the current point, like a press.
    if !state.dragging {
        begin_sliding_press(&mut state, x, rtl);
    }
    if state.started_on_disabled {
        return;
    }
    let index = state.index_at_x_rtl(x, rtl);
    let Some(&value) = state.values.get(index) else {
        return;
    };
    if state.is_segment_disabled(value) {
        return;
    }
    let previous_highlight = state.highlighted_index();
    state.drag_index = index;
    if state.is_thumb_dragging() {
        state.pressed_index = Some(index);
        // Spring (not pointer-follow) to the highlighted segment rect.
        // Flutter's `onHighlightChangedByGesture` returns early when
        // the highlighted segment did not change, so repeated drag
        // updates inside the same segment keep the running spring
        // velocity (CUP-61).
        if state.highlighted_index() != previous_highlight {
            state.retarget_thumb();
        }
    } else {
        let too_far = match (computed, transform) {
            (Some(computed), Some(transform)) => {
                let local =
                    pointer_local(position, computed, transform, computed.inverse_scale_factor);
                let size = computed.size() * computed.inverse_scale_factor;
                has_dragged_too_far(local, size)
            }
            _ => false,
        };
        state.pressed_index = if too_far { None } else { Some(index) };
    }
    paint_sliding_segments(
        children,
        &state,
        rtl,
        &mut parts,
        &mut content,
        &clip_children,
    );
}

/// Initializes the press/drag flags for a press (or a press-less drag)
/// at local `x` (`onDown`, `sliding_segmented_control.dart:722-735`).
fn begin_sliding_press(state: &mut CupertinoSlidingSegmentedControlState, x: f32, rtl: bool) {
    let index = state.index_at_x_rtl(x, rtl);
    state.dragging = true;
    state.pressed = true;
    // New press cycle: any stale momentary dedup token from a
    // click-less release is discarded (the token never outlives
    // its press cycle — see the state field docs).
    state.momentary_press_emitted = false;
    state.drag_index = index;
    let disabled_here = state
        .values
        .get(index)
        .is_some_and(|value| state.is_segment_disabled(*value));
    state.started_on_disabled = disabled_here;
    state.started_on_selected = Some(state.highlighted_index() == Some(index));
    state.pressed_index = if disabled_here { None } else { Some(index) };
    if state.is_thumb_dragging() {
        state
            .thumb_scale
            .set_target_from_rest(SLIDING_SEGMENTED_PRESSED_SCALE);
    }
}

/// Resolves the control root for a pointer event targeted at a segment.
fn sliding_root_for(entity: Entity, is_control_root: bool, parents: &Query<&ChildOf>) -> Entity {
    if is_control_root {
        entity
    } else if let Ok(parent) = parents.get(entity) {
        parent.parent()
    } else {
        entity
    }
}

/// Begins a press: records whether it started on the highlighted
/// segment (thumb drag) or a disabled one, and shrinks the thumb
/// only for a thumb drag (`onDown`).
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for root/segment entities"
)]
pub(super) fn on_sliding_segment_press(
    press: On<PointerPress>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    mut controls: Query<(
        &mut CupertinoSlidingSegmentedControlState,
        &Children,
        Option<&ComputedNode>,
        Option<&UiGlobalTransform>,
    )>,
    parents: Query<&ChildOf>,
    mut parts: Query<PartVisuals<'_>>,
    mut content: Query<SlidingSegmentContentVisuals<'_>>,
    clip_children: Query<&Children>,
    space: PointerSpace,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    let entity = sliding_root_for(press.entity, controls.contains(press.entity), &parents);
    let Ok((mut state, children, computed, transform)) = controls.get_mut(entity) else {
        return;
    };
    if state.disabled {
        return;
    }
    let x = pointer_local_x(space.to_dp(press.pointer.position), computed, transform);
    let rtl = text_direction_scoped(entity, theme.as_deref(), &scopes, &parents).is_rtl();
    begin_sliding_press(&mut state, x, rtl);
    paint_sliding_segments(
        children,
        &state,
        rtl,
        &mut parts,
        &mut content,
        &clip_children,
    );
}

/// Clears the press/drag flags (release/cancel/drag-end shared
/// tail). Also drops the momentary dedup token: a cancel is
/// followed by no click, and a finish that goes on to emit
/// momentary re-arms the token explicitly (release only).
const fn clear_sliding_press(state: &mut CupertinoSlidingSegmentedControlState) {
    state.pressed = false;
    state.dragging = false;
    state.started_on_selected = None;
    state.started_on_disabled = false;
    state.pressed_index = None;
    state.momentary_press_emitted = false;
    // Flutter's `_playThumbScaleAnimation(isExpanding: true)` starts a
    // fresh spring simulation at rest from the current scale (CUP-61).
    state.thumb_scale.set_target_from_rest(1.0);
}

/// Ends a sliding press/drag (`onEnd`): a thumb drag commits the
/// *highlighted* segment, a plain press commits the pressed segment;
/// momentary mode emits without selecting. Disabled-started drags
/// commit nothing.
///
/// Shared by the release and drag-end observers below (the
/// `finish_switch_press` precedent in `switch_drag.rs`): Bevy
/// targets `PointerRelease` at the entities hovered in the previous
/// frame, so a drag released outside the control never reaches the
/// release observer; `PointerDragEnd` instead targets the press
/// entity wherever the pointer ends, mirroring Flutter's drag
/// recognizer committing on release anywhere. The press-open guard
/// makes the second of the pair a no-op for the commit, so a
/// release landing back inside still commits exactly once.
///
/// `keep_momentary_token` distinguishes the two finishers: the
/// release finisher arms the dedup token so a click proposal
/// paired with this press (delivered after the release by a
/// synthetic dispatcher) cannot re-emit; a drag-end finish means
/// the release landed outside — no click follows — so the token
/// is cleared here instead of going stale and eating a later
/// keyboard/semantic activation (F-16, the WP-23-6 token
/// lifecycle).
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for root/segment entities"
)]
fn finish_sliding_press(
    root: Entity,
    keep_momentary_token: bool,
    rtl: bool,
    segments_q: &Query<&CupertinoControlPart>,
    controls: &mut Query<(
        &mut CupertinoSlidingSegmentedControlState,
        Option<&CupertinoSegmentLabels>,
        &Children,
    )>,
    parts: &mut Query<PartVisuals<'_>>,
    content: &mut Query<SlidingSegmentContentVisuals<'_>>,
    clip_children: &Query<&Children>,
    segment_a11y: Query<(&CupertinoControlPart, Option<&mut SemanticsProperties>)>,
    commands: &mut Commands,
) {
    let Ok((mut state, labels, children)) = controls.get_mut(root) else {
        return;
    };
    if !state.pressed && !state.dragging {
        // Already finished by the paired observer: only the token
        // lifecycle remains (a drag-end tail clears it).
        if !keep_momentary_token {
            state.momentary_press_emitted = false;
        }
        return;
    }
    if state.disabled {
        return;
    }
    let thumb_dragging = state.is_thumb_dragging();
    let started_disabled = state.started_on_disabled;
    let commit_index = if thumb_dragging {
        Some(state.drag_index)
    } else {
        state.pressed_index
    };
    clear_sliding_press(&mut state);
    if started_disabled {
        state.retarget_thumb();
        paint_sliding_segments(children, &state, rtl, parts, content, clip_children);
        return;
    }
    let Some(index) = commit_index else {
        state.retarget_thumb();
        paint_sliding_segments(children, &state, rtl, parts, content, clip_children);
        return;
    };
    let Some(&value) = state.values.get(index) else {
        return;
    };
    if state.is_segment_disabled(value) {
        state.retarget_thumb();
        paint_sliding_segments(children, &state, rtl, parts, content, clip_children);
        return;
    }
    if state.is_momentary {
        commands.trigger(CupertinoSegmentedChanged {
            entity: root,
            value,
        });
        // Arm the momentary dedup token (release finish only): a
        // click proposal paired with this press must not re-emit
        // (re-audit C-03). A drag-end finish clears it instead —
        // no click follows an outside release (F-16).
        state.momentary_press_emitted = keep_momentary_token;
        paint_sliding_segments(children, &state, rtl, parts, content, clip_children);
        return;
    }
    let selected_changed = state.select_index(index);
    paint_sliding_segments(children, &state, rtl, parts, content, clip_children);
    if selected_changed {
        apply_sliding_checked_projection(commands, children, segments_q, state.selected_value());
        sync_segment_accessibility_children(
            children,
            &state.values,
            state.selected_index,
            labels,
            segment_a11y,
            |part| match part {
                CupertinoControlPart::SlidingSegment(value) => Some(*value),
                _ => None,
            },
            |candidate| state.is_segment_disabled(candidate),
        );
        if let Some(event) = state.changed_event(root) {
            commands.trigger(event);
        }
    }
}

/// Ends a sliding press/drag released over the control (see
/// [`finish_sliding_press`] for the commit semantics).
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for root/segment entities"
)]
pub(super) fn on_sliding_segment_release(
    release: On<PointerRelease>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    segments_q: Query<&CupertinoControlPart>,
    mut controls: Query<(
        &mut CupertinoSlidingSegmentedControlState,
        Option<&CupertinoSegmentLabels>,
        &Children,
    )>,
    parents: Query<&ChildOf>,
    mut parts: Query<PartVisuals<'_>>,
    mut content: Query<SlidingSegmentContentVisuals<'_>>,
    clip_children: Query<&Children>,
    segment_a11y: Query<(&CupertinoControlPart, Option<&mut SemanticsProperties>)>,
    mut commands: Commands,
) {
    if release.button != PointerButton::Primary {
        return;
    }
    let entity = sliding_root_for(release.entity, controls.contains(release.entity), &parents);
    finish_sliding_press(
        entity,
        true,
        text_direction_scoped(entity, theme.as_deref(), &scopes, &parents).is_rtl(),
        &segments_q,
        &mut controls,
        &mut parts,
        &mut content,
        &clip_children,
        segment_a11y,
        &mut commands,
    );
}

/// Ends a sliding drag wherever the pointer was released (see
/// [`finish_sliding_press`]): the drag-end counterpart of the
/// release observer, covering releases outside the control and
/// binding the momentary dedup token's lifetime to the drag end.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for root/segment entities"
)]
pub(super) fn on_sliding_segment_drag_end(
    end: On<PointerDragEnd>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    segments_q: Query<&CupertinoControlPart>,
    mut controls: Query<(
        &mut CupertinoSlidingSegmentedControlState,
        Option<&CupertinoSegmentLabels>,
        &Children,
    )>,
    parents: Query<&ChildOf>,
    mut parts: Query<PartVisuals<'_>>,
    mut content: Query<SlidingSegmentContentVisuals<'_>>,
    clip_children: Query<&Children>,
    segment_a11y: Query<(&CupertinoControlPart, Option<&mut SemanticsProperties>)>,
    mut commands: Commands,
) {
    if end.button != PointerButton::Primary {
        return;
    }
    let entity = sliding_root_for(end.entity, controls.contains(end.entity), &parents);
    finish_sliding_press(
        entity,
        false,
        text_direction_scoped(entity, theme.as_deref(), &scopes, &parents).is_rtl(),
        &segments_q,
        &mut controls,
        &mut parts,
        &mut content,
        &clip_children,
        segment_a11y,
        &mut commands,
    );
}

/// Cancels a sliding press/drag without committing (`onCancel`).
pub(super) fn on_sliding_segment_cancel(
    cancel: On<PointerCancel>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    mut controls: Query<(&mut CupertinoSlidingSegmentedControlState, &Children)>,
    parents: Query<&ChildOf>,
    mut parts: Query<PartVisuals<'_>>,
    mut content: Query<SlidingSegmentContentVisuals<'_>>,
    clip_children: Query<&Children>,
) {
    let entity = sliding_root_for(cancel.entity, controls.contains(cancel.entity), &parents);
    let Ok((mut state, children)) = controls.get_mut(entity) else {
        return;
    };
    if !state.pressed && !state.dragging {
        // No click follows a cancel: never leave a stale token
        // behind to eat a later activation (F-16).
        state.momentary_press_emitted = false;
        return;
    }
    clear_sliding_press(&mut state);
    state.retarget_thumb();
    paint_sliding_segments(
        children,
        &state,
        text_direction_scoped(entity, theme.as_deref(), &scopes, &parents).is_rtl(),
        &mut parts,
        &mut content,
        &clip_children,
    );
}

/// Arrow/`Home`/`End` keys on a focused segment rove focus *and*
/// selection to the next enabled segment (wrapping for arrows),
/// through the Bevy `RadioGroup` proposal pair. Like Flutter's
/// `RadioGroup` shortcuts (`radio_group.dart:97-100`), horizontal
/// arrows step through reading order unconditionally: in RTL the
/// row is mirrored, so Right advances to the segment physically on
/// its left (#375).
///
/// Bevy's group key handler only fires when the group root itself
/// is focused; a click or programmatic/tab focus lands on the
/// segment (roving `TabIndex`), so this observer mirrors the
/// classic control's item-focused handler
/// (`on_classic_segment_focused_input`): it triggers the same
/// `ValueChange<bool>` / `ValueChange<Entity>` pair the group
/// handler triggers, and selection/paint/`Checked` are applied
/// solely by [`on_sliding_segment_group_value_change`], never here
/// (and never through a hand-triggered `Activate`, F-16).
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for segment/group/focus"
)]
pub(super) fn on_sliding_segment_focused_input(
    mut input: On<FocusedInput<KeyboardInput>>,
    segments_q: Query<&CupertinoControlPart>,
    parents: Query<&ChildOf>,
    controls: Query<(&CupertinoSlidingSegmentedControlState, &Children)>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let focused = input.focused_entity;
    let Ok(part) = segments_q.get(focused) else {
        return;
    };
    let CupertinoControlPart::SlidingSegment(value) = *part else {
        return;
    };
    let Ok(parent) = parents.get(focused) else {
        return;
    };
    let root = parent.parent();
    let Ok((state, children)) = controls.get(root) else {
        return;
    };
    let event = &input.event().input;
    if event.state != ButtonState::Pressed || event.repeat {
        return;
    }
    let Some(current) = index_of_segment_value(&state.values, value) else {
        return;
    };
    let enabled: Vec<bool> = state
        .values
        .iter()
        .map(|candidate| !state.is_segment_disabled(*candidate))
        .collect();
    let next = match event.key_code {
        KeyCode::ArrowRight | KeyCode::ArrowDown => roving_next_index(&enabled, current, true),
        KeyCode::ArrowLeft | KeyCode::ArrowUp => roving_next_index(&enabled, current, false),
        KeyCode::Home => enabled.iter().position(|segment_enabled| *segment_enabled),
        KeyCode::End => enabled.iter().rposition(|segment_enabled| *segment_enabled),
        _ => return,
    };
    let Some(next) = next else {
        return;
    };
    if next == current {
        return;
    }
    let Some(target) = children.iter().copied().find(|child| {
        segments_q
            .get(*child)
            .is_ok_and(|part| *part == CupertinoControlPart::SlidingSegment(state.values[next]))
    }) else {
        return;
    };
    input.propagate(false);
    if let Some(focus) = focus.as_deref_mut() {
        focus.set(target, FocusCause::Navigated);
    }
    commands.trigger(ValueChange::<bool> {
        source: target,
        value: true,
        is_final: true,
    });
    commands.trigger(ValueChange::<Entity> {
        source: root,
        value: target,
        is_final: true,
    });
}

/// Effective theme text scale of an optional theme (the WP-3
/// gate input [`TextScaleInputs::dirty`] decides media-vs-theme
/// from).
fn effective_theme_factor(theme: Option<&CupertinoThemeData>) -> Option<f32> {
    theme.map(CupertinoThemeData::effective_text_scale)
}

/// Advances sliding segmented-control thumb springs and syncs each
/// segment's focus surface (tab stop iff enabled), accessibility
/// selected state, Bevy `Checked` projection, theme content
/// colour, and runtime RTL row direction — the latter also cover
/// programmatic `select_index`/`select_value` writes, which no
/// observer sees.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive per-frame sync of spring, focus, a11y, checked, token, and RTL state (classic step precedent)"
)]
pub(in crate::components::selection) fn step_cupertino_sliding_segment_system(
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    motion: Option<Res<UiMotionConfig>>,
    // No root `UiOpacity` read either (same content-query conflict);
    // the disabled-surface sync passes `dim = false` below.
    mut controls: Query<(
        Entity,
        &mut CupertinoSlidingSegmentedControlState,
        Option<&CupertinoSegmentLabels>,
        &Children,
        Has<InteractionDisabled>,
        Option<&ComputedNode>,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    mut content: Query<SlidingSegmentContentVisuals<'_>>,
    clip_children: Query<&Children>,
    mut occluders: Query<&mut bevy_ui_foundation::ClipCornerOccluder>,
    // No `UiOpacity` read here: the content query above writes it
    // (pressed fade) in the same system, and the focus-surface sync
    // passes `dim = false`, which makes the opacity read a no-op.
    mut segments: Query<(
        Entity,
        &CupertinoControlPart,
        Option<&TabIndex>,
        Has<Checked>,
        Option<&mut SemanticsProperties>,
        Has<InteractionDisabled>,
    )>,
    mut spacings: Query<&mut LetterSpacing>,
    mut line_heights: Query<&mut LineHeight>,
    registry: Option<Res<CupertinoFontRegistry>>,
    mut scale_inputs: TextScaleInputs<'_, '_>,
    mut commands: Commands,
) {
    let step = step_context(time.as_deref(), theme.as_deref(), motion.as_deref());
    let theme_changed = theme.as_ref().is_some_and(DetectChanges::is_changed);
    // WP-16 live text scaling, WP-3 subtree gate: re-derive from
    // the bound base size whenever a scale input changed (idle
    // frames write nothing); the factor resolves per segment.
    let scale_dirty = scale_inputs.dirty(theme_changed, effective_theme_factor(theme.as_deref()));
    for (root, mut state, labels, children, has_interaction_disabled, root_computed) in
        &mut controls
    {
        // Momentary dedup token lifetime (F-16): `PointerDragEnd` and
        // cancel clear it at the press end; this idle pass bounds
        // the still-tap case (no movement, hence no drag end and no
        // paired click after the release) so a stale token can
        // never eat a later keyboard proposal. A click proposal
        // paired with the release is dispatched in the same picking
        // batch, before this system's next pass.
        if !state.pressed && !state.dragging {
            state.momentary_press_emitted = false;
        }
        // WP-26-5/CUP-F02: enabled content colour and direction
        // resolve through the nearest scope governing this control
        // (WP-10/C22 colour refresh, scoped).
        let (rtl, theme_content_color, theme_scaffold) =
            theme.as_deref().map_or((false, None, None), |root_theme| {
                let scoped_theme = scale_inputs.theme_for(root, root_theme);
                (
                    scale_inputs.direction_for(root, root_theme).is_rtl(),
                    Some(style_binding_color(&effective_text_style(
                        &scoped_theme.text_theme.text,
                        &scoped_theme,
                    ))),
                    Some(scoped_theme.scaffold_background_color),
                )
            });
        // Disabled labels paint explicitly; root tracks only the gate.
        let surface_changed = sync_disabled_surface(
            &mut commands,
            root,
            state.disabled,
            has_interaction_disabled,
            None,
            false,
        );
        if surface_changed {
            paint_sliding_segments(
                children,
                &state,
                rtl,
                &mut parts,
                &mut content,
                &clip_children,
            );
        }
        // Occluder radii are physical pixels: rescale once the
        // layout's inverse scale factor is known (read-only at rest).
        if let Some(computed) = root_computed {
            super::super::segmented_shared::scale_corner_occluders(
                &mut occluders,
                children,
                super::SLIDING_SEGMENTED_RADIUS_DP,
                computed.inverse_scale_factor,
            );
        }
        if let Some(color) = theme_content_color
            && state.content_color != color
        {
            state.content_color = color;
            paint_sliding_segments(
                children,
                &state,
                rtl,
                &mut parts,
                &mut content,
                &clip_children,
            );
        }
        // Scaffold refresh: the solved track/separator/disabled
        // paints derive from the scaffold colour, so a change
        // re-solves the root track binding and repaints.
        if let Some(scaffold) = theme_scaffold
            && state.scaffold_color != scaffold
        {
            state.scaffold_color = scaffold;
            if let Some(background) = state.background_color
                && let Some(theme) = theme.as_deref()
            {
                let solved = if background
                    == crate::foundations::colors::CupertinoColors::TERTIARY_SYSTEM_FILL
                {
                    super::super::segmented_shared::exact_against_backdrop_dynamic(
                        &scaffold,
                        &background,
                        1.0,
                    )
                } else {
                    super::super::segmented_shared::solved_against_backdrop_dynamic(
                        &scaffold,
                        &background,
                        1.0,
                    )
                };
                commands.entity(root).insert((
                    BackgroundColor(theme.resolved_color(&solved)),
                    CupertinoBgColor(solved),
                ));
            }
            // Corner occluders paint the scaffold outside the track
            // arc; recolour them with the scaffold.
            let backdrop = theme
                .as_deref()
                .map(|theme| theme.resolved_color(&state.scaffold_color).to_linear());
            if let Some(backdrop) = backdrop {
                for child in children.iter().copied() {
                    if let Ok(mut occluder) = occluders.get_mut(child) {
                        occluder.color = backdrop;
                    }
                }
            }
            paint_sliding_segments(
                children,
                &state,
                rtl,
                &mut parts,
                &mut content,
                &clip_children,
            );
        }
        if let Some((dt, _global_reduced_motion)) = step {
            // WP-26-5/CUP-F02: scoped reduced motion for this control.
            let reduced_motion =
                scale_inputs.reduced_motion_for(root, theme.as_deref(), motion.as_deref());
            if state.advance(dt, reduced_motion) {
                paint_sliding_segments(
                    children,
                    &state,
                    rtl,
                    &mut parts,
                    &mut content,
                    &clip_children,
                );
            }
        }
        // Runtime RTL flip (WP-10/C24): re-derive the row direction
        // from the live theme direction on theme change (queued world
        // write, like the classic step — the root `Node` is outside
        // the parts query). WP-24-7/CUP-F02: a scope edit dues the
        // flip too, and the direction resolves through the nearest
        // scope governing this root.
        if (theme_changed || scale_dirty)
            && let Some(root_theme) = theme.as_deref()
        {
            let desired = rtl_row_direction(scale_inputs.direction_for(root, root_theme));
            commands.queue(move |world: &mut World| {
                if let Some(mut node) = world.get_mut::<Node>(root) {
                    node.flex_direction = desired;
                }
            });
        }
        let enabled_flags: Vec<bool> = state
            .values
            .iter()
            .map(|candidate| !state.is_segment_disabled(*candidate))
            .collect();
        let tab_stop = segment_tab_stop_index(enabled_flags.as_slice(), state.selected_index);
        let mut checked_mismatches: Vec<(Entity, bool)> = Vec::new();
        for child in children.iter().copied() {
            let Ok((
                entity,
                part,
                tab_index,
                has_checked,
                mut accessibility,
                segment_has_interaction_disabled,
            )) = segments.get_mut(child)
            else {
                continue;
            };
            let CupertinoControlPart::SlidingSegment(value) = *part else {
                continue;
            };
            let segment_disabled = state.is_segment_disabled(value);
            let index = index_of_segment_value(&state.values, value);
            sync_segment_focus_surface(
                &mut commands,
                entity,
                tab_index,
                segment_disabled,
                segment_has_interaction_disabled,
                None,
                false,
                index.is_some_and(|index| Some(index) == tab_stop),
            );
            // `Checked` projection for programmatic selection writes
            // (observer paths sync it in the apply/finish routines).
            // Momentary mode never carries `Checked`.
            let want_checked = !state.is_momentary
                && index.is_some_and(|index| Some(index) == state.selected_index);
            if want_checked != has_checked {
                checked_mismatches.push((entity, want_checked));
            }
            // Font projection also runs on the frame a segment's
            // `TextFont` was added (so a registry font replaces the
            // spawn-time default source on the first pass, the
            // classic segmented precedent); the `is_added` check
            // reads without marking a change, so idle frames write
            // nothing.
            let font_added = content
                .get_mut(entity)
                .is_ok_and(|(_, font)| font.is_some_and(|font| font.is_added()));
            if (scale_dirty || font_added)
                && let Some(theme) = theme.as_deref()
            {
                let size = scaled_size_for_factor(
                    SLIDING_SEGMENTED_FONT_DP,
                    scale_inputs.factor(entity, theme),
                );
                // CUP-19: grow the line box with the scaled label so the
                // auto-height root (min-height floor) grows instead of
                // clipping (classic `segmented.rs` pattern).
                if let Ok(mut line_height) = line_heights.get_mut(entity) {
                    let target = LineHeight::Px(
                        2.0f32
                            .mul_add(-SLIDING_SEGMENTED_VERTICAL_PADDING_DP, state.height)
                            .max(size),
                    );
                    if *line_height != target {
                        *line_height = target;
                    }
                }
                if let Ok((_, font)) = content.get_mut(entity)
                    && let Some(mut font) = font
                {
                    crate::components::shared::write_font_size_if_changed(&mut font, size);
                    // WP-26-5 (CUP-F01/F05): slant/features/variations/
                    // font and the media overrides project from the
                    // scoped `text` style; the weight stays the paint's
                    // highlight weight unless `boldText` overrides it.
                    let scoped_theme = scale_inputs.theme_for(entity, theme);
                    let style = effective_text_style(&scoped_theme.text_theme.text, &scoped_theme);
                    let state_weight = font.weight;
                    project_text_font(
                        font.reborrow(),
                        &style,
                        scale_inputs.bold_text(),
                        registry.as_deref(),
                        Some(state_weight),
                    );
                    if let Ok(mut spacing) = spacings.get_mut(entity) {
                        let tracking = LetterSpacing::Px(effective_letter_spacing(
                            &style,
                            scale_inputs.letter_spacing_override(),
                        ));
                        if *spacing != tracking {
                            *spacing = tracking;
                        }
                    }
                }
            }
            if let Some(accessibility) = accessibility.as_mut() {
                let label = index
                    .and_then(|index| labels.and_then(|labels| labels.0.get(index)))
                    .map(String::as_str);
                sync_segment_accessibility(
                    accessibility,
                    label,
                    index.is_some_and(|index| Some(index) == state.selected_index),
                    segment_disabled,
                );
            }
        }
        apply_radio_checked_projection(&mut commands, checked_mismatches);
    }
}

#[cfg(test)]
mod tests {
    use super::has_dragged_too_far;
    use bevy::math::Vec2;

    #[test]
    fn dragged_too_far_uses_the_50dp_l2_threshold() {
        // Flutter `_hasDraggedTooFar` (`sliding_segmented_control.dart:676-688`):
        // squared excess distance beyond the rect vs 50^2.
        let size = Vec2::new(176.0, 32.0);
        // Inside / on the edge: no excess.
        assert!(!has_dragged_too_far(Vec2::new(88.0, 16.0), size));
        assert!(!has_dragged_too_far(Vec2::new(176.0, 32.0), size));
        // 49 dp beyond the right edge: 49^2 < 50^2, still inside.
        assert!(!has_dragged_too_far(Vec2::new(225.0, 16.0), size));
        // 51 dp beyond: aborted.
        assert!(has_dragged_too_far(Vec2::new(227.0, 16.0), size));
        // Diagonal excess combines in L2: 40^2 + 40^2 > 50^2.
        assert!(has_dragged_too_far(Vec2::new(216.0, 72.0), size));
    }
}
