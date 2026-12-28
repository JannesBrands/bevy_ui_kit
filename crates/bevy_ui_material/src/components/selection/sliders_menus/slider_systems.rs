//! Slider interaction observers and frame synchronization.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::slider_bubbles::refresh_slider_value_bubble;
use super::slider_indicator::{measured_track_inset, track_inset};
use super::slider_paint::{paint_slider_secondary_track, paint_slider_span, paint_slider_thumb};
use super::slider_state::{
    Md3RangeThumb, Md3ShowValueIndicator, Md3SliderActiveTrack, Md3SliderAllowedInteraction,
    Md3SliderChangeEnd, Md3SliderChangeStart, Md3SliderDragAnchor, Md3SliderGestureActive,
    Md3SliderInactiveTrack, Md3SliderOrientation, Md3SliderOverlay, Md3SliderOverlayState,
    Md3SliderPointerDragging, Md3SliderPointerGate, Md3SliderPrimaryThumb, Md3SliderSecondaryTrack,
    Md3SliderState, Md3SliderSuppressFinalPayload, Md3SliderTapAnimation, Md3SliderThumbPress,
    Md3SliderTick, Md3SliderUpperThumb, Md3SliderUpperThumbActive, Md3SliderValueBubble,
    Md3SliderValueBubbleText, SLIDER_DEFAULT_LENGTH_DP, SLIDER_TAP_BASE_SECS,
    default_range_thumb_selector, display_fraction, logical_pointer_value, normalize,
    slider_active_span, slider_percent,
};
use crate::core::a11y::Md3A11yMeta;
use crate::core::interaction::Md3InteractionState;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Changed, Has, With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::picking::events::PointerDragStart;
use bevy::prelude::Text;
use bevy::ui::{BackgroundColor, ComputedNode, InteractionDisabled, Node, UiRect};
use bevy::ui_widgets::{SliderValue, ValueChange};
use bevy_ui_foundation::{ControlledOutcome, ControlledSync, PointerSpace, reconcile};

