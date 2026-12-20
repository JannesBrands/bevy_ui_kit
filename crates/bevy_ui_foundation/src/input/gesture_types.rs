//! Gesture constants, events, and shared surface types (hit-test behavior, mouse cursor, timing config).
//!
//! Split out of `gesture_core` so the observer state machine stays within
//! the per-file size limit; `gesture_core` re-exports these items.

use crate::core::UiStyle;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::resource::Resource;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::pointer::PointerId;
use bevy::time::Time;
use bevy::ui::UiGlobalTransform;
use bevy::window::SystemCursorIcon;
use std::fmt;
use std::sync::Arc;

/// Smallest interactive extent recommended for pointer and touch input, in
/// logical pixels.
pub const MIN_TOUCH_TARGET_DP: f32 = 48.0;

/// Flutter's `kLongPressTimeout`: delay before a stationary press becomes a
/// long press, in milliseconds.
pub const K_LONG_PRESS_TIMEOUT_MS: f64 = 500.0;

/// Flutter's `kDoubleTapTimeout`: maximum delay between two taps for them to
/// count as a double tap, in milliseconds.
///
/// Bevy's pointer backend performs this classification itself; configure it via
/// `bevy_picking::PickingSettings::multi_click_interval` and use
/// [`GestureConfig::multi_click_interval`] to mirror Flutter's 300 ms.
pub const K_DOUBLE_TAP_TIMEOUT_MS: f64 = 300.0;

/// Flutter's `kTouchSlop`: movement in logical pixels after which a press is no
/// longer treated as a stationary long press.
pub const K_TOUCH_SLOP: f32 = 18.0;

/// Flutter's `kPanSlop` (twice [`K_TOUCH_SLOP`]), in logical pixels
/// (`gestures/constants.dart:76`).
pub const K_PAN_SLOP: f32 = 36.0;

/// Flutter's `kScaleSlop` (equal to [`K_TOUCH_SLOP`]), in logical pixels
/// (`gestures/constants.dart:79`).
pub const K_SCALE_SLOP: f32 = 18.0;

/// Flutter's `kPrecisePointerHitSlop` for mice/trackpads, in logical pixels
/// (`gestures/constants.dart:103`).
pub const K_PRECISE_POINTER_HIT_SLOP: f32 = 1.0;

/// Flutter's `kPrecisePointerPanSlop`: twice the precise hit slop, in logical
/// pixels (`gestures/constants.dart:106`).
pub const K_PRECISE_POINTER_PAN_SLOP: f32 = K_PRECISE_POINTER_HIT_SLOP * 2.0;

/// Flutter's `kPrecisePointerScaleSlop`: the precise hit slop, in logical
/// pixels (`gestures/constants.dart:109`).
pub const K_PRECISE_POINTER_SCALE_SLOP: f32 = K_PRECISE_POINTER_HIT_SLOP;

/// Device family of a pointer for slop resolution, mirroring the subset of
/// Flutter's `PointerDeviceKind` that Bevy's [`PointerId`] can express.
///
/// Flutter resolves recognizer slops per device kind
/// (`gestures/events.dart:2550-2589`, `computeHitSlop`/`computePanSlop`/
/// `computeScaleSlop`): mice are *precise* pointers with 1 px hit / 2 px pan /
/// 1 px scale slops, while touch, stylus, trackpad and unknown kinds share
/// the touch-slop family. Bevy only distinguishes the mouse (`Mouse`), touch
/// (`Touch`) and custom pointers, so [`PointerId::Custom`] maps to
/// [`Self::Unknown`], which resolves like touch — exactly Flutter's treatment
/// of its own `unknown` kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum GesturePointerKind {
    /// The mouse pointer (Flutter's precise `mouse` kind).
    Mouse,
    /// A touch pointer (Flutter's `touch` kind).
    Touch,
    /// Any other pointer Bevy cannot classify (custom/mock pointers); slops
    /// resolve like touch, as Flutter's `unknown` kind does.
    #[default]
    Unknown,
}

impl GesturePointerKind {
    /// Classifies a Bevy [`PointerId`] for slop resolution.
    #[must_use]
    pub const fn from_pointer_id(id: PointerId) -> Self {
        match id {
            PointerId::Mouse => Self::Mouse,
            PointerId::Touch(_) => Self::Touch,
            PointerId::Custom(_) => Self::Unknown,
        }
    }

    /// Whether this is Flutter's precise-pointer family (mouse).
    #[must_use]
    pub const fn is_precise(self) -> bool {
        matches!(self, Self::Mouse)
    }
}

/// Resolved hit/pan/scale slops for one pointer kind, in logical pixels.
///
/// Produced by [`compute_slops`]; see [`GesturePointerKind`] for the Flutter
/// rules behind the values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GestureSlops {
    /// Drag acceptance distance ([`K_TOUCH_SLOP`] family for touch).
    pub hit: f32,
    /// Pan acceptance distance (twice the hit slop for touch).
    pub pan: f32,
    /// Scale (pinch) acceptance span delta.
    pub scale: f32,
}

/// Resolves the hit/pan/scale slops for `kind` under `config`, mirroring
/// Flutter's `computeHitSlop`/`computePanSlop`/`computeScaleSlop`
/// (`gestures/events.dart:2550-2589`).
///
/// Mouse pointers always resolve to the precise constants
/// ([`K_PRECISE_POINTER_HIT_SLOP`], [`K_PRECISE_POINTER_PAN_SLOP`],
/// [`K_PRECISE_POINTER_SCALE_SLOP`]). Touch and unknown pointers resolve hit
/// from [`GestureConfig::touch_slop_dp`], pan from
/// [`GestureConfig::pan_slop_dp`] and scale from the touch slop (Flutter's
/// fixed [`K_SCALE_SLOP`] equals the default touch slop). Non-finite or
/// negative config values fall back to the Flutter defaults, so a hand-edited
/// [`GestureConfig`] can never wedge acceptance at `NaN`.
#[must_use]
pub fn compute_slops(kind: GesturePointerKind, config: &GestureConfig) -> GestureSlops {
    if kind.is_precise() {
        return GestureSlops {
            hit: K_PRECISE_POINTER_HIT_SLOP,
            pan: K_PRECISE_POINTER_PAN_SLOP,
            scale: K_PRECISE_POINTER_SCALE_SLOP,
        };
    }
    let sanitise = |value: f32, fallback: f32| {
        if value.is_finite() && value >= 0.0 {
            value
        } else {
            fallback
        }
    };
    let hit = sanitise(config.touch_slop_dp, K_TOUCH_SLOP);
    GestureSlops {
        hit,
        pan: sanitise(config.pan_slop_dp, K_PAN_SLOP),
        scale: hit,
    }
}

/// [`compute_slops`] with the shared `Option<&GestureConfig>` observer
/// resolution: absent config falls back to [`GestureConfig::default`]
/// (the same defaulting every gesture observer used inline).
#[must_use]
pub(super) fn slops_for(config: Option<&GestureConfig>, kind: GesturePointerKind) -> GestureSlops {
    let default_config = GestureConfig::default();
    compute_slops(kind, config.unwrap_or(&default_config))
}

/// Current surface-local clock readings (`f64` for event details,
/// `f32` for velocity samples); `(0.0, 0.0)` without a `Time`
/// resource — the readings every gesture observer shares.
#[must_use]
pub(super) fn gesture_clock(time: Option<&Time>) -> (f64, f32) {
    time.map_or((0.0, 0.0), |time| {
        (time.elapsed_secs_f64(), time.elapsed_secs())
    })
}

