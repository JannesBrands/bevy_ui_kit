//! Icon-button activation observers: the toggle flip (via the shared
//! toggle-apply helper in `common`) and the `selectedIcon` glyph swap.

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::prelude::Text;
use bevy::text::TextFont;

use crate::core::assets::{Md3ButtonIcon, Md3IconId};
use crate::core::events::{Activate, Md3Toggled};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::foundations::theme::Md3Theme;

use super::common::{ToggleButtonVisuals, apply_toggle_button_visuals};
use super::icon_button::{IconButton, Md3IconButton};
use super::surface::{Md3ActionPaintedSurface, refresh_action_icon_glyph};

/// Entity-scoped observer that flips a toggle icon button.
///
/// All visual work is delegated to the shared
/// [`apply_toggle_button_visuals`] helper (the same code path the
/// common-button observer and both `Changed` sync systems use); icon
/// buttons differ only in their parameters — no explicit container colour,
/// no hover-elevation binding.
pub(super) fn on_icon_button_activate(
    activate: On<Activate>,
    theme: Res<Md3Theme>,
    mut buttons: Query<(
        &mut IconButton,
        &mut Md3InteractionState,
        Option<&Md3Disabled>,
    )>,
    mut visuals: ToggleButtonVisuals,
    mut commands: Commands,
) {
    let entity = activate.entity;
    let Ok((mut button, mut interaction, disabled)) = buttons.get_mut(entity) else {
        return;
    };
    if disabled.is_some() || button.disabled || !button.toggle_state.is_toggleable() {
        return;
    }
    // See the common-button observer: the blend's fallback palette is the
    // one visible before the flip.
    let previous_colors = button.colors();
    button.toggle_state = button.toggle_state.toggled();
    interaction.selected = button.toggle_state.is_selected();
    let selected = button.toggle_state.is_selected();
    let colors = button.colors();
    // Style per-state colours on the live post-flip state (WP-24-6/B01).
    let flip_state = *interaction;
    let container_color = button.style.background_for(flip_state);
    let content_color = button
        .color
        .or_else(|| button.style.foreground_for(flip_state));
    apply_toggle_button_visuals(
        &mut visuals,
        &mut commands,
        &theme,
        entity,
        selected,
        button.disabled,
        colors,
        previous_colors,
        container_color,
        content_color,
        button.color.or(button.style.icon_color),
        &button.style,
        button.child,
        None,
        false,
    );
    commands.trigger(Md3Toggled { entity, selected });
}

/// Swaps the glyph of an icon toggle to its `selected_icon`, if configured.
///
/// The swap also flips the Material Symbols `FILL` variation: Flutter's
/// `selectedIcon` codepoints are the filled designs, so the selected glyph
/// paints solid (its cut-outs show the container) instead of as an outline
/// with a stroked interior mark.
pub(super) fn on_icon_button_selected_icon(
    toggled: On<Md3Toggled>,
    buttons: Query<&IconButton>,
    painteds: Query<&Md3ActionPaintedSurface>,
    children: Query<&Children>,
    mut glyphs: Query<(&mut Md3ButtonIcon, &mut Text, &mut TextFont)>,
) {
    let Ok(button) = buttons.get(toggled.entity) else {
        return;
    };
    let Some(selected_icon) = button.selected_icon.as_ref() else {
        return;
    };
    let icon = if button.toggle_state.is_selected() {
        selected_icon
    } else {
        &button.icon
    };
    // The glyph is a child of the painted surface, not of the root.
    let painted = painteds
        .get(toggled.entity)
        .map_or(toggled.entity, |marker| marker.painted);
    let Some(children) = children.get(painted).ok() else {
        return;
    };
    for child in children {
        if let Ok((mut marker, mut text, mut font)) = glyphs.get_mut(*child) {
            refresh_action_icon_glyph(
                &mut marker,
                &mut text,
                Some(&mut font),
                icon,
                button.shows_filled_selected_icon(),
            );
            return;
        }
    }
}

/// Spawns a standard icon button.
#[must_use]
pub fn md_icon_button(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    icon: Md3IconId,
) -> Entity {
    Md3IconButton::new(icon).spawn(commands, parent, theme)
}
