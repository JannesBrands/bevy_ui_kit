//! Post-layout table column pricing: the runtime half of Flutter's
//! `RenderTable` (WP-21-3/C-07 + C-08).
//!
//! Flutter prices its columns while laying out
//! (`rendering/table.dart` › `_computeColumnWidths`, `:1064-1229`):
//!
//! 1. every column starts at its ideal width (`maxIntrinsicWidth`), with
//!    its minimum (`minIntrinsicWidth`) and flex factor collected;
//! 2. flex columns grow proportionally so the table reaches the incoming
//!    `maxWidth` (or `minWidth` when unbounded) — or, with no flex
//!    columns, every column grows equally toward `minWidth`;
//! 3. a table wider than `maxWidth` sheds the deficit flex-first
//!    (proportionally, retrying columns that hit their minimum), then
//!    equally from the columns that are not at their minimum.
//!
//! Bevy/Taffy has no intrinsic measurement and no mid-layout hook, so
//! [`sync_table_runtime_system`] reconstructs the inputs in
//! `UiSystems::PostLayout` from the previous layout (WP-22-6/F-06):
//!
//! - **Only intrinsic-ish columns are priced.** Columns whose policy a
//!   single native grid track cannot represent — `Intrinsic` (with or
//!   without flex), `MinContent`, `MaxContent`, `Auto`, and the
//!   `Min`/`Max` combinators (whose spawn-time track is only one side
//!   of the combination) — are priced through `_computeColumnWidths`
//!   and written back as pixel tracks. Every other column keeps its
//!   native spawn track exactly: `Flex` stays a flex (`fr`) track,
//!   `Fraction`/`Percent` stay percentage tracks and `Fixed` stays a
//!   pixel track, so Taffy redistributes them itself on every resize
//!   instead of reading a pixel snapshot of the last interval. The
//!   priced widths still feed the cell stamps below, so the Flutter
//!   algorithm's global growth/deficit distribution stays the
//!   reference for what a native column's width will be.
//! - **Intrinsics come from two untightened proxy measurements, never
//!   from the tightened cells.** For every cell in a priced column the
//!   pass maintains two hidden, absolute, top-level *proxy* entity
//!   trees (WP-28-2/C-L06, F-42; see `runtime_table_proxy` for the full
//!   mirror contract):
//!   - the **max-content probe** mirrors the cell subtree with its text
//!     forced to `NoWrap` and measures the single-line ideal width
//!     (Flutter's `maxIntrinsicWidth`, `rendering/table.dart:1086-1103`);
//!   - the **min-content probe** mirrors the same subtree with its text
//!     forced to wrap (`WordBoundary`) inside a `min_content` grid host
//!     and measures the wrapped minimum width (Flutter's
//!     `minIntrinsicWidth`), so wrappable cells shrink below their
//!     single-line width in the deficit shed.
//!
//!   Both clones mirror the runtime layout markers (`AspectRatio`,
//!   `Wrap`, `FittedBox`, `Align`, sizing/escape boxes, flex/stack/grid
//!   containers, `IntrinsicWidth`/`IntrinsicHeight`, …) with their
//!   runtime-owned stamps reset, so the ordinary `PostLayout` passes
//!   price the markers under the proxies' unbounded interval instead of
//!   measuring the real cell's tightened layout. Delegate-driven
//!   layouts (`Flow`, `CustomMultiChildLayout`, builder rebuilds) and
//!   nested tables are the documented structural limit and are measured
//!   from their authored node geometry. A content change re-prices its
//!   column on the next passes instead of freezing at the first
//!   tightened size (WP-21-3 read the tightened cells back, so
//!   `min == max == measured` forever). Until a proxy has been laid out
//!   once, the pass falls back to the cell's measured extent (still
//!   untightened then: no stamp has landed yet) and, once stamps exist,
//!   waits for the proxies instead of pricing from the tightened cell.
//! - **Cells are stamped, never resized.** A [`TableCellNode`]-marked
//!   cell (spawned by [`TableCell`](super::TableCell)) keeps its
//!   authored `width`; the priced column width lands only as
//!   `min_width`/`max_width` bound stamps (the WP-22-4 pattern):
//!   stretch cells get the tight pair `min == max == priced` (Flutter
//!   lays cells out with `BoxConstraints.tightFor(width: widths[x])`,
//!   `rendering/table.dart:1398`), while cells with an explicit
//!   horizontal alignment (`justify_self` start/center/end) get only
//!   the `max_width` cap, so their authored/content width survives
//!   and the justification keeps positioning the cell inside its
//!   track (the WP-21-3 behaviour a tight `width` write used to kill
//!   from the second frame on). Stamp ownership mirrors the wrap
//!   pass: a bound is rewritten only while it still holds `auto` or
//!   the exact pixel value this pass last stamped (recorded in
//!   [`TableCellNode`]); a host bound always wins and drops the
//!   record. Everything settles with the usual one-pass lag, plus
//!   one extra layout for a freshly spawned proxy.
//!
//! Column gaps are not part of the algorithm (Flutter tables have
//! none outside borders) and are not deducted.

use super::flex::TextBaseline;
use super::runtime_common::{
    EXACT_F32_EPSILON, PassThroughNode, ProbeContext, RuntimeAxis, content_extent, logical_size,
    margin_axis_px, parent_probe,
};
use super::runtime_flex::{FlexChildKind, FlexContainerNode};
use super::runtime_table_proxy::{
    ProxyMarkersA, ProxyMarkersB, ProxyMode, ProxyParts, TableProxyHost, proxy_measured,
    resize_proxy_slots, sync_cell_proxy,
};
use super::table::TableColumnWidth;
use super::table_decoration::{TableBorder, TableOverlayNode, TableRowDecoration};
use crate::numeric::{non_negative_or, usize_to_f32};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query};
use bevy::ui::{ComputedNode, JustifySelf, Node, PositionType, RepeatedGridTrack, UiRect, Val};
use std::collections::HashMap;

