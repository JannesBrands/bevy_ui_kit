//! Adaptive Material Design 3 layouts.
//!
//! [`AdaptiveNavigationScaffold`] selects the canonical navigation pattern from
//! the current [`Md3ViewportContext`] (raw window width class, with the
//! compact-height bar gate and `±24 dp` resize hysteresis of
//! [`AdaptiveNavigationScaffold::pattern_for_with_hysteresis`]):
//!
//! * [`Breakpoint::Compact`] — a bottom navigation bar,
//! * [`Breakpoint::Medium`] — a collapsed navigation rail,
//! * [`Breakpoint::Expanded`] and wider — an expanded navigation rail.
//!
//! [`canonical`] contains the corresponding canonical layouts
//! ([`ListDetailScaffold`], [`SupportingPaneScaffold`], and [`FeedScaffold`]).
//! All resolutions are pure functions of the viewport context, so hosts can
//! apply them in `UI` systems without querying window entities.
//!
//! Pane-local resolution (WP-19-1/ADAPT-01): Flutter classifies its
//! adaptive layouts from the pane's own `LayoutBuilder` constraints
//! (`material/about.dart:1383-1391`), not from the window.
//!
//! The `*_from_constraints` variants mirror that — they classify
//! from the raw `BoxConstraints.max_width`/`max_height` with no
//! inset subtraction.
//!
//! `sync_adaptive_pane_contexts_system` publishes the measured
//! equivalent: a per-pane `Md3ViewportContext` component derived
//! from the pane's `ComputedNode` content box in
//! `UiSystems::PostLayout`, so a `500 dp` pane in a `1600 dp` window
//! resolves compact and a window-only resize cannot reclassify it.
//!
//! Runtime canonical scaffolds (WP-27-3/ADAPT-21): [`runtime`]
//! turns the pure canonical resolves into spawned pane hosts with
//! display toggling, entity preservation across relayouts, cached
//! detail arguments, focus tracking, and nested-detail `PopScope`
//! back handling.
//!
//! This is the ECS counterpart of Flutter's `_MasterDetailFlow`
//! (`material/about.dart:1351-1392`).
//!
//! About/License dialogs (ADAPT-01): [`about`] hosts the
//! `Md3AboutDialog`/`Md3AboutListTile` family on the existing
//! dialog/list machinery.
//!
//! [`license_page`] hosts the host-supplied-entry license page,
//! and [`adaptive_dialog`] exposes the portable
//! Material-vs-Cupertino dispatch decision (this crate never
//! depends on `bevy_ui_cupertino`; a Cupertino-capable host spawns
//! its own alert dialog when the resolved config asks).

pub mod about;
pub mod adaptive_dialog;
pub mod canonical;
pub mod license_page;
pub mod runtime;
pub mod sync;

pub use about::{
    ABOUT_CLOSE_ACTION_ID, ABOUT_TEXT_VERTICAL_SEPARATION_DP, Md3AboutDialog, Md3AboutDialogState,
    Md3AboutListTile, Md3AboutListTileActivated, Md3AboutListTileState, show_about_dialog,
    show_adaptive_about_dialog,
};
pub use adaptive_dialog::{
    Md3AdaptiveDialog, Md3AdaptiveDialogConfig, Md3AdaptiveDialogPlatform, show_adaptive_dialog,
};
pub use license_page::{
    LICENSE_PAGE_DEFAULT_VIEWPORT_HEIGHT_DP, LICENSE_PAGE_MAX_WIDTH_DP, Md3LicenseBackRequested,
    Md3LicenseEntry, Md3LicenseEntryView, Md3LicensePage, Md3LicensePageState, show_license_page,
};

pub use canonical::{
    FeedScaffold, ListDetailScaffold, Md3FeedLayout, Md3ListDetailLayout, Md3PaneLayout,
    Md3SupportingPaneLayout, SupportingPaneScaffold,
};
pub use runtime::{
    Md3CanonicalLayoutMode, Md3CanonicalPane, Md3CanonicalScaffoldState, Md3DetailArguments,
    Md3PaneRole, on_md3_detail_pop_invoked, request_canonical_detail_pop,
    sync_canonical_scaffolds_system,
};
pub use sync::{
    AdaptiveNavigationChild, AdaptiveNavigationDestinations, AdaptiveNavigationPatternState,
    sync_adaptive_navigation_system, sync_adaptive_pane_contexts_system,
};

