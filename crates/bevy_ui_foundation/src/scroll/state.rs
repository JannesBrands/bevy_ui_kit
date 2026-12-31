//! Runtime scroll state: offset, extents, and user-scroll application.

use super::config::AxisDirection;
use super::constants::SCROLL_MOMENTUM_IMPULSE_SECS;
use super::notifications::ScrollDirection;
use super::notifications::ScrollMetricsSnapshot;
use super::physics::ScrollAxis;
use super::physics::ScrollDecelerationRate;
use super::physics::ScrollPhysics;
use super::physics_primitives::Tolerance;
use super::policy::EffectiveScrollPhysics;
use super::policy::valid_spring;
use super::simulations::ScrollSpringDescription;
use crate::motion::EasingCurve;
use crate::numeric::finite_or;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::math::Vec2;
use bevy::ui::ComputedNode;
use bevy::ui::FlexDirection;

/// Result of a scroll step: how much moved and how much hit a boundary.
///
/// [`Self::overscroll`] mirrors Flutter's
/// `ScrollPhysics.applyBoundaryConditions` return value: it is negative when
/// the delta pushes past the leading edge, positive past the trailing edge, and
/// zero inside the scrollable range.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollDelta {
    /// Delta actually applied to the scroll offset.
    pub consumed: Vec2,
    /// Delta rejected by the boundary (reported, not applied).
    pub overscroll: Vec2,
}

impl ScrollDelta {
    /// A step that neither moved nor hit a boundary.
    pub const ZERO: Self = Self {
        consumed: Vec2::ZERO,
        overscroll: Vec2::ZERO,
    };

    /// Returns `true` when nothing was consumed and no boundary was hit.
    #[must_use]
    pub fn is_zero(self) -> bool {
        self.consumed == Vec2::ZERO && self.overscroll == Vec2::ZERO
    }
}

/// Snapshot returned by [`ScrollViewState::hold`] that can resume momentum.
///
/// Flutter's `ScrollPosition.hold` returns a `ScrollHoldController`; this is
/// the data half of that contract: [`ScrollViewState::hold`] stops the coast and
/// [`ScrollViewState::resume`] restarts it with the captured velocity.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollHold {
    /// Ballistic velocity captured when the hold started, in logical pixels
    /// per second.
    pub(super) velocity: Vec2,
}

impl ScrollHold {
    /// Captured ballistic velocity in logical pixels per second.
    ///
    /// Identical to [`Self::held_velocity`]; kept as a deprecated
    /// alias so the carried-momentum reading has one canonical name.
    #[deprecated(note = "use `held_velocity` (the carried-momentum reading)")]
    #[must_use]
    pub const fn velocity(self) -> Vec2 {
        self.velocity
    }

    /// Velocity frozen by [`ScrollViewState::hold`], for carried-momentum
    /// hosts (Flutter: the hold velocity feeds the next drag's
    /// `carriedMomentum`, `widgets/scroll_position_with_single_context.dart:252-259`;
    /// resuming the hold itself continues at velocity `0`, see
    /// [`ScrollViewState::resume`]).
    #[must_use]
    pub const fn held_velocity(self) -> Vec2 {
        self.velocity
    }
}

/// Emitted on a [`super::view::ScrollView`] entity when an animation ends.
///
/// Fires exactly once when a programmatic
/// [`ScrollViewState::animate_to`] animation reaches its target
/// (including a `reduced_motion` snap or an immediate zero-duration
/// jump), and also when a clamping animation is aborted at a boundary
/// before reaching its (out-of-range) target — then
/// [`Self::completed`] is `false` and [`Self::target`] is the boundary
/// offset the animation actually reached (found-scroll-sliver WP-6/S-17:
/// Flutter's `DrivenScrollActivity` ends at the boundary,
/// `widgets/scroll_activity.dart:703-770`). Cancelled animations (wheel
/// input, [`ScrollViewState::jump_to`],
/// [`ScrollViewState::hold`]) never emit it.
///
/// [`super::sync::sync_scroll_views_system`] triggers it from the completion flag that
/// [`ScrollViewState::advance_animation`] records; hosts that step the state
/// by hand can drain the same flag with
/// [`ScrollViewState::take_animation_completion`].
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct ScrollAnimationCompleted {
    /// The scroll view whose animation finished.
    pub entity: Entity,
    /// Final offset the animation settled at (the target on success, the
    /// reached boundary offset on a clamping abort).
    pub target: Vec2,
    /// Whether the animation reached its target; `false` when a
    /// clamping-physics animation aborted at a boundary short of an
    /// out-of-range target.
    pub completed: bool,
}

/// Which extents of a [`ScrollViewState`] have been measured, per axis and
/// kind (Flutter's separate `hasContentDimensions`/`hasViewportDimension`,
/// `widgets/scroll_metrics.dart:98-111`; S-30).
///
/// A flag is set by [`ScrollViewState::set_extents`] /
/// [`ScrollViewState::measure_from_computed`] (or by the builders for
/// pinned extents) when that component carries a positive extent; a
/// defensive fallback in the state also treats a directly written
/// positive extent component as measured, so hand-built states keep the
/// historical behaviour. An axis clamps only when *both* its viewport and
/// content extents are measured — knowing only the viewport must not
/// clamp an initial offset against an unknown (zero) content extent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "four independent per-axis measured flags mirroring Flutter's separate metrics predicates"
)]
pub struct ScrollExtentsMeasured {
    /// Whether the viewport extent on the horizontal axis is known.
    pub viewport_x: bool,
    /// Whether the viewport extent on the vertical axis is known.
    pub viewport_y: bool,
    /// Whether the content extent on the horizontal axis is known.
    pub content_x: bool,
    /// Whether the content extent on the vertical axis is known.
    pub content_y: bool,
}

impl ScrollExtentsMeasured {
    /// Returns `true` when any extent is measured (the legacy
    /// any-extent predicate behind
    /// [`ScrollViewState::has_measured_extents`]).
    #[must_use]
    pub const fn any(self) -> bool {
        self.viewport_x || self.viewport_y || self.content_x || self.content_y
    }

    /// Returns `true` when both extents of one axis are measured.
    #[must_use]
    pub const fn axis_measured(self, horizontal: bool) -> bool {
        if horizontal {
            self.viewport_x && self.content_x
        } else {
            self.viewport_y && self.content_y
        }
    }
}

/// One-shot outcome of a finished `animate_to`, drained by the sync pass
/// as [`ScrollAnimationCompleted`] (see
/// [`ScrollViewState::take_animation_completion`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ScrollAnimationCompletion {
    /// Offset the animation settled at.
    pub(super) target: Vec2,
    /// Whether the animation reached its target.
    pub(super) completed: bool,
}

/// Running programmatic scroll started by [`ScrollViewState::animate_to`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ScrollAnimation {
    /// Offset the animation started from.
    pub(super) from: Vec2,
    /// Offset the animation moves towards.
    pub(super) target: Vec2,
    /// Seconds elapsed since the animation started.
    pub(super) elapsed: f32,
    /// Total animation length in seconds.
    pub(super) duration: f32,
    /// Easing applied to the elapsed fraction.
    pub(super) curve: EasingCurve,
}

