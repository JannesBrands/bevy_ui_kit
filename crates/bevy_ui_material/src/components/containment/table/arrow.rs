//! Heading sort-arrow and label spawning for data tables.

use std::collections::HashMap;

use bevy::color::{Alpha, Color};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands, Children};
use bevy::ecs::query::With;
use bevy::ecs::system::Query;
use bevy::math::Rot2;
use bevy::picking::Pickable;
use bevy::text::{FontSize, TextColor, TextFont, TextLayoutInfo};
use bevy::ui::widget::Text;
use bevy::ui::{ComputedNode, Node, UiTransform, Val, Val2};

use crate::core::assets::{Md3ButtonIcon, Md3IconId, material_symbol_glyph};
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3Theme, ThemeTextColor};
use crate::foundations::typography::{ThemeTypography, TypeScaleToken};

use super::{
    DATA_TABLE_SORT_ARROW_GAP_DP, Md3DataTableCell, Md3DataTableSortArrow,
    Md3DataTableSortArrowTransition, Md3DataTableSortData,
};

/// Spawn-time sort configuration of one heading cell (internal).
pub(super) struct Md3SortArrowSpec {
    /// Owning table root.
    pub(super) table: Entity,
    /// Initial sort direction.
    pub(super) ascending: bool,
    /// Whether the column is the sorted one at spawn.
    pub(super) sorted: bool,
}

