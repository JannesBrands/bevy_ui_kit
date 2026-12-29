//! Alert-dialog pure metrics, split from [`super::dialog`] for
//! the file-size limit: the clamped dialog theme and the actions
//! section's constraint-dependent minimum height.

use super::dialog::{
    CupertinoDialogActionLabel, CupertinoDialogActions, CupertinoDialogActionsScrollView,
    DIALOG_ACTIONS_SECTION_MIN_HEIGHT_DP, DIALOG_DIVIDER_THICKNESS_DP,
};
use super::shared::logical_node_size;
use crate::foundations::theme::CupertinoThemeData;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::Query;
use bevy::text::TextLayoutInfo;
use bevy::ui::{ComputedNode, Node, Val};

/// Mirrors Flutter's `MediaQuery.withClampedTextScaling(minScaleFactor: 1.0)`
/// around the alert dialog (`cupertino/dialog.dart:438-441`): dialog
/// text never shrinks below its authored size.
#[must_use]
pub(super) fn dialog_clamped_theme(theme: &CupertinoThemeData) -> CupertinoThemeData {
    theme
        .clone()
        .with_text_scale(theme.effective_text_scale().max(1.0))
}

/// Constraint-dependent floor for the dialog actions section, in dp.
///
/// This mirrors Flutter's `_PriorityColumn` bottom minimum
/// (`cupertino/dialog.dart:405-423,2702-2710`).
///
/// The effective floor is `min(bottomMinHeight, bottomIntrinsic)`.
///
/// The bottom minimum is
/// [`DIALOG_ACTIONS_SECTION_MIN_HEIGHT_DP`] plus the divider. In
/// accessibility mode it is `maxHeight / 2` plus the divider
/// (`cupertino/dialog.dart:403-407`).
///
/// Here `available_height_dp` is the laid-out dialog surface
/// height, standing in for the constraint maximum. Without an
/// available height, the plain intrinsic height wins (the
/// unconstrained case).
#[must_use]
pub fn dialog_actions_min_height_dp(
    accessibility_mode: bool,
    available_height_dp: Option<f32>,
    intrinsic_height_dp: f32,
) -> f32 {
    if !intrinsic_height_dp.is_finite() || intrinsic_height_dp <= 0.0 {
        return 0.0;
    }
    let bottom_min = if accessibility_mode {
        available_height_dp
            .filter(|height| height.is_finite() && *height > 0.0)
            .map(|height| f32::mul_add(height, 0.5, DIALOG_DIVIDER_THICKNESS_DP))
    } else {
        Some(DIALOG_ACTIONS_SECTION_MIN_HEIGHT_DP + DIALOG_DIVIDER_THICKNESS_DP)
    };
    bottom_min.map_or(intrinsic_height_dp, |floor| floor.min(intrinsic_height_dp))
}
/// Intrinsic text width of one dialog action label, in logical pixels.
///
/// This prefers the `TextLayoutInfo` run-geometry bounds. Those
/// bounds are in unscaled coordinates relative to the text
/// layout's top-left, so a run's `max.x - min.x` is its laid-out
/// width.
///
/// If no run width is available, it falls back to the label's
/// laid-out `ComputedNode` width. Flutter measures the same
/// quantity as the label's `getMaxIntrinsicWidth`
/// (`cupertino/dialog.dart:2578-2583`).
pub(super) fn dialog_label_intrinsic_width(
    label: Entity,
    computed_nodes: &Query<&ComputedNode>,
    layouts: &Query<&TextLayoutInfo>,
) -> Option<f32> {
    if let Ok(layout) = layouts.get(label) {
        let width = layout
            .run_geometry
            .iter()
            .map(|run| run.bounds.max.x - run.bounds.min.x)
            .filter(|width| width.is_finite() && *width > 0.0)
            .fold(0.0f32, f32::max);
        if width > 0.0 {
            return Some(width);
        }
    }
    computed_nodes
        .get(label)
        .ok()
        .and_then(logical_node_size)
        .map(|size| size.x)
}

/// Intrinsic width of one dialog action, in logical pixels.
///
/// It is the label's measured text width plus the button's
/// horizontal padding. This is Flutter's `getMaxIntrinsicWidth`
/// for the action (`cupertino/dialog.dart:2578-2583`).
///
/// The laid-out slot width (the flex-grown row share) is only a
/// fallback before text layout exists. Summing slot widths would
/// always total the dialog width.
///
/// The button node is read through the divider-nodes query. The
/// same `Without` filters admit every action button, so no extra
/// query conflicts with the containers query.
#[allow(
    clippy::too_many_arguments,
    reason = "the measurement reads the same action/label/layout queries the spring step already touches"
)]
pub(super) fn dialog_action_intrinsic_width(
    action: Entity,
    action_children: &Query<&Children>,
    action_labels: &Query<&CupertinoDialogActionLabel>,
    text_layouts: &Query<&TextLayoutInfo>,
    computed_nodes: &Query<&ComputedNode>,
    action_nodes: &Query<
        &mut Node,
        (
            bevy::ecs::query::Without<CupertinoDialogActions>,
            bevy::ecs::query::Without<CupertinoDialogActionsScrollView>,
        ),
    >,
) -> Option<f32> {
    let padding_x = action_nodes.get(action).map_or(0.0, |node| {
        match (node.padding.left, node.padding.right) {
            (Val::Px(left), Val::Px(right)) => left + right,
            (Val::Px(left), _) => left,
            (_, Val::Px(right)) => right,
            _ => 0.0,
        }
    });
    let label_width = action_children.get(action).ok().and_then(|grandchildren| {
        grandchildren.iter().find_map(|grandchild| {
            action_labels.get(*grandchild).ok()?;
            dialog_label_intrinsic_width(*grandchild, computed_nodes, text_layouts)
        })
    });
    label_width.map(|width| width + padding_x).or_else(|| {
        computed_nodes
            .get(action)
            .ok()
            .and_then(logical_node_size)
            .map(|size| size.x)
    })
}
