//! List item specification: heights, styles, kinds, state, and constants.

use bevy::ecs::component::Component;

use crate::foundations::color::SemanticToken;
use crate::foundations::typography::TypeScaleToken;

/// List-item visual density: the free Flutter `VisualDensity` value from
/// `foundations::visual_density`, re-exported so the list paths resolve
/// the single shared type.
pub use crate::foundations::visual_density::Md3VisualDensity;

/// Height of a one-line Material Design 3 list item.
pub const ONE_LINE_HEIGHT_DP: f32 = 56.0;

/// Height of a two-line Material Design 3 list item.
pub const TWO_LINE_HEIGHT_DP: f32 = 72.0;

/// Height of a three-line Material Design 3 list item.
pub const THREE_LINE_HEIGHT_DP: f32 = 88.0;

/// Horizontal padding at the start edge inside a list item.
///
/// Source: Flutter's M3 `ListTile` defaults resolve `contentPadding` to
/// `EdgeInsetsDirectional.only(start: 16.0, end: 24.0)`
/// (`list_tile.dart:1819`). Retained for compatibility; new code should
/// prefer [`LIST_ITEM_START_PADDING_DP`] (the same value).
pub const LIST_ITEM_PADDING_DP: f32 = 16.0;

/// Padding at the start edge inside a list item (16 dp).
///
/// Source: Flutter M3 `contentPadding` start inset (`list_tile.dart:1819`).
pub const LIST_ITEM_START_PADDING_DP: f32 = 16.0;

/// Padding at the end edge inside a list item (24 dp).
///
/// Source: Flutter M3 `contentPadding` end inset (`list_tile.dart:1819`):
/// the trailing slot sits 24 dp from the end edge, not the symmetric 16 dp
/// earlier revisions used.
pub const LIST_ITEM_END_PADDING_DP: f32 = 24.0;

/// Gap between the leading, content, and trailing slots of a list item.
///
/// Source: Flutter's default `horizontalTitleGap` is 16 dp
/// (`list_tile.dart:1029`); the effective gap additionally reacts to the
/// visual density (see [`Md3ListItemSpec::effective_gap_dp`]).
pub const LIST_ITEM_SLOT_GAP_DP: f32 = 16.0;

/// Minimum width reserved for the leading slot of a list item (24 dp).
///
/// Source: Flutter M3 `minLeadingWidth` (`list_tile.dart:1820`); the title
/// starts at `max(minLeadingWidth, leading.width) + gap`
/// (`list_tile.dart:1597-1599`).
pub const LIST_ITEM_MIN_LEADING_WIDTH_DP: f32 = 24.0;

/// Minimum reserve between the end of the title and the end edge of a list
/// item (32 dp, gap included).
///
/// Source: Flutter computes
/// `adjustedTrailingWidth = max(trailing.width + gap, 32.0)`
/// (`list_tile.dart:1601-1603`), so the trailing slot's own minimum width is
/// this reserve minus the effective gap.
pub const LIST_ITEM_MIN_TRAILING_RESERVE_DP: f32 = 32.0;

/// Minimum vertical padding above and below the title/subtitle block (8 dp).
///
/// Source: Flutter M3 `minVerticalPadding` (`list_tile.dart:1821`); a tile
/// is at least `max(targetHeight, contentHeight + 2 * minVerticalPadding)`
/// high (`list_tile.dart:1620`).
pub const LIST_ITEM_MIN_VERTICAL_PADDING_DP: f32 = 8.0;

/// Fraction of a text token's line height used as the spawn-time baseline
/// approximation for list-tile title/supporting placement.
///
/// Flutter positions the two text rows by their baselines
/// (`targetTitleY`/`targetSubtitleY`, `list_tile.dart:1629-1634`) using the
/// laid-out text's ascent. `bevy_ui` has no baseline at spawn time, so the
/// initial spawn uses three quarters of the token line height; once text is
/// shaped, `sync_md3_list_item_text_baselines_system` (SURF-04) refines the
/// offsets from the measured `TextLayoutInfo` glyph baselines and logical
/// text extents.
pub const LIST_ITEM_BASELINE_FRACTION: f32 = 0.75;

/// Resolves the spawn-time approximated baseline offset of a text row.
///
/// The offset derives from its token line height in dp (see
/// [`LIST_ITEM_BASELINE_FRACTION`]); post-layout refinement replaces it
/// with the measured shaped baseline. Invalid (non-finite or negative)
/// line heights repair to a zero offset.
#[must_use]
pub const fn list_item_baseline_dp(line_height_dp: f32) -> f32 {
    if line_height_dp.is_finite() && line_height_dp > 0.0 {
        line_height_dp * LIST_ITEM_BASELINE_FRACTION
    } else {
        0.0
    }
}

