//! Runtime `enabled` derivation of text fields: disabled markers,
//! interaction flag, and tab stop (split out of `visual_sync` for the
//! file-size limit).

use bevy::ecs::change_detection::{DetectChangesMut, Mut};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{Has, Or, With};
use bevy::ecs::system::{Commands, Local, Query};
use bevy::ui::widget::Text;
use bevy::ui::{InteractionDisabled, Node};

use crate::components::selection::sliders_menus::Md3DropdownFieldOwner;
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;

use super::markers::{Md3TextFieldPrefixSlot, Md3TextFieldPrefixText, Md3TextFieldSuffixText};
use super::text_state::Md3TextFieldState;
use super::visual_sync::visit_descendants;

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
                .remove::<bevy::input_focus::tab_navigation::TabIndex>();
        }
    } else {
        if has_disabled_marker {
            commands
                .entity(entity)
                .remove::<(Md3Disabled, InteractionDisabled)>();
        }
        if !has_tab_stop {
            commands
                .entity(entity)
                .insert(bevy::input_focus::tab_navigation::TabIndex(0));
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

/// Keeps prefix/suffix affix visibility in step with the float state
/// (WP-4/T5): affixes show without a label, while focused, or once
/// the label floats (`input_decorator.dart:2406-2536`).
pub(super) fn sync_text_field_affixes_system(
    mut fields: Query<
        (
            Entity,
            &Md3TextFieldState,
            &Children,
            Has<Md3DropdownFieldOwner>,
        ),
        bevy::ecs::query::Changed<Md3TextFieldState>,
    >,
    children: Query<&Children>,
    mut affixes: Query<
        (
            &mut Node,
            Option<&Text>,
            Option<&crate::core::assets::Md3ButtonIcon>,
            Has<Md3TextFieldPrefixSlot>,
        ),
        Or<(With<Md3TextFieldPrefixText>, With<Md3TextFieldSuffixText>)>,
    >,
    mut stack: Local<Vec<Entity>>,
) {
    for (entity, state, _children, dropdown_owned) in &mut fields {
        // md-inputs WP-28-1/MAT-24: entity slots and string affixes
        // alike hide with the decoration.
        let visible = state.decoration_enabled && super::decoration::affix_visible(state);
        visit_descendants(entity, &children, &mut stack, |child| {
            if let Ok((mut node, text, icon, is_prefix_slot)) = affixes.get_mut(child) {
                // Icon affixes with an empty glyph (cleared by a host
                // selection write-back) stay hidden even when focused.
                // Entity slots without a `Text` glyph are host content
                // and stay visible (MAT-24 slot pattern).
                let icon_cleared = icon.is_some() && text.is_some_and(|text| text.0.is_empty());
                // Builder prefix/suffix icons always show with the
                // decoration (Flutter builds them unconditionally);
                // affix text, host entity slots, and a dropdown
                // trigger's dynamic prefix icon follow the float
                // state (the dropdown hides its slot until an entry
                // with an icon is selected).
                let shown = if icon.is_some() && !is_prefix_slot && !dropdown_owned {
                    state.decoration_enabled
                } else {
                    visible
                };
                let display = if shown && !icon_cleared {
                    bevy::ui::Display::Flex
                } else {
                    bevy::ui::Display::None
                };
                if node.display != display {
                    node.display = display;
                }
            }
        });
    }
}
