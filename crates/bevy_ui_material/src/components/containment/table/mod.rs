//! Material Design 3 data tables.
//!
//! [`Md3DataTable`] lays out a heading row and data rows in a fixed-column
//! grid, mirroring Flutter's `DataTable`:
//!
//! * The heading row is `56 dp` high with `titleSmall` labels and an
//!   `outlineVariant` divider under it (`data_table.dart:819-832, 900-940`).
//! * Data rows are `48 dp` high (`kMinInteractiveDimension`), use `bodyMedium`
//!   text, and are separated by `1 dp` `outlineVariant` dividers
//!   (`data_table.dart:960-1010, 1090-1120`).
//! * The horizontal margin around the first/last cell is `24 dp` and the space
//!   between columns is `56 dp` (`data_table.dart:823-832`).
//! * Numeric columns align their content to the trailing edge
//!   (`data_table.dart:880-960`).
//!
//! Selected rows use the Material 3 `primary` 8 % state layer behind the
//! row, matching the `DataRow.selected` overlay contract
//! (`data_table.dart:960-1010`); the cell text keeps the plain
//! `bodyMedium` `onSurface` ink, like Flutter's `_buildDataCell`.
//!
//! The sort-arrow fade/rotation runs on foundation `TimedCurve` clocks in
//! `Md3DataTableSortArrowTransition`: rotation in angle space on `EaseIn`,
//! and opacity as Flutter's `CurvedAnimation` without a `reverseCurve`
//! (`fastOutSlowIn` of the sortedness controller in both directions),
//! independent of the rotation.

mod arrow;

use arrow::{
    Md3DataTableColumnLayout, Md3SortArrowSpec, spawn_cell_label, spawn_sort_arrow,
    spawn_sort_arrow_spacer,
};

pub(in crate::components::containment) use arrow::sync_md3_data_table_column_widths_system;

use std::cmp::Ordering;
use std::collections::HashMap;

use bevy::color::{Alpha, Color};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands, Children};
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Rot2;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::text::{FontSize, TextColor};
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, FlexDirection, JustifyContent, Node, PositionType,
    UiRect, UiTransform, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;

use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::events::Activate;
use crate::core::interaction::Md3InteractionState;
use crate::core::layout::{Md3Align, Md3Direction, Md3LayoutSpec, Md3SizeMode};
use crate::effects::state_layer::{INK_WELL_FOCUS_ALPHA, INK_WELL_HOVER_ALPHA, Md3StateLayerFade};
use crate::effects::{Md3MaxSplashes, Md3RippleState, Md3StackedHighlights};
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_more::Md3DataTableThemeData;
use bevy_ui_foundation::motion::ReducedMotionStyle;
use bevy_ui_foundation::{EasingCurve, TickerGate, TimedCurve};

use crate::foundations::theme::{LayoutDirection, Md3Theme, ThemeTextColor};
use crate::foundations::typography::TypeScaleToken;

/// Height of the heading row in density-independent pixels.
pub const DATA_TABLE_HEADING_HEIGHT_DP: f32 = 56.0;

/// Default height of a data row in density-independent pixels.
///
/// Source: Flutter `kMinInteractiveDimension` (48 dp) used for
/// `dataRowMinHeight`/`dataRowMaxHeight` (`data_table.dart:980-990`).
pub const DATA_TABLE_ROW_HEIGHT_DP: f32 = 48.0;

/// Horizontal margin between the table edges and the first/last cell.
pub const DATA_TABLE_HORIZONTAL_MARGIN_DP: f32 = 24.0;

/// Horizontal space between two column cells.
pub const DATA_TABLE_COLUMN_SPACING_DP: f32 = 56.0;

/// Spacer after a heading's sort arrow (`_sortArrowPadding`, 2 dp).
///
/// The arrow box itself sits directly beside the label; this spacer
/// goes on its far side (`data_table.dart:831`).
pub const DATA_TABLE_SORT_ARROW_GAP_DP: f32 = 2.0;

/// Thickness of the heading and row dividers in density-independent pixels.
pub const DATA_TABLE_DIVIDER_THICKNESS_DP: f32 = 1.0;

/// Opacity of the `primary` state layer painted behind a selected row.
pub const DATA_TABLE_SELECTED_LAYER_ALPHA: f32 = 0.08;

/// One column definition of an [`Md3DataTable`].
#[derive(Debug, Clone, PartialEq)]
pub struct Md3DataColumn {
    /// Heading label.
    pub label: String,
    /// Whether the cell content aligns to the trailing edge.
    pub numeric: bool,
    /// Optional fixed column width in density-independent pixels.
    pub width_dp: Option<f32>,
}

impl Md3DataColumn {
    /// Creates a start-aligned text column.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            numeric: false,
            width_dp: None,
        }
    }

    /// Creates a trailing-aligned numeric column.
    #[must_use]
    pub fn numeric(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            numeric: true,
            width_dp: None,
        }
    }

    /// Sets an explicit column width.
    #[must_use]
    pub const fn width(mut self, width_dp: f32) -> Self {
        self.width_dp = Some(width_dp);
        self
    }
}

/// One data row of an [`Md3DataTable`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Md3DataRow {
    /// Cell labels in column order.
    pub cells: Vec<String>,
    /// Whether the row is selected.
    pub selected: bool,
}

impl Md3DataRow {
    /// Creates an unselected row from its cell labels.
    #[must_use]
    pub fn new<I, S>(cells: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            cells: cells.into_iter().map(Into::into).collect(),
            selected: false,
        }
    }

    /// Marks the row as selected.
    #[must_use]
    pub const fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

/// Runtime state of a spawned [`Md3DataTable`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3DataTableState {
    /// Index of the sorted column, or `None` when the table is unsorted.
    pub sort_column: Option<usize>,
    /// Whether the sorted column is ascending.
    pub sort_ascending: bool,
    /// Number of columns.
    pub column_count: usize,
    /// Number of data rows.
    pub row_count: usize,
}