/// Repairs a stored dp measurement to a finite, non-negative value.
const fn sanitize_non_negative_dp(value_dp: f32) -> f32 {
    if value_dp.is_finite() && value_dp > 0.0 {
        value_dp
    } else {
        0.0
    }
}

/// Corner radius of an item in a segmented list.
pub const SEGMENTED_ITEM_RADIUS_DP: f32 = 12.0;

/// Extra horizontal slot gap of an expressive list item (dp).
///
/// Expressive items promise stronger spacing on top of the baseline
/// 16 dp `horizontalTitleGap`; the bonus widens every slot gap without
/// changing the height tiers or the Flutter baseline targets.
pub(super) const EXPRESSIVE_SLOT_GAP_BONUS_DP: f32 = 4.0;

/// Text-line count and resulting height of a list item.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ListItemLines {
    /// One line of text, 56 dp high.
    #[default]
    OneLine,
    /// Two lines of text, 72 dp high.
    TwoLine,
    /// Three lines of text, 88 dp high.
    ThreeLine,
}

impl Md3ListItemLines {
    /// Every line count in ascending height order.
    pub const ALL: [Self; 3] = [Self::OneLine, Self::TwoLine, Self::ThreeLine];

    /// Resolves the item height in density-independent pixels.
    #[must_use]
    pub const fn height_dp(self) -> f32 {
        match self {
            Self::OneLine => ONE_LINE_HEIGHT_DP,
            Self::TwoLine => TWO_LINE_HEIGHT_DP,
            Self::ThreeLine => THREE_LINE_HEIGHT_DP,
        }
    }

    /// Resolves the dense item height in density-independent pixels.
    ///
    /// Source: Flutter `ListTile` dense defaults are `48.0`, `64.0`, and
    /// `76.0` for one, two, and three lines (`list_tile.dart:746-749,
    /// 1493-1503`).
    #[must_use]
    pub const fn dense_height_dp(self) -> f32 {
        match self {
            Self::OneLine => 48.0,
            Self::TwoLine => 64.0,
            Self::ThreeLine => 76.0,
        }
    }
}

/// Visual generation of a Material Design 3 list.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ListItemStyle {
    /// Baseline Material Design 3 list item.
    #[default]
    Baseline,
    /// Material Expressive list item with stronger type and spacing:
    /// emphasized type tokens and a wider slot gap (see
    /// [`Md3ListItemSpec::headline_type_token`] /
    /// [`Md3ListItemSpec::effective_gap_dp`]). Combined with
    /// [`Md3ListItemKind::Segmented`] it also paints the separated
    /// container surface (see
    /// [`Md3ListItemSpec::paints_separated_surface`]); baseline
    /// segmented tiles keep Flutter's plain `Surface` paint.
    Expressive,
}

impl Md3ListItemStyle {
    /// Every list style in stable order.
    pub const ALL: [Self; 2] = [Self::Baseline, Self::Expressive];

    /// Returns `true` for [`Self::Expressive`].
    #[must_use]
    pub const fn is_expressive(self) -> bool {
        matches!(self, Self::Expressive)
    }
}

/// Shape/grouping of a Material Design 3 list.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ListItemKind {
    /// Flat list without individual item outlines.
    #[default]
    Standard,
    /// Segmented list with rounded, separated items.
    Segmented,
}

impl Md3ListItemKind {
    /// Every list kind in stable order.
    pub const ALL: [Self; 2] = [Self::Standard, Self::Segmented];

    /// Returns `true` for [`Self::Segmented`].
    #[must_use]
    pub const fn is_segmented(self) -> bool {
        matches!(self, Self::Segmented)
    }
}

/// Vertical placement of a list tile's leading/trailing slots relative to
/// the title block, mirroring Flutter's `ListTileTitleAlignment`
/// (`list_tile.dart:96-164`).
///
/// The enum only governs where the leading and trailing slots sit. The
/// title block stays centred only on tiles without supporting text; with
/// supporting text it follows Flutter's baseline targets instead (see
/// [`Md3ListItemSpec::text_offsets_dp`]).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ListTitleAlignment {
    /// Slots align to the top on three-line tiles and centre otherwise.
    ///
    /// This is the Material 3 default (`list_tile.dart:975-980`).
    #[default]
    ThreeLine,
    /// Slots sit 16 dp below the tile top on tall tiles (> 72 dp); the
    /// trailing slot centres and the leading slot centres (never lower
    /// than the 16 dp offset cap) on shorter tiles
    /// (`list_tile.dart:149-156`).
    TitleHeight,
    /// Slot tops sit at the minimum vertical padding (8 dp) below the tile
    /// top (`list_tile.dart:161`, `minVerticalPadding` 8 at `:1821`).
    Top,
    /// Slots centre against the title block (`list_tile.dart:162`).
    Center,
    /// Slot bottoms sit 8 dp above the tile bottom (`list_tile.dart:163`).
    Bottom,
}