/// Which velocity-estimation strategy drag/fling release uses, mirroring
/// Flutter's `VelocityTracker` family (`gestures/velocity_tracker.dart`).
///
/// [`Self::LeastSquares`] is Flutter's default `VelocityTracker` (degree-2
/// least-squares fit over a 100 ms horizon). [`Self::IosScrollView`] and
/// [`Self::MacOsScrollView`] are the weighted-segment trackers Flutter uses
/// for scrollable flings on those platforms (`velocity_tracker.dart:295-475`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum VelocityTrackerKind {
    /// Flutter's default least-squares `VelocityTracker`.
    #[default]
    LeastSquares,
    /// `IOSScrollViewFlingVelocityTracker`: weights `0.6 / 0.35 / 0.05` over
    /// the three segment velocities ending at the newest sample, oldest of
    /// the three first (`velocity_tracker.dart:348-356`).
    IosScrollView,
    /// `MacOSScrollViewFlingVelocityTracker`: weights `0.15 / 0.65 / 0.2`
    /// over the same three segments (`velocity_tracker.dart:421-429`).
    MacOsScrollView,
}

impl VelocityTrackerKind {
    /// Segment weights for the weighted trackers, oldest segment first.
    ///
    /// These are the exact multipliers of Flutter's `_previousVelocityAt(-2)`,
    /// `_previousVelocityAt(-1)` and `_previousVelocityAt(0)` terms
    /// (`velocity_tracker.dart:353-355` iOS, `:465-467` macOS). The
    /// least-squares tracker does not use weights and returns zeroes.
    #[must_use]
    pub const fn segment_weights(self) -> [f32; 3] {
        match self {
            Self::LeastSquares => [0.0, 0.0, 0.0],
            Self::IosScrollView => [0.6, 0.35, 0.05],
            Self::MacOsScrollView => [0.15, 0.65, 0.2],
        }
    }
}

/// Converts a global (screen-space) pointer position into the local
/// coordinates of the surface at `entity`, using its
/// [`UiGlobalTransform`] when available.
///
/// Flutter distinguishes `globalPosition`/`localPosition` on every gesture
/// details object (`gestures/drag_details.dart`); Bevy picking only reports
/// screen positions, so without a laid-out transform (headless tests, the
/// first frame before layout) the local position falls back to the global
/// one rather than inventing an offset.
#[must_use]
pub(super) fn local_position(transform: Option<&UiGlobalTransform>, global: Vec2) -> Vec2 {
    transform
        .and_then(UiGlobalTransform::try_inverse)
        .map_or(global, |inverse| inverse.transform_point2(global))
}

/// Flutter's `kPressTimeout`: delay before a pending tap-down flushes without
/// an arena win, in milliseconds (`gestures/constants.dart:14`).
pub const K_PRESS_TIMEOUT_MS: f64 = 100.0;

/// Flutter's `kDoubleTapMinTime`: minimum delay between the first press and a
/// second press that can still count as a double tap, in milliseconds
/// (`gestures/constants.dart:39`).
pub const K_DOUBLE_TAP_MIN_TIME_MS: f64 = 40.0;

/// Flutter's `kDoubleTapSlop`: maximum distance between the first and second
/// press of a double tap, in logical pixels (`gestures/constants.dart:49`).
pub const K_DOUBLE_TAP_SLOP: f32 = 100.0;

/// Type-erased callback invoked when a gesture surface is activated.
///
/// The argument is the activated surface entity, so one closure can be shared
/// between multiple detectors when it looks the entity up in the ECS.
pub type TapHandler = dyn Fn(Entity) + Send + Sync;

/// Type-erased hover callback invoked with the entity and pointer position.
pub type HoverHandler = dyn Fn(Entity, Vec2) + Send + Sync;

/// Emitted on a [`crate::input::GestureDetector`] or [`crate::input::InkWell`] entity when it is activated
/// by a pointer click or by the Enter / Space keys.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureActivated {
    /// The interactive surface that was activated.
    pub entity: Entity,
}

/// Emitted on a gesture surface when a primary pointer button goes down.
///
/// The emission is deferred like Flutter's tap recognizer
/// (`gestures/tap.dart`, deadline `kPressTimeout` = 100 ms): it flushes when
/// the press wins the arena-lite (a click/activation/release within slop, or
/// the long-press start) or when [`K_PRESS_TIMEOUT_MS`] elapses in
/// [`crate::input::update_gesture_state_system`], whichever comes first. A press cancelled
/// before the flush never emits this event (and no tap-cancel follows it).
/// The `pressed` visuals in [`crate::input::GestureState`] / `InkWellInteraction` still
/// react immediately at press time.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureTapDown {
    /// The interactive surface that received the press.
    pub entity: Entity,
    /// Pointer position at press time, in screen pixels.
    pub position: Vec2,
}

/// Emitted on a gesture surface when a primary pointer button is released.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureTapUp {
    /// The interactive surface that received the release.
    pub entity: Entity,
    /// Pointer position at release time, in screen pixels.
    pub position: Vec2,
}

/// Emitted on a gesture surface when the pending tap is cancelled.
///
/// This fires when Bevy reports a [`bevy::picking::events::PointerCancel`], and when a held press
/// travels farther than the touch slop ([`GestureConfig::touch_slop_dp`],
/// Flutter's `kTouchSlop` = 18 dp, `gestures/constants.dart:65`): Flutter's
/// `PrimaryPointerGestureRecognizer` rejects the tap recognizer once the
/// contact drifts past `preAcceptSlopTolerance`
/// (`gestures/recognizer.dart:644-652,724-727`), which surfaces as
/// `GestureDetector.onTapCancel`. The same excess travel also rejects the
/// long-press recognizer, so a press that moves past the slop before the
/// long-press deadline emits this event (once per press) and never emits
/// [`GestureLongPressed`] for that press. Excess travel *after* a long
/// press fired still marks the press cancelled (suppressing tap-up and
/// activation on release) without emitting this event a second time.
///
/// Like Flutter's `handleTapCancel` (gated on a sent tap-down,
/// `gestures/tap.dart`), this event only fires when the deferred tap-down
/// was already flushed; cancelling a still-pending down is silent.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureTapCancelled {
    /// The interactive surface whose gesture was cancelled.
    pub entity: Entity,
}

/// Emitted on a gesture surface when a second consecutive primary click lands.
///
/// When an `on_double_tap` callback is registered, the first tap is held
/// pending ([`K_DOUBLE_TAP_TIMEOUT_MS`]) instead of activating: a qualifying
/// second tap (within [`K_DOUBLE_TAP_SLOP`] of the first press, at least
/// [`K_DOUBLE_TAP_MIN_TIME_MS`] after it, each press within the touch slop)
/// confirms the double tap and suppresses both single activations, while a
/// timeout — or a second press that does not qualify — flushes the first tap
/// as a single [`GestureActivated`]. Without a registered `on_double_tap`
/// callback taps activate immediately and Bevy's click counter
/// (`PointerClick::count`) alone drives this event.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureDoubleTapped {
    /// The interactive surface that was double tapped.
    pub entity: Entity,
}

/// Emitted on a gesture surface once a stationary press exceeds
/// [`GestureConfig::long_press_timeout_ms`].
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureLongPressed {
    /// The interactive surface that was long pressed.
    pub entity: Entity,
}

/// Emitted on a gesture surface when the secondary (right) mouse button clicks.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureSecondaryTapped {
    /// The interactive surface that was secondary tapped.
    pub entity: Entity,
}

