//! Switch thumb paint resolvers (md-inputs WP-26-2 split from
//! `switch/mod.rs` for the line limit): the default thumb token per
//! interaction state and the thumb icon/colour at an animated
//! transition progress, mirroring Flutter's `_SwitchDefaultsM3`
//! resolvers and `_SwitchPainter` icon pick.

use super::super::common::{CLOSE_GLYPH, SWITCH_CHECK_GLYPH};
use crate::core::assets::Md3IconId;
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::state_layer::{StateLayerTokens, disabled_color, srgb_matched_alpha};
use bevy::color::{Alpha, Color, Mix};

/// Returns the glyph and icon id of a switch thumb at `checked`.
pub(in crate::components::selection) const fn switch_thumb_icon(
    checked: bool,
) -> (&'static str, Md3IconId) {
    if checked {
        (SWITCH_CHECK_GLYPH, Md3IconId::Check)
    } else {
        (CLOSE_GLYPH, Md3IconId::Close)
    }
}

/// Resolves the M3 thumb-icon colour for the current state.
///
/// `_SwitchConfigM3.iconColor` (`switch_defaults_m3.g.dart:158-188`):
/// selected uses `onPrimaryContainer`, unselected `surfaceContainerHighest`.
/// Disabled uses `onSurface` at 38 % when checked, and
/// `surfaceContainerHighest` at 38 % when unchecked.
pub(in crate::components::selection) fn switch_icon_color(
    scheme: &Md3ColorScheme,
    checked: bool,
    disabled: bool,
) -> Color {
    if disabled {
        if checked {
            disabled_color(scheme, StateLayerTokens::DISABLED_CONTENT)
        } else {
            let fg = scheme.color(SemanticToken::SurfaceContainerHighest);
            fg.with_alpha(srgb_matched_alpha(
                fg,
                scheme.surface,
                StateLayerTokens::DISABLED_CONTENT,
            ))
        }
    } else if checked {
        scheme.color(SemanticToken::OnPrimaryContainer)
    } else {
        scheme.color(SemanticToken::SurfaceContainerHighest)
    }
}

/// Resolves the M3 default thumb token for `checked` under the live
/// interaction (WP-26-2/MAT-16, `_SwitchDefaultsM3.thumbColor` in
/// `switch_defaults_m3.g.dart`).
///
/// The first matching branch wins:
///
/// * disabled: selected `surface`, unselected `onSurface` (both dimmed by the
///   caller's disabled branch),
/// * pressed/hovered/focused: selected `primaryContainer`, unselected
///   `onSurfaceVariant`,
/// * resting: selected `onPrimary`, unselected `outline`.
#[must_use]
pub(in crate::components::selection) const fn switch_default_thumb_token(
    checked: bool,
    interaction: Md3InteractionState,
) -> SemanticToken {
    let reacted = interaction.pressed || interaction.hovered || interaction.focused;
    if interaction.disabled {
        if checked {
            SemanticToken::Surface
        } else {
            SemanticToken::OnSurface
        }
    } else if checked {
        if reacted {
            SemanticToken::PrimaryContainer
        } else {
            SemanticToken::OnPrimary
        }
    } else if reacted {
        SemanticToken::OnSurfaceVariant
    } else {
        SemanticToken::Outline
    }
}

/// Returns the thumb icon at eased transition `progress` (WP-26-2):
/// Flutter's painter picks by the animated position, not the target
/// value (`final Icon? thumbIcon = currentValue < 0.5 ? inactiveIcon
/// : activeIcon`, `switch.dart` in `_SwitchPainter.paint`).
#[must_use]
pub(in crate::components::selection) const fn switch_thumb_icon_for_progress(
    progress: f32,
) -> (&'static str, Md3IconId) {
    switch_thumb_icon(progress >= 0.5)
}

/// Returns the thumb icon colour at eased transition `progress`:
/// Flutter lerps the inactive/active icon colours by the position
/// (`Color.lerp(inactiveIconColor, activeIconColor, currentValue)`,
/// `_SwitchPainter._paintThumbWith`).
pub(in crate::components::selection) fn switch_icon_color_at_progress(
    scheme: &Md3ColorScheme,
    progress: f32,
    disabled: bool,
) -> Color {
    switch_icon_color(scheme, false, disabled).mix(
        &switch_icon_color(scheme, true, disabled),
        progress.clamp(0.0, 1.0),
    )
}
