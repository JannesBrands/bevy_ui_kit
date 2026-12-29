//! Material Design 3 floating action buttons (FAB), extended FABs, and the
//! anchored FAB menu.
//!
//! FABs are high-emphasis floating surfaces. The standard FAB is available in
//! four sizes (40/56/80/96 dp) and four colour roles, while the extended FAB
//! adds a visible label and optional collapse/expand behaviour.
//! [`FabMenu`](super::fab_menu::FabMenu) groups related actions behind an
//! expandable, anchored trigger with a dedicated close button.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::input_focus::AutoFocus;
use bevy::prelude::{Color, Val};

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::assets::Md3IconId;
use crate::core::interaction::Md3InteractionState;
use crate::effects::state_layer::Md3BaseElevation;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes::Md3FloatingActionButtonThemeData;
use crate::foundations::elevation::ElevationLevel;
use crate::foundations::shape::{MorphShapeId, ShapeSpec};
use crate::foundations::state_property::{Md3StateProperty, resolve_state_property};
use crate::foundations::theme::Md3Theme;
use bevy_ui_foundation::MouseCursor;

use super::buttons::{
    ActionColors, ActionSurface, Md3TapTargetSize, action_node, resolve_tap_target_size,
    spawn_action_parts, standard_tap_footprint_dp,
};

pub use super::fab_extended::{ExtendedFab, Md3ExtendedFab, Md3ExtendedFabSize};

/// Size of a standard [`Fab`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3FabSize {
    /// Small FAB, `40 dp`.
    Small,
    /// Standard FAB, `56 dp`.
    #[default]
    Standard,
    /// Medium FAB, `80 dp`.
    Medium,
    /// Large FAB, `96 dp`.
    Large,
}

impl Md3FabSize {
    /// Every size in ascending order.
    pub const ALL: [Self; 4] = [Self::Small, Self::Standard, Self::Medium, Self::Large];

    /// Returns the diameter in logical pixels.
    #[must_use]
    pub const fn diameter_dp(self) -> f32 {
        match self {
            Self::Small => 40.0,
            Self::Standard => 56.0,
            Self::Medium => 80.0,
            Self::Large => 96.0,
        }
    }

    /// Returns the icon edge length in logical pixels.
    #[must_use]
    pub const fn icon_size_dp(self) -> f32 {
        match self {
            Self::Small | Self::Standard => 24.0,
            Self::Medium => 28.0,
            Self::Large => 36.0,
        }
    }

    /// Returns the corner radius in logical pixels.
    #[must_use]
    pub const fn corner_radius_dp(self) -> f32 {
        match self {
            Self::Small => 12.0,
            Self::Standard => 16.0,
            Self::Medium => 20.0,
            Self::Large => 28.0,
        }
    }
}

/// Colour role of a FAB container.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3FabColor {
    /// Primary container role.
    #[default]
    Primary,
    /// Secondary container role.
    Secondary,
    /// Tertiary container role.
    Tertiary,
    /// Neutral surface container high role with a primary icon.
    Surface,
}

impl Md3FabColor {
    /// Every colour role in stable declaration order.
    pub const ALL: [Self; 4] = [
        Self::Primary,
        Self::Secondary,
        Self::Tertiary,
        Self::Surface,
    ];

    /// Returns the opaque container role.
    #[must_use]
    pub const fn container_token(self) -> SemanticToken {
        match self {
            Self::Primary => SemanticToken::PrimaryContainer,
            Self::Secondary => SemanticToken::SecondaryContainer,
            Self::Tertiary => SemanticToken::TertiaryContainer,
            Self::Surface => SemanticToken::SurfaceContainerHigh,
        }
    }

    /// Returns the foreground role.
    #[must_use]
    pub const fn content_token(self) -> SemanticToken {
        match self {
            Self::Primary => SemanticToken::OnPrimaryContainer,
            Self::Secondary => SemanticToken::OnSecondaryContainer,
            Self::Tertiary => SemanticToken::OnTertiaryContainer,
            Self::Surface => SemanticToken::Primary,
        }
    }

    /// Returns the state-layer and ripple role.
    #[must_use]
    pub const fn state_layer_token(self) -> SemanticToken {
        self.content_token()
    }
}