/// Retained sort data of a spawned [`Md3DataTable`].
///
/// Column definitions (for the numeric/text comparison) and every data row's
/// cells, keyed by the row entity and kept in current display order, so a
/// heading activation can re-sort without re-reading the painted texts.
/// [`Md3DataTableState`] stays a plain `Copy` summary for hosts that only read
/// the sort column/direction.
#[derive(Component, Debug, Clone, PartialEq)]
pub(crate) struct Md3DataTableSortData {
    /// Column definitions in declaration order.
    columns: Vec<Md3DataColumn>,
    /// `(row entity, row data)` pairs in current display order.
    rows: Vec<(Entity, Md3DataRow)>,
}

/// Marks the heading row of a data table.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3DataTableHeading;

/// Marks a data row of a data table and stores its index.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3DataTableRow(pub usize);

/// Marks a cell container of a data table.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3DataTableCell {
    /// Row index, or `None` for the heading row.
    pub row: Option<usize>,
    /// Column index.
    pub column: usize,
}

/// Marks the sort arrow of one heading column.
///
/// Flutter's `_SortArrow` (`data_table.dart:834, 1355, 1427-1446`) is the
/// `Icons.arrow_upward` glyph at `16 dp` that rotates by π between
/// ascending and descending instead of swapping glyphs, and fades over
/// 150 ms when its column gains or loses the sort. Descending is the
/// same glyph rotated by π through [`UiTransform`] (with Flutter's
/// `-1.5 dp` baseline translation).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3DataTableSortArrow {
    /// Column this arrow belongs to.
    pub column: usize,
    /// Owning table root carrying [`Md3DataTableState`].
    pub table: Entity,
}

/// Rotation/fade transition state of a [`Md3DataTableSortArrow`].
///
/// The rotation runs over 150 ms on Flutter's `Curves.easeIn`
/// (`easeIn(0.5) ≈ 0.315`, so the arrow has turned ≈ 0.99 rad at the 75 ms
/// midpoint); the sortedness fade runs over 150 ms on `fastOutSlowIn`
/// towards visible while the column is sorted and hidden otherwise, with
/// no influence from the rotation.
///
/// Reduced Motion resolves both instantly.
///
/// [`animate_md3_data_table_sort_arrows_system`] advances the component
/// from [`Time`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3DataTableSortArrowTransition {
    /// Rotation clock in angle space: from the flip's start angle to its
    /// target (`EaseIn` over 150 ms). Settled flips always turn a further
    /// π by rebuilding this curve from the current value.
    rotation: TimedCurve,
    /// Sortedness-fade clock in controller space (linear, 0→1):
    /// [`Self::opacity`] applies `fastOutSlowIn` to its value in both
    /// directions, like Flutter's `CurvedAnimation` without a
    /// `reverseCurve`.
    fade_controller: TimedCurve,
    /// Sort direction observed on the previous frame.
    ascending: bool,
    /// Whether the column was sorted on the previous frame.
    sorted: bool,
    /// Unfaded arrow colour resolved at spawn.
    base_color: Color,
}

impl Md3DataTableSortArrowTransition {
    /// Creates the settled transition for a freshly spawned sorted column.
    fn spawned(ascending: bool, base_color: Color) -> Self {
        let angle = if ascending { 0.0 } else { std::f32::consts::PI };
        Self {
            rotation: TimedCurve::settled_at(angle),
            fade_controller: TimedCurve::settled_at(1.0),
            ascending,
            sorted: true,
            base_color,
        }
    }

    /// Creates the hidden transition for a heading column that is not
    /// sorted at spawn.
    ///
    /// Flutter builds a `_SortArrow` for every heading with `onSort`
    /// (`data_table.dart:904-908`) and only fades it in when its column
    /// gains the sort, so each column pre-spawns one of these. The angle
    /// rests at `0.0`; gaining the sort snaps it to the direction target
    /// (matching `_SortArrowState.didUpdateWidget`'s dismissed-opacity
    /// snap, `data_table.dart:1393-1404`).
    fn hidden(ascending: bool, base_color: Color) -> Self {
        Self {
            rotation: TimedCurve::settled_at(0.0),
            fade_controller: TimedCurve::settled_at(0.0),
            ascending,
            sorted: false,
            base_color,
        }
    }

    /// Returns the linear rotation progress in `0.0..=1.0`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        self.rotation.progress()
    }

    /// Returns the current arrow rotation in radians.
    #[must_use]
    pub fn angle_radians(&self) -> f32 {
        self.rotation.value()
    }

    /// Returns the current opacity factor in `0.0..=1.0`.
    ///
    /// Only the sortedness fade contributes: `fastOutSlowIn` of the fade
    /// controller in both directions, as in Flutter's `_SortArrow`
    /// `CurvedAnimation` without a `reverseCurve`
    /// (`data_table.dart:1361-1364`). The rotation runs on a separate
    /// controller and does not affect opacity.
    #[must_use]
    pub fn opacity(&self) -> f32 {
        EasingCurve::FastOutSlowIn.ease(self.fade_controller.value().clamp(0.0, 1.0))
    }
}

/// Duration of the sort-arrow fade and rotation (150 ms, `data_table.dart:834`).
const SORT_ARROW_DURATION_SECS: f32 = 0.150;

/// Builder for a Material Design 3 data table.
///
/// ```ignore
/// Md3DataTable::new()
///     .column("Dessert")
///     .numeric_column("Calories")
///     .row(["Frozen yoghurt", "159"])
///     .spawn(parent, theme);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Md3DataTable {
    columns: Vec<Md3DataColumn>,
    rows: Vec<Md3DataRow>,
    heading_height_dp: f32,
    row_min_height_dp: f32,
    row_max_height_dp: f32,
    horizontal_margin_dp: f32,
    column_spacing_dp: f32,
    divider_thickness_dp: f32,
    show_divider: bool,
    sort_column: Option<usize>,
    sort_ascending: bool,
    label: Option<String>,
    theme_data: Option<Md3DataTableThemeData>,
}

