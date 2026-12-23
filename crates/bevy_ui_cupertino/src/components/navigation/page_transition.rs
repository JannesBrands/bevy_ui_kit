use super::{
    ChildOf, Commands, Component, CupertinoTextDirection, CupertinoThemeData, Entity, On, Query,
    Res, Val,
};
use crate::components::shared::{reduced_motion, rtl_row_direction};
use crate::foundations::colors::CupertinoThemeScope;
use crate::foundations::scope::scoped_direction;
use bevy::color::Color;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::system::Commands as EcsCommands;
use bevy::math::Vec2;
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::time::Time;
use bevy::ui::{BackgroundColor, ComputedNode, Node, PositionType, UiTransform};
use bevy_ui_foundation::motion::ReducedMotionStyle;
use bevy_ui_foundation::{
    EasingCurve, PointerSpace, TickerGate, TimedCurve, UiMotionConfig, UiOpacity,
};

/// Duration of the page push/pop transition in milliseconds
/// (`kTransitionDuration` 500 ms, `cupertino/route.dart:155`).
pub const PAGE_TRANSITION_DURATION_MS: u32 = 500;

/// Duration of the settle animation after a back-swipe (`350 ms`,
/// `_kDroppedSwipePageAnimationDuration`, `cupertino/route.dart:35`),
/// scaled proportionally by the remaining distance.
pub const PAGE_BACK_SWIPE_SETTLE_DURATION_MS: u32 = 350;

/// Width of the left-edge back-gesture zone in logical pixels
/// (`_kBackGestureWidth`, 20 dp, `cupertino/route.dart:31`).
pub const PAGE_BACK_GESTURE_EDGE_DP: f32 = 20.0;

/// Minimum rightward fling velocity, in page widths per second, that
/// commits a back-swipe pop regardless of position
/// (`_kMinFlingVelocity`, 1.0 widths/s, `cupertino/route.dart:32`).
pub const PAGE_BACK_MIN_FLING_VELOCITY_PER_SEC: f32 = 1.0;

/// Presentation progress above which a slow back-swipe snaps back
/// instead of popping (Flutter's dropped-swipe stay rule keeps the
/// page when more than half of it is still shown).
pub const PAGE_BACK_SWIPE_STAY_PROGRESS: f32 = 0.5;

/// How a page transition moves (Flutter's two route transitions,
/// `cupertino/route.dart:533-670`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoPageTransitionMode {
    /// Horizontal slide: the incoming page slides in from the right
    /// (`(1, 0) -> 0`) while the outgoing page parallaxes to
    /// `(-1/3, 0)`.
    #[default]
    Slide,
    /// Fullscreen-dialog slide: the incoming page rises from the
    /// bottom (`(0, 1) -> 0`); the outgoing page does not move.
    FullscreenDialog,
}

impl CupertinoPageTransitionMode {
    /// Every mode in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Slide, Self::FullscreenDialog];

    /// Returns `true` for [`Self::FullscreenDialog`].
    #[must_use]
    pub const fn is_fullscreen_dialog(self) -> bool {
        matches!(self, Self::FullscreenDialog)
    }
}

/// Outcome of a back-swipe release.
///
/// The host decides what a pop means (there is no navigator stack
/// here), so the transition only reports the decision through
/// [`CupertinoBackSwipe`] and settles the page transform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoBackSwipeDecision {
    /// The swipe committed: settle to dismissed and emit
    /// [`CupertinoBackSwipe`].
    Pop,
    /// The swipe fell short: settle back to presented, no event.
    Stay,
}

impl CupertinoBackSwipeDecision {
    /// Every decision in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Pop, Self::Stay];

    /// Returns `true` for [`Self::Pop`].
    #[must_use]
    pub const fn is_pop(self) -> bool {
        matches!(self, Self::Pop)
    }
}

/// Emitted when a back-swipe commits to popping the page.
///
/// A fling past [`PAGE_BACK_MIN_FLING_VELOCITY_PER_SEC`] widths/s, or
/// a release below [`PAGE_BACK_SWIPE_STAY_PROGRESS`] presentation,
/// commits. Pages outside a navigator leave the pop to the host; a
/// page route inside a [`super::CupertinoNavigator`] is popped by
/// the navigator layer itself (WP-21-2/CUP-16, which registers the
/// consuming observer).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoBackSwipe {
    /// The page entity being swiped back.
    pub entity: Entity,
}

