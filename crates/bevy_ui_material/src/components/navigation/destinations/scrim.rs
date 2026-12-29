//! Sync system for the scrims of modal navigation drawers and rails.

use super::animation::{Md3NavigationDrawerTransition, Md3NavigationSurfaceTransition};
use super::model::{
    Md3NavigationDrawerMarker, Md3NavigationDrawerScrimStyle, Md3NavigationDrawerVariant,
    Md3NavigationRailMarker, Md3NavigationRailMode, Md3NavigationScrim, Md3NavigationState,
    NAVIGATION_DRAWER_SCRIM_OPACITY, NAVIGATION_SCRIM_OPACITY,
};
use crate::foundations::state_layer::srgb_matched_alpha;
use crate::foundations::theme::Md3Theme;
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::picking::Pickable;
use bevy::ui::{BackgroundColor, Display, Node};

/// Shows or hides every navigation scrim according to its owner's state.
///
/// The scrim also follows the owning surface's reveal progress: Flutter
/// multiplies the scrim alpha with the drawer controller value
/// (`drawer.dart:693-698`), so the barrier darkens as the panel slides in
/// instead of appearing in one step.
pub(crate) fn sync_navigation_scrim_state_system(
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
    overlays: Query<(
        &Md3NavigationState,
        Has<Md3NavigationRailMarker>,
        Has<Md3NavigationDrawerMarker>,
        Option<&Md3NavigationRailMode>,
        Option<&Md3NavigationDrawerVariant>,
        Option<&Md3NavigationDrawerScrimStyle>,
    )>,
    rail_progress: Query<&Md3NavigationSurfaceTransition>,
    drawer_progress: Query<&Md3NavigationDrawerTransition>,
    mut scrims: Query<(
        Entity,
        &Md3NavigationScrim,
        &mut Node,
        &mut BackgroundColor,
        Option<&Pickable>,
    )>,
) {
    for (entity, scrim, mut node, mut background, pickable) in &mut scrims {
        let Ok((state, is_rail, is_drawer, rail_mode, drawer_variant, scrim_style)) =
            overlays.get(scrim.owner)
        else {
            // The owning surface was despawned (a host may remove an open
            // modal drawer or rail). The scrim is a sibling, so nothing
            // else would ever remove it: it would stay visible and keep
            // catching pointer input. Despawn it with its owner.
            commands.entity(entity).despawn();
            continue;
        };
        let modal = (is_rail && rail_mode.is_some_and(|mode| mode.is_modal()))
            || (is_drawer && drawer_variant.is_some_and(|variant| variant.is_modal()));
        let open = (is_rail && state.rail_expanded) || (is_drawer && state.drawer_open);
        let progress = if is_drawer {
            drawer_progress
                .get(scrim.owner)
                .map_or(if open { 1.0 } else { 0.0 }, |transition| {
                    transition.progress()
                })
        } else {
            rail_progress
                .get(scrim.owner)
                .map_or(if open { 1.0 } else { 0.0 }, |transition| {
                    transition.progress()
                })
        };
        // Like Flutter's modal barrier the scrim stays mounted and fades with
        // the panel progress in both directions (`drawer.dart:672-698`); it
        // is hidden only once the panel settle reaches zero while closed.
        let visible = modal && (progress > 0.0 || open);
        let display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        let alpha = if visible { progress } else { 0.0 };
        // WP-10 (N-23): an explicit drawer scrim *colour* is kept
        // verbatim. Otherwise the nominal alpha (configured or the
        // style-less fallback) is re-solved against the scheme surface
        // at every progress step, so Bevy's linear blend lands on
        // Flutter's sRGB composite of that nominal (`drawer.dart:757`).
        let fallback_alpha = if is_drawer {
            NAVIGATION_DRAWER_SCRIM_OPACITY
        } else {
            NAVIGATION_SCRIM_OPACITY
        };
        let explicit_color = scrim_style.and_then(|style| style.color);
        let color = explicit_color.map_or_else(
            || {
                let nominal_alpha = scrim_style.map_or(fallback_alpha, |style| style.alpha);
                let nominal = (nominal_alpha * alpha).clamp(0.0, 1.0);
                let backdrop = theme
                    .as_deref()
                    .map_or(Color::WHITE, |theme| theme.color_scheme().surface);
                Color::BLACK.with_alpha(srgb_matched_alpha(Color::BLACK, backdrop, nominal))
            },
            |base| {
                let style_alpha = scrim_style.map_or(fallback_alpha, |style| style.alpha);
                base.with_alpha(style_alpha * alpha)
            },
        );
        if background.0 != color {
            background.0 = color;
        }
        // A scrim that is only fading out must not swallow pointer input.
        let desired = if open {
            Pickable::default()
        } else {
            Pickable::IGNORE
        };
        if pickable != Some(&desired) {
            commands.entity(entity).insert(desired);
        }
    }
}
