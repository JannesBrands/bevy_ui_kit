//! Hover elevation transition.

use crate::foundations::motion::sample_cubic;
use bevy::ecs::component::Component;
use bevy_ui_foundation::numeric::non_negative_or;

/// Duration of the hover elevation transition in seconds.
///
/// Flutter's `Material` animates elevation changes with
/// `kThemeChangeDuration` (200 ms) through `AnimatedPhysicalModel`;
/// [`Md3ElevationTransition`] mirrors that for the hover raise.
pub const HOVER_ELEVATION_TRANSITION_SECS: f32 = 0.2;

/// Easing curve of Flutter's elevation animation, `Curves.fastOutSlowIn`.
///
/// `Material` wraps every elevation change in `AnimatedPhysicalModel` /
/// `_MaterialInterior` with `curve: Curves.fastOutSlowIn` and
/// `duration: kThemeChangeDuration`, i.e. the cubic
/// `cubic-bezier(0.4, 0.0, 0.2, 1.0)`. The M3 easing tokens do not include this
/// Flutter curve, so [`Md3ElevationTransition`] samples it directly (single
/// source: [`FAST_OUT_SLOW_IN`](crate::foundations::motion::FAST_OUT_SLOW_IN)).
pub const HOVER_ELEVATION_EASING: [f32; 4] = crate::foundations::motion::FAST_OUT_SLOW_IN;

/// Smooths a hover-driven `ThemeElevation` change over
/// [`HOVER_ELEVATION_TRANSITION_SECS`].
///
/// `update_md3_ripple_materials_system` inserts this component the first
/// time a hover raises or lowers an action surface and then interpolates the
/// shadow in `dp` space. A pre-existing transition is retargeted from its
/// current position, so quickly entering and leaving a widget never snaps.
/// Reduced Motion settles every transition immediately.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct Md3ElevationTransition {
    /// Elevation at the start of the current transition, in `dp`.
    pub from_dp: f32,
    /// Elevation the transition is heading to, in `dp`.
    pub to_dp: f32,
    /// Seconds elapsed in the current transition.
    pub elapsed_secs: f32,
    /// Total duration in seconds; `0.0` settles instantly.
    pub duration_secs: f32,
}

impl Md3ElevationTransition {
    /// Starts a transition from `from_dp` to `to_dp`.
    #[must_use]
    pub fn new(from_dp: f32, to_dp: f32, duration_secs: f32) -> Self {
        let mut transition = Self::default();
        transition.retarget(from_dp, to_dp, duration_secs);
        transition
    }

    /// Restarts the transition at `from_dp` towards `to_dp`.
    ///
    /// Negative or non-finite durations collapse to an instant jump, which is
    /// how Reduced Motion is expressed.
    pub const fn retarget(&mut self, from_dp: f32, to_dp: f32, duration_secs: f32) {
        self.from_dp = non_negative_or(from_dp, 0.0);
        self.to_dp = non_negative_or(to_dp, 0.0);
        self.elapsed_secs = 0.0;
        self.duration_secs = if duration_secs.is_finite() {
            duration_secs.max(0.0)
        } else {
            0.0
        };
    }

    /// Advances the transition by `delta_secs` and returns the current `dp`.
    ///
    /// Non-finite or non-positive deltas leave the transition untouched,
    /// matching the crate's deterministic zero-length-frame contract.
    pub fn advance(&mut self, delta_secs: f32) -> f32 {
        if delta_secs.is_finite() && delta_secs > 0.0 && self.duration_secs > 0.0 {
            self.elapsed_secs = (self.elapsed_secs + delta_secs).min(self.duration_secs);
        }
        self.current_dp()
    }

    /// Returns the normalised progress in `0.0..=1.0` before easing.
    #[must_use]
    pub const fn progress(&self) -> f32 {
        if self.duration_secs <= 0.0 {
            return 1.0;
        }
        (self.elapsed_secs / self.duration_secs).clamp(0.0, 1.0)
    }

    /// Returns the eased elevation in `dp`.
    ///
    /// Flutter animates the elevation change with `Curves.fastOutSlowIn`
    /// (`material.dart` › `AnimatedPhysicalModel` / `_MaterialInterior`), so the
    /// transition samples [`HOVER_ELEVATION_EASING`] instead of an M3 easing
    /// token.
    #[must_use]
    pub fn current_dp(&self) -> f32 {
        let eased = sample_cubic(HOVER_ELEVATION_EASING, self.progress());
        (self.to_dp - self.from_dp).mul_add(eased, self.from_dp)
    }

    /// Returns `true` while the elevation is still changing.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.duration_secs > 0.0
            && self.elapsed_secs < self.duration_secs
            && (self.to_dp - self.from_dp).abs() > f32::EPSILON
    }
}