/// Live table state for a [`Table`](super::Table) root: the resolved
/// per-column width policies in physical (post-RTL-reversal) column order.
///
/// Spawned by `Table::spawn_into` (explicit widths filled with the
/// default column width); consumed by [`sync_table_runtime_system`].
/// The field is public so hosts can retune an existing table's columns
/// at runtime — the next post-layout pass re-prices from it (a native
/// column retuned to another native kind also rewrites its track from
/// the new spec). Adding fields here is a breaking change for external
/// struct literals.
#[derive(Debug, Clone, PartialEq, Component)]
pub struct TableNode {
    /// Width policy per column, in the order the grid lays cells out.
    pub columns: Vec<TableColumnWidth>,
    /// Unbounded max-content proxy host entity per flattened cell (same
    /// order the grid lays the table's direct children out), `None`
    /// until the runtime pass spawns the cell's unwrapped measurement
    /// proxy. Crate-owned bookkeeping: hosts must not edit it.
    pub(crate) proxies: Vec<Option<Entity>>,
    /// Wrapped min-content proxy host entity per flattened cell, paired
    /// with [`Self::proxies`] (`None` until spawned). Crate-owned
    /// bookkeeping: hosts must not edit it.
    pub(crate) min_proxies: Vec<Option<Entity>>,
    /// Border painted on this table's overlay children, mirroring
    /// Flutter's `Table.border`. Spawned from
    /// [`Table::border`](super::Table::border); the decoration sync
    /// re-derives overlay colours/thicknesses from this stored value
    /// every pass, so mutating a side takes effect next frame (the
    /// overlay *set* itself is fixed at spawn — see the
    /// `table_decoration` module docs).
    pub border: Option<TableBorder>,
    /// Per-row decorations in logical row order (`None` per row =
    /// undecorated), mirroring `TableRow.decoration`. Same stored-
    /// config contract as [`Self::border`].
    pub row_decorations: Vec<Option<TableRowDecoration>>,
    /// Text baseline for baseline-aligned cells, mirroring
    /// `Table.textBaseline`. The runtime pass debug-asserts the
    /// Flutter pairing rules against it (baseline alignment +
    /// missing/ideographic baseline).
    pub text_baseline: Option<TextBaseline>,
}

/// Marks a direct table child as a [`TableCell`](super::TableCell) cell
/// and records the bound stamps the runtime pass wrote on it.
///
/// [`sync_table_runtime_system`] stamps marked cells with their priced
/// column width as `min_width`/`max_width` bounds (never their
/// `width`; see the module docs), and only while a bound still holds
/// `auto` or the exact pixel value recorded here — any other bound is
/// a host choice that always wins and drops the record. Stamped by
/// `TableCell::spawn_into` on the transparent wrapper's child root;
/// inert outside a [`TableNode`] parent. Hosts should not insert or
/// edit the record by hand. Adding fields here is a breaking change
/// for external struct literals that name them.
#[derive(Debug, Clone, Copy, PartialEq, Component, Default)]
pub struct TableCellNode {
    /// Runtime-stamped minimum width in logical pixels, if written.
    pub applied_min_width: Option<f32>,
    /// Runtime-stamped maximum width in logical pixels, if written.
    pub applied_max_width: Option<f32>,
    /// Whether the cell explicitly requested baseline vertical
    /// alignment ([`TableCell::vertical_alignment`](super::TableCell::vertical_alignment)
    /// stamped `Baseline`). Recorded at spawn because the transparent
    /// wrapper is type-erased by the time the table spawns; the table
    /// pass asserts the table's `text_baseline` pairing against it.
    /// Crate-owned bookkeeping: hosts must not edit it.
    pub(crate) explicit_baseline: bool,
}

/// Deficit-loop tolerance: Flutter's `precisionErrorTolerance` is
/// `1e-10` in `double`s (`foundation/constants.dart:71`); at `f32`
/// scales an epsilon at `f32::EPSILON` is the reachable equivalent, and
/// the iteration caps in the port bound any rounding stall.
const COLUMN_WIDTH_TOLERANCE: f32 = f32::EPSILON;

/// One column's priced inputs on the way into the width algorithm:
/// minimum and ideal (maximum-intrinsic) widths plus the optional flex
/// factor, mirroring one `_computeColumnWidths` column collection.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ColumnPricing {
    min_width: f32,
    max_width: f32,
    flex: Option<f32>,
}

/// Sanitizes a flex factor the way the spawn-time track mapping does
/// (finite and positive, else `1.0`).
fn flex_factor(factor: f32) -> f32 {
    if factor.is_finite() && factor > 0.0 {
        factor
    } else {
        1.0
    }
}

/// Combines two flex factors the way `MinColumnWidth`/`MaxColumnWidth`
/// do (`table.dart:262-271`, `:314-323`): a missing factor yields the
/// other side, two present factors combine with `min` resp. `max`.
const fn combine_flex(first: Option<f32>, second: Option<f32>, take_max: bool) -> Option<f32> {
    match (first, second) {
        (None, other) => other,
        (Some(only), None) => Some(only),
        (Some(a), Some(b)) => Some(if take_max { a.max(b) } else { a.min(b) }),
    }
}

