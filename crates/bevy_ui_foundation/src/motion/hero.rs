//! Hero flights: tag pairing, flight shuttles on an
//! [`OverlayHost`](crate::input::OverlayHost), and the host-driven
//! [`HeroState`] flight math (WP-13/ANIM-13, FEH-01; Flutter's
//! `widgets/heroes.dart`).
//!
//! Flutter heroes fly automatically during route transitions, driven by
//! a `HeroController` `NavigatorObserver` (`heroes.dart:829-1136`). This
//! crate has no navigator or route stack, so the host pairs source and
//! destination heroes explicitly through a [`HeroRegistry`] and starts
//! flights explicitly.
//!
//! There is no `HeroController` route hook and no
//! `transitionOnUserGestures` concept: the registry's
//! [`HeroMode::Disabled`] is the only retained mode switch.
//!
//! Flights otherwise follow Flutter. The departure hero's content is
//! hidden (with an optional placeholder in its place) while a shuttle
//! flies between the heroes' laid-out rects on the overlay, showing the
//! arrival hero's content.
//!
//! By default that is the arrival hero's own children, reparented under
//! the shuttle for the flight's duration and hung back on arrival
//! (Flutter's default shuttle reuses the destination child,
//! `heroes.dart:144-147`). On arrival the shuttle is discarded and the
//! destination (push) or source (pop) becomes visible again
//! (`heroes.dart:590-610,749-760`).

use super::curve::EasingCurve;
use super::helpers::{attach_local_opacity, sanitize_duration, sanitize_offset, spawn_children};
use super::spring::ReducedMotionStyle;
use super::timed::TimedCurve;
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use std::any::TypeId;
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::Arc;

/// Identity of a hero (Flutter's `Hero.tag`, an `Object`,
/// `heroes.dart:190`).
///
/// String tags are the common case; typed tags carry a
/// [`TypeId`] instead (the ECS-native identity WP-4 uses for switcher
/// children), so Rust types can tag heroes without string interning.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum HeroTag {
    /// String tag (`HeroTag::from("avatar")`).
    String(String),
    /// Typed tag (`HeroTag::typed::<Avatar>()`).
    TypeId(TypeId),
}

impl HeroTag {
    /// Creates the typed tag for `T` (`TypeId::of::<T>()`).
    #[must_use]
    pub const fn typed<T: 'static>() -> Self {
        Self::TypeId(TypeId::of::<T>())
    }

    /// The string payload, or `None` for a typed tag.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(tag) => Some(tag),
            Self::TypeId(_) => None,
        }
    }

    /// Whether this is a typed (`TypeId`) tag rather than a string tag.
    #[must_use]
    pub const fn is_typed(&self) -> bool {
        matches!(self, Self::TypeId(_))
    }
}

impl fmt::Display for HeroTag {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::String(tag) => formatter.write_str(tag),
            Self::TypeId(tag) => write!(formatter, "{tag:?}"),
        }
    }
}

impl From<&str> for HeroTag {
    fn from(tag: &str) -> Self {
        Self::String(tag.to_owned())
    }
}

impl From<String> for HeroTag {
    fn from(tag: String) -> Self {
        Self::String(tag)
    }
}

impl From<&String> for HeroTag {
    fn from(tag: &String) -> Self {
        Self::String(tag.clone())
    }
}

impl From<TypeId> for HeroTag {
    fn from(tag: TypeId) -> Self {
        Self::TypeId(tag)
    }
}

/// Whether heroes participate in flights (Flutter's `HeroMode`,
/// `heroes.dart:1111-1136`).
///
/// `HeroMode(enabled: false)` removes a subtree's heroes from hero
/// animations; the registry equivalent is [`HeroMode::Disabled`] on the
/// [`HeroRegistry`], which drops flight requests instead of starting
/// them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HeroMode {
    /// Heroes in this registry fly (Flutter's default `enabled: true`).
    #[default]
    Enabled,
    /// Heroes in this registry do not fly; flight requests are dropped.
    Disabled,
}

/// Direction of a hero flight (Flutter's `HeroFlightDirection`,
/// `heroes.dart:57-68`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HeroFlightDirection {
    /// A flight triggered by a push: the shuttle flies from the source
    /// hero to the destination hero and the destination becomes visible
    /// on arrival.
    #[default]
    Push,
    /// A flight triggered by a pop: the shuttle flies from the
    /// destination hero back to the source hero and the source becomes
    /// visible on arrival.
    Pop,
}

/// Builds the rect path of a hero flight (Flutter's `CreateRectTween`,
/// `heroes.dart:28`).
///
/// The returned control point turns the flight origin's straight lerp
/// into a quadratic-Bézier arc (exactly the model
/// [`HeroState::arc_control`] already uses); `None` keeps the origin on
/// a straight line.
///
/// Flutter's controller-level default is a `MaterialRectArcTween`
/// (`material/app.dart:811`), which derives its arc from the begin/end
/// rect centers. The foundation default stays linear; hosts supply an
/// arc through this trait or through [`Hero::arc_control_point`] when
/// they want one.
pub trait CreateHeroRectTween: Send + Sync {
    /// Returns the quadratic-Bézier control point, in logical pixels,
    /// for the flight from `begin` `(origin, size)` to `end`
    /// `(origin, size)`, or `None` for a straight origin lerp.
    fn arc_control(&self, begin: (Vec2, Vec2), end: (Vec2, Vec2)) -> Option<Vec2>;
}

/// Rect tween factory that keeps flight origins on a straight line
/// (Flutter's plain `RectTween`, `animation/tween.dart:447-467`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct LinearHeroRectTween;

impl CreateHeroRectTween for LinearHeroRectTween {
    fn arc_control(&self, _begin: (Vec2, Vec2), _end: (Vec2, Vec2)) -> Option<Vec2> {
        None
    }
}

/// [`CreateHeroRectTween`] adapter over a closure (Flutter's
/// `CreateRectTween` callback shape, `heroes.dart:28`).
pub struct ClosureHeroRectTween {
    factory: Arc<dyn Fn((Vec2, Vec2), (Vec2, Vec2)) -> Option<Vec2> + Send + Sync>,
}

impl ClosureHeroRectTween {
    /// Wraps `factory`, called with the `(origin, size)` begin/end
    /// rects of every flight this tween builds.
    #[must_use]
    pub fn new(
        factory: impl Fn((Vec2, Vec2), (Vec2, Vec2)) -> Option<Vec2> + Send + Sync + 'static,
    ) -> Self {
        Self {
            factory: Arc::new(factory),
        }
    }
}

impl CreateHeroRectTween for ClosureHeroRectTween {
    fn arc_control(&self, begin: (Vec2, Vec2), end: (Vec2, Vec2)) -> Option<Vec2> {
        (self.factory)(begin, end)
    }
}

