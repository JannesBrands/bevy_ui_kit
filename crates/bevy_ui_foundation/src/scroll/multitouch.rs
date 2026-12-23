//! Multi-touch drag strategies and pointer watching
//! (Flutter `MultitouchDragStrategy` / `DragGestureRecognizer`,
//! `gestures/recognizer.dart:64-113`, `gestures/monodrag.dart:446-680`;
//! found-scroll-sliver SCROLL-05/WP-29-1).
//!
//! Every scroll root keeps one accepted-pointer set and one velocity
//! track per accepted pointer, mirroring Flutter's
//! `_acceptedActivePointers` and `_velocityTrackers`. The strategy picks
//! which pointers drive a drag:
//!
//! * [`MultitouchDragStrategy::Ignore`] — legacy foundation behaviour:
//!   only the first pointer drives, extra pointers are ignored.
//! * [`MultitouchDragStrategy::LatestPointer`] — only the latest
//!   accepted pointer drives; when it lifts the first accepted remaining
//!   pointer resumes (`_activePointer`/`_acceptedActivePointers`).
//! * [`MultitouchDragStrategy::SumAllPointers`] — every accepted
//!   pointer's delta applies.
//! * [`MultitouchDragStrategy::AverageBoundaryPointers`] — every
//!   accepted pointer contributes, resolved from the boundary pointers
//!   per frame (`_resolveLocalDeltaForMultitouch`,
//!   `gestures/monodrag.dart:539-650`): single-axis views take the
//!   extreme cumulative pointer movement per direction and `Both` (pan)
//!   views average all accepted pointers.
//!
//! The frame boundary is `Time::elapsed_secs`: all pointer events
//! between two clock advances share a frame, matching Flutter's
//! `SchedulerBinding.currentSystemFrameTimeStamp` grouping.

use super::config::MultitouchDragStrategy;
use super::constants::DRAG_VELOCITY_HISTORY_SIZE;
use super::drag::ScrollDragTracker;
use super::drag::clear_drag_tracking;
use super::drag::finalize_scroll_drag;
use super::physics::ScrollAxis;
use super::state::ScrollViewState;
use bevy::input::ButtonInput;
use bevy::input::mouse::MouseButton;
use bevy::input::touch::Touches;
use bevy::math::Vec2;
use bevy::picking::pointer::PointerId;

/// One pointer accepted into an active drag: its velocity-tracker
/// samples (Flutter's `_velocityTrackers[pointer]`) and the watchdog's
/// observed-pressed flag (so synthetic event streams without input
/// resources are never truncated early).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PointerTrack {
    /// Pointer this track belongs to.
    pub(super) id: PointerId,
    /// `(time_secs, cumulative pointer distance)` samples, oldest first,
    /// capped at [`DRAG_VELOCITY_HISTORY_SIZE`].
    pub(super) samples: Vec<(f32, Vec2)>,
    /// Whether the sync watchdog has witnessed this pointer pressed
    /// during the active gesture.
    pub(super) saw_pointer_down: bool,
}

/// Per-frame accumulated pointer deltas for
/// [`MultitouchDragStrategy::AverageBoundaryPointers`] (Flutter's
/// `_moveDeltaBeforeFrame`/`_frameTimeStamp`/`_lastUpdatedDeltaForPan`,
/// `gestures/monodrag.dart:385-387,539-650`).
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct MultitouchFrameState {
    /// Timestamp of the frame whose batch is currently accumulated.
    frame_time_secs: Option<f32>,
    /// Accumulated delta per accepted pointer for the current frame.
    move_deltas: Vec<(PointerId, Vec2)>,
    /// Running pan position average used to derive incremental pan deltas.
    pan_average: Vec2,
}

