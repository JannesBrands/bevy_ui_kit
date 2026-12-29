//! Material Design 3 extended FABs: specification, builder, spawn, and
//! activation observer. Re-exported through the `fab` module so the public
//! path remains `components::actions::fab::ExtendedFab` / `Md3ExtendedFab`.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::ecs::world::World;
use bevy::input_focus::AutoFocus;
use bevy::prelude::{Color, FlexDirection, Node, UiRect, Val};

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3A11yToggled};
use crate::core::assets::Md3IconId;
use crate::core::events::{Activate, Md3Toggled};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::effects::state_layer::Md3BaseElevation;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes::Md3FloatingActionButtonThemeData;
use crate::foundations::elevation::ElevationLevel;
use crate::foundations::shape::{MorphShapeId, ShapeSpec};
use crate::foundations::state_property::{Md3StateProperty, resolve_state_property};
use crate::foundations::theme::Md3Theme;
use crate::foundations::typography::TypeScaleToken;
use bevy_ui_foundation::MouseCursor;

use super::buttons::{
    ActionColors, ActionSurface, Md3ActionPaintedSurface, Md3TapTargetSize, action_node,
    apply_extended_fab_state, resolve_tap_target_size, spawn_action_parts,
    standard_tap_footprint_dp,
};
use super::fab::{Md3FabColor, fab_base_elevation};

/// Size of an [`ExtendedFab`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ExtendedFabSize {
    /// Small extended FAB, `56 dp`.
    #[default]
    Small,
    /// Medium extended FAB, `80 dp`.
    Medium,
    /// Large extended FAB, `96 dp`.
    Large,
}

impl Md3ExtendedFabSize {
    /// Every size in ascending order.
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    /// Returns the container height in logical pixels.
    #[must_use]
    pub const fn height_dp(self) -> f32 {
        match self {
            Self::Small => 56.0,
            Self::Medium => 80.0,
            Self::Large => 96.0,
        }
    }

    /// Returns the icon edge length in logical pixels.
    #[must_use]
    pub const fn icon_size_dp(self) -> f32 {
        match self {
            Self::Small => 24.0,
            Self::Medium => 28.0,
            Self::Large => 36.0,
        }
    }

    /// Returns the leading content padding in logical pixels.
    #[must_use]
    pub const fn leading_padding_dp(self) -> f32 {
        match self {
            Self::Small => 16.0,
            Self::Medium => 20.0,
            Self::Large => 24.0,
        }
    }

    /// Returns the trailing content padding in logical pixels.
    #[must_use]
    pub const fn trailing_padding_dp(self) -> f32 {
        match self {
            Self::Small => 20.0,
            Self::Medium => 24.0,
            Self::Large => 32.0,
        }
    }

    /// Returns the label typography token.
    #[must_use]
    pub const fn label_token(self) -> TypeScaleToken {
        match self {
            Self::Small => TypeScaleToken::LabelLarge,
            Self::Medium | Self::Large => TypeScaleToken::TitleMedium,
        }
    }
}

