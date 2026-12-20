//! Shared helpers for the Motion & Animation foundation samples.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::text::FontWeight;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{AnimatedPrimitiveCompleted, InkWell};

use crate::runtime::SampleContext;
use crate::ui::Fluid;

pub(super) const PANEL: Color = Color::srgb(0.12, 0.14, 0.20);
pub(super) const PANEL_LIGHT: Color = Color::srgb(0.17, 0.20, 0.28);
pub(super) const BORDER: Color = Color::srgb(0.26, 0.31, 0.42);
pub(super) const TEXT: Color = Color::srgb(0.94, 0.96, 1.0);
pub(super) const MUTED: Color = Color::srgb(0.68, 0.72, 0.80);
pub(super) const ACCENT: Color = Color::srgb(0.36, 0.56, 0.96);
pub(super) const ACCENT2: Color = Color::srgb(0.92, 0.55, 0.30);
pub(super) const ACCENT3: Color = Color::srgb(0.32, 0.76, 0.52);
pub(super) const ACCENT4: Color = Color::srgb(0.66, 0.46, 0.92);
pub(super) const WARN: Color = Color::srgb(0.96, 0.82, 0.42);

/// Single boolean state stored on a sample card.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct Toggle(pub bool);

/// Single cycling index stored on a sample card.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct Step(pub usize);

/// Spawns a dark rounded column panel that shrinks to its content height.
pub(super) fn panel(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, width: f32) -> Entity {
    Column::new()
        .main_axis_size(MainAxisSize::Min)
        .fluid_w(width)
        .padding(14.0)
        .gap(8.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .rounded(12.0)
        .bg(PANEL)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(parent))
}

/// Spawns a fixed-size centered preview stage.
pub(super) fn stage(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width: f32,
    height: f32,
) -> Entity {
    Column::new()
        .main_axis_size(MainAxisSize::Min)
        .fluid_w(width)
        .min_height_px(height)
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(parent))
}

/// Spawns a full-width wrapping row for controls or specimens.
pub(super) fn wrap_row(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// Small muted caption label.
pub(super) fn caption(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    UiText::new(text)
        .size(12.0)
        .color(MUTED)
        .spawn_into(cx.commands, Some(parent))
}

/// Panel heading text.
pub(super) fn heading(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    UiText::new(text)
        .size(14.0)
        .color(TEXT)
        .weight(FontWeight::SEMIBOLD)
        .spawn_into(cx.commands, Some(parent))
}

/// Accent-colored status label updated by sample observers.
pub(super) fn status(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    UiText::new(text)
        .size(12.5)
        .color(ACCENT3)
        .spawn_into(cx.commands, Some(parent))
}

/// Spawns a compact foundation InkWell button.
pub(super) fn button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    InkWell::new()
        .shrink_wrap()
        .padding_xy(12.0, 7.0)
        .rounded(8.0)
        .bg(Color::srgb(0.22, 0.29, 0.45))
        .child(UiText::new(text).size(12.0).color(Color::WHITE))
        .spawn_into(cx.commands, Some(parent))
}

/// Updates a text label component's string.
pub(super) fn set_text(texts: &mut Query<&mut Text>, entity: Entity, message: impl Into<String>) {
    if let Ok(mut text) = texts.get_mut(entity) {
        text.0 = message.into();
    }
}

/// Observes `AnimatedPrimitiveCompleted` on `entity` and updates `label`.
pub(super) fn on_complete(
    cx: &mut SampleContext<'_, '_, '_>,
    entity: Entity,
    label: Entity,
    message: impl Into<String> + Send + Sync + 'static,
) {
    let message = message.into();
    cx.commands.entity(entity).observe(
        move |_: On<AnimatedPrimitiveCompleted>, mut texts: Query<&mut Text>| {
            set_text(&mut texts, label, message.clone());
        },
    );
}
