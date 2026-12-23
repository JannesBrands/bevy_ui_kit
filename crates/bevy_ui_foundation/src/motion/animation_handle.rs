//! Explicitly driven animation handles and transition bindings.
//!
//! This is Flutter's `Animation<T>` + `Tween.animate(controller)` view plus
//! the `FadeTransition` / `SlideTransition` / `ScaleTransition` widgets
//! (`widgets/transitions.dart:190,350,588`).
//!
//! Unlike the implicit `Animated*` widgets, which own their target and
//! duration, an [`AnimationValue<T>`] is an externally driven handle. It
//! either mirrors a co-located-in-spirit [`AnimationControllerState`] on
//! another entity through a `begin..end` interpolation (Flutter's
//! `Tween(begin, end).animate(controller)`), or holds a value a host
//! system writes directly ([`AnimationValue::manual`]).
//!
//! The [`FadeTransition`] / [`SlideTransition`] / [`ScaleTransition`]
//! components bind such a handle onto a node's `UiOpacity` / `UiTransform`.
//! `UiFoundationPlugin` advances the bindings, while the generic
//! [`AnimationValue`] stepper is registered by the host per type via
//! [`register_animation_value_system`] (there is no auto-generic
//! registration in the plugin).
//!
//! ```ignore
//! // Controller entity drives the timing (duration, curve, status);
//! // the handle entity carries the typed value; the node fades.
//! let controller = commands.spawn(AnimationControllerState::new(0.3)).id();
//! let opacity = commands
//!     .spawn(AnimationValue::new(0.0, 1.0, controller))
//!     .id();
//! commands.spawn((FadeTransition::new(opacity), UiOpacity(1.0), Node::default()));
//! register_animation_value_system::<f32>(&mut app);
//! ```

use super::controller::{AnimationControllerState, AnimationStatus, AnimationStatusChanged};
use super::curve::EasingCurve;
use crate::layout::TickerGate;
use crate::numeric::lerp;
use bevy::app::{App, Update};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Commands, Local, ParamSet, Query};
use bevy::math::Vec2;
use std::cmp::Ordering;
use std::collections::HashMap;

/// Interpolation required to drive an [`AnimationValue<T>`] from a
/// controller's scalar progress.
///
/// Implementations must return `self` at `t = 0.0` (and for a non-finite
/// `t`) and `other` at `t = 1.0` exactly, mirroring the endpoint guard of
/// Flutter's `Tween.transform`
/// (`animation/tween.dart:362-369`, also used by
/// [`crate::motion::Tween::transform`]).
///
/// Values outside `0.0..=1.0` extrapolate, as in Flutter. Implemented for
/// `f32` and [`Vec2`] — the value types the transition bindings consume.
/// Hosts with their own value type implement it for their type (the same
/// opt-in pattern as [`crate::motion::Animatable`]).
pub trait AnimationInterpolate: Clone + PartialEq + Send + Sync + 'static {
    /// Returns the value at progress `t` between `self` (`t = 0.0`) and
    /// `other` (`t = 1.0`).
    #[must_use]
    fn interpolate(&self, other: &Self, t: f32) -> Self;
}

impl AnimationInterpolate for f32 {
    fn interpolate(&self, other: &Self, t: f32) -> Self {
        if !t.is_finite() || t.total_cmp(&0.0) == Ordering::Equal {
            return *self;
        }
        if t.total_cmp(&1.0) == Ordering::Equal {
            return *other;
        }
        lerp(*self, *other, t)
    }
}

impl AnimationInterpolate for Vec2 {
    fn interpolate(&self, other: &Self, t: f32) -> Self {
        if !t.is_finite() || t.total_cmp(&0.0) == Ordering::Equal {
            return *self;
        }
        if t.total_cmp(&1.0) == Ordering::Equal {
            return *other;
        }
        self.lerp(*other, t)
    }
}