impl Md3DataTable {
    /// Creates an empty table with the Material 3 metrics.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            columns: Vec::new(),
            rows: Vec::new(),
            heading_height_dp: DATA_TABLE_HEADING_HEIGHT_DP,
            row_min_height_dp: DATA_TABLE_ROW_HEIGHT_DP,
            row_max_height_dp: DATA_TABLE_ROW_HEIGHT_DP,
            horizontal_margin_dp: DATA_TABLE_HORIZONTAL_MARGIN_DP,
            column_spacing_dp: DATA_TABLE_COLUMN_SPACING_DP,
            divider_thickness_dp: DATA_TABLE_DIVIDER_THICKNESS_DP,
            show_divider: true,
            sort_column: None,
            sort_ascending: true,
            label: None,
            theme_data: None,
        }
    }

    /// Appends a start-aligned text column.
    #[must_use]
    pub fn column(mut self, label: impl Into<String>) -> Self {
        self.columns.push(Md3DataColumn::new(label));
        self
    }

    /// Appends a trailing-aligned numeric column.
    #[must_use]
    pub fn numeric_column(mut self, label: impl Into<String>) -> Self {
        self.columns.push(Md3DataColumn::numeric(label));
        self
    }

    /// Appends a fully configured column.
    #[must_use]
    pub fn column_spec(mut self, column: Md3DataColumn) -> Self {
        self.columns.push(column);
        self
    }

    /// Appends one row.
    #[must_use]
    pub fn row<I, S>(mut self, cells: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.rows.push(Md3DataRow::new(cells));
        self
    }

    /// Appends a fully configured row.
    #[must_use]
    pub fn row_spec(mut self, row: Md3DataRow) -> Self {
        self.rows.push(row);
        self
    }

    /// Appends several rows.
    #[must_use]
    pub fn rows<I>(mut self, rows: I) -> Self
    where
        I: IntoIterator<Item = Md3DataRow>,
    {
        self.rows.extend(rows);
        self
    }

    /// Sets the component-theme overrides (`DataTableThemeData`,
    /// WP-24-5) resolved over `Md3Theme::data_table_theme` (only the
    /// colour slots are modelled; the metric fields stay builder
    /// parameters).
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3DataTableThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the heading row height.
    #[must_use]
    pub const fn heading_height(mut self, height_dp: f32) -> Self {
        self.heading_height_dp = height_dp;
        self
    }

    /// Sets the data-row height bounds.
    #[must_use]
    pub const fn row_height(mut self, min_dp: f32, max_dp: f32) -> Self {
        self.row_min_height_dp = min_dp;
        self.row_max_height_dp = max_dp;
        self
    }

    /// Sets the horizontal margin around the first and last cell.
    #[must_use]
    pub const fn horizontal_margin(mut self, margin_dp: f32) -> Self {
        self.horizontal_margin_dp = margin_dp;
        self
    }

    /// Sets the space between two columns.
    #[must_use]
    pub const fn column_spacing(mut self, spacing_dp: f32) -> Self {
        self.column_spacing_dp = spacing_dp;
        self
    }

    /// Sets the divider thickness.
    #[must_use]
    pub const fn divider_thickness(mut self, thickness_dp: f32) -> Self {
        self.divider_thickness_dp = thickness_dp;
        self
    }

    /// Shows or hides the heading and row dividers.
    #[must_use]
    pub const fn show_divider(mut self, show_divider: bool) -> Self {
        self.show_divider = show_divider;
        self
    }

    /// Marks a column as sorted (`onSort` state).
    ///
    /// The rows are ordered by this column when the table is spawned, matching
    /// the gallery's initial `DataTable` state (numeric columns compare
    /// numerically, text columns case-insensitively).
    #[must_use]
    pub const fn sort(mut self, column: usize, ascending: bool) -> Self {
        self.sort_column = Some(column);
        self.sort_ascending = ascending;
        self
    }

    /// Sets the accessible label of the table region.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Spawns the table as a child of `parent` and returns its root entity.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            columns,
            rows,
            heading_height_dp,
            row_min_height_dp,
            row_max_height_dp,
            horizontal_margin_dp,
            column_spacing_dp,
            divider_thickness_dp,
            show_divider,
            sort_column,
            sort_ascending,
            label,
            theme_data,
        } = self;
        // WP-24-5: effective theme = builder clone filled from
        // `Md3Theme.data_table_theme`.
        let theme_data = theme_data
            .unwrap_or_default()
            .filled_from_opt(theme.data_table_theme.as_ref());

        // Flutter's gallery sorts the rows before handing them to
        // `DataTable` (`_ContainmentDataTableState.initState`), so the
        // `.sort(column, ascending)` builder must produce the sorted order at
        // spawn time as well; otherwise a selected row sits at the insertion
        // index and every data row below it is off by one.
        let rows = sort_rows(rows, &columns, sort_column, sort_ascending);

        let scheme = theme.color_scheme();
        let divider_color = scheme.color(
            theme_data
                .divider_color
                .unwrap_or(SemanticToken::OutlineVariant),
        );
        let horizontal_margin_dp = horizontal_margin_dp.max(0.0);
        let column_spacing_dp = column_spacing_dp.max(0.0);
        let divider_thickness_dp = divider_thickness_dp.max(0.0);
        let heading_height_dp = heading_height_dp.max(0.0);
        let row_min = row_min_height_dp.max(0.0);
        let row_max = row_max_height_dp.max(row_min);

        let mut a11y = Md3A11yMeta::new(Md3A11yRole::Region);
        if let Some(label) = &label {
            a11y = a11y.with_label(label.clone());
        }

        let mut root = parent.spawn((
            Md3DataTableState {
                sort_column,
                sort_ascending,
                column_count: columns.len(),
                row_count: rows.len(),
            },
            BackgroundColor(Color::NONE),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                ..Node::default()
            },
            Md3LayoutSpec {
                width: Md3SizeMode::Percent(100.0),
                direction: Md3Direction::Column,
                align: Md3Align::Start,
                ..Md3LayoutSpec::default()
            },
            a11y,
        ));

        let table_entity = root.id();
        let mut row_entities: Vec<Entity> = Vec::new();
        root.with_children(|child| {
            // Heading row. Flutter's default (`showBottomBorder:
            // false`, `data_table.dart:1109-1113`) paints no border on
            // the heading row at all: the divider under it is the
            // first data row's top border.
            let mut heading = child.spawn((
                Md3DataTableHeading,
                Md3A11yMeta::new(Md3A11yRole::Heading),
                BorderColor::all(divider_color),
                Node {
                    width: Val::Auto,
                    height: Val::Px(heading_height_dp),
                    min_height: Val::Px(heading_height_dp),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::ZERO,
                    flex_shrink: 0.0,
                    padding: UiRect::ZERO,
                    border: UiRect::ZERO,
                    ..Node::default()
                },
            ));
            heading.with_children(|row| {
                for (index, column) in columns.iter().enumerate() {
                    let sorted = sort_column == Some(index);
                    // Flutter's default heading ink is `titleSmall` in
                    // `onSurface` for every column, sorted or not
                    // (`data_table.dart:920-924`); only a theme override
                    // recolours the headings.
                    let token = theme_data
                        .heading_text_color
                        .unwrap_or(SemanticToken::OnSurface);
                    // Every heading carries a sort arrow (Flutter builds
                    // `_SortArrow` whenever `onSort` is set,
                    // `data_table.dart:904-908`); unsorted columns pre-spawn
                    // a hidden one so a runtime sort change can fade it in.
                    let sort_arrow = Some(Md3SortArrowSpec {
                        table: table_entity,
                        ascending: sort_ascending,
                        sorted,
                    });
                    let _ = spawn_cell(
                        row,
                        theme,
                        column,
                        None,
                        index,
                        &column.label,
                        token,
                        TypeScaleToken::TitleSmall,
                        table_cell_padding(
                            theme.direction,
                            index,
                            columns.len(),
                            horizontal_margin_dp,
                            column_spacing_dp,
                        ),
                        sort_arrow,
                    );
                }
            });

            for (index, row) in rows.iter().enumerate() {
                let background = if row.selected {
                    // Flutter paints the selected row with an 8 % `primary`
                    // state layer composited in sRGB over the surface
                    // (`Colors.alphaBlend` in the gallery mirrors
                    // `DataTable`'s `MaterialStateProperty` colour). Bevy's
                    // `BackgroundColor` alpha would composite in linear light
                    // and come out visibly lighter, so resolve the opaque
                    // sRGB blend here.
                    srgb_alpha_blend(
                        scheme.color(SemanticToken::Primary),
                        scheme.color(SemanticToken::Surface),
                        DATA_TABLE_SELECTED_LAYER_ALPHA,
                    )
                } else {
                    Color::NONE
                };
                // Flutter's table-row border is paint-only: the cell
                // centres over the full row height, the border does
                // not inset the content (`data_table.dart:1109-1113`,
                // `showBottomBorder: false`). A `Node` border would
                // consume layout space and shift the centred text by
                // half the thickness, so the divider is an absolute
                // overlay child on the row's top edge instead (the
                // banner divider pattern); every data row including
                // the last carries one, so no line paints below the
                // final row, and overlays travel with their row
                // entity through re-sorts.
                let mut row_commands = child.spawn((
                    Md3DataTableRow(index),
                    BackgroundColor(background),
                    BorderColor::all(divider_color),
                    Node {
                        width: Val::Auto,
                        // Flutter constrains a row with
                        // `BoxConstraints(minHeight: dataRowMinHeight,
                        // maxHeight: dataRowMaxHeight)`; the row grows with its
                        // content between the two bounds instead of being
                        // pinned to the maximum.
                        min_height: Val::Px(row_min),
                        max_height: Val::Px(row_max),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::ZERO,
                        flex_shrink: 0.0,
                        padding: UiRect::ZERO,
                        border: UiRect::ZERO,
                        ..Node::default()
                    },
                ));
                row_entities.push(row_commands.id());
                row_commands.with_children(|row_child| {
                    if show_divider {
                        row_child.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                top: Val::Px(0.0),
                                left: Val::Px(0.0),
                                right: Val::Px(0.0),
                                height: Val::Px(divider_thickness_dp),
                                ..Node::default()
                            },
                            BackgroundColor(divider_color),
                            Pickable::IGNORE,
                        ));
                    }
                    for (column_index, column) in columns.iter().enumerate() {
                        let value = row.cells.get(column_index).cloned().unwrap_or_default();
                        // Selection recolours only the row background:
                        // Flutter's data cells keep the `bodyMedium`
                        // `onSurface` ink (`data_table.dart:980-990`).
                        let token = theme_data
                            .data_text_color
                            .unwrap_or(SemanticToken::OnSurface);
                        let _ = spawn_cell(
                            row_child,
                            theme,
                            column,
                            Some(index),
                            column_index,
                            &value,
                            token,
                            TypeScaleToken::BodyMedium,
                            table_cell_padding(
                                theme.direction,
                                column_index,
                                columns.len(),
                                horizontal_margin_dp,
                                column_spacing_dp,
                            ),
                            None,
                        );
                    }
                });
            }
        });

        // Retain the (already spawn-sorted) rows so heading activations can
        // re-sort them by reordering the row entities in place.
        root.insert(Md3DataTableSortData {
            columns: columns.clone(),
            rows: row_entities.into_iter().zip(rows).collect(),
        });
        root.insert(Md3DataTableColumnLayout::default());

        root.id()
    }
}

