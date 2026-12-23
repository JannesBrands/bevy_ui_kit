//! Shared layout and text helpers for the Cupertino containment samples.

use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoColors;
use bevy_ui_foundation::{IntoUiElement, ParentElement};

pub(super) use super::super::shared::{
    ensure_icon_font, small_button, spawn_card, spawn_column, spawn_dark_log_panel, spawn_node,
    spawn_row, spawn_scroll_body, spawn_text, spawn_text_weighted, wrap_text,
};
use crate::runtime::SampleContext;

/// Spawns a caption, wrapping long copy to the parent width.
///
/// Explanatory captions use the primary `LABEL` colour rather than
/// `SECONDARY_LABEL`.
///
/// At 13 dp, the secondary token (153-alpha grey) blends to only
/// ~3.4:1 on the light card background. That is below the WCAG AA
/// 4.5:1 floor for small informational text (audit B1).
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
