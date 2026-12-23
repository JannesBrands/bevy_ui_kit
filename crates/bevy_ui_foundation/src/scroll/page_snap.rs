//! PageView-style snapping configuration and ballistic step.

use super::constants::SCROLL_MOMENTUM_TOTAL_DT_CAP_SECS;
use super::constants::SCROLL_OFFSET_EPSILON;
use super::physics_primitives::Tolerance;
use super::simulations::ScrollSpringDescription;
use super::simulations::ScrollSpringSimulation;
use bevy::ecs::component::Component;

/// Sanitizes a `max_scroll` input (FND-06): `NaN`/`-∞` read as "no
/// scroll range" (`0.0`), negative values clamp to `0.0`, and `+∞`
/// stays unbounded. Single source of truth shared by
/// [`PageSnap::offset_for_page`] and the ballistic step, so every
/// downstream `clamp(0.0, max_scroll)` has finite-or-`+∞` bounds and
/// can never panic on a `NaN` bound.
fn sanitized_max_scroll(max_scroll: f32) -> f32 {
    if max_scroll.is_nan() || max_scroll == f32::NEG_INFINITY {
        0.0
    } else {
        max_scroll.max(0.0)
    }
}

/// Page snapping configuration for a scroll view (Flutter `PageView` /
/// `PageScrollPhysics`).
///
/// Attach it with [`super::view::ScrollView::page_snap`] or
/// [`super::virtual_list::VirtualListView::page_snap`].
///
/// The moment the scroll activity ends (a fling velocity is reported, or the
/// offset stops changing between frames) a [`ScrollSpringSimulation`] with
/// Flutter's default spring carries the view to the velocity-biased target
/// page — `PageScrollPhysics.createBallisticSimulation` logic, with no idle
/// timer.
///
/// [`crate::motion::UiMotionConfig::reduced_motion`] snaps immediately.
///
/// A page extent of `0.0` derives the page size from the measured viewport
/// multiplied by [`Self::viewport_fraction`], matching `PageController`'s
/// default `viewportFraction: 1.0`.
///
/// A viewport resize preserves the *page* (recomputed from the cached page
/// under the new extent), matching `_PagePosition.applyViewportDimension`
/// (`widgets/page_view.dart:471-498`; SCROLL-12/WP-4).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct PageSnap {
    /// Explicit page extent in logical pixels; `0.0` derives it from the viewport.
    pub page_extent_px: f32,
    /// Fraction of the viewport each page occupies (Flutter `viewportFraction`).
    pub viewport_fraction: f32,
    /// Whether ballistic snapping is active (Flutter `pageSnapping`).
    pub enabled: bool,
    /// Seconds since the last user movement.
    pub idle_secs: f32,
    /// Last observed scroll offset, used to detect user movement.
    pub last_offset: f32,
    /// Start offset of the running snap animation.
    anim_from: f32,
    /// Target offset of the running snap animation.
    anim_target: Option<f32>,
    /// Elapsed time of the running snap animation.
    anim_elapsed: f32,
    /// Initial velocity the running snap spring started with.
    anim_velocity: f32,
    /// Pending initial page applied once the viewport extent is measured.
    pub(super) initial_page: Option<f32>,
    /// Viewport main extent seen by the previous [`Self::step`] call
    /// (`applyViewportDimension`'s old dimension, SCROLL-12/WP-4).
    /// `0.0` until the first measured step.
    last_viewport_main: f32,
    /// Page (fractional) last computed against
    /// [`Self::last_viewport_main`] (`_PagePosition._cachedPage`,
    /// `widgets/page_view.dart:351-354`): when the viewport changes,
    /// the offset is re-derived from this page under the new extent
    /// instead of keeping the old pixel offset (which would drift
    /// to a different page — page 2 at 800 px rescaled to a 400 px
    /// viewport must stay page 2, not become page 4).
    cached_page: f32,
}

impl Default for PageSnap {
    fn default() -> Self {
        Self::from_viewport()
    }
}

impl PageSnap {
    /// Creates page snapping for an explicit page extent.
    #[must_use]
    pub const fn new(page_extent_px: f32) -> Self {
        Self {
            page_extent_px,
            viewport_fraction: 1.0,
            enabled: true,
            idle_secs: 0.0,
            last_offset: 0.0,
            anim_from: 0.0,
            anim_target: None,
            anim_elapsed: 0.0,
            anim_velocity: 0.0,
            initial_page: None,
            last_viewport_main: 0.0,
            cached_page: 0.0,
        }
    }

    /// Creates page snapping that derives the page extent from the viewport.
    #[must_use]
    pub const fn from_viewport() -> Self {
        Self::new(0.0)
    }