impl Md3ListTitleAlignment {
    /// Every title alignment in stable order.
    pub const ALL: [Self; 5] = [
        Self::ThreeLine,
        Self::TitleHeight,
        Self::Top,
        Self::Center,
        Self::Bottom,
    ];
}

/// Vertical offsets of the title/supporting text rows inside a list tile,
/// resolved by [`Md3ListItemSpec::text_offsets_dp`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Md3ListItemTextOffsets {
    /// Top offset of the title row from the tile top in dp (Flutter's
    /// `idealTitleY`, or `minVerticalPadding` in compact mode,
    /// `list_tile.dart:1638,1656`).
    pub title_top_dp: f32,
    /// Top offset of the supporting row from the tile top in dp (Flutter's
    /// `idealSubtitleY`, or `minVerticalPadding + titleHeight` in compact
    /// mode, `list_tile.dart:1639,1650`).
    pub subtitle_top_dp: f32,
    /// Gap between the title row's bottom and the supporting row's top in
    /// dp, clamped at zero: the flex `row_gap` that realizes
    /// [`Self::subtitle_top_dp`] inside a column content node.
    pub subtitle_gap_dp: f32,
    /// Whether Flutter's compact fallback engaged (`list_tile.dart:1641-1643`).
    pub compact: bool,
    /// Tile height Flutter lays out at: the density-adjusted target tier,
    /// or `2 * minVerticalPadding + titleHeight + subtitleHeight` in compact
    /// mode (`list_tile.dart:1653-1655`).
    pub tile_height_dp: f32,
}

/// Backend-neutral specification of a list item.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Md3ListItemSpec {
    /// Baseline or expressive generation.
    pub style: Md3ListItemStyle,
    /// Standard or segmented grouping.
    pub kind: Md3ListItemKind,
    /// Number of text lines; selects the height tier.
    pub lines: Md3ListItemLines,
    /// Visual density preset adjusting the height tier and the slot gap.
    pub visual_density: Md3VisualDensity,
    /// Vertical placement of the leading/trailing slots.
    pub title_alignment: Md3ListTitleAlignment,
    /// Explicit minimum tile height in dp, replacing the density-adjusted
    /// tier when set to a positive finite value (Flutter's `minTileHeight`,
    /// `list_tile.dart:742-750,1503`).
    pub min_tile_height: Option<f32>,
}

impl Md3ListItemSpec {
    /// Creates a specification from its parts.
    ///
    /// The density, alignment, and minimum-height fields take their
    /// Flutter defaults (standard density, three-line alignment in
    /// Material 3, no explicit minimum); use the setters to override them.
    #[must_use]
    pub const fn new(
        style: Md3ListItemStyle,
        kind: Md3ListItemKind,
        lines: Md3ListItemLines,
    ) -> Self {
        Self {
            style,
            kind,
            lines,
            visual_density: Md3VisualDensity::STANDARD,
            title_alignment: Md3ListTitleAlignment::ThreeLine,
            min_tile_height: None,
        }
    }

    /// Creates a baseline, standard item with the given line count.
    #[must_use]
    pub const fn baseline(lines: Md3ListItemLines) -> Self {
        Self::new(Md3ListItemStyle::Baseline, Md3ListItemKind::Standard, lines)
    }

    /// Creates an expressive, standard item with the given line count.
    #[must_use]
    pub const fn expressive(lines: Md3ListItemLines) -> Self {
        Self::new(
            Md3ListItemStyle::Expressive,
            Md3ListItemKind::Standard,
            lines,
        )
    }

    /// Creates a baseline, segmented item with the given line count.
    #[must_use]
    pub const fn baseline_segmented(lines: Md3ListItemLines) -> Self {
        Self::new(
            Md3ListItemStyle::Baseline,
            Md3ListItemKind::Segmented,
            lines,
        )
    }

