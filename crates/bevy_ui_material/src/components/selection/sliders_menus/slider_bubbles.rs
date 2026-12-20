//! Slider value-indicator bubble advance loop, split from
//! `slider_systems` for the file-size limit.

use super::slider_state::{
    Md3SliderEnableTransition, Md3SliderOverlayState, Md3SliderState, Md3SliderStyleProperties,
    Md3SliderTapAnimation, Md3SliderValueBubble, SLIDER_VALUE_BUBBLE_SECS,
};
use crate::core::interaction::Md3InteractionState;
use crate::foundations::theme::ThemeBackgroundColor;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::With;
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::ui::{BackgroundColor, Display, Node, UiTransform};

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
        &Md3InteractionState,
        &Children,
        Option<&mut Md3SliderTapAnimation>,
        Option<&mut Md3SliderEnableTransition>,
        Option<&mut Md3SliderOverlayState>,
        Option<&Md3SliderStyleProperties>,
    )>,
    dt_secs: f32,
    reduced_motion: bool,
) {
    // The background/binding fields ride along for the caller's live
    // bubble repaint (WP-26-2); this loop owns only the pop easing.
    for (mut bubble, mut node, mut transform, _children, _, _) in bubbles {
        // WP-6/SL4: focus shows the bubble; the 500 ms release hold
        // keeps it briefly after a drag ends.
        if let Ok((_, state, interaction, _, _, _, _, _)) = sliders.get(bubble.slider) {
            if interaction.dragged {
                bubble.hold_remaining = None;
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
                && state
                    .show_value_indicator
                    .shows(state.steps.is_some(), true)
            {
                bubble.visible = true;
                bubble.hold_remaining = None;
            }
        }
        let desired = f32::from(u8::from(bubble.visible));
        if (bubble.target_progress - desired).abs() > f32::EPSILON {
            bubble.from_progress = bubble.progress;
            bubble.target_progress = desired;
            bubble.elapsed = 0.0;
        }
        if reduced_motion || !dt_secs.is_finite() {
            bubble.progress = desired;
            bubble.elapsed = 0.0;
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