/// An extended FAB with an optional leading icon, a label, and optional
/// collapse behaviour.
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity spec; flags mirror independent constructor options (`expanded`, `collapsible`, `disabled`, `autofocus`)"
)]
pub struct ExtendedFab {
    /// Height tier.
    pub size: Md3ExtendedFabSize,
    /// Container colour role.
    pub color: Md3FabColor,
    /// Leading icon; `None` for a label-only extended FAB
    /// (`floating_action_button.dart:218-254` icon is optional).
    pub icon: Option<Md3IconId>,
    /// Visible label.
    pub label: String,
    /// Whether the label is currently expanded.
    pub expanded: bool,
    /// Whether activation toggles [`Self::expanded`].
    pub collapsible: bool,
    /// Whether the FAB ignores activation.
    pub disabled: bool,
    /// The label child entity.
    pub label_entity: Entity,
    /// Tap-target footprint mode (`MaterialTapTargetSize`); `None`
    /// resolves against the theme's `materialTapTargetSize` at spawn.
    pub tap_target_size: Option<Md3TapTargetSize>,
    /// Resting elevation override; unset, `6 dp`.
    pub elevation: Option<ElevationLevel>,
    /// Hover elevation override; unset, the implicit one-level raise.
    pub hover_elevation: Option<ElevationLevel>,
    /// Pressed elevation override; unset, `6 dp`.
    pub pressed_elevation: Option<ElevationLevel>,
    /// Focused elevation override; unset, `6 dp` (see [`Fab`](super::fab::Fab)).
    pub focused_elevation: Option<ElevationLevel>,
    /// Disabled elevation override; unset, the resting elevation.
    pub disabled_elevation: Option<ElevationLevel>,
    /// Explicit focus-state overlay colour (`focusColor`); see
    /// [`Fab::focus_color`](super::fab::Fab::focus_color) for the RGB/alpha contract.
    pub focus_color: Option<Color>,
    /// Explicit hover-state overlay colour (`hoverColor`).
    pub hover_color: Option<Color>,
    /// Explicit pressed-state overlay colour (`splashColor`).
    pub splash_color: Option<Color>,
    /// Corner radius override in logical pixels.
    pub corner_radius_override_dp: Option<f32>,
    /// Node overflow override (`clipBehavior`).
    pub overflow: Option<bevy::ui::Overflow>,
    /// Theme-resolved container role override
    /// (`FloatingActionButtonThemeData.backgroundColor`, WP-20-1/F03).
    pub background_token: Option<SemanticToken>,
    /// Theme-resolved content role override
    /// (`FloatingActionButtonThemeData.foregroundColor`).
    pub foreground_token: Option<SemanticToken>,
    /// Theme-resolved corner geometry
    /// (`FloatingActionButtonThemeData.shape`); a
    /// [`Self::corner_radius_override_dp`] still wins.
    pub shape: Option<ShapeSpec>,
    /// Icon glyph edge length override in logical pixels
    /// (`FloatingActionButtonThemeData.iconSize`, WP-24-6).
    pub icon_size_dp: Option<f32>,
    /// Whether activation emits the foundation feedback request
    /// (`enableFeedback`, WP-24-6); see
    /// [`Fab::enable_feedback`](super::fab::Fab::enable_feedback).
    pub enable_feedback: Option<bool>,
    /// Explicit container colour replacing the colour role/theme token
    /// (`FloatingActionButton.backgroundColor`); see
    /// [`Fab::background_color`](super::fab::Fab::background_color).
    pub background_color: Option<Color>,
    /// Explicit icon/label colour replacing the colour role/theme token
    /// (`FloatingActionButton.foregroundColor`); see
    /// [`Fab::foreground_color`](super::fab::Fab::foreground_color).
    pub foreground_color: Option<Color>,
    /// Hover/long-press tooltip (`FloatingActionButton.tooltip`); see
    /// [`Fab::tooltip`](super::fab::Fab::tooltip).
    pub tooltip: Option<String>,
    /// Pre-spawned entity used as the extended FAB content, replacing the
    /// built-in icon/label row; the ECS equivalent of a host-provided
    /// `child` widget.
    pub child: Option<Entity>,
    /// Whether the FAB requests initial focus when spawned
    /// (`FloatingActionButton.autofocus`).
    pub autofocus: bool,
    /// Explicit mouse cursor (`FloatingActionButton.mouseCursor`); unset
    /// resolves the FAB theme's `mouseCursor` property and then Flutter's
    /// adaptive clickable default.
    pub mouse_cursor: Option<Md3StateProperty<MouseCursor>>,
}