/// Details for a long-press move update after the long press accepted.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LongPressMoveDetails {
    /// Current pointer position, in screen pixels.
    pub position: Vec2,
    /// Displacement since the previous pointer sample, in logical pixels.
    pub delta: Vec2,
    /// Least-squares velocity in logical pixels per second from
    /// Flutter's 20-sample `VelocityTracker`
    /// (`gestures/velocity_tracker.dart`; INT-02).
    pub velocity: Vec2,
}

/// Details for a long-press release.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LongPressUpDetails {
    /// Pointer position at release, in screen pixels.
    pub position: Vec2,
    /// Least-squares velocity in logical pixels per second from the
    /// 20-sample `VelocityTracker` history.
    pub velocity: Vec2,
}

/// Type-erased long-press move callback (`onLongPressMoveUpdate`).
pub type LongPressMoveHandler = dyn Fn(Entity, LongPressMoveDetails) + Send + Sync;

/// Type-erased long-press up callback (`onLongPressUp`).
pub type LongPressUpHandler = dyn Fn(Entity, LongPressUpDetails) + Send + Sync;

/// Emitted on a gesture surface while an accepted long press moves.
///
/// Flutter's long-press recognizer keeps reporting move updates without a
/// post-accept slop limit (`postAcceptSlopTolerance = null`,
/// `gestures/long_press.dart`), so this fires for travel past the touch slop
/// too — the tap recognizer is already rejected by then, but the long-press
/// state is tracked separately and continues until release/cancel.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureLongPressMove {
    /// The interactive surface whose long press moved.
    pub entity: Entity,
    /// Current pointer position, in screen pixels.
    pub position: Vec2,
    /// Displacement since the previous pointer sample, in logical pixels.
    pub delta: Vec2,
    /// Least-squares velocity in logical pixels per second from the
    /// 20-sample `VelocityTracker` history.
    pub velocity: Vec2,
}

/// Emitted on a gesture surface when an accepted long press is released.
///
/// Replaces the tap-up for that press: a release after a fired long press
/// (with a registered `on_long_press` callback) emits this instead of
/// [`GestureTapUp`], matching Flutter's arena rejection of the tap
/// (`gestures/long_press.dart:641-647`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureLongPressUp {
    /// The interactive surface whose long press ended.
    pub entity: Entity,
    /// Pointer position at release, in screen pixels.
    pub position: Vec2,
    /// Least-squares velocity in logical pixels per second from the
    /// 20-sample `VelocityTracker` history.
    pub velocity: Vec2,
}

/// Details reported when a drag-family recognizer sees the primary press,
/// mirroring Flutter's `DragDownDetails` (`gestures/drag_details.dart:25-44`).
///
/// Flutter fires `onDown` synchronously when the pointer is added to the
/// recognizer (`gestures/monodrag.dart`, `_addPointer`/`_checkDown`), not
/// deferred like the tap-down: a drag recognizer that later loses the arena
/// in its `possible` state answers with `onCancel`, pairing with this down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragDownDetails {
    /// Pointer position at press, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at press, surface-local pixels.
    pub local_position: Vec2,
}

/// Types of drag-down callbacks (`onDragDown` / `onPanDown` /
/// `onHorizontalDragDown` / `onVerticalDragDown`).
pub type DragDownHandler = dyn Fn(Entity, DragDownDetails) + Send + Sync;

/// Details reported when a drag/pan recognizer accepts, mirroring Flutter's
/// `DragStartDetails` (`gestures/drag_details.dart:62-85`).
///
/// Shared by the generic drag and pan recognizers exactly like Flutter,
/// whose pan recognizer reuses the drag details types
/// (`gestures/monodrag.dart`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragStartDetails {
    /// Pointer position at acceptance, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at acceptance, surface-local pixels (converted
    /// from the global position via the surface's global transform when
    /// available).
    pub local_position: Vec2,
    /// Device kind of the tracked pointer.
    pub kind: GesturePointerKind,
    /// Surface-local time (seconds) of the accepting pointer event.
    pub source_timestamp_secs: f64,
}

/// Details reported for each drag/pan move after acceptance, mirroring
/// Flutter's `DragUpdateDetails` (`gestures/drag_details.dart`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragUpdateDetails {
    /// Current pointer position, global/screen pixels.
    pub global_position: Vec2,
    /// Current pointer position, surface-local pixels.
    pub local_position: Vec2,
    /// Displacement since the previous pointer event, in logical pixels.
    pub delta: Vec2,
    /// Primary-axis displacement; `None` for the two-dimensional generic
    /// drag and pan recognizers (Flutter sets it only for axis-locked
    /// horizontal/vertical drags).
    pub primary_delta: Option<f32>,
    /// Surface-local time (seconds) of this pointer event.
    pub source_timestamp_secs: f64,
}

/// Details reported when a drag/pan recognizer ends, mirroring Flutter's
/// `DragEndDetails` (`gestures/drag_details.dart:203-245`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragEndDetails {
    /// Pointer position at release, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at release, surface-local pixels.
    pub local_position: Vec2,
    /// Release velocity in logical pixels per second, from the configured
    /// [`VelocityTrackerKind`] estimate.
    pub velocity: Vec2,
    /// Primary-axis velocity; `None` for two-dimensional recognizers.
    pub primary_velocity: Option<f32>,
}

/// Types of drag-start callbacks (`onDragStart` / `onPanStart`).
pub type DragStartHandler = dyn Fn(Entity, DragStartDetails) + Send + Sync;

/// Types of drag-update callbacks (`onDragUpdate` / `onPanUpdate`).
pub type DragUpdateHandler = dyn Fn(Entity, DragUpdateDetails) + Send + Sync;

/// Types of drag-end callbacks (`onDragEnd` / `onPanEnd`).
pub type DragEndHandler = dyn Fn(Entity, DragEndDetails) + Send + Sync;

/// Emitted when the generic drag recognizer sees the primary press.
///
/// Flutter's `onDown` fires synchronously at press (`_checkDown` in
/// `gestures/monodrag.dart`), not deferred like the tap-down.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureDragDown {
    /// The interactive surface whose drag recognizer saw the press.
    pub entity: Entity,
    /// Pointer position at press, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at press, surface-local pixels.
    pub local_position: Vec2,
}

/// Emitted on a gesture surface when its generic drag recognizer accepts
/// (travel past the kind-aware hit slop, Flutter's
/// `computeHitSlop`, `gestures/events.dart:2550-2562`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureDragStarted {
    /// The interactive surface whose drag started.
    pub entity: Entity,
    /// Pointer position at acceptance, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at acceptance, surface-local pixels.
    pub local_position: Vec2,
    /// Device kind of the tracked pointer.
    pub kind: GesturePointerKind,
    /// Surface-local time (seconds) of the accepting pointer event.
    pub source_timestamp_secs: f64,
}

/// Emitted on a gesture surface for each pointer move after its drag
/// recognizer accepted.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureDragUpdated {
    /// The interactive surface whose drag moved.
    pub entity: Entity,
    /// Current pointer position, global/screen pixels.
    pub global_position: Vec2,
    /// Current pointer position, surface-local pixels.
    pub local_position: Vec2,
    /// Displacement since the previous pointer event, in logical pixels.
    pub delta: Vec2,
    /// Surface-local time (seconds) of this pointer event.
    pub source_timestamp_secs: f64,
}

/// Emitted on a gesture surface when an accepted drag is released.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureDragEnded {
    /// The interactive surface whose drag ended.
    pub entity: Entity,
    /// Pointer position at release, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at release, surface-local pixels.
    pub local_position: Vec2,
    /// Release velocity in logical pixels per second.
    pub velocity: Vec2,
}

