//! Pull-to-refresh drag/arm/refresh state machine.

use std::f32::consts::TAU;

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::prelude::EntityEvent;
use bevy_ui_foundation::numeric::{fraction_or, lerp};

use super::geometry::{
    REFRESH_CANCEL_DURATION_SECS, REFRESH_CIRCULAR_ROTATION_SECS,
    REFRESH_CIRCULAR_SWEEP_DURATION_SECS, REFRESH_DISPLACEMENT_DP, REFRESH_DONE_DURATION_SECS,
    REFRESH_DRAG_CONTAINER_EXTENT_FRACTION, REFRESH_DRAG_SIZE_FACTOR_LIMIT,
    REFRESH_REST_POSITION_VALUE, REFRESH_SETTLE_DURATION_SECS, REFRESH_SNAP_DURATION_SECS,
    refresh_arrowhead_scale,
};
use crate::foundations::color::{Md3ColorScheme, SemanticToken};

/// Where a pull may start.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3RefreshTriggerMode {
    /// Only when the scrollable is already at the leading edge.
    #[default]
    OnEdge,
    /// Anywhere in the scrollable.
    Anywhere,
}

/// Phase of the refresh state machine, mirroring Flutter's
/// `RefreshIndicatorStatus` (`material/refresh_indicator.dart:44-61`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3RefreshPhase {
    /// At rest; no pull in flight.
    #[default]
    Idle,
    /// Finger down; the indicator follows the drag (`drag`/`armed`).
    Drag,
    /// Animating from the armed drag position to the resting displacement
    /// over [`REFRESH_SNAP_DURATION_SECS`] (`snap`).
    Snap,
    /// Refresh callback running; the ring spins (`refresh`).
    Refreshing,
    /// Refresh finished; scale+fade out over [`REFRESH_DONE_DURATION_SECS`]
    /// while the ring keeps its angle (`done`).
    Done,
    /// Pull cancelled; position+fade out over
    /// [`REFRESH_CANCEL_DURATION_SECS`] (`canceled`).
    Cancelled,
}

/// Emitted once when an armed pull starts a refresh.
///
/// This is the Bevy equivalent of Flutter's `RefreshIndicator.onRefresh`
/// callback: the host observes the event on the indicator entity, runs its
/// reload, and calls [`Md3RefreshIndicatorState::finish_refresh`] when the work
/// completes. [`emit_refresh_requests_system`](super::systems::emit_refresh_requests_system) triggers it on the transition
/// into [`Md3RefreshIndicatorState::refreshing`], so a repeated
/// [`Md3RefreshIndicatorState::begin_refresh`] cannot fire it twice.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3RefreshRequested {
    /// The refresh indicator that started refreshing.
    pub entity: Entity,
}