/// Runtime scroll state stored on a [`super::view::ScrollView`] container.
///
/// # Change-detection ownership (ARCH-FND-01)
///
/// This component deliberately mixes two field groups with different
/// writers:
///
/// * **Semantic fields** (`offset`, `viewport_extent`, `content_extent`,
///   `min_extent`, `physics` and the other flattened policy fields,
///   `scroll_velocity`, `tolerance`, `measured_extents`, …) are the public
///   contract.
/// * **Semantic writes by hosts** go through the methods ([`Self::jump_to`],
///   [`Self::scroll_by`], [`Self::set_extents`], …) or a live
///   [`super::config::ScrollConfig`] component.
/// * **Semantic writes by foundation sync systems** use only equality-gated
///   normal `Mut` writes, or `bypass_change_detection` plus an explicit
///   `set_changed()` when a semantic value actually moved.
/// * So `Changed<ScrollViewState>` observers downstream see real changes in
///   the frame they happen and stay silent on idle frames.
/// * **Sync-owned bookkeeping** (the `pub(super)` fields: `pending_*`,
///   `notification_*`, `last_notified_offset`, `overscroll_indicator`,
///   `restoration_applied`, `behavior_spawn*`, `paint_window_*`,
///   animation/rubber-band internals) belongs to the foundation sync
///   systems alone. Hosts must not write them.
/// * **Bookkeeping drains** may use `bypass_change_detection` *without*
///   `set_changed()`: that is the documented exception, not a hiding
///   workaround.
/// * A drain (for example notification emission, or the per-frame overscroll
///   indicator clock) carries no semantic change. Flagging it would make the
///   next sync pass misread its own bookkeeping as an external write
///   (blocking auto-measure and `ScrollPosition` adoption).
/// * **`last_written_scroll_position`** is the last-written snapshot the sync
///   pass compares native `ScrollPosition` writes against, to tell its own
///   mirrored writes from host input.
///
/// The offset is measured in logical pixels from the top-left content corner.
///
/// User input clamps into `min_extent..=max_offset` under
/// [`ScrollPhysics::Clamping`] (`0.0..=max_offset` at the default minimum;
/// WP-9).
///
/// Programmatic [`Self::jump_to`]/[`Self::animate_to`] set the offset
/// unclamped instead (Flutter `forcePixels`,
/// `widgets/scroll_position_with_single_context.dart:197-207`); the settle
/// path in [`super::sync::sync_scroll_views_system`] springs/clamps it back.
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent spawn/activity flags (scrollbar, auto-measure, always-scrollable, notification and settle bookkeeping) mirroring Flutter's public ScrollPosition surface"
)]
pub struct ScrollViewState {
    /// Axes this view scrolls along.
    pub axis: ScrollAxis,
    /// Direction of travel along [`Self::axis`] (Flutter
    /// `ScrollPosition.axisDirection`; SCROLL-04/WP-3).
    ///
    /// Mirrored from the view's [`super::config::ScrollConfig`] at
    /// spawn and on every config change (explicit
    /// [`super::config::ScrollConfig::axis_direction`] wins over the
    /// axis-plus-`reverse` derivation — see
    /// [`ScrollConfig::axis_direction_for`]). Hand-built states
    /// (no builder, no config component) keep the default
    /// [`AxisDirection::Down`]; set the field directly when a
    /// hand-built root scrolls reversed. [`Self::offset`] stays in
    /// Flutter pixels space (`0` at the start edge) for every
    /// direction; only the painted
    /// [`bevy::ui::ScrollPosition`](bevy::ui::ScrollPosition) is
    /// mirrored in the sync pass (see `paint_mirrored`).
    ///
    /// [`ScrollConfig::axis_direction_for`]: super::config::ScrollConfig::axis_direction_for
    /// [`super::config::ScrollConfig::axis_direction`]: super::config::ScrollConfig::axis_direction
    pub axis_direction: AxisDirection,
    /// Current scroll offset in logical pixels.
    pub offset: Vec2,
    /// Total content extent in logical pixels.
    pub content_extent: Vec2,
    /// Visible viewport extent in logical pixels.
    pub viewport_extent: Vec2,
    /// Smallest legal offset per axis (`ScrollMetrics.minScrollExtent`,
    /// `widgets/scroll_metrics.dart:88-98`; found-scroll-sliver
    /// WP-9/SCROLL-05).
    ///
    /// Defaults to [`Vec2::ZERO`] — the historical `0..=max` range.
    /// A negative component (the centered-viewport case: content
    /// conceptually sits before the zero line) extends the legal
    /// range below zero; offsets there are legal state but Bevy
    /// clamps [`bevy::ui::ScrollPosition`](bevy::ui::ScrollPosition)
    /// at `0`, so the sync pass paints the negative share through
    /// the content wrapper's transform (see
    /// [`Self::paint_clamped_offset`]). Non-finite components read
    /// as `0`, and the effective minimum never exceeds
    /// [`Self::finite_max_offset`] ([`Self::finite_min_offset`]).
    /// Set by [`super::view::ScrollView::min_extent`] or directly.
    ///
    /// Note: [`super::page_snap::PageSnap`] still rasterizes its
    /// pages from `0`; combining it with a nonzero minimum is not
    /// meaningful yet (the sliver viewport owns that composition,
    /// WP-11). [`super::fixed_extent::FixedExtentSnap`] instead
    /// rasterizes from its `index_offset` pivot, so a rebased
    /// fixed-extent wheel pairs a nonzero (negative) minimum here
    /// with the pivot-relative pixel range.
    pub min_extent: Vec2,
    /// Initial-placement fraction in `0.0..=1.0` (Flutter's viewport
    /// `anchor`, `rendering/viewport.dart:1657-1665`; WP-9/SCROLL-05,
    /// simplified — see below).
    ///
    /// `0.0` (the default) is the start edge: today's behaviour.
    /// A positive value places the *initial* offset at that fraction
    /// of the legal range (`min + anchor * (max - min)` per scroll
    /// axis, [`Self::anchor_offset`]) once the extents are first
    /// measured, so `0.5` starts a view centered on its content.
    /// This is deliberately **not** Flutter's `RenderViewport`
    /// anchor placement (the zero line painted at
    /// `anchor * viewportDimension` against a center sliver): a
    /// flex `ScrollView` has no center sliver or reverse-growth
    /// slivers, so the fraction positions the start offset inside
    /// `min..=max` instead of shifting the paint. The full
    /// center-sliver semantics arrive with the sliver viewport
    /// (WP-11). The placement is one-shot: it is superseded by an
    /// explicit builder offset once extents are pinned at spawn
    /// only when no initial page applies, by a restored offset, and
    /// by any movement method before the first measurement. Set by
    /// [`super::view::ScrollView::anchor`] or directly (direct
    /// writes take effect only while the internal anchor-pending
    /// flag is still set — the builder sets it together with the
    /// fraction).
    pub anchor: f32,
    /// Whether the one-shot [`Self::anchor`] placement is still
    /// armed (builder-spawned views with a positive anchor;
    /// `false` for hand-built states and after the placement,
    /// a takeover, or a restoration ran).
    pub(super) anchor_pending: bool,
    /// Whether the builder spawned a scrollbar overlay for this view.
    pub show_scrollbar: bool,
    /// Whether [`super::sync::sync_scroll_views_system`] refreshes the extents from the
    /// container's [`ComputedNode`] after layout.
    ///
    /// Flutter's viewport measures itself on every layout pass, so this defaults
    /// to `true`. [`super::view::ScrollView::extents`] pins explicit values instead (useful
    /// for headless tests and for content sized outside of the UI layout pass).
    pub auto_measure: bool,
    /// Ballistic scroll velocity in logical pixels per second.
    ///
    /// Set by drag flings and by trackpad-pan releases (or hosts seeding it
    /// directly); plain wheel input does **not** seed it — Flutter applies
    /// wheel deltas directly (`pointerScroll`), while a phased pixel-wheel
    /// pan (`Started`/`Moved`/`Ended`) is a drag gesture whose release
    /// velocity seeds the coast. [`super::sync::sync_scroll_views_system`] advances it with
    /// [`Self::advance_momentum`] (Flutter
    /// `ScrollPhysics.createBallisticSimulation`). Zero at rest.
    pub scroll_velocity: Vec2,
    /// Physics policy governing user input and boundary handling.
    pub physics: ScrollPhysics,
    /// Deceleration mode used by the bouncing friction helpers.
    pub deceleration_rate: ScrollDecelerationRate,
    /// Fling-gate minimum travel distance override in logical pixels
    /// (`ScrollPhysics.minFlingDistance`, materialized from
    /// [`super::policy::ScrollPhysicsPolicy`]; `None` keeps the resolved
    /// kind-aware hit slop the drag/wheel/thumb gates already use).
    pub min_fling_distance: Option<f32>,
    /// Drag-start distance-motion threshold in logical pixels
    /// (`dragStartDistanceMotionThreshold`, materialized from the policy;
    /// `None` enforces nothing). Read through
    /// [`Self::effective_drag_start_threshold`], which falls back to the
    /// bouncing default for hand-built states whose `physics` was set
    /// directly.
    pub drag_start_threshold: Option<f32>,
    /// Whether implicit (focus-reveal) scrolling may move this view
    /// (`allowImplicitScrolling`, materialized from the policy).
    pub allow_implicit_scrolling: bool,
    /// Whether selection-edge scrolling may reveal content
    /// (`allowSelectionEdgeScrolling`, materialized from the policy).
    /// Consumed by [`Self::apply_selection_edge_scroll`]: false rejects
    /// selection-edge deltas even when the view would otherwise scroll.
    pub allow_selection_edge_scrolling: bool,
    /// Ballistic spring override (`ScrollPhysics.spring`, materialized
    /// from the policy). `None` keeps the base physics' spring for
    /// [`Self::deceleration_rate`]; read through
    /// [`Self::effective_spring_description`].
    pub spring_override: Option<ScrollSpringDescription>,
    /// Deferred-loading recommendation flag (`recommendDeferredLoading`,
    /// materialized from the policy); read through
    /// [`Self::recommend_deferred_loading`].
    pub deferred_loading_recommended: bool,
    /// Done tolerance of this view's ballistic simulations
    /// (`ScrollPhysics.toleranceFor`, `widgets/scroll_physics.dart:462-468`;
    /// found-scroll-sliver WP-2/S-02).
    ///
    /// Defaults to the DPR-1 tolerance (`Tolerance::for_dpr(1.0)`: `1 px`,
    /// `20 px/s`); [`Self::measure_from_computed`] refreshes it from the
    /// node's scale factor (`Tolerance::for_scale_factor`), and hosts
    /// with a known window scale can set it via
    /// [`Self::update_tolerance_for_scale_factor`]. The ballistic
    /// advance and page snapping thread it into every sub-simulation.
    pub tolerance: Tolerance,
    /// Whether user scrolling is accepted even when the content fits the
    /// viewport (Flutter's `AlwaysScrollableScrollPhysics`).
    ///
    /// Defaults to `false`: a measured view whose content fits
    /// ([`ScrollViewState::max_offset`] is zero on the scroll axis) rejects
    /// user drags at [`ScrollViewState::offset`] `0.0`, so the gesture can
    /// reach the children underneath instead.
    pub always_scrollable: bool,
    /// Which extents have been measured, per axis and kind (S-30).
    ///
    /// Maintained by [`Self::set_extents`] /
    /// [`Self::measure_from_computed`] and the builders; read through
    /// [`Self::has_measured_extents`] (any-extent compatibility wrapper)
    /// or [`ScrollExtentsMeasured::axis_measured`]. Offsets clamp per
    /// axis only once that axis's viewport *and* content extents are
    /// known, so a partially measured view keeps its initial offset on
    /// the unmeasured axis.
    pub measured_extents: ScrollExtentsMeasured,
    /// Rubber-band decision of the running ballistic activity, per axis
    /// (`[x, y]`; S-15).
    ///
    /// `None` until the first ballistic step of an activity decides —
    /// once, from the seeded velocity (stationary + out of range picks
    /// Flutter's exponential rubber-band spring,
    /// `widgets/scroll_physics.dart:882-884`) — and then stays fixed for
    /// the whole settle instead of being re-derived per frame. Cleared
    /// when the axis re-enters the legal range or a new activity seeds a
    /// velocity / applies a user offset.
    pub(super) rubber_band_decision: [Option<bool>; 2],
    /// Running programmatic scroll started by [`Self::animate_to`].
    pub(super) animation: Option<ScrollAnimation>,
    /// Outcome of an [`Self::animate_to`] animation that has ended but
    /// whose [`ScrollAnimationCompleted`] event has not been drained yet
    /// (by [`super::sync::sync_scroll_views_system`] or [`Self::take_animation_completion`]).
    pub(super) completed_animation: Option<ScrollAnimationCompletion>,
    /// Restoration key of this view (Flutter's restoration id, F-15).
    ///
    /// Set by [`super::view::ScrollView::restoration_id`]: the offset is
    /// written to [`super::control::ScrollRestorationStore`] whenever
    /// scrolling ends, and restored on the first sync pass of a view
    /// spawned with the same id.
    pub restoration_id: Option<String>,
    /// Restoration bucket scoping [`Self::restoration_id`] (Flutter's
    /// restoration bucket path; WP-16/C58/F8, SCROLL-08).
    ///
    /// Set by [`super::view::ScrollView::restoration_bucket`]; `None`
    /// (the default) reads and writes the store's default bucket
    /// (`""`), so bucket-less restorations keep their legacy keys.
    /// Two views may share an id in different buckets without
    /// colliding.
    pub restoration_bucket: Option<String>,
    /// Whether this view's offset participates in restoration at all
    /// (Flutter `ScrollController.keepScrollOffset`,
    /// `widgets/scroll_controller.dart:96-111`; SCROLL-08/WP-4).
    ///
    /// Defaults to `true`. With `false` the offset is neither written
    /// to [`super::control::ScrollRestorationStore`] when scrolling
    /// ends nor restored from it on the first sync pass — the view
    /// always starts at its builder/initial offset, exactly like a
    /// Flutter position whose controller sets `keepScrollOffset:
    /// false` (`initialScrollOffset` only). Set by
    /// [`super::view::ScrollView::keep_scroll_offset`].
    pub keep_scroll_offset: bool,
    /// Whether the restoration lookup for this state already ran
    /// (`false` until the first sync pass with a restoration store).
    pub(super) restoration_applied: bool,
    /// Overscroll accumulated by [`Self::apply_user_offset`] /
    /// [`Self::scroll_by_with_overscroll`] and by ballistic/driven
    /// boundary hits since the last sync pass; drained by the sync pass
    /// as [`super::notifications::ScrollNotification::Overscroll`]
    /// (WP-6/F-05, WP-7/SCROLL-13) instead of being discarded by
    /// wheel/drag callers.
    pub(super) pending_overscroll: Vec2,
    /// Velocity each [`Self::pending_overscroll`] component hit its edge
    /// at (WP-7/SCROLL-13, S-14): `0` for touch/wheel-driven excess, the
    /// ballistic/driven velocity for activity hits. Drained with the
    /// pending amount by the sync pass.
    pub(super) pending_overscroll_velocity: Vec2,
    /// User scroll direction recorded by the last
    /// [`Self::apply_user_offset`] / consumed
    /// [`Self::scroll_by_with_overscroll`] since the last sync pass
    /// (WP-7/SCROLL-13): Flutter dispatches the direction synchronously
    /// from those calls (`updateUserScrollDirection`,
    /// `widgets/scroll_position_with_single_context.dart:124-168,210-231`),
    /// so the state records it here and the sync pass emits it (one
    /// coalesced emission per frame). Drained every emit.
    pub(super) pending_user_direction: ScrollDirection,
    /// Whether a [`super::notifications::ScrollNotification::Started`]
    /// was emitted without its [`super::notifications::ScrollNotification::Ended`]
    /// yet (sync bookkeeping).
    pub(super) notification_active: bool,
    /// Offset the last [`super::notifications::ScrollNotification::Updated`]
    /// reported (sync bookkeeping; seeded with the spawn offset).
    pub(super) last_notified_offset: Vec2,
    /// Last emitted user-scroll direction (sync bookkeeping).
    pub(super) last_scroll_direction: ScrollDirection,
    /// Whether the current notification activity was user-driven at any
    /// point (sync bookkeeping, WP-7/SCROLL-13): latched by the first
    /// user-active emit of the activity, cleared when it ends, and
    /// copied into every notification's `user_initiated` flag.
    pub(super) notification_user_active: bool,
    /// Metrics snapshot of the previous emit (sync bookkeeping,
    /// WP-7/SCROLL-13): the baseline
    /// [`super::notifications::ScrollNotification::Metrics`] compares
    /// dimension changes against. `None` until the first emit.
    pub(super) last_metrics_snapshot: Option<ScrollMetricsSnapshot>,
    /// Last bouncing past-edge excess already notified, so a stationary
    /// held overscroll does not re-notify every frame (sync bookkeeping).
    pub(super) notified_overscroll: Vec2,
    /// Animated overscroll-indicator state (WP-24-9/SCROLL-02): fed by
    /// every `Overscroll` emission in `emit_notifications` and by the
    /// live bouncing excess, painted by
    /// [`super::overscroll_indicator::sync_overscroll_indicators_system`]
    /// (glow) and the sync wrapper paint (stretch). Zero = no paint.
    pub(super) overscroll_indicator: super::overscroll_indicator::OverscrollIndicatorState,
    /// Set by [`Self::jump_to_without_settling`]: the out-of-range offset
    /// is kept raw and no settle/spring runs until the next user offset,
    /// jump, or animation clears the flag (Flutter's
    /// `jumpToWithoutSettling`, `scroll_position_with_single_context.dart:241-250`).
    pub(super) suppress_settle: bool,
    /// Spawn-time builder markers for the live
    /// [`super::behavior::ScrollBehaviorResource`] inheritance pass
    /// (WP-2/SCROLL-02, WP-24-8/SCROLL-04): which builder fields were
    /// set explicitly, and whether the first pass already ran. All
    /// `false` for hand-built states, which the pass never touches.
    pub(super) behavior_spawn: super::behavior::ScrollBehaviorSpawnFlags,
    /// The `ScrollConfig` the builder resolved at spawn (WP-2): if a
    /// host replaces or mutates the live config component before the
    /// first inheritance pass ran, the divergence from this snapshot
    /// marks the root as host-controlled and the pass leaves it alone.
    /// After the first pass the snapshot is also the base the live
    /// pass recomputes the expected inherited value from (host
    /// divergences on the live component count as owned fields).
    /// `None` for hand-built states.
    pub(super) behavior_spawn_config: Option<super::config::ScrollConfig>,
    /// The resolved inheritance source (nearest
    /// [`super::behavior::ScrollBehaviorComponent`] ancestor or the
    /// app-wide resource) last applied by the live pass (WP-24-8):
    /// `None` until the first successful pass. The pass compares the
    /// live config against what this source plus the spawn snapshot
    /// would produce to detect host-owned field groups.
    pub(super) behavior_last_inherited: Option<super::behavior::ScrollBehaviorResource>,
    /// Whether this root's content is flex-laid under a
    /// [`super::view::ScrollContentWrapper`] by the `ScrollView`
    /// builder (WP-3/SCROLL-04), or marked so by a hand-built root
    /// through [`Self::set_flex_content`]. Only flex content gets
    /// the reversed paint treatment (reverse wrapper flex +
    /// mirrored `ScrollPosition`); virtual lists (absolutely
    /// positioned rows) and other hand-built roots keep the
    /// historical sign-flip-only reverse behaviour.
    pub(super) flex_content: bool,
    /// The content wrapper's flex direction before any reverse
    /// flip (the host-styled root direction the builder copied at
    /// spawn, SCROLL-04/WP-3). The sync pass restores this whenever
    /// the direction stops being reversed, so a live
    /// `reverse` toggle does not strand the wrapper.
    pub(super) content_wrapper_base_flex: FlexDirection,
    /// Shift added to the pixels-space [`Self::offset`] to obtain the
    /// painted spacer window start for centered sliver viewports
    /// (`reverse_total - anchor * viewport`; SCROLL-31/WP-28-1).
    /// Zero for every non-centered view, where the two offsets are
    /// identical.
    pub(super) paint_window_shift: Vec2,
    /// Per-axis maximum painted spacer window start when it differs
    /// from the legal pixels maximum (centered sliver viewports use
    /// `max(total_extent - viewport, 0)`; `None` derives the maximum
    /// from [`Self::finite_max_offset`] for every other view).
    pub(super) paint_window_max: Option<Vec2>,
    /// Last `ScrollPosition` value the sync pass itself wrote for a
    /// paint-mirrored view (SCROLL-04/WP-3). Adoption compares
    /// against it so the pass's own mirrored write is never
    /// re-adopted as native input on the next frame (the un-mirror
    /// arithmetic would otherwise drift the offset whenever the
    /// measured maximum changed between frames).
    pub(super) last_written_scroll_position: Vec2,
    /// Per-axis `(horizontal, vertical)` leading directions for a
    /// true two-dimensional viewport root (issue #46): the single
    /// [`Self::axis_direction`] cannot express mixed pairs like
    /// `Left`/`Down`, and input signs must follow each axis' paint
    /// mirroring or the content moves against the pointer on the
    /// mismatched axis. `None` for every other view, whose input
    /// paths keep deriving both components from the one direction
    /// exactly as before. Set at two-dimensional spawn and kept in
    /// sync from `TwoDimensionalViewportState` by its sync pass.
    pub(super) both_directions: Option<(AxisDirection, AxisDirection)>,
}