impl Default for Md3DataTable {
    fn default() -> Self {
        Self::new()
    }
}

/// Blends `foreground` over `background` in sRGB space, like Flutter's
/// `Color.alphaBlend`, and returns an opaque colour.
fn srgb_alpha_blend(foreground: Color, background: Color, alpha: f32) -> Color {
    let alpha = alpha.clamp(0.0, 1.0);
    let foreground = foreground.to_srgba();
    let background = background.to_srgba();
    let mix =
        |foreground: f32, background: f32| background.mul_add(1.0 - alpha, foreground * alpha);
    Color::srgba(
        mix(foreground.red, background.red),
        mix(foreground.green, background.green),
        mix(foreground.blue, background.blue),
        1.0,
    )
}

/// Precomputed sort key of one row for the sort column (PERF-MD3-03):
/// the lowercased cell text and, for numeric columns, its parsed value.
/// Keys are built once per row before sorting, so the comparator never
/// allocates (`to_lowercase()` per comparison was O(N log N) × 2).
struct Md3DataRowSortKey {
    /// Lowercased cell text: the text-column key and the fallback key a
    /// numeric column uses whenever either side fails to parse.
    text: String,
    /// Parsed numeric value (`Some` only for a numeric column whose
    /// trimmed cell parses as `f64`).
    numeric: Option<f64>,
}

