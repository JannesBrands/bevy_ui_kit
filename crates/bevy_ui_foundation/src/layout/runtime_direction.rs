//! Runtime text-direction sync (WP-28-1/C-L05).
//!
//! Flutter's `Directionality` is inherited widget data: changing it
//! rebuilds every dependent descendant (`widgets/basic.dart:177-207`).
//! The spawn-time [`super::Directionality`] scope resolves a subtree once
//! while spawning; this module adds the live ECS half.
//!
//! A host inserts, changes, or removes the runtime
//! [`UiDirectionality`](crate::display::UiDirectionality) component on any
//! ancestor, and [`sync_layout_direction_system`] re-resolves every
//! existing direction-sensitive widget root in `UiSystems::PostLayout`:
//!
//! - `Row`/`Column`/`Flex`: `Node::direction` (`InlineDirection::Rtl`
//!   for RTL; otherwise the spawn style's own inline direction, so an
//!   explicit `Styled::direction` still wins);
//! - `Wrap`: re-runs `_areAxesFlipped` (`FlexDirection` + `FlexWrap`);
//! - `Stack`/`IndexedStack`: re-resolves a directional `Alignment` and
//!   rewrites `justify_content`/`align_items` (a physical alignment is
//!   left alone; continuous custom alignment follows the resolved
//!   alignment through [`StackAlignmentNode::resolved`]);
//! - `Table`: reverses the physical column order — grid tracks,
//!   [`TableNode::columns`], per-row cell order, and both per-cell
//!   proxy slots (max-content `proxies` and min-content `min_proxies`) —
//!   so logical column 0 stays at the right edge without proxy churn.
//!   - Decoration overlay children
//!     ([`TableOverlayNode`](super::table_decoration::TableOverlayNode))
//!     are not cells: they keep their child positions while only the
//!     actual cells swap within their rows;
//! - `OverflowBar`: re-resolves `Node::flex_direction`, main-axis
//!   `justify_content` and the overflow column's `align_items` from the
//!   live [`OverflowBarNode::text_direction`] (WP-29-1/C-L23);
//! - `Padding::directional`: swaps the physical left/right insets;
//! - `Positioned::start`/`end`: recomputes the physical left/right
//!   insets from the spawn-time base edges.
//!
//! Precedence per widget is explicit `text_direction(...)` > nearest
//! runtime [`UiDirectionality`] ancestor-or-self > direction captured at
//! spawn (the ambient [`super::Directionality`] scope, or the documented
//! [`TextDirection::Ltr`] fallback).
//!
//! A widget spawned without any direction scope still starts LTR
//! (standalone spawns stay legal) but is no longer frozen there: adding a
//! `UiDirectionality` ancestor later takes effect on the next frame.
//!
//! Writes are change-gated: a widget whose resolved direction matches its
//! applied direction is untouched, so steady-state frames stay write-free.

use super::align::Alignment;
use super::flex::{TextDirection, VerticalDirection};
use super::overflow_bar::OverflowBarNode;
use super::runtime_table::TableNode;
use super::stack::StackAlignment;
use super::table_decoration::TableOverlayNode;
use super::wrap::wrap_flipped_directions;
use crate::display::{UiDirectionality, nearest_ui_directionality};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::With;
use bevy::ecs::system::Query;
use bevy::ui::{FlexDirection, FlexWrap, InlineDirection, Node, Val};

/// Runtime text-direction state for a `Row`/`Column`/`Flex` root.
///
/// Spawned by the flex widgets; consumed by
/// [`sync_layout_direction_system`]. Crate-owned state: hosts drive
/// direction through `text_direction(...)` / [`UiDirectionality`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct FlexDirectionNode {
    explicit: Option<TextDirection>,
    spawn_direction: TextDirection,
    base_inline_direction: InlineDirection,
    applied_direction: TextDirection,
}

