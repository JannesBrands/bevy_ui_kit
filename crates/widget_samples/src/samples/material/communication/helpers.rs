//! Shared layout, status, and button helpers for Material Communication samples.

use bevy::ecs::hierarchy::Children;
use bevy::ecs::world::World;
use bevy::prelude::*;
use bevy_ui_foundation::{IntoUiElement, ParentElement, Styled};
use bevy_ui_material::components::actions::{Md3ButtonSize, Md3ButtonVariant, Md3CommonButton};

pub(super) use super::super::shared::{
    caption, column, observe_activate, row, section, status, update_status,
};
use crate::runtime::SampleContext;

/// Spawns a compact tonal common button for driving a sample interaction.
pub(super) fn action_button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    label: &str,
) -> Entity {
    // Audit A: the Baseline tier's 64dp minimum width minus its 48dp of
    // horizontal padding left ~16dp of content box, so Taffy wrapped long
    // labels instead of growing the pill. Floor the painted width at the
    // label's single-line width (48dp padding + ~9dp per character at the
    // 14sp label size, plus slack) so buttons stay one line tall and a row
    // of them keeps a uniform height.
    let min_width_dp = 64.0 + label.chars().count() as f32 * 9.0;
    let root = Md3CommonButton::new(label)
        .variant(Md3ButtonVariant::Tonal)
        .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp())
        .minimum_width_dp(min_width_dp)
        .spawn(cx.commands, parent, cx.md3_theme);
    // The painted label node is a shrinkable flex item (Flutter `Flexible`),
    // which wraps the text at its longest word during shrink-to-fit
    // measurement even in ample space. The sample controls sit in wide rows,
    // so pin the label to its intrinsic width instead of shrinking it.
    cx.commands.queue(move |world: &mut World| {
        /// Stops the text nodes below `entity` from shrinking, up to a small depth.
        fn pin_label(world: &mut World, entity: Entity, depth: u32) {
            if depth > 8 {
                return;
            }
            let kids: Vec<Entity> = world
                .get::<Children>(entity)
                .map_or_else(Vec::new, |c| c.iter().collect());
            for kid in kids {
                if world.get::<Text>(kid).is_some()
                    && let Some(mut node) = world.get_mut::<Node>(kid)
                {
                    node.flex_shrink = 0.0;
                    node.min_width = Val::Auto;
                }
                pin_label(world, kid, depth + 1);
            }
        }
        pin_label(world, root, 0);
    });
    root
}
