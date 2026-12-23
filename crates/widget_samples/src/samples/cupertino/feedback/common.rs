//! Shared layout and text helpers for the Cupertino feedback samples.

use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoColors;
use bevy_ui_foundation::{IntoUiElement, ParentElement};

pub(super) use super::super::shared::{
    small_button, spawn_card, spawn_column, spawn_dark_log_panel, spawn_node, spawn_row,
    spawn_scroll_body, spawn_text, spawn_text_weighted, wrap_text,
};
use crate::runtime::SampleContext;

/// Spawns a primary-colour caption, wrapping long copy to the parent width.
pub(super) fn spawn_caption(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    content: impl Into<String>,
) -> Entity {
    let content = content.into();
    let wrap = content.chars().count() > 44;
    let entity = spawn_text(cx, parent, content, 13.0, CupertinoColors::LABEL);
    if wrap {
        wrap_text(cx, entity);
    }
    entity
}