impl ExtendedFab {
    /// Resolves component-theme overrides under the widget/spec
    /// parameters (`widget > theme > M3 defaults`, WP-20-1/F03),
    /// mirroring [`Fab`](super::fab::Fab) spawn resolution.
    fn apply_theme_data(&mut self, theme_data: &Md3FloatingActionButtonThemeData) {
        let interaction = Md3InteractionState {
            disabled: self.disabled,
            ..Md3InteractionState::new()
        };
        if self.background_color.is_none() && self.background_token.is_none() {
            self.background_token =
                resolve_state_property(None, theme_data.background_color.as_ref(), interaction)
                    .copied();
        }
        if self.foreground_color.is_none() && self.foreground_token.is_none() {
            self.foreground_token =
                resolve_state_property(None, theme_data.foreground_color.as_ref(), interaction)
                    .copied();
        }
        self.elevation = self.elevation.or(theme_data.elevation);
        self.focused_elevation = self.focused_elevation.or(theme_data.focused_elevation);
        self.hover_elevation = self.hover_elevation.or(theme_data.hover_elevation);
        self.pressed_elevation = self.pressed_elevation.or(theme_data.pressed_elevation);
        self.disabled_elevation = self.disabled_elevation.or(theme_data.disabled_elevation);
        // WP-24-6: theme overlay colours/slots under widget fields.
        self.focus_color = self.focus_color.or(theme_data.focus_color);
        self.hover_color = self.hover_color.or(theme_data.hover_color);
        self.splash_color = self.splash_color.or(theme_data.splash_color);
        self.icon_size_dp = self.icon_size_dp.or(theme_data.icon_size_dp);
        self.enable_feedback = self.enable_feedback.or(theme_data.enable_feedback);
        self.mouse_cursor = self.mouse_cursor.or(theme_data.mouse_cursor);
        if self.corner_radius_override_dp.is_none() && self.shape.is_none() {
            self.shape = theme_data.shape;
        }
    }

    /// Returns the semantic colours of this extended FAB.
    ///
    /// Same disabled contract as the standard FAB (see `Fab::colors`):
    /// Flutter paints a disabled extended FAB exactly like an enabled
    /// one, so `disabled` never changes the colour row except through
    /// an explicit `disabled_elevation` override.
    pub(crate) fn resolved_colors(&self) -> ActionColors {
        let resting_elevation = self.elevation.unwrap_or(ElevationLevel::Level3);
        ActionColors {
            // WP-20-1/F03: theme-resolved tokens win over the colour role.
            container: Some(
                self.background_token
                    .unwrap_or_else(|| self.color.container_token()),
            ),
            content: self
                .foreground_token
                .unwrap_or_else(|| self.color.content_token()),
            border: None,
            state_layer: self
                .foreground_token
                .unwrap_or_else(|| self.color.state_layer_token()),
            state_layer_hover: None,
            state_layer_pressed: None,
            state_layer_focus: None,
            state_layer_focus_alpha: None,
            elevation: if self.disabled {
                self.disabled_elevation.unwrap_or(resting_elevation)
            } else {
                resting_elevation
            },
        }
    }
}

impl ExtendedFab {
    /// Returns the elevation binding for this spec.
    ///
    /// See [`Fab::base_elevation`](super::fab::Fab::base_elevation); the extended
    /// tier rests at `6 dp` unless `elevation` overrides it.
    #[must_use]
    pub(crate) fn base_elevation(&self) -> Md3BaseElevation {
        fab_base_elevation(
            self.elevation.unwrap_or(ElevationLevel::Level3),
            self.hover_elevation,
            self.pressed_elevation,
            self.focused_elevation,
            self.disabled_elevation,
        )
    }
}

/// Fluent builder for [`ExtendedFab`].
#[derive(Debug, Clone, PartialEq)]
pub struct Md3ExtendedFab {
    /// The component produced by the builder.
    pub spec: ExtendedFab,
    theme_data: Option<Md3FloatingActionButtonThemeData>,
}

impl Md3ExtendedFab {
    /// Starts an expanded primary extended FAB.
    #[must_use]
    pub fn new(icon: Md3IconId, label: impl Into<String>) -> Self {
        Self {
            spec: ExtendedFab {
                size: Md3ExtendedFabSize::Small,
                color: Md3FabColor::Primary,
                icon: Some(icon),
                label: label.into(),
                expanded: true,
                collapsible: false,
                disabled: false,
                label_entity: Entity::PLACEHOLDER,
                tap_target_size: None,
                elevation: None,
                hover_elevation: None,
                pressed_elevation: None,
                focused_elevation: None,
                disabled_elevation: None,
                focus_color: None,
                hover_color: None,
                splash_color: None,
                corner_radius_override_dp: None,
                overflow: None,
                background_token: None,
                foreground_token: None,
                shape: None,
                icon_size_dp: None,
                enable_feedback: None,
                background_color: None,
                foreground_color: None,
                tooltip: None,
                child: None,
                autofocus: false,
                mouse_cursor: None,
            },
            theme_data: None,
        }
    }

