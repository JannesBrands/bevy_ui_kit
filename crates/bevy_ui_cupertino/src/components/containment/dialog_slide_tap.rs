//! Dialog-action divider spawning and orientation.
//!
//! Split out of `dialog.rs` (the 1,000-line budget): the sliding-tap
//! hit-test/activation core is shared with the action sheet in
//! `super::shared` (`modal_action_rects` /
//! `on_modal_actions_pointer_drag`).
//!
//! The adjacent-divider hiding is driven by the shared container
//! press/drag observers through [`ModalActionDividerColors`]
//! (`cupertino/dialog.dart:2076-2100`; CUP-37). The divider spawn and
//! the orientation flip below stay dialog-specific.

use super::dialog::{
    CupertinoDialogActionDivider, CupertinoDialogActions, CupertinoDialogActionsScrollView,
    DIALOG_DIVIDER_THICKNESS_DP,
};
use super::dialog_fonts::dialog_divider_colors;
use super::shared::CupertinoHairline;
use crate::foundations::colors::CupertinoColors;
use crate::foundations::theme::{CupertinoBgColor, CupertinoThemeData};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::picking::Pickable;
use bevy::ui::{BackgroundColor, Node, Val};

/// Spawns the hairline between two dialog actions.
///
/// Horizontal action rows are separated by a vertical rule, stacked actions by
/// a horizontal one; both use Flutter's `0.3` dp divider thickness.
pub(super) fn spawn_dialog_action_divider(
    commands: &mut Commands,
    parent: Entity,
    vertical: bool,
    inline_preview: bool,
    theme: &CupertinoThemeData,
) -> Entity {
    let node = if vertical {
        Node {
            width: Val::Px(DIALOG_DIVIDER_THICKNESS_DP),
            height: Val::Auto,
            flex_shrink: 0.0,
            align_self: bevy::ui::AlignSelf::Stretch,
            ..Node::default()
        }
    } else {
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(DIALOG_DIVIDER_THICKNESS_DP),
            flex_shrink: 0.0,
            ..Node::default()
        }
    };
    commands
        .spawn((
            CupertinoDialogActionDivider { vertical },
            // Joins the hairline sync: the 0.3 dp rule is raised to
            // one physical pixel (Bevy layout rounds sub-pixel
            // sizes to zero) with its colour painted by the neighbour-edge model.
            CupertinoHairline {
                inset_start_dp: 0.0,
                full_width: false,
                thickness_dp: DIALOG_DIVIDER_THICKNESS_DP,
                physical_pixel: false,
            },
            dialog_divider_colors(theme, inline_preview),
            node,
            CupertinoBgColor(CupertinoColors::SEPARATOR),
            BackgroundColor(theme.resolved_color(&CupertinoColors::SEPARATOR)),
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id()
}

/// Flips the named divider between its vertical-rule and
/// horizontal-rule node shapes (used by the orientation measurement).
pub(super) fn set_dialog_divider_orientation(
    divider: Entity,
    vertical: bool,
    markers: &mut bevy::ecs::system::Query<&mut CupertinoDialogActionDivider>,
    nodes: &mut bevy::ecs::system::Query<
        &mut Node,
        (
            bevy::ecs::query::Without<CupertinoDialogActions>,
            bevy::ecs::query::Without<CupertinoDialogActionsScrollView>,
        ),
    >,
) {
    if let Ok(mut marker) = markers.get_mut(divider) {
        marker.vertical = vertical;
    }
    if let Ok(mut node) = nodes.get_mut(divider) {
        if vertical {
            node.width = Val::Px(DIALOG_DIVIDER_THICKNESS_DP);
            node.height = Val::Auto;
            node.align_self = bevy::ui::AlignSelf::Stretch;
        } else {
            node.width = Val::Percent(100.0);
            node.height = Val::Px(DIALOG_DIVIDER_THICKNESS_DP);
            node.align_self = bevy::ui::AlignSelf::Auto;
        }
    }
}
