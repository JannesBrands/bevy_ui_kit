//! Composable scroll-physics policy and its flattened effective form
//! (Flutter `ScrollPhysics` parent chain, `widgets/scroll_physics.dart:227-249,430-441,480,511,520`;
//! found-scroll-sliver SCROLL-01/FEHL-10/WP-1).
//!
//! Flutter physics compose: a subclass wraps a parent and delegates every
//! property it does not override (`Bouncing(parent: RangeMaintaining)`,
//! `AlwaysScrollable(parent: Bouncing)`, a custom `minFlingDistance`, …).
//! This crate keeps [`ScrollPhysics`] as the closed copyable fast-path enum
//! on the state and adds [`ScrollPhysicsPolicy`] as the composable layer on
//! top: a concrete `base` plus optional per-property overrides and an
//! optional `parent` policy. [`ScrollPhysicsPolicy::resolve`] flattens a
//! chain into an [`EffectiveScrollPhysics`] — parent values fill only the
//! overrides the child left unset — and the spawn/config machinery
//! materializes that flat value onto
//! [`super::state::ScrollViewState`], so no box chain is walked at runtime.
//!
//! Custom ballistic-simulation factories (Flutter
//! `createBallisticSimulation` overrides) deliberately do **not** live on
//! the policy or on [`super::config::ScrollConfig`]: closures are not
//! `PartialEq`, and the config compares by value. They ride on the separate
//! [`ScrollBallisticOverride`] component instead (see its docs for the
//! exact hook surface).

use super::constants::BOUNCING_DRAG_START_THRESHOLD_PX;
use super::physics::ScrollDecelerationRate;
use super::physics::ScrollPhysics;
use super::simulations::ScrollSpringDescription;
use bevy::ecs::component::Component;
use std::sync::Arc;

/// One axis' ballistic inputs for a [`ScrollBallisticOverride`] factory.
///
/// Flutter's `createBallisticSimulation` metrics half, reduced to the
/// values the spring choice can depend on: current position/velocity and
/// the legal extent range, all in logical pixels / pixels per second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BallisticSimulationRequest {
    /// Current scroll offset on the axis.
    pub position: f32,
    /// Current ballistic velocity on the axis.
    pub velocity: f32,
    /// Leading (minimum) legal extent of the axis.
    pub min_extent: f32,
    /// Trailing (maximum) legal extent of the axis.
    pub max_extent: f32,
}

/// Factory selecting the ballistic spring for one axis step.
///
/// Given the [`BallisticSimulationRequest`], return the spring to simulate
/// with, or `None` to keep the policy/state spring (the `spring_override`
/// of [`ScrollPhysicsPolicy`], else the base physics' spring for the
/// view's deceleration rate). Springs with non-finite or non-positive
/// mass / stiffness are ignored (treated as `None`).
pub type ScrollBallisticSpringFactory =
    Arc<dyn Fn(BallisticSimulationRequest) -> Option<ScrollSpringDescription> + Send + Sync>;

/// Optional per-view ballistic-spring hook (Flutter
/// `ScrollPhysics.createBallisticSimulation`, `widgets/scroll_physics.dart:430-431`).
///
/// Insert it on a scroll root to let a closure replace the spring the
/// ballistic advance simulates past an extent (the clamping spring-back and
/// the bouncing past-edge spring). The hook is intentionally narrower than
/// Flutter's simulation factory: it selects a
/// [`ScrollSpringDescription`] (`ScrollPhysics.spring`,
/// `widgets/scroll_physics.dart:440-441`) instead of returning a whole
/// finished simulation, so the in-range friction legs, the stationary
/// rubber-band spring, and the page/fixed-extent snap policies keep their
/// existing trajectories. Hosts that need a wholly custom ballistic
/// trajectory keep stepping [`super::state::ScrollViewState`] by hand
/// through [`ScrollBallisticSpringFactory`]-equivalent closures of their
/// own.
///
/// This lives on its own component — not on [`ScrollPhysicsPolicy`] or
/// [`super::config::ScrollConfig`] — because a closure is neither
/// `PartialEq` nor a plain data value: the config must stay comparable by
/// value, and the flattened [`EffectiveScrollPhysics`] materialized on the
/// state stays copyable data.
#[derive(Component, Clone)]
pub struct ScrollBallisticOverride {
    /// The spring-selecting factory (see
    /// [`ScrollBallisticSpringFactory`]).
    pub factory: ScrollBallisticSpringFactory,
}

