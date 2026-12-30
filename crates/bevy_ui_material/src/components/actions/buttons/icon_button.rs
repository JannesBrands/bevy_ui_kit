//! Icon-only Material Design 3 buttons: the [`IconButton`] spec, the
//! [`Md3IconButton`] builder, its spawn path, and tooltip attachment.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::input_focus::AutoFocus;
use bevy::picking::Pickable;
use bevy::prelude::Visibility;
use bevy::prelude::{
    AlignItems, BackgroundColor, BorderRadius, Color, FlexDirection, JustifyContent, Node, Text,
    TextColor, UiRect, Val,
};
use bevy::text::{FontSize, TextFont};
use bevy::ui::InteractionDisabled;
use bevy_ui_foundation::UiOpacity;
use bevy_ui_foundation::display::{BaseBackgroundColor, BaseTextColor};
use bevy_ui_foundation::input::{
    AnchorAlign, AnchorSide, OverlayAnchorPlacement, OverlayFlipToFit, OverlayPortal,
};
use bevy_ui_foundation::numeric::non_negative_or;

use crate::components::communication::{
    Md3Tooltip, Md3TooltipState, Md3TooltipSurface, TOOLTIP_DESKTOP_HORIZONTAL_PADDING_DP,
    TOOLTIP_DESKTOP_MIN_HEIGHT_DP, TOOLTIP_TOUCH_FONT_SIZE_SP, TOOLTIP_TOUCH_HORIZONTAL_PADDING_DP,
    TOOLTIP_TOUCH_MIN_HEIGHT_DP, tooltip_portal_main_axis_offset,
};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::assets::Md3IconId;
use crate::core::states::{Md3Disabled, Md3Selected};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::ElevationLevel;
use crate::foundations::theme::Md3Theme;
use crate::foundations::theme_geometry_sync::Md3ThemeGeometryBinding;
use crate::foundations::typography::{ThemeTypography, TypeScaleToken};
use crate::foundations::visual_density::Md3VisualDensity;

use super::footprint::{
    action_node, footprint_dp_for_density, resolve_tap_target_size, standard_tap_footprint_dp,
};
use super::icon_actions::{on_icon_button_activate, on_icon_button_selected_icon};
use super::icon_types::{Md3IconButtonConstraints, Md3IconButtonVariant, Md3IconButtonWidth};
use super::surface::{ActionColors, ActionSurface, spawn_action_parts};
use super::types::{Md3ActionShape, Md3ButtonShape, Md3ButtonSize, Md3TapTargetSize, ToggleState};

/// A Material Design 3 icon button.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct IconButton {
    /// Icon shown in the button.
    pub icon: Md3IconId,
    /// Visual emphasis.
    pub variant: Md3IconButtonVariant,
    /// Size tier.
    pub size: Md3ButtonSize,
    /// Corner treatment.
    pub shape: Md3ButtonShape,
    /// Width tier.
    pub width: Md3IconButtonWidth,
    /// Explicit painted-height override in logical pixels, mirroring a
    /// Flutter `ButtonStyle.minimumSize`/`fixedSize` height.
    ///
    /// Overrides the painted ink surface height for every variant, including
    /// the standard variant's transparent ripple surface. When unset, the size
    /// tier's [`Md3ButtonSize::height_dp`] paints.
    ///
    /// Hosts mirroring the Flutter gallery's `_iconButtonStyle`
    /// (`fixedSize: Size(48, hitHeight)`, `actions.dart`) pass the tier's
    /// hit height here (and [`Self::painted_width_dp`] `48`) so the surface
    /// fills the hit box.
    pub painted_height_dp: Option<f32>,
    /// Explicit painted-width override in logical pixels (see
    /// [`Self::painted_height_dp`]).
    ///
    /// When unset but a painted height is overridden, the width follows the
    /// height (the square standard-width tiers paint `height x height`);
    /// otherwise the tier's expressive `minimumSize` width for
    /// [`Self::width`] paints ([`Md3IconButtonWidth::painted_width_dp`]).
    pub painted_width_dp: Option<f32>,
    /// Explicit horizontal padding override in logical pixels.
    ///
    /// Applied on each side in place of the size-derived default
    /// (`size.horizontal_padding_dp() * 0.5`, which reproduces Flutter's
    /// default 8 dp padding at the small tier). The Flutter gallery's
    /// `_iconButtonStyle` overrides padding to zero inside its fixed-size
    /// box; hosts mirroring that style pass `Some(0.0)`.
    pub padding_dp: Option<f32>,
    /// Toggle behaviour and current selected state.
    pub toggle_state: ToggleState,
    /// Alternative glyph shown while the button is selected.
    ///
    /// Mirrors Flutter's `IconButton.selectedIcon`: like Flutter's filled
    /// counterpart codepoints (`Icons.check_box`, `Icons.star`), the glyph
    /// paints in its filled Material Symbols design (`FILL` at `1.0`, see
    /// [`Self::shows_filled_selected_icon`]). When `None`, the button keeps
    /// [`Self::icon`] (outline design) selected.
    pub selected_icon: Option<Md3IconId>,
    /// Accessible name overriding the icon.
    pub label: Option<String>,
    /// Tooltip shown on hover/long-press (`IconButton.tooltip`).
    pub tooltip: Option<String>,
    /// Explicit icon colour that replaces the variant foreground.
    pub color: Option<Color>,
    /// Pre-spawned entity used as the icon content.
    pub child: Option<Entity>,
    /// Whether the button requests initial focus when spawned.
    pub autofocus: bool,
    /// Whether the button ignores activation.
    pub disabled: bool,
    /// Tap-target footprint mode (`MaterialTapTargetSize`); `None`
    /// resolves against the theme's `materialTapTargetSize` at spawn.
    pub tap_target_size: Option<Md3TapTargetSize>,
    /// Optional painted-size constraints (`IconButton.constraints`,
    /// `icon_button.dart:535-553`).
    ///
    /// The minima become the painted node's `min_width`/`min_height` (in
    /// place of the tier size) and the maxima its
    /// `max_width`/`max_height`, mirroring Flutter's mapping onto
    /// `minimumSize`/`maximumSize` (`icon_button.dart:721-726`).
    ///
    /// The padded tap target still floors the outer footprint at 48 dp
    /// around a smaller painted surface; only `shrinkWrap` lets the
    /// footprint follow the constraints down. Like the painted-size
    /// overrides above, this is a spawn-time snapshot.
    ///
    /// Flutter's `splashRadius` parameter has no M3 effect (the M3 defaults
    /// resolve no splash radius), so this crate deliberately exposes no
    /// splash-radius field.
    pub constraints: Option<Md3IconButtonConstraints>,
    /// Flat per-instance style overrides (`Md3ButtonStyle`).
    pub style: super::style::Md3ButtonStyle,
}

