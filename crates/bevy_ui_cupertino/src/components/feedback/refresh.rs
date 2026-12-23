//! Pull-to-refresh: `CupertinoSliverRefreshControl` and
//! `CupertinoRefreshIndicator`.

use super::{
    AlignItems, ChildOf, Commands, Component, CupertinoActivityIndicator,
    CupertinoActivityIndicatorState, CupertinoThemeData, Entity, EntityEvent, FlexDirection,
    JustifyContent, Node, On, Overflow, PointerDrag, PointerDragEnd, PositionType, Query, Res,
    Time, UiMotionConfig, UiOpacity, Val, ease_in_out,
};
use crate::components::shared::reduced_motion;
use crate::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
use bevy::ecs::change_detection::DetectChangesMut;
use bevy_ui_foundation::numeric::non_negative_or;
use bevy_ui_foundation::{PointerSpace, ScrollDragTracker, ScrollViewState, SpringScalar};

// ---------------------------------------------------------------------------
// Pull-to-refresh
// ---------------------------------------------------------------------------

/// Default pull distance that triggers a refresh
/// (`_defaultRefreshTriggerPullDistance`).
pub const REFRESH_TRIGGER_PULL_DISTANCE_DP: f32 = 100.0;

/// Default resting extent held while refreshing
/// (`_defaultRefreshIndicatorExtent`).
pub const REFRESH_INDICATOR_EXTENT_DP: f32 = 60.0;

/// Activity indicator radius used by the refresh control
/// (`_kActivityIndicatorRadius`).
pub const REFRESH_ACTIVITY_INDICATOR_RADIUS_DP: f32 = 14.0;

/// Margin between the top of the refresh extent and the activity
/// indicator (`_kActivityIndicatorMargin`, 16 dp,
/// `cupertino/refresh.dart:22,396`).
pub const REFRESH_ACTIVITY_INDICATOR_MARGIN_DP: f32 = 16.0;

/// Effective stiffness of the retract spring (Flutter's default scroll
/// spring `k / m = 100 / 0.5`; the extent is driven by scroll physics, so
/// there is no fixed retract duration).
pub const REFRESH_RETRACT_SPRING_STIFFNESS: f32 = 200.0;

/// Effective damping of the retract spring (`c / m`, damping ratio 1.1).
pub const REFRESH_RETRACT_SPRING_DAMPING: f32 = 31.112_698;

/// Fraction of the trigger distance left when `done` resets to `inactive`.
///
/// This is Flutter's `_inactiveResetOverscrollFraction`
/// (`cupertino/refresh.dart:447-448,551-553`): the reset fires when the
/// pulled extent drops to 10% of `refreshTriggerPullDistance` (10 dp at
/// the 100 dp default), not at a fixed fraction of the 60 dp indicator
/// extent.
pub const REFRESH_INACTIVE_RESET_OVERSCROLL_FRACTION: f32 = 0.1;

/// Normalized extent below which the analytic retract spring counts as
/// having reached zero. Flutter's `drag` phase goes `inactive` only at
/// extent exactly 0 (`cupertino/refresh.dart:498-499`); the internal
/// spring approaches zero asymptotically, so it needs this epsilon snap
/// to land there (and as a zero snap for degenerate non-positive trigger
/// distances in `done`, whose threshold above then never fires first).
const REFRESH_DRAG_SETTLE_EXTENT: f32 = 0.02;

/// Normalized velocity below which the retract spring counts as settled
/// at the extent snap above.
const REFRESH_DRAG_SETTLE_VELOCITY: f32 = 0.2;

/// Emitted once per pull gesture when the refresh threshold is crossed.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoRefreshTriggered {
    /// The refresh control entity.
    pub entity: Entity,
}