impl std::fmt::Debug for ScrollBallisticOverride {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ScrollBallisticOverride(..)")
    }
}

impl ScrollBallisticOverride {
    /// Creates an override from any `'static`, thread-safe closure selecting
    /// a spring per [`BallisticSimulationRequest`].
    pub fn new<F>(factory: F) -> Self
    where
        F: Fn(BallisticSimulationRequest) -> Option<ScrollSpringDescription>
            + Send
            + Sync
            + 'static,
    {
        Self {
            factory: Arc::new(factory),
        }
    }

    /// Runs the factory for `request`, dropping an invalid spring
    /// (non-finite constants, non-positive mass/stiffness) to `None` so a
    /// hand-edited closure cannot wedge the ballistic advance.
    #[must_use]
    pub fn spring_for(
        &self,
        request: BallisticSimulationRequest,
    ) -> Option<ScrollSpringDescription> {
        valid_spring((self.factory)(request))
    }
}

/// Returns `spring` when all of its constants are usable (finite mass and
/// stiffness above zero, finite damping), else `None`.
pub(super) const fn valid_spring(
    spring: Option<ScrollSpringDescription>,
) -> Option<ScrollSpringDescription> {
    match spring {
        Some(spring)
            if spring.mass.is_finite()
                && spring.mass > 0.0
                && spring.stiffness.is_finite()
                && spring.stiffness > 0.0
                && spring.damping.is_finite() =>
        {
            Some(spring)
        }
        _ => None,
    }
}

/// Sanitizes an optional distance override: finite and non-negative values
/// pass, everything else (including `None`) falls through to the parent /
/// default resolution.
const fn valid_distance(value: Option<f32>) -> Option<f32> {
    match value {
        Some(value) if value.is_finite() && value >= 0.0 => Some(value),
        _ => None,
    }
}

/// Sanitizes an optional drag-start threshold: Flutter asserts it is
/// positive (`ScrollDragController` constructor,
/// `widgets/scroll_activity.dart:263-266`), so only finite values above
/// zero pass.
const fn valid_threshold(value: Option<f32>) -> Option<f32> {
    match value {
        Some(value) if value.is_finite() && value > 0.0 => Some(value),
        _ => None,
    }
}