/// [`CreateHeroRectTween`] carried by a hero entity (the
/// `Hero.createRectTween` widget property, `heroes.dart:190-202`).
#[derive(Component, Clone)]
pub struct HeroCreateRectTween(pub Arc<dyn CreateHeroRectTween>);

impl HeroCreateRectTween {
    /// Wraps a [`CreateHeroRectTween`] factory.
    #[must_use]
    pub fn new(tween: impl CreateHeroRectTween + 'static) -> Self {
        Self(Arc::new(tween))
    }

    /// Wraps a closure factory (see [`ClosureHeroRectTween::new`]).
    #[must_use]
    pub fn from_fn(
        factory: impl Fn((Vec2, Vec2), (Vec2, Vec2)) -> Option<Vec2> + Send + Sync + 'static,
    ) -> Self {
        Self::new(ClosureHeroRectTween::new(factory))
    }

    /// Returns the arc control point this tween builds for the flight
    /// from `begin` to `end`.
    #[must_use]
    pub fn arc_control(&self, begin: (Vec2, Vec2), end: (Vec2, Vec2)) -> Option<Vec2> {
        self.0.arc_control(begin, end)
    }
}

impl fmt::Debug for HeroCreateRectTween {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HeroCreateRectTween")
            .finish_non_exhaustive()
    }
}

/// Builds the widget shown in flight (Flutter's `flightShuttleBuilder`,
/// `heroes.dart:240`).
///
/// The closure runs once per flight and returns a fresh element, which
/// the flight system parents under the shuttle entity on the overlay
/// host.
///
/// Precedence mirrors Flutter (`heroes.dart:1022-1023`): the destination
/// hero's builder wins over the source hero's; a builder passed on the
/// [`HeroFlightRequest`] wins over both.
///
/// With no builder the flight system falls back to Flutter's default
/// shuttle (`heroes.dart:144-147`): the arrival hero's own children are
/// reparented under the shuttle entity for the flight's duration and
/// hung back under the arrival hero on landing, so the shuttle shows the
/// destination content instead of flying empty.
///
/// An arrival hero without children has no content to reparent and the
/// shuttle stays an empty positioned frame for that flight.
#[derive(Component, Clone)]
pub struct HeroFlightShuttleBuilder(pub Arc<dyn Fn() -> AnyUiElement + Send + Sync>);

impl HeroFlightShuttleBuilder {
    /// Wraps the in-flight content factory.
    #[must_use]
    pub fn new(builder: impl Fn() -> AnyUiElement + Send + Sync + 'static) -> Self {
        Self(Arc::new(builder))
    }
}

impl fmt::Debug for HeroFlightShuttleBuilder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HeroFlightShuttleBuilder")
            .finish_non_exhaustive()
    }
}

/// Builds the placeholder left in place of the flight-origin hero's
/// content while its shuttle is airborne (Flutter's
/// `placeholderBuilder`, `heroes.dart:249`).
///
/// The closure receives the hero's laid-out size in logical pixels
/// (Flutter's `heroSize`, `heroes.dart:41`) and returns a fresh element,
/// spawned under the origin hero for the flight's duration.
///
/// Unlike Flutter the origin hero's original child cannot be passed in
/// or reparented — it stays hidden in place instead — so the closure
/// builds any placeholder content from scratch.
#[derive(Component, Clone)]
pub struct HeroPlaceholderBuilder(pub Arc<dyn Fn(Vec2) -> AnyUiElement + Send + Sync>);

impl HeroPlaceholderBuilder {
    /// Wraps the placeholder factory.
    #[must_use]
    pub fn new(builder: impl Fn(Vec2) -> AnyUiElement + Send + Sync + 'static) -> Self {
        Self(Arc::new(builder))
    }
}

impl fmt::Debug for HeroPlaceholderBuilder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HeroPlaceholderBuilder")
            .finish_non_exhaustive()
    }
}

/// Minimal hero-flight state (T055 subset, extended by WP-13).
///
/// Flutter heroes fly automatically during route transitions; Bevy has
/// no route stack here, so hosts either drive flights explicitly
/// through this state ([`Self::start`] is deprecated for that use) or,
/// preferably, through a [`HeroRegistry`], which adds the overlay
/// shuttle, placeholder, and visibility handling on top of the same
/// rect math.
///
/// The step system advances the flight and emits
/// [`crate::motion::AnimatedPrimitiveCompleted`] on arrival.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct HeroState {
    /// Hero tag (`Hero.tag`); matching source/destination pairs are the
    /// host's responsibility (or the [`HeroRegistry`]'s, when flights
    /// are registry-driven).
    pub tag: HeroTag,
    /// Flight source origin in logical pixels.
    pub from_origin: Vec2,
    /// Flight source size in logical pixels.
    pub from_size: Vec2,
    /// Flight destination origin in logical pixels.
    pub to_origin: Vec2,
    /// Flight destination size in logical pixels.
    pub to_size: Vec2,
    /// Flight progress transition (`0.0 → 1.0`).
    pub flight: TimedCurve,
    /// Curve used by [`Self::start_with_default_curve`] (Flutter's default
    /// hero flight curve is `Curves.fastOutSlowIn`; the `Hero` builder's
    /// `curve(...)` sets it at spawn).
    pub default_curve: EasingCurve,
    /// Optional quadratic-Bézier control point for the origin arc
    /// (Flutter's arc-origin flight morph): when set, [`Self::origin`]
    /// follows the arc through this point instead of a straight lerp.
    /// The point is absolute and is kept across
    /// [`Self::reverse_flight`]/[`Self::update_destination`] only in
    /// subdivided form (see those methods).
    pub arc_control: Option<Vec2>,
}

impl HeroState {
    /// Creates a settled hero state for `tag` (no flight in progress).
    #[must_use]
    pub fn new(tag: impl Into<HeroTag>) -> Self {
        Self {
            tag: tag.into(),
            from_origin: Vec2::ZERO,
            from_size: Vec2::ZERO,
            to_origin: Vec2::ZERO,
            to_size: Vec2::ZERO,
            flight: TimedCurve::settled_at(1.0),
            default_curve: EasingCurve::FastOutSlowIn,
            arc_control: None,
        }
    }