impl Default for ScrollViewState {
    fn default() -> Self {
        Self {
            axis: ScrollAxis::Vertical,
            axis_direction: AxisDirection::Down,
            offset: Vec2::ZERO,
            content_extent: Vec2::ZERO,
            viewport_extent: Vec2::ZERO,
            min_extent: Vec2::ZERO,
            anchor: 0.0,
            anchor_pending: false,
            show_scrollbar: false,
            auto_measure: true,
            scroll_velocity: Vec2::ZERO,
            physics: ScrollPhysics::Clamping,
            deceleration_rate: ScrollDecelerationRate::Normal,
            min_fling_distance: None,
            drag_start_threshold: None,
            allow_implicit_scrolling: true,
            allow_selection_edge_scrolling: true,
            spring_override: None,
            deferred_loading_recommended: false,
            tolerance: Tolerance::for_dpr(1.0),
            always_scrollable: false,
            measured_extents: ScrollExtentsMeasured::default(),
            rubber_band_decision: [None, None],
            animation: None,
            completed_animation: None,
            restoration_id: None,
            restoration_bucket: None,
            keep_scroll_offset: true,
            restoration_applied: false,
            pending_overscroll: Vec2::ZERO,
            pending_overscroll_velocity: Vec2::ZERO,
            pending_user_direction: ScrollDirection::Idle,
            notification_active: false,
            last_notified_offset: Vec2::ZERO,
            last_scroll_direction: ScrollDirection::Idle,
            notification_user_active: false,
            last_metrics_snapshot: None,
            notified_overscroll: Vec2::ZERO,
            overscroll_indicator: super::overscroll_indicator::OverscrollIndicatorState::default(),
            suppress_settle: false,
            behavior_spawn: super::behavior::ScrollBehaviorSpawnFlags::default(),
            behavior_spawn_config: None,
            behavior_last_inherited: None,
            flex_content: false,
            content_wrapper_base_flex: FlexDirection::Column,
            paint_window_shift: Vec2::ZERO,
            paint_window_max: None,
            last_written_scroll_position: Vec2::ZERO,
            both_directions: None,
        }
    }
}