/// Phase of a [`CupertinoSliverRefreshControl`], mirroring Flutter's
/// `RefreshIndicatorMode`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoRefreshIndicatorMode {
    /// Nothing pulled; the indicator is retracted.
    #[default]
    Inactive,
    /// Pulled but below the trigger threshold.
    Drag,
    /// Pulled past the threshold; a refresh is about to start.
    Armed,
    /// Refresh is running; the spinner spins.
    Refresh,
    /// Refresh finished; the indicator retracts.
    Done,
}

impl CupertinoRefreshIndicatorMode {
    /// Returns `true` for [`Self::Armed`].
    #[must_use]
    pub const fn is_armed(self) -> bool {
        matches!(self, Self::Armed)
    }

    /// Returns `true` for [`Self::Refresh`].
    #[must_use]
    pub const fn is_refreshing(self) -> bool {
        matches!(self, Self::Refresh)
    }

    /// Stable semantic name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Inactive => "inactive",
            Self::Drag => "drag",
            Self::Armed => "armed",
            Self::Refresh => "refresh",
            Self::Done => "done",
        }
    }
}

/// State machine of a [`CupertinoSliverRefreshControl`].
///
/// `pull` feeds a drag distance, `release` ends the gesture, and `complete`
/// reports a finished refresh. The threshold emits exactly one armed
/// transition per gesture (`armed` latches until the indicator retracts).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct CupertinoRefreshControlState {
    /// Pull distance that arms the refresh.
    pub trigger_distance: f32,
    /// Extent held while refreshing.
    pub indicator_extent: f32,
    /// Current pulled extent in logical pixels.
    pub pulled_extent: f32,
    /// Current phase.
    pub mode: CupertinoRefreshIndicatorMode,
    /// Whether the current gesture already crossed the threshold.
    pub armed: bool,
    /// Retract-spring velocity in normalized extent per second (the spring
    /// integrates `pulled_extent / indicator_extent` toward zero).
    pub retract_velocity: f32,
    /// Foundation scroll view this control is bound to, if any.
    ///
    /// While bound, [`step_cupertino_refresh_controls_system`] feeds the
    /// view's leading overscroll (`leading_overscroll()`) into
    /// [`Self::pull`] and calls [`Self::release`] when the view's drag
    /// ends — the Flutter
    /// sliver model, where the overscroll space the user drags open is the
    /// pull extent (`cupertino/refresh.dart:132-167`). `None` keeps the
    /// legacy subtree-drag fallback of
    /// [`CupertinoSliverRefreshControl::spawn`].
    pub scroll_entity: Option<Entity>,
    /// Whether the bound scroll view is currently feeding this control.
    ///
    /// Set by the step system while the bound view's drag is scrolling,
    /// cleared when the release edge fires; hosts driving
    /// [`Self::pull`] by hand on an unbound control never touch it.
    pub scroll_pull_active: bool,
    /// Whether a below-threshold drag was released and its extent is now
    /// retracting under the spring while staying in the `Drag` phase.
    ///
    /// Flutter has no release event in its state machine: a drag pulled
    /// short of the trigger stays `drag` while the scroll physics springs
    /// the extent back, and only drops to `inactive` at extent 0
    /// (`cupertino/refresh.dart:498-499`) — it never passes through
    /// `done`. [`Self::release`] therefore latches this flag instead of
    /// changing the phase, [`Self::step`] springs the extent home under
    /// it, and the next [`Self::pull`] (a fresh gesture) clears it.
    pub drag_released: bool,
}

impl Default for CupertinoRefreshControlState {
    fn default() -> Self {
        Self::new()
    }
}

