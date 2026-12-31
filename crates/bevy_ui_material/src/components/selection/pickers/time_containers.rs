//! Container size animation of spawned time pickers (split from
//! `time_visuals`): the surface, its hosting dialog and the dial area
//! resize together on mode switches.

use super::common::DIAL_HAND_SECS;
use super::time_hand::queue_dial_shrink;
use super::time_visuals::TimePickerVisuals;
use crate::core::layout::{Md3LayoutSpec, Md3SizeMode};
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ui::{Node, Val};

impl TimePickerVisuals<'_, '_> {
    /// Advances time-picker container size animations by one frame.
    ///
    /// A mode switch retargets the 200 ms `Curves.easeIn` container run
    /// (`time_picker.dart:2694-2695`); the painted height is explicit only
    /// while animating and returns to `Val::Auto` at rest.
    pub(super) fn advance_containers(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        commands: &mut Commands,
    ) {
        // Modal dialogs resize with their picker (one Flutter
        // `AnimatedContainer` surface): retarget the hosting dialog's
        // tight width alongside the picker's animated width.
        let mut host_widths: Vec<(Entity, f32)> = Vec::new();
        // Dial scales while the container animates: Flutter's dial
        // area shrinks with the surface. Measured on the reference
        // renders (content heights, surface minus the 48dp dialog
        // padding): at the settled 468dp content height the dial
        // is 256dp across centred 287.5dp below the content top;
        // at the 100ms return shot (320dp content) it is 148dp
        // across centred 214dp below the content top. Diameter
        // therefore follows `content_height - 172` (capped at the
        // 256dp dial size) and the centre sits at
        // `content_height / 2 + 53.5`.
        let mut dial_scales: Vec<(Entity, f32, f32)> = Vec::new();
        for (entity, mut node, mut transition) in &mut self.containers {
            let fixed = transition.anim.fixed_at_rest;
            let was_active = transition.anim.active;
            transition.anim.advance(&mut node, dt_secs, reduced_motion);
            if fixed
                && was_active
                && let Val::Px(height) = node.height
            {
                let scale = ((height - 220.0) / 256.0).clamp(0.05, 1.0);
                if let Some((dial_entity, _, _, _)) = self
                    .dials
                    .iter()
                    .find(|(_, dial, _, _)| dial.picker == entity)
                {
                    // The dial area's top gap shrinks with the
                    // surface so the dial centre follows Flutter's
                    // shrinking Expanded area: centre at
                    // `height / 2 + 53.5` from the content top,
                    // below the 119.5dp header block (help, gap
                    // and the 80dp tiles), 40dp settled.
                    let margin_top = 128.0f32
                        .mul_add(-scale, (height - 48.0) / 2.0 + 53.5 - 119.5)
                        .clamp(0.0, 40.0);
                    dial_scales.push((dial_entity, scale, margin_top));
                }
            }
            if fixed
                && was_active
                && let Some((_, host)) = self.hosts.iter().find(|(picker, _)| *picker == entity)
            {
                host_widths.push((host.dialog, transition.anim.width_dp));
            }
        }
        for (dial_entity, scale, margin_top) in dial_scales {
            queue_dial_shrink(commands, dial_entity, scale, margin_top);
            // Labels move under the selected circle while the dial
            // shrinks or grows: let the hand system repaint it.
            let Ok((_, dial, _, _)) = self.dials.get(dial_entity) else {
                continue;
            };
            for (_, hand, _, _, animation) in &mut self.hands {
                if hand.picker == dial.picker
                    && let Some(mut animation) = animation
                    && !animation.active
                {
                    animation.elapsed = DIAL_HAND_SECS;
                    animation.active = true;
                }
            }
        }
        for (dialog, width) in host_widths {
            commands.queue(move |world: &mut bevy::ecs::world::World| {
                if let Some(mut node) = world.get_mut::<Node>(dialog) {
                    node.width = Val::Px(width);
                }
                if let Some(mut spec) = world.get_mut::<Md3LayoutSpec>(dialog) {
                    spec.width = Md3SizeMode::Fixed(width);
                }
            });
        }
    }
}