/// Drag, arm, and refresh state of a pull-to-refresh indicator.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Md3RefreshIndicatorState {
    /// Resting distance from the leading edge when armed, in `dp`.
    pub displacement_dp: f32,
    /// Additional offset from the scrollable edge, in `dp`.
    pub edge_offset_dp: f32,
    /// Fraction of the scrollable extent that arms the refresh.
    pub trigger_extent_fraction: f32,
    /// Where a pull may start.
    pub trigger_mode: Md3RefreshTriggerMode,
    /// Measured extent of the scrollable, in `dp`.
    pub container_extent_dp: f32,
    /// Current pull distance in `dp`.
    pub pull_distance_dp: f32,
    /// Whether a refresh is currently running.
    pub refreshing: bool,
    /// Painted settle factor in `0.0..=1.0`.
    ///
    /// During a drag this is the pull progress; during `done` it drains with
    /// the scale factor; during `cancelled` it drains with the position.
    pub settle: f32,
    /// Accumulated ring rotation in radians, wrapped into `0.0..TAU`.
    ///
    /// Preserved across [`Self::finish_refresh`] (the ring keeps turning
    /// through the `done` scale-out instead of snapping back to zero).
    pub spin_radians: f32,
    /// Whether the ring is painted at all (`RefreshIndicator.noSpinner`).
    pub spinner: bool,
    /// Current state-machine phase.
    pub phase: Md3RefreshPhase,
    /// Flutter's `_positionController` value in `0.0..=1.0`.
    ///
    /// During a drag it equals the pull progress; the snap animates it to
    /// [`REFRESH_REST_POSITION_VALUE`], it stays there while refreshing and
    /// done, and the cancel animates it back to `0.0`. The painted position
    /// factor is this value times [`REFRESH_DRAG_SIZE_FACTOR_LIMIT`].
    pub position_value: f32,
    /// `_positionController` value captured when the snap started.
    pub snap_from_position_value: f32,
    /// Elapsed snap time in seconds.
    pub snap_elapsed_secs: f32,
    /// Elapsed `done` scale-out time in seconds.
    pub done_elapsed_secs: f32,
    /// `_positionController` value captured when the cancel started.
    pub cancel_from_position_value: f32,
    /// Settle factor captured when the cancel started.
    pub cancel_from_settle: f32,
    /// Elapsed cancel time in seconds.
    pub cancel_elapsed_secs: f32,
    /// Painted scale in `0.0..=1.0` (`1.0` except during/after `done`).
    pub scale_factor: f32,
    /// Normalized circular sweep phase in `0.0..1.0` over
    /// [`REFRESH_CIRCULAR_SWEEP_DURATION_SECS`], advancing while refreshing
    /// and during the `done` scale-out.
    pub circular_phase: f32,
    /// Normalized revolution phase in `0.0..1.0` over
    /// [`REFRESH_CIRCULAR_ROTATION_SECS`]; `spin_radians` is this times `TAU`.
    pub circular_rotation: f32,
}

impl Default for Md3RefreshIndicatorState {
    fn default() -> Self {
        Self {
            displacement_dp: REFRESH_DISPLACEMENT_DP,
            edge_offset_dp: 0.0,
            trigger_extent_fraction: REFRESH_DRAG_CONTAINER_EXTENT_FRACTION,
            trigger_mode: Md3RefreshTriggerMode::OnEdge,
            container_extent_dp: 0.0,
            pull_distance_dp: 0.0,
            refreshing: false,
            settle: 0.0,
            spin_radians: 0.0,
            spinner: true,
            phase: Md3RefreshPhase::Idle,
            position_value: 0.0,
            snap_from_position_value: 0.0,
            snap_elapsed_secs: 0.0,
            done_elapsed_secs: 0.0,
            cancel_from_position_value: 0.0,
            cancel_from_settle: 0.0,
            cancel_elapsed_secs: 0.0,
            scale_factor: 1.0,
            circular_phase: 0.0,
            circular_rotation: 0.0,
        }
    }
}

impl Md3RefreshIndicatorState {
    /// Creates an indicator with a painted spinner.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates the `RefreshIndicator.noSpinner` variant.
    ///
    /// The state machine still arms and refreshes, but no ring is painted and
    /// the displacement is zero.
    #[must_use]
    pub fn no_spinner() -> Self {
        Self {
            displacement_dp: 0.0,
            spinner: false,
            ..Self::default()
        }
    }

    /// Returns `true` while a refresh is running.
    #[must_use]
    pub const fn is_refreshing(&self) -> bool {
        self.refreshing
    }

    /// Returns `true` when the ring is painted.
    #[must_use]
    pub const fn has_spinner(&self) -> bool {
        self.spinner
    }

    /// Returns the pull distance that arms the refresh, in `dp`.
    ///
    /// A zero scrollable extent is treated as one device-independent pixel so
    /// the state machine stays well defined before the first layout pass.
    #[must_use]
    pub fn drag_extent_dp(&self) -> f32 {
        let extent = if self.container_extent_dp.is_finite() && self.container_extent_dp > 0.0 {
            self.container_extent_dp
        } else {
            1.0
        };
        (extent * self.trigger_extent_fraction).max(1.0)
    }

    /// Sets the measured scrollable extent in `dp`.
    pub fn set_container_extent(&mut self, extent_dp: f32) {
        self.container_extent_dp = if extent_dp.is_finite() {
            extent_dp.max(0.0)
        } else {
            0.0
        };
        let maximum = self.drag_extent_dp();
        self.pull_distance_dp = self.pull_distance_dp.clamp(0.0, maximum);
    }

