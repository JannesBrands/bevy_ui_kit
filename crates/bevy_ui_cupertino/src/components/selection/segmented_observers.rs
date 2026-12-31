//! Classic segmented-control observers, split from `segmented.rs`
//! for the LOC limit (WP-10): press feedback, semantic activation, the
//! Bevy `RadioGroup` proposal path, and the item-focused arrow mirror.
//!
//! Since the WP-10 consolidation the classic control rides Bevy's
//! `RadioGroup` exactly like `radio/`: the root carries
//! `bevy_ui_widgets::RadioGroup`, every segment carries `RadioButton`
//! (not `Button`).
//!
//! Bevy's `RadioGroupPlugin` proposals (`ValueChange<Entity>` from pointer
//! clicks, focused `Space`/`Enter`, and group-focused arrows/`Home`/`End`)
//! are applied by the single [`apply_cupertino_segment_selection`] routine.
//!
//! The segment `Activate` observer remains the semantic-activation path
//! (assistive technologies, host code, tests) and funnels into the same
//! routine; `RadioButton` emits no automatic `Activate`, so the two paths
//! can never double-fire.

use super::segmented::CupertinoSegmentedControlState;
use super::segmented_paint::{ClassicSegmentLabel, paint_classic_segments};
use super::segmented_shared::{
    CupertinoSegmentLabels, index_of_segment_value, roving_next_index,
    sync_segment_accessibility_children,
};
use super::shared::{CupertinoControlPart, PartVisuals, apply_radio_checked_projection};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, ResMut};
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::picking::events::{PointerCancel, PointerDrag, PointerPress, PointerRelease};
use bevy::picking::pointer::PointerButton;
use bevy::ui_widgets::{Activate, ValueChange};
use bevy_ui_foundation::{SemanticsProperties, TapSlopTracker};

/// Applies a classic-segment selection to the state, fades, paint,
/// accessibility, and Bevy `Checked` projection, emitting
/// `CupertinoSegmentedChanged` exactly once when the selection moves.
///
/// This is the segmented analogue of the radio group's
/// `apply_cupertino_radio_selection` (`radio/paint.rs`): the
/// widget-specific state/paint/event work stays here, while the
/// exclusive `Checked` write-back is the shared
/// [`apply_radio_checked_projection`] core in `selection/shared.rs`.
///
/// Disabled segments (whole-control or per-segment) reject the
/// application, matching the state gate both observers relied on
/// before the consolidation.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for segment/group/paint/a11y"
)]
pub(super) fn apply_cupertino_segment_selection(
    root: Entity,
    winner: Entity,
    segments_q: &Query<&CupertinoControlPart>,
    controls: &mut Query<(
        &mut CupertinoSegmentedControlState,
        Option<&CupertinoSegmentLabels>,
        &Children,
    )>,
    parts: &mut Query<PartVisuals<'_>>,
    label_marker: &Query<(), With<ClassicSegmentLabel>>,
    segment_children: &Query<&Children>,
    segment_a11y: Query<(&CupertinoControlPart, Option<&mut SemanticsProperties>)>,
    commands: &mut Commands,
) -> bool {
    let Ok(part) = segments_q.get(winner) else {
        return false;
    };
    let CupertinoControlPart::Segment(value) = *part else {
        return false;
    };
    let Ok((mut state, labels, children)) = controls.get_mut(root) else {
        return false;
    };
    if state.is_segment_disabled(value) || !state.select_value(value) {
        return false;
    }
    paint_classic_segments(
        children,
        &state,
        parts,
        label_marker,
        segment_children,
        commands,
    );
    // Exclusive `Checked` projection (Bevy `RadioButton` state): the
    // selected segment carries it, every sibling loses it.
    let selected_value = state.selected_value();
    let checked_members: Vec<(Entity, bool)> = children
        .iter()
        .copied()
        .filter_map(|child| match segments_q.get(child) {
            Ok(CupertinoControlPart::Segment(candidate)) => {
                Some((child, selected_value == Some(*candidate)))
            }
            _ => None,
        })
        .collect();
    apply_radio_checked_projection(commands, checked_members);
    sync_segment_accessibility_children(
        children,
        &state.values,
        state.selected_index,
        labels,
        segment_a11y,
        |part| match part {
            CupertinoControlPart::Segment(value) => Some(*value),
            _ => None,
        },
        |value| state.is_segment_disabled(value),
    );
    if let Some(event) = state.changed_event(root) {
        commands.trigger(event);
    }
    true
}