impl FlexDirectionNode {
    /// Captures the flex root's logical direction inputs at spawn.
    #[must_use]
    pub(super) const fn new(
        explicit: Option<TextDirection>,
        spawn_direction: TextDirection,
        base_inline_direction: InlineDirection,
    ) -> Self {
        Self {
            explicit,
            spawn_direction,
            base_inline_direction,
            applied_direction: spawn_direction,
        }
    }
}

/// Runtime text-direction state for a `Wrap` root.
///
/// Stores the pre-flip base flex values so a live direction flip re-runs
/// the exact spawn mapping; consumed by [`sync_layout_direction_system`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct WrapDirectionNode {
    explicit: Option<TextDirection>,
    spawn_direction: TextDirection,
    base_flex_direction: FlexDirection,
    base_flex_wrap: FlexWrap,
    vertical_direction: VerticalDirection,
    applied_direction: TextDirection,
}

impl WrapDirectionNode {
    /// Captures the wrap's logical direction inputs at spawn.
    #[must_use]
    pub(super) const fn new(
        explicit: Option<TextDirection>,
        spawn_direction: TextDirection,
        base_flex_direction: FlexDirection,
        base_flex_wrap: FlexWrap,
        vertical_direction: VerticalDirection,
    ) -> Self {
        Self {
            explicit,
            spawn_direction,
            base_flex_direction,
            base_flex_wrap,
            vertical_direction,
            applied_direction: spawn_direction,
        }
    }
}

/// Runtime alignment/direction state for a `Stack`/`IndexedStack` root.
///
/// Always spawned by both stack widgets; consumed by
/// [`sync_layout_direction_system`] (direction resolution) and
/// [`super::sync_custom_alignment_system`] (continuous alignment reads
/// `Self::resolved`).
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct StackAlignmentNode {
    alignment: StackAlignment,
    explicit: Option<TextDirection>,
    spawn_direction: TextDirection,
    applied_direction: TextDirection,
    resolved: Alignment,
}

impl StackAlignmentNode {
    /// Captures the stack's logical alignment and direction at spawn.
    #[must_use]
    pub(super) const fn new(
        alignment: StackAlignment,
        explicit: Option<TextDirection>,
        spawn_direction: TextDirection,
        resolved: Alignment,
    ) -> Self {
        Self {
            alignment,
            explicit,
            spawn_direction,
            applied_direction: spawn_direction,
            resolved,
        }
    }

    /// The stack's currently resolved physical alignment.
    #[must_use]
    pub(super) const fn resolved(&self) -> Alignment {
        self.resolved
    }

    /// Neutralizes a continuous alignment for table proxy measurement:
    /// intrinsics ignore alignment placement, so the clone positions at
    /// top-left while keeping the direction marker contract (WP-29-1).
    #[must_use]
    pub(super) const fn proxied(self) -> Self {
        if matches!(self.resolved, Alignment::Custom { .. }) {
            Self {
                alignment: StackAlignment::Physical(Alignment::TopLeft),
                resolved: Alignment::TopLeft,
                ..self
            }
        } else {
            self
        }
    }
}

/// Runtime text-direction state for a `Table` root.
///
/// Records the row lengths so a live RTL/LTR flip reverses each row's
/// child cells (and their proxy slots) without touching row order;
/// consumed by [`sync_layout_direction_system`].
#[derive(Debug, Clone, PartialEq, Eq, Component)]
pub struct TableDirectionNode {
    explicit: Option<TextDirection>,
    spawn_direction: TextDirection,
    applied_direction: TextDirection,
    row_lengths: Vec<usize>,
}

impl TableDirectionNode {
    /// Captures the table's logical direction and per-row cell counts.
    #[must_use]
    pub(super) const fn new(
        explicit: Option<TextDirection>,
        spawn_direction: TextDirection,
        row_lengths: Vec<usize>,
    ) -> Self {
        Self {
            explicit,
            spawn_direction,
            applied_direction: spawn_direction,
            row_lengths,
        }
    }
}