use bevy::ecs::component::Component;
use bevy_ui_foundation::BoxConstraints;

use crate::foundations::breakpoints::{
    Breakpoint, HeightBreakpoint, Md3ViewportContext, sanitize_dimension,
};

/// Navigation surface selected by the adaptive navigation scaffold.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3NavigationPattern {
    /// Bottom navigation bar used on compact windows.
    #[default]
    Bar,
    /// Icon-only navigation rail used on medium windows.
    CollapsedRail,
    /// Navigation rail with visible labels used on expanded windows and wider.
    ExpandedRail,
}

impl Md3NavigationPattern {
    /// Returns `true` for both rail variants.
    #[must_use]
    pub const fn is_rail(self) -> bool {
        matches!(self, Self::CollapsedRail | Self::ExpandedRail)
    }

    /// Returns `true` for [`Self::ExpandedRail`].
    #[must_use]
    pub const fn is_expanded_rail(self) -> bool {
        matches!(self, Self::ExpandedRail)
    }

    /// Returns `true` when destination labels are visible.
    #[must_use]
    pub const fn shows_labels(self) -> bool {
        matches!(self, Self::Bar | Self::ExpandedRail)
    }

    /// Returns the navigation extent in logical pixels.
    ///
    /// The bar extent is its height; the rail extent is its width.
    #[must_use]
    pub const fn extent_dp(self) -> f32 {
        match self {
            Self::Bar | Self::CollapsedRail => 80.0,
            Self::ExpandedRail => 256.0,
        }
    }
}

/// Resolved adaptive navigation configuration for one viewport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Md3AdaptiveNavigationLayout {
    /// Navigation surface to render.
    pub pattern: Md3NavigationPattern,
    /// Number of destinations requested by the host.
    pub destinations: usize,
    /// Whether destination labels are visible.
    pub labels_visible: bool,
    /// Number of content panes recommended for this width class.
    pub pane_count: usize,
    /// Navigation extent in logical pixels (bar height or rail width).
    pub navigation_extent_dp: f32,
    /// Width class the layout was resolved for.
    pub breakpoint: Breakpoint,
    /// Selected destination index, clamped into the destination range
    /// (`0` when there are no destinations).
    pub selected_index: usize,
}

impl Default for Md3AdaptiveNavigationLayout {
    fn default() -> Self {
        Self {
            pattern: Md3NavigationPattern::Bar,
            destinations: 0,
            labels_visible: true,
            pane_count: 1,
            navigation_extent_dp: 80.0,
            breakpoint: Breakpoint::Compact,
            selected_index: 0,
        }
    }
}

/// Adaptive navigation scaffold that swaps between bar and rail variants.
///
/// The scaffold stores the destination count and the *initial*
/// selected index.
///
/// The concrete pattern is derived from the context's raw window
/// width class on every resolve (Flutter's full `MediaQuery.size`;
/// no second safe-area subtraction, ADAPT-07) — a compact-height
/// window always gets the bar — which keeps the widget
/// configuration independent of the host's resize handling.
///
/// Runtime selection lives in the spawned bar/rail's
/// `Md3NavigationState` and is carried across pattern swaps by
/// `sync::sync_adaptive_navigation_system`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdaptiveNavigationScaffold {
    destinations: usize,
    selected_index: usize,
}

impl AdaptiveNavigationScaffold {
    /// Creates a scaffold for `destinations` navigation destinations,
    /// initially selecting the first one.
    #[must_use]
    pub const fn new(destinations: usize) -> Self {
        Self {
            destinations,
            selected_index: 0,
        }
    }

    /// Returns the configured number of destinations.
    #[must_use]
    pub const fn destinations(self) -> usize {
        self.destinations
    }

    /// Sets the initially selected destination.
    #[must_use]
    pub const fn with_selected_index(mut self, selected_index: usize) -> Self {
        self.selected_index = selected_index;
        self
    }

    /// Returns the initially selected destination index.
    #[must_use]
    pub const fn selected_index(self) -> usize {
        self.selected_index
    }

