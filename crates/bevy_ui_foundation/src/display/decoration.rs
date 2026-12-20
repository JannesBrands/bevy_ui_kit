//! `Divider` and `Placeholder` decorations.

use super::non_negative;
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use crate::motion::helpers::{attach_local_opacity, spawn_children};
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::math::Rot2;
use bevy::picking::Pickable;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, FlexDirection, JustifyContent, Node, Overflow,
    PositionType, UiRect, UiTransform, Val, Val2,
};

/// Material Design 3 divider box extent (`DividerThemeData.space`), in logical pixels.
pub const DIVIDER_M3_SPACE_DP: f32 = 16.0;

/// Material Design 3 divider hairline thickness, in logical pixels.
pub const DIVIDER_M3_THICKNESS_DP: f32 = 1.0;

/// Flutter `Placeholder` default stroke width, in logical pixels.
pub const PLACEHOLDER_DEFAULT_STROKE_WIDTH: f32 = 2.0;

/// Flutter `Placeholder` default colour (Blue Grey 700, `0xFF455A64`).
pub const PLACEHOLDER_DEFAULT_COLOR: Color = Color::srgb_u8(0x45, 0x5A, 0x64);

/// Flutter `Placeholder` default fallback extent, in logical pixels.
pub const PLACEHOLDER_DEFAULT_FALLBACK: f32 = 400.0;

/// Orientation of a [`Divider`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DividerAxis {
    /// A divider spanning the width of its container.
    Horizontal,
    /// A divider spanning the height of its container.
    Vertical,
}

/// Divider line mirroring Flutter's `Divider` and `VerticalDivider`.
///
/// The divider is a fixed-extent box (Flutter's `height`/`width`, defaulting to
/// the hairline thickness) that centres a line of [`Self::thickness_px`] inside
/// it. [`Self::indent_px`]/[`Self::end_indent_px`] trim the line at the leading
/// and trailing edge, mirroring `Divider.indent`/`endIndent`.
#[derive(Debug, Clone)]
pub struct Divider {
    /// Line orientation.
    pub axis: DividerAxis,
    /// Line thickness in logical pixels.
    pub thickness_px: f32,
    /// Line color.
    pub color: Color,
    /// Total box extent across the line (`Divider.height` / `VerticalDivider.width`).
    ///
    /// `None` collapses the box onto the hairline, which preserves the compact
    /// behaviour of earlier releases.
    pub space_px: Option<f32>,
    /// Empty space before the line starts, in logical pixels.
    pub indent_px: f32,
    /// Empty space after the line ends, in logical pixels.
    pub end_indent_px: f32,
    /// Optional corner radius of the line, in logical pixels.
    pub radius_px: Option<f32>,
    /// Layout and visual style of the divider box.
    style: UiStyle,
}

impl Divider {
    /// Creates a divider with the given orientation, thickness, and color.
    #[must_use]
    pub fn new(axis: DividerAxis, thickness_px: f32, color: Color) -> Self {
        let thickness = non_negative(thickness_px);
        let style = match axis {
            DividerAxis::Horizontal => UiStyle {
                width: Val::Percent(100.0),
                height: Val::Px(thickness),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..UiStyle::default()
            },
            DividerAxis::Vertical => UiStyle {
                width: Val::Px(thickness),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..UiStyle::default()
            },
        };
        Self {
            axis,
            thickness_px: thickness,
            color,
            space_px: None,
            indent_px: 0.0,
            end_indent_px: 0.0,
            radius_px: None,
            style,
        }
    }

    /// Creates a horizontal divider.
    #[must_use]
    pub fn horizontal(thickness_px: f32, color: Color) -> Self {
        Self::new(DividerAxis::Horizontal, thickness_px, color)
    }

    /// Creates a vertical divider.
    #[must_use]
    pub fn vertical(thickness_px: f32, color: Color) -> Self {
        Self::new(DividerAxis::Vertical, thickness_px, color)
    }

    /// Creates a Material Design 3 divider (`space = 16`, `thickness = 1`).
    #[must_use]
    pub fn m3(color: Color) -> Self {
        Self::horizontal(DIVIDER_M3_THICKNESS_DP, color).space(DIVIDER_M3_SPACE_DP)
    }

