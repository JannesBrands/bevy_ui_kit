//! `Table` layout widgets.

use super::align::Alignment;
use super::flex::{TextBaseline, TextDirection};
use super::non_negative_or;
use super::runtime_direction::TableDirectionNode;
use super::runtime_table::{TableCellNode, TableNode};
use super::table_decoration::{
    TableBorder, TableRowDecoration, spawn_border_overlays, spawn_row_decoration_overlays,
};
use crate::core::{
    AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle, resolve_spawn_direction,
};
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ui::{
    AlignItems, AlignSelf, Display, JustifyContent, JustifySelf, Node, RepeatedGridTrack,
};

/// Width policy for a [`Table`] column, mirroring Flutter's `TableColumnWidth`
/// family (`rendering/table.dart:94-327`).
///
/// The runtime pass ([`sync_table_runtime_system`](super::sync_table_runtime_system))
/// prices the intrinsic policies (`Intrinsic`, `MinContent`,
/// `MaxContent`, `Auto` and the `Min`/`Max` combinators) through
/// Flutter's `_computeColumnWidths` (`rendering/table.dart:1064-1229`)
/// — ideal (`maxIntrinsicWidth`) widths first, flex columns grown
/// proportionally toward the table width, then a deficit shrunk
/// flex-first and finally equally down to each column's
/// `minIntrinsicWidth` — and writes those columns back as pixel grid
/// tracks. Plain analytic policies (`Flex`, `Fixed`, `Fraction`,
/// `Percent`) keep their native spawn track (flex, pixel or percentage),
/// which Taffy redistributes itself on every resize (WP-22-6/F-06).
/// Intrinsic measurements have no Bevy/Taffy equivalent, so the runtime
/// measures each priced cell through two separate unbounded proxy
/// clones — a `NoWrap` max-content probe and a wrapped min-content probe
/// — instead of reading the tightened cell back (see the runtime module
/// docs; WP-28-2/C-L06).
///
/// The recursive [`Min`](Self::Min)/[`Max`](Self::Max) combinators box their
/// arguments, so this enum is `Clone` but no longer `Copy`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum TableColumnWidth {
    /// Share the remaining space proportionally (`FlexColumnWidth`).
    Flex(f32),
    /// A fixed width in logical pixels (`FixedColumnWidth`).
    Fixed(f32),
    /// A fraction (`0.0..=1.0` by convention; larger values overflow like
    /// Flutter's) of the table width (`FractionColumnWidth`): `Fraction(0.5)`
    /// takes half of the definite table width. Distinct from the legacy
    /// [`Percent`](Self::Percent), whose `0..=100` scale is kept for
    /// compatibility — `Percent(50.0)` prices the same column.
    Fraction(f32),
    /// A percentage of the table width (Bevy-native scale, kept for
    /// compatibility; prefer [`Fraction`](Self::Fraction) for Flutter ports).
    Percent(f32),
    /// Size to the largest cell content's ideal intrinsic width,
    /// optionally flexing into remaining space (`IntrinsicColumnWidth(flex:)`):
    /// with `flex: Some(factor)` the column participates in the
    /// proportional growth of `_computeColumnWidths` step 2, with
    /// `flex: None` it is an ordinary non-flex column sized by its
    /// measured content; its shrink floor is the wrapped min-content
    /// probe and its ideal is the single-line max-content probe.
    Intrinsic {
        /// Flex factor for leftover space, if specified (Flutter's
        /// `IntrinsicColumnWidth.flex`); must be finite and positive to
        /// participate (invalid factors are ignored, like `Flex`).
        flex: Option<f32>,
    },
    /// The smaller of two column width specifications
    /// (`MinColumnWidth(a, b)`); both bounds and flex combine with `min`.
    Min(Box<Self>, Box<Self>),
    /// The larger of two column width specifications
    /// (`MaxColumnWidth(a, b)`); both bounds and flex combine with `max`.
    Max(Box<Self>, Box<Self>),
    /// Size to the smallest content (`MinIntrinsicColumnWidth`-style
    /// minimum-content track): priced from the wrapped min-content proxy
    /// probe (WP-28-2/C-L06), used as both the shrink floor and the
    /// ideal width.
    MinContent,
    /// Size to the largest content (`MaxIntrinsicColumnWidth`-style
    /// maximum-content track): priced from the unwrapped single-line
    /// max-content proxy probe (WP-28-2/C-L06), used as both bounds.
    MaxContent,
    /// Automatic track sizing from content (`IntrinsicColumnWidth` without
    /// flex, approximated by Taffy's `auto` track at spawn and priced
    /// at runtime from the max-content ideal and min-content shrink
    /// floor probes — there is no intrinsic measurement in Bevy/Taffy).
    Auto,
}