impl IconButton {
    /// Creates a standard icon button.
    #[must_use]
    pub const fn new(icon: Md3IconId) -> Self {
        Self {
            icon,
            variant: Md3IconButtonVariant::Standard,
            // The M3/expressive default icon button is the 40 dp surface with
            // 8 dp padding inside a 48 dp target
            // (`icon_button.dart` › `_IconButtonDefaultsM3`: padding 8,
            // minimumSize 40x40; `icon_button_defaults_m3e.g.dart` defaults to
            // `ButtonSizeVariant.small`).
            size: Md3ButtonSize::Small,
            shape: Md3ButtonShape::Round,
            width: Md3IconButtonWidth::Default,
            painted_height_dp: None,
            painted_width_dp: None,
            padding_dp: None,
            toggle_state: ToggleState::NotToggleable,
            selected_icon: None,
            label: None,
            tooltip: None,
            color: None,
            child: None,
            autofocus: false,
            disabled: false,
            tap_target_size: None,
            constraints: None,
            style: super::style::Md3ButtonStyle::empty(),
        }
    }

    /// Returns `true` when activation toggles the selection state.
    #[must_use]
    pub const fn is_toggleable(&self) -> bool {
        self.toggle_state.is_toggleable()
    }

    /// Returns `true` when this toggle button is currently selected.
    #[must_use]
    pub const fn is_selected(&self) -> bool {
        self.toggle_state.is_selected()
    }

    /// Returns the glyph currently shown by the button.
    #[must_use]
    pub fn effective_icon(&self) -> &Md3IconId {
        if self.toggle_state.is_selected() {
            self.selected_icon.as_ref().unwrap_or(&self.icon)
        } else {
            &self.icon
        }
    }

    /// Returns `true` when the glyph on show is the filled design of
    /// [`Self::selected_icon`].
    ///
    /// Flutter's `IconButton.selectedIcon` is the filled counterpart of the
    /// resting icon (`Icons.star_border` → `Icons.star`,
    /// `Icons.check_box_outline_blank` → `Icons.check_box`): a solid glyph
    /// whose interior cut-outs (`check_box`'s check) show the container
    /// colour. Material Symbols carries both designs in one codepoint, so
    /// the filled design is requested through the `FILL` font variation
    /// exactly while the explicit `selected_icon` is displayed.
    ///
    /// A toggle without a `selected_icon` keeps showing its resting
    /// (outline) glyph while selected — like the gallery's "Star selected"
    /// `star_border` specimen, whose interior stays transparent in Flutter
    /// — so selection alone never fills the glyph.
    #[must_use]
    pub const fn shows_filled_selected_icon(&self) -> bool {
        self.toggle_state.is_selected() && self.selected_icon.is_some()
    }

    /// Returns the painted height of this icon button in logical pixels.
    ///
    /// Every variant paints its `minimumSize` surface for ink purposes —
    /// `40` dp at Small/Baseline (`icon_button_defaults_m3.g.dart` ›
    /// `minimumSize`: `Size(40, 40)`), and the expressive
    /// `32/40/56/96/136` dp heights (`icon_button_defaults_m3e.g.dart` ›
    /// `minimumSize`) — unless [`Self::painted_height_dp`] overrides it.
    /// The 48 dp tap target is padded *outside* that surface (see
    /// `action_node`), never painted.
    ///
    /// The transparent standard variant paints the same surface for its
    /// ripple/wash (radius `20`, not the 48 dp hit box), exactly like
    /// Flutter's 40 dp `Material` centred in the tap target
    /// (`button_style_button.dart:595-613`).
    #[must_use]
    pub const fn effective_painted_height_dp(&self) -> f32 {
        match self.painted_height_dp {
            Some(height) => height,
            None => self.size.height_dp(),
        }
    }

    /// Returns the painted width of this icon button in logical pixels.
    ///
    /// The explicit [`Self::painted_width_dp`] override, else the overridden
    /// painted height (the square standard-width tiers), else the tier's
    /// `minimumSize` width for [`Self::width`]
    /// ([`Md3IconButtonWidth::painted_width_dp`]) — for the standard variant
    /// too, whose ink surface is the same 40 dp box at Small/Baseline.
    #[must_use]
    pub const fn effective_painted_width_dp(&self) -> f32 {
        if let Some(width) = self.painted_width_dp {
            width
        } else if let Some(height) = self.painted_height_dp {
            height
        } else {
            self.width.painted_width_dp(self.size)
        }
    }

    /// Returns the resting corner radii of this icon button.
    ///
    /// Round variants resolve against the painted height, exactly like
    /// Flutter's `StadiumBorder`/`CircleBorder` resolves against the painted
    /// `Material` (a Small button of any variant is a `40x40` circle of
    /// radius `20`, not half of its 48 dp tap target); square variants keep
    /// the tier's square radius.
    #[must_use]
    pub const fn effective_corner_radii_dp(&self) -> [f32; 4] {
        let radius = match self.shape {
            Md3ButtonShape::Round => self.effective_painted_height_dp() * 0.5,
            Md3ButtonShape::Square => self.size.square_corner_dp(),
        };
        [radius; 4]
    }