    /// Returns the navigation pattern for `context`.
    ///
    /// Classification reads the *raw* window width class
    /// ([`Md3ViewportContext::width_breakpoint`]) — Flutter classifies
    /// from the full `MediaQuery.size`, and pane-local resolution gets
    /// the already-padding-deflated `constraints.maxWidth` — so safe
    /// area insets are never subtracted a second time (ADAPT-07).
    ///
    /// A `620 dp` window behind `48 dp` of horizontal insets
    /// therefore stays medium instead of collapsing to compact; hosts
    /// that explicitly resolve against a folded/safe sub-screen use
    /// [`Md3ViewportContext::effective_width_breakpoint`] or the
    /// pane-local constraints variants.
    ///
    /// The compact-height gate is a documented Md3 extension with no
    /// Flutter equivalent: it reads the raw
    /// [`Md3ViewportContext::height_breakpoint`] symmetrically to the
    /// raw width class (a `1600 x 400` landscape window has no
    /// vertical room for a rail column plus content).
    #[must_use]
    pub const fn pattern_for(context: &Md3ViewportContext) -> Md3NavigationPattern {
        // WP-4 (N-02): a compact-height window (e.g. 900x400 landscape)
        // always gets the bar, whatever its width class says.
        if matches!(context.height_breakpoint(), HeightBreakpoint::Compact) {
            return Md3NavigationPattern::Bar;
        }
        match context.width_breakpoint() {
            Breakpoint::Compact => Md3NavigationPattern::Bar,
            Breakpoint::Medium => Md3NavigationPattern::CollapsedRail,
            Breakpoint::Expanded | Breakpoint::Large | Breakpoint::ExtraLarge => {
                Md3NavigationPattern::ExpandedRail
            }
        }
    }

    /// Returns the pattern for a pane's own incoming `constraints`
    /// (WP-19-1/ADAPT-01).
    ///
    /// Classification reads the raw `constraints.max_width` /
    /// `max_height` — Flutter resolves adaptive layouts from the
    /// `LayoutBuilder` constraints of the pane
    /// (`material/about.dart:1383-1391`), not from the window — with
    /// no safe-area subtraction (incoming constraints are already
    /// deflated by ancestor padding).
    ///
    /// The compact-height gate of [`Self::pattern_for`] is retained
    /// on the raw maximum: a pane shorter than `480 dp` gets the
    /// bar. An unbounded maximum (`+∞`) passes every threshold
    /// instead of collapsing to compact the way a sanitized `0 x 0`
    /// context would.
    #[must_use]
    pub const fn pattern_for_constraints(constraints: &BoxConstraints) -> Md3NavigationPattern {
        let normalized = constraints.normalize();
        if matches!(
            HeightBreakpoint::from_height(normalized.max_height),
            HeightBreakpoint::Compact
        ) {
            return Md3NavigationPattern::Bar;
        }
        match Breakpoint::from_width(normalized.max_width) {
            Breakpoint::Compact => Md3NavigationPattern::Bar,
            Breakpoint::Medium => Md3NavigationPattern::CollapsedRail,
            Breakpoint::Expanded | Breakpoint::Large | Breakpoint::ExtraLarge => {
                Md3NavigationPattern::ExpandedRail
            }
        }
    }

    /// Returns the pattern for `context`, keeping `previous` inside a
    /// `24 dp` hysteresis band above each width boundary.
    ///
    /// Widening transitions require clearing `600 + 24` / `840 + 24`;
    /// narrowing transitions fire as soon as the raw width drops
    /// below `600` / `840`. So from a collapsed rail, `610 dp` stays
    /// collapsed while `590 dp` swaps to the bar, and from the bar
    /// `610 dp` stays a bar until `624 dp`.
    ///
    /// Both the candidate class and the hysteresis measurement use
    /// the raw window width ([`Md3ViewportContext::width_dp`],
    /// ADAPT-07), matching [`Self::pattern_for`]; the compact-height
    /// gate always wins immediately.
    #[must_use]
    pub const fn pattern_for_with_hysteresis(
        previous: Option<Md3NavigationPattern>,
        context: &Md3ViewportContext,
    ) -> Md3NavigationPattern {
        Self::pattern_with_hysteresis(
            previous,
            Self::pattern_for(context),
            sanitize_dimension(context.width_dp),
            matches!(context.height_breakpoint(), HeightBreakpoint::Compact),
        )
    }

