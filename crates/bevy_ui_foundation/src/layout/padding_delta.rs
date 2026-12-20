//! Wrapper-layer composition for mixed percentage and pixel padding.
//!
//! A single `bevy_ui` [`Node`] carries one [`Val`] per padding edge, so a
//! dp inset (safe-area term or display-feature sub-screen offset) cannot be
//! fused with an authored `Percent`/`Auto` basis without dropping one of the
//! two terms. Flutter composes a `Padding` wrapper around the child so both
//! apply. This module keeps the authored basis on the owner node verbatim and
//! expresses only the positive dp addition on a synthetic flex child layer
//! (the "wrapper delta node"): the owner's non-pixel padding places the layer
//! in the content box, and the layer's pixel padding insets the children by
//! the addition. Pixel author bases keep the existing direct sum on the owner
//! and need no layer (ADAPT-30, ADAPT-12).
//!
//! The layer is created, updated, and unwrapped by
//! [`sync_padding_delta_layer`]; [`cleanup_padding_delta_layers`] unwraps it
//! when the owning component disappears while the entity stays alive.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::{Commands, Query};
use bevy::picking::Pickable;
use bevy::ui::{AlignSelf, GridPlacement, JustifySelf, Node, PositionType, UiRect, Val};

/// Which subsystem requested a [`PaddingDeltaLayer`].
///
/// Keying the layer by source lets two subsystems (for example a styled
/// `DisplayFeatureSubScreen` that is also a `SafeArea`) each own their
/// additive layer instead of overwriting the other's padding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaddingDeltaSource {
    /// Foundation [`SafeAreaNode`](super::SafeAreaNode) fold.
    FoundationSafeArea,
    /// Foundation [`DisplayFeatureSubScreenNode`](super::DisplayFeatureSubScreenNode) placement.
    DisplayFeature,
    /// Material 3 `Md3SafeAreaPolicy` fold.
    Md3SafeArea,
}

/// Marker of a synthetic child layer carrying a dp padding addition around
/// the owner's children.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaddingDeltaLayer {
    /// Entity whose children the layer wraps.
    pub owner: Entity,
    /// Subsystem that owns this layer.
    pub source: PaddingDeltaSource,
}

/// Splits one padding edge into the value kept on the owner node and a dp
/// addition carried by a [`PaddingDeltaLayer`].
///
/// * Zero/negative/non-finite additions return the basis verbatim and `0.0`.
/// * Pixel bases sum directly (sanitised to `>= 0.0`) and need no layer.
/// * Non-pixel bases (`Percent`/`Auto`) are preserved verbatim and the
///   positive addition is returned separately so the layer can apply it
///   without destroying the authored basis (ADAPT-30).
#[must_use]
pub const fn split_padding_addition(basis: Val, addition: f32) -> (Val, f32) {
    let addition = if addition.is_finite() && addition > 0.0 {
        addition
    } else {
        0.0
    };
    if addition == 0.0 {
        return (basis, 0.0);
    }
    match basis {
        Val::Px(px) => {
            let px = if px.is_finite() && px > 0.0 { px } else { 0.0 };
            (Val::Px(px + addition), 0.0)
        }
        _ => (basis, addition),
    }
}

/// Returns `true` when one edge carries a positive pixel padding.
const fn is_positive_padding(value: Val) -> bool {
    match value {
        Val::Px(px) => px.is_finite() && px > 0.0,
        _ => false,
    }
}

/// Returns `true` when any edge of `rect` carries a positive pixel padding.
const fn has_positive_padding(rect: UiRect) -> bool {
    is_positive_padding(rect.left)
        || is_positive_padding(rect.right)
        || is_positive_padding(rect.top)
        || is_positive_padding(rect.bottom)
}

