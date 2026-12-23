//! Canonical Material Design 3 adaptive layouts.
//!
//! The canonical layouts translate a [`Md3ViewportContext`] into a concrete
//! pane arrangement:
//!
//! * [`ListDetailScaffold`] — a list and a detail pane; one pane on compact
//!   windows and two panes from medium upwards.
//! * [`SupportingPaneScaffold`] — a main pane with optional supporting content;
//!   the supporting pane becomes a sheet on compact windows.
//! * [`FeedScaffold`] — a responsive one to three column feed.
//!
//! All layouts are backend-neutral value types. They only depend on the width
//! class and safe-area insets, so the same configuration drives `bevy_ui`
//! and custom backends.
//!
//! Every context-based resolve reads the *raw* window width class
//! ([`Md3ViewportContext::width_breakpoint`]): Flutter classifies
//! canonical layouts from the full `MediaQuery.size` (or the pane's
//! own `constraints.maxWidth`, `material/about.dart:1383-1391`), so
//! safe-area insets and display-feature splits are never subtracted
//! a second time (ADAPT-07).
//!
//! Ancestor padding / a `DisplayFeatureSubScreen` wrapper already
//! deflates the layout constraints, and
//! [`Md3ViewportContext::effective_width_breakpoint`] /
//! [`Md3ViewportContext::usable_width_dp`] stay available as
//! explicit helpers for hosts that resolve against the origin
//! sub-screen.
//!
//! The `resolve_from_constraints` variants are the pane-local form
//! (WP-19-1/ADAPT-01).
//!
//! They classify from the *raw* `BoxConstraints.max_width` of the
//! pane itself — exactly Flutter's
//! `availableWidth = constraints.maxWidth` (`about.dart:1385-1386`) —
//! with no further inset subtraction, because the incoming
//! constraints are already deflated by every ancestor's padding in
//! the layout pass.
//!
//! A `500 dp` pane inside a `1600 dp` window is therefore compact,
//! and a window resize that leaves the pane size unchanged cannot
//! reclassify it.
//!
//! Hosts without an incoming `BoxConstraints` value get the same
//! feed from the measured pane:
//! `sync_adaptive_pane_contexts_system` derives a per-pane
//! `Md3ViewportContextComponent` from the pane's `ComputedNode`
//! content box in `UiSystems::PostLayout` (see `adaptive::sync`).
//!
//! The canonical layouts intentionally apply *no* compact-height
//! gate: M3 window-size-class pane recommendations are width-driven,
//! and the height class only gates the navigation pattern (a
//! `1600 x 400` window still gets its two list/detail panes even
//! though the navigation scaffold falls back to the bar there).

use crate::{f32_to_usize, usize_to_f32};
use bevy::ecs::component::Component;
use bevy_ui_foundation::BoxConstraints;

use crate::foundations::breakpoints::{Breakpoint, Md3ViewportContext};

/// Returns `true` for the width classes that can host two panes.
///
/// Derived from the single source of truth
/// [`Breakpoint::recommended_panes`] so the canonical layouts can never
/// disagree with the recommended pane count again.
const fn is_at_least_medium(breakpoint: Breakpoint) -> bool {
    breakpoint.recommended_panes() >= 2
}

/// Which of the three canonical panes are visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3PaneLayout {
    /// The primary pane, usually the list or main content.
    pub primary: bool,
    /// The secondary pane, usually the selected detail or supporting content.
    pub secondary: bool,
    /// An optional third pane for related content on very wide windows.
    pub tertiary: bool,
}

impl Md3PaneLayout {
    /// A single primary pane.
    pub const SINGLE: Self = Self::new(true, false, false);

    /// Primary and secondary panes.
    pub const TWO: Self = Self::new(true, true, false);

    /// All three panes.
    pub const THREE: Self = Self::new(true, true, true);

    /// Creates a pane layout from the three visibility flags.
    #[must_use]
    pub const fn new(primary: bool, secondary: bool, tertiary: bool) -> Self {
        Self {
            primary,
            secondary,
            tertiary,
        }
    }

    /// Returns the number of visible panes in `0..=3`.
    #[must_use]
    pub const fn count(self) -> usize {
        let mut count = 0;
        if self.primary {
            count += 1;
        }
        if self.secondary {
            count += 1;
        }
        if self.tertiary {
            count += 1;
        }
        count
    }

