//! Tab-stop parking for disabled controls.
//!
//! Material widgets spawn their interactive controls with a [`TabIndex`]
//! and a [`Md3FocusRing`], then add `InteractionDisabled` when they are
//! disabled. Bevy's tab navigation does not skip disabled entities, so a
//! disabled control would stay a dead tab stop (a disabled 24-hour time
//! picker contains 27 of them, issue #30).
//!
//! The two systems here keep the tab order in step with the disabled
//! marker. [`park_disabled_tab_stops_system`] removes the tab stop and the
//! focus ring from a newly disabled entity while remembering them in
//! [`Md3ParkedTabStop`], and [`restore_enabled_tab_stops_system`] puts them
//! back when the marker is removed. Widgets that manage their own tab stops
//! (toggles through `sync_tab_stop`) are unaffected: they already
//! removed the `TabIndex` before the parking system sees it, and re-add it
//! themselves.

#![allow(
    clippy::redundant_pub_crate,
    reason = "the tab-stop items are re-exported crate-wide through the private a11y module"
)]

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Added, Has};
use bevy::ecs::system::{Commands, Query};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::ui::InteractionDisabled;

use crate::core::a11y::Md3FocusRing;

/// Adds or removes the tab stop and the focus ring of a control that manages
/// them itself, for example a toggle or an action of a FAB menu.
///
/// `already_tabbable` lets the caller keep a focus ring that the focus system
/// is painting right now.
pub(crate) fn sync_tab_stop(
    commands: &mut Commands,
    entity: Entity,
    tabbable: bool,
    already_tabbable: bool,
) {
    if tabbable {
        if !already_tabbable {
            commands
                .entity(entity)
                .insert((TabIndex(0), Md3FocusRing::new()));
        }
    } else {
        commands.entity(entity).remove::<(TabIndex, Md3FocusRing)>();
    }
}

/// Tab stop and focus ring parked while their entity stays disabled.
///
/// Inserted by [`park_disabled_tab_stops_system`] on an entity that gained
/// `InteractionDisabled`; removed again when
/// [`restore_enabled_tab_stops_system`] hands the tab stop back.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Md3ParkedTabStop {
    /// The tab index the entity carried while enabled.
    index: Option<TabIndex>,
    /// Whether the entity carried a focus ring while enabled.
    focus_ring: bool,
}

/// Parks the tab stop and focus ring of entities that just became disabled.
///
/// A disabled control must leave the tab order (Material's disabled
/// semantics), so the [`TabIndex`] and [`Md3FocusRing`] are removed and
/// remembered for [`restore_enabled_tab_stops_system`].
pub(crate) fn park_disabled_tab_stops_system(
    mut commands: Commands,
    disabled: Query<(Entity, Option<&TabIndex>, Has<Md3FocusRing>), Added<InteractionDisabled>>,
) {
    for (entity, index, focus_ring) in &disabled {
        if index.is_none() && !focus_ring {
            continue;
        }
        let mut entity_commands = commands.entity(entity);
        entity_commands.insert(Md3ParkedTabStop {
            index: index.copied(),
            focus_ring,
        });
        entity_commands.remove::<TabIndex>();
        if focus_ring {
            entity_commands.remove::<Md3FocusRing>();
        }
    }
}

/// Restores the tab stop and focus ring when an entity is re-enabled.
///
/// Runs on the `RemovedComponents<InteractionDisabled>` stream so a control
/// whose disabled marker is dropped (picker re-enabled, date arrow back in
/// range, checkbox toggled on) rejoins the tab order exactly as it left it.
pub(crate) fn restore_enabled_tab_stops_system(
    mut commands: Commands,
    mut removed: RemovedComponents<InteractionDisabled>,
    parked: Query<&Md3ParkedTabStop>,
) {
    for entity in removed.read() {
        let Ok(park) = parked.get(entity) else {
            continue;
        };
        let mut entity_commands = commands.entity(entity);
        if let Some(index) = park.index {
            entity_commands.insert(index);
        }
        if park.focus_ring {
            entity_commands.insert(Md3FocusRing::new());
        }
        entity_commands.remove::<Md3ParkedTabStop>();
    }
}
