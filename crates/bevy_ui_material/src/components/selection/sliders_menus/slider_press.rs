//! Slider thumb-registered pointer-press observers: they record
//! which thumb a press landed on (pointer traversal rewrites the
//! event entity to the root, so only an observer on the thumb
//! entity itself can tell), activate upper-thumb ownership, and
//! move keyboard focus to the selected thumb. Split from
//! `slider_systems.rs` for the line limit.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::slider_state::{
    Md3SliderGestureActive, Md3SliderOverlayState, Md3SliderState, Md3SliderThumbPress,
    Md3SliderUpperThumb, Md3SliderUpperThumbActive,
};
use super::slider_systems::{begin_slider_gesture, focus_selected_thumb};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Has, With};
use bevy::ecs::system::{Commands, Query};
use bevy::input_focus::AcquireFocus;
use bevy::picking::events::PointerDragStart;
use bevy::ui::InteractionDisabled;

/// Re-points a press-driven focus request at the selected thumb.
///
/// `PointerFocusPlugin` resolves `AcquireFocus` to the nearest
/// `TabIndex` ancestor — the slider root for a track press — but
/// Flutter requests focus on the *selected* thumb in
/// `_startInteraction` (`range_slider.dart:1601-1607`). This
/// entity observer on the root runs after the global resolvers at
/// the root step and overrides their choice with the selection
/// recorded for this press (its own queued focus move from the
/// snap payload covers the case where the request resolves before
/// the snap executes).
pub(super) fn on_md3_slider_acquire_focus(
    mut request: On<AcquireFocus>,
    parents: Query<&ChildOf>,
    sliders: Query<(&Md3SliderState, &Children, Option<&Md3SliderOverlayState>)>,
    uppers: Query<(), With<Md3SliderUpperThumb>>,
    mut commands: Commands,
) {
    // The press target may be a thumb/handle descendant; walk up to
    // the owning slider (this observer only runs when the request
    // bubbles through the root).
    let mut slider = request.focused_entity;
    while !sliders.contains(slider) {
        let Ok(parent) = parents.get(slider) else {
            return;
        };
        slider = parent.parent();
    }
    let Ok((state, children, overlay)) = sliders.get(slider) else {
        return;
    };
    if !state.kind.is_range() {
        return;
    }
    let Some(selected_upper) = overlay.and_then(|reaction| reaction.last_upper) else {
        return;
    };
    if selected_upper {
        if let Some(upper) = children
            .iter()
            .copied()
            .find(|child| uppers.contains(*child))
        {
            focus_selected_thumb(&mut commands, upper);
            request.propagate(false);
        }
    } else {
        focus_selected_thumb(&mut commands, slider);
        request.propagate(false);
    }
}

/// Marks the upper thumb as the owner of the current pointer interaction.
///
/// Registered on the upper handle for both the press and the drag start:
/// picking delivers the gesture to the hovered upper thumb before (and
/// independently of) the root instance the native slider acts on, so the
/// marker is in place before the first native payload of the interaction
/// reaches [`on_md3_slider_value_changed`], which then suppresses it (see
/// [`Md3SliderUpperThumbActive`]). The drag observer re-asserts the marker
/// as a belt-and-braces measure for drags that begin without a press the
/// upper handle saw.
fn activate_upper_thumb(
    target: Entity,
    parents: &Query<&ChildOf>,
    sliders: &Query<&Md3SliderState>,
    uppers: &Query<(), With<Md3SliderUpperThumb>>,
    overlays: &mut Query<&mut Md3SliderOverlayState>,
    mut commands: Commands,
) {
    let mut current = target;
    let mut on_upper = uppers.contains(current);
    let mut upper_entity = on_upper.then_some(current);
    let slider = loop {
        if sliders.contains(current) {
            break current;
        }
        let Ok(parent) = parents.get(current) else {
            return;
        };
        current = parent.parent();
        if upper_entity.is_none() && uppers.contains(current) {
            upper_entity = Some(current);
        }
        on_upper = on_upper || uppers.contains(current);
    };
    if on_upper {
        // WP-10/T30: also record the thumb origin for the
        // interaction-mode gate (the root observers cannot see it
        // after pointer traversal rewrites the event entity).
        commands
            .entity(slider)
            .insert((Md3SliderUpperThumbActive, Md3SliderThumbPress));
        // Flutter's `_lastThumbSelection` for the paint paths.
        if let Ok(mut reaction) = overlays.get_mut(slider) {
            reaction.last_upper = Some(true);
        }
        if let Some(upper) = upper_entity {
            focus_selected_thumb(&mut commands, upper);
        }
    }
}

