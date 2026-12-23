//! Options for persistent-header slivers.
//!
//! Mirrors Flutter's `OverScrollHeaderStretchConfiguration`,
//! `FloatingHeaderSnapConfiguration`,
//! `PersistentHeaderShowOnScreenConfiguration` and the delegate
//! `shouldRebuild` hook
//! (`rendering/sliver_persistent_header.dart:25-112,487-505`).
//!
//! Split from `sliver_persistent_header` to keep both modules under
//! the workspace file limit (SCROLL-02).

use super::sliver::sane_extent;
use crate::motion::EasingCurve;
use crate::numeric::non_negative_or;
use std::fmt;
use std::sync::Arc;

/// Flutter's default `stretchTriggerOffset` in logical pixels
/// (`OverScrollHeaderStretchConfiguration`,
/// `rendering/sliver_persistent_header.dart:43`).
pub const DEFAULT_STRETCH_TRIGGER_OFFSET_PX: f32 = 100.0;

/// Default snap animation duration in seconds (Flutter
/// `FloatingHeaderSnapConfiguration.duration = 300 ms`,
/// `rendering/sliver_persistent_header.dart:492`).
pub const DEFAULT_SNAP_DURATION_SECS: f32 = 0.3;

/// Overscroll stretch configuration for a persistent header
/// (Flutter `OverScrollHeaderStretchConfiguration`,
/// `rendering/sliver_persistent_header.dart:36-46`).
///
/// When present on a [`super::SliverSection::PersistentHeader`],
/// leading overscroll (a negative scroll offset while bouncing)
/// stretches the header child by the overscroll distance, and
/// `on_stretch_trigger` fires once when the distance crosses
/// `stretch_trigger_offset` upward (Flutter's `layoutChild`
/// crossing check, `:255-260`).
#[derive(Clone)]
pub struct OverScrollHeaderStretchConfiguration {
    /// Overscroll distance in logical pixels required to fire the
    /// trigger callback (Flutter default `100.0`).
    pub stretch_trigger_offset: f32,
    /// Callback fired when the stretch offset crosses the trigger
    /// threshold (`onStretchTrigger` in Flutter).
    pub on_stretch_trigger: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl fmt::Debug for OverScrollHeaderStretchConfiguration {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OverScrollHeaderStretchConfiguration")
            .field("stretch_trigger_offset", &self.stretch_trigger_offset)
            .field("has_on_stretch_trigger", &self.on_stretch_trigger.is_some())
            .finish()
    }
}

impl Default for OverScrollHeaderStretchConfiguration {
    fn default() -> Self {
        Self::new()
    }
}

impl OverScrollHeaderStretchConfiguration {
    /// Creates a configuration with Flutter's default
    /// `stretchTriggerOffset` (`100.0`) and no callback.
    #[must_use]
    pub fn new() -> Self {
        Self {
            stretch_trigger_offset: DEFAULT_STRETCH_TRIGGER_OFFSET_PX,
            on_stretch_trigger: None,
        }
    }

    /// Creates a configuration with a custom trigger offset (still
    /// without a callback).
    #[must_use]
    pub fn with_trigger_offset(stretch_trigger_offset: f32) -> Self {
        Self {
            stretch_trigger_offset,
            on_stretch_trigger: None,
        }
    }

    /// Sets the trigger callback builder-style.
    #[must_use]
    pub fn with_on_stretch_trigger(mut self, trigger: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_stretch_trigger = Some(Arc::new(trigger));
        self
    }

    /// Sanitised trigger offset: non-finite values read as the
    /// default (`100.0`), negatives read as `0.0` (fire at the
    /// first overscroll).
    #[must_use]
    pub const fn sanitized_trigger_offset(&self) -> f32 {
        non_negative_or(
            self.stretch_trigger_offset,
            DEFAULT_STRETCH_TRIGGER_OFFSET_PX,
        )
    }

    /// Whether a stretch transition `previous -> current` crosses the
    /// trigger threshold upward, and a callback is installed.
    ///
    /// This is Flutter's `stretchOffset >= offset &&
    /// _lastStretchOffset <= offset` check
    /// (`sliver_persistent_header.dart:255-259`).
    #[must_use]
    pub fn crosses_trigger(&self, previous_stretch_px: f32, current_stretch_px: f32) -> bool {
        if self.on_stretch_trigger.is_none() {
            return false;
        }
        let trigger = self.sanitized_trigger_offset();
        current_stretch_px >= trigger && previous_stretch_px <= trigger
    }

    /// Invokes the installed trigger callback, if any.
    pub fn fire_trigger(&self) {
        if let Some(trigger) = &self.on_stretch_trigger {
            trigger();
        }
    }
}

