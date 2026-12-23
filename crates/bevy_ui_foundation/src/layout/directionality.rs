//! Ambient text direction for a spawn subtree, equivalent to Flutter's
//! `Directionality` (`packages/flutter/lib/src/widgets/basic.dart:177`).

use super::flex::TextDirection;
use crate::core::{
    AnyUiElement, IntoUiElement, ParentElement, UiStyle, current_spawn_direction,
    push_spawn_direction,
};
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ui::InlineDirection;

/// Establishes the ambient [`TextDirection`] for its children, equivalent
/// to Flutter's `Directionality`
/// (`packages/flutter/lib/src/widgets/basic.dart:177-180`).
///
/// Direction-sensitive widgets below read the direction of the closest
/// enclosing `Directionality` when they are spawned:
///
/// - [`Row`](super::Row)/[`Column`](super::Column)/[`Flex`](super::Flex)
///   inline direction;
/// - [`Wrap`](super::Wrap) axis flips;
/// - [`Padding::directional`](super::Padding::directional) start/end insets;
/// - [`Stack`](super::Stack)/[`IndexedStack`](super::IndexedStack)
///   directional alignment;
/// - [`Positioned::start`](super::Positioned::start)/
///   [`Positioned::end`](super::Positioned::end);
/// - [`Table`](super::Table) column order;
/// - [`OverflowBar`](super::OverflowBar) start/end.
///
/// Unlike Flutter's inherited widget there is no rebuild notification: the
/// direction is a *spawn-time* context (a thread-local stack in
/// [`crate::core`], pushed for the synchronous `spawn_into` recursion).
///
/// Live changes are driven by the runtime component
/// [`UiDirectionality`](crate::display::UiDirectionality) instead:
/// [`sync_layout_direction_system`](super::sync_layout_direction_system)
/// reads the nearest runtime ancestor in `PostLayout` and re-resolves
/// every existing direction-sensitive widget root.
///
/// This covers `Row`/`Column`/`Flex` (`Node::direction`), `Wrap` axis
/// flips, `Stack`/`IndexedStack` directional alignment, `Table` column
/// order, `Padding::directional` insets, and `Positioned::start`/`end`.
///
/// Inserting, changing, or removing that component on an ancestor
/// therefore updates the existing subtree without a respawn; the direction
/// captured at spawn remains the fallback when no runtime ancestor exists.
///
/// Deferred builders ([`LayoutBuilder`](super::LayoutBuilder),
/// [`OrientationBuilder`](super::OrientationBuilder),
/// [`DeviceOrientationBuilder`](super::DeviceOrientationBuilder)) already
/// resolve their direction per pass from the same runtime ancestor
/// (falling back to the direction captured at spawn,
/// [`LayoutBuilderNode::direction`](super::LayoutBuilderNode::direction)).
///
/// The reactive builders in [`crate::reactive`] re-push their
/// spawn-captured direction when they run later.
///
/// An explicit `text_direction(...)` on a widget always wins over both the
/// ambient direction and a runtime `UiDirectionality` ancestor for that
/// widget.
///
/// Widgets without any direction source fall back to
/// [`TextDirection::Ltr`] (no assert, unlike Flutter's `Directionality.of`).
/// Standalone spawns outside any `Directionality` stay legal, and a later
/// runtime `UiDirectionality` ancestor still overrides the fallback.
///
/// `Directionality` is transparent: it spawns no node of its own. Its
/// children are spawned under the unchanged `parent`, and the returned
/// entity is the first child's root (a plain node when there are no
/// children), mirroring the transparent [`TableCell`](super::TableCell)
/// wrapper.
///
/// Nested `Directionality` widgets shadow outer ones for their subtree
/// only.
pub struct Directionality {
    text_direction: TextDirection,
    children: Vec<AnyUiElement>,
}

impl Directionality {
    /// Creates a directionality scope for `text_direction`.
    #[must_use]
    pub const fn new(text_direction: TextDirection) -> Self {
        Self {
            text_direction,
            children: Vec::new(),
        }
    }

    /// Creates a left-to-right directionality scope.
    #[must_use]
    pub const fn ltr() -> Self {
        Self::new(TextDirection::Ltr)
    }

    /// Creates a right-to-left directionality scope.
    #[must_use]
    pub const fn rtl() -> Self {
        Self::new(TextDirection::Rtl)
    }

    /// Returns the text direction this scope establishes for its children.
    #[must_use]
    pub const fn text_direction(&self) -> TextDirection {
        self.text_direction
    }

    /// Returns the ambient spawn direction of the recursion currently in
    /// flight on this thread — the spawn-time equivalent of Flutter's
    /// `Directionality.maybeOf(context)`
    /// (`packages/flutter/lib/src/widgets/basic.dart:224`), or `None`
    /// outside every `Directionality` scope.
    #[must_use]
    pub fn current() -> Option<TextDirection> {
        current_spawn_direction()
    }
}

impl Default for Directionality {
    fn default() -> Self {
        Self::ltr()
    }
}

impl ParentElement for Directionality {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Directionality {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            text_direction,
            children,
        } = self;
        // The guard pops on drop, including during unwinding (a panicking
        // child spawn cannot leak this direction into later spawns).
        let _guard = push_spawn_direction(text_direction);
        let mut root: Option<Entity> = None;
        for child in children {
            let entity = child.spawn_into(commands, parent);
            if root.is_none() {
                root = Some(entity);
            }
        }
        // Childless scope: a plain node so callers still get a root entity
        // (and a parent for children attached imperatively afterwards).
        // Its inline direction carries the scope direction for runtime
        // systems that read `Node.direction` (e.g. `Dismissible`).
        root.unwrap_or_else(|| {
            UiStyle {
                direction: match text_direction {
                    TextDirection::Ltr => InlineDirection::Ltr,
                    TextDirection::Rtl => InlineDirection::Rtl,
                },
                ..UiStyle::default()
            }
            .spawn_node_entity(commands, parent)
        })
    }
}