    /// Sets the total box extent across the line (`Divider.height` / `VerticalDivider.width`).
    #[must_use]
    pub const fn space(mut self, space_px: f32) -> Self {
        let space = non_negative(space_px).max(self.thickness_px);
        self.space_px = Some(space);
        match self.axis {
            DividerAxis::Horizontal => self.style.height = Val::Px(space),
            DividerAxis::Vertical => self.style.width = Val::Px(space),
        }
        self
    }

    /// Sets the line thickness in logical pixels.
    #[must_use]
    pub const fn thickness(mut self, thickness_px: f32) -> Self {
        let thickness = non_negative(thickness_px);
        self.thickness_px = thickness;
        if self.space_px.is_none() {
            match self.axis {
                DividerAxis::Horizontal => self.style.height = Val::Px(thickness),
                DividerAxis::Vertical => self.style.width = Val::Px(thickness),
            }
        }
        self
    }

    /// Sets the empty space before the line (`Divider.indent`).
    #[must_use]
    pub const fn indent(mut self, indent_px: f32) -> Self {
        self.indent_px = non_negative(indent_px);
        self
    }

    /// Sets the empty space after the line (`Divider.endIndent`).
    #[must_use]
    pub const fn end_indent(mut self, end_indent_px: f32) -> Self {
        self.end_indent_px = non_negative(end_indent_px);
        self
    }

    /// Sets the line color.
    #[must_use]
    pub const fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Sets a corner radius for the line (`Divider.radius`).
    #[must_use]
    pub const fn radius(mut self, radius_px: f32) -> Self {
        self.radius_px = Some(non_negative(radius_px));
        self
    }
}

impl Styled for Divider {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl IntoUiElement for Divider {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            axis,
            thickness_px,
            color,
            space_px,
            indent_px,
            end_indent_px,
            radius_px,
            mut style,
        } = self;

        let thickness = non_negative(thickness_px);
        let extent = space_px.map_or(thickness, |space| non_negative(space).max(thickness));
        style.flex_shrink = 0.0;
        style.justify_content = JustifyContent::Center;
        style.align_items = AlignItems::Center;
        if space_px.is_some() {
            match axis {
                DividerAxis::Horizontal => style.height = Val::Px(extent),
                DividerAxis::Vertical => style.width = Val::Px(extent),
            }
        }

        let entity = style.spawn_node_entity(commands, parent);

        let margin = match axis {
            DividerAxis::Horizontal => UiRect::new(
                Val::Px(non_negative(indent_px)),
                Val::Px(non_negative(end_indent_px)),
                Val::ZERO,
                Val::ZERO,
            ),
            DividerAxis::Vertical => UiRect::new(
                Val::ZERO,
                Val::ZERO,
                Val::Px(non_negative(indent_px)),
                Val::Px(non_negative(end_indent_px)),
            ),
        };
        let radius = radius_px.map_or_default(|r| BorderRadius::all(Val::Px(r)));
        let node = match axis {
            DividerAxis::Horizontal => Node {
                width: Val::Auto,
                height: Val::Px(thickness),
                margin,
                flex_grow: 1.0,
                flex_basis: Val::Px(0.0),
                flex_shrink: 0.0,
                border_radius: radius,
                ..Node::default()
            },
            DividerAxis::Vertical => Node {
                width: Val::Px(thickness),
                height: Val::Auto,
                margin,
                flex_grow: 1.0,
                flex_basis: Val::Px(0.0),
                flex_shrink: 0.0,
                border_radius: radius,
                ..Node::default()
            },
        };
        commands.spawn((
            node,
            BackgroundColor(color),
            Pickable::IGNORE,
            ChildOf(entity),
        ));

        attach_local_opacity(commands, entity, &style);
        entity
    }
}

/// Placeholder box mirroring Flutter's `Placeholder`.
///
/// Flutter paints a stroked rectangle plus both diagonals in [`Self::color`] and
/// sizes itself to its container, falling back to
/// [`Self::fallback_width`]/[`Self::fallback_height`] when the space is
/// unbounded. [`Self::new`] keeps the historical explicit fallback extent;
/// call [`Self::expand`] for the bounded "fill the container" behaviour.
pub struct Placeholder {
    /// Fallback width used when the surrounding layout is unbounded.
    pub fallback_width: f32,
    /// Fallback height used when the surrounding layout is unbounded.
    pub fallback_height: f32,
    /// Stroke color of the box and its diagonals.
    pub color: Color,
    /// Stroke width in logical pixels (`Placeholder.strokeWidth`).
    pub stroke_width: f32,
    /// Whether the box should fill the available space instead of using the fallback.
    pub expand: bool,
    /// Layout and visual style of the placeholder node.
    style: UiStyle,
    /// Optional child painted on top of the placeholder strokes.
    children: Vec<AnyUiElement>,
}

