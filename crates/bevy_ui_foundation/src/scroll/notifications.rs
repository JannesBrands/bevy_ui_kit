//! Scroll lifecycle notifications (Flutter `ScrollNotification` family,
//! `widgets/scroll_notification.dart`; found-scroll-sliver WP-6/F-05, and
//! the metrics/user/depth extension of WP-7/SCROLL-13 + FEHL-08).
//!
//! [`super::sync::sync_scroll_views_system`] derives the activity phases
//! from the view's drag/pan trackers and its ballistic/animated state and
//! writes one [`ScrollNotification`] per transition.
//!
//! Hosts consume them through a `MessageReader<ScrollNotification>`
//! (registered by `UiFoundationPlugin`) — refresh-to-load controls listen
//! for [`ScrollNotification::Overscroll`], hide-on-scroll chrome for
//! [`ScrollNotification::UserScroll`].
//!
//! Restoration is written on [`ScrollNotification::Ended`] (see
//! [`super::control::ScrollRestorationStore`]).
//!
//! Every variant carries a [`ScrollMetricsSnapshot`] (Flutter's
//! `ScrollMetrics`, `widgets/scroll_metrics.dart:79-176`: legal range,
//! viewport, axis direction, device pixel ratio).
//!
//! It also carries a `depth` (the number of scroll roots enclosing the
//! source view — the ECS-message analogue of Flutter's bubbling depth,
//! `widgets/scroll_notification.dart:31-56`, so a top-level listener can
//! filter `depth == 0` for its own view) and a `user_initiated` flag.
//!
//! `user_initiated` is latched per activity: it is set when a user
//! gesture drives the view (drag/pan trackers, thumb drags, nested
//! hand-offs through
//! [`ScrollViewState::apply_user_offset`](super::state::ScrollViewState::apply_user_offset),
//! and instant wheel steps through
//! [`ScrollViewState::scroll_by`](super::state::ScrollViewState::scroll_by),
//! Flutter's `pointerScroll`).
//!
//! The Flutter reference for the wheel step is
//! `widgets/scroll_position_with_single_context.dart:210-231`; the flag
//! stays set until the activity ends.
//!
//! Ballistic coasts continuing a user fling keep the flag; purely
//! programmatic motion (jump/animate, external `ScrollPosition` writes)
//! never sets it.
//!
//! Only user-driven motion updates the scroll direction (Flutter
//! dispatches `UserScrollNotification` from
//! `applyUserOffset`/`pointerScroll` only,
//! `widgets/scroll_position_with_single_context.dart:124-168`).

use super::config::AxisDirection;
use super::constants::MAX_HIERARCHY_DEPTH;
use super::control::ScrollRestorationStore;
use super::physics::ScrollAxis;
use super::physics::ScrollPhysics;
use super::state::ScrollViewState;
use super::state::sanitize_offset_component;
use crate::numeric::positive_or;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::Message;
use bevy::ecs::message::MessageWriter;
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::ui::ComputedNode;
use std::collections::HashMap;

/// Direction of the current user scroll (Flutter `ScrollDirection`,
/// `rendering/viewport_offset.dart:46-70`).
///
/// Note the counter-intuitive Flutter convention, kept here for parity:
/// [`Self::Forward`] is scrolling in the *negative* offset direction
/// (towards the start/zero position — "forward is toward the zero
/// position" for a down-growing list), and [`Self::Reverse`] is scrolling
/// towards larger offsets (towards the end of the content).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ScrollDirection {
    /// No scrolling is underway.
    #[default]
    Idle,
    /// Scrolling towards smaller offsets (negative offset direction).
    Forward,
    /// Scrolling towards larger offsets (positive offset direction).
    Reverse,
}

impl ScrollDirection {
    /// Direction of an applied offset `delta` along the view's main axis
    /// (Flutter `updateUserScrollDirection`: a positive pixel delta is
    /// `ScrollDirection.reverse`, `widgets/scroll_position_with_single_context.dart:220-221`).
    pub(super) fn from_offset_delta(delta: Vec2, axis: ScrollAxis) -> Self {
        let main = match axis {
            ScrollAxis::Horizontal => delta.x,
            ScrollAxis::Both => {
                if delta.x.abs() > delta.y.abs() {
                    delta.x
                } else {
                    delta.y
                }
            }
            ScrollAxis::Vertical => delta.y,
        };
        if main > 0.0 {
            Self::Reverse
        } else if main < 0.0 {
            Self::Forward
        } else {
            Self::Idle
        }
    }
}

