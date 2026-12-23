//! Continuous alignment positioning (WP-28-1/C-L04).
//!
//! Flutter positions children with `Alignment.alongOffset(size - childSize)`
//! everywhere (`rendering/shifted_box.dart:364-371`; `rendering/stack.dart`),
//! carrying continuous factors through `Alignment(x, y)`.
//!
//! Taffy alignment keywords only express the nine discrete values, so
//! `Align`/`Center` already position a continuous alignment in pixels while
//! the stack and shifted-box family used to snap it to the nearest keyword.
//! This pass extends the same `along_offset` placement to:
//!
//! - `Stack`/`IndexedStack`: every non-positioned direct child is shifted
//!   to `alongOffset(content - child)` with relative insets, keeping its
//!   position type intact and marking it [`StackOffsetNode`] so it stays a
//!   size-contributing (non-positioned) stack child (WP-29-1/C-L22; the
//!   stack's directional alignment is resolved live in
//!   [`super::runtime_direction`]);
//! - `Container`, `FractionallySizedBox` and the escape boxes
//!   (`OverflowBox`, `UnconstrainedBox`, `SizedOverflowBox`,
//!   `ConstraintsTransformBox`): their direct child(ren) — the synthetic
//!   inner constraint node for the fractional/escape boxes, or the user
//!   child when the fractional box has no factors — get a relative
//!   `left`/`top` offset from the widget's content box, preserving Taffy's
//!   shrink-wrap contribution (the inner node stays a flex item, only
//!   shifted by the relative offset).
//!
//! Discrete alignments keep their Taffy keywords and never carry
//! [`CustomAlignmentNode`]; the pass skips them. Writes are delta-gated on
//! [`RUNTIME_DELTA`], so settled frames stay write-free.

use super::align::Alignment;
use super::runtime_common::{RUNTIME_DELTA, RuntimeAxis, content_extent, logical_size};
use super::runtime_direction::StackAlignmentNode;
use super::runtime_stack::StackChildNode;
use super::stack::PositionedNode;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::{Commands, Query};
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, Node, Val};

/// Marks a shifted-box root whose children are positioned continuously
/// at [`Alignment::along_offset`] (WP-28-1/C-L04).
///
/// Spawned by `Container`, `FractionallySizedBox` and the escape boxes
/// only when the widget's alignment is an [`Alignment::Custom`]; the
/// widget's own alignment keywords are reset to start/start at spawn so
/// the relative `left`/`top` offset is the entire placement.
///
/// Consumed by [`sync_custom_alignment_system`]. Fixed at spawn
/// (retune = respawn).
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct CustomAlignmentNode {
    alignment: Alignment,
}

impl CustomAlignmentNode {
    /// Creates the marker for one continuous alignment.
    #[must_use]
    pub(super) const fn new(alignment: Alignment) -> Self {
        Self { alignment }
    }

    /// The table-proxy form: keep the marker contract but neutralize the
    /// offset, since intrinsics measure the child in unbounded space and
    /// ignore alignment placement (WP-29-1).
    #[must_use]
    pub(super) const fn proxied(self) -> Self {
        Self {
            alignment: match self.alignment {
                Alignment::Custom { .. } => Alignment::TopLeft,
                other => other,
            },
        }
    }
}

/// Marks a stack child shifted by [`sync_custom_alignment_system`] with
/// relative insets while remaining a size-contributing (non-positioned)
/// stack child (WP-29-1/C-L22).
///
/// Stacks lay non-positioned children out absolutely in Taffy and size
/// the stack from their measured extents; the runtime offset must not
/// reclassify such a child as a Flutter `Positioned` child.
///
/// Consumed by `is_positioned` in `runtime_stack`. Crate-owned: hosts
/// should not insert or edit it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct StackOffsetNode;

/// Positions every direct child of `root` by a relative offset at
/// `alignment.along_offset(content_box, child_size)`.
fn position_children_relative(
    root: Entity,
    children: Option<&Children>,
    alignment: Alignment,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
) {
    let Some(children) = children else {
        return;
    };
    let Ok(root_computed) = computed.get(root) else {
        return;
    };
    let container = Vec2::new(
        content_extent(root_computed, RuntimeAxis::Width),
        content_extent(root_computed, RuntimeAxis::Height),
    );
    if !container.x.is_finite() || !container.y.is_finite() {
        return;
    }
    for child in children.iter().copied() {
        let Ok(child_computed) = computed.get(child) else {
            continue;
        };
        let child_size = Vec2::new(
            logical_size(child_computed, RuntimeAxis::Width),
            logical_size(child_computed, RuntimeAxis::Height),
        );
        let offset = alignment.along_offset(container, child_size);
        if !offset.x.is_finite() || !offset.y.is_finite() {
            continue;
        }
        let settled = nodes.get(child).is_ok_and(|node| {
            matches!(node.left, Val::Px(px) if (px - offset.x).abs() <= RUNTIME_DELTA)
                && matches!(node.top, Val::Px(px) if (px - offset.y).abs() <= RUNTIME_DELTA)
                && node.right == Val::Auto
                && node.bottom == Val::Auto
        });
        if !settled && let Ok(mut node) = nodes.get_mut(child) {
            node.left = Val::Px(offset.x);
            node.top = Val::Px(offset.y);
            node.right = Val::Auto;
            node.bottom = Val::Auto;
        }
    }
}