impl ScrollViewState {
    /// Largest legal offset for the current extents.
    #[must_use]
    pub fn max_offset(&self) -> Vec2 {
        (self.content_extent - self.viewport_extent).max(Vec2::ZERO)
    }

    /// Returns `true` once a viewport or content extent is known.
    ///
    /// Before the first layout pass both extents are zero. An initial offset
    /// requested by the caller (Flutter `ScrollController.initialScrollOffset`)
    /// must survive that window: clamping it against a zero-sized viewport would
    /// silently reset every deep link and restored scroll position to the top.
    #[must_use]
    pub fn has_measured_extents(&self) -> bool {
        self.measured_extents.any()
            || self.viewport_measured(true)
            || self.viewport_measured(false)
            || self.content_measured(true)
            || self.content_measured(false)
    }

    /// Materializes a flattened [`EffectiveScrollPhysics`] onto this
    /// state: the concrete physics, every policy override, and the
    /// always-scrollable flag are replaced wholesale (the spawn path and
    /// the config-change sync in
    /// [`super::sync::sync_scroll_views_system`] call this, so a policy
    /// removed from the config also reverts here). Deceleration rate and
    /// tolerance are config/state-owned and untouched.
    pub const fn apply_effective_physics(&mut self, effective: &EffectiveScrollPhysics) {
        self.physics = effective.physics;
        self.min_fling_distance = effective.min_fling_distance;
        self.drag_start_threshold = effective.drag_start_threshold;
        self.allow_implicit_scrolling = effective.allow_implicit_scrolling;
        self.allow_selection_edge_scrolling = effective.allow_selection_edge_scrolling;
        self.spring_override = effective.spring_override;
        self.deferred_loading_recommended = effective.recommend_deferred_loading;
        self.always_scrollable = effective.always_scrollable;
    }

    /// The drag-start distance-motion threshold actually enforced
    /// (`dragStartDistanceMotionThreshold`): the materialized override
    /// when valid, else the base physics' default (`3.5 px` for
    /// [`ScrollPhysics::Bouncing`], none otherwise — so hand-built states
    /// that set `physics` directly still get the bouncing threshold).
    #[must_use]
    pub const fn effective_drag_start_threshold(&self) -> Option<f32> {
        match self.drag_start_threshold {
            Some(threshold) if threshold.is_finite() && threshold > 0.0 => Some(threshold),
            _ => self.physics.drag_start_distance_motion_threshold(),
        }
    }

    /// The fling-gate minimum travel distance for a release: the
    /// materialized `minFlingDistance` override when valid, else the
    /// caller's resolved fallback (the kind-aware hit slop for pointer
    /// drags, the touch slop for trackpad pans and thumb drags).
    #[must_use]
    pub const fn effective_min_fling_distance(&self, fallback: f32) -> f32 {
        match self.min_fling_distance {
            Some(distance) if distance.is_finite() && distance >= 0.0 => distance,
            _ => fallback,
        }
    }

    /// The ballistic spring this state simulates with: the materialized
    /// `spring_override` when valid, else the base physics' spring for
    /// [`Self::deceleration_rate`].
    #[must_use]
    pub const fn effective_spring_description(&self) -> ScrollSpringDescription {
        match valid_spring(self.spring_override) {
            Some(spring) => spring,
            None => self.physics.spring_description(self.deceleration_rate),
        }
    }

    /// Whether expensive work should be deferred while this view scrolls
    /// (`ScrollPhysics.recommendDeferredLoading`,
    /// `widgets/scroll_physics.dart:289-295`; reduced to the policy flag —
    /// see [`super::policy::ScrollPhysicsPolicy`]). Defaults to `false`.
    #[must_use]
    pub const fn recommend_deferred_loading(&self) -> bool {
        self.deferred_loading_recommended
    }

    /// Marks this root as flex-laid content under a
    /// [`super::view::ScrollContentWrapper`] whose pre-reverse flex
    /// direction is `content_wrapper_base_flex` — the treatment
    /// builder-spawned views receive at spawn (`finalize_spawn_state`,
    /// SCROLL-04/WP-3). Hand-built roots that parent their content
    /// under such a wrapper themselves (for example a pager whose
    /// page slots resolve percent widths against the viewport) call
    /// this so the sync pass flips the wrapper and mirrors the
    /// painted [`bevy::ui::ScrollPosition`] for a reversed axis
    /// direction exactly like builder views.
    pub const fn set_flex_content(&mut self, content_wrapper_base_flex: FlexDirection) {
        self.flex_content = true;
        self.content_wrapper_base_flex = content_wrapper_base_flex;
    }