/// Immutable snapshot of a scroll view's metrics at notification time
/// (Flutter `FixedScrollMetrics`, `widgets/scroll_metrics.dart:175-220`).
///
/// All extents are per-axis logical pixels: `pixels` is the current
/// offset, `min_extent..=max_extent` is the legal offset range
/// (`minScrollExtent..=maxScrollExtent`), and `viewport` is the visible
/// viewport extent (`viewportDimension`).
///
/// Component `i` of the `Vec2` fields describes axis `i` (x =
/// horizontal, y = vertical), regardless of which single axis the view
/// scrolls on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollMetricsSnapshot {
    /// Current scroll offset in logical pixels (`ScrollMetrics.pixels`).
    pub pixels: Vec2,
    /// Smallest legal offset per axis (`ScrollMetrics.minScrollExtent`).
    ///
    /// [`Vec2::ZERO`] for default-minimum views; negative for
    /// centered-viewport views whose reverse content exceeds the
    /// anchor band (Flutter `min(0, min_scroll_extent + anchor *
    /// viewport)`, SCROLL-31/WP-28-1) and for views that opted into a
    /// nonzero minimum (WP-9/SCROLL-05,
    /// [`ScrollViewState::finite_min_offset`]).
    pub min_extent: Vec2,
    /// Largest legal offset per axis (`ScrollMetrics.maxScrollExtent`):
    /// the Flutter legal pixels maximum (`max(0, max_scroll_extent -
    /// (1 - anchor) * viewport)` for centered sliver views,
    /// SCROLL-31/WP-28-1; `content_extent - viewport` clamped at zero
    /// otherwise), with `+∞` preserved for unbounded content (Flutter's
    /// infinite `maxScrollExtent`).
    pub max_extent: Vec2,
    /// Visible viewport extent per axis (`ScrollMetrics.viewportDimension`).
    pub viewport: Vec2,
    /// Direction of travel along the view's axis
    /// (`ScrollMetrics.axisDirection`).
    pub axis_direction: AxisDirection,
    /// Device pixel ratio of the surface the view draws into
    /// (`ScrollMetrics.devicePixelRatio`); `1.0` when no scale context
    /// exists (headless states, unmeasured nodes).
    pub scale_factor: f32,
}

impl ScrollMetricsSnapshot {
    /// Builds a snapshot from raw metric values, sanitizing a
    /// non-finite/non-positive `scale_factor` to the DPR-1 fallback
    /// `1.0` (Flutter's `Tolerance.for_dpr` fallback,
    /// `widgets/scroll_physics.dart:462-468`).
    #[must_use]
    pub const fn new(
        pixels: Vec2,
        min_extent: Vec2,
        max_extent: Vec2,
        viewport: Vec2,
        axis_direction: AxisDirection,
        scale_factor: f32,
    ) -> Self {
        Self {
            pixels,
            min_extent,
            max_extent,
            viewport,
            axis_direction,
            scale_factor: positive_or(scale_factor, 1.0),
        }
    }

    /// Snapshots `state` at its current offset and extents.
    ///
    /// `scale_factor` is the window scale the caller measured for the
    /// view (the sync pass reads it from the node's `ComputedNode`
    /// inverse scale factor); pass `1.0` when no layout context exists.
    #[must_use]
    pub fn from_state(state: &ScrollViewState, scale_factor: f32) -> Self {
        Self::new(
            Vec2::new(
                sanitize_offset_component(state.offset.x),
                sanitize_offset_component(state.offset.y),
            ),
            state.finite_min_offset(),
            state.finite_max_offset(),
            Vec2::new(
                sanitize_offset_component(state.viewport_extent.x).max(0.0),
                sanitize_offset_component(state.viewport_extent.y).max(0.0),
            ),
            state.axis_direction,
            scale_factor,
        )
    }

