//! Step systems for animated opacity and visibility.

use crate::core::UiStyle;
use crate::display::UiOpacity;
use crate::layout::TickerGate;
use crate::motion::animated_box::{AnimatedBoxState, AnimatedPrimitiveCompleted};
use crate::motion::cross_fade_size::CrossFadeLayer;
use crate::motion::driver::MotionDriver;
use crate::motion::fractional::FractionallySizedLayer;
use crate::motion::helpers::VISIBILITY_EPSILON;
use crate::motion::opacity_visibility::{
    AnimatedOpacityState, AnimatedVisibilityState, AnimatedVisibilityStyle, AnimatedVisibilityTimed,
};
use crate::motion::spring::UiMotionConfig;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Without;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::Time;
use bevy::ui::{Display, Node};
use std::cmp::Ordering;

/// Advances [`AnimatedOpacityState`] and writes it back into [`UiOpacity`].
///
/// Local exclusions: `Without<AnimatedVisibilityState>` because opacity and
/// visibility both write the same [`UiOpacity`] component (single owner —
/// co-locating both is unsupported), and `Without<CrossFadeLayer>` because
/// a cross-fade layer's opacity belongs to the cross-fade system.
pub(crate) fn step_opacities_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut opacities: Query<
        (Entity, &mut AnimatedOpacityState, &mut UiOpacity),
        (Without<AnimatedVisibilityState>, Without<CrossFadeLayer>),
    >,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    for (entity, mut state, mut opacity) in &mut opacities {
        if !ticker_gate.allows(entity) {
            state.accrue_muted(dt_secs, reduced_motion, style);
            continue;
        }
        let completed = state.step(dt_secs, reduced_motion, style);
        let next = UiStyle::sanitize_opacity(state.value());
        if opacity.0.total_cmp(&next) != Ordering::Equal {
            opacity.0 = next;
        }
        if completed && state.emit_on_end {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}

/// Advances [`AnimatedVisibilityState`] (plus its optional timed override)
/// and writes opacity/display back into [`UiOpacity`] / [`Node`].
///
/// Local exclusions: `Without<AnimatedBoxState>` is the documented exclusive
/// pair (both own the container `Node`), `Without<AnimatedOpacityState>`
/// keeps a single owner for [`UiOpacity`], `Without<CrossFadeLayer>` leaves
/// layer opacity to the cross-fade system, and `Without<
/// FractionallySizedLayer>` leaves layer `Node`s to the fractionally-sized
/// system.
pub(crate) fn step_visibilities_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut visibilities: Query<
        (
            Entity,
            &mut AnimatedVisibilityState,
            &mut UiOpacity,
            &mut Node,
            Option<&AnimatedVisibilityStyle>,
            Option<&mut AnimatedVisibilityTimed>,
        ),
        (
            Without<AnimatedBoxState>,
            Without<AnimatedOpacityState>,
            Without<CrossFadeLayer>,
            Without<FractionallySizedLayer>,
        ),
    >,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, motion_style) = super::step_timing_styled(time, config);
    for (entity, mut state, mut opacity, mut node, style, mut timed) in &mut visibilities {
        // Muted accrual (WP-27-3/ANIM-15): the progress spring and
        // the timed fade keep advancing internally below (including
        // fade starts on a visibility flip, which are state, not
        // writes), but every component write and the completion
        // event are suppressed until re-enabled.
        let gated = !ticker_gate.allows(entity);
        let _ = state.progress.step(dt_secs, reduced_motion);
        // Builder timed config: start a fade on the frame the logical
        // visibility flips away from the tracked state.
        if let Some(timed_ref) = timed.as_mut()
            && let MotionDriver::Timed {
                duration_secs,
                curve,
            } = timed_ref.driver
        {
            match timed_ref.tracked_visible {
                None => timed_ref.tracked_visible = Some(state.visible),
                Some(tracked) if tracked != state.visible => {
                    let current = timed_ref.value().unwrap_or(state.progress.value);
                    timed_ref.set_visible(state.visible, current, duration_secs, curve);
                }
                Some(_) => {}
            }
        }
        if gated {
            if let Some(timed) = timed.as_mut() {
                timed.accrue_muted(dt_secs, reduced_motion, motion_style);
            }
            continue;
        }
        let mut completed = false;
        let progress = match timed.as_mut() {
            Some(timed) => {
                completed = timed.step(dt_secs, reduced_motion, motion_style);
                timed.value().unwrap_or(state.progress.value)
            }
            None => state.progress.value,
        };
        let base_opacity = style.map_or(1.0, |style| UiStyle::sanitize_opacity(style.base_opacity));
        let next = UiStyle::sanitize_opacity(progress * base_opacity);
        if opacity.0.total_cmp(&next) != Ordering::Equal {
            opacity.0 = next;
        }

        let collapsed = !state.visible && progress <= VISIBILITY_EPSILON;
        let next_display = if collapsed {
            Display::None
        } else {
            state.visible_display
        };
        if node.display != next_display {
            node.display = next_display;
        }
        let emits_on_end = timed.as_ref().is_none_or(|timed| timed.emit_on_end);
        if completed && emits_on_end {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}
