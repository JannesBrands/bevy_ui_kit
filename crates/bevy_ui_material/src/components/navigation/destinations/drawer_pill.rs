//! The modal/standard drawer selection pill spawn.
//!
//! Split out of `spawn.rs` for the file-size limit; the pill is the
//! scaled `NavigationIndicator` behind a drawer destination row.

use super::model::{Md3NavigationIndicator, Md3NavigationIndicatorStyle};
use super::spawn::Md3DestinationOverlay;
use crate::core::states::Md3Selected;
use crate::foundations::color::SemanticToken;
use crate::foundations::shape::ShapeSpec;
use crate::foundations::theme::ThemeBackgroundColor;
use bevy::color::Color;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::picking::Pickable;
use bevy::ui::{BackgroundColor, BorderRadius, Node, Overflow, PositionType, UiTransform, Val};

/// Spawns the selection pill behind one drawer destination row.
///
/// Flutter's `NavigationIndicator` paints the 336x56 stadium shape
/// centred in the tile, clipped to the tile bounds by the `InkWell`
/// constraints, scaled in X along the emphasized selection curve and
/// faded over 100 ms (`navigation_bar.dart:845-880`). The clip wrapper
/// spans the item's border box; the pill inside spans the tile width
/// at every scale, so its rounded ends stay inside the tile.
#[allow(
    clippy::too_many_arguments,
    reason = "spawn-time pill parameters mirror the destination options and settled paint state"
)]
pub(super) fn spawn_drawer_pill(
    content: &mut ChildSpawnerCommands<'_>,
    selected: bool,
    disabled: bool,
    indicator: SemanticToken,
    indicator_shape: Option<ShapeSpec>,
    radius_dp: f32,
    pill_background: Color,
) -> bevy::ecs::entity::Entity {
    let mut overlay_entity = bevy::ecs::entity::Entity::PLACEHOLDER;
    content
        .spawn((
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                overflow: Overflow::clip(),
                ..Default::default()
            },
        ))
        .with_children(|clip| {
            let mut pill = clip.spawn((
                Md3NavigationIndicator { selected },
                Md3NavigationIndicatorStyle {
                    token: indicator,
                    shape: indicator_shape,
                },
                Pickable::IGNORE,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    right: Val::Px(0.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    border_radius: BorderRadius::all(Val::Px(radius_dp)),
                    ..Default::default()
                },
                BackgroundColor(pill_background),
                UiTransform {
                    scale: bevy::math::Vec2::new(if selected { 1.0 } else { 0.0 }, 1.0),
                    ..UiTransform::IDENTITY
                },
            ));
            if selected {
                if !disabled {
                    pill.insert(ThemeBackgroundColor::new(indicator));
                }
                pill.insert(Md3Selected);
            }
            // The splash paint target rides inside the pill like the
            // bar/rail overlay node: Flutter's drawer `InkWell` splash
            // is clipped to the indicator stadium and originates at
            // the tap point (`navigation_drawer.dart:388-410`).
            pill.with_children(|pill_content| {
                overlay_entity = pill_content
                    .spawn((
                        Md3DestinationOverlay,
                        Pickable::IGNORE,
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(0.0),
                            right: Val::Px(0.0),
                            top: Val::Px(0.0),
                            bottom: Val::Px(0.0),
                            border_radius: BorderRadius::all(Val::Px(radius_dp)),
                            ..Default::default()
                        },
                        BackgroundColor(Color::NONE),
                    ))
                    .id();
            });
        });
    overlay_entity
}