/// A standard Material Design 3 floating action button.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Fab {
    /// Diameter tier.
    pub size: Md3FabSize,
    /// Explicit painted-diameter override in logical pixels, mirroring a
    /// host-sized FAB (for example the Flutter gallery's `_fab(diameter:)`,
    /// which paints the small FAB at 48 dp inside its 48 dp tap target
    /// instead of the framework's tight 40 dp). When unset, the tier's
    /// [`Md3FabSize::diameter_dp`] paints.
    pub diameter_override_dp: Option<f32>,
    /// Container colour role.
    pub color: Md3FabColor,
    /// Visible icon.
    pub icon: Md3IconId,
    /// Accessible name overriding the icon.
    pub label: Option<String>,
    /// Tooltip shown on hover/long-press (`FloatingActionButton.tooltip`).
    pub tooltip: Option<String>,
    /// Lowers the resting elevation to level 1.
    pub lowered: bool,
    /// Explicit icon colour that replaces the colour role.
    pub foreground_color: Option<Color>,
    /// Explicit container colour that replaces the colour role.
    pub background_color: Option<Color>,
    /// Explicit focus-state overlay colour (`FloatingActionButton.focusColor`).
    ///
    /// Unset, the FAB washes focus in its `on*` container role at `0.10`
    /// (`floating_action_button.dart` › `_FABDefaultsM3.focusColor`). The
    /// colour's RGB replaces the role for the focus layer; the settled alpha
    /// stays the `0.10` token, like every explicit overlay tint in this crate.
    pub focus_color: Option<Color>,
    /// Explicit hover-state overlay colour (`hoverColor`, default wash
    /// `on*` role at `0.08`). See [`Self::focus_color`] for the RGB/alpha
    /// contract.
    pub hover_color: Option<Color>,
    /// Explicit splash-disc colour (`splashColor`, default
    /// `onPrimaryContainer` at `0.10`). Paints the splash disc only;
    /// the pressed layer keeps the plain `highlightColor` grey, and
    /// the splash *alpha* snapshot stays the pressed token.
    pub splash_color: Option<Color>,
    /// Pre-spawned entity used as the FAB content.
    pub child: Option<Entity>,
    /// Whether the FAB requests initial focus when spawned.
    pub autofocus: bool,
    /// Whether the FAB ignores activation.
    pub disabled: bool,
    /// Tap-target footprint mode (`MaterialTapTargetSize`); `None`
    /// resolves against the theme's `materialTapTargetSize` at spawn. A
    /// mini FAB can shrink-wrap its 40 dp surface instead of padding to
    /// 48 dp.
    pub tap_target_size: Option<Md3TapTargetSize>,
    /// Resting elevation override (`FloatingActionButton.elevation`);
    /// unset, the tier default (`6 dp`, or `1 dp` when `lowered`).
    pub elevation: Option<ElevationLevel>,
    /// Hover elevation override (`hoverElevation`); unset, the generic
    /// one-level raise applies. Resolves below `pressed_elevation` in the
    /// shared elevation precedence (`Md3BaseElevation`), never instead of
    /// it.
    pub hover_elevation: Option<ElevationLevel>,
    /// Pressed elevation override (`highlightElevation`); unset, `6 dp`.
    pub pressed_elevation: Option<ElevationLevel>,
    /// Focused elevation override (`focusElevation`); unset, `6 dp`
    /// (Flutter's `_FABDefaultsM3` focus elevation). Painted through the
    /// shared `Md3BaseElevation` precedence below hovered/pressed.
    pub focused_elevation: Option<ElevationLevel>,
    /// Disabled elevation override (`disabledElevation`); unset, the
    /// resting elevation (Flutter paints disabled FABs unchanged).
    pub disabled_elevation: Option<ElevationLevel>,
    /// Corner radius override in logical pixels (`shape`).
    pub corner_radius_override_dp: Option<f32>,
    /// Node overflow override (`clipBehavior`): `Some(Overflow::clip())`
    /// clips content to the FAB shape.
    pub overflow: Option<bevy::ui::Overflow>,
    /// Theme-resolved container role override
    /// (`FloatingActionButtonThemeData.backgroundColor`,
    /// WP-20-1/F03). An explicit [`Self::background_color`] still wins
    /// for painting; the token keeps the role repaintable through the
    /// theme bindings.
    pub background_token: Option<SemanticToken>,
    /// Theme-resolved content role override
    /// (`FloatingActionButtonThemeData.foregroundColor`).
    pub foreground_token: Option<SemanticToken>,
    /// Theme-resolved corner geometry
    /// (`FloatingActionButtonThemeData.shape`); a
    /// [`Self::corner_radius_override_dp`] still wins.
    pub shape: Option<ShapeSpec>,
    /// Icon glyph edge length override in logical pixels
    /// (`FloatingActionButtonThemeData.iconSize`, WP-24-6); unset,
    /// the size tier's icon size paints.
    pub icon_size_dp: Option<f32>,
    /// Whether activation emits the foundation feedback request
    /// (`FloatingActionButtonThemeData.enableFeedback`, WP-24-6);
    /// `Some(false)` suppresses it, `None` enables it.
    pub enable_feedback: Option<bool>,
    /// Explicit mouse cursor (`FloatingActionButton.mouseCursor`); unset
    /// resolves the theme's `mouseCursor` property and then Flutter's
    /// adaptive clickable default.
    pub mouse_cursor: Option<Md3StateProperty<MouseCursor>>,
}