    /// Sets a pending initial page, applied when the viewport extent is known.
    ///
    /// Mirrors `PageController.initialPage`: the first [`Self::step`] with a
    /// non-zero viewport jumps to `initial_page * resolved_page_extent`.
    #[must_use]
    pub const fn with_initial_page(mut self, page: f32) -> Self {
        self.initial_page = Some(page);
        self
    }

    /// Overrides the fraction of the viewport each page occupies.
    #[must_use]
    pub fn with_viewport_fraction(mut self, fraction: f32) -> Self {
        if fraction.is_finite() && fraction > 0.0 {
            self.viewport_fraction = fraction;
        }
        self
    }

    /// Enables or disables snapping without removing the component.
    #[must_use]
    pub const fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Resolves the page extent for a measured `viewport_main` extent.
    #[must_use]
    pub fn resolved_page_extent(&self, viewport_main: f32) -> f32 {
        if self.page_extent_px.is_finite() && self.page_extent_px > 0.0 {
            self.page_extent_px
        } else if viewport_main.is_finite() && viewport_main > 0.0 {
            viewport_main * self.viewport_fraction
        } else {
            0.0
        }
    }

    /// Leading offset of page 0 when a page is larger than the viewport
    /// (Flutter `_initialPageOffset`, `widgets/page_view.dart:399-402`;
    /// S-16).
    ///
    /// For `viewport_fraction > 1` the first page is centred in the
    /// viewport, so page 0 starts at
    /// `max(0, viewport·(fraction − 1)/2)` — written here as
    /// `max(0, (page_extent − viewport)/2)`, which is the same value
    /// for fraction-derived extents and generalizes to explicit page
    /// extents.
    ///
    /// Zero whenever a page fits inside the viewport.
    #[must_use]
    pub fn initial_page_offset(&self, viewport_main: f32) -> f32 {
        let extent = self.resolved_page_extent(viewport_main);
        if extent > 0.0 && viewport_main.is_finite() && viewport_main > 0.0 {
            ((extent - viewport_main) * 0.5).max(0.0)
        } else {
            0.0
        }
    }

    /// Current (fractional) page for `offset`
    /// (`getPageFromPixels`, `widgets/page_view.dart:404-414`): the
    /// initial page offset is subtracted (clamped at zero) before
    /// dividing by the page extent, so fraction `> 1` pages map back
    /// through [`Self::offset_for_page`] exactly.
    #[must_use]
    pub fn page_for_offset(&self, offset: f32, viewport_main: f32) -> f32 {
        let extent = self.resolved_page_extent(viewport_main);
        if extent > 0.0 && offset.is_finite() {
            (offset - self.initial_page_offset(viewport_main)).max(0.0) / extent
        } else {
            0.0
        }
    }

    /// Offset of `page`, clamped to `0.0..=max_scroll`
    /// (`getPixelsFromPage`, `widgets/page_view.dart:416-421`): the
    /// initial page offset is added (S-16). An infinite `max_scroll`
    /// is unbounded; `NaN`/`-∞` collapse to `0`.
    #[must_use]
    pub fn offset_for_page(&self, page: f32, viewport_main: f32, max_scroll: f32) -> f32 {
        let extent = self.resolved_page_extent(viewport_main);
        if extent <= 0.0 || !page.is_finite() {
            return 0.0;
        }
        let max = sanitized_max_scroll(max_scroll);
        page.mul_add(extent, self.initial_page_offset(viewport_main))
            .clamp(0.0, max)
    }

    /// Whether an out-of-range activity moving *away* from the range
    /// must be left to the parent (bouncing/clamping) ballistics
    /// instead of page snapping (`PageScrollPhysics.createBallisticSimulation`,
    /// `widgets/page_view.dart:617-635`; S-16).
    ///
    /// At (or beyond) the leading edge with non-positive velocity, or
    /// at (or beyond) the trailing edge with non-negative velocity,
    /// Flutter defers to `super.createBallisticSimulation`; the sync
    /// pass mirrors that by advancing the view's own ballistic
    /// simulation and skipping the snap for that frame.
    #[must_use]
    pub fn defers_to_parent_ballistics(&self, offset: f32, max_scroll: f32, velocity: f32) -> bool {
        self.enabled
            && offset.is_finite()
            && velocity.is_finite()
            && ((velocity <= 0.0 && offset <= 0.0)
                || (velocity >= 0.0 && max_scroll.is_finite() && offset >= max_scroll))
    }

