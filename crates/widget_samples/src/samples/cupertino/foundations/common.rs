//! Shared layout, text, and icon helpers for the Cupertino foundations samples.

use bevy::asset::{AssetServer, Assets};
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontWeight, LetterSpacing};
use bevy::ui::BorderRadius;
use bevy_ui_cupertino::{
    CupertinoBgColor, CupertinoColors, CupertinoDynamicColor, CupertinoIcon, CupertinoIconColor,
    CupertinoIconFontOverride, CupertinoIconGlyph, CupertinoTextColor,
};

use crate::runtime::SampleContext;

/// Spawns a plain layout node under `parent`.
pub(super) fn spawn_node(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, node: Node) -> Entity {
    cx.commands.spawn((node, ChildOf(parent))).id()
}

/// Spawns a rounded card that follows the Cupertino grouped background binding.
pub(super) fn spawn_card(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    let theme = cx.cupertino_theme;
    let bg = CupertinoColors::SECONDARY_SYSTEM_GROUPED_BACKGROUND;
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(6.0),
                padding: UiRect::all(Val::Px(12.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            CupertinoBgColor(bg),
            BackgroundColor(theme.resolved_color(&bg)),
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a wrapping horizontal row.
pub(super) fn spawn_row(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, gap: f32) -> Entity {
    spawn_node(
        cx,
        parent,
        Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            column_gap: Val::Px(gap),
            row_gap: Val::Px(gap),
            ..default()
        },
    )
}

/// Spawns a vertical column.
pub(super) fn spawn_column(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, gap: f32) -> Entity {
    spawn_node(
        cx,
        parent,
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(gap),
            ..default()
        },
    )
}

/// Spawns a Cupertino-bound text label at `size` logical pixels.
pub(super) fn spawn_text(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    content: impl Into<String>,
    size: f32,
    color: CupertinoDynamicColor,
) -> Entity {
    spawn_text_weighted(cx, parent, content, size, 400, color)
}

/// Spawns a Cupertino-bound text label with an explicit font weight.
pub(super) fn spawn_text_weighted(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    content: impl Into<String>,
    size: f32,
    weight: u16,
    color: CupertinoDynamicColor,
) -> Entity {
    let theme = cx.cupertino_theme;
    cx.commands
        .spawn((
            Text::new(content),
            TextFont {
                font_size: FontSize::Px(theme.scaled_font_size(size)),
                weight: FontWeight(weight),
                ..default()
            },
            TextColor(theme.resolved_color(&color)),
            CupertinoTextColor(color),
            LetterSpacing::Px(theme.text_theme.text.letter_spacing),
            Node {
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// Constrains `entity` to the parent width so longer text wraps on words.
pub(super) fn wrap_text(cx: &mut SampleContext<'_, '_, '_>, entity: Entity) {
    cx.commands
        .entity(entity)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Percent(100.0);
        });
}

/// Spawns a secondary-colour caption, wrapping long copy to the parent width.
pub(super) fn spawn_caption(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    content: impl Into<String>,
) -> Entity {
    let content = content.into();
    let wrap = content.chars().count() > 44;
    let entity = spawn_text(cx, parent, content, 13.0, CupertinoColors::SECONDARY_LABEL);
    if wrap {
        wrap_text(cx, entity);
    }
    entity
}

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

/// Ensures the `CupertinoIcons.ttf` font override points at a loaded font
/// once per app. A path-based handle inserted by the runtime may never
/// resolve (e.g. native capture without an `assets/` directory), so when the
/// existing handle has no loaded asset, fall back to the embedded font.
pub(super) fn ensure_icon_font(cx: &mut SampleContext<'_, '_, '_>) {
    cx.commands.queue(|world: &mut World| {
        if let Some(existing) = world.get_resource::<CupertinoIconFontOverride>() {
            let loaded = world
                .get_resource::<Assets<Font>>()
                .is_some_and(|assets| assets.get(&existing.0).is_some());
            if loaded {
                return;
            }
        }
        if let Some(mut assets) = world.get_resource_mut::<Assets<Font>>() {
            let handle = assets.add(Font::from_bytes(
                include_bytes!("../../../../../../assets/fonts/CupertinoIcons.ttf").to_vec(),
            ));
            world.insert_resource(CupertinoIconFontOverride(handle));
            return;
        }
        let handle = {
            let Some(server) = world.get_resource::<AssetServer>() else {
                return;
            };
            server.load::<Font>("fonts/CupertinoIcons.ttf")
        };
        world.insert_resource(CupertinoIconFontOverride(handle));
    });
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