impl Fab {
    /// Creates a primary FAB with the given icon.
    #[must_use]
    pub const fn new(icon: Md3IconId) -> Self {
        Self {
            size: Md3FabSize::Standard,
            diameter_override_dp: None,
            color: Md3FabColor::Primary,
            icon,
            label: None,
            tooltip: None,
            lowered: false,
            foreground_color: None,
            background_color: None,
            focus_color: None,
            hover_color: None,
            splash_color: None,
            child: None,
            autofocus: false,
            disabled: false,
            tap_target_size: None,
            elevation: None,
            hover_elevation: None,
            pressed_elevation: None,
            focused_elevation: None,
            disabled_elevation: None,
            corner_radius_override_dp: None,
            overflow: None,
            background_token: None,
            foreground_token: None,
            shape: None,
            icon_size_dp: None,
            enable_feedback: None,
            mouse_cursor: None,
        }
    }

    /// Returns the resting elevation (`elevation`, or `1 dp` when lowered,
    /// or the `6 dp` tier default), before any disabled override.
    #[must_use]
    pub(crate) const fn resting_elevation(&self) -> ElevationLevel {
        match self.elevation {
            Some(elevation) => elevation,
            None => {
                if self.lowered {
                    ElevationLevel::Level1
                } else {
                    ElevationLevel::Level3
                }
            }
        }
    }

    /// Returns the semantic colours of this FAB.
    #[must_use]
    pub(crate) const fn colors(&self) -> ActionColors {
        // Flutter paints a disabled FAB exactly like an enabled one — only
        // ink splash and focus are withheld (`floating_action_button.dart:
        // 518-522` disabledElevation falls back to elevation; `:779-813`
        // constant FG/BG) — so `disabled` never changes the colour row,
        // except through an explicit `disabled_elevation` override.
        let resting = self.resting_elevation();
        let elevation = if self.disabled {
            match self.disabled_elevation {
                Some(elevation) => elevation,
                None => resting,
            }
        } else {
            resting
        };
        ActionColors {
            // WP-20-1/F03: a theme-resolved token (stamped on the spec
            // at spawn) wins over the colour role, so the `Changed`
            // sync keeps repainting the theme roles.
            container: Some(match self.background_token {
                Some(token) => token,
                None => self.color.container_token(),
            }),
            content: match self.foreground_token {
                Some(token) => token,
                None => self.color.content_token(),
            },
            border: None,
            state_layer: match self.foreground_token {
                Some(token) => token,
                None => self.color.state_layer_token(),
            },
            state_layer_hover: None,
            state_layer_pressed: None,
            state_layer_focus: None,
            state_layer_focus_alpha: None,
            elevation,
        }
    }

    /// Returns the elevation binding for this spec.
    ///
    /// Every per-state override resolves through the one `Md3BaseElevation`
    /// precedence (disabled > pressed > hovered > focused > resting, Flutter's
    /// `_FABDefaultsM3` elevation resolvers). Unset pressed/focused levels take
    /// their `6 dp` defaults, and an unset hover level keeps the implicit
    /// one-level raise (`6 dp` → `8 dp`).
    #[must_use]
    pub(crate) fn base_elevation(&self) -> Md3BaseElevation {
        fab_base_elevation(
            self.resting_elevation(),
            self.hover_elevation,
            self.pressed_elevation,
            self.focused_elevation,
            self.disabled_elevation,
        )
    }

