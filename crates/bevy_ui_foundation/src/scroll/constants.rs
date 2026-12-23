//! Shared constants for scrolling, scrollbars, and virtualization.

use bevy::color::Color;

use crate::core::MAX_ANCESTOR_WALK;

/// Default height in logical pixels used by
/// [`super::virtual_list::VirtualListState::new`] for invalid item extents.
pub(super) const DEFAULT_VIRTUAL_ITEM_EXTENT_PX: f32 = 48.0;

/// Default number of items materialized beyond each viewport edge.
pub(super) const DEFAULT_VIRTUAL_OVERSCAN: usize = 3;

/// Fraction of the viewport main extent used as the default virtual
/// cache extent per side (Flutter's `ScrollCacheExtent.viewport(0.8)`
/// default, `rendering/viewport.dart:294-303,455-464`; WP-8/S-22).
pub(super) const CACHE_EXTENT_VIEWPORT_FRACTION: f32 = 0.8;

/// Cache extent fallback in logical pixels when the viewport extent
/// is `0` (Flutter's pixel-style `cacheExtent` default of `250 px`,
/// `rendering/viewport.dart:1818-1821`; WP-8/S-22).
pub(super) const CACHE_EXTENT_FALLBACK_PX: f32 = 250.0;

/// Settled band (logical pixels) for the virtual sync passes: an
/// offset/viewport delta at or below this does not re-reconcile the
/// materialized window.
pub(super) const VIRTUAL_EXTENT_CHANGE_EPSILON_PX: f32 = 1e-3;

/// Range epsilon (logical pixels) above which a scroll view counts
/// as scrollable for scrollbar painting.
pub(super) const SCROLLABLE_RANGE_EPSILON_PX: f32 = 0.5;

/// Movement epsilon (logical pixels) above which a painted bar
/// counts the view as having scrolled since the last frame.
pub(super) const SCROLL_ACTIVITY_EPSILON_PX: f32 = 0.05;

/// Scroll distance in logical pixels applied per
/// [`bevy::input::mouse::MouseScrollUnit::Line`] wheel step.
///
/// Flutter's Linux embedder converts every discrete wheel step by
/// `kScrollOffsetMultiplier = 53` physical pixels per click before the
/// framework ever sees it (`shell/platform/linux/fl_scrolling_manager.cc` in
/// the Flutter engine, taken from Chromium's `kWheelScrollAmount`); the
/// framework then applies that pixel delta 1:1 (`ScrollPosition.pointerScroll`,
/// `widgets/scroll_position_with_single_context.dart:210-231`).
///
/// Staged parity
/// captures on this stack measure the same `53 px` per notch on both backends
/// (`159 px` for three notches). The previous `90 px` over-scrolled every
/// line-reported notch by `90 / 53 ≈ 1.70x`.
pub(super) const WHEEL_LINE_HEIGHT_PX: f32 = 53.0;

/// Divisor Flutter's Linux GTK embedder applies to raw `wl_pointer.axis` values before
/// multiplying by [`WHEEL_LINE_HEIGHT_PX`]: `(wl / 10.0) * 53.0 * scale / dpr` logical
/// pixels (Chromium's smooth-scroll axis granularity).
///
/// Winit instead reports a Wayland axis value directly as a pixel delta of
/// `wl * scale_factor`, so converting winit's event back to Flutter's logical delta is
/// `raw * (53.0 / 10.0) / scale_factor`.
///
/// Skipping the `53.0 / 10.0` factor (the previous
/// plain `1.0` pixel handling) made every phased trackpad pan run `5.3x` slow at unit
/// scale: slow and medium swipes fell under the drag fling gates and stopped dead, and
/// even fast swipes barely coasted.
pub(super) const WAYLAND_AXIS_DIVISOR: f32 = 10.0;

