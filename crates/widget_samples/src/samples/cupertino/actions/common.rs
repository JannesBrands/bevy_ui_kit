//! Shared layout and text helpers for the Cupertino actions samples.

use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoColors;

pub(super) use super::super::shared::{
    ensure_icon_font, spawn_card, spawn_node, spawn_row, spawn_text, spawn_text_weighted, wrap_text,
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
