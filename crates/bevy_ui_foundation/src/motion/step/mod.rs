//! Facade of the per-domain motion step systems.
//!
//! Each animated primitive family owns one small system in a submodule
//! here (`boxes`, `opacity_visibility`, `cross_fades`, `sizes`,
//! `transforms`, `tweens`, `switchers`, `padding_positioned`, `physical`,
//! `text_styles`, `fade_images`, `controllers`, `transitions`).
//! [`crate::UiFoundationPlugin`] registers
//! them as one `.chain()` in exactly the order listed below, preserving
//! the frame semantics and [`crate::motion::AnimatedPrimitiveCompleted`] emission order
//! of the former single `step_animated_primitives_system`:
//!
//! 1. boxes
//! 2. opacities
//! 3. visibilities
//! 4. cross-fades
//! 5. sizes
//! 6. transforms
//! 7. tweens
//! 8. tween colours
//! 9. heroes
//! 10. switchers
//! 11. paddings
//! 12. positioneds
//! 13. fractionally-sized
//! 14. physical models
//! 15. default text styles
//! 16. fade-in images
//! 17. animation controllers
//! 18. explicit transitions (Fade/Slide/Scale bindings)
//!
//! The former global `Without<>` exclusion matrix is gone: every system
//! queries only its own state component. The few exclusions that remain
//! are local and documented at their query — `FractionallySizedLayer`
//! (the layer `Node` is owned by the fractionally-sized system),
//! `CrossFadeLayer` / switcher layers (layer opacity has a single owner),
//! and the same-component pairs opacity↔visibility (`UiOpacity`) and
//! box↔visibility (the documented exclusive container pair). A new
//! animated primitive adds one submodule + system and one chain entry
//! instead of edits to a central query struct.
//!
//! `UiOpacity` ownership (single writer per entity role):
//!
//! | Entity role | Owning system |
//! |---|---|
//! | `AnimatedOpacityState` node | `step_opacities_system` |
//! | `AnimatedVisibilityState` node (with `AnimatedVisibilityTimed`) | `step_visibilities_system` |
//! | `CrossFadeLayer` layer | `step_cross_fades_system` |
//! | switcher layer | `step_switchers_system` |
//! | `FadeInImageState` image/placeholder entities | `step_fade_images_system` |
//! | `FadeTransition` binding | `step_transitions_system` |
//!
//! `propagate_opacity_system` (display) only reads `UiOpacity`.
//!
//! `TickerMode` gate (WP-26-4/C-L16, muted accrual WP-27-3/ANIM-15):
//! every step system in this facade — and the fractionally-sized
//! step in `PostLayout` — checks [`crate::layout::TickerGate`] on
//! its state entity. A `TickerModeNode { enabled: false }` on the
//! entity or any ancestor (written by hidden `maintain_state`
//! subtrees, hero flights, and overlay occlusion) mutes the entity
//! like a Flutter ticker (`widgets/ticker_provider.dart:42-44`,
//! `scheduler/ticker.dart`): elapsed time keeps accruing into the
//! state (controllers through their `muted_elapsed_secs` buffer,
//! timed curves through `accrue_muted`, springs through their exact
//! analytic step), but nothing is written and no completion/status
//! event fires, and queued status transitions are not drained.
//! Re-enabling therefore jumps to the current wall-clock position —
//! or lands the run outright if the mute outlasted it — instead of
//! resuming a frozen intermediate. The gate runs before
//! reduced-motion handling, so a snap-configured run does not
//! complete (or write) while gated either. Hosts that step a state
//! manually (embedded-controller drivers) bypass the gate by
//! construction — it lives in these ECS systems, not in the state
//! `step` methods — but can accrue through the same `accrue_muted`
//! entry points. `process_hero_flight_requests_system` defers
//! queued flight requests while the registry entity is gated
//! (the pending queue is not drained), so a flight requested under
//! a disabled gate begins on re-enable instead of mounting a
//! frozen shuttle.
//!
//! Adding a primitive therefore needs no edit here beyond a submodule
//! declaration and a re-export below (plus the gate check above).

#![allow(
    clippy::redundant_pub_crate,
    reason = "the `step` module is private to `motion`, so `pub(crate)` on the domain systems and their re-exports here is the narrowest spelling that still lets `UiFoundationPlugin` (crate root) register them via the `pub(crate)` re-exports in `motion`"
)]

mod boxes;
mod controllers;
mod cross_fades;
mod fade_images;
mod opacity_visibility;
mod padding_positioned;
mod physical;
mod sizes;
mod switchers;
mod text_styles;
mod transforms;
mod transitions;
mod tweens;

