//! Segmented-button surface paint helpers shared by spawn and repaint
//! (WP-30-1/B30 disabled transition stop + WP-29 surface restyle).

use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::prelude::{BackgroundColor, Color, TextColor};
use bevy::text::Justify;

use crate::components::actions::buttons::ActionColors;
use crate::effects::ripple::Md3RippleState;
use crate::effects::state_layer::Md3ActionPaletteTransition;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::state_layer::{DISABLED_CONTENT_OPACITY, disabled_color};
use crate::foundations::theme::{ThemeBackgroundColor, ThemeIconColor, ThemeTextColor};

/// Label justification for a segment state: start-aligned inside the
/// icon row's flexible label box, centred when label-only
/// (`segmented_button.dart:584-607`).
pub(super) const fn segmented_label_justify(slot_shown: bool, rtl: bool) -> Justify {
    if slot_shown {
        if rtl { Justify::Right } else { Justify::Left }
    } else {
        Justify::Center
    }
}

/// Label-box compensation reclaiming the width Flutter wraps in: the
/// full child width, where the kit's interior segment trails it by the
/// pill outline share `2/len` plus this segment's divider halves (both
/// paint over Flutter's child boxes, `segmented_button.dart:1119-1125`).
/// Spawn splits it across the label's horizontal margins so centred
/// and start-aligned rows keep Flutter's positions.
pub(super) fn segmented_label_wrap_compensation(
    vertical: bool,
    first: bool,
    last: bool,
    len: usize,
) -> f32 {
    if vertical {
        return 0.0;
    }
    let outline_share = 2.0 / crate::usize_to_f32(len.max(1));
    let divider_halves = f32::mul_add(
        f32::from(u8::from(!last)),
        0.5,
        f32::from(u8::from(!first)) * 0.5,
    );
    outline_share + divider_halves
}

/// Applies the selected or unselected background to a segment surface.
///
/// Borders belong to the group outline and the segment dividers, never to the
/// selection state, so this helper only touches the fill. Disabled surfaces
/// are fully transparent (`segmented_button.dart:1201-1209`).
pub(super) fn restyle_segment_surface(
    commands: &mut Commands<'_, '_>,
    surface: Entity,
    colors: ActionColors,
    disabled: bool,
    _disabled_tint: Color,
) -> Entity {
    if disabled {
        commands.entity(surface).remove::<ThemeBackgroundColor>();
        // The framework disabled background is `null` for every segment.
        commands
            .entity(surface)
            .insert(BackgroundColor(Color::NONE));
        return surface;
    }
    if let Some(token) = colors.container {
        commands
            .entity(surface)
            .insert(ThemeBackgroundColor::new(token));
    } else {
        commands.entity(surface).remove::<ThemeBackgroundColor>();
        commands
            .entity(surface)
            .insert(BackgroundColor(Color::NONE));
    }
    surface
}

/// Repaints one effectively disabled segment: stops any running palette
/// transition (WP-30-1/B30) and writes the disabled transparent fill,
/// 38 % content tint, and disabled ripple roles directly.
pub(super) fn paint_disabled_segment(
    commands: &mut Commands<'_, '_>,
    scheme: &Md3ColorScheme,
    child: Entity,
    surface: Entity,
    label_entity: Option<Entity>,
    leading_entity: Option<Entity>,
    ripple: Option<&mut Md3RippleState>,
) {
    commands
        .entity(child)
        .remove::<Md3ActionPaletteTransition>();
    let disabled_content = disabled_color(scheme, DISABLED_CONTENT_OPACITY);
    commands
        .entity(surface)
        .remove::<(ThemeBackgroundColor, ThemeTextColor, ThemeIconColor)>();
    commands
        .entity(surface)
        .insert((BackgroundColor(Color::NONE), TextColor(disabled_content)));
    for extra in [label_entity, leading_entity].into_iter().flatten() {
        commands
            .entity(extra)
            .remove::<(ThemeTextColor, ThemeIconColor)>()
            .insert(TextColor(disabled_content));
    }
    if let Some(ripple) = ripple {
        ripple.base_token = SemanticToken::OnSurface;
        ripple.base_alpha = 0.0;
        ripple.state_layer_token = SemanticToken::OnSurface;
    }
}