/// Builds the sort key of `row` for `column` (missing cells sort as "").
fn data_row_sort_key(
    row: &Md3DataRow,
    column_spec: &Md3DataColumn,
    column: usize,
) -> Md3DataRowSortKey {
    let cell = row.cells.get(column).map_or("", String::as_str);
    Md3DataRowSortKey {
        text: cell.to_lowercase(),
        numeric: if column_spec.numeric {
            cell.trim().parse::<f64>().ok()
        } else {
            None
        },
    }
}

/// Compares two precomputed sort keys exactly as the former per-pair
/// comparator did: numeric columns compare parsed values when both
/// sides parse (Flutter parses its numeric cells in the gallery's
/// `_sorted` helper) and fall back to the case-insensitive text
/// comparison otherwise, so ties and bad cells keep a stable order;
/// descending reverses the ordering but never the tie order.
fn compare_data_row_keys(
    left: &Md3DataRowSortKey,
    right: &Md3DataRowSortKey,
    sort_ascending: bool,
) -> Ordering {
    let ordering = match (left.numeric, right.numeric) {
        (Some(left_value), Some(right_value)) => left_value
            .partial_cmp(&right_value)
            .unwrap_or(Ordering::Equal),
        _ => left.text.cmp(&right.text),
    };
    if sort_ascending {
        ordering
    } else {
        ordering.reverse()
    }
}

/// Returns `rows` ordered by the configured sort column (stable sort),
/// with one precomputed sort key per row (PERF-MD3-03).
fn sort_rows(
    rows: Vec<Md3DataRow>,
    columns: &[Md3DataColumn],
    sort_column: Option<usize>,
    sort_ascending: bool,
) -> Vec<Md3DataRow> {
    let Some(column) = sort_column else {
        return rows;
    };
    let Some(column_spec) = columns.get(column) else {
        return rows;
    };
    let mut keyed: Vec<(Md3DataRowSortKey, Md3DataRow)> = rows
        .into_iter()
        .map(|row| (data_row_sort_key(&row, column_spec, column), row))
        .collect();
    keyed.sort_by(|left, right| compare_data_row_keys(&left.0, &right.0, sort_ascending));
    keyed.into_iter().map(|(_, row)| row).collect()
}

/// Returns `(entity, row)` pairs ordered by the configured sort column
/// (stable sort), keeping each row entity attached to its data, with
/// one precomputed sort key per row (PERF-MD3-03).
fn sort_row_pairs(
    rows: Vec<(Entity, Md3DataRow)>,
    columns: &[Md3DataColumn],
    sort_column: Option<usize>,
    sort_ascending: bool,
) -> Vec<(Entity, Md3DataRow)> {
    let Some(column) = sort_column else {
        return rows;
    };
    let Some(column_spec) = columns.get(column) else {
        return rows;
    };
    let mut keyed: Vec<(Md3DataRowSortKey, (Entity, Md3DataRow))> = rows
        .into_iter()
        .map(|pair| (data_row_sort_key(&pair.1, column_spec, column), pair))
        .collect();
    keyed.sort_by(|left, right| compare_data_row_keys(&left.0, &right.0, sort_ascending));
    keyed.into_iter().map(|(_, pair)| pair).collect()
}

