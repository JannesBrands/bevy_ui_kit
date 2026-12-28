//! Slider assistive-technology semantics observers (md-inputs WP-10/T05).
//!
//! The foundation advertises the ranged actions (`Increment`,
//! `Decrement`, `SetValue`) on slider nodes through the projected
//! `SemanticsProperties` (withheld while disabled) and translates
//! platform `ActionRequest`s into the `Semantics*` entity events
//! (`bevy_ui_foundation::a11y`). These observers consume them.
//!
//! The step size comes from [`Md3SliderState::semantic_step`], the
//! keyboard contract: 5 % continuous, `1/divisions` discrete
//! (Flutter's `_semanticActionUnit`, `slider.dart:1980`).
//!
//! The value is written through the state setters (clamp + snap),
//! mirrored into the native `SliderValue`, and bracketed by the same
//! `ChangeStart`/`Changed`/`ChangeEnd` sequence the keyboard path emits
//! (Flutter's `increaseAction`/`decreaseAction`, `slider.dart:1994-2018`).
//!
//! An event targeted at a range slider's upper thumb adjusts
//! `range_end` (Flutter wires separate increase/decrease actions per
//! thumb, `range_slider.dart:1877-1887`). The root node's formatted
//! `value_text` refreshes after the step, since `AccessKit` has no
//! increased/decreased text carrier.
//!
//! Interaction modes do not gate these actions: Flutter's
//! `allowedInteraction` only constrains pointer gestures, while the
//! semantics handlers fire in every mode (`slider.dart:1994-2018`).
//!
//! The foundation `Semantics*` events do not propagate to ancestors,
//! so the observers are registered on every entity that carries a
//! slider accessibility node: the root (primary handle) and the
//! range upper thumb.

use super::slider_bubbles::refresh_slider_value_bubble;
use super::slider_indicator::{measured_track_inset, track_inset};
use super::slider_paint::{paint_slider_secondary_track, paint_slider_span};
use super::slider_state::{
    Md3SliderActiveTrack, Md3SliderChangeEnd, Md3SliderChangeStart, Md3SliderInactiveTrack,
    Md3SliderOrientation, Md3SliderOverlay, Md3SliderPrimaryThumb, Md3SliderSecondaryTrack,
    Md3SliderState, Md3SliderTapAnimation, Md3SliderTick, Md3SliderUpperThumb,
    Md3SliderValueBubble, Md3SliderValueBubbleText, SLIDER_DEFAULT_LENGTH_DP, slider_active_span,
};
use crate::core::a11y::Md3A11yMeta;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::prelude::Text;
use bevy::ui::{BackgroundColor, ComputedNode, Node, UiRect};
use bevy::ui_widgets::SliderValue;
use bevy_ui_foundation::{SemanticsDecrement, SemanticsIncrement, SemanticsSetValue};

/// One assistive-technology adjustment requested on a slider.
#[derive(Debug, Clone, Copy)]
enum SemanticsAdjustment {
    /// Step by `direction * semantic_step` (+1.0 / -1.0).
    Step { direction: f32 },
    /// Set the raw value carried by a `SetValue` action.
    Set(f32),
}