impl CupertinoRefreshControlState {
    /// Creates an inactive control with Flutter's default distances.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            trigger_distance: REFRESH_TRIGGER_PULL_DISTANCE_DP,
            indicator_extent: REFRESH_INDICATOR_EXTENT_DP,
            pulled_extent: 0.0,
            mode: CupertinoRefreshIndicatorMode::Inactive,
            armed: false,
            retract_velocity: 0.0,
            scroll_entity: None,
            scroll_pull_active: false,
            drag_released: false,
        }
    }

    /// Determinate progress in `0.0..=1.0` for the activity indicator.
    #[must_use]
    pub fn progress(&self) -> f32 {
        if self.trigger_distance <= 0.0 {
            return 1.0;
        }
        (self.pulled_extent / self.trigger_distance).clamp(0.0, 1.0)
    }

    /// Indicator opacity while dragging: Flutter's
    /// `Interval(0.0, 0.35, curve: Curves.easeInOut)` over the determinate
    /// progress (fully opaque once 35% of the trigger distance is pulled).
    #[must_use]
    pub fn drag_indicator_opacity(&self) -> f32 {
        ease_in_out((self.progress() / 0.35).clamp(0.0, 1.0))
    }

    /// Retract progress in `0.0..=1.0` during the `done` phase: Flutter's
    /// `percentageComplete`, `pulledExtent / refreshTriggerPullDistance`
    /// clamped to `0.0..=1.0` (`cupertino/refresh.dart:378-382`), which
    /// scales the `done` spinner radius (`refresh.dart:432-434`). The
    /// denominator is the trigger distance (100 dp by default), *not*
    /// the 60 dp indicator extent: at the held refresh extent this is
    /// 0.6, and it falls to
    /// [`REFRESH_INACTIVE_RESET_OVERSCROLL_FRACTION`] as `done` settles.
    #[must_use]
    pub fn retract_progress(&self) -> f32 {
        self.progress()
    }

    /// Height the indicator occupies right now.
    #[must_use]
    pub const fn indicator_height(&self) -> f32 {
        // A negative or non-finite `indicator_extent` would make
        // `clamp(0.0, extent)` panic (`min > max` / `NaN` bound); a
        // non-finite pull would paint a `NaN` height. Both public
        // fields can hold those values, so fall back to `0.0`.
        if !self.indicator_extent.is_finite() || !self.pulled_extent.is_finite() {
            return 0.0;
        }
        self.pulled_extent
            .clamp(0.0, self.indicator_extent.max(0.0))
    }

    /// Feeds a pull distance and returns the trigger event the first time the
    /// threshold is crossed.
    ///
    /// Ignored while refreshing or retracting.
    pub fn pull(&mut self, entity: Entity, extent: f32) -> Option<CupertinoRefreshTriggered> {
        if matches!(
            self.mode,
            CupertinoRefreshIndicatorMode::Refresh | CupertinoRefreshIndicatorMode::Done
        ) {
            return None;
        }
        let extent = non_negative_or(extent, 0.0);
        self.pulled_extent = extent;
        self.retract_velocity = 0.0;
        // A fresh pull supersedes a released drag still retracting home.
        self.drag_released = false;
        self.mode = if extent >= self.trigger_distance {
            CupertinoRefreshIndicatorMode::Armed
        } else if extent > 0.0 {
            CupertinoRefreshIndicatorMode::Drag
        } else {
            CupertinoRefreshIndicatorMode::Inactive
        };
        if self.mode == CupertinoRefreshIndicatorMode::Armed && !self.armed {
            self.armed = true;
            return Some(CupertinoRefreshTriggered { entity });
        }
        None
    }

    /// Ends the pull gesture.
    ///
    /// An armed pull starts the refresh. A shorter (aborted) pull stays
    /// in `Drag` and retracts as a drag: Flutter's state machine has no
    /// release transition out of `drag` — the phase holds while the
    /// extent springs back and drops to `inactive` only at extent 0
    /// (`cupertino/refresh.dart:498-499`) — so this only latches
    /// [`Self::drag_released`] for [`Self::step`] to spring home under.
    /// (`done` is reserved for a finished refresh, entered via
    /// [`Self::complete`].)
    pub const fn release(&mut self) {
        match self.mode {
            CupertinoRefreshIndicatorMode::Armed => {
                self.mode = CupertinoRefreshIndicatorMode::Refresh;
            }
            CupertinoRefreshIndicatorMode::Drag => {
                self.drag_released = true;
                self.retract_velocity = 0.0;
            }
            _ => {}
        }
    }

    /// Marks the running refresh as finished so the indicator retracts
    /// under the physics spring (see [`Self::step`]).
    pub fn complete(&mut self) {
        if self.mode == CupertinoRefreshIndicatorMode::Refresh {
            self.mode = CupertinoRefreshIndicatorMode::Done;
            self.retract_velocity = 0.0;
            self.drag_released = false;
        }
    }

    /// Snaps the extent home and settles to `inactive`, clearing the
    /// per-gesture latches (`armed`, `drag_released`).
    const fn settle_inactive(&mut self) {
        self.pulled_extent = 0.0;
        self.retract_velocity = 0.0;
        self.armed = false;
        self.drag_released = false;
        self.mode = CupertinoRefreshIndicatorMode::Inactive;
    }

    /// One physics-spring retract step toward extent 0 (Flutter drives
    /// the extent by the scroll position springing back, not a fixed
    /// duration): integrates the normalized extent toward 0 with the
    /// foundation spring (exact analytic step) and stores the result
    /// back into the public fields. Returns the spring's normalized
    /// extent/velocity after the step. Callers must guarantee a positive
    /// indicator extent and `dt`.
    ///
    /// The normalized extent/velocity map 1:1 onto the spring
    /// value/velocity, so the public `pulled_extent`/`retract_velocity`
    /// fields are unchanged.
    fn step_retract_spring(&mut self, dt: f32) -> (f32, f32) {
        let mut spring = SpringScalar::new(self.pulled_extent / self.indicator_extent).with_params(
            REFRESH_RETRACT_SPRING_STIFFNESS,
            REFRESH_RETRACT_SPRING_DAMPING,
        );
        spring.velocity = self.retract_velocity;
        spring.set_target(0.0);
        let _ = spring.step(dt, false);
        self.pulled_extent = (spring.value.max(0.0) * self.indicator_extent).max(0.0);
        self.retract_velocity = spring.velocity;
        (spring.value, spring.velocity)
    }

    /// Whether the analytic spring has effectively reached extent 0:
    /// normalized extent and velocity both below the epsilon snap. This
    /// is the internal-spring stand-in for Flutter's exact extent-0
    /// transition out of `drag` (`cupertino/refresh.dart:498-499`).
    const fn spring_reached_zero(normalized_extent: f32, normalized_velocity: f32) -> bool {
        normalized_extent <= REFRESH_DRAG_SETTLE_EXTENT
            && normalized_velocity.abs() <= REFRESH_DRAG_SETTLE_VELOCITY
    }

    /// Advances the holding/retracting phases.
    ///
    /// `done` settles to `inactive` once the pulled extent drops to
    /// [`REFRESH_INACTIVE_RESET_OVERSCROLL_FRACTION`] of the *trigger*
    /// distance (10 dp at the defaults), exactly like Flutter's
    /// `_inactiveResetOverscrollFraction` check
    /// (`cupertino/refresh.dart:447-448,551-553`). A released `drag`
    /// instead retracts as `drag` and settles only at extent 0
    /// (`refresh.dart:498-499`, via the spring epsilon snap), matching
    /// Flutter's two distinct reset rules.
    pub fn step(&mut self, dt_secs: f32, reduced_motion: bool) {
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(0.1)
        } else {
            0.0
        };
        match self.mode {
            CupertinoRefreshIndicatorMode::Refresh => {
                self.pulled_extent = self.indicator_extent;
                self.retract_velocity = 0.0;
            }
            CupertinoRefreshIndicatorMode::Done => {
                if reduced_motion || self.indicator_extent <= 0.0 {
                    self.settle_inactive();
                } else if dt > 0.0 {
                    let (extent, velocity) = self.step_retract_spring(dt);
                    // Primary settle: 10% of the trigger distance left
                    // (the epsilon zero snap only fires first for
                    // degenerate non-positive trigger distances).
                    let reset_threshold =
                        self.trigger_distance.max(0.0) * REFRESH_INACTIVE_RESET_OVERSCROLL_FRACTION;
                    if self.pulled_extent <= reset_threshold
                        || Self::spring_reached_zero(extent, velocity)
                    {
                        self.settle_inactive();
                    }
                }
            }
            CupertinoRefreshIndicatorMode::Drag if self.drag_released => {
                if reduced_motion || self.indicator_extent <= 0.0 {
                    self.settle_inactive();
                } else if dt > 0.0 {
                    let (extent, velocity) = self.step_retract_spring(dt);
                    if Self::spring_reached_zero(extent, velocity) {
                        self.settle_inactive();
                    }
                }
            }
            _ => {}
        }
    }
}

