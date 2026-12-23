//! Shared layout and text helpers for the Cupertino containment samples.

use bevy::prelude::*;
use bevy_ui_foundation::{IntoUiElement, ParentElement};

pub(super) use super::super::shared::{
    ensure_icon_font, small_button, spawn_card, spawn_column, spawn_dark_log_panel,
    spawn_label_caption as spawn_caption, spawn_node, spawn_row, spawn_scroll_body, spawn_text,
    spawn_text_weighted, wrap_text,
};

/// Recursively finds the first `Text` descendant of `root` matching `predicate`.
pub(super) fn find_text_child(
    root: Entity,
    children: &Query<&Children>,
    texts: &Query<&Text>,
) -> Option<String> {
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Ok(text) = texts.get(entity)
            && !text.0.is_empty()
        {
            return Some(text.0.clone());
        }
        if let Ok(kids) = children.get(entity) {
            stack.extend(kids.iter());
        }
    }
    None
}