impl Default for Placeholder {
    fn default() -> Self {
        Self::new(
            PLACEHOLDER_DEFAULT_FALLBACK,
            PLACEHOLDER_DEFAULT_FALLBACK,
            PLACEHOLDER_DEFAULT_COLOR,
        )
    }
}

impl Placeholder {
    /// Creates a placeholder box with the given fallback size and stroke color.
    #[must_use]
    pub fn new(fallback_width: f32, fallback_height: f32, color: Color) -> Self {
        let width = non_negative(fallback_width);
        let height = non_negative(fallback_height);
        let stroke = PLACEHOLDER_DEFAULT_STROKE_WIDTH;
        let style = UiStyle {
            width: Val::Px(width),
            height: Val::Px(height),
            border: UiRect::all(Val::Px(stroke)),
            border_color: Some(color),
            overflow: Overflow::clip(),
            ..UiStyle::default()
        };
        Self {
            fallback_width: width,
            fallback_height: height,
            color,
            stroke_width: stroke,
            expand: false,
            style,
            children: Vec::new(),
        }
    }

    /// Sets the fallback extent used when the layout is unbounded.
    #[must_use]
    pub const fn size(mut self, fallback_width: f32, fallback_height: f32) -> Self {
        self.fallback_width = non_negative(fallback_width);
        self.fallback_height = non_negative(fallback_height);
        if !self.expand {
            self.style.width = Val::Px(self.fallback_width);
            self.style.height = Val::Px(self.fallback_height);
        }
        self
    }

    /// Sets the stroke width (`Placeholder.strokeWidth`).
    #[must_use]
    pub const fn stroke_width(mut self, stroke_width_px: f32) -> Self {
        self.stroke_width = non_negative(stroke_width_px);
        self.style.border = UiRect::all(Val::Px(self.stroke_width));
        self
    }

    /// Sets the stroke color.
    #[must_use]
    pub const fn color(mut self, color: Color) -> Self {
        self.color = color;
        self.style.border_color = Some(color);
        self
    }

    /// Fills the available space, mirroring Flutter's bounded-size behaviour.
    ///
    /// Bevy resolves the final size only during layout, so the stroke diagonals
    /// keep using [`Self::fallback_width`]/[`Self::fallback_height`] for their
    /// angle and length. Set the fallback to the expected container extent for a
    /// pixel-accurate cross.
    #[must_use]
    pub const fn expand(mut self) -> Self {
        self.expand = true;
        self.style.width = Val::Percent(100.0);
        self.style.height = Val::Percent(100.0);
        self
    }
}

impl Styled for Placeholder {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Placeholder {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Placeholder {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            fallback_width,
            fallback_height,
            color,
            stroke_width,
            children,
            style,
            ..
        } = self;
        let entity = style.spawn_node_entity(commands, parent);
        commands.entity(entity).insert(Pickable::IGNORE);

        if stroke_width > 0.0 {
            let width = fallback_width.max(1.0);
            let height = fallback_height.max(1.0);
            let length = width.hypot(height);
            let angle = height.atan2(width);
            for rotation in [angle, -angle] {
                commands.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(50.0),
                        top: Val::Percent(50.0),
                        width: Val::Px(length),
                        height: Val::Px(stroke_width),
                        ..Node::default()
                    },
                    UiTransform {
                        translation: Val2::new(Val::Percent(-50.0), Val::Percent(-50.0)),
                        rotation: Rot2::radians(rotation),
                        ..UiTransform::IDENTITY
                    },
                    BackgroundColor(color),
                    Pickable::IGNORE,
                    ChildOf(entity),
                ));
            }
        }

        spawn_children(children, commands, entity);
        attach_local_opacity(commands, entity, &style);
        entity
    }
}