impl MultitouchFrameState {
    /// Drops the frame batch and pan accumulator.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Resolves `local_delta` for `pointer` under `strategy` (Flutter
    /// `_resolveLocalDeltaForMultitouch`, `gestures/monodrag.dart:539-600`).
    #[allow(
        clippy::float_cmp,
        reason = "the frame timestamp is compared for exact equality like Flutter's currentSystemFrameTimeStamp identity check"
    )]
    pub(super) fn resolve(
        &mut self,
        strategy: MultitouchDragStrategy,
        axis: ScrollAxis,
        accepted_pointers: &[PointerId],
        pointer: PointerId,
        local_delta: Vec2,
        now_secs: f32,
        accepted: bool,
    ) -> Vec2 {
        if strategy != MultitouchDragStrategy::AverageBoundaryPointers {
            self.clear();
            return local_delta;
        }
        if self.frame_time_secs != Some(now_secs) {
            self.move_deltas.clear();
            self.pan_average = Vec2::ZERO;
            self.frame_time_secs = Some(now_secs);
        }
        // A single-axis recognizer passes its first delta in a frame
        // straight through (the held-down baseline); a pan recognizer
        // always runs the averaging branch.
        if !accepted
            || local_delta == Vec2::ZERO
            || (self.move_deltas.is_empty() && axis != ScrollAxis::Both)
        {
            return local_delta;
        }
        match axis {
            ScrollAxis::Horizontal => {
                Vec2::new(self.resolve_axis_delta(pointer, local_delta.x, true), 0.0)
            }
            ScrollAxis::Vertical => {
                Vec2::new(0.0, self.resolve_axis_delta(pointer, local_delta.y, false))
            }
            ScrollAxis::Both => {
                let average_x = self.resolve_pan_axis(local_delta.x, accepted_pointers.len(), true);
                let average_y =
                    self.resolve_pan_axis(local_delta.y, accepted_pointers.len(), false);
                let updated = Vec2::new(average_x, average_y);
                let delta = updated - self.pan_average;
                self.pan_average = updated;
                delta
            }
        }
    }

    /// Drops a lifted pointer's accumulated frame delta (Flutter
    /// `_giveUpPointer`'s `_moveDeltaBeforeFrame.remove(pointer)`).
    pub(super) fn remove_pointer(&mut self, pointer: PointerId) {
        if let Some(index) = self
            .move_deltas
            .iter()
            .position(|(candidate, _)| *candidate == pointer)
        {
            self.move_deltas.remove(index);
        }
    }

    /// Records `local_delta` into the frame batch after the update was
    /// applied (Flutter `_recordMoveDeltaForMultitouch`,
    /// `gestures/monodrag.dart:461-481`).
    pub(super) fn record(
        &mut self,
        strategy: MultitouchDragStrategy,
        pointer: PointerId,
        local_delta: Vec2,
        accepted: bool,
    ) {
        if strategy != MultitouchDragStrategy::AverageBoundaryPointers
            || !accepted
            || local_delta == Vec2::ZERO
        {
            return;
        }
        if let Some(entry) = self
            .move_deltas
            .iter_mut()
            .find(|(candidate, _)| *candidate == pointer)
        {
            entry.1 += local_delta;
        } else {
            self.move_deltas.push((pointer, local_delta));
        }
    }

    /// Re-anchors the pan accumulator to the average of the recorded
    /// frame batch (keeps it consistent when a pan drag becomes
    /// accepted on the same event that carried its first delta).
    pub(super) fn refresh_pan_average(&mut self, pointer_count: usize) {
        let mut sum = Vec2::ZERO;
        for &(_, delta) in &self.move_deltas {
            sum += delta;
        }
        self.pan_average = sum / crate::numeric::usize_to_f32(pointer_count.max(1));
    }

    /// Single-axis boundary resolution (Flutter `_resolveDelta`,
    /// `gestures/monodrag.dart:602-640`).
    fn resolve_axis_delta(&self, pointer: PointerId, delta: f32, horizontal: bool) -> f32 {
        let positive = delta > 0.0;
        let Some((boundary, _)) = self.boundary_pointer(positive, horizontal) else {
            return delta;
        };
        if boundary == pointer {
            return delta;
        }
        let max_sum = self.sum_delta(boundary, positive, horizontal);
        let current = self.sum_delta(pointer, positive, horizontal);
        let candidate = current + delta;
        if positive {
            if candidate > max_sum {
                candidate - max_sum
            } else {
                0.0
            }
        } else if candidate < max_sum {
            candidate - max_sum
        } else {
            0.0
        }
    }

    /// Pointer with the extreme cumulative delta in `positive`
    /// direction; ties keep the first inserted pointer (Flutter
    /// `_getMaxSumDeltaPointer`, `gestures/monodrag.dart:495-538`).
    fn boundary_pointer(&self, positive: bool, horizontal: bool) -> Option<(PointerId, f32)> {
        let mut best: Option<(PointerId, f32)> = None;
        for &(pointer, delta) in &self.move_deltas {
            let component = axis_component(delta, horizontal);
            let sum = if positive {
                component.max(0.0)
            } else {
                component.min(0.0)
            };
            match best {
                None => best = Some((pointer, sum)),
                Some((_, current)) => {
                    let better = if positive {
                        sum > current
                    } else {
                        sum < current
                    };
                    if better {
                        best = Some((pointer, sum));
                    }
                }
            }
        }
        best
    }

    /// Signed boundary contribution of `pointer` (Flutter
    /// `_getSumDelta`, `gestures/monodrag.dart:482-493`).
    fn sum_delta(&self, pointer: PointerId, positive: bool, horizontal: bool) -> f32 {
        let Some((_, delta)) = self
            .move_deltas
            .iter()
            .find(|(candidate, _)| *candidate == pointer)
        else {
            return 0.0;
        };
        let component = axis_component(*delta, horizontal);
        if positive {
            component.max(0.0)
        } else {
            component.min(0.0)
        }
    }

    /// Pan averaging for one axis (Flutter `_resolveDeltaForPanGesture`,
    /// `gestures/monodrag.dart:642-660`).
    fn resolve_pan_axis(&self, delta: f32, pointer_count: usize, horizontal: bool) -> f32 {
        let mut sum = delta;
        for &(_, offset) in &self.move_deltas {
            sum += axis_component(offset, horizontal);
        }
        sum / crate::numeric::usize_to_f32(pointer_count.max(1))
    }
}