    /// Whether the painted `ScrollPosition` is mirrored against the
    /// pixels-space [`Self::offset`] (SCROLL-04/WP-3): flex-laid,
    /// single-axis, reversed views only. [`ScrollAxis::Both`] views
    /// flip signs only (no layout flip — Flutter's single-axis
    /// parity), virtual lists and hand-built roots without
    /// [`Self::set_flex_content`] are excluded (they carry no flex
    /// content wrapper).
    #[must_use]
    pub const fn paint_mirrored(&self) -> bool {
        self.flex_content
            && self.axis_direction.is_reversed()
            && matches!(self.axis, ScrollAxis::Vertical | ScrollAxis::Horizontal)
    }

    /// Translates a pointer-drag delta into pixels space per axis:
    /// a two-dimensional root ([`Self::both_directions`] set) signs
    /// each component by its own axis direction so the content
    /// follows the pointer on both axes; every other view keeps the
    /// single-direction translation of `fallback` (the caller's
    /// config-derived direction) exactly as before.
    #[must_use]
    pub(super) fn pointer_offset_delta(
        &self,
        fallback: AxisDirection,
        pointer_delta: Vec2,
    ) -> Vec2 {
        match self.both_directions {
            Some((horizontal, vertical)) => Vec2::new(
                -horizontal.sign() * pointer_delta.x,
                -vertical.sign() * pointer_delta.y,
            ),
            None => fallback.offset_delta_for_pointer(pointer_delta),
        }
    }

    /// The `(horizontal, vertical)` directions input is signed by:
    /// the own pair of a two-dimensional root, else `fallback` (the
    /// caller's config-derived direction) for both components.
    #[must_use]
    pub(super) fn direction_pair(&self, fallback: AxisDirection) -> (AxisDirection, AxisDirection) {
        self.both_directions.unwrap_or((fallback, fallback))
    }

    /// Converts a delta from the pixels space of a view with the
    /// `source` directions into the pixels space of this view, which
    /// flips each component whose directions differ. `fallback` is
    /// this view's config-derived direction.
    #[must_use]
    pub(super) fn offset_delta_from(
        &self,
        source: (AxisDirection, AxisDirection),
        fallback: AxisDirection,
        delta: Vec2,
    ) -> Vec2 {
        let (horizontal, vertical) = self.direction_pair(fallback);
        Vec2::new(
            source.0.sign() * horizontal.sign() * delta.x,
            source.1.sign() * vertical.sign() * delta.y,
        )
    }

    /// Maps a pixels-space offset to the painted
    /// [`bevy::ui::ScrollPosition`](bevy::ui::ScrollPosition) value:
    /// the paint-clamped offset ([`Self::paint_clamped_offset`] —
    /// a legal negative share below `0` paints at `0` here and
    /// travels through the wrapper instead, WP-9), mirrored as
    /// `max - offset` when [`Self::paint_mirrored`] (pixels `0` —
    /// first item at the bottom/right under the reverse wrapper —
    /// paints at `ScrollPosition = max`). The cross axis passes
    /// through (paint-clamped).
    #[must_use]
    pub(super) fn mirror_scroll_position(&self, offset: Vec2) -> Vec2 {
        let window = self.paint_clamped_offset(offset);
        if !self.paint_mirrored() {
            return window;
        }
        let max_window = self.painted_window_max();
        match self.axis {
            ScrollAxis::Vertical => Vec2::new(window.x, max_window.y - window.y),
            ScrollAxis::Horizontal => Vec2::new(max_window.x - window.x, window.y),
            ScrollAxis::Both => window,
        }
    }

    /// Inverse of [`Self::mirror_scroll_position`]: maps a painted
    /// `ScrollPosition` (a native/host write being adopted) back
    /// into pixels space with the same `max - value` mirror and the
    /// centered-view window-to-pixels shift.
    #[must_use]
    pub(super) fn unmirror_scroll_position(&self, scroll_position: Vec2) -> Vec2 {
        let window = self.clamped_painted_window(scroll_position);
        let window = if self.paint_mirrored() {
            let max_window = self.painted_window_max();
            match self.axis {
                ScrollAxis::Vertical => Vec2::new(window.x, max_window.y - window.y),
                ScrollAxis::Horizontal => Vec2::new(max_window.x - window.x, window.y),
                ScrollAxis::Both => window,
            }
        } else {
            window
        };
        Vec2::new(
            window.x - self.paint_window_shift.x,
            window.y - self.paint_window_shift.y,
        )
    }

    /// Per-component signs for the wrapper paint
    /// (SCROLL-04/WP-3, generalized by WP-9): the wrapper
    /// translation is
    /// `paint_signs * (offset - paint_clamped_offset)` componentwise —
    /// `-1` normally (past-end overscroll paints up/left), `+1` on
    /// a paint-mirrored scroll axis (past-start overscroll paints
    /// down/right toward the bottom/right start edge, past-end
    /// overscroll paints the mirrored way — both follow from the
    /// mirrored `ScrollPosition` the layout already applied).
    #[must_use]
    pub(super) const fn paint_signs(&self) -> Vec2 {
        let mirrored = self.paint_mirrored();
        Vec2::new(
            if mirrored && self.axis.allows_horizontal() {
                1.0
            } else {
                -1.0
            },
            if mirrored && self.axis.allows_vertical() {
                1.0
            } else {
                -1.0
            },
        )
    }

    /// The flex direction the content wrapper should carry for the
    /// current [`Self::axis_direction`] (SCROLL-04/WP-3): the
    /// reverse flex on a paint-mirrored view, the spawn-time base
    /// direction otherwise. Meaningful only for
    /// [`Self::flex_content`] roots; the sync pass applies it when
    /// the two differ.
    #[must_use]
    pub(super) const fn desired_wrapper_flex(&self) -> FlexDirection {
        super::view::content_wrapper_flex(
            self.axis,
            self.axis_direction,
            self.content_wrapper_base_flex,
        )
    }

    /// Whether the viewport extent of one axis is known (flag or a
    /// directly written positive extent).
    pub(super) fn viewport_measured(&self, horizontal: bool) -> bool {
        if horizontal {
            self.measured_extents.viewport_x || self.viewport_extent.x > 0.0
        } else {
            self.measured_extents.viewport_y || self.viewport_extent.y > 0.0
        }
    }

    /// Whether the content extent of one axis is known (flag or a
    /// directly written positive extent).
    pub(super) fn content_measured(&self, horizontal: bool) -> bool {
        if horizontal {
            self.measured_extents.content_x || self.content_extent.x > 0.0
        } else {
            self.measured_extents.content_y || self.content_extent.y > 0.0
        }
    }

    /// Whether one axis may clamp: both its viewport and content extents
    /// are known (S-30). The other axis clamps independently.
    pub(super) fn axis_measured(&self, horizontal: bool) -> bool {
        self.viewport_measured(horizontal) && self.content_measured(horizontal)
    }

    /// Clears the rubber-band decisions of both axes (a new activity —
    /// velocity seed, user offset, jump, hold — decides afresh, S-15).
    pub(super) const fn reset_rubber_band_decision(&mut self) {
        self.rubber_band_decision = [None, None];
    }

    /// Clamps [`Self::offset`] into the legal
    /// `finite_min_offset()..=finite_max_offset()` range (WP-9;
    /// `0.0..=max_offset` for the default minimum), per measured
    /// axis.
    ///
    /// While an axis's extents are still unmeasured that axis's offset
    /// is only sanitized, so the initial offset survives until the first
    /// layout pass on that axis (S-30); the other axis clamps if its
    /// extents are known.
    pub fn clamp_offset(&mut self) {
        self.offset = self.clamped_offset(self.offset);
    }

    /// Clamps `offset` without mutating the state, per measured axis,
    /// into [`Self::finite_min_offset`]..=[`Self::finite_max_offset`]
    /// (WP-9/SCROLL-05: a negative minimum keeps its legal negative
    /// share in the state; only the *paint* clamp at `0` differs —
    /// see [`Self::paint_clamped_offset`]).
    #[must_use]
    pub fn clamped_offset(&self, offset: Vec2) -> Vec2 {
        let min = self.finite_min_offset();
        let max = self.finite_max_offset();
        Vec2::new(
            clamp_axis_offset(
                sanitize_offset_component(offset.x),
                self.axis_measured(true),
                min.x,
                max.x,
            ),
            clamp_axis_offset(
                sanitize_offset_component(offset.y),
                self.axis_measured(false),
                min.y,
                max.y,
            ),
        )
    }

    /// Scrolls by `delta`, respecting [`Self::axis`], and returns the actually consumed delta.
    ///
    /// The returned delta is the part actually applied along this view's
    /// [`ScrollAxis`]; callers (such as the wheel system) decide whether an
    /// unconsumed remainder is forwarded to a parent container.
    #[must_use]
    pub fn scroll_by(&mut self, delta: Vec2) -> Vec2 {
        self.scroll_by_with_overscroll(delta).consumed
    }

