//! Slider value-indicator bubble advance loop, split from
//! `slider_systems` for the file-size limit.

use super::slider_indicator::SliderTrackInset;
use super::slider_state::{
    Md3SliderEnableTransition, Md3SliderOverlayState, Md3SliderState, Md3SliderStyleProperties,
    Md3SliderTapAnimation, Md3SliderValueBubble, Md3SliderValueBubbleText,
    SLIDER_VALUE_BUBBLE_SECS, display_fraction, slider_percent, slider_value_text,
};
use crate::core::interaction::Md3InteractionState;
use crate::foundations::theme::ThemeBackgroundColor;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::With;
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::prelude::Text;
use bevy::ui::{BackgroundColor, Display, Node, UiTransform, Val};

/// Advances every value-indicator bubble: focus/drag visibility, the
/// release hold, and the show/hide easing.
#[allow(
    clippy::too_many_arguments,
    reason = "bubble loop mirrors the bubble/slider query facets of its caller"
)]
pub(super) fn advance_slider_bubbles(
    bubbles: &mut Query<
        (
            &mut Md3SliderValueBubble,
            &mut Node,
            &mut UiTransform,
            &Children,
            &mut BackgroundColor,
            Option<&ThemeBackgroundColor>,
        ),
        With<Md3SliderValueBubble>,
    >,
    sliders: &Query<(
        Entity,
        &Md3SliderState,
        &mut Md3InteractionState,
        &Children,
        Option<&mut Md3SliderTapAnimation>,
        Option<&mut Md3SliderEnableTransition>,
        Option<&mut Md3SliderOverlayState>,
        Option<&Md3SliderStyleProperties>,
        Option<&bevy::picking::hover::PickingInteraction>,
    )>,
    dt_secs: f32,
    reduced_motion: bool,
) {
    // The background/binding fields ride along for the caller's live
    // bubble repaint (WP-26-2); this loop owns only the pop easing.
    for (mut bubble, mut node, mut transform, _children, _, _) in bubbles {
        // WP-6/SL4: focus shows the bubble; the 500 ms release hold
        // keeps it briefly after a drag ends.
        if let Ok((_, state, interaction, _, _, _, _, _, _)) = sliders.get(bubble.slider) {
            if interaction.dragged {
                if bubble.hold_remaining.is_some() {
                    bubble.hold_remaining = None;
                }
            } else if let Some(remaining) = bubble.hold_remaining {
                let remaining = remaining - dt_secs.max(0.0);
                if reduced_motion || remaining <= 0.0 || !dt_secs.is_finite() {
                    bubble.hold_remaining = None;
                    bubble.visible = false;
                } else {
                    bubble.hold_remaining = Some(remaining);
                }
            }
            if interaction.focused
                && !bubble.upper
                && state
                    .show_value_indicator
                    .shows(state.steps.is_some(), true)
            {
                if !bubble.visible {
                    bubble.visible = true;
                }
                if bubble.hold_remaining.is_some() {
                    bubble.hold_remaining = None;
                }
            }
        }
        let desired = f32::from(u8::from(bubble.visible));
        if (bubble.target_progress - desired).abs() > f32::EPSILON {
            bubble.from_progress = bubble.progress;
            bubble.target_progress = desired;
            bubble.elapsed = 0.0;
        }
        if reduced_motion || !dt_secs.is_finite() {
            if bubble.progress.to_bits() != desired.to_bits() {
                bubble.progress = desired;
            }
            if bubble.elapsed != 0.0 {
                bubble.elapsed = 0.0;
            }
        } else if (bubble.progress - desired).abs() > f32::EPSILON {
            bubble.elapsed += dt_secs.max(0.0);
            let t = (bubble.elapsed / SLIDER_VALUE_BUBBLE_SECS).clamp(0.0, 1.0);
            // Show: `fastOutSlowIn`. Hide: the flipped curve, matching
            // `CurvedAnimation`'s default reverse leg.
            let eased = if desired > bubble.from_progress {
                bevy_ui_foundation::EasingCurve::FastOutSlowIn.ease(t)
            } else {
                bevy_ui_foundation::EasingCurve::FastOutSlowIn
                    .try_flipped()
                    .unwrap_or(bevy_ui_foundation::EasingCurve::FastOutSlowIn)
                    .ease(t)
            };
            bubble.progress = if t >= 1.0 {
                desired
            } else {
                f32::mul_add(desired - bubble.from_progress, eased, bubble.from_progress)
            };
        }
        let display = if bubble.progress > 0.0 || desired > 0.0 {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        let scale = Vec2::splat(bubble.progress.clamp(0.0, 1.0));
        if transform.scale != scale {
            transform.scale = scale;
        }
    }
}

/// Shows or hides a slider's value bubbles and refreshes their labels.
///
/// Flutter paints one value indicator per thumb
/// (`range_slider.dart:1979-2092`), so a range slider refreshes both
/// bubbles: the active thumb's from the caller's `position`/`value`/
/// `label_override`, the other thumb's from the state.
#[allow(
    clippy::too_many_arguments,
    reason = "bubble loop mirrors the caller's per-thumb refresh facets"
)]
pub(super) fn refresh_slider_value_bubble(
    slider: Entity,
    children: &Children,
    state: &Md3SliderState,
    position: f32,
    rtl: bool,
    value: f32,
    visible: bool,
    label_override: Option<&str>,
    active_upper: bool,
    root_width_dp: f32,
    inset: SliderTrackInset,
    bubbles: &mut Query<
        (&mut Md3SliderValueBubble, &mut Node, &Children),
        With<Md3SliderValueBubble>,
    >,
    bubble_texts: &mut Query<&mut Text, With<Md3SliderValueBubbleText>>,
) {
    if !state.value_label {
        return;
    }
    for child in children.iter().copied() {
        let Ok((mut bubble, mut node, bubble_children)) = bubbles.get_mut(child) else {
            continue;
        };
        if bubble.slider != slider {
            continue;
        }
        let (bub_position, bub_value, bub_label) = if bubble.upper == active_upper {
            (position, value, label_override)
        } else if bubble.upper {
            (
                state.normalized_range_end(),
                state.range_end,
                state.label_end.as_deref(),
            )
        } else {
            (
                state.normalized_value(),
                state.value,
                state.label_start.as_deref(),
            )
        };
        let text = bub_label.filter(|label| !label.is_empty()).map_or_else(
            || {
                if bubble.upper {
                    slider_value_text(bub_value)
                } else {
                    state
                        .label_text
                        .as_ref()
                        .map_or_else(|| slider_value_text(bub_value), String::from)
                }
            },
            str::to_owned,
        );
        let width = super::slider_indicator::bubble_width(&text, state.generation, 14.0);
        if bubble.visible != visible {
            bubble.visible = visible;
        }
        if visible && bubble.hold_remaining.is_some() {
            bubble.hold_remaining = None;
        }
        // WP-6/SL4: keep the bubble on screen (8 dp edge inset);
        // WP-13/X3: under RTL the centre mirrors first. The clamp runs
        // in track-content coordinates, then maps through the inset.
        let clamped = super::slider_indicator::clamped_bubble_center_fraction(
            display_fraction(bub_position, rtl),
            inset.content_length(root_width_dp),
            width,
        );
        let left = slider_percent(inset.position(clamped));
        if node.left != left {
            node.left = left;
        }
        let bubble_width = Val::Px(width);
        if node.width != bubble_width {
            node.width = bubble_width;
        }
        let half_neg = Val::Px(-width / 2.0);
        if node.margin.left != half_neg {
            node.margin.left = half_neg;
        }
        for text_entity in bubble_children.iter().copied() {
            if let Ok(mut label) = bubble_texts.get_mut(text_entity)
                && label.0 != text
            {
                text.clone_into(&mut label.0);
            }
        }
    }
}