/// Floating-header snap configuration (Flutter
/// `FloatingHeaderSnapConfiguration`,
/// `rendering/sliver_persistent_header.dart:487-498`).
///
/// Only used by floating headers (`floating == true`); when a
/// scroll stops, a partially revealed header animates its effective
/// scroll offset to `0.0` (revealing direction) or `maxExtent`
/// (hiding direction) with this curve and duration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloatingHeaderSnapConfiguration {
    /// Snap curve (Flutter default `Curves.ease`).
    pub curve: EasingCurve,
    /// Snap duration in seconds (Flutter default `300 ms`).
    pub duration_secs: f32,
}

impl Default for FloatingHeaderSnapConfiguration {
    fn default() -> Self {
        Self::new()
    }
}

impl FloatingHeaderSnapConfiguration {
    /// Creates the Flutter default: `Curves.ease` over `300 ms`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            curve: EasingCurve::Ease,
            duration_secs: DEFAULT_SNAP_DURATION_SECS,
        }
    }

    /// Sets the snap duration in seconds (builder-style).
    #[must_use]
    pub const fn with_duration_secs(mut self, duration_secs: f32) -> Self {
        self.duration_secs = duration_secs;
        self
    }

    /// Sets the snap curve (builder-style).
    #[must_use]
    pub const fn with_curve(mut self, curve: EasingCurve) -> Self {
        self.curve = curve;
        self
    }

    /// Sanitised duration: non-finite or negative values read as the
    /// default (`0.3 s`); zero is preserved as an immediate snap.
    #[must_use]
    pub const fn sanitized_duration_secs(self) -> f32 {
        if self.duration_secs.is_finite() && self.duration_secs >= 0.0 {
            self.duration_secs
        } else {
            DEFAULT_SNAP_DURATION_SECS
        }
    }
}

/// How a floating header reacts to a show-on-screen request
/// (Flutter `PersistentHeaderShowOnScreenConfiguration`,
/// `rendering/sliver_persistent_header.dart:49-110`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PersistentHeaderShowOnScreenConfiguration {
    /// Smallest extent the header may expand to beyond its current
    /// child extent (Flutter default `-infinity`).
    pub min_show_on_screen_extent: f32,
    /// Largest extent the header may expand to (Flutter default
    /// `infinity`).
    pub max_show_on_screen_extent: f32,
}

impl Default for PersistentHeaderShowOnScreenConfiguration {
    fn default() -> Self {
        Self::new()
    }
}

impl PersistentHeaderShowOnScreenConfiguration {
    /// Creates the Flutter default (unbounded expansion range).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            min_show_on_screen_extent: f32::NEG_INFINITY,
            max_show_on_screen_extent: f32::INFINITY,
        }
    }

    /// Creates a configuration with explicit expansion bounds.
    ///
    /// Flutter asserts `min <= max`
    /// (`sliver_persistent_header.dart:66`); the port normalises the
    /// pair instead (swaps inverted finite bounds, drops `NaN` to the
    /// defaults).
    #[must_use]
    pub fn with_bounds(min_show_on_screen_extent: f32, max_show_on_screen_extent: f32) -> Self {
        let min = if min_show_on_screen_extent.is_nan() {
            f32::NEG_INFINITY
        } else {
            min_show_on_screen_extent
        };
        let max = if max_show_on_screen_extent.is_nan() {
            f32::INFINITY
        } else {
            max_show_on_screen_extent
        };
        if min <= max {
            Self {
                min_show_on_screen_extent: min,
                max_show_on_screen_extent: max,
            }
        } else {
            Self {
                min_show_on_screen_extent: max,
                max_show_on_screen_extent: min,
            }
        }
    }

    /// Resolves the target child extent for a show-on-screen request
    /// naming a target child-offset extent (Flutter's `showOnScreen`
    /// clamp chain, `sliver_persistent_header.dart:733-750`):
    ///
    /// 1. clamp the requested extent to the configured
    ///    `min`/`max` expansion bounds;
    /// 2. clamp the result back to `child_extent..=max(child_extent,
    ///    max_extent)` (contracting is never allowed, and a
    ///    stretched header can already exceed `max_extent`).
    #[must_use]
    pub fn resolve_expand_extent(
        &self,
        child_extent_px: f32,
        requested_extent_px: f32,
        max_extent_px: f32,
    ) -> f32 {
        let child_extent = sane_extent(child_extent_px);
        let max_extent = sane_extent(max_extent_px);
        let requested = sane_extent(requested_extent_px);
        let min_bound = if self.min_show_on_screen_extent.is_nan() {
            f32::NEG_INFINITY
        } else {
            self.min_show_on_screen_extent
        };
        let max_bound = if self.max_show_on_screen_extent.is_nan() {
            f32::INFINITY
        } else {
            self.max_show_on_screen_extent
        };
        let (low, high) = if min_bound <= max_bound {
            (min_bound, max_bound)
        } else {
            (max_bound, min_bound)
        };
        let effective_max = max_extent.max(child_extent);
        requested
            .clamp(low, high)
            .clamp(child_extent, effective_max)
    }

    /// Resolves the target effective scroll offset for a
    /// show-on-screen expansion.
    ///
    /// Returns `None` when the request does not expand the child
    /// (`resolve_expand_extent` returns no larger extent than the
    /// current child). Flutter's target is
    /// `maxExtent - targetExtent` (`sliver_persistent_header.dart:754`).
    #[must_use]
    pub fn target_scroll_offset(
        &self,
        child_extent_px: f32,
        requested_extent_px: f32,
        max_extent_px: f32,
    ) -> Option<f32> {
        let child_extent = sane_extent(child_extent_px);
        let target_extent =
            self.resolve_expand_extent(child_extent, requested_extent_px, max_extent_px);
        if target_extent <= child_extent {
            return None;
        }
        Some(sane_extent(max_extent_px) - target_extent)
    }
}