/// Emitted when a still-possible drag is cancelled.
///
/// Pointer cancel, release before the slop, or arena loss all cancel a
/// `possible` recognizer (`gestures/monodrag.dart:759-764`:
/// `didStopTrackingLastPointer` fires `_checkCancel`). An *accepted*
/// drag never emits this; its terminal event is [`GestureDragEnded`].
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureDragCancelled {
    /// The interactive surface whose drag was cancelled.
    pub entity: Entity,
}

/// Emitted on a gesture surface when its pan recognizer sees the primary
/// press (Flutter's `onPanDown`, fired synchronously at press).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GesturePanDown {
    /// The interactive surface whose pan recognizer saw the press.
    pub entity: Entity,
    /// Pointer position at press, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at press, surface-local pixels.
    pub local_position: Vec2,
}

/// Emitted on a gesture surface when its pan recognizer accepts (travel past
/// the kind-aware pan slop, Flutter's `computePanSlop`,
/// `gestures/events.dart:2564-2576`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GesturePanStarted {
    /// The interactive surface whose pan started.
    pub entity: Entity,
    /// Pointer position at acceptance, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at acceptance, surface-local pixels.
    pub local_position: Vec2,
    /// Device kind of the tracked pointer.
    pub kind: GesturePointerKind,
    /// Surface-local time (seconds) of the accepting pointer event.
    pub source_timestamp_secs: f64,
}

/// Emitted on a gesture surface for each pointer move after its pan
/// recognizer accepted.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GesturePanUpdated {
    /// The interactive surface whose pan moved.
    pub entity: Entity,
    /// Current pointer position, global/screen pixels.
    pub global_position: Vec2,
    /// Current pointer position, surface-local pixels.
    pub local_position: Vec2,
    /// Displacement since the previous pointer event, in logical pixels.
    pub delta: Vec2,
    /// Surface-local time (seconds) of this pointer event.
    pub source_timestamp_secs: f64,
}

/// Emitted on a gesture surface when an accepted pan is released.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GesturePanEnded {
    /// The interactive surface whose pan ended.
    pub entity: Entity,
    /// Pointer position at release, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at release, surface-local pixels.
    pub local_position: Vec2,
    /// Release velocity in logical pixels per second.
    pub velocity: Vec2,
}

/// Emitted when a still-possible pan is cancelled.
///
/// See [`GestureDragCancelled`]; an accepted pan ends with
/// [`GesturePanEnded`] instead.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GesturePanCancelled {
    /// The interactive surface whose pan was cancelled.
    pub entity: Entity,
}

/// Emitted on a gesture surface when its horizontal drag recognizer sees
/// the primary press (Flutter's `onHorizontalDragDown`, fired
/// synchronously at press).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureHorizontalDragDown {
    /// The interactive surface whose horizontal drag recognizer saw the press.
    pub entity: Entity,
    /// Pointer position at press, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at press, surface-local pixels.
    pub local_position: Vec2,
}

/// Emitted when the horizontal drag recognizer accepts.
///
/// Acceptance compares axis-filtered horizontal travel with the hit
/// slop; vertical travel alone never accepts it (Flutter's
/// `HorizontalDragGestureRecognizer` zeroes the cross axis in
/// `_getDeltaForDetails`, `gestures/monodrag.dart`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureHorizontalDragStarted {
    /// The interactive surface whose horizontal drag started.
    pub entity: Entity,
    /// Pointer position at acceptance, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at acceptance, surface-local pixels.
    pub local_position: Vec2,
    /// Device kind of the tracked pointer.
    pub kind: GesturePointerKind,
    /// Surface-local time (seconds) of the accepting pointer event.
    pub source_timestamp_secs: f64,
}

/// Emitted for each move after the horizontal drag recognizer accepted;
/// `delta` is axis-filtered (`y` is always zero).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureHorizontalDragUpdated {
    /// The interactive surface whose horizontal drag moved.
    pub entity: Entity,
    /// Current pointer position, global/screen pixels.
    pub global_position: Vec2,
    /// Current pointer position, surface-local pixels.
    pub local_position: Vec2,
    /// Axis-filtered displacement since the previous pointer event.
    pub delta: Vec2,
    /// Surface-local time (seconds) of this pointer event.
    pub source_timestamp_secs: f64,
}

/// Emitted when an accepted horizontal drag is released or cancelled by
/// the pointer backend; `velocity` is axis-filtered (`y` is zero).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureHorizontalDragEnded {
    /// The interactive surface whose horizontal drag ended.
    pub entity: Entity,
    /// Pointer position at release, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at release, surface-local pixels.
    pub local_position: Vec2,
    /// Axis-filtered release velocity in logical pixels per second.
    pub velocity: Vec2,
}

/// Emitted when a still-possible horizontal drag is cancelled.
///
/// See [`GestureDragCancelled`]; an accepted one ends with
/// [`GestureHorizontalDragEnded`] instead.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureHorizontalDragCancelled {
    /// The interactive surface whose horizontal drag was cancelled.
    pub entity: Entity,
}

/// Emitted on a gesture surface when its vertical drag recognizer sees
/// the primary press (Flutter's `onVerticalDragDown`, fired
/// synchronously at press).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureVerticalDragDown {
    /// The interactive surface whose vertical drag recognizer saw the press.
    pub entity: Entity,
    /// Pointer position at press, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at press, surface-local pixels.
    pub local_position: Vec2,
}

/// Emitted when the vertical drag recognizer accepts: axis-filtered
/// vertical travel past the kind-aware hit slop (the vertical mirror of
/// [`GestureHorizontalDragStarted`]).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureVerticalDragStarted {
    /// The interactive surface whose vertical drag started.
    pub entity: Entity,
    /// Pointer position at acceptance, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at acceptance, surface-local pixels.
    pub local_position: Vec2,
    /// Device kind of the tracked pointer.
    pub kind: GesturePointerKind,
    /// Surface-local time (seconds) of the accepting pointer event.
    pub source_timestamp_secs: f64,
}

/// Emitted for each move after the vertical drag recognizer accepted;
/// `delta` is axis-filtered (`x` is always zero).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureVerticalDragUpdated {
    /// The interactive surface whose vertical drag moved.
    pub entity: Entity,
    /// Current pointer position, global/screen pixels.
    pub global_position: Vec2,
    /// Current pointer position, surface-local pixels.
    pub local_position: Vec2,
    /// Axis-filtered displacement since the previous pointer event.
    pub delta: Vec2,
    /// Surface-local time (seconds) of this pointer event.
    pub source_timestamp_secs: f64,
}

/// Emitted when an accepted vertical drag is released or cancelled by
/// the pointer backend; `velocity` is axis-filtered (`x` is zero).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureVerticalDragEnded {
    /// The interactive surface whose vertical drag ended.
    pub entity: Entity,
    /// Pointer position at release, global/screen pixels.
    pub global_position: Vec2,
    /// Pointer position at release, surface-local pixels.
    pub local_position: Vec2,
    /// Axis-filtered release velocity in logical pixels per second.
    pub velocity: Vec2,
}

/// Emitted when a still-possible vertical drag is cancelled.
///
/// See [`GestureDragCancelled`]; an accepted one ends with
/// [`GestureVerticalDragEnded`] instead.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureVerticalDragCancelled {
    /// The interactive surface whose vertical drag was cancelled.
    pub entity: Entity,
}

