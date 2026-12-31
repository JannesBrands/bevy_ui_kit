//! Material Design 3 expansion panel lists.
//!
//! Extracted from `expansion.rs`. [`Md3ExpansionPanelList`] stacks
//! [`Md3ExpansionPanel`]s built from [`Md3ExpansionTile`]s, so the
//! expand/collapse motion, colours, and accessibility state stay identical
//! to a standalone tile.
//!
//! Each tile sits inside a [`Md3ExpansionPanelWrapper`] node that carries
//! Flutter's panel header metrics on top of the tile: a `48 dp` minimum
//! header height and the expanded-header padding
//! (`expansion_panel.dart:19-22, 425-433`).
//!
//! WP-21-4/E2: panels carry arbitrary header/body widgets through
//! re-runnable builder closures (Flutter's `headerBuilder`/`body`,
//! `expansion_panel.dart:79-95`). They also carry a radio `value` identity
//! (`ExpansionPanelRadio.value`, `expansion_panel.dart:144-161`) and
//! per-panel colours (`backgroundColor`/`expandIconColor`/`dividerColor`,
//! `expansion_panel.dart:84-86,194-196`).

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands, Children};
use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::picking::Pickable;
use bevy::ui::{AlignItems, BackgroundColor, FlexDirection, Node, UiRect, Val};
use bevy_ui_foundation::numeric::positive_or;

use super::expansion::{
    EXPANSION_TILE_DURATION_MS, EXPANSION_TILE_PADDING_DP, Md3ExpansionChanged,
    Md3ExpansionContentBuilder, Md3ExpansionHeaderBuilder, Md3ExpansionNeutralIcon,
    Md3ExpansionTile, Md3ExpansionTileState, Md3ExpansionTileStyle,
};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::layout::Md3EdgeInsets;
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use crate::u32_to_f32;
use bevy_ui_foundation::{AnimatedPaddingState, EasingCurve};

/// Default gap between two expansion panels in density-independent pixels.
///
/// Source: Flutter `ExpansionPanelList.materialGapSize = 16.0`
/// (`expansion_panel.dart:185-230`).
pub const EXPANSION_PANEL_GAP_DP: f32 = 16.0;

/// Minimum height of an expansion panel header in density-independent
/// pixels.
///
/// Source: Flutter `_kPanelHeaderCollapsedHeight = kMinInteractiveDimension`
/// (`48.0`), applied as the header `ConstrainedBox` minimum height
/// (`expansion_panel.dart:19, 430-433`).
pub const EXPANSION_PANEL_HEADER_MIN_HEIGHT_DP: f32 = 48.0;

/// Total vertical space added around a panel header while the panel is
/// expanded, in density-independent pixels.
///
/// Source: Flutter `_kPanelHeaderExpandedDefaultPadding =
/// EdgeInsets.symmetric(vertical: 64.0 - _kPanelHeaderCollapsedHeight)`
/// (`expansion_panel.dart:20-22`), applied as the animated header margin
/// while expanded (`expansion_panel.dart:428`): `vertical: 16.0` means
/// `16 dp` on each side, `32 dp` in total.
pub const EXPANSION_PANEL_EXPANDED_HEADER_PADDING_DP: f32 = 32.0;

/// Per-side expanded panel header padding in density-independent
/// pixels: half of [`EXPANSION_PANEL_EXPANDED_HEADER_PADDING_DP`].
///
/// Applied above and below the header while expanded. Source:
/// `EdgeInsets.symmetric(vertical: 64.0 - _kPanelHeaderCollapsedHeight)`
/// (`expansion_panel.dart:20-22, 428`).
pub const EXPANSION_PANEL_EXPANDED_HEADER_PADDING_SIDE_DP: f32 =
    EXPANSION_PANEL_EXPANDED_HEADER_PADDING_DP / 2.0;

/// Returns the per-side expanded panel header padding for `expanded`
/// (`16 dp` above and below the header while expanded, `0` while
/// collapsed).
///
/// Source: Flutter's default `expandedHeaderPadding`
/// (`expansion_panel.dart:20-22, 428`).
#[must_use]
pub const fn expansion_panel_header_padding_dp(expanded: bool) -> f32 {
    if expanded {
        EXPANSION_PANEL_EXPANDED_HEADER_PADDING_SIDE_DP
    } else {
        0.0
    }
}

/// Default expanded-header padding of a panel list (SURF-01): the
/// Flutter default (`_kPanelHeaderExpandedDefaultPadding`,
/// `expansion_panel.dart:20-22`) as `16 dp` top/bottom insets.
pub const EXPANSION_PANEL_EXPANDED_HEADER_PADDING: Md3EdgeInsets = Md3EdgeInsets::new(
    EXPANSION_PANEL_EXPANDED_HEADER_PADDING_SIDE_DP,
    0.0,
    EXPANSION_PANEL_EXPANDED_HEADER_PADDING_SIDE_DP,
    0.0,
);

