//! Page-slide and container-size animation advances for spawned
//! date pickers (split from `date_visuals`).

use super::common::MONTH_SLIDE_SECS;
use super::date_state::Md3DatePickerState;
use super::date_visuals::DatePickerVisuals;
use crate::core::layout::{Md3LayoutSpec, Md3SizeMode};
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::component_themes_more::Md3DatePickerThemeData;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::Commands;
use bevy::prelude::TextColor;
use bevy::ui::{Display, Node, UiTransform, Val, Val2};

impl DatePickerVisuals<'_, '_> {
    /// Advances every in-flight month page slide by one frame.
    ///
    /// The slide runs over 200 ms on `Curves.ease`
    /// (`calendar_date_picker.dart:748-765`); Reduced Motion snaps the page
    /// straight to rest.
    pub(super) fn advance_page_slides(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        commands: &mut Commands,
    ) {
        // Collect the weekday-row and outgoing-page offsets first:
        // those transforms live on separate entities from the grids
        // being iterated, and a second transform query would
        // conflict with `grids`. `None` marks the outgoing page for
        // despawn at the finish frame.
        let mut pending: Vec<(Entity, Option<Val2>)> = Vec::new();
        for (_, grid, _, mut transform, slide, _) in &mut self.grids {
            let Some(mut slide) = slide else {
                continue;
            };
            if !slide.active {
                continue;
            }
            slide.elapsed += dt_secs.max(0.0);
            let t = (slide.elapsed / MONTH_SLIDE_SECS).clamp(0.0, 1.0);
            let finished = reduced_motion || !dt_secs.is_finite() || t >= 1.0;
            let eased = if finished {
                slide.active = false;
                1.0
            } else {
                bevy_ui_foundation::EasingCurve::Ease.ease(t)
            };
            let offset = Val2::new(Val::Px(slide.from_offset_dp * (1.0 - eased)), Val::ZERO);
            transform.translation = offset;
            if let Some(row) = grid.weekday_row {
                pending.push((row, Some(offset)));
            }
            if let Some(outgoing) = grid.outgoing_page {
                pending.push((
                    outgoing,
                    if finished {
                        None
                    } else {
                        Some(Val2::new(Val::Px(-slide.from_offset_dp * eased), Val::ZERO))
                    },
                ));
            }
        }
        for (entity, offset) in pending {
            // Queue-safe application: a rebuild in the same frame may
            // already have despawned the target (outgoing page).
            match offset {
                Some(offset) => {
                    commands.queue(move |world: &mut bevy::ecs::world::World| {
                        if let Some(mut transform) = world.get_mut::<UiTransform>(entity) {
                            transform.translation = offset;
                        }
                    });
                }
                None => {
                    commands.queue(move |world: &mut bevy::ecs::world::World| {
                        world.despawn(entity);
                    });
                }
            }
        }
    }