    /// Returns the semantic colours for this icon button.
    #[must_use]
    pub(crate) const fn colors(&self) -> ActionColors {
        if self.disabled {
            // M3 disabled icon buttons are `onSurface` tints: filled/tonal
            // containers 12 %, outlined borders 12 %, content 38 %
            // (`icon_button.dart` › `_IconButtonDefaultsM3`).
            return ActionColors {
                container: if matches!(
                    self.variant,
                    Md3IconButtonVariant::Filled | Md3IconButtonVariant::Tonal
                ) || (matches!(self.variant, Md3IconButtonVariant::Outlined)
                    && self.toggle_state.is_selected())
                {
                    // `_OutlinedIconButtonDefaultsM3.backgroundColor` keeps the
                    // 12 % `onSurface` tint for a disabled *selected* outlined
                    // toggle; unselected outlined toggles stay transparent.
                    Some(SemanticToken::OnSurface)
                } else {
                    None
                },
                content: SemanticToken::OnSurface,
                border: if matches!(self.variant, Md3IconButtonVariant::Outlined)
                    && !self.toggle_state.is_selected()
                {
                    Some(SemanticToken::OnSurface)
                } else {
                    None
                },
                state_layer: SemanticToken::OnSurface,
                state_layer_hover: None,
                state_layer_pressed: None,
                state_layer_focus: None,
                state_layer_focus_alpha: None,
                elevation: ElevationLevel::Level0,
            };
        }
        let (container, content, border) = match (self.variant, self.toggle_state) {
            // M3 Expressive toggles: `filled`/`tonal` unselected buttons use
            // the neutral `surfaceContainerHighest` container, and an outlined
            // toggle inverts to `inverseSurface`/`inverseOnSurface` instead of
            // keeping the transparent outlined surface
            // (`filled_icon_button_defaults_m3.g.dart`,
            // `filled_tonal_icon_button_defaults_m3.g.dart`,
            // `outlined_icon_button_defaults_m3.g.dart`).
            (Md3IconButtonVariant::Outlined, ToggleState::Toggleable { selected: true }) => (
                Some(SemanticToken::InverseSurface),
                SemanticToken::InverseOnSurface,
                None,
            ),
            (Md3IconButtonVariant::Filled, ToggleState::Toggleable { selected: false }) => (
                Some(SemanticToken::SurfaceContainerHighest),
                SemanticToken::Primary,
                None,
            ),
            (Md3IconButtonVariant::Tonal, ToggleState::Toggleable { selected: false }) => (
                Some(SemanticToken::SurfaceContainerHighest),
                SemanticToken::OnSurfaceVariant,
                None,
            ),
            (Md3IconButtonVariant::Standard, ToggleState::Toggleable { selected: true }) => {
                (None, SemanticToken::Primary, None)
            }
            _ => (
                self.variant.container_token(),
                self.variant.content_token(),
                self.variant.border_token(),
            ),
        };
        // The per-state overlay matrix, transcribed from the four M3
        // default resolvers (`icon_button.dart:1086-1108` standard,
        // `:1217-1243` filled, `:1359-1385` tonal, `:1498-1520` outlined):
        // every variant except outlined washes hover/focus/pressed in its
        // foreground role, while an unselected outlined toggle washes
        // hover and focus in `onSurfaceVariant` but pressed in
        // `onSurface`, both outlined selection states wash focus at
        // `0.08` instead of the `0.10` token, and a selected outlined
        // toggle washes in `onInverseSurface`. The single `state_layer`
        // keeps its historical pressed-winner role for the unselected
        // outlined row; the per-state fields carry the full matrix.
        let (state_layer_hover, state_layer_pressed, state_layer_focus, state_layer_focus_alpha) =
            match (self.variant, self.toggle_state) {
                (Md3IconButtonVariant::Outlined, ToggleState::Toggleable { selected: true }) => (
                    Some(SemanticToken::InverseOnSurface),
                    Some(SemanticToken::InverseOnSurface),
                    Some(SemanticToken::InverseOnSurface),
                    Some(0.08),
                ),
                (Md3IconButtonVariant::Outlined, _) => (
                    Some(SemanticToken::OnSurfaceVariant),
                    Some(SemanticToken::OnSurface),
                    Some(SemanticToken::OnSurfaceVariant),
                    Some(0.08),
                ),
                _ => (Some(content), Some(content), Some(content), None),
            };
        let state_layer = if matches!(self.variant, Md3IconButtonVariant::Outlined)
            && !self.toggle_state.is_selected()
        {
            SemanticToken::OnSurface
        } else {
            content
        };
        let elevation = match self.style.elevation {
            Some(elevation) => elevation,
            None => self.variant.elevation(),
        };
        ActionColors {
            container,
            content,
            border,
            state_layer,
            state_layer_hover,
            state_layer_pressed,
            state_layer_focus,
            state_layer_focus_alpha,
            elevation,
        }
    }

    /// Returns the accessibility metadata for this icon button.
    #[must_use]
    pub fn a11y_meta(&self) -> Md3A11yMeta {
        let mut meta = Md3A11yMeta::new(Md3A11yRole::Button);
        if self.toggle_state.is_selected() {
            meta = meta.with_selected();
        }
        // Flutter icon buttons expose `selected` only — never a checked
        // (`toggled`) state (`icon_button.dart:951`).
        if let Some(label) = &self.label {
            meta = meta.with_label(label.clone());
        } else if let Some(tooltip) = &self.tooltip {
            meta = meta.with_label(tooltip.clone());
        } else {
            meta = meta.with_label(self.effective_icon().name());
        }
        if self.disabled {
            meta = meta.with_disabled();
        }
        meta
    }
}

/// Fluent builder for [`IconButton`].
///
/// There is no `onPressed` callback field (Flutter's builder-shaped
/// callbacks break the cloneable spec facade): observe the ECS events
/// instead — `Activate` for activation, `Md3Toggled` for toggle flips,
/// and `Md3LongPress` for long presses.
#[derive(Debug, Clone, PartialEq)]
pub struct Md3IconButton {
    /// The component produced by the builder.
    pub spec: IconButton,
    theme_data: Option<crate::foundations::component_themes_buttons::Md3IconButtonThemeData>,
}