    /// The scroll axis of [`Self::axis_direction`] (Flutter
    /// `axisDirectionToAxis`, `painting/basic_types.dart:284-289`).
    #[must_use]
    pub const fn axis(self) -> ScrollAxis {
        self.axis_direction.axis()
    }

    /// Whether `pixels` lies outside `min_extent..=max_extent` on any
    /// axis (`ScrollMetrics.outOfRange`).
    #[must_use]
    pub fn out_of_range(self) -> bool {
        (self.pixels.x < self.min_extent.x || self.pixels.x > self.max_extent.x)
            || (self.pixels.y < self.min_extent.y || self.pixels.y > self.max_extent.y)
    }

    /// Whether `pixels` sits exactly on a range edge
    /// (`ScrollMetrics.atEdge`): at the minimum on every axis or at the
    /// maximum on every axis.
    #[must_use]
    pub fn at_edge(self) -> bool {
        self.pixels == self.min_extent || self.pixels == self.max_extent
    }

    /// Content before the viewport (`ScrollMetrics.extentBefore`):
    /// `pixels - min_extent`, clamped at zero.
    #[must_use]
    pub fn extent_before(self) -> Vec2 {
        (self.pixels - self.min_extent).max(Vec2::ZERO)
    }

    /// Content inside the viewport (`ScrollMetrics.extentInside`): the
    /// viewport shrunk by any past-edge overscroll on either side.
    #[must_use]
    pub fn extent_inside(self) -> Vec2 {
        let viewport = self.viewport.max(Vec2::ZERO);
        let above = (self.min_extent - self.pixels).clamp(Vec2::ZERO, viewport);
        let below = (self.pixels - self.max_extent).clamp(Vec2::ZERO, viewport);
        (viewport - above - below).max(Vec2::ZERO)
    }

    /// Content after the viewport (`ScrollMetrics.extentAfter`):
    /// `max_extent - pixels`, clamped at zero.
    #[must_use]
    pub fn extent_after(self) -> Vec2 {
        (self.max_extent - self.pixels).max(Vec2::ZERO)
    }

    /// Total content extent (`ScrollMetrics.extentTotal`):
    /// `max_extent - min_extent + viewport`.
    #[must_use]
    pub fn extent_total(self) -> Vec2 {
        self.max_extent - self.min_extent + self.viewport.max(Vec2::ZERO)
    }

    /// Whether only the dimension half of the snapshot changed
    /// (range/viewport/direction/scale, not `pixels`): the trigger for
    /// [`ScrollNotification::Metrics`], mirroring Flutter scheduling a
    /// `ScrollMetricsNotification` from `applyContentDimensions` /
    /// `applyViewportDimension` (`widgets/scroll_position.dart:1085-1098`).
    pub(super) fn dimensions_differ_from(self, other: Self) -> bool {
        self.min_extent != other.min_extent
            || self.max_extent != other.max_extent
            || self.viewport != other.viewport
            || self.axis_direction != other.axis_direction
            || self.scale_factor.to_bits() != other.scale_factor.to_bits()
    }
}