    /// Starts a label-only extended FAB with no leading icon
    /// (`FloatingActionButton.extended` without `icon`); the start
    /// padding becomes `20 dp` instead of the icon-form leading padding.
    #[must_use]
    pub fn text_only(label: impl Into<String>) -> Self {
        Self {
            spec: ExtendedFab {
                size: Md3ExtendedFabSize::Small,
                color: Md3FabColor::Primary,
                icon: None,
                label: label.into(),
                expanded: true,
                collapsible: false,
                disabled: false,
                label_entity: Entity::PLACEHOLDER,
                tap_target_size: None,
                elevation: None,
                hover_elevation: None,
                pressed_elevation: None,
                focused_elevation: None,
                disabled_elevation: None,
                focus_color: None,
                hover_color: None,
                splash_color: None,
                corner_radius_override_dp: None,
                overflow: None,
                background_token: None,
                foreground_token: None,
                shape: None,
                icon_size_dp: None,
                enable_feedback: None,
                background_color: None,
                foreground_color: None,
                tooltip: None,
                child: None,
                autofocus: false,
                mouse_cursor: None,
            },
            theme_data: None,
        }
    }

    /// Sets the height tier.
    #[must_use]
    pub const fn size(mut self, size: Md3ExtendedFabSize) -> Self {
        self.spec.size = size;
        self
    }

    /// Sets the container colour role.
    #[must_use]
    pub const fn color(mut self, color: Md3FabColor) -> Self {
        self.spec.color = color;
        self
    }

    /// Enables collapse/expand toggling on activation.
    #[must_use]
    pub const fn collapsible(mut self, collapsible: bool) -> Self {
        self.spec.collapsible = collapsible;
        self
    }

    /// Sets the initial expanded state.
    #[must_use]
    pub const fn expanded(mut self, expanded: bool) -> Self {
        self.spec.expanded = expanded;
        self
    }