    /// Returns `true` when exactly one pane is visible.
    #[must_use]
    pub const fn is_single(self) -> bool {
        self.count() == 1
    }
}

impl Default for Md3PaneLayout {
    fn default() -> Self {
        Self::SINGLE
    }
}

/// Resolved arrangement of a list-detail layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity layout result; each flag mirrors an independent visibility fact of the resolved arrangement"
)]
pub struct Md3ListDetailLayout {
    /// Visible panes.
    pub panes: Md3PaneLayout,
    /// Whether the list is on screen.
    pub list_visible: bool,
    /// Whether the detail pane is on screen.
    pub detail_visible: bool,
    /// Whether the compact layout needs a back affordance to leave the detail
    /// pane.
    pub show_back: bool,
    /// Whether the two-pane layout's detail pane has nothing selected to
    /// show yet (empty detail state). Always `false` in the single-pane
    /// layout, where visibility already expresses it.
    pub detail_empty: bool,
    /// Width class the layout was resolved for.
    pub breakpoint: Breakpoint,
}

impl Default for Md3ListDetailLayout {
    fn default() -> Self {
        Self {
            panes: Md3PaneLayout::SINGLE,
            list_visible: true,
            detail_visible: false,
            show_back: false,
            detail_empty: false,
            breakpoint: Breakpoint::Compact,
        }
    }
}

/// Adaptive list-detail scaffold.
///
/// Compact windows show a single pane: the list by default and the detail pane
/// after [`Self::select_detail`]. From [`Breakpoint::Medium`] upwards the list
/// and the detail pane are shown side by side.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ListDetailScaffold {
    /// Whether a detail item is currently selected.
    pub detail_selected: bool,
}

impl ListDetailScaffold {
    /// Creates a list-detail scaffold without a selected detail item.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            detail_selected: false,
        }
    }

    /// Creates a scaffold with an explicit detail selection state.
    #[must_use]
    pub const fn with_detail(detail_selected: bool) -> Self {
        Self { detail_selected }
    }

    /// Selects a detail item, collapsing the compact layout to the detail pane.
    pub const fn select_detail(&mut self) {
        self.detail_selected = true;
    }

    /// Clears the detail selection, returning the compact layout to the list.
    pub const fn clear_detail(&mut self) {
        self.detail_selected = false;
    }

    /// Resolves the pane arrangement for the pane's own incoming
    /// `constraints` (WP-19-1/ADAPT-01).
    ///
    /// Classification reads the raw `constraints.max_width` — Flutter
    /// resolves its master/detail flow from the `LayoutBuilder`
    /// constraints of the pane, not from the window
    /// (`material/about.dart:1383-1391`, `availableWidth =
    /// constraints.maxWidth`, lateral only from `840 dp` there; the
    /// M3 medium threshold of this scaffold is unchanged).
    ///
    /// No safe-area insets are subtracted again: incoming constraints
    /// already account for ancestor padding, so subtracting them
    /// here would double-count (re-audit ADAPT-03).
    ///
    /// An unbounded `max_width` (`+∞`, a scrolling pane) passes every
    /// threshold and classifies extra-large, like Flutter's
    /// comparisons.
    #[must_use]
    pub const fn resolve_from_constraints(
        &self,
        constraints: &BoxConstraints,
    ) -> Md3ListDetailLayout {
        self.resolve_for_breakpoint(Breakpoint::from_width(constraints.normalize().max_width))
    }

    /// Resolves the pane arrangement for `context`.
    ///
    /// Classification reads the raw window width class
    /// ([`Md3ViewportContext::width_breakpoint`], Flutter's full
    /// `MediaQuery.size`; ADAPT-07) with no extra safe-area
    /// subtraction; use [`Self::resolve_from_constraints`] for a
    /// pane-local width.
    #[must_use]
    pub const fn resolve(&self, context: &Md3ViewportContext) -> Md3ListDetailLayout {
        self.resolve_for_breakpoint(context.width_breakpoint())
    }

    /// Resolves the pane arrangement for an already-classified width.
    const fn resolve_for_breakpoint(self, breakpoint: Breakpoint) -> Md3ListDetailLayout {
        let two_pane = is_at_least_medium(breakpoint);
        let panes = if two_pane {
            Md3PaneLayout::TWO
        } else {
            Md3PaneLayout::SINGLE
        };
        Md3ListDetailLayout {
            panes,
            list_visible: two_pane || !self.detail_selected,
            detail_visible: two_pane || self.detail_selected,
            show_back: !two_pane && self.detail_selected,
            detail_empty: two_pane && !self.detail_selected,
            breakpoint,
        }
    }
}