    /// Returns the accessibility metadata of this FAB.
    #[must_use]
    pub fn a11y_meta(&self) -> Md3A11yMeta {
        let mut meta = Md3A11yMeta::new(Md3A11yRole::Button);
        if let Some(label) = &self.label {
            meta = meta.with_label(label.clone());
        } else if let Some(tooltip) = &self.tooltip {
            meta = meta.with_label(tooltip.clone());
        } else {
            meta = meta.with_label(self.icon.name());
        }
        if self.disabled {
            meta = meta.with_disabled();
        }
        meta
    }
}

/// Builds the FAB elevation binding from a resting level and the per-state overrides.
///
/// Shared by the standard and extended FAB spawns and their `Changed` syncs so
/// every repaint resolves the same precedence. Unset pressed/focused levels take
/// Flutter's `6 dp` defaults (`floating_action_button.dart` › `_FABDefaultsM3`);
/// unset hover/disabled levels stay unset (implicit hover raise, disabled falls
/// back to resting).
pub(crate) fn fab_base_elevation(
    resting: ElevationLevel,
    hover: Option<ElevationLevel>,
    pressed: Option<ElevationLevel>,
    focused: Option<ElevationLevel>,
    disabled: Option<ElevationLevel>,
) -> Md3BaseElevation {
    let mut binding = Md3BaseElevation::new(resting)
        .with_pressed_level(pressed.unwrap_or(ElevationLevel::Level3))
        .with_focused_level(focused.unwrap_or(ElevationLevel::Level3));
    if let Some(hover) = hover {
        binding = binding.with_hover_level(hover);
    }
    if let Some(disabled) = disabled {
        binding = binding.with_disabled_level(disabled);
    }
    binding
}

/// Fluent builder for [`Fab`].
///
/// There is no `onPressed` callback field (Flutter's builder-shaped
/// callbacks break the cloneable spec facade): observe the ECS events
/// instead — `Activate` for activation and `Md3LongPress` for long
/// presses.
#[derive(Debug, Clone, PartialEq)]
pub struct Md3Fab {
    /// The component produced by the builder.
    pub spec: Fab,
    theme_data: Option<Md3FloatingActionButtonThemeData>,
}

impl Md3Fab {
    /// Starts a primary FAB with the given icon.
    #[must_use]
    pub const fn new(icon: Md3IconId) -> Self {
        Self {
            spec: Fab::new(icon),
            theme_data: None,
        }
    }

    /// Sets the diameter tier.
    #[must_use]
    pub const fn size(mut self, size: Md3FabSize) -> Self {
        self.spec.size = size;
        self
    }

    /// Overrides the painted diameter in logical pixels, mirroring a
    /// host-sized `FloatingActionButton` (for example the Flutter
    /// gallery's `_fab(diameter: 48)` small-FAB demo). The tap-target
    /// footprint follows the override like any other diameter.
    #[must_use]
    pub const fn diameter_dp(mut self, diameter_dp: f32) -> Self {
        self.spec.diameter_override_dp = Some(diameter_dp);
        self
    }

    /// Sets the container colour role.
    #[must_use]
    pub const fn color(mut self, color: Md3FabColor) -> Self {
        self.spec.color = color;
        self
    }

    /// Sets the accessible name.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.spec.label = Some(label.into());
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

    /// Lowers the resting elevation.
    #[must_use]
    pub const fn lowered(mut self, lowered: bool) -> Self {
        self.spec.lowered = lowered;
        self
    }

