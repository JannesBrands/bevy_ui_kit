//! Scroll-coupled collapse link (md-nav WP-11, NAV-05/08a/F2): the
//! design-system-agnostic half of a `SliverAppBar`-style header.
//!
//! [`CollapseLink`] sits on the header entity and names the scroll
//! entity whose [`bevy::ui::ScrollPosition`] drives it. [`sync_collapse_links_system`]
//! reads that offset (the canonical `bevy_ui` scroll truth the
//! [`super::sync::sync_scroll_views_system`] pass keeps in sync with
//! [`super::state::ScrollViewState`]) plus the state's ballistic
//! velocity when present, advances [`CollapseLink::step`], and writes
//! the resulting generic [`CollapseFraction`] back onto the header.
//! Design crates map the fraction onto their own layout (the MD3
//! adapter in `bevy_ui_material` feeds `Md3AppBarCollapse`); this
//! module never writes `Node` geometry itself.
//!
//! The fraction model is deliberately narrower than Flutter's sliver
//! protocol (there is no sliver viewport in Bevy) but follows its
//! shrink-offset geometry (md-nav WP-21-2, NAV-03): the link tracks a
//! shrink offset in dp internally — `0.0` fully expanded, the
//! collapse `range` (`expanded_dp - collapsed_dp`) fully collapsed
//! to `collapsed_dp`, negative values stretch past `expanded_dp`
//! under bouncing overscroll, and values past the range scroll the
//! header off (fraction `> 1.0`, height reaching `0.0`) unless
//! `pinned` stops it at the collapsed height. The pinned+
//! floating+bottom case keeps the bottom strip visible while the
//! toolbar portion shrinks away, mirroring Flutter's
//! `isPinnedWithOpacityFade` (`material/app_bar.dart:1369-1372`).
//! [`Self::toolbar_opacity`] / [`Self::bottom_opacity`] expose the
//! delegate's raw clamp formulas (`app_bar.dart:1371-1372,1416`);
//! design crates apply their own painting transform (Flutter's
//! `Interval(0.25, 1.0, fastOutSlowIn)` in `AppBar`, `:984-989`).
//! `expanded_dp`/`collapsed_dp` are total heights including any
//! `bottom_dp` strip; `toolbar_dp` is the toolbar portion inside
//! them (`toolbarHeight`). Full multi-sliver semantics are out of
//! scope.

use super::constants::SCROLL_OFFSET_EPSILON;
use super::physics::ScrollAxis;
use super::physics_primitives::Tolerance;
use super::state::ScrollViewState;
use crate::motion::{EasingCurve, UiMotionConfig};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::Time;
use bevy::ui::ScrollPosition;
use std::cmp::Ordering;

/// Default stretch overscroll range in logical pixels (Flutter's
/// `SliverAppBar.stretchTriggerOffset`, `material/app_bar.dart:1597`,
/// asserted `> 0.0` at `:1610`).
pub const DEFAULT_COLLAPSE_STRETCH_RANGE_DP: f32 = 100.0;

/// Snap tween duration in seconds (Flutter's
/// `FloatingHeaderSnapConfiguration.duration`, `300 ms` with
/// `Curves.ease`, `rendering/sliver_persistent_header.dart:491-492`).
pub const COLLAPSE_SNAP_DURATION_SECS: f32 = 0.3;

/// Generic collapse fraction written by [`sync_collapse_links_system`]
/// onto every [`CollapseLink`] header: `0.0` expanded, `1.0`
/// collapsed, negative when stretched past the expanded height.
///
/// Above `1.0` while an unpinned header scrolls off the viewport
/// (WP-21-2, NAV-03; `shrinkOffset / range` past the collapse range).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct CollapseFraction(pub f32);

impl CollapseFraction {
    /// Creates a fraction snapshot at `fraction`.
    #[must_use]
    pub const fn new(fraction: f32) -> Self {
        Self(fraction)
    }

