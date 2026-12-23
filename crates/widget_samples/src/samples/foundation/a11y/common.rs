//! Shared helpers for the Accessibility foundation samples.

use bevy::a11y::AccessibilityRequested;
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

pub(super) use super::super::shared::{
    MUTED, PANEL, PANEL_LIGHT, TEXT, accessible_button as button, caption, set_text,
};
use crate::runtime::SampleContext;
use crate::ui::Fluid;

pub(super) const ACCENT: Color = Color::srgb(0.26, 0.45, 0.86);
pub(super) const ACCENT2: Color = Color::srgb(0.82, 0.48, 0.30);
pub(super) const ACCENT3: Color = Color::srgb(0.30, 0.68, 0.48);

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