/// Applies an assistive-technology increment to the targeted handle.
///
/// The optional numeric payload is ignored — the widget owns the
/// step size, per the foundation dispatch contract (the same rule
/// the Cupertino slider documents for its semantics observers).
#[allow(
    clippy::too_many_arguments,
    reason = "observer wiring; each query mirrors one slider facet"
)]
pub(super) fn on_md3_slider_semantics_increment(
    event: On<SemanticsIncrement>,
    parents: Query<&ChildOf>,
    uppers: Query<(), With<Md3SliderUpperThumb>>,
    sliders: Query<(
        &mut Md3SliderState,
        &Children,
        Option<&mut Md3SliderTapAnimation>,
    )>,
    root_a11ys: Query<&mut Md3A11yMeta, (With<Md3SliderState>, Without<Md3SliderUpperThumb>)>,
    thumb_a11ys: Query<&mut Md3A11yMeta, With<Md3SliderUpperThumb>>,
    active_tracks: Query<
        &mut Node,
        (
            With<Md3SliderActiveTrack>,
            Without<Md3SliderState>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    primary_thumbs: Query<
        &mut Node,
        (
            With<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderActiveTrack>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    upper_thumbs: Query<
        &mut Node,
        (
            With<Md3SliderUpperThumb>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderActiveTrack>,
            Without<Md3SliderState>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    secondary_tracks: Query<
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
    ticks: Query<(&Md3SliderTick, &mut BackgroundColor)>,
    bubbles: Query<(&mut Md3SliderValueBubble, &mut Node, &Children), With<Md3SliderValueBubble>>,
    bubble_texts: Query<&mut Text, With<Md3SliderValueBubbleText>>,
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
    commands: Commands,
) {
    apply_semantics_adjustment(
        event.entity,
        SemanticsAdjustment::Step { direction: 1.0 },
        &parents,
        &uppers,
        sliders,
        root_a11ys,
        thumb_a11ys,
        active_tracks,
        primary_thumbs,
        upper_thumbs,
        secondary_tracks,
        ticks,
        bubbles,
        bubble_texts,
        root_nodes,
        theme.as_deref(),
        commands,
    );
}

/// Applies an assistive-technology decrement (see the increment
/// observer for the payload rule).
#[allow(
    clippy::too_many_arguments,
    reason = "observer wiring; each query mirrors one slider facet"
)]
pub(super) fn on_md3_slider_semantics_decrement(
    event: On<SemanticsDecrement>,
    parents: Query<&ChildOf>,
    uppers: Query<(), With<Md3SliderUpperThumb>>,
    sliders: Query<(
        &mut Md3SliderState,
        &Children,
        Option<&mut Md3SliderTapAnimation>,
    )>,
    root_a11ys: Query<&mut Md3A11yMeta, (With<Md3SliderState>, Without<Md3SliderUpperThumb>)>,
    thumb_a11ys: Query<&mut Md3A11yMeta, With<Md3SliderUpperThumb>>,
    active_tracks: Query<
        &mut Node,
        (
            With<Md3SliderActiveTrack>,
            Without<Md3SliderState>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    primary_thumbs: Query<
        &mut Node,
        (
            With<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderActiveTrack>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    upper_thumbs: Query<
        &mut Node,
        (
            With<Md3SliderUpperThumb>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderActiveTrack>,
            Without<Md3SliderState>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    secondary_tracks: Query<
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
    ticks: Query<(&Md3SliderTick, &mut BackgroundColor)>,
    bubbles: Query<(&mut Md3SliderValueBubble, &mut Node, &Children), With<Md3SliderValueBubble>>,
    bubble_texts: Query<&mut Text, With<Md3SliderValueBubbleText>>,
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
    commands: Commands,
) {
    apply_semantics_adjustment(
        event.entity,
        SemanticsAdjustment::Step { direction: -1.0 },
        &parents,
        &uppers,
        sliders,
        root_a11ys,
        thumb_a11ys,
        active_tracks,
        primary_thumbs,
        upper_thumbs,
        secondary_tracks,
        ticks,
        bubbles,
        bubble_texts,
        root_nodes,
        theme.as_deref(),
        commands,
    );
}

/// Applies an assistive-technology set-value request.
///
/// The requested numeric value goes through the same clamp/snap/paint/emit
/// path as a step (payloads outside the range clamp, per the state setters).
/// Textual payloads are dropped: a slider is a numeric control.
#[allow(
    clippy::too_many_arguments,
    reason = "observer wiring; each query mirrors one slider facet"
)]
pub(super) fn on_md3_slider_semantics_set_value(
    event: On<SemanticsSetValue>,
    parents: Query<&ChildOf>,
    uppers: Query<(), With<Md3SliderUpperThumb>>,
    sliders: Query<(
        &mut Md3SliderState,
        &Children,
        Option<&mut Md3SliderTapAnimation>,
    )>,
    root_a11ys: Query<&mut Md3A11yMeta, (With<Md3SliderState>, Without<Md3SliderUpperThumb>)>,
    thumb_a11ys: Query<&mut Md3A11yMeta, With<Md3SliderUpperThumb>>,
    active_tracks: Query<
        &mut Node,
        (
            With<Md3SliderActiveTrack>,
            Without<Md3SliderState>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    primary_thumbs: Query<
        &mut Node,
        (
            With<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderActiveTrack>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    upper_thumbs: Query<
        &mut Node,
        (
            With<Md3SliderUpperThumb>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderActiveTrack>,
            Without<Md3SliderState>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    secondary_tracks: Query<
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
    ticks: Query<(&Md3SliderTick, &mut BackgroundColor)>,
    bubbles: Query<(&mut Md3SliderValueBubble, &mut Node, &Children), With<Md3SliderValueBubble>>,
    bubble_texts: Query<&mut Text, With<Md3SliderValueBubbleText>>,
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
    commands: Commands,
) {
    let Some(value) = event.numeric_value else {
        return;
    };
    if !value.is_finite() {
        return;
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the apply path clamps/snaps to the (finite) slider range"
    )]
    let raw = value as f32;
    if !raw.is_finite() {
        return;
    }
    apply_semantics_adjustment(
        event.entity,
        SemanticsAdjustment::Set(raw),
        &parents,
        &uppers,
        sliders,
        root_a11ys,
        thumb_a11ys,
        active_tracks,
        primary_thumbs,
        upper_thumbs,
        secondary_tracks,
        ticks,
        bubbles,
        bubble_texts,
        root_nodes,
        theme.as_deref(),
        commands,
    );
}

/// Resolves a semantics event target to its owning slider and handle.
///
/// Walking up from `target`, passing the upper thumb marks the upper handle
/// (`range_end`); reaching the slider root first (or the root itself) marks
/// the primary handle.
fn resolve_semantics_target(
    target: Entity,
    parents: &Query<&ChildOf>,
    sliders: &Query<(
        &mut Md3SliderState,
        &Children,
        Option<&mut Md3SliderTapAnimation>,
    )>,
    uppers: &Query<(), With<Md3SliderUpperThumb>>,
) -> Option<(Entity, bool)> {
    let mut current = target;
    let mut upper = false;
    loop {
        if uppers.contains(current) {
            upper = true;
        }
        if sliders.contains(current) {
            return Some((current, upper));
        }
        current = parents.get(current).ok()?.parent();
    }
}

/// Applies one semantics adjustment, mirroring the keyboard
/// observers' bracket/paint/bubble sequence for the resolved handle.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "observer wiring; each query mirrors one slider facet, apply step is cohesive"
)]
fn apply_semantics_adjustment(
    target: Entity,
    adjustment: SemanticsAdjustment,
    parents: &Query<&ChildOf>,
    uppers: &Query<(), With<Md3SliderUpperThumb>>,
    mut sliders: Query<(
        &mut Md3SliderState,
        &Children,
        Option<&mut Md3SliderTapAnimation>,
    )>,
    mut root_a11ys: Query<&mut Md3A11yMeta, (With<Md3SliderState>, Without<Md3SliderUpperThumb>)>,
    mut thumb_a11ys: Query<&mut Md3A11yMeta, With<Md3SliderUpperThumb>>,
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
    mut primary_thumbs: Query<
        &mut Node,
        (
            With<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderActiveTrack>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    mut upper_thumbs: Query<
        &mut Node,
        (
            With<Md3SliderUpperThumb>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderActiveTrack>,
            Without<Md3SliderState>,
            Without<Md3SliderValueBubble>,
        ),
    >,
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
    mut ticks: Query<(&Md3SliderTick, &mut BackgroundColor)>,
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
    theme: Option<&Md3Theme>,
    mut commands: Commands,
) {
    let Some((slider, upper)) = resolve_semantics_target(target, parents, &sliders, uppers) else {
        return;
    };
    let Ok((mut state, children, mut tap_animation)) = sliders.get_mut(slider) else {
        return;
    };
    if state.disabled || state.max <= state.min {
        return;
    }
    let current = if upper { state.range_end } else { state.value };
    let raw = match adjustment {
        SemanticsAdjustment::Step { direction } => {
            f32::mul_add(direction, state.semantic_step(), current)
        }
        SemanticsAdjustment::Set(value) => value,
    };
    if !raw.is_finite() {
        return;
    }
    let rtl = theme.is_some_and(|theme| theme.direction.is_rtl());
    let previous = state.value;
    let previous_end = state.range_end;
    commands.trigger(Md3SliderChangeStart {
        entity: slider,
        value: previous,
        range_end: state.kind.is_range().then_some(previous_end),
    });
    let snapped = if upper {
        state.set_range_end(raw)
    } else {
        state.set_value(raw)
    };
    let changed = (snapped - current).abs() > f32::EPSILON;
    if changed {
        if upper {
            // The upper thumb carries its own slider node (spawn); the
            // event target is that thumb, with a child walk as a
            // defensive fallback for descendant targets.
            let thumb_entity = uppers.contains(target).then_some(target).or_else(|| {
                children
                    .iter()
                    .copied()
                    .find(|child| uppers.contains(*child))
            });
            if let Some(thumb_entity) = thumb_entity
                && let Ok(mut thumb_meta) = thumb_a11ys.get_mut(thumb_entity)
            {
                state.write_semantic_value(&mut thumb_meta, state.range_end);
            }
        } else {
            if let Ok(mut root_meta) = root_a11ys.get_mut(slider) {
                state.write_semantic_value(&mut root_meta, state.value);
            }
            commands.entity(slider).insert(SliderValue(state.value));
            if let Some(animation) = tap_animation.as_deref_mut() {
                let fraction = state.normalized_value();
                animation.displayed_fraction = fraction;
                animation.from_fraction = fraction;
                animation.to_fraction = fraction;
                animation.active = false;
            }
        }
        let vertical = matches!(state.orientation, Md3SliderOrientation::Vertical);
        let (root_width, inset) = root_nodes.get(slider).map_or_else(
            |_| {
                (
                    SLIDER_DEFAULT_LENGTH_DP,
                    track_inset(UiRect::ZERO, vertical, SLIDER_DEFAULT_LENGTH_DP),
                )
            },
            |(node, computed)| {
                measured_track_inset(node, computed, vertical, SLIDER_DEFAULT_LENGTH_DP)
            },
        );
        let (active_start, active_span) = slider_active_span(&state);
        let scheme = theme.map(Md3Theme::color_scheme);
        let thumb_fraction = if upper {
            state.normalized_range_end()
        } else {
            state.normalized_value()
        };
        if upper {
            paint_slider_span(
                children,
                vertical,
                active_start,
                active_span,
                thumb_fraction,
                rtl && !vertical,
                inset,
                state.disabled,
                state.generation,
                scheme.as_ref(),
                &mut active_tracks,
                &mut ticks,
                |child, thumb_percent| {
                    if let Ok(mut node) = upper_thumbs.get_mut(child) {
                        if vertical {
                            if node.bottom != thumb_percent {
                                node.bottom = thumb_percent;
                            }
                        } else if node.left != thumb_percent {
                            node.left = thumb_percent;
                        }
                    }
                },
            );
        } else {
            paint_slider_span(
                children,
                vertical,
                active_start,
                active_span,
                thumb_fraction,
                rtl && !vertical,
                inset,
                state.disabled,
                state.generation,
                scheme.as_ref(),
                &mut active_tracks,
                &mut ticks,
                |child, thumb_percent| {
                    if let Ok(mut node) = primary_thumbs.get_mut(child) {
                        if vertical {
                            if node.bottom != thumb_percent {
                                node.bottom = thumb_percent;
                            }
                        } else if node.left != thumb_percent {
                            node.left = thumb_percent;
                        }
                    }
                },
            );
            paint_slider_secondary_track(
                children,
                vertical,
                &state,
                thumb_fraction,
                rtl && !vertical,
                inset,
                scheme.as_ref(),
                &mut secondary_tracks,
            );
        }
        refresh_slider_value_bubble(
            slider,
            children,
            &state,
            thumb_fraction,
            rtl && !vertical,
            if upper { state.range_end } else { state.value },
            state
                .show_value_indicator
                .shows(state.steps.is_some(), true),
            if upper {
                state.label_end.as_deref()
            } else if state.kind.is_range() {
                state.label_start.as_deref()
            } else {
                None
            },
            upper,
            root_width,
            inset,
            &mut bubbles,
            &mut bubble_texts,
        );
        commands.trigger(state.changed_event(slider, true));
    }
    commands.trigger(Md3SliderChangeEnd {
        entity: slider,
        value: state.value,
        range_end: state.kind.is_range().then_some(state.range_end),
    });
}