/// Prices one column policy into its Flutter inputs (`minIntrinsicWidth`,
/// `maxIntrinsicWidth`, `flex`) against the measured cell extents of the
/// column and the incoming `maxWidth` (`target_width`, the value Flutter
/// passes as `containerWidth` to every intrinsic query).
fn price_column(
    spec: &TableColumnWidth,
    measured_min: f32,
    measured_max: f32,
    target_width: f32,
) -> ColumnPricing {
    let measured_min = non_negative_or(measured_min, 0.0);
    let measured_max = non_negative_or(measured_max, 0.0);
    let pricing = match spec {
        TableColumnWidth::Flex(factor) => ColumnPricing {
            min_width: 0.0,
            max_width: 0.0,
            flex: Some(flex_factor(*factor)),
        },
        TableColumnWidth::Fixed(px) => {
            let width = non_negative_or(*px, 0.0);
            ColumnPricing {
                min_width: width,
                max_width: width,
                flex: None,
            }
        }
        TableColumnWidth::Fraction(fraction) => {
            // `FractionColumnWidth`: the fraction of the container's
            // maxWidth, 0 when that width is unbounded (`table.dart:171-184`).
            let width = if fraction.is_finite() && target_width.is_finite() {
                (*fraction * target_width).max(0.0)
            } else {
                0.0
            };
            ColumnPricing {
                min_width: width,
                max_width: width,
                flex: None,
            }
        }
        TableColumnWidth::Percent(percent) => {
            let width = if percent.is_finite() && target_width.is_finite() {
                (percent.max(0.0) / 100.0 * target_width).max(0.0)
            } else {
                0.0
            };
            ColumnPricing {
                min_width: width,
                max_width: width,
                flex: None,
            }
        }
        TableColumnWidth::Intrinsic { flex } => ColumnPricing {
            min_width: measured_min,
            max_width: measured_max,
            flex: (*flex).filter(|factor| factor.is_finite() && *factor > 0.0),
        },
        TableColumnWidth::MinContent => ColumnPricing {
            min_width: measured_min,
            max_width: measured_min,
            flex: None,
        },
        TableColumnWidth::MaxContent => ColumnPricing {
            min_width: measured_max,
            max_width: measured_max,
            flex: None,
        },
        TableColumnWidth::Auto => ColumnPricing {
            min_width: measured_min,
            max_width: measured_max,
            flex: None,
        },
        TableColumnWidth::Min(first, second) => {
            let first = price_column(first, measured_min, measured_max, target_width);
            let second = price_column(second, measured_min, measured_max, target_width);
            ColumnPricing {
                min_width: first.min_width.min(second.min_width),
                max_width: first.max_width.min(second.max_width),
                flex: combine_flex(first.flex, second.flex, false),
            }
        }
        TableColumnWidth::Max(first, second) => {
            let first = price_column(first, measured_min, measured_max, target_width);
            let second = price_column(second, measured_min, measured_max, target_width);
            ColumnPricing {
                min_width: first.min_width.max(second.min_width),
                max_width: first.max_width.max(second.max_width),
                flex: combine_flex(first.flex, second.flex, true),
            }
        }
    };
    // Defensive normalization (Flutter asserts `maxIntrinsic >=
    // minIntrinsic`): a degenerate measured pair never poisons the
    // shrink loops.
    let max_width = pricing.max_width.max(pricing.min_width);
    ColumnPricing {
        min_width: pricing.min_width,
        max_width,
        flex: pricing.flex,
    }
}

