//! Shared arbitrary-child content slot for Cupertino widgets (WP-11, C11).
//!
//! Flutter widgets accept a full `child: Widget`; the Bevy builders in
//! this crate historically accepted only label strings (plus, on a few
//! widgets, a pre-spawned entity slot). [`CupertinoWidgetContent`] is the
//! single adapter that closes that gap.
//!
//! It covers a text label, an icon glyph, an image, a pre-spawned entity
//! subtree, or a foundation `IntoUiElement`-backed spawn closure (C11:
//! "Content-Enum über Foundation-`IntoUiElement`-Subtrees").
//!
//! The string/glyph builders on each widget stay the convenience layer:
//! they keep producing byte-identical subtrees, and only an explicit
//! `content(...)` builder call switches a slot to this enum.
//!
//! Widget spawns that take a `CupertinoWidgetContent` render the
//! text/icon variants with the slot's own text style (passed to
//! [`CupertinoWidgetContent::spawn_into`]), while entity/element/image
//! variants spawn their subtree verbatim under the slot.

use std::fmt;
use std::sync::Arc;

use bevy::asset::Handle;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::image::Image;
use bevy::picking::Pickable;
use bevy::text::FontWeight;
use bevy::ui::Node;
use bevy::ui::widget::ImageNode;

use crate::components::shared::{
    spawn_icon_text, spawn_named_icon_text, spawn_text_styled_with_size_and_color,
};
use crate::foundations::colors::CupertinoDynamicColor;
use crate::foundations::icons::CupertinoIcon;
use crate::foundations::theme::{CupertinoTextStyle, CupertinoThemeData};

/// Spawn closure behind [`CupertinoWidgetContent::Element`]: builds the
/// subtree under the slot parent and returns its root entity.
pub type CupertinoContentSpawnFn = dyn Fn(&mut Commands, Entity) -> Entity + Send + Sync + 'static;

/// Arbitrary child content accepted by Cupertino widget slots (WP-11).
///
/// Mirrors Flutter's `child: Widget` (`cupertino/button.dart:172`,
/// `cupertino/form_row.dart:112`, `cupertino/expansion_tile.dart:104`)
/// as the ECS-native sum of the subtree shapes this crate spawns.
/// The `Element` variant is the foundation-`IntoUiElement` escape
/// hatch: wrap any element with [`Self::from_element_factory`].
#[derive(Clone)]
#[non_exhaustive]
pub enum CupertinoWidgetContent {
    /// A text label rendered with the slot's text style.
    Text(String),
    /// A Cupertino icon glyph rendered with the slot's text style.
    Icon(CupertinoIcon),
    /// A Cupertino icon glyph addressed by generated-catalog name
    /// (WP-4/C-04), rendered with the slot's text style. Unlike
    /// [`Self::Icon`], the named path is not mirrored at runtime:
    /// the host picks the direction-specific name explicitly.
    NamedIcon(String),
    /// An image rendered as a plain `bevy_ui` image node.
    Image(Handle<Image>),
    /// A pre-spawned entity subtree re-parented into the slot (the
    /// `leading_entity`/`trailing_entity` pattern of
    /// `CupertinoListTile`, generalized).
    Entity(Entity),
    /// A foundation element spawned through a factory closure.
    Element(Arc<CupertinoContentSpawnFn>),
}

impl PartialEq for CupertinoWidgetContent {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Text(left), Self::Text(right))
            | (Self::NamedIcon(left), Self::NamedIcon(right)) => left == right,
            (Self::Icon(left), Self::Icon(right)) => left == right,
            (Self::Image(left), Self::Image(right)) => left == right,
            (Self::Entity(left), Self::Entity(right)) => left == right,
            (Self::Element(left), Self::Element(right)) => Arc::ptr_eq(left, right),
            _ => false,
        }
    }
}

impl fmt::Debug for CupertinoWidgetContent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => formatter.debug_tuple("Text").field(text).finish(),
            Self::Icon(icon) => formatter.debug_tuple("Icon").field(icon).finish(),
            Self::NamedIcon(name) => formatter.debug_tuple("NamedIcon").field(name).finish(),
            Self::Image(image) => formatter.debug_tuple("Image").field(image).finish(),
            Self::Entity(entity) => formatter.debug_tuple("Entity").field(entity).finish(),
            Self::Element(_) => formatter.write_str("Element(..)"),
        }
    }
}

impl CupertinoWidgetContent {
    /// Creates text content.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    /// Creates icon-glyph content.
    #[must_use]
    pub const fn icon(icon: CupertinoIcon) -> Self {
        Self::Icon(icon)
    }

    /// Creates icon-glyph content addressed by catalog name (for
    /// example `"umbrella_fill"` or `"left_chevron"`; see
    /// [`CupertinoIcon::glyph_for_name`]).
    #[must_use]
    pub fn named_icon(name: impl Into<String>) -> Self {
        Self::NamedIcon(name.into())
    }