    /// Sets the disabled state.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.spec.disabled = disabled;
        self
    }

    /// Sets the tap-target footprint mode (`MaterialTapTargetSize`),
    /// overriding the theme's `materialTapTargetSize` for this FAB.
    #[must_use]
    pub const fn tap_target_size(mut self, tap_target_size: Md3TapTargetSize) -> Self {
        self.spec.tap_target_size = Some(tap_target_size);
        self
    }

    /// Overrides the resting elevation.
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.spec.elevation = Some(elevation);
        self
    }

    /// Overrides the hover elevation.
    #[must_use]
    pub const fn hover_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.spec.hover_elevation = Some(elevation);
        self
    }

    /// Overrides the pressed elevation.
    #[must_use]
    pub const fn pressed_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.spec.pressed_elevation = Some(elevation);
        self
    }

    /// Overrides the focused elevation (`focusElevation`, default `6 dp`);
    /// see [`Md3Fab::focused_elevation`](super::fab::Md3Fab::focused_elevation).
    #[must_use]
    pub const fn focused_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.spec.focused_elevation = Some(elevation);
        self
    }

    /// Overrides the disabled elevation.
    #[must_use]
    pub const fn disabled_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.spec.disabled_elevation = Some(elevation);
        self
    }

    /// Overrides the focus-state overlay colour (`focusColor`); see
    /// [`Fab::focus_color`](super::fab::Fab::focus_color).
    #[must_use]
    pub const fn focus_color(mut self, color: Color) -> Self {
        self.spec.focus_color = Some(color);
        self
    }

    /// Overrides the hover-state overlay colour (`hoverColor`).
    #[must_use]
    pub const fn hover_color(mut self, color: Color) -> Self {
        self.spec.hover_color = Some(color);
        self
    }

    /// Overrides the pressed-state overlay colour (`splashColor`).
    #[must_use]
    pub const fn splash_color(mut self, color: Color) -> Self {
        self.spec.splash_color = Some(color);
        self
    }

    /// Overrides the corner radius in logical pixels.
    #[must_use]
    pub const fn corner_radius_dp(mut self, radius_dp: f32) -> Self {
        self.spec.corner_radius_override_dp = Some(radius_dp);
        self
    }

    /// Overrides the node overflow (`clipBehavior`).
    #[must_use]
    pub const fn overflow(mut self, overflow: bevy::ui::Overflow) -> Self {
        self.spec.overflow = Some(overflow);
        self
    }

    /// Sets the component-theme overrides
    /// (`FloatingActionButtonThemeData`,
    /// `floating_action_button_theme.dart:71-112`) resolved under every
    /// explicit builder/spec parameter (`widget > theme > M3 defaults`,
    /// WP-20-1/F03).
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3FloatingActionButtonThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Overrides the icon glyph edge length in logical pixels
    /// (`iconSize`, WP-24-6); see [`ExtendedFab::icon_size_dp`].
    #[must_use]
    pub const fn icon_size_dp(mut self, size_dp: f32) -> Self {
        self.spec.icon_size_dp = Some(size_dp);
        self
    }

    /// Sets whether activation emits the foundation feedback
    /// request (`enableFeedback`, WP-24-6).
    #[must_use]
    pub const fn enable_feedback(mut self, enable_feedback: bool) -> Self {
        self.spec.enable_feedback = Some(enable_feedback);
        self
    }

    /// Overrides the container colour.
    ///
    /// Mirrors Flutter's `FloatingActionButton.backgroundColor`.
    #[must_use]
    pub const fn background_color(mut self, color: Color) -> Self {
        self.spec.background_color = Some(color);
        self
    }

    /// Overrides the icon/label colour.
    ///
    /// Mirrors Flutter's `FloatingActionButton.foregroundColor`.
    #[must_use]
    pub const fn foreground_color(mut self, color: Color) -> Self {
        self.spec.foreground_color = Some(color);
        self
    }

    /// Sets the hover/long-press tooltip.
    ///
    /// Mirrors Flutter's `FloatingActionButton.tooltip`.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.spec.tooltip = Some(tooltip.into());
        self
    }

    /// Uses a pre-spawned entity as the extended FAB content.
    ///
    /// The ECS equivalent of Flutter's arbitrary `child` widget; the
    /// built-in icon/label row is replaced and the host owns the child's
    /// styling.
    #[must_use]
    pub const fn child(mut self, child: Entity) -> Self {
        self.spec.child = Some(child);
        self
    }

    /// Requests initial focus when the extended FAB is spawned.
    #[must_use]
    pub const fn autofocus(mut self, autofocus: bool) -> Self {
        self.spec.autofocus = autofocus;
        self
    }

    /// Sets the explicit mouse cursor (`FloatingActionButton.mouseCursor`);
    /// unset resolves the FAB theme's `mouseCursor` property and then the
    /// adaptive clickable default.
    #[must_use]
    pub const fn mouse_cursor(mut self, cursor: MouseCursor) -> Self {
        self.spec.mouse_cursor = Some(Md3StateProperty::constant(cursor));
        self
    }

    /// Spawns the extended FAB under `parent` and returns its entity.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of geometry, palette, bindings, and observers"
    )]
    pub fn spawn(
        self,
        commands: &mut Commands<'_, '_>,
        parent: Entity,
        theme: &Md3Theme,
    ) -> Entity {
        let Self {
            mut spec,
            theme_data,
        } = self;
        // WP-20-1/F03 + WP-24-5: widget/spec parameter > builder
        // theme > `Md3Theme.floating_action_button_theme` > M3
        // default, resolved onto the spec like the standard FAB.
        let theme_data = theme_data
            .unwrap_or_default()
            .filled_from_opt(theme.floating_action_button_theme.as_ref());
        spec.apply_theme_data(&theme_data);
        let geometry = super::fab_theme::Md3ExtendedFabThemeGeometry::from_theme_data(&theme_data);
        let constraints = geometry
            .size_constraints
            .map(crate::foundations::component_themes::Md3FabSizeConstraints::sanitised);
        let height = super::fab_theme::extended_fab_height_dp(spec.size, constraints.as_ref());
        let min_width = super::fab_theme::extended_fab_min_width_dp(height, constraints.as_ref());
        let padding = super::fab_theme::extended_fab_padding_dp(
            spec.expanded,
            spec.icon.is_some(),
            spec.size,
            theme.direction,
            geometry.padding,
        );
        let colors = spec.resolved_colors();
        let mut a11y = Md3A11yMeta::new(Md3A11yRole::Button).with_label(spec.label.clone());
        // Only a collapsible extended FAB is a toggle: a plain extended
        // FAB exposes neither `selected` nor `toggled`.
        if spec.collapsible {
            a11y = a11y.with_toggled(if spec.expanded {
                Md3A11yToggled::True
            } else {
                Md3A11yToggled::False
            });
            if spec.expanded {
                a11y = a11y.with_selected();
            }
        }
        if spec.disabled {
            a11y = a11y.with_disabled();
        }

        let mut node = action_node(height, min_width, [0.0; 4]);
        node.height = Val::Px(height);
        if let Some(max_width) = constraints.and_then(|constraints| constraints.max_width_dp) {
            node.max_width = Val::Px(max_width);
        }
        if let Some(max_height) = constraints.and_then(|constraints| constraints.max_height_dp) {
            node.max_height = Val::Px(max_height);
        }
        if let Some(overflow) = spec.overflow {
            node.overflow = overflow;
        }
        // Directional padding (`floating_action_button.dart:831`): the
        // larger start padding follows the reading direction, and the row
        // reverses so the leading icon stays at the start edge in RTL.
        // A label-only extended FAB starts at 20 dp instead of the
        // icon-form leading padding; a theme `extendedPadding` wins.
        node.padding = UiRect::new(
            Val::Px(padding[0]),
            Val::Px(padding[2]),
            Val::Px(padding[1]),
            Val::Px(padding[3]),
        );
        if theme.direction.is_rtl() {
            node.flex_direction = FlexDirection::RowReverse;
        }
        if !spec.expanded {
            node.width = Val::Px(min_width);
            node.padding = UiRect::ZERO;
        }

        let mut surface = ActionSurface::new(node, colors);
        // Standard-density footprint (`RawMaterialButton`'s default
        // `VisualDensity.standard`, `button.dart:70`): the painted tier
        // diameter (no theme-density delta) sits in the 48 dp padded
        // target even under a compact theme.
        surface.tap_footprint_dp =
            standard_tap_footprint_dp(resolve_tap_target_size(theme, spec.tap_target_size));
        surface.corner_radii = match spec.corner_radius_override_dp {
            Some(radius) => [radius; 4],
            None => spec
                .shape
                .map_or([16.0; 4], |shape| shape.clamped_to(height).radii()),
        };
        surface.morph = MorphShapeId::Square;
        surface.a11y = a11y;
        surface.disabled = spec.disabled;
        if spec.child.is_some() {
            surface.label = None;
            surface.icon = None;
        } else {
            surface.label = Some(spec.label.clone());
            surface.icon.clone_from(&spec.icon);
        }
        surface.label_token = geometry.resolved_label_token(spec.size);
        surface.content_gap_dp = geometry.content_gap_dp;
        surface.icon_size_dp = spec
            .icon_size_dp
            .filter(|size| size.is_finite() && *size >= 0.0)
            .unwrap_or_else(|| spec.size.icon_size_dp());
        surface.container_color = spec.background_color;
        surface.content_color = spec.foreground_color;
        surface.enable_feedback = spec.enable_feedback;
        surface.mouse_cursor = spec.mouse_cursor;
        surface.paint_enabled_colors_when_disabled = true;
        // Per-state overlay colours, like the standard FAB (see
        // `Md3Fab::spawn`): `hoverColor`/`focusColor` tint their layers,
        // the pressed layer keeps the plain `highlightColor` grey, and
        // the splash disc paints `splashColor` (`onPrimaryContainer` by
        // default), splash alpha unchanged.
        surface.state_layer_hover_tint = spec.hover_color;
        surface.state_layer_focus_tint = spec.focus_color;
        surface.state_layer_pressed_tint = spec.splash_color;
        surface.pressed_plain_highlight = true;
        surface.splash_token = Some(SemanticToken::OnPrimaryContainer);
        surface.splash_tint = spec.splash_color;

        let parts = spawn_action_parts(commands, parent, theme, surface, false);
        spec.label_entity = parts.label.unwrap_or(Entity::PLACEHOLDER);
        let root = parts.root;
        let mut binding =
            super::fab_theme::extended_fab_geometry_binding(&spec, Some(&geometry), theme);
        binding.painted_entity = Some(parts.painted);
        commands.entity(root).insert((binding, geometry));

        let mut entity = commands.entity(root);
        entity.insert(spec.clone());
        // Extended FABs share the standard FAB's elevation precedence and
        // 6 dp defaults (see `Md3Fab`); the binding replaces the bare one
        // `spawn_action_parts` inserted.
        entity.insert(spec.base_elevation());
        if spec.collapsible {
            entity.observe(on_extended_fab_activate);
        }
        if let Some(child) = spec.child {
            commands.entity(parts.painted).add_child(child);
        }
        if spec.autofocus && !spec.disabled {
            commands.entity(root).insert(AutoFocus);
        }
        if let Some(text) = &spec.tooltip {
            super::buttons::attach_action_tooltip(commands, root, text, theme);
        }

        if !spec.expanded
            && let Some(label) = parts.label
        {
            // Collapsed extended FABs drop the label from layout entirely
            // (`Display::None`, re-audit B03) so the icon centres in the
            // square; `Visibility::Hidden` would keep reserving the
            // label's slot plus the icon gap.
            commands.queue(move |world: &mut World| {
                if let Some(mut label_node) = world.get_mut::<Node>(label) {
                    label_node.display = bevy::ui::Display::None;
                }
            });
        }

        root
    }
}