/// Step 4 of `_computeColumnWidths`: shed `deficit` of width — flex
/// columns first, proportionally and repeatedly (columns reaching
/// their minimum drop out of the flex set), then every remaining
/// column equally, clamped to its minimum. Iteration is capped at
/// `columns + 1` rounds per phase (each round either finishes the
/// deficit or drops at least one column to its minimum in exact
/// arithmetic; the cap only bounds `f32` rounding stalls).
fn shed_deficit(
    widths: &mut [f32],
    min_widths: &[f32],
    flexes: &mut [Option<f32>],
    mut total_flex: f32,
    mut deficit: f32,
) {
    let column_count = widths.len();
    let mut available_columns = column_count;
    let mut iterations = 0_usize;
    while deficit > COLUMN_WIDTH_TOLERANCE && total_flex > COLUMN_WIDTH_TOLERANCE {
        iterations += 1;
        if iterations > column_count + 1 {
            break;
        }
        let mut new_total_flex = 0.0_f32;
        for index in 0..column_count {
            if let Some(flex) = flexes[index] {
                let new_width = widths[index] - deficit * flex / total_flex;
                if new_width <= min_widths[index] {
                    deficit -= widths[index] - min_widths[index];
                    widths[index] = min_widths[index];
                    flexes[index] = None;
                    available_columns = available_columns.saturating_sub(1);
                } else {
                    deficit -= widths[index] - new_width;
                    widths[index] = new_width;
                    new_total_flex += flex;
                }
            }
        }
        total_flex = new_total_flex;
    }
    iterations = 0;
    while deficit > COLUMN_WIDTH_TOLERANCE && available_columns > 0 {
        iterations += 1;
        if iterations > column_count + 1 {
            break;
        }
        let delta = deficit / usize_to_f32(available_columns);
        let mut new_available_columns = 0_usize;
        for index in 0..column_count {
            let available_delta = widths[index] - min_widths[index];
            if available_delta > 0.0 {
                if available_delta <= delta {
                    deficit -= widths[index] - min_widths[index];
                    widths[index] = min_widths[index];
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

/// Prices table column widths with Flutter's `_computeColumnWidths`
/// algorithm (`rendering/table.dart:1064-1229`; see the module docs for
/// the three steps).
///
/// `columns` holds one policy per column; `measured_min`/`measured_max`
/// hold the separate per-column intrinsic proxies (wrapped min-content
/// / single-line max-content; shorter slices read as `0.0`);
/// `min_width`/`max_width` are the incoming constraint interval
/// (`f32::INFINITY` max for unbounded). The result always has one
/// finite, non-negative width per column.
#[must_use]
pub fn compute_table_column_widths(
    columns: &[TableColumnWidth],
    measured_min: &[f32],
    measured_max: &[f32],
    min_width: f32,
    max_width: f32,
) -> Vec<f32> {
    let column_count = columns.len();
    if column_count == 0 {
        return Vec::new();
    }
    let min_width = non_negative_or(min_width, 0.0);
    let max_width = if max_width.is_finite() {
        max_width.max(0.0)
    } else {
        f32::INFINITY
    };
    let mut widths: Vec<f32> = Vec::with_capacity(column_count);
    let mut min_widths: Vec<f32> = Vec::with_capacity(column_count);
    let mut flexes: Vec<Option<f32>> = Vec::with_capacity(column_count);
    let mut table_width = 0.0_f32;
    let mut unflexed_table_width = 0.0_f32;
    let mut total_flex = 0.0_f32;
    for (index, spec) in columns.iter().enumerate() {
        let pricing = price_column(
            spec,
            measured_min.get(index).copied().unwrap_or(0.0),
            measured_max.get(index).copied().unwrap_or(0.0),
            max_width,
        );
        widths.push(pricing.max_width);
        min_widths.push(pricing.min_width);
        table_width += pricing.max_width;
        if let Some(flex) = pricing.flex {
            flexes.push(Some(flex));
            total_flex += flex;
        } else {
            flexes.push(None);
            unflexed_table_width += pricing.max_width;
        }
    }

    // Step 2: grow flex columns to the target width (maxWidth when
    // finite, else minWidth); step 3 (Flutter's `else`): with no flex
    // columns, grow every column equally toward minWidth.
    if total_flex > 0.0 {
        let target_width = if max_width.is_finite() {
            max_width
        } else {
            min_width
        };
        if table_width < target_width {
            let remaining_width = (target_width - unflexed_table_width).max(0.0);
            for (index, flex) in flexes.iter().enumerate() {
                if let Some(flex) = flex {
                    let flexed_width = remaining_width * flex / total_flex;
                    if widths[index] < flexed_width {
                        table_width += flexed_width - widths[index];
                        widths[index] = flexed_width;
                    }
                }
            }
        }
    } else if table_width < min_width {
        let delta = (min_width - table_width) / usize_to_f32(column_count);
        for width in &mut widths {
            *width += delta;
        }
        table_width = min_width;
    }

    // Step 4 (Flutter's second half): shed the deficit over maxWidth.
    if table_width > max_width {
        shed_deficit(
            &mut widths,
            &min_widths,
            &mut flexes,
            total_flex,
            table_width - max_width,
        );
    }

    widths
        .into_iter()
        .map(|width| non_negative_or(width, 0.0))
        .collect()
}

/// Whether the runtime pass must *price* this column (write its track
/// from `_computeColumnWidths`) instead of retaining its native spawn
/// track (WP-22-6/F-06; see the module docs): the intrinsic policies
/// (`Intrinsic` with or without flex, `MinContent`, `MaxContent`,
/// `Auto`) have no exact native width, and the `Min`/`Max`
/// combinators have no single native track at all (their spawn track
/// is only one side of the combination), so both priced categories
/// are rewritten as pixel tracks while a plain `Flex`, `Fixed`,
/// `Fraction` or `Percent` column keeps the flex/pixel/percentage
/// track Taffy already redistributes natively.
const fn column_needs_pricing(spec: &TableColumnWidth) -> bool {
    match spec {
        // `Min`/`Max` combinators are priced too: they have no single
        // native track (spawn keeps one side only), so they stay
        // priced exactly as WP-21-3 left them, whatever they wrap.
        TableColumnWidth::Intrinsic { .. }
        | TableColumnWidth::MinContent
        | TableColumnWidth::MaxContent
        | TableColumnWidth::Auto
        | TableColumnWidth::Min(..)
        | TableColumnWidth::Max(..) => true,
        TableColumnWidth::Flex(_)
        | TableColumnWidth::Fixed(_)
        | TableColumnWidth::Fraction(_)
        | TableColumnWidth::Percent(_) => false,
    }
}

/// Whether `current` is the pixel value `recorded` (within the exact
/// comparison epsilon every runtime pass shares).
fn px_matches(current: Val, recorded: Option<f32>) -> bool {
    matches!(
        (current, recorded),
        (Val::Px(px), Some(fill)) if (fill - px).abs() <= EXACT_F32_EPSILON
    )
}

/// Re-derives one cell bound stamp: returns the bound value to write
/// and the record to keep for it. `desired` is the priced width
/// (`None` clears a recorded stamp back to `auto`). Only a bound this
/// pass still owns is rewritten — `auto`, or the exact pixel value in
/// `recorded` — mirroring the wrap pass; any other value is a host
/// bound, left untouched with its record dropped. A settled owned
/// pixel bound is returned unchanged so steady-state frames stay
/// write-free.
fn stamp_bound(current: Val, recorded: Option<f32>, desired: Option<f32>) -> (Val, Option<f32>) {
    let Some(desired_px) = desired else {
        return if px_matches(current, recorded) {
            (Val::Auto, None)
        } else {
            (current, None)
        };
    };
    match current {
        Val::Auto => (Val::Px(desired_px), Some(desired_px)),
        Val::Px(current_px) if px_matches(current, recorded) => {
            if (current_px - desired_px).abs() <= EXACT_F32_EPSILON {
                (current, recorded)
            } else {
                (Val::Px(desired_px), Some(desired_px))
            }
        }
        _ => (current, None),
    }
}

/// One pending bound-stamp application for a [`TableCellNode`] cell:
/// the priced column width plus the stamp record snapshot taken
/// during the table pass (the grid runtime's collect-then-apply
/// pattern, so the table/node/record queries never borrow together).
struct StampJob {
    /// The marked cell to stamp.
    cell: Entity,
    /// The column's priced width for this frame.
    width: f32,
    /// Whether the cell stretches across its track (tight min stamp)
    /// or only caps at the column width (explicit alignment).
    stretch: bool,
    /// Recorded minimum stamp before this pass, if any.
    recorded_min: Option<f32>,
    /// Recorded maximum stamp before this pass, if any.
    recorded_max: Option<f32>,
}

/// Re-prices every [`TableNode`] owner's columns (module docs).
///
/// Registered by `UiFoundationPlugin` in `UiSystems::PostLayout` after
/// the grid pass. Tables whose width has not been measured yet (and no
/// definite interval exists) wait for a later frame instead of
/// collapsing to zero-width tracks; priced columns whose proxies have
/// not been laid out yet keep their native track until the first
/// untightened fallback measurement prices them.
#[allow(
    clippy::too_many_arguments,
    reason = "the table pass threads its query set explicitly, like the other runtime passes"
)]
#[allow(
    clippy::too_many_lines,
    reason = "the table pass is one query-driven sweep (proxy sync, measurement, pricing, stamps); splitting it would thread the whole query set through a throwaway context struct"
)]
pub fn sync_table_runtime_system(
    mut commands: Commands,
    mut tables: Query<(Entity, &mut TableNode)>,
    children: Query<&Children>,
    overlays: Query<(), With<TableOverlayNode>>,
    flex_children: Query<&FlexChildKind>,
    pass_throughs: Query<&PassThroughNode>,
    parents: Query<&ChildOf>,
    flex_containers: Query<&FlexContainerNode>,
    computed: Query<&ComputedNode>,
    mut nodes: Query<&mut Node>,
    mut cell_records: Query<&mut TableCellNode>,
    proxy_parts: Query<ProxyParts<'_>>,
    proxy_hosts: Query<(Entity, &TableProxyHost)>,
    context: ProbeContext,
    proxy_markers_a: Query<ProxyMarkersA<'_>>,
    proxy_markers_b: Query<ProxyMarkersB<'_>>,
) {
    // Sweep proxy hosts whose source cell no longer exists (table or
    // cell despawned): their clones would otherwise keep laying out
    // forever. Live hosts are indexed by entity for the per-cell
    // source check below.
    let mut host_source: HashMap<Entity, Entity> = HashMap::new();
    let mut orphan_hosts: Vec<Entity> = Vec::new();
    for (host, marker) in &proxy_hosts {
        if nodes.get(marker.source).is_ok() {
            host_source.insert(host, marker.source);
        } else {
            orphan_hosts.push(host);
        }
    }
    for host in orphan_hosts {
        commands.entity(host).despawn();
    }

    // Stamp jobs are collected during the table pass and applied
    // afterwards through the node/record queries (the grid runtime's
    // pattern, so the queries never borrow together).
    let mut stamp_jobs: Vec<StampJob> = Vec::new();
    for (entity, mut marker) in &mut tables {
        let column_count = marker.columns.len();
        if column_count == 0 {
            continue;
        }
        let Ok(own_computed) = computed.get(entity) else {
            continue;
        };
        let own_width = content_extent(own_computed, RuntimeAxis::Width);
        let probe = parent_probe(
            entity,
            &parents,
            &children,
            &computed,
            &nodes,
            &flex_containers,
            &flex_children,
            &pass_throughs,
            context.viewport_for(entity),
        );
        let interval_max = probe.and_then(|probe| probe.effective_max(RuntimeAxis::Width));
        // Direct children minus decoration overlays: border/row
        // decoration nodes are absolutely positioned paint, never
        // cells — proxy alignment, stamps and pricing below see only
        // the flattened cells (the `table_decoration` module docs).
        let cell_entities: Vec<Entity> = match children.get(entity) {
            Ok(kids) => kids
                .iter()
                .copied()
                .filter(|child| overlays.get(*child).is_err())
                .collect(),
            Err(_) => continue,
        };
        // Per-cell half of Flutter's baseline discipline
        // (`widgets/table.dart:129-132`): a cell that explicitly
        // stamped baseline alignment needs the table's
        // `text_baseline`, and Bevy's alphabetic-only alignment
        // rejects the ideographic baseline in debug (the flex
        // resolver's convention). The table-level half is asserted at
        // spawn (`Table::spawn_into`); this runs before the
        // unmeasured-table early-out below so it fires on the first
        // pass even before layout exists.
        #[cfg(debug_assertions)]
        for cell in &cell_entities {
            if cell_records
                .get(*cell)
                .is_ok_and(|record| record.explicit_baseline)
            {
                debug_assert!(
                    marker.text_baseline.is_some(),
                    "textBaseline is required when a TableCell specifies \
                     TableCellVerticalAlignment.baseline (Flutter Table)"
                );
                debug_assert!(
                    marker.text_baseline != Some(TextBaseline::Ideographic),
                    "TextBaseline::Ideographic is unsupported: Bevy aligns on the \
                     alphabetic baseline only; use TextBaseline::Alphabetic"
                );
            }
        }
        if own_width <= 0.0 && interval_max.is_none() {
            continue;
        }
        let max_width = interval_max.unwrap_or(own_width);
        let min_width = probe
            .and_then(|probe| probe.interval(RuntimeAxis::Width).min)
            .unwrap_or(0.0);
        // Keep the per-cell proxy slots aligned with the flattened
        // direct children; cells that vanished lose their hosts.
        // Taking `&mut` on the table record ticks it changed even for a
        // same-length (idle) pass, so resize only on a real length
        // difference (issue #57).
        if marker.proxies.len() != cell_entities.len() {
            resize_proxy_slots(
                &mut commands,
                &mut marker.proxies,
                cell_entities.len(),
                &host_source,
            );
        }
        if marker.min_proxies.len() != cell_entities.len() {
            resize_proxy_slots(
                &mut commands,
                &mut marker.min_proxies,
                cell_entities.len(),
                &host_source,
            );
        }
        let needs_pricing: Vec<bool> = marker.columns.iter().map(column_needs_pricing).collect();
        // Maintain the untightened max-content and min-content proxy
        // clones for cells in priced columns (module docs). Mirroring
        // happens every pass so a content edit reaches the clones on the
        // next layout; the measurement below reads this frame's layout
        // of the clones as synced last pass.
        if needs_pricing.iter().any(|needs| *needs) {
            for (index, cell) in cell_entities.iter().enumerate() {
                if !needs_pricing[index % column_count] {
                    continue;
                }
                let recorded = cell_records.get(*cell).map_or((None, None), |record| {
                    (record.applied_min_width, record.applied_max_width)
                });
                let host = sync_cell_proxy(
                    &mut commands,
                    *cell,
                    recorded.0,
                    recorded.1,
                    marker.proxies[index],
                    ProxyMode::MaxContent,
                    &host_source,
                    &children,
                    &nodes,
                    &proxy_parts,
                    &proxy_markers_a,
                    &proxy_markers_b,
                );
                if marker.proxies[index] != Some(host) {
                    marker.proxies[index] = Some(host);
                }
                let host = sync_cell_proxy(
                    &mut commands,
                    *cell,
                    recorded.0,
                    recorded.1,
                    marker.min_proxies[index],
                    ProxyMode::MinContent,
                    &host_source,
                    &children,
                    &nodes,
                    &proxy_parts,
                    &proxy_markers_a,
                    &proxy_markers_b,
                );
                if marker.min_proxies[index] != Some(host) {
                    marker.min_proxies[index] = Some(host);
                }
            }
        }
        // Intrinsic measurement (module docs): the widest untightened
        // cell per column feeds the max-content bound (`NoWrap` probe)
        // and the wrapped min-content bound (`WordBoundary` probe), kept
        // separate for Flutter's `_computeColumnWidths`: the ideal width
        // is the max probe, the shrink floor is the min probe. A priced
        // cell whose proxy has not been laid out yet falls back to its
        // real measured extent — untightened on the first pass, when no
        // stamp has landed — and a table with stamps already applied
        // waits for the proxies instead of pricing from the tightened
        // cell. Margins count into the extent, like the stack runtime
        // measures its children.
        let percent_base = if max_width.is_finite() && max_width > 0.0 {
            max_width
        } else {
            own_width
        };
        let mut measured_min = vec![0.0_f32; column_count];
        let mut measured_max = vec![0.0_f32; column_count];
        let mut priced_unready = false;
        let mut fallback_stamped = false;
        for (index, child) in cell_entities.iter().enumerate() {
            let column = index % column_count;
            let margin = nodes
                .get(*child)
                .map_or_else(|_| UiRect::default(), |node| node.margin);
            let margin_px = margin_axis_px(&margin, RuntimeAxis::Width, percent_base);
            let real_extent = || {
                let real = computed.get(*child).map_or(0.0, |cell_computed| {
                    logical_size(cell_computed, RuntimeAxis::Width)
                });
                (real + margin_px).max(0.0)
            };
            let max_proxy = if needs_pricing[column] {
                marker.proxies[index]
                    .and_then(|host| proxy_measured(host, &children, &computed))
                    .map(|width| (width + margin_px).max(0.0))
            } else {
                None
            };
            let min_proxy = if needs_pricing[column] {
                marker.min_proxies[index]
                    .and_then(|host| proxy_measured(host, &children, &computed))
                    .map(|width| (width + margin_px).max(0.0))
            } else {
                None
            };
            if needs_pricing[column] && (max_proxy.is_none() || min_proxy.is_none()) {
                priced_unready = true;
                if cell_records.get(*child).is_ok_and(|record| {
                    record.applied_min_width.is_some() || record.applied_max_width.is_some()
                }) {
                    fallback_stamped = true;
                }
            }
            let fallback = real_extent();
            let max_extent = max_proxy.unwrap_or(fallback);
            let min_extent = min_proxy.unwrap_or(fallback).min(max_extent);
            if min_extent > measured_min[column] {
                measured_min[column] = min_extent;
            }
            if max_extent > measured_max[column] {
                measured_max[column] = max_extent;
            }
        }
        if priced_unready && fallback_stamped {
            continue;
        }
        for column in 0..column_count {
            measured_max[column] = measured_max[column].max(measured_min[column]);
        }
        let widths = compute_table_column_widths(
            &marker.columns,
            &measured_min,
            &measured_max,
            min_width,
            max_width,
        );
        // Priced columns land as pixel tracks; native columns keep
        // (or, after a spec retune, regain) their native track.
        let desired_tracks: Vec<RepeatedGridTrack> = marker
            .columns
            .iter()
            .enumerate()
            .map(|(index, spec)| {
                if needs_pricing[index] {
                    RepeatedGridTrack::px(1_u16, widths[index])
                } else {
                    spec.clone().track()
                }
            })
            .collect();
        if let Ok(mut node) = nodes.get_mut(entity)
            && node.grid_template_columns != desired_tracks
        {
            node.grid_template_columns = desired_tracks;
        }
        for (index, child) in cell_entities.iter().enumerate() {
            let Some((recorded_min, recorded_max)) = cell_records
                .get(*child)
                .ok()
                .map(|record| (record.applied_min_width, record.applied_max_width))
            else {
                continue;
            };
            let stretch = nodes
                .get(*child)
                .is_ok_and(|node| node.justify_self == JustifySelf::Stretch);
            stamp_jobs.push(StampJob {
                cell: *child,
                width: widths[index % column_count],
                stretch,
                recorded_min,
                recorded_max,
            });
        }
    }
    // Apply the bound stamps (module docs): the authored `width` and
    // the alignments are never written. Stretch cells get the tight
    // pair; explicitly aligned cells only the `max_width` cap, so
    // their justification inside the track keeps its effect.
    for job in &stamp_jobs {
        let new_records = {
            let Ok(mut node) = nodes.get_mut(job.cell) else {
                continue;
            };
            if node.position_type != PositionType::Relative {
                continue;
            }
            let desired_min = job.stretch.then_some(job.width);
            let (min_val, min_rec) = stamp_bound(node.min_width, job.recorded_min, desired_min);
            let (max_val, max_rec) = stamp_bound(node.max_width, job.recorded_max, Some(job.width));
            if node.min_width != min_val {
                node.min_width = min_val;
            }
            if node.max_width != max_val {
                node.max_width = max_val;
            }
            (min_rec, max_rec)
        };
        if let Ok(mut record) = cell_records.get_mut(job.cell) {
            // Assign only on difference: a mutable field write ticks
            // the record changed even when the stamp already settled
            // (issue #57).
            if record.applied_min_width != new_records.0 {
                record.applied_min_width = new_records.0;
            }
            if record.applied_max_width != new_records.1 {
                record.applied_max_width = new_records.1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{TableColumnWidth, column_needs_pricing, compute_table_column_widths, stamp_bound};
    use bevy::ui::Val;

    fn fixed(px: f32) -> TableColumnWidth {
        TableColumnWidth::Fixed(px)
    }

    #[test]
    fn min_and_max_probes_price_distinct_intrinsic_bounds() {
        // WP-28-2/C-L06/F-42, Flutter `rendering/table.dart:1086-1103`:
        // the ideal width comes from `maxIntrinsicWidth` (the single-line
        // probe) and the shrink floor from `minIntrinsicWidth` (the
        // wrapped probe), kept as separate column inputs.
        let widths = compute_table_column_widths(
            &[
                TableColumnWidth::MinContent,
                TableColumnWidth::MaxContent,
                TableColumnWidth::Intrinsic { flex: None },
            ],
            &[40.0, 40.0, 40.0],
            &[120.0, 120.0, 120.0],
            0.0,
            280.0,
        );
        // MinContent fixes both bounds to the wrapped minimum (40);
        // MaxContent fixes both to the single-line ideal (120);
        // Intrinsic keeps the ideal until a deficit shrinks it.
        assert_eq!(widths, vec![40.0, 120.0, 120.0]);

        // Deficit shed (Flutter step 4, `table.dart:1160-1229`): with a
        // 100px fixed column consuming most of a 160px table, the
        // wrappable Intrinsic column sheds 60px of its 120px
        // single-line ideal down to its 60px floor — strictly below the
        // single-line width, clamped to the wrapped min (40).
        let deficit = compute_table_column_widths(
            &[TableColumnWidth::Intrinsic { flex: None }, fixed(100.0)],
            &[40.0, 0.0],
            &[120.0, 0.0],
            0.0,
            160.0,
        );
        assert_eq!(deficit, vec![60.0, 100.0]);
        // More deficit clamps at the wrapped minimum instead of
        // collapsing to zero: 140px - 100px fixed leaves exactly the
        // 40px longest-word floor.
        let floored = compute_table_column_widths(
            &[TableColumnWidth::Intrinsic { flex: None }, fixed(100.0)],
            &[40.0, 0.0],
            &[120.0, 0.0],
            0.0,
            140.0,
        );
        assert_eq!(floored, vec![40.0, 100.0]);
        // MinContent cannot shed below its min==max probe either: the
        // table overflows like Flutter instead of shrinking the word.
        let min_content = compute_table_column_widths(
            &[TableColumnWidth::MinContent, fixed(100.0)],
            &[40.0, 0.0],
            &[120.0, 0.0],
            0.0,
            120.0,
        );
        assert_eq!(min_content, vec![40.0, 100.0]);
    }

    #[test]
    fn flex_columns_grow_to_max_width_proportionally() {
        // Flutter step 2: two flex columns split the definite width.
        let widths = compute_table_column_widths(
            &[TableColumnWidth::Flex(1.0), TableColumnWidth::Flex(1.0)],
            &[],
            &[],
            0.0,
            600.0,
        );
        assert_eq!(widths, vec![300.0, 300.0]);
        // Default table (flex 1.0 everywhere) fills a 600px parent.
        let widths = compute_table_column_widths(
            &[TableColumnWidth::Flex(2.0), TableColumnWidth::Flex(1.0)],
            &[],
            &[],
            0.0,
            600.0,
        );
        assert_eq!(widths, vec![400.0, 200.0]);
        // Step 4: a flex column whose minimum (via `Max` with an
        // intrinsic column) is its 300px ideal cannot absorb the
        // 200px deficit — it drops out of the flex phase at its
        // minimum and the fixed sibling (also at its minimum) cannot
        // move either, so the table overflows exactly like Flutter.
        let widths = compute_table_column_widths(
            &[
                TableColumnWidth::Max(
                    Box::new(TableColumnWidth::Flex(1.0)),
                    Box::new(TableColumnWidth::Intrinsic { flex: None }),
                ),
                fixed(500.0),
            ],
            &[300.0, 0.0],
            &[300.0, 0.0],
            0.0,
            600.0,
        );
        assert_eq!(widths, vec![300.0, 500.0]);
    }

    #[test]
    fn fraction_and_percent_price_against_max_width() {
        // C-07 core: Fraction(0.5) is half the table, not a 0.5% track.
        let widths = compute_table_column_widths(
            &[TableColumnWidth::Fraction(0.5), TableColumnWidth::Flex(1.0)],
            &[],
            &[],
            0.0,
            600.0,
        );
        assert_eq!(widths, vec![300.0, 300.0]);
        // Legacy Percent(50) prices the same column on its 0..100 scale.
        let widths = compute_table_column_widths(
            &[TableColumnWidth::Percent(50.0), TableColumnWidth::Flex(1.0)],
            &[],
            &[],
            0.0,
            600.0,
        );
        assert_eq!(widths, vec![300.0, 300.0]);
        // Unbounded maxWidth prices fractions and percents at 0.
        let widths = compute_table_column_widths(
            &[
                TableColumnWidth::Fraction(0.5),
                TableColumnWidth::Percent(25.0),
            ],
            &[],
            &[],
            0.0,
            f32::INFINITY,
        );
        assert_eq!(widths, vec![0.0, 0.0]);
    }

    #[test]
    fn min_max_combinators_price_both_bounds() {
        // Max(Fixed(100), Fraction(0.25)) in 600: max(100, 150) = 150.
        let widths = compute_table_column_widths(
            &[
                TableColumnWidth::Max(
                    Box::new(fixed(100.0)),
                    Box::new(TableColumnWidth::Fraction(0.25)),
                ),
                TableColumnWidth::Flex(1.0),
            ],
            &[],
            &[],
            0.0,
            600.0,
        );
        assert_eq!(widths, vec![150.0, 450.0]);
        // Min(Flex(1), Fixed(200)) in 600: the combinator's ideal width
        // is min(flex ideal 0, fixed 200) = 0 and its flex is the
        // surviving flex factor, so step 2 grows it to its flexed
        // share of the remaining 400 like a plain `Flex` (Flutter
        // semantics — `MinColumnWidth.flex` keeps the non-null side).
        let widths = compute_table_column_widths(
            &[
                TableColumnWidth::Min(
                    Box::new(TableColumnWidth::Flex(1.0)),
                    Box::new(fixed(200.0)),
                ),
                fixed(200.0),
            ],
            &[],
            &[],
            0.0,
            600.0,
        );
        assert_eq!(widths, vec![400.0, 200.0]);
        // Min(Fixed(100), Fraction(0.1)) in 600: min(100, 60) = 60.
        let widths = compute_table_column_widths(
            &[
                TableColumnWidth::Min(
                    Box::new(fixed(100.0)),
                    Box::new(TableColumnWidth::Fraction(0.1)),
                ),
                TableColumnWidth::Flex(1.0),
            ],
            &[],
            &[],
            0.0,
            600.0,
        );
        assert_eq!(widths, vec![60.0, 540.0]);
    }

    #[test]
    fn deficit_shrinks_flex_first_then_equally_to_minima() {
        // Step 4 flex phase: 1000px of fixed ideals in a 600px table,
        // one flex column (ideal 0) — the flex column absorbs nothing
        // below its 0 minimum, the fixed columns shed equally to their
        // minima (their min == ideal, so they cannot move): widths stay
        // and the table overflows, exactly like Flutter.
        let widths = compute_table_column_widths(
            &[fixed(400.0), fixed(400.0), TableColumnWidth::Flex(1.0)],
            &[],
            &[],
            0.0,
            600.0,
        );
        assert_eq!(widths, vec![400.0, 400.0, 0.0]);
        // Intrinsic columns carry distinct minima: deficit 200 over a
        // 600 max sheds flex-first (the intrinsic+flex column), then
        // equally across the remaining slack.
        let widths = compute_table_column_widths(
            &[
                TableColumnWidth::Intrinsic { flex: Some(1.0) },
                TableColumnWidth::Intrinsic { flex: None },
            ],
            &[100.0, 100.0],
            &[400.0, 400.0],
            0.0,
            600.0,
        );
        assert_eq!(widths, vec![200.0, 400.0]);
        // Equal shed: two intrinsic columns of ideal 400 / min 100 in a
        // 500 table lose 150 each.
        let widths = compute_table_column_widths(
            &[
                TableColumnWidth::Intrinsic { flex: None },
                TableColumnWidth::Intrinsic { flex: None },
            ],
            &[100.0, 100.0],
            &[400.0, 400.0],
            0.0,
            500.0,
        );
        assert_eq!(widths, vec![250.0, 250.0]);
    }

    #[test]
    fn no_flex_grows_equally_toward_min_width() {
        // Step 3: no flex columns, table below minWidth grows equally.
        let widths =
            compute_table_column_widths(&[fixed(100.0), fixed(100.0)], &[], &[], 400.0, 600.0);
        assert_eq!(widths, vec![200.0, 200.0]);
        // Unbounded (scroll) table keeps ideal widths.
        let widths = compute_table_column_widths(
            &[fixed(100.0), TableColumnWidth::Flex(1.0)],
            &[],
            &[],
            0.0,
            f32::INFINITY,
        );
        assert_eq!(widths, vec![100.0, 0.0]);
        // Degenerate inputs price to zero-width columns / empty tables.
        assert_eq!(
            compute_table_column_widths(
                &[fixed(-5.0), TableColumnWidth::Flex(f32::NAN)],
                &[],
                &[],
                -1.0,
                -1.0
            ),
            vec![0.0, 0.0]
        );
        assert_eq!(
            compute_table_column_widths(&[], &[], &[], 0.0, 600.0),
            Vec::<f32>::new()
        );
    }

    #[test]
    fn only_intrinsic_and_combinator_columns_are_priced() {
        // WP-22-6/F-06: plain analytic columns keep their native
        // track; intrinsic policies and combinators are priced.
        assert!(!column_needs_pricing(&TableColumnWidth::Flex(1.0)));
        assert!(!column_needs_pricing(&fixed(100.0)));
        assert!(!column_needs_pricing(&TableColumnWidth::Fraction(0.5)));
        assert!(!column_needs_pricing(&TableColumnWidth::Percent(50.0)));
        assert!(column_needs_pricing(&TableColumnWidth::Intrinsic {
            flex: None
        }));
        assert!(column_needs_pricing(&TableColumnWidth::Intrinsic {
            flex: Some(1.0)
        }));
        assert!(column_needs_pricing(&TableColumnWidth::MinContent));
        assert!(column_needs_pricing(&TableColumnWidth::MaxContent));
        assert!(column_needs_pricing(&TableColumnWidth::Auto));
        // Combinators have no single native track (spawn keeps one
        // side), so they stay priced whatever they wrap.
        assert!(column_needs_pricing(&TableColumnWidth::Max(
            Box::new(TableColumnWidth::Flex(1.0)),
            Box::new(TableColumnWidth::Intrinsic { flex: None }),
        )));
        assert!(column_needs_pricing(&TableColumnWidth::Min(
            Box::new(fixed(100.0)),
            Box::new(TableColumnWidth::Fraction(0.25)),
        )));
    }

    #[test]
    fn bound_stamps_follow_ownership_rules() {
        // WP-22-6/F-06: a stamp writes `auto`/owned bounds only; a
        // host bound always wins and drops the record.
        // Auto bound takes the stamp and records it.
        assert_eq!(
            stamp_bound(Val::Auto, None, Some(300.0)),
            (Val::Px(300.0), Some(300.0))
        );
        // Settled owned bound stays untouched (write-free frames).
        assert_eq!(
            stamp_bound(Val::Px(300.0), Some(300.0), Some(300.0)),
            (Val::Px(300.0), Some(300.0))
        );
        // Owned bound is re-stamped when the priced width moves.
        assert_eq!(
            stamp_bound(Val::Px(300.0), Some(300.0), Some(450.0)),
            (Val::Px(450.0), Some(450.0))
        );
        // A host pixel bound (not the recorded stamp) is left alone.
        assert_eq!(
            stamp_bound(Val::Px(10.0), Some(300.0), Some(450.0)),
            (Val::Px(10.0), None)
        );
        // A percent/viewport bound is host-owned as well.
        assert_eq!(
            stamp_bound(Val::Percent(50.0), Some(300.0), Some(450.0)),
            (Val::Percent(50.0), None)
        );
        // Clearing releases only a still-owned stamp.
        assert_eq!(
            stamp_bound(Val::Px(300.0), Some(300.0), None),
            (Val::Auto, None)
        );
        assert_eq!(
            stamp_bound(Val::Px(10.0), Some(300.0), None),
            (Val::Px(10.0), None)
        );
        assert_eq!(stamp_bound(Val::Auto, None, None), (Val::Auto, None));
    }
}