/// Toggles the sort when a heading cell is activated, mirroring Flutter's
/// `DataColumn.onSort` (`containment.dart:1877`): the same column flips its
/// direction, a new column starts ascending.
///
/// The observer updates [`Md3DataTableState`], which
/// [`animate_md3_data_table_sort_arrows_system`] reads to rotate/fade the
/// arrow, repaints the heading labels (sorted `onSurface`, others
/// `onSurfaceVariant`), and reorders the data-row entities among their
/// existing slots in the table's child list.
///
/// The heading node keeps its position, and each row's selected styling
/// travels with its entity. [`Md3DataTableRow`] indices are rewritten to
/// the new display order.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive widget visual synchronisation step"
)]
fn on_md3_data_table_heading_activated(
    activate: On<Activate>,
    theme: Option<Res<Md3Theme>>,
    cells: Query<&Md3DataTableCell>,
    parents: Query<&ChildOf>,
    mut states: Query<&mut Md3DataTableState>,
    mut sort_data: Query<&mut Md3DataTableSortData>,
    mut children: Query<&mut Children>,
    mut text_colors: Query<&mut TextColor>,
    mut heading_metas: Query<&mut Md3A11yMeta>,
    mut commands: Commands,
) {
    let Ok(cell) = cells.get(activate.entity) else {
        return;
    };
    if cell.row.is_some() {
        return;
    }
    let column = cell.column;
    let Ok(heading_parent) = parents.get(activate.entity) else {
        return;
    };
    let heading = heading_parent.parent();
    let Ok(table_parent) = parents.get(heading) else {
        return;
    };
    let table = table_parent.parent();

    let ascending = {
        let Ok(mut state) = states.get_mut(table) else {
            return;
        };
        let ascending = if state.sort_column == Some(column) {
            !state.sort_ascending
        } else {
            true
        };
        state.sort_column = Some(column);
        state.sort_ascending = ascending;
        ascending
    };

    let sorted_rows = {
        let Ok(mut data) = sort_data.get_mut(table) else {
            return;
        };
        let rows = std::mem::take(&mut data.rows);
        sort_row_pairs(rows, &data.columns, Some(column), ascending)
    };

    // Snapshot the table's children, then permute only the row slots: every
    // non-row child (the heading) keeps its index, the sorted rows fill
    // the row slots front to back.
    let current_children: Vec<Entity> = {
        let Ok(table_children) = children.get_mut(table) else {
            if let Ok(mut data) = sort_data.get_mut(table) {
                data.rows = sorted_rows;
            }
            return;
        };
        table_children.iter().copied().collect()
    };
    let row_entity_set: std::collections::HashSet<Entity> =
        sorted_rows.iter().map(|(entity, _)| *entity).collect();
    let row_slots: Vec<usize> = current_children
        .iter()
        .enumerate()
        .filter(|(_, entity)| row_entity_set.contains(entity))
        .map(|(index, _)| index)
        .collect();
    if row_slots.len() != sorted_rows.len() {
        if let Ok(mut data) = sort_data.get_mut(table) {
            data.rows = sorted_rows;
        }
        return;
    }
    let mut desired: HashMap<Entity, usize> = current_children
        .iter()
        .enumerate()
        .map(|(index, entity)| (*entity, index))
        .collect();
    for ((entity, _), slot) in sorted_rows.iter().zip(row_slots.iter().copied()) {
        desired.insert(*entity, slot);
    }
    if let Ok(mut table_children) = children.get_mut(table) {
        table_children.sort_by(|left, right| desired.get(left).cmp(&desired.get(right)));
    }

    for (index, (entity, _)) in sorted_rows.iter().enumerate() {
        commands.entity(*entity).insert(Md3DataTableRow(index));
    }
    // Divider overlays are uniform across data rows and travel
    // with their row entities, so a re-sort needs no divider moves.
    if let Ok(mut data) = sort_data.get_mut(table) {
        data.rows = sorted_rows;
    }

    // Repaint the heading labels: every column reads `onSurface` (the
    // token the theme sync mirrors), sorted or not.
    if let Some(theme) = theme.as_deref() {
        let scheme = theme.color_scheme();
        let heading_cells: Vec<Entity> = children
            .get_mut(heading)
            .map_or_default(|heading_children| heading_children.iter().copied().collect());
        for heading_cell in heading_cells {
            let Ok(heading_column) = cells.get(heading_cell).map(|cell| cell.column) else {
                continue;
            };
            let token = theme
                .data_table_theme
                .as_ref()
                .and_then(|theme_data| theme_data.heading_text_color)
                .unwrap_or(SemanticToken::OnSurface);
            let text_entity = children
                .get_mut(heading_cell)
                .ok()
                .and_then(|cell_children| cell_children.first().copied());
            let Some(text_entity) = text_entity else {
                continue;
            };
            if let Ok(mut color) = text_colors.get_mut(text_entity) {
                color.0 = scheme.color(token);
            }
            commands
                .entity(text_entity)
                .insert(ThemeTextColor::new(token));
            if let Ok(mut meta) = heading_metas.get_mut(heading_cell) {
                let sorted = heading_column == column;
                if meta.selected != sorted {
                    meta.selected = sorted;
                }
                meta.value_text = Some(
                    md3_builtin_label(&theme.locale, sort_label(sorted, ascending)).to_owned(),
                );
            }
        }
    }
}

/// Built-in label variant naming one heading's sort state.
const fn sort_label(sorted: bool, ascending: bool) -> Md3BuiltInLabel {
    if sorted && ascending {
        Md3BuiltInLabel::SortedAscending
    } else if sorted {
        Md3BuiltInLabel::SortedDescending
    } else {
        Md3BuiltInLabel::NotSorted
    }
}

/// Per-cell padding of one column, mirroring Flutter's
/// `EdgeInsetsDirectional.only(start: ..., end: ...)` construction
/// (`data_table.dart:1166-1179`): the horizontal margin at the table
/// edges, half the column spacing between columns.
fn table_cell_padding(
    direction: LayoutDirection,
    column_index: usize,
    column_count: usize,
    horizontal_margin_dp: f32,
    column_spacing_dp: f32,
) -> UiRect {
    let start = if column_index == 0 {
        horizontal_margin_dp
    } else {
        column_spacing_dp / 2.0
    };
    let end = if column_index + 1 == column_count {
        horizontal_margin_dp
    } else {
        column_spacing_dp / 2.0
    };
    super::directional_padding(direction, start, 0.0, end, 0.0)
}