/// Externally driven `Animation<T>` handle.
///
/// It pairs a typed `value` with its lifecycle `status` (Flutter's
/// `Animation<T>.value` / `.status`, `animation/animation.dart:24-96`).
///
/// Two drive modes:
///
/// * **Controller-bound** ([`Self::new`]): the handle mirrors the
///   [`AnimationControllerState`] on `source`, mapping the controller's
///   eased scalar value through `begin..end` every step.
///
///   This is the ECS reading of
///   `Tween(begin: begin, end: end).animate(controller)`
///   (`animation/tween.dart:340-360`). Pair it with a `0.0..=1.0`
///   controller: the controller owns duration, curve, proportional
///   retargets, muting and status, so all of it carries over. A muted
///   source freezes the handle and defers its status events, exactly as
///   the controller defers its own.
/// * **Manual** ([`Self::manual`]): no source; host systems write
///   [`Self::value`] / [`Self::status`] directly. The registered stepper
///   only flushes pending status changes as [`AnimationStatusChanged`]
///   events on the handle entity.
///
/// In bound mode a manual `value` write is overwritten by the next sync
/// while the source entity exists. If the source is despawned the handle
/// keeps its last value/status (removal stops updates) and behaves as
/// manual from then on.
///
/// Status transitions are reported through [`AnimationStatusChanged`]
/// with this handle's entity, on top of the controller's own event on the
/// source entity.
///
/// A handle created through [`Self::curved`] additionally applies a curve
/// transform to the controller scalar before interpolating (Flutter's
/// `CurvedAnimation`, WP-2/ANIM-03).
///
/// The controller stays linear and the curve lives on this binding, which
/// is exactly how Flutter separates `AnimationController` from
/// `CurvedAnimation` (`animation/animations.dart:383-465`). Plain handles
/// keep the previous direct mapping.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct AnimationValue<T> {
    /// Current typed value (Flutter's `Animation.value`).
    pub value: T,
    /// Current lifecycle status (Flutter's `Animation.status`).
    pub status: AnimationStatus,
    /// Controller entity mirrored in bound mode; `None` when manual.
    source: Option<Entity>,
    /// Interpolation start for bound mode.
    begin: T,
    /// Interpolation end for bound mode.
    end: T,
    /// Status last reported through [`AnimationStatusChanged`].
    last_reported_status: AnimationStatus,
    /// Forward curve of a curved handle (`None` for plain handles).
    curve: Option<EasingCurve>,
    /// Reverse curve of a curved handle (`None` reuses `curve`).
    reverse_curve: Option<EasingCurve>,
    /// Direction the active curve was selected in; reset at the
    /// timeline endpoints like Flutter's `_curveDirection`
    /// (`animation/animations.dart:415-431`).
    curve_direction: Option<AnimationStatus>,
}

impl<T: AnimationInterpolate> AnimationValue<T> {
    /// Creates a controller-bound handle mapping the source controller's
    /// value from `begin` (`value = 0.0`) to `end` (`value = 1.0`).
    ///
    /// The handle starts settled at `begin` in
    /// [`AnimationStatus::Dismissed`]; the first sync after the
    /// controller moves (or if it is already completed) updates value
    /// and status and reports the net change.
    #[must_use]
    pub fn new(begin: T, end: T, controller: Entity) -> Self {
        Self {
            value: begin.clone(),
            status: AnimationStatus::Dismissed,
            source: Some(controller),
            begin,
            end,
            last_reported_status: AnimationStatus::Dismissed,
            curve: None,
            reverse_curve: None,
            curve_direction: None,
        }
    }

    /// Creates a manually driven handle settled at `value`
    /// ([`AnimationStatus::Dismissed`], no source controller).
    #[must_use]
    pub fn manual(value: T) -> Self {
        Self {
            value: value.clone(),
            status: AnimationStatus::Dismissed,
            source: None,
            begin: value.clone(),
            end: value,
            last_reported_status: AnimationStatus::Dismissed,
            curve: None,
            reverse_curve: None,
            curve_direction: None,
        }
    }

    /// The controller entity this handle mirrors, or `None` when manual.
    #[must_use]
    pub const fn source(&self) -> Option<Entity> {
        self.source
    }

    /// Interpolation start of a bound handle (`value` itself when manual).
    #[must_use]
    pub const fn begin(&self) -> &T {
        &self.begin
    }

    /// Interpolation end of a bound handle (`value` itself when manual).
    #[must_use]
    pub const fn end(&self) -> &T {
        &self.end
    }

    /// The forward curve transform of a curved handle created via
    /// [`Self::set_curve_transform`], or `None` for a plain handle.
    #[must_use]
    pub const fn curve(&self) -> Option<EasingCurve> {
        self.curve
    }

    /// The reverse curve transform of a curved handle, if set
    /// (`None` reuses the forward curve in both directions).
    #[must_use]
    pub const fn reverse_curve(&self) -> Option<EasingCurve> {
        self.reverse_curve
    }