impl Md3IconButton {
    /// Starts a standard icon button.
    #[must_use]
    pub const fn new(icon: Md3IconId) -> Self {
        Self {
            spec: IconButton::new(icon),
            theme_data: None,
        }
    }

    /// Sets the visual emphasis.
    #[must_use]
    pub const fn variant(mut self, variant: Md3IconButtonVariant) -> Self {
        self.spec.variant = variant;
        self
    }

    /// Sets the size tier.
    #[must_use]
    pub const fn size(mut self, size: Md3ButtonSize) -> Self {
        self.spec.size = size;
        self
    }

    /// Sets the corner treatment.
    #[must_use]
    pub const fn shape(mut self, shape: Md3ButtonShape) -> Self {
        self.spec.shape = shape;
        self
    }

    /// Sets the width tier.
    #[must_use]
    pub const fn width(mut self, width: Md3IconButtonWidth) -> Self {
        self.spec.width = width;
        self
    }

    /// Overrides the painted height in logical pixels, mirroring a
    /// Flutter `ButtonStyle` whose `minimumSize`/`fixedSize` height is set
    /// explicitly.
    ///
    /// Overrides the painted ink surface for every variant. When unset, the
    /// size tier's framework height paints (`40` dp at Small/Baseline,
    /// `32/40/56/96/136` dp expressively) inside the padded tap target.
    #[must_use]
    pub const fn painted_height_dp(mut self, height_dp: f32) -> Self {
        self.spec.painted_height_dp = Some(height_dp);
        self
    }

    /// Overrides the painted width in logical pixels (see
    /// [`Self::painted_height_dp`]). Mirrors the width half of Flutter's
    /// gallery `fixedSize: Size(48, hitHeight)` (`actions.dart` ›
    /// `_iconButtonStyle`), which is not square above the Medium tier.
    #[must_use]
    pub const fn painted_width_dp(mut self, width_dp: f32) -> Self {
        self.spec.painted_width_dp = Some(width_dp);
        self
    }

    /// Overrides the horizontal padding (per side, logical pixels) instead
    /// of the size-derived default. Zero mirrors a Flutter `ButtonStyle`
    /// with `padding: EdgeInsets.zero` inside a fixed-size box.
    #[must_use]
    pub const fn padding_dp(mut self, padding_dp: f32) -> Self {
        self.spec.padding_dp = Some(padding_dp);
        self
    }

    /// Makes the button a toggle button in the given initial state.
    #[must_use]
    pub const fn toggle(mut self, selected: bool) -> Self {
        self.spec.toggle_state = ToggleState::Toggleable { selected };
        self
    }

    /// Sets the initial selected state.
    ///
    /// Selecting a not-yet-toggleable button promotes it to toggleable (see
    /// [`ToggleState::with_selected`]): there is no frozen selected state.
    #[must_use]
    pub const fn selected(mut self, selected: bool) -> Self {
        self.spec.toggle_state = self.spec.toggle_state.with_selected(selected);
        self
    }

    /// Sets the alternative glyph shown while the button is selected.
    ///
    /// Mirrors Flutter's `IconButton.selectedIcon`: the glyph paints in its
    /// filled Material Symbols design while selected (see
    /// [`IconButton::shows_filled_selected_icon`]).
    #[must_use]
    pub fn selected_icon(mut self, icon: Md3IconId) -> Self {
        self.spec.selected_icon = Some(icon);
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
    /// Mirrors Flutter's `IconButton.tooltip`, which wraps the button in a
    /// `Tooltip` with the default zero hover delay (`tooltip.dart`).
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.spec.tooltip = Some(tooltip.into());
        self
    }

    /// Overrides the icon colour.
    ///
    /// Mirrors Flutter's `IconButton.color` / `ButtonStyle.iconColor`.
    #[must_use]
    pub const fn color(mut self, color: Color) -> Self {
        self.spec.color = Some(color);
        self
    }

    /// Uses a pre-spawned entity as the icon content.
    ///
    /// The ECS equivalent of Flutter's arbitrary `icon` widget.
    #[must_use]
    pub const fn child(mut self, child: Entity) -> Self {
        self.spec.child = Some(child);
        self
    }

    /// Requests initial focus when the button is spawned.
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

    /// Sets the tap-target footprint mode (`MaterialTapTargetSize`), so a
    /// compact icon button can shrink its layout footprint to the painted
    /// size (Flutter `IconButton` constraints below 48 dp,
    /// `icon_button.dart:186-213`), overriding the theme's
    /// `materialTapTargetSize` for this button.
    #[must_use]
    pub const fn tap_target_size(mut self, tap_target_size: Md3TapTargetSize) -> Self {
        self.spec.tap_target_size = Some(tap_target_size);
        self
    }

    /// Sets the painted-size constraints (`IconButton.constraints`); see
    /// [`IconButton::constraints`]. A padded tap target still reserves
    /// the 48 dp footprint around a smaller painted surface.
    #[must_use]
    pub const fn constraints(mut self, constraints: Md3IconButtonConstraints) -> Self {
        self.spec.constraints = Some(constraints);
        self
    }

    /// Applies flat per-instance style overrides (`Md3ButtonStyle`); the
    /// direct `color` field above wins over the style's icon colour.
    #[must_use]
    pub const fn style(mut self, style: super::style::Md3ButtonStyle) -> Self {
        self.spec.style = style;
        self
    }

