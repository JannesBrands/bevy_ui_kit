//! Ballistic momentum, programmatic animation, and scroll metrics for `ScrollViewState`.

use super::constants::SCROLL_MOMENTUM_MAX_DT_SECS;
use super::constants::SCROLL_MOMENTUM_STOP_PX_PER_SEC;
use super::constants::SCROLL_MOMENTUM_TOTAL_DT_CAP_SECS;
use super::physics::ScrollAxis;
use super::physics::ScrollDecelerationRate;
use super::physics::ScrollPhysics;
use super::physics_primitives::Tolerance;
use super::policy::BallisticSimulationRequest;
use super::policy::ScrollBallisticOverride;
use super::simulations::BouncingScrollSimulation;
use super::simulations::ClampingScrollSimulation;
use super::simulations::ScrollSpringDescription;
use super::simulations::ScrollSpringSimulation;
use super::state::ScrollAnimation;
use super::state::ScrollAnimationCompletion;
use super::state::ScrollHold;
use super::state::ScrollViewState;
use super::state::sanitize_offset_component as sanitize_animation_component;
use crate::motion::EasingCurve;
use bevy::math::Vec2;

/// One axis step of [`ScrollViewState::advance_momentum`].
///
/// Carries the next position and velocity, plus the overscroll this step
/// rejected past a measured boundary and the velocity it hit the edge at.
///
/// The caller accumulates the overscroll into the pending batch that the
/// sync pass drains as `ScrollNotification::Overscroll`
/// (WP-7/SCROLL-13; S-14: every activity reports its `setPixels`
/// overscroll, not only user deltas).
#[derive(Debug, Clone, Copy, PartialEq)]
struct AxisStep {
    position: f32,
    velocity: f32,
    overscroll: f32,
    overscroll_velocity: f32,
}

impl AxisStep {
    /// A step that keeps `position` and reports no velocity/overscroll.
    const fn still(position: f32) -> Self {
        Self {
            position,
            velocity: 0.0,
            overscroll: 0.0,
            overscroll_velocity: 0.0,
        }
    }

    /// A step to `position` at `velocity` with no rejected overscroll
    /// (bouncing travel reports through the past-edge excess instead).
    const fn moving(position: f32, velocity: f32) -> Self {
        Self {
            position,
            velocity,
            overscroll: 0.0,
            overscroll_velocity: 0.0,
        }
    }
}

impl ScrollViewState {
    /// Advances the ballistic scroll by `dt_secs` and returns the applied delta.
    ///
    /// This is the continuation of a drag fling (wheel input never seeds it).
    /// Each axis is stepped through the simulation of the current
    /// [`Self::physics`] policy, re-anchored at the current offset/velocity
    /// every frame.
    ///
    /// Flutter's simulations are ballistic (their deceleration depends only
    /// on current velocity), so re-anchoring lands on exactly the same
    /// trajectory as one long simulation:
    ///
    /// * [`ScrollPhysics::Clamping`]: [`ClampingScrollSimulation`] (Android
    ///   spline, friction `0.015`), clamped into range; an out-of-range
    ///   offset springs back to the nearest edge instead.
    /// * [`ScrollPhysics::Bouncing`][]: [`BouncingScrollSimulation`]
    ///   (friction `0.135` in range, damped spring past the edge); the offset
    ///   may sit out of range while the spring returns it.
    /// * [`ScrollPhysics::NeverScrollable`]: no movement.
    ///
    /// Fling thresholds follow Flutter's layering: velocities are clamped to
    /// the physics' `maxFlingVelocity` (`8000 px/s`, `64000 px/s` bouncing
    /// fast), and an axis slower than the simulation tolerance velocity
    /// (`20 px/s` at DPR 1.0, `Tolerance.velocity`) does not coast.
    ///
    /// An out-of-range position is the exception: it springs back even from
    /// rest, like Flutter's stationary-release overscroll (through the
    /// exponential rubber-band spring under [`ScrollPhysics::Bouncing`]).
    ///
    /// The drag-recognizer fling gate (`minFlingVelocity`, `50`/`100 px/s`)
    /// is applied where the velocity is seeded (drag end), not here.
    /// [`crate::motion::UiMotionConfig::reduced_motion`] stops immediately
    /// without coasting.
    ///
    /// The spring simulated past an extent is the state's effective spring
    /// (the materialized `spring_override`, else the base physics' spring
    /// for the deceleration rate — SCROLL-01); the stationary rubber-band
    /// spring is exempt, exactly as in Flutter.
    #[must_use]
    pub fn advance_momentum(&mut self, dt_secs: f32, reduced_motion: bool) -> Vec2 {
        self.advance_momentum_with_ballistic_override(dt_secs, reduced_motion, None)
    }