    /// Scrolls by `delta` and reports both the applied movement and the
    /// boundary excess that was rejected.
    ///
    /// This is the 2D form of Flutter's
    /// `ScrollPhysics.applyBoundaryConditions`: [`ScrollDelta::overscroll`]
    /// carries the part of the delta that lies outside
    /// `min_extent..=max_offset` (WP-9) so
    /// callers can drive an overscroll indicator or a bounce animation. The
    /// stored offset is still clamped into that legal range, and
    /// [`ScrollPhysics::Bouncing`] reports zero overscroll
    /// because its physics permits the excess.
    #[must_use]
    pub fn scroll_by_with_overscroll(&mut self, delta: Vec2) -> ScrollDelta {
        // A user or programmatic delta takes over from a running animation,
        // matching Flutter's activity replacement.
        self.animation = None;
        self.anchor_pending = false;
        self.reset_rubber_band_decision();
        if !delta.is_finite() {
            return ScrollDelta::ZERO;
        }

        self.clamp_offset();
        let before = self.offset;
        let masked = self.axis.mask(delta);
        let proposed = before + masked;
        let min_offset = self.finite_min_offset();
        let max_offset = self.finite_max_offset();
        // Overscroll is only defined on axes whose extents are known
        // (S-30); an unmeasured axis reports zero excess.
        let overscroll = boundary_overscroll(
            self.physics,
            before,
            min_offset,
            max_offset,
            proposed,
            [self.axis_measured(true), self.axis_measured(false)],
        );
        self.offset = self.clamped_offset(proposed);
        let result = ScrollDelta {
            consumed: self.offset - before,
            overscroll,
        };
        // Wheel/pointerScroll overscroll is stored for the sync pass's
        // Overscroll notification (WP-6/F-05) instead of being dropped
        // by the `scroll_by` wrapper; a wheel step is a fresh user
        // activity, so any settle suppression ends. A consumed delta
        // also records the user direction this frame (Flutter's
        // `pointerScroll` calls `updateUserScrollDirection` before
        // forcing pixels, `scroll_position_with_single_context.dart:210-231`;
        // WP-7/SCROLL-13) — a fully clamped step records nothing, like
        // Flutter's `targetPixels == pixels` branch.
        self.accumulate_pending_overscroll(result.overscroll, Vec2::ZERO);
        let direction = ScrollDirection::from_offset_delta(result.consumed, self.axis);
        if direction != ScrollDirection::Idle {
            self.pending_user_direction = direction;
        }
        self.suppress_settle = false;
        result
    }

    /// Applies a selection-edge drag offset (Flutter's selection auto
    /// scroller path gated by `ScrollPhysics.allowSelectionEdgeScrolling`,
    /// `widgets/scrollable.dart:1309-1318`; SCROLL-04).
    ///
    /// Returns [`ScrollDelta::ZERO`] (and does not start an activity,
    /// mutate the offset, or cancel a running animation) when
    /// [`Self::allow_selection_edge_scrolling`] is false. Otherwise
    /// behaves like [`Self::apply_user_offset`], so paged/disabled
    /// selection edge scroll surfaces (`PageView` sets
    /// `allowSelectionEdgeScrolling = false`) refuse the edge update
    /// while normal views scroll.
    #[must_use]
    pub fn apply_selection_edge_scroll(&mut self, delta: Vec2) -> ScrollDelta {
        if !self.allow_selection_edge_scrolling {
            return ScrollDelta::ZERO;
        }
        self.apply_user_offset(delta)
    }

    /// Applies a user drag offset delta (Flutter `ScrollPosition.applyUserOffset`).
    ///
    /// `delta` is the sought *offset* change in logical pixels (positive
    /// scrolls towards the end of the content), already axis-masked by the
    /// caller convention of [`ScrollViewState::scroll_by`]: a pointer moving
    /// up by `10 px` passes `+10` here, mirroring Flutter negating the drag
    /// delta before `applyUserOffset`
    /// (`widgets/scroll_position_with_single_context.dart:129-132`).
    ///
    /// Per axis, the delta first goes through
    /// [`ScrollPhysics::apply_physics_to_user_offset`]: inside the range it
    /// passes unchanged, past an edge under [`ScrollPhysics::Bouncing`] it is
    /// rubber-banded (a `50 px` drag at `50 px` of overscroll in a `400 px`
    /// viewport moves `≈19.9 px`).
    ///
    /// The result is then positioned with `setPixels` semantics.
    /// [`ScrollPhysics::Clamping`] clamps into `min_extent..=max_offset`
    /// (WP-9; reporting the rejected excess as overscroll), while
    /// [`ScrollPhysics::Bouncing`] permits the out-of-range position so its
    /// spring can return it on release. Unlike [`Self::scroll_by`] (the wheel
    /// path, which always clamps like `pointerScroll`), this is the *drag*
    /// path.
    ///
    /// A view that rejects user offsets (`NeverScrollable`, or nothing to
    /// scroll) consumes nothing. Any running animation or ballistic coast is
    /// replaced, matching Flutter's activity replacement on drag start.
    #[must_use]
    pub fn apply_user_offset(&mut self, delta: Vec2) -> ScrollDelta {
        self.animation = None;
        self.anchor_pending = false;
        self.reset_rubber_band_decision();
        self.stop_momentum();
        if !delta.is_finite() || !self.should_accept_user_offset() {
            return ScrollDelta::ZERO;
        }

        let bouncing = self.physics == ScrollPhysics::Bouncing;
        // A bouncing view may legitimately sit out of range while
        // rubber-banded; clamping it here would erase the overscroll the
        // friction curve is computed from. Other policies clamp first.
        if bouncing {
            self.offset = Vec2::new(
                sanitize_offset_component(self.offset.x),
                sanitize_offset_component(self.offset.y),
            );
        } else {
            self.clamp_offset();
        }
        let before = self.offset;
        let min_offset = self.finite_min_offset();
        let max_offset = self.finite_max_offset();

        let resolve = |state: &Self,
                       axis_value: f32,
                       min_extent: f32,
                       extent: f32,
                       viewport: f32,
                       want: f32|
         -> f32 {
            if want == 0.0 {
                return axis_value;
            }
            let applied = state.physics.apply_physics_to_user_offset(
                axis_value,
                min_extent,
                extent,
                viewport,
                want,
                state.deceleration_rate,
            );
            if applied.is_finite() {
                axis_value + applied
            } else {
                axis_value
            }
        };

        let masked = self.axis.mask(delta);
        // Unclamped proposals feed `applyBoundaryConditions` (Flutter's
        // `setPixels` overscroll report); clamping policies then clamp the
        // stored position, bouncing keeps the proposal.
        let proposed = Vec2::new(
            resolve(
                self,
                self.offset.x,
                min_offset.x,
                max_offset.x,
                self.viewport_extent.x,
                masked.x,
            ),
            resolve(
                self,
                self.offset.y,
                min_offset.y,
                max_offset.y,
                self.viewport_extent.y,
                masked.y,
            ),
        );
        let next = if bouncing {
            proposed
        } else {
            proposed.clamp(min_offset, max_offset)
        };
        let overscroll = if bouncing {
            Vec2::ZERO
        } else {
            boundary_overscroll(
                self.physics,
                before,
                min_offset,
                max_offset,
                proposed,
                [self.axis_measured(true), self.axis_measured(false)],
            )
        };
        self.offset = next;
        let result = ScrollDelta {
            consumed: self.offset - before,
            overscroll,
        };
        // Store the rejected excess for the sync pass's Overscroll
        // notification (WP-6/F-05) and end any settle suppression: a
        // drag is a live user activity that settles normally on release.
        // The sought delta also records the user direction for this
        // frame (Flutter's `applyUserOffset` updates the direction
        // before positioning, even when the boundary rejects the whole
        // delta, `scroll_position_with_single_context.dart:124-132`;
        // WP-7/SCROLL-13, S-14), so a drag against the edge reports its
        // direction and overscroll without moving.
        self.accumulate_pending_overscroll(result.overscroll, Vec2::ZERO);
        let direction = ScrollDirection::from_offset_delta(masked, self.axis);
        if direction != ScrollDirection::Idle {
            self.pending_user_direction = direction;
        }
        self.suppress_settle = false;
        result
    }

    /// Jumps to `offset` (Flutter `ScrollController.jumpTo`).
    ///
    /// The target is set **unclamped** (`forcePixels`,
    /// `widgets/scroll_position_with_single_context.dart:197-207`,
    /// found-scroll-sliver WP-6/S-17): an out-of-range jump then settles
    /// through the existing ballistic/spring path in
    /// [`super::sync::sync_scroll_views_system`] (springs back under
    /// [`ScrollPhysics::Bouncing`], clamps to the edge under
    /// [`ScrollPhysics::Clamping`]) instead of being clamped up front.
    /// Non-finite components sanitize to `0` per axis. Returns the
    /// actually applied (unclamped) offset.
    ///
    /// This is a semantics break from the pre-WP-6 clamping `jump_to`:
    /// callers that relied on an out-of-range jump landing on the edge
    /// immediately now observe the settle animation (and a raw
    /// `jump_to` + direct `advance_momentum` behaves the same).
    #[must_use]
    pub fn jump_to(&mut self, offset: Vec2) -> Vec2 {
        self.offset = Vec2::new(
            sanitize_offset_component(offset.x),
            sanitize_offset_component(offset.y),
        );
        // Flutter's `jumpTo` replaces the running activity and ends with
        // `goBallistic(0)`, so a programmatic jump must also cancel an
        // in-flight ballistic coast or animation; the settle runs
        // through the out-of-range path (see above).
        self.stop_momentum();
        self.reset_rubber_band_decision();
        self.animation = None;
        self.anchor_pending = false;
        self.suppress_settle = false;
        self.offset
    }