    /// Creates a settled hero state with the typed tag of `T`.
    #[must_use]
    pub fn new_typed<T: 'static>() -> Self {
        Self::new(HeroTag::typed::<T>())
    }

    /// Starts a flight between two rects over `duration_secs`, resetting
    /// the flight curve.
    ///
    /// This is the crate-internal flight entry point shared by the
    /// deprecated direct [`Self::start`] API and the registry flight
    /// system; it only sets the rect math and performs none of the
    /// shuttle/placeholder/visibility handling a registry flight does.
    pub(super) fn begin(
        &mut self,
        from_origin: Vec2,
        from_size: Vec2,
        to_origin: Vec2,
        to_size: Vec2,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        self.from_origin = sanitize_offset(from_origin);
        self.from_size = sanitize_offset(from_size);
        self.to_origin = sanitize_offset(to_origin);
        self.to_size = sanitize_offset(to_size);
        self.flight = TimedCurve::new(0.0, 1.0, duration_secs, curve);
    }

    /// Starts a flight between two rects over `duration_secs`. Flutter's
    /// default hero flight curve is `Curves.fastOutSlowIn`; pass it
    /// explicitly or use [`Self::start_fast_out_slow_in`].
    #[deprecated = "host-driven rect flights have no shuttle, placeholder, or visibility handling; use HeroRegistry::start_flight / start_reverse_flight so the flight runs on the overlay host"]
    pub fn start(
        &mut self,
        from_origin: Vec2,
        from_size: Vec2,
        to_origin: Vec2,
        to_size: Vec2,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        self.begin(
            from_origin,
            from_size,
            to_origin,
            to_size,
            duration_secs,
            curve,
        );
    }

    /// Starts a flight with this state's [`Self::default_curve`].
    pub fn start_with_default_curve(
        &mut self,
        from_origin: Vec2,
        from_size: Vec2,
        to_origin: Vec2,
        to_size: Vec2,
        duration_secs: f32,
    ) {
        let curve = self.default_curve;
        self.begin(
            from_origin,
            from_size,
            to_origin,
            to_size,
            duration_secs,
            curve,
        );
    }

    /// Reverses the current flight back towards its origin (Flutter's
    /// hero `reverseFlight`): the rects swap around the current position,
    /// the curve flips via [`EasingCurve::flipped`], and the return leg
    /// takes the already-travelled fraction of the flight duration, so
    /// interrupting a flight halfway returns in half the time.
    ///
    /// A settled flight flies back over its full duration.
    ///
    /// With [`Self::arc_control`] set, the return leg retraces the
    /// outbound arc exactly.
    ///
    /// The new control point is the de Casteljau subdivision point of the
    /// outbound curve at the current eased progress (the point on the
    /// `from → control` leg), so the reversed quadratic Bézier is the
    /// outbound curve's `[0, t]` segment in reverse rather than a fresh arc
    /// through the stale absolute point.
    #[allow(
        deprecated,
        reason = "fallback preserves flipped() for Split/Threshold, which try_flipped rejects"
    )]
    pub fn reverse_flight(&mut self) {
        let current_origin = self.origin();
        let current_size = self.size();
        // Duration legs are timed by the *linear* progress (halfway
        // in time returns in half the time); the arc subdivision
        // point below is a point on the eased Bézier, so it uses the
        // eased progress (see the docs above).
        let linear_progress = self.flight.progress();
        let eased_progress = self.progress();
        let control = self
            .arc_control
            .map(|point| self.from_origin.lerp(point, eased_progress));
        let duration_secs = self.flight.duration_secs * linear_progress;
        let curve = self
            .flight
            .curve
            .try_flipped()
            .unwrap_or_else(|| self.flight.curve.flipped());
        self.to_origin = self.from_origin;
        self.to_size = self.from_size;
        self.from_origin = current_origin;
        self.from_size = current_size;
        self.arc_control = control;
        self.flight = TimedCurve::new(0.0, 1.0, duration_secs, curve);
    }

    /// Retargets an in-flight flight to a new destination (Flutter's
    /// `HeroController` divert): the flight re-anchors at the current
    /// rect — so the position never jumps — keeps its curve, and arrives
    /// after the remaining fraction of the current leg's duration.
    ///
    /// With [`Self::arc_control`] set, the control point is recomputed
    /// for the new leg instead of keeping the stale absolute point.
    ///
    /// The new leg starts at the current rect, ends exactly at the new
    /// destination, and its control point is the de Casteljau subdivision
    /// point of the old arc at the current eased progress (the point on
    /// the `control → to` leg).
    ///
    /// The new leg therefore leaves in the direction the old arc was
    /// travelling and lands exactly on the new destination at progress
    /// `1.0`; before WP-13 the flight merely re-anchored the origin and
    /// kept bowing towards the old absolute control point.
    pub fn update_destination(&mut self, to_origin: Vec2, to_size: Vec2) {
        let current_origin = self.origin();
        let current_size = self.size();
        // Remaining time is the *linear* remaining fraction of the
        // leg (see `reverse_flight`); only the arc subdivision point
        // follows the eased Bézier parameter.
        let linear_progress = self.flight.progress();
        let eased_progress = self.progress();
        let control = self
            .arc_control
            .map(|point| point.lerp(self.to_origin, eased_progress));
        let remaining_secs = self.flight.duration_secs * (1.0 - linear_progress);
        let curve = self.flight.curve;
        self.from_origin = current_origin;
        self.from_size = current_size;
        self.to_origin = sanitize_offset(to_origin);
        self.to_size = sanitize_offset(to_size);
        self.arc_control = control;
        self.flight = TimedCurve::new(0.0, 1.0, remaining_secs, curve);
    }

    /// Starts a flight with Flutter's default `fastOutSlowIn` curve.
    pub fn start_fast_out_slow_in(
        &mut self,
        from_origin: Vec2,
        from_size: Vec2,
        to_origin: Vec2,
        to_size: Vec2,
        duration_secs: f32,
    ) {
        self.begin(
            from_origin,
            from_size,
            to_origin,
            to_size,
            duration_secs,
            EasingCurve::FastOutSlowIn,
        );
    }

    /// Eased flight progress in `0.0..=1.0`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        self.flight.value()
    }

    /// Current interpolated origin.
    ///
    /// With [`Self::arc_control`] set this is the quadratic Bézier
    /// `(1-t)²·from + 2(1-t)t·control + t²·to` at the eased progress
    /// (Flutter's arc-origin morph); otherwise a straight lerp.
    #[must_use]
    pub fn origin(&self) -> Vec2 {
        let t = self.progress();
        self.arc_control.map_or_else(
            || self.from_origin.lerp(self.to_origin, t),
            |control| {
                let inverse = 1.0 - t;
                self.from_origin * (inverse * inverse)
                    + control * (2.0 * inverse * t)
                    + self.to_origin * (t * t)
            },
        )
    }

    /// Current interpolated size.
    #[must_use]
    pub fn size(&self) -> Vec2 {
        self.from_size.lerp(self.to_size, self.progress())
    }

    /// Current interpolated `(origin, size)` rect.
    #[must_use]
    pub fn rect(&self) -> (Vec2, Vec2) {
        (self.origin(), self.size())
    }

    /// Advances and reports the arrival edge.
    pub(super) fn step(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        let was_complete = self.flight.completed;
        let _ = self.flight.step_styled(dt_secs, reduced_motion, style);
        !was_complete && self.flight.completed
    }

    /// Accrues muted elapsed time without completing anything
    /// (WP-27-3/C-L16, ANIM-15): the flight curve accrues while the
    /// shuttle stays put; the resume step lands it if the mute
    /// outlasted the flight.
    pub(super) fn accrue_muted(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) {
        self.flight.accrue_muted(dt_secs, reduced_motion, style);
    }
}