/// One scroll lifecycle transition for a [`super::view::ScrollView`].
///
/// Collapses Flutter's `ScrollStartNotification`,
/// `ScrollUpdateNotification`, `UserScrollNotification`,
/// `OverscrollNotification`, and `ScrollEndNotification` family into
/// one ECS-native message, plus [`Self::Metrics`] for dimension changes
/// without scrolling (Flutter's separate `ScrollMetricsNotification`,
/// `widgets/scroll_position.dart:1161-1180`, folded into this enum so
/// hosts have exactly one scroll message stream).
///
/// Every variant carries the [`ScrollMetricsSnapshot`] taken at emit
/// time, the `depth` (number of scroll roots enclosing the source view;
/// `0` for a top-level view), and `user_initiated` (whether a user
/// gesture drove the current activity — see the module docs).
///
/// Read them through the fields or the [`Self::metrics`]/[`Self::depth`]/
/// [`Self::user_initiated`] accessors.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub enum ScrollNotification {
    /// Scrolling activity started (drag scrolling, pan, ballistic coast,
    /// programmatic animation, or an instant jump/wheel step).
    Started {
        /// The scroll view that started scrolling.
        entity: Entity,
        /// Metrics snapshot at the moment the activity started.
        metrics: ScrollMetricsSnapshot,
        /// Whether a user gesture drives this activity.
        user_initiated: bool,
        /// Number of scroll roots enclosing the source view.
        depth: usize,
    },
    /// The offset changed by `delta` to `offset`.
    Updated {
        /// The scroll view whose offset changed.
        entity: Entity,
        /// Distance the offset moved this step, in logical pixels.
        delta: Vec2,
        /// Offset after the move, in logical pixels (== `metrics.pixels`).
        offset: Vec2,
        /// Metrics snapshot after the move.
        metrics: ScrollMetricsSnapshot,
        /// Whether a user gesture drives this activity.
        user_initiated: bool,
        /// Number of scroll roots enclosing the source view.
        depth: usize,
    },
    /// Scrolling stopped (the activity that was running settled, was
    /// released without a fling, or finished animating).
    Ended {
        /// The scroll view that stopped scrolling.
        entity: Entity,
        /// Metrics snapshot at the moment scrolling stopped.
        metrics: ScrollMetricsSnapshot,
        /// Whether a user gesture drove this activity.
        user_initiated: bool,
        /// Number of scroll roots enclosing the source view.
        depth: usize,
    },
    /// Part of a user/programmatic delta was rejected past a boundary, or
    /// (under [`ScrollPhysics::Bouncing`]) the offset sits past the edge
    /// by this amount. Negative past the start edge, positive past the
    /// end edge (Flutter `OverscrollNotification.overscroll`,
    /// `widgets/scroll_notification.dart:216-219`).
    Overscroll {
        /// The scroll view that overscrolled.
        entity: Entity,
        /// Rejected/past-edge amount in logical pixels.
        amount: Vec2,
        /// Velocity of the activity at the moment of the hit, in logical
        /// pixels per second (Flutter `OverscrollNotification.velocity`,
        /// `widgets/scroll_notification.dart:226-237`: typically `0` for
        /// touch-driven overscroll, non-zero for ballistic/driven hits).
        velocity: Vec2,
        /// Metrics snapshot at the moment of the hit.
        metrics: ScrollMetricsSnapshot,
        /// Whether a user gesture drives this activity.
        user_initiated: bool,
        /// Number of scroll roots enclosing the source view.
        depth: usize,
    },
    /// The user scroll direction changed (including to
    /// [`ScrollDirection::Idle`] when scrolling stops). Only emitted for
    /// user-driven motion: programmatic jumps/animations and external
    /// `ScrollPosition` writes never produce a direction other than the
    /// closing [`ScrollDirection::Idle`] of a previously user-driven
    /// activity.
    UserScroll {
        /// The scroll view whose direction changed.
        entity: Entity,
        /// The new scroll direction.
        direction: ScrollDirection,
        /// Metrics snapshot at the moment the direction changed.
        metrics: ScrollMetricsSnapshot,
        /// Whether a user gesture drives this activity (always `true`
        /// for a direction other than [`ScrollDirection::Idle`]).
        user_initiated: bool,
        /// Number of scroll roots enclosing the source view.
        depth: usize,
    },
    /// The view's dimensions changed (viewport resize or content extent
    /// change) without necessarily scrolling (Flutter
    /// `ScrollMetricsNotification`, `widgets/scroll_position.dart:1161-1180`).
    /// The first sync pass of a view only establishes the baseline and
    /// does not emit this variant.
    Metrics {
        /// The scroll view whose dimensions changed.
        entity: Entity,
        /// Metrics snapshot carrying the new dimensions.
        metrics: ScrollMetricsSnapshot,
        /// Whether a user gesture drives the current activity, if any.
        user_initiated: bool,
        /// Number of scroll roots enclosing the source view.
        depth: usize,
    },
}

impl ScrollNotification {
    /// The scroll view this notification belongs to.
    #[must_use]
    pub const fn entity(self) -> Entity {
        match self {
            Self::Started { entity, .. }
            | Self::Updated { entity, .. }
            | Self::Ended { entity, .. }
            | Self::Overscroll { entity, .. }
            | Self::UserScroll { entity, .. }
            | Self::Metrics { entity, .. } => entity,
        }
    }