/// Page-transition driver attached to a host page entity.
///
/// Flutter drives the incoming/outgoing pair from route animations
/// (`CupertinoPageTransition`, `cupertino/route.dart:533-670`): the
/// incoming page slides `(1, 0) -> 0` over 500 ms with
/// `fastEaseInToSlowEaseOut` while the outgoing page parallaxes to
/// `-1/3` under `linearToEaseOut`; fullscreen-dialog routes rise
/// from the bottom and leave the outgoing page still. This
/// component owns the two pages' `UiTransform` translations while
/// attached (`step_cupertino_page_transitions_system` paints them);
/// the host owns spawning, removing, and popping pages.
///
/// Attach it to the *incoming* page. Register the back-swipe
/// observers with [`observe_cupertino_page_transition`] where edge
/// swipes should work. The navigator layer
/// ([`super::CupertinoNavigator`], WP-21-2/CUP-16) sits on top of
/// this driver: it pushes/pops routes (initially settled, outgoing
/// page wired here), pairs hero tags, and despawns popped routes
/// once this transition settles at progress `0`. One approximation:
/// Flutter shapes reverse legs with flipped curves
/// (`route.dart:536,660`); here the raw progress runs linearly and
/// the offsets shape it statelessly, so push and pop legs share one
/// shaping.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoPageTransition {
    /// Page underneath the incoming one (parallaxed in slide mode).
    pub outgoing: Option<Entity>,
    /// Slide vs. fullscreen-dialog motion.
    pub mode: CupertinoPageTransitionMode,
    /// Raw (unshaped) transition controller value `0.0..=1.0`
    /// (`0` dismissed, `1` presented), animated over
    /// [`PAGE_TRANSITION_DURATION_MS`] with a linear curve; the
    /// shaped offsets derive from it in
    /// [`Self::incoming_offset`] / [`Self::outgoing_offset`].
    pub progress_curve: TimedCurve,
    /// Interactive back-swipe progress while a drag is in flight
    /// (`Some` overrides the curve until release settles it).
    pub drag_progress: Option<f32>,
    /// Window x where the current back-swipe drag started.
    pub swipe_start_x: Option<f32>,
    /// Smoothed rightward drag velocity in page widths per second.
    pub swipe_velocity: f32,
    /// Writing direction (Flutter's `Directionality`,
    /// `cupertino/route.dart:562,676,782-787`): slides and the
    /// back-gesture edge mirror under RTL. The step system refreshes
    /// it from the theme resource when one is registered; hosts
    /// driving transitions headlessly set it directly
    /// ([`Self::with_direction`]).
    pub direction: CupertinoTextDirection,
    /// Whether the edge back-swipe is enabled (Flutter's
    /// `popGestureEnabled`, `cupertino/route.dart:204,254`).
    pub pop_gesture_enabled: bool,
    /// Start-edge drag area in dp before the 20 dp floor (Flutter's
    /// `max(MediaQuery.padding.start, _kBackGestureWidth)`,
    /// `cupertino/route.dart:794-804`): pass the safe-area start
    /// inset (left in LTR, right in RTL) here; the effective zone is
    /// `max(edge_inset_dp, PAGE_BACK_GESTURE_EDGE_DP)`.
    pub edge_inset_dp: f32,
}

/// Raw controller duration of a fresh push/pop in seconds.
const fn transition_duration_secs() -> f32 {
    crate::u32_to_f32(PAGE_TRANSITION_DURATION_MS) / 1000.0
}

/// Settle duration of a back-swipe release in seconds (full leg).
const fn settle_duration_secs() -> f32 {
    crate::u32_to_f32(PAGE_BACK_SWIPE_SETTLE_DURATION_MS) / 1000.0
}

impl CupertinoPageTransition {
    /// Creates a push transition (progress `0`) sliding in over the
    /// outgoing page, if any.
    #[must_use]
    pub fn new(outgoing: Option<Entity>) -> Self {
        Self {
            outgoing,
            mode: CupertinoPageTransitionMode::Slide,
            progress_curve: TimedCurve::new(
                0.0,
                1.0,
                transition_duration_secs(),
                EasingCurve::Linear,
            ),
            drag_progress: None,
            swipe_start_x: None,
            swipe_velocity: 0.0,
            direction: CupertinoTextDirection::Ltr,
            pop_gesture_enabled: true,
            edge_inset_dp: PAGE_BACK_GESTURE_EDGE_DP,
        }
    }

    /// Creates a push transition over a known outgoing page.
    #[must_use]
    pub fn with_outgoing(outgoing: Entity) -> Self {
        Self::new(Some(outgoing))
    }

    /// Creates a fullscreen-dialog push (bottom-up) transition.
    #[must_use]
    pub fn fullscreen_dialog(outgoing: Option<Entity>) -> Self {
        Self {
            mode: CupertinoPageTransitionMode::FullscreenDialog,
            ..Self::new(outgoing)
        }
    }

    /// Creates a settled (fully presented) transition — for pages
    /// mounted without a push animation that still want back-swipe.
    #[must_use]
    pub fn settled(outgoing: Option<Entity>, mode: CupertinoPageTransitionMode) -> Self {
        Self {
            outgoing,
            mode,
            progress_curve: TimedCurve::settled_at(1.0),
            drag_progress: None,
            swipe_start_x: None,
            swipe_velocity: 0.0,
            direction: CupertinoTextDirection::Ltr,
            pop_gesture_enabled: true,
            edge_inset_dp: PAGE_BACK_GESTURE_EDGE_DP,
        }
    }