    /// Returns the pattern for a pane's own incoming `constraints`
    /// (WP-19-1/ADAPT-01).
    ///
    /// It keeps `previous` inside the same `24 dp` hysteresis band
    /// as [`Self::pattern_for_with_hysteresis`], but measured on the
    /// raw `constraints.max_width`.
    #[must_use]
    pub const fn pattern_for_with_hysteresis_from_constraints(
        previous: Option<Md3NavigationPattern>,
        constraints: &BoxConstraints,
    ) -> Md3NavigationPattern {
        let normalized = constraints.normalize();
        Self::pattern_with_hysteresis(
            previous,
            Self::pattern_for_constraints(constraints),
            normalized.max_width,
            matches!(
                HeightBreakpoint::from_height(normalized.max_height),
                HeightBreakpoint::Compact
            ),
        )
    }

    /// Shared `24 dp` hysteresis over an already-classified
    /// `candidate`.
    ///
    /// Widening transitions require clearing `600 + 24` / `840 + 24`
    /// on `width_dp`, narrowing fires below `600` / `840`, and a
    /// compact height always wins immediately.
    const fn pattern_with_hysteresis(
        previous: Option<Md3NavigationPattern>,
        candidate: Md3NavigationPattern,
        width_dp: f32,
        height_is_compact: bool,
    ) -> Md3NavigationPattern {
        let Some(previous) = previous else {
            return candidate;
        };
        let same_pattern = matches!(
            (previous, candidate),
            (Md3NavigationPattern::Bar, Md3NavigationPattern::Bar)
                | (
                    Md3NavigationPattern::CollapsedRail,
                    Md3NavigationPattern::CollapsedRail
                )
                | (
                    Md3NavigationPattern::ExpandedRail,
                    Md3NavigationPattern::ExpandedRail
                )
        );
        if same_pattern || height_is_compact {
            return candidate;
        }
        let width = width_dp;
        match (previous, candidate) {
            (Md3NavigationPattern::Bar, Md3NavigationPattern::CollapsedRail) => {
                if width >= 624.0 {
                    candidate
                } else {
                    previous
                }
            }
            (Md3NavigationPattern::Bar, Md3NavigationPattern::ExpandedRail) => {
                if width >= 864.0 {
                    Md3NavigationPattern::ExpandedRail
                } else if width >= 624.0 {
                    Md3NavigationPattern::CollapsedRail
                } else {
                    Md3NavigationPattern::Bar
                }
            }
            (Md3NavigationPattern::CollapsedRail, Md3NavigationPattern::ExpandedRail) => {
                if width >= 864.0 { candidate } else { previous }
            }
            (Md3NavigationPattern::CollapsedRail, Md3NavigationPattern::Bar) => {
                if width < 600.0 {
                    candidate
                } else {
                    previous
                }
            }
            (Md3NavigationPattern::ExpandedRail, Md3NavigationPattern::CollapsedRail) => {
                if width < 840.0 { candidate } else { previous }
            }
            (Md3NavigationPattern::ExpandedRail, Md3NavigationPattern::Bar) => {
                if width < 600.0 {
                    Md3NavigationPattern::Bar
                } else if width < 840.0 {
                    Md3NavigationPattern::CollapsedRail
                } else {
                    Md3NavigationPattern::ExpandedRail
                }
            }
            // Equal patterns returned above; anything else is the
            // plain candidate.
            _ => candidate,
        }
    }

    /// Resolves the complete navigation layout for a pane's own
    /// incoming `constraints` (WP-19-1/ADAPT-01).
    ///
    /// Like [`Self::resolve`], this applies the plain
    /// [`Self::pattern_for_constraints`] candidate (hosts that want
    /// the resize hysteresis use
    /// [`Self::pattern_for_with_hysteresis_from_constraints`], as
    /// the runtime sync does).
    ///
    /// The reported `breakpoint` and `pane_count` follow the raw
    /// pane width class, so a `500 dp` pane inside a `1600 dp`
    /// window reports compact/one pane.
    #[must_use]
    pub const fn resolve_from_constraints(
        self,
        constraints: &BoxConstraints,
    ) -> Md3AdaptiveNavigationLayout {
        let breakpoint = Breakpoint::from_width(constraints.normalize().max_width);
        self.resolve_classified(Self::pattern_for_constraints(constraints), breakpoint)
    }