    /// Offset of the page boundary nearest to `offset`.
    #[must_use]
    pub fn nearest_page_offset(&self, offset: f32, viewport_main: f32, max_scroll: f32) -> f32 {
        let page = self.page_for_offset(offset, viewport_main).round();
        self.offset_for_page(page, viewport_main, max_scroll)
    }

    /// Offset of the next page, relative to `offset`.
    #[must_use]
    pub fn next_page_offset(&self, offset: f32, viewport_main: f32, max_scroll: f32) -> f32 {
        let page = self.page_for_offset(offset, viewport_main).floor() + 1.0;
        self.offset_for_page(page, viewport_main, max_scroll)
    }

    /// Offset of the previous page, relative to `offset`.
    #[must_use]
    pub fn previous_page_offset(&self, offset: f32, viewport_main: f32, max_scroll: f32) -> f32 {
        let page = self.page_for_offset(offset, viewport_main).ceil() - 1.0;
        self.offset_for_page(page, viewport_main, max_scroll)
    }

    /// Velocity-biased target page offset for an activity that ended at
    /// `offset` moving with `velocity`
    /// (`PageScrollPhysics._getTargetPixels`, `widgets/page_view.dart:606-614`).
    ///
    /// The fractional page is biased by half a page in the fling direction
    /// (beyond Flutter's tolerance velocity of `20 px/s` at DPR `1.0`) and
    /// then rounded.
    ///
    /// A forward fling from page `0.33` targets page `1`, a backward fling
    /// from page `0.67` targets page `0`, while a stationary release targets
    /// the nearest page.
    #[must_use]
    pub fn ballistic_target_offset(
        &self,
        offset: f32,
        viewport_main: f32,
        max_scroll: f32,
        velocity: f32,
    ) -> f32 {
        self.ballistic_target_offset_with_tolerance(
            offset,
            viewport_main,
            max_scroll,
            velocity,
            Tolerance::for_dpr(1.0),
        )
    }

    /// [`Self::ballistic_target_offset`] against an explicit tolerance:
    /// the half-page bias applies beyond `tolerance.velocity` (at DPR 3
    /// that is `≈6.7 px/s`, so gentler flings already bias; S-02).
    #[must_use]
    pub fn ballistic_target_offset_with_tolerance(
        &self,
        offset: f32,
        viewport_main: f32,
        max_scroll: f32,
        velocity: f32,
        tolerance: Tolerance,
    ) -> f32 {
        let mut page = self.page_for_offset(offset, viewport_main);
        if velocity.is_finite() && velocity < -tolerance.velocity {
            page -= 0.5;
        } else if velocity.is_finite() && velocity > tolerance.velocity {
            page += 0.5;
        }
        self.offset_for_page(page.round(), viewport_main, max_scroll)
    }

    /// Advances the ballistic snap (velocity unknown, treated as a
    /// stationary release) and returns the offset to apply.
    ///
    /// Prefer [`Self::step_with_velocity`] when the ending velocity is
    /// known. With no velocity, the snap starts on the first frame whose
    /// offset did not change since the previous frame (the activity has
    /// ended) — immediately, with no idle delay.
    #[must_use]
    pub fn step(
        &mut self,
        dt_secs: f32,
        offset: f32,
        viewport_main: f32,
        max_scroll: f32,
        reduced_motion: bool,
    ) -> f32 {
        self.step_with_velocity(
            dt_secs,
            offset,
            viewport_main,
            max_scroll,
            0.0,
            reduced_motion,
        )
    }

    /// Advances the ballistic snap for an activity that ended at `offset`
    /// with main-axis `velocity`, and returns the offset to apply.
    ///
    /// The snap spring starts in the very call that reports the activity
    /// end (a fling velocity beyond tolerance, or the first frame with an
    /// unchanged offset) and is already advanced by `dt_secs`, so the
    /// offset is moving within the first frame.
    ///
    /// Flutter creates its `ScrollSpringSimulation` in
    /// `createBallisticSimulation` on activity end, with no timer. A
    /// still-dragging offset (changed this frame, no fling reported) only
    /// records the movement.
    #[must_use]
    pub fn step_with_velocity(
        &mut self,
        dt_secs: f32,
        offset: f32,
        viewport_main: f32,
        max_scroll: f32,
        velocity: f32,
        reduced_motion: bool,
    ) -> f32 {
        self.step_with_velocity_and_tolerance(
            dt_secs,
            offset,
            viewport_main,
            max_scroll,
            velocity,
            Tolerance::for_dpr(1.0),
            reduced_motion,
        )
    }