impl Default for TableColumnWidth {
    fn default() -> Self {
        Self::Flex(1.0)
    }
}

impl TableColumnWidth {
    /// Converts this policy into a Bevy grid track.
    #[must_use]
    pub(super) fn track(self) -> RepeatedGridTrack {
        match self {
            Self::Flex(factor) => RepeatedGridTrack::flex(
                1_u16,
                if factor.is_finite() && factor > 0.0 {
                    factor
                } else {
                    1.0
                },
            ),
            Self::Fixed(px) => RepeatedGridTrack::px(1_u16, non_negative_or(px, 0.0)),
            // A fraction of the table width reads as the same share in
            // percent; the runtime pass retains this native track and
            // lets Taffy resolve it against the table width (WP-22-6).
            Self::Fraction(fraction) => RepeatedGridTrack::percent(
                1_u16,
                if fraction.is_finite() {
                    fraction.max(0.0) * 100.0
                } else {
                    0.0
                },
            ),
            Self::Percent(percent) => RepeatedGridTrack::percent(
                1_u16,
                if percent.is_finite() {
                    percent.max(0.0)
                } else {
                    0.0
                },
            ),
            // Spawn approximation: intrinsic columns start content-sized;
            // the runtime pass replaces them with priced pixel tracks.
            Self::Intrinsic { .. } | Self::Auto => RepeatedGridTrack::auto(1_u16),
            // Spawn approximations per the WP-10 plan: `Min` starts at its
            // first spec, `Max` at its second; the runtime pass prices the
            // combinator exactly.
            Self::Min(first, _) => first.track(),
            Self::Max(_, second) => second.track(),
            Self::MinContent => RepeatedGridTrack::min_content(1_u16),
            Self::MaxContent => RepeatedGridTrack::max_content(1_u16),
        }
    }
}

/// One row of a [`Table`], mirroring Flutter's `TableRow`
/// (`widgets/table.dart:38`): its cells plus an optional decoration
/// painted behind the row.
#[derive(Default)]
pub struct TableRow {
    decoration: Option<TableRowDecoration>,
    children: Vec<AnyUiElement>,
}

impl TableRow {
    /// Creates an empty row with no decoration.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the decoration painted behind this row, mirroring
    /// `TableRow.decoration` (`widgets/table.dart:50`): the band fills
    /// the row the full width of the table, behind the cells. The
    /// decoration node is spawned at table spawn (before the cells);
    /// its geometry is synchronized in post-layout (see the
    /// [`Table::border`] docs).
    #[must_use]
    pub const fn decoration(mut self, decoration: TableRowDecoration) -> Self {
        self.decoration = Some(decoration);
        self
    }

    /// The decoration painted behind this row, if any.
    #[must_use]
    pub const fn decoration_option(&self) -> Option<TableRowDecoration> {
        self.decoration
    }
}

impl ParentElement for TableRow {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

/// Vertical alignment of a [`Table`]'s cells, mirroring Flutter's
/// `TableCellVerticalAlignment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum TableCellVerticalAlignment {
    /// Align cells to the top of their row (Flutter's default).
    #[default]
    Top,
    /// Center cells vertically.
    Middle,
    /// Align cells to the bottom of their row.
    Bottom,
    /// Align cells by their text baseline.
    Baseline,
    /// Stretch cells to the row height.
    Fill,
}