/// Composable scroll-physics policy (SCROLL-01).
///
/// A concrete [`ScrollPhysics`] base plus optional overrides, optionally
/// chained to a parent policy (Flutter's `ScrollPhysics(parent:)`,
/// `widgets/scroll_physics.dart:227-249`).
///
/// Resolution ([`Self::resolve`]) walks child → parent and, per override,
/// takes the first set value: **set child overrides win, parents fill only
/// the child's `None`s**. The `base` is the concrete physics of the most
/// specific (child) policy and is taken as-is — a parent's `base` only
/// matters when the parent is resolved on its own, because the child's
/// base already bundles the boundary/friction/fling behaviour, while the
/// parent contributes the knobs the enum cannot express (that is how
/// `AlwaysScrollable(Bouncing)` is spelled here: `from_physics(Bouncing)`
/// plus `with_always_scrollable(true)`). Invalid numeric overrides
/// (non-finite, negative distances, non-positive thresholds, malformed
/// springs) are skipped during the walk so a hand-edited policy cannot
/// wedge the gates that read them.
///
/// Attach a policy through
/// [`super::config::ScrollConfig::with_physics_policy`] (or the
/// `ScrollView::physics_policy` builder); spawn and config-change sync
/// flatten it onto the state (see [`EffectiveScrollPhysics`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScrollPhysicsPolicy {
    /// Concrete physics of this (most specific) policy layer
    /// (`ClampingScrollPhysics` / `BouncingScrollPhysics` /
    /// `NeverScrollableScrollPhysics`).
    pub base: ScrollPhysics,
    /// Parent policy supplying the overrides this layer leaves unset
    /// (Flutter's `parent`, `buildParent`).
    pub parent: Option<Box<Self>>,
    /// Minimum drag travel for a release to count as a fling, in logical
    /// pixels (`ScrollPhysics.minFlingDistance`,
    /// `widgets/scroll_physics.dart:480`). `None` keeps the resolved
    /// kind-aware hit slop the drag gate already uses.
    pub min_fling_distance: Option<f32>,
    /// Drag-start distance-motion threshold in logical pixels
    /// (`ScrollPhysics.dragStartDistanceMotionThreshold`,
    /// `widgets/scroll_physics.dart:511`). `None` inherits the base
    /// default: [`ScrollPhysics::Bouncing`] enforces `3.5 px`, the other
    /// bases enforce nothing.
    pub drag_start_threshold: Option<f32>,
    /// Whether the viewport may scroll implicitly (focus reveal / desktop
    /// `showOnScreen`, `ScrollPhysics.allowImplicitScrolling`,
    /// `widgets/scroll_physics.dart:520`). `None` defaults to `true`,
    /// except [`ScrollPhysics::NeverScrollable`] (`false`,
    /// `widgets/scroll_physics.dart:1113`).
    pub allow_implicit_scrolling: Option<bool>,
    /// Whether selection-edge gestures may scroll the view to reveal more
    /// content (`ScrollPhysics.allowSelectionEdgeScrolling`,
    /// `widgets/scroll_physics.dart:533`). Consumed by
    /// [`ScrollViewState::apply_selection_edge_scroll`](crate::scroll::ScrollViewState::apply_selection_edge_scroll), the
    /// selection-edge scroll entry point of text/selection layers
    /// (found-text-input).
    pub allow_selection_edge_scrolling: Option<bool>,
    /// Accept user offsets even when the content fits the viewport
    /// (`AlwaysScrollableScrollPhysics.shouldAcceptUserOffset`,
    /// `widgets/scroll_physics.dart:1096-1097`).
    pub always_scrollable: Option<bool>,
    /// Ballistic spring override (`ScrollPhysics.spring`,
    /// `widgets/scroll_physics.dart:440-441`). `None` keeps the base
    /// physics' spring for the view's deceleration rate.
    pub spring_override: Option<ScrollSpringDescription>,
    /// Whether expensive work (image decode, …) should be deferred while
    /// scrolling fast (`ScrollPhysics.recommendDeferredLoading`,
    /// `widgets/scroll_physics.dart:289-295`). Reduced to a plain flag
    /// here — Flutter's velocity/window heuristic needs a `BuildContext`
    /// this crate does not have; the state exposes it through
    /// `ScrollViewState::recommend_deferred_loading`.
    pub recommend_deferred_loading: Option<bool>,
}

impl ScrollPhysicsPolicy {
    /// Creates a bare policy for `base` with every override unset (the
    /// enum fast-path, exactly today's behaviour for that physics).
    #[must_use]
    pub const fn from_physics(base: ScrollPhysics) -> Self {
        Self {
            base,
            parent: None,
            min_fling_distance: None,
            drag_start_threshold: None,
            allow_implicit_scrolling: None,
            allow_selection_edge_scrolling: None,
            always_scrollable: None,
            spring_override: None,
            recommend_deferred_loading: None,
        }
    }

    /// Sets the parent policy (`applyTo`'s ancestor,
    /// `widgets/scroll_physics.dart:227-235`): the parent fills this
    /// policy's unset overrides at resolve time.
    #[must_use]
    pub fn with_parent(mut self, parent: Self) -> Self {
        self.parent = Some(Box::new(parent));
        self
    }

