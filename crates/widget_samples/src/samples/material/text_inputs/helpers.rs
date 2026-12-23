//! Shared layout, status, and observer helpers for Material Text Inputs samples.

use bevy::ecs::hierarchy::{ChildSpawnerCommands, Children};
use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy::text::{FontWeight, LineBreak, TextLayout};
use bevy_ui_foundation::{
    Column, CrossAxisAlignment, IntoUiElement, ParentElement, Styled, UiText,
};
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::{Md3ButtonSize, Md3ButtonVariant, Md3CommonButton};
use bevy_ui_material::core::events::{Activate, Md3TextChanged, Md3TextSubmitted};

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
                align_items: AlignItems::FlexStart,
                column_gap: Val::Px(16.0),
                row_gap: Val::Px(12.0),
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

/// A wrapping grid cell for side-by-side specimens.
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
                row_gap: Val::Px(6.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// A bounded stage that reserves layout space for overlay panels.
pub(super) fn stage(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, height_dp: f32) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(height_dp),
                min_height: Val::Px(height_dp),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                padding: UiRect::all(Val::Px(12.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(scheme.surface_container_low),
            BorderColor::all(scheme.outline_variant),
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

/// An inverse-surface status pill with a readable label.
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
///
/// The shared button label is shrinkable (`flex_shrink: 1`, wrapping
/// text), which let the wrapping controls rows squeeze these buttons
/// down to their longest word and stack the label one word per line
/// (B25-06/11/12/15). Pinning the root and the label against shrinking
/// and disabling the label's soft wrap keeps every action button a
/// single-line pill sized by its full label.
pub(super) fn action_button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    label: &str,
) -> Entity {
    let button = Md3CommonButton::new(label)
        .variant(Md3ButtonVariant::Tonal)
        .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp())
        .spawn(cx.commands, parent, cx.md3_theme);
    let label = label.to_owned();
    cx.commands.queue(move |world: &mut World| {
        if let Some(mut node) = world.get_mut::<Node>(button) {
            node.flex_shrink = 0.0;
        }
        let mut stack = vec![button];
        while let Some(entity) = stack.pop() {
            if let Some(children) = world.get::<Children>(entity) {
                stack.extend(children.iter());
            }
            let is_label = world
                .get::<Text>(entity)
                .is_some_and(|text| text.0 == label);
            if is_label {
                if let Some(mut node) = world.get_mut::<Node>(entity) {
                    node.flex_shrink = 0.0;
                }
                world
                    .entity_mut(entity)
                    .insert(TextLayout::linebreak(LineBreak::NoWrap));
            }
        }
    });
    button
}

/// Opts a specimen out of its grid cell's stretch alignment so it
/// shrink-wraps its content width instead of filling the cell
/// (B25-16: standalone selection toolbars).
pub(super) fn shrink_wrap_width(cx: &mut SampleContext<'_, '_, '_>, entity: Entity) {
    cx.commands.queue(move |world: &mut World| {
        if let Some(mut node) = world.get_mut::<Node>(entity) {
            node.align_self = AlignSelf::FlexStart;
        }
    });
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

/// Spawns one child widget through a [`ChildSpawnerCommands`] closure.
pub(super) fn spawn_widget(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    build: impl FnOnce(&mut ChildSpawnerCommands<'_>, &Md3Theme) -> Entity,
) -> Entity {
    let theme = cx.md3_theme;
    let mut entity = Entity::PLACEHOLDER;
    cx.commands.entity(parent).with_children(|spawner| {
        entity = build(spawner, theme);
    });
    entity
}

/// Reports text edits and submissions from a field or search surface.
pub(super) fn observe_text_events(
    cx: &mut SampleContext<'_, '_, '_>,
    entity: Entity,
    status: Entity,
    label: &'static str,
) {
    cx.commands.entity(entity).observe(
        move |event: On<Md3TextChanged>, mut texts: Query<&mut Text>| {
            update_status(
                &mut texts,
                status,
                format!(
                    "{label}: \"{}\" ({} chars)",
                    event.value,
                    event.value.chars().count()
                ),
            );
        },
    );
    cx.commands.entity(entity).observe(
        move |event: On<Md3TextSubmitted>, mut texts: Query<&mut Text>| {
            update_status(
                &mut texts,
                status,
                format!("{label} submitted: \"{}\"", event.value),
            );
        },
    );
}