impl TableCellVerticalAlignment {
    /// Converts this alignment into a Bevy [`AlignItems`] value.
    #[must_use]
    pub const fn align_items(self) -> AlignItems {
        match self {
            Self::Top => AlignItems::Start,
            Self::Middle => AlignItems::Center,
            Self::Bottom => AlignItems::End,
            Self::Baseline => AlignItems::Baseline,
            Self::Fill => AlignItems::Stretch,
        }
    }
}

/// Maps a cell vertical alignment to the child's self alignment.
const fn cell_align_self(alignment: TableCellVerticalAlignment) -> AlignSelf {
    match alignment.align_items() {
        AlignItems::Start => AlignSelf::FlexStart,
        AlignItems::Center => AlignSelf::Center,
        AlignItems::End => AlignSelf::FlexEnd,
        AlignItems::Stretch => AlignSelf::Stretch,
        AlignItems::Baseline => AlignSelf::Baseline,
        _ => AlignSelf::Auto,
    }
}

/// Maps the horizontal component of an [`Alignment`] to a child's
/// self justification within its column track.
const fn cell_justify_self(alignment: Alignment) -> JustifySelf {
    match alignment.justify_content() {
        JustifyContent::Center => JustifySelf::Center,
        JustifyContent::End => JustifySelf::End,
        _ => JustifySelf::Start,
    }
}

/// One cell of a [`Table`]'s row, mirroring Flutter's `TableCell`
/// (`widgets/table.dart` › `TableCell`): a transparent wrapper that
/// stamps per-cell alignment onto its child's root after spawn.
///
/// Flutter's `TableCell` is a parent-data widget carrying only a
/// vertical alignment; the table's `defaultVerticalAlignment` applies
/// when the cell sets none. Here the wrapper is likewise transparent
/// (no node of its own is inserted between the table and the child):
/// after spawning the child it writes `align_self` (from
/// [`Self::vertical_alignment`]) and `justify_self` (from the
/// horizontal component of [`Self::horizontal_alignment`]) onto the
/// child root, so the grid item itself carries the alignment. Use it
/// as a [`TableRow`] child like any other element; a cell with no
/// child spawns a plain node carrying the alignment.
///
/// Both alignments are optional (WP-21-3/C-08): unset means *no stamp*.
/// Vertically the container's `align_items` (the table's
/// `defaultVerticalAlignment`) then governs, exactly like Flutter's
/// `verticalAlignment ?? defaultVerticalAlignment`. Horizontally an
/// unset cell stamps [`JustifySelf::Stretch`] so the cell fills its
/// column track. The table runtime pass (WP-22-6/F-06) never rewrites
/// the child's `width`: a stretch cell receives the priced column
/// width as a tight `min_width`/`max_width` stamp pair (Flutter lays
/// cells out with `BoxConstraints.tightFor(width: widths[x])`,
/// `rendering/table.dart:1398`), while a cell with an explicit
/// [`Self::horizontal_alignment`] receives only the `max_width` cap,
/// so its authored width survives and the justification keeps
/// positioning it within the track on every frame.
#[derive(Default)]
pub struct TableCell {
    vertical_alignment: Option<TableCellVerticalAlignment>,
    horizontal_alignment: Option<Alignment>,
    children: Vec<AnyUiElement>,
}

impl TableCell {
    /// Creates a cell with no alignment stamped: the table's
    /// `defaultVerticalAlignment` applies vertically and the cell
    /// stretches to fill its column horizontally (Flutter's
    /// `TableCell` with `verticalAlignment: null`).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the vertical alignment of this cell within its row,
    /// mirroring `TableCell.verticalAlignment`. Without this call the
    /// table's `defaultVerticalAlignment` applies (no stamp).
    #[must_use]
    pub const fn vertical_alignment(mut self, alignment: TableCellVerticalAlignment) -> Self {
        self.vertical_alignment = Some(alignment);
        self
    }

    /// Sets the horizontal alignment of this cell within its column;
    /// only the horizontal component of `alignment` is read (the
    /// vertical axis is [`Self::vertical_alignment`]'s). Without this
    /// call the cell stretches across its column track.
    #[must_use]
    pub const fn horizontal_alignment(mut self, alignment: Alignment) -> Self {
        self.horizontal_alignment = Some(alignment);
        self
    }
}