/// Links the activity indicator child of a refresh control to its owner.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoRefreshIndicator {
    /// Owning refresh control entity.
    pub owner: Entity,
    /// Indicator radius at full reveal; the `done` phase shrinks the
    /// spinner to `radius * retract_progress`, where retract progress
    /// is `pulledExtent / refreshTriggerPullDistance`
    /// (`cupertino/refresh.dart:378-382,432-434`).
    pub radius_dp: f32,
}

/// Builder for the iOS-style pull-to-refresh control.
///
/// **Sliver protocol deviation:** `bevy_ui` has no sliver protocol, so the
/// Flutter sliver is decomposed the way the plan prescribes: the control is
/// an absolutely positioned overlay at the top of its parent (no layout
/// effect on the content, unlike the former in-flow 0 dp box), and — when
/// bound with [`Self::scroll_entity`] — the foundation scroll view's
/// leading overscroll feeds [`CupertinoRefreshControlState::pull`] while
/// its drag scrolls, with [`CupertinoRefreshControlState::release`] at the
/// drag end (`cupertino/refresh.dart:132-167,562-586`). The bound view
/// needs bouncing physics for an overscroll extent to exist (the iOS
/// default, see `cupertino_scroll_config`); a clamping view never sits
/// past its leading edge, so it can never arm the refresh.
///
/// Unbound controls keep the legacy behaviour as a deprecated fallback:
/// pointer drags over the control's own subtree feed the state machine.
/// Hosts can also call [`CupertinoRefreshControlState::pull`] directly.
#[derive(Debug, Clone)]
pub struct CupertinoSliverRefreshControl {
    trigger_distance: f32,
    indicator_extent: f32,
    pub(super) radius_dp: f32,
    scroll_entity: Option<Entity>,
}