    /// Returns the wrapped fraction.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

/// Scroll-coupled collapse configuration plus runtime state.
///
/// Flutter's `SliverAppBar` `pinned`/`floating`/`snap`/`stretch`
/// surface (`material/app_bar.dart:1591-1613`), reduced to the
/// fraction model described in the module docs.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "pinned/floating/snap/stretch mirror independent Flutter SliverAppBar properties"
)]
pub struct CollapseLink {
    /// Entity carrying the driving [`ScrollPosition`] (and usually a
    /// [`ScrollViewState`], whose ballistic velocity gates snapping).
    pub scroll: Entity,
    /// Height at fraction `0.0` in logical pixels (`expandedHeight`).
    pub expanded_dp: f32,
    /// Height at fraction `1.0` in logical pixels (`collapsedHeight`;
    /// Flutter asserts it is at least the toolbar height,
    /// `material/app_bar.dart:1612-1613` — the design-crate builders
    /// enforce that side, this generic link asserts the ordering
    /// `collapsed_dp <= expanded_dp`).
    pub collapsed_dp: f32,
    /// Declared pinning intent (see the module docs; the fraction
    /// math itself branches on `floating`).
    pub pinned: bool,
    /// Whether the fraction follows scroll *deltas* (Flutter
    /// `floating`: scrolling back up reveals the header in place)
    /// instead of the absolute offset.
    pub floating: bool,
    /// Whether a resting scroll snaps the fraction to `0.0`/`1.0`
    /// (Flutter `snap`, only meaningful with `floating`,
    /// `material/app_bar.dart:1609`).
    pub snap: bool,
    /// Whether negative (bouncing) offsets stretch the header past
    /// `expanded_dp` (Flutter `stretch`).
    pub stretch: bool,
    /// Overscroll distance in logical pixels that maps to the most
    /// negative fraction (`-stretch_range_dp / range`).
    pub stretch_range_dp: f32,
    /// Toolbar portion height inside `expanded_dp`/`collapsed_dp`
    /// (`toolbarHeight`, `material/app_bar.dart:1600`); defaults to
    /// `collapsed_dp` in [`Self::new`] (Flutter's small-sliver
    /// default, where the collapsed height *is* the toolbar height).
    pub toolbar_dp: f32,
    /// Bottom strip height inside the total heights
    /// (`AppBar.bottom`'s preferred height, `app_bar.dart:1416`);
    /// `0.0` for bottomless headers.
    pub bottom_dp: f32,
    /// Current shrink offset in dp, advanced by [`Self::step`]; the
    /// fraction is derived from it (`shrink / range`).
    shrink_dp: f32,
    /// Cached derived fraction (see [`Self::fraction`]).
    fraction: f32,
    /// Last observed scroll offset; `None` until the first step seeds
    /// the fraction from the absolute offset.
    last_offset: Option<f32>,
    /// Last non-epsilon scroll delta, the snap direction memory.
    last_delta: f32,
    /// Shrink offset the running snap tween started from.
    snap_from_dp: f32,
    /// Shrink target of the running snap tween; `None` when settled
    /// or moving.
    snap_target_dp: Option<f32>,
    /// Elapsed seconds of the running snap tween.
    snap_elapsed: f32,
}

impl CollapseLink {
    /// Creates a link from `scroll` between `expanded_dp` and
    /// `collapsed_dp` with Flutter's `SliverAppBar` defaults
    /// (`pinned`/`floating`/`snap`/`stretch` off,
    /// `material/app_bar.dart:1593-1597`) and the default stretch
    /// range of [`DEFAULT_COLLAPSE_STRETCH_RANGE_DP`].
    ///
    /// # Panics (debug builds)
    ///
    /// Panics when `collapsed_dp` exceeds `expanded_dp` or either
    /// extent is negative/non-finite — the generic analogue of
    /// Flutter's `collapsedHeight` asserts (`app_bar.dart:1612-1613`).
    #[must_use]
    pub fn new(scroll: Entity, expanded_dp: f32, collapsed_dp: f32) -> Self {
        debug_assert!(
            expanded_dp.is_finite()
                && collapsed_dp.is_finite()
                && collapsed_dp >= 0.0
                && collapsed_dp <= expanded_dp,
            "collapsed_dp must not exceed expanded_dp (got collapsed_dp={collapsed_dp}, expanded_dp={expanded_dp})"
        );
        Self {
            scroll,
            expanded_dp: sanitize_extent(expanded_dp),
            collapsed_dp: sanitize_extent(collapsed_dp),
            pinned: false,
            floating: false,
            snap: false,
            stretch: false,
            stretch_range_dp: DEFAULT_COLLAPSE_STRETCH_RANGE_DP,
            toolbar_dp: sanitize_extent(collapsed_dp),
            bottom_dp: 0.0,
            shrink_dp: 0.0,
            fraction: 0.0,
            last_offset: None,
            last_delta: 0.0,
            snap_from_dp: 0.0,
            snap_target_dp: None,
            snap_elapsed: 0.0,
        }
    }