/// Spawns the `2 dp` spacer on the far side of a heading sort arrow
/// (Flutter `_sortArrowPadding`, `data_table.dart:907`).
pub(super) fn spawn_sort_arrow_spacer(parent: &mut ChildSpawnerCommands<'_>) {
    parent.spawn((
        Node {
            width: Val::Px(DATA_TABLE_SORT_ARROW_GAP_DP),
            flex_shrink: 0.0,
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
}

/// Spawns one heading cell's text label.
#[allow(
    clippy::too_many_arguments,
    reason = "cell label spawn mirrors the cell builder fields"
)]
pub(super) fn spawn_cell_label(
    parent: &mut ChildSpawnerCommands<'_>,
    label: &str,
    token: SemanticToken,
    type_token: TypeScaleToken,
    color: Color,
    font_size: FontSize,
    mirror_theme: bool,
) {
    let mut text = parent.spawn((
        Text::new(label.to_owned()),
        TextFont {
            font_size,
            ..TextFont::default()
        },
        TextColor(color),
        ThemeTypography::new(type_token),
        Pickable::IGNORE,
    ));
    if mirror_theme {
        text.insert(ThemeTextColor::new(token));
    }
}

/// Spawns one heading cell's sort arrow: the `arrow_upward` icon glyph
/// at `16 dp`, rotated by π for descending (Flutter `_SortArrow`,
/// `data_table.dart:1427-1446`), with its `-1.5 dp` baseline offset.
pub(super) fn spawn_sort_arrow(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    spec: &Md3SortArrowSpec,
    column_index: usize,
) {
    // The arrow paints in the sorted heading colour at both ends of
    // its fade: a hidden arrow that gains the sort must fade in as
    // `onSurface`, not in the unsorted label colour it spawned with.
    let arrow_color = theme.color_scheme().color(SemanticToken::OnSurface);
    let transition = if spec.sorted {
        Md3DataTableSortArrowTransition::spawned(spec.ascending, arrow_color)
    } else {
        Md3DataTableSortArrowTransition::hidden(spec.ascending, arrow_color)
    };
    let initial_color = arrow_color.with_alpha(arrow_color.alpha() * transition.opacity());
    let icon = Md3IconId::custom("arrow_upward");
    let _ = parent.spawn((
        Md3DataTableSortArrow {
            column: column_index,
            table: spec.table,
        },
        Md3ButtonIcon { icon: icon.clone() },
        transition,
        Text::new(material_symbol_glyph(&icon)),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(16.0)),
            ..TextFont::default()
        },
        TextColor(initial_color),
        UiTransform {
            translation: Val2::new(Val::ZERO, Val::Px(-1.5)),
            rotation: Rot2::radians(transition.angle_radians()),
            ..UiTransform::default()
        },
        Node {
            width: Val::Px(16.0),
            height: Val::Px(16.0),
            flex_shrink: 0.0,
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
}

/// Settled per-column widths of a spawned [`Md3DataTable`], solved by
/// [`sync_md3_data_table_column_widths_system`] from measured cell
/// intrinsics (empty until the first layout measurement).
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub(in crate::components::containment) struct Md3DataTableColumnLayout {
    /// Total width of each column in density-independent pixels,
    /// including its cell paddings, in declaration order.
    widths: Vec<f32>,
    /// Per-text-label intrinsic widths captured from shaped layouts.
    ///
    /// A wrapped label's laid-out width depends on the width it was
    /// given, so feeding it back as the next ideal would shrink the
    /// column on every pass. Instead the first single-line shaping
    /// of each label is cached here (keyed by the label entity, the
    /// text and the font size) and reused until either changes.
    text_intrinsics: HashMap<Entity, CachedTextIntrinsic>,
}

/// Intrinsic (min/max) width of one shaped text label, in dp.
#[derive(Debug, Clone, PartialEq)]
struct CachedTextIntrinsic {
    /// Label text the widths were measured from.
    text: String,
    /// Pixel font size the widths were measured at (0 for non-pixel
    /// sizes, which kit cell labels never use).
    font_size_px: f32,
    /// Debug identity of the label's `FontSource` at measure time.
    /// Shaping can happen against a fallback font before the theme
    /// font asset has loaded (or under feature unification that
    /// enables a default font); without this key those widths would
    /// stick forever in an `exact` entry even after the real font
    /// arrives and metrics change.
    font_key: String,
    /// Max intrinsic width (the label on one line).
    max_width: f32,
    /// Min intrinsic width (its longest word).
    min_width: f32,
    /// Whether the widths came from a single-line shaping. A
    /// multi-line estimate may be refined by a later single-line
    /// shaping; an exact entry is never overwritten by a wrapped
    /// re-measurement.
    exact: bool,
    /// Whether the widths are the deterministic per-character
    /// fallback used only while no shaped layout exists for the
    /// label (hosts without `UiPlugin` text shaping, or fonts that
    /// have not finished loading). The first shaped measurement
    /// always replaces an estimated entry; estimated values are
    /// derived from the text and font size alone, so they cannot
    /// feed back through the laid-out width.
    estimated: bool,
}

/// Converts a small count (characters, columns) to `f32` by
/// summing unit values, avoiding a lossy `as` cast. Counts here
/// are label lengths and column counts, so the loop is trivial.
fn count_to_f32(count: usize) -> f32 {
    (0..count).map(|_| 1.0_f32).sum()
}

/// Max/min intrinsic widths of one shaped text label, recovered from
/// its [`TextLayoutInfo`] run advances (logical dp).
///
/// The run rectangles carry each visual line's advance width, so the
/// unwrapped max is the sum over lines plus one average advance per
/// soft break (the space a break trims); the min is the longest word
/// scaled by the label's own average advance. `exact` is true when
/// the label was shaped on a single line, where both values are
/// direct advances rather than reconstructions. Returns `None`
/// until the label has been shaped at all; the caller then falls
/// back to the deterministic estimate documented on
/// [`CachedTextIntrinsic`].
fn shaped_text_intrinsics(
    text: &str,
    layout: &TextLayoutInfo,
    computed: &ComputedNode,
) -> Option<(f32, f32, bool)> {
    let scale = computed.inverse_scale_factor;
    if !scale.is_finite() || scale <= 0.0 || layout.run_geometry.is_empty() {
        return None;
    }
    let mut runs: Vec<&bevy::text::RunGeometry> = layout.run_geometry.iter().collect();
    runs.sort_by(|left, right| {
        left.bounds
            .min
            .y
            .total_cmp(&right.bounds.min.y)
            .then_with(|| left.bounds.min.x.total_cmp(&right.bounds.min.x))
    });
    let mut line_widths: Vec<f32> = Vec::new();
    let mut current_y = f32::NEG_INFINITY;
    for run in runs {
        if (run.bounds.min.y - current_y).abs() > 0.01 {
            line_widths.push(0.0);
            current_y = run.bounds.min.y;
        }
        if let Some(line) = line_widths.last_mut() {
            *line = f32::mul_add(run.bounds.width(), scale, *line);
        }
    }
    if line_widths.is_empty() {
        return None;
    }
    let char_count = count_to_f32(text.chars().count().max(1));
    let summed: f32 = line_widths.iter().sum();
    let average_advance = summed / char_count;
    let breaks = count_to_f32(line_widths.len().saturating_sub(1));
    let max_width = f32::mul_add(average_advance, breaks, summed);
    let longest_word = count_to_f32(
        text.split_whitespace()
            .map(|word| word.chars().count().max(1))
            .max()
            .unwrap_or(1),
    );
    let min_width = (max_width / char_count) * longest_word;
    if max_width.is_finite() && max_width > 0.0 {
        Some((max_width, min_width.min(max_width), line_widths.len() == 1))
    } else {
        None
    }
}

/// Read queries of the width sync, bundled so the per-cell
/// measurement helper stays a small plain function.
#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::components::containment) struct Md3DataTableWidthQueries<'w, 's> {
    /// Cell -> row -> table parent chain.
    parents: Query<'w, 's, &'static ChildOf>,
    /// Laid-out logical sizes.
    computed: Query<'w, 's, &'static ComputedNode>,
    /// Shaped text runs.
    layouts: Query<'w, 's, &'static TextLayoutInfo>,
    /// Label texts and their fonts.
    texts: Query<'w, 's, (&'static Text, &'static TextFont)>,
    /// Sort-arrow markers (their presence sizes a heading cell).
    arrows: Query<'w, 's, (), With<Md3DataTableSortArrow>>,
}

const fn px_of(value: Val) -> f32 {
    match value {
        Val::Px(px) => px.max(0.0),
        _ => 0.0,
    }
}

fn cell_belongs_to(parents: &Query<&ChildOf>, cell: Entity, root: Entity) -> bool {
    let Ok(row) = parents.get(cell) else {
        return false;
    };
    parents
        .get(row.parent())
        .is_ok_and(|table| table.parent() == root)
}

/// Resolves one label's intrinsic widths through the per-table
/// cache: shaped measurements update the cached entry (see
/// [`CachedTextIntrinsic`]), and labels that have never been shaped
/// fall back to the deterministic per-character estimate — derived
/// from the text and font size alone, so it cannot feed back
/// through a laid-out width, and replaced by the first shaped
/// measurement.
fn resolve_label_intrinsic(
    cache: &mut HashMap<Entity, CachedTextIntrinsic>,
    child: Entity,
    text: &str,
    font_size_px: f32,
    font_key: &str,
    shaped: Option<(f32, f32, bool)>,
) -> Option<(f32, f32)> {
    let estimated = if font_size_px > 0.0 && !text.is_empty() {
        let per_char = font_size_px * 0.55;
        let max_width = count_to_f32(text.chars().count()) * per_char;
        let longest_word = count_to_f32(
            text.split_whitespace()
                .map(|word| word.chars().count().max(1))
                .max()
                .unwrap_or(1),
        );
        Some((max_width, longest_word * per_char, false))
    } else {
        None
    };
    let mut replaced_estimate = false;
    let intrinsic = match cache.get_mut(&child) {
        Some(entry)
            if entry.text == text
                && (entry.font_size_px - font_size_px).abs() < 0.01
                && entry.font_key == font_key =>
        {
            if let Some((max_width, min_width, exact)) = shaped {
                if entry.estimated || (exact && !entry.exact) {
                    replaced_estimate = entry.estimated;
                    entry.max_width = max_width;
                    entry.min_width = min_width;
                    entry.exact = exact;
                    entry.estimated = false;
                } else if !entry.exact && max_width > entry.max_width {
                    entry.max_width = max_width;
                    entry.min_width = min_width.min(max_width);
                }
            }
            Some((entry.max_width, entry.min_width))
        }
        _ => {
            cache.remove(&child);
            let chosen = shaped.or(estimated);
            chosen.map(|(max_width, min_width, exact)| {
                cache.insert(
                    child,
                    CachedTextIntrinsic {
                        text: text.to_owned(),
                        font_size_px,
                        font_key: font_key.to_owned(),
                        max_width,
                        min_width,
                        exact,
                        estimated: shaped.is_none(),
                    },
                );
                (max_width, min_width)
            })
        }
    };
    if replaced_estimate {
        // Shaping just became available for this table (fonts
        // loaded): drop every other estimated entry so the next
        // solve recomputes from one consistent measurement regime
        // instead of mixing estimates with shaped widths.
        cache.retain(|entity, entry| *entity == child || !entry.estimated);
    }
    intrinsic
}

/// Measures one cell's (max, min) intrinsic widths including its
/// horizontal padding and — for heading cells — the laid-out boxes
/// of the sort-arrow children actually present (arrow plus its
/// far-side spacer; Flutter builds both only with an `onSort`).
/// `seen` collects the label entities measured, for cache pruning.
fn measure_cell_intrinsics(
    queries: &Md3DataTableWidthQueries<'_, '_>,
    cache: &mut HashMap<Entity, CachedTextIntrinsic>,
    cell: &Md3DataTableCell,
    node: &Node,
    children: &Children,
    seen: &mut std::collections::HashSet<Entity>,
) -> Option<(f32, f32)> {
    let padding = px_of(node.padding.left) + px_of(node.padding.right);
    let mut cell_max = 0.0_f32;
    let mut cell_min = 0.0_f32;
    let mut heading_extra = 0.0_f32;
    for child in children {
        if queries.arrows.get(*child).is_ok() {
            if cell.row.is_none()
                && let Ok(child_node) = queries.computed.get(*child)
            {
                heading_extra = f32::mul_add(
                    child_node.size().x,
                    child_node.inverse_scale_factor(),
                    heading_extra,
                );
            }
            continue;
        }
        if let Ok((text, font)) = queries.texts.get(*child) {
            seen.insert(*child);
            let font_size_px = match font.font_size {
                FontSize::Px(px) => px,
                _ => 0.0,
            };
            let shaped = match (queries.computed.get(*child), queries.layouts.get(*child)) {
                (Ok(node), Ok(info)) => shaped_text_intrinsics(text, info, node),
                _ => None,
            };
            if let Some((max_width, min_width)) = resolve_label_intrinsic(
                cache,
                *child,
                text,
                font_size_px,
                &format!("{:?}", font.font),
                shaped,
            ) {
                cell_max = cell_max.max(max_width);
                cell_min = cell_min.max(min_width);
            }
        } else if cell.row.is_none()
            && let Ok(child_node) = queries.computed.get(*child)
        {
            // The arrow's far-side spacer: a plain box with no text.
            heading_extra = f32::mul_add(
                child_node.size().x,
                child_node.inverse_scale_factor(),
                heading_extra,
            );
        }
    }
    if cell_max <= 0.0 {
        return None;
    }
    Some((
        cell_max + padding + heading_extra,
        cell_min + padding + heading_extra,
    ))
}

/// Solves data-table column widths from measured cell intrinsics,
/// mirroring Flutter's `RenderTable` algorithm
/// (`rendering/table.dart:1064-1280`, `data_table.dart:1180-1186`):
/// each column's ideal (and min) width is the widest cell intrinsic
/// (label text plus cell padding, plus the sort-arrow children that
/// are actually present in a heading cell — Flutter builds the
/// arrow and its spacer only when the column has an `onSort`,
/// `data_table.dart:900-909`); the only text column (when exactly
/// one exists) flexes to fill the table width. A column with an
/// explicit `width_dp` has min == max == that width.
pub(in crate::components::containment) fn sync_md3_data_table_column_widths_system(
    mut tables: Query<(Entity, &Md3DataTableSortData, &mut Md3DataTableColumnLayout)>,
    queries: Md3DataTableWidthQueries<'_, '_>,
    mut cells: Query<(Entity, &Md3DataTableCell, &mut Node, &Children)>,
) {
    for (root, sort_data, mut layout) in &mut tables {
        let column_count = sort_data.columns.len();
        if column_count == 0 {
            continue;
        }
        let Ok(root_node) = queries.computed.get(root) else {
            continue;
        };
        // A zero measured width means no layout width is known yet:
        // solve to the ideal widths, like Flutter with an unbounded
        // constraint (no flex growth).
        let available = root_node.size().x * root_node.inverse_scale_factor();
        let mut ideals = vec![0.0_f32; column_count];
        let mut mins = vec![0.0_f32; column_count];
        let mut measured = vec![false; column_count];
        let mut seen_labels = std::collections::HashSet::new();
        for (cell_entity, cell, node, children) in &cells {
            if cell.column >= column_count || !cell_belongs_to(&queries.parents, cell_entity, root)
            {
                continue;
            }
            if let Some((cell_max, cell_min)) = measure_cell_intrinsics(
                &queries,
                &mut layout.text_intrinsics,
                cell,
                node,
                children,
                &mut seen_labels,
            ) {
                ideals[cell.column] = ideals[cell.column].max(cell_max);
                mins[cell.column] = mins[cell.column].max(cell_min);
                measured[cell.column] = true;
            }
        }
        layout
            .text_intrinsics
            .retain(|entity, _| seen_labels.contains(entity));
        let fixed: Vec<Option<f32>> = sort_data
            .columns
            .iter()
            .map(|column| {
                column
                    .width_dp
                    .filter(|width| width.is_finite() && *width >= 0.0)
            })
            .collect();
        for (index, width) in fixed.iter().enumerate() {
            if width.is_some() {
                measured[index] = true;
            }
        }
        if measured.iter().any(|ready| !ready) {
            continue;
        }
        let text_columns: Vec<usize> = sort_data
            .columns
            .iter()
            .enumerate()
            .filter(|(_, column)| !column.numeric)
            .map(|(index, _)| index)
            .collect();
        let flex_column = if text_columns.len() == 1 && fixed[text_columns[0]].is_none() {
            Some(text_columns[0])
        } else {
            None
        };
        let widths = solve_column_widths(ideals, mins, flex_column, &fixed, available);
        let unchanged = layout.widths.len() == widths.len()
            && layout
                .widths
                .iter()
                .zip(widths.iter())
                .all(|(current, next)| (current - next).abs() < 0.01);
        if !unchanged {
            layout.widths.clone_from(&widths);
        }
        // Even when the solved widths are unchanged, cells spawned
        // or changed since the last solve (rows added at runtime)
        // must still receive them; only cells whose width or flex
        // actually differs are written.
        for (cell_entity, cell, mut node, _children) in &mut cells {
            if cell.column < widths.len() && cell_belongs_to(&queries.parents, cell_entity, root) {
                let target = Val::Px(widths[cell.column]);
                if node.width != target || node.flex_grow != 0.0 {
                    node.width = target;
                    node.flex_grow = 0.0;
                }
            }
        }
    }
}

/// Solves column widths following Flutter's `RenderTable` steps
/// (`rendering/table.dart:1064-1280`):
///
/// 1. start from the ideal (max intrinsic) widths, with fixed
///    `width_dp` columns at min == max == their width;
/// 2. grow the flex column (the only text column) so the table
///    fills `available`;
/// 3. with no flex column, grow every column by the same delta so
///    the table reaches `available`;
/// 4. when over-full, shrink the flex column by its flex share
///    down to its min intrinsic first, then shrink the remaining
///    columns by equal amounts, never below their mins (the table
///    overflows rather than violating a min).
fn solve_column_widths(
    mut ideals: Vec<f32>,
    mut mins: Vec<f32>,
    flex_column: Option<usize>,
    fixed: &[Option<f32>],
    available: f32,
) -> Vec<f32> {
    const EPSILON: f32 = 1e-4;
    for (index, width) in fixed.iter().enumerate() {
        if let Some(width) = width {
            ideals[index] = *width;
            mins[index] = *width;
        }
    }
    for (width, min) in ideals.iter().zip(mins.iter_mut()) {
        *min = (*min).min(*width).max(0.0);
    }
    let columns = ideals.len();
    let mut widths = ideals;
    let mut total: f32 = widths.iter().sum();
    if available > 0.0 && total < available {
        if let Some(flex) = flex_column.filter(|flex| *flex < columns) {
            widths[flex] += available - total;
        } else if columns > 0 {
            // Step 3: no flex column — spread the leftover equally.
            let delta = (available - total) / count_to_f32(columns);
            for width in &mut widths {
                *width += delta;
            }
        }
        total = available;
    }
    if available > 0.0 && total > available {
        let mut deficit = total - available;
        let mut flexes: Vec<Option<f32>> = vec![None; columns];
        if let Some(flex) = flex_column.filter(|flex| *flex < columns) {
            flexes[flex] = Some(1.0);
        }
        let mut total_flex = if flex_column.is_some() { 1.0 } else { 0.0 };
        let mut available_columns = columns;
        // Step 4a: shrink flexible columns (by flex share) down to
        // their mins.
        while deficit > EPSILON && total_flex > EPSILON {
            let mut new_total_flex = 0.0;
            for index in 0..columns {
                let Some(flex) = flexes[index] else {
                    continue;
                };
                let new_width = widths[index] - deficit * flex / total_flex;
                if new_width <= mins[index] {
                    deficit -= widths[index] - mins[index];
                    widths[index] = mins[index];
                    flexes[index] = None;
                    available_columns = available_columns.saturating_sub(1);
                } else {
                    deficit -= widths[index] - new_width;
                    widths[index] = new_width;
                    new_total_flex += flex;
                }
            }
            total_flex = new_total_flex;
        }
        // Step 4b: shrink the remaining columns by equal amounts,
        // clamped to their mins.
        while deficit > EPSILON && available_columns > 0 {
            let delta = deficit / count_to_f32(available_columns);
            let mut new_available_columns = 0;
            for index in 0..columns {
                let available_delta = widths[index] - mins[index];
                if available_delta > 0.0 {
                    if available_delta <= delta {
                        deficit -= available_delta;
                        widths[index] = mins[index];
                    } else {
                        deficit -= delta;
                        widths[index] -= delta;
                        new_available_columns += 1;
                    }
                }
            }
            available_columns = new_available_columns;
        }
    }
    widths
}

#[cfg(test)]
mod tests {
    use super::solve_column_widths;

    #[test]
    fn no_flex_columns_share_the_leftover_equally() {
        // RenderTable step 3: without a flex column, an under-full
        // table grows every column by the same delta.
        let widths = solve_column_widths(
            vec![50.0, 60.0],
            vec![50.0, 60.0],
            None,
            &[None, None],
            200.0,
        );
        assert_eq!(widths, vec![95.0, 105.0]);
    }

    #[test]
    fn shrink_hits_flex_first_then_others_never_below_min() {
        // RenderTable step 4: the flex (only text) column absorbs the
        // deficit down to its min intrinsic width first; only then do
        // the remaining columns shrink, also floored at their mins.
        let widths = solve_column_widths(
            vec![200.0, 200.0],
            vec![30.0, 150.0],
            Some(0),
            &[None, None],
            200.0,
        );
        assert_eq!(widths, vec![30.0, 170.0]);
        // Both at min: widths stay at mins (table overflows) instead
        // of shrinking below them.
        let widths = solve_column_widths(
            vec![200.0, 200.0],
            vec![150.0, 150.0],
            Some(0),
            &[None, None],
            100.0,
        );
        assert_eq!(widths, vec![150.0, 150.0]);
    }

    #[test]
    fn fixed_column_keeps_its_width_when_shrinking() {
        // A `width_dp` column has min == max intrinsic, so the
        // shrink steps pass over it and the flex column absorbs
        // the whole deficit.
        let widths = solve_column_widths(
            vec![100.0, 200.0],
            vec![100.0, 50.0],
            Some(1),
            &[Some(100.0), None],
            200.0,
        );
        assert_eq!(widths, vec![100.0, 100.0]);
    }

    #[test]
    fn flex_column_grows_to_fill() {
        let widths = solve_column_widths(
            vec![120.0, 90.0],
            vec![120.0, 90.0],
            Some(0),
            &[None, None],
            312.0,
        );
        assert_eq!(widths, vec![222.0, 90.0]);
    }
}