    /// Overrides the icon colour.
    ///
    /// Mirrors Flutter's `FloatingActionButton.foregroundColor`.
    #[must_use]
    pub const fn foreground_color(mut self, color: Color) -> Self {
        self.spec.foreground_color = Some(color);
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

    /// Overrides the focus-state overlay colour
    /// (`FloatingActionButton.focusColor`); see [`Fab::focus_color`].
    #[must_use]
    pub const fn focus_color(mut self, color: Color) -> Self {
        self.spec.focus_color = Some(color);
        self
    }

    /// Overrides the hover-state overlay colour (`hoverColor`); see
    /// [`Fab::hover_color`].
    #[must_use]
    pub const fn hover_color(mut self, color: Color) -> Self {
        self.spec.hover_color = Some(color);
        self
    }

    /// Overrides the pressed-state overlay colour (`splashColor`); see
    /// [`Fab::splash_color`].
    #[must_use]
    pub const fn splash_color(mut self, color: Color) -> Self {
        self.spec.splash_color = Some(color);
        self
    }

    /// Uses a pre-spawned entity as the FAB content.
    ///
    /// The ECS equivalent of Flutter's arbitrary `child` widget.
    #[must_use]
    pub const fn child(mut self, child: Entity) -> Self {
        self.spec.child = Some(child);
        self
    }

    /// Requests initial focus when the FAB is spawned.
    #[must_use]
    pub const fn autofocus(mut self, autofocus: bool) -> Self {
        self.spec.autofocus = autofocus;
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

    /// Overrides the resting elevation (`FloatingActionButton.elevation`).
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.spec.elevation = Some(elevation);
        self
    }

    /// Overrides the hover elevation (`hoverElevation`).
    #[must_use]
    pub const fn hover_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.spec.hover_elevation = Some(elevation);
        self
    }

