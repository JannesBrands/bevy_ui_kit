//! Divider specifications and builder.

use crate::components::containment::directional_padding;
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::layout::{Md3Align, Md3Direction, Md3LayoutSpec, Md3Overflow, Md3SizeMode};
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes::Md3DividerThemeData;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::system::Query;
use bevy::picking::Pickable;
use bevy::ui::{
    AlignItems, AlignSelf, BackgroundColor, BorderRadius, ComputedNode, FlexDirection,
    JustifyContent, Node, Overflow, UiRect, Val,
};

/// Thickness of a Material Design 3 divider.
pub const DIVIDER_THICKNESS_DP: f32 = 1.0;

/// Leading/trailing inset of an inset or middle divider.
pub const DIVIDER_INSET_DP: f32 = 16.0;

/// Outer space a Material Design 3 divider reserves around its hairline.
const DIVIDER_EXTENT_DP: f32 = 16.0;

/// Orientation of a Material Design 3 divider.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3DividerOrientation {
    /// A horizontal hairline spanning the available width.
    #[default]
    Horizontal,
    /// A vertical hairline spanning the available height.
    Vertical,
}

impl Md3DividerOrientation {
    /// Every orientation in stable order.
    pub const ALL: [Self; 2] = [Self::Horizontal, Self::Vertical];

    /// Returns `true` for [`Self::Horizontal`].
    #[must_use]
    pub const fn is_horizontal(self) -> bool {
        matches!(self, Self::Horizontal)
    }
}

/// Inset variant of a Material Design 3 divider.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3DividerInset {
    /// The divider spans the full extent.
    #[default]
    FullWidth,
    /// The leading edge is inset by [`DIVIDER_INSET_DP`].
    Inset,
    /// Both edges are inset by [`DIVIDER_INSET_DP`].
    Middle,
}

impl Md3DividerInset {
    /// Every inset variant in stable order.
    pub const ALL: [Self; 3] = [Self::FullWidth, Self::Inset, Self::Middle];

    /// Returns `true` for [`Self::FullWidth`].
    #[must_use]
    pub const fn is_full_width(self) -> bool {
        matches!(self, Self::FullWidth)
    }
}

/// Backend-neutral divider specification.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Md3DividerSpec {
    /// Divider orientation.
    pub orientation: Md3DividerOrientation,
    /// Inset variant.
    pub inset: Md3DividerInset,
    /// Line thickness in density-independent pixels.
    pub thickness_dp: f32,
    /// Leading inset in density-independent pixels.
    pub inset_start_dp: f32,
    /// Trailing inset in density-independent pixels.
    pub inset_end_dp: f32,
}

impl Default for Md3DividerSpec {
    fn default() -> Self {
        Self {
            orientation: Md3DividerOrientation::Horizontal,
            inset: Md3DividerInset::FullWidth,
            thickness_dp: DIVIDER_THICKNESS_DP,
            inset_start_dp: DIVIDER_INSET_DP,
            inset_end_dp: DIVIDER_INSET_DP,
        }
    }
}

impl Default for Md3Divider {
    fn default() -> Self {
        Self::new()
    }
}

impl Md3DividerSpec {
    /// Creates a horizontal full-width divider specification.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            orientation: Md3DividerOrientation::Horizontal,
            inset: Md3DividerInset::FullWidth,
            thickness_dp: DIVIDER_THICKNESS_DP,
            inset_start_dp: DIVIDER_INSET_DP,
            inset_end_dp: DIVIDER_INSET_DP,
        }
    }

    /// Sets the orientation.
    #[must_use]
    pub const fn orientation(mut self, orientation: Md3DividerOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Sets the inset variant.
    #[must_use]
    pub const fn inset(mut self, inset: Md3DividerInset) -> Self {
        self.inset = inset;
        self
    }

    /// Sets the line thickness in density-independent pixels.
    #[must_use]
    pub const fn thickness(mut self, thickness_dp: f32) -> Self {
        self.thickness_dp = thickness_dp;
        self
    }

    /// Resolves the leading and trailing insets for the current variant.
    #[must_use]
    pub const fn resolved_insets(self) -> (f32, f32) {
        match self.inset {
            Md3DividerInset::FullWidth => (0.0, 0.0),
            Md3DividerInset::Inset => (self.inset_start_dp, 0.0),
            Md3DividerInset::Middle => (self.inset_start_dp, self.inset_end_dp),
        }
    }
}

