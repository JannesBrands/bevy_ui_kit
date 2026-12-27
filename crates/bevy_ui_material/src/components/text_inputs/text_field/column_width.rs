//! Column-width stretch deferred decision for text fields: Flutter's
//! `_RenderDecoration` sizes to `constraints.maxWidth`, so a field in a
//! column fills the width (see the call site in `mod.rs`).

use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ecs::world::World;
use bevy::ui::{AlignSelf, FlexDirection, Node};

/// Queues the deferred stretch: at flush time, if `parent` is a column,
/// the root of the field gets `align_self: Stretch` (unless a host
/// override already landed). Rows and Node-less parents keep the hug
/// size on both axes.
pub(super) fn stretch_root_in_column(mut commands: Commands, root: Entity, parent: Entity) {
    commands.queue(move |world: &mut World| {
        let column = matches!(
            world.get::<Node>(parent).map(|node| node.flex_direction),
            Some(FlexDirection::Column | FlexDirection::ColumnReverse)
        );
        if column
            && let Some(mut node) = world.get_mut::<Node>(root)
            && node.align_self == AlignSelf::Auto
        {
            node.align_self = AlignSelf::Stretch;
        }
    });
}