    /// [`Self::advance_momentum`] with an optional per-view ballistic
    /// spring hook.
    ///
    /// [`ScrollBallisticOverride`] is the separate `createBallisticSimulation`
    /// component of SCROLL-01/FEHL-10: when the factory returns a spring for
    /// an axis' current [`BallisticSimulationRequest`], that spring replaces
    /// the state's effective spring for the step (past-extent springs only;
    /// friction legs and the stationary rubber-band spring are untouched).
    ///
    /// The sync pass feeds the root's component here; hosts stepping the
    /// state by hand pass theirs the same way.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "single cohesive ballistic momentum advance across both axes"
    )]
    pub fn advance_momentum_with_ballistic_override(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        ballistic_override: Option<&ScrollBallisticOverride>,
    ) -> Vec2 {
        // `jump_to_without_settling` (WP-6/F-16) keeps the raw offset:
        // no settle/spring advances until a new activity clears the
        // suppression.
        if self.suppress_settle {
            self.scroll_velocity = Vec2::ZERO;
            return Vec2::ZERO;
        }
        if reduced_motion {
            let before = self.offset;
            self.stop_momentum();
            // Reduced motion must not leave a bouncing view stuck past its
            // edge forever: snap straight back into range.
            if self.physics == ScrollPhysics::Bouncing
                && self.has_measured_extents()
                && self.out_of_range()
            {
                self.offset = before.clamp(self.finite_min_offset(), self.finite_max_offset());
            }
            return self.offset - before;
        }

        // Substepping instead of discarding excess frame time (S-26):
        // integrate up to the total cap in `<= MAX_DT` increments, so a
        // long frame advances the ballistic trajectory by (almost) its
        // full duration rather than only the first `0.1 s`.
        let total_dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(SCROLL_MOMENTUM_TOTAL_DT_CAP_SECS)
        } else {
            0.0
        };
        if total_dt <= 0.0 {
            return Vec2::ZERO;
        }
        if !self.scroll_velocity.is_finite() {
            self.stop_momentum();
            return Vec2::ZERO;
        }

        // Flutter clamps fling velocities to the physics' maxFlingVelocity
        // before the ballistic continuation starts.
        self.scroll_velocity = self
            .scroll_velocity
            .clamp_length_max(self.physics.max_fling_velocity(self.deceleration_rate));
        // Momentum takes over from any driven animation, like scroll_by.
        self.animation = None;

        let before = self.offset;
        let min_offset = self.finite_min_offset();
        let max_offset = self.finite_max_offset();
        let (measured_x, measured_y) = (self.axis_measured(true), self.axis_measured(false));
        let mut remaining = total_dt;
        loop {
            if remaining <= 1e-9 {
                break;
            }
            let dt = remaining.min(SCROLL_MOMENTUM_MAX_DT_SECS);
            remaining -= dt;
            // Effective spring per axis: the ballistic factory hook wins
            // over the materialized policy spring (SCROLL-01).
            let fallback_spring = self.effective_spring_description();
            let spring_x = ballistic_spring_for(
                ballistic_override,
                self.offset.x,
                self.scroll_velocity.x,
                min_offset.x,
                max_offset.x,
                fallback_spring,
            );
            let spring_y = ballistic_spring_for(
                ballistic_override,
                self.offset.y,
                self.scroll_velocity.y,
                min_offset.y,
                max_offset.y,
                fallback_spring,
            );
            let step_x = Self::advance_axis(
                self.offset.x,
                self.scroll_velocity.x,
                min_offset.x,
                max_offset.x,
                measured_x,
                self.axis.allows_horizontal(),
                self.physics,
                self.deceleration_rate,
                spring_x,
                dt,
                self.tolerance,
                &mut self.rubber_band_decision[0],
            );
            let step_y = Self::advance_axis(
                self.offset.y,
                self.scroll_velocity.y,
                min_offset.y,
                max_offset.y,
                measured_y,
                self.axis.allows_vertical(),
                self.physics,
                self.deceleration_rate,
                spring_y,
                dt,
                self.tolerance,
                &mut self.rubber_band_decision[1],
            );
            self.offset = Vec2::new(step_x.position, step_y.position);
            self.scroll_velocity = Vec2::new(step_x.velocity, step_y.velocity);
            // Ballistic edge hits report their rejected overscroll (with
            // the hit velocity) like user deltas do (S-14).
            self.accumulate_pending_overscroll(
                Vec2::new(step_x.overscroll, step_y.overscroll),
                Vec2::new(step_x.overscroll_velocity, step_y.overscroll_velocity),
            );
            let next_x = step_x.position;
            let next_y = step_y.position;
            // Re-entering the legal range ends the settle activity: the
            // next overscroll decides its spring afresh (S-15).
            if measured_x && next_x >= min_offset.x && next_x <= max_offset.x {
                self.rubber_band_decision[0] = None;
            }
            if measured_y && next_y >= min_offset.y && next_y <= max_offset.y {
                self.rubber_band_decision[1] = None;
            }
            if self.scroll_velocity == Vec2::ZERO && !self.out_of_range() && !self.is_animating() {
                break;
            }
        }

        let still_out_of_range = self.out_of_range();
        if self.scroll_velocity.length() < SCROLL_MOMENTUM_STOP_PX_PER_SEC && !still_out_of_range {
            self.stop_momentum();
        }
        self.offset - before
    }

    /// One axis of [`Self::advance_momentum`].
    ///
    /// Returns the offset and velocity after `dt` seconds of the physics
    /// policy's ballistic simulation, plus any overscroll the step rejected
    /// past a measured boundary (clamping paths only; bouncing travel
    /// reports through the past-edge excess). Axes that are disabled, too
    /// slow to fling, or untouched keep their offset and report zero
    /// velocity.
    #[allow(
        clippy::too_many_lines,
        reason = "single-axis ballistic simulation step matching Flutter ScrollPhysics"
    )]
    fn advance_axis(
        position: f32,
        velocity: f32,
        min_offset: f32,
        max_offset: f32,
        measured: bool,
        active_axis: bool,
        physics: ScrollPhysics,
        deceleration_rate: ScrollDecelerationRate,
        spring: ScrollSpringDescription,
        dt: f32,
        tolerance: Tolerance,
        rubber_band_decision: &mut Option<bool>,
    ) -> AxisStep {
        if !active_axis || physics == ScrollPhysics::NeverScrollable {
            return AxisStep::still(position);
        }
        let out_of_range = measured && (position < min_offset || position > max_offset);
        // Simulation gate, not the drag-recognizer fling gate: Flutter's
        // ballistic simulations run while |velocity| >= tolerance.velocity
        // (20 px/s at DPR 1.0, scaled by the view's DPR tolerance,
        // S-02); the 50/100 px/s minFlingVelocity gate lives
        // at drag end where the velocity is seeded.
        if velocity.abs() < tolerance.velocity && !out_of_range {
            return AxisStep::still(position);
        }

        // Stationary overscroll release: Flutter swaps the bouncing spring
        // for the exponential rubber-band spring
        // (`isRubberBand = isStationary && position.outOfRange`,
        // `widgets/scroll_physics.dart:882-884`), decided once when the
        // ballistic simulation is created. This state re-anchors every
        // frame, so the decision is taken on the first step of an
        // activity (from the seeded velocity) and stored in
        // `rubber_band_decision` until the axis re-enters the range or a
        // new activity seeds (S-15): a genuine inward fling from
        // overscroll (e.g. 500 px/s at 100 px of overscroll) keeps the
        // normal spring for the whole settle instead of being
        // reclassified as rubber-band mid-flight.
        let rubber_band_active = if physics == ScrollPhysics::Bouncing && out_of_range {
            *rubber_band_decision.get_or_insert_with(|| velocity.abs() < tolerance.velocity)
        } else {
            false
        };
        if rubber_band_active {
            let end = if position < min_offset {
                min_offset
            } else {
                max_offset
            };
            let sim = ScrollSpringSimulation::new(
                ScrollSpringDescription::RUBBER_BAND,
                position,
                end,
                velocity,
            )
            .with_tolerance(tolerance);
            let next = sim.position_at(dt);
            if !next.is_finite() {
                return AxisStep::still(position);
            }
            if sim.is_done_at(dt) {
                return AxisStep::still(end);
            }
            return AxisStep::moving(next, sim.velocity_at(dt));
        }

        if physics == ScrollPhysics::Bouncing && measured {
            // The rate still owns the constant deceleration; the spring
            // comes from the effective/policy resolution above.
            let mut sim = BouncingScrollSimulation::for_deceleration_rate(
                position,
                velocity,
                min_offset,
                max_offset,
                deceleration_rate,
            )
            .with_tolerance(tolerance);
            sim.spring = spring;
            let next = sim.position_at(dt);
            if !next.is_finite() {
                return AxisStep::still(position);
            }
            if sim.is_done_at(dt) {
                // The spring/grease has settled: an overscrolled position
                // snaps exactly onto its edge instead of asymptoting.
                let settled = if out_of_range {
                    if position < min_offset {
                        min_offset
                    } else {
                        max_offset
                    }
                } else {
                    next
                };
                return AxisStep::still(settled);
            }
            return AxisStep::moving(next, sim.velocity_at(dt));
        }

        if out_of_range {
            // ClampingScrollPhysics.createBallisticSimulation: spring back
            // to the violated edge with min(0, velocity) (the violated
            // edge is the minimum past the start, WP-9).
            let end = if position < min_offset {
                min_offset
            } else {
                max_offset
            };
            let sim = ScrollSpringSimulation::new(spring, position, end, velocity.min(0.0))
                .with_tolerance(tolerance);
            let next = sim.position_at(dt);
            if !next.is_finite() {
                return AxisStep::still(position);
            }
            if sim.is_done_at(dt) {
                return AxisStep::still(end);
            }
            // A spring step that is still past the edge reports the
            // overscroll `setPixels` would reject for it this tick, at
            // the spring velocity it is travelling at (S-14).
            let spring_velocity = sim.velocity_at(dt);
            let overscroll = if measured {
                next - next.clamp(min_offset, max_offset)
            } else {
                0.0
            };
            return AxisStep {
                position: next,
                velocity: spring_velocity,
                overscroll,
                overscroll_velocity: spring_velocity,
            };
        }

        // Clamping (and Bouncing before extents are measured, where the
        // legal range is still unknown and offsets must be preserved).
        let sim = ClampingScrollSimulation::new(position, velocity).with_tolerance(tolerance);
        let simulated = sim.position_at(dt);
        if !simulated.is_finite() {
            return AxisStep::still(position);
        }
        let clamped = if measured {
            simulated.clamp(min_offset, max_offset)
        } else {
            simulated
        };
        let blocked = (clamped - simulated).abs() > 0.01;
        let sim_velocity = sim.velocity_at(dt);
        let next_velocity = if blocked || sim.is_done_at(dt) {
            0.0
        } else {
            sim_velocity
        };
        // A blocked step reports the overscroll the clamp rejected, at
        // the (pre-stop) simulation velocity — Flutter's
        // `OverscrollNotification.velocity` for a ballistic edge hit
        // (S-14). The stored coast velocity is zeroed above, exactly as
        // before; only the reported hit velocity survives.
        let (overscroll, overscroll_velocity) = if measured && blocked {
            (simulated - clamped, sim_velocity)
        } else {
            (0.0, 0.0)
        };
        AxisStep {
            position: clamped,
            velocity: next_velocity,
            overscroll,
            overscroll_velocity,
        }
    }

    /// Stops the current scroll activity and returns a handle capturing
    /// its velocity (Flutter `ScrollPosition.hold`).
    ///
    /// The captured [`ScrollHold`] keeps the ballistic velocity
    /// ([`ScrollHold::held_velocity`]) for carried-momentum hosts; the
    /// internal press-hold path feeds it into the next drag. Passing the
    /// hold to [`Self::resume`] does **not** restore the coast (S-18).
    #[must_use]
    pub fn hold(&mut self) -> ScrollHold {
        let hold = ScrollHold {
            velocity: self.scroll_velocity,
        };
        self.stop_momentum();
        self.reset_rubber_band_decision();
        self.animation = None;
        hold
    }

    /// Continues a held scroll activity at velocity zero
    /// (`goBallistic(0)`, Flutter `ScrollHoldController.cancel`,
    /// `widgets/scroll_activity.dart:239-241`; S-18).
    ///
    /// The velocity captured by [`Self::hold`] is deliberately *not*
    /// restored as a fling: it only feeds carried momentum of the next
    /// drag (see [`ScrollHold::held_velocity`]).
    ///
    /// An out-of-range offset settles through the normal ballistic path in
    /// [`super::sync::sync_scroll_views_system`] (rubber-band spring
    /// under [`ScrollPhysics::Bouncing`]); an in-range offset simply
    /// rests (page snapping, if any, still applies).
    pub const fn resume(&mut self, hold: ScrollHold) {
        let _ = hold;
        self.scroll_velocity = Vec2::ZERO;
        self.suppress_settle = false;
        self.reset_rubber_band_decision();
    }

    /// Starts a programmatic animated scroll to `target`
    /// (Flutter `ScrollPosition.animateTo`).
    ///
    /// The offset interpolates from its current value to `target` over
    /// `duration_secs` using `curve`; [`Self::advance_animation`] steps it.
    /// User input ([`Self::scroll_by`]), [`Self::jump_to`] and [`Self::hold`]
    /// cancel the animation.
    ///
    /// The target is **not** pre-clamped (found-scroll-sliver WP-6/S-17).
    /// Under [`ScrollPhysics::Clamping`] the animation aborts early at the
    /// boundary it cannot cross (Flutter's `DrivenScrollActivity` ends when
    /// `setPixels` reports overflow, `widgets/scroll_activity.dart:747-770`),
    /// recording an incomplete completion.
    ///
    /// Under [`ScrollPhysics::Bouncing`] it runs to the out-of-range target
    /// and the settle path springs back.
    ///
    /// A target within [`Tolerance::distance`] of the current offset on every
    /// scroll axis jumps immediately instead of animating (Flutter's
    /// near-equal rule, `scroll_position_with_single_context.dart:177-194`).
    /// A non-positive or non-finite duration also jumps immediately — a
    /// documented deviation from Flutter's `duration > 0` assert
    /// (`scroll_activity.dart:703`).
    ///
    /// Reaching (or aborting) the animation records a one-shot
    /// completion, drained as [`super::state::ScrollAnimationCompleted`]
    /// by [`super::sync::sync_scroll_views_system`] or via
    /// [`Self::take_animation_completion`].
    pub fn animate_to(&mut self, target: Vec2, duration_secs: f32, curve: EasingCurve) {
        // Sanitize per component (non-finite collapses to zero on that
        // axis, like `clamped_offset`) but never clamp into range.
        let target = Vec2::new(
            sanitize_animation_component(target.x),
            sanitize_animation_component(target.y),
        );
        // A programmatic animation replaces any ballistic coast and any
        // settle suppression from `jump_to_without_settling`.
        self.scroll_velocity = Vec2::ZERO;
        self.suppress_settle = false;
        self.anchor_pending = false;
        self.reset_rubber_band_decision();
        // Near-equal jump (Flutter `nearEqual(to, pixels, tolerance.distance)`),
        // per scroll axis; non-scroll axes carry no delta in `diff`.
        let diff = self.axis.mask(target - self.offset);
        let near_equal =
            diff.x.abs() <= self.tolerance.distance && diff.y.abs() <= self.tolerance.distance;
        if near_equal || !duration_secs.is_finite() || duration_secs <= 0.0 {
            self.offset = target;
            self.animation = None;
            self.completed_animation = Some(ScrollAnimationCompletion {
                target,
                completed: true,
            });
            return;
        }
        self.animation = Some(ScrollAnimation {
            from: self.offset,
            target,
            elapsed: 0.0,
            duration: duration_secs,
            curve,
        });
    }

    /// Advances a running [`Self::animate_to`] animation by `dt_secs`.
    ///
    /// Returns the applied offset delta.
    ///
    /// With `reduced_motion` the animation snaps to its end state
    /// immediately, matching the crate-wide accessibility contract.
    /// Reaching the target records the one-shot completion drained by
    /// [`Self::take_animation_completion`]; later calls with no running
    /// animation are no-ops and never re-record it.
    ///
    /// Under [`ScrollPhysics::Clamping`] the animation aborts at the
    /// first interpolated position past a measured boundary (Flutter's
    /// driven activity ends when `setPixels` overflows,
    /// `widgets/scroll_activity.dart:747-770`).
    ///
    /// The offset then lands on the boundary and the completion records
    /// `completed == false` with the reached boundary offset as its target
    /// (WP-6/S-17).
    #[must_use]
    pub fn advance_animation(&mut self, dt_secs: f32, reduced_motion: bool) -> Vec2 {
        let Some(animation) = self.animation else {
            return Vec2::ZERO;
        };
        let before = self.offset;
        if reduced_motion {
            let (final_offset, completed) = self.clamping_end_state(animation.target);
            if !completed {
                // The snap rejected the out-of-range part of the target:
                // report it like a driven boundary abort (S-14), at the
                // zero velocity a same-frame snap travels at.
                self.accumulate_pending_overscroll(animation.target - final_offset, Vec2::ZERO);
            }
            self.offset = final_offset;
            self.animation = None;
            self.completed_animation = Some(ScrollAnimationCompletion {
                target: final_offset,
                completed,
            });
            return self.offset - before;
        }
        // Substep like `advance_momentum` (S-26): a long frame moves the
        // driven animation by up to the total cap instead of discarding
        // everything past `0.1 s`.
        let mut remaining = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(SCROLL_MOMENTUM_TOTAL_DT_CAP_SECS)
        } else {
            0.0
        };
        if remaining <= 0.0 {
            return Vec2::ZERO;
        }
        let mut elapsed = animation.elapsed;
        let mut finished = false;
        let mut aborted = false;
        loop {
            if remaining <= 1e-9 {
                break;
            }
            let dt = remaining.min(SCROLL_MOMENTUM_MAX_DT_SECS);
            remaining -= dt;
            elapsed += dt;
            let progress = (elapsed / animation.duration).clamp(0.0, 1.0);
            let eased = animation.curve.ease(progress);
            let candidate = animation.from.lerp(animation.target, eased);
            let mut end_offset = candidate;
            if self.physics == ScrollPhysics::Clamping {
                let clamped = self.clamped_offset(candidate);
                if self.boundary_clamps(candidate, clamped) {
                    // Driven activity overflow: end at the boundary
                    // instead of running the full duration on the edge.
                    // Report the rejected excess at this substep's driven
                    // velocity (the step delta over `dt`, the curve's
                    // instantaneous rate like Flutter's activity
                    // velocity) before aborting (S-14).
                    let step_velocity = if dt > 0.0 {
                        (candidate - self.offset) / dt
                    } else {
                        Vec2::ZERO
                    };
                    self.accumulate_pending_overscroll(candidate - clamped, step_velocity);
                    end_offset = clamped;
                    aborted = true;
                }
            }
            self.offset = end_offset;
            if aborted {
                break;
            }
            if progress >= 1.0 {
                finished = true;
                break;
            }
        }
        if aborted {
            self.animation = None;
            self.completed_animation = Some(ScrollAnimationCompletion {
                target: self.offset,
                completed: false,
            });
        } else if finished {
            self.offset = animation.target;
            self.animation = None;
            self.completed_animation = Some(ScrollAnimationCompletion {
                target: animation.target,
                completed: true,
            });
        } else {
            self.animation = Some(ScrollAnimation {
                elapsed,
                ..animation
            });
        }
        self.offset - before
    }

    /// Whether clamping `candidate` to `clamped` moved a measured,
    /// scroll-axis component (the driven-activity boundary overflow of
    /// [`Self::advance_animation`]).
    #[allow(
        clippy::float_cmp,
        reason = "`clamped_offset` returns the candidate unchanged when in range, so exact equality is the overflow sentinel"
    )]
    fn boundary_clamps(&self, candidate: Vec2, clamped: Vec2) -> bool {
        (self.axis.allows_horizontal() && self.axis_measured(true) && candidate.x != clamped.x)
            || (self.axis.allows_vertical()
                && self.axis_measured(false)
                && candidate.y != clamped.y)
    }

    /// End state of a clamping-bound animation to `target`: the target
    /// itself when in range (or not clamping physics), otherwise the
    /// clamped boundary offset with `completed == false`.
    fn clamping_end_state(&self, target: Vec2) -> (Vec2, bool) {
        if self.physics != ScrollPhysics::Clamping {
            return (target, true);
        }
        let clamped = self.clamped_offset(target);
        if self.boundary_clamps(target, clamped) {
            (clamped, false)
        } else {
            (target, true)
        }
    }

    /// Cancels a running [`Self::animate_to`] animation.
    pub const fn stop_animation(&mut self) {
        self.animation = None;
    }

    /// Target of the running programmatic animation, if any.
    #[must_use]
    pub fn animation_target(&self) -> Option<Vec2> {
        self.animation.map(|animation| animation.target)
    }

    /// Whether a programmatic animation is currently running.
    #[must_use]
    pub const fn is_animating(&self) -> bool {
        self.animation.is_some()
    }

    /// Drains the one-shot [`ScrollViewState::animate_to`] completion, if any.
    ///
    /// Returns the completed animation's target exactly once (the next call
    /// returns `None`), so hosts stepping the state by hand observe the same
    /// completion that [`super::sync::sync_scroll_views_system`] reports as
    /// [`super::state::ScrollAnimationCompleted`].
    ///
    /// For a clamping boundary abort this is the reached boundary offset;
    /// use the `completed` flag on
    /// [`super::state::ScrollAnimationCompleted`] to distinguish it from
    /// a reached target.
    #[allow(
        clippy::manual_map,
        reason = "`Option::map` is not const-stable; this stays a const fn like before WP-6"
    )]
    pub const fn take_animation_completion(&mut self) -> Option<Vec2> {
        match self.completed_animation.take() {
            Some(done) => Some(done.target),
            None => None,
        }
    }

    /// Drains the completion together with its `completed` flag (the
    /// full record the sync pass reports as
    /// [`super::state::ScrollAnimationCompleted`]).
    pub(super) const fn take_animation_completion_full(
        &mut self,
    ) -> Option<ScrollAnimationCompletion> {
        self.completed_animation.take()
    }

    /// Whether the view is currently scrolling (`isScrollingNotifier`,
    /// `widgets/scroll_position.dart:899`; F-16).
    ///
    /// True while a ballistic coast carries velocity, a programmatic
    /// [`Self::animate_to`] animation runs, or an out-of-range offset
    /// still has to settle. Drag/pan phases live on the view's trackers
    /// ([`super::drag::ScrollDragTracker::is_scrolling`]); the sync
    /// pass combines both for its notifications.
    #[must_use]
    pub fn is_scrolling(&self) -> bool {
        self.scroll_velocity != Vec2::ZERO
            || self.animation.is_some()
            || (self.out_of_range() && !self.suppress_settle)
    }

    /// Content extent before the viewport (`ScrollMetrics.extentBefore`:
    /// `pixels - minScrollExtent`, clamped at zero;
    /// `widgets/scroll_metrics.dart:129` — relative to the legal
    /// minimum since WP-9, so a legal negative offset reports the
    /// distance travelled from the minimum edge).
    #[must_use]
    pub fn extent_before(&self) -> Vec2 {
        (self.offset - self.finite_min_offset()).max(Vec2::ZERO)
    }

    /// Content extent inside the viewport (`ScrollMetrics.extentInside`).
    #[must_use]
    pub fn extent_inside(&self) -> Vec2 {
        let min_offset = self.finite_min_offset();
        let max_offset = self.finite_max_offset();
        let viewport = self.viewport_extent.max(Vec2::ZERO);
        let above = (min_offset - self.offset).clamp(Vec2::ZERO, viewport);
        let below = (self.offset - max_offset).clamp(Vec2::ZERO, viewport);
        (viewport - above - below).max(Vec2::ZERO)
    }

    /// Content extent after the viewport (`ScrollMetrics.extentAfter`).
    #[must_use]
    pub fn extent_after(&self) -> Vec2 {
        (self.finite_max_offset() - self.offset).max(Vec2::ZERO)
    }

    /// Total content extent (`ScrollMetrics.extentTotal`:
    /// `maxScrollExtent - minScrollExtent + viewportDimension`).
    #[must_use]
    pub fn extent_total(&self) -> Vec2 {
        self.finite_max_offset() - self.finite_min_offset() + self.viewport_extent.max(Vec2::ZERO)
    }

    /// Whether the offset sits exactly at the start or end
    /// (`ScrollMetrics.atEdge`): at the legal minimum or maximum
    /// (WP-9; at `0`/max for the default minimum).
    #[must_use]
    pub fn at_edge(&self) -> bool {
        self.offset == self.finite_min_offset() || self.offset == self.finite_max_offset()
    }

    /// Signed past-leading-edge excess of the current offset, per axis
    /// (`ScrollDelta.overscroll` sign convention: negative past the start
    /// edge, zero inside the range and past the trailing edge).
    ///
    /// This is the *absolute* amount a bouncing view currently sits past
    /// its start (`offset - clamped_offset`, negative components only), so a
    /// pull-to-refresh control bound to this view can feed it straight into
    /// its pull state every frame.
    ///
    /// It is zero for clamping policies (their rejected excess never enters
    /// the offset; it travels through
    /// [`ScrollNotification::Overscroll`](super::notifications::ScrollNotification::Overscroll)
    /// instead) and on unmeasured axes.
    #[must_use]
    pub fn leading_overscroll(&self) -> Vec2 {
        self.overscroll_excess().min(Vec2::ZERO)
    }

    /// Signed past-edge excess of the current offset, per axis.
    ///
    /// Companion to [`Self::leading_overscroll`] (WP-8/S-02): negative past
    /// the start edge, positive past the end edge, zero inside the range.
    /// Indicator layers (the WP-14 glow/stretch paint) read both edges from
    /// here instead of deriving the trailing side themselves.
    #[must_use]
    pub fn overscroll_excess(&self) -> Vec2 {
        let escaped = Vec2::new(
            sanitize_animation_component(self.offset.x),
            sanitize_animation_component(self.offset.y),
        );
        escaped - self.clamped_offset(self.offset)
    }

    /// Signed past-trailing-edge excess of the current offset, per
    /// axis (positive components only; mirror of
    /// [`Self::leading_overscroll`], WP-8/S-02).
    #[must_use]
    pub fn trailing_overscroll(&self) -> Vec2 {
        self.overscroll_excess().max(Vec2::ZERO)
    }

    /// Whether the publicly writable offset lies outside the legal range
    /// (`ScrollMetrics.outOfRange`: below `minScrollExtent` or above
    /// `maxScrollExtent`; WP-9).
    #[must_use]
    pub fn out_of_range(&self) -> bool {
        // Only measured axes count (S-30): an unmeasured axis preserves
        // its initial offset, which must not read as overscroll.
        let min_offset = self.finite_min_offset();
        let max_offset = self.finite_max_offset();
        (self.axis_measured(true) && (self.offset.x < min_offset.x || self.offset.x > max_offset.x))
            || (self.axis_measured(false)
                && (self.offset.y < min_offset.y || self.offset.y > max_offset.y))
    }

    /// Whether user input should be accepted right now
    /// (`ScrollPhysics.shouldAcceptUserOffset`).
    #[must_use]
    pub fn should_accept_user_offset(&self) -> bool {
        let min_offset = self.finite_min_offset();
        let max_offset = self.finite_max_offset();
        // Per-axis check (`ScrollPhysics.shouldAcceptUserOffset` is a
        // one-dimensional predicate in Flutter): a vertical view answers
        // from its Y metrics only, so a non-zero X offset on a vertical
        // view whose content fits must not pull the gesture away from the
        // children underneath. The legal minimum rides along (WP-9):
        // a fits-content view whose range is only the negative
        // minimum travel (`min < max`) still accepts.
        let accepts = |pixels: f32, min: f32, max: f32| {
            self.physics
                .should_accept_user_offset(pixels, min, max, self.always_scrollable)
        };
        match self.axis {
            ScrollAxis::Vertical => accepts(self.offset.y, min_offset.y, max_offset.y),
            ScrollAxis::Horizontal => accepts(self.offset.x, min_offset.x, max_offset.x),
            ScrollAxis::Both => {
                accepts(self.offset.x, min_offset.x, max_offset.x)
                    || accepts(self.offset.y, min_offset.y, max_offset.y)
            }
        }
    }

    /// Returns the scrollbar thumb ratio (`0.05..=1.0`) and normalized offset (`0.0..=1.0`).
    ///
    /// For [`ScrollAxis::Both`], the axis with the larger scroll range drives the returned thumb.
    #[must_use]
    pub fn thumb_fraction_and_offset(&self) -> (f32, f32) {
        let max_offset = self.finite_max_offset();
        let axis = if self.axis == ScrollAxis::Both && max_offset.x > max_offset.y {
            ScrollAxis::Horizontal
        } else if self.axis == ScrollAxis::Both {
            ScrollAxis::Vertical
        } else {
            self.axis
        };
        self.thumb_fraction_and_offset_for(axis)
    }

    /// Returns the thumb ratio and normalized offset for one bar axis
    /// (found-scroll-sliver WP-9/S-20: a [`ScrollAxis::Both`] view
    /// spawns one bar per axis, each reading its own metrics here;
    /// for single-axis views `axis` should be the view's own axis).
    ///
    /// Overscroll shrink (WP-9/S-20): while the offset sits past an
    /// edge, the visible inside extent shrinks by the past-edge excess
    /// (`extentInside` in Flutter's scrollbar painter,
    /// `widgets/scrollbar.dart:422-459`), so the thumb gets shorter
    /// the further the content is rubber-banded out; the `0.05` floor
    /// (and the caller's min-thumb clamp) bound the shrink.
    ///
    /// Legacy wrapper over
    /// [`Self::thumb_fraction_and_offset_for_with_min`] with a `5 %`
    /// viewport minimum (and the Flutter default
    /// `minOverscrollLength == minLength`), which reproduces the
    /// historical `clamp(inside / content, 0.05, 1.0)` exactly.
    #[must_use]
    pub fn thumb_fraction_and_offset_for(&self, axis: ScrollAxis) -> (f32, f32) {
        let max_offset = self.finite_max_offset();
        let horizontal = axis == ScrollAxis::Horizontal
            || (axis == ScrollAxis::Both && max_offset.x > max_offset.y);
        let viewport = if horizontal {
            self.viewport_extent.x
        } else {
            self.viewport_extent.y
        };
        self.thumb_fraction_and_offset_for_with_min(axis, viewport * 0.05, None, viewport)
    }

    /// Returns the painted thumb ratio and normalized offset for one
    /// bar axis under Flutter's `_setThumbExtent` formula
    /// (`widgets/scrollbar.dart:422-459`; WP-8/SCROLL-15).
    ///
    /// `min_thumb_length_px` is the regular minimum thumb length
    /// (`minThumbLength`), `min_overscroll_length_px` the overscroll
    /// minimum (`minOverscrollLength`; `None` resolves to the
    /// regular minimum, Flutter's default), and
    /// `traversable_track_length_px` the thumb's travel length
    /// (`viewport - trackPadding - 2 * mainAxisMargin`).
    ///
    /// The fraction is `thumbExtent / traversableTrack`: the
    /// visible-fraction extent is floored at `minOverscrollLength`,
    /// then clamped below by a minimum that is the full
    /// `minThumbLength` in range (or at an edge without overscroll)
    /// and interpolates linearly to `0` over the first `20 %` of
    /// viewport overscroll (the `minOverscrollLength` floor in the
    /// extent itself bounds the shrink, exactly as in Flutter).
    ///
    /// Invalid minima sanitize to `0`/`minThumbLength` like the
    /// visibility resolvers; a non-positive traversable length
    /// falls back to a full thumb (Flutter does not paint then —
    /// callers that paint guard on the length themselves).
    ///
    /// One adaptation: Flutter's visible fraction subtracts the
    /// track padding from both extents; here the caller already
    /// excluded padding via the traversable length, so the ratio
    /// stays the crate's `extentInside / totalContent` convention.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "single-formula port of Flutter _setThumbExtent; splitting would scatter the clamp order"
    )]
    pub fn thumb_fraction_and_offset_for_with_min(
        &self,
        axis: ScrollAxis,
        min_thumb_length_px: f32,
        min_overscroll_length_px: Option<f32>,
        traversable_track_length_px: f32,
    ) -> (f32, f32) {
        let min_offset = self.finite_min_offset();
        let max_offset = self.finite_max_offset();
        let horizontal = axis == ScrollAxis::Horizontal
            || (axis == ScrollAxis::Both && max_offset.x > max_offset.y);
        let (viewport, content, min_scroll, max_scroll, offset) = if horizontal {
            (
                self.viewport_extent.x,
                self.content_extent.x,
                min_offset.x,
                max_offset.x,
                self.offset.x,
            )
        } else {
            (
                self.viewport_extent.y,
                self.content_extent.y,
                min_offset.y,
                max_offset.y,
                self.offset.y,
            )
        };

        // Past-edge excess shrinks the inside extent (only meaningful
        // once that axis is measured; unmeasured axes keep the plain
        // viewport ratio below). Past the *leading* edge means past
        // the legal minimum (WP-9), so a legal negative offset does
        // not shrink the thumb.
        let measured = if horizontal {
            self.axis_measured(true)
        } else {
            self.axis_measured(false)
        };
        let excess = if measured && offset.is_finite() {
            (min_scroll - offset).max(offset - max_scroll).max(0.0)
        } else {
            0.0
        };
        let inside = (viewport - excess).max(0.0);

        // Normalized over the whole legal range (WP-9): identical to
        // `offset / max` at the default minimum.
        let normalized = if offset.is_finite() && max_scroll > min_scroll {
            ((offset - min_scroll) / (max_scroll - min_scroll)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // Not scrollable (or nothing measured): a full thumb, as
        // before. An infinite content extent passes this branch's
        // comparisons and divides to a zero visible fraction below
        // (S-06), where the minima supply the floor.
        if !(content > 0.0
            && viewport > 0.0
            && viewport < content
            && traversable_track_length_px.is_finite())
            || traversable_track_length_px <= 0.0
        {
            return (1.0, normalized);
        }
        let traversable = traversable_track_length_px;

        let sanitize_min = |value: f32| {
            if value.is_finite() && value >= 0.0 {
                value
            } else {
                0.0
            }
        };
        let min_thumb = sanitize_min(min_thumb_length_px);
        let min_overscroll = match min_overscroll_length_px {
            Some(value) if value.is_finite() && value >= 0.0 => value.min(min_thumb),
            _ => min_thumb,
        };

        // Flutter `_setThumbExtent` (`widgets/scrollbar.dart:433-459`):
        // extent first (floored at minOverscrollLength), then the
        // overscroll-interpolated lower clamp.
        let fraction_visible = (inside / content).clamp(0.0, 1.0);
        let thumb_extent = traversable
            .mul_add(fraction_visible, 0.0)
            .max(traversable.min(min_overscroll));
        let fraction_overscrolled = if viewport > 0.0 {
            (1.0 - inside / viewport)
                .clamp(0.0, super::constants::SCROLLBAR_OVERSCROLL_SHRINK_FRACTION)
        } else {
            0.0
        };
        let safe_min_length = min_thumb.min(traversable);
        let interior = offset.is_finite() && offset > min_scroll && offset < max_scroll;
        let new_min_length = if interior {
            safe_min_length
        } else {
            safe_min_length
                * (1.0
                    - fraction_overscrolled
                        / super::constants::SCROLLBAR_OVERSCROLL_SHRINK_FRACTION)
        };
        let thumb_extent = thumb_extent.clamp(new_min_length, traversable);

        (thumb_extent / traversable, normalized)
    }

    // `finite_min_offset`/`finite_max_offset` live in
    // `state_extents.rs` (WP-9): the legal-range helpers are kept
    // together there.
}

/// Resolves one axis' ballistic spring: the factory hook's valid spring
/// when present, else the state's effective (policy/base) spring.
fn ballistic_spring_for(
    ballistic_override: Option<&ScrollBallisticOverride>,
    position: f32,
    velocity: f32,
    min_extent: f32,
    max_extent: f32,
    fallback: ScrollSpringDescription,
) -> ScrollSpringDescription {
    let request = BallisticSimulationRequest {
        position,
        velocity,
        min_extent,
        max_extent,
    };
    ballistic_override
        .and_then(|ballistic| ballistic.spring_for(request))
        .unwrap_or(fallback)
}