/// The `x` component of `delta` when `horizontal`, else its `y`.
const fn axis_component(delta: Vec2, horizontal: bool) -> f32 {
    if horizontal { delta.x } else { delta.y }
}

impl ScrollDragTracker {
    /// Resolves a pointer delta for the active multi-touch strategy
    /// (updates the per-frame batch boundary).
    pub(super) fn resolve_multitouch_delta(
        &mut self,
        strategy: MultitouchDragStrategy,
        axis: ScrollAxis,
        pointer: PointerId,
        local_delta: Vec2,
        now_secs: f32,
    ) -> Vec2 {
        let accepted = self.scrolling;
        self.multitouch_frame.resolve(
            strategy,
            axis,
            &self.accepted_pointers,
            pointer,
            local_delta,
            now_secs,
            accepted,
        )
    }

    /// Records an accepted pointer's raw delta for the current frame
    /// batch.
    pub(super) fn record_multitouch_delta(
        &mut self,
        strategy: MultitouchDragStrategy,
        pointer: PointerId,
        local_delta: Vec2,
    ) {
        let accepted = self.scrolling;
        self.multitouch_frame
            .record(strategy, pointer, local_delta, accepted);
        if accepted && strategy == MultitouchDragStrategy::AverageBoundaryPointers {
            self.multitouch_frame
                .refresh_pan_average(self.accepted_pointers.len());
        }
    }

    /// Whether `pointer` is accepted into the active gesture.
    pub(super) fn is_pointer_accepted(&self, pointer: PointerId) -> bool {
        self.accepted_pointers.contains(&pointer)
    }

    /// Records `pointer` as pressed/tracked on this root until it lifts
    /// (Flutter's `_trackedPointers`).
    pub(super) fn track_pointer(&mut self, pointer: PointerId) {
        if !self.tracked_pointers.contains(&pointer) {
            self.tracked_pointers.push(pointer);
        }
    }

    /// Drops `pointer` from the pressed/tracked set; returns whether it
    /// was tracked.
    pub(super) fn untrack_pointer(&mut self, pointer: PointerId) -> bool {
        let Some(index) = self
            .tracked_pointers
            .iter()
            .position(|candidate| *candidate == pointer)
        else {
            return false;
        };
        self.tracked_pointers.remove(index);
        true
    }

    /// Resets all per-gesture pointer state for a fresh drag whose
    /// accepted pointers are `pointers` in gesture order; the last
    /// accepted pointer becomes the latest active one (Flutter's
    /// `acceptGesture` order). `held` carries the press-hold owner and
    /// watchdog flag so that pointer keeps its observed-pressed state.
    pub(super) fn begin_drag_pointers(
        &mut self,
        pointers: &[PointerId],
        now_secs: f32,
        held: Option<(PointerId, bool)>,
    ) {
        self.accepted_pointers.clear();
        self.pointer_tracks.clear();
        self.multitouch_frame.clear();
        for &pointer in pointers {
            let saw = held.is_some_and(|(held_pointer, saw)| held_pointer == pointer && saw);
            self.add_drag_pointer_track(pointer, now_secs, saw);
        }
        if let Some(&last) = self.accepted_pointers.last() {
            self.pointer_id = last;
        }
    }