    /// Overrides the pressed elevation (`highlightElevation`).
    #[must_use]
    pub const fn pressed_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.spec.pressed_elevation = Some(elevation);
        self
    }

    /// Overrides the focused elevation (`focusElevation`, default `6 dp`).
    ///
    /// Paints through the shared elevation precedence (below hovered and
    /// pressed, above resting) like Flutter's `_FABDefaultsM3`.
    #[must_use]
    pub const fn focused_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.spec.focused_elevation = Some(elevation);
        self
    }

    /// Overrides the disabled elevation (`disabledElevation`).
    #[must_use]
    pub const fn disabled_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.spec.disabled_elevation = Some(elevation);
        self
    }

    /// Overrides the corner radius in logical pixels (`shape`).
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
    /// (`iconSize`, WP-24-6); see [`Fab::icon_size_dp`].
    #[must_use]
    pub const fn icon_size_dp(mut self, size_dp: f32) -> Self {
        self.spec.icon_size_dp = Some(size_dp);
        self
    }

    /// Sets whether activation emits the foundation feedback
    /// request (`enableFeedback`, WP-24-6); see
    /// [`Fab::enable_feedback`].
    #[must_use]
    pub const fn enable_feedback(mut self, enable_feedback: bool) -> Self {
        self.spec.enable_feedback = Some(enable_feedback);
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

    /// Spawns the FAB under `parent` and returns its entity.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive FAB spawn with palette, geometry binding, tooltip, autofocus, and child wiring"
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
        // default. The resolved tokens land on the spec so the
        // `Changed<Fab>` sync keeps repainting them.
        let theme_data = theme_data
            .unwrap_or_default()
            .filled_from_opt(theme.floating_action_button_theme.as_ref());
        {
            let interaction = Md3InteractionState {
                disabled: spec.disabled,
                ..Md3InteractionState::new()
            };
            if spec.background_color.is_none() && spec.background_token.is_none() {
                spec.background_token =
                    resolve_state_property(None, theme_data.background_color.as_ref(), interaction)
                        .copied();
            }
            if spec.foreground_color.is_none() && spec.foreground_token.is_none() {
                spec.foreground_token =
                    resolve_state_property(None, theme_data.foreground_color.as_ref(), interaction)
                        .copied();
            }
            spec.elevation = spec.elevation.or(theme_data.elevation);
            spec.focused_elevation = spec.focused_elevation.or(theme_data.focused_elevation);
            spec.hover_elevation = spec.hover_elevation.or(theme_data.hover_elevation);
            spec.pressed_elevation = spec.pressed_elevation.or(theme_data.pressed_elevation);
            spec.disabled_elevation = spec.disabled_elevation.or(theme_data.disabled_elevation);
            // WP-24-6: the theme overlay colours and slots fill the
            // spec fields of the same names under explicit widget
            // colours.
            spec.focus_color = spec.focus_color.or(theme_data.focus_color);
            spec.hover_color = spec.hover_color.or(theme_data.hover_color);
            spec.splash_color = spec.splash_color.or(theme_data.splash_color);
            spec.icon_size_dp = spec.icon_size_dp.or(theme_data.icon_size_dp);
            spec.enable_feedback = spec.enable_feedback.or(theme_data.enable_feedback);
            spec.mouse_cursor = spec.mouse_cursor.or(theme_data.mouse_cursor);
            if spec.corner_radius_override_dp.is_none() && spec.shape.is_none() {
                spec.shape = theme_data.shape;
            }
        }
        let (painted_width_dp, painted_height_dp) =
            super::fab_theme::fab_painted_size(spec.size, spec.diameter_override_dp, &theme_data);
        let colors = spec.colors();
        let a11y = spec.a11y_meta();

        let mut node = action_node(painted_height_dp, painted_width_dp, [0.0; 4]);
        node.width = Val::Px(painted_width_dp);
        node.height = Val::Px(painted_height_dp);
        if let Some(overflow) = spec.overflow {
            node.overflow = overflow;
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
            None => spec.shape.map_or_else(
                || [spec.size.corner_radius_dp(); 4],
                |shape| {
                    shape
                        .clamped_to(painted_width_dp.min(painted_height_dp))
                        .radii()
                },
            ),
        };
        surface.morph = MorphShapeId::Square;
        surface.a11y = a11y;
        surface.disabled = spec.disabled;
        if spec.child.is_some() {
            surface.icon = None;
        } else {
            surface.icon = Some(spec.icon.clone());
        }
        surface.icon_size_dp = spec
            .icon_size_dp
            .filter(|size| size.is_finite() && *size >= 0.0)
            .unwrap_or_else(|| spec.size.icon_size_dp());
        surface.enable_feedback = spec.enable_feedback;
        surface.mouse_cursor = spec.mouse_cursor;
        surface.paint_enabled_colors_when_disabled = true;
        surface.container_color = spec.background_color;
        surface.content_color = spec.foreground_color;
        // Per-state overlay colours (`focusColor`/`hoverColor`/
        // `splashColor`): hover and focus tint their own layers. The
        // FAB's `RawMaterialButton` InkWell passes no `highlightColor`
        // (`button.dart:400-403`), so the pressed layer keeps Flutter's
        // plain highlight (`ThemeData.highlightColor` grey) while the
        // splash disc paints the `splashColor` (`onPrimaryContainer` by
        // default, `fab_defaults_m3.g.dart:38`); the splash-alpha
        // snapshot is deliberately unchanged (plan WP-6 step 4).
        surface.state_layer_hover_tint = spec.hover_color;
        surface.state_layer_focus_tint = spec.focus_color;
        surface.state_layer_pressed_tint = spec.splash_color;
        surface.pressed_plain_highlight = true;
        surface.splash_token = Some(SemanticToken::OnPrimaryContainer);
        surface.splash_tint = spec.splash_color;

        let parts = spawn_action_parts(commands, parent, theme, surface, false);
        let root = parts.root;
        // WP-29-1/B18: stamp the runtime density/tap-target geometry
        // binding alongside the per-state elevation override the way the
        // extended FAB does. The painted entity owns the tier square; the
        // outer footprint follows the effective theme's tap-target policy
        // while the FAB pins `VisualDensity.standard`.
        let mut geometry_binding = super::fab_theme::standard_fab_geometry_binding(
            painted_width_dp,
            painted_height_dp,
            &spec,
            theme,
        );
        geometry_binding.painted_entity = Some(parts.painted);
        // Every per-state elevation override (hover, pressed/focused at
        // their 6 dp defaults, disabled) resolves through the one base
        // binding, so an explicit `hoverElevation` never drops the
        // pressed level the way the legacy exclusive hover channel did
        // (re-audit A05). The binding is inserted while disabled too,
        // matching Flutter's elevation resolution.
        commands
            .entity(root)
            .insert((spec.base_elevation(), geometry_binding));
        if let Some(child) = spec.child {
            commands.entity(parts.painted).add_child(child);
        }
        if spec.autofocus && !spec.disabled {
            commands.entity(root).insert(AutoFocus);
        }
        if let Some(text) = &spec.tooltip {
            super::buttons::attach_action_tooltip(commands, root, text, theme);
        }
        commands.entity(root).insert(spec);
        root
    }
}

/// Spawns a standard FAB.
#[must_use]
pub fn md_fab(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    icon: Md3IconId,
) -> Entity {
    Md3Fab::new(icon).spawn(commands, parent, theme)
}