/// Applies a native [`ValueChange`] to the MD3 slider state and its visuals.
///
/// This keeps [`Md3SliderState`], the accessibility metadata, the native
/// [`SliderValue`] mirror, the filled track segment, and the primary thumb in
/// sync while the native `bevy_ui_widgets` slider drives the interaction. It
/// also raises the 0.16 dragged state layer for intermediate payloads and emits
/// [`Md3SliderChanged`] for every value change plus a committed event on the
/// final payload (`bevy_ui_widgets-0.20.1/src/slider.rs:551-555`).
///
/// The snapped payload, the own value, and the last agreed value are
/// reconciled three-way in snapped space: a payload that still snaps to the
/// consensus while the own value moved in the same frame is stale and leaves
/// the own value (and its event stream) untouched. Entities without a
/// consensus marker keep the plain snap-and-apply behaviour.
///
/// F-13: this observer is the only writer of the native `SliderValue`
/// mirror for native-originated payloads (the Cupertino write-back
/// pattern) — every exit path, suppressed ones included, leaves the
/// mirror holding the reconciled Material value, so no raw payload can
/// leak and no `PostUpdate` repair pass is needed.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive native payload reconcile + paint + bracket step"
)]
pub(super) fn on_md3_slider_value_changed(
    change: On<ValueChange<f32>>,
    mut sliders: Query<(
        &mut Md3SliderState,
        &mut Md3A11yMeta,
        &mut Md3InteractionState,
        Option<&SliderValue>,
        Option<&mut ControlledSync<f32>>,
        &Children,
        Option<&mut Md3SliderPointerGate>,
        Option<&Md3SliderDragAnchor>,
        Option<&Md3SliderThumbPress>,
        Option<&Md3SliderSuppressFinalPayload>,
        Option<&mut Md3SliderOverlayState>,
        Has<bevy::ui::Pressed>,
    )>,
    mut tap_animations: Query<&mut Md3SliderTapAnimation>,
    dragging: Query<(), With<Md3SliderPointerDragging>>,
    upper_active: Query<(), With<Md3SliderUpperThumbActive>>,
    gestures: Query<(), With<Md3SliderGestureActive>>,
    mut thumb_a11ys: Query<&mut Md3A11yMeta, (With<Md3SliderUpperThumb>, Without<Md3SliderState>)>,
    mut active_tracks: Query<
        &mut Node,
        (
            With<Md3SliderActiveTrack>,
            Without<Md3SliderState>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    mut thumbs: Query<
        &mut Node,
        (
            With<Md3SliderPrimaryThumb>,
            Without<Md3SliderActiveTrack>,
            Without<Md3SliderValueBubble>,
            Without<Md3SliderUpperThumb>,
        ),
    >,
    mut upper_thumbs: Query<
        &mut Node,
        (
            With<Md3SliderUpperThumb>,
            Without<Md3SliderActiveTrack>,
            Without<Md3SliderState>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    mut ticks: Query<(&Md3SliderTick, &mut BackgroundColor)>,
    mut secondary_tracks: Query<
        (
            &mut Node,
            &mut BackgroundColor,
            Option<&ThemeBackgroundColor>,
        ),
        (
            With<Md3SliderSecondaryTrack>,
            Without<Md3SliderState>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderValueBubble>,
            Without<Md3SliderTick>,
            Without<Md3SliderActiveTrack>,
        ),
    >,
    mut bubbles: Query<
        (&mut Md3SliderValueBubble, &mut Node, &Children),
        With<Md3SliderValueBubble>,
    >,
    mut bubble_texts: Query<&mut Text, With<Md3SliderValueBubbleText>>,
    root_nodes: Query<
        (&Node, Option<&ComputedNode>),
        (
            With<Md3SliderState>,
            Without<Md3SliderValueBubble>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderActiveTrack>,
            Without<Md3SliderInactiveTrack>,
            Without<Md3SliderOverlay>,
        ),
    >,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let entity = change.source;
    let Ok((
        mut state,
        mut a11y,
        mut interaction,
        native_value,
        mut sync,
        children,
        mut gate,
        anchor_ref,
        thumb_press,
        suppress_final,
        mut overlay_reaction,
        native_pressed,
    )) = sliders.get_mut(entity)
    else {
        return;
    };
    if state.disabled {
        return;
    }

    // The release observer already tore the gesture gate down (picking
    // delivers `PointerRelease` before `PointerDragEnd`) and recorded in
    // `Md3SliderSuppressFinalPayload` that this drag-end final payload
    // must not apply — see that marker. Consume it exactly once; the
    // release path already emitted the committed change and ChangeEnd
    // at the pre-release value (Flutter `_endInteraction` fires no new
    // change, `slider.dart:1621-1635`).
    if change.is_final && suppress_final.is_some() {
        commands
            .entity(entity)
            .remove::<Md3SliderSuppressFinalPayload>()
            .insert(SliderValue(state.value));
        return;
    }

    // A drag that started on the upper thumb of a range slider also produces
    // native payloads for the root (picking delivers the gesture to every
    // hovered entity). Flutter's `RangeSlider` drags only the selected
    // thumb (`range_slider.dart` `_handleDragUpdate` switches on
    // `_lastThumbSelection`), so while the upper thumb owns the interaction
    // the native single-value payload must not move the lower handle: the
    // upper-thumb drag observer is the only writer. Re-assert the native
    // mirror at the (unchanged) lower value so the suppressed payload
    // leaves no trace in it.
    if state.kind.is_range() && upper_active.contains(entity) {
        commands.entity(entity).insert(SliderValue(state.value));
        return;
    }

    // WP-10/T30 interaction-mode gate (`allowedInteraction`): the
    // native pipeline stays the authority, so mode-forbidden payloads
    // are suppressed here — the native mirror is restored to the
    // (never mutated) state value and no paint/event follows. A
    // payload with no recorded pointer gesture (programmatic sets,
    // host-driven `ValueChange`s) is not a tap/drag and always
    // applies. Per mode, against the recorded gate:
    // * `SlideThumb` off-thumb: the gesture never started, so every
    //   payload is forbidden (`starts_gesture` is false).
    // * `SlideOnly`/`SlideThumb` on-thumb: a pre-drag payload inside
    //   an active gesture is the tap snap and is forbidden; drag
    //   payloads (the dragging marker is set) apply.
    // * `TapOnly`: payloads while dragging (including the drag-end
    //   final) are continuations of a slide and are forbidden; the
    //   initial tap payload (before any drag start) applies.
    if let Some(gate) = gate.as_deref() {
        let mode = state.allowed_interaction;
        let is_dragging = dragging.contains(entity);
        // Pointer traversal rewrites the event entity to this root,
        // so the thumb origin recorded by the thumb-registered press
        // observers (`Md3SliderThumbPress`) is authoritative here.
        let on_thumb = gate.on_thumb || thumb_press.is_some();
        let suppressed = !mode.starts_gesture(on_thumb)
            || (!mode.allows_tap_snap() && !is_dragging && gestures.contains(entity))
            || (mode == Md3SliderAllowedInteraction::TapOnly && is_dragging);
        if suppressed {
            commands.entity(entity).insert(SliderValue(state.value));
            return;
        }
    }

    let previous = state.value;
    let previous_end = state.range_end;

    // MAT-01 (RTL pointer): the native pipeline reports visual
    // positions, so under a horizontal RTL theme the payload is
    // converted to the logical value before any reconcile/apply —
    // tap snaps mirror absolutely, drag payloads mirror their delta
    // around the drag-start anchor (`slider.dart:1560-1570,1651-1655`,
    // see `logical_pointer_value`). Gesture-less (programmatic)
    // payloads and all LTR/vertical payloads pass through unchanged,
    // preserving the existing numerics bit-for-bit.
    let vertical = matches!(state.orientation, Md3SliderOrientation::Vertical);
    let rtl_horizontal = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl())
        && !vertical;
    let gate_snapshot = gate.as_deref().copied();
    let anchor = anchor_ref.copied();
    let fallback_native = native_value.map_or(state.value, |value| value.0);
    // A pointer snap/drag step is non-final and carries the native
    // `Pressed` marker the native press handler inserts before
    // emitting it; programmatic/host payloads are final or arrive
    // without it. The track-snap payload of a real pointer press
    // reaches this observer before the press observer's gate insert
    // is applied — global observers (the native slider) run before
    // entity observers and their queued trigger executes first — so
    // the routing below must not require the gate to be visible yet
    // for such payloads. Host-triggered gate-less payloads without
    // `Pressed` keep the documented lower-handle semantics.
    let pointer_payload = !change.is_final && native_pressed;
    let logical_value = logical_pointer_value(
        rtl_horizontal,
        dragging.contains(entity),
        gate_snapshot.is_some() || pointer_payload,
        anchor,
        state.value,
        fallback_native,
        change.value,
        state.min,
        state.max,
    );
    // Measured axis length for the thumb selector and the routed
    // upper-handle separation (the frame sync re-asserts both against
    // the same measurement). Both read the track rect
    // (`range_slider.dart:1007-1008,1310-1314`), so the width is the
    // inset content length; the inset itself maps every painted
    // fraction below (`getPreferredRect`, `slider_parts.dart`).
    let (axis_full, inset) = root_nodes.get(entity).map_or_else(
        |_| {
            (
                SLIDER_DEFAULT_LENGTH_DP,
                track_inset(UiRect::ZERO, vertical, SLIDER_DEFAULT_LENGTH_DP),
            )
        },
        |(node, computed)| measured_track_inset(node, computed, vertical, SLIDER_DEFAULT_LENGTH_DP),
    );
    let axis_width = inset.content_length(axis_full);

    // MAT-02 (range thumb selector): a pointer-gesture payload on a
    // range slider moves the thumb `_defaultRangeThumbSelector`
    // picks for the tap/drag position (`range_slider.dart:610-647`),
    // not always the lower handle. A press that landed on the
    // primary thumb keeps claiming it (the thumb-registered press
    // marker), a decided selection sticks for the gesture, and the
    // overlap pause (both thumbs within the touch radius at zero
    // displacement) suppresses the payload until a drag payload with
    // a non-zero cumulative delta decides. Programmatic payloads
    // (final, no gate) keep the lower-handle reconcile path below;
    // a gate-less non-final payload is the press snap racing the
    // deferred gate insert and routes by the same selector.
    let mut routed_upper = false;
    let mut just_decided = false;
    let prev_last_upper = overlay_reaction
        .as_deref()
        .and_then(|reaction| reaction.last_upper);
    let focus_routed_thumb = |commands: &mut Commands,
                              entity: Entity,
                              children: &Children,
                              thumb_a11ys: &mut Query<
        &mut Md3A11yMeta,
        (With<Md3SliderUpperThumb>, Without<Md3SliderState>),
    >,
                              upper: bool| {
        if upper {
            if let Some(upper_entity) = children
                .iter()
                .copied()
                .find(|child| thumb_a11ys.get_mut(*child).is_ok())
            {
                focus_selected_thumb(commands, upper_entity);
            }
        } else {
            focus_selected_thumb(commands, entity);
        }
    };
    if state.kind.is_range()
        && (gate_snapshot.is_some() || pointer_payload)
        && thumb_press.is_none()
    {
        if let Some(selection) = gate_snapshot.and_then(|gate| gate.range_upper) {
            routed_upper = selection;
            if let Some(reaction) = overlay_reaction.as_deref_mut() {
                reaction.last_upper = Some(selection);
            }
            if prev_last_upper != Some(selection) {
                focus_routed_thumb(&mut commands, entity, children, &mut thumb_a11ys, selection);
            }
        } else {
            let dx_dp = if dragging.contains(entity) {
                change.value - anchor.map_or(fallback_native, |anchor| anchor.native)
            } else {
                0.0
            };
            let Some(thumb) = default_range_thumb_selector(
                rtl_horizontal,
                state.normalized_value(),
                state.normalized_range_end(),
                normalize(logical_value, state.min, state.max),
                state.handle_size_dp().0,
                axis_width,
                dx_dp,
            ) else {
                // Record the paused tap point: the drag-start anchor
                // keeps it as its logical half (the deciding drag
                // payload then converts around the tap, not the
                // lower mirror). Drag-pause payloads keep the
                // drag-start anchor instead of overwriting it.
                if !dragging.contains(entity) {
                    commands.entity(entity).insert(Md3SliderDragAnchor {
                        logical: logical_value,
                        native: fallback_native,
                    });
                }
                // Flutter assigns the selector result (null) on a
                // paused press, clearing any earlier selection.
                if let Some(reaction) = overlay_reaction.as_deref_mut() {
                    reaction.last_upper = None;
                }
                if gate_snapshot.is_none() {
                    commands.entity(entity).insert(Md3SliderPointerGate {
                        on_thumb: false,
                        range_upper: None,
                    });
                }
                commands.entity(entity).insert(SliderValue(state.value));
                return;
            };
            routed_upper = matches!(thumb, Md3RangeThumb::End);
            just_decided = true;
            if let Some(reaction) = overlay_reaction.as_deref_mut() {
                reaction.last_upper = Some(routed_upper);
            }
            focus_routed_thumb(
                &mut commands,
                entity,
                children,
                &mut thumb_a11ys,
                routed_upper,
            );
            if let Some(gate) = gate.as_deref_mut() {
                gate.range_upper = Some(routed_upper);
            } else {
                // Gate-less snap (see `pointer_payload` above): record
                // the gesture so the following drag payloads keep the
                // selection. Queued behind the press observer's own
                // gate insert, this insert wins when both apply.
                commands.entity(entity).insert(Md3SliderPointerGate {
                    on_thumb: false,
                    range_upper: Some(routed_upper),
                });
            }
        }
    }
    if thumb_press.is_some() {
        if let Some(reaction) = overlay_reaction.as_deref_mut() {
            // A primary-thumb press claims the start thumb for painting
            // (the upper-thumb press path returned earlier via
            // `Md3SliderUpperThumbActive`).
            reaction.last_upper = Some(false);
        }
        if prev_last_upper != Some(false) {
            focus_selected_thumb(&mut commands, entity);
        }
    }

    // A selection decided by this very drag payload on a relative
    // native drag (`slideOnly`/`slideThumb` track-click `Drag`, whose
    // payload is the lower offset plus delta rather than an absolute
    // pointer position) moves the selected thumb by the cumulative
    // delta from its pre-drag value and re-anchors future payloads
    // there; selections decided from a snap or a paused tap already
    // converted around the tap point and keep `logical_value`.
    let mut applied_value = logical_value;
    if just_decided && dragging.contains(entity) {
        let (anchor_logical, anchor_native) = anchor
            .map_or((previous, fallback_native), |anchor| {
                (anchor.logical, anchor.native)
            });
        if anchor_logical.to_bits() == anchor_native.to_bits() {
            let thumb_before = if routed_upper { previous_end } else { previous };
            applied_value = thumb_before + (logical_value - anchor_logical);
            commands.entity(entity).insert(Md3SliderDragAnchor {
                logical: thumb_before,
                native: anchor_native,
            });
        }
    }

    // Snap the raw payload on a probe copy first: the reconcile compares in
    // snapped space, where the consensus and the own value live. Only a
    // winning native proposal is applied to the real state below. A
    // track-selected upper thumb bypasses the lower consensus (mirrors
    // the custom upper-thumb drag) and writes `range_end` directly.
    if routed_upper {
        let _ = state.set_range_end_with_track_width(applied_value, axis_width);
    } else {
        let mut probe = state.clone();
        let native_snapped = probe.set_value(applied_value);
        match sync.as_deref_mut() {
            Some(sync) => match reconcile(Some(&native_snapped), &previous, sync) {
                ControlledOutcome::Native(value) => {
                    let _ = state.set_value(value);
                }
                ControlledOutcome::Own(_) | ControlledOutcome::Unchanged(_) => {}
            },
            None => {
                let _ = state.set_value(native_snapped);
            }
        }
    }
    state.write_semantic_value(&mut a11y, state.value);
    if routed_upper {
        // The upper thumb carries its own slider node (MAT-02 routed
        // payloads move `range_end`, so its a11y value follows here).
        for child in children.iter().copied() {
            if let Ok(mut thumb_a11y) = thumb_a11ys.get_mut(child) {
                state.write_semantic_value(&mut thumb_a11y, state.range_end);
            }
        }
    }

    // A snap that decided the thumb records the drag anchor at the
    // snapped position, so the following drag converts around the tap
    // even if the press observer's gate insert (applied after this
    // payload) cleared the selection it just recorded.
    if just_decided && !dragging.contains(entity) {
        commands.entity(entity).insert(Md3SliderDragAnchor {
            logical: if routed_upper {
                state.range_end
            } else {
                state.value
            },
            native: fallback_native,
        });
    }

    // Discrete tap-to-position: Flutter fires `onChanged` with the tapped
    // stop immediately, but animates the painted position controller over
    // `75 ms / distance` on `Curves.easeInOut` (`slider.dart:1278-1285`).
    // The native widget reports a track tap as a non-final payload before
    // any drag starts; final payloads (drag end, keyboard, programmatic
    // sets) snap the painted position to the logical value.
    if let Ok(mut animation) = tap_animations.get_mut(entity) {
        let logical_fraction = state.normalized_value();
        let is_discrete = state.steps.is_some_and(|steps| steps > 0);
        let distance = (logical_fraction - animation.displayed_fraction).abs();
        if is_discrete && !change.is_final && !dragging.contains(entity) && distance > f32::EPSILON
        {
            animation.from_fraction = animation.displayed_fraction;
            animation.to_fraction = logical_fraction;
            animation.elapsed = 0.0;
            animation.duration_secs =
                (SLIDER_TAP_BASE_SECS / distance).clamp(SLIDER_TAP_BASE_SECS, 0.75);
            animation.active = true;
        } else {
            animation.displayed_fraction = logical_fraction;
            animation.from_fraction = logical_fraction;
            animation.to_fraction = logical_fraction;
            animation.active = false;
        }
    }

    // `is_final == false` marks a track press or an active drag. Drag outranks
    // pressed and hovered in the state-layer priority order
    // (`src/core/interaction.rs:53-71`); the pointer-release observer clears it
    // again, including for a track click that never starts a drag.
    interaction.dragged = !change.is_final;

    // Write the snapped Material value back into the native mirror (F-13:
    // this observer is its only writer for native-originated payloads; the
    // raw payload never lands there).
    if native_value.is_none_or(|value| (value.0 - state.value).abs() > f32::EPSILON) {
        commands.entity(entity).insert(SliderValue(state.value));
    }

    let (active_start, active_span) = slider_active_span(&state);
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    let rtl = rtl_horizontal;
    // The upper thumb paints at its own fraction (MAT-02 routed
    // payloads move it without the primary fraction changing).
    let upper_fraction = state.normalized_range_end();
    // T15: the 2024 handle narrows to 2 dp while pressed, focused, or
    // dragged (this payload just set `dragged` for non-final events).
    let handle_size = Some(state.handle_size_dp_for_interaction(
        interaction.pressed || interaction.focused || interaction.dragged,
    ));
    let thumb_shape = state.thumb_shape;
    paint_slider_span(
        children,
        vertical,
        active_start,
        active_span,
        state.normalized_value(),
        rtl,
        inset,
        state.disabled,
        state.generation,
        scheme.as_ref(),
        &mut active_tracks,
        &mut ticks,
        |child, thumb_percent| {
            if let Ok(mut node) = thumbs.get_mut(child) {
                paint_slider_thumb(&mut node, vertical, thumb_percent, handle_size, thumb_shape);
            }
            if let Ok(mut node) = upper_thumbs.get_mut(child) {
                paint_slider_thumb(
                    &mut node,
                    vertical,
                    slider_percent(inset.position(display_fraction(upper_fraction, rtl))),
                    handle_size,
                    thumb_shape,
                );
            }
        },
    );
    paint_slider_secondary_track(
        children,
        vertical,
        &state,
        state.normalized_value(),
        rtl,
        inset,
        scheme.as_ref(),
        &mut secondary_tracks,
    );

    // M3 `Slider.onChanged` fires for intermediate values and
    // `onChangeEnd`/`onChangeStart` bracket the interaction
    // (`slider.dart:663-664`); a final payload always commits, even when the
    // snapped value did not move.
    let value_changed = (state.value - previous).abs() > f32::EPSILON
        || (routed_upper && (state.range_end - previous_end).abs() > f32::EPSILON);
    let root_width = root_nodes
        .get(entity)
        .map_or(SLIDER_DEFAULT_LENGTH_DP, |(node, computed)| {
            super::slider_indicator::measured_track_length_dp(
                computed,
                node.width,
                false,
                SLIDER_DEFAULT_LENGTH_DP,
            )
        });
    // A track-selected upper thumb shows its own bubble (MAT-02),
    // mirroring the custom upper-thumb drag path.
    let (bubble_fraction, bubble_value, bubble_label) = if routed_upper {
        (
            state.normalized_range_end(),
            state.range_end,
            state.label_end.as_deref(),
        )
    } else {
        (
            state.normalized_value(),
            state.value,
            if state.kind.is_range() {
                state.label_start.as_deref()
            } else {
                None
            },
        )
    };
    refresh_slider_value_bubble(
        entity,
        children,
        &state,
        bubble_fraction,
        rtl,
        bubble_value,
        state
            .show_value_indicator
            .shows(state.steps.is_some(), !change.is_final),
        bubble_label,
        routed_upper,
        root_width,
        inset,
        &mut bubbles,
        &mut bubble_texts,
    );
    if value_changed || change.is_final {
        commands.trigger((*state).changed_event(entity, change.is_final));
    }
}

/// Moves keyboard focus to the selected thumb (Flutter
/// `_startInteraction` requests focus on the selected thumb,
/// `range_slider.dart:1601-1607`), so arrows and the focus disc
/// follow the pointer selection.
pub(super) fn focus_selected_thumb(commands: &mut Commands, target: Entity) {
    commands.queue(move |world: &mut bevy::ecs::world::World| {
        if let Some(mut focus) = world.get_resource_mut::<bevy::input_focus::InputFocus>() {
            focus.set(target, bevy::input_focus::FocusCause::Navigated);
        }
    });
}

/// Begins a pointer gesture on a slider: marks the gesture active and
/// fires [`Md3SliderChangeStart`] with the current state.
///
/// Shared by the press and drag-start observers so a gesture that arrives
/// through both (a press followed by a drag start) fires Start exactly
/// once, mirroring Flutter's `_active` guard in `_startInteraction`
/// (`slider.dart:1580-1610`). `already_active` is the caller's read of the
/// active-gesture marker before this call queues its own insert.
pub(super) fn begin_slider_gesture(
    commands: &mut Commands,
    entity: Entity,
    state: &Md3SliderState,
    already_active: bool,
) {
    if already_active {
        return;
    }
    commands.entity(entity).insert(Md3SliderGestureActive);
    commands.trigger(Md3SliderChangeStart {
        entity,
        value: state.value,
        range_end: state.kind.is_range().then_some(state.range_end),
    });
}

/// Ends a pointer gesture on a slider: clears the active marker and, when
/// the gesture had begun one and the slider is not disabled, fires the
/// paired [`Md3SliderChangeEnd`] with the current state.
///
/// Mirrors `_endInteraction` (`slider.dart:1620-1635`): no End without a
/// preceding Start, and exactly one End per gesture however often the
/// release/cancel observers run afterwards.
fn end_slider_gesture(
    commands: &mut Commands,
    entity: Entity,
    state: &Md3SliderState,
    was_active: bool,
) {
    commands.entity(entity).remove::<Md3SliderGestureActive>();
    if was_active && !state.disabled {
        commands.trigger(Md3SliderChangeEnd {
            entity,
            value: state.value,
            range_end: state.kind.is_range().then_some(state.range_end),
        });
    }
}

/// Returns `true` when `target` is the slider's primary or upper
/// thumb (or a descendant of one), walking up to `slider` (WP-10/T30):
/// the `slideThumb` mode starts gestures only there (Flutter's
/// `_isPointerOnOverlay`, `slider.dart:1676-1678` — the ECS hit entity
/// stands in for the overlay rect, which is centred on the thumb).
///
/// `PointerPress`/`PointerDragStart` propagate with
/// `PointerTraversal`, which rewrites the event entity to the
/// ancestor being visited, so at the root observer this walk
/// normally sees the slider itself; the thumb-registered observers
/// record the thumb origin in [`Md3SliderThumbPress`] instead. The
/// walk still catches directly-triggered synthetic events whose
/// target reaches this observer un-traversed.
fn pointer_on_thumb(
    target: Entity,
    slider: Entity,
    parents: &Query<&ChildOf>,
    primaries: &Query<(), With<Md3SliderPrimaryThumb>>,
    uppers: &Query<(), With<Md3SliderUpperThumb>>,
) -> bool {
    let mut current = target;
    loop {
        if primaries.contains(current) || uppers.contains(current) {
            return true;
        }
        if current == slider {
            return false;
        }
        let Ok(parent) = parents.get(current) else {
            return false;
        };
        current = parent.parent();
    }
}

/// Clears the dragged state when the pointer is released and commits the value.
///
/// A pointer release after a plain track click receives no final
/// [`ValueChange`] from the native widget, so this observer closes that
/// interaction with a committed [`Md3SliderChanged`] instead of leaving the
/// 0.16 dragged layer stuck. The release also fires the paired
/// [`Md3SliderChangeEnd`] (T04) after any committed change, exactly once
/// per gesture that fired [`Md3SliderChangeStart`] — including a tap that
/// never raised the dragged flag.
pub(super) fn on_md3_slider_pointer_release(
    release: On<bevy::picking::events::PointerRelease>,
    theme: Option<Res<Md3Theme>>,
    parents: Query<&ChildOf>,
    upper_active: Query<(), With<Md3SliderUpperThumbActive>>,
    gestures: Query<(), With<Md3SliderGestureActive>>,
    dragging: Query<(), With<Md3SliderPointerDragging>>,
    thumb_presses: Query<(), With<Md3SliderThumbPress>>,
    gates: Query<&Md3SliderPointerGate>,
    mut sliders: Query<(&mut Md3InteractionState, &Md3SliderState, &Children)>,
    mut bubbles: Query<
        (&mut Md3SliderValueBubble, &mut Node, &Children),
        With<Md3SliderValueBubble>,
    >,
    mut bubble_texts: Query<&mut Text, With<Md3SliderValueBubbleText>>,
    root_nodes: Query<
        (&Node, Option<&ComputedNode>),
        (
            With<Md3SliderState>,
            Without<Md3SliderValueBubble>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderActiveTrack>,
            Without<Md3SliderInactiveTrack>,
            Without<Md3SliderOverlay>,
        ),
    >,
    mut commands: Commands,
) {
    // A release can target a thumb or tick inside the slider, so walk up to
    // the owning slider exactly like the press handler does.
    let mut current = release.entity;
    let entity = loop {
        if sliders.contains(current) {
            break current;
        }
        let Ok(parent) = parents.get(current) else {
            return;
        };
        current = parent.parent();
    };
    let Ok((mut interaction, state, children)) = sliders.get_mut(entity) else {
        return;
    };
    let gesture_active = gestures.contains(entity);
    // Picking delivers this release before `PointerDragEnd`, whose native
    // handler emits the drag-end final payload computed from the
    // pre-drag offset. Decide *now*, from the still-live gate snapshot,
    // whether that payload would have been suppressed had the gate
    // survived (mode gate with the drag still marked, upper-thumb
    // ownership, or a track selection routed to the upper handle whose
    // final payload would misroute to the lower one once the gate is
    // gone), and carry the decision across the teardown in
    // `Md3SliderSuppressFinalPayload`. Without this, `tapOnly` jumped
    // to the drag-end position on release and an upper-thumb range drag
    // jumped the lower value.
    let was_upper = upper_active.contains(entity);
    if dragging.contains(entity) {
        let gate_snapshot = gates.get(entity).ok().copied();
        let on_thumb =
            gate_snapshot.is_some_and(|gate| gate.on_thumb) || thumb_presses.contains(entity);
        let mode = state.allowed_interaction;
        let would_suppress = gate_snapshot.is_some_and(|gate| {
            gate.range_upper == Some(true)
                || !mode.starts_gesture(on_thumb)
                || mode == Md3SliderAllowedInteraction::TapOnly
        });
        if was_upper || would_suppress {
            commands
                .entity(entity)
                .insert(Md3SliderSuppressFinalPayload);
        }
    }
    commands.entity(entity).remove::<(
        Md3SliderPointerDragging,
        Md3SliderPointerGate,
        Md3SliderThumbPress,
        Md3SliderDragAnchor,
    )>();
    if was_upper {
        // The upper thumb owned this interaction: hand the native mirror back
        // to the (unchanged) lower value instead of the raw payload the
        // suppressed native path wrote, then release the suppression.
        commands
            .entity(entity)
            .remove::<Md3SliderUpperThumbActive>()
            .insert(SliderValue(state.value));
    }
    if !interaction.dragged {
        // No committed change to emit (the final payload already committed
        // or nothing moved), but a gesture that fired Start still owes its
        // paired End (Flutter `_endInteraction`, `slider.dart:1620-1635`).
        end_slider_gesture(&mut commands, entity, state, gesture_active);
        return;
    }
    interaction.dragged = false;
    // WP-6/SL4: drag policies hold the bubble 500 ms after release.
    let hold_policy = matches!(
        state.show_value_indicator,
        Md3ShowValueIndicator::OnlyForDiscrete
            | Md3ShowValueIndicator::OnlyForContinuous
            | Md3ShowValueIndicator::OnDrag
    );
    let (root_width, inset) = root_nodes.get(entity).map_or_else(
        |_| {
            (
                SLIDER_DEFAULT_LENGTH_DP,
                track_inset(UiRect::ZERO, false, SLIDER_DEFAULT_LENGTH_DP),
            )
        },
        |(node, computed)| measured_track_inset(node, computed, false, SLIDER_DEFAULT_LENGTH_DP),
    );
    let rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl())
        && !matches!(state.orientation, Md3SliderOrientation::Vertical);
    refresh_slider_value_bubble(
        entity,
        children,
        state,
        state.normalized_value(),
        rtl,
        state.value,
        hold_policy
            || state
                .show_value_indicator
                .shows(state.steps.is_some(), false),
        if state.kind.is_range() {
            state.label_start.as_deref()
        } else {
            None
        },
        false,
        root_width,
        inset,
        &mut bubbles,
        &mut bubble_texts,
    );
    if hold_policy && state.value_label {
        for child in children.iter().copied() {
            if let Ok((mut bubble, _, _)) = bubbles.get_mut(child)
                && bubble.slider == entity
            {
                bubble.hold_remaining = Some(super::slider_indicator::SLIDER_BUBBLE_HOLD_SECS);
            }
        }
    }
    commands.trigger((*state).changed_event(entity, true));
    end_slider_gesture(&mut commands, entity, state, gesture_active);
}