    /// Accepts `pointer` into the active drag; the newest accepted
    /// pointer becomes the latest active one (Flutter `acceptGesture`).
    pub(super) fn accept_pointer(&mut self, pointer: PointerId) {
        if !self.accepted_pointers.contains(&pointer) {
            self.accepted_pointers.push(pointer);
        }
        self.pointer_id = pointer;
    }

    /// Removes `pointer` from the accepted set, falling the active
    /// pointer back to the first accepted remaining one (Flutter
    /// `_giveUpPointer`). Returns `true` when the pointer was accepted.
    pub(super) fn remove_accepted_pointer(&mut self, pointer: PointerId) -> bool {
        let Some(index) = self
            .accepted_pointers
            .iter()
            .position(|candidate| *candidate == pointer)
        else {
            return false;
        };
        self.accepted_pointers.remove(index);
        self.multitouch_frame.remove_pointer(pointer);
        if self.pointer_id == pointer
            && let Some(first) = self.accepted_pointers.first()
        {
            self.pointer_id = *first;
        }
        true
    }

    /// Ensures a velocity track exists for `pointer` (creating an
    /// initial zero-distance sample when missing).
    pub(super) fn ensure_pointer_track(&mut self, pointer: PointerId, now_secs: f32) {
        if self.pointer_tracks.iter().any(|track| track.id == pointer) {
            return;
        }
        self.pointer_tracks.push(PointerTrack {
            id: pointer,
            samples: vec![(now_secs, Vec2::ZERO)],
            saw_pointer_down: false,
        });
    }

    /// Appends one cumulative-distance sample to `pointer`'s velocity
    /// track, capped at [`DRAG_VELOCITY_HISTORY_SIZE`].
    pub(super) fn push_pointer_sample(
        &mut self,
        pointer: PointerId,
        now_secs: f32,
        distance: Vec2,
    ) {
        self.ensure_pointer_track(pointer, now_secs);
        if let Some(track) = self
            .pointer_tracks
            .iter_mut()
            .find(|track| track.id == pointer)
        {
            track.samples.push((now_secs, distance));
            while track.samples.len() > DRAG_VELOCITY_HISTORY_SIZE {
                track.samples.remove(0);
            }
        }
    }

    /// Adds an already tracked pointer to a fresh drag's accepted set
    /// without making it the active pointer.
    pub(super) fn add_drag_pointer_track(
        &mut self,
        pointer: PointerId,
        now_secs: f32,
        saw_pointer_down: bool,
    ) {
        if !self.accepted_pointers.contains(&pointer) {
            self.accepted_pointers.push(pointer);
        }
        if !self.pointer_tracks.iter().any(|track| track.id == pointer) {
            self.pointer_tracks.push(PointerTrack {
                id: pointer,
                samples: vec![(now_secs, Vec2::ZERO)],
                saw_pointer_down,
            });
        }
    }

    /// Takes the velocity samples of `pointer` (the pointer whose
    /// release ends the drag, Flutter `_checkEnd(pointer)`).
    pub(super) fn take_pointer_samples(&mut self, pointer: PointerId) -> Vec<(f32, Vec2)> {
        self.pointer_tracks
            .iter_mut()
            .find(|track| track.id == pointer)
            .map_or_else(Vec::new, |track| std::mem::take(&mut track.samples))
    }
}

/// What the input watchdog observed for one pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WatchdogAction {
    /// The pointer was released while it was still being watched.
    Released,
    /// The pointer was canceled (for example by a touch cancel).
    Canceled,
}

