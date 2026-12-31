//! Bar/rail/drawer destination pill overlays: Flutter's `InkResponse`
//! highlight colours resolved per interaction state and painted on each
//! pill's overlay node at the sRGB blend result over the pill colour
//! (drawer rows paint only through the splash stack; their flat
//! highlights are transparent).

use super::model::{Md3NavigationIndicatorStyle, Md3NavigationItem};
use super::spawn::{
    Md3DestinationLayout, Md3DestinationOverlay, Md3DestinationOverlayKind,
    Md3DestinationOverlayStyle,
};
use crate::core::a11y::Md3FocusRingPolicy;
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::effects::Md3RippleState;
use crate::effects::highlights::Md3StackedHighlights;
use crate::effects::ripple::Md3RipplePaintTarget;
use crate::foundations::color::SemanticToken;
use crate::foundations::state_layer::{srgb_blended_color, srgb_matched_color_to};
use crate::foundations::state_property::Md3StateProperty;
use crate::foundations::theme::{Md3SchemeCache, Md3Theme, resolve_scheme};
use bevy::color::{Alpha as _, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{Has, With};
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::ui::{BackgroundColor, InteractionDisabled};

/// Resolves one bar/rail destination overlay colour against the
/// interaction state, as Flutter's `InkResponse` highlights do.
///
/// Returns the opaque foreground plus its nominal (sRGB) alpha: the
/// caller re-solves it against the pill colour. Priority is the crate's
/// single-layer order (pressed > hovered > focused); Flutter paints
/// stacked highlights, but the parity-relevant states arrive one at a
/// time (mouse hover, then a touch tap whose splash has faded).
///
/// Bar: `_IndicatorInkWell` passes only `overlayColor`
/// (`navigation_bar.dart:621-653`, `highlightColor: Colors.transparent`),
/// so a themed `overlayColor` resolved for the pressed/hovered/focused
/// channel wins (`ink_well.dart:1422-1432`); otherwise hover/focus fall
/// back to `ThemeData.hoverColor`/`focusColor` (black at 4 %/12 % in
/// light, white in dark, `theme_data.dart:561-562`), and the press
/// paint is the theme splash (`0x66C8C8C8` light / `0x40CCCCCC` dark,
/// `theme_data.dart:596`) — the bar's pressed highlight itself is
/// transparent.
///
/// Rail: `_RailDestination` passes explicit colours
/// (`navigation_rail.dart:968-996`): hover is `primary` at 4 % and the
/// splash `primary` at 12 %, each becoming the plain `primary` colour
/// when the scheme primary is itself translucent; focus falls back to
/// the theme focus colour as above.
fn destination_overlay_spec(
    kind: Md3DestinationOverlayKind,
    overlay_color: Option<Md3StateProperty<Color>>,
    state: Md3InteractionState,
    scheme: &crate::foundations::color::Md3ColorScheme,
) -> Option<(Color, f32)> {
    if state.disabled {
        return None;
    }
    if state.pressed || state.dragged {
        let channel = Md3InteractionState {
            pressed: state.pressed,
            dragged: state.dragged,
            ..Md3InteractionState::default()
        };
        if let Some(spec) = resolve_overlay_property(overlay_color, channel) {
            return Some(spec);
        }
        return Some(match kind {
            Md3DestinationOverlayKind::Bar => {
                if scheme.is_dark {
                    (Color::srgb_u8(0xCC, 0xCC, 0xCC), 64.0 / 255.0)
                } else {
                    (Color::srgb_u8(0xC8, 0xC8, 0xC8), 102.0 / 255.0)
                }
            }
            _ => primary_overlay(scheme.primary, 0.12),
        });
    }
    if state.hovered {
        let channel = Md3InteractionState {
            hovered: true,
            ..Md3InteractionState::default()
        };
        if let Some(spec) = resolve_overlay_property(overlay_color, channel) {
            return Some(spec);
        }
        return Some(match kind {
            Md3DestinationOverlayKind::Bar => (theme_overlay_base(scheme.is_dark), 0.04),
            _ => primary_overlay(scheme.primary, 0.04),
        });
    }
    if state.focused {
        let channel = Md3InteractionState {
            focused: true,
            ..Md3InteractionState::default()
        };
        if let Some(spec) = resolve_overlay_property(overlay_color, channel) {
            return Some(spec);
        }
        return Some((theme_overlay_base(scheme.is_dark), 0.12));
    }
    None
}

/// The opaque foreground of a resolved `overlayColor` entry plus its own
/// alpha as the nominal blend (`Color.withOpacity` semantics,
/// `ink_well.dart:1428-1432`).
fn resolve_overlay_property(
    overlay_color: Option<Md3StateProperty<Color>>,
    channel: Md3InteractionState,
) -> Option<(Color, f32)> {
    let color = overlay_color.and_then(|property| property.resolve(channel).copied())?;
    Some((color.with_alpha(1.0), color.alpha()))
}

/// `ThemeData` hover/focus foreground: black in light, white in dark
/// (`theme_data.dart:561-562`).
const fn theme_overlay_base(is_dark: bool) -> Color {
    if is_dark { Color::WHITE } else { Color::BLACK }
}

/// Rail overlay from `primary`: the plain colour at `nominal`, unless
/// the scheme primary carries its own alpha, in which case Flutter uses
/// it as-is (`navigation_rail.dart:969-975`).
fn primary_overlay(primary: Color, nominal: f32) -> (Color, f32) {
    let alpha = primary.alpha();
    if alpha < 1.0 {
        (primary.with_alpha(1.0), alpha)
    } else {
        (primary, nominal)
    }
}

/// Paints the Flutter hover/focus/press overlay of bar and rail
/// destinations on each pill's overlay node.
///
/// Each spec from [`destination_overlay_spec`] is painted at Flutter's
/// sRGB result over the pill colour (`secondaryContainer` by default):
/// [`srgb_matched_color_to`] solves the foreground alpha against that
/// backdrop for the opaque target blend. The overlay node spans the
/// full indicator rect, so the same translucent paint also covers the
/// ring around a still-scaling pill; solving against the pill colour
/// keeps that ring within a byte of Flutter's blend over the bar/rail
/// surface at these alphas. Writes land only on a difference, so a
/// settled hover stays idle-quiet.
pub(crate) fn sync_navigation_destination_overlay_system(
    theme: Option<Res<Md3Theme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    policy: Option<Res<Md3FocusRingPolicy>>,
    items: Query<
        (
            Entity,
            Option<&Md3InteractionState>,
            Has<InteractionDisabled>,
            Has<Md3Disabled>,
            Has<Md3RippleState>,
            &Md3DestinationOverlayStyle,
        ),
        With<Md3NavigationItem>,
    >,
    parents: Query<&ChildOf>,
    indicator_styles: Query<&Md3NavigationIndicatorStyle>,
    mut overlays: Query<(Entity, &mut BackgroundColor), With<Md3DestinationOverlay>>,
) {
    let Some(theme) = theme else {
        return;
    };
    let scheme = resolve_scheme(&theme, scheme_cache.as_deref_mut());
    // Pointer-acquired focus paints no focused layer (Flutter's touch
    // highlight mode), matching the item state-layer sync.
    let pointer_focus = policy.as_deref().is_some_and(|policy| policy.pointer_focus);
    let mut specs: std::collections::HashMap<Entity, Option<(Color, f32)>> =
        std::collections::HashMap::new();
    for (entity, interaction, interaction_disabled, disabled, has_ripple, style) in &items {
        if style.kind == Md3DestinationOverlayKind::Drawer {
            continue;
        }
        let spec = if interaction_disabled || disabled {
            None
        } else {
            interaction.and_then(|state| {
                let mut state = *state;
                if pointer_focus {
                    state.focused = false;
                }
                // Destinations carrying the ripple runtime paint their
                // pressed channel through the splash/highlight stack
                // (the bar's disc is the theme splash over a transparent
                // pressed highlight, the rail's is primary at 12 % over
                // the plain pressed grey), so this flat paint resolves
                // hover/focus only for them.
                if has_ripple {
                    state.pressed = false;
                    state.dragged = false;
                }
                destination_overlay_spec(style.kind, style.overlay_color, state, &scheme)
            })
        };
        specs.insert(entity, spec);
    }
    if specs.is_empty() {
        return;
    }
    for (entity, mut background) in &mut overlays {
        // Overlay node -> pill -> item (the spawn nesting).
        let Some(pill) = parents.get(entity).ok().map(ChildOf::parent) else {
            continue;
        };
        let Some(item) = parents.get(pill).ok().map(ChildOf::parent) else {
            continue;
        };
        let Some(spec) = specs.get(&item) else {
            continue;
        };
        let desired = match spec {
            None => Color::NONE,
            Some((foreground, nominal)) => {
                let backdrop = indicator_styles
                    .get(pill)
                    .map_or(scheme.secondary_container, |style| {
                        scheme.color(style.token)
                    });
                let target = srgb_blended_color(*foreground, backdrop, *nominal);
                srgb_matched_color_to(*foreground, backdrop, target, *nominal)
            }
        };
        if background.0 != desired {
            background.0 = desired;
        }
    }
}

/// Attaches Flutter's `_IndicatorInkWell` splash runtime to one
/// bar/rail/drawer destination (`navigation_bar.dart:624-666`,
/// `navigation_rail.dart:976-1055`, `navigation_drawer.dart:388-410`): a
/// contained ink response clipped (via `rectCallback`) to the indicator
/// rect, painted through the ripple material on the overlay node. The
/// hover/focus highlights stay with the sync above (which resolves the
/// themed `overlayColor` per frame; drawer rows skip that flat paint
/// entirely, matching their transparent `highlightColor`); this stack
/// paints only what that sync must not: the bar's and drawer's disc is
/// the theme splash over a transparent pressed highlight
/// (`highlightColor: Colors.transparent`), while the rail's disc is
/// `primary` at 12 % over the plain pressed highlight grey the rail
/// inherits (`navigation_rail.dart:968-996`).
#[allow(
    clippy::too_many_arguments,
    reason = "spawn-time attach mirrors the destination spawn inputs"
)]
pub(super) fn attach_destination_splash(
    commands: &mut Commands,
    owner: Entity,
    layout: Md3DestinationLayout,
    overlay: Entity,
    radius_dp: f32,
    overlay_color: Option<Md3StateProperty<Color>>,
    primary: Color,
) {
    let stacked = match layout {
        // Drawer rows share the bar's paint (`navigation_drawer.dart:388-410`):
        // `highlightColor: Colors.transparent` with no `overlayColor`, so
        // the disc is the theme splash over a transparent pressed
        // highlight, clipped to the indicator stadium.
        Md3DestinationLayout::Bar | Md3DestinationLayout::Drawer => {
            let mut stacked = Md3StackedHighlights::default()
                .with_hover_alpha(0.0)
                .with_focus_alpha(0.0)
                .with_pressed_alpha(0.0)
                .with_splash_from_theme_ink(true);
            // A themed `overlayColor` resolves the disc colour at the
            // press (`ink_well.dart:1093-1096`); the property colours
            // are host constants, so resolving the pressed channel at
            // spawn is exact.
            if let Some(color) = overlay_color.as_ref().and_then(|property| {
                property
                    .resolve(Md3InteractionState {
                        pressed: true,
                        ..Md3InteractionState::default()
                    })
                    .copied()
            }) {
                stacked = stacked
                    .with_splash_tint(color)
                    .with_splash_alpha(color.alpha())
                    .with_splash_from_theme_ink(false);
            }
            stacked
        }
        Md3DestinationLayout::RailCollapsed | Md3DestinationLayout::RailExpanded => {
            // `primary` becomes the plain colour at the nominal 12 %
            // splash alpha when the scheme primary is opaque, and is
            // used as-is when it carries its own alpha
            // (`navigation_rail.dart:969-975`).
            let primary_alpha = primary.alpha();
            let splash_alpha = if primary_alpha < 1.0 {
                primary_alpha
            } else {
                0.12
            };
            Md3StackedHighlights::default()
                .with_hover_alpha(0.0)
                .with_focus_alpha(0.0)
                .with_pressed_plain_highlight(true)
                .with_splash_token(SemanticToken::Primary)
                .with_splash_alpha(splash_alpha)
        }
    };
    let ripple = Md3RippleState {
        base_token: SemanticToken::Surface,
        base_alpha: 0.0,
        state_layer_token: SemanticToken::OnSurface,
        ..Md3RippleState::new(SemanticToken::Surface)
    }
    .with_corner_radii_array([radius_dp; 4]);
    commands
        .entity(owner)
        .insert((ripple, stacked, Md3RipplePaintTarget(overlay)));
}