/// Clears the dragged state when a pointer interaction is cancelled.
///
/// A cancelled gesture still owes the [`Md3SliderChangeEnd`] paired with
/// its Start (T04): Flutter routes drag cancel through the same
/// `_endInteraction` as drag end (`slider.dart:1620-1635`).
pub(super) fn on_md3_slider_pointer_cancel(
    cancel: On<bevy::picking::events::PointerCancel>,
    parents: Query<&ChildOf>,
    sliders: Query<&Md3SliderState>,
    gestures: Query<(), With<Md3SliderGestureActive>>,
    mut interactions: Query<&mut Md3InteractionState>,
    mut commands: Commands,
) {
    // Like the press/release handlers, the cancel can land on a thumb or
    // tick child, so walk up to the owning slider before clearing it.
    let mut current = cancel.entity;
    let entity = loop {
        if sliders.contains(current) {
            break current;
        }
        let Ok(parent) = parents.get(current) else {
            return;
        };
        current = parent.parent();
    };
    let Ok(mut interaction) = interactions.get_mut(entity) else {
        return;
    };
    let gesture_active = gestures.contains(entity);
    interaction.dragged = false;
    commands.entity(entity).remove::<(
        Md3SliderPointerDragging,
        Md3SliderUpperThumbActive,
        Md3SliderPointerGate,
        Md3SliderThumbPress,
        Md3SliderDragAnchor,
        Md3SliderSuppressFinalPayload,
    )>();
    if let Ok(state) = sliders.get(entity) {
        end_slider_gesture(&mut commands, entity, state, gesture_active);
    }
}