    /// Creates an expressive, segmented item with the given line count.
    #[must_use]
    pub const fn expressive_segmented(lines: Md3ListItemLines) -> Self {
        Self::new(
            Md3ListItemStyle::Expressive,
            Md3ListItemKind::Segmented,
            lines,
        )
    }

    /// Resolves the fixed item height in density-independent pixels.
    #[must_use]
    pub const fn height_dp(self) -> f32 {
        self.lines.height_dp()
    }

    /// Resolves the target tile height: the lower bound the tile lays out
    /// at, with taller content growing it (Flutter:
    /// `tileHeight = max(_targetTileHeight, content + 2 * minVerticalPadding)`,
    /// `list_tile.dart:1620`).
    ///
    /// An explicit positive finite `min_tile_height` replaces the tier
    /// entirely (`_targetTileHeight = _minTileHeight ?? _defaultTileHeight`,
    /// `list_tile.dart:1503`); otherwise the tier (dense or standard) is
    /// adjusted by the visual density's vertical component
    /// (`list_tile.dart:1493-1500`). Invalid stored values (non-finite or
    /// non-positive) are repaired to the density-adjusted tier instead of
    /// propagating into layout.
    #[must_use]
    pub const fn target_height_dp(self, dense: bool) -> f32 {
        if let Some(min_height) = self.min_tile_height
            && min_height.is_finite()
            && min_height > 0.0
        {
            return min_height;
        }
        let tier = if dense {
            self.lines.dense_height_dp()
        } else {
            self.lines.height_dp()
        };
        let adjusted = tier + self.visual_density.height_adjustment_dp();
        if adjusted.is_finite() && adjusted > 0.0 {
            adjusted
        } else {
            tier
        }
    }

    /// Resolves the effective gap between slots in dp: the 16 dp
    /// `horizontalTitleGap` plus the visual-density adjustment
    /// (`list_tile.dart:1029,1407`), and the expressive bonus for
    /// expressive items. Never negative.
    #[must_use]
    pub const fn effective_gap_dp(self) -> f32 {
        let baseline_gap =
            LIST_ITEM_SLOT_GAP_DP + self.visual_density.horizontal_gap_adjustment_dp();
        let gap = if self.style.is_expressive() {
            baseline_gap + EXPRESSIVE_SLOT_GAP_BONUS_DP
        } else {
            baseline_gap
        };
        if gap.is_finite() && gap > 0.0 {
            gap
        } else {
            0.0
        }
    }

    /// Returns `true` when the item paints a separated surface instead
    /// of the host `Surface`: the expressive segmented generation.
    ///
    /// Baseline segmented tiles deliberately keep the Flutter
    /// `ListTile` paint (`scheme.surface` backing material, selected
    /// and unselected alike); the separated container fill is the
    /// documented expressive-segmented look (`rounded, separated`
    /// items on a contrasting container), which is invisible over a
    /// same-coloured `Surface` backing.
    #[must_use]
    pub const fn paints_separated_surface(self) -> bool {
        self.style.is_expressive() && self.kind.is_segmented()
    }

    /// Resolves the default tile background token before explicit
    /// theme/widget tile colours win: the separated
    /// `surfaceContainerLow` for expressive segmented items, plain
    /// `surface` otherwise.
    #[must_use]
    pub const fn default_background_token(self) -> SemanticToken {
        if self.paints_separated_surface() {
            SemanticToken::SurfaceContainerLow
        } else {
            SemanticToken::Surface
        }
    }

    /// Resolves the headline type token: the emphasized body token for
    /// expressive items (same size/line height as baseline, heavier
    /// weight), the baseline token otherwise.
    #[must_use]
    pub const fn headline_type_token(self) -> TypeScaleToken {
        if self.style.is_expressive() {
            TypeScaleToken::BodyLargeEmphasized
        } else {
            TypeScaleToken::BodyLarge
        }
    }

    /// Resolves the supporting type token, mirroring
    /// [`Self::headline_type_token`] one step down the scale.
    #[must_use]
    pub const fn supporting_type_token(self) -> TypeScaleToken {
        if self.style.is_expressive() {
            TypeScaleToken::BodyMediumEmphasized
        } else {
            TypeScaleToken::BodyMedium
        }
    }

