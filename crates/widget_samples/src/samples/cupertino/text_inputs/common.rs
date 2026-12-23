//! Shared layout, text, and status helpers for the Cupertino text input samples.

use bevy::prelude::*;
use bevy_ui_foundation::{IntoUiElement, ParentElement};

pub(super) use super::super::shared::{
    ensure_icon_font, small_button, spawn_caption, spawn_card, spawn_dark_log_panel, spawn_node,
    spawn_row, spawn_scroll_body, spawn_text, spawn_text_weighted, status_pill, update_status,
    wrap_text,
};
use crate::runtime::SampleContext;

/// Spawns a wrapping row of equal-width cells, top-aligned.
pub(super) fn spawn_split_row(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    gap: f32,
) -> Entity {
    spawn_node(
        cx,
        parent,
        Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::FlexStart,
            column_gap: Val::Px(gap),
            row_gap: Val::Px(gap),
            ..default()
        },
    )
}

/// Spawns a vertical stack under `parent`.
pub(super) fn spawn_column(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, gap: f32) -> Entity {
    spawn_node(
        cx,
        parent,
        Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(gap),
            ..default()
        },
    )
}

/// Spawns a flexible column cell that wraps when the row narrows.
pub(super) fn spawn_cell(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    spawn_node(
        cx,
        parent,
        Node {
            flex_grow: 1.0,
            flex_basis: Val::Px(0.0),
            min_width: Val::Px(180.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            row_gap: Val::Px(6.0),
            ..default()
        },
    )
}