/// Drag-end/hold-release watchdog for one view (extracted from
/// `sync_scroll_views_system`).
///
/// An intermediate widget observer can swallow a drag's
/// `PointerDragEnd`/`PointerRelease`/`PointerCancel`, leaving the
/// tracker active (or the press held) forever. On a witnessed
/// pressed→released transition of a tracked pointer, that pointer is
/// released from the accepted set; the last remaining accepted pointer
/// finalizes the drag exactly like a release (fresh samples still seed
/// the fling).
///
/// A press that never dragged simply releases its hold with the velocity
/// left at zero. Non-accepted pointers never touch the drag, and
/// synthetic event streams without input state are left to their event
/// path.
pub(super) fn run_drag_watchdog(
    state: &mut ScrollViewState,
    tracker: Option<&mut ScrollDragTracker>,
    mouse_buttons: Option<&ButtonInput<MouseButton>>,
    touches: Option<&Touches>,
    now_secs: f32,
    reduced_motion: bool,
) {
    let Some(tracker) = tracker else {
        return;
    };
    if tracker.holding {
        run_hold_watchdog(
            state,
            tracker,
            mouse_buttons,
            touches,
            now_secs,
            reduced_motion,
        );
        return;
    }
    if !tracker.active {
        return;
    }
    let mut actions: Vec<(PointerId, WatchdogAction)> = Vec::new();
    for track in &mut tracker.pointer_tracks {
        if let Some(action) = poll_pointer(
            track.id,
            &mut track.saw_pointer_down,
            mouse_buttons,
            touches,
        ) {
            actions.push((track.id, action));
        }
    }
    for (pointer, action) in actions {
        if !tracker.active || !tracker.remove_accepted_pointer(pointer) {
            continue;
        }
        if tracker.accepted_pointers.is_empty() {
            if action == WatchdogAction::Canceled {
                clear_drag_tracking(tracker);
            } else {
                finalize_scroll_drag(state, tracker, pointer, now_secs, reduced_motion);
            }
        }
    }
}

/// Hold-phase watchdog: clears the press-hold on its owning pointer's
/// release (or the whole tracker on cancel), matching the legacy
/// single-pointer path.
fn run_hold_watchdog(
    state: &mut ScrollViewState,
    tracker: &mut ScrollDragTracker,
    mouse_buttons: Option<&ButtonInput<MouseButton>>,
    touches: Option<&Touches>,
    now_secs: f32,
    reduced_motion: bool,
) {
    let Some(pointer) = tracker.hold_pointer_id else {
        return;
    };
    let Some(action) = poll_pointer(
        pointer,
        &mut tracker.saw_pointer_down,
        mouse_buttons,
        touches,
    ) else {
        return;
    };
    match action {
        WatchdogAction::Canceled => clear_drag_tracking(tracker),
        WatchdogAction::Released => {
            if tracker.active {
                finalize_scroll_drag(state, tracker, pointer, now_secs, reduced_motion);
            } else {
                tracker.holding = false;
                tracker.hold_pointer_id = None;
                tracker.held_velocity = Vec2::ZERO;
                tracker.saw_pointer_down = false;
            }
        }
    }
}