/// Marker on the hairline child of a divider spawned with
/// `thickness == 0` (or an invalid thickness repaired to a hairline).
///
/// [`sync_md3_divider_hairlines_system`] rewrites the marked node's cross
/// size to one device pixel (`1 / scale_factor` logical pixels) from its
/// [`ComputedNode`], so the line stays exactly one physical pixel thick at
/// any device pixel ratio instead of the spawn-time 1 dp.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3DividerHairline {
    /// `true` for a horizontal divider (the hairline height is synced);
    /// `false` for a vertical divider (the hairline width is synced).
    pub horizontal: bool,
}

/// Returns the logical thickness of a one-device-pixel hairline.
///
/// Mirrors Flutter's `thickness == 0` contract of exactly one device pixel
/// (`divider.dart:86-87`): the logical size is the inverse scale factor, so
/// at a UI scale of 2 the hairline measures 0.5 logical pixels. A
/// non-finite or non-positive factor falls back to the 1 dp line.
#[must_use]
pub const fn divider_hairline_thickness_dp(inverse_scale_factor: f32) -> f32 {
    if inverse_scale_factor.is_finite() && inverse_scale_factor > 0.0 {
        inverse_scale_factor
    } else {
        DIVIDER_THICKNESS_DP
    }
}

/// Rewrites every [`Md3DividerHairline`] to one device pixel thick.
///
/// Reads the node's own [`ComputedNode`] inverse scale factor from the
/// previous layout pass (the same one-frame-stale read every other
/// `ComputedNode` consumer in the crate makes) and sizes the cross axis to
/// [`divider_hairline_thickness_dp`]. Hairlines without a computed node yet
/// keep their spawn-time 1 dp until the first layout lands.
pub fn sync_md3_divider_hairlines_system(
    mut hairlines: Query<(Entity, &Md3DividerHairline, &mut Node)>,
    computed_nodes: Query<&ComputedNode>,
) {
    for (entity, hairline, mut node) in &mut hairlines {
        let Ok(computed) = computed_nodes.get(entity) else {
            continue;
        };
        let thickness = Val::Px(divider_hairline_thickness_dp(
            computed.inverse_scale_factor(),
        ));
        if hairline.horizontal {
            if node.height != thickness {
                node.height = thickness;
            }
        } else if node.width != thickness {
            node.width = thickness;
        }
    }
}

/// Builder for a Material Design 3 divider.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3Divider {
    spec: Md3DividerSpec,
    color_token: Option<SemanticToken>,
    color_override: Option<Color>,
    space_dp: Option<f32>,
    radius_dp: Option<f32>,
    indent_dp: Option<f32>,
    end_indent_dp: Option<f32>,
    theme_data: Option<Md3DividerThemeData>,
    thickness_explicit: bool,
}