/// Touch drag slop in logical pixels: a touch pointer drag must travel
/// further than this along its axis before the scroll position starts
/// adopting it, and a release fling's velocity-window offset must exceed
/// it to count as a fling.
///
/// Flutter's `kTouchSlop` (`gestures/constants.dart`); it is also
/// `ScrollPhysics.minFlingDistance`'s default (`widgets/scroll_physics.dart:480`).
///
/// Mouse drags resolve against the 1 px precise slop instead — the drag
/// observers capture the resolved kind-aware value (via
/// [`crate::input::compute_slops`]) on the tracker at drag start and pass it
/// to the fling gate, so this constant remains the touch/trackpad default
/// and the fallback for hand-seeded trackers.
pub(super) const DRAG_SLOP_PX: f32 = 18.0;

/// Velocity-tracker horizon in seconds: samples older than this do not feed
/// the release-velocity estimate (`VelocityTracker._horizonMilliseconds`,
/// `gestures/velocity_tracker.dart`).
pub(super) const DRAG_VELOCITY_HORIZON_SECS: f32 = 0.100;

/// Gap in seconds after which the velocity tracker assumes the pointer
/// stopped (`VelocityTracker._assumePointerMoveStoppedMilliseconds`).
pub(super) const DRAG_VELOCITY_STOP_GAP_SECS: f32 = 0.040;

/// Maximum samples kept by the drag velocity tracker
/// (`VelocityTracker._historySize`).
pub(super) const DRAG_VELOCITY_HISTORY_SIZE: usize = 20;

/// Minimum samples for a velocity estimate (`VelocityTracker._minSampleSize`).
pub(super) const DRAG_VELOCITY_MIN_SAMPLES: usize = 3;

/// Stationary window for bouncing carried momentum, in seconds
/// (`ScrollDragController.momentumRetainStationaryDurationThreshold`,
/// `widgets/scroll_activity.dart:301`).
pub(super) const MOMENTUM_RETAIN_STATIONARY_SECS: f32 = 0.020;

/// Fraction of the carried velocity the release velocity must exceed for
/// bouncing carried momentum to apply
/// (`ScrollDragController.momentumRetainVelocityThresholdFactor`,
/// `widgets/scroll_activity.dart:309`).
pub(super) const MOMENTUM_RETAIN_VELOCITY_FACTOR: f32 = 0.5;

/// Bouncing drag-start distance-motion threshold in logical pixels
/// (`BouncingScrollPhysics.dragStartDistanceMotionThreshold`,
/// `widgets/scroll_physics.dart:929`).
///
/// After a stillness of more than
/// [`DRAG_MOTION_STOPPED_SECS`] the pointer must travel past this
/// distance before motion restarts, and the breaking delta eases in at
/// `threshold / 3` (see `ScrollDragController._adjustForScrollStartThreshold`,
/// `widgets/scroll_activity.dart:343-391`).
pub(super) const BOUNCING_DRAG_START_THRESHOLD_PX: f32 = 3.5;

/// Stillness after which a new drag-start threshold is enforced, in
/// seconds (`ScrollDragController.motionStoppedDurationThreshold`,
/// `widgets/scroll_activity.dart:314`).
pub(super) const DRAG_MOTION_STOPPED_SECS: f32 = 0.050;

/// Drag distance past which a threshold-breaking drag counts as a
/// deliberate fling (no easing), in logical pixels
/// (`ScrollDragController._bigThresholdBreakDistance`,
/// `widgets/scroll_activity.dart:318`).
pub(super) const DRAG_START_BIG_BREAK_PX: f32 = 24.0;

/// Time constant that turns a consumed delta into an initial scroll velocity
/// for hosts that seed a drag fling by hand via
/// [`super::state::ScrollViewState::add_wheel_impulse`].
///
/// A `53 px` delta becomes `53 / 0.08 = 662.5 px/s`. The mouse-wheel system
/// itself no longer calls this: Flutter-desktop wheel input is applied
/// directly (`pointerScroll`) without seeding a ballistic coast.
pub(super) const SCROLL_MOMENTUM_IMPULSE_SECS: f32 = 0.08;

