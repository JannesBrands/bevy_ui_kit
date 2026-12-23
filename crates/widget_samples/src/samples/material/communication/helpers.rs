//! Shared layout, status, and button helpers for Material Communication samples.

use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::ecs::world::World;
use bevy::prelude::*;
use bevy::text::FontWeight;
use bevy_ui_foundation::{
    Column, CrossAxisAlignment, IntoUiElement, ParentElement, Styled, UiText,
};
use bevy_ui_material::components::actions::{Md3ButtonSize, Md3ButtonVariant, Md3CommonButton};
use bevy_ui_material::core::events::Activate;

use crate::runtime::SampleContext;

/// A full-width section with a Material-styled heading.
pub(super) fn section(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, title: &str) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    Column::new()
        .w_full()
        .spacing(8.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .child(
            UiText::new(title)
                .size(15.0)
                .color(scheme.on_surface)
                .weight(FontWeight::SEMIBOLD),
        )
        .spawn_into(cx.commands, Some(parent))
}

/// A full-width wrapping row for holding widget specimens.
pub(super) fn row(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// A full-width column for stacking specimens.
pub(super) fn column(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// Small muted caption text.
pub(super) fn caption(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    UiText::new(text)
        .size(12.0)
        .color(scheme.on_surface_variant)
        .spawn_into(cx.commands, Some(parent))
}

/// An inverse-surface status pill with white label text.
pub(super) fn status(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, initial: &str) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    let pill = cx
        .commands
        .spawn((
            Node {
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                align_self: AlignSelf::FlexStart,
                max_width: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(scheme.inverse_surface),
            ChildOf(parent),
        ))
        .id();
    crate::ui::label_with_color(cx, pill, initial, scheme.inverse_on_surface)
}

/// Updates the `Text` component backing a status label.
pub(super) fn update_status(
    texts: &mut Query<&mut Text>,
    entity: Entity,
    message: impl Into<String>,
) {
    if let Ok(mut text) = texts.get_mut(entity) {
        text.0 = message.into();
    }
}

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

/// Observes `Activate` on a button and reports it in the status pill.
pub(super) fn observe_activate(
    cx: &mut SampleContext<'_, '_, '_>,
    entity: Entity,
    status: Entity,
    label: &'static str,
) {
    cx.commands
        .entity(entity)
        .observe(move |_: On<Activate>, mut texts: Query<&mut Text>| {
            update_status(&mut texts, status, format!("{label} activated"));
        });
}
