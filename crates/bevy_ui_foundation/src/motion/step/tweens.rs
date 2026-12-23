//! Step systems for tween and tween-colour animations.

use crate::layout::TickerGate;
use crate::motion::spring::UiMotionConfig;
use crate::motion::tween_animation::{TweenAnimationState, TweenColorAnimationState};
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::Time;

/// Advances [`TweenAnimationState`] values (gated by the shared
/// `TickerMode` check in `step_simple_system`, WP-26-4/C-L16).
pub(crate) fn step_tweens_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut tweens: Query<(Entity, &mut TweenAnimationState)>,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    super::step_simple_system(
        &mut tweens,
        &mut commands,
        dt_secs,
        reduced_motion,
        style,
        TweenAnimationState::step,
        TweenAnimationState::accrue_muted,
        &ticker_gate,
    );
}

/// Advances [`TweenColorAnimationState`] values (same `TickerMode`
/// gate as [`step_tweens_system`]).
pub(crate) fn step_tween_colors_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut tween_colors: Query<(Entity, &mut TweenColorAnimationState)>,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    super::step_simple_system(
        &mut tween_colors,
        &mut commands,
        dt_secs,
        reduced_motion,
        style,
        TweenColorAnimationState::step,
        TweenColorAnimationState::accrue_muted,
        &ticker_gate,
    );
}