    /// Resolves the complete navigation layout for `context`.
    #[must_use]
    pub const fn resolve(self, context: &Md3ViewportContext) -> Md3AdaptiveNavigationLayout {
        // ADAPT-07: pane count and reported class follow the raw
        // window width class — the same class `pattern_for`
        // classified (Flutter's full `MediaQuery.size`), never a
        // second safe-area subtraction, so the result struct never
        // disagrees with the chosen pattern.
        self.resolve_classified(Self::pattern_for(context), context.width_breakpoint())
    }

    /// Builds the layout for an already-classified `pattern` and
    /// width class, clamping the configured selection into range.
    const fn resolve_classified(
        self,
        pattern: Md3NavigationPattern,
        breakpoint: Breakpoint,
    ) -> Md3AdaptiveNavigationLayout {
        let selected_index = if self.destinations == 0 {
            0
        } else if self.selected_index >= self.destinations {
            self.destinations - 1
        } else {
            self.selected_index
        };
        Md3AdaptiveNavigationLayout {
            pattern,
            destinations: self.destinations,
            labels_visible: pattern.shows_labels(),
            pane_count: breakpoint.recommended_panes(),
            navigation_extent_dp: pattern.extent_dp(),
            breakpoint,
            selected_index,
        }
    }
}

impl Default for AdaptiveNavigationScaffold {
    fn default() -> Self {
        Self::new(3)
    }
}

/// Returns the adaptive navigation pattern for `context`.
///
/// Convenience wrapper for callers without a configured scaffold.
#[must_use]
pub const fn navigation_pattern(context: &Md3ViewportContext) -> Md3NavigationPattern {
    AdaptiveNavigationScaffold::pattern_for(context)
}

/// Returns the adaptive navigation pattern for a pane's own incoming
/// `constraints` (WP-19-1/ADAPT-01).
///
/// Convenience wrapper for callers without a configured scaffold;
/// see [`AdaptiveNavigationScaffold::pattern_for_constraints`].
#[must_use]
pub const fn navigation_pattern_from_constraints(
    constraints: &BoxConstraints,
) -> Md3NavigationPattern {
    AdaptiveNavigationScaffold::pattern_for_constraints(constraints)
}

#[cfg(test)]
mod tests {
    use super::{
        AdaptiveNavigationScaffold, Md3AdaptiveNavigationLayout, Md3NavigationPattern,
        navigation_pattern,
    };
    use crate::foundations::breakpoints::{Breakpoint, HeightBreakpoint, Md3ViewportContext};

    const fn context(width_dp: f32) -> Md3ViewportContext {
        Md3ViewportContext::new(width_dp, 800.0)
    }

    #[test]
    fn pattern_swaps_at_every_breakpoint_boundary() {
        assert_eq!(navigation_pattern(&context(0.0)), Md3NavigationPattern::Bar);
        assert_eq!(
            navigation_pattern(&context(599.0)),
            Md3NavigationPattern::Bar
        );
        assert_eq!(
            navigation_pattern(&context(600.0)),
            Md3NavigationPattern::CollapsedRail
        );
        assert_eq!(
            navigation_pattern(&context(839.0)),
            Md3NavigationPattern::CollapsedRail
        );
        assert_eq!(
            navigation_pattern(&context(840.0)),
            Md3NavigationPattern::ExpandedRail
        );
        assert_eq!(
            navigation_pattern(&context(1200.0)),
            Md3NavigationPattern::ExpandedRail
        );
        assert_eq!(
            navigation_pattern(&context(1600.0)),
            Md3NavigationPattern::ExpandedRail
        );
    }

    #[test]
    fn compact_height_forces_bar_at_any_width() {
        // WP-4 (N-02): 900x400 is Expanded by width but Compact by
        // height, so the pattern is the bar.
        let landscape = Md3ViewportContext::new(900.0, 400.0);
        assert_eq!(navigation_pattern(&landscape), Md3NavigationPattern::Bar);
        // Same width with a medium height keeps the expanded rail.
        let tall = Md3ViewportContext::new(900.0, 800.0);
        assert_eq!(
            navigation_pattern(&tall),
            Md3NavigationPattern::ExpandedRail
        );
    }