    /// Sets the icon-button component-theme overrides
    /// (`IconButtonThemeData`, WP-24-6/B02): its style resolves
    /// under the widget style above and the direct `color` field,
    /// and over `Md3Theme.icon_button_theme` (`widget > builder
    /// theme > Md3Theme field > M3 default`).
    #[must_use]
    pub const fn theme_data(
        mut self,
        theme_data: crate::foundations::component_themes_buttons::Md3IconButtonThemeData,
    ) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Spawns the icon button under `parent` and returns its entity.
    #[must_use]
    pub fn spawn(
        self,
        commands: &mut Commands<'_, '_>,
        parent: Entity,
        theme: &Md3Theme,
    ) -> Entity {
        // Filled, tonal, and outlined icon buttons round against their
        // painted `minimumSize` height (a Small filled button is a 40 dp
        // circle); the transparent standard variant keeps its hit-target
        // box radius.
        let corner_radii = self.spec.effective_corner_radii_dp();
        self.spawn_with_layout(commands, parent, theme, corner_radii)
    }

    /// Spawns the icon button with explicit corner radii.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of geometry, palette, style overrides, and observers"
    )]
    pub(crate) fn spawn_with_layout(
        self,
        commands: &mut Commands<'_, '_>,
        parent: Entity,
        theme: &Md3Theme,
        corner_radii: [f32; 4],
    ) -> Entity {
        let Self {
            mut spec,
            theme_data,
        } = self;
        // WP-24-6/B02 precedence (see `Md3CommonButton`): widget
        // style > builder theme > `Md3Theme.icon_button_theme` >
        // M3 defaults; the resolved style lands on the spec.
        let builder_style = theme_data.and_then(|theme_data| theme_data.style);
        let theme_style = theme
            .icon_button_theme
            .as_ref()
            .and_then(|theme_data| theme_data.style);
        spec.style = spec
            .style
            .filled_from_opt(builder_style.as_ref())
            .filled_from_opt(theme_style.as_ref());
        let size = spec.size;
        let style = spec.style;
        let spawn_state =
            super::style::Md3ButtonStyle::spawn_state(spec.disabled, spec.is_selected());
        let disabled_state =
            super::style::Md3ButtonStyle::spawn_state(true, spec.toggle_state.is_selected());
        let mut colors = spec.colors();
        if !spec.disabled
            && let Some(elevation) = style.elevation
        {
            colors.elevation = elevation;
        }
        let a11y = spec.a11y_meta();
        let padding_dp = spec
            .padding_dp
            .unwrap_or_else(|| size.horizontal_padding_dp() * 0.5);
        // Filled, tonal, and outlined buttons paint their framework
        // `minimumSize` surface; `spawn_action_parts` centres it inside
        // the 48 dp outer footprint node (the shortfall becomes the
        // centred offset inside the pickable root, never margin), so the layout
        // footprint stays at least the hit target while the painted rect
        // (and the centred glyph) is the smaller surface — Flutter's
        // painted `Material` inside `_InputPadding`
        // (`button_style_button.dart`).
        // Unlike common buttons, the painted size carries no theme-density
        // delta: every M3 `IconButton` default style pins
        // `VisualDensity.standard` (`icon_button.dart:1152,1294,1436,1573`),
        // so a compact desktop theme keeps the 40 dp tier surface instead
        // of shrinking it to 32 dp. An explicit per-widget density
        // (`Md3ButtonStyle.visual_density`, WP-24-6) applies its
        // delta below; explicit painted-size overrides remain the
        // other escape hatch.
        let mut painted_height_dp = spec.effective_painted_height_dp().max(0.0);
        let mut painted_width_dp = spec.effective_painted_width_dp().max(0.0);
        // An explicit style density (`ButtonStyle.visualDensity`,
        // WP-24-6) is the one case where the standard-pinned M3
        // defaults give way: the painted minima take its delta.
        if let Some(density) = style.visual_density {
            painted_height_dp = (painted_height_dp + density.min_size_delta_y_dp()).max(0.0);
            painted_width_dp = (painted_width_dp + density.min_size_delta_x_dp()).max(0.0);
        }
        // WP-31/BTN-01: the style's size slots fill the painted size
        // under explicit spec painted-size overrides and `constraints`
        // (spec > style > tier); `fixedSize` wins over the
        // minimum/maximum pair, which floor/cap the tier size. Icon
        // buttons have no label, so `iconAlignment` has no layout
        // effect here.
        if spec.painted_height_dp.is_none()
            && spec.painted_width_dp.is_none()
            && spec.constraints.is_none()
        {
            if let Some([fixed_width, fixed_height]) = style.fixed_size_dp {
                if fixed_width.is_finite() && fixed_width >= 0.0 {
                    painted_width_dp = fixed_width;
                }
                if fixed_height.is_finite() && fixed_height >= 0.0 {
                    painted_height_dp = fixed_height;
                }
            } else if let Some([min_width, min_height]) = style.minimum_size_dp {
                if min_width.is_finite() && min_width >= 0.0 {
                    painted_width_dp = painted_width_dp.max(min_width);
                }
                if min_height.is_finite() && min_height >= 0.0 {
                    painted_height_dp = painted_height_dp.max(min_height);
                }
            }
            if let Some([max_width, max_height]) = style.maximum_size_dp {
                if max_width.is_finite() && max_width >= 0.0 {
                    painted_width_dp = painted_width_dp.min(max_width);
                }
                if max_height.is_finite() && max_height >= 0.0 {
                    painted_height_dp = painted_height_dp.min(max_height);
                }
            }
        }
        // A style padding replaces the scalar spec/tier padding
        // (logical start/end mirror in RTL like common buttons).
        let node_padding = style.padding_for(spawn_state).map_or(
            [padding_dp, 0.0, padding_dp, 0.0],
            |mut padding| {
                padding = padding.map(|side| non_negative_or(side, 0.0));
                if theme.direction.is_rtl() {
                    padding.swap(0, 2);
                }
                padding
            },
        );
        let mut node = action_node(painted_height_dp, painted_width_dp, node_padding);
        node.width = Val::Px(painted_width_dp);
        // `IconButton.constraints` (`icon_button.dart:535-553,721-726`):
        // minima replace the tier minima, maxima cap the painted node.
        // A width minimum also drops the tight tier width so a smaller
        // constrained surface can actually shrink (the content —
        // padding plus glyph — still floors it, like Flutter's
        // `ConstrainedBox` around the padded icon). The outer footprint
        // below is untouched: `Padded` still floors it at 48 dp around a
        // smaller painted surface, and a minimum above 48 dp raises it
        // through the painted extent the footprint floors at.
        if let Some(constraints) = spec.constraints {
            let (min_width, max_width) = Md3IconButtonConstraints::axis_bounds(
                constraints.min_width_dp,
                constraints.max_width_dp,
            );
            let (min_height, max_height) = Md3IconButtonConstraints::axis_bounds(
                constraints.min_height_dp,
                constraints.max_height_dp,
            );
            if let Some(min_width) = min_width {
                node.min_width = Val::Px(min_width);
                node.width = Val::Auto;
            }
            if let Some(min_height) = min_height {
                node.min_height = Val::Px(min_height);
            }
            if let Some(max_width) = max_width {
                node.max_width = Val::Px(max_width);
            }
            if let Some(max_height) = max_height {
                node.max_height = Val::Px(max_height);
            }
        }
        if colors.border.is_some() || style.side_width_for(spawn_state).is_some() {
            node.border = UiRect::all(Val::Px(style.side_width_for(spawn_state).unwrap_or(1.0)));
        }
        // Callers that pass explicit layout radii (button groups, the split
        // trigger) flatten inner corners to zero and round the rest against
        // the painted height, so the outline matches the surface actually
        // painted. The split trigger passes a painted-height override equal
        // to its hit height, so its radii are unchanged.
        let corner_radii = {
            let painted_radius = spec.effective_corner_radii_dp()[0];
            let remapped =
                corner_radii.map(|radius| if radius == 0.0 { 0.0 } else { painted_radius });
            // WP-31/BTN-02: the per-corner `shape` spec wins over the
            // legacy uniform radius (folded in by `shape_for`).
            style.shape_for().map_or(remapped, |shape| {
                let shape_radii = shape.radii();
                let mut radii = remapped;
                for (index, corner) in radii.iter_mut().enumerate() {
                    if *corner != 0.0 {
                        *corner = shape_radii[index];
                    }
                }
                radii
            })
        };

        // WP-27-1/MAT-12 + WP-30-1/B18: capture the runtime geometry
        // binding before the node moves into the surface. The painted
        // density is the style density when set, else Flutter's standard
        // pin, so the binding's footprint follows tap-target edits at
        // runtime without the theme density shrinking the painted
        // surface. Constrained surfaces are included too: their sanitised
        // maxima ride the binding so the shared theme geometry sync keeps
        // the footprint in step with the effective tap-target policy.
        let binding_density = style.visual_density.unwrap_or(Md3VisualDensity::STANDARD);
        let px_or_zero = |value: Val| match value {
            Val::Px(px) => px.max(0.0),
            _ => 0.0,
        };
        let mut binding = Md3ThemeGeometryBinding::new(
            (px_or_zero(node.min_width) - binding_density.min_size_delta_x_dp()).max(0.0),
            (px_or_zero(node.min_height) - binding_density.min_size_delta_y_dp()).max(0.0),
            node_padding,
        )
        .with_density_override(binding_density);
        if let Some(constraints) = spec.constraints {
            let (_, max_width) = Md3IconButtonConstraints::axis_bounds(
                constraints.min_width_dp,
                constraints.max_width_dp,
            );
            let (_, max_height) = Md3IconButtonConstraints::axis_bounds(
                constraints.min_height_dp,
                constraints.max_height_dp,
            );
            binding.max_width_dp = max_width;
            binding.max_height_dp = max_height;
        }
        binding.tap_target_size = spec.tap_target_size.map(|target| match target {
            Md3TapTargetSize::Padded => {
                crate::foundations::visual_density::Md3MaterialTapTargetSize::Padded
            }
            Md3TapTargetSize::ShrinkWrap => {
                crate::foundations::visual_density::Md3MaterialTapTargetSize::ShrinkWrap
            }
        });
        let geometry_binding = binding
            .with_applied_geometry(
                binding_density,
                match resolve_tap_target_size(theme, spec.tap_target_size) {
                    Md3TapTargetSize::Padded => {
                        crate::foundations::visual_density::Md3MaterialTapTargetSize::Padded
                    }
                    Md3TapTargetSize::ShrinkWrap => {
                        crate::foundations::visual_density::Md3MaterialTapTargetSize::ShrinkWrap
                    }
                },
            )
            .adopting_baseline_on_first_sync();

        let mut surface = ActionSurface::new(node, colors);
        // Standard-density footprint: the padded target stays at the
        // 48 dp minimum under a compact theme (see the painted-size note
        // above), it does not follow the theme density down to 40 dp.
        surface.tap_footprint_dp = match style.visual_density {
            Some(density) => footprint_dp_for_density(
                density,
                resolve_tap_target_size(theme, spec.tap_target_size),
            ),
            None => standard_tap_footprint_dp(resolve_tap_target_size(theme, spec.tap_target_size)),
        };
        // Flutter's `IconButton` keeps a constant shape in every state,
        // including selected: the gallery builds its selected icon buttons
        // with the fixed-size circle/stadium constructors
        // (`IconButton.filledTonal` etc., `fixedSize` 48 dp circle — mirrored
        // here by passing that fixed size as the painted override), and the
        // deterministic capture audit measured the old morph (selected
        // radius from `selected_round_corner_dp`) as a squircle where
        // Flutter paints a circle. Icon buttons therefore store the resting
        // radii as their selected radii too; the expressive selection morph
        // is kept only for common toggle buttons, which build their own
        // [`Md3ActionShape`] in `Md3CommonButton::spawn_with_layout`.
        let pressed_radii = corner_radii;
        let selected_radii = corner_radii;
        surface.corner_radii = if spec.toggle_state.is_selected() {
            selected_radii
        } else {
            corner_radii
        };
        surface.morph = spec.shape.morph_shape();
        surface.a11y = a11y;
        surface.disabled = spec.disabled;
        surface.selected = spec.toggle_state.is_selected();
        // Flutter's `selectedIcon` is the filled counterpart glyph; in
        // Material Symbols that design is the `FILL 1.0` variation of the
        // same codepoint (see `IconButton::shows_filled_selected_icon`).
        surface.filled_icon = spec.shows_filled_selected_icon();
        if spec.child.is_some() {
            surface.icon = None;
        } else {
            surface.icon = Some(spec.effective_icon().clone());
        }
        // Per-state style colours (WP-24-6): the spec `color` wins,
        // then the style foreground property, then the variant role.
        surface.content_color = if spec.disabled {
            None
        } else {
            spec.color.or_else(|| style.foreground_for(spawn_state))
        };
        surface.container_color = style.background_for(spawn_state);
        surface.disabled_foreground_color = style.foreground_for(disabled_state);
        // Spec `color` wins over the style icon colour (spec → style).
        surface.icon_color = spec.color.or(style.icon_color);
        surface.border_color_override = style.side_color_for(spawn_state);
        // Flutter's M3 `IconButton` routes its `color` parameter through
        // `IconButton.styleFrom(foregroundColor:)`, whose overlay fallback
        // is that same colour (`icon_button.dart:674-685`): an explicit
        // colour therefore washes hover/pressed/focus in its own RGB (this
        // is what darkens a `PopupMenuButton` trigger, whose ambient
        // IconTheme colour arrives as `color`, issue #367). A style
        // overlay tint still wins per channel; without an explicit colour
        // the variant token resolution below stays untouched, so a plain
        // icon button keeps its `onSurfaceVariant` hover wash.
        let overlay_fallback = if spec.disabled { None } else { spec.color };
        surface.state_layer_tint = style.overlay_color.or(overlay_fallback);
        surface.state_layer_hover_tint = style.hover_overlay_color.or(overlay_fallback);
        surface.state_layer_focus_tint = style.focused_overlay_color.or(overlay_fallback);
        surface.state_layer_pressed_tint = style.pressed_overlay_color.or(overlay_fallback);
        surface.state_layer_alpha_scale = style.overlay_alpha;
        surface.shadow_color = style.shadow_for(spawn_state);
        surface.surface_tint_color = style.surface_tint_for(spawn_state);
        surface.enable_feedback = style.enable_feedback;
        surface.mouse_cursor = style.mouse_cursor;
        if let Some(token) = style.text_style_for(spawn_state) {
            surface.label_token = token;
        }
        surface.base_elevation = super::palette::button_style_base_elevation(
            &style,
            colors.elevation,
            style.hover_elevation,
        );
        if !spec.disabled
            && let Some(hovered) = style.hover_elevation
        {
            surface.hover_elevation = Some(super::types::Md3HoverElevation::new(
                colors.elevation,
                hovered,
            ));
        }
        surface.icon_size_dp = style
            .icon_size_for(spawn_state)
            .unwrap_or_else(|| size.icon_button_icon_size_dp());
        surface.shape = Some(Md3ActionShape::new(
            corner_radii,
            pressed_radii,
            selected_radii,
        ));

        let parts = spawn_action_parts(commands, parent, theme, surface, false);
        let root = parts.root;
        let mut geometry_binding = geometry_binding;
        geometry_binding.painted_entity = Some(parts.painted);
        commands.entity(root).insert(geometry_binding);

        if let Some(child) = spec.child {
            commands.entity(parts.painted).add_child(child);
        }
        if spec.autofocus && !spec.disabled {
            commands.entity(root).insert(AutoFocus);
        }

        let mut entity = commands.entity(root);
        entity.insert(spec.clone());
        if spec.toggle_state.is_selected() {
            entity.insert(Md3Selected);
        }
        if spec.disabled {
            entity.insert((Md3Disabled, InteractionDisabled));
        }
        // Registered unconditionally: a host may mutate `toggle_state` /
        // `selected_icon` at runtime (the `Changed` sync repaints), and
        // both observers' own guards already return early when the
        // feature is not configured (`icon_actions.rs`).
        entity.observe(on_icon_button_activate);
        entity.observe(on_icon_button_selected_icon);
        if let Some(text) = &spec.tooltip {
            // Flutter wraps the whole `IconButton` in a `Tooltip`
            // (`icon_button.dart:755-767`), so the bubble anchors to the
            // root bounds, not the glyph entity.
            attach_action_tooltip(commands, root, text, theme);
        }

        root
    }
}