/// Resolved arrangement of a supporting-pane layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3SupportingPaneLayout {
    /// Visible panes.
    pub panes: Md3PaneLayout,
    /// Whether the main content is on screen.
    pub main_visible: bool,
    /// Whether the supporting content is docked next to the main content.
    pub supporting_visible: bool,
    /// Whether the supporting content must be presented as a sheet because the
    /// window is too narrow for a second pane.
    pub supporting_as_sheet: bool,
    /// Width class the layout was resolved for.
    pub breakpoint: Breakpoint,
}

impl Default for Md3SupportingPaneLayout {
    fn default() -> Self {
        Self {
            panes: Md3PaneLayout::SINGLE,
            main_visible: true,
            supporting_visible: false,
            supporting_as_sheet: false,
            breakpoint: Breakpoint::Compact,
        }
    }
}

/// Adaptive supporting-pane scaffold.
///
/// Compact windows show the main pane and present the supporting content as a
/// sheet when it is open. From [`Breakpoint::Medium`] upwards the supporting
/// content is docked as a second pane.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SupportingPaneScaffold {
    /// Whether the supporting content is requested by the user.
    pub supporting_open: bool,
}

impl SupportingPaneScaffold {
    /// Creates a scaffold with closed supporting content.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            supporting_open: false,
        }
    }

    /// Creates a scaffold with an explicit supporting-content state.
    #[must_use]
    pub const fn with_supporting_open(supporting_open: bool) -> Self {
        Self { supporting_open }
    }

    /// Opens the supporting content.
    pub const fn open_supporting(&mut self) {
        self.supporting_open = true;
    }

    /// Closes the supporting content.
    pub const fn close_supporting(&mut self) {
        self.supporting_open = false;
    }

    /// Resolves the pane arrangement for the pane's own incoming
    /// `constraints` (WP-19-1/ADAPT-01).
    ///
    /// Classification reads the raw `constraints.max_width` with no
    /// inset subtraction, exactly as
    /// [`ListDetailScaffold::resolve_from_constraints`] (Flutter's
    /// `LayoutBuilder` pane width, `material/about.dart:1385-1386`).
    #[must_use]
    pub const fn resolve_from_constraints(
        &self,
        constraints: &BoxConstraints,
    ) -> Md3SupportingPaneLayout {
        self.resolve_for_breakpoint(Breakpoint::from_width(constraints.normalize().max_width))
    }

    /// Resolves the pane arrangement for `context`.
    ///
    /// `panes` is derived strictly from visibility: a closed supporting
    /// pane never counts as a second pane (it is a sheet on compact
    /// windows, absent otherwise). Canonical layouts cap at two panes;
    /// hosts that want three compose [`Md3PaneLayout::THREE`] manually.
    #[must_use]
    pub const fn resolve(&self, context: &Md3ViewportContext) -> Md3SupportingPaneLayout {
        self.resolve_for_breakpoint(context.width_breakpoint())
    }

    /// Resolves the pane arrangement for an already-classified width.
    const fn resolve_for_breakpoint(self, breakpoint: Breakpoint) -> Md3SupportingPaneLayout {
        let two_pane = is_at_least_medium(breakpoint);
        let supporting_visible = two_pane && self.supporting_open;
        Md3SupportingPaneLayout {
            panes: if supporting_visible {
                Md3PaneLayout::TWO
            } else {
                Md3PaneLayout::SINGLE
            },
            main_visible: true,
            supporting_visible,
            supporting_as_sheet: !two_pane && self.supporting_open,
            breakpoint,
        }
    }
}