/// Marks the primary thumb press for the interaction-mode gate
/// (WP-10/T30) and, in `slideThumb` mode, begins the gesture.
///
/// Registered on the primary thumb itself: pointer traversal
/// rewrites the event entity to each ancestor, so only an observer
/// on the thumb entity can tell the press landed there (the same
/// reason the upper-thumb activation above is thumb-registered).
/// In every other mode the root press observer begins the gesture.
pub(super) fn on_md3_slider_primary_thumb_press(
    press: On<bevy::picking::events::PointerPress>,
    parents: Query<&ChildOf>,
    sliders: Query<(&Md3SliderState, Has<InteractionDisabled>)>,
    gestures: Query<(), With<Md3SliderGestureActive>>,
    mut overlays: Query<&mut Md3SliderOverlayState>,
    mut commands: Commands,
) {
    let mut current = press.entity;
    let slider = loop {
        if sliders.contains(current) {
            break current;
        }
        let Ok(parent) = parents.get(current) else {
            return;
        };
        current = parent.parent();
    };
    let Ok((state, disabled)) = sliders.get(slider) else {
        return;
    };
    if disabled || state.disabled {
        return;
    }
    commands.entity(slider).insert(Md3SliderThumbPress);
    if let Ok(mut reaction) = overlays.get_mut(slider) {
        reaction.last_upper = Some(false);
    }
    focus_selected_thumb(&mut commands, slider);
    if state.allowed_interaction.requires_thumb() {
        begin_slider_gesture(&mut commands, slider, state, gestures.contains(slider));
    }
}

/// Marks the upper thumb as interaction owner on pointer press.
///
/// In `slideThumb` mode the thumb-registered observer also begins
/// the gesture: pointer traversal rewrites the event entity to the
/// root, whose press observer deliberately never begins a
/// thumb-only gesture (WP-10/T30).
pub(super) fn on_md3_slider_upper_thumb_press(
    press: On<bevy::picking::events::PointerPress>,
    parents: Query<&ChildOf>,
    sliders: Query<&Md3SliderState>,
    uppers: Query<(), With<Md3SliderUpperThumb>>,
    gestures: Query<(), With<Md3SliderGestureActive>>,
    mut overlays: Query<&mut Md3SliderOverlayState>,
    mut commands: Commands,
) {
    // Resolve the slider first so the gesture can begin here when
    // the mode requires a thumb start.
    let mut current = press.entity;
    let slider = loop {
        if sliders.contains(current) {
            break current;
        }
        let Ok(parent) = parents.get(current) else {
            activate_upper_thumb(
                press.entity,
                &parents,
                &sliders,
                &uppers,
                &mut overlays,
                commands,
            );
            return;
        };
        current = parent.parent();
    };
    let requires_thumb = sliders
        .get(slider)
        .is_ok_and(|state| state.allowed_interaction.requires_thumb() && !state.disabled);
    activate_upper_thumb(
        press.entity,
        &parents,
        &sliders,
        &uppers,
        &mut overlays,
        commands.reborrow(),
    );
    if requires_thumb && let Ok(state) = sliders.get(slider) {
        begin_slider_gesture(&mut commands, slider, state, gestures.contains(slider));
    }
}

/// Marks the upper thumb as interaction owner when its drag starts.
pub(super) fn on_md3_slider_upper_thumb_drag_start(
    drag: On<PointerDragStart>,
    parents: Query<&ChildOf>,
    sliders: Query<&Md3SliderState>,
    uppers: Query<(), With<Md3SliderUpperThumb>>,
    mut overlays: Query<&mut Md3SliderOverlayState>,
    commands: Commands,
) {
    activate_upper_thumb(
        drag.entity,
        &parents,
        &sliders,
        &uppers,
        &mut overlays,
        commands,
    );
}