    /// Early exits of [`Self::step_with_velocity_and_tolerance`]
    /// (extracted): the disabled/unmeasured passes, the pending
    /// initial page, and the viewport-resize correction. Returns
    /// `Some(offset)` when the step ends here; `None` falls through
    /// to the ballistic snap with the resize baseline refreshed.
    fn early_step_return(
        &mut self,
        offset: f32,
        viewport_main: f32,
        max_scroll: f32,
        extent: f32,
    ) -> Option<f32> {
        if !self.enabled {
            self.anim_target = None;
            self.last_offset = offset;
            // Keep the resize baseline fresh while disabled so
            // re-enabling does not "correct" against a stale viewport.
            if viewport_main.is_finite() && viewport_main > 0.0 {
                self.last_viewport_main = viewport_main;
                self.cached_page = self.page_for_offset(offset, viewport_main);
            }
            return Some(offset);
        }
        if extent <= 0.0 || max_scroll <= 0.0 {
            // Zero/unmeasured viewport (or no scroll range): cache the
            // page against the last known viewport so a later resize
            // to a non-zero viewport recovers it (Flutter caches the
            // page when the new dimension is zero,
            // `widgets/page_view.dart:482-491`; SCROLL-12/WP-4).
            if extent <= 0.0 && self.last_viewport_main > 0.0 {
                self.cached_page = self.page_for_offset(offset, self.last_viewport_main);
            }
            if viewport_main.is_finite() && viewport_main > 0.0 {
                self.last_viewport_main = viewport_main;
                self.cached_page = self.page_for_offset(offset, viewport_main);
            }
            self.anim_target = None;
            self.last_offset = offset;
            return Some(offset);
        }

        // `PageController.initialPage`: applied once the viewport is measured.
        if let Some(page) = self.initial_page.take() {
            let target = self.offset_for_page(page, viewport_main, max_scroll);
            self.cached_page = page;
            self.last_viewport_main = viewport_main;
            self.last_offset = target;
            self.idle_secs = 0.0;
            self.anim_target = None;
            return Some(target);
        }

        // Viewport resize (`_PagePosition.applyViewportDimension`,
        // `widgets/page_view.dart:471-498`; SCROLL-12/WP-4): the page
        // is preserved, not the pixel offset. Recompute the page from
        // the incoming offset under the *old* viewport, then correct
        // the offset to that page under the new viewport and return
        // it immediately (any running snap spring is superseded —
        // Flutter's `correctPixels` likewise jumps).
        if self.last_viewport_main > 0.0
            && viewport_main.is_finite()
            && (viewport_main - self.last_viewport_main).abs() > SCROLL_OFFSET_EPSILON
        {
            let page = self.page_for_offset(offset, self.last_viewport_main);
            let corrected = self.offset_for_page(page, viewport_main, max_scroll);
            self.cached_page = page;
            self.last_viewport_main = viewport_main;
            self.anim_target = None;
            self.anim_elapsed = 0.0;
            self.anim_velocity = 0.0;
            self.idle_secs = 0.0;
            self.last_offset = corrected;
            return Some(corrected);
        }
        self.last_viewport_main = viewport_main;
        self.cached_page = self.page_for_offset(offset, viewport_main);
        None
    }

