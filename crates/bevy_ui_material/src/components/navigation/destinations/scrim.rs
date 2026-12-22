//! Sync system for the scrims of modal navigation drawers and rails.

use super::animation::{Md3NavigationDrawerTransition, Md3NavigationSurfaceTransition};
use super::model::{
    Md3NavigationDrawerMarker, Md3NavigationDrawerScrimStyle, Md3NavigationDrawerVariant,
    Md3NavigationRailMarker, Md3NavigationRailMode, Md3NavigationScrim, Md3NavigationState,
    NAVIGATION_DRAWER_SCRIM_OPACITY, NAVIGATION_SCRIM_OPACITY,
};
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, Query};
use bevy::picking::Pickable;
use bevy::ui::{BackgroundColor, Display, Node};

/// Shows or hides every navigation scrim according to its owner's state.
///
/// The scrim also follows the owning surface's reveal progress: Flutter
/// multiplies the scrim alpha with the drawer controller value
/// (`drawer.dart:693-698`), so the barrier darkens as the panel slides in
/// instead of appearing in one step.
pub(crate) fn sync_navigation_scrim_state_system(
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
        // WP-10 (N-23): configured drawer scrim colour/alpha when set.
        // Style-less drawers default to `Colors.black54` (md-nav
        // WP-21-1, NAV-02); style-less modal rails keep the M3 token.
        let fallback_alpha = if is_drawer {
            NAVIGATION_DRAWER_SCRIM_OPACITY
        } else {
            NAVIGATION_SCRIM_OPACITY
        };
        let (base_rgb, base_alpha) =
            scrim_style.map_or(((0.0, 0.0, 0.0), fallback_alpha), |style| {
                let srgb = style.color.unwrap_or(Color::BLACK).to_srgba();
                ((srgb.red, srgb.green, srgb.blue), style.alpha)
            });
        let color = Color::srgba(base_rgb.0, base_rgb.1, base_rgb.2, base_alpha * alpha);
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