    /// Sets the declared pinning intent (`SliverAppBar.pinned`).
    #[must_use]
    pub const fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    /// Sets delta-based reveal (`SliverAppBar.floating`).
    #[must_use]
    pub const fn floating(mut self, floating: bool) -> Self {
        self.floating = floating;
        self
    }

    /// Sets resting snap behaviour (`SliverAppBar.snap`; only
    /// meaningful together with [`Self::floating`]).
    #[must_use]
    pub const fn snap(mut self, snap: bool) -> Self {
        self.snap = snap;
        self
    }

    /// Sets overscroll stretch (`SliverAppBar.stretch`).
    #[must_use]
    pub const fn stretch(mut self, stretch: bool) -> Self {
        self.stretch = stretch;
        self
    }

    /// Sets the stretch overscroll range in logical pixels; negative
    /// or non-finite values sanitise to `0.0` (no stretch travel).
    #[must_use]
    pub const fn stretch_range_dp(mut self, range_dp: f32) -> Self {
        self.stretch_range_dp = if range_dp.is_finite() && range_dp > 0.0 {
            range_dp
        } else {
            0.0
        };
        self
    }

    /// Sets the toolbar portion height (`toolbarHeight`,
    /// `material/app_bar.dart:1600,1362`); negative or non-finite
    /// values sanitise to `0.0` (opacity stays `1.0`).
    #[must_use]
    pub const fn toolbar_height_dp(mut self, toolbar_dp: f32) -> Self {
        self.toolbar_dp = sanitize_extent(toolbar_dp);
        self
    }

    /// Sets the bottom strip height inside the total heights
    /// (`AppBar.bottom` preferred height); negative or non-finite
    /// values sanitise to `0.0`.
    #[must_use]
    pub const fn bottom_height_dp(mut self, bottom_dp: f32) -> Self {
        self.bottom_dp = sanitize_extent(bottom_dp);
        self
    }

    /// Returns the current fraction (`0.0` expanded, `1.0` collapsed,
    /// negative when stretched, above `1.0` while scrolling off).
    #[must_use]
    pub const fn fraction(&self) -> f32 {
        self.fraction
    }

    /// Returns the current shrink offset in dp (`0.0` expanded, the
    /// collapse range at full collapse, negative when stretched).
    #[must_use]
    pub const fn shrink_offset_dp(&self) -> f32 {
        self.shrink_dp
    }

    /// Returns the largest fraction [`Self::step`] can produce:
    /// `1.0` for a pinned header, above `1.0` for an unpinned
    /// scroll-off (or the pinned+floating+bottom fade, where the
    /// toolbar portion reaches `0.0` above the bottom strip).
    #[must_use]
    pub fn max_fraction(&self) -> f32 {
        self.derived_fraction_for(self.max_shrink_dp())
    }

    /// Returns the toolbar height beyond the collapsed height
    /// (`extraToolbarHeight`, `material/app_bar.dart:1360-1363`):
    /// `max(collapsed - bottom - toolbar, 0)`.
    #[must_use]
    pub fn extra_toolbar_height_dp(&self) -> f32 {
        (sanitize_extent(self.collapsed_dp)
            - sanitize_extent(self.bottom_dp)
            - sanitize_extent(self.toolbar_dp))
        .max(0.0)
    }

