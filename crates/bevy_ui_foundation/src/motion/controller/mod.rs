//! ECS `AnimationController`: state, status events, and run drivers.
//!
//! Split for WP-2 (ANIM-03/04/05/06/07). [`state`] owns the public
//! component, its builders, and the per-call run starters
//! (`forward`/`reverse`/`animate_to`/`fling`/`repeat`/`animate_with`).
//!
//! [`runs`] owns the simulation storage the component steps through
//! (timed interpolation, repeat, fling spring, and the external
//! [`AnimationSimulation`] adapter) plus the stepping/finishing logic.

mod runs;
mod state;

pub use runs::AnimationSimulation;
pub use state::{
    AnimationBehavior, AnimationControllerState, AnimationStatus, AnimationStatusChanged,
    FLING_SPRING_MASS, FLING_SPRING_STIFFNESS, FLING_TOLERANCE_DISTANCE,
};