    /// Jumps to `offset` without settling (Flutter
    /// `jumpToWithoutSettling`, F-16).
    ///
    /// Like [`Self::jump_to`] the offset is set raw and unclamped, but
    /// **no** settle/spring is triggered afterwards: the offset may sit
    /// out of range until the next user offset, jump, animation, or
    /// other activity clears the suppression. Flutter marks this API
    /// deprecated ("This will lead to bugs",
    /// `scroll_position_with_single_context.dart:239-241`); it exists
    /// for host recipes that position the view themselves (e.g. chat
    /// anchoring) and drive any settle by hand.
    #[must_use]
    pub fn jump_to_without_settling(&mut self, offset: Vec2) -> Vec2 {
        self.offset = Vec2::new(
            sanitize_offset_component(offset.x),
            sanitize_offset_component(offset.y),
        );
        self.stop_momentum();
        self.reset_rubber_band_decision();
        self.animation = None;
        self.anchor_pending = false;
        self.suppress_settle = true;
        self.offset
    }

    /// Drains the overscroll accumulated by [`Self::apply_user_offset`] /
    /// [`Self::scroll_by_with_overscroll`] since the last drain (the sync
    /// pass turns it into an
    /// [`super::notifications::ScrollNotification::Overscroll`]).
    pub(super) fn take_pending_overscroll(&mut self) -> Vec2 {
        std::mem::take(&mut self.pending_overscroll)
    }

    /// Drains the velocity [`Self::pending_overscroll_velocity`] recorded
    /// for the pending overscroll batch (see
    /// [`Self::accumulate_pending_overscroll`]).
    pub(super) fn take_pending_overscroll_velocity(&mut self) -> Vec2 {
        std::mem::take(&mut self.pending_overscroll_velocity)
    }

    /// Drains the user direction recorded by
    /// [`Self::apply_user_offset`] / [`Self::scroll_by_with_overscroll`]
    /// since the last drain (see [`Self::pending_user_direction`]).
    pub(super) const fn take_pending_user_direction(&mut self) -> ScrollDirection {
        std::mem::replace(&mut self.pending_user_direction, ScrollDirection::Idle)
    }

    /// Adds one rejected-overscroll batch (per component) with the
    /// velocity each component hit its edge at (WP-7/SCROLL-13, S-14):
    /// user paths pass [`Vec2::ZERO`] (Flutter touch overscroll carries
    /// velocity `0`, `widgets/scroll_notification.dart:226-237`), the
    /// ballistic/driven advances pass their edge-hit velocity. A zero
    /// component leaves that component's recorded velocity untouched.
    #[allow(
        clippy::float_cmp,
        reason = "zero amount is the no-overscroll sentinel for a component; the comparison only guards the velocity write"
    )]
    pub(super) fn accumulate_pending_overscroll(&mut self, amount: Vec2, velocity: Vec2) {
        if amount.x != 0.0 {
            self.pending_overscroll.x += amount.x;
            self.pending_overscroll_velocity.x = velocity.x;
        }
        if amount.y != 0.0 {
            self.pending_overscroll.y += amount.y;
            self.pending_overscroll_velocity.y = velocity.y;
        }
    }

    /// Returns the offset snapped to the nearest multiple of `interval_px`.
    ///
    /// This is the pure building block behind [`super::page_snap::PageSnap`] and Flutter's
    /// `PageScrollPhysics`: the result is clamped into the legal scroll range.
    /// Non-finite or non-positive intervals return the current offset.
    #[must_use]
    pub fn snapped_offset(&self, interval_px: f32) -> Vec2 {
        if !interval_px.is_finite() || interval_px <= 0.0 {
            return self.offset;
        }
        let mut snapped = self.offset;
        if self.axis.allows_horizontal() {
            snapped.x = (self.offset.x / interval_px).round() * interval_px;
        }
        if self.axis.allows_vertical() {
            snapped.y = (self.offset.y / interval_px).round() * interval_px;
        }
        self.clamped_offset(snapped)
    }

    /// Snaps the current offset to the nearest multiple of `interval_px`.
    ///
    /// Returns the consumed delta, matching [`Self::scroll_by`].
    #[must_use]
    pub fn snap_to_interval(&mut self, interval_px: f32) -> Vec2 {
        let before = self.offset;
        self.offset = self.snapped_offset(interval_px);
        self.offset - before
    }

    /// Updates viewport and content extents, sanitizing values, recording
    /// which axes are now measured, and correcting the offset for the new
    /// dimensions (`Self::correct_for_new_dimensions`, applied per
    /// measured axis instead of a hard clamp).
    pub fn set_extents(&mut self, viewport: Vec2, content: Vec2) {
        let old_min = self.finite_min_offset();
        let old_max = self.finite_max_offset();
        let old_measured = [self.axis_measured(true), self.axis_measured(false)];
        self.viewport_extent = sanitize_extent(viewport);
        self.content_extent = sanitize_extent(content);
        // A positive (or infinite) component counts as measured on that
        // axis; a zero component leaves the axis unmeasured so an
        // initial offset on it survives (S-30).
        self.measured_extents = ScrollExtentsMeasured {
            viewport_x: self.viewport_extent.x > 0.0,
            viewport_y: self.viewport_extent.y > 0.0,
            content_x: self.content_extent.x > 0.0,
            content_y: self.content_extent.y > 0.0,
        };
        let new_min = self.finite_min_offset();
        let new_max = self.finite_max_offset();
        self.offset =
            self.correct_for_new_dimensions(old_min, old_max, new_min, new_max, old_measured);
        // WP-9: the first measurement arms the anchor placement
        // (hosts that drive extents by hand get the same one-shot
        // initial placement as auto-measured views).
        self.apply_anchor_if_pending();
    }

    /// Corrects [`Self::offset`] after an extents change, per axis
    /// (Flutter `RangeMaintainingScrollPhysics.adjustPositionForNewDimensions`,
    /// `widgets/scroll_physics.dart:647-720`; S-05):
    ///
    /// * an axis with a non-zero velocity keeps its offset untouched
    ///   (adjusting an animating position would teleport the view),
    /// * trailing overscroll keeps its distance past the edge when the
    ///   extents *shrink* (content removed under a rubber-band),
    /// * leading overscroll mirrors that at the minimum edge (WP-9:
    ///   the distance past the old minimum is preserved when the
    ///   minimum rises, and kept as-is otherwise — with the default
    ///   `0` minimum this is the historical keep-`offset < 0` rule),
    /// * otherwise the offset clamps into the new legal range.
    ///
    /// Unmeasured axes keep their sanitized offset, exactly like
    /// [`Self::clamped_offset`].
    pub(super) fn correct_for_new_dimensions(
        &self,
        old_min: Vec2,
        old_max: Vec2,
        new_min: Vec2,
        new_max: Vec2,
        old_measured: [bool; 2],
    ) -> Vec2 {
        let offset = Vec2::new(
            sanitize_offset_component(self.offset.x),
            sanitize_offset_component(self.offset.y),
        );
        Vec2::new(
            correct_axis_for_new_dimensions(
                offset.x,
                old_min.x,
                old_max.x,
                new_min.x,
                new_max.x,
                self.scroll_velocity.x,
                self.axis_measured(true),
                old_measured[0],
            ),
            correct_axis_for_new_dimensions(
                offset.y,
                old_min.y,
                old_max.y,
                new_min.y,
                new_max.y,
                self.scroll_velocity.y,
                self.axis_measured(false),
                old_measured[1],
            ),
        )
    }

    /// Refreshes [`Self::tolerance`] from a window scale factor
    /// (`Tolerance::for_scale_factor`, S-02): at DPR `2` simulations
    /// settle at `0.5 px` / `10 px/s` instead of the DPR-1 `1 px` /
    /// `20 px/s`. Non-finite or non-positive scales fall back to the
    /// DPR-1 tolerance. [`Self::measure_from_computed`] calls this from
    /// the node's `inverse_scale_factor` on every layout measurement.
    pub const fn update_tolerance_for_scale_factor(&mut self, scale_factor: f32) {
        self.tolerance = Tolerance::for_dpr(scale_factor);
    }

    /// Refreshes [`Self::viewport_extent`] and [`Self::content_extent`] from the
    /// node's measured [`ComputedNode`] extents.
    ///
    /// `ComputedNode` reports physical pixels; they are converted back to logical
    /// pixels through `inverse_scale_factor`. Measurement is skipped until the
    /// layout pass produced a viewport, so the first frame never collapses a view
    /// that already had explicit extents. Returns `true` when the extents changed.
    #[must_use]
    pub fn measure_from_computed(&mut self, computed: &ComputedNode) -> bool {
        let inverse_scale = computed.inverse_scale_factor;
        if !inverse_scale.is_finite() || inverse_scale <= 0.0 {
            return false;
        }
        // DPR tolerance follows the window scale (S-02), refreshed even
        // when the logical extents happen to be unchanged this pass.
        self.update_tolerance_for_scale_factor(1.0 / inverse_scale);

        let viewport = sanitize_extent(computed.size() * inverse_scale);
        if viewport.x <= 0.0 && viewport.y <= 0.0 {
            // Layout has not run yet: keep whatever extents the caller provided.
            return false;
        }
        let content = sanitize_extent(computed.content_size() * inverse_scale);

        if self.viewport_extent == viewport && self.content_extent == content {
            return false;
        }
        let old_min = self.finite_min_offset();
        let old_max = self.finite_max_offset();
        let old_measured = [self.axis_measured(true), self.axis_measured(false)];
        self.viewport_extent = viewport;
        self.content_extent = content;
        self.measured_extents.viewport_x |= viewport.x > 0.0;
        self.measured_extents.viewport_y |= viewport.y > 0.0;
        self.measured_extents.content_x |= content.x > 0.0;
        self.measured_extents.content_y |= content.y > 0.0;
        let new_min = self.finite_min_offset();
        let new_max = self.finite_max_offset();
        self.offset =
            self.correct_for_new_dimensions(old_min, old_max, new_min, new_max, old_measured);
        // WP-9: first measurement places the anchor offset.
        self.apply_anchor_if_pending();
        true
    }

    /// Seeds [`Self::scroll_velocity`] from a consumed delta of `consumed`.
    ///
    /// Kept for hosts that translate their own input (e.g. a drag fling) into
    /// a velocity by hand; the built-in mouse-wheel system no longer calls
    /// this, because Flutter applies wheel deltas directly (`pointerScroll`)
    /// without seeding a coast. The velocity is additive so several steps in
    /// quick succession build up speed, but it is clamped to the physics'
    /// `maxFlingVelocity` (`8000 px/s`, or `64000 px/s` for bouncing-fast).
    /// A resulting velocity below the physics' `minFlingVelocity`
    /// (`50 px/s`, or `100 px/s` bouncing) does not start a coast, and a zero
    /// or non-finite delta leaves the current velocity untouched.
    pub fn add_wheel_impulse(&mut self, consumed: Vec2) {
        if !consumed.is_finite() || consumed == Vec2::ZERO {
            return;
        }
        let impulse = consumed / SCROLL_MOMENTUM_IMPULSE_SECS;
        let velocity = (self.scroll_velocity + impulse)
            .clamp_length_max(self.physics.max_fling_velocity(self.deceleration_rate));
        if !velocity.is_finite() {
            self.scroll_velocity = Vec2::ZERO;
            return;
        }
        if velocity.length() < self.physics.min_fling_velocity() {
            return;
        }
        self.scroll_velocity = velocity;
        // A fresh velocity seed starts a new ballistic activity: the
        // rubber-band decision is re-derived once from this velocity.
        self.reset_rubber_band_decision();
    }

    /// Immediately stops any ballistic scroll (Flutter `ScrollPosition.hold`).
    pub fn stop_momentum(&mut self) {
        if self.scroll_velocity != Vec2::ZERO {
            self.scroll_velocity = Vec2::ZERO;
        }
    }
}