/// Attaches an action tooltip to a spawned button root.
///
/// The [`Md3Tooltip`] state (zero hover delay, like Flutter's `Tooltip`
/// default inside `IconButton`/`FloatingActionButton`) lives on the root so
/// the communication runtime drives it from the root's picking interaction;
/// the painted bubble is an absolutely positioned child that
/// `sync_tooltip_nodes_system` resolves through its ancestors.
pub(crate) fn attach_action_tooltip(
    commands: &mut Commands,
    root: Entity,
    text: &str,
    theme: &Md3Theme,
) -> Entity {
    attach_action_tooltip_anchored(commands, root, root, text, theme)
}

/// Back-reference from an action root to its painted tooltip text entity.
///
/// Installed by [`attach_action_tooltip_anchored`] so the `Changed` syncs
/// can repaint the bubble when a host mutates the spec's `tooltip` field
/// at runtime instead of only honouring the spawn-time text.
#[derive(bevy::ecs::component::Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Md3ActionTooltipText(pub(crate) Entity);

/// Builds the spawn-time [`OverlayPortal`] of an action tooltip: centred
/// below (or above) `anchor` at the edge-based `vertical_offset_dp` gap.
/// `sync_tooltip_nodes_system` re-anchors it to Flutter's centre-based
/// offset once the anchor's laid-out height is known.
fn action_tooltip_portal(
    anchor: Entity,
    prefer_below: bool,
    vertical_offset_dp: f32,
) -> OverlayPortal {
    OverlayPortal {
        anchor: Some(anchor),
        anchor_placement: Some(
            OverlayAnchorPlacement::new()
                .side(if prefer_below {
                    AnchorSide::Below
                } else {
                    AnchorSide::Above
                })
                .align(AnchorAlign::Center)
                .offset(bevy::math::Vec2::new(
                    0.0,
                    tooltip_portal_main_axis_offset(prefer_below, vertical_offset_dp, 0.0),
                )),
        ),
        dismiss_on_scrim: false,
        dismiss_on_escape: false,
        open: true,
        maintain_state: false,
    }
}