impl Default for CupertinoSliverRefreshControl {
    fn default() -> Self {
        Self::new()
    }
}

impl CupertinoSliverRefreshControl {
    /// Creates a control with Flutter's default distances.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            trigger_distance: REFRESH_TRIGGER_PULL_DISTANCE_DP,
            indicator_extent: REFRESH_INDICATOR_EXTENT_DP,
            radius_dp: REFRESH_ACTIVITY_INDICATOR_RADIUS_DP,
            scroll_entity: None,
        }
    }

    /// Overrides the trigger distance.
    ///
    /// Flutter asserts `refreshTriggerPullDistance > 0`
    /// (`cupertino/refresh.dart:304`); the same `debug_assert`
    /// guards this builder (release builds keep the value, and the
    /// state machine's progress guard treats non-positive triggers
    /// as fully pulled).
    #[must_use]
    pub fn trigger_distance(mut self, distance_dp: f32) -> Self {
        debug_assert!(
            distance_dp.is_finite() && distance_dp > 0.0,
            "refreshTriggerPullDistance must be > 0"
        );
        self.trigger_distance = distance_dp;
        self
    }

    /// Overrides the resting indicator extent.
    ///
    /// Flutter asserts `refreshIndicatorExtent >= 0`
    /// (`cupertino/refresh.dart:305`).
    #[must_use]
    pub fn indicator_extent(mut self, extent_dp: f32) -> Self {
        debug_assert!(
            extent_dp.is_finite() && extent_dp >= 0.0,
            "refreshIndicatorExtent must be >= 0"
        );
        self.indicator_extent = extent_dp;
        self
    }

    /// Overrides the activity indicator radius.
    #[must_use]
    pub fn radius(mut self, radius_dp: f32) -> Self {
        debug_assert!(
            radius_dp.is_finite() && radius_dp >= 0.0,
            "refresh indicator radius must be >= 0"
        );
        self.radius_dp = radius_dp.max(0.0);
        self
    }

    /// Links a foundation scroll view whose leading overscroll drives
    /// this control (the sheet's `scroll_entity` binding pattern).
    ///
    /// Spawn the scroll view first and pass its entity here; spawn the
    /// control under that same scroll view (the viewport) so the
    /// overlay's `top: 0` aligns with the viewport top. While bound,
    /// drags on the scroll *content* — never on the refresh subtree —
    /// open the pull extent, exactly like Flutter's sliver, whose child
    /// is laid out into the overscroll space the drag creates above the
    /// content (`cupertino/refresh.dart:132-167`). The view should use
    /// [`bevy_ui_foundation::ScrollPhysics::Bouncing`]: clamping views
    /// reject the excess instead of holding an overscroll extent.
    #[must_use]
    pub const fn scroll_entity(mut self, entity: Entity) -> Self {
        self.scroll_entity = Some(entity);
        self
    }

    /// Alias for [`Self::scroll_entity`].
    #[must_use]
    pub const fn bind_scroll(mut self, entity: Entity) -> Self {
        self.scroll_entity = Some(entity);
        self
    }

    /// Returns the linked scroll-view entity, if any.
    #[must_use]
    pub const fn linked_scroll_entity(&self) -> Option<Entity> {
        self.scroll_entity
    }

    /// Returns the configured state.
    #[must_use]
    pub const fn state(&self) -> CupertinoRefreshControlState {
        CupertinoRefreshControlState {
            trigger_distance: self.trigger_distance,
            indicator_extent: self.indicator_extent,
            scroll_entity: self.scroll_entity,
            ..CupertinoRefreshControlState::new()
        }
    }

    /// Spawns the refresh control under `parent` and returns the root entity.
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        // The root is an overlay pinned to the parent's top edge, not an
        // in-flow box: its height (driven from `indicator_height` by the
        // step system) must never push the scroll content down while
        // pulled — Flutter paints the indicator into the overscroll space
        // above the content (`cupertino/refresh.dart:562-586`).
        let root = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(0.0),
                    left: Val::ZERO,
                    width: Val::Percent(100.0),
                    height: Val::Px(0.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    overflow: Overflow::clip(),
                    ..Node::default()
                },
                self.state(),
                ChildOf(parent),
            ))
            .id();
        // Bound controls are driven by the linked scroll view's
        // overscroll (the step system), so the legacy subtree-drag
        // observers would only double-feed them. Unbound controls keep
        // those observers as the documented fallback.
        if self.scroll_entity.is_none() {
            commands
                .entity(root)
                .observe(on_refresh_drag)
                .observe(on_refresh_drag_end);
        }

        let indicator = CupertinoActivityIndicator::partially_revealed(0.0)
            .radius(self.radius_dp)
            .spawn(commands, root, theme);
        // Flutter positions the indicator 16 dp below the top of the
        // sliver extent (`_kActivityIndicatorMargin`,
        // `cupertino/refresh.dart:396`); the Bevy root is a centred
        // column, so the margin rides on the indicator's own node.
        let diameter = self.radius_dp * 2.0;
        commands.entity(indicator).insert((
            CupertinoRefreshIndicator {
                owner: root,
                radius_dp: self.radius_dp,
            },
            Node {
                width: Val::Px(diameter),
                height: Val::Px(diameter),
                margin: bevy::ui::UiRect::top(Val::Px(REFRESH_ACTIVITY_INDICATOR_MARGIN_DP)),
                ..Node::default()
            },
        ));

        root
    }
}