/// Details reported when a scale recognizer accepts, mirroring Flutter's
/// `ScaleStartDetails` (`gestures/scale.dart:97-105`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaleStartDetails {
    /// Average of the tracked pointer positions, global/screen pixels.
    pub focal_point: Vec2,
    /// Focal point in surface-local pixels (converted from the global
    /// focal point via the surface's global transform when available).
    pub local_focal_point: Vec2,
    /// Number of pointers being tracked.
    pub pointer_count: u32,
    /// Device kind of the first tracked pointer (Flutter reports the kind
    /// of the pointer that first initiated the gesture).
    pub kind: GesturePointerKind,
    /// Surface-local time (seconds) of the accepting pointer event.
    pub source_timestamp_secs: f64,
}

/// Details reported for each scale move after acceptance, mirroring
/// Flutter's `ScaleUpdateDetails` (`gestures/scale.dart:157-176`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaleUpdateDetails {
    /// Average of the tracked pointer positions, global/screen pixels.
    pub focal_point: Vec2,
    /// Focal point in surface-local pixels.
    pub local_focal_point: Vec2,
    /// `current_span / initial_span` (1.0 while the initial span is zero).
    pub scale: f32,
    /// Horizontal-span ratio (average absolute x deviation).
    pub horizontal_scale: f32,
    /// Vertical-span ratio (average absolute y deviation).
    pub vertical_scale: f32,
    /// Rotation of the line between the first two pointers, in radians,
    /// computed exactly like Flutter's `_computeRotationFactor`
    /// (`gestures/scale.dart:487-510`).
    pub rotation: f32,
    /// Number of pointers being tracked.
    pub pointer_count: u32,
    /// Focal-point displacement since the previous pointer event.
    pub focal_point_delta: Vec2,
    /// Surface-local time (seconds) of this pointer event.
    pub source_timestamp_secs: f64,
}

/// Details reported when a scale recognizer ends, mirroring Flutter's
/// `ScaleEndDetails` (`gestures/scale.dart:272-286`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaleEndDetails {
    /// Velocity of the last pointer to be lifted, logical pixels per second.
    pub velocity: Vec2,
    /// Final scale-factor velocity per second from the least-squares
    /// tracker (`-1.0` when no scale sample exists yet, as in Flutter).
    pub scale_velocity: f32,
    /// Number of pointers still tracked after the departing pointer was
    /// removed (Flutter dispatches `onEnd` from its reconfigure step,
    /// after removal).
    pub pointer_count: u32,
}

/// Types of scale-start callbacks (`onScaleStart`).
pub type ScaleStartHandler = dyn Fn(Entity, ScaleStartDetails) + Send + Sync;

/// Types of scale-update callbacks (`onScaleUpdate`).
pub type ScaleUpdateHandler = dyn Fn(Entity, ScaleUpdateDetails) + Send + Sync;

/// Types of scale-end callbacks (`onScaleEnd`).
pub type ScaleEndHandler = dyn Fn(Entity, ScaleEndDetails) + Send + Sync;

/// Emitted on a gesture surface when its scale recognizer accepts.
///
/// Acceptance follows Flutter's `_advanceStateMachine`
/// (`gestures/scale.dart:740-755`): span delta past the kind-aware scale
/// slop, focal travel past the pan slop, or a span ratio beyond 1.05.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureScaleStarted {
    /// The interactive surface whose scale gesture started.
    pub entity: Entity,
    /// Average of the tracked pointer positions, global/screen pixels.
    pub focal_point: Vec2,
    /// Focal point in surface-local pixels.
    pub local_focal_point: Vec2,
    /// Number of pointers being tracked.
    pub pointer_count: u32,
    /// Device kind of the first tracked pointer.
    pub kind: GesturePointerKind,
    /// Surface-local time (seconds) of the accepting pointer event.
    pub source_timestamp_secs: f64,
}

/// Emitted on a gesture surface for each pointer move after its scale
/// recognizer accepted (including the accepting move itself, like Flutter).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureScaleUpdated {
    /// The interactive surface whose scale gesture moved.
    pub entity: Entity,
    /// Average of the tracked pointer positions, global/screen pixels.
    pub focal_point: Vec2,
    /// Focal point in surface-local pixels.
    pub local_focal_point: Vec2,
    /// Current span ratio.
    pub scale: f32,
    /// Current horizontal-span ratio.
    pub horizontal_scale: f32,
    /// Current vertical-span ratio.
    pub vertical_scale: f32,
    /// Rotation of the first-two-pointer line, in radians.
    pub rotation: f32,
    /// Number of pointers being tracked.
    pub pointer_count: u32,
    /// Focal-point displacement since the previous pointer event.
    pub focal_point_delta: Vec2,
    /// Surface-local time (seconds) of this pointer event.
    pub source_timestamp_secs: f64,
}

/// Emitted when a started scale gesture reconfigures (a pointer lifts).
///
/// Flutter fires `onEnd` from that reconfigure step even when other
/// pointers remain, so hosts should treat this as the end of the current
/// scale run, not necessarily of all contact.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureScaleEnded {
    /// The interactive surface whose scale gesture ended.
    pub entity: Entity,
    /// Velocity of the last pointer to be lifted, logical pixels per second.
    pub velocity: Vec2,
    /// Final velocity of the scale factor per second.
    pub scale_velocity: f32,
    /// Number of pointers still tracked after the departure.
    pub pointer_count: u32,
}

/// Emitted when the secondary button's deferred down flushes (click/release
/// win within slop, or the 100 ms press deadline).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureSecondaryTapDown {
    /// The interactive surface that received the secondary press.
    pub entity: Entity,
    /// Pointer position at press time, in screen pixels.
    pub position: Vec2,
}

/// Emitted when the secondary button is released within slop.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureSecondaryTapUp {
    /// The interactive surface that received the secondary release.
    pub entity: Entity,
    /// Pointer position at release time, in screen pixels.
    pub position: Vec2,
}

/// Emitted when a secondary press that already sent its down is cancelled
/// (slop excess or pointer cancel).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureSecondaryTapCancelled {
    /// The interactive surface whose secondary press was cancelled.
    pub entity: Entity,
}

/// Emitted on a gesture surface when the tertiary (middle) mouse button clicks.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureTertiaryTapped {
    /// The interactive surface that was tertiary tapped.
    pub entity: Entity,
}

/// Emitted when the tertiary button's deferred down flushes.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureTertiaryTapDown {
    /// The interactive surface that received the tertiary press.
    pub entity: Entity,
    /// Pointer position at press time, in screen pixels.
    pub position: Vec2,
}

/// Emitted when the tertiary button is released within slop.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct GestureTertiaryTapUp {
    /// The interactive surface that received the tertiary release.
    pub entity: Entity,
    /// Pointer position at release time, in screen pixels.
    pub position: Vec2,
}

/// Emitted when a tertiary press that already sent its down is cancelled.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureTertiaryTapCancelled {
    /// The interactive surface whose tertiary press was cancelled.
    pub entity: Entity,
}

/// Hit-test policy of a gesture surface, mirroring Flutter's `HitTestBehavior`.
///
/// The variant maps onto Bevy's [`Pickable`] on the surface root:
///
/// * `DeferToChild` (Flutter's `GestureDetector` default) makes the root itself
///   [`Pickable::IGNORE`]; pointer events from pickable children bubble up to it.
///   Exception: a root whose own style paints a background hit-tests over its
///   whole bounds instead (see `pickable_for_surface_root`), matching Flutter's
///   coloured `Container` / `DecoratedBox` child, whose decoration makes the
///   full box hit-testable under `deferToChild`.
/// * `Opaque` (Flutter's `InkWell` / `InkResponse` default) blocks lower entities
///   and receives events over its whole bounds.
/// * `Translucent` receives events but lets entities below stay hoverable.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HitTestBehavior {
    /// Only react where a pickable child was hit.
    #[default]
    DeferToChild,
    /// React over the whole node and block entities below it.
    Opaque,
    /// React over the whole node but keep entities below hoverable.
    Translucent,
}