    /// Resolves Flutter's title/supporting row offsets for a tile that has
    /// supporting text (`list_tile.dart:1629-1656`).
    ///
    /// The target baselines are 32/52 dp (standard two-line), 28/48 dp
    /// (dense two-line or standard three-line), or 22/42 dp (dense
    /// three-line), with the subtitle target additionally shifted by
    /// `visualDensity.vertical * 2`. Overlap between the rows is split
    /// evenly (`halfOverlap`); if the ideal title top would go above
    /// [`LIST_ITEM_MIN_VERTICAL_PADDING_DP`] or the subtitle would end
    /// within that padding of the target tile bottom, Flutter's compact
    /// fallback stacks the rows at the minimum padding instead.
    ///
    /// `bevy_ui` columns cannot place rows absolutely, so callers apply
    /// [`Md3ListItemTextOffsets::title_top_dp`] as the content node's top
    /// margin and [`Md3ListItemTextOffsets::subtitle_gap_dp`] as its
    /// `row_gap`. The spawn formulas use the token line heights and the
    /// [`list_item_baseline_dp`] approximation; `Md3ListItem` refines the
    /// content offsets from measured shaped text baselines and logical
    /// heights in `PostLayout` (SURF-04), while headless/unshaped tiles
    /// keep these spawn values. Tiles without supporting text keep
    /// Flutter's centred title (`list_tile.dart:1619-1621`) and must not
    /// use these offsets.
    #[must_use]
    pub const fn text_offsets_dp(
        self,
        dense: bool,
        title_height_dp: f32,
        subtitle_height_dp: f32,
        title_baseline_dp: f32,
        subtitle_baseline_dp: f32,
    ) -> Md3ListItemTextOffsets {
        let three_line = matches!(self.lines, Md3ListItemLines::ThreeLine);
        let target_height_dp = self.target_height_dp(dense);
        let title_height_dp = sanitize_non_negative_dp(title_height_dp);
        let subtitle_height_dp = sanitize_non_negative_dp(subtitle_height_dp);
        let title_baseline_dp = sanitize_non_negative_dp(title_baseline_dp);
        let subtitle_baseline_dp = sanitize_non_negative_dp(subtitle_baseline_dp);

        let title_target_baseline_dp = if three_line {
            if dense { 22.0 } else { 28.0 }
        } else if dense {
            28.0
        } else {
            32.0
        };
        let subtitle_target_baseline_dp = self.visual_density.vertical().mul_add(
            2.0,
            if three_line {
                if dense { 42.0 } else { 48.0 }
            } else if dense {
                48.0
            } else {
                52.0
            },
        );

        let target_title_y = title_target_baseline_dp - title_baseline_dp;
        let target_subtitle_y = subtitle_target_baseline_dp - subtitle_baseline_dp;
        // Prevent overlap by moving both rows apart by the same distance
        // (`list_tile.dart:1635-1639`).
        let overlap_dp = target_title_y + title_height_dp - target_subtitle_y;
        let half_overlap_dp = if overlap_dp > 0.0 {
            overlap_dp / 2.0
        } else {
            0.0
        };
        let ideal_title_y = target_title_y - half_overlap_dp;
        let ideal_subtitle_y = target_subtitle_y + half_overlap_dp;

        let compact = ideal_title_y < LIST_ITEM_MIN_VERTICAL_PADDING_DP
            || ideal_subtitle_y + subtitle_height_dp + LIST_ITEM_MIN_VERTICAL_PADDING_DP
                > target_height_dp;
        let (resolved_title_top_dp, resolved_subtitle_top_dp, resolved_tile_height_dp) = if compact
        {
            (
                LIST_ITEM_MIN_VERTICAL_PADDING_DP,
                LIST_ITEM_MIN_VERTICAL_PADDING_DP + title_height_dp,
                2.0f32.mul_add(
                    LIST_ITEM_MIN_VERTICAL_PADDING_DP,
                    title_height_dp + subtitle_height_dp,
                ),
            )
        } else {
            (ideal_title_y, ideal_subtitle_y, target_height_dp)
        };
        let subtitle_gap_dp = resolved_subtitle_top_dp - (resolved_title_top_dp + title_height_dp);

        Md3ListItemTextOffsets {
            title_top_dp: resolved_title_top_dp,
            subtitle_top_dp: resolved_subtitle_top_dp,
            subtitle_gap_dp: if subtitle_gap_dp > 0.0 {
                subtitle_gap_dp
            } else {
                0.0
            },
            compact,
            tile_height_dp: resolved_tile_height_dp,
        }
    }