    /// [`Self::step_with_velocity`] against an explicit tolerance (the
    /// sync pass threads the view's DPR tolerance through, S-02): the
    /// fling gate, the half-page bias, and the snap spring's done check
    /// all use `tolerance` instead of the DPR-1 defaults.
    #[must_use]
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors step_with_velocity's parameter shape plus the tolerance the sync pass threads through"
    )]
    pub fn step_with_velocity_and_tolerance(
        &mut self,
        dt_secs: f32,
        offset: f32,
        viewport_main: f32,
        max_scroll: f32,
        velocity: f32,
        tolerance: Tolerance,
        reduced_motion: bool,
    ) -> f32 {
        // Integrate up to the shared total cap instead of discarding
        // everything past 0.25 s (S-26); the snap spring is analytic,
        // so feeding it the full elapsed time lands it exactly on the
        // substepped trajectory.
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(SCROLL_MOMENTUM_TOTAL_DT_CAP_SECS)
        } else {
            0.0
        };
        let extent = self.resolved_page_extent(viewport_main);
        let max_scroll = sanitized_max_scroll(max_scroll);
        if let Some(early) = self.early_step_return(offset, viewport_main, max_scroll, extent) {
            return early;
        }

        // Out-of-range moving away from the range: skip the snap and
        // let the (parent) ballistics rule (S-16). The sync pass
        // detects the same condition via
        // [`Self::defers_to_parent_ballistics`] and advances the
        // ballistic simulation instead of stopping momentum.
        if self.defers_to_parent_ballistics(offset, max_scroll, velocity) {
            self.anim_target = None;
            self.anim_elapsed = 0.0;
            self.anim_velocity = 0.0;
            self.idle_secs = 0.0;
            self.last_offset = offset;
            return offset;
        }

        // A jump that is not explained by our own animation means the user
        // scrolled again, which cancels the ballistic snap (Flutter's new
        // drag/scroll activity takes over the position).
        if self.anim_target.is_some() && (offset - self.last_offset).abs() > SCROLL_OFFSET_EPSILON {
            self.anim_target = None;
            self.idle_secs = 0.0;
        }

        if let Some(target) = self.anim_target {
            self.anim_elapsed += dt;
            if !reduced_motion
                && let Some(position) = self.snap_position(target, self.anim_elapsed, tolerance)
            {
                let next = position.clamp(0.0, max_scroll);
                self.last_offset = next;
                return next;
            }
            self.anim_target = None;
            self.anim_elapsed = 0.0;
            self.anim_velocity = 0.0;
            self.idle_secs = 0.0;
            self.last_offset = target;
            return target;
        }

        let moved = (offset - self.last_offset).abs() > SCROLL_OFFSET_EPSILON;
        self.last_offset = offset;
        if moved {
            self.idle_secs = 0.0;
        } else {
            self.idle_secs += dt;
        }

        // Activity end: an explicit fling velocity, or the first frame the
        // offset stopped changing. No idle timer either way — Flutter
        // creates the ballistic simulation synchronously on activity end.
        let fling_velocity = velocity.is_finite() && velocity.abs() > tolerance.velocity;
        if moved && !fling_velocity {
            return offset;
        }

        let target = self.ballistic_target_offset_with_tolerance(
            offset,
            viewport_main,
            max_scroll,
            if fling_velocity { velocity } else { 0.0 },
            tolerance,
        );
        if (target - offset).abs() <= SCROLL_OFFSET_EPSILON {
            self.idle_secs = 0.0;
            return offset;
        }
        if reduced_motion {
            self.last_offset = target;
            self.idle_secs = 0.0;
            return target;
        }

        self.anim_from = offset;
        self.anim_target = Some(target);
        self.anim_velocity = if fling_velocity { velocity } else { 0.0 };
        self.anim_elapsed = dt;
        self.idle_secs = 0.0;

        // Advance within the same call so the offset is already moving in
        // the first frame after the activity ended.
        if let Some(position) = self.snap_position(target, self.anim_elapsed, tolerance) {
            let next = position.clamp(0.0, max_scroll);
            self.last_offset = next;
            return next;
        }
        self.anim_target = None;
        self.anim_elapsed = 0.0;
        self.anim_velocity = 0.0;
        self.last_offset = target;
        target
    }

    /// Position of the running snap spring at `elapsed`, or `None` once the
    /// spring reports done (the caller then settles exactly on `target`).
    fn snap_position(&self, target: f32, elapsed: f32, tolerance: Tolerance) -> Option<f32> {
        let sim = ScrollSpringSimulation::new(
            ScrollSpringDescription::DEFAULT,
            self.anim_from,
            target,
            self.anim_velocity,
        )
        .with_tolerance(tolerance);
        (!sim.is_done_at(elapsed)).then(|| sim.position_at(elapsed))
    }

    /// Offset the running snap animation is heading to, if any.
    #[must_use]
    pub const fn snapping_target(&self) -> Option<f32> {
        self.anim_target
    }
}

#[cfg(test)]
mod tests {
    use super::PageSnap;
    use crate::scroll::Tolerance;

    #[test]
    fn page_snap_step_does_not_panic_on_nan_max_scroll() {
        let mut snap = PageSnap::from_viewport();
        let out = snap.step_with_velocity_and_tolerance(
            0.016,
            10.0,
            300.0,
            f32::NAN,
            1000.0,
            Tolerance::for_dpr(1.0),
            false,
        );
        assert!(out.is_finite());
        assert_eq!(out, 10.0);
        // `-∞` reads as "no scroll range" through the same helper.
        let mut snap = PageSnap::from_viewport();
        let out = snap.step_with_velocity_and_tolerance(
            0.016,
            10.0,
            300.0,
            f32::NEG_INFINITY,
            1000.0,
            Tolerance::for_dpr(1.0),
            false,
        );
        assert_eq!(out, 10.0);
        assert_eq!(snap.offset_for_page(2.0, 300.0, f32::NAN), 0.0);
        assert_eq!(snap.offset_for_page(2.0, 300.0, f32::NEG_INFINITY), 0.0);
        assert_eq!(snap.offset_for_page(2.0, 300.0, -5.0), 0.0);
    }
}