    /// Sets the writing direction (see the `direction` field).
    #[must_use]
    pub const fn with_direction(mut self, direction: CupertinoTextDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Enables or disables the edge back-swipe (Flutter's
    /// `popGestureEnabled`).
    #[must_use]
    pub const fn pop_gesture_enabled(mut self, enabled: bool) -> Self {
        self.pop_gesture_enabled = enabled;
        self
    }

    /// Sets the start-edge safe-area inset in dp (see the
    /// `edge_inset_dp` field); the effective drag zone floors at
    /// [`PAGE_BACK_GESTURE_EDGE_DP`].
    #[must_use]
    pub const fn edge_inset_dp(mut self, inset_dp: f32) -> Self {
        self.edge_inset_dp = inset_dp.max(0.0);
        self
    }

    /// Current raw presentation in `0.0..=1.0`, including an
    /// in-flight back-swipe drag.
    #[must_use]
    pub fn progress(&self) -> f32 {
        self.drag_progress
            .unwrap_or_else(|| self.progress_curve.value())
            .clamp(0.0, 1.0)
    }

    /// Returns `true` while the push/settle animation is running
    /// (not while a drag overrides it).
    #[must_use]
    pub const fn is_transitioning(&self) -> bool {
        self.drag_progress.is_none() && !self.progress_curve.is_complete()
    }

    /// Incoming page offset as a fraction of its own size. Slide
    /// mode shapes the primary curve with `fastEaseInToSlowEaseOut`
    /// (`cupertino/route.dart:533-549`) and enters from the end edge
    /// (`(1, 0)` LTR, mirrored under RTL via the directional
    /// `SlideTransition`, `:562-572`); fullscreen dialogs shape with
    /// `linearToEaseOut` (`:654-661`) and rise from the bottom.
    #[must_use]
    pub fn incoming_offset(&self) -> Vec2 {
        match self.mode {
            CupertinoPageTransitionMode::Slide => {
                let shaped = EasingCurve::FastEaseInToSlowEaseOut.ease(self.progress());
                let sign = if self.direction.is_rtl() { -1.0 } else { 1.0 };
                Vec2::new(sign * (1.0 - shaped), 0.0)
            }
            CupertinoPageTransitionMode::FullscreenDialog => {
                let shaped = EasingCurve::LinearToEaseOut.ease(self.progress());
                Vec2::new(0.0, 1.0 - shaped)
            }
        }
    }

    /// Outgoing page offset as a fraction of its own size, shaped
    /// by `linearToEaseOut` (Flutter's secondary curve,
    /// `cupertino/route.dart:538-553`): slide mode parallaxes to
    /// `(-1/3, 0)` (mirrored under RTL); fullscreen dialogs leave the
    /// outgoing page still (`canTransitionTo` is false for a
    /// fullscreen-dialog successor, `:165-167`), and pages without
    /// an outgoing page do not move either.
    #[must_use]
    pub fn outgoing_offset(&self) -> Vec2 {
        if self.outgoing.is_none() || self.mode.is_fullscreen_dialog() {
            return Vec2::ZERO;
        }
        let shaped = EasingCurve::LinearToEaseOut.ease(self.progress());
        let sign = if self.direction.is_rtl() { -1.0 } else { 1.0 };
        Vec2::new(sign * -shaped / 3.0, 0.0)
    }

    /// Effective back-gesture drag zone width in dp: the start-edge
    /// safe-area inset floored at [`PAGE_BACK_GESTURE_EDGE_DP`]
    /// (Flutter's `max(dragAreaWidth, _kBackGestureWidth)`,
    /// `cupertino/route.dart:794-804`).
    #[must_use]
    pub fn effective_edge_dp(&self) -> f32 {
        let inset = if self.edge_inset_dp.is_finite() && self.edge_inset_dp > 0.0 {
            self.edge_inset_dp
        } else {
            0.0
        };
        inset.max(PAGE_BACK_GESTURE_EDGE_DP)
    }

    /// Advances the push/settle animation. Returns `true` while the
    /// progress changed (a drag in flight drives it instead).
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        if self.drag_progress.is_some() {
            return false;
        }
        self.progress_curve.step(dt_secs, reduced_motion)
    }

    /// Accrues muted elapsed time without completing (WP-27-3/
    /// C-L16, ANIM-15): the progress curve's clock keeps running
    /// while the `TickerMode` gate is disabled (a drag in flight
    /// stays pointer-driven and is unaffected, mirroring
    /// [`Self::advance`]); the step system suppresses every paint
    /// until re-enabled, when the page jumps to its wall-clock
    /// offset.
    pub fn advance_muted(&mut self, dt_secs: f32, reduced_motion: bool) {
        if self.drag_progress.is_some() {
            return;
        }
        self.progress_curve
            .accrue_muted(dt_secs, reduced_motion, ReducedMotionStyle::Snap);
    }

    /// Animates back to fully presented over the transition duration.
    pub fn present(&mut self) {
        self.retarget(1.0, transition_duration_secs());
    }

    /// Animates to dismissed over the transition duration.
    pub fn dismiss(&mut self) {
        self.retarget(0.0, transition_duration_secs());
    }

    /// Retargets the raw curve from the current progress.
    fn retarget(&mut self, target: f32, full_duration_secs: f32) {
        let current = self.progress();
        self.drag_progress = None;
        self.swipe_start_x = None;
        self.swipe_velocity = 0.0;
        let distance = (target - current).abs();
        self.progress_curve = TimedCurve::new(
            current,
            target,
            full_duration_secs * distance,
            EasingCurve::Linear,
        );
    }

    /// Starts a back-swipe drag at window x `start_x` (LTR form):
    /// accepted only inside the effective edge zone
    /// ([`Self::effective_edge_dp`]) and only while the pop gesture
    /// is enabled. Returns `true` when the drag was taken over.
    #[must_use]
    pub fn begin_drag(&mut self, start_x: f32) -> bool {
        if !self.pop_gesture_enabled
            || !start_x.is_finite()
            || start_x < 0.0
            || start_x >= self.effective_edge_dp()
        {
            return false;
        }
        self.swipe_start_x = Some(start_x);
        self.drag_progress = Some(self.progress());
        self.swipe_velocity = 0.0;
        true
    }

    /// Direction-aware drag start (WP-12/C40): in LTR the zone is
    /// the left edge (`x < edge`), in RTL the right edge
    /// (`x > page_width - edge`), matching Flutter's directional
    /// start edge (`cupertino/route.dart:794-808`). Falls back to
    /// [`Self::begin_drag`] semantics without a finite page width.
    #[must_use]
    pub fn begin_drag_from(&mut self, start_x: f32, page_width_px: f32) -> bool {
        if !self.pop_gesture_enabled || !start_x.is_finite() {
            return false;
        }
        if self.direction.is_rtl() && page_width_px.is_finite() && page_width_px > 0.0 {
            let edge = self.effective_edge_dp();
            if start_x <= page_width_px - edge || start_x > page_width_px {
                return false;
            }
            self.swipe_start_x = Some(start_x);
            self.drag_progress = Some(self.progress());
            self.swipe_velocity = 0.0;
            return true;
        }
        self.begin_drag(start_x)
    }

    /// Returns `true` while a back-swipe drag is in flight.
    #[must_use]
    pub const fn is_dragging(&self) -> bool {
        self.drag_progress.is_some()
    }

    /// Folds one drag update into the interactive progress: the
    /// page follows the finger, so `distance_px` rightward over a
    /// `page_width_px` page lowers the raw progress from `1`.
    /// Returns `true` when a drag is in flight.
    #[must_use]
    pub fn drag_update(&mut self, distance_px: f32, page_width_px: f32) -> bool {
        if self.drag_progress.is_none()
            || !distance_px.is_finite()
            || !page_width_px.is_finite()
            || page_width_px <= 0.0
        {
            return false;
        }
        self.drag_progress = Some((1.0 - distance_px / page_width_px).clamp(0.0, 1.0));
        true
    }

    /// Folds one incremental drag delta into the interactive
    /// progress (Flutter's `controller.value -= delta`,
    /// `cupertino/route.dart:844-846`): `delta_logical_px` is
    /// already direction-converted (positive = pop direction), so
    /// in-flight progress is preserved across updates instead of
    /// being recomputed from the drag start. Returns `true` when a
    /// drag is in flight.
    #[must_use]
    pub fn drag_update_delta(&mut self, delta_logical_px: f32, page_width_px: f32) -> bool {
        if self.drag_progress.is_none()
            || !delta_logical_px.is_finite()
            || !page_width_px.is_finite()
            || page_width_px <= 0.0
        {
            return false;
        }
        let next = self.progress() - delta_logical_px / page_width_px;
        self.drag_progress = Some(next.clamp(0.0, 1.0));
        true
    }

    /// Folds one velocity sample (page widths per second,
    /// positive rightward) into the release estimate (EMA).
    pub fn record_drag_velocity(&mut self, sample_per_sec: f32) {
        if !sample_per_sec.is_finite() {
            return;
        }
        self.swipe_velocity = self.swipe_velocity.mul_add(0.7, sample_per_sec * 0.3);
    }

    /// Ends a back-swipe with the logical release velocity (page
    /// widths per second, positive in the pop direction — RTL
    /// drags arrive already negated, `cupertino/route.dart:782-787`)
    /// and settles over the proportional 350 ms leg. Flutter's rule
    /// (`cupertino/route.dart:867-874`): at or past
    /// [`PAGE_BACK_MIN_FLING_VELOCITY_PER_SEC`] the fling direction
    /// decides (`animateForward = velocity <= 0`, i.e. a backward
    /// fling stays even past halfway and a forward fling pops even
    /// near-presented); below it, presentation above the stay
    /// threshold stays and anything else pops.
    #[must_use]
    pub fn drag_end(&mut self, velocity_per_sec: f32) -> CupertinoBackSwipeDecision {
        let velocity = if velocity_per_sec.is_finite() {
            velocity_per_sec
        } else {
            self.swipe_velocity
        };
        let animate_forward = if velocity.abs() >= PAGE_BACK_MIN_FLING_VELOCITY_PER_SEC {
            velocity <= 0.0
        } else {
            self.progress() > PAGE_BACK_SWIPE_STAY_PROGRESS
        };
        let decision = if animate_forward {
            CupertinoBackSwipeDecision::Stay
        } else {
            CupertinoBackSwipeDecision::Pop
        };
        let target = if decision.is_pop() { 0.0 } else { 1.0 };
        self.retarget(target, settle_duration_secs());
        decision
    }
}

impl Default for CupertinoPageTransition {
    /// A settled slide transition with no outgoing page (back-swipe
    /// ready, no push animation).
    fn default() -> Self {
        Self::settled(None, CupertinoPageTransitionMode::Slide)
    }
}

/// Registers the back-swipe observers on a page entity.
///
/// The entity carries [`CupertinoPageTransition`]: edge drags
/// (starting inside [`PAGE_BACK_GESTURE_EDGE_DP`]) drive the
/// interactive progress, and a committing release emits
/// [`CupertinoBackSwipe`].
pub fn observe_cupertino_page_transition(commands: &mut Commands, entity: Entity) {
    commands
        .entity(entity)
        .observe(on_page_back_drag_start)
        .observe(on_page_back_drag)
        .observe(on_page_back_drag_end);
}

/// Nearest ancestor (or self) carrying a page transition, per
/// the `has_transition` predicate over the caller's query.
fn nearest_transition(
    entity: Entity,
    parents: &Query<&ChildOf>,
    mut has_transition: impl FnMut(Entity) -> bool,
) -> Option<Entity> {
    let mut current = Some(entity);
    while let Some(candidate) = current {
        if has_transition(candidate) {
            return Some(candidate);
        }
        current = parents.get(candidate).ok().map(ChildOf::parent);
    }
    None
}

/// Logical width of a page for drag normalisation, falling back to
/// a 800 dp reference in headless runs without a layout pass.
fn page_width_px(nodes: &Query<&ComputedNode>, page: Entity) -> f32 {
    if let Ok(computed) = nodes.get(page) {
        let inverse = computed.inverse_scale_factor;
        let inverse = if inverse.is_finite() && inverse > 0.0 {
            inverse
        } else {
            1.0
        };
        let width = computed.size().x * inverse;
        if width.is_finite() && width > 0.0 {
            return width;
        }
    }
    800.0
}

/// Observer: a drag starting inside the (directional) edge zone
/// begins the interactive back-swipe on the nearest transition page.
fn on_page_back_drag_start(
    start: On<PointerDragStart>,
    parents: Query<&ChildOf>,
    mut transitions: Query<&mut CupertinoPageTransition>,
    nodes: Query<&ComputedNode>,
    space: PointerSpace,
) {
    let Some(page) = nearest_transition(start.entity, &parents, |entity| {
        transitions.get(entity).is_ok()
    }) else {
        return;
    };
    let width = page_width_px(&nodes, page);
    if let Ok(mut transition) = transitions.get_mut(page) {
        let _ = transition.begin_drag_from(space.to_dp(start.pointer.position).x, width);
    }
}

/// Observer: drag updates drive the interactive progress and the
/// release-velocity estimate.
fn on_page_back_drag(
    drag: On<PointerDrag>,
    time: Option<Res<Time>>,
    parents: Query<&ChildOf>,
    mut transitions: Query<&mut CupertinoPageTransition>,
    nodes: Query<&ComputedNode>,
    space: PointerSpace,
) {
    let delta = space.to_dp(drag.delta);
    let Some(page) = nearest_transition(drag.entity, &parents, |entity| {
        transitions.get(entity).is_ok()
    }) else {
        return;
    };
    let width = page_width_px(&nodes, page);
    let dt = time.as_deref().map_or_default(Time::delta_secs);
    let Ok(mut transition) = transitions.get_mut(page) else {
        return;
    };
    // Flutter converts deltas/velocities to logical coordinates
    // (negated under RTL, `cupertino/route.dart:782-787`) and folds
    // them incrementally (`controller.value -= delta`, `:844-846`).
    let sign = if transition.direction.is_rtl() {
        -1.0
    } else {
        1.0
    };
    let logical_delta = sign * delta.x;
    if transition.is_dragging() && dt.is_finite() && dt > 0.0 && logical_delta.is_finite() {
        transition.record_drag_velocity(logical_delta / dt / width);
    }
    let _ = transition.drag_update_delta(logical_delta, width);
}

/// Observer: ending the drag settles the page and, on a committing
/// swipe, emits [`CupertinoBackSwipe`] for the host to pop.
fn on_page_back_drag_end(
    end: On<PointerDragEnd>,
    parents: Query<&ChildOf>,
    mut transitions: Query<&mut CupertinoPageTransition>,
    mut commands: EcsCommands,
) {
    let Some(page) = nearest_transition(end.entity, &parents, |entity| {
        transitions.get(entity).is_ok()
    }) else {
        return;
    };
    let Ok(mut transition) = transitions.get_mut(page) else {
        return;
    };
    if !transition.is_dragging() {
        return;
    }
    let velocity = transition.swipe_velocity;
    let decision = transition.drag_end(velocity);
    if decision.is_pop() {
        commands.trigger(CupertinoBackSwipe { entity: page });
    }
}

/// Advances every page transition and paints the incoming/outgoing
/// `UiTransform` translations from the shaped offsets. Reduced
/// motion snaps to the end of the current leg.
///
/// `TickerMode` gate (WP-27-3/C-L16, ANIM-15): pages under a
/// disabled gate accrue their progress clock without any transform
/// or shadow paint and jump to the wall-clock offset on
/// re-enable.
pub fn step_cupertino_page_transitions_system(
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    motion: Option<Res<UiMotionConfig>>,
    mut transitions: Query<(Entity, &mut CupertinoPageTransition)>,
    mut transforms: Query<&mut UiTransform>,
    mut shadows: Query<(&CupertinoPageEdgeShadow, &mut UiOpacity)>,
    theme_scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    ticker_gate: TickerGate,
) {
    let dt = time.as_deref().map_or_default(Time::delta_secs);
    let rm = reduced_motion(theme.as_deref(), motion.as_deref());
    let mut painted: Vec<(Entity, Vec2, Option<(Entity, Vec2)>)> = Vec::new();
    let mut shadow_fades: Vec<(Entity, f32)> = Vec::new();
    for (page, mut transition) in &mut transitions {
        if !ticker_gate.allows(page) {
            transition.advance_muted(dt, rm);
            continue;
        }
        // Directionality comes from the theme (Flutter reads it from
        // context, `cupertino/route.dart:562`); headless hosts
        // without the resource keep their field value. WP-24-7/CUP-F02:
        // a `CupertinoThemeScope` governing the page supplies the
        // direction instead of the global resource.
        if let Some(theme) = theme.as_deref() {
            transition.direction = scoped_direction(page, theme, &theme_scopes, &parents);
        }
        let _ = transition.advance(dt, rm);
        let incoming = transition.incoming_offset();
        let outgoing = transition
            .outgoing
            .map(|outgoing| (outgoing, transition.outgoing_offset()));
        // Primary shadow curve (`linearToEaseOut`, route.dart:
        // 543-546), slide mode only.
        let shadow = if transition.mode.is_fullscreen_dialog() {
            0.0
        } else {
            EasingCurve::LinearToEaseOut.ease(transition.progress())
        };
        shadow_fades.push((page, shadow));
        painted.push((page, incoming, outgoing));
    }
    for (marker, mut opacity) in &mut shadows {
        if let Some((_, fade)) = shadow_fades.iter().find(|(page, _)| *page == marker.page)
            && (opacity.0 - fade).abs() > f32::EPSILON
        {
            opacity.0 = *fade;
        }
    }
    // Two passes: every incoming translation first, then every
    // outgoing parallax. `painted` follows arbitrary ECS archetype
    // iteration order, so a single pass could let a settled page's
    // zero incoming offset overwrite the parallax an incoming page
    // wrote onto it earlier in the same frame. Painting outgoing
    // offsets last makes the active parallax always win.
    for (page, incoming, _) in &painted {
        if let Ok(mut transform) = transforms.get_mut(*page) {
            transform.translation = bevy::ui::Val2::new(
                Val::Percent(incoming.x * 100.0),
                Val::Percent(incoming.y * 100.0),
            );
        }
    }
    for (_, _, outgoing) in &painted {
        if let Some((outgoing, offset)) = outgoing
            && let Ok(mut transform) = transforms.get_mut(*outgoing)
        {
            transform.translation = bevy::ui::Val2::new(
                Val::Percent(offset.x * 100.0),
                Val::Percent(offset.y * 100.0),
            );
        }
    }
}

/// Marker for a page's start-edge shadow root (see
/// [`spawn_cupertino_page_edge_shadow`]); the step system drives its
/// `UiOpacity` from the primary shadow curve.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoPageEdgeShadow {
    /// Page the shadow belongs to.
    pub page: Entity,
}