/// Velocity magnitude below which momentum is considered settled, in `px/s`.
///
/// `12 px/s` is below one fifth of a pixel per 60 Hz frame, so the remaining
/// travel is invisible and the view stops cleanly instead of emitting
/// sub-pixel scroll updates that would keep the scrollbar awake.
pub(super) const SCROLL_MOMENTUM_STOP_PX_PER_SEC: f32 = 12.0;

/// Upper bound for wheel-driven momentum, in `px/s`.
///
/// Matches Flutter's `kMaxFlingVelocity = 8000.0`
/// (`gestures/constants.dart`): velocities above the cap are clamped before
/// the ballistic continuation starts.
pub(super) const SCROLL_MAX_VELOCITY_PX_PER_SEC: f32 = 8_000.0;

/// Flutter's base minimum fling velocity (`kMinFlingVelocity = 50.0`,
/// `gestures/constants.dart:90`).
///
/// This is the *drag-recognizer* gate (`VerticalDragGestureRecognizer
/// .isFlingGesture`, `gestures/monodrag.dart:943-947`): a drag release slower
/// than the physics' minimum fling velocity (50 px/s clamped, 100 px/s
/// bouncing) ends with zero velocity instead of a coast.
///
/// It is *not* the
/// ballistic-simulation gate — once a velocity exists (programmatic seeds,
/// `goBallistic`), Flutter's simulations run down to their tolerance
/// velocity of `20 px/s` at DPR 1.0 (`Tolerance::for_dpr(1.0).velocity`,
/// threaded through the view's live tolerance since found-scroll-sliver
/// WP-2), which is what [`super::state::ScrollViewState::advance_momentum`] gates on.
pub(super) const SCROLL_MIN_FLING_VELOCITY_PX_PER_SEC: f32 = 50.0;

/// Default multiple applied to overscroll for the normal deceleration rate.
///
/// `BouncingScrollPhysics.frictionFactor` starts at `0.52`
/// (`widgets/scroll_physics.dart`).
pub(super) const BOUNCING_FRICTION_NORMAL: f32 = 0.52;

/// Default multiple applied to overscroll for the fast deceleration rate.
///
/// `BouncingScrollPhysics.frictionFactor` uses `0.26` for
/// `ScrollDecelerationRate.fast` (`widgets/scroll_physics.dart`).
pub(super) const BOUNCING_FRICTION_FAST: f32 = 0.26;

/// Largest timestep integrated by [`super::state::ScrollViewState::advance_momentum`], in seconds.
///
/// Long frames (debugger pauses, window drags) must not teleport the view.
pub(super) const SCROLL_MOMENTUM_MAX_DT_SECS: f32 = 0.1;

/// Total timestep cap integrated per `advance_*` call by substepping, in
/// seconds (S-26).
///
/// A frame longer than [`SCROLL_MOMENTUM_MAX_DT_SECS`] used to discard the
/// excess time outright, so the position fell behind the wall clock on
/// slow frames.
///
/// The advance loops now substep in
/// `<= SCROLL_MOMENTUM_MAX_DT_SECS` increments up to this total cap
/// (`0.5 s`): a debugger pause still cannot teleport the view, but a
/// `0.35 s` frame integrates almost all of its time (four substeps)
/// instead of only the first `0.1 s`.
pub(super) const SCROLL_MOMENTUM_TOTAL_DT_CAP_SECS: f32 = 0.5;

/// Thickness of the built-in scrollbar overlay in logical pixels.
///
/// Matches Flutter's Material [`bevy::ui_widgets::Scrollbar`] default of `8.0` dp
/// (`material/scrollbar.dart:12`).
pub(super) const SCROLLBAR_THICKNESS_PX: f32 = 8.0;

/// Thickness the thumb grows to while hovered *with a visible track*, in
/// logical pixels.
///
/// Matches `_kScrollbarThicknessWithTrack` (`material/scrollbar.dart:13`).
/// Flutter's Material `_thickness` resolver only picks this value when the
/// scrollbar is hovered **and** the track is visible
/// (`material_ui/scrollbar.dart:326-332`); hover alone keeps the resting
/// thickness.
pub(super) const SCROLLBAR_HOVER_THICKNESS_PX: f32 = 12.0;