/// Whether an imperative stack child is classified as positioned by
/// `is_positioned`'s authored-node fallback (no `StackChildNode` marker):
/// absolute with any edge inset or explicit size.
fn authored_imperative_positioned(node: &Node) -> bool {
    node.position_type == bevy::ui::PositionType::Absolute
        && (node.top != Val::Auto
            || node.right != Val::Auto
            || node.bottom != Val::Auto
            || node.left != Val::Auto
            || node.width != Val::Auto
            || node.height != Val::Auto)
}

/// Shifts every non-positioned direct child of a stack root to
/// `alignment.along_offset(content_box, child_size)` with relative insets
/// (Flutter `RenderStack.performLayout`, `rendering/stack.dart:680-690`).
///
/// The child keeps its position type (spawned stack children are already
/// absolute, imperative relative children stay in flow) and is marked
/// [`StackOffsetNode`], so `is_positioned` keeps counting it as a
/// size-contributing stack child even though the stamped insets would
/// otherwise resemble an authored `Positioned` child (WP-29-1/C-L22).
fn position_stack_children(
    root: Entity,
    children: Option<&Children>,
    alignment: Alignment,
    child_info: &Query<(
        Option<&StackChildNode>,
        Option<&PositionedNode>,
        Option<&StackOffsetNode>,
    )>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    commands: &mut Commands,
) {
    let Some(children) = children else {
        return;
    };
    let Ok(root_computed) = computed.get(root) else {
        return;
    };
    let container = Vec2::new(
        content_extent(root_computed, RuntimeAxis::Width),
        content_extent(root_computed, RuntimeAxis::Height),
    );
    if !container.x.is_finite() || !container.y.is_finite() {
        return;
    }
    for child in children.iter().copied() {
        let Ok((child_marker, positioned, offset_marker)) = child_info.get(child) else {
            continue;
        };
        if positioned.is_some() || child_marker.is_some_and(|marker| marker.positioned) {
            continue;
        }
        if child_marker.is_none() && nodes.get(child).is_ok_and(authored_imperative_positioned) {
            continue;
        }
        let Ok(child_computed) = computed.get(child) else {
            continue;
        };
        let child_size = Vec2::new(
            logical_size(child_computed, RuntimeAxis::Width),
            logical_size(child_computed, RuntimeAxis::Height),
        );
        let offset = alignment.along_offset(container, child_size);
        if !offset.x.is_finite() || !offset.y.is_finite() {
            continue;
        }
        let settled = nodes.get(child).is_ok_and(|node| {
            matches!(node.left, Val::Px(px) if (px - offset.x).abs() <= RUNTIME_DELTA)
                && matches!(node.top, Val::Px(px) if (px - offset.y).abs() <= RUNTIME_DELTA)
                && node.right == Val::Auto
                && node.bottom == Val::Auto
        });
        if !settled && let Ok(mut node) = nodes.get_mut(child) {
            node.left = Val::Px(offset.x);
            node.top = Val::Px(offset.y);
            node.right = Val::Auto;
            node.bottom = Val::Auto;
        }
        if offset_marker.is_none() {
            commands.entity(child).insert(StackOffsetNode);
        }
    }
}

/// Applies continuous alignment placement to every marked shifted box
/// and every stack with a resolved [`Alignment::Custom`].
///
/// Registered by [`crate::UiFoundationPlugin`] in
/// `UiSystems::PostLayout` after the runtime sizing chain (the writes
/// land in the next layout pass, the accepted one-pass lag of the other
/// runtime systems). Reads this frame's fresh `ComputedNode` sizes so
/// child and container resizes re-derive the exact fractional offset.
pub fn sync_custom_alignment_system(
    mut commands: Commands,
    custom: Query<(Entity, &CustomAlignmentNode, Option<&Children>)>,
    stacks: Query<(Entity, &StackAlignmentNode, Option<&Children>)>,
    child_info: Query<(
        Option<&StackChildNode>,
        Option<&PositionedNode>,
        Option<&StackOffsetNode>,
    )>,
    computed: Query<&ComputedNode>,
    mut nodes: Query<&mut Node>,
) {
    for (root, marker, children) in &custom {
        position_children_relative(root, children, marker.alignment, &computed, &mut nodes);
    }
    for (root, marker, children) in &stacks {
        let alignment = marker.resolved();
        if matches!(alignment, Alignment::Custom { .. }) {
            position_stack_children(
                root,
                children,
                alignment,
                &child_info,
                &computed,
                &mut nodes,
                &mut commands,
            );
        }
    }
}