    /// The metrics snapshot taken when this notification was emitted
    /// (Flutter's `ScrollNotification.metrics`).
    #[must_use]
    pub const fn metrics(self) -> ScrollMetricsSnapshot {
        match self {
            Self::Started { metrics, .. }
            | Self::Updated { metrics, .. }
            | Self::Ended { metrics, .. }
            | Self::Overscroll { metrics, .. }
            | Self::UserScroll { metrics, .. }
            | Self::Metrics { metrics, .. } => metrics,
        }
    }

    /// Whether a user gesture drove the activity this notification
    /// belongs to (latched per activity, see the module docs).
    #[must_use]
    pub const fn user_initiated(self) -> bool {
        match self {
            Self::Started { user_initiated, .. }
            | Self::Updated { user_initiated, .. }
            | Self::Ended { user_initiated, .. }
            | Self::Overscroll { user_initiated, .. }
            | Self::UserScroll { user_initiated, .. }
            | Self::Metrics { user_initiated, .. } => user_initiated,
        }
    }

    /// Number of scroll roots enclosing the source view (`0` for a
    /// top-level view, `1` for a view nested directly inside another
    /// scroll view, and so on — the ECS analogue of Flutter's
    /// notification `depth`, `widgets/scroll_notification.dart:31-56`).
    #[must_use]
    pub const fn depth(self) -> usize {
        match self {
            Self::Started { depth, .. }
            | Self::Updated { depth, .. }
            | Self::Ended { depth, .. }
            | Self::Overscroll { depth, .. }
            | Self::UserScroll { depth, .. }
            | Self::Metrics { depth, .. } => depth,
        }
    }
}

/// Counts the scroll roots enclosing `entity` (its notification `depth`):
/// walks the `ChildOf` chain and counts ancestors present in `roots`
/// (the sync pass builds that set from its views query before the
/// per-view loop, when a notification writer exists).
///
/// The walk is bounded by
/// [`MAX_HIERARCHY_DEPTH`](super::constants::MAX_HIERARCHY_DEPTH) as a
/// malformed-hierarchy guard, like every other ancestor walk in the
/// scroll tree.
pub(super) fn scroll_depth_for(
    entity: Entity,
    parents: &Query<&ChildOf>,
    roots: &HashMap<Entity, usize>,
) -> usize {
    let mut depth = 0_usize;
    let mut current = entity;
    for _ in 0..MAX_HIERARCHY_DEPTH {
        match parents.get(current) {
            Ok(child_of) => {
                current = child_of.parent();
                if roots.contains_key(&current) {
                    depth = depth.saturating_add(1);
                }
            }
            Err(_) => break,
        }
    }
    depth
}

/// Rebuilds the per-root notification depth map for one sync pass: the
/// caller collects the current scroll roots (its views query is borrowed
/// mutably by the per-view loop that follows), this seeds every root at
/// `0`, then replaces each entry with its [`scroll_depth_for`] count.
pub(super) fn build_notification_depths(
    depths: &mut HashMap<Entity, usize>,
    roots: Vec<Entity>,
    parents: &Query<&ChildOf>,
) {
    depths.clear();
    for &entity in &roots {
        depths.insert(entity, 0);
    }
    for entity in roots {
        let depth = scroll_depth_for(entity, parents, depths);
        depths.insert(entity, depth);
    }
}

/// The window scale factor a snapshot for `computed` reports: the
/// inverse of the node's `inverse_scale_factor` when it is finite and
/// positive, else the DPR-1 fallback `1.0` (headless/unmeasured nodes).
pub(super) fn scale_factor_for_node(computed: Option<&ComputedNode>) -> f32 {
    computed.map_or(1.0, |node| {
        let inverse = node.inverse_scale_factor;
        if inverse.is_finite() && inverse > 0.0 {
            1.0 / inverse
        } else {
            1.0
        }
    })
}