    #[test]
    fn pattern_exposes_labels_rail_and_extent() {
        assert!(!Md3NavigationPattern::Bar.is_rail());
        assert!(Md3NavigationPattern::CollapsedRail.is_rail());
        assert!(Md3NavigationPattern::ExpandedRail.is_rail());
        assert!(!Md3NavigationPattern::CollapsedRail.shows_labels());
        assert!(Md3NavigationPattern::ExpandedRail.shows_labels());
        assert!(!Md3NavigationPattern::Bar.is_expanded_rail());
        assert_eq!(Md3NavigationPattern::Bar.extent_dp(), 80.0);
        assert_eq!(Md3NavigationPattern::CollapsedRail.extent_dp(), 80.0);
        assert_eq!(Md3NavigationPattern::ExpandedRail.extent_dp(), 256.0);
    }

    #[test]
    fn resolved_layout_keeps_destinations_and_pane_count() {
        let scaffold = AdaptiveNavigationScaffold::new(5);
        assert_eq!(scaffold.destinations(), 5);

        let compact = scaffold.resolve(&context(400.0));
        assert_eq!(compact.pattern, Md3NavigationPattern::Bar);
        assert_eq!(compact.destinations, 5);
        assert!(compact.labels_visible);
        assert_eq!(compact.pane_count, 1);
        assert_eq!(compact.breakpoint, Breakpoint::Compact);

        let medium = scaffold.resolve(&context(700.0));
        assert_eq!(medium.pattern, Md3NavigationPattern::CollapsedRail);
        assert!(!medium.labels_visible);
        assert_eq!(medium.navigation_extent_dp, 80.0);

        let expanded = scaffold.resolve(&context(1000.0));
        assert_eq!(expanded.pattern, Md3NavigationPattern::ExpandedRail);
        assert!(expanded.labels_visible);
        assert_eq!(expanded.pane_count, 2);
        assert_eq!(expanded.navigation_extent_dp, 256.0);

        let extra_large = scaffold.resolve(&context(1700.0));
        assert_eq!(extra_large.pane_count, 3);
    }