/// Spawns one cell container and its text label.
///
/// A cell whose token is `primary` (only reachable through a theme
/// `data_text_color` override) does not bind a theme text colour, so
/// its tint survives `sync_theme_colors_system`.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive cell spawn: container, heading toggle paint, label and sort arrow"
)]
fn spawn_cell(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    column: &Md3DataColumn,
    row: Option<usize>,
    column_index: usize,
    label: &str,
    token: SemanticToken,
    type_token: TypeScaleToken,
    padding: UiRect,
    sort_arrow: Option<Md3SortArrowSpec>,
) -> Entity {
    // Numeric columns align to the trailing edge and text columns to the
    // leading edge; both flip with the reading direction (trailing is the
    // physical left in RTL).
    let trailing_aligned = column.numeric ^ theme.direction.is_rtl();
    let justify = if trailing_aligned {
        JustifyContent::FlexEnd
    } else {
        JustifyContent::FlexStart
    };
    let mirror_theme = row.is_none() || token != SemanticToken::Primary;
    let mut cell = parent.spawn((
        Md3DataTableCell {
            row,
            column: column_index,
        },
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            justify_content: justify,
            // Heading cells fill the heading row height so the
            // InkWell hover/press paint covers the full cell, like
            // Flutter's heading `Container(height: ...)`
            // (`data_table.dart:920-940`).
            height: if row.is_none() {
                Val::Percent(100.0)
            } else {
                Val::Auto
            },
            // No gap between the label and the (possibly hidden) sort
            // arrow: Flutter puts its `_sortArrowPadding` spacer on the
            // arrow's far side (`data_table.dart:904-908`).
            column_gap: Val::ZERO,
            padding,
            flex_grow: if column.width_dp.is_some() { 0.0 } else { 1.0 },
            width: column.width_dp.map_or(Val::Auto, Val::Px),
            flex_shrink: 0.0,
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
    if row.is_none() {
        // Heading cells are the sort toggles (Flutter `DataColumn.onSort`): a
        // stock button so activation arrives as `Activate`, with picking
        // enabled (the painted text stays `IGNORE` and passes presses up).
        // Sortable headings are tab stops with a focus ring, and their
        // accessibility meta carries the sort state (the `aria-sort`
        // equivalent): `selected` marks the sorted column and
        // `value_text` names its direction. The heading observer rewrites
        // both on every activation.
        let mut heading_meta = Md3A11yMeta::new(Md3A11yRole::Button).with_label(label.to_owned());
        if let Some(spec) = &sort_arrow {
            if spec.sorted {
                heading_meta = heading_meta.with_selected();
            }
            heading_meta.value_text = Some(
                md3_builtin_label(&theme.locale, sort_label(spec.sorted, spec.ascending))
                    .to_owned(),
            );
        }
        // The heading's `InkWell` paints the plain theme ink layers
        // (hover 4 %, focus 12 %, highlight press, ripple) like every
        // other plain InkWell surface in the crate.
        let heading_fade = Md3StateLayerFade::default()
            .with_hover_alpha(INK_WELL_HOVER_ALPHA)
            .with_focus_alpha(INK_WELL_FOCUS_ALPHA)
            .with_plain_ink_well(true);
        cell.insert((
            UiWidgetButton,
            PickingInteraction::default(),
            Pickable::default(),
            TabIndex(0),
            Md3FocusRing::new(),
            heading_meta,
            Md3InteractionState::default(),
            heading_fade,
            Md3StackedHighlights::plain(),
            Md3MaxSplashes::DEFAULT,
            Md3RippleState {
                base_alpha: 0.0,
                ..Md3RippleState::new(SemanticToken::Surface)
            }
            .with_corner_radii_array([0.0; 4]),
        ));
        cell.observe(on_md3_data_table_heading_activated);
    }
    let style = type_token.style();
    let font_size = FontSize::Px(theme.scaled_sp(style.size_sp));
    let color = theme.color_scheme().color(token);
    cell.with_children(|cell_child| {
        // Flutter lays a heading row out in text direction: `rtl` for
        // numeric columns, so the sort arrow (and its far-side spacer)
        // sit on the leading side of the label (`data_table.dart:896-908`).
        if trailing_aligned && sort_arrow.is_some() {
            spawn_sort_arrow_spacer(cell_child);
            if let Some(spec) = &sort_arrow {
                spawn_sort_arrow(cell_child, theme, spec, column_index);
            }
            spawn_cell_label(
                cell_child,
                label,
                token,
                type_token,
                color,
                font_size,
                mirror_theme,
            );
        } else {
            spawn_cell_label(
                cell_child,
                label,
                token,
                type_token,
                color,
                font_size,
                mirror_theme,
            );
            if let Some(spec) = &sort_arrow {
                spawn_sort_arrow(cell_child, theme, spec, column_index);
                spawn_sort_arrow_spacer(cell_child);
            }
        }
    });
    cell.id()
}

/// Advances the sort-arrow rotation and fade of every spawned data table.
///
/// Flutter's `_SortArrow` rotates by π over 150 ms and fades over 150 ms on
/// `fastOutSlowIn` when the sort direction or column changes
/// (`data_table.dart:834, 1355`).
///
/// The system reads the current [`Md3DataTableState`] of each arrow's table:
/// a direction flip on the sorted column starts a 150 ms rotation of the same
/// arrow glyph (0 for ascending, π for descending, `π * easeIn(0.5) ≈ 0.99 rad`
/// at the midpoint), and the sortedness fade tracks whether the arrow's
/// column is sorted.
///
/// Reduced Motion snaps both instantly.
///
/// Heading activations toggle the sort through
/// `on_md3_data_table_heading_activated`, which writes the same
/// [`Md3DataTableState`] this system reads.
///
/// Every heading pre-spawns an arrow (hidden while unsorted, like Flutter's
/// always-built `_SortArrow`), so moving the sort to a column that was
/// unsorted at spawn fades its arrow in and rotates it on the next direction
/// flip.
///
/// Each settled flip turns the glyph a further π in the same direction —
/// Flutter accumulates the same total in `_orientationOffset` and resets the
/// controller (`data_table.dart:1376-1382`) — while a flip that lands
/// mid-rotation reverses back towards the offset the rotation started from.
pub fn animate_md3_data_table_sort_arrows_system(
    theme: Option<Res<Md3Theme>>,
    time: Option<Res<Time>>,
    ticker_gate: TickerGate,
    tables: Query<&Md3DataTableState>,
    mut arrows: Query<(
        Entity,
        &Md3DataTableSortArrow,
        &mut Md3DataTableSortArrowTransition,
        &mut UiTransform,
        &mut TextColor,
    )>,
) {
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let delta_secs = time.as_deref().map_or(0.0, Time::delta_secs);

    for (arrow_entity, arrow, mut transition, mut transform, mut color) in &mut arrows {
        let Ok(state) = tables.get(arrow.table) else {
            continue;
        };
        let allowed = ticker_gate.allows(arrow_entity);
        let sorted = state.sort_column == Some(arrow.column);
        let ascending = state.sort_ascending;

        // Sortedness fade (150 ms, `fastOutSlowIn` in both directions via
        // `opacity()`). The clock is a linear `TimedCurve` controller
        // rebuilt towards a new target with a duration proportional to
        // the remaining controller distance.
        let fade_target: f32 = if sorted { 1.0 } else { 0.0 };
        // Exact endpoint comparison: both sides are the literal `0.0`/`1.0`
        // fade targets, never computed floats.
        if fade_target.to_bits() != transition.fade_controller.to.to_bits() {
            let current = transition.fade_controller.value();
            let remaining_secs = (fade_target - current).abs() * SORT_ARROW_DURATION_SECS;
            transition.fade_controller =
                TimedCurve::new(current, fade_target, remaining_secs, EasingCurve::Linear);
        }
        // `TickerMode` gate (ANIM-15/MOT-01): a muted arrow keeps its
        // rendered rotation/alpha while both clocks accrue wall time, so
        // re-enabling jumps to the accrued position.
        if allowed {
            let _ = transition.fade_controller.step(delta_secs, reduced_motion);
        } else {
            transition.fade_controller.accrue_muted(
                delta_secs,
                reduced_motion,
                ReducedMotionStyle::Snap,
            );
        }

        // Direction flip on the sorted column rotates the same glyph by π
        // (`Curves.easeIn` — `Cubic(0.42, 0.0, 1.0, 1.0)`, `curves.dart:1527`
        // — over 150 ms through `_SortArrowState`'s
        // `Tween(0.0, π)`/`CurveTween` chain, so at the 75 ms midpoint the
        // arrow has turned `π * easeIn(0.5) ≈ 0.99 rad`, not π/2; settled
        // flips always forward like Flutter's offset accumulation);
        // gaining the sort settles the rotation at its target instantly.
        let target_angle = if ascending { 0.0 } else { std::f32::consts::PI };
        if sorted && !transition.sorted {
            transition.rotation = TimedCurve::settled_at(target_angle);
        } else if sorted && ascending != transition.ascending {
            let current = transition.rotation.value();
            let next_angle = if transition.rotation.is_complete() {
                current + std::f32::consts::PI
            } else {
                // Mid-flight retarget reverses back towards the offset
                // this rotation started from (the curve's `from`).
                transition.rotation.from
            };
            transition.rotation = TimedCurve::new(
                current,
                next_angle,
                SORT_ARROW_DURATION_SECS,
                EasingCurve::EaseIn,
            );
        }
        transition.ascending = ascending;
        transition.sorted = sorted;

        if !transition.rotation.is_complete() {
            if allowed {
                let _ = transition.rotation.step(delta_secs, reduced_motion);
            } else {
                transition.rotation.accrue_muted(
                    delta_secs,
                    reduced_motion,
                    ReducedMotionStyle::Snap,
                );
            }
        }
        if !allowed {
            continue;
        }

        let rotation = Rot2::radians(transition.angle_radians());
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
        let expected = transition
            .base_color
            .with_alpha(transition.base_color.alpha() * transition.opacity());
        if color.0 != expected {
            color.0 = expected;
        }
    }
}

/// Spawns an empty data table with the default Material Design 3 configuration.
#[must_use]
pub fn md_data_table(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
    Md3DataTable::new().spawn(parent, theme)
}

#[cfg(test)]
mod tests {
    use super::{Md3DataColumn, Md3DataRow, sort_row_pairs, sort_rows};
    use bevy::ecs::entity::Entity;

    fn rows(cells: &[&str]) -> Vec<Md3DataRow> {
        cells.iter().map(|cell| Md3DataRow::new([*cell])).collect()
    }

    fn first_cells(rows: &[Md3DataRow]) -> Vec<&str> {
        rows.iter()
            .map(|row| row.cells.first().map_or("", String::as_str))
            .collect()
    }

    #[test]
    fn text_sort_is_case_insensitive_and_stable_in_both_directions() {
        // PERF-MD3-03: the precomputed lowercase keys keep the former
        // comparator semantics — case-insensitive text order, ties in
        // their original relative order ascending and descending.
        let columns = [Md3DataColumn::new("Dish")];
        let ascending = sort_rows(
            rows(&["banana", "Apple", "apple", "Banana"]),
            &columns,
            Some(0),
            true,
        );
        assert_eq!(
            first_cells(&ascending),
            ["Apple", "apple", "banana", "Banana"]
        );
        let descending = sort_rows(
            rows(&["banana", "Apple", "apple", "Banana"]),
            &columns,
            Some(0),
            false,
        );
        assert_eq!(
            first_cells(&descending),
            ["banana", "Banana", "Apple", "apple"]
        );
    }

    #[test]
    fn numeric_sort_parses_values_and_falls_back_to_text() {
        // PERF-MD3-03: both-sides-parse pairs compare numerically;
        // a pair with an unparsable cell falls back to the lowercased
        // text comparison, exactly as the former comparator did.
        let columns = [Md3DataColumn::numeric("Calories")];
        let ascending = sort_rows(rows(&["10", "2", "30"]), &columns, Some(0), true);
        assert_eq!(first_cells(&ascending), ["2", "10", "30"]);
        let descending = sort_rows(rows(&["10", "2", "30"]), &columns, Some(0), false);
        assert_eq!(first_cells(&descending), ["30", "10", "2"]);

        // Both unparsable: plain case-insensitive text order.
        let fallback = sort_rows(rows(&["zeta", "Alpha"]), &columns, Some(0), true);
        assert_eq!(first_cells(&fallback), ["Alpha", "zeta"]);
        // One unparsable side: the lowercased strings decide ("9" < "a").
        let mixed = sort_rows(rows(&["a", "9"]), &columns, Some(0), true);
        assert_eq!(first_cells(&mixed), ["9", "a"]);
        // Missing cells sort as the empty string.
        let missing = sort_rows(
            vec![Md3DataRow::new(["b"]), Md3DataRow::default()],
            &columns,
            Some(0),
            true,
        );
        assert_eq!(first_cells(&missing), ["", "b"]);
    }

    #[test]
    fn sort_row_pairs_keeps_entities_attached_in_sorted_order() {
        // PERF-MD3-03: the entity-pair path precomputes the same keys
        // and keeps each entity attached to its row data.
        let columns = [Md3DataColumn::numeric("Calories")];
        let pairs: Vec<(Entity, Md3DataRow)> = rows(&["10", "2", "30"])
            .into_iter()
            .map(|row| (Entity::PLACEHOLDER, row))
            .collect();
        let sorted = sort_row_pairs(pairs, &columns, Some(0), true);
        let cells: Vec<&str> = sorted
            .iter()
            .map(|(_, row)| row.cells.first().map_or("", String::as_str))
            .collect();
        assert_eq!(cells, ["2", "10", "30"]);
        assert!(
            sorted
                .iter()
                .all(|(entity, _)| *entity == Entity::PLACEHOLDER),
            "entities travel with their rows"
        );
    }
}
