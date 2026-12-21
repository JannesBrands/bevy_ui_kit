//! Shared helpers for the Accessibility foundation samples.

use bevy::a11y::{AccessibilityNode, AccessibilityRequested};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

use crate::runtime::SampleContext;
use crate::ui::Fluid;

pub(super) const PANEL: Color = Color::srgb(0.12, 0.14, 0.20);
pub(super) const PANEL_LIGHT: Color = Color::srgb(0.17, 0.20, 0.28);
pub(super) const ACCENT: Color = Color::srgb(0.26, 0.45, 0.86);
pub(super) const ACCENT2: Color = Color::srgb(0.82, 0.48, 0.30);
pub(super) const ACCENT3: Color = Color::srgb(0.30, 0.68, 0.48);
pub(super) const MUTED: Color = Color::srgb(0.68, 0.72, 0.80);
pub(super) const TEXT: Color = Color::srgb(0.94, 0.96, 1.0);

/// Spawns the category's dark rounded demo panel.
pub(super) fn panel(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width: f32,
    height: f32,
) -> Entity {
    Column::new()
        .fluid_w(width)
        .min_height_px(height)
        .padding(14.0)
        .gap(8.0)
        .rounded(12.0)
        .bg(PANEL)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(parent))
}

/// Small muted caption text.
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

/// Compact foundation InkWell button.
///
/// The InkWell surface itself carries no button semantics or focus stop,
/// so the sample publishes them here: `SemanticsProperties` with the
/// Button role and the visible label, plus `TabIndex(0)` so keyboard
/// users can reach the button and the surface's Enter/Space activation
/// path can fire (audit Q-01).
pub(super) fn button(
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

/// Updates a label entity's `Text` component.
pub(super) fn set_text(texts: &mut Query<&mut Text>, entity: Entity, message: impl Into<String>) {
    if let Ok(mut text) = texts.get_mut(entity) {
        text.0 = message.into();
    }
}

/// Requests accessibility tree updates so the foundation semantics sync runs.
///
/// The host's accessibility plugin initializes `AccessibilityRequested` to
/// `false` until an assistive technology attaches; these demos force it on
/// so toggling merge/exclude/block and announcing update live nodes.
pub(super) fn enable_semantics_sync(commands: &mut Commands) {
    commands.queue(|world: &mut World| {
        if let Some(requested) = world.get_resource::<AccessibilityRequested>() {
            requested.set(true);
        }
    });
}