impl HitTestBehavior {
    /// Returns the [`Pickable`] configuration matching this behavior.
    #[must_use]
    pub const fn pickable(self) -> Pickable {
        match self {
            Self::DeferToChild => Pickable::IGNORE,
            Self::Opaque => Pickable {
                should_block_lower: true,
                is_hoverable: true,
            },
            Self::Translucent => Pickable {
                should_block_lower: false,
                is_hoverable: true,
            },
        }
    }

    /// Pickable for a surface root carrying `style`.
    ///
    /// A `DeferToChild` root is normally [`Pickable::IGNORE`], so only
    /// pickable children receive pointer events. But when the root's own
    /// style paints a background, the root *is* the coloured container
    /// (the Flutter `GestureDetector(child: Container(decoration: …))`
    /// shape, merged into one Bevy node via `Styled`): Flutter's
    /// decorated box hit-tests over its full bounds, padding included,
    /// while Bevy's `ui_picking` backend would otherwise only ever
    /// deliver presses landing on the (small) text child, because the
    /// surface root is filtered out of the hover map as non-hoverable.
    /// Painting therefore upgrades the root to translucent picking
    /// (hoverable, still not blocking lower entities, so the authored
    /// `DeferToChild` behavior below the surface is unchanged) unless
    /// the author explicitly opted out with `pickable_ignore`.
    pub(super) fn pickable_for_surface_root(self, style: &UiStyle) -> Pickable {
        if self == Self::DeferToChild && !style.pickable_ignore && style.background.is_some() {
            Self::Translucent.pickable()
        } else {
            self.pickable()
        }
    }
}

/// Cursor requested by a [`crate::input::MouseRegion`], mirroring Flutter's `MouseCursor`.
///
/// [`Self::Defer`] leaves the cursor unchanged (Flutter's `MouseCursor.defer`):
/// resolution continues with the next region behind this one, exactly like
/// Flutter's `MouseCursorManager` (`services/mouse_cursor.dart:61-84`), which
/// activates the first non-deferred candidate in hit-test order and otherwise
/// falls back to the basic arrow. [`crate::input::sync_mouse_region_cursor_system`] performs
/// that resolution for hovered regions and writes the winning
/// [`SystemCursorIcon`] onto every [`bevy::window::Window`] entity as a
/// [`bevy::window::CursorIcon::System`], restoring the platform default when the hover that
/// produced a cursor ends. Hosts with their own cursor logic (for example the
/// Material backend's button / text-field / scrollbar cursors) still own every
/// hover that no [`crate::input::MouseRegion`] cursor claims.
///
/// Flutter's `SystemMouseCursors` kinds map onto `SystemCursorIcon` (which is
/// itself a copy of the winit/CSS cursor enum) by identity of meaning:
/// `basic` → [`SystemCursorIcon::Default`], `click` →
/// [`SystemCursorIcon::Pointer`] (the pointing hand, `services/mouse_cursor.dart:437-449`),
/// `text` → [`SystemCursorIcon::Text`] (I-beam, `:538-550`), `precise` →
/// [`SystemCursorIcon::Crosshair`], `move`/`allScroll` →
/// [`SystemCursorIcon::Move`]/[`SystemCursorIcon::AllScroll`], `grab` /
/// `grabbing` → [`SystemCursorIcon::Grab`]/[`SystemCursorIcon::Grabbing`],
/// `wait` / `progress` → [`SystemCursorIcon::Wait`] /
/// [`SystemCursorIcon::Progress`], `forbidden` / `noDrop` →
/// [`SystemCursorIcon::NotAllowed`]/[`SystemCursorIcon::NoDrop`], `help` /
/// `contextMenu` → [`SystemCursorIcon::Help`] /
/// [`SystemCursorIcon::ContextMenu`], `cell` / `verticalText` / `alias` /
/// `copy` / `zoomIn` / `zoomOut` → the same-named variants, and the
/// `resize*` kinds → the directional variants (`resizeLeftRight` →
/// [`SystemCursorIcon::EwResize`], `resizeUpDown` →
/// [`SystemCursorIcon::NsResize`], `resizeUpLeftDownRight` →
/// [`SystemCursorIcon::NwseResize`], `resizeUpRightDownLeft` →
/// [`SystemCursorIcon::NeswResize`], single-edge/corner kinds → the matching
/// `N/E/S/W/Ne/Nw/Se/SwResize`, `resizeColumn`/`resizeRow` →
/// [`SystemCursorIcon::ColResize`]/[`SystemCursorIcon::RowResize`]). Flutter's
/// `none`, `disappearing`, and `MouseCursor.uncontrolled` have no winit
/// equivalent in bevy 0.20.1 and cannot be expressed through this type.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MouseCursor {
    /// Keep the cursor decided by an outer region.
    #[default]
    Defer,
    /// Request a system cursor while the region is hovered.
    System(SystemCursorIcon),
}

impl From<SystemCursorIcon> for MouseCursor {
    fn from(icon: SystemCursorIcon) -> Self {
        Self::System(icon)
    }
}

impl MouseCursor {
    /// Shorthand for [`SystemCursorIcon::Pointer`] (Flutter's `SystemMouseCursors.click`).
    #[must_use]
    pub const fn click() -> Self {
        Self::System(SystemCursorIcon::Pointer)
    }

    /// Resolves the requested system cursor, if any.
    #[must_use]
    pub const fn system(self) -> Option<SystemCursorIcon> {
        match self {
            Self::Defer => None,
            Self::System(icon) => Some(icon),
        }
    }
}

/// Timing and slop thresholds for pointer gestures.
///
/// Defaults match Flutter: a 500 ms long press, 300 ms double-tap window and an
/// 18 dp touch slop. Double-tap classification itself is performed by Bevy's
/// pointer backend using `PickingSettings::multi_click_interval`; use
/// [`Self::multi_click_interval`] to configure Flutter's 300 ms.
///
/// Sealed for construction: the private `_sealed` field means an
/// exhaustive struct literal cannot be written outside this module,
/// so callers start from [`Self::default`] and adjust fields through
/// the `set_*` setters (or direct pub-field writes on an existing
/// instance). The fields themselves stay pub — downstream readers
/// (scroll slop resolution, the long-press timer) access them
/// directly, and a future threshold can be added to the defaults
/// without breaking those readers.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::manual_non_exhaustive,
    reason = "the explicit _sealed field is the intended construction seal: #[non_exhaustive] would not stop exhaustive literals inside this crate, and the remaining fields stay pub for downstream readers"
)]
pub struct GestureConfig {
    /// Delay before a stationary press becomes a long press, in milliseconds.
    pub long_press_timeout_ms: f64,
    /// Flutter's double-tap window, in milliseconds.
    pub double_tap_timeout_ms: f64,
    /// Movement after which a press is no longer stationary, in logical pixels.
    pub touch_slop_dp: f32,
    /// Movement that cancels a pending long press, in logical pixels.
    pub long_press_slop_dp: f32,
    /// Pan-recognizer acceptance distance for touch pointers, in logical
    /// pixels (Flutter's `kPanSlop`, `gestures/constants.dart:76`); also the
    /// break threshold of a both-axes scroll view. Mouse pan acceptance is
    /// the precise constant instead — see [`compute_slops`].
    pub pan_slop_dp: f32,
    /// Velocity-estimation strategy for drag/fling release and drag-end
    /// details ([`VelocityTrackerKind::LeastSquares`] by default).
    pub velocity_tracker_kind: VelocityTrackerKind,
    /// Construction seal; see the type-level documentation.
    _sealed: (),
}