/// Sanitises expanded-header padding (SURF-01): non-finite edges
/// collapse to `0`, negative edges clamp to `0`.
pub(crate) const fn sanitize_expanded_header_padding(padding: Md3EdgeInsets) -> Md3EdgeInsets {
    Md3EdgeInsets::new(
        positive_or(padding.top, 0.0),
        positive_or(padding.right, 0.0),
        positive_or(padding.bottom, 0.0),
        positive_or(padding.left, 0.0),
    )
}

/// Builds the wrapper padding rect for a panel header state: the
/// configured expanded padding applies while expanded, zero while
/// collapsed. The bottom component is deliberately not applied here:
/// Flutter's `AnimatedContainer` margin wraps the header widget, so
/// its bottom edge sits between header and body
/// (`expansion_panel.dart:425-428`); the panel tile builder carries
/// that component as the body content's top padding instead.
const fn panel_header_padding_rect(expanded: bool, padding: Md3EdgeInsets) -> UiRect {
    if expanded {
        UiRect {
            left: Val::Px(padding.left),
            top: Val::Px(padding.top),
            right: Val::Px(padding.right),
            bottom: Val::ZERO,
        }
    } else {
        UiRect {
            left: Val::ZERO,
            top: Val::ZERO,
            right: Val::ZERO,
            bottom: Val::ZERO,
        }
    }
}

/// Builds the settled [`AnimatedPaddingState`] of a panel wrapper: the
/// springs start at the initial padding (the authored `Node` padding),
/// and the timed driver installed for later retargets runs over
/// `duration_secs` with `Curves.fastOutSlowIn`, mirroring Flutter's
/// `AnimatedContainer` header margin (`expansion_panel.dart:425-428`).
fn panel_header_padding_state(
    expanded: bool,
    padding: Md3EdgeInsets,
    duration_secs: f32,
) -> AnimatedPaddingState {
    let mut state = AnimatedPaddingState::default();
    state.set_target_padding(panel_header_padding_rect(expanded, padding));
    state.set_duration_curve(duration_secs, EasingCurve::FastOutSlowIn);
    state
}

/// Resolves the open panel index for a radio `value`
/// (`searchPanelByValue`, `expansion_panel.dart:365-372`): the first
/// panel whose value matches wins (Flutter asserts uniqueness,
/// `expansion_panel.dart:326-332`); `None` values never match.
fn expansion_panel_open_index_for_value(
    values: &[Option<String>],
    open: Option<&str>,
) -> Option<usize> {
    let open = open?;
    values
        .iter()
        .position(|value| value.as_deref() == Some(open))
}

/// One panel of an [`Md3ExpansionPanelList`].
///
/// WP-21-4/E2: beyond the string `header`/`body` rows a panel can carry
/// arbitrary header and body widgets through re-runnable builder
/// closures, a radio `value` identity, and per-panel colours.
#[derive(Debug, Clone)]
pub struct Md3ExpansionPanel {
    /// Header label of the panel (also the accessibility label when a
    /// [`Self::header_builder`] replaces the painted header).
    pub header: String,
    /// Text rows revealed while the panel is expanded. Ignored while a
    /// [`Self::body_builder`] is present.
    pub body: Vec<String>,
    /// Whether the panel starts expanded.
    pub expanded: bool,
    /// Whether tapping the header toggles the panel
    /// (`ExpansionPanel.canTapOnHeader`; only the expand icon toggles
    /// when `false`). Defaults to `false`, like Flutter's
    /// `ExpansionPanel` (`expansion_panel.dart:83`); a standalone
    /// [`Md3ExpansionTile`] keeps its own `true` default.
    pub can_tap_on_header: bool,
    /// Radio identity (`ExpansionPanelRadio.value`,
    /// `expansion_panel.dart:158-160`): unique per list, resolved by
    /// [`Md3ExpansionPanelList::initial_open_value`] instead of index.
    pub value: Option<String>,
    /// Per-panel surface colour (`ExpansionPanel.backgroundColor`,
    /// `expansion_panel.dart:84,129-132`), applied to the panel tile in
    /// both states; `None` keeps the tile default (transparent).
    pub background_color: Option<SemanticToken>,
    /// Per-panel expand-icon colour; overrides the list-level
    /// `expandIconColor` (`expansion_panel.dart:196,402`).
    pub expand_icon_color: Option<SemanticToken>,
    /// Per-panel divider colour; overrides the list-level
    /// `dividerColor` (`expansion_panel.dart:194,486`).
    pub divider_color: Option<SemanticToken>,
    /// Per-panel pressed-header highlight colour
    /// (`ExpansionPanel.highlightColor`, `expansion_panel.dart:86,115-122`):
    /// bound onto the header's pressed tint channels at spawn (SURF-01);
    /// `None` keeps the default ink-well highlights.
    pub highlight_color: Option<Color>,
    /// Header widget recipe (`ExpansionPanel.headerBuilder`,
    /// `expansion_panel.dart:89-90,395`), re-run with the expanded state
    /// on every toggle; replaces the painted `header` text.
    pub header_builder: Option<Md3ExpansionHeaderBuilder>,
    /// Body widget recipe (`ExpansionPanel.body`,
    /// `expansion_panel.dart:92-95`), replacing the string `body` rows;
    /// re-run on every `maintain_state: false` rebuild.
    pub body_builder: Option<Md3ExpansionContentBuilder>,
}

