//! Slider keyboard observers (md-inputs WP-7/SL3+RS1), split from
//! `slider_systems.rs` for the line limit.

use super::slider_bubbles::refresh_slider_value_bubble;
use super::slider_indicator::{measured_track_inset, track_inset};
use super::slider_paint::{paint_slider_secondary_track, paint_slider_span, paint_slider_thumb};
use super::slider_state::{
    Md3SliderActiveTrack, Md3SliderChangeEnd, Md3SliderChangeStart, Md3SliderInactiveTrack,
    Md3SliderOrientation, Md3SliderOverlay, Md3SliderPrimaryThumb, Md3SliderSecondaryTrack,
    Md3SliderState, Md3SliderTapAnimation, Md3SliderTick, Md3SliderUpperThumb,
    Md3SliderValueBubble, Md3SliderValueBubbleText, SLIDER_DEFAULT_LENGTH_DP, slider_active_span,
};
use crate::core::a11y::Md3A11yMeta;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::prelude::Text;
use bevy::ui::{BackgroundColor, ComputedNode, Node, UiRect};
use bevy::ui_widgets::SliderValue;

/// Applies an arrow-key adjustment to the primary handle (WP-7/SL3).
///
/// The native `UiSlider` keeps its step for drag quantization; this
/// observer (registered after it) stops propagation and owns the
/// Flutter keyboard contract: 5 % / `1/divisions` steps on all four
/// arrows (RTL-mirrored horizontally), Home/End bounds, with the
/// `ChangeStart`/`Changed`/`ChangeEnd` bracket the pointer path produces.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "observer wiring; each query mirrors one slider facet, adjustment step is cohesive"
)]
pub(super) fn on_md3_slider_focused_key(
    mut input: On<bevy::input_focus::FocusedInput<bevy::input::keyboard::KeyboardInput>>,
    mut sliders: Query<(
        &mut Md3SliderState,
        &mut Md3A11yMeta,
        &Children,
        Option<&mut Md3SliderTapAnimation>,
    )>,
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
    let event = &input.event().input;
    // Unconditional (T06): held-key repeats and key releases must not step
    // in release builds either (Flutter shortcut actions fire once per
    // press, `slider.dart:647-663`).
    if event.state != bevy::input::ButtonState::Pressed || event.repeat {
        return;
    }
    let entity = input.focused_entity;
    let Ok((mut state, mut a11y, children, mut tap_animation)) = sliders.get_mut(entity) else {
        return;
    };
    if state.disabled {
        return;
    }
    let rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl());
    let Some(target) = state.keyboard_adjust(state.value, event.key_code, rtl) else {
        return;
    };
    input.propagate(false);
    let previous = state.value;
    let previous_end = state.range_end;
    commands.trigger(Md3SliderChangeStart {
        entity,
        value: previous,
        range_end: state.kind.is_range().then_some(previous_end),
    });
    let snapped = state.set_value(target);
    if (snapped - previous).abs() > f32::EPSILON {
        state.write_semantic_value(&mut a11y, state.value);
        commands.entity(entity).insert(SliderValue(state.value));
        let fraction = state.normalized_value();
        if let Some(animation) = tap_animation.as_deref_mut() {
            animation.displayed_fraction = fraction;
            animation.from_fraction = fraction;
            animation.to_fraction = fraction;
            animation.active = false;
        }
        let vertical = matches!(state.orientation, Md3SliderOrientation::Vertical);
        let (root_width, inset) = root_nodes.get(entity).map_or_else(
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
        let scheme = theme.as_deref().map(Md3Theme::color_scheme);
        // T15: keyboard adjustments only arrive while focused, and
        // Flutter resolves the focused 2024 thumb to 2 dp.
        let handle_size = Some(state.handle_size_dp_for_interaction(true));
        let thumb_shape = state.thumb_shape;
        paint_slider_span(
            children,
            vertical,
            active_start,
            active_span,
            fraction,
            rtl && !vertical,
            inset,
            state.disabled,
            state.generation,
            scheme.as_ref(),
            &mut active_tracks,
            &mut ticks,
            |child, thumb_percent| {
                if let Ok(mut node) = thumbs.get_mut(child) {
                    paint_slider_thumb(
                        &mut node,
                        vertical,
                        thumb_percent,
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
            fraction,
            rtl && !vertical,
            inset,
            scheme.as_ref(),
            &mut secondary_tracks,
        );
        refresh_slider_value_bubble(
            entity,
            children,
            &state,
            fraction,
            rtl && !vertical,
            state.value,
            state
                .show_value_indicator
                .shows(state.steps.is_some(), true),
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
        commands.trigger(state.changed_event(entity, true));
    }
    commands.trigger(Md3SliderChangeEnd {
        entity,
        value: state.value,
        range_end: state.kind.is_range().then_some(state.range_end),
    });
}

/// Applies an arrow-key adjustment to the range upper handle (WP-7/RS1).
///
/// The upper thumb is its own tab stop (spawned with `TabIndex(0)` on
/// range sliders); arrows move only `range_end` by the same step
/// contract as the primary handle.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "cohesive upper-thumb keyboard observer; each query mirrors one slider facet"
)]
pub(super) fn on_md3_slider_upper_focused_key(
    mut input: On<bevy::input_focus::FocusedInput<bevy::input::keyboard::KeyboardInput>>,
    parents: Query<&ChildOf>,
    mut sliders: Query<(&mut Md3SliderState, &Children)>,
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
    let event = &input.event().input;
    // Unconditional repeat/release guard, as on the primary handle (T06).
    if event.state != bevy::input::ButtonState::Pressed || event.repeat {
        return;
    }
    let mut current = input.focused_entity;
    let slider = loop {
        if sliders.contains(current) {
            break current;
        }
        let Ok(parent) = parents.get(current) else {
            return;
        };
        current = parent.parent();
    };
    let Ok((mut state, children)) = sliders.get_mut(slider) else {
        return;
    };
    if state.disabled || !state.kind.is_range() {
        return;
    }
    let rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl());
    let Some(target) = state.keyboard_adjust(state.range_end, event.key_code, rtl) else {
        return;
    };
    input.propagate(false);
    let previous_end = state.range_end;
    commands.trigger(Md3SliderChangeStart {
        entity: slider,
        value: state.value,
        range_end: Some(previous_end),
    });
    let snapped = state.set_range_end(target);
    if (snapped - previous_end).abs() > f32::EPSILON {
        if let Ok(mut thumb_a11y) = thumb_a11ys.get_mut(input.focused_entity) {
            state.write_semantic_value(&mut thumb_a11y, state.range_end);
        }
        let range_end_fraction = state.normalized_range_end();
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
        let scheme = theme.as_deref().map(Md3Theme::color_scheme);
        // T15: the focused upper thumb narrows like the primary one.
        let handle_size = Some(state.handle_size_dp_for_interaction(true));
        let thumb_shape = state.thumb_shape;
        paint_slider_span(
            children,
            vertical,
            active_start,
            active_span,
            range_end_fraction,
            rtl && !vertical,
            inset,
            state.disabled,
            state.generation,
            scheme.as_ref(),
            &mut active_tracks,
            &mut ticks,
            |child, thumb_percent| {
                if let Ok(mut node) = upper_thumbs.get_mut(child) {
                    paint_slider_thumb(
                        &mut node,
                        vertical,
                        thumb_percent,
                        handle_size,
                        thumb_shape,
                    );
                }
            },
        );
        refresh_slider_value_bubble(
            slider,
            children,
            &state,
            range_end_fraction,
            rtl && !vertical,
            state.range_end,
            state
                .show_value_indicator
                .shows(state.steps.is_some(), true),
            state.label_end.as_deref(),
            true,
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
        range_end: Some(state.range_end),
    });
}