/// The build-factory inputs Flutter passes to
/// `SliverPersistentHeaderDelegate.build`
/// (`rendering/sliver_persistent_header.dart:29-45`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SliverHeaderBuildInputs {
    /// Distance shrunk from `maxExtent` towards `minExtent`.
    pub shrink_offset_px: f32,
    /// Whether following content paints beneath this header.
    pub overlaps_content: bool,
}

/// Delegate `shouldRebuild` predicate.
///
/// Mirrors Flutter's `SliverPersistentHeaderDelegate.shouldRebuild`
/// (`rendering/sliver_persistent_header.dart:104-112`): receives the
/// previous and next build inputs; returning `true` rebuilds (or, for
/// an unchanged pair, requests a rebuild for a host-changed delegate).
pub type SliverHeaderShouldRebuildFn =
    dyn Fn(SliverHeaderBuildInputs, SliverHeaderBuildInputs) -> bool + Send + Sync;

/// Options for a [`super::SliverSection::PersistentHeader`] section
/// (SCROLL-02): optional stretch/snap/show-on-screen configuration
/// plus the rebuild hook.
#[derive(Clone, Default)]
pub struct SliverHeaderOptions {
    /// Overscroll stretch configuration
    /// (`OverScrollHeaderStretchConfiguration`).
    pub stretch: Option<OverScrollHeaderStretchConfiguration>,
    /// Floating snap configuration (`FloatingHeaderSnapConfiguration`).
    pub snap: Option<FloatingHeaderSnapConfiguration>,
    /// Show-on-screen expansion configuration
    /// (`PersistentHeaderShowOnScreenConfiguration`).
    pub show_on_screen: Option<PersistentHeaderShowOnScreenConfiguration>,
    /// Rebuild predicate (delegate `shouldRebuild`).
    pub should_rebuild: Option<Arc<SliverHeaderShouldRebuildFn>>,
}

impl fmt::Debug for SliverHeaderOptions {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SliverHeaderOptions")
            .field("stretch", &self.stretch)
            .field("snap", &self.snap)
            .field("show_on_screen", &self.show_on_screen)
            .field("has_should_rebuild", &self.should_rebuild.is_some())
            .finish()
    }
}

impl SliverHeaderOptions {
    /// Creates empty options (no stretch, snap, show-on-screen or
    /// rebuild predicate — the legacy one-shot header behaviour).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the stretch configuration.
    #[must_use]
    pub fn with_stretch(mut self, stretch: OverScrollHeaderStretchConfiguration) -> Self {
        self.stretch = Some(stretch);
        self
    }

    /// Sets the snap configuration.
    #[must_use]
    pub const fn with_snap(mut self, snap: FloatingHeaderSnapConfiguration) -> Self {
        self.snap = Some(snap);
        self
    }

    /// Sets the show-on-screen configuration.
    #[must_use]
    pub const fn with_show_on_screen(
        mut self,
        show_on_screen: PersistentHeaderShowOnScreenConfiguration,
    ) -> Self {
        self.show_on_screen = Some(show_on_screen);
        self
    }

    /// Sets the rebuild predicate.
    #[must_use]
    pub fn with_should_rebuild(
        mut self,
        should_rebuild: impl Fn(SliverHeaderBuildInputs, SliverHeaderBuildInputs) -> bool
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.should_rebuild = Some(Arc::new(should_rebuild));
        self
    }
}

/// Checks whether `config` crosses its trigger threshold and fires
/// it; returns the new previous-stretch bookkeeping value.
///
/// Shared by the pure protocol tests and the viewport sync so the
/// crossing rule has one implementation.
#[must_use]
pub fn advance_stretch_trigger(
    config: &OverScrollHeaderStretchConfiguration,
    previous_stretch_px: f32,
    current_stretch_px: f32,
) -> f32 {
    if config.crosses_trigger(previous_stretch_px, current_stretch_px) {
        config.fire_trigger();
    }
    current_stretch_px
}