    /// Turns this handle into a curved binding (Flutter's
    /// `CurvedAnimation` over its parent, `animation/animations.dart:383-465`).
    ///
    /// The source controller's scalar is eased with `curve` (or
    /// `reverse_curve` while the run's direction is reverse; `None`
    /// reuses `curve`) before the `begin..end` interpolation.
    ///
    /// The direction is sticky until an endpoint, exactly like Flutter's
    /// `_curveDirection` (`:415-431`), so reversing mid-run does not
    /// jump the curve.
    pub const fn set_curve_transform(
        &mut self,
        curve: EasingCurve,
        reverse_curve: Option<EasingCurve>,
    ) {
        self.curve = Some(curve);
        self.reverse_curve = reverse_curve;
    }

    /// Writes the value directly (the manual-drive entry point; in bound
    /// mode the next sync from a live source overwrites it).
    pub fn set_value(&mut self, value: T) {
        self.value = value;
    }

    /// Writes the status directly; the next stepper pass reports the
    /// change as [`AnimationStatusChanged`] on this handle's entity.
    pub const fn set_status(&mut self, status: AnimationStatus) {
        self.status = status;
    }

    /// Syncs from `source_state` (a snapshot of the source controller's
    /// current state, `None` when manual or the source entity is gone)
    /// and returns the pending `(previous, current)` status transition
    /// for the stepper to emit, or `None` when nothing changed.
    ///
    /// A muted source freezes value and status and reports nothing,
    /// mirroring the controller's own deferred reporting
    /// (`animation/animation_controller.dart:925-934`).
    fn sync(
        &mut self,
        source_state: Option<ControllerSync>,
    ) -> Option<(AnimationStatus, AnimationStatus)> {
        if let Some(controller) = source_state {
            if controller.muted {
                return None;
            }
            self.status = controller.status;
            // Flutter `_updateCurveDirection`
            // (`animation/animations.dart:425-427`): while animating
            // the direction sticks to the first one seen; at an
            // endpoint it resets, so the next run re-selects.
            if self.status.is_animating() {
                self.curve_direction.get_or_insert(self.status);
            } else {
                self.curve_direction = None;
            }
            let t = self.curve_transform(controller.value, controller.status);
            self.value = self.begin.interpolate(&self.end, t);
        }
        let previous = self.last_reported_status;
        if previous == self.status {
            return None;
        }
        self.last_reported_status = self.status;
        Some((previous, self.status))
    }

    /// Applies this handle's curve transform to the controller scalar.
    ///
    /// This is Flutter's `CurvedAnimation.value`
    /// (`animation/animations.dart:429-465`). Plain handles pass the scalar
    /// through; curved handles ease it with the forward curve unless the
    /// sticky direction is reverse and a reverse curve is set.
    ///
    /// The endpoints `0.0`/`1.0` pass through untransformed, as Flutter
    /// returns `t` there after asserting the curve's own endpoints
    /// (`:448-463`).
    fn curve_transform(&self, t: f32, status: AnimationStatus) -> f32 {
        let Some(curve) = self.curve else {
            return t;
        };
        if t.total_cmp(&0.0) == Ordering::Equal || t.total_cmp(&1.0) == Ordering::Equal {
            return t;
        }
        let use_forward = self.reverse_curve.is_none()
            || self.curve_direction.unwrap_or(status) != AnimationStatus::Reverse;
        let active = if use_forward {
            curve
        } else {
            self.reverse_curve.unwrap_or(curve)
        };
        active.ease(t)
    }
}

impl AnimationValue<f32> {
    /// Creates a curved scalar handle (Flutter's `CurvedAnimation`
    /// over a linear controller, `animation/animations.dart:383-465`).
    ///
    /// The source controller runs linear and this binding eases its value
    /// with `curve` (and `reverse_curve` in reverse), then maps through
    /// `begin..end` — the canonical WP-2/ANIM-03 replacement for the
    /// controller's deprecated curve fields.
    #[must_use]
    pub fn curved(
        begin: f32,
        end: f32,
        controller: Entity,
        curve: EasingCurve,
        reverse_curve: Option<EasingCurve>,
    ) -> Self {
        let mut handle = Self::new(begin, end, controller);
        handle.set_curve_transform(curve, reverse_curve);
        handle
    }
}

/// Flutter's `CurvedAnimation` binding as an [`AnimationValue<f32>`].
///
/// Create with [`AnimationValue::curved`], register the `f32` stepper
/// as usual, and bind it to nodes through
/// [`FadeTransition`]/[`ScaleTransition`].
pub type CurvedAnimation = AnimationValue<f32>;