/// Marks the slider as drag-owned when a pointer drag starts on it.
///
/// A drag that begins on the thumb reports the thumb as the event target, so
/// the handler walks up to the owning slider like the press handler does.
/// A drag start that arrives without a preceding press (or after one)
/// begins the gesture through the shared helper, so Start fires exactly
/// once per gesture (T04).
pub(super) fn on_md3_slider_drag_started(
    drag: On<PointerDragStart>,
    parents: Query<&ChildOf>,
    sliders: Query<(
        &Md3SliderState,
        Option<&SliderValue>,
        Option<&Md3SliderDragAnchor>,
        Has<InteractionDisabled>,
    )>,
    primaries: Query<(), With<Md3SliderPrimaryThumb>>,
    uppers: Query<(), With<Md3SliderUpperThumb>>,
    gestures: Query<(), With<Md3SliderGestureActive>>,
    thumb_presses: Query<(), With<Md3SliderThumbPress>>,
    mut gates: Query<&mut Md3SliderPointerGate>,
    mut commands: Commands,
) {
    let mut current = drag.entity;
    let slider = loop {
        if sliders.contains(current) {
            break current;
        }
        let Ok(parent) = parents.get(current) else {
            return;
        };
        current = parent.parent();
    };
    let Ok((state, native_value, existing_anchor, disabled)) = sliders.get(slider) else {
        return;
    };
    if disabled || state.disabled {
        return;
    }
    commands
        .entity(slider)
        .insert(Md3SliderPointerDragging)
        .remove::<Md3SliderSuppressFinalPayload>();
    // MAT-01/02: record the drag-start anchor the pointer conversion
    // applies drag deltas around. Its logical half is the pointer's
    // logical position at drag start: the selected thumb's post-snap
    // value when the track selector already decided (a snapped upper
    // tap leaves the lower mirror untouched, so `state.value` would
    // be the wrong base), the paused tap point while undecided, else
    // the current lower value. The native half is the `SliderValue`
    // offset base, which may still hold a raw snapped payload.
    let anchor_logical = match gates.get(slider).ok().and_then(|gate| gate.range_upper) {
        Some(true) => state.range_end,
        Some(false) => state.value,
        None => existing_anchor.map_or(state.value, |anchor| anchor.logical),
    };
    commands.entity(slider).insert(Md3SliderDragAnchor {
        logical: anchor_logical,
        native: native_value.map_or(state.value, |value| value.0),
    });
    // WP-10/T30: refresh the gesture's thumb origin for the
    // value-change gate. Pointer traversal rewrites `drag.entity`
    // to this root, so the marker recorded by the thumb press
    // observers is the authoritative thumb signal; the walk only
    // catches un-traversed synthetic triggers.
    let on_thumb = pointer_on_thumb(drag.entity, slider, &parents, &primaries, &uppers)
        || gates.get(slider).is_ok_and(|gate| gate.on_thumb)
        || thumb_presses.contains(slider);
    match gates.get_mut(slider) {
        Ok(mut gate) => {
            gate.on_thumb = on_thumb;
        }
        Err(_) => {
            commands.entity(slider).insert(Md3SliderPointerGate {
                on_thumb,
                range_upper: None,
            });
        }
    }
    // `slideThumb` off-thumb drags never start an interaction
    // (Flutter `_startInteraction`, `slider.dart:1589-1593`).
    if state.allowed_interaction.starts_gesture(on_thumb) {
        begin_slider_gesture(&mut commands, slider, state, gestures.contains(slider));
    }
}