/// Replaces non-finite or negative extents with zero, componentwise
/// (S-06): a `NaN`/`-∞`/negative component becomes `0`, a finite
/// component is clamped at zero, and `+∞` survives as a legal unbounded
/// extent — one bad axis never zeroes the other.
fn sanitize_extent(extent: Vec2) -> Vec2 {
    Vec2::new(
        sanitize_extent_component(extent.x),
        sanitize_extent_component(extent.y),
    )
}

/// One extent component: `NaN`, `-∞`, and negatives collapse to `0`;
/// `+∞` and finite non-negative values pass through.
fn sanitize_extent_component(value: f32) -> f32 {
    if value.is_nan() || value == f32::NEG_INFINITY || value < 0.0 {
        0.0
    } else {
        value
    }
}

/// One offset component for clamping: non-finite collapses to `0`
/// without touching the other axis.
pub(super) const fn sanitize_offset_component(value: f32) -> f32 {
    finite_or(value, 0.0)
}

/// Per-axis [`ScrollPhysics::apply_boundary_conditions`] excess of
/// `proposed` over the legal `min_offset..=max_offset` range
/// (WP-9): measured axes only — an unmeasured axis reports zero
/// excess (S-30), exactly like the clamps.
const fn boundary_overscroll(
    physics: ScrollPhysics,
    before: Vec2,
    min_offset: Vec2,
    max_offset: Vec2,
    proposed: Vec2,
    measured: [bool; 2],
) -> Vec2 {
    Vec2::new(
        if measured[0] {
            physics.apply_boundary_conditions(before.x, min_offset.x, max_offset.x, proposed.x)
        } else {
            0.0
        },
        if measured[1] {
            physics.apply_boundary_conditions(before.y, min_offset.y, max_offset.y, proposed.y)
        } else {
            0.0
        },
    )
}

/// Clamps one sanitized offset component into `min..=max` when its
/// axis is measured; unmeasured axes keep the sanitized value
/// (S-30). An infinite max leaves the component's upper side
/// untouched (`f32::clamp` with an infinite bound is the identity
/// there); `min <= max` is the caller's invariant
/// ([`ScrollViewState::finite_min_offset`]).
const fn clamp_axis_offset(value: f32, measured: bool, min: f32, max: f32) -> f32 {
    if measured {
        value.clamp(min, max)
    } else {
        value
    }
}

/// One axis of [`ScrollViewState::correct_for_new_dimensions`]
/// (`RangeMaintaining`, S-05): velocity keeps the offset, shrinking
/// extents preserve the trailing overscroll distance, leading
/// overscroll mirrors it at the minimum edge, everything else
/// clamps into the new range (`new_min..=new_max`; with the default
/// `0` minimum this is exactly the pre-WP-9 behaviour).
fn correct_axis_for_new_dimensions(
    offset: f32,
    old_min: f32,
    old_max: f32,
    new_min: f32,
    new_max: f32,
    velocity: f32,
    measured: bool,
    old_measured: bool,
) -> f32 {
    if !measured {
        return offset;
    }
    if velocity != 0.0 {
        return offset;
    }
    if offset < new_min {
        if offset < old_min {
            // Was leading-overscrolled against the old range: when
            // the minimum rose against a previously measured range
            // (Flutter's `minScrollExtent` gate,
            // `widgets/scroll_physics.dart:700-705`) keep the same
            // distance past the new minimum; otherwise keep the
            // overscroll untouched (RangeMaintaining does not
            // enforce the boundary for an out-of-range old
            // position — the historical keep-`offset < 0` rule at
            // the default minimum).
            if old_measured && new_min > old_min {
                return new_min - (old_min - offset);
            }
            return offset;
        }
        // Was inside the old range but the new minimum rose past
        // it: enforce the new boundary below.
    } else {
        // Overscroll preservation only applies against a previously
        // *measured* range: a placeholder max from unmeasured
        // extents (content 0) must not read as overscroll — the
        // offset simply clamps into the newly measured range below.
        if offset > old_max && old_measured && new_max < old_max {
            return new_max + (offset - old_max);
        }
        if offset > old_max && old_measured {
            // Was already overscrolled: RangeMaintaining does not
            // enforce the new boundary (`enforceBoundary = false`
            // for an out-of-range old position), so the overscroll
            // survives a growing extents change untouched.
            return offset;
        }
    }
    offset.clamp(new_min, new_max)
}

#[cfg(test)]
mod tests {
    use super::{AxisDirection, FlexDirection, ScrollAxis, ScrollViewState};

    #[test]
    fn set_flex_content_enables_paint_mirroring_only_when_reversed() {
        // Hand-built flex content (the `ScrollView` builder's spawn
        // treatment, SCROLL-04/WP-3): a reversed horizontal axis
        // mirrors the painted position; a normal direction does not,
        // and the base flex round-trips for the wrapper fix.
        let mut state = ScrollViewState {
            axis: ScrollAxis::Horizontal,
            axis_direction: AxisDirection::Left,
            ..ScrollViewState::default()
        };
        assert!(!state.paint_mirrored(), "unmarked roots never mirror");
        state.set_flex_content(FlexDirection::Row);
        assert!(state.paint_mirrored());
        assert_eq!(state.desired_wrapper_flex(), FlexDirection::RowReverse);
        state.axis_direction = AxisDirection::Right;
        assert!(!state.paint_mirrored());
        assert_eq!(state.desired_wrapper_flex(), FlexDirection::Row);
    }
}