pub(crate) use boxes::step_boxes_system;
pub(crate) use controllers::step_controllers_system;
pub(crate) use cross_fades::step_cross_fades_system;
pub(crate) use fade_images::step_fade_images_system;
pub(crate) use opacity_visibility::{step_opacities_system, step_visibilities_system};
pub(crate) use padding_positioned::{
    step_fractionally_sized_system, step_paddings_system, step_positioneds_system,
};
pub(crate) use physical::step_physical_system;
pub(crate) use sizes::step_sizes_system;
pub(crate) use switchers::{
    process_hero_flight_requests_system, step_hero_flights_system, step_heroes_system,
    step_switchers_system,
};
pub(crate) use text_styles::step_text_styles_system;
pub(crate) use transforms::step_transforms_system;
pub(crate) use transitions::step_transitions_system;
pub(crate) use tweens::{step_tween_colors_system, step_tweens_system};

use super::animated_box::AnimatedPrimitiveCompleted;
use super::spring::{ReducedMotionStyle, UiMotionConfig};
use crate::layout::TickerGate;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::Time;
use bevy::ui::{UiRect, Val};

/// Extracts `(dt_secs, reduced_motion, style)` for a step system
/// (WP-1, ANIM-02): every motion domain honours the
/// [`ReducedMotionStyle`] — timed curves and controllers via
/// `step_styled`, springs via the documented snap boolean (a spring has
/// no Flutter duration to scale).
///
/// Headless-safe: without a [`Time`] resource the step size is `0.0`, so
/// nothing moves unless [`UiMotionConfig::reduced_motion`] snaps a spring
/// to a newly requested target. Without a [`UiMotionConfig`] resource
/// reduced motion is treated as off (the `Option<Res<_>>` pattern of the
/// other foundation systems) and the style falls back to the
/// [`ReducedMotionStyle::Scale`] default.
pub(super) fn step_timing_styled(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
) -> (f32, bool, ReducedMotionStyle) {
    let dt_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let (reduced_motion, style) = config.map_or_else(
        || (false, ReducedMotionStyle::Scale),
        |config| (config.reduced_motion, config.reduced_motion_style),
    );
    (dt_secs, reduced_motion, style)
}

/// Advances every state in a pure-advance system (no component
/// writes beside the state itself) with `step` and emits
/// [`AnimatedPrimitiveCompleted`] on the completion edge `step`
/// reports. Writing systems (transforms, physical, sizes, …) and
/// queue-draining systems (controllers) stay domain-specific; this
/// helper only replaces the identical advance-and-trigger loop.
/// Entities under a disabled `TickerMode` gate (WP-26-4/C-L16,
/// muted accrual WP-27-3/ANIM-15) accrue elapsed time through
/// `accrue_muted` instead of stepping: no completion event fires
/// while gated, and the resume step jumps to the wall-clock
/// position (reporting completion then, if the mute outlasted the
/// run).
#[allow(
    clippy::too_many_arguments,
    reason = "ECS helper mirroring the step-system parameter set; grouping the timing and gate queries into a throwaway struct would hide the injection points"
)]
pub(super) fn step_simple_system<S>(
    states: &mut Query<(Entity, &mut S)>,
    commands: &mut Commands,
    dt_secs: f32,
    reduced_motion: bool,
    style: ReducedMotionStyle,
    step: fn(&mut S, f32, bool, ReducedMotionStyle) -> bool,
    accrue_muted: fn(&mut S, f32, bool, ReducedMotionStyle),
    ticker_gate: &TickerGate,
) where
    S: bevy::ecs::component::Component<Mutability = bevy::ecs::component::Mutable>,
{
    for (entity, mut state) in states.iter_mut() {
        if !ticker_gate.allows(entity) {
            accrue_muted(&mut state, dt_secs, reduced_motion, style);
            continue;
        }
        if step(&mut state, dt_secs, reduced_motion, style) {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}

/// Writes seeded (pixel) edges of `value` into `target`; `Val::Auto`
/// edges keep the authored value untouched.
pub(super) fn write_seeded_edges(mut target: Mut<'_, UiRect>, value: &UiRect) {
    if value.left != Val::Auto && target.left != value.left {
        target.left = value.left;
    }
    if value.top != Val::Auto && target.top != value.top {
        target.top = value.top;
    }
    if value.right != Val::Auto && target.right != value.right {
        target.right = value.right;
    }
    if value.bottom != Val::Auto && target.bottom != value.bottom {
        target.bottom = value.bottom;
    }
}

// The per-domain systems are registered (chained, in the order documented
// at the top of this module) by `UiFoundationPlugin` in `crate::lib`.
