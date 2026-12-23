//! Shared layout and status helpers for the Material Actions samples.

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_foundation::{IntoUiElement, ParentElement, Styled};
use bevy_ui_material::core::events::Md3Toggled;

pub(super) use super::super::shared::{
    caption, column, observe_activate, row, section, status, update_status,
};
use crate::runtime::SampleContext;

/// Observes `Md3Toggled` on a toggle button and reports the new state.
pub(super) fn observe_toggled(
    cx: &mut SampleContext<'_, '_, '_>,
    entity: Entity,
    status: Entity,
    label: &'static str,
) {
    cx.commands.entity(entity).observe(
        move |event: On<Md3Toggled>, mut texts: Query<&mut Text>| {
            update_status(
                &mut texts,
                status,
                format!(
                    "{label}: {}",
                    if event.selected {
                        "selected"
                    } else {
                        "unselected"
                    }
                ),
            );
        },
    );
}