/// Builds the synthetic layer node from the owner's container style: the
/// layer mirrors the owner's layout algorithm (direction, alignment, gaps,
/// grid tracks) and fills the owner's content box, while carrying only the
/// dp addition as its own padding.
fn delta_layer_node(owner: &Node, padding: UiRect) -> Node {
    let mut layer = owner.clone();
    layer.padding = padding;
    layer.margin = UiRect::ZERO;
    layer.border = UiRect::ZERO;
    layer.position_type = PositionType::Relative;
    layer.left = Val::Auto;
    layer.right = Val::Auto;
    layer.top = Val::Auto;
    layer.bottom = Val::Auto;
    layer.width = Val::Auto;
    layer.height = Val::Auto;
    layer.min_width = Val::Auto;
    layer.min_height = Val::Auto;
    layer.max_width = Val::Auto;
    layer.max_height = Val::Auto;
    layer.aspect_ratio = None;
    layer.flex_grow = 1.0;
    layer.flex_shrink = 1.0;
    layer.flex_basis = Val::Auto;
    layer.align_self = AlignSelf::Stretch;
    layer.justify_self = JustifySelf::Auto;
    layer.grid_row = GridPlacement::default();
    layer.grid_column = GridPlacement::default();
    layer
}

/// Creates, updates, or unwraps the [`PaddingDeltaLayer`] of `owner` so the
/// layer carries `delta_padding` around the owner's children.
///
/// Must be called with the owner's mutable-node query filtered with
/// `Without<PaddingDeltaLayer>` so the `layers` query is disjoint.
pub fn sync_padding_delta_layer(
    commands: &mut Commands,
    owner: Entity,
    owner_node: &Node,
    delta_padding: UiRect,
    source: PaddingDeltaSource,
    layers: &mut Query<(Entity, &PaddingDeltaLayer, &mut Node)>,
    children: &Query<&Children>,
) {
    let existing = layers
        .iter()
        .find(|(_, layer, _)| layer.owner == owner && layer.source == source)
        .map(|(entity, _, _)| entity);
    let other_layers: Vec<Entity> = layers
        .iter()
        .filter(|(_, layer, _)| layer.owner == owner && layer.source != source)
        .map(|(entity, _, _)| entity)
        .collect();
    if has_positive_padding(delta_padding) {
        let desired = delta_layer_node(owner_node, delta_padding);
        if let Some(layer_entity) = existing {
            if let Ok((_, _, mut layer_node)) = layers.get_mut(layer_entity)
                && *layer_node != desired
            {
                *layer_node = desired;
            }
            if let Ok(owner_children) = children.get(owner) {
                for child in owner_children {
                    if *child != layer_entity && !other_layers.contains(child) {
                        commands.entity(*child).insert(ChildOf(layer_entity));
                    }
                }
            }
        } else {
            let spawned = commands
                .spawn((
                    PaddingDeltaLayer { owner, source },
                    desired,
                    Pickable::IGNORE,
                    ChildOf(owner),
                ))
                .id();
            if let Ok(owner_children) = children.get(owner) {
                for child in owner_children {
                    if !other_layers.contains(child) {
                        commands.entity(*child).insert(ChildOf(spawned));
                    }
                }
            }
        }
    } else if let Some(layer_entity) = existing {
        unwrap_delta_layer(commands, owner, layer_entity, children);
    }
}

/// Moves the layer's children back to the owner and despawns the layer.
fn unwrap_delta_layer(
    commands: &mut Commands,
    owner: Entity,
    layer_entity: Entity,
    children: &Query<&Children>,
) {
    if let Ok(layer_children) = children.get(layer_entity) {
        for child in layer_children {
            commands.entity(*child).insert(ChildOf(owner));
        }
    }
    if commands.get_entity(layer_entity).is_ok() {
        commands.entity(layer_entity).despawn();
    }
}

/// Unwraps layers whose owner is no longer managed by the requesting
/// subsystem (its component was removed while the entity stayed alive).
///
/// Layers whose owner entity was despawned are left alone: `ChildOf` is a
/// linked-spawn relationship, so Bevy has already despawned the layer.
pub fn cleanup_padding_delta_layers(
    commands: &mut Commands,
    layers: &mut Query<(Entity, &PaddingDeltaLayer, &mut Node)>,
    children: &Query<&Children>,
    keep: impl Fn(Entity, PaddingDeltaSource) -> bool,
) {
    let stale: Vec<(Entity, Entity)> = layers
        .iter()
        .filter(|(_, layer, _)| !keep(layer.owner, layer.source))
        .map(|(entity, layer, _)| (entity, layer.owner))
        .collect();
    for (layer_entity, owner) in stale {
        if children.get(owner).is_ok() {
            unwrap_delta_layer(commands, owner, layer_entity, children);
        }
    }
}