    /// Resolves the top padding of the title row for a tile with supporting
    /// text: [`Md3ListItemTextOffsets::title_top_dp`] of
    /// [`Self::text_offsets_dp`].
    #[must_use]
    pub const fn title_top_padding_dp(
        self,
        dense: bool,
        title_height_dp: f32,
        subtitle_height_dp: f32,
        title_baseline_dp: f32,
        subtitle_baseline_dp: f32,
    ) -> f32 {
        self.text_offsets_dp(
            dense,
            title_height_dp,
            subtitle_height_dp,
            title_baseline_dp,
            subtitle_baseline_dp,
        )
        .title_top_dp
    }

    /// Sets the style.
    #[must_use]
    pub const fn style(mut self, style: Md3ListItemStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets the grouping kind.
    #[must_use]
    pub const fn kind(mut self, kind: Md3ListItemKind) -> Self {
        self.kind = kind;
        self
    }

    /// Sets the line count.
    #[must_use]
    pub const fn lines(mut self, lines: Md3ListItemLines) -> Self {
        self.lines = lines;
        self
    }

    /// Sets the visual density preset.
    #[must_use]
    pub const fn visual_density(mut self, visual_density: Md3VisualDensity) -> Self {
        self.visual_density = visual_density;
        self
    }

    /// Sets the title alignment for the leading/trailing slots.
    #[must_use]
    pub const fn title_alignment(mut self, title_alignment: Md3ListTitleAlignment) -> Self {
        self.title_alignment = title_alignment;
        self
    }

    /// Sets the explicit minimum tile height in dp, or clears it with
    /// `None` to fall back to the density-adjusted tier.
    #[must_use]
    pub const fn min_tile_height(mut self, min_tile_height: Option<f32>) -> Self {
        self.min_tile_height = min_tile_height;
        self
    }
}

/// Stable logical index of a materialized list item.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ListItemIndex(pub usize);

/// Runtime selection state of a spawned [`Md3List`](super::container::Md3List).
///
/// The list is the single owner of the selected index. Activating a generated
/// item through the stock `bevy_ui_widgets` button pipeline moves this state,
/// mirrors [`Md3Selected`](crate::core::states::Md3Selected) onto the items, and emits
/// [`Md3SelectionChanged`](crate::core::events::Md3SelectionChanged)
/// (`material_ui` `ListTile` treats selection as host-owned state, but the
/// generated gallery lists are interactive single-selection lists, so the
/// container must own it).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ListState {
    /// Index of the selected item, or `None` when nothing is selected.
    pub selected_index: Option<usize>,
}

