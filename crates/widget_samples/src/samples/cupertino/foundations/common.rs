//! Shared layout, text, and icon helpers for the Cupertino foundations samples.

use bevy::prelude::*;
use bevy::text::FontSize;
use bevy_ui_cupertino::{
    CupertinoDynamicColor, CupertinoIcon, CupertinoIconColor, CupertinoIconGlyph,
};

pub(super) use super::super::shared::{
    ensure_icon_font, spawn_caption, spawn_card, spawn_column, spawn_node, spawn_row, spawn_text,
    spawn_text_weighted, wrap_text,
};
use crate::runtime::SampleContext;

/// Spawns a Cupertino icon glyph entity with a semantic colour binding.
pub(super) fn spawn_icon(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    icon: CupertinoIcon,
    size: f32,
    color: CupertinoDynamicColor,
) -> Entity {
    let theme = cx.cupertino_theme;
    cx.commands
        .spawn((
            CupertinoIconGlyph(icon),
            Text::new(icon.glyph()),
            TextFont {
                font_size: FontSize::Px(theme.scaled_font_size(size)),
                ..default()
            },
            TextColor(theme.resolved_color(&color)),
            CupertinoIconColor(color),
            Node {
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// Attaches a small Cupertino button under `parent`.
pub(super) fn small_button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    label: impl Into<String>,
) -> Entity {
    bevy_ui_cupertino::CupertinoButton::tinted(label)
        .size(bevy_ui_cupertino::CupertinoButtonSize::Small)
        .spawn(cx.commands, parent, cx.cupertino_theme)
}