    #[test]
    fn resolved_layout_uses_the_raw_window_class_behind_insets() {
        // ADAPT-07 (Flutter classifies from the full `MediaQuery.size`,
        // no extra inset subtraction): 620 dp raw width stays Medium
        // with 48 dp of horizontal insets, so the pattern is the
        // collapsed rail with two panes. The usable/effective helpers
        // still report the inset-deflated 572 dp / Compact explicitly.
        use crate::foundations::breakpoints::SafeAreaInsets;

        let context = Md3ViewportContext::new(620.0, 800.0)
            .with_safe_area(SafeAreaInsets::new(0.0, 24.0, 0.0, 24.0));
        assert_eq!(context.width_breakpoint(), Breakpoint::Medium);
        assert_eq!(context.usable_width_dp(), 572.0);
        assert_eq!(context.effective_width_breakpoint(), Breakpoint::Compact);

        let layout = AdaptiveNavigationScaffold::new(4).resolve(&context);
        assert_eq!(layout.pattern, Md3NavigationPattern::CollapsedRail);
        assert_eq!(layout.breakpoint, Breakpoint::Medium);
        assert_eq!(layout.pane_count, 2);

        // Hysteresis measures the raw width too: 630 dp with 48 dp
        // insets clears the 624 dp widening band from the bar.
        let inset_630 = Md3ViewportContext::new(630.0, 800.0)
            .with_safe_area(SafeAreaInsets::new(0.0, 24.0, 0.0, 24.0));
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_with_hysteresis(
                Some(Md3NavigationPattern::Bar),
                &inset_630,
            ),
            Md3NavigationPattern::CollapsedRail,
            "the hysteresis band reads raw width 630, not usable 582"
        );
    }

    #[test]
    fn compact_height_gate_reads_the_raw_height_symmetrically() {
        // ADAPT-07: the compact-height gate is a documented Md3
        // extension reading the raw height class (no height-inset
        // subtraction), mirroring the raw window width class. A
        // 900x500 window with 300 dp of bottom insets stays Medium
        // height (rail), while the explicit usable-height helper
        // reports Compact (200 dp).
        use crate::foundations::breakpoints::SafeAreaInsets;

        let context = Md3ViewportContext::new(900.0, 500.0)
            .with_safe_area(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
        assert_eq!(context.height_breakpoint(), HeightBreakpoint::Medium);
        assert_eq!(context.usable_height_dp(), 200.0);
        assert_eq!(
            context.effective_height_breakpoint(),
            HeightBreakpoint::Compact
        );
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for(&context),
            Md3NavigationPattern::ExpandedRail
        );
    }

    #[test]
    fn compact_height_always_selects_the_bar() {
        // `1600 x 400`: extra-large width, compact height — no room for
        // a rail column, so the bar wins regardless of width.
        let short_wide = Md3ViewportContext::new(1600.0, 400.0);
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for(&short_wide),
            Md3NavigationPattern::Bar
        );
        // The height gate also overrides hysteresis immediately.
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_with_hysteresis(
                Some(Md3NavigationPattern::ExpandedRail),
                &short_wide,
            ),
            Md3NavigationPattern::Bar
        );
    }

    #[test]
    fn hysteresis_holds_the_band_above_each_boundary() {
        use Md3NavigationPattern::{Bar, CollapsedRail};

        // From collapsed: 610 dp stays collapsed, 590 dp swaps to bar.
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_with_hysteresis(
                Some(CollapsedRail),
                &context(610.0),
            ),
            CollapsedRail
        );
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_with_hysteresis(
                Some(CollapsedRail),
                &context(590.0),
            ),
            Bar
        );
        // From the bar: 610 dp stays a bar until 624 dp.
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_with_hysteresis(Some(Bar), &context(610.0)),
            Bar
        );
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_with_hysteresis(Some(Bar), &context(630.0)),
            CollapsedRail
        );
        // No previous pattern: the plain candidate applies.
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_with_hysteresis(None, &context(610.0)),
            CollapsedRail
        );
    }

    #[test]
    fn selected_index_clamps_into_the_destination_range() {
        let scaffold = AdaptiveNavigationScaffold::new(3).with_selected_index(9);
        assert_eq!(scaffold.selected_index(), 9);
        assert_eq!(scaffold.resolve(&context(400.0)).selected_index, 2);
        let empty = AdaptiveNavigationScaffold::new(0).with_selected_index(4);
        assert_eq!(empty.resolve(&context(400.0)).selected_index, 0);
    }

    #[test]
    fn pane_constraints_classify_instead_of_the_window() {
        // WP-19-1/ADAPT-01: a 500 dp pane classifies compact (bar,
        // one pane) from its own incoming constraints — Flutter's
        // `LayoutBuilder` width (`material/about.dart:1383-1391`) —
        // however wide the surrounding window is; the pure function
        // never sees the window, so a window-only resize cannot
        // reclassify the pane.
        use bevy_ui_foundation::BoxConstraints;

        let pane = BoxConstraints::loose(500.0, 800.0);
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_constraints(&pane),
            Md3NavigationPattern::Bar
        );
        let layout = AdaptiveNavigationScaffold::new(4).resolve_from_constraints(&pane);
        assert_eq!(layout.pattern, Md3NavigationPattern::Bar);
        assert_eq!(layout.breakpoint, Breakpoint::Compact);
        assert_eq!(layout.pane_count, 1);

        // The retained compact-height gate reads the raw pane height.
        let short_pane = BoxConstraints::loose(1600.0, 400.0);
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_constraints(&short_pane),
            Md3NavigationPattern::Bar
        );

        // Unbounded maxima pass every threshold (extra-large rail)
        // instead of collapsing to compact through a sanitized
        // zero-size context.
        let unbounded = BoxConstraints::default();
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_constraints(&unbounded),
            Md3NavigationPattern::ExpandedRail
        );
        assert_eq!(
            AdaptiveNavigationScaffold::new(3)
                .resolve_from_constraints(&unbounded)
                .breakpoint,
            Breakpoint::ExtraLarge
        );
    }

    #[test]
    fn hysteresis_from_constraints_measures_the_raw_pane_width() {
        use Md3NavigationPattern::{Bar, CollapsedRail};
        use bevy_ui_foundation::BoxConstraints;

        // Same band as the context variant (600/840 + 24 dp up,
        // immediate down), measured on `max_width`.
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_with_hysteresis_from_constraints(
                Some(Bar),
                &BoxConstraints::loose(610.0, 800.0),
            ),
            Bar
        );
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_with_hysteresis_from_constraints(
                Some(Bar),
                &BoxConstraints::loose(630.0, 800.0),
            ),
            CollapsedRail
        );
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_with_hysteresis_from_constraints(
                Some(CollapsedRail),
                &BoxConstraints::loose(590.0, 800.0),
            ),
            Bar
        );
    }

    #[test]
    fn hinge_sub_screen_is_an_explicit_helper_not_the_window_class() {
        // ADAPT-07: window-level resolve classifies the raw window
        // size (Flutter's full `MediaQuery.size`) like the pane-local
        // constraints already classify the sub-screen from layout
        // (`DisplayFeatureSubScreen` wrapper padding deflates the
        // constraints). A 1600 dp unfolded window with a 790..810
        // hinge is ExtraLarge at the window context, while the
        // explicit effective helper (origin sub-screen minus insets)
        // reports Medium and the pane constraints report Medium too.
        use crate::foundations::breakpoints::{
            DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect, SafeAreaInsets,
        };
        use Md3NavigationPattern::{Bar, CollapsedRail, ExpandedRail};
        use bevy_ui_foundation::BoxConstraints;

        let hinge = DisplayFeature::new(
            DisplayRect::new(790.0, 0.0, 810.0, 900.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        );
        let context = Md3ViewportContext::new(1600.0, 900.0).with_display_features(vec![hinge]);
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for(&context),
            ExpandedRail
        );
        let layout = AdaptiveNavigationScaffold::new(4).resolve(&context);
        assert_eq!(layout.breakpoint, Breakpoint::ExtraLarge);
        assert_eq!(layout.pane_count, 3);

        // The explicit usable helpers still account for the hinge.
        assert_eq!(context.usable_width_dp(), 790.0);
        assert_eq!(context.effective_width_breakpoint(), Breakpoint::Medium);
        // Pane-local constraints are the Flutter path for the
        // wrapped sub-screen: 790 dp -> collapsed rail / 2 panes.
        let sub_screen_constraints = BoxConstraints::loose(790.0, 900.0);
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_constraints(&sub_screen_constraints),
            CollapsedRail
        );
        let pane_layout =
            AdaptiveNavigationScaffold::new(4).resolve_from_constraints(&sub_screen_constraints);
        assert_eq!(pane_layout.breakpoint, Breakpoint::Medium);
        assert_eq!(pane_layout.pane_count, 2);

        // Hysteresis also measures raw window width, not the usable
        // sub-screen width: raw 870 dp (with 100 dp horizontal
        // insets -> usable 770) clears the 864 dp expansion band from
        // the collapsed rail.
        let wide_inset = Md3ViewportContext::new(870.0, 800.0)
            .with_safe_area(SafeAreaInsets::new(0.0, 50.0, 0.0, 50.0));
        assert_eq!(wide_inset.usable_width_dp(), 770.0);
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_with_hysteresis(
                Some(CollapsedRail),
                &wide_inset,
            ),
            ExpandedRail
        );
        // And a raw 590 dp window drops to the bar even with insets
        // leaving 490 dp.
        let narrow_inset = Md3ViewportContext::new(590.0, 800.0)
            .with_safe_area(SafeAreaInsets::new(0.0, 50.0, 0.0, 50.0));
        assert_eq!(
            AdaptiveNavigationScaffold::pattern_for_with_hysteresis(
                Some(CollapsedRail),
                &narrow_inset,
            ),
            Bar
        );
    }

    #[test]
    fn defaults_are_usable() {
        let scaffold = AdaptiveNavigationScaffold::default();
        assert_eq!(scaffold.destinations(), 3);
        let layout = Md3AdaptiveNavigationLayout::default();
        assert_eq!(layout.pattern, Md3NavigationPattern::Bar);
        assert_eq!(layout.pane_count, 1);
        assert_eq!(layout.navigation_extent_dp, 80.0);
    }
}