/// Emits [`Md3SliderChangeStart`] when a pointer goes down on a slider.
///
/// Pointer presses can target a thumb or a tick inside the slider, so the
/// handler walks up to the owning slider before reading its state. The
/// shared gesture helper guards against a second Start when a drag start
/// follows the press in the same gesture (T04).
pub(super) fn on_md3_slider_pointer_press(
    press: On<bevy::picking::events::PointerPress>,
    parents: Query<&ChildOf>,
    sliders: Query<(&Md3SliderState, Has<InteractionDisabled>)>,
    gestures: Query<(), With<Md3SliderGestureActive>>,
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
    // WP-10/T30: record the gesture for the value-change gate. The
    // event entity has been traversed to this root, so the thumb
    // origin cannot be read here — the thumb-registered press
    // observers record it in `Md3SliderThumbPress` instead.
    // The gate insert is queued behind the snap payload the native
    // global press observer already emitted for this press (its
    // observer ran first and the value-change observer may have
    // recorded the thumb selection into a gate of its own by the
    // time this closure applies); never clobber a decided selection.
    commands.queue(move |world: &mut bevy::ecs::world::World| {
        let decided = world
            .get::<Md3SliderPointerGate>(slider)
            .is_some_and(|gate| gate.range_upper.is_some());
        if !decided {
            world.entity_mut(slider).insert(Md3SliderPointerGate {
                on_thumb: false,
                range_upper: None,
            });
        }
        world
            .entity_mut(slider)
            .remove::<Md3SliderSuppressFinalPayload>();
    });
    // `slideThumb` track presses never start an interaction
    // (Flutter `_startInteraction`, `slider.dart:1589-1593`); the
    // thumb-registered observers begin thumb gestures instead. The
    // gate above still suppresses the native drag payloads that
    // follow a track press.
    if state.allowed_interaction.starts_gesture(false) {
        begin_slider_gesture(&mut commands, slider, state, gestures.contains(slider));
    }
}