impl ParentElement for TableCell {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for TableCell {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            vertical_alignment,
            horizontal_alignment,
            children,
        } = self;
        // Unset vertical alignment stamps nothing (the container's
        // `align_items` carries the table default); unset horizontal
        // alignment stretches the cell across its column track.
        let align_self = vertical_alignment.map(cell_align_self);
        let justify_self = horizontal_alignment.map_or(JustifySelf::Stretch, cell_justify_self);
        // Recorded for the table runtime's baseline discipline: an
        // explicit baseline cell requires the table's `text_baseline`
        // (Flutter's `TableCell.verticalAlignment` + `Table.textBaseline`
        // pairing), which this transparent wrapper cannot see — the
        // post-layout table pass asserts it (see
        // `sync_table_runtime_system`).
        let explicit_baseline = vertical_alignment == Some(TableCellVerticalAlignment::Baseline);
        let mut root: Option<Entity> = None;
        for child in children {
            let entity = child.spawn_into(commands, parent);
            commands
                .entity(entity)
                .insert(TableCellNode {
                    explicit_baseline,
                    ..TableCellNode::default()
                })
                .entry::<Node>()
                .and_modify(move |mut node| {
                    if let Some(align_self) = align_self {
                        node.align_self = align_self;
                    }
                    node.justify_self = justify_self;
                });
            root = Some(entity);
        }
        // Childless cell: a plain node carries the alignment so the
        // grid track still gets its item. The alignment is part of the
        // style from the start, so no post-spawn patch is needed. (The
        // child case above must stamp the opaque child's root node at
        // spawn time instead: `AnyUiElement` exposes no style handle.)
        root.unwrap_or_else(|| {
            let entity = UiStyle {
                align_self: align_self.unwrap_or(AlignSelf::Auto),
                justify_self,
                ..UiStyle::default()
            }
            .spawn_node_entity(commands, parent);
            commands.entity(entity).insert(TableCellNode {
                explicit_baseline,
                ..TableCellNode::default()
            });
            entity
        })
    }
}

/// Table container with a fixed column grid, mirroring Flutter's `Table`.
///
/// Rows are flattened into a CSS grid, mirroring Flutter's cell layout: every
/// row must have the same number of cells (asserted in debug builds at
/// spawn, like Flutter's `Table` asserts; release builds keep flattening
/// with the widest row). Columns without an explicit
/// [`Self::column_width`] use [`Self::default_column_width`] (equal
/// flexible tracks by default). Cells are top-aligned, as with Flutter's
/// default `TableCellVerticalAlignment.top`; override that with
/// [`Self::vertical_alignment`], or per cell with [`TableCell`].
/// [`Self::text_direction`] mirrors the column order for right-to-left
/// layouts.
///
/// [`Self::border`] and per-row [`TableRow::decoration`] paint on
/// absolutely positioned overlay children of the table root (see the
/// `table_decoration` module): row decorations spawn before the cells
/// and paint behind them, border segments after them and paint on
/// top. Their sizes are synchronized in `UiSystems::PostLayout` by
/// `sync_table_decorations_system` after the table runtime pass, so
/// they follow the priced tracks with the usual one-pass write lag.
/// A uniform outer border with a non-zero radius paints as one
/// rounded full-size overlay (`Node::border` + `BorderRadius`, like
/// Flutter's uniform-rounded path); a non-uniform rounded outer
/// border keeps the four side lines. [`Self::text_baseline`] mirrors
/// Flutter's `Table.textBaseline`: required (debug-asserted) when
/// baseline alignment is used, table- or cell-wide.
///
/// Intrinsic columns are priced at runtime by
/// [`sync_table_runtime_system`](super::sync_table_runtime_system)
/// (WP-21-3/C-07, Flutter's `_computeColumnWidths`; WP-22-6/F-06):
/// their spawn tracks are a first-frame approximation, while plain
/// `Flex`/`Fixed`/`Fraction`/`Percent` columns keep their native
/// spawn track for good. Column gaps are not part of the
/// algorithm (Flutter tables have none outside borders), so a host-set
/// `column_gap` is not deducted from the priced widths.
pub struct Table {
    style: UiStyle,
    column_widths: Vec<TableColumnWidth>,
    default_column_width: TableColumnWidth,
    rows: Vec<TableRow>,
    vertical_alignment: TableCellVerticalAlignment,
    text_direction: Option<TextDirection>,
    border: Option<TableBorder>,
    text_baseline: Option<TextBaseline>,
}