impl Md3ExpansionPanel {
    /// Creates a collapsed panel with the given header.
    ///
    /// Like Flutter's `ExpansionPanel`, tapping the header does not
    /// toggle the panel by default (`canTapOnHeader = false`,
    /// `expansion_panel.dart:83`); only the expand icon toggles unless
    /// [`Self::can_tap_on_header`] opts in.
    #[must_use]
    pub fn new(header: impl Into<String>) -> Self {
        Self {
            header: header.into(),
            body: Vec::new(),
            expanded: false,
            can_tap_on_header: false,
            value: None,
            background_color: None,
            expand_icon_color: None,
            divider_color: None,
            highlight_color: None,
            header_builder: None,
            body_builder: None,
        }
    }

    /// Appends one body row.
    #[must_use]
    pub fn row(mut self, row: impl Into<String>) -> Self {
        self.body.push(row.into());
        self
    }

    /// Appends several body rows.
    #[must_use]
    pub fn rows<I, S>(mut self, rows: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.body.extend(rows.into_iter().map(Into::into));
        self
    }

    /// Sets the initial expanded state.
    #[must_use]
    pub const fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// Sets whether tapping the header toggles the panel.
    #[must_use]
    pub const fn can_tap_on_header(mut self, can_tap: bool) -> Self {
        self.can_tap_on_header = can_tap;
        self
    }

    /// Assigns the radio identity (`ExpansionPanelRadio.value`,
    /// `expansion_panel.dart:158-160`). Values must be unique within a
    /// list (Flutter asserts this); resolution keeps the first match.
    #[must_use]
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Sets the per-panel surface colour (`backgroundColor`).
    #[must_use]
    pub const fn background_color(mut self, token: SemanticToken) -> Self {
        self.background_color = Some(token);
        self
    }

    /// Sets the per-panel expand-icon colour, overriding the list-level
    /// `expandIconColor` for this panel only.
    #[must_use]
    pub const fn expand_icon_color(mut self, token: SemanticToken) -> Self {
        self.expand_icon_color = Some(token);
        self
    }

    /// Sets the per-panel divider colour, overriding the list-level
    /// `dividerColor` for this panel only.
    #[must_use]
    pub const fn divider_color(mut self, token: SemanticToken) -> Self {
        self.divider_color = Some(token);
        self
    }

    /// Sets the per-panel highlight colour (`highlightColor`,
    /// `expansion_panel.dart:86`): tints the header's pressed state at
    /// spawn through the tile's pressed-tint channels (SURF-01).
    #[must_use]
    pub const fn highlight_color(mut self, color: Color) -> Self {
        self.highlight_color = Some(color);
        self
    }

    /// Sets the header widget recipe (`headerBuilder`,
    /// `expansion_panel.dart:89-90`): runs into the header label column
    /// at spawn and re-runs with the new expanded state on every
    /// toggle. Replaces the painted `header` string (which remains the
    /// accessibility label).
    #[must_use]
    pub fn header_builder<F>(mut self, builder: F) -> Self
    where
        F: Fn(bool, &mut ChildSpawnerCommands<'_>, &Md3Theme) + Send + Sync + 'static,
    {
        self.header_builder = Some(Md3ExpansionHeaderBuilder(std::sync::Arc::new(builder)));
        self
    }

    /// Sets the body widget recipe (`body`, `expansion_panel.dart:92-95`):
    /// runs into the panel body at spawn and on every
    /// `maintain_state: false` rebuild. Replaces the string `body` rows.
    #[must_use]
    pub fn body_builder<F>(mut self, builder: F) -> Self
    where
        F: Fn(&mut ChildSpawnerCommands<'_>, &Md3Theme) + Send + Sync + 'static,
    {
        self.body_builder = Some(Md3ExpansionContentBuilder(std::sync::Arc::new(builder)));
        self
    }
}

/// Marker on a panel-list gap node, carrying the configured gap size.
///
/// Gap nodes are always spawned (F54) and
/// [`sync_expansion_panel_gaps_system`] sets their height from the
/// neighbouring panels' expanded states.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3ExpansionPanelGap {
    /// Gap height in dp while a neighbouring panel is expanded.
    pub gap_dp: f32,
}

/// Marks the root of an [`Md3ExpansionPanelList`].
///
/// The frame system does not read this marker; the panel observer uses it to
/// enforce the radio (single-open) contract.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ExpansionPanelGroup {
    /// Whether only one panel may be open at a time.
    pub radio: bool,
}