    /// Returns whether Flutter's pinned-with-opacity-fade case
    /// applies (`pinned && floating && bottom != null &&
    /// extraToolbarHeight == 0`, `material/app_bar.dart:1369-1370`):
    /// the toolbar fades/scrolls away while the bottom strip stays.
    #[must_use]
    pub fn is_pinned_with_opacity_fade(&self) -> bool {
        self.pinned
            && self.floating
            && sanitize_extent(self.bottom_dp) > 0.0
            && self.extra_toolbar_height_dp() <= 0.0
    }

    /// Returns the raw toolbar opacity of the delegate formulas
    /// (`material/app_bar.dart:1371-1372`): the visible toolbar
    /// height over the toolbar height, clamped to `0.0..=1.0`, or
    /// `1.0` while pinned without the opacity-fade case.
    #[must_use]
    pub fn toolbar_opacity(&self) -> f32 {
        if self.pinned && !self.is_pinned_with_opacity_fade() {
            return 1.0;
        }
        let toolbar = sanitize_extent(self.toolbar_dp);
        if toolbar <= 0.0 {
            return 1.0;
        }
        let visible_toolbar =
            self.height_dp() - sanitize_extent(self.bottom_dp) - self.extra_toolbar_height_dp();
        (visible_toolbar / toolbar).clamp(0.0, 1.0)
    }

    /// Returns the raw bottom opacity of the delegate formula
    /// (`material/app_bar.dart:1416`): the visible main height over
    /// the bottom height clamped to `0.0..=1.0`, or `1.0` while
    /// pinned (and for bottomless headers).
    #[must_use]
    pub fn bottom_opacity(&self) -> f32 {
        let bottom = sanitize_extent(self.bottom_dp);
        if self.pinned || bottom <= 0.0 {
            return 1.0;
        }
        (self.height_dp() / bottom).clamp(0.0, 1.0)
    }

    /// Returns `expanded_dp - collapsed_dp`, sanitised to `>= 0.0`.
    #[must_use]
    pub fn range_dp(&self) -> f32 {
        (sanitize_extent(self.expanded_dp) - sanitize_extent(self.collapsed_dp)).max(0.0)
    }

    /// Returns the visible header height the current shrink maps
    /// to: `expanded - shrink`, floored at `0.0`. Negative shrinks
    /// extrapolate linearly past `expanded_dp` (the stretch travel).
    #[must_use]
    pub fn height_dp(&self) -> f32 {
        (sanitize_extent(self.expanded_dp) - self.shrink_dp).max(0.0)
    }

    /// Derives the fraction for a shrink offset: `shrink / range`,
    /// or `shrink / expanded` for a zero-range link (there the
    /// fraction tracks the scroll-off phase alone, `0.0` at the
    /// collapsed height and `1.0` fully scrolled off).
    fn derived_fraction_for(&self, shrink_dp: f32) -> f32 {
        let range = self.range_dp();
        if range > 0.0 {
            shrink_dp / range
        } else {
            let expanded = sanitize_extent(self.expanded_dp);
            if expanded > 0.0 {
                shrink_dp / expanded
            } else {
                0.0
            }
        }
    }

    /// Returns the most negative shrink the stretch clamp permits
    /// (`-stretch_range_dp` with `stretch`, else `0.0`).
    fn min_shrink_dp(&self) -> f32 {
        if self.stretch && self.stretch_range_dp > 0.0 {
            -self.stretch_range_dp
        } else {
            0.0
        }
    }

    /// Returns the largest shrink offset: the collapse range while
    /// pinned, `expanded - bottom` in the pinned+floating+bottom
    /// fade case (the bottom strip stays), and the full expanded
    /// height (scroll-off to `0.0`) while unpinned.
    fn max_shrink_dp(&self) -> f32 {
        let range = self.range_dp();
        if self.is_pinned_with_opacity_fade() {
            return (sanitize_extent(self.expanded_dp) - sanitize_extent(self.bottom_dp))
                .max(range);
        }
        if self.pinned {
            return range;
        }
        sanitize_extent(self.expanded_dp).max(range)
    }