    /// Wraps `ancestor` as this policy's parent, mirroring Flutter's
    /// `applyTo(ancestor)` composition entry point.
    #[must_use]
    pub fn apply_to(self, ancestor: Self) -> Self {
        self.with_parent(ancestor)
    }

    /// Overrides the fling-gate minimum travel distance
    /// (`minFlingDistance`), in logical pixels.
    #[must_use]
    pub const fn with_min_fling_distance(mut self, min_fling_distance: f32) -> Self {
        self.min_fling_distance = Some(min_fling_distance);
        self
    }

    /// Overrides the drag-start motion threshold, in logical pixels
    /// (`dragStartDistanceMotionThreshold`).
    #[must_use]
    pub const fn with_drag_start_threshold(mut self, threshold: f32) -> Self {
        self.drag_start_threshold = Some(threshold);
        self
    }

    /// Sets whether implicit (focus-reveal) scrolling is allowed
    /// (`allowImplicitScrolling`).
    #[must_use]
    pub const fn with_allow_implicit_scrolling(mut self, allow: bool) -> Self {
        self.allow_implicit_scrolling = Some(allow);
        self
    }

    /// Sets whether selection-edge scrolling may reveal content
    /// (`allowSelectionEdgeScrolling`).
    #[must_use]
    pub const fn with_allow_selection_edge_scrolling(mut self, allow: bool) -> Self {
        self.allow_selection_edge_scrolling = Some(allow);
        self
    }

    /// Sets the always-scrollable wrapper
    /// (`AlwaysScrollableScrollPhysics`): user offsets are accepted even
    /// when the content fits the viewport.
    #[must_use]
    pub const fn with_always_scrollable(mut self, always_scrollable: bool) -> Self {
        self.always_scrollable = Some(always_scrollable);
        self
    }

    /// Overrides the ballistic spring (`ScrollPhysics.spring`).
    #[must_use]
    pub const fn with_spring_override(mut self, spring: ScrollSpringDescription) -> Self {
        self.spring_override = Some(spring);
        self
    }

    /// Sets the deferred-loading recommendation flag
    /// (`recommendDeferredLoading`).
    #[must_use]
    pub const fn with_recommend_deferred_loading(mut self, recommend: bool) -> Self {
        self.recommend_deferred_loading = Some(recommend);
        self
    }

    /// Flattens this policy chain into the effective values the state
    /// materializes (child overrides win; see the type docs).
    #[must_use]
    pub fn resolve(&self) -> EffectiveScrollPhysics {
        self.resolve_with_physics(self.base)
    }

    /// Flattens the chain against an explicit final `physics` instead of
    /// this policy's `base` — the spawn path uses it when a builder's
    /// explicit `physics(...)` call outranks the policy base, so the
    /// base-derived defaults (bouncing threshold, never-scrollable
    /// implicit scrolling) follow the physics that actually runs.
    #[must_use]
    pub fn resolve_with_physics(&self, physics: ScrollPhysics) -> EffectiveScrollPhysics {
        let mut min_fling_distance = None;
        let mut drag_start_threshold = None;
        let mut allow_implicit_scrolling = None;
        let mut allow_selection_edge_scrolling = None;
        let mut always_scrollable = None;
        let mut spring_override = None;
        let mut recommend_deferred_loading = None;
        let mut current = Some(self);
        while let Some(policy) = current {
            if min_fling_distance.is_none() {
                min_fling_distance = valid_distance(policy.min_fling_distance);
            }
            if drag_start_threshold.is_none() {
                drag_start_threshold = valid_threshold(policy.drag_start_threshold);
            }
            if allow_implicit_scrolling.is_none() {
                allow_implicit_scrolling = policy.allow_implicit_scrolling;
            }
            if allow_selection_edge_scrolling.is_none() {
                allow_selection_edge_scrolling = policy.allow_selection_edge_scrolling;
            }
            if always_scrollable.is_none() {
                always_scrollable = policy.always_scrollable;
            }
            if spring_override.is_none() {
                spring_override = valid_spring(policy.spring_override);
            }
            if recommend_deferred_loading.is_none() {
                recommend_deferred_loading = policy.recommend_deferred_loading;
            }
            current = policy.parent.as_deref();
        }
        EffectiveScrollPhysics {
            physics,
            min_fling_distance,
            drag_start_threshold: drag_start_threshold.or(match physics {
                ScrollPhysics::Bouncing => Some(BOUNCING_DRAG_START_THRESHOLD_PX),
                ScrollPhysics::Clamping | ScrollPhysics::NeverScrollable => None,
            }),
            allow_implicit_scrolling: allow_implicit_scrolling
                .unwrap_or(physics != ScrollPhysics::NeverScrollable),
            allow_selection_edge_scrolling: allow_selection_edge_scrolling.unwrap_or(true),
            always_scrollable: always_scrollable.unwrap_or(false),
            spring_override,
            recommend_deferred_loading: recommend_deferred_loading.unwrap_or(false),
        }
    }
}

