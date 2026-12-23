//! Keyboard focus-ring suppression sync for text fields.
//!
//! An outlined field whose focused outline differs from its resting
//! outline already signals keyboard focus with its 2 dp `primary`
//! border, so the shared keyboard focus ring must stand down: it would
//! cut through the floated label on the top border, and Flutter draws
//! no ring on text fields.
//!
//! The ring component itself stays attached. Focus mirroring, tab
//! stops, and disabled parking are untouched; only its paint is
//! suppressed through
//! [`Md3FocusRingSuppressed`](crate::core::a11y::Md3FocusRingSuppressed).
//!
//! Fields without a visible focus change of their own keep the ring:
//! filled, borderless, or undecorated fields, a themed focused border
//! identical to the enabled border, or a width-0 focused border.

use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Has, With};
use bevy::ecs::system::{Commands, Query, Res};

use crate::core::a11y::Md3FocusRingSuppressed;
use crate::foundations::state_property::Md3InputBorderThemeData;
use crate::foundations::theme::Md3Theme;

use super::decoration::focus_ring_suppressed;
use super::markers::Md3TextFieldShellStyle;
use super::text_state::Md3TextFieldState;

/// Syncs the ring-suppression marker of every spawned text field from
/// its resolved resting/focused borders.
///
/// The effective input-decoration theme resolves exactly like the
/// visual sync's (the standalone resource filled from the theme field),
/// so a runtime variant or theme change moves the marker in the same
/// frame the new border resolves. Writes happen only when the marker
/// state actually flips, so idle frames stay write-free.
pub(super) fn sync_text_field_focus_ring_system(
    theme: Option<Res<Md3Theme>>,
    input_border_theme: Option<Res<Md3InputBorderThemeData>>,
    mut fields: Query<
        (Entity, &Md3TextFieldState, Has<Md3FocusRingSuppressed>),
        With<Md3TextFieldShellStyle>,
    >,
    mut commands: Commands,
) {
    let theme_input_theme = theme
        .as_deref()
        .and_then(Md3Theme::effective_input_decoration_theme);
    let input_theme_data = match input_border_theme.as_deref() {
        Some(resource) => Some(resource.clone().filled_from_opt(theme_input_theme.as_ref())),
        None => theme_input_theme,
    };
    for (entity, state, suppressed) in &mut fields {
        let desired = focus_ring_suppressed(state, input_theme_data.as_ref());
        if desired && !suppressed {
            commands.entity(entity).insert(Md3FocusRingSuppressed);
        } else if !desired && suppressed {
            commands.entity(entity).remove::<Md3FocusRingSuppressed>();
        }
    }
}