/// Marks the wrapper node around one panel's [`Md3ExpansionTile`].
///
/// The wrapper carries the panel header metrics Flutter applies around
/// the header itself: a `48 dp` minimum height
/// (`_kPanelHeaderCollapsedHeight`, `expansion_panel.dart:19`) and the
/// animated expanded-header padding (top/bottom `16 dp` while expanded,
/// `0` while collapsed, `expansion_panel.dart:20-22, 425-428`). The
/// padding is driven through an [`AnimatedPaddingState`] on the same node.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ExpansionPanelWrapper;

/// Configured expanded-header padding of one panel wrapper (SURF-01).
///
/// Installed on every [`Md3ExpansionPanelWrapper`] at spawn with the
/// list's resolved `expandedHeaderPadding`, so the toggle observer
/// retargets the animated wrapper padding to the host's value instead
/// of the Flutter default on every toggle.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3ExpansionPanelHeaderPadding {
    /// Padding applied around the header while the panel is expanded.
    pub expanded: Md3EdgeInsets,
}

/// Radio identity of one panel wrapper (WP-21-4/E2).
///
/// Installed on every [`Md3ExpansionPanelWrapper`] at spawn with the
/// panel's [`Md3ExpansionPanel::value`] (`ExpansionPanelRadio.value`,
/// `expansion_panel.dart:158-160`); `None` for panels without an
/// identity. Hosts read it back instead of tracking panel indices.
#[derive(Component, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Md3ExpansionPanelIdentity {
    /// The panel's unique radio value, when assigned.
    pub value: Option<String>,
}

/// Builder for a Material Design 3 expansion panel list.
///
/// Flutter's `ExpansionPanelList` stacks panels inside one elevated
/// `Material` and inserts `16 dp` `MaterialGap`s around expanded panels
/// (`expansion_panel.dart:185-300, 370-490`).
///
/// The crate composes the panels from [`Md3ExpansionTile`]s inside
/// [`Md3ExpansionPanelWrapper`] nodes, so the expand/collapse motion,
/// colours, and accessibility state stay identical to a standalone tile.
/// The wrapper adds the panel-only header metrics: a `48 dp` minimum
/// height and the animated expanded-header padding
/// (`expansion_panel.dart:19-22, 425-433`).
///
/// ```ignore
/// Md3ExpansionPanelList::new()
///     .panel(Md3ExpansionPanel::new("Shipping").row("Main Street 1"))
///     .panel(Md3ExpansionPanel::new("Payment"))
///     .spawn(parent, theme);
/// ```
#[derive(Debug, Clone)]
pub struct Md3ExpansionPanelList {
    panels: Vec<Md3ExpansionPanel>,
    /// Desired initially-open panel index, resolved at spawn against the
    /// complete panel list (order-independent builder chaining).
    initial_open: Option<usize>,
    /// Desired initially-open panel radio `value`, resolved at spawn
    /// against the complete panel list. Mutually exclusive with
    /// [`Self::initial_open`]: the last of the two setters wins.
    initial_open_value: Option<String>,
    radio: bool,
    gap_dp: f32,
    elevation: ElevationLevel,
    label: Option<String>,
    animation_duration_ms: Option<u32>,
    expand_icon_color: Option<SemanticToken>,
    divider_color: Option<SemanticToken>,
    expanded_header_padding: Md3EdgeInsets,
}