    /// Advances date-picker container size animations by one frame.
    ///
    /// A mode switch retargets the 200 ms `Curves.easeIn` container run
    /// (`date_picker.dart:756-760`); the painted height is explicit only
    /// while animating and returns to `Val::Auto` at rest so the settled
    /// layout stays exactly the spawn layout. Reduced Motion snaps.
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
        // Pickers whose container is animating this frame, with the
        // painted height: Flutter's grid rows squash with the
        // shrinking viewport (`_DayPickerGridDelegate` tile height =
        // viewport rows), so the day slots follow the height.
        let mut animating: Vec<(Entity, f32)> = Vec::new();
        for (entity, mut node, mut transition) in &mut self.containers {
            let fixed = transition.anim.fixed_at_rest;
            let was_active = transition.anim.active;
            transition.anim.advance(&mut node, dt_secs, reduced_motion);
            if was_active && let Val::Px(height) = node.height {
                animating.push((entity, height));
            }
            if fixed
                && was_active
                && let Some((_, host)) = self.hosts.iter().find(|(picker, _)| *picker == entity)
            {
                host_widths.push((host.dialog, transition.anim.width_dp));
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
        if animating.is_empty() {
            return;
        }
        // Squash the calendar rows of animating pickers: the grid
        // viewport is the container height minus header (120),
        // sub-header (52) and actions (52), split over seven rows
        // (weekday row plus six weeks), capped at the 48dp row.
        let mut squashes: Vec<(Vec<Entity>, Vec<(Entity, f32)>, f32)> = Vec::new();
        for (_, grid, _, _, _, _) in &self.grids {
            let Some(&(_, height)) = animating.iter().find(|(entity, _)| *entity == grid.picker)
            else {
                continue;
            };
            let row_dp = ((height - 224.0) / 7.0).clamp(0.0, 48.0);
            let circle_dp = (row_dp - 8.0).clamp(0.0, 40.0);
            let mut slots: Vec<Entity> = grid.bands.clone();
            for label in &grid.weekday_labels {
                if let Ok(parent) = self.parents.get(*label) {
                    slots.push(parent.0);
                }
            }
            let circles: Vec<(Entity, f32)> =
                grid.cells.iter().map(|cell| (*cell, circle_dp)).collect();
            squashes.push((slots, circles, row_dp));
        }
        for (slots, circles, row_dp) in squashes {
            commands.queue(move |world: &mut bevy::ecs::world::World| {
                for slot in &slots {
                    if let Some(mut node) = world.get_mut::<Node>(*slot) {
                        node.height = Val::Px(row_dp);
                    }
                }
                for (cell, circle_dp) in &circles {
                    if let Some(mut node) = world.get_mut::<Node>(*cell) {
                        node.width = Val::Px(*circle_dp);
                        node.height = Val::Px(*circle_dp);
                        node.min_width = Val::Px(*circle_dp);
                        node.min_height = Val::Px(*circle_dp);
                        node.border_radius = bevy::ui::BorderRadius::all(Val::Px(circle_dp / 2.0));
                    }
                }
            });
        }
    }

    /// Repaints the month sub-header title/caret colours and its
    /// visibility for `picker`'s current presentation.
    pub(super) fn repaint_header(
        &mut self,
        picker: Entity,
        state: &Md3DatePickerState,
        scheme: Option<&Md3ColorScheme>,
        picker_theme: &Md3DatePickerThemeData,
        commands: &mut Commands,
    ) {
        // Sub-header foreground (`onSurface` at 60 % by default):
        // the title and caret carry it as an explicit colour (no
        // theme binding), so this sync repaints it on scheme changes
        // alongside the chevron glyphs below.
        let subheader_color = scheme.map(|scheme| {
            picker_theme.sub_header_foreground_color.map_or_else(
                || {
                    let backdrop = scheme.color(
                        picker_theme
                            .background_color
                            .unwrap_or(SemanticToken::SurfaceContainerHigh),
                    );
                    crate::foundations::state_layer::srgb_matched_color(
                        scheme.on_surface,
                        backdrop,
                        0.60,
                    )
                },
                |token| scheme.color(token),
            )
        });
        for (entity, header) in &self.headers {
            if header.picker != picker {
                continue;
            }
            if let Ok((mut text, mut color, _)) = self.texts.get_mut(entity) {
                format!("{} {}", state.month_name(), state.visible_year).clone_into(&mut text.0);
                if let Some(subheader_color) = subheader_color {
                    color.0 = subheader_color;
                }
            }
            if let Some(subheader_color) = subheader_color
                && let Ok(title_parent) = self.parents.get(entity)
            {
                let title_row = title_parent.0;
                commands.queue(move |world: &mut bevy::ecs::world::World| {
                    let Some(children) = world.get::<Children>(title_row) else {
                        return;
                    };
                    let siblings: Vec<Entity> = children.iter().copied().collect();
                    for child in siblings {
                        if child != entity
                            && let Some(mut text_color) = world.get_mut::<TextColor>(child)
                        {
                            text_color.0 = subheader_color;
                        }
                    }
                });
            }
        }

        // The month sub-header hides in the input presentation: it
        // is the grandparent of the header title text (title →
        // year-toggle button → month row).
        let month_display = if state.input_active() {
            Display::None
        } else {
            Display::Flex
        };
        for (entity, header) in &self.headers {
            if header.picker != picker {
                continue;
            }
            let month_row = self
                .parents
                .get(entity)
                .ok()
                .and_then(|title_parent| self.parents.get(title_parent.0).ok())
                .map(|row_parent| row_parent.0);
            if let Some(month_row) = month_row {
                commands.queue(move |world: &mut bevy::ecs::world::World| {
                    if let Some(mut node) = world.get_mut::<Node>(month_row) {
                        node.display = month_display;
                    }
                });
            }
        }
    }
}