/// Applies Bevy-originated `ValueChange<Entity>` proposals to the
/// classic group.
///
/// Bevy's radio observers never mutate `Checked` themselves; they
/// propose the clicked/keyboard-selected member here (pointer click on
/// a `RadioButton`, focused `Space`/`Enter` on a segment, and
/// arrows/`Home`/`End` while the `RadioGroup` root itself is focused).
///
/// Disabled members reject proposals (Bevy's own observers gate on
/// `InteractionDisabled`, but a directly delivered event bypasses that
/// gate).
///
/// This observer supersedes Bevy's `radio_self_update` helper —
/// registering both would race two `Checked` writes, so hosts must not
/// add it for Cupertino segmented controls.
pub(super) fn on_cupertino_segment_group_value_change(
    change: On<ValueChange<Entity>>,
    segments_q: Query<&CupertinoControlPart>,
    mut controls: Query<(
        &mut CupertinoSegmentedControlState,
        Option<&CupertinoSegmentLabels>,
        &Children,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    label_marker: Query<(), With<ClassicSegmentLabel>>,
    segment_children: Query<&Children>,
    segment_a11y: Query<(&CupertinoControlPart, Option<&mut SemanticsProperties>)>,
    mut commands: Commands,
) {
    let _ = apply_cupertino_segment_selection(
        change.source,
        change.value,
        &segments_q,
        &mut controls,
        &mut parts,
        &label_marker,
        &segment_children,
        segment_a11y,
        &mut commands,
    );
}

/// Selects a classic segment on semantic activation.
///
/// The segment carries `RadioButton`, not `Button`, so Bevy emits no
/// automatic `Activate` for clicks or focused keys (those flow through
/// `ValueChange<Entity>` instead).
///
/// This observer therefore serves host-triggered semantic activation
/// (assistive technologies, tests) and applies the selection exactly like
/// the native path via [`apply_cupertino_segment_selection`].
pub(super) fn on_classic_segment_activate(
    activate: On<Activate>,
    segments_q: Query<&CupertinoControlPart>,
    parents: Query<&ChildOf>,
    mut controls: Query<(
        &mut CupertinoSegmentedControlState,
        Option<&CupertinoSegmentLabels>,
        &Children,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    label_marker: Query<(), With<ClassicSegmentLabel>>,
    segment_children: Query<&Children>,
    segment_a11y: Query<(&CupertinoControlPart, Option<&mut SemanticsProperties>)>,
    mut commands: Commands,
) {
    let entity = activate.entity;
    let Ok(parent) = parents.get(entity) else {
        return;
    };
    let _ = apply_cupertino_segment_selection(
        parent.parent(),
        entity,
        &segments_q,
        &mut controls,
        &mut parts,
        &label_marker,
        &segment_children,
        segment_a11y,
        &mut commands,
    );
}

/// Highlights a pressed classic segment (`pressedColor`): only an
/// enabled, *unselected* segment presses (`_onTapDown`,
/// `segmented_control.dart:403-410`).
pub(super) fn on_classic_segment_press(
    press: On<PointerPress>,
    segments: Query<&CupertinoControlPart>,
    parents: Query<&ChildOf>,
    mut controls: Query<(&mut CupertinoSegmentedControlState, &Children)>,
    mut parts: Query<PartVisuals<'_>>,
    label_marker: Query<(), With<ClassicSegmentLabel>>,
    segment_children: Query<&Children>,
    mut commands: Commands,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    let entity = press.entity;
    let Ok(part) = segments.get(entity) else {
        return;
    };
    let CupertinoControlPart::Segment(value) = *part else {
        return;
    };
    let Ok(parent) = parents.get(entity) else {
        return;
    };
    let Ok((mut state, children)) = controls.get_mut(parent.parent()) else {
        return;
    };
    if state.is_segment_disabled(value) {
        return;
    }
    let Some(index) = index_of_segment_value(&state.values, value) else {
        return;
    };
    if state.selected_index == Some(index) {
        return;
    }
    state.pressed_index = Some(index);
    paint_classic_segments(
        children,
        &state,
        &mut parts,
        &label_marker,
        &segment_children,
        &mut commands,
    );
}

/// Restores a classic segment after a press (clears the pressed paint).
pub(super) fn on_classic_segment_release(
    release: On<PointerRelease>,
    segments: Query<&CupertinoControlPart>,
    mut controls: Query<(&mut CupertinoSegmentedControlState, &Children)>,
    parents: Query<&ChildOf>,
    mut parts: Query<PartVisuals<'_>>,
    label_marker: Query<(), With<ClassicSegmentLabel>>,
    segment_children: Query<&Children>,
    mut commands: Commands,
) {
    if release.button != PointerButton::Primary {
        return;
    }
    clear_classic_pressed(
        release.entity,
        &segments,
        &parents,
        &mut controls,
        &mut parts,
        &label_marker,
        &segment_children,
        &mut commands,
    );
}

/// Restores a classic segment after a cancelled press (`_onTapCancel`).
pub(super) fn on_classic_segment_cancel(
    cancel: On<PointerCancel>,
    segments: Query<&CupertinoControlPart>,
    parents: Query<&ChildOf>,
    mut controls: Query<(&mut CupertinoSegmentedControlState, &Children)>,
    mut parts: Query<PartVisuals<'_>>,
    label_marker: Query<(), With<ClassicSegmentLabel>>,
    segment_children: Query<&Children>,
    mut commands: Commands,
) {
    clear_classic_pressed(
        cancel.entity,
        &segments,
        &parents,
        &mut controls,
        &mut parts,
        &label_marker,
        &segment_children,
        &mut commands,
    );
}

/// Restores a classic segment when its press travelled past the tap
/// slop (#386), like Flutter's `_onTapCancel`.
pub(super) fn on_classic_segment_drag(
    drag: On<PointerDrag>,
    trackers: Query<&TapSlopTracker>,
    segments: Query<&CupertinoControlPart>,
    parents: Query<&ChildOf>,
    mut controls: Query<(&mut CupertinoSegmentedControlState, &Children)>,
    mut parts: Query<PartVisuals<'_>>,
    label_marker: Query<(), With<ClassicSegmentLabel>>,
    segment_children: Query<&Children>,
    mut commands: Commands,
) {
    if drag.button != PointerButton::Primary {
        return;
    }
    if !trackers.get(drag.entity).is_ok_and(|t| t.exceeded) {
        return;
    }
    clear_classic_pressed(
        drag.entity,
        &segments,
        &parents,
        &mut controls,
        &mut parts,
        &label_marker,
        &segment_children,
        &mut commands,
    );
}

/// Clears the pressed segment and repaints (release/cancel shared).
fn clear_classic_pressed(
    entity: Entity,
    segments: &Query<&CupertinoControlPart>,
    parents: &Query<&ChildOf>,
    controls: &mut Query<(&mut CupertinoSegmentedControlState, &Children)>,
    parts: &mut Query<PartVisuals<'_>>,
    label_marker: &Query<(), With<ClassicSegmentLabel>>,
    segment_children: &Query<&Children>,
    commands: &mut Commands,
) {
    let Ok(parent) = parents.get(entity) else {
        return;
    };
    let Ok((mut state, children)) = controls.get_mut(parent.parent()) else {
        return;
    };
    if segments.contains(entity) && state.pressed_index.take().is_some() {
        paint_classic_segments(
            children,
            &state,
            parts,
            label_marker,
            segment_children,
            commands,
        );
    }
}

/// Arrow/`Home`/`End` keys on a focused segment rove focus *and*
/// selection to the next enabled segment (wrapping for arrows),
/// through the Bevy `RadioGroup` proposal pair. Like Flutter's
/// `RadioGroup` shortcuts (`radio_group.dart:97-100`: Right/Down
/// select next, Left/Up previous, unconditionally), horizontal
/// arrows step through reading order in both directions: in RTL
/// the row is mirrored, so Right advances to the segment physically
/// on its left (#375).
///
/// Bevy's group key handler only fires when the group root itself is
/// focused; a click or programmatic/tab focus lands on the segment
/// (roving `TabIndex`), so this observer mirrors the radio module's
/// item-focused handler (`radio/observers.rs`).
///
/// It triggers the same `ValueChange<bool>` / `ValueChange<Entity>` pair
/// the group handler triggers, and selection/paint/`Checked` are applied
/// solely by [`on_cupertino_segment_group_value_change`], never here.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for segment/group/focus"
)]
pub(super) fn on_classic_segment_focused_input(
    mut input: On<FocusedInput<KeyboardInput>>,
    segments_q: Query<&CupertinoControlPart>,
    parents: Query<&ChildOf>,
    controls: Query<(&CupertinoSegmentedControlState, &Children)>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let focused = input.focused_entity;
    let Ok(part) = segments_q.get(focused) else {
        return;
    };
    let CupertinoControlPart::Segment(value) = *part else {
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
            .is_ok_and(|part| *part == CupertinoControlPart::Segment(state.values[next]))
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
