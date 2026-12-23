//! Shared layout, status, and action helpers for Material Selection samples.

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy::text::FontWeight;
use bevy::ui::Overflow;
use bevy_ui_foundation::{
    Column, CrossAxisAlignment, IntoUiElement, ParentElement, Styled, UiText,
};
use bevy_ui_material::components::actions::{Md3ButtonSize, Md3ButtonVariant, Md3CommonButton};
use bevy_ui_material::components::selection::Md3MenuState;
use bevy_ui_material::core::events::{Activate, Md3SelectionChanged};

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
                // Top-align cells so captions line up across specimens
                // of different heights (audit S03-1/S08-3/S09-3).
                align_items: AlignItems::FlexStart,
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
                min_width: Val::Px(160.0),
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
pub(super) fn action_button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    label: &str,
) -> Entity {
    Md3CommonButton::new(label)
        .variant(Md3ButtonVariant::Tonal)
        .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp())
        // Reserve a single-line width for the label so long captions
        // ("Inspect validation", "Toggle expressive") do not wrap onto
        // two or three lines inside the wrapping row (audit B11/B15/B19).
        .minimum_width_dp(label.chars().count() as f32 * 8.0 + 48.0)
        .spawn(cx.commands, parent, cx.md3_theme)
}

/// Reports selections from any spawned Material menu (menu, menu bar,
/// submenu, or popup) in the status pill using the chosen entry's label.
pub(super) fn observe_menu_selection(cx: &mut SampleContext<'_, '_, '_>, status: Entity) {
    let _ = cx.commands.add_observer(
        move |event: On<Md3SelectionChanged>,
              menus: Query<&Md3MenuState>,
              mut texts: Query<&mut Text>| {
            let label = menus
                .get(event.entity)
                .ok()
                .and_then(|state| state.items.get(event.index))
                .map_or_else(
                    || format!("entry #{}", event.index + 1),
                    |item| format!("\"{}\"", item.label),
                );
            update_status(&mut texts, status, format!("Menu selected {label}"));
        },
    );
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
