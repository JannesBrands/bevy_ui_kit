//! Shared layout, status, and button helpers for Material Containment samples.

use bevy::prelude::*;
use bevy::ui::Overflow;
use bevy_ui_foundation::{Column, IntoUiElement, ParentElement, Styled};
use bevy_ui_material::components::actions::{Md3ButtonSize, Md3ButtonVariant, Md3CommonButton};

pub(super) use super::super::shared::{
    caption, column, observe_activate, reason_label, row, section, status, update_status,
};
use crate::runtime::SampleContext;

/// A fixed-width grid cell for side-by-side stages.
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
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// A full-width fixed-height preview stage that clips modal surfaces.
pub(super) fn stage(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, height: f32) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(height),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                border_radius: BorderRadius::all(Val::Px(12.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(scheme.surface_container_highest),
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
    let button = Md3CommonButton::new(label)
        .variant(Md3ButtonVariant::Tonal)
        .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp())
        .spawn(cx.commands, parent, cx.md3_theme);
    // Sample buttons sit in wrapping rows: keep their natural label width
    // (wrap to the next line instead of shrinking and wrapping the label).
    cx.commands
        .entity(button)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.flex_shrink = 0.0;
        });
    button
}