/// Minimum interactive size for scrollbar hit testing, in logical pixels.
///
/// `_kMinInteractiveSize = 48.0` (`widgets/scrollbar.dart:42`): while the
/// scrollbar is fully transparent, a mouse hover within half of this size
/// (`24 px`) of the thumb centre already reveals it
/// (`ScrollbarPainter.hitTestInteractive`, `widgets/scrollbar.dart:753-765`).
pub(super) const SCROLLBAR_MIN_INTERACTIVE_SIZE_PX: f32 = 48.0;

/// Duration of the thumb's hover color transition in seconds.
///
/// Flutter's Material scrollbar animates the thumb *color* over `200 ms`
/// (`material/scrollbar.dart:317-320`, `_hoverAnimationController`); the
/// thickness itself resolves instantly from the widget state
/// (`_thickness.resolve(_states)`, `material/scrollbar.dart:300-312,351`).
pub(super) const SCROLLBAR_HOVER_DURATION_SECS: f32 = 0.200;

/// Duration of the fade-in/fade-out transition in seconds.
///
/// `_kScrollbarFadeDuration` (`widgets/scrollbar.dart:44`).
pub(super) const SCROLLBAR_FADE_DURATION_SECS: f32 = 0.300;

/// Idle time before the thumb starts fading out, in seconds.
///
/// `_kScrollbarTimeToFade` (`widgets/scrollbar.dart:45`).
pub(super) const SCROLLBAR_TIME_TO_FADE_SECS: f32 = 0.600;

/// Track color of the built-in scrollbar overlay: fully transparent, the
/// `ScrollbarPainter` default (`widgets/scrollbar.dart:98`), so a visible
/// track paints nothing until a theme configures a real track color.
///
/// (The `RawScrollbar` widget resolves a null track color to `0x08000000` only
/// while the track is shown, `widgets/scrollbar.dart:1641-1643`; Bevy's
/// painting already gates the track alpha on `trackVisibility`, and the
/// Material layer passes its scheme track color explicitly.)
pub(super) const SCROLLBAR_TRACK_COLOR: Color = Color::srgba(0.0, 0.0, 0.0, 0.0);

/// Thumb color of the built-in scrollbar overlay: Flutter's design-agnostic
/// `RawScrollbar` default `Color(0x66BCBCBC)` — grey `188` at alpha `0.4`
/// (`widgets/scrollbar.dart:1232,1488,1639`). Material colors are *not* the
/// primitive default; the Material layer passes scheme colors explicitly.
pub(super) const SCROLLBAR_THUMB_COLOR: Color =
    Color::srgba(188.0 / 255.0, 188.0 / 255.0, 188.0 / 255.0, 102.0 / 255.0);

/// Thickness of Flutter's `RawScrollbar`, in logical pixels.
///
/// `_kScrollbarThickness = 6.0` (`widgets/scrollbar.dart:43`): the
/// design-system-agnostic primitive default. Material's `8 dp` lives in
/// the Material layer (`ScrollbarVisibility::new` keeps it for
/// compatibility; found-scroll-sliver WP-9/S-19).
pub const RAW_SCROLLBAR_THICKNESS_DP: f32 = 6.0;

/// Minimum thumb length of Flutter's `RawScrollbar`, in logical pixels.
///
/// `_kMinThumbExtent = 18.0` (`widgets/scrollbar.dart:41`, the
/// `RawScrollbar.minThumbLength` / `ScrollbarPainter.minLength` default).
///
/// Since found-scroll-sliver WP-9/S-19 this is the built-in overlay's
/// default (`ScrollbarSpec::new` / `ScrollbarVisibility::new_raw`); the
/// Material `48 dp` is opt-in via
/// [`super::scrollbar::ScrollbarVisibility::with_min_thumb_length`] (or
/// `ScrollView::scrollbar_min_thumb_length`).
pub const RAW_SCROLLBAR_MIN_THUMB_DP: f32 = 18.0;