/// Spawns the start-edge shadow of a slide-mode page.
///
/// Five stacked alpha strips (bytes 4→0, Flutter's
/// `[Color(0x04000000), transparent]` edge gradient,
/// `cupertino/route.dart:922-925`) in a 10 dp absolute row hugging
/// the directional start edge. `bevy_ui` has no gradient fill, so
/// the strips approximate the linear fade; the overall intensity
/// follows the transition progress (`linearToEaseOut` primary
/// shadow curve, `route.dart:543-546`) via
/// `step_cupertino_page_transitions_system`. Returns the shadow root.
#[must_use]
pub fn spawn_cupertino_page_edge_shadow(
    commands: &mut Commands,
    page: Entity,
    direction: CupertinoTextDirection,
) -> Entity {
    let rtl = direction.is_rtl();
    let root = commands
        .spawn((
            CupertinoPageEdgeShadow { page },
            UiOpacity(0.0),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                left: if rtl { Val::Auto } else { Val::Px(0.0) },
                right: if rtl { Val::Px(0.0) } else { Val::Auto },
                width: Val::Px(10.0),
                flex_direction: rtl_row_direction(direction),
                ..Node::default()
            },
            ChildOf(page),
        ))
        .id();
    for alpha in [4_u8, 3, 2, 1, 0] {
        commands.spawn((
            BackgroundColor(Color::srgba_u8(0, 0, 0, alpha)),
            Node {
                flex_grow: 1.0,
                height: Val::Percent(100.0),
                ..Node::default()
            },
            bevy::picking::Pickable::IGNORE,
            ChildOf(root),
        ));
    }
    root
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp_const,
    reason = "assertions on just-built transition fixtures and exact end offsets"
)]
mod tests {
    use super::*;
    use bevy::app::App;
    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{Pointer, PointerDrag, PointerDragEnd, PointerDragStart};
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    use bevy::prelude::MinimalPlugins;
    use bevy::ui::Node;
    use bevy_ui_foundation::TickerModeNode;