    /// Creates entity-subtree content.
    #[must_use]
    pub const fn entity(entity: Entity) -> Self {
        Self::Entity(entity)
    }

    /// Creates element content from a spawn closure that builds the
    /// subtree under the given parent and returns its root entity —
    /// the shape a foundation `IntoUiElement::spawn_into` call has
    /// once the parent is known.
    #[must_use]
    pub fn from_element_factory(
        factory: impl Fn(&mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self::Element(Arc::new(factory))
    }

    /// Creates element content from a factory returning a foundation
    /// [`IntoUiElement`](bevy_ui_foundation::IntoUiElement) element
    /// per spawn.
    #[must_use]
    pub fn from_ui_element_factory(
        factory: impl Fn() -> bevy_ui_foundation::AnyUiElement + Send + Sync + 'static,
    ) -> Self {
        Self::from_element_factory(move |commands, parent| {
            bevy_ui_foundation::IntoUiElement::spawn_into(factory(), commands, Some(parent))
        })
    }

    /// The text label of this content, when it carries one: the
    /// string itself for `Text`, `None` for every other variant.
    #[must_use]
    pub fn semantic_label(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Icon(_)
            | Self::NamedIcon(_)
            | Self::Image(_)
            | Self::Entity(_)
            | Self::Element(_) => None,
        }
    }

    /// Returns `true` for the `Text` variant.
    #[must_use]
    pub const fn is_text(&self) -> bool {
        matches!(self, Self::Text(_))
    }

    /// Spawns this content under `parent` and returns the spawned (or
    /// re-parented) root entity.
    ///
    /// The `Text`/`Icon`/`NamedIcon` variants take the slot's text style
    /// (`font_size` is the already theme-scaled size, `color` the
    /// semantic foreground binding); `Image`/`Entity`/`Element`
    /// variants ignore the text style and spawn verbatim.
    #[must_use]
    pub fn spawn_into(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
        font_size: f32,
        weight: FontWeight,
        letter_spacing: f32,
        color: CupertinoDynamicColor,
    ) -> Entity {
        match self {
            Self::Text(text) => {
                // WP-26-5/CUP-F01: the scalar slot style rides the
                // styled spawn as a synthetic style (slant/features
                // absent, exactly as the scalar spawn rendered);
                // style-bound callers use `spawn_into_styled`.
                let synthetic = CupertinoTextStyle::new(font_size, weight.0, letter_spacing)
                    .with_inherit(false);
                spawn_text_styled_with_size_and_color(
                    commands, parent, text, &synthetic, theme, font_size, color,
                )
            }
            Self::Icon(icon) => spawn_icon_text(commands, parent, *icon, font_size, color, theme),
            Self::NamedIcon(name) => {
                spawn_named_icon_text(commands, parent, name, font_size, color, theme)
            }
            Self::Image(image) => commands
                .spawn((
                    ImageNode::new(image.clone()),
                    Node::default(),
                    Pickable::IGNORE,
                    ChildOf(parent),
                ))
                .id(),
            Self::Entity(entity) => {
                commands.entity(*entity).insert(ChildOf(parent));
                *entity
            }
            Self::Element(spawn) => spawn(commands, parent),
        }
    }

    /// Spawns the content with a bound [`CupertinoTextStyle`]
    /// (WP-26-5, CUP-F01).
    ///
    /// The `Text` variant rides the styled spawn
    /// (slant/features/variations/font/decorations from `style` at
    /// the caller-derived `font_size_px`, colour binding `color`);
    /// the icon variants take the size/colour as in
    /// [`Self::spawn_into`]; image/entity/element spawn verbatim.
    ///
    /// Style-bound slots (button label content, form-row prefix/
    /// child, expansion body, context-menu preview) use this path
    /// so a customised theme style reaches their text.
    #[must_use]
    pub fn spawn_into_styled(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
        style: &CupertinoTextStyle,
        font_size_px: f32,
        color: CupertinoDynamicColor,
    ) -> Entity {
        match self {
            Self::Text(text) => spawn_text_styled_with_size_and_color(
                commands,
                parent,
                text,
                style,
                theme,
                font_size_px,
                color,
            ),
            Self::Icon(icon) => {
                spawn_icon_text(commands, parent, *icon, font_size_px, color, theme)
            }
            Self::NamedIcon(name) => {
                spawn_named_icon_text(commands, parent, name, font_size_px, color, theme)
            }
            Self::Image(image) => commands
                .spawn((
                    ImageNode::new(image.clone()),
                    Node::default(),
                    Pickable::IGNORE,
                    ChildOf(parent),
                ))
                .id(),
            Self::Entity(entity) => {
                commands.entity(*entity).insert(ChildOf(parent));
                *entity
            }
            Self::Element(spawn) => spawn(commands, parent),
        }
    }
}