/// Runtime text-direction state for an `OverflowBar` root
/// (WP-29-1/C-L23).
///
/// Spawned by [`super::OverflowBar`] alongside the live
/// [`OverflowBarNode`]; consumed by [`sync_layout_direction_system`],
/// which re-applies the bar's active horizontal or vertical layout when
/// the resolved direction changes.
///
/// Precedence is the shared contract: explicit `text_direction(...)` >
/// nearest live [`UiDirectionality`](crate::display::UiDirectionality)
/// ancestor > the spawn-time direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct OverflowBarDirectionNode {
    explicit: Option<TextDirection>,
    spawn_direction: TextDirection,
    applied_direction: TextDirection,
}

impl OverflowBarDirectionNode {
    /// Captures the overflow bar's logical direction at spawn.
    #[must_use]
    pub(super) const fn new(
        explicit: Option<TextDirection>,
        spawn_direction: TextDirection,
    ) -> Self {
        Self {
            explicit,
            spawn_direction,
            applied_direction: spawn_direction,
        }
    }
}

/// Runtime text-direction state for directional `Padding` insets.
///
/// Spawned only by [`super::Padding::directional`]; stores the logical
/// start/end insets so a live direction flip swaps the physical
/// left/right padding.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct PaddingDirectionNode {
    explicit: Option<TextDirection>,
    spawn_direction: TextDirection,
    applied_direction: TextDirection,
    start: f32,
    end: f32,
}

impl PaddingDirectionNode {
    /// Captures the padding's logical start/end insets and direction.
    #[must_use]
    pub(super) const fn new(
        explicit: Option<TextDirection>,
        spawn_direction: TextDirection,
        start: f32,
        end: f32,
    ) -> Self {
        Self {
            explicit,
            spawn_direction,
            applied_direction: spawn_direction,
            start,
            end,
        }
    }
}

/// Runtime text-direction state for `Positioned::start`/`end` insets.
///
/// Stores the physical base edges (from `left`/`right`) plus the logical
/// start/end insets so a live direction flip recomputes `Node::left` and
/// `Node::right` without losing the base edges.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct PositionedDirectionNode {
    explicit: Option<TextDirection>,
    spawn_direction: TextDirection,
    applied_direction: TextDirection,
    start: Val,
    end: Val,
    base_left: Val,
    base_right: Val,
}

impl PositionedDirectionNode {
    /// Captures the positioned root's logical and base insets.
    #[must_use]
    pub(super) const fn new(
        explicit: Option<TextDirection>,
        spawn_direction: TextDirection,
        start: Val,
        end: Val,
        base_left: Val,
        base_right: Val,
    ) -> Self {
        Self {
            explicit,
            spawn_direction,
            applied_direction: spawn_direction,
            start,
            end,
            base_left,
            base_right,
        }
    }
}

/// Resolves one widget's live direction: explicit setter, then the
/// nearest [`UiDirectionality`] ancestor-or-self, then the spawn-time
/// direction.
fn effective_direction(
    entity: Entity,
    explicit: Option<TextDirection>,
    spawn_direction: TextDirection,
    directions: &Query<&UiDirectionality>,
    parents: &Query<&ChildOf>,
) -> TextDirection {
    explicit
        .or_else(|| nearest_ui_directionality(entity, directions, parents))
        .unwrap_or(spawn_direction)
}

/// Reverses `values` within each row chunk described by `row_lengths`;
/// ragged trailing rows beyond the slice are left untouched.
fn reverse_row_chunks_vec<T>(values: &mut [T], row_lengths: &[usize]) {
    let mut offset = 0_usize;
    for &length in row_lengths {
        let end = offset.saturating_add(length);
        if end > values.len() {
            break;
        }
        values[offset..end].reverse();
        offset = end;
    }
}