impl Md3Divider {
    /// Creates a horizontal, full-width divider in the outline-variant role.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            spec: Md3DividerSpec::new(),
            color_token: None,
            color_override: None,
            space_dp: None,
            radius_dp: None,
            indent_dp: None,
            end_indent_dp: None,
            theme_data: None,
            thickness_explicit: false,
        }
    }

    /// Replaces the complete divider specification.
    ///
    /// A supplied spec owns the thickness slot (like a non-null Flutter
    /// `Divider.thickness`): it wins over any
    /// [`Md3DividerThemeData`] thickness from [`Self::theme_data`].
    #[must_use]
    pub const fn spec(mut self, spec: Md3DividerSpec) -> Self {
        self.spec = spec;
        self.thickness_explicit = true;
        self
    }

    /// Sets the component-theme overrides (`DividerThemeData`,
    /// `divider_theme.dart:53-74`; WP-21-1/D4) resolved under every
    /// explicit builder parameter (`widget > theme > M3 defaults`,
    /// mirroring Flutter's `Divider` resolution).
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3DividerThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the divider orientation.
    #[must_use]
    pub const fn orientation(mut self, orientation: Md3DividerOrientation) -> Self {
        self.spec.orientation = orientation;
        self
    }

    /// Sets the inset variant.
    #[must_use]
    pub const fn inset(mut self, inset: Md3DividerInset) -> Self {
        self.spec.inset = inset;
        self
    }

    /// Sets the line thickness in density-independent pixels.
    ///
    /// A thickness of `0.0` draws a one-pixel hairline, exactly like Flutter's
    /// `Divider.thickness == 0.0` contract (`divider.dart:87-97`).
    #[must_use]
    pub const fn thickness(mut self, thickness_dp: f32) -> Self {
        self.spec.thickness_dp = thickness_dp;
        self.thickness_explicit = true;
        self
    }

    /// Overrides the divider extent, Flutter's `Divider.height` /
    /// `VerticalDivider.width` (`divider.dart:70-80, 253-262`).
    ///
    /// The default is 16 dp; the hairline is centred inside it. The extent
    /// is a hard layout size: a [`Self::thickness`] larger than the space
    /// does **not** grow the divider box (Flutter's
    /// `SizedBox(height: height)` with a centred `Container(height:
    /// thickness)`, `divider.dart:196-214`). The thicker line simply
    /// paints outside the box, centred on both sides.
    #[must_use]
    pub const fn space(mut self, space_dp: f32) -> Self {
        self.space_dp = Some(space_dp);
        self
    }

    /// Rounds the hairline ends, Flutter's `Divider.radius`
    /// (`divider.dart:120-130`).
    #[must_use]
    pub const fn radius(mut self, radius_dp: f32) -> Self {
        self.radius_dp = Some(radius_dp);
        self
    }

    /// Overrides the leading inset in density-independent pixels, Flutter's
    /// `Divider.indent` (`divider.dart:99-110`).
    #[must_use]
    pub const fn indent(mut self, indent_dp: f32) -> Self {
        self.indent_dp = Some(indent_dp);
        self
    }

    /// Overrides the trailing inset in density-independent pixels, Flutter's
    /// `Divider.endIndent` (`divider.dart:112-122`).
    #[must_use]
    pub const fn end_indent(mut self, end_indent_dp: f32) -> Self {
        self.end_indent_dp = Some(end_indent_dp);
        self
    }

    /// Overrides the semantic colour role used for the hairline.
    ///
    /// Selecting a token clears any explicit colour set with
    /// [`Self::with_color`] (last setter wins), restoring the theme-bound
    /// hairline.
    #[must_use]
    pub const fn color(mut self, color_token: SemanticToken) -> Self {
        self.color_token = Some(color_token);
        self.color_override = None;
        self
    }

    /// Overrides the hairline with an explicit colour, Flutter's
    /// `Divider.color` / `VerticalDivider.color` (`divider.dart:133,305`:
    /// an explicit `color` wins over the theme and defaults).
    ///
    /// The explicit colour takes precedence over the token selected with
    /// [`Self::color`] until [`Self::color`] is called again (last setter
    /// wins). No `ThemeBackgroundColor` binding is spawned for the line,
    /// so theme sync cannot overwrite the explicit paint.
    #[must_use]
    pub const fn with_color(mut self, color: Color) -> Self {
        self.color_override = Some(color);
        self
    }

    /// Returns the configured specification.
    #[must_use]
    pub const fn divider_spec(self) -> Md3DividerSpec {
        self.spec
    }

    /// Returns `true` when the requested thickness asks for a hairline:
    /// `0.0` (Flutter's one-device-pixel contract, `divider.dart:86-87`) or
    /// an invalid value repaired to one. Hairline spawns carry a
    /// [`Md3DividerHairline`] marker that the sync system resizes to one
    /// physical pixel once layout reports the scale factor.
    #[must_use]
    pub const fn is_hairline(self) -> bool {
        let thickness = self.effective_thickness_dp();
        !thickness.is_finite() || thickness <= 0.0
    }

    /// Raw thickness after `widget > theme > spec default` resolution
    /// (WP-21-1/D4): an explicit [`Self::thickness`]/[`Self::spec`] wins,
    /// then the theme thickness, then the spec's own value.
    const fn effective_thickness_dp(self) -> f32 {
        if self.thickness_explicit {
            self.spec.thickness_dp
        } else {
            match self.theme_data {
                Some(theme) => match theme.thickness_dp {
                    Some(thickness) => thickness,
                    None => self.spec.thickness_dp,
                },
                None => self.spec.thickness_dp,
            }
        }
    }

    /// Hairline colour role after `widget > theme > M3 default`
    /// resolution (WP-21-1/D4); an explicit [`Self::with_color`] paint
    /// still wins over the role at spawn.
    #[must_use]
    pub const fn resolved_color_token(self) -> SemanticToken {
        match self.color_token {
            Some(token) => token,
            None => match self.theme_data {
                Some(theme) => match theme.color {
                    Some(token) => token,
                    None => SemanticToken::OutlineVariant,
                },
                None => SemanticToken::OutlineVariant,
            },
        }
    }

    /// Hairline corner radius in dp after `widget > theme > 0` resolution;
    /// non-finite or negative values collapse to `0.0`.
    #[must_use]
    pub fn resolved_radius_dp(self) -> f32 {
        let radius = self.radius_dp.unwrap_or_else(|| {
            self.theme_data
                .map_or(0.0, |theme| theme.radius_dp.unwrap_or(0.0))
        });
        if radius.is_finite() {
            radius.max(0.0)
        } else {
            0.0
        }
    }

    /// Resolves the spawn-time hairline thickness in `dp`.
    ///
    /// A hairline requests `0.0`; it spawns at 1 dp and the hairline sync
    /// system later shrinks it to one device pixel. Positive thicknesses
    /// pass through unchanged.
    #[must_use]
    pub fn resolved_thickness_dp(self) -> f32 {
        let thickness = self.effective_thickness_dp();
        if thickness.is_finite() && thickness > 0.0 {
            thickness
        } else {
            DIVIDER_THICKNESS_DP
        }
    }

    /// Resolves the outer divider extent.
    ///
    /// This is exactly the requested space (default 16 dp): Flutter sizes
    /// the divider with `SizedBox(height: height)` / `SizedBox(width:
    /// width)` and centres a `thickness`-sized line inside it
    /// (`divider.dart:196-214,324-343`), so a thickness larger than the
    /// space overflows the paint instead of growing the layout box. The
    /// spawn therefore keeps `Overflow::visible` on the divider node.
    #[must_use]
    pub fn resolved_extent_dp(self) -> f32 {
        // WP-21-1/D4: widget space > theme space > 16 dp default.
        let requested = self.space_dp.unwrap_or_else(|| {
            self.theme_data.map_or(DIVIDER_EXTENT_DP, |theme| {
                theme.space_dp.unwrap_or(DIVIDER_EXTENT_DP)
            })
        });
        if requested.is_finite() {
            requested.max(0.0)
        } else {
            DIVIDER_EXTENT_DP
        }
    }

    /// Resolves the effective leading/trailing insets: the spec variant's
    /// insets, replaced by the explicit `indent`/`endIndent` overrides when
    /// set, then by the theme insets (WP-21-1/D4, `widget > theme > spec
    /// variant`); invalid overrides repair to 0.
    const fn effective_insets(self) -> (f32, f32) {
        let (mut start, mut end) = self.spec.resolved_insets();
        let indent_override = match self.indent_dp {
            Some(indent) => Some(indent),
            None => match self.theme_data {
                Some(theme) => theme.indent_dp,
                None => None,
            },
        };
        if let Some(indent) = indent_override {
            start = if indent.is_finite() {
                indent.max(0.0)
            } else {
                0.0
            };
        }
        let end_indent_override = match self.end_indent_dp {
            Some(end_indent) => Some(end_indent),
            None => match self.theme_data {
                Some(theme) => theme.end_indent_dp,
                None => None,
            },
        };
        if let Some(end_indent) = end_indent_override {
            end = if end_indent.is_finite() {
                end_indent.max(0.0)
            } else {
                0.0
            };
        }
        (start, end)
    }

    /// Spawns the divider as a decorative child of `parent`.
    ///
    /// The divider entity occupies the full Material Design 3 divider box and
    /// centres a hairline child of `thickness_dp` inside it. The box node
    /// carries `Overflow::visible`, so a thickness larger than the space
    /// paints outside the box (centred) instead of being clipped or
    /// growing the layout extent — Flutter's `SizedBox` + `Center`
    /// composition (`divider.dart:196-214,324-343`).
    #[must_use]
    pub fn spawn(mut self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let scheme = theme.color_scheme();
        // WP-24-5: fold the `Md3Theme.divider_theme` field under the
        // builder clone per field, so every `resolved_*` helper (and
        // the spawned component copy) sees the effective theme.
        self.theme_data = Some(
            self.theme_data
                .unwrap_or_default()
                .filled_from_opt(theme.divider_theme.as_ref()),
        );
        // WP-21-1/D4: widget > `DividerThemeData` > M3 default, resolved
        // by the `resolved_*` helpers; an explicit `with_color` paint
        // still wins over the resolved role.
        let color_token = self.resolved_color_token();
        let color_override = self.color_override;
        let line_color = color_override.unwrap_or_else(|| scheme.color(color_token));
        let spec = self.spec;
        let (start, end) = self.effective_insets();
        let thickness = self.resolved_thickness_dp();
        let extent = self.resolved_extent_dp();
        let radius = self.resolved_radius_dp();

        // The long axis is `Auto` with a stretching cross-axis alignment
        // instead of `100 %` plus margins: Taffy then subtracts the inset
        // margins from the space the parent offers, so the box (and the
        // hairline inside it) stays within the parent like Flutter's
        // `Margin` inside the divider constraints
        // (`divider.dart:191-205`). A tight 100 % would overflow the parent
        // by exactly the insets.
        let horizontal = spec.orientation.is_horizontal();
        let (
            width,
            height,
            margin,
            width_mode,
            height_mode,
            flex_direction,
            md3_direction,
            line_width,
            line_height,
        ) = match spec.orientation {
            Md3DividerOrientation::Horizontal => (
                Val::Auto,
                Val::Px(extent),
                // Insets are reading-direction edges (`indent`/`endIndent`):
                // in RTL the start inset is the physical right margin.
                directional_padding(theme.direction, start, 0.0, end, 0.0),
                Md3SizeMode::Fit,
                Md3SizeMode::Fixed(extent),
                FlexDirection::Row,
                Md3Direction::Row,
                Val::Percent(100.0),
                Val::Px(thickness),
            ),
            Md3DividerOrientation::Vertical => (
                Val::Px(extent),
                Val::Auto,
                UiRect::new(Val::ZERO, Val::ZERO, Val::Px(start), Val::Px(end)),
                Md3SizeMode::Fixed(extent),
                Md3SizeMode::Fit,
                FlexDirection::Column,
                Md3Direction::Column,
                Val::Px(thickness),
                Val::Percent(100.0),
            ),
        };

        let mut entity = parent.spawn((
            self,
            Pickable::IGNORE,
            Md3A11yMeta::new(Md3A11yRole::Generic),
            Node {
                width,
                height,
                margin,
                flex_direction,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                align_self: AlignSelf::Stretch,
                flex_shrink: 0.0,
                // A line thicker than the space overflows the paint on
                // both sides (centred), exactly like Flutter's centred
                // `Container(height: thickness)` inside the sized box.
                overflow: Overflow::visible(),
                ..Node::default()
            },
            Md3LayoutSpec {
                width: width_mode,
                height: height_mode,
                direction: md3_direction,
                // Both axes centre the hairline inside the 16 dp divider box,
                // matching the `Node` above and Flutter's `Divider(height: 16)`
                // (`divider.dart`: the line sits at `(height - thickness) / 2`).
                // The bridge writes `spec.align` back onto `align_items` and
                // `spec.justify` onto `justify_content` (`backend/bevy_ui/
                // apply.rs:84-85`), so leaving them at the `Start` default put
                // the line on the box's leading edge instead of its centre.
                justify: Md3Align::Center,
                align: Md3Align::Center,
                // Mirror the `Node` overflow so the `Md3LayoutSpec` bridge
                // cannot clip a thicker-than-space line back to the box.
                overflow: Md3Overflow::Visible,
                ..Md3LayoutSpec::default()
            },
        ));

        let hairline = self.is_hairline();
        entity.with_children(|child| {
            let mut line = child.spawn((
                BackgroundColor(line_color),
                Pickable::IGNORE,
                Node {
                    width: line_width,
                    height: line_height,
                    border_radius: BorderRadius::all(Val::Px(radius)),
                    flex_shrink: 0.0,
                    ..Node::default()
                },
            ));
            // Theme-bound paint only for the token path: an explicit
            // `with_color` override must survive theme sync untouched.
            if color_override.is_none() {
                line.insert(ThemeBackgroundColor::new(color_token));
            }
            if hairline {
                line.insert(Md3DividerHairline { horizontal });
            }
        });

        entity.id()
    }
}