/// Resolved arrangement of a feed layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Md3FeedLayout {
    /// Number of columns in `1..=3`.
    pub columns: usize,
    /// Width of a single column in logical pixels.
    pub column_width_dp: f32,
    /// Width class the layout was resolved for.
    pub breakpoint: Breakpoint,
}

impl Default for Md3FeedLayout {
    fn default() -> Self {
        Self {
            columns: 1,
            column_width_dp: 0.0,
            breakpoint: Breakpoint::Compact,
        }
    }
}

/// Adaptive feed scaffold with one to three columns.
///
/// The breakpoint selects the base column count: one on compact windows, two on
/// medium and expanded windows, and three on large and extra-large windows. An
/// optional minimum column width further reduces the column count when the
/// available width cannot fit the base count.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct FeedScaffold {
    /// Minimum width per column in logical pixels; `0.0` disables the
    /// additional fit constraint.
    pub min_column_width_dp: f32,
    /// Gap between columns in logical pixels; `resolve` deducts
    /// `spacing * (columns - 1)` from the available width.
    pub spacing_dp: f32,
    /// Maximum column width in logical pixels; `0.0` disables the cap.
    pub max_column_width_dp: f32,
}

impl FeedScaffold {
    /// Creates a feed scaffold without an additional column-width constraint.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            min_column_width_dp: 0.0,
            spacing_dp: 0.0,
            max_column_width_dp: 0.0,
        }
    }

    /// Creates a feed scaffold with a minimum column width.
    #[must_use]
    pub const fn with_min_column_width(min_column_width_dp: f32) -> Self {
        Self {
            min_column_width_dp,
            spacing_dp: 0.0,
            max_column_width_dp: 0.0,
        }
    }

    /// Returns this scaffold with the inter-column spacing set
    /// (non-finite or negative values collapse to `0.0`).
    #[must_use]
    pub const fn with_spacing(mut self, spacing_dp: f32) -> Self {
        self.spacing_dp = sanitize_feed_extent(spacing_dp);
        self
    }

    /// Returns this scaffold with the maximum column width set
    /// (non-finite or negative values collapse to `0.0` = uncapped).
    #[must_use]
    pub const fn with_max_column_width(mut self, max_column_width_dp: f32) -> Self {
        self.max_column_width_dp = sanitize_feed_extent(max_column_width_dp);
        self
    }

    /// Returns the base column count of a width class, before applying the
    /// minimum column width.
    ///
    /// Derived from [`Breakpoint::recommended_panes`], the single source of
    /// truth for pane counts.
    #[must_use]
    pub const fn base_columns(breakpoint: Breakpoint) -> usize {
        let panes = breakpoint.recommended_panes();
        if panes > 3 {
            3
        } else if panes == 0 {
            1
        } else {
            panes
        }
    }

    /// Resolves the column arrangement for the pane's own incoming
    /// `constraints` (WP-19-1/ADAPT-01).
    ///
    /// Both the width class and the available width read the raw
    /// `constraints.max_width` (Flutter's `LayoutBuilder` pane width,
    /// `material/about.dart:1385-1386`): no safe-area insets are
    /// subtracted again, because the incoming constraints are
    /// already deflated by ancestor padding.
    ///
    /// An unbounded `max_width` classifies extra-large; without a
    /// `max_column_width_dp` cap its column width stays unbounded,
    /// exactly the extent the constraints allow.
    #[must_use]
    pub fn resolve_from_constraints(&self, constraints: &BoxConstraints) -> Md3FeedLayout {
        let normalized = constraints.normalize();
        self.resolve_for_width(
            Breakpoint::from_width(normalized.max_width),
            normalized.max_width.max(0.0),
        )
    }

    /// Resolves the column arrangement for `context`.
    ///
    /// Both the width class and the available width read the raw
    /// window size ([`Md3ViewportContext::width_breakpoint`] /
    /// [`Md3ViewportContext::width_dp`]), matching Flutter's full
    /// `MediaQuery.size` / pane `constraints.maxWidth` with no extra
    /// safe-area subtraction (ADAPT-07).
    #[must_use]
    pub fn resolve(&self, context: &Md3ViewportContext) -> Md3FeedLayout {
        self.resolve_for_width(context.width_breakpoint(), context.width_dp.max(0.0))
    }

    /// Resolves the column arrangement for an already-classified
    /// width and its available extent in `dp`.
    fn resolve_for_width(&self, breakpoint: Breakpoint, available: f32) -> Md3FeedLayout {
        let base = Self::base_columns(breakpoint);
        let spacing = sanitize_feed_extent(self.spacing_dp);
        let fitted = if self.min_column_width_dp > 0.0 {
            // n columns need `n * min + (n - 1) * spacing <= available`,
            // so solve for n with the inter-column gaps included.
            let per_column = self.min_column_width_dp + spacing;
            let count = f32_to_usize(((available + spacing) / per_column).floor());
            count.max(1)
        } else {
            base
        };
        let columns = base.min(fitted).clamp(1, 3);
        let spacing_total = spacing * usize_to_f32(columns - 1);
        let content_width = (available - spacing_total).max(0.0);
        let mut column_width_dp = content_width / usize_to_f32(columns);
        if self.max_column_width_dp > 0.0 {
            column_width_dp = column_width_dp.min(self.max_column_width_dp);
        }
        Md3FeedLayout {
            columns,
            column_width_dp,
            breakpoint,
        }
    }
}