    /// Advances the link for one frame at scroll `offset` moving
    /// with `velocity` (logical pixels per second, `0.0` at rest)
    /// and returns the new fraction.
    ///
    /// * Absolute mode (`floating == false`): the shrink offset is
    ///   the scroll `offset`, clamped to the stretch floor below
    ///   and to `Self::max_shrink_dp` above — pinned headers stop
    ///   at the collapsed height, unpinned ones scroll off to
    ///   height `0.0` (fraction above `1.0`, NAV-03).
    /// * Floating mode: the shrink accumulates scroll *deltas*,
    ///   so scrolling back up reveals the header in place wherever
    ///   the scroll position is.
    /// * Snap (`snap && floating`): once the offset stops changing
    ///   and `velocity` reaches the DPR-1 tolerance (`20 px/s`,
    ///   `physics/tolerance.dart`), the shrink tweens over
    ///   [`COLLAPSE_SNAP_DURATION_SECS`] with `Curves.ease` to the
    ///   far end (collapsed while pinned, hidden while unpinned)
    ///   after downward travel or to `0.0` after upward travel
    ///   (the nearest end when no direction is known). Reduced
    ///   motion lands on the target immediately.
    /// * Stretch: negative offsets push the shrink down to
    ///   `-stretch_range_dp` instead of clamping at `0.0`.
    ///
    /// The first call seeds from the absolute offset so a header
    /// attached mid-scroll starts at the matching fraction.
    /// Non-finite inputs sanitise instead of poisoning the state.
    pub fn step(&mut self, dt_secs: f32, offset: f32, velocity: f32, reduced_motion: bool) -> f32 {
        let offset = sanitize_offset(offset);
        let velocity = if velocity.is_finite() { velocity } else { 0.0 };
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs
        } else {
            0.0
        };
        let range = self.range_dp();
        let min_shrink = self.min_shrink_dp();
        let max_shrink = self.max_shrink_dp();
        let Some(previous) = self.last_offset else {
            // First observation: seed absolute in both modes.
            self.shrink_dp = offset.clamp(min_shrink, max_shrink);
            self.fraction = self.derived_fraction_for(self.shrink_dp);
            self.last_offset = Some(offset);
            return self.fraction;
        };
        let delta = offset - previous;
        self.last_offset = Some(offset);
        if delta.abs() > SCROLL_OFFSET_EPSILON {
            self.last_delta = delta;
            self.snap_target_dp = None;
            self.snap_elapsed = 0.0;
            if self.floating {
                self.shrink_dp = (self.shrink_dp + delta).clamp(min_shrink, max_shrink);
                // A positive offset never stretches: the delta path
                // can only dip negative across a discontinuous jump.
                if offset > 0.0 && self.shrink_dp < 0.0 {
                    self.shrink_dp = 0.0;
                }
            } else {
                self.shrink_dp = offset.clamp(min_shrink, max_shrink);
            }
            self.fraction = self.derived_fraction_for(self.shrink_dp);
            return self.fraction;
        }
        if !self.snap || !self.floating {
            self.fraction = self.derived_fraction_for(self.shrink_dp);
            return self.fraction;
        }
        // Resting: a coasting velocity still owns the shrink.
        if velocity.abs() > Tolerance::for_dpr(1.0).velocity {
            return self.fraction;
        }
        if self.shrink_dp <= 0.0 || self.shrink_dp >= max_shrink {
            self.snap_target_dp = None;
            self.snap_elapsed = 0.0;
            self.fraction = self.derived_fraction_for(self.shrink_dp);
            return self.fraction;
        }
        let snap_midpoint = if range > 0.0 {
            range * 0.5
        } else {
            max_shrink * 0.5
        };
        let target = if self.last_delta > SCROLL_OFFSET_EPSILON {
            max_shrink
        } else if self.last_delta < -SCROLL_OFFSET_EPSILON {
            0.0
        } else if self.shrink_dp >= snap_midpoint {
            max_shrink
        } else {
            0.0
        };
        if reduced_motion {
            self.shrink_dp = target;
            self.snap_target_dp = None;
            self.snap_elapsed = 0.0;
            self.fraction = self.derived_fraction_for(self.shrink_dp);
            return self.fraction;
        }
        if self.snap_target_dp != Some(target) {
            self.snap_from_dp = self.shrink_dp;
            self.snap_target_dp = Some(target);
            self.snap_elapsed = 0.0;
        }
        self.snap_elapsed += dt;
        let progress = (self.snap_elapsed / COLLAPSE_SNAP_DURATION_SECS).clamp(0.0, 1.0);
        let eased = EasingCurve::Ease.ease(progress);
        self.shrink_dp = (target - self.snap_from_dp)
            .mul_add(eased, self.snap_from_dp)
            .clamp(min_shrink, max_shrink);
        if progress >= 1.0 {
            self.shrink_dp = target;
            self.snap_target_dp = None;
            self.snap_elapsed = 0.0;
        }
        self.fraction = self.derived_fraction_for(self.shrink_dp);
        self.fraction
    }
}

