//! Shared layout, text, and status helpers for the Cupertino picker samples.

use bevy::prelude::*;

pub(super) use super::super::shared::{
    spawn_caption, spawn_card, spawn_node, spawn_row, spawn_text, spawn_text_weighted, status_pill,
    update_status, wrap_text,
};
use crate::runtime::SampleContext;

/// Fixed-height centered stage holding a wheel picker.
pub(super) fn spawn_stage(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width: Val,
    height: f32,
) -> Entity {
    spawn_node(
        cx,
        parent,
        Node {
            width,
            height: Val::Px(height),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_shrink: 0.0,
            ..default()
        },
    )
}
