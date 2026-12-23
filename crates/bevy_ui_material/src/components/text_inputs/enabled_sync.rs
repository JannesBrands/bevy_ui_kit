//! Runtime `enabled` derivation of text fields: disabled markers,
//! interaction flag, and tab stop (split out of `visual_sync` for the
//! file-size limit).

use bevy::ecs::change_detection::{DetectChangesMut, Mut};
use bevy::ecs::entity::Entity;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query};
use bevy::ui::InteractionDisabled;

use crate::core::a11y::Md3FocusRing;
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;

use super::text_state::Md3TextFieldState;

/// Derives the disabled markers and tab stop of one text field from its
/// runtime `enabled` flag.
///
/// Single runtime source of truth: [`Md3TextFieldState::enabled`] (the
/// builder flag is baked into it at spawn). The [`Md3Disabled`] marker,
/// Bevy's `InteractionDisabled`, the interaction state's `disabled`
/// flag, and the tab stop are derived output.
///
/// The tab index a re-enabled field regains is the default `0` (a
/// custom spawn index is not retained across a disable cycle). Every
/// write is guarded on the current marker/tab presence, so repeated
/// runs are idempotent.
pub(super) fn sync_text_field_enabled_markers(
    commands: &mut Commands,
    entity: Entity,
    enabled: bool,
    has_disabled_marker: bool,
    has_tab_stop: bool,
    interaction: Option<&mut Mut<'_, Md3InteractionState>>,
) {
    let disabled = !enabled;
    if disabled {
        if !has_disabled_marker {
            commands
                .entity(entity)
                .insert((Md3Disabled, InteractionDisabled));
        }
        if has_tab_stop {
            commands
                .entity(entity)
                .remove::<(bevy::input_focus::tab_navigation::TabIndex, Md3FocusRing)>();
        }
    } else {
        if has_disabled_marker {
            commands
                .entity(entity)
                .remove::<(Md3Disabled, InteractionDisabled)>();
        }
        if !has_tab_stop {
            commands.entity(entity).insert((
                bevy::input_focus::tab_navigation::TabIndex(0),
                Md3FocusRing::new(),
            ));
        }
    }
    if let Some(interaction) = interaction {
        interaction
            .reborrow()
            .map_unchanged(|interaction| &mut interaction.disabled)
            .set_if_neq(disabled);
    }
}

/// Refreshes every text field's derived disabled markers from its
/// runtime `enabled` flag.
///
/// Registered ahead of the keyboard/clear/native input paths in the
/// plugin chain, so a runtime `enabled` flip blocks (or re-allows)
/// input in the same frame it lands; the full visual sync below
/// re-derives the same markers idempotently for standalone use.
pub(super) fn sync_text_field_enabled_system(
    mut fields: Query<
        (
            Entity,
            &Md3TextFieldState,
            Option<&Md3Disabled>,
            Option<&mut Md3InteractionState>,
        ),
        With<Md3TextFieldState>,
    >,
    tabs: Query<(), With<bevy::input_focus::tab_navigation::TabIndex>>,
    mut commands: Commands,
) {
    for (entity, state, disabled_marker, mut interaction) in &mut fields {
        sync_text_field_enabled_markers(
            &mut commands,
            entity,
            state.enabled,
            disabled_marker.is_some(),
            tabs.contains(entity),
            interaction.as_mut(),
        );
    }
}