impl Md3ExpansionPanelList {
    /// Creates an empty panel list at Material elevation 2.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            panels: Vec::new(),
            initial_open: None,
            initial_open_value: None,
            radio: false,
            gap_dp: EXPANSION_PANEL_GAP_DP,
            elevation: ElevationLevel::Level2,
            label: None,
            animation_duration_ms: None,
            expand_icon_color: None,
            divider_color: None,
            expanded_header_padding: EXPANSION_PANEL_EXPANDED_HEADER_PADDING,
        }
    }

    /// Appends one panel.
    #[must_use]
    pub fn panel(mut self, panel: Md3ExpansionPanel) -> Self {
        self.panels.push(panel);
        self
    }

    /// Appends several panels.
    #[must_use]
    pub fn panels<I>(mut self, panels: I) -> Self
    where
        I: IntoIterator<Item = Md3ExpansionPanel>,
    {
        self.panels.extend(panels);
        self
    }

    /// Allows at most one open panel at a time, like
    /// `ExpansionPanelList.radio` (`expansion_panel.dart:212-227`).
    #[must_use]
    pub const fn radio(mut self, radio: bool) -> Self {
        self.radio = radio;
        self
    }

    /// Opens the panel at `index` and collapses the others.
    ///
    /// The wish is stored and resolved at spawn against the complete
    /// panel list, so chaining `initial_open` before the panels are
    /// appended works regardless of call order. The last of
    /// [`Self::initial_open`]/[`Self::initial_open_value`] wins.
    #[must_use]
    pub fn initial_open(mut self, index: usize) -> Self {
        self.initial_open = Some(index);
        self.initial_open_value = None;
        self
    }

    /// Opens the panel whose [`Md3ExpansionPanel::value`] matches and
    /// collapses the others (WP-21-4/E2; Flutter's radio
    /// `initialOpenPanelValue`, `expansion_panel.dart:255-259,365-372`).
    ///
    /// Identity resolution replaces index tracking: panel order can
    /// change without retargeting the open panel. Duplicate values keep
    /// the first match (Flutter asserts uniqueness instead); no match
    /// collapses every panel.
    ///
    /// The wish is stored and resolved at spawn against the complete
    /// panel list, so it may be chained before `.panel(...)`. The last of
    /// [`Self::initial_open`]/[`Self::initial_open_value`] wins.
    #[must_use]
    pub fn initial_open_value(mut self, value: impl Into<String>) -> Self {
        self.initial_open_value = Some(value.into());
        self.initial_open = None;
        self
    }

    /// Sets the gap around expanded panels in density-independent pixels.
    #[must_use]
    pub const fn gap(mut self, gap_dp: f32) -> Self {
        self.gap_dp = gap_dp;
        self
    }

    /// Sets the surface elevation of the panel list.
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.elevation = elevation;
        self
    }

    /// Sets the accessible label of the panel list.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the expand/collapse animation duration for every panel
    /// (`ExpansionPanelList.animationDuration`, passed to the tiles).
    #[must_use]
    pub const fn animation_duration_ms(mut self, duration_ms: u32) -> Self {
        self.animation_duration_ms = Some(duration_ms);
        self
    }

    /// Sets the expand-icon colour for every panel
    /// (`ExpansionPanelList.expandIconColor`, applied in both states).
    #[must_use]
    pub const fn expand_icon_color(mut self, token: SemanticToken) -> Self {
        self.expand_icon_color = Some(token);
        self
    }

    /// Sets the divider colour for every panel
    /// (`ExpansionPanelList.dividerColor`, applied as the tile border).
    #[must_use]
    pub const fn divider_color(mut self, token: SemanticToken) -> Self {
        self.divider_color = Some(token);
        self
    }

    /// Sets the padding around every panel header while expanded
    /// (`ExpansionPanelList.expandedHeaderPadding`,
    /// `expansion_panel.dart:193,264,428`; SURF-01). The default is
    /// [`EXPANSION_PANEL_EXPANDED_HEADER_PADDING`] (8 dp top/bottom);
    /// non-finite or negative edges collapse to `0` at spawn.
    #[must_use]
    pub const fn expanded_header_padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.expanded_header_padding = padding;
        self
    }

    /// Sets the total vertical expanded-header padding in dp (SURF-01),
    /// split evenly above and below the header, like Flutter's default
    /// `EdgeInsets.symmetric(vertical: 64.0 - 48.0)` total of `16 dp`.
    #[must_use]
    pub const fn expanded_header_padding_dp(mut self, total_vertical_dp: f32) -> Self {
        let side = total_vertical_dp / 2.0;
        self.expanded_header_padding = Md3EdgeInsets::new(side, 0.0, side, 0.0);
        self
    }

    /// Spawns the panel list as a child of `parent` and returns its root.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the gap/wrapper/tile subtree per panel"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            mut panels,
            initial_open,
            initial_open_value,
            radio,
            gap_dp,
            elevation,
            label,
            animation_duration_ms,
            expand_icon_color,
            divider_color,
            expanded_header_padding,
        } = self;
        // Resolve the stored initial-open wish now, against the complete
        // panel list, so builder chaining order does not matter. A value
        // wish resolves by identity; an out-of-range index (or unmatched
        // value) collapses every panel, like the former eager setters.
        // `Some(None)` = a wish was stored but matched nothing (collapse
        // all); `None` = no wish, keep each panel's authored `expanded`.
        let resolved_open: Option<Option<usize>> = initial_open_value.as_ref().map_or_else(
            || initial_open.map(Some),
            |value| {
                Some(expansion_panel_open_index_for_value(
                    &panels
                        .iter()
                        .map(|panel| panel.value.clone())
                        .collect::<Vec<_>>(),
                    Some(value),
                ))
            },
        );
        if let Some(open) = resolved_open {
            for (panel_index, panel) in panels.iter_mut().enumerate() {
                panel.expanded = Some(panel_index) == open;
            }
        }
        let expanded_header_padding = sanitize_expanded_header_padding(expanded_header_padding);

        let mut a11y = Md3A11yMeta::new(Md3A11yRole::Region);
        if let Some(label) = &label {
            a11y = a11y.with_label(label.clone());
        }

        let mut root = parent.spawn((
            Md3ExpansionPanelGroup { radio },
            ThemeElevation::new(elevation),
            ThemeBackgroundColor::new(SemanticToken::Surface),
            BackgroundColor(theme.color_scheme().color(SemanticToken::Surface)),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..Node::default()
            },
            a11y,
        ));

        let gap_dp = gap_dp.max(0.0);
        // F55 (simplified): panel motion uses the CrossFade `fastOutSlowIn`
        // curve in both directions instead of the tile's `easeIn` default.
        let mut tile_style = Md3ExpansionTileStyle::default();
        if let Some(token) = expand_icon_color {
            tile_style.icon_color = token;
            tile_style.collapsed_icon_color = token;
        }
        if let Some(token) = divider_color {
            tile_style.border_color = token;
        }
        root.with_children(|child| {
            for (index, panel) in panels.iter().enumerate() {
                let previous_expanded = index
                    .checked_sub(1)
                    .and_then(|previous| panels.get(previous))
                    .is_some_and(|previous| previous.expanded);
                // F54: gap nodes always spawn (height 0 while neither
                // neighbour is expanded); the gap sync system tracks the
                // neighbouring tiles' states on every toggle. While the
                // gap is closed its divider child paints the
                // `MergeableMaterial` divider between the two slices
                // (`expansion_panel.dart:486-490`); the sync system
                // collapses it while the gap opens.
                if index > 0 {
                    let initial_height = if previous_expanded || panel.expanded {
                        gap_dp
                    } else {
                        1.0
                    };
                    let divider_color = theme
                        .color_scheme()
                        .color(divider_color.unwrap_or(SemanticToken::OutlineVariant));
                    let mut gap_node = child.spawn((
                        Md3ExpansionPanelGap { gap_dp },
                        BackgroundColor(Color::NONE),
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(initial_height),
                            flex_shrink: 0.0,
                            ..Node::default()
                        },
                        Pickable::IGNORE,
                    ));
                    gap_node.with_children(|divider_parent| {
                        divider_parent.spawn((
                            BackgroundColor(divider_color),
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(if initial_height > 1.0 { 0.0 } else { 1.0 }),
                                flex_shrink: 0.0,
                                ..Node::default()
                            },
                            Pickable::IGNORE,
                        ));
                    });
                }
                let tile_builder = panel_tile_builder(
                    panel,
                    tile_style,
                    animation_duration_ms,
                    expanded_header_padding,
                );
                // The panel wrapper mirrors Flutter's header
                // `ConstrainedBox(minHeight: 48)` inside an
                // `AnimatedContainer` whose margin animates to the
                // expanded-header padding (`expansion_panel.dart:425-433`):
                // the tile keeps its own motion, the wrapper carries the
                // panel-only metrics. The padding state starts settled at
                // the panel's initial state, exactly like Flutter's first
                // `AnimatedContainer` frame.
                let duration_secs = positive_or(
                    u32_to_f32(animation_duration_ms.unwrap_or(EXPANSION_TILE_DURATION_MS))
                        / 1000.0,
                    0.0,
                );
                let neutral_icon = expand_icon_color.is_none() && panel.expand_icon_color.is_none();
                let mut tile = Entity::PLACEHOLDER;
                let mut wrapper = child.spawn((
                    Md3ExpansionPanelWrapper,
                    Md3ExpansionPanelHeaderPadding {
                        expanded: expanded_header_padding,
                    },
                    Md3ExpansionPanelIdentity {
                        value: panel.value.clone(),
                    },
                    panel_header_padding_state(
                        panel.expanded,
                        expanded_header_padding,
                        duration_secs,
                    ),
                    Node {
                        width: Val::Percent(100.0),
                        min_height: Val::Px(EXPANSION_PANEL_HEADER_MIN_HEIGHT_DP),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Stretch,
                        flex_shrink: 0.0,
                        padding: panel_header_padding_rect(panel.expanded, expanded_header_padding),
                        ..Node::default()
                    },
                ));
                wrapper.with_children(|tile_parent| {
                    tile = tile_builder.spawn(tile_parent, theme);
                    if neutral_icon {
                        tile_parent
                            .commands_mut()
                            .entity(tile)
                            .insert(Md3ExpansionNeutralIcon);
                    }
                });
                child
                    .commands()
                    .entity(tile)
                    .observe(on_md3_expansion_panel_toggled);
            }
        });

        root.id()
    }
}