/// Reverses the *cell* entries of a table's [`Children`] within each row
/// chunk, leaving decoration overlays at their child positions.
///
/// Row-decoration overlays sit before the cells and border overlays after
/// them (see the `table_decoration` module), and the reversal must swap
/// only the actual cells within their rows: grouping the non-overlay
/// positions by `row_lengths` does exactly that.
///
/// Ragged trailing rows beyond the cell list are left untouched.
fn reverse_children_row_chunks(
    children: &mut Children,
    row_lengths: &[usize],
    overlays: &Query<(), With<TableOverlayNode>>,
) {
    let cell_positions: Vec<usize> = children
        .iter()
        .enumerate()
        .filter(|(_, entity)| overlays.get(**entity).is_err())
        .map(|(index, _)| index)
        .collect();
    let mut offset = 0_usize;
    for &length in row_lengths {
        let end = offset.saturating_add(length);
        if end > cell_positions.len() {
            break;
        }
        for index in 0..length / 2 {
            children.swap(
                cell_positions[offset + index],
                cell_positions[end - 1 - index],
            );
        }
        offset = end;
    }
}

/// Applies live [`UiDirectionality`] changes to every existing
/// direction-sensitive widget root (WP-28-1/C-L05).
///
/// Registered by [`crate::UiFoundationPlugin`] in
/// `UiSystems::PostLayout` before the runtime sizing chain, so table
/// column reversal is visible to the grid/table pass in the same frame.
///
/// Each widget only writes when its resolved direction differs from the
/// applied one, so steady-state frames are write-free.
#[allow(
    clippy::too_many_arguments,
    reason = "one pass over the per-widget direction markers; splitting would repeat the ancestor query set per widget family"
)]
#[allow(
    clippy::too_many_lines,
    reason = "the six per-widget marker families each have a short, self-contained re-apply branch"
)]
pub fn sync_layout_direction_system(
    directions: Query<&UiDirectionality>,
    parents: Query<&ChildOf>,
    mut nodes: Query<&mut Node>,
    mut all_children: Query<&mut Children>,
    overlays: Query<(), With<TableOverlayNode>>,
    mut tables: Query<&mut TableNode>,
    mut flex_markers: Query<(Entity, &mut FlexDirectionNode)>,
    mut wrap_markers: Query<(Entity, &mut WrapDirectionNode)>,
    mut stack_markers: Query<(Entity, &mut StackAlignmentNode)>,
    mut overflow_markers: Query<(Entity, &mut OverflowBarDirectionNode)>,
    mut overflow_bars: Query<&mut OverflowBarNode>,
    mut table_markers: Query<(Entity, &mut TableDirectionNode)>,
    mut padding_markers: Query<(Entity, &mut PaddingDirectionNode)>,
    mut positioned_markers: Query<(Entity, &mut PositionedDirectionNode)>,
) {
    for (entity, mut marker) in &mut flex_markers {
        let target = effective_direction(
            entity,
            marker.explicit,
            marker.spawn_direction,
            &directions,
            &parents,
        );
        if target == marker.applied_direction {
            continue;
        }
        let inline = if target.is_rtl() {
            InlineDirection::Rtl
        } else {
            marker.base_inline_direction
        };
        if let Ok(mut node) = nodes.get_mut(entity)
            && node.direction != inline
        {
            node.direction = inline;
        }
        marker.applied_direction = target;
    }

    for (entity, mut marker) in &mut wrap_markers {
        let target = effective_direction(
            entity,
            marker.explicit,
            marker.spawn_direction,
            &directions,
            &parents,
        );
        if target == marker.applied_direction {
            continue;
        }
        let (flex_direction, flex_wrap) = wrap_flipped_directions(
            marker.base_flex_direction,
            marker.base_flex_wrap,
            target,
            marker.vertical_direction,
        );
        if let Ok(mut node) = nodes.get_mut(entity) {
            node.flex_direction = flex_direction;
            node.flex_wrap = flex_wrap;
        }
        marker.applied_direction = target;
    }

    for (entity, mut marker) in &mut stack_markers {
        let target = effective_direction(
            entity,
            marker.explicit,
            marker.spawn_direction,
            &directions,
            &parents,
        );
        if target == marker.applied_direction {
            continue;
        }
        let resolved = match marker.alignment {
            StackAlignment::Directional(alignment) => alignment.resolve(target),
            StackAlignment::Physical(alignment) => alignment,
        };
        if let Ok(mut node) = nodes.get_mut(entity) {
            let (justify, align) = super::stack_alignment_styles(resolved);
            node.justify_content = justify;
            node.align_items = align;
        }
        marker.resolved = resolved;
        marker.applied_direction = target;
    }

    for (entity, mut marker) in &mut overflow_markers {
        let target = effective_direction(
            entity,
            marker.explicit,
            marker.spawn_direction,
            &directions,
            &parents,
        );
        if target == marker.applied_direction {
            continue;
        }
        if let Ok(mut bar) = overflow_bars.get_mut(entity) {
            bar.text_direction = target;
            if let Ok(mut node) = nodes.get_mut(entity) {
                if bar.horizontal {
                    bar.apply_horizontal(&mut node);
                } else {
                    bar.apply_overflow(&mut node);
                }
            }
            marker.applied_direction = target;
        }
    }

    for (entity, mut marker) in &mut table_markers {
        let target = effective_direction(
            entity,
            marker.explicit,
            marker.spawn_direction,
            &directions,
            &parents,
        );
        if target == marker.applied_direction {
            continue;
        }
        if let Ok(mut table) = tables.get_mut(entity) {
            table.columns.reverse();
            reverse_row_chunks_vec(&mut table.proxies, &marker.row_lengths);
            reverse_row_chunks_vec(&mut table.min_proxies, &marker.row_lengths);
        }
        if let Ok(mut children) = all_children.get_mut(entity) {
            reverse_children_row_chunks(&mut children, &marker.row_lengths, &overlays);
        }
        if let Ok(mut node) = nodes.get_mut(entity) {
            node.grid_template_columns.reverse();
        }
        marker.applied_direction = target;
    }

    for (entity, mut marker) in &mut padding_markers {
        let target = effective_direction(
            entity,
            marker.explicit,
            marker.spawn_direction,
            &directions,
            &parents,
        );
        if target == marker.applied_direction {
            continue;
        }
        let (left, right) = match target {
            TextDirection::Ltr => (marker.start, marker.end),
            TextDirection::Rtl => (marker.end, marker.start),
        };
        if let Ok(mut node) = nodes.get_mut(entity) {
            node.padding.left = Val::Px(left);
            node.padding.right = Val::Px(right);
        }
        marker.applied_direction = target;
    }

    for (entity, mut marker) in &mut positioned_markers {
        let target = effective_direction(
            entity,
            marker.explicit,
            marker.spawn_direction,
            &directions,
            &parents,
        );
        if target == marker.applied_direction {
            continue;
        }
        let mut left = marker.base_left;
        let mut right = marker.base_right;
        if marker.start != Val::Auto {
            if target.is_rtl() {
                right = marker.start;
            } else {
                left = marker.start;
            }
        }
        if marker.end != Val::Auto {
            if target.is_rtl() {
                left = marker.end;
            } else {
                right = marker.end;
            }
        }
        if let Ok(mut node) = nodes.get_mut(entity) {
            node.left = left;
            node.right = right;
        }
        marker.applied_direction = target;
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "test assertions on the constructed world"
    )]

    use super::{TableDirectionNode, sync_layout_direction_system};
    use crate::display::UiDirectionality;
    use crate::layout::{TableColumnWidth, TableNode, TableOverlayNode, TextDirection};
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::{ChildOf, Children};
    use bevy::ecs::system::RunSystemOnce;
    use bevy::ecs::world::World;
    use bevy::ui::Node;

    #[test]
    fn table_direction_flip_reverses_min_proxies_with_proxies() {
        let mut world = World::new();
        let host = world.spawn(UiDirectionality::ltr()).id();
        let proxies: Vec<Option<Entity>> = (0..4).map(|_| Some(world.spawn_empty().id())).collect();
        let min_proxies: Vec<Option<Entity>> =
            (0..4).map(|_| Some(world.spawn_empty().id())).collect();
        let table = world
            .spawn((
                ChildOf(host),
                Node::default(),
                TableNode {
                    columns: vec![
                        TableColumnWidth::Intrinsic { flex: None },
                        TableColumnWidth::Fixed(40.0),
                    ],
                    proxies: proxies.clone(),
                    min_proxies: min_proxies.clone(),
                    border: None,
                    row_decorations: Vec::new(),
                    text_baseline: None,
                },
                TableDirectionNode::new(None, TextDirection::Ltr, vec![2, 2]),
            ))
            .id();

        world
            .entity_mut(host)
            .get_mut::<UiDirectionality>()
            .expect("host carries UiDirectionality")
            .direction = TextDirection::Rtl;
        world
            .run_system_once(sync_layout_direction_system)
            .expect("direction sync system runs");
        let after = world.get::<TableNode>(table).expect("table exists");
        assert_eq!(
            after.columns,
            vec![
                TableColumnWidth::Fixed(40.0),
                TableColumnWidth::Intrinsic { flex: None },
            ]
        );
        assert_eq!(
            after.proxies,
            vec![proxies[1], proxies[0], proxies[3], proxies[2]],
            "max-content proxy slots reverse per row"
        );
        assert_eq!(
            after.min_proxies,
            vec![
                min_proxies[1],
                min_proxies[0],
                min_proxies[3],
                min_proxies[2]
            ],
            "min-content proxy slots reverse per row (WP-29-1/C-L25)"
        );

        world
            .entity_mut(host)
            .get_mut::<UiDirectionality>()
            .expect("host carries UiDirectionality")
            .direction = TextDirection::Ltr;
        world
            .run_system_once(sync_layout_direction_system)
            .expect("direction sync system runs back");
        let back = world.get::<TableNode>(table).expect("table exists");
        assert_eq!(back.proxies, proxies);
        assert_eq!(back.min_proxies, min_proxies);
    }

    #[test]
    fn table_direction_flip_skips_overlay_children() {
        // LAYOUT-01: decoration overlays (row bands before the cells,
        // border segments after them) are not cells — an RTL flip
        // swaps only the cell entities within their rows and leaves
        // every overlay at its child position.
        let mut world = World::new();
        let host = world.spawn(UiDirectionality::ltr()).id();
        let table = world
            .spawn((
                ChildOf(host),
                Node::default(),
                TableNode {
                    columns: vec![TableColumnWidth::Fixed(40.0), TableColumnWidth::Fixed(40.0)],
                    proxies: Vec::new(),
                    min_proxies: Vec::new(),
                    border: None,
                    row_decorations: Vec::new(),
                    text_baseline: None,
                },
                TableDirectionNode::new(None, TextDirection::Ltr, vec![2, 2]),
            ))
            .id();
        let row_overlay = world
            .spawn((ChildOf(table), TableOverlayNode::RowDecoration { row: 1 }))
            .id();
        let cell0 = world.spawn(ChildOf(table)).id();
        let cell1 = world.spawn(ChildOf(table)).id();
        let cell2 = world.spawn(ChildOf(table)).id();
        let cell3 = world.spawn(ChildOf(table)).id();
        let border_overlay = world
            .spawn((ChildOf(table), TableOverlayNode::BorderTop))
            .id();
        let before: Vec<Entity> = world
            .get::<Children>(table)
            .expect("table has children")
            .iter()
            .copied()
            .collect();
        assert_eq!(
            before,
            vec![row_overlay, cell0, cell1, cell2, cell3, border_overlay]
        );

        world
            .entity_mut(host)
            .get_mut::<UiDirectionality>()
            .expect("host carries UiDirectionality")
            .direction = TextDirection::Rtl;
        world
            .run_system_once(sync_layout_direction_system)
            .expect("direction sync system runs");
        let after: Vec<Entity> = world
            .get::<Children>(table)
            .expect("table has children")
            .iter()
            .copied()
            .collect();
        assert_eq!(
            after,
            vec![row_overlay, cell1, cell0, cell3, cell2, border_overlay],
            "cells reverse per row; overlays stay in place"
        );
    }
}
