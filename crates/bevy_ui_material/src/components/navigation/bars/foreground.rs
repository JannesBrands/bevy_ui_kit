//! Foreground-role application shared by app bars and toolbars.

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::Commands;
use bevy::ecs::world::World;
use bevy::text::TextColor;
use bevy::ui::widget::Text;

use crate::components::actions::IconButton;
use crate::components::communication::Md3TooltipSurface;
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::ThemeTextColor;

/// Queues [`apply_foreground_role`] for every entity in `entities`.
///
/// Extracted from the three identical `commands.queue` blocks in the app-bar
/// leading/trailing icon themes and the toolbar content role.
///
/// `stamp_button_color` additionally writes the role into an
/// [`IconButton`] spec's explicit `color` slot: the button content sync
/// repaints glyphs from the spec on its first frames, so a one-shot
/// text-colour write alone would be overwritten by the variant
/// foreground. The app-bar slots stamp (Flutter's `IconTheme` wraps the
/// leading/actions buttons); the toolbar keeps its one-shot behaviour.
pub(super) fn queue_foreground_role(
    commands: &mut Commands,
    entities: &[Entity],
    token: SemanticToken,
    color: Color,
    stamp_button_color: bool,
) {
    for &entity in entities {
        commands.queue(move |world: &mut World| {
            apply_foreground_role(world, entity, token, color, stamp_button_color);
        });
    }
}

/// Applies a foreground role to every text node of `entity`'s subtree.
///
/// Toolbar items and app-bar actions are arbitrary entity trees (typically
/// `Md3IconButton`s), so a style has to walk the descendants instead of relying
/// on inheritance. Both the resolved [`TextColor`] and the [`ThemeTextColor`]
/// binding are written, which keeps later theme changes on the same role.
///
/// Tooltip subtrees are exempt (B-22-04): a bubble under a vibrant toolbar
/// item keeps its own `InverseSurface`/`InverseOnSurface` pairing instead of
/// being repainted with the toolbar foreground (`OnPrimaryContainer` on
/// `InverseSurface` was unreadable). The [`Md3TooltipSurface`] holder marks
/// the painted bubble subtree spawned by action tooltips and
/// [`Md3Tooltip`](crate::components::communication::Md3Tooltip) alike, so the
/// walk stops there without touching the holder or its descendants.
fn apply_foreground_role(
    world: &mut World,
    entity: Entity,
    token: SemanticToken,
    color: Color,
    stamp_button_color: bool,
) {
    if world.get::<Md3TooltipSurface>(entity).is_some() {
        return;
    }
    if stamp_button_color && let Some(mut button) = world.get_mut::<IconButton>(entity) {
        button.color = Some(color);
    }
    if world.get::<Text>(entity).is_some() {
        if let Some(mut text_color) = world.get_mut::<TextColor>(entity) {
            text_color.0 = color;
        }
        if world.get::<ThemeTextColor>(entity).is_some() {
            if let Some(mut theme_color) = world.get_mut::<ThemeTextColor>(entity) {
                theme_color.0 = token;
            }
        } else {
            world.entity_mut(entity).insert(ThemeTextColor::new(token));
        }
    }

    let children: Vec<Entity> = world
        .get::<Children>(entity)
        .map_or_else(Vec::new, |children| children.iter().copied().collect());
    for child in children {
        apply_foreground_role(world, child, token, color, stamp_button_color);
    }
}