impl Default for Md3ExpansionPanelList {
    fn default() -> Self {
        Self::new()
    }
}

/// Builds the [`Md3ExpansionTile`] for one panel: per-panel colours
/// (WP-21-4/E2) override the list-level defaults for this tile only,
/// the panel header/body builder recipes are forwarded, and the motion
/// uses the `CrossFade` `fastOutSlowIn` curve in both directions.
fn panel_tile_builder(
    panel: &Md3ExpansionPanel,
    mut panel_style: Md3ExpansionTileStyle,
    animation_duration_ms: Option<u32>,
    expanded_header_padding: Md3EdgeInsets,
) -> Md3ExpansionTile {
    if let Some(token) = panel.expand_icon_color {
        panel_style.icon_color = token;
        panel_style.collapsed_icon_color = token;
    }
    if let Some(token) = panel.divider_color {
        panel_style.border_color = token;
    }
    if let Some(token) = panel.background_color {
        panel_style.background = Some(token);
        panel_style.collapsed_background = Some(token);
    }
    // Panels draw no tile borders (the list's divider takes that
    // role) and no right tile padding: Flutter's panel header row
    // ends at the `ExpandIcon`'s own end padding
    // (`expansion_panel.dart:401-425`), while the `16 dp` header
    // inset comes from the header widget itself.
    let mut tile_builder = Md3ExpansionTile::new(panel.header.clone())
        .children(panel.body.clone())
        .initially_expanded(panel.expanded)
        .can_tap_on_header(panel.can_tap_on_header)
        .tile_padding(Md3EdgeInsets::new(0.0, 0.0, 0.0, EXPANSION_TILE_PADDING_DP))
        // The expanded-header margin's bottom component sits between
        // header and body (see `panel_header_padding_rect`).
        .children_padding(Md3EdgeInsets::new(
            expanded_header_padding.bottom,
            0.0,
            0.0,
            0.0,
        ))
        .curve(EasingCurve::FastOutSlowIn)
        .reverse_curve(EasingCurve::FastOutSlowIn)
        .style(panel_style);
    tile_builder.show_borders = false;
    tile_builder.panel_crossfade = true;
    if let Some(duration_ms) = animation_duration_ms {
        tile_builder = tile_builder.duration_ms(duration_ms);
    }
    if let Some(builder) = &panel.header_builder {
        tile_builder = tile_builder.header_builder_arc(builder.clone());
    }
    if let Some(builder) = &panel.body_builder {
        tile_builder = tile_builder.content_builder_arc(builder.clone());
    }
    // SURF-01: `highlightColor` binds onto the header's pressed tint
    // channels (state-layer fade + stacked highlight) through the
    // tile's splash-colour plumbing, the crate's pressed-paint path.
    if let Some(color) = panel.highlight_color {
        tile_builder = tile_builder.splash_color(color);
    }
    tile_builder
}

