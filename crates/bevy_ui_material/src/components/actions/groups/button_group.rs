//! Button groups: standard and connected rows of common and icon buttons
//! sharing one size tier and outer-corner radii.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::prelude::{AlignItems, FlexDirection, Node, Val};

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::states::Md3Disabled;
use crate::foundations::theme::Md3Theme;

use crate::components::actions::buttons::{
    Md3ButtonShape, Md3ButtonSize, Md3CommonButton, Md3IconButton,
};

/// Visual relationship between the children of a [`ButtonGroup`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ButtonGroupState {
    /// Buttons are separated by a small gap and keep their individual shape.
    #[default]
    Standard,
    /// Buttons touch and only the outer corners stay rounded.
    Connected,
}

impl Md3ButtonGroupState {
    /// Every group state in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Standard, Self::Connected];

    /// Returns `true` for [`Self::Connected`].
    #[must_use]
    pub const fn is_connected(self) -> bool {
        matches!(self, Self::Connected)
    }
}

/// One child of a [`ButtonGroup`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
#[allow(
    clippy::large_enum_variant,
    reason = "entries carry complete button builders by value (the group builder API takes them directly); boxing would change the public entry constructors for a spawn-time-only enum"
)]
pub enum Md3ButtonGroupEntry {
    /// A common button.
    Button(Md3CommonButton),
    /// An icon button.
    IconButton(Md3IconButton),
}

impl Md3ButtonGroupEntry {
    /// Returns the size tier of the entry.
    #[must_use]
    pub const fn size(&self) -> Md3ButtonSize {
        match self {
            Self::Button(button) => button.spec.size,
            Self::IconButton(button) => button.spec.size,
        }
    }

    /// Returns the corner treatment of the entry.
    #[must_use]
    pub const fn shape(&self) -> Md3ButtonShape {
        match self {
            Self::Button(button) => button.spec.shape,
            Self::IconButton(button) => button.spec.shape,
        }
    }

    /// Returns the per-corner radii when the entry sits at `index` of `len`.
    #[must_use]
    pub const fn corner_radii(&self, index: usize, len: usize, connected: bool) -> [f32; 4] {
        // Common buttons round against their painted height; icon buttons
        // against their hit-target-sized box.
        let radius = match self {
            Self::Button(button) => match (button.spec.shape, button.spec.minimum_height_dp) {
                (Md3ButtonShape::Round, Some(height)) => height * 0.5,
                _ => button.spec.shape.corner_radius_dp(button.spec.size),
            },
            Self::IconButton(button) => button
                .spec
                .shape
                .icon_button_corner_radius_dp(button.spec.size),
        };
        if !connected || len <= 1 {
            return [radius; 4];
        }
        let first = index == 0;
        let last = index + 1 == len;
        match (first, last) {
            (true, _) => [radius, 0.0, 0.0, radius],
            (_, true) => [0.0, radius, radius, 0.0],
            _ => [0.0; 4],
        }
    }
}

/// A group of common and icon buttons.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct ButtonGroup {
    /// Standard or connected layout.
    pub state: Md3ButtonGroupState,
    /// Shared size tier.
    pub size: Md3ButtonSize,
    /// The spawned child entities in declaration order.
    pub items: Vec<Entity>,
    /// Whether every child ignores activation.
    pub disabled: bool,
}

/// Fluent builder for [`ButtonGroup`].
#[derive(Debug, Clone, PartialEq)]
pub struct Md3ButtonGroup {
    /// The component produced by the builder.
    pub spec: ButtonGroup,
    entries: Vec<Md3ButtonGroupEntry>,
}

impl Md3ButtonGroup {
    /// Starts an empty group.
    #[must_use]
    pub const fn new(state: Md3ButtonGroupState) -> Self {
        Self {
            spec: ButtonGroup {
                state,
                size: Md3ButtonSize::Medium,
                items: Vec::new(),
                disabled: false,
            },
            entries: Vec::new(),
        }
    }

    /// Sets the shared size tier.
    ///
    /// The size is applied to every child when the group is spawned.
    #[must_use]
    pub const fn size(mut self, size: Md3ButtonSize) -> Self {
        self.spec.size = size;
        self
    }

    /// Sets the disabled state for the whole group.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.spec.disabled = disabled;
        self
    }

    /// Adds a common button.
    #[must_use]
    pub fn button(mut self, button: Md3CommonButton) -> Self {
        self.entries.push(Md3ButtonGroupEntry::Button(button));
        self
    }

    /// Adds an icon button.
    #[must_use]
    pub fn icon_button(mut self, button: Md3IconButton) -> Self {
        self.entries.push(Md3ButtonGroupEntry::IconButton(button));
        self
    }

    /// Spawns the group under `parent` and returns the container entity.
    #[must_use]
    pub fn spawn(
        self,
        commands: &mut Commands<'_, '_>,
        parent: Entity,
        theme: &Md3Theme,
    ) -> Entity {
        let state = self.spec.state;
        let size = self.spec.size;
        let disabled = self.spec.disabled;

        let root = commands
            .spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(if state.is_connected() { 2.0 } else { 8.0 }),
                    ..Node::default()
                },
                Md3A11yMeta::new(Md3A11yRole::Generic),
                ChildOf(parent),
            ))
            .id();

        let len = self.entries.len();
        let mut items = Vec::with_capacity(len);
        for (index, entry) in self.entries.into_iter().enumerate() {
            let entry = match entry {
                Md3ButtonGroupEntry::Button(button) => {
                    Md3ButtonGroupEntry::Button(button.size(size))
                }
                Md3ButtonGroupEntry::IconButton(button) => {
                    Md3ButtonGroupEntry::IconButton(button.size(size))
                }
            };
            let radii = entry.corner_radii(index, len, state.is_connected());
            let entity = match entry {
                Md3ButtonGroupEntry::Button(button) => {
                    let was_disabled = button.spec.disabled;
                    button
                        .disabled(disabled || was_disabled)
                        .spawn_with_layout(commands, root, theme, radii)
                }
                Md3ButtonGroupEntry::IconButton(button) => {
                    let was_disabled = button.spec.disabled;
                    button
                        .disabled(disabled || was_disabled)
                        .spawn_with_layout(commands, root, theme, radii)
                }
            };
            items.push(entity);
        }

        commands
            .entity(root)
            .insert(ButtonGroup { items, ..self.spec });
        if disabled {
            commands.entity(root).insert(Md3Disabled);
        }
        root
    }
}

/// Convenience helper for a connected button group.
#[must_use]
pub fn md_connected_button_group(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    buttons: impl IntoIterator<Item = Md3CommonButton>,
) -> Entity {
    let mut group = Md3ButtonGroup::new(Md3ButtonGroupState::Connected);
    for button in buttons {
        group = group.button(button);
    }
    group.spawn(commands, parent, theme)
}