/// Hero container carrying [`HeroState`].
///
/// See its docs for the flight model. Route-stack orchestration stays a
/// documented non-goal: the foundation has no navigator, so hosts pair
/// source/destination heroes in a [`HeroRegistry`] and flights run
/// through [`HeroRegistry::start_flight`]; the direct
/// [`HeroState::start`] API remains as a deprecated rect-math-only path.
pub struct Hero {
    tag: HeroTag,
    default_curve: EasingCurve,
    arc_control: Option<Vec2>,
    flight_shuttle_builder: Option<HeroFlightShuttleBuilder>,
    placeholder_builder: Option<HeroPlaceholderBuilder>,
    create_rect_tween: Option<HeroCreateRectTween>,
    style: UiStyle,
    children: Vec<AnyUiElement>,
}

impl Hero {
    /// Creates a hero with the given tag.
    ///
    /// Flights started with [`HeroState::start_with_default_curve`] use
    /// Flutter's default hero curve unless [`Self::curve`] overrides it.
    #[must_use]
    pub fn new(tag: impl Into<HeroTag>) -> Self {
        Self {
            tag: tag.into(),
            default_curve: EasingCurve::FastOutSlowIn,
            arc_control: None,
            flight_shuttle_builder: None,
            placeholder_builder: None,
            create_rect_tween: None,
            style: UiStyle::default(),
            children: Vec::new(),
        }
    }

    /// Creates a hero with the typed tag of `T`.
    #[must_use]
    pub fn typed<T: 'static>() -> Self {
        Self::new(HeroTag::typed::<T>())
    }

    /// Sets the default flight curve carried into [`HeroState`]
    /// (`Hero` flight curve; Flutter's default is `fastOutSlowIn`).
    #[must_use]
    pub const fn curve(mut self, curve: EasingCurve) -> Self {
        self.default_curve = curve;
        self
    }

    /// Sets the quadratic-Bézier arc control point for flight origins
    /// (see [`HeroState::arc_control`]).
    #[must_use]
    pub const fn arc_control_point(mut self, control: Vec2) -> Self {
        self.arc_control = Some(control);
        self
    }

    /// Sets the in-flight shuttle content factory
    /// (`Hero.flightShuttleBuilder`, `heroes.dart:240`); see
    /// [`HeroFlightShuttleBuilder`] for precedence and defaults.
    #[must_use]
    pub fn flight_shuttle_builder(
        mut self,
        builder: impl Fn() -> AnyUiElement + Send + Sync + 'static,
    ) -> Self {
        self.flight_shuttle_builder = Some(HeroFlightShuttleBuilder::new(builder));
        self
    }

    /// Sets the placeholder factory shown under the origin hero during
    /// a flight (`Hero.placeholderBuilder`, `heroes.dart:249`); see
    /// [`HeroPlaceholderBuilder`].
    #[must_use]
    pub fn placeholder_builder(
        mut self,
        builder: impl Fn(Vec2) -> AnyUiElement + Send + Sync + 'static,
    ) -> Self {
        self.placeholder_builder = Some(HeroPlaceholderBuilder::new(builder));
        self
    }

    /// Sets the rect-tween factory for flights involving this hero
    /// (`Hero.createRectTween`, `heroes.dart:202`); see
    /// [`CreateHeroRectTween`] for precedence. Overrides
    /// [`Self::arc_control_point`] when both are set.
    #[must_use]
    pub fn create_rect_tween(mut self, tween: impl CreateHeroRectTween + 'static) -> Self {
        self.create_rect_tween = Some(HeroCreateRectTween::new(tween));
        self
    }
}

impl Styled for Hero {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Hero {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Hero {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            tag,
            default_curve,
            arc_control,
            flight_shuttle_builder,
            placeholder_builder,
            create_rect_tween,
            style,
            children,
        } = self;
        let entity = style.spawn_node_entity(commands, parent);
        let mut state = HeroState::new(tag);
        state.default_curve = default_curve;
        state.arc_control = arc_control;
        commands.entity(entity).insert(state);
        if let Some(builder) = flight_shuttle_builder {
            commands.entity(entity).insert(builder);
        }
        if let Some(builder) = placeholder_builder {
            commands.entity(entity).insert(builder);
        }
        if let Some(tween) = create_rect_tween {
            commands.entity(entity).insert(tween);
        }
        attach_local_opacity(commands, entity, &style);
        spawn_children(children, commands, entity);
        entity
    }
}

/// One queued registry flight (see [`HeroRegistry::request_flight`]).
#[derive(Clone)]
pub struct HeroFlightRequest {
    /// Hero tag pairing the source and destination heroes.
    pub tag: HeroTag,
    /// Flight duration in seconds (sanitized when the flight starts).
    pub duration_secs: f32,
    /// Forward flight curve (Flutter's `Hero.curve`, default
    /// `Curves.fastOutSlowIn`, `heroes.dart:181`).
    pub curve: EasingCurve,
    /// Curve for [`HeroFlightDirection::Pop`] flights; `None` flips
    /// [`Self::curve`] (Flutter's `reverseCurve ?? curve.flipped`,
    /// `heroes.dart:474-486`).
    pub reverse_curve: Option<EasingCurve>,
    /// Flight direction; [`HeroFlightDirection::Push`] by default.
    pub direction: HeroFlightDirection,
    /// Overlay host the shuttle is mounted on; `None` mounts it on the
    /// registry entity itself, which must then carry an
    /// [`OverlayHost`](crate::input::OverlayHost).
    pub overlay_host: Option<Entity>,
    /// Shuttle content override; wins over both heroes' builders.
    pub shuttle_builder: Option<HeroFlightShuttleBuilder>,
}

impl HeroFlightRequest {
    /// Creates a push request for `tag` over `duration_secs` with
    /// Flutter's default hero curve (`Curves.fastOutSlowIn`).
    #[must_use]
    pub fn new(tag: impl Into<HeroTag>, duration_secs: f32) -> Self {
        Self {
            tag: tag.into(),
            duration_secs: sanitize_duration(duration_secs),
            curve: EasingCurve::FastOutSlowIn,
            reverse_curve: None,
            direction: HeroFlightDirection::Push,
            overlay_host: None,
            shuttle_builder: None,
        }
    }

    /// Sets the forward flight curve.
    #[must_use]
    pub const fn curve(mut self, curve: EasingCurve) -> Self {
        self.curve = curve;
        self
    }

    /// Sets the pop flight curve; `None` (the default) flips
    /// [`Self::curve`].
    #[must_use]
    pub const fn reverse_curve(mut self, curve: Option<EasingCurve>) -> Self {
        self.reverse_curve = curve;
        self
    }