impl Md3ListState {
    /// Creates an empty list state.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            selected_index: None,
        }
    }

    /// Creates a list state with `index` selected.
    #[must_use]
    pub const fn with_selected(index: usize) -> Self {
        Self {
            selected_index: Some(index),
        }
    }

    /// Returns `true` when `index` is selected.
    #[must_use]
    pub const fn is_selected(self, index: usize) -> bool {
        matches!(self.selected_index, Some(selected) if selected == index)
    }

    /// Selects `index`. Returns `true` when the selection changed.
    pub const fn select(&mut self, index: usize) -> bool {
        if self.is_selected(index) {
            false
        } else {
            self.selected_index = Some(index);
            true
        }
    }

    /// Clears the selection. Returns `true` when something was selected.
    pub const fn clear(&mut self) -> bool {
        if self.selected_index.is_some() {
            self.selected_index = None;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        LIST_ITEM_BASELINE_FRACTION, LIST_ITEM_MIN_VERTICAL_PADDING_DP, LIST_ITEM_SLOT_GAP_DP,
        Md3ListItemLines, Md3ListItemSpec, Md3VisualDensity, list_item_baseline_dp,
    };
    use crate::foundations::color::SemanticToken;
    use crate::foundations::typography::TypeScaleToken;

    #[test]
    fn target_height_tracks_flutter_density_and_min_tile_height() {
        // Flutter tiers (`list_tile.dart:1493-1500`): standard 56/72/88,
        // dense 48/64/76; density adds `vertical * 4` (`theme_data.dart:3307`).
        let standard = Md3ListItemSpec::baseline(Md3ListItemLines::OneLine);
        assert_eq!(standard.target_height_dp(false), 56.0);
        assert_eq!(standard.target_height_dp(true), 48.0);

        let comfortable = standard.visual_density(Md3VisualDensity::COMFORTABLE);
        assert_eq!(comfortable.target_height_dp(false), 52.0);
        let compact = standard.visual_density(Md3VisualDensity::COMPACT);
        assert_eq!(compact.target_height_dp(false), 48.0);
        assert_eq!(compact.target_height_dp(true), 40.0);

        // An explicit minTileHeight replaces the tier (`list_tile.dart:1503`),
        // and invalid values repair back to the tier.
        let explicit = compact.min_tile_height(Some(64.0));
        assert_eq!(explicit.target_height_dp(false), 64.0);
        let invalid = compact.min_tile_height(Some(f32::NAN));
        assert_eq!(invalid.target_height_dp(false), 48.0);
        let cleared = explicit.min_tile_height(None);
        assert_eq!(cleared.target_height_dp(false), 48.0);
    }

    #[test]
    fn expressive_segmented_separates_surface_and_stronger_type() {
        // Baseline segmented keeps the Flutter Surface paint.
        let baseline_segmented = Md3ListItemSpec::baseline_segmented(Md3ListItemLines::TwoLine);
        assert!(!baseline_segmented.paints_separated_surface());
        assert_eq!(
            baseline_segmented.default_background_token(),
            SemanticToken::Surface
        );
        assert_eq!(
            baseline_segmented.headline_type_token(),
            TypeScaleToken::BodyLarge
        );

        // Expressive segmented paints the separated container, uses
        // emphasized type, and widens the slot gap by the bonus.
        let expressive_segmented = Md3ListItemSpec::expressive_segmented(Md3ListItemLines::TwoLine);
        assert!(expressive_segmented.paints_separated_surface());
        assert_eq!(
            expressive_segmented.default_background_token(),
            SemanticToken::SurfaceContainerLow
        );
        assert_eq!(
            expressive_segmented.headline_type_token(),
            TypeScaleToken::BodyLargeEmphasized
        );
        assert_eq!(
            expressive_segmented.supporting_type_token(),
            TypeScaleToken::BodyMediumEmphasized
        );
        assert_eq!(
            expressive_segmented.effective_gap_dp(),
            baseline_segmented.effective_gap_dp() + super::EXPRESSIVE_SLOT_GAP_BONUS_DP
        );

        // Expressive standard keeps Surface but still gets the
        // stronger type/gap (style is not segmented-only).
        let expressive_standard = Md3ListItemSpec::expressive(Md3ListItemLines::TwoLine);
        assert!(!expressive_standard.paints_separated_surface());
        assert_eq!(
            expressive_standard.default_background_token(),
            SemanticToken::Surface
        );
        assert_eq!(
            expressive_standard.headline_type_token(),
            TypeScaleToken::BodyLargeEmphasized
        );
        assert!(expressive_standard.effective_gap_dp() > baseline_segmented.effective_gap_dp());
    }

    #[test]
    fn effective_gap_tracks_the_density_adjustment() {
        // `horizontalTitleGap` 16 (`list_tile.dart:1029`) plus
        // `visualDensity.horizontal * 2` (`list_tile.dart:1407`).
        let standard = Md3ListItemSpec::baseline(Md3ListItemLines::OneLine);
        assert!((standard.effective_gap_dp() - LIST_ITEM_SLOT_GAP_DP).abs() < f32::EPSILON);
        assert_eq!(
            standard
                .visual_density(Md3VisualDensity::COMFORTABLE)
                .effective_gap_dp(),
            14.0
        );
        assert_eq!(
            standard
                .visual_density(Md3VisualDensity::COMPACT)
                .effective_gap_dp(),
            12.0
        );
    }

    #[test]
    fn text_offsets_track_flutter_baseline_targets() {
        // Title/subtitle token line heights: bodyLarge 24, bodyMedium 20
        // (`typography.rs`); baselines approximate at 3/4 of the line height.
        let title_height = 24.0;
        let subtitle_height = 20.0;
        let title_baseline = list_item_baseline_dp(title_height);
        let subtitle_baseline = list_item_baseline_dp(subtitle_height);
        assert_eq!(title_baseline, 18.0);
        assert_eq!(subtitle_baseline, 15.0);
        assert!((LIST_ITEM_BASELINE_FRACTION - 0.75).abs() < f32::EPSILON);
        assert_eq!(list_item_baseline_dp(f32::NAN), 0.0);

        // Two-line, standard (`list_tile.dart:1630-1632`: baselines 32/52):
        // raw tops 14/37 overlap by 1, split evenly -> 13.5/37.5.
        let two_line = Md3ListItemSpec::baseline(Md3ListItemLines::TwoLine);
        let offsets = two_line.text_offsets_dp(
            false,
            title_height,
            subtitle_height,
            title_baseline,
            subtitle_baseline,
        );
        assert_eq!(offsets.title_top_dp, 13.5);
        assert_eq!(offsets.subtitle_top_dp, 37.5);
        assert_eq!(offsets.subtitle_gap_dp, 0.0);
        assert!(!offsets.compact);
        assert_eq!(offsets.tile_height_dp, 72.0);
        assert_eq!(
            two_line.title_top_padding_dp(
                false,
                title_height,
                subtitle_height,
                title_baseline,
                subtitle_baseline,
            ),
            13.5
        );

        // Dense two-line and standard three-line share the 28/48 targets
        // (`list_tile.dart:1630-1632`) -> 9.5/33.5 on their own tiers.
        let dense_two = two_line.text_offsets_dp(
            true,
            title_height,
            subtitle_height,
            title_baseline,
            subtitle_baseline,
        );
        assert_eq!(dense_two.title_top_dp, 9.5);
        assert_eq!(dense_two.subtitle_top_dp, 33.5);
        assert!(!dense_two.compact);
        assert_eq!(dense_two.tile_height_dp, 64.0);

        let three_line = Md3ListItemSpec::baseline(Md3ListItemLines::ThreeLine).text_offsets_dp(
            false,
            title_height,
            subtitle_height,
            title_baseline,
            subtitle_baseline,
        );
        assert_eq!(three_line.title_top_dp, 9.5);
        assert_eq!(three_line.subtitle_top_dp, 33.5);
        assert!(!three_line.compact);
        assert_eq!(three_line.tile_height_dp, 88.0);

        // The subtitle target shifts by `visualDensity.vertical * 2`
        // (`list_tile.dart:1633`): compact density (-2) moves it up 4 dp,
        // the overlap grows by 4 and splits to 11.5/35.5.
        let compact_density = two_line
            .visual_density(Md3VisualDensity::COMPACT)
            .text_offsets_dp(
                false,
                title_height,
                subtitle_height,
                title_baseline,
                subtitle_baseline,
            );
        assert_eq!(compact_density.title_top_dp, 11.5);
        assert_eq!(compact_density.subtitle_top_dp, 35.5);
        assert!(!compact_density.compact);
        assert_eq!(compact_density.tile_height_dp, 64.0);
    }

    #[test]
    fn text_offsets_fall_back_to_compact_mode() {
        let title_height = 24.0;
        let subtitle_height = 20.0;
        let title_baseline = list_item_baseline_dp(title_height);
        let subtitle_baseline = list_item_baseline_dp(subtitle_height);

        // Dense three-line targets (22/42, `list_tile.dart:1630-1632`) put
        // the ideal title top at 3.5 dp, above the 8 dp minimum padding:
        // compact mode stacks at 8 / 8 + titleHeight and the tile is
        // `2 * 8 + 24 + 20 = 60` (`list_tile.dart:1650-1656`).
        let dense_three = Md3ListItemSpec::baseline(Md3ListItemLines::ThreeLine).text_offsets_dp(
            true,
            title_height,
            subtitle_height,
            title_baseline,
            subtitle_baseline,
        );
        assert!(dense_three.compact);
        assert!(
            (dense_three.title_top_dp - LIST_ITEM_MIN_VERTICAL_PADDING_DP).abs() < f32::EPSILON
        );
        assert_eq!(dense_three.subtitle_top_dp, 32.0);
        assert_eq!(dense_three.subtitle_gap_dp, 0.0);
        assert_eq!(dense_three.tile_height_dp, 60.0);

        // An overlong title baseline drives the ideal top below the
        // minimum on its own (`list_tile.dart:1642`).
        let overlong_baseline = Md3ListItemSpec::baseline(Md3ListItemLines::TwoLine)
            .text_offsets_dp(
                false,
                title_height,
                subtitle_height,
                40.0,
                subtitle_baseline,
            );
        assert!(overlong_baseline.compact);
        assert_eq!(overlong_baseline.title_top_dp, 8.0);
        assert_eq!(overlong_baseline.subtitle_top_dp, 32.0);
        assert_eq!(overlong_baseline.tile_height_dp, 60.0);

        // An overlong subtitle overflows the target bottom within the
        // minimum padding (`list_tile.dart:1643`) and also compacts.
        let overlong_subtitle = Md3ListItemSpec::baseline(Md3ListItemLines::TwoLine)
            .text_offsets_dp(false, title_height, 60.0, title_baseline, subtitle_baseline);
        assert!(overlong_subtitle.compact);
        assert_eq!(overlong_subtitle.title_top_dp, 8.0);
        assert_eq!(overlong_subtitle.subtitle_top_dp, 32.0);
        assert_eq!(overlong_subtitle.tile_height_dp, 100.0);
    }
}