/// Snapshot of the source-controller data a bound [`AnimationValue`]
/// syncs from (value/status/muted), taken so the stepper system can
/// read every controller first and then write every handle without
/// holding two query borrows at once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControllerSync {
    /// Source controller's current eased value.
    value: f32,
    /// Source controller's current status.
    status: AnimationStatus,
    /// Source controller's muted flag.
    muted: bool,
}

impl From<&AnimationControllerState> for ControllerSync {
    fn from(controller: &AnimationControllerState) -> Self {
        Self {
            value: controller.value(),
            status: controller.status(),
            muted: controller.muted,
        }
    }
}

/// Advances every [`AnimationValue<T>`] from its source controller (when
/// bound and alive) and emits [`AnimationStatusChanged`] on the handle
/// entity for each flushed status transition.
///
/// Register per value type through [`register_animation_value_system`]
/// (or add this system directly): `UiFoundationPlugin` deliberately
/// registers no generic stepper. Ordering against the controller step
/// system is the host's concern; in the worst case a freshly stepped
/// controller value is picked up one frame later.
///
/// `TickerMode` gate (WP-26-4/C-L16, muted accrual WP-27-3/ANIM-15): a
/// handle under a disabled gate is not synced — no value write and no
/// status event. There is no accrual of its own to lose: on re-enable it
/// syncs to the source controller's current (wall-clock) value, which
/// itself accrued through the gated controller step's muted buffer.
///
/// Handles whose source controller sits under a disabled gate therefore
/// stay at their last synced value while gated and jump with the
/// controller on resume, even when the handle entity itself is enabled. A
/// gated handle over an enabled controller likewise catches up in one
/// sync.
#[allow(
    clippy::implicit_hasher,
    reason = "the Local HashMap is system-private scratch state, not a caller-facing hasher-generic API"
)]
pub fn step_animation_values_system<T: AnimationInterpolate>(
    mut commands: Commands,
    mut queries: ParamSet<(
        Query<(Entity, &mut AnimationValue<T>)>,
        Query<(Entity, &AnimationControllerState)>,
    )>,
    mut sources: Local<HashMap<Entity, ControllerSync>>,
    ticker_gate: TickerGate,
) {
    // Reused `Local` snapshot per frame instead of a fresh `Vec` +
    // linear scan per handle.
    sources.clear();
    for (source, controller) in queries.p1().iter() {
        sources.insert(source, ControllerSync::from(controller));
    }
    for (entity, mut handle) in queries.p0().iter_mut() {
        if !ticker_gate.allows(entity) {
            continue;
        }
        let source_state = handle
            .source()
            .and_then(|source| sources.get(&source).copied());
        if let Some((previous_status, status)) = handle.sync(source_state) {
            commands.trigger(AnimationStatusChanged {
                entity,
                previous_status,
                status,
            });
        }
    }
}

/// Registers [`step_animation_values_system::<T>`] in [`Update`].
///
/// Hosts call this once per animated value type they bind (for example
/// `register_animation_value_system::<f32>(&mut app)` for
/// [`FadeTransition`]/[`ScaleTransition`] and
/// `register_animation_value_system::<Vec2>(&mut app)` for
/// [`SlideTransition`]); the plugin registers no generic stepper.
pub fn register_animation_value_system<T: AnimationInterpolate>(app: &mut App) -> &mut App {
    app.add_systems(Update, step_animation_values_system::<T>)
}

/// Binding component mirroring Flutter's `FadeTransition`
/// (`widgets/transitions.dart:588-639`).
///
/// Every frame, the [`AnimationValue<f32>`] on `animation` is written
/// into this node's [`crate::display::UiOpacity`] (clamped into
/// `0.0..=1.0`, as `RenderAnimatedOpacity` clamps painted opacity).
///
/// `UiOpacity` has a single owner per node: do not co-locate with
/// `AnimatedOpacityState` / `AnimatedVisibilityState` / cross-fade
/// layers (the binding step excludes them, mirroring
/// `step_opacities_system`). Removing this component (or the handle
/// entity) stops the writes, leaving the last opacity in place.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FadeTransition {
    /// Entity carrying the driving [`AnimationValue<f32>`]
    /// (Flutter's `FadeTransition.opacity`).
    pub animation: Entity,
}