/// Advances every [`CollapseLink`] and writes its fraction.
///
/// Offset and velocity come from the scroll entity's
/// [`ScrollViewState`] when present (its pixels-space `offset` on
/// the view's main axis — including negative stretch/legal-minimum
/// travel the clamped [`ScrollPosition`] cannot represent, and the
/// correct axis/direction for horizontal and reversed views;
/// re-audit-3 S-05), else the bare `ScrollPosition.y` with velocity
/// `0.0` — bare `ScrollPosition` hosts still drive absolute/
/// floating fractions, and snapping keys off the offset standing
/// still. Registration lives in
/// [`crate::UiFoundationPlugin`], ordered after
/// [`super::sync::sync_scroll_views_system`] so the fraction reads
/// the offset that pass just settled.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: separate queries per role keep the advance and the writes borrow-safe"
)]
pub fn sync_collapse_links_system(
    time: Option<Res<Time>>,
    motion: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut links: Query<(Entity, &mut CollapseLink, Option<&mut CollapseFraction>)>,
    positions: Query<&ScrollPosition>,
    states: Query<&ScrollViewState>,
) {
    let dt_secs = time.map_or(0.0, |time| time.delta_secs());
    let reduced_motion = motion.is_some_and(|motion| motion.reduced_motion);
    // Collect the advances first: `step` needs the scroll queries
    // while the link query is iterated, and the fraction writes
    // below re-borrow the link query per header.
    let mut advances: Vec<(Entity, f32, f32)> = Vec::new();
    for (entity, link, _) in &links {
        let Ok(position) = positions.get(link.scroll) else {
            continue;
        };
        // S-05/WP-9: the pixels-space state offset is the source
        // (stretch travel below `0`, reversed views, and the
        // horizontal axis all read correctly there); the clamped
        // `ScrollPosition.y` is only the bare-host fallback.
        let (offset, velocity) = states
            .get(link.scroll)
            .map_or((position.0.y, 0.0), |state| match state.axis {
                ScrollAxis::Horizontal => (state.offset.x, state.scroll_velocity.x),
                ScrollAxis::Vertical | ScrollAxis::Both => {
                    (state.offset.y, state.scroll_velocity.y)
                }
            });
        advances.push((entity, offset, velocity));
    }
    let mut inserts: Vec<(Entity, f32)> = Vec::new();
    for (entity, offset, velocity) in advances {
        let Ok((_, mut link, fraction)) = links.get_mut(entity) else {
            continue;
        };
        let next = link.step(dt_secs, offset, velocity, reduced_motion);
        match fraction {
            Some(mut fraction) => {
                if next.total_cmp(&fraction.0) != Ordering::Equal {
                    fraction.0 = next;
                }
            }
            None => inserts.push((entity, next)),
        }
    }
    for (entity, fraction) in inserts {
        commands
            .entity(entity)
            .insert(CollapseFraction::new(fraction));
    }
}

const fn sanitize_extent(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

const fn sanitize_offset(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}
