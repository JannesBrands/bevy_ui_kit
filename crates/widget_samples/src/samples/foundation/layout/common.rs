//! Small shared helpers for the Layout & Structure samples.

use bevy::prelude::*;
use bevy::ui::{AlignItems, JustifyContent};
use bevy_ui_foundation::prelude::*;

use crate::runtime::SampleContext;
use crate::ui::Fluid;

pub(super) const PANEL: Color = Color::srgb(0.12, 0.14, 0.20);
pub(super) const PANEL_LIGHT: Color = Color::srgb(0.17, 0.20, 0.28);
pub(super) const ACCENT: Color = Color::srgb(0.26, 0.45, 0.86);
pub(super) const ACCENT2: Color = Color::srgb(0.80, 0.44, 0.28);
pub(super) const ACCENT3: Color = Color::srgb(0.28, 0.66, 0.46);
pub(super) const ACCENT4: Color = Color::srgb(0.58, 0.40, 0.80);
pub(super) const MUTED: Color = Color::srgb(0.68, 0.72, 0.80);

/// Spawns a dark rounded demo panel with a fixed size.
pub(super) fn panel(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width: f32,
    height: f32,
) -> Entity {
    Column::new()
        .fluid_w(width)
        .min_height_px(height)
        .padding(12.0)
        .gap(8.0)
        .rounded(12.0)
        .bg(PANEL)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(parent))
}

/// Builds a colored rounded tile with a centered label (not spawned yet).
pub(super) fn tile_element(
    width: f32,
    height: f32,
    label: impl Into<String>,
    color: Color,
) -> Container {
    Container::new()
        .size_px(width, height)
        .rounded(8.0)
        .bg(color)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new(label).size(12.0).color(Color::WHITE))
}

/// Spawns a default 72x40 tile.
pub(super) fn tile(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    label: impl Into<String>,
    color: Color,
) -> Entity {
    tile_element(72.0, 40.0, label, color).spawn_into(cx.commands, Some(parent))
}

/// Spawns a tile with explicit logical size.
pub(super) fn tile_wh(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width: f32,
    height: f32,
    label: impl Into<String>,
    color: Color,
) -> Entity {
    tile_element(width, height, label, color).spawn_into(cx.commands, Some(parent))
}

/// Spawns the shared interactive foundation InkWell button.
pub(super) fn button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    crate::ui::neutral_button(cx, parent, text)
}

/// Spawns a muted caption label.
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
