//! Shared helpers for the Input, Focus, Forms & Overlays samples.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::text::{FontSize, TextColor, TextCursorStyle, TextFont, TextLayout};
use bevy::ui::{AlignItems, JustifyContent, UiRect, Val};
use bevy_ui_foundation::prelude::*;

use crate::runtime::SampleContext;
use crate::ui::Fluid;

pub(super) const PANEL: Color = Color::srgb(0.12, 0.14, 0.20);
pub(super) const PANEL_LIGHT: Color = Color::srgb(0.17, 0.20, 0.28);
pub(super) const FIELD_BG: Color = Color::srgb(0.09, 0.11, 0.16);
pub(super) const BORDER: Color = Color::srgb(0.28, 0.34, 0.46);
pub(super) const ACCENT: Color = Color::srgb(0.24, 0.41, 0.79);
pub(super) const ACCENT2: Color = Color::srgb(0.64, 0.35, 0.22);
pub(super) const ACCENT3: Color = Color::srgb(0.28, 0.66, 0.46);
pub(super) const PURPLE: Color = Color::srgb(0.51, 0.35, 0.70);
pub(super) const MUTED: Color = Color::srgb(0.68, 0.72, 0.80);
pub(super) const STATUS: Color = Color::srgb(0.72, 0.88, 1.0);
pub(super) const ERROR: Color = Color::srgb(1.0, 0.52, 0.48);
pub(super) const WHITE: Color = Color::srgb(0.96, 0.97, 1.0);

/// Dark rounded demo panel with a fixed extent.
pub(super) fn panel(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width: f32,
    height: f32,
) -> Entity {
    Column::new()
        .fluid_w(width)
        .min_height_px(height)
        .padding(16.0)
        .gap(10.0)
        .rounded(12.0)
        .bg(PANEL)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(parent))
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

/// Status label updated by sample observers.
pub(super) fn status(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, initial: &str) -> Entity {
    UiText::new(initial)
        .size(13.0)
        .color(STATUS)
        .spawn_into(cx.commands, Some(parent))
}

/// Shared InkWell button.
pub(super) fn button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    let button = crate::ui::neutral_button(cx, parent, text);
    // The 48dp touch target leaves the label top-aligned by default;
    // centre it on both axes.
    cx.commands
        .entity(button)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.align_items = AlignItems::Center;
            node.justify_content = JustifyContent::Center;
        });
    button
}

/// Updates the displayed `Text` string of a label entity.
pub(super) fn set_text(texts: &mut Query<&mut Text>, entity: Entity, message: impl Into<String>) {
    if let Ok(mut text) = texts.get_mut(entity) {
        text.0 = message.into();
    }
}

/// Spawns a bare `FormFieldState` rendered through Bevy's native
/// `EditableText` adoption, plus an error label underneath.
pub(super) fn spawn_text_field(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width: f32,
    field: FormFieldState,
) -> (Entity, Entity) {
    let wrapper = Column::new()
        .fluid_w(width)
        .gap(4.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(parent));
    let field_entity = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(44.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(FIELD_BG),
            BorderColor::all(BORDER),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            TextColor(WHITE),
            TextLayout::no_wrap(),
            TextCursorStyle::default(),
            TabIndex(0),
            field,
            ChildOf(wrapper),
        ))
        .id();
    let error = UiText::new("")
        .size(12.0)
        .color(ERROR)
        .spawn_into(cx.commands, Some(wrapper));
    (field_entity, error)
}