/// Feeds pointer drag distance into the owning refresh control.
///
/// Legacy fallback for unbound controls only (see
/// [`CupertinoSliverRefreshControl::spawn`]); bound controls observe the
/// scroll view's overscroll in the step system instead.
fn on_refresh_drag(
    drag: On<PointerDrag>,
    parents: Query<&ChildOf>,
    mut states: Query<&mut CupertinoRefreshControlState>,
    mut commands: Commands,
    space: PointerSpace,
) {
    let distance = space.to_dp(drag.distance);
    let mut current = Some(drag.entity);
    for _ in 0..1024 {
        let Some(entity) = current else {
            return;
        };
        if states.contains(entity) {
            let Ok(mut state) = states.get_mut(entity) else {
                return;
            };
            if let Some(triggered) = state.pull(entity, distance.y) {
                commands.trigger(triggered);
                // Flutter `refresh.dart:504`: crossing the trigger
                // distance ticks Medium (once per pull, with the
                // `CupertinoRefreshTriggered` edge above).
                commands.trigger(CupertinoHapticRequested::new(
                    entity,
                    CupertinoHapticKind::Medium,
                ));
            }
            return;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
}

/// Ends the pull gesture on the owning refresh control.
fn on_refresh_drag_end(
    drag: On<PointerDragEnd>,
    parents: Query<&ChildOf>,
    mut states: Query<&mut CupertinoRefreshControlState>,
) {
    let mut current = Some(drag.entity);
    for _ in 0..1024 {
        let Some(entity) = current else {
            return;
        };
        if let Ok(mut state) = states.get_mut(entity) {
            state.release();
            return;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
}

/// Steps refresh controls and drives their activity indicators from the
/// determinate pull progress to the spinning refresh state.
///
/// A control bound via [`CupertinoRefreshControlState::scroll_entity`]
/// first syncs from its scroll view: while the view's drag is scrolling,
/// its leading overscroll (`-leading_overscroll().y`, the Flutter
/// sliver's `pulledExtent`) feeds [`CupertinoRefreshControlState::pull`]
/// — emitting [`CupertinoRefreshTriggered`] and the trigger haptic on
/// the crossing edge — and the drag-end edge calls
/// [`CupertinoRefreshControlState::release`], so an armed pull enters the
/// refresh hold before the scroll physics springs the overscroll back.
/// A bound entity without a [`ScrollDragTracker`] (hand-driven states)
/// feeds while its overscroll is non-zero and releases when it settles
/// back to zero.
pub fn step_cupertino_refresh_controls_system(
    time: Option<Res<Time>>,
    theme: Res<CupertinoThemeData>,
    motion: Option<Res<UiMotionConfig>>,
    mut controls: Query<(Entity, &mut CupertinoRefreshControlState, &mut Node)>,
    scrolls: Query<&ScrollViewState>,
    drag_trackers: Query<&ScrollDragTracker>,
    mut indicators: Query<(
        Entity,
        &CupertinoRefreshIndicator,
        &mut CupertinoActivityIndicatorState,
        Option<&mut UiOpacity>,
    )>,
    mut commands: Commands,
) {
    let dt = time.map_or_default(|time| time.delta_secs());
    let reduced_motion = reduced_motion(Some(&theme), motion.as_deref());

    for (entity, mut control, mut node) in &mut controls {
        // `pull`/`step` rewrite the same fields on every call, so run
        // them on a plain copy and write back only on a difference; an
        // idle control stays unmarked.
        let current: &CupertinoRefreshControlState = &control;
        let mut next = current.clone();
        if let Some(scroll_entity) = next.scroll_entity
            && let Ok(scroll) = scrolls.get(scroll_entity)
        {
            let pull_extent = (-scroll.leading_overscroll().y).max(0.0);
            let drag_scrolling = drag_trackers
                .get(scroll_entity)
                .ok()
                .map(ScrollDragTracker::is_scrolling);
            // Feed while the bound drag scrolls (including dragging back
            // to the edge, extent 0); without a tracker, feed while an
            // overscroll extent is held.
            let feed = drag_scrolling.unwrap_or(pull_extent > 0.0);
            // Release on the drag-end edge — not when the spring-back
            // crosses zero, which would drop an armed pull back through
            // the threshold before it can hold the refresh extent.
            let release = next.scroll_pull_active
                && drag_scrolling.is_none_or(|scrolling| !scrolling)
                && (drag_scrolling.is_some() || pull_extent <= 0.0);
            if feed {
                next.scroll_pull_active = true;
                if let Some(triggered) = next.pull(entity, pull_extent) {
                    commands.trigger(triggered);
                    commands.trigger(CupertinoHapticRequested::new(
                        entity,
                        CupertinoHapticKind::Medium,
                    ));
                }
            } else if release {
                next.scroll_pull_active = false;
                next.release();
            }
        }
        next.step(dt, reduced_motion);
        control.set_if_neq(next);
        node.reborrow()
            .map_unchanged(|node| &mut node.height)
            .set_if_neq(Val::Px(control.indicator_height()));

        for (indicator_entity, indicator, mut activity, mut opacity) in &mut indicators {
            if indicator.owner != entity {
                continue;
            }
            let (animating, progress, radius, next_opacity) = match control.mode {
                CupertinoRefreshIndicatorMode::Inactive => (false, 0.0, indicator.radius_dp, 0.0),
                CupertinoRefreshIndicatorMode::Drag => (
                    false,
                    control.progress(),
                    indicator.radius_dp,
                    // Interval(0, 0.35, easeInOut) over the drag progress.
                    control.drag_indicator_opacity(),
                ),
                CupertinoRefreshIndicatorMode::Armed | CupertinoRefreshIndicatorMode::Refresh => {
                    (true, 1.0, indicator.radius_dp, 1.0)
                }
                CupertinoRefreshIndicatorMode::Done => {
                    // Flutter's `done` case builds the *default*
                    // `CupertinoActivityIndicator(radius: radius *
                    // percentageComplete)` (`cupertino/refresh.dart:432-434`):
                    // the animating constructor (animating=true,
                    // progress=1.0), with only the radius shrunk by
                    // `percentageComplete` (pulled / trigger distance,
                    // `refresh.dart:378-382`) — not the non-animating
                    // partially-revealed variant used while dragging.
                    (
                        true,
                        1.0,
                        indicator.radius_dp * control.retract_progress(),
                        1.0,
                    )
                }
            };
            activity
                .reborrow()
                .map_unchanged(|activity| &mut activity.animating)
                .set_if_neq(animating);
            activity
                .reborrow()
                .map_unchanged(|activity| &mut activity.progress)
                .set_if_neq(progress);
            activity
                .reborrow()
                .map_unchanged(|activity| &mut activity.radius)
                .set_if_neq(radius);
            match opacity.as_mut() {
                Some(current) => {
                    current.set_if_neq(UiOpacity(next_opacity));
                }
                None => {
                    commands
                        .entity(indicator_entity)
                        .try_insert(UiOpacity(next_opacity));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CupertinoRefreshControlState;

    #[test]
    fn refresh_indicator_height_survives_negative_and_nan_extent() {
        let mut state = CupertinoRefreshControlState {
            pulled_extent: 10.0,
            indicator_extent: -5.0,
            ..CupertinoRefreshControlState::default()
        };
        assert_eq!(state.indicator_height(), 0.0);

        state.indicator_extent = f32::NAN;
        assert_eq!(state.indicator_height(), 0.0);

        // The finite, positive case still clamps into `0..=extent`.
        state.indicator_extent = 60.0;
        assert_eq!(state.indicator_height(), 10.0);
        state.pulled_extent = 100.0;
        assert_eq!(state.indicator_height(), 60.0);
    }
}