impl FadeTransition {
    /// Binds this node to the `f32` animation handle `animation`.
    #[must_use]
    pub const fn new(animation: Entity) -> Self {
        Self { animation }
    }
}

/// Binding component mirroring Flutter's `SlideTransition`
/// (`widgets/transitions.dart:190-245`).
///
/// Every frame, the [`AnimationValue<Vec2>`] on `animation` is written
/// as the fractional translation of this node's `UiTransform` —
/// `(dx, dy)` shifts the node by `width * dx` / `height * dy`, exactly
/// like Flutter's `FractionalTranslation` translation and the
/// foundation's `AnimatedSlide` offset.
///
/// The translation field is shared with `AnimatedSlide`: do not
/// co-locate both on one node. Removing this component (or the handle
/// entity) stops the writes, leaving the last translation in place.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SlideTransition {
    /// Entity carrying the driving [`AnimationValue<Vec2>`]
    /// (Flutter's `SlideTransition.position`).
    pub animation: Entity,
}

impl SlideTransition {
    /// Binds this node to the `Vec2` animation handle `animation`.
    #[must_use]
    pub const fn new(animation: Entity) -> Self {
        Self { animation }
    }
}

/// Binding component mirroring Flutter's `ScaleTransition`
/// (`widgets/transitions.dart:350-370`).
///
/// Every frame, the [`AnimationValue<f32>`] on `animation` scales this
/// node's `UiTransform` uniformly — value `v` paints the child `v`
/// times its normal size (`Matrix4.diagonal3Values(v, v, 1.0)`).
///
/// The scale field is shared with `AnimatedScale`: do not co-locate
/// both on one node. Removing this component (or the handle entity)
/// stops the writes, leaving the last scale in place.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScaleTransition {
    /// Entity carrying the driving [`AnimationValue<f32>`]
    /// (Flutter's `ScaleTransition.scale`).
    pub animation: Entity,
}

impl ScaleTransition {
    /// Binds this node to the `f32` animation handle `animation`.
    #[must_use]
    pub const fn new(animation: Entity) -> Self {
        Self { animation }
    }
}

#[cfg(test)]
mod tests {
    use super::{AnimationInterpolate, AnimationValue, ControllerSync};
    use crate::motion::controller::{AnimationControllerState, AnimationStatus};
    use crate::motion::curve::EasingCurve;
    use crate::motion::spring::ReducedMotionStyle;
    use bevy::ecs::entity::Entity;
    use bevy::math::Vec2;

    #[test]
    fn interpolate_endpoints_are_exact_and_non_finite_holds_begin() {
        // Flutter's Tween.transform guard (animation/tween.dart:362-369).
        assert_eq!(0.25_f32.interpolate(&0.75, 0.0), 0.25);
        assert_eq!(0.25_f32.interpolate(&0.75, 1.0), 0.75);
        assert_eq!(0.25_f32.interpolate(&0.75, f32::NAN), 0.25);
        assert!((1.0_f32.interpolate(&3.0, 0.25) - 1.5).abs() < 1e-6);

        let begin = Vec2::new(1.0, -2.0);
        let end = Vec2::new(3.0, 2.0);
        assert_eq!(begin.interpolate(&end, 0.0), begin);
        assert_eq!(begin.interpolate(&end, 1.0), end);
        assert_eq!(begin.interpolate(&end, f32::INFINITY), begin);
        assert_eq!(begin.interpolate(&end, 0.5), Vec2::new(2.0, 0.0));
    }

    #[test]
    fn bound_handle_follows_controller_value_and_status() {
        // Canonical per-call curve (WP-2/ANIM-03) instead of the
        // deprecated controller curve field.
        let mut controller = AnimationControllerState::new(1.0);
        controller.animate_to_with(1.0, 1.0, EasingCurve::Decelerate);
        // Decelerate(0.5) = 0.75 exactly (animation/curves.dart).
        let _ = controller.step(0.5, false, ReducedMotionStyle::Snap);

        let mut handle = AnimationValue::new(10.0, 20.0, Entity::PLACEHOLDER);
        assert_eq!(handle.value, 10.0);
        assert_eq!(handle.status, AnimationStatus::Dismissed);

        let change = handle.sync(Some(ControllerSync::from(&controller)));
        assert_eq!(handle.status, AnimationStatus::Forward);
        assert!((handle.value - 17.5).abs() < 1e-6, "got {}", handle.value);
        assert_eq!(
            change,
            Some((AnimationStatus::Dismissed, AnimationStatus::Forward))
        );
        // No second report without a further status change.
        assert_eq!(handle.sync(Some(ControllerSync::from(&controller))), None);

        // Landing exactly on the duration still reports forward
        // (strict `t > duration` completion, WP-2); one more frame
        // overshoots and completes.
        let _ = controller.step(0.5, false, ReducedMotionStyle::Snap);
        let _ = controller.step(0.01, false, ReducedMotionStyle::Snap);
        let change = handle.sync(Some(ControllerSync::from(&controller)));
        assert_eq!(handle.value, 20.0);
        assert_eq!(
            change,
            Some((AnimationStatus::Forward, AnimationStatus::Completed))
        );
    }