/// Flattened scroll-physics values materialized on the state.
///
/// The runtime form of a [`ScrollPhysicsPolicy`] chain (no box chain is
/// walked per frame), applied at spawn and on every
/// [`super::config::ScrollConfig`] change.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent policy flags mirroring Flutter's public ScrollPhysics knobs; grouping them would break field access"
)]
pub struct EffectiveScrollPhysics {
    /// Effective concrete physics (the [`ScrollPhysics`] fast-path enum).
    pub physics: ScrollPhysics,
    /// Fling-gate minimum travel distance override, or `None` for the
    /// resolved kind-aware hit slop.
    pub min_fling_distance: Option<f32>,
    /// Drag-start distance-motion threshold: `Some(3.5)` for bouncing by
    /// default, `None` when no threshold is enforced.
    pub drag_start_threshold: Option<f32>,
    /// Whether implicit (focus-reveal) scrolling is allowed.
    pub allow_implicit_scrolling: bool,
    /// Whether selection-edge scrolling may reveal content (SCROLL-04;
    /// consumed by
    /// [`ScrollViewState::apply_selection_edge_scroll`](crate::scroll::ScrollViewState::apply_selection_edge_scroll)).
    pub allow_selection_edge_scrolling: bool,
    /// Whether user offsets are accepted when the content fits.
    pub always_scrollable: bool,
    /// Ballistic spring override, or `None` for the base physics' spring.
    pub spring_override: Option<ScrollSpringDescription>,
    /// Deferred-loading recommendation flag.
    pub recommend_deferred_loading: bool,
}

impl EffectiveScrollPhysics {
    /// The bare effective form of a physics enum (every override unset,
    /// base defaults applied) — what a view without any policy resolves to.
    #[must_use]
    pub const fn from_physics(physics: ScrollPhysics) -> Self {
        Self {
            physics,
            min_fling_distance: None,
            drag_start_threshold: match physics {
                ScrollPhysics::Bouncing => Some(BOUNCING_DRAG_START_THRESHOLD_PX),
                ScrollPhysics::Clamping | ScrollPhysics::NeverScrollable => None,
            },
            allow_implicit_scrolling: !matches!(physics, ScrollPhysics::NeverScrollable),
            allow_selection_edge_scrolling: true,
            always_scrollable: false,
            spring_override: None,
            recommend_deferred_loading: false,
        }
    }

    /// The ballistic spring for `rate`: the override when set, else the
    /// base physics' spring for that deceleration rate
    /// ([`ScrollPhysics::spring_description`]).
    #[must_use]
    pub const fn spring_description(
        &self,
        rate: ScrollDecelerationRate,
    ) -> ScrollSpringDescription {
        match self.spring_override {
            Some(spring) => spring,
            None => self.physics.spring_description(rate),
        }
    }
}
