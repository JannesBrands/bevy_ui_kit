//! Shared layout, status, and button helpers for Material Containment samples.

use bevy::prelude::*;
use bevy_ui_foundation::{Column, IntoUiElement, ParentElement, Styled};
use bevy_ui_material::components::actions::{Md3ButtonSize, Md3ButtonVariant, Md3CommonButton};

pub(super) use super::super::shared::{
    caption, column, observe_activate, reason_label, row, section, stage, status, update_status,
};
use crate::runtime::SampleContext;

/// A fixed-width grid cell for side-by-side stages.
pub(super) fn cell(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width_percent: f32,
) -> Entity {
    super::super::shared::cell(cx, parent, width_percent, 180.0, AlignItems::Stretch, 8.0)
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