/// Like [`attach_action_tooltip`], but the painted bubble hangs below
/// `anchor` (for icon buttons: the glyph entity) while the tooltip state
/// stays on `root` for the picking-driven runtime.
pub(crate) fn attach_action_tooltip_anchored(
    commands: &mut Commands,
    root: Entity,
    anchor: Entity,
    text: &str,
    theme: &Md3Theme,
) -> Entity {
    let scheme = theme.color_scheme();
    let state = Md3Tooltip::plain(text.to_owned())
        .with_hover_delay(0.0)
        .build();
    // Platform profile like Flutter's `ThemeData.platform` switch
    // (`tooltip.dart:492-516`): Android/iOS/Fuchsia paint the touch
    // sizes (32 dp min height, 16 dp horizontal padding, 14 sp text),
    // desktop platforms the smaller ones. The action-tooltip path
    // previously hard-coded the desktop sizes for every platform.
    let touch = state.effective_touch_profile(
        theme
            .preferred_touch_profile
            .or_else(|| Some(theme.effective_target_platform().uses_touch_profile())),
    );
    // Flutter positions the bubble with `positionDependentBox`
    // (`painting/geometry.dart:42-72`): centred on the target centre +
    // `verticalOffset` (24 dp), kept `margin = 10.0` dp inside the overlay,
    // flipping above the target when below does not fit. The holder is
    // therefore an `OverlayPortal` anchored to `anchor` (like
    // `Md3Tooltip::spawn`): the foundation portal system writes its
    // absolute `left`/`top`, flipping and clamping inside the viewport,
    // and `sync_tooltip_nodes_system` re-anchors the centre-based offset
    // every frame. The holder shrink-wraps the bubble, so the portal
    // clamps the painted bubble itself — a wider holder would clamp the
    // holder and still paint the bubble offscreen.
    let portal = action_tooltip_portal(anchor, state.prefer_below, state.vertical_offset_dp);
    let flip_marker = state
        .flip_to_fit
        .then(|| OverlayFlipToFit::new(state.effective_flip_margin_dp()));
    commands.entity(root).insert(state);
    let mut holder = commands.spawn((
        Md3TooltipSurface,
        portal,
        Node {
            position_type: bevy::ui::PositionType::Absolute,
            top: Val::Px(0.0),
            left: Val::Px(0.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..Node::default()
        },
        Visibility::Hidden,
        UiOpacity(0.0),
        Pickable::IGNORE,
        ChildOf(anchor),
    ));
    if let Some(marker) = flip_marker {
        holder.insert(marker);
    }
    let holder = holder.id();
    let paint = Md3TooltipState::plain_background_color(&scheme);
    let bubble = commands
        .spawn((
            Node {
                min_height: Val::Px(if touch {
                    TOOLTIP_TOUCH_MIN_HEIGHT_DP
                } else {
                    TOOLTIP_DESKTOP_MIN_HEIGHT_DP
                }),
                padding: UiRect::axes(
                    Val::Px(if touch {
                        TOOLTIP_TOUCH_HORIZONTAL_PADDING_DP
                    } else {
                        TOOLTIP_DESKTOP_HORIZONTAL_PADDING_DP
                    }),
                    Val::Px(4.0),
                ),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..Node::default()
            },
            // Painted by the tooltip sync like `Md3Tooltip`; a theme binding
            // would repaint it with an opaque token.
            BackgroundColor(paint),
            BaseBackgroundColor(paint),
            Pickable::IGNORE,
            ChildOf(holder),
        ))
        .id();
    // Flutter's touch tooltip text is the bodySmall style with its
    // size overridden to 14 sp (`tooltip.dart:510-516,561`): the
    // theme typography binding re-applies the token's 12 sp size and
    // would undo the touch size, so the touch profile carries the
    // metrics directly and only the desktop profile binds the token.
    let body_small = TypeScaleToken::BodySmall.style();
    let text_entity = commands
        .spawn((
            Text::new(text),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(if touch {
                    TOOLTIP_TOUCH_FONT_SIZE_SP
                } else {
                    body_small.size_sp
                })),
                weight: body_small.font_weight(),
                ..TextFont::default()
            },
            bevy::text::LetterSpacing::Px(body_small.tracking_sp),
            bevy::text::LineHeight::Px(body_small.line_height_sp),
            // Flutter's plain tooltip default text style is white in light
            // brightness and black in dark (`material/tooltip.dart` ›
            // `TooltipState.build`), not a scheme role: the
            // `InverseOnSurface` token measured (245,239,247) against
            // Flutter's (255,255,255) in the popup-menu hover parity shot
            // (issue #367). No `ThemeTextColor` binding, so theme sync
            // cannot repaint a token over it; `sync_tooltip_nodes_system`
            // repaints this colour (and its base below) on brightness
            // flips, like the plain `Md3Tooltip` spawn path.
            TextColor(Md3TooltipState::text_color(&scheme)),
            BaseTextColor(Md3TooltipState::text_color(&scheme)),
            Pickable::IGNORE,
            ChildOf(bubble),
        ))
        .id();
    if !touch {
        commands
            .entity(text_entity)
            .insert(ThemeTypography::new(TypeScaleToken::BodySmall));
    }
    commands
        .entity(root)
        .insert(Md3ActionTooltipText(text_entity));
    text_entity
}

impl From<IconButton> for Md3IconButton {
    fn from(spec: IconButton) -> Self {
        Self {
            spec,
            theme_data: None,
        }
    }
}
