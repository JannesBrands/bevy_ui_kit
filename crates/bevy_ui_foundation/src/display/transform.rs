//! `TransformBox` and `FractionalTranslation`.

use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use crate::motion::helpers::{attach_local_opacity, spawn_children};
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::math::{Rot2, Vec2};
use bevy::ui::{UiTransform, Val, Val2};

/// Transform container mirroring Flutter's `Transform` widget.
pub struct TransformBox {
    /// Translation in logical pixels.
    pub translation: Vec2,
    /// Non-uniform scale factor; `Vec2::ONE` leaves the node unscaled.
    pub scale: Vec2,
    /// Clockwise rotation in radians.
    pub rotation_rad: f32,
    /// Layout and visual style of the transform node.
    style: UiStyle,
    /// Queued children rendered under the transform node.
    children: Vec<AnyUiElement>,
}

impl Default for TransformBox {
    fn default() -> Self {
        Self::new(Vec2::ZERO, Vec2::ONE, 0.0)
    }
}

impl TransformBox {
    /// Creates a transform container with the given translation, scale, and rotation.
    #[must_use]
    pub fn new(translation: Vec2, scale: Vec2, rotation_rad: f32) -> Self {
        Self {
            translation,
            scale,
            rotation_rad,
            style: UiStyle::default(),
            children: Vec::new(),
        }
    }

    /// Sets the translation in logical pixels.
    #[must_use]
    pub const fn translate(mut self, translation: Vec2) -> Self {
        self.translation = translation;
        self
    }

    /// Sets the non-uniform scale factor.
    #[must_use]
    pub const fn scale(mut self, scale: Vec2) -> Self {
        self.scale = scale;
        self
    }

    /// Sets the clockwise rotation in radians.
    #[must_use]
    pub const fn rotate_rad(mut self, rotation_rad: f32) -> Self {
        self.rotation_rad = rotation_rad;
        self
    }
}

impl Styled for TransformBox {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for TransformBox {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for TransformBox {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            translation,
            scale,
            rotation_rad,
            style,
            children,
        } = self;
        let entity = style.spawn_node_entity(commands, parent);
        commands.entity(entity).insert(UiTransform {
            translation: Val2::new(Val::Px(translation.x), Val::Px(translation.y)),
            scale,
            rotation: Rot2::radians(rotation_rad),
        });
        attach_local_opacity(commands, entity, &style);
        spawn_children(children, commands, entity);
        entity
    }
}

/// Fractional translation container mirroring Flutter's `FractionalTranslation`.
///
/// The offset is expressed as a fraction of the node's own size, so `0.5`
/// shifts the child by half its width/height. Bevy picks through the resulting
/// transform, matching Flutter's default `transformHitTests = true`.
pub struct FractionalTranslation {
    /// Fractional translation (`Offset`).
    pub offset: Vec2,
    /// Layout and visual style of the transform node.
    style: UiStyle,
    /// Queued children rendered under the transform node.
    children: Vec<AnyUiElement>,
}

impl FractionalTranslation {
    /// Creates a fractional translation container at `offset`.
    #[must_use]
    pub fn new(offset: Vec2) -> Self {
        Self {
            offset,
            style: UiStyle::default(),
            children: Vec::new(),
        }
    }
}

impl Styled for FractionalTranslation {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for FractionalTranslation {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for FractionalTranslation {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            offset,
            style,
            children,
        } = self;
        let entity = style.spawn_node_entity(commands, parent);
        commands.entity(entity).insert(UiTransform {
            translation: Val2::new(
                Val::Percent(offset.x * 100.0),
                Val::Percent(offset.y * 100.0),
            ),
            ..UiTransform::IDENTITY
        });
        attach_local_opacity(commands, entity, &style);
        spawn_children(children, commands, entity);
        entity
    }
}