impl Table {
    /// Creates an empty table with flexible columns.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle {
                display: Display::Grid,
                align_items: AlignItems::Start,
                ..UiStyle::default()
            },
            column_widths: Vec::new(),
            default_column_width: TableColumnWidth::Flex(1.0),
            rows: Vec::new(),
            vertical_alignment: TableCellVerticalAlignment::Top,
            text_direction: None,
            border: None,
            text_baseline: None,
        }
    }

    /// Appends a column width; columns are assigned left to right.
    #[must_use]
    pub fn column_width(mut self, width: TableColumnWidth) -> Self {
        self.column_widths.push(width);
        self
    }

    /// Sets the width used by columns without an explicit
    /// [`Self::column_width`], mirroring `Table.defaultColumnWidth`
    /// (Flutter's default is `FlexColumnWidth(1.0)`).
    #[must_use]
    pub fn default_column_width(mut self, width: TableColumnWidth) -> Self {
        self.default_column_width = width;
        self
    }

    /// Appends a row.
    #[must_use]
    pub fn row(mut self, row: TableRow) -> Self {
        self.rows.push(row);
        self
    }

    /// Sets the default vertical alignment of cells, mirroring
    /// `Table.defaultVerticalAlignment`.
    #[must_use]
    pub const fn vertical_alignment(mut self, alignment: TableCellVerticalAlignment) -> Self {
        self.vertical_alignment = alignment;
        self
    }

    /// Sets the text direction used to order columns, mirroring
    /// `Table.textDirection`. An explicit direction wins over an ambient
    /// [`Directionality`](super::Directionality); without either the spawn
    /// resolves the ambient direction, then LTR.
    #[must_use]
    pub const fn text_direction(mut self, direction: TextDirection) -> Self {
        self.text_direction = Some(direction);
        self
    }

    /// Sets the border painted around and between the cells,
    /// mirroring `Table.border` (Flutter's `TableBorder`). The border
    /// paints on overlay children synchronized after layout (see the
    /// struct docs); mutating the stored
    /// [`TableNode::border`](super::runtime_table::TableNode::border)
    /// later re-derives their colours/thicknesses, but adding a
    /// border to a table spawned without one (or removing it) does
    /// not create/destroy overlay nodes.
    #[must_use]
    #[allow(
        clippy::same_name_method,
        reason = "Flutter Table.border parity: this inherent TableBorder setter intentionally shadows the Styled Node-border setter on Table (the inherent method wins for a TableBorder argument)"
    )]
    pub const fn border(mut self, border: TableBorder) -> Self {
        self.border = Some(border);
        self
    }

    /// Sets the text baseline used when cells align by baseline,
    /// mirroring `Table.textBaseline` (`widgets/table.dart:238`).
    /// There is no default: baseline alignment (the table's
    /// [`Self::vertical_alignment`] or a cell's explicit
    /// [`TableCell::vertical_alignment`]) without this value asserts
    /// in debug builds, like Flutter. Bevy aligns on the alphabetic
    /// baseline only, so [`TextBaseline::Ideographic`] with baseline
    /// alignment asserts in debug as well (the flex resolver's
    /// convention) and falls back to alphabetic in release.
    #[must_use]
    pub const fn text_baseline(mut self, baseline: TextBaseline) -> Self {
        self.text_baseline = Some(baseline);
        self
    }
}

