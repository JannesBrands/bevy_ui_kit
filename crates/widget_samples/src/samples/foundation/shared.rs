//! Layout, text, and status helpers shared by the Foundation sample groups.

#![allow(dead_code, reason = "every category feature uses its own subset")]

use bevy::a11y::AccessibilityNode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::ui::{AlignItems, Val};
use bevy_ui_foundation::prelude::*;

use crate::runtime::SampleContext;
use crate::ui::Fluid;

pub(super) const PANEL: Color = Color::srgb(0.12, 0.14, 0.20);
pub(super) const PANEL_LIGHT: Color = Color::srgb(0.17, 0.20, 0.28);
pub(super) const MUTED: Color = Color::srgb(0.68, 0.72, 0.80);
pub(super) const TEXT: Color = Color::srgb(0.94, 0.96, 1.0);

/// Spawns a small muted caption label.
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

/// Updates the displayed `Text` string of a label entity.
pub(super) fn set_text(texts: &mut Query<&mut Text>, entity: Entity, message: impl Into<String>) {
    if let Ok(mut text) = texts.get_mut(entity) {
        text.0 = message.into();
    }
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

/// Spawns a compact foundation InkWell button. Attach a
/// `On<GestureActivated>` observer to it to make it interactive.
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

/// Spawns a compact foundation InkWell button with button semantics and a
/// focus stop.
pub(super) fn accessible_button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    let text: String = text.into();
    let properties = SemanticsProperties::default()
        .label(text.clone())
        .button(true);
    let node = properties.to_accesskit_node();
    let entity = InkWell::new()
        .shrink_wrap()
        .padding_xy(12.0, 7.0)
        .rounded(8.0)
        .bg(Color::srgb(0.22, 0.29, 0.45))
        .child(UiText::new(text).size(12.0).color(Color::WHITE))
        .spawn_into(cx.commands, Some(parent));
    cx.commands
        .entity(entity)
        .insert((TabIndex(0), properties, AccessibilityNode(node)));
    entity
}
