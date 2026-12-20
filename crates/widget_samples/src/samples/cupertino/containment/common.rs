//! Shared layout and text helpers for the Cupertino containment samples.

use bevy::asset::AssetServer;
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

/// Spawns a rounded card following the grouped background binding.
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

/// Spawns a dark log strip using the shared foundation text label helper.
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

/// Spawns a full-width scroll view and returns its inner content column.
pub(super) fn spawn_scroll_body(_cx: &mut SampleContext<'_, '_, '_>, page: Entity) -> Entity {
    // The shared page shell already owns a vertical ScrollView; sample content
    // simply appends to its body column.
    page
}

/// Loads the bundled `CupertinoIcons.ttf` font override once per app.
pub(super) fn ensure_icon_font(cx: &mut SampleContext<'_, '_, '_>) {
    cx.commands.queue(|world: &mut World| {
        if world.get_resource::<CupertinoIconFontOverride>().is_some() {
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