/// Emits this frame's [`ScrollNotification`]s for one view (called by the
/// sync pass after the final offset for the frame is written).
///
/// `activity_active` is the tracker-driven part of "scrolling" the
/// state cannot see itself (a drag past its slop, a trackpad pan).
/// Ballistic velocity, running animations, and instant offset changes
/// (wheel, jumps, external `ScrollPosition` writes) count as activity
/// too.
///
/// `user_active` marks the same frame as user-driven. The caller passes
/// the tracker state plus any delta applied through
/// [`ScrollViewState::apply_user_offset`](super::state::ScrollViewState::apply_user_offset)/
/// [`ScrollViewState::scroll_by`](super::state::ScrollViewState::scroll_by)
/// since the last sync pass.
///
/// The state also records that delta as a pending user direction; the
/// two are OR-ed here so neither path can be missed. It latches into
/// the activity's `user_initiated` flag until the activity ends.
///
/// `depth` is the enclosing-scroll-root count from [`scroll_depth_for`]
/// and `scale_factor` the measured window scale for the snapshot.
///
/// Bookkeeping is written through the caller's `state`, which the sync
/// pass passes via `bypass_change_detection` so notification bookkeeping
/// never reads as an external write next frame.
#[allow(
    clippy::too_many_arguments,
    reason = "the sync pass's per-view emit inputs (trackers, depth, scale, restoration) are one cohesive call"
)]
#[allow(
    clippy::too_many_lines,
    reason = "single sequential notification-lifecycle pass matching Flutter ScrollPosition"
)]
pub(super) fn emit_notifications(
    writer: &mut Option<MessageWriter<ScrollNotification>>,
    entity: Entity,
    state: &mut ScrollViewState,
    activity_active: bool,
    user_active: bool,
    depth: usize,
    scale_factor: f32,
    mut restoration_store: Option<&mut ScrollRestorationStore>,
) {
    let mut write_notification = |notification: ScrollNotification| {
        if let Some(writer) = writer.as_mut() {
            writer.write(notification);
        }
    };
    // Overscroll accumulated by `apply_user_offset`/`scroll_by` and by
    // ballistic/driven boundary hits since the last sync pass (the part
    // wheel/drag used to discard; S-14: every activity reports its
    // `setPixels` overscroll, with the velocity it hit the edge at).
    let pending_overscroll = state.take_pending_overscroll();
    let pending_overscroll_velocity = state.take_pending_overscroll_velocity();
    // User direction recorded by `apply_user_offset`/`scroll_by` this
    // frame (Flutter dispatches the direction synchronously from those
    // calls; the sync pass coalesces it to one emission per frame).
    let pending_user_direction = state.take_pending_user_direction();
    let effective_user = user_active || pending_user_direction != ScrollDirection::Idle;
    if effective_user {
        state.notification_user_active = true;
    }
    let user_initiated = effective_user || state.notification_user_active;
    let metrics = ScrollMetricsSnapshot::from_state(state, scale_factor);
    // Bouncing past-edge travel: the offset minus its legal clamp. Only a
    // *change* of this excess (while actually moving) re-notifies, so a
    // finger held stationary past the edge does not spam per frame.
    let bouncing_excess = bouncing_overscroll_excess(state);
    let notified_excess = state.notified_overscroll;
    let delta = state.offset - state.last_notified_offset;
    let moved = delta != Vec2::ZERO;
    // A user direction attempt counts as activity even when the offset
    // could not move (a drag against the edge): Flutter's drag activity
    // reports direction + overscroll without a position change (S-14).
    let active = activity_active
        || moved
        || pending_overscroll != Vec2::ZERO
        || pending_user_direction != ScrollDirection::Idle;

    if active && !state.notification_active {
        write_notification(ScrollNotification::Started {
            entity,
            metrics,
            user_initiated,
            depth,
        });
        state.notification_active = true;
    }
    if moved {
        write_notification(ScrollNotification::Updated {
            entity,
            delta,
            offset: state.offset,
            metrics,
            user_initiated,
            depth,
        });
        state.last_notified_offset = state.offset;
    }
    // Direction changes come from user motion only (the pending
    // direction recorded by apply/scroll-by, or the frame delta while a
    // user tracker drives the view); programmatic motion never produces
    // a direction here — the closing Idle emission below is the only
    // UserScroll a programmatic tail of a user activity receives.
    let user_direction = if pending_user_direction != ScrollDirection::Idle {
        pending_user_direction
    } else if effective_user && moved {
        ScrollDirection::from_offset_delta(delta, state.axis)
    } else {
        ScrollDirection::Idle
    };
    if user_direction != ScrollDirection::Idle && user_direction != state.last_scroll_direction {
        write_notification(ScrollNotification::UserScroll {
            entity,
            direction: user_direction,
            metrics,
            user_initiated,
            depth,
        });
        state.last_scroll_direction = user_direction;
    }
    let excess_changed = bouncing_excess != notified_excess;
    if pending_overscroll != Vec2::ZERO
        || (bouncing_excess != Vec2::ZERO && excess_changed && moved)
    {
        // The pending batch carries the velocity it hit the edge at
        // (ballistic/driven); a pure bouncing excess reports the
        // state's current spring velocity.
        let velocity = if pending_overscroll == Vec2::ZERO {
            state.scroll_velocity
        } else {
            pending_overscroll_velocity
        };
        let amount = pending_overscroll + bouncing_excess;
        write_notification(ScrollNotification::Overscroll {
            entity,
            amount,
            velocity,
            metrics,
            user_initiated,
            depth,
        });
        // Indicator feed (WP-24-9/SCROLL-02): the same emission the
        // `Glowing`/`StretchingOverscrollIndicator` listen to in
        // Flutter (`overscroll_indicator.dart:235-285,728-758`) drives
        // the curves; the paint passes gate on the root's spec.
        state
            .overscroll_indicator
            .record(amount, velocity, state.viewport_extent);
    }
    if bouncing_excess == Vec2::ZERO {
        state.notified_overscroll = Vec2::ZERO;
    } else if excess_changed && moved {
        state.notified_overscroll = bouncing_excess;
    }

    // Dimension changes without scrolling (resize, content growth):
    // reported against the baseline snapshot of the previous emit, so a
    // steady view stays silent and the spawn frame only baselines.
    let metrics_changed = state
        .last_metrics_snapshot
        .is_some_and(|previous| metrics.dimensions_differ_from(previous));
    if metrics_changed {
        write_notification(ScrollNotification::Metrics {
            entity,
            metrics,
            user_initiated,
            depth,
        });
    }
    state.last_metrics_snapshot = Some(metrics);

    if !active && state.notification_active {
        if state.last_scroll_direction != ScrollDirection::Idle {
            write_notification(ScrollNotification::UserScroll {
                entity,
                direction: ScrollDirection::Idle,
                metrics,
                user_initiated,
                depth,
            });
            state.last_scroll_direction = ScrollDirection::Idle;
        }
        write_notification(ScrollNotification::Ended {
            entity,
            metrics,
            user_initiated,
            depth,
        });
        state.notification_active = false;
        state.notification_user_active = false;
        state.notified_overscroll = Vec2::ZERO;
        // Restoration is written when scrolling ends (Flutter saves the
        // offset in `didEndScroll` via the restoration bucket reuse,
        // `widgets/scroll_position.dart:500-546`; F-15, bucket-scoped
        // by WP-16/SCROLL-08: the view's bucket defaults to `""`).
        // `keep_scroll_offset == false` (Flutter
        // `ScrollController.keepScrollOffset: false`,
        // `widgets/scroll_controller.dart:96-111`; SCROLL-08/WP-4)
        // suppresses the save entirely: the offset is never stored,
        // so a later respawn starts from its initial offset again.
        if state.keep_scroll_offset
            && let (Some(id), Some(store)) =
                (state.restoration_id.as_deref(), restoration_store.as_mut())
        {
            let offset = state.offset;
            let bucket = state.restoration_bucket.as_deref().unwrap_or("");
            store.save_bucketed(bucket, id, offset);
        }
    }
}

/// Past-edge excess of a bouncing view's offset (`offset - clamp(offset)`),
/// componentwise; zero for other policies (their rejected overscroll
/// travels through the pending-overscroll field instead).
fn bouncing_overscroll_excess(state: &ScrollViewState) -> Vec2 {
    if state.physics == ScrollPhysics::Bouncing && state.out_of_range() {
        state.offset - state.clamped_offset(state.offset)
    } else {
        Vec2::ZERO
    }
}