    /// Sets the flight direction.
    #[must_use]
    pub const fn direction(mut self, direction: HeroFlightDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Sets the overlay host the shuttle mounts on (see
    /// [`Self::overlay_host`]).
    #[must_use]
    pub const fn overlay_host(mut self, host: Entity) -> Self {
        self.overlay_host = Some(host);
        self
    }

    /// Sets the shuttle content factory for this flight only.
    #[must_use]
    pub fn flight_shuttle_builder(mut self, builder: HeroFlightShuttleBuilder) -> Self {
        self.shuttle_builder = Some(builder);
        self
    }
}

impl fmt::Debug for HeroFlightRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HeroFlightRequest")
            .field("tag", &self.tag)
            .field("duration_secs", &self.duration_secs)
            .field("curve", &self.curve)
            .field("reverse_curve", &self.reverse_curve)
            .field("direction", &self.direction)
            .field("overlay_host", &self.overlay_host)
            .finish_non_exhaustive()
    }
}

/// In-flight hero flight, mounted on the shuttle entity under an
/// [`OverlayHost`](crate::input::OverlayHost).
///
/// The flight system advances [`Self::state`], positions the shuttle
/// `Node` from [`HeroState::rect`] each frame, and retargets onto the
/// target hero's live rect (`heroes.dart:661-690`).
///
/// On arrival it hangs any default-shuttle children back under the
/// arrival hero, despawns the shuttle, restores the arrival hero's
/// content visibility, keeps the departure hero hidden (Flutter's
/// `endFlight(keepPlaceholder:)` split, `heroes.dart:590-610`), and
/// emits [`crate::motion::AnimatedPrimitiveCompleted`] for the arriving
/// hero.
///
/// A flight whose target hero vanishes lands cancelled instead (see
/// [`Self::aborted`]).
#[derive(Component, Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the flags are independent per-hero flight facts mirroring Flutter's _HeroFlight state (self-hidden source/dest, default shuttle, aborted); grouping them would obscure the landing split"
)]
pub struct HeroFlight {
    /// Hero tag of this flight.
    pub tag: HeroTag,
    /// Source hero entity (first registered for the tag).
    pub source: Entity,
    /// Destination hero entity (second registered for the tag).
    pub dest: Entity,
    /// Registry entity owning this flight.
    pub registry: Entity,
    /// Overlay host entity the shuttle is mounted on.
    pub overlay_host: Entity,
    /// Flight direction.
    pub direction: HeroFlightDirection,
    /// Flight rect math (linear/arc origin + size lerp).
    pub state: HeroState,
    /// Source hero content entities hidden at flight start (or empty
    /// when the source hero itself is hidden).
    pub source_children: Vec<Entity>,
    /// Destination hero content entities hidden at flight start (or
    /// empty when the destination hero itself is hidden).
    pub dest_children: Vec<Entity>,
    /// Whether the source hero entity itself carries
    /// `Visibility::Hidden` (it had no children to hide instead).
    pub source_self_hidden: bool,
    /// Whether the destination hero entity itself carries
    /// `Visibility::Hidden`.
    pub dest_self_hidden: bool,
    /// Placeholder entity spawned under the flight-origin hero, if a
    /// [`HeroPlaceholderBuilder`] was configured; despawned on arrival.
    pub placeholder: Option<Entity>,
    /// Whether the shuttle shows the default content — the arrival
    /// hero's own children reparented under the shuttle — instead of
    /// builder-produced content (Flutter's default shuttle,
    /// `heroes.dart:144-147,1024`). Only builder-free flights use the
    /// default; a builder from the request or either hero wins.
    pub uses_default_shuttle: bool,
    /// Arrival-hero children currently reparented under the shuttle
    /// entity (empty in builder mode, and for a childless arrival
    /// hero). They are hung back under the arrival hero before the
    /// shuttle is despawned on landing.
    pub default_shuttle_children: Vec<Entity>,
    /// Whether the flight's target hero vanished mid-flight (Flutter's
    /// `_HeroFlight._aborted`, `heroes.dart:565,661-690`).
    ///
    /// The shuttle stops retargeting, keeps flying to its last
    /// destination rect while fading out over the remaining leg, and
    /// lands *cancelled*: the flight-origin hero is restored and the
    /// target stays hidden (Flutter's dismissed branch,
    /// `heroes.dart:603-609`) instead of the normal arrival landing. Set
    /// by the flight-step system when the target hero no longer resolves
    /// to a finite laid-out rect; hosts should not set it by hand.
    pub aborted: bool,
    /// Eased flight progress at which [`Self::aborted`] began (the
    /// `Interval(begin, 1.0)` start of Flutter's fade-out tween,
    /// `heroes.dart:680-686`): the shuttle opacity falls linearly from
    /// `1.0` at this progress to `0.0` at `1.0`. Meaningless while
    /// `aborted` is `false`.
    pub abort_progress: f32,
}

impl HeroFlight {
    /// Current `(origin, size)` rect of the shuttle.
    #[must_use]
    pub fn rect(&self) -> (Vec2, Vec2) {
        self.state.rect()
    }

    /// Eased flight progress in `0.0..=1.0`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        self.state.progress()
    }
}

/// Pairs source/destination heroes by tag and queues their flights
/// (WP-13's simplified `HeroController`, `heroes.dart:829-1136`).
///
/// There is no route stack to observe, so the host performs the
/// controller's pairing job explicitly:
///
/// * [`Self::register`] the source hero entity, then the destination
///   hero entity, under a shared tag — [`Self::pair`] returns them in
///   registration order. Each tag holds at most the two paired heroes:
///   a third registration (or registering one entity twice) trips a
///   `debug_assert`, mirroring Flutter's duplicate-tag error
///   (`heroes.dart:296-312`), and is ignored in release builds.
/// * [`Self::start_flight`] / [`Self::request_flight`] queues a flight.
///   The foundation's flight-request system resolves the pair's
///   laid-out rects, hides both heroes' content, mounts the shuttle on
///   an [`OverlayHost`](crate::input::OverlayHost) (the registry entity
///   itself by default, so mount the registry and the host on one
///   entity or pass `overlay_host` per request), and the flight-step
///   system flies and lands it.
/// * A request for a tag that is already flying diverts the shuttle to
///   the currently paired destination (see
///   [`HeroState::update_destination`]).
///
/// Registered heroes must carry [`HeroState`] (the [`Hero`] builder
/// spawns it); flight rects come from the laid-out
/// `ComputedNode`/`UiGlobalTransform` when available, falling back to
/// the hero state's current rect. [`Self::unregister`] a hero whose
/// route is gone so later pairings start clean.
#[derive(Component, Debug, Default, Clone)]
pub struct HeroRegistry {
    mode: HeroMode,
    entries: Vec<(HeroTag, Entity)>,
    pending: VecDeque<HeroFlightRequest>,
    flights: HashMap<HeroTag, Entity>,
}