/// Polls one pointer against Bevy's input resources; updates the
/// observed-pressed flag while the pointer is down.
fn poll_pointer(
    pointer: PointerId,
    saw_pointer_down: &mut bool,
    mouse_buttons: Option<&ButtonInput<MouseButton>>,
    touches: Option<&Touches>,
) -> Option<WatchdogAction> {
    match pointer {
        PointerId::Mouse => {
            let buttons = mouse_buttons?;
            if buttons.pressed(MouseButton::Left) {
                *saw_pointer_down = true;
                None
            } else if *saw_pointer_down {
                Some(WatchdogAction::Released)
            } else {
                None
            }
        }
        PointerId::Touch(id) => {
            let touches = touches?;
            if touches.just_canceled(id) {
                Some(WatchdogAction::Canceled)
            } else if touches.get_pressed(id).is_some() || touches.just_pressed(id) {
                *saw_pointer_down = true;
                None
            } else if touches.just_released(id)
                || (*saw_pointer_down && touches.get_pressed(id).is_none())
            {
                Some(WatchdogAction::Released)
            } else {
                None
            }
        }
        PointerId::Custom(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::MultitouchFrameState;
    use crate::scroll::config::MultitouchDragStrategy;
    use crate::scroll::physics::ScrollAxis;
    use bevy::math::Vec2;
    use bevy::picking::pointer::PointerId;

    fn resolve_move(
        state: &mut MultitouchFrameState,
        axis: ScrollAxis,
        accepted: &[PointerId],
        pointer: PointerId,
        delta: Vec2,
        now: f32,
    ) -> Vec2 {
        let resolved = state.resolve(
            MultitouchDragStrategy::AverageBoundaryPointers,
            axis,
            accepted,
            pointer,
            delta,
            now,
            true,
        );
        state.record(
            MultitouchDragStrategy::AverageBoundaryPointers,
            pointer,
            delta,
            true,
        );
        resolved
    }

    #[test]
    fn average_boundary_pointers_matches_flutter_vertical_reference() {
        // Flutter `gestures/drag_test.dart:1017-1180`: three pointers
        // moving +100, +110 then -100, -110 in one frame yield deltas
        // 100, 10, -100, -10; a fresh frame resets the boundary batch.
        let p5 = PointerId::Touch(5);
        let p6 = PointerId::Touch(6);
        let p7 = PointerId::Touch(7);
        let p8 = PointerId::Touch(8);
        let accepted = [p5, p6, p7, p8];
        let mut state = MultitouchFrameState::default();
        assert_eq!(
            resolve_move(
                &mut state,
                ScrollAxis::Vertical,
                &accepted,
                p5,
                Vec2::new(0.0, 100.0),
                0.0
            ),
            Vec2::new(0.0, 100.0)
        );
        assert_eq!(
            resolve_move(
                &mut state,
                ScrollAxis::Vertical,
                &accepted,
                p6,
                Vec2::new(0.0, 110.0),
                0.0
            ),
            Vec2::new(0.0, 10.0)
        );
        assert_eq!(
            resolve_move(
                &mut state,
                ScrollAxis::Vertical,
                &accepted,
                p7,
                Vec2::new(0.0, -100.0),
                0.0
            ),
            Vec2::new(0.0, -100.0)
        );
        assert_eq!(
            resolve_move(
                &mut state,
                ScrollAxis::Vertical,
                &accepted,
                p8,
                Vec2::new(0.0, -110.0),
                0.0
            ),
            Vec2::new(0.0, -10.0)
        );
        // New frame: the batch clears and the first delta passes raw.
        assert_eq!(
            resolve_move(
                &mut state,
                ScrollAxis::Vertical,
                &accepted,
                p6,
                Vec2::new(0.0, 10.0),
                0.016
            ),
            Vec2::new(0.0, 10.0)
        );
        assert_eq!(
            resolve_move(
                &mut state,
                ScrollAxis::Vertical,
                &accepted,
                p8,
                Vec2::new(0.0, -10.0),
                0.016
            ),
            Vec2::new(0.0, -10.0)
        );
        // Footers at the same boundary contribute nothing.
        assert_eq!(
            resolve_move(
                &mut state,
                ScrollAxis::Vertical,
                &accepted,
                p5,
                Vec2::new(0.0, 10.0),
                0.016
            ),
            Vec2::ZERO
        );
        assert_eq!(
            resolve_move(
                &mut state,
                ScrollAxis::Vertical,
                &accepted,
                p7,
                Vec2::new(0.0, -10.0),
                0.016
            ),
            Vec2::ZERO
        );
    }

    #[test]
    fn average_boundary_pointers_pans_average_all_accepted_pointers() {
        // Flutter `gestures/drag_test.dart:1182-...` pan reference:
        // pointer 5 to (100,100) -> (100,100); pointer 6 to (110,110)
        // averages (100+110)/2 = 105 -> delta (5,5); pointer 7 to
        // (-100,-100) averages 110/3 = 36.666... -> delta (-68.333...).
        let p5 = PointerId::Touch(5);
        let p6 = PointerId::Touch(6);
        let p7 = PointerId::Touch(7);
        let mut state = MultitouchFrameState::default();
        // Pointers are accepted progressively as they go down; the
        // pan average divides by the accepted count at each event.
        assert_eq!(
            resolve_move(
                &mut state,
                ScrollAxis::Both,
                &[p5],
                p5,
                Vec2::new(100.0, 100.0),
                0.0
            ),
            Vec2::new(100.0, 100.0)
        );
        assert_eq!(
            resolve_move(
                &mut state,
                ScrollAxis::Both,
                &[p5, p6],
                p6,
                Vec2::new(110.0, 110.0),
                0.0
            ),
            Vec2::new(5.0, 5.0)
        );
        let third = resolve_move(
            &mut state,
            ScrollAxis::Both,
            &[p5, p6, p7],
            p7,
            Vec2::new(-100.0, -100.0),
            0.0,
        );
        assert!((third.x + 68.333_336).abs() < 1e-3, "got {third:?}");
        assert!((third.y + 68.333_336).abs() < 1e-3, "got {third:?}");
    }
}