/// Walks up from `entity` to the nearest [`Md3ExpansionPanelGroup`]
/// ancestor (tiles sit inside their [`Md3ExpansionPanelWrapper`], the
/// group root is the wrapper's parent).
fn panel_group_ancestor(
    entity: Entity,
    parents: &Query<&ChildOf>,
    groups: &Query<&Md3ExpansionPanelGroup>,
) -> Option<Entity> {
    let mut current = entity;
    loop {
        let parent = parents.get(current).ok()?.parent();
        if groups.get(parent).is_ok() {
            return Some(parent);
        }
        current = parent;
    }
}

/// Syncs a panel wrapper's animated padding and collapses the sibling
/// panels of a radio panel list.
///
/// The wrapper padding follows every toggle of its tile, including
/// collapse. The radio path below also applies it to siblings it closes
/// programmatically, which never emit their own [`Md3ExpansionChanged`].
///
/// It animates over the tile's transition duration with
/// `Curves.fastOutSlowIn`, mirroring Flutter's `AnimatedContainer` header
/// margin (`expansion_panel.dart:425-428`). The Foundation padding step
/// applies Reduced Motion snapping.
fn on_md3_expansion_panel_toggled(
    event: On<Md3ExpansionChanged>,
    groups: Query<&Md3ExpansionPanelGroup>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut tiles: Query<&mut Md3ExpansionTileState>,
    mut wrappers: Query<&mut AnimatedPaddingState>,
    paddings: Query<&Md3ExpansionPanelHeaderPadding>,
) {
    let tile = event.entity;
    let Ok(parent) = parents.get(tile) else {
        return;
    };
    let wrapper = parent.parent();
    // SURF-01: retarget to the wrapper's configured padding (installed
    // at spawn), falling back to the Flutter default for wrappers
    // assembled without the carrier.
    let configured = paddings
        .get(wrapper)
        .map_or(EXPANSION_PANEL_EXPANDED_HEADER_PADDING, |padding| {
            padding.expanded
        });
    if let Ok(state) = tiles.get(tile)
        && let Ok(mut padding) = wrappers.get_mut(wrapper)
    {
        padding.set_timed_padding(
            panel_header_padding_rect(event.expanded, configured),
            positive_or(state.duration_secs, 0.0),
            EasingCurve::FastOutSlowIn,
        );
    }

    if !event.expanded {
        return;
    }
    let Some(group) = panel_group_ancestor(tile, &parents, &groups) else {
        return;
    };
    let Ok(state) = groups.get(group) else {
        return;
    };
    if !state.radio {
        return;
    }
    let Ok(siblings) = children.get(group) else {
        return;
    };
    // Copy the sibling list so the tile/wrapper queries can be borrowed
    // freely while closing each sibling panel.
    let siblings: Vec<Entity> = siblings.iter().copied().collect();
    for sibling in siblings {
        if sibling == wrapper {
            continue;
        }
        // Resolve the tile inside the sibling wrapper (a sibling gap has
        // neither a tile nor wrapper children and is skipped).
        let sibling_tile = if tiles.get(sibling).is_ok() {
            Some(sibling)
        } else if let Ok(wrapper_children) = children.get(sibling) {
            wrapper_children
                .iter()
                .copied()
                .find(|child| tiles.get(*child).is_ok())
        } else {
            None
        };
        let Some(sibling_tile) = sibling_tile else {
            continue;
        };
        let Ok(mut sibling_state) = tiles.get_mut(sibling_tile) else {
            continue;
        };
        if !sibling_state.expanded {
            continue;
        }
        let sibling_duration = positive_or(sibling_state.duration_secs, 0.0);
        sibling_state.set_expanded(false);
        if let Ok(mut padding) = wrappers.get_mut(sibling) {
            padding.set_timed_padding(
                panel_header_padding_rect(false, configured),
                sibling_duration,
                EasingCurve::FastOutSlowIn,
            );
        }
    }
}