impl HeroRegistry {
    /// Creates an empty, enabled registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            mode: HeroMode::Enabled,
            entries: Vec::new(),
            pending: VecDeque::new(),
            flights: HashMap::new(),
        }
    }

    /// Creates an empty registry with the given mode.
    #[must_use]
    pub fn with_mode(mode: HeroMode) -> Self {
        Self {
            mode,
            entries: Vec::new(),
            pending: VecDeque::new(),
            flights: HashMap::new(),
        }
    }

    /// Current mode flag (Flutter's `HeroMode.enabled` equivalent).
    #[must_use]
    pub const fn mode(&self) -> HeroMode {
        self.mode
    }

    /// Whether flight requests are accepted (`mode == Enabled`).
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        matches!(self.mode, HeroMode::Enabled)
    }

    /// Sets the mode flag; disabling drops queued and future requests.
    pub const fn set_mode(&mut self, mode: HeroMode) {
        self.mode = mode;
    }

    /// Registered `(tag, entity)` pairs in registration order.
    #[must_use]
    pub fn entries(&self) -> &[(HeroTag, Entity)] {
        &self.entries
    }

    /// Registers `entity` under `tag` (source first, then destination).
    ///
    /// Returns `false` without registering when the entity is already
    /// registered for the tag or two heroes already hold it; both cases
    /// `debug_assert` (see the type docs).
    pub fn register(&mut self, tag: impl Into<HeroTag>, entity: Entity) -> bool {
        let tag = tag.into();
        let duplicate = self.entries.contains(&(tag.clone(), entity));
        let held = self
            .entries
            .iter()
            .filter(|(held_tag, _)| *held_tag == tag)
            .count();
        debug_assert!(
            !duplicate,
            "hero entity {entity:?} is already registered for tag {tag}"
        );
        debug_assert!(
            held < 2,
            "more than two heroes share tag {tag}; each route subtree must contain a unique hero per tag"
        );
        if duplicate || held >= 2 {
            return false;
        }
        self.entries.push((tag, entity));
        true
    }

    /// Removes one `(tag, entity)` registration, returning whether it
    /// existed.
    pub fn unregister(&mut self, tag: impl Into<HeroTag>, entity: Entity) -> bool {
        let tag = tag.into();
        let before = self.entries.len();
        self.entries
            .retain(|(held_tag, held_entity)| !(*held_tag == tag && *held_entity == entity));
        self.entries.len() != before
    }

    /// Removes every registration of `entity`, returning whether any
    /// existed.
    pub fn unregister_entity(&mut self, entity: Entity) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|(_, held_entity)| *held_entity != entity);
        self.entries.len() != before
    }

    /// Entities registered for `tag`, in registration order (source
    /// first when paired).
    #[must_use]
    pub fn entities(&self, tag: impl Into<HeroTag>) -> Vec<Entity> {
        let tag = tag.into();
        self.entries
            .iter()
            .filter(|(held_tag, _)| *held_tag == tag)
            .map(|(_, entity)| *entity)
            .collect()
    }

    /// Number of heroes registered for `tag` (0, 1 unpaired, or 2 paired).
    #[must_use]
    pub fn count(&self, tag: impl Into<HeroTag>) -> usize {
        let tag = tag.into();
        self.entries
            .iter()
            .filter(|(held_tag, _)| *held_tag == tag)
            .count()
    }

    /// Whether `entity` is registered for `tag`.
    #[must_use]
    pub fn is_registered(&self, tag: impl Into<HeroTag>, entity: Entity) -> bool {
        let tag = tag.into();
        self.entries.contains(&(tag, entity))
    }

    /// The `(source, destination)` pair for `tag`: the first two
    /// registered heroes in registration order.
    #[must_use]
    pub fn pair(&self, tag: impl Into<HeroTag>) -> Option<(Entity, Entity)> {
        let mut entities = self.entities(tag).into_iter();
        match (entities.next(), entities.next()) {
            (Some(source), Some(dest)) => Some((source, dest)),
            _ => None,
        }
    }

    /// Shuttle entity of the flight currently running for `tag`, if any.
    #[must_use]
    pub fn flight_entity(&self, tag: impl Into<HeroTag>) -> Option<Entity> {
        self.flights.get(&tag.into()).copied()
    }

    /// Whether a flight is currently running for `tag`.
    #[must_use]
    pub fn is_flying(&self, tag: impl Into<HeroTag>) -> bool {
        self.flights.contains_key(&tag.into())
    }

    /// Number of queued (not yet started) flight requests.
    #[must_use]
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    /// Drains the queued flight requests (flight-system plumbing).
    pub(super) fn pending_drain(&mut self) -> Vec<HeroFlightRequest> {
        self.pending.drain(..).collect()
    }

    /// Drops every queued flight request without starting it.
    pub(super) fn pending_clear(&mut self) {
        self.pending.clear();
    }

    /// Records the shuttle entity of a started flight.
    pub(super) fn set_flight(&mut self, tag: HeroTag, shuttle: Entity) {
        self.flights.insert(tag, shuttle);
    }

    /// Forgets the flight recorded for `tag`, if any.
    pub(super) fn remove_flight(&mut self, tag: &HeroTag) {
        self.flights.remove(tag);
    }

    /// Queues `request` for the next flight-request system pass.
    ///
    /// Returns `false` (dropping the request) while the registry is
    /// [`HeroMode::Disabled`]. Pairing, rect resolution, and divert
    /// handling happen when the request is processed; a request whose
    /// tag has no complete pair at that point is dropped silently, so
    /// hosts should register both heroes before requesting.
    pub fn request_flight(&mut self, request: HeroFlightRequest) -> bool {
        if !self.is_enabled() {
            return false;
        }
        self.pending.push_back(request);
        true
    }

    /// Queues a push flight for `tag` (see [`Self::request_flight`]).
    ///
    /// `reverse_curve` is accepted for `Hero` parity and used by
    /// [`Self::start_reverse_flight`]; a push always flies with `curve`.
    pub fn start_flight(
        &mut self,
        tag: impl Into<HeroTag>,
        duration_secs: f32,
        curve: EasingCurve,
        reverse_curve: Option<EasingCurve>,
    ) -> bool {
        self.request_flight(
            HeroFlightRequest::new(tag, duration_secs)
                .curve(curve)
                .reverse_curve(reverse_curve),
        )
    }

    /// Queues a pop flight for `tag`: the shuttle flies from the
    /// destination hero back to the source hero with
    /// `reverse_curve.unwrap_or_else(|| curve.flipped())`.
    pub fn start_reverse_flight(
        &mut self,
        tag: impl Into<HeroTag>,
        duration_secs: f32,
        curve: EasingCurve,
        reverse_curve: Option<EasingCurve>,
    ) -> bool {
        self.request_flight(
            HeroFlightRequest::new(tag, duration_secs)
                .curve(curve)
                .reverse_curve(reverse_curve)
                .direction(HeroFlightDirection::Pop),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ClosureHeroRectTween, CreateHeroRectTween, Hero, HeroCreateRectTween, HeroFlightRequest,
        HeroMode, HeroRegistry, HeroState, HeroTag, LinearHeroRectTween, ReducedMotionStyle,
    };
    use crate::motion::curve::EasingCurve;
    use bevy::ecs::world::World;
    use bevy::math::Vec2;

    #[test]
    fn hero_tag_typed_and_string_identities_differ() {
        assert_eq!(HeroTag::from("avatar").as_str(), Some("avatar"));
        assert_eq!(
            HeroTag::typed::<u32>(),
            HeroTag::from(std::any::TypeId::of::<u32>())
        );
        assert_ne!(HeroTag::from("avatar"), HeroTag::typed::<u32>());
        assert_eq!(HeroTag::typed::<u32>().as_str(), None);
        assert!(HeroTag::typed::<u32>().is_typed());
        assert!(!HeroTag::from("avatar").is_typed());
        assert_eq!(HeroTag::from("avatar").to_string(), "avatar");
    }

    #[test]
    fn hero_reverse_flight_mirrors_the_curve() {
        let mut hero = HeroState::new("avatar");
        hero.default_curve = EasingCurve::EaseOutCubic;
        hero.start_with_default_curve(
            Vec2::ZERO,
            Vec2::new(10.0, 10.0),
            Vec2::new(100.0, 50.0),
            Vec2::new(20.0, 20.0),
            1.0,
        );
        let _ = hero.step(0.5, false, ReducedMotionStyle::Snap);
        let mid_origin = hero.origin();

        hero.reverse_flight();
        // The return leg uses the flipped curve...
        assert_eq!(
            hero.flight.curve,
            EasingCurve::EaseOutCubic
                .try_flipped()
                .unwrap_or(EasingCurve::Linear)
        );
        // ...starts exactly where the outbound flight was interrupted...
        assert!((hero.origin() - mid_origin).length() < 1e-6);
        // ...and lands back on the original source rect after the
        // travelled half of the duration.
        assert!(!hero.step(0.49, false, ReducedMotionStyle::Snap));
        assert!(hero.step(0.02, false, ReducedMotionStyle::Snap));
        assert!((hero.origin() - Vec2::ZERO).length() < 1e-6);
        assert!((hero.size() - Vec2::new(10.0, 10.0)).length() < 1e-6);
    }

    #[test]
    fn hero_arc_midpoint_differs_from_lerp_midpoint() {
        let mut hero = HeroState::new("avatar");
        hero.arc_control = Some(Vec2::new(50.0, 80.0));
        hero.default_curve = EasingCurve::Linear;
        hero.start_with_default_curve(
            Vec2::ZERO,
            Vec2::new(10.0, 10.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(10.0, 10.0),
            1.0,
        );
        let _ = hero.step(0.5, false, ReducedMotionStyle::Snap);
        // Quadratic Bézier midpoint: 0.25·(0,0) + 0.5·(50,80) + 0.25·(100,0)
        // = (50, 40); the straight lerp midpoint would be (50, 0).
        let origin = hero.origin();
        assert!(
            (origin - Vec2::new(50.0, 40.0)).length() < 1e-6,
            "origin {origin}"
        );
        assert!((origin - Vec2::new(50.0, 0.0)).length() > 1.0);
    }

    #[test]
    fn hero_update_destination_lands_on_new_rect_without_jumping() {
        let mut hero = HeroState::new("avatar");
        hero.default_curve = EasingCurve::Linear;
        hero.start_with_default_curve(
            Vec2::ZERO,
            Vec2::new(10.0, 10.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(10.0, 10.0),
            1.0,
        );
        let _ = hero.step(0.5, false, ReducedMotionStyle::Snap);
        let before = hero.origin();

        hero.update_destination(Vec2::new(200.0, 100.0), Vec2::new(30.0, 5.0));
        assert!(
            (hero.origin() - before).length() < 1e-6,
            "no jump at retarget"
        );
        // Remaining half of the leg at the new destination.
        assert!(hero.step(0.5, false, ReducedMotionStyle::Snap));
        assert!((hero.origin() - Vec2::new(200.0, 100.0)).length() < 1e-6);
        assert!((hero.size() - Vec2::new(30.0, 5.0)).length() < 1e-6);
    }

    #[test]
    fn hero_arc_divert_recomputes_control_and_lands_exactly() {
        // WP-13 divert fix: the control point is subdivided at the
        // current eased progress (de Casteljau) instead of keeping the
        // stale absolute point.
        let mut hero = HeroState::new("avatar");
        hero.arc_control = Some(Vec2::new(50.0, 80.0));
        hero.default_curve = EasingCurve::Linear;
        hero.start_with_default_curve(
            Vec2::ZERO,
            Vec2::new(10.0, 10.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(10.0, 10.0),
            1.0,
        );
        let _ = hero.step(0.5, false, ReducedMotionStyle::Snap);
        let before = hero.origin();
        assert!((before - Vec2::new(50.0, 40.0)).length() < 1e-6);

        hero.update_destination(Vec2::new(200.0, 100.0), Vec2::new(30.0, 5.0));
        // No jump at the divert instant...
        assert!(
            (hero.origin() - before).length() < 1e-6,
            "no jump at divert"
        );
        // ...the new control is the subdivision point
        // (50,80).lerp((100,0), 0.5) = (75,40)...
        assert_eq!(hero.arc_control, Some(Vec2::new(75.0, 40.0)));
        // ...so the new leg's midpoint is
        // 0.25·(50,40) + 0.5·(75,40) + 0.25·(200,100) = (100,55)
        // (keeping the stale (50,80) control would give (87.5,75)).
        let _ = hero.step(0.25, false, ReducedMotionStyle::Snap);
        let mid = hero.origin();
        assert!(
            (mid - Vec2::new(100.0, 55.0)).length() < 1e-3,
            "diverted arc midpoint {mid}"
        );
        // Arrival lands exactly on the new destination.
        assert!(hero.step(0.25, false, ReducedMotionStyle::Snap));
        assert!(
            (hero.origin() - Vec2::new(200.0, 100.0)).length() < 1e-3,
            "diverted flight lands on target origin"
        );
        assert!((hero.size() - Vec2::new(30.0, 5.0)).length() < 1e-3);
    }

    #[test]
    fn hero_arc_reverse_retraces_outbound_path() {
        let mut hero = HeroState::new("avatar");
        hero.arc_control = Some(Vec2::new(50.0, 80.0));
        hero.default_curve = EasingCurve::Linear;
        hero.start_with_default_curve(
            Vec2::ZERO,
            Vec2::new(10.0, 10.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(10.0, 10.0),
            1.0,
        );
        let _ = hero.step(0.5, false, ReducedMotionStyle::Snap);

        hero.reverse_flight();
        // Subdivided control: (0,0).lerp((50,80), 0.5) = (25,40).
        assert_eq!(hero.arc_control, Some(Vec2::new(25.0, 40.0)));
        // Halfway back (half of the 0.5 s return leg) the flight is at
        // the outbound curve's t=0.25 point (25,30): the arc retraces.
        let _ = hero.step(0.25, false, ReducedMotionStyle::Snap);
        let mid = hero.origin();
        assert!(
            (mid - Vec2::new(25.0, 30.0)).length() < 1e-6,
            "retraced midpoint {mid}"
        );
        assert!(hero.step(0.25, false, ReducedMotionStyle::Snap));
        assert!((hero.origin() - Vec2::ZERO).length() < 1e-6);
    }

    #[test]
    fn hero_arc_divert_subdivides_at_eased_progress_but_times_linearly() {
        // Regression: the de Casteljau subdivision point is a point on
        // the eased Bézier, so it must use the eased progress; the
        // remaining duration stays the linear remaining fraction.
        // With EaseIn at the temporal midpoint the eased progress is
        // ~0.315, not 0.5 — subdividing at 0.5 (the old code) put the
        // control point at (75, 40) instead of
        // (50,80).lerp((100,0), easeIn(0.5)).
        let mut hero = HeroState::new("avatar");
        hero.arc_control = Some(Vec2::new(50.0, 80.0));
        hero.default_curve = EasingCurve::EaseIn;
        hero.start_with_default_curve(
            Vec2::ZERO,
            Vec2::new(10.0, 10.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(10.0, 10.0),
            1.0,
        );
        let _ = hero.step(0.5, false, ReducedMotionStyle::Snap);
        let eased = EasingCurve::EaseIn.ease(0.5);
        assert!(
            (eased - 0.5).abs() > 0.1,
            "EaseIn midpoint must differ from linear: {eased}"
        );

        hero.update_destination(Vec2::new(200.0, 100.0), Vec2::new(30.0, 5.0));
        let expected_control = Vec2::new(50.0, 80.0).lerp(Vec2::new(100.0, 0.0), eased);
        assert_eq!(hero.arc_control, Some(expected_control));
        // Remaining duration: linear remaining fraction (half the leg).
        assert!(
            (hero.flight.duration_secs - 0.5).abs() < 1e-6,
            "remaining secs {}",
            hero.flight.duration_secs
        );
    }

    #[test]
    fn hero_arc_reverse_subdivides_at_eased_progress_but_times_linearly() {
        let mut hero = HeroState::new("avatar");
        hero.arc_control = Some(Vec2::new(50.0, 80.0));
        hero.default_curve = EasingCurve::EaseIn;
        hero.start_with_default_curve(
            Vec2::ZERO,
            Vec2::new(10.0, 10.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(10.0, 10.0),
            1.0,
        );
        let _ = hero.step(0.5, false, ReducedMotionStyle::Snap);
        let eased = EasingCurve::EaseIn.ease(0.5);

        hero.reverse_flight();
        let expected_control = Vec2::ZERO.lerp(Vec2::new(50.0, 80.0), eased);
        assert_eq!(hero.arc_control, Some(expected_control));
        assert!(
            (hero.flight.duration_secs - 0.5).abs() < 1e-6,
            "return leg secs {}",
            hero.flight.duration_secs
        );
    }

    #[test]
    fn hero_builder_carries_default_curve_and_arc() {
        let hero = Hero::new("avatar")
            .curve(EasingCurve::EaseInOut)
            .arc_control_point(Vec2::new(1.0, 2.0));
        assert_eq!(hero.default_curve, EasingCurve::EaseInOut);
        assert_eq!(hero.arc_control, Some(Vec2::new(1.0, 2.0)));
        // HeroState defaults to Flutter's fastOutSlowIn.
        assert_eq!(
            HeroState::new("x").default_curve,
            EasingCurve::FastOutSlowIn
        );
        assert_eq!(HeroState::new_typed::<u32>().tag, HeroTag::typed::<u32>());
        assert_eq!(Hero::typed::<u32>().tag, HeroTag::typed::<u32>());
    }

    #[test]
    fn create_rect_tween_factories_build_controls() {
        let begin = (Vec2::ZERO, Vec2::new(10.0, 10.0));
        let end = (Vec2::new(100.0, 50.0), Vec2::new(20.0, 20.0));
        assert_eq!(LinearHeroRectTween.arc_control(begin, end), None);
        let closure = ClosureHeroRectTween::new(|begin, end| Some(begin.0.lerp(end.0, 0.5)));
        assert_eq!(closure.arc_control(begin, end), Some(Vec2::new(50.0, 25.0)));
        let component = HeroCreateRectTween::from_fn(|_, _| Some(Vec2::new(1.0, 2.0)));
        assert_eq!(component.arc_control(begin, end), Some(Vec2::new(1.0, 2.0)));
    }

    #[test]
    fn registry_pairs_in_registration_order_and_honours_mode() {
        let mut world = World::new();
        let source = world.spawn_empty().id();
        let dest = world.spawn_empty().id();
        let spare = world.spawn_empty().id();

        let mut registry = HeroRegistry::new();
        assert!(registry.is_enabled());
        assert!(registry.register("avatar", source));
        assert_eq!(registry.pair("avatar"), None);
        assert!(registry.register("avatar", dest));
        assert_eq!(registry.pair("avatar"), Some((source, dest)));
        assert_eq!(registry.entities("avatar"), vec![source, dest]);
        assert_eq!(registry.count("avatar"), 2);
        assert!(registry.is_registered("avatar", dest));
        assert!(!registry.is_flying("avatar"));

        assert!(registry.start_flight("avatar", 0.3, EasingCurve::Linear, None,));
        assert_eq!(registry.pending_count(), 1);

        registry.set_mode(HeroMode::Disabled);
        assert!(!registry.is_enabled());
        assert!(!registry.start_flight("avatar", 0.3, EasingCurve::Linear, None,));
        assert!(!registry.request_flight(HeroFlightRequest::new("avatar", 0.3)));

        assert!(!registry.unregister("avatar", spare));
        assert!(registry.unregister_entity(dest));
        assert_eq!(registry.pair("avatar"), None);
        assert!(registry.unregister("avatar", source));
        assert_eq!(registry.count("avatar"), 0);
    }

    #[test]
    #[should_panic(expected = "already registered")]
    fn registry_duplicate_registration_asserts() {
        let mut world = World::new();
        let source = world.spawn_empty().id();
        let mut registry = HeroRegistry::new();
        assert!(registry.register("avatar", source));
        let _ = registry.register("avatar", source);
    }

    #[test]
    #[should_panic(expected = "more than two heroes share tag")]
    fn registry_third_hero_for_tag_asserts() {
        let mut world = World::new();
        let a = world.spawn_empty().id();
        let b = world.spawn_empty().id();
        let c = world.spawn_empty().id();
        let mut registry = HeroRegistry::new();
        assert!(registry.register("avatar", a));
        assert!(registry.register("avatar", b));
        let _ = registry.register("avatar", c);
    }
}