/// Minimum thumb length of Flutter's Material `Scrollbar`, in logical pixels.
///
/// `_kScrollbarMinLength = 48.0` (`material/scrollbar.dart:15`). This is the
/// default handed to the native [`bevy::ui_widgets::Scrollbar`] widget by
/// [`super::scrollbar::ScrollbarVisibility::new`].
pub const MATERIAL_SCROLLBAR_MIN_THUMB_DP: f32 = 48.0;

/// Minimum thumb length in logical pixels handed to the native
/// [`bevy::ui_widgets::Scrollbar`] widget.
///
/// Material [`bevy::ui_widgets::Scrollbar`] uses `_kScrollbarMinLength = 48.0`
/// (`material/scrollbar.dart:15`).
pub(super) const SCROLLBAR_MIN_THUMB_LENGTH_PX: f32 = MATERIAL_SCROLLBAR_MIN_THUMB_DP;

/// Local [`bevy::ui::ZIndex`] that keeps the track above the scroll content.
///
/// Bevy's `ui_stack_system` walks each UI tree pre-order, sorting every
/// level's children by their local `ZIndex` (stable for ties), so each
/// subtree occupies one contiguous range of the resulting
/// `ComputedStackIndex` values.
///
/// This value therefore only reorders the
/// track among the scroll view's own children: the track (and its thumb)
/// paints after *all* of this view's content, regardless of descendants'
/// local indices, while the scroll view subtree's position among its own
/// siblings is untouched.
///
/// Unlike [`GlobalZIndex`](bevy::ui::GlobalZIndex)
/// it cannot lift the bar above unrelated app bars, headers, or dialogs,
/// and it cannot escape an ancestor scroll view's clipping rect.
///
/// Hosts that need sticky chrome above a scroll view give that chrome a higher
/// local `ZIndex` than the scroll view root at their common ancestor.
pub(super) const SCROLLBAR_TRACK_Z_INDEX: i32 = 1_000;

/// Overscroll fraction at which a shrinking thumb reaches its
/// smallest length (`widgets/scrollbar.dart:438-459`: the minimum
/// length interpolates down over the first `20 %` of viewport
/// overscroll; found-scroll-sliver WP-8/SCROLL-15).
pub(super) const SCROLLBAR_OVERSCROLL_SHRINK_FRACTION: f32 = 0.2;

/// Keyboard scroll line step in logical pixels (Flutter's
/// `ScrollAction` line increment, `widgets/scrollable_helpers.dart:444-447`;
/// WP-7/F-07).
pub(super) const KEYBOARD_SCROLL_LINE_PX: f32 = 50.0;

/// Keyboard/tap page fraction of the viewport main extent (Flutter's
/// `ScrollAction` page increment and scrollbar track-tap increment,
/// `80 %` of the viewport, `widgets/scrollable_helpers.dart:512-516`,
/// `widgets/scrollbar.dart:1922-1959`; WP-7/F-07, WP-9/S-21).
pub(super) const SCROLL_PAGE_FRACTION: f32 = 0.8;

/// Duration of keyboard scrolls, track-tap pages, and ensure-visible
/// moves in seconds (Flutter's `100 ms` `easeInOut` scroll action,
/// `widgets/scrollable_helpers.dart:444-447`; WP-7/F-06/F-07).
pub(super) const SCROLL_PROGRAMMATIC_PAGE_DURATION_SECS: f32 = 0.1;

/// Offset tolerance below which two scroll offsets are considered equal.
pub(super) const SCROLL_OFFSET_EPSILON: f32 = 0.5;

/// Upper bound when walking the UI hierarchy (guards against malformed
/// parent cycles); the shared [`MAX_ANCESTOR_WALK`] budget.
pub(super) const MAX_HIERARCHY_DEPTH: usize = MAX_ANCESTOR_WALK;