/// Syncs panel-list gap heights from the neighbouring tiles' states (F54).
///
/// A gap shows its configured height whenever the panel before or after it
/// is (being) expanded, and collapses to 0 otherwise — the end state
/// Flutter's animated `MaterialGap` reaches, applied immediately instead
/// of tweened.
pub fn sync_expansion_panel_gaps_system(
    mut gaps: Query<(Entity, &Md3ExpansionPanelGap, &mut Node, &ChildOf)>,
    groups: Query<&Children>,
    tiles: Query<&Md3ExpansionTileState>,
    mut dividers: Query<&mut Node, bevy::ecs::query::Without<Md3ExpansionPanelGap>>,
) {
    for (gap_entity, gap, mut node, child_of) in &mut gaps {
        let group = child_of.parent();
        let Ok(children) = groups.get(group) else {
            continue;
        };
        // Neighbouring tiles of this gap in document order: the last tile
        // before it and the first tile after it. Panels sit inside their
        // wrapper, so resolve each wrapper child to its tile first.
        let mut previous_expanded = false;
        let mut next_expanded = false;
        let mut passed_gap = false;
        for child in children.iter().copied() {
            if child == gap_entity {
                passed_gap = true;
                continue;
            }
            let child_expanded = tiles
                .get(child)
                .ok()
                .map(|state| state.expanded)
                .or_else(|| {
                    groups.get(child).ok().and_then(|wrapper_children| {
                        wrapper_children
                            .iter()
                            .copied()
                            .find_map(|wrapper_child| tiles.get(wrapper_child).ok())
                            .map(|state| state.expanded)
                    })
                });
            let Some(child_expanded) = child_expanded else {
                continue;
            };
            if passed_gap {
                next_expanded = child_expanded;
                break;
            }
            previous_expanded = child_expanded;
        }
        // Closed, the gap node is just the 1 dp divider's layout
        // height; open, it is the full material gap.
        let height = if previous_expanded || next_expanded {
            gap.gap_dp
        } else {
            1.0
        };
        let next_height = Val::Px(height.max(0.0));
        if node.height != next_height {
            node.height = next_height;
        }
        // The inter-panel divider shows only while the gap is closed.
        if let Ok(gap_children) = groups.get(gap_entity)
            && let Some(divider) = gap_children.first().copied()
            && let Ok(mut divider_node) = dividers.get_mut(divider)
        {
            let divider_height = Val::Px(if height > 1.0 { 0.0 } else { 1.0 });
            if divider_node.height != divider_height {
                divider_node.height = divider_height;
            }
        }
    }
}

/// Spawns an empty expansion panel list with the default configuration.
#[must_use]
pub fn md_expansion_panel_list(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
    Md3ExpansionPanelList::new().spawn(parent, theme)
}