/// Drags the upper handle of a range slider.
///
/// Bevy's native `Slider` widget only owns a single [`SliderThumb`], so the
/// second handle cannot use the stock drag controller. Flutter's `RangeSlider`
/// drags both thumbs independently, clamped at `start +
/// _minThumbSeparationValue` past the lower one (`range_slider.dart:1421-1426`;
/// MAT-03: 8 dp for 2023/M2, 0 dp for 2024/M3 and discrete sliders); the crate
/// maps the pointer delta onto the track span and keeps the upper value at
/// least that far past the lower one
/// ([`Md3SliderState::set_range_end`]). The root accessibility node keeps the
/// lower value; the upper value lives on the upper thumb's own slider node.
///
/// Keyboard note: arrow keys on the focused slider are owned by the native
/// slider widget and adjust the primary (lower) handle. The upper thumb has
/// no separate focus target (the slider root is the single tab stop), so it
/// intentionally has no keyboard adjust path.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive upper-thumb drag step: ownership, value apply, paint, and bubble refresh"
)]
pub(super) fn on_md3_slider_upper_drag(
    drag: On<bevy::picking::events::PointerDrag>,
    parents: Query<&ChildOf>,
    mut sliders: Query<(&mut Md3SliderState, &mut Md3InteractionState, &Children)>,
    mut root_a11ys: Query<&mut Md3A11yMeta, (With<Md3SliderState>, Without<Md3SliderUpperThumb>)>,
    mut thumb_a11ys: Query<&mut Md3A11yMeta, With<Md3SliderUpperThumb>>,
    root_nodes: Query<
        (&Node, Option<&ComputedNode>),
        (With<Md3SliderState>, Without<Md3SliderValueBubble>),
    >,
    mut active_tracks: Query<
        &mut Node,
        (
            With<Md3SliderActiveTrack>,
            Without<Md3SliderState>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    mut upper_thumbs: Query<
        &mut Node,
        (
            With<Md3SliderUpperThumb>,
            Without<Md3SliderActiveTrack>,
            Without<Md3SliderState>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    mut ticks: Query<(&Md3SliderTick, &mut BackgroundColor)>,
    mut bubbles: Query<
        (&mut Md3SliderValueBubble, &mut Node, &Children),
        With<Md3SliderValueBubble>,
    >,
    mut bubble_texts: Query<&mut Text, With<Md3SliderValueBubbleText>>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
    space: PointerSpace,
) {
    // The drag can target the thumb's glyph children, so walk up to the
    // owning slider like the press handler does.
    let mut current = drag.entity;
    let slider = loop {
        if sliders.contains(current) {
            break current;
        }
        let Ok(parent) = parents.get(current) else {
            return;
        };
        current = parent.parent();
    };
    let Ok((mut state, mut interaction, children)) = sliders.get_mut(slider) else {
        return;
    };
    if state.disabled || !state.kind.is_range() {
        return;
    }
    // WP-10/T30: `tapOnly` ignores sliding on the custom upper-thumb
    // drag path too (the primary handle is gated in the value-change
    // observer; this observer bypasses that pipeline). Keyboard and
    // semantics adjustments are not pointer gestures and stay live.
    if !state.allowed_interaction.allows_slide() {
        return;
    }

    let vertical = matches!(state.orientation, Md3SliderOrientation::Vertical);
    // T07: horizontal drag deltas are logical, so under RTL a physical
    // rightward drag must *decrease* the value (Flutter negates
    // `primaryDelta` under RTL, `slider.dart:1651-1654`; the painted thumb
    // already mirrors via `display_fraction`, so the un-negated delta ran
    // opposite to the thumb). Vertical deltas are direction-independent.
    let rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl())
        && !vertical;
    let delta = space.to_dp(drag.delta);
    let delta_dp = if vertical {
        -delta.y
    } else if rtl {
        -delta.x
    } else {
        delta.x
    };
    if !delta_dp.is_finite() || delta_dp.abs() <= f32::EPSILON {
        return;
    }
    let span = state.max - state.min;
    if span <= 0.0 {
        return;
    }
    // Convert the pointer delta with the slider's rendered track length:
    // Flutter drags against the laid-out track rect
    // (`range_slider.dart:1310-1314`), so `ComputedNode` wins over the
    // requested root length — the default `Percent(100)` spawn carries
    // no length in its `Node` at all and previously fell back to the
    // nominal default length regardless of the painted width. The explicit
    // pixel length and finally the default-length constant remain the
    // fallbacks for unmeasured (headless / pre-layout) roots.
    let (root_length_dp, inset) = root_nodes.get(slider).map_or_else(
        |_| {
            (
                SLIDER_DEFAULT_LENGTH_DP,
                track_inset(UiRect::ZERO, vertical, SLIDER_DEFAULT_LENGTH_DP),
            )
        },
        |(root_node, computed)| {
            measured_track_inset(root_node, computed, vertical, SLIDER_DEFAULT_LENGTH_DP)
        },
    );
    // Flutter drags against the laid-out track rect (`_trackRect`),
    // which excludes the end insets (`range_slider.dart:1310-1314`).
    let track_length_dp = inset.content_length(root_length_dp);
    let next = (delta_dp / track_length_dp).mul_add(span, state.range_end);
    let _ = state.set_range_end_with_track_width(next, track_length_dp);
    // Re-assert ownership: suppresses any native lower-handle payload the
    // root instance of this same drag step produces.
    commands.entity(slider).insert(Md3SliderUpperThumbActive);
    // Separate accessibility values: the root node reports the lower handle,
    // the upper thumb's own node (updated below) reports the upper end.
    if let Ok(mut a11y) = root_a11ys.get_mut(slider) {
        state.write_semantic_value(&mut a11y, state.value);
    }
    interaction.dragged = true;

    let fraction = state.normalized_value();
    let range_end = state.normalized_range_end();
    let (active_start, active_span) = (fraction, (range_end - fraction).max(0.0));
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    // T15: the dragged upper handle narrows like the primary one.
    let handle_size = Some(state.handle_size_dp_for_interaction(
        interaction.pressed || interaction.focused || interaction.dragged,
    ));
    let thumb_shape = state.thumb_shape;
    paint_slider_span(
        children,
        vertical,
        active_start,
        active_span,
        range_end,
        rtl,
        inset,
        state.disabled,
        state.generation,
        scheme.as_ref(),
        &mut active_tracks,
        &mut ticks,
        |child, thumb_percent| {
            if let Ok(mut node) = upper_thumbs.get_mut(child) {
                paint_slider_thumb(&mut node, vertical, thumb_percent, handle_size, thumb_shape);
            }
        },
    );
    for child in children.iter().copied() {
        if let Ok(mut thumb_a11y) = thumb_a11ys.get_mut(child) {
            state.write_semantic_value(&mut thumb_a11y, state.range_end);
        }
    }

    commands.trigger((*state).changed_event(slider, false));

    refresh_slider_value_bubble(
        slider,
        children,
        &state,
        state.normalized_range_end(),
        rtl,
        state.range_end,
        state
            .show_value_indicator
            .shows(state.steps.is_some(), true),
        state.label_end.as_deref(),
        true,
        root_length_dp,
        inset,
        &mut bubbles,
        &mut bubble_texts,
    );
}

/// Own-write projection for the native slider mirror (F-13).
///
/// Native-originated payloads never reach this system: `ValueChange` is
/// reconciled (and its mirror written) solely by
/// [`on_md3_slider_value_changed`], and Bevy's raw `slider_self_update`
/// mirror is not registered — so there is no raw write left for a
/// `PostUpdate` repair to undo, and the system does not trigger on
/// `Changed<SliderValue>` (the mode-suppressed-payload repair the
/// `19af5ea` trigger existed for is now structurally unnecessary: the
/// observer re-asserts the mirror itself on every suppressed path).
///
/// What remains is the own-side direction of the bridge: a host (or the
/// keyboard/semantics observers) mutating [`Md3SliderState`] directly
/// projects into the native `SliderValue` mirror (only on divergence)
/// and becomes the bridge consensus marker, so the next native payload
/// is compared against the value both sides last agreed on, in snapped
/// space. Range separation (MAT-03) is likewise re-asserted here
/// against the measured track width.
pub(crate) fn sync_slider_native_value_system(
    mut commands: Commands,
    mut sliders: Query<
        (
            Entity,
            &mut Md3SliderState,
            &SliderValue,
            Option<&mut ControlledSync<f32>>,
        ),
        Changed<Md3SliderState>,
    >,
    root_nodes: Query<
        (&Node, Option<&ComputedNode>),
        (With<Md3SliderState>, Without<Md3SliderValueBubble>),
    >,
) {
    for (entity, mut state, value, mut sync) in &mut sliders {
        // WP-7/RS1: normalize the range separation against the measured
        // track width instead of the nominal default length. The rendered
        // length comes from `ComputedNode` (Flutter divides the
        // separation by `_trackRect.width`, `range_slider.dart:1007-1008`);
        // a `Percent(100)` root has no pixel length in its `Node`.
        if state.kind.is_range() {
            let vertical = matches!(state.orientation, Md3SliderOrientation::Vertical);
            let width = root_nodes.get(entity).map_or_else(
                |_| {
                    track_inset(UiRect::ZERO, vertical, SLIDER_DEFAULT_LENGTH_DP)
                        .content_length(SLIDER_DEFAULT_LENGTH_DP)
                },
                |(node, computed)| {
                    super::slider_indicator::track_content_length_dp(
                        node,
                        computed,
                        vertical,
                        SLIDER_DEFAULT_LENGTH_DP,
                    )
                },
            );
            // MAT-03: the same symmetric, generation/discrete-aware
            // separation the setters clamp with, re-asserted here
            // against the measured width (both handles may yield).
            state.enforce_range_separation(width);
        }
        if (value.0 - state.value).abs() > f32::EPSILON {
            commands.entity(entity).insert(SliderValue(state.value));
        }
        if let Some(sync) = sync.as_deref_mut() {
            sync.adopt(state.value);
        }
    }
}