impl Default for GestureConfig {
    fn default() -> Self {
        Self {
            long_press_timeout_ms: K_LONG_PRESS_TIMEOUT_MS,
            double_tap_timeout_ms: K_DOUBLE_TAP_TIMEOUT_MS,
            touch_slop_dp: K_TOUCH_SLOP,
            long_press_slop_dp: K_TOUCH_SLOP,
            pan_slop_dp: K_PAN_SLOP,
            velocity_tracker_kind: VelocityTrackerKind::LeastSquares,
            _sealed: (),
        }
    }
}

impl GestureConfig {
    /// Sets the long-press delay in milliseconds.
    pub const fn set_long_press_timeout_ms(&mut self, ms: f64) {
        self.long_press_timeout_ms = ms;
    }

    /// Sets Flutter's double-tap window in milliseconds.
    pub const fn set_double_tap_timeout_ms(&mut self, ms: f64) {
        self.double_tap_timeout_ms = ms;
    }

    /// Sets the movement in logical pixels after which a press is no
    /// longer stationary.
    pub const fn set_touch_slop_dp(&mut self, dp: f32) {
        self.touch_slop_dp = dp;
    }

    /// Sets the movement in logical pixels that cancels a pending
    /// long press.
    pub const fn set_long_press_slop_dp(&mut self, dp: f32) {
        self.long_press_slop_dp = dp;
    }

    /// Sets the touch pan acceptance distance in logical pixels
    /// (Flutter's `kPanSlop`).
    pub const fn set_pan_slop_dp(&mut self, dp: f32) {
        self.pan_slop_dp = dp;
    }

    /// Sets the velocity-estimation strategy used at drag/fling release.
    pub const fn set_velocity_tracker_kind(&mut self, kind: VelocityTrackerKind) {
        self.velocity_tracker_kind = kind;
    }

    /// Resolves the hit/pan/scale slops for `kind` under this config; see
    /// [`compute_slops`] (including its sanitisation of hand-edited
    /// non-finite/negative fields).
    #[must_use]
    pub fn slops_for(&self, kind: GesturePointerKind) -> GestureSlops {
        compute_slops(kind, self)
    }
    /// Converts [`Self::double_tap_timeout_ms`] into a [`std::time::Duration`].
    ///
    /// Feed this into `bevy_picking::PickingSettings::multi_click_interval` to
    /// make Bevy's double-click classification match Flutter.
    #[must_use]
    pub fn multi_click_interval(&self) -> std::time::Duration {
        let ms = if self.double_tap_timeout_ms.is_finite() {
            self.double_tap_timeout_ms.max(0.0)
        } else {
            K_DOUBLE_TAP_TIMEOUT_MS
        };
        std::time::Duration::from_secs_f64(ms / 1_000.0)
    }
}

/// Callbacks attached to a [`crate::input::GestureDetector`] / [`crate::input::InkWell`] surface.
///
/// Every callback receives the surface entity. Registered observers can replace
/// or extend them at runtime by mutating the component.
#[derive(Component, Clone, Default)]
pub struct GestureCallbacks {
    /// Primary tap / keyboard activation.
    pub on_tap: Option<Arc<TapHandler>>,
    /// Primary pointer press.
    pub on_tap_down: Option<Arc<TapHandler>>,
    /// Primary pointer release.
    pub on_tap_up: Option<Arc<TapHandler>>,
    /// Pointer interaction cancelled.
    pub on_tap_cancel: Option<Arc<TapHandler>>,
    /// Second consecutive primary click.
    pub on_double_tap: Option<Arc<TapHandler>>,
    /// Stationary press held past the long-press timeout.
    pub on_long_press: Option<Arc<TapHandler>>,
    /// Accepted long press moved (`onLongPressMoveUpdate`).
    pub on_long_press_move: Option<Arc<LongPressMoveHandler>>,
    /// Accepted long press released (`onLongPressUp`).
    pub on_long_press_up: Option<Arc<LongPressUpHandler>>,
    /// Secondary (right) button click.
    pub on_secondary_tap: Option<Arc<TapHandler>>,
    /// Secondary button press (deferred like the primary tap-down).
    pub on_secondary_tap_down: Option<Arc<TapHandler>>,
    /// Secondary button release within slop.
    pub on_secondary_tap_up: Option<Arc<TapHandler>>,
    /// Secondary press cancelled after its down was sent.
    pub on_secondary_tap_cancel: Option<Arc<TapHandler>>,
    /// Tertiary (middle) button click.
    pub on_tertiary_tap: Option<Arc<TapHandler>>,
    /// Tertiary button press (deferred like the primary tap-down).
    pub on_tertiary_tap_down: Option<Arc<TapHandler>>,
    /// Tertiary button release within slop.
    pub on_tertiary_tap_up: Option<Arc<TapHandler>>,
    /// Tertiary press cancelled after its down was sent.
    pub on_tertiary_tap_cancel: Option<Arc<TapHandler>>,
    /// Pointer moved while over the surface (`InkWell.onHover`).
    pub on_hover: Option<Arc<HoverHandler>>,
    /// Primary press seen by the generic drag recognizer (`onDragDown`),
    /// fired synchronously at press; activates the drag recognizer.
    pub on_drag_down: Option<Arc<DragDownHandler>>,
    /// Generic drag accepted (`onDragStart`); activates the drag recognizer.
    pub on_drag_start: Option<Arc<DragStartHandler>>,
    /// Accepted drag moved (`onDragUpdate`); activates the drag recognizer.
    pub on_drag_update: Option<Arc<DragUpdateHandler>>,
    /// Accepted drag released (`onDragEnd`); activates the drag recognizer.
    pub on_drag_end: Option<Arc<DragEndHandler>>,
    /// Still-possible drag cancelled (pointer cancel, release before the
    /// hit slop, or arena loss); an accepted drag ends instead. Activates
    /// the drag recognizer.
    pub on_drag_cancel: Option<Arc<TapHandler>>,
    /// Primary press seen by the pan recognizer (`onPanDown`), fired
    /// synchronously at press; activates the pan recognizer.
    pub on_pan_down: Option<Arc<DragDownHandler>>,
    /// Pan accepted (`onPanStart`); activates the pan recognizer.
    pub on_pan_start: Option<Arc<DragStartHandler>>,
    /// Accepted pan moved (`onPanUpdate`); activates the pan recognizer.
    pub on_pan_update: Option<Arc<DragUpdateHandler>>,
    /// Accepted pan released (`onPanEnd`); activates the pan recognizer.
    pub on_pan_end: Option<Arc<DragEndHandler>>,
    /// Still-possible pan cancelled (pointer cancel, release before the
    /// pan slop, or arena loss); an accepted pan ends instead. Activates
    /// the pan recognizer.
    pub on_pan_cancel: Option<Arc<TapHandler>>,
    /// Primary press seen by the horizontal drag recognizer
    /// (`onHorizontalDragDown`), fired synchronously at press; activates
    /// the horizontal drag recognizer.
    pub on_horizontal_drag_down: Option<Arc<DragDownHandler>>,
    /// Horizontal drag accepted (`onHorizontalDragStart`): axis-filtered
    /// horizontal travel past the hit slop; activates the recognizer.
    pub on_horizontal_drag_start: Option<Arc<DragStartHandler>>,
    /// Accepted horizontal drag moved (`onHorizontalDragUpdate`), with
    /// axis-filtered deltas; activates the recognizer.
    pub on_horizontal_drag_update: Option<Arc<DragUpdateHandler>>,
    /// Accepted horizontal drag released (`onHorizontalDragEnd`), with
    /// axis-filtered velocity; activates the recognizer.
    pub on_horizontal_drag_end: Option<Arc<DragEndHandler>>,
    /// Still-possible horizontal drag cancelled (pointer cancel, release
    /// before its axis slop, or arena loss); an accepted one ends
    /// instead. Activates the recognizer.
    pub on_horizontal_drag_cancel: Option<Arc<TapHandler>>,
    /// Primary press seen by the vertical drag recognizer
    /// (`onVerticalDragDown`), fired synchronously at press; activates
    /// the vertical drag recognizer.
    pub on_vertical_drag_down: Option<Arc<DragDownHandler>>,
    /// Vertical drag accepted (`onVerticalDragStart`): axis-filtered
    /// vertical travel past the hit slop; activates the recognizer.
    pub on_vertical_drag_start: Option<Arc<DragStartHandler>>,
    /// Accepted vertical drag moved (`onVerticalDragUpdate`), with
    /// axis-filtered deltas; activates the recognizer.
    pub on_vertical_drag_update: Option<Arc<DragUpdateHandler>>,
    /// Accepted vertical drag released (`onVerticalDragEnd`), with
    /// axis-filtered velocity; activates the recognizer.
    pub on_vertical_drag_end: Option<Arc<DragEndHandler>>,
    /// Still-possible vertical drag cancelled (pointer cancel, release
    /// before its axis slop, or arena loss); an accepted one ends
    /// instead. Activates the recognizer.
    pub on_vertical_drag_cancel: Option<Arc<TapHandler>>,
    /// Scale gesture accepted (`onScaleStart`); activates the scale
    /// recognizer.
    pub on_scale_start: Option<Arc<ScaleStartHandler>>,
    /// Accepted scale gesture moved (`onScaleUpdate`); activates the scale
    /// recognizer.
    pub on_scale_update: Option<Arc<ScaleUpdateHandler>>,
    /// Started scale gesture ended/reconfigured (`onScaleEnd`); activates
    /// the scale recognizer.
    pub on_scale_end: Option<Arc<ScaleEndHandler>>,
}