/// Collapses a non-finite or negative feed extent to `0.0`.
const fn sanitize_feed_extent(extent_dp: f32) -> f32 {
    if extent_dp.is_finite() && extent_dp > 0.0 {
        extent_dp
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::{FeedScaffold, ListDetailScaffold, Md3PaneLayout, SupportingPaneScaffold};
    use crate::foundations::breakpoints::Md3ViewportContext;

    const COMPACT: Md3ViewportContext = Md3ViewportContext::new(400.0, 800.0);
    const MEDIUM: Md3ViewportContext = Md3ViewportContext::new(700.0, 800.0);
    const EXPANDED: Md3ViewportContext = Md3ViewportContext::new(1000.0, 800.0);
    const LARGE: Md3ViewportContext = Md3ViewportContext::new(1300.0, 800.0);
    const EXTRA_LARGE: Md3ViewportContext = Md3ViewportContext::new(1700.0, 800.0);

    #[test]
    fn list_detail_uses_one_pane_on_compact() {
        let scaffold = ListDetailScaffold::new();
        let layout = scaffold.resolve(&COMPACT);
        assert_eq!(layout.panes, Md3PaneLayout::SINGLE);
        assert!(layout.list_visible);
        assert!(!layout.detail_visible);
        assert!(!layout.show_back);

        let selected = ListDetailScaffold::with_detail(true);
        let detail = selected.resolve(&COMPACT);
        assert_eq!(detail.panes, Md3PaneLayout::SINGLE);
        assert!(!detail.list_visible);
        assert!(detail.detail_visible);
        assert!(detail.show_back);
    }

    #[test]
    fn list_detail_uses_two_panes_from_medium() {
        for context in [MEDIUM, EXPANDED, LARGE, EXTRA_LARGE] {
            let scaffold = ListDetailScaffold::new();
            let layout = scaffold.resolve(&context);
            assert_eq!(layout.panes, Md3PaneLayout::TWO);
            assert!(layout.list_visible);
            assert!(layout.detail_visible);
            assert!(!layout.show_back);
            assert_eq!(layout.panes.count(), 2);
        }
    }

    #[test]
    fn list_detail_selection_helpers_are_explicit() {
        let mut scaffold = ListDetailScaffold::new();
        assert!(!scaffold.detail_selected);
        scaffold.select_detail();
        assert!(scaffold.detail_selected);
        scaffold.clear_detail();
        assert!(!scaffold.detail_selected);
    }

    #[test]
    fn supporting_pane_docks_from_medium_and_sheets_on_compact() {
        let closed = SupportingPaneScaffold::new();
        let compact = closed.resolve(&COMPACT);
        assert_eq!(compact.panes, Md3PaneLayout::SINGLE);
        assert!(!compact.supporting_visible);
        assert!(!compact.supporting_as_sheet);

        let open = SupportingPaneScaffold::with_supporting_open(true);
        let compact_open = open.resolve(&COMPACT);
        assert_eq!(compact_open.panes, Md3PaneLayout::SINGLE);
        assert!(!compact_open.supporting_visible);
        assert!(compact_open.supporting_as_sheet);

        for context in [MEDIUM, EXPANDED, LARGE, EXTRA_LARGE] {
            let layout = open.resolve(&context);
            assert_eq!(layout.panes, Md3PaneLayout::TWO);
            assert!(layout.supporting_visible);
            assert!(!layout.supporting_as_sheet);
        }
    }

    #[test]
    fn supporting_pane_helpers_toggle_the_request() {
        let mut scaffold = SupportingPaneScaffold::new();
        scaffold.open_supporting();
        assert!(scaffold.supporting_open);
        scaffold.close_supporting();
        assert!(!scaffold.supporting_open);
    }

    #[test]
    fn feed_columns_follow_the_width_classes() {
        assert_eq!(FeedScaffold::base_columns(COMPACT.width_breakpoint()), 1);
        assert_eq!(FeedScaffold::base_columns(MEDIUM.width_breakpoint()), 2);
        assert_eq!(FeedScaffold::base_columns(EXPANDED.width_breakpoint()), 2);
        assert_eq!(FeedScaffold::base_columns(LARGE.width_breakpoint()), 3);
        assert_eq!(
            FeedScaffold::base_columns(EXTRA_LARGE.width_breakpoint()),
            3
        );

        let feed = FeedScaffold::new();
        assert_eq!(feed.resolve(&COMPACT).columns, 1);
        assert_eq!(feed.resolve(&MEDIUM).columns, 2);
        assert_eq!(feed.resolve(&EXPANDED).columns, 2);
        assert_eq!(feed.resolve(&LARGE).columns, 3);
        assert_eq!(feed.resolve(&EXTRA_LARGE).columns, 3);
        assert!((feed.resolve(&MEDIUM).column_width_dp - 350.0).abs() < 0.01);
    }

    #[test]
    fn feed_min_column_width_reduces_the_column_count() {
        let feed = FeedScaffold::with_min_column_width(400.0);
        assert_eq!(feed.resolve(&EXTRA_LARGE).columns, 3);
        assert_eq!(feed.resolve(&LARGE).columns, 3);
        // 1000 dp / 400 dp fits two columns, matching the base count.
        assert_eq!(feed.resolve(&EXPANDED).columns, 2);
        // 700 dp / 400 dp fits a single column.
        assert_eq!(feed.resolve(&MEDIUM).columns, 1);
        assert_eq!(feed.resolve(&COMPACT).columns, 1);
    }

    #[test]
    fn closed_supporting_pane_never_counts_as_a_second_pane() {
        let closed = SupportingPaneScaffold::new();
        for context in [MEDIUM, EXPANDED, LARGE, EXTRA_LARGE] {
            let layout = closed.resolve(&context);
            assert_eq!(layout.panes, Md3PaneLayout::SINGLE);
            assert_eq!(layout.panes.count(), 1);
            assert!(!layout.supporting_visible);
        }
    }

    #[test]
    fn list_detail_marks_the_empty_two_pane_detail() {
        let unselected = ListDetailScaffold::new().resolve(&MEDIUM);
        assert!(unselected.detail_visible);
        assert!(unselected.detail_empty);
        let selected = ListDetailScaffold::with_detail(true).resolve(&MEDIUM);
        assert!(!selected.detail_empty);
        // Single-pane layouts never report the two-pane empty state.
        assert!(!ListDetailScaffold::new().resolve(&COMPACT).detail_empty);
    }

    #[test]
    fn feed_spacing_and_max_width_cap_the_columns() {
        let wide = Md3ViewportContext::new(2400.0, 800.0);
        let feed = FeedScaffold::new()
            .with_spacing(16.0)
            .with_max_column_width(300.0);
        let layout = feed.resolve(&wide);
        assert_eq!(layout.columns, 3);
        // (2400 - 2*16) / 3 = 789.33, capped at the 300 dp maximum.
        assert!((layout.column_width_dp - 300.0).abs() < 0.01);

        let spaced_only = FeedScaffold::new().with_spacing(16.0).resolve(&wide);
        assert!((spaced_only.column_width_dp - (2400.0 - 32.0) / 3.0).abs() < 0.01);
    }

    #[test]
    fn canonical_layouts_resolve_from_the_raw_window_class() {
        // ADAPT-07: a 620 dp window behind 48 dp of horizontal insets
        // stays Medium (Flutter classifies from the full
        // `MediaQuery.size`, no extra inset subtraction). All three
        // canonical layouts agree with the raw class; the explicit
        // effective helper still reports the inset-deflated 572 dp /
        // Compact.
        use crate::foundations::breakpoints::SafeAreaInsets;

        let context = Md3ViewportContext::new(620.0, 800.0)
            .with_safe_area(SafeAreaInsets::new(0.0, 24.0, 0.0, 24.0));
        assert_eq!(
            context.width_breakpoint(),
            crate::foundations::breakpoints::Breakpoint::Medium
        );
        assert_eq!(context.usable_width_dp(), 572.0);
        assert_eq!(
            context.effective_width_breakpoint(),
            crate::foundations::breakpoints::Breakpoint::Compact
        );

        let detail = ListDetailScaffold::new().resolve(&context);
        assert_eq!(detail.panes, Md3PaneLayout::TWO);
        assert_eq!(
            detail.breakpoint,
            crate::foundations::breakpoints::Breakpoint::Medium
        );

        let supporting = SupportingPaneScaffold::with_supporting_open(true).resolve(&context);
        assert!(!supporting.supporting_as_sheet);
        assert!(supporting.supporting_visible);
        assert_eq!(
            supporting.breakpoint,
            crate::foundations::breakpoints::Breakpoint::Medium
        );

        let feed = FeedScaffold::new().resolve(&context);
        assert_eq!(feed.columns, 2);
        assert_eq!(
            feed.breakpoint,
            crate::foundations::breakpoints::Breakpoint::Medium
        );
        assert!(
            (feed.column_width_dp - 310.0).abs() < 0.01,
            "available width is the raw 620 dp window, not inset-deflated"
        );
    }

    #[test]
    fn pane_constraints_classify_a_narrow_pane_in_a_wide_window_compact() {
        // WP-19-1/ADAPT-01: classification follows the pane's own
        // incoming constraints, not the window. Flutter resolves
        // master/detail from `constraints.maxWidth`
        // (`material/about.dart:1383-1391`): a 500 dp pane is compact
        // however wide the surrounding 1600 dp window is, and a
        // window resize that leaves the pane untouched cannot
        // reclassify it (the pure function never sees the window).
        use crate::foundations::breakpoints::Breakpoint;
        use bevy_ui_foundation::BoxConstraints;

        let pane = BoxConstraints::loose(500.0, 800.0);

        let detail = ListDetailScaffold::with_detail(true).resolve_from_constraints(&pane);
        assert_eq!(detail.panes, Md3PaneLayout::SINGLE);
        assert_eq!(detail.breakpoint, Breakpoint::Compact);
        assert!(detail.detail_visible);
        assert!(detail.show_back);

        let supporting =
            SupportingPaneScaffold::with_supporting_open(true).resolve_from_constraints(&pane);
        assert!(supporting.supporting_as_sheet);
        assert!(!supporting.supporting_visible);
        assert_eq!(supporting.breakpoint, Breakpoint::Compact);

        let feed = FeedScaffold::new().resolve_from_constraints(&pane);
        assert_eq!(feed.columns, 1);
        assert_eq!(feed.breakpoint, Breakpoint::Compact);
        assert!((feed.column_width_dp - 500.0).abs() < 0.01);

        // The same pane at the medium threshold docks two panes, and
        // an unbounded pane (scrolling axis, `+∞`) classifies
        // extra-large like Flutter's `>=` comparisons — it must not
        // collapse to compact the way a sanitized `0 x 0` window
        // context would.
        let medium = BoxConstraints::loose(700.0, 800.0);
        assert_eq!(
            ListDetailScaffold::new()
                .resolve_from_constraints(&medium)
                .panes,
            Md3PaneLayout::TWO
        );
        let unbounded = BoxConstraints::default();
        let wide = ListDetailScaffold::new().resolve_from_constraints(&unbounded);
        assert_eq!(wide.breakpoint, Breakpoint::ExtraLarge);
        assert_eq!(wide.panes, Md3PaneLayout::TWO);
        assert_eq!(
            FeedScaffold::new()
                .resolve_from_constraints(&unbounded)
                .columns,
            3
        );
    }

    #[test]
    fn context_resolve_uses_the_raw_window_class_behind_a_hinge() {
        // ADAPT-07: a 1600dp window split by a 790..810 hinge keeps
        // the raw ExtraLarge window class in context resolves
        // (Flutter's `MediaQuery.sizeOf` stays the full view size; the
        // sub-screen width reaches layouts through the
        // `DisplayFeatureSubScreen` wrapper's padded constraints).
        // The explicit usable helpers still report 790 dp / Medium,
        // and the pane-local constraints give the same Medium class.
        use crate::foundations::breakpoints::{
            Breakpoint, DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect,
        };
        use bevy_ui_foundation::BoxConstraints;

        let hinge = DisplayFeature::new(
            DisplayRect::new(790.0, 0.0, 810.0, 900.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        );
        let context = Md3ViewportContext::new(1600.0, 900.0).with_display_features(vec![hinge]);
        assert_eq!(context.width_breakpoint(), Breakpoint::ExtraLarge);
        assert_eq!(context.usable_width_dp(), 790.0);
        assert_eq!(context.effective_width_breakpoint(), Breakpoint::Medium);

        let detail = ListDetailScaffold::new().resolve(&context);
        assert_eq!(detail.breakpoint, Breakpoint::ExtraLarge);
        assert_eq!(detail.panes, Md3PaneLayout::TWO);

        let supporting = SupportingPaneScaffold::with_supporting_open(true).resolve(&context);
        assert_eq!(supporting.breakpoint, Breakpoint::ExtraLarge);
        assert!(supporting.supporting_visible);
        assert!(!supporting.supporting_as_sheet);

        let feed = FeedScaffold::new().resolve(&context);
        assert_eq!(feed.breakpoint, Breakpoint::ExtraLarge);
        assert_eq!(feed.columns, 3);
        // Window-level available width is the raw 1600 dp size.
        assert!((feed.column_width_dp - (1600.0 / 3.0)).abs() < 0.01);

        // Pane-local constraints (the Flutter LayoutBuilder path inside
        // the sub-screen wrapper) classify 790 dp as Medium / 2 panes.
        let pane = BoxConstraints::loose(790.0, 900.0);
        let pane_detail = ListDetailScaffold::new().resolve_from_constraints(&pane);
        assert_eq!(pane_detail.breakpoint, Breakpoint::Medium);
        assert_eq!(pane_detail.panes, Md3PaneLayout::TWO);
        let pane_feed = FeedScaffold::new().resolve_from_constraints(&pane);
        assert_eq!(pane_feed.breakpoint, Breakpoint::Medium);
        assert_eq!(pane_feed.columns, 2);
        assert!((pane_feed.column_width_dp - 395.0).abs() < 0.01);
    }

    #[test]
    fn feed_min_column_width_accounts_for_spacing() {
        use bevy_ui_foundation::BoxConstraints;

        // 1190 dp with a 350 dp minimum cannot fit three 350 dp columns
        // plus two 100 dp gaps (1250 dp total), so it settles at two
        // columns and the resulting width stays >= the requested floor.
        let scaffold = FeedScaffold::with_min_column_width(350.0).with_spacing(100.0);
        let layout = scaffold.resolve_from_constraints(&BoxConstraints::loose(1190.0, 800.0));
        assert_eq!(layout.columns, 2);
        assert!((layout.column_width_dp - 545.0).abs() < 0.01);

        // 1250 dp fits exactly three columns at the floor.
        let exact = scaffold.resolve_from_constraints(&BoxConstraints::loose(1250.0, 800.0));
        assert_eq!(exact.columns, 3);
        assert!((exact.column_width_dp - 350.0).abs() < 0.01);
    }

    #[test]
    fn pane_layout_counts_visible_panes() {
        assert_eq!(Md3PaneLayout::SINGLE.count(), 1);
        assert_eq!(Md3PaneLayout::TWO.count(), 2);
        assert_eq!(Md3PaneLayout::THREE.count(), 3);
        assert!(Md3PaneLayout::SINGLE.is_single());
        assert!(!Md3PaneLayout::TWO.is_single());
        assert_eq!(Md3PaneLayout::default(), Md3PaneLayout::SINGLE);
    }
}
