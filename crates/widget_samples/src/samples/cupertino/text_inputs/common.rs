//! Shared layout, text, and status helpers for the Cupertino text input samples.

use bevy::asset::{AssetServer, Assets};
use bevy::ecs::world::World;
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontWeight, LetterSpacing};
use bevy::ui::BorderRadius;
use bevy_ui_cupertino::{
    CupertinoBgColor, CupertinoButton, CupertinoButtonSize, CupertinoColors, CupertinoDynamicColor,
    CupertinoIconFontOverride, CupertinoTextColor,
};
use bevy_ui_foundation::{AnyUiElement, IntoUiElement, ParentElement, ScrollAxis, ScrollView};
use std::cell::Cell;
use std::rc::Rc;

use crate::runtime::SampleContext;

/// Spawns a plain layout node under `parent`.
pub(super) fn spawn_node(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, node: Node) -> Entity {
    cx.commands.spawn((node, ChildOf(parent))).id()
}

/// Spawns a rounded grouped card following the Cupertino background binding.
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

/// Spawns a full-width dark log panel and returns its inner label entity.
pub(super) fn spawn_dark_log_panel(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    let panel = spawn_node(
        cx,
        parent,
        Node {
            width: Val::Percent(100.0),
            padding: UiRect::all(Val::Px(8.0)),
            border_radius: BorderRadius::all(Val::Px(8.0)),
            ..default()
        },
    );
    cx.commands
        .entity(panel)
        .insert(BackgroundColor(Color::srgb(0.11, 0.13, 0.18)));
    let label = crate::ui::label(cx, panel, text);
    wrap_text(cx, label);
    label
}

/// Spawns an inverse-surface status pill and returns its inner label entity.
pub(super) fn status_pill(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    initial: impl Into<String>,
) -> Entity {
    let pill = cx
        .commands
        .spawn((
            Node {
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                align_self: AlignSelf::FlexStart,
                max_width: Val::Percent(100.0),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(Color::srgb(0.12, 0.12, 0.15)),
            ChildOf(parent),
        ))
        .id();
    crate::ui::label(cx, pill, initial)
}

/// Spawns a small tinted Cupertino button.
pub(super) fn small_button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    label: impl Into<String>,
) -> Entity {
    CupertinoButton::tinted(label)
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, parent, cx.cupertino_theme)
}

/// Updates a text entity's contents when it exists.
pub(super) fn update_status(
    texts: &mut Query<&mut Text>,
    entity: Entity,
    message: impl Into<String>,
) {
    if let Ok(mut text) = texts.get_mut(entity) {
        text.0 = message.into();
    }
}

/// Spawns a full-width scroll view and returns its inner content column.
pub(super) fn spawn_scroll_body(_cx: &mut SampleContext<'_, '_, '_>, page: Entity) -> Entity {
    // The shared page shell already owns a vertical ScrollView; sample content
    // simply appends to its body column.
    page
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