    #[test]
    fn muted_source_freezes_handle_and_defers_status() {
        let mut controller = AnimationControllerState::new(1.0);
        controller.forward();
        controller.muted = true;
        let mut handle = AnimationValue::new(0.0, 1.0, Entity::PLACEHOLDER);
        assert_eq!(handle.sync(Some(ControllerSync::from(&controller))), None);
        assert_eq!(handle.value, 0.0);
        assert_eq!(handle.status, AnimationStatus::Dismissed);
    }

    #[test]
    fn manual_handle_reports_externally_set_status_once() {
        let mut handle = AnimationValue::manual(Vec2::new(0.5, 0.0));
        assert_eq!(handle.source(), None);
        handle.set_value(Vec2::new(0.25, 0.0));
        handle.set_status(AnimationStatus::Forward);
        // No source: value/status stay as written; the change flushes once.
        assert_eq!(
            handle.sync(None),
            Some((AnimationStatus::Dismissed, AnimationStatus::Forward))
        );
        assert_eq!(handle.value, Vec2::new(0.25, 0.0));
        assert_eq!(handle.sync(None), None);
    }

    #[test]
    fn curved_handle_eases_linear_controller_with_forward_curve() {
        // WP-2/ANIM-03: the controller stays linear and the
        // `CurvedAnimation` binding eases its scalar (Flutter
        // `CurvedAnimation.value`, `animation/animations.dart:440-465`).
        // Decelerate(0.5) = 0.75 exactly (animation/curves.dart).
        let mut controller = AnimationControllerState::new(1.0);
        controller.forward();
        let _ = controller.step(0.5, false, ReducedMotionStyle::Snap);
        assert!((controller.value() - 0.5).abs() < 1e-6, "linear parent");

        let mut handle = AnimationValue::curved(
            10.0,
            20.0,
            Entity::PLACEHOLDER,
            EasingCurve::Decelerate,
            None,
        );
        assert_eq!(handle.curve(), Some(EasingCurve::Decelerate));
        assert_eq!(handle.reverse_curve(), None);
        let _ = handle.sync(Some(ControllerSync::from(&controller)));
        assert!(
            (handle.value - 17.5).abs() < 1e-6,
            "Decelerate(0.5)=0.75 over 10..20: {}",
            handle.value
        );
    }

    #[test]
    fn curved_handle_selects_reverse_curve_when_run_starts_reversing() {
        // Direction selection sticks from the first animating status
        // (Flutter `_updateCurveDirection`, `animations.dart:425-431`):
        // a run that starts at the completed endpoint going reverse
        // uses the reverse curve, so the same parent value 0.5 eases
        // behind the forward Decelerate(0.5) = 0.75.
        let mut controller = AnimationControllerState::new(1.0).with_value(1.0);
        controller.reverse();
        let _ = controller.step(0.5, false, ReducedMotionStyle::Snap);
        assert!((controller.value() - 0.5).abs() < 1e-6);
        assert_eq!(controller.status(), AnimationStatus::Reverse);

        let mut handle = AnimationValue::curved(
            0.0,
            1.0,
            Entity::PLACEHOLDER,
            EasingCurve::Decelerate,
            Some(EasingCurve::EaseIn),
        );
        let _ = handle.sync(Some(ControllerSync::from(&controller)));
        assert!(
            handle.value < 0.5,
            "EaseIn reverse curve lags at halfway: {}",
            handle.value
        );

        // Endpoints pass through untransformed (Flutter returns `t`
        // at 0/1, `animations.dart:448-463`): a completed controller
        // at exactly 1.0 maps to `end` whatever the curve says.
        let finished = AnimationControllerState::new(1.0).with_value(1.0);
        let _ = handle.sync(Some(ControllerSync::from(&finished)));
        assert_eq!(handle.value, 1.0);
    }
}