    /// Sets the current pull distance, clamped to the drag extent.
    ///
    /// While snap/refreshing the painted position is owned by the state
    /// machine and only the stored distance changes. A pull reported during
    /// the `done`/`cancelled` fade-out starts a fresh drag (restoring the
    /// scale), mirroring Flutter's `_start` resetting both controllers.
    pub fn set_pull_distance(&mut self, distance_dp: f32) {
        let maximum = self.drag_extent_dp();
        self.pull_distance_dp = if distance_dp.is_finite() {
            distance_dp.clamp(0.0, maximum)
        } else {
            0.0
        };
        if self.refreshing
            || matches!(
                self.phase,
                Md3RefreshPhase::Snap | Md3RefreshPhase::Refreshing
            )
        {
            return;
        }
        let progress = self.pull_progress();
        self.phase = if self.pull_distance_dp > 0.0 {
            Md3RefreshPhase::Drag
        } else {
            Md3RefreshPhase::Idle
        };
        self.settle = progress;
        self.position_value = progress;
        self.scale_factor = 1.0;
        self.done_elapsed_secs = 0.0;
        self.cancel_elapsed_secs = 0.0;
    }

    /// Returns the normalized pull progress in `0.0..=1.0`.
    #[must_use]
    pub fn pull_progress(&self) -> f32 {
        let progress = self.pull_distance_dp / self.drag_extent_dp();
        if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Returns the painted travel factor in `0.0..=1.5`.
    ///
    /// Flutter drives the indicator position with `_positionController.value
    /// × 1.5` (`_kDragSizeFactorLimit`), so the surface overshoots its resting
    /// displacement (factor `1.5`) at the arm point and snaps back to factor
    /// `1.0` at the displacement. During a drag the controller value is the
    /// pull progress; during snap/refreshing/done/cancelled it is
    /// [`Self::position_value`]. A manually constructed refreshing state
    /// (`refreshing = true`, phase `Idle`, as some hosts set up) rests at the
    /// displacement.
    #[must_use]
    pub fn position_factor(&self) -> f32 {
        let value = match self.phase {
            Md3RefreshPhase::Snap
            | Md3RefreshPhase::Refreshing
            | Md3RefreshPhase::Done
            | Md3RefreshPhase::Cancelled => fraction_or(self.position_value, 0.0),
            _ if self.refreshing => REFRESH_REST_POSITION_VALUE,
            _ => self.pull_progress(),
        };
        (value * REFRESH_DRAG_SIZE_FACTOR_LIMIT).clamp(0.0, REFRESH_DRAG_SIZE_FACTOR_LIMIT)
    }

    /// Returns `true` while the snap animation is running.
    #[must_use]
    pub const fn is_snapping(&self) -> bool {
        matches!(self.phase, Md3RefreshPhase::Snap)
    }

    /// Returns the painted opacity in `0.0..=1.0`.
    ///
    /// Drag fades with the pull progress, snap/refreshing are fully opaque,
    /// `done` fades with the scale factor, and `cancelled` fades with the
    /// draining settle factor.
    #[must_use]
    pub const fn painted_opacity(&self) -> f32 {
        let value = match self.phase {
            Md3RefreshPhase::Done => fraction_or(self.scale_factor, 0.0),
            Md3RefreshPhase::Cancelled => fraction_or(self.settle, 0.0),
            Md3RefreshPhase::Snap | Md3RefreshPhase::Refreshing => 1.0,
            _ if self.refreshing => 1.0,
            _ => fraction_or(self.settle, 0.0),
        };
        value.clamp(0.0, 1.0)
    }

    /// Returns the arrowhead growth factor for the current pull.
    ///
    /// Flutter feeds the determinate value through
    /// `Interval(0.1, 0.33)` (`progress_indicator.dart:1428-1430`); here the
    /// effective value is the painted position factor normalized by
    /// [`REFRESH_DRAG_SIZE_FACTOR_LIMIT`] (the pull progress during a drag,
    /// `2 / 3` at rest while refreshing).
    #[must_use]
    pub fn arrowhead_scale(&self) -> f32 {
        refresh_arrowhead_scale(self.position_factor() / REFRESH_DRAG_SIZE_FACTOR_LIMIT)
    }

    /// Returns the painted scale factor: the `done` scale-out value, else `1.0`.
    #[must_use]
    pub const fn painted_scale_factor(&self) -> f32 {
        if matches!(self.phase, Md3RefreshPhase::Done) {
            fraction_or(self.scale_factor, 0.0)
        } else {
            1.0
        }
    }

    /// Returns `true` when the surface should still be painted.
    #[must_use]
    pub fn is_painted(&self) -> bool {
        match self.phase {
            Md3RefreshPhase::Done => fraction_or(self.scale_factor, 0.0) > 0.0,
            Md3RefreshPhase::Cancelled => {
                fraction_or(self.position_value, 0.0) > 0.0 || fraction_or(self.settle, 0.0) > 0.0
            }
            Md3RefreshPhase::Snap | Md3RefreshPhase::Refreshing => true,
            Md3RefreshPhase::Drag => self.pull_distance_dp > 0.0,
            Md3RefreshPhase::Idle => self.refreshing || fraction_or(self.settle, 0.0) > 0.0,
        }
    }

    /// Returns `true` once the pull passed the arm threshold.
    #[must_use]
    pub fn is_armed(&self) -> bool {
        self.pull_progress() >= 1.0
    }

    /// Starts a refresh when the pull is armed.
    ///
    /// Returns `true` exactly once per pull; the distance resets so a repeated
    /// release cannot start a second refresh. The indicator enters the
    /// [`Md3RefreshPhase::Snap`] phase: over [`REFRESH_SNAP_DURATION_SECS`] the
    /// position controller animates from the armed drag value to
    /// [`REFRESH_REST_POSITION_VALUE`] (Flutter's `_show` calling
    /// `animateTo(1.0 / _kDragSizeFactorLimit, 150 ms)`), and only then does
    /// the indeterminate spin start. `refreshing` is already `true` during the
    /// snap so the [`Md3RefreshRequested`] emission stays once-per-pull.
    pub fn begin_refresh(&mut self) -> bool {
        if self.refreshing
            || matches!(
                self.phase,
                Md3RefreshPhase::Snap | Md3RefreshPhase::Refreshing
            )
            || !self.is_armed()
        {
            return false;
        }
        self.snap_from_position_value = self.pull_progress();
        self.position_value = self.snap_from_position_value;
        self.snap_elapsed_secs = 0.0;
        self.refreshing = true;
        self.phase = Md3RefreshPhase::Snap;
        self.pull_distance_dp = 0.0;
        self.settle = 1.0;
        self.scale_factor = 1.0;
        true
    }

    /// Ends the refresh and starts the `done` scale+fade-out.
    ///
    /// Over [`REFRESH_DONE_DURATION_SECS`] the surface scales (and fades) from
    /// `1.0` to `0.0` at the resting displacement — Flutter's `_scaleController`
    /// `1.0 -> 0.0` tween — while the ring keeps spinning from its current
    /// angle. The angle is never reset here or by [`Self::advance`].
    pub const fn finish_refresh(&mut self) {
        let was_active = self.refreshing
            || matches!(
                self.phase,
                Md3RefreshPhase::Snap | Md3RefreshPhase::Refreshing
            );
        self.pull_distance_dp = 0.0;
        if was_active {
            self.refreshing = false;
            self.phase = Md3RefreshPhase::Done;
            self.done_elapsed_secs = 0.0;
            self.position_value = REFRESH_REST_POSITION_VALUE;
            self.settle = 1.0;
            self.scale_factor = 1.0;
        }
    }

    /// Cancels a not-yet-armed (or armed-but-unreleased) pull.
    ///
    /// Over [`REFRESH_CANCEL_DURATION_SECS`] the position controller animates
    /// back to `0.0` (Flutter's `_positionController.animateTo(0.0)` in the
    /// `canceled` status). Returns `false` while a refresh/snap/done is
    /// running or when there is nothing painted to cancel.
    #[must_use]
    pub fn cancel_pull(&mut self) -> bool {
        if self.refreshing
            || matches!(
                self.phase,
                Md3RefreshPhase::Snap
                    | Md3RefreshPhase::Refreshing
                    | Md3RefreshPhase::Done
                    | Md3RefreshPhase::Cancelled
            )
        {
            return false;
        }
        let from_position = if matches!(self.phase, Md3RefreshPhase::Drag) {
            self.pull_progress()
        } else {
            fraction_or(self.position_value, 0.0)
        };
        let from_settle = fraction_or(self.settle, 0.0).max(from_position.min(1.0));
        if from_position <= 0.0 && from_settle <= 0.0 {
            self.phase = Md3RefreshPhase::Idle;
            return false;
        }
        self.cancel_from_position_value = from_position;
        self.cancel_from_settle = from_settle;
        self.cancel_elapsed_secs = 0.0;
        self.position_value = from_position;
        self.settle = from_settle;
        self.scale_factor = 1.0;
        self.pull_distance_dp = 0.0;
        self.phase = Md3RefreshPhase::Cancelled;
        true
    }

    /// Advances the snap, spin, done, and cancel animations.
    ///
    /// Reduced Motion freezes the spin at its current angle *and* snaps every
    /// running transition (snap, done, cancel, and the legacy idle drain) to
    /// its end state in this call, even for a zero delta; a held drag pull is
    /// not a transition and is left alone. The spin angle is preserved across
    /// [`Self::finish_refresh`] and keeps advancing through the `done` phase:
    /// this method never resets it to zero.
    pub fn advance(&mut self, delta_secs: f32, reduced_motion: bool) {
        if reduced_motion {
            self.finish_transitions_for_reduced_motion();
            return;
        }
        if !delta_secs.is_finite() || delta_secs <= 0.0 {
            return;
        }
        match self.phase {
            Md3RefreshPhase::Snap => {
                self.snap_elapsed_secs += delta_secs;
                let t = (self.snap_elapsed_secs / REFRESH_SNAP_DURATION_SECS).clamp(0.0, 1.0);
                self.position_value = lerp(
                    fraction_or(self.snap_from_position_value, 0.0),
                    REFRESH_REST_POSITION_VALUE,
                    t,
                );
                self.settle = 1.0;
                self.scale_factor = 1.0;
                if t >= 1.0 {
                    self.phase = Md3RefreshPhase::Refreshing;
                    self.position_value = REFRESH_REST_POSITION_VALUE;
                }
            }
            Md3RefreshPhase::Refreshing => {
                self.settle = 1.0;
                self.scale_factor = 1.0;
                self.position_value = REFRESH_REST_POSITION_VALUE;
                self.advance_spin(delta_secs);
            }
            Md3RefreshPhase::Done => {
                self.done_elapsed_secs += delta_secs;
                let t = (self.done_elapsed_secs / REFRESH_DONE_DURATION_SECS).clamp(0.0, 1.0);
                self.scale_factor = 1.0 - t;
                self.settle = self.scale_factor;
                self.advance_spin(delta_secs);
                if t >= 1.0 {
                    self.phase = Md3RefreshPhase::Idle;
                    self.settle = 0.0;
                    self.scale_factor = 0.0;
                    self.position_value = 0.0;
                }
            }
            Md3RefreshPhase::Cancelled => {
                self.cancel_elapsed_secs += delta_secs;
                let t = (self.cancel_elapsed_secs / REFRESH_CANCEL_DURATION_SECS).clamp(0.0, 1.0);
                self.settle = fraction_or(self.cancel_from_settle, 0.0) * (1.0 - t);
                self.position_value = fraction_or(self.cancel_from_position_value, 0.0) * (1.0 - t);
                if t >= 1.0 {
                    self.phase = Md3RefreshPhase::Idle;
                    self.settle = 0.0;
                    self.position_value = 0.0;
                }
            }
            Md3RefreshPhase::Drag => {
                // A held pull follows the finger; it does not drain on its own.
                let progress = self.pull_progress();
                self.settle = progress;
                self.position_value = progress;
                self.scale_factor = 1.0;
            }
            // Manually constructed refreshing state (phase never left
            // Idle): adopt the refreshing phase and spin.
            Md3RefreshPhase::Idle if self.refreshing => {
                self.phase = Md3RefreshPhase::Refreshing;
                self.settle = 1.0;
                self.scale_factor = 1.0;
                self.position_value = REFRESH_REST_POSITION_VALUE;
                self.advance_spin(delta_secs);
            }
            // Legacy idle drain for hosts that set `settle` directly
            // and released the pull without `cancel_pull`.
            Md3RefreshPhase::Idle
                if self.pull_distance_dp <= 0.0 && fraction_or(self.settle, 0.0) > 0.0 =>
            {
                let drained = (fraction_or(self.settle, 0.0)
                    - delta_secs / REFRESH_SETTLE_DURATION_SECS)
                    .max(0.0);
                self.settle = drained;
                self.position_value = drained * REFRESH_REST_POSITION_VALUE;
                if drained <= 0.0 {
                    self.position_value = 0.0;
                }
            }
            Md3RefreshPhase::Idle => {}
        }
    }

    /// Snaps every running transition to its end state for Reduced Motion.
    ///
    /// The spin angle and circular phases are frozen (not reset).
    fn finish_transitions_for_reduced_motion(&mut self) {
        match self.phase {
            Md3RefreshPhase::Snap => {
                self.phase = Md3RefreshPhase::Refreshing;
                self.snap_elapsed_secs = REFRESH_SNAP_DURATION_SECS;
                self.position_value = REFRESH_REST_POSITION_VALUE;
                self.settle = 1.0;
                self.scale_factor = 1.0;
            }
            Md3RefreshPhase::Done => {
                self.phase = Md3RefreshPhase::Idle;
                self.done_elapsed_secs = REFRESH_DONE_DURATION_SECS;
                self.settle = 0.0;
                self.scale_factor = 0.0;
                self.position_value = 0.0;
                self.refreshing = false;
            }
            Md3RefreshPhase::Cancelled => {
                self.phase = Md3RefreshPhase::Idle;
                self.cancel_elapsed_secs = REFRESH_CANCEL_DURATION_SECS;
                self.settle = 0.0;
                self.position_value = 0.0;
            }
            Md3RefreshPhase::Refreshing => {
                self.settle = 1.0;
                self.scale_factor = 1.0;
                self.position_value = REFRESH_REST_POSITION_VALUE;
            }
            Md3RefreshPhase::Idle if self.refreshing => {
                self.settle = 1.0;
                self.scale_factor = 1.0;
                self.position_value = REFRESH_REST_POSITION_VALUE;
            }
            Md3RefreshPhase::Idle
                if self.pull_distance_dp <= 0.0 && fraction_or(self.settle, 0.0) > 0.0 =>
            {
                self.settle = 0.0;
                self.position_value = 0.0;
            }
            Md3RefreshPhase::Drag | Md3RefreshPhase::Idle => {}
        }
    }

    /// Advances the circular sweep (1333 ms) and revolution (2222 ms) phases
    /// and the derived ring angle by `delta_secs`.
    fn advance_spin(&mut self, delta_secs: f32) {
        if !delta_secs.is_finite() || delta_secs <= 0.0 {
            return;
        }
        let rotation = if self.spin_radians.is_finite() {
            (self.spin_radians / TAU).rem_euclid(1.0)
        } else {
            fraction_or(self.circular_rotation, 0.0)
        };
        let next_rotation = rotation + delta_secs / REFRESH_CIRCULAR_ROTATION_SECS;
        self.circular_rotation = next_rotation.rem_euclid(1.0);
        let phase = fraction_or(self.circular_phase, 0.0);
        self.circular_phase =
            (phase + delta_secs / REFRESH_CIRCULAR_SWEEP_DURATION_SECS).rem_euclid(1.0);
        self.spin_radians = self.circular_rotation * TAU;
    }

    /// Resolves the refresh surface fill role.
    #[must_use]
    pub const fn container_color(scheme: &Md3ColorScheme) -> Color {
        scheme.surface
    }

    /// Resolves the ring role.
    #[must_use]
    pub const fn ring_color(scheme: &Md3ColorScheme) -> Color {
        scheme.primary
    }

    /// Returns the surface token.
    #[must_use]
    pub const fn container_token() -> SemanticToken {
        SemanticToken::Surface
    }

    /// Returns the ring token.
    #[must_use]
    pub const fn ring_token() -> SemanticToken {
        SemanticToken::Primary
    }
}