impl Default for Table {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Table {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl IntoUiElement for Table {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            column_widths,
            default_column_width,
            mut rows,
            vertical_alignment,
            text_direction,
            border,
            text_baseline,
        } = self;
        style.align_items = vertical_alignment.align_items();
        // Flutter's `Table` constructor assertions
        // (`widgets/table.dart:129-132`): baseline alignment requires
        // an explicit `textBaseline`. The per-cell half of the rule
        // (a `TableCell` with explicit baseline alignment) is checked
        // by the post-layout table pass, which is where the stamped
        // cell records become visible (see `TableCell::spawn_into`).
        let baseline_used = vertical_alignment == TableCellVerticalAlignment::Baseline;
        debug_assert!(
            !baseline_used || text_baseline.is_some(),
            "textBaseline is required if you specify the defaultVerticalAlignment \
             with TableCellVerticalAlignment.baseline (Flutter Table constructor)"
        );
        debug_assert!(
            text_baseline != Some(TextBaseline::Ideographic) || !baseline_used,
            "TextBaseline::Ideographic is unsupported: Bevy aligns on the \
             alphabetic baseline only; use TextBaseline::Alphabetic"
        );
        // Flutter asserts every row is non-empty and all rows have the
        // same cell count (`widgets/table.dart` › `Table`); in release
        // builds the flattening below keeps its widest-row fallback.
        if let Some(first) = rows.first() {
            debug_assert!(
                rows.iter().all(|row| !row.children.is_empty()),
                "Table rows must be non-empty"
            );
            debug_assert!(
                rows.iter()
                    .all(|row| row.children.len() == first.children.len()),
                "Table rows must all have the same number of cells ({}), got {:?}",
                first.children.len(),
                rows.iter()
                    .map(|row| row.children.len())
                    .collect::<Vec<_>>()
            );
        }
        let cell_count = rows.iter().map(|row| row.children.len()).max().unwrap_or(0);
        let column_count = cell_count.max(column_widths.len());
        // The resolved per-column specs (explicit width or the default),
        // recorded on the runtime marker in *physical* column order so
        // the runtime pass prices tracks and stamps cells against the
        // same order the grid lays out.
        let mut columns: Vec<TableColumnWidth> = Vec::from_fn(column_count, |index| {
            column_widths
                .get(index)
                .cloned()
                .unwrap_or_else(|| default_column_width.clone())
        });
        let mut tracks: Vec<RepeatedGridTrack> = columns
            .iter()
            .map(|column| column.clone().track())
            .collect();
        let spawn_direction = resolve_spawn_direction(text_direction);
        let row_lengths: Vec<usize> = rows.iter().map(|row| row.children.len()).collect();
        // Row decorations are per-row (row order never reverses), so
        // they are recorded in logical row order before the RTL cell
        // reversal below.
        let row_decorations: Vec<Option<TableRowDecoration>> =
            rows.iter().map(|row| row.decoration).collect();
        let row_count = rows.len();
        if spawn_direction == TextDirection::Rtl {
            // CSS grid places cells left to right; reversing both the tracks
            // and each row's cells keeps logical column 0 at the right edge
            // with its own width, matching Flutter's RTL table.
            tracks.reverse();
            columns.reverse();
            for row in &mut rows {
                row.children.reverse();
            }
        }
        style.grid_template_columns = tracks;
        let root = style.spawn_node_entity(commands, parent);
        // One proxy slot per flattened cell, in spawn order; the
        // runtime pass fills them as it spawns each cell's unbounded
        // measurement clone (WP-22-6/F-06).
        let cell_total: usize = rows.iter().map(|row| row.children.len()).sum();
        commands.entity(root).insert((
            TableNode {
                columns,
                proxies: vec![None; cell_total],
                min_proxies: vec![None; cell_total],
                border,
                row_decorations: row_decorations.clone(),
                text_baseline,
            },
            TableDirectionNode::new(text_direction, spawn_direction, row_lengths),
        ));
        // Row decorations spawn before the cells so they paint behind
        // them; border segments spawn after the cells, on top (the
        // `table_decoration` module docs).
        spawn_row_decoration_overlays(commands, root, &row_decorations);
        for row in rows {
            for cell in row.children {
                cell.spawn_into(commands, Some(root));
            }
        }
        spawn_border_overlays(commands, root, border, row_count, column_count);
        root
    }
}
