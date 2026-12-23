//! Shared layout, status, and observer helpers for Material Navigation samples.

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::ui::Overflow;
use bevy_ui_foundation::{Column, IntoUiElement, ParentElement, Styled};
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::{Md3ButtonSize, Md3ButtonVariant, Md3CommonButton};
use bevy_ui_material::core::events::Md3SelectionChanged;

pub(super) use super::super::shared::{
    caption, column, observe_activate, reason_label, section, status, update_status,
};
use crate::runtime::SampleContext;

/// A full-width wrapping row for holding widget specimens.
pub(super) fn row(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::FlexStart,
                column_gap: Val::Px(12.0),
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// A flexible grid cell for side-by-side stages.
pub(super) fn cell(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width_percent: f32,
) -> Entity {
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(width_percent),
                max_width: Val::Percent(100.0),
                min_width: Val::Px(180.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// A fixed-width stage that clips navigation surfaces to a bounded viewport.
pub(super) fn stage(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width_dp: f32,
    height_dp: f32,
) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    cx.commands
        .spawn((
            Node {
                width: Val::Px(width_dp),
                max_width: Val::Percent(100.0),
                height: Val::Px(height_dp),
                min_height: Val::Px(height_dp),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Stretch,
                overflow: Overflow::clip(),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(scheme.surface_container_high),
            BorderColor::all(scheme.outline_variant),
            ChildOf(parent),
        ))
        .id()
}

/// A full-width fixed-height stage for scaffolds and full-width surfaces.
pub(super) fn stage_full(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    height_dp: f32,
) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(height_dp),
                min_height: Val::Px(height_dp),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                overflow: Overflow::clip(),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(scheme.surface_container_high),
            BorderColor::all(scheme.outline_variant),
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a compact tonal common button for driving a sample interaction.
pub(super) fn action_button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    label: &str,
) -> Entity {
    let entity = Md3CommonButton::new(label)
        .variant(Md3ButtonVariant::Tonal)
        .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp())
        .spawn(cx.commands, parent, cx.md3_theme);
    // The wrapping control row must wrap the whole button onto the next
    // line instead of shrinking it (and wrapping the label into a
    // narrow multi-line pill): pin the root against flex shrinking.
    cx.commands
        .entity(entity)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.flex_shrink = 0.0;
        });
    entity
}

/// Observes selection changes on a navigation or tab surface.
pub(super) fn observe_selection(
    cx: &mut SampleContext<'_, '_, '_>,
    entity: Entity,
    status: Entity,
    label: &'static str,
) {
    cx.commands.entity(entity).observe(
        move |event: On<Md3SelectionChanged>, mut texts: Query<&mut Text>| {
            update_status(
                &mut texts,
                status,
                format!("{label}: selected index {}", event.index),
            );
        },
    );
}

/// Spawns a themed text child inside a child-spawner closure.
pub(super) fn spawn_text(
    spawner: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    text: impl Into<String>,
    size_sp: f32,
    color: Color,
) {
    spawner.spawn((
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(size_sp)),
            ..default()
        },
        TextColor(color),
    ));
}