    fn entity(index: u32) -> Entity {
        Entity::from_bits(u64::from(index))
    }

    #[test]
    fn slide_transition_ends_at_exact_offsets() {
        let outgoing = entity(1);
        let mut transition = CupertinoPageTransition::with_outgoing(outgoing);
        assert_eq!(transition.incoming_offset(), Vec2::new(1.0, 0.0));
        assert_eq!(transition.outgoing_offset(), Vec2::ZERO);
        assert!(transition.advance(0.5, false));
        assert_eq!(transition.progress(), 1.0);
        assert_eq!(transition.incoming_offset(), Vec2::ZERO);
        assert_eq!(transition.outgoing_offset(), Vec2::new(-1.0 / 3.0, 0.0));
        assert!(!transition.advance(0.1, false), "settled curve stops");
    }

    #[test]
    fn fullscreen_transition_rises_from_bottom_and_stills_outgoing() {
        let outgoing = entity(2);
        let mut transition = CupertinoPageTransition::fullscreen_dialog(Some(outgoing));
        assert_eq!(transition.incoming_offset(), Vec2::new(0.0, 1.0));
        assert!(transition.advance(0.5, false));
        assert_eq!(transition.incoming_offset(), Vec2::ZERO);
        assert_eq!(transition.outgoing_offset(), Vec2::ZERO);
    }

