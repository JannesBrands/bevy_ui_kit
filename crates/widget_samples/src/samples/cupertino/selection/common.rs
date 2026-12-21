//! Shared layout, text, and status helpers for the Cupertino selection samples.

use bevy::prelude::*;
use bevy::text::{FontSize, FontWeight, LetterSpacing};
use bevy::ui::{AlignSelf, BorderRadius};
use bevy_ui_cupertino::{
    CupertinoBgColor, CupertinoColors, CupertinoDynamicColor, CupertinoSegmentedChanged,
    CupertinoSegmentedControlState, CupertinoSlidingSegmentedControlState, CupertinoTextColor,
};

use crate::runtime::SampleContext;

pub(super) fn spawn_node(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, node: Node) -> Entity {
    cx.commands.spawn((node, ChildOf(parent))).id()
}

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

pub(super) fn spawn_text(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    content: impl Into<String>,
    size: f32,
    color: CupertinoDynamicColor,
) -> Entity {
    spawn_text_weighted(cx, parent, content, size, 400, color)
}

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

pub(super) fn wrap_text(cx: &mut SampleContext<'_, '_, '_>, entity: Entity) {
    cx.commands
        .entity(entity)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Percent(100.0);
        });
}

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

pub(super) fn update_status(
    texts: &mut Query<&mut Text>,
    entity: Entity,
    message: impl Into<String>,
) {
    if let Ok(mut text) = texts.get_mut(entity) {
        text.0 = message.into();
    }
}

/// Maps a segmented control root back to its readout and label table.
#[derive(Component)]
pub(super) struct SegmentReadout {
    pub title: &'static str,
    pub labels: &'static [&'static str],
    pub readout: Entity,
    pub status: Entity,
}

pub(super) fn on_segmented_changed(
    changed: On<CupertinoSegmentedChanged>,
    infos: Query<&SegmentReadout>,
    classic: Query<&CupertinoSegmentedControlState>,
    sliding: Query<&CupertinoSlidingSegmentedControlState>,
    mut texts: Query<&mut Text>,
) {
    let Ok(info) = infos.get(changed.entity) else {
        return;
    };
    // The emitted value is an application-defined segment value, not a
    // label index: resolve it through the control's own value list
    // (classic or sliding state) before indexing the label table.
    let position = classic
        .get(changed.entity)
        .ok()
        .and_then(|state| {
            state
                .values
                .iter()
                .position(|value| *value == changed.value)
        })
        .or_else(|| {
            sliding.get(changed.entity).ok().and_then(|state| {
                state
                    .values
                    .iter()
                    .position(|value| *value == changed.value)
            })
        });
    let label = position
        .and_then(|index| info.labels.get(index))
        .copied()
        .unwrap_or("segment");
    update_status(
        &mut texts,
        info.readout,
        format!("{}: {label} (value {})", info.title, changed.value),
    );
    update_status(
        &mut texts,
        info.status,
        format!(
            "CupertinoSegmentedChanged: {} selected {label} (value {})",
            info.title, changed.value
        ),
    );
}