impl fmt::Debug for GestureCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GestureCallbacks")
            .field("has_on_tap", &self.on_tap.is_some())
            .field("has_on_tap_down", &self.on_tap_down.is_some())
            .field("has_on_tap_up", &self.on_tap_up.is_some())
            .field("has_on_tap_cancel", &self.on_tap_cancel.is_some())
            .field("has_on_double_tap", &self.on_double_tap.is_some())
            .field("has_on_long_press", &self.on_long_press.is_some())
            .field("has_on_long_press_move", &self.on_long_press_move.is_some())
            .field("has_on_long_press_up", &self.on_long_press_up.is_some())
            .field("has_on_secondary_tap", &self.on_secondary_tap.is_some())
            .field(
                "has_on_secondary_tap_down",
                &self.on_secondary_tap_down.is_some(),
            )
            .field(
                "has_on_secondary_tap_up",
                &self.on_secondary_tap_up.is_some(),
            )
            .field(
                "has_on_secondary_tap_cancel",
                &self.on_secondary_tap_cancel.is_some(),
            )
            .field("has_on_tertiary_tap", &self.on_tertiary_tap.is_some())
            .field(
                "has_on_tertiary_tap_down",
                &self.on_tertiary_tap_down.is_some(),
            )
            .field("has_on_tertiary_tap_up", &self.on_tertiary_tap_up.is_some())
            .field(
                "has_on_tertiary_tap_cancel",
                &self.on_tertiary_tap_cancel.is_some(),
            )
            .field("has_on_hover", &self.on_hover.is_some())
            .field("has_on_drag_down", &self.on_drag_down.is_some())
            .field("has_on_drag_start", &self.on_drag_start.is_some())
            .field("has_on_drag_update", &self.on_drag_update.is_some())
            .field("has_on_drag_end", &self.on_drag_end.is_some())
            .field("has_on_drag_cancel", &self.on_drag_cancel.is_some())
            .field("has_on_pan_down", &self.on_pan_down.is_some())
            .field("has_on_pan_start", &self.on_pan_start.is_some())
            .field("has_on_pan_update", &self.on_pan_update.is_some())
            .field("has_on_pan_end", &self.on_pan_end.is_some())
            .field("has_on_pan_cancel", &self.on_pan_cancel.is_some())
            .field(
                "has_on_horizontal_drag_down",
                &self.on_horizontal_drag_down.is_some(),
            )
            .field(
                "has_on_horizontal_drag_start",
                &self.on_horizontal_drag_start.is_some(),
            )
            .field(
                "has_on_horizontal_drag_update",
                &self.on_horizontal_drag_update.is_some(),
            )
            .field(
                "has_on_horizontal_drag_end",
                &self.on_horizontal_drag_end.is_some(),
            )
            .field(
                "has_on_horizontal_drag_cancel",
                &self.on_horizontal_drag_cancel.is_some(),
            )
            .field(
                "has_on_vertical_drag_down",
                &self.on_vertical_drag_down.is_some(),
            )
            .field(
                "has_on_vertical_drag_start",
                &self.on_vertical_drag_start.is_some(),
            )
            .field(
                "has_on_vertical_drag_update",
                &self.on_vertical_drag_update.is_some(),
            )
            .field(
                "has_on_vertical_drag_end",
                &self.on_vertical_drag_end.is_some(),
            )
            .field(
                "has_on_vertical_drag_cancel",
                &self.on_vertical_drag_cancel.is_some(),
            )
            .field("has_on_scale_start", &self.on_scale_start.is_some())
            .field("has_on_scale_update", &self.on_scale_update.is_some())
            .field("has_on_scale_end", &self.on_scale_end.is_some())
            .finish()
    }
}

impl GestureCallbacks {
    /// Returns `true` when no callback is registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.on_tap.is_none()
            && self.on_tap_down.is_none()
            && self.on_tap_up.is_none()
            && self.on_tap_cancel.is_none()
            && self.on_double_tap.is_none()
            && self.on_long_press.is_none()
            && self.on_long_press_move.is_none()
            && self.on_long_press_up.is_none()
            && self.on_secondary_tap.is_none()
            && self.on_secondary_tap_down.is_none()
            && self.on_secondary_tap_up.is_none()
            && self.on_secondary_tap_cancel.is_none()
            && self.on_tertiary_tap.is_none()
            && self.on_tertiary_tap_down.is_none()
            && self.on_tertiary_tap_up.is_none()
            && self.on_tertiary_tap_cancel.is_none()
            && self.on_hover.is_none()
            && self.on_drag_down.is_none()
            && self.on_drag_start.is_none()
            && self.on_drag_update.is_none()
            && self.on_drag_end.is_none()
            && self.on_drag_cancel.is_none()
            && self.on_pan_down.is_none()
            && self.on_pan_start.is_none()
            && self.on_pan_update.is_none()
            && self.on_pan_end.is_none()
            && self.on_pan_cancel.is_none()
            && self.on_horizontal_drag_down.is_none()
            && self.on_horizontal_drag_start.is_none()
            && self.on_horizontal_drag_update.is_none()
            && self.on_horizontal_drag_end.is_none()
            && self.on_horizontal_drag_cancel.is_none()
            && self.on_vertical_drag_down.is_none()
            && self.on_vertical_drag_start.is_none()
            && self.on_vertical_drag_update.is_none()
            && self.on_vertical_drag_end.is_none()
            && self.on_vertical_drag_cancel.is_none()
            && self.on_scale_start.is_none()
            && self.on_scale_update.is_none()
            && self.on_scale_end.is_none()
    }
}