    #[test]
    fn reduced_motion_snaps_to_presented() {
        let mut transition = CupertinoPageTransition::with_outgoing(entity(3));
        assert!(transition.advance(0.001, true));
        assert_eq!(transition.progress(), 1.0);
    }

    #[test]
    fn gated_page_transition_accrues_and_jumps_on_resume() {
        // WP-27-3/C-L16 (ANIM-15): under a disabled `TickerMode`
        // gate the 500 ms push accrues without painting; the
        // resume frame jumps to the presented offset.
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_systems(bevy::app::Update, step_cupertino_page_transitions_system);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )));
        let page = {
            let mut commands = app.world_mut().commands();
            let page = commands
                .spawn((
                    Node::default(),
                    UiTransform::default(),
                    CupertinoPageTransition::with_outgoing(entity(7)),
                ))
                .id();
            app.world_mut().flush();
            page
        };
        let translation_x = |app: &App| match app
            .world()
            .get::<UiTransform>(page)
            .expect("page transform")
            .translation
            .x
        {
            Val::Percent(p) => p,
            other => panic!("expected percent translation, got {other:?}"),
        };

        // Prime the manual clock (the first frame can carry a zero
        // delta) until a mid-push paint lands.
        let mut painted = 100.0;
        for _ in 0..3 {
            app.update();
            painted = translation_x(&app);
            if painted < 100.0 {
                break;
            }
        }
        assert!(
            painted > 0.0 && painted < 100.0,
            "mid-push paint: {painted}"
        );

        app.world_mut()
            .entity_mut(page)
            .insert(TickerModeNode { enabled: false });
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(
            translation_x(&app),
            painted,
            "no paint while the page transition is muted"
        );

        app.world_mut()
            .entity_mut(page)
            .insert(TickerModeNode { enabled: true });
        app.update();
        assert_eq!(
            translation_x(&app),
            0.0,
            "resume jumps to the presented offset (the accrued 500 ms ran out)"
        );
    }

    #[test]
    fn back_swipe_decisions_follow_fling_and_stay_rules() {
        // Slow release above the stay threshold snaps back.
        let mut stay = CupertinoPageTransition::settled(None, CupertinoPageTransitionMode::Slide);
        assert!(stay.begin_drag(5.0));
        assert!(stay.drag_update(320.0, 800.0));
        assert!((stay.progress() - 0.6).abs() < 1e-6);
        assert_eq!(stay.drag_end(0.0), CupertinoBackSwipeDecision::Stay);
        assert!(!stay.is_dragging());

        // Slow release below the threshold pops.
        let mut pop = CupertinoPageTransition::settled(None, CupertinoPageTransitionMode::Slide);
        assert!(pop.begin_drag(10.0));
        assert!(pop.drag_update(480.0, 800.0));
        assert_eq!(pop.drag_end(0.1), CupertinoBackSwipeDecision::Pop);

        // A hard fling pops even from near-presented.
        let mut fling = CupertinoPageTransition::settled(None, CupertinoPageTransitionMode::Slide);
        assert!(fling.begin_drag(0.0));
        assert!(fling.drag_update(40.0, 800.0));
        assert_eq!(fling.drag_end(1.5), CupertinoBackSwipeDecision::Pop);

        // Outside the 20 dp edge zone the drag never starts.
        let mut edge = CupertinoPageTransition::settled(None, CupertinoPageTransitionMode::Slide);
        assert!(!edge.begin_drag(25.0));
        assert!(!edge.drag_update(400.0, 800.0));
    }

    fn pointer_at(position: Vec2) -> Pointer {
        Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position,
            },
        )
    }

    #[test]
    fn back_swipe_observers_drive_and_emit() {
        use bevy::ecs::resource::Resource;
        use bevy::ecs::system::ResMut;

        #[derive(Resource, Default)]
        struct SwipeLog(Vec<Entity>);

        fn record(swipe: On<CupertinoBackSwipe>, mut log: Option<ResMut<SwipeLog>>) {
            if let Some(log) = log.as_mut() {
                log.0.push(swipe.entity);
            }
        }

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::foundations::CupertinoFoundationsPlugin);
        app.add_plugins(super::super::CupertinoNavigationPlugin);
        app.world_mut().init_resource::<SwipeLog>();
        app.world_mut().add_observer(record);

        let page = {
            let mut commands = app.world_mut().commands();
            let page = commands
                .spawn((
                    Node::default(),
                    UiTransform::default(),
                    CupertinoPageTransition::settled(None, CupertinoPageTransitionMode::Slide),
                ))
                .id();
            observe_cupertino_page_transition(&mut commands, page);
            app.world_mut().flush();
            page
        };
        let hit = HitData::new(Entity::PLACEHOLDER, 0.0, None, None);

        // Drag starts outside the edge zone: ignored entirely.
        app.world_mut().trigger(PointerDragStart {
            entity: page,
            pointer: pointer_at(Vec2::new(30.0, 100.0)),
            button: PointerButton::Primary,
            hit: hit.clone(),
        });
        app.world_mut().trigger(PointerDrag {
            entity: page,
            pointer: pointer_at(Vec2::new(400.0, 100.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(370.0, 0.0),
            delta: Vec2::new(370.0, 0.0),
        });
        app.update();
        assert_eq!(
            app.world()
                .get::<CupertinoPageTransition>(page)
                .unwrap()
                .progress(),
            1.0
        );

        // Edge drag past halfway, slow release: stay, no event.
        app.world_mut().trigger(PointerDragStart {
            entity: page,
            pointer: pointer_at(Vec2::new(5.0, 100.0)),
            button: PointerButton::Primary,
            hit,
        });
        app.world_mut().trigger(PointerDrag {
            entity: page,
            pointer: pointer_at(Vec2::new(245.0, 100.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(240.0, 0.0),
            delta: Vec2::new(240.0, 0.0),
        });
        app.update();
        assert!(
            app.world()
                .get::<CupertinoPageTransition>(page)
                .unwrap()
                .progress()
                < 0.9,
            "edge drag drives the page"
        );
        app.world_mut().trigger(PointerDragEnd {
            entity: page,
            pointer: pointer_at(Vec2::new(245.0, 100.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(240.0, 0.0),
        });
        app.update();
        assert!(
            app.world().resource::<SwipeLog>().0.is_empty(),
            "stay emits no back-swipe"
        );
    }

    #[test]
    fn rtl_mirrors_offsets_and_the_drag_edge() {
        // Flutter's directional SlideTransition mirrors the slide
        // under RTL (`cupertino/route.dart:562-572`) and the back
        // gesture starts at the right edge (`:794-808`).
        let mut transition = CupertinoPageTransition::with_outgoing(entity(4))
            .with_direction(CupertinoTextDirection::Rtl);
        assert_eq!(transition.incoming_offset(), Vec2::new(-1.0, 0.0));
        assert!(transition.advance(0.5, false));
        assert_eq!(transition.incoming_offset(), Vec2::ZERO);
        assert_eq!(transition.outgoing_offset(), Vec2::new(1.0 / 3.0, 0.0));

        // RTL edge zone hugs the right side of an 800 dp page.
        let mut rtl = CupertinoPageTransition::settled(None, CupertinoPageTransitionMode::Slide)
            .with_direction(CupertinoTextDirection::Rtl);
        assert!(!rtl.begin_drag_from(100.0, 800.0), "left side inert in RTL");
        assert!(rtl.begin_drag_from(795.0, 800.0), "right edge starts");
        assert!(rtl.is_dragging());
    }

    #[test]
    fn back_swipe_fling_sign_incremental_deltas_and_gates() {
        // Flutter: `animateForward = velocity <= 0` at fling speed
        // (`cupertino/route.dart:867-871`) — a backward fling stays
        // even past halfway, a forward fling pops even near-presented.
        let mut backward =
            CupertinoPageTransition::settled(None, CupertinoPageTransitionMode::Slide);
        assert!(backward.begin_drag(5.0));
        assert!(backward.drag_update_delta(560.0, 800.0));
        assert!((backward.progress() - 0.3).abs() < 1e-6);
        assert_eq!(
            backward.drag_end(-1.5),
            CupertinoBackSwipeDecision::Stay,
            "backward fling (velocity <= 0) animates forward"
        );

        // Incremental deltas accumulate from in-flight progress
        // (Flutter's `controller.value -= delta`, route.dart:844-846).
        let mut steps = CupertinoPageTransition::settled(None, CupertinoPageTransitionMode::Slide);
        assert!(steps.begin_drag(0.0));
        assert!(steps.drag_update_delta(200.0, 800.0));
        assert!(steps.drag_update_delta(200.0, 800.0));
        assert!((steps.progress() - 0.5).abs() < 1e-6);

        // popGestureEnabled off: the edge never starts a drag.
        let mut disabled =
            CupertinoPageTransition::settled(None, CupertinoPageTransitionMode::Slide)
                .pop_gesture_enabled(false);
        assert!(!disabled.begin_drag(0.0));
        assert!(!disabled.begin_drag_from(0.0, 800.0));

        // The drag zone floors at 20 dp and grows with the inset.
        let mut inset = CupertinoPageTransition::settled(None, CupertinoPageTransitionMode::Slide)
            .edge_inset_dp(47.0);
        assert_eq!(inset.effective_edge_dp(), 47.0);
        assert!(inset.begin_drag(40.0), "notch-width edge zone");
        let mut floored =
            CupertinoPageTransition::settled(None, CupertinoPageTransitionMode::Slide)
                .edge_inset_dp(4.0);
        assert_eq!(floored.effective_edge_dp(), PAGE_BACK_GESTURE_EDGE_DP);
        assert!(!floored.begin_drag(25.0));
    }

    #[test]
    fn fullscreen_incoming_uses_linear_to_ease_out() {
        // Fullscreen-dialog primary curve is `linearToEaseOut`
        // (route.dart:657), not the slide mode's
        // `fastEaseInToSlowEaseOut` (:535).
        let mut transition = CupertinoPageTransition::fullscreen_dialog(None);
        assert!(transition.advance(0.25, false));
        let expected = 1.0 - EasingCurve::LinearToEaseOut.ease(transition.progress());
        assert!((transition.incoming_offset().y - expected).abs() < 1e-6);
        assert_eq!(transition.incoming_offset().x, 0.0);
    }

    fn stacked_pair_translations(b_first: bool) -> (Vec2, Vec2) {
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_systems(bevy::app::Update, step_cupertino_page_transitions_system);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )));

        // Reserve A's entity first so B can reference it as its
        // outgoing page in both orders; `b_first` controls which page
        // enters the shared archetype (and so is iterated) first.
        // A is settled, so its incoming offset is zero and would
        // clobber B's parallax write if painted after B in a single
        // pass.
        let a = app.world_mut().spawn_empty().id();
        if !b_first {
            app.world_mut().entity_mut(a).insert((
                Node::default(),
                UiTransform::default(),
                CupertinoPageTransition::settled(None, CupertinoPageTransitionMode::Slide),
            ));
        }
        let b = app
            .world_mut()
            .spawn((
                Node::default(),
                UiTransform::default(),
                CupertinoPageTransition::with_outgoing(a),
            ))
            .id();
        if b_first {
            app.world_mut().entity_mut(a).insert((
                Node::default(),
                UiTransform::default(),
                CupertinoPageTransition::settled(None, CupertinoPageTransitionMode::Slide),
            ));
        }

        // Step mid-flight: prime past a possible zero first delta
        // until B's raw progress is strictly inside (0, 1).
        let mut mid_flight = false;
        for _ in 0..3 {
            app.update();
            let progress = app
                .world()
                .get::<CupertinoPageTransition>(b)
                .expect("route B transition")
                .progress();
            if progress > 0.0 && progress < 1.0 {
                mid_flight = true;
                break;
            }
        }
        assert!(mid_flight, "route B mid-flight (b_first={b_first})");

        let expected = app
            .world()
            .get::<CupertinoPageTransition>(b)
            .expect("route B transition")
            .outgoing_offset()
            * 100.0;
        let translation = app
            .world()
            .get::<UiTransform>(a)
            .expect("route A transform")
            .translation;
        let actual = match (translation.x, translation.y) {
            (Val::Percent(x), Val::Percent(y)) => Vec2::new(x, y),
            other => panic!("expected percent translation, got {other:?}"),
        };
        (actual, expected)
    }

    #[test]
    fn outgoing_parallax_wins_over_settled_incoming_in_both_spawn_orders() {
        // Regression: a single-pass paint lets a settled outgoing
        // page's incoming offset (zero) overwrite the incoming
        // page's parallax when the incoming page is iterated first.
        // The two-pass paint must keep B's outgoing parallax on A
        // regardless of archetype iteration order.
        for b_first in [false, true] {
            let (actual, expected) = stacked_pair_translations(b_first);
            assert!(
                expected.x.abs() > f32::EPSILON,
                "mid-flight parallax is non-zero (b_first={b_first}): {expected:?}"
            );
            assert!(
                (actual.x - expected.x).abs() < 1e-6,
                "route A keeps route B's outgoing parallax x (b_first={b_first}): \
                 actual={actual:?} expected={expected:?}"
            );
            assert!(
                (actual.y - expected.y).abs() < 1e-6,
                "route A keeps route B's outgoing parallax y (b_first={b_first}): \
                 actual={actual:?} expected={expected:?}"
            );
        }
    }
}