/// Entity-scoped observer that collapses or expands an extended FAB.
///
/// The repaint itself lives in `apply_extended_fab_state`
/// (`buttons::systems`) so the programmatic `Changed` sync shares it; this
/// observer only flips the flag and emits [`Md3Toggled`].
fn on_extended_fab_activate(
    activate: On<Activate>,
    theme: Option<bevy::ecs::system::Res<Md3Theme>>,
    geometries: Query<&super::fab_theme::Md3ExtendedFabThemeGeometry>,
    mut fabs: Query<(
        &mut ExtendedFab,
        Option<&Md3ActionPaintedSurface>,
        Option<&Md3Disabled>,
    )>,
    mut ui_nodes: Query<&mut Node>,
    mut a11ys: Query<&mut Md3A11yMeta>,
    mut commands: Commands,
) {
    let entity = activate.entity;
    let Ok((mut fab, painted, disabled)) = fabs.get_mut(entity) else {
        return;
    };
    if disabled.is_some() || fab.disabled || !fab.collapsible {
        return;
    }
    fab.expanded.toggle();
    let expanded = fab.expanded;
    // Width/padding describe the painted surface; the outer footprint
    // root keeps its tap-target minima untouched.
    let painted_entity = painted.map_or(entity, |marker| marker.painted);
    let geometry = geometries.get(entity).ok().copied();
    apply_extended_fab_state(
        entity,
        &fab,
        painted_entity,
        &mut ui_nodes,
        &mut a11ys,
        theme.map_or(crate::foundations::theme::LayoutDirection::Ltr, |theme| {
            theme.direction
        }),
        geometry.as_ref(),
    );
    commands.trigger(Md3Toggled {
        entity,
        selected: expanded,
    });
}
