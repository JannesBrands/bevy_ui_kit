//! Labelled Material Design 3 common buttons: the [`CommonButton`] spec, the
//! [`Md3CommonButton`] builder, its spawn path, and the shared toggle-apply
//! helper the icon-button toggle observer also uses.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res, SystemParam};
use bevy::input_focus::AutoFocus;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::{BackgroundColor, BorderColor, Color, Node, Text, TextColor, UiRect, Val};
use bevy::text::{LetterSpacing, LineHeight, TextFont};
use bevy::ui::{InteractionDisabled, Pressed};
use bevy_ui_foundation::numeric::non_negative_or;

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::assets::{Md3ButtonIcon, Md3IconId};
use crate::core::events::{Activate, Md3Toggled};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::{Md3Disabled, Md3Selected};
use crate::effects::highlights::Md3StackedHighlights;
use crate::effects::ripple::Md3RippleState;
use crate::effects::shape_morph::Md3ShapeMorphState;
use crate::effects::state_layer::{
    Md3ActionPaletteTransition, Md3BaseElevation, Md3StateLayerFade,
};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::theme::Md3Theme;

use super::footprint::{
    action_node, common_button_extent, footprint_dp_for_density, resolve_tap_target_size,
};
use super::palette::{
    PaletteFrom, apply_action_palette, apply_action_ripple, apply_state_layer_tokens,
    button_style_base_elevation, disabled_action_colors, style_side_color,
};
use super::surface::{
    ActionColors, ActionSurface, Md3ActionPaintedSurface, Md3ButtonMarker, masked_radii,
    retarget_action_shape, spawn_action_parts,
};
use super::types::{
    Md3ActionShape, Md3ButtonShape, Md3ButtonSize, Md3ButtonVariant, Md3HoverElevation,
    Md3IconAlignment, Md3TapTargetSize, ToggleState,
};

/// A Material Design 3 common button.
///
/// Created through [`Md3CommonButton`] and spawned with
/// [`Md3CommonButton::spawn`]. The convenience helpers
/// [`md_filled_button`], [`md_tonal_button`], [`md_outlined_button`],
/// [`md_elevated_button`], and [`md_text_button`] cover the common cases.
///
/// The painted surface follows the width of the returned root entity
/// (stretched parent or host-set `Val::Percent(100.0)`, capped by
/// `maximum_width_dp`/`fixed_size_dp`); without a width preset it hugs
/// its content at the Flutter intrinsic size.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct CommonButton {
    /// Visual emphasis.
    pub variant: Md3ButtonVariant,
    /// Size tier.
    pub size: Md3ButtonSize,
    /// Explicit painted-height override in logical pixels.
    ///
    /// Mirrors Flutter's `ButtonStyle.minimumSize` height. When set, the
    /// painted surface is exactly this tall; when unset, the tier's
    /// [`Md3ButtonSize::height_dp`] paints. The 48 dp tap-target footprint
    /// is still reserved around it by the outer footprint node when it is
    /// shorter.
    ///
    /// Hosts that mirror a Flutter style with an explicit minimum size
    /// pass the value here. For example, the gallery's `_sizeButtonStyle`
    /// sets the height to the 48 dp-clamped hit height.
    pub minimum_height_dp: Option<f32>,
    /// Corner treatment.
    pub shape: Md3ButtonShape,
    /// Toggle behaviour and current selected state.
    pub toggle_state: ToggleState,
    /// Visible label.
    pub label: Option<String>,
    /// Optional leading icon.
    pub icon: Option<Md3IconId>,
    /// Icon placement relative to the label.
    pub icon_alignment: Md3IconAlignment,
    /// Explicit container colour that replaces the variant fill.
    pub container_color: Option<Color>,
    /// Explicit content colour that replaces the variant foreground.
    pub content_color: Option<Color>,
    /// Pre-spawned entity used as the button content instead of the label and
    /// icon.
    pub child: Option<Entity>,
    /// Whether the button requests initial focus when spawned.
    pub autofocus: bool,
    /// Whether the button ignores activation.
    pub disabled: bool,
    /// Minimum painted width override (`ButtonStyle.minimumSize` width).
    pub minimum_width_dp: Option<f32>,
    /// Maximum painted width (`ButtonStyle.maximumSize` width).
    pub maximum_width_dp: Option<f32>,
    /// Maximum painted height (`ButtonStyle.maximumSize` height).
    pub maximum_height_dp: Option<f32>,
    /// Tight painted size as `[width, height]` (`ButtonStyle.fixedSize`,
    /// `button_style_button.dart:481-495`): at spawn each finite axis is
    /// constrained by the density-adjusted minimum/maximum and then made
    /// tight (`min == max == size`), overriding the tier minimum.
    pub fixed_size_dp: Option<[f32; 2]>,
    /// Tap-target footprint mode (`MaterialTapTargetSize`); `None`
    /// resolves against the theme's `materialTapTargetSize` at spawn.
    /// See [`Md3TapTargetSize`].
    pub tap_target_size: Option<Md3TapTargetSize>,
    /// Hover/long-press tooltip (`button_style_button.dart:174-181`).
    pub tooltip: Option<String>,
    /// Flat per-instance style overrides (`Md3ButtonStyle`); direct spec
    /// colour fields above win over the style, which wins over the variant.
    pub style: super::style::Md3ButtonStyle,
}

impl CommonButton {
    /// Creates a labelled button with the default filled variant.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            variant: Md3ButtonVariant::Filled,
            size: Md3ButtonSize::Baseline,
            minimum_height_dp: None,
            shape: Md3ButtonShape::Round,
            toggle_state: ToggleState::NotToggleable,
            label: Some(label.into()),
            icon: None,
            icon_alignment: Md3IconAlignment::Start,
            container_color: None,
            content_color: None,
            child: None,
            autofocus: false,
            disabled: false,
            minimum_width_dp: None,
            maximum_width_dp: None,
            maximum_height_dp: None,
            fixed_size_dp: None,
            tap_target_size: None,
            tooltip: None,
            style: super::style::Md3ButtonStyle::empty(),
        }
    }

    /// Creates an icon-only button.
    #[must_use]
    pub const fn icon_only(icon: Md3IconId) -> Self {
        Self {
            variant: Md3ButtonVariant::Filled,
            size: Md3ButtonSize::Baseline,
            minimum_height_dp: None,
            shape: Md3ButtonShape::Round,
            toggle_state: ToggleState::NotToggleable,
            label: None,
            icon: Some(icon),
            icon_alignment: Md3IconAlignment::Start,
            container_color: None,
            content_color: None,
            child: None,
            autofocus: false,
            disabled: false,
            minimum_width_dp: None,
            maximum_width_dp: None,
            maximum_height_dp: None,
            fixed_size_dp: None,
            tap_target_size: None,
            tooltip: None,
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

    /// Returns the painted height in logical pixels: the explicit
    /// [`Self::minimum_height_dp`] override when set, otherwise the size
    /// tier's [`Md3ButtonSize::height_dp`].
    #[must_use]
    pub const fn effective_height_dp(&self) -> f32 {
        match self.minimum_height_dp {
            Some(height) => height,
            None => self.size.height_dp(),
        }
    }

    /// Returns the semantic colours for this button.
    ///
    /// A selected toggleable common button whose variant paints no
    /// container (`Outlined`/`Text`) paints the M3 selected-container
    /// palette (`secondaryContainer`/`onSecondaryContainer`, the same
    /// selected language as segmented buttons and filter chips) so the
    /// selection is visible at rest.
    ///
    /// This covers audit A01-2: a selected baseline toggle otherwise
    /// rendered pixel-identically to its unselected sibling, with no
    /// shape morph at the baseline tier and no container to tell them
    /// apart.
    ///
    /// Contained variants keep their resting palette while selected.
    /// Flutter's `FilledButton`, `filled` tonal, and `ElevatedButton`
    /// resolve no `WidgetState.selected` colours
    /// (`filled_button_defaults_m3.g.dart`,
    /// `filled_tonal_button_defaults_m3.g.dart`,
    /// `elevated_button_defaults_m3.g.dart`). Expressive tiers
    /// additionally morph the selected outline.
    ///
    /// The selection itself lives on [`Self::toggle_state`] and drives
    /// `Md3Toggled`/`Md3Selected`.
    #[must_use]
    pub(crate) const fn colors(&self) -> ActionColors {
        if self.disabled {
            return ActionColors {
                container: if self.variant.is_contained() {
                    Some(SemanticToken::OnSurface)
                } else {
                    None
                },
                content: SemanticToken::OnSurface,
                border: match self.variant {
                    Md3ButtonVariant::Outlined => Some(SemanticToken::OnSurface),
                    Md3ButtonVariant::Elevated
                    | Md3ButtonVariant::Filled
                    | Md3ButtonVariant::Tonal
                    | Md3ButtonVariant::Text => None,
                },
                state_layer: SemanticToken::OnSurface,
                state_layer_hover: None,
                state_layer_pressed: None,
                state_layer_focus: None,
                state_layer_focus_alpha: None,
                elevation: ElevationLevel::Level0,
            };
        }
        let mut colors = self.resting_colors();
        // Selected transparent variants paint the selected container
        // (see the doc above); contained variants keep the resting
        // palette.
        if self.toggle_state.is_selected()
            && matches!(
                self.variant,
                Md3ButtonVariant::Outlined | Md3ButtonVariant::Text
            )
        {
            colors.container = Some(SemanticToken::SecondaryContainer);
            colors.content = SemanticToken::OnSecondaryContainer;
        }
        if let Some(elevation) = self.style.elevation {
            colors.elevation = elevation;
        }
        colors
    }

    /// Resolves the resting M3 emphasis palette of the variant.
    const fn resting_colors(&self) -> ActionColors {
        ActionColors {
            container: self.variant.container_token(),
            content: self.variant.content_token(),
            border: self.variant.border_token(),
            state_layer: self.variant.state_layer_token(),
            state_layer_hover: None,
            state_layer_pressed: None,
            state_layer_focus: None,
            state_layer_focus_alpha: None,
            elevation: self.variant.elevation(),
        }
    }

    /// Returns the accessibility metadata for this button.
    #[must_use]
    pub fn a11y_meta(&self) -> Md3A11yMeta {
        let mut meta = Md3A11yMeta::new(Md3A11yRole::Button);
        if self.toggle_state.is_selected() {
            meta = meta.with_selected();
        }
        if let Some(toggled) = self.toggle_state.a11y_toggled() {
            meta = meta.with_toggled(toggled);
        }
        if let Some(label) = &self.label {
            meta = meta.with_label(label.clone());
        } else if let Some(tooltip) = &self.tooltip {
            // The tooltip text is the accessible-name fallback before the
            // icon name (`tooltip.dart:550-552` semanticsTooltip).
            meta = meta.with_label(tooltip.clone());
        } else if let Some(icon) = &self.icon {
            meta = meta.with_label(icon.name());
        }
        if self.disabled {
            meta = meta.with_disabled();
        }
        meta
    }
}

/// Fluent builder for [`CommonButton`].
///
/// There is no `onPressed` callback field (Flutter's builder-shaped
/// callbacks break the cloneable spec facade): observe the ECS events
/// instead — `Activate` for activation, `Md3Toggled` for toggle flips,
/// and `Md3LongPress` for long presses.
#[derive(Debug, Clone, PartialEq)]
pub struct Md3CommonButton {
    /// The component produced by the builder.
    pub spec: CommonButton,
    /// Elevated-button component-theme overrides from the builder.
    elevated_theme:
        Option<crate::foundations::component_themes_buttons::Md3ElevatedButtonThemeData>,
    /// Filled-button component-theme overrides from the builder.
    filled_theme: Option<crate::foundations::component_themes_buttons::Md3FilledButtonThemeData>,
    /// Outlined-button component-theme overrides from the builder.
    outlined_theme:
        Option<crate::foundations::component_themes_buttons::Md3OutlinedButtonThemeData>,
    /// Text-button component-theme overrides from the builder.
    text_theme: Option<crate::foundations::component_themes_buttons::Md3TextButtonThemeData>,
}

impl Md3CommonButton {
    /// Starts a labelled button with the default filled variant.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            spec: CommonButton::new(label),
            elevated_theme: None,
            filled_theme: None,
            outlined_theme: None,
            text_theme: None,
        }
    }

    /// Starts an icon-only button.
    #[must_use]
    pub const fn icon_only(icon: Md3IconId) -> Self {
        Self {
            spec: CommonButton::icon_only(icon),
            elevated_theme: None,
            filled_theme: None,
            outlined_theme: None,
            text_theme: None,
        }
    }

    /// Sets the visual emphasis.
    #[must_use]
    pub const fn variant(mut self, variant: Md3ButtonVariant) -> Self {
        self.spec.variant = variant;
        self
    }

    /// Sets the size tier.
    #[must_use]
    pub const fn size(mut self, size: Md3ButtonSize) -> Self {
        self.spec.size = size;
        self
    }

    /// Overrides the painted height in logical pixels, mirroring a
    /// Flutter `ButtonStyle` whose `minimumSize` height is set
    /// explicitly (for example the gallery's `_sizeButtonStyle`, which
    /// paints at the 48 dp-clamped hit height). Round shapes resolve
    /// their stadium radius against this height, exactly like Flutter's
    /// `StadiumBorder` resolves against the painted surface.
    #[must_use]
    pub const fn minimum_height_dp(mut self, height_dp: f32) -> Self {
        self.spec.minimum_height_dp = Some(height_dp);
        self
    }

    /// Sets the corner treatment.
    #[must_use]
    pub const fn shape(mut self, shape: Md3ButtonShape) -> Self {
        self.spec.shape = shape;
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

    /// Sets the visible label.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.spec.label = Some(label.into());
        self
    }

    /// Sets the leading icon.
    #[must_use]
    pub fn icon(mut self, icon: Md3IconId) -> Self {
        self.spec.icon = Some(icon);
        self
    }

    /// Sets the icon placement relative to the label.
    #[must_use]
    pub const fn icon_alignment(mut self, alignment: Md3IconAlignment) -> Self {
        self.spec.icon_alignment = alignment;
        self
    }

    /// Overrides the container colour.
    ///
    /// Mirrors the per-instance colour of Flutter's `ButtonStyle.backgroundColor`
    /// for callers that need a colour outside the semantic variant palette.
    #[must_use]
    pub const fn container_color(mut self, color: Color) -> Self {
        self.spec.container_color = Some(color);
        self
    }

    /// Overrides the label and icon colour.
    ///
    /// Mirrors the per-instance colour of Flutter's `ButtonStyle.foregroundColor`.
    #[must_use]
    pub const fn content_color(mut self, color: Color) -> Self {
        self.spec.content_color = Some(color);
        self
    }

    /// Uses a pre-spawned entity as the button content.
    ///
    /// This is the ECS equivalent of Flutter's arbitrary `child` widget: the
    /// entity replaces the built-in label and icon, so any UI subtree can be
    /// hosted inside the button.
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

    /// Overrides the minimum painted width (`ButtonStyle.minimumSize`).
    #[must_use]
    pub const fn minimum_width_dp(mut self, width_dp: f32) -> Self {
        self.spec.minimum_width_dp = Some(width_dp);
        self
    }

    /// Overrides the maximum painted width (`ButtonStyle.maximumSize`).
    #[must_use]
    pub const fn maximum_width_dp(mut self, width_dp: f32) -> Self {
        self.spec.maximum_width_dp = Some(width_dp);
        self
    }

    /// Overrides the maximum painted height (`ButtonStyle.maximumSize`).
    #[must_use]
    pub const fn maximum_height_dp(mut self, height_dp: f32) -> Self {
        self.spec.maximum_height_dp = Some(height_dp);
        self
    }

    /// Pins the painted size (`ButtonStyle.fixedSize`): `width_dp` and
    /// `height_dp` are constrained by the resolved minimum/maximum (after
    /// the theme visual-density adjustment) and then made tight per axis
    /// (`button_style_button.dart:481-495`).
    #[must_use]
    pub const fn fixed_size_dp(mut self, width_dp: f32, height_dp: f32) -> Self {
        self.spec.fixed_size_dp = Some([width_dp, height_dp]);
        self
    }

    /// Sets the tap-target footprint mode (`MaterialTapTargetSize`),
    /// overriding the theme's `materialTapTargetSize` for this button.
    #[must_use]
    pub const fn tap_target_size(mut self, tap_target_size: Md3TapTargetSize) -> Self {
        self.spec.tap_target_size = Some(tap_target_size);
        self
    }

    /// Sets the hover/long-press tooltip.
    ///
    /// Mirrors Flutter's `Tooltip` wrapping the whole button
    /// (`button_style_button.dart:174-181`).
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.spec.tooltip = Some(tooltip.into());
        self
    }

    /// Applies flat per-instance style overrides (`Md3ButtonStyle`).
    ///
    /// Priority is spec field → style → variant (see the style module
    /// doc); geometry fields (`minimum_width_dp` etc.) stay on the spec.
    #[must_use]
    pub const fn style(mut self, style: super::style::Md3ButtonStyle) -> Self {
        self.spec.style = style;
        self
    }

    /// Sets the elevated-button component-theme overrides
    /// (`ElevatedButtonThemeData`, WP-24-6/B02): its style resolves
    /// under the widget style above and over
    /// `Md3Theme.elevated_button_theme` (`widget > builder theme >
    /// Md3Theme field > M3 default`, per-state fallthrough inside
    /// the style's state properties).
    #[must_use]
    pub const fn elevated_theme_data(
        mut self,
        theme_data: crate::foundations::component_themes_buttons::Md3ElevatedButtonThemeData,
    ) -> Self {
        self.elevated_theme = Some(theme_data);
        self
    }

    /// Sets the filled-button component-theme overrides
    /// (`FilledButtonThemeData`, WP-24-6/B02); applies to the filled
    /// and filled-tonal variants resolved at spawn.
    #[must_use]
    pub const fn filled_theme_data(
        mut self,
        theme_data: crate::foundations::component_themes_buttons::Md3FilledButtonThemeData,
    ) -> Self {
        self.filled_theme = Some(theme_data);
        self
    }

    /// Sets the outlined-button component-theme overrides
    /// (`OutlinedButtonThemeData`, WP-24-6/B02).
    #[must_use]
    pub const fn outlined_theme_data(
        mut self,
        theme_data: crate::foundations::component_themes_buttons::Md3OutlinedButtonThemeData,
    ) -> Self {
        self.outlined_theme = Some(theme_data);
        self
    }

    /// Sets the text-button component-theme overrides
    /// (`TextButtonThemeData`, WP-24-6/B02).
    #[must_use]
    pub const fn text_theme_data(
        mut self,
        theme_data: crate::foundations::component_themes_buttons::Md3TextButtonThemeData,
    ) -> Self {
        self.text_theme = Some(theme_data);
        self
    }

    /// Spawns the button under `parent` and returns its entity.
    #[must_use]
    pub fn spawn(
        self,
        commands: &mut Commands<'_, '_>,
        parent: Entity,
        theme: &Md3Theme,
    ) -> Entity {
        let corner_radii = match (self.spec.shape, self.spec.minimum_height_dp) {
            (Md3ButtonShape::Round, Some(height)) => [height * 0.5; 4],
            _ => self.spec.shape.corner_radii_dp(self.spec.size),
        };
        self.spawn_with_layout(commands, parent, theme, corner_radii)
    }

    /// Spawns the button under `parent`, resolving the theme from
    /// the nearest `ThemeScope` at or above `parent`
    /// (WP-26-11/MAT-02; `fallback` outside every scope).
    #[must_use]
    pub fn spawn_scoped(
        self,
        world: &mut bevy::ecs::world::World,
        parent: Entity,
        fallback: &Md3Theme,
    ) -> Entity {
        let theme =
            crate::foundations::theme_scope::theme_for_spawn_parent(world, parent, fallback);
        let button = {
            let mut commands = world.commands();
            self.spawn(&mut commands, parent, &theme)
        };
        world.flush();
        button
    }

    /// Spawns the button with explicit corner radii.
    ///
    /// Used by connected groups and split buttons to flatten the inner corners
    /// while keeping the outer ends rounded.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of geometry, palette, and observers"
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
            elevated_theme,
            filled_theme,
            outlined_theme,
            text_theme,
        } = self;
        // WP-24-6/B02 precedence: widget style > builder variant
        // theme > `Md3Theme` variant field > variant defaults. The
        // resolved style lands on the spec so the `Changed` sync
        // repaints it; filled-tonal reads the filled theme like
        // Flutter (`filled_button.dart:467-471`).
        let builder_style = match spec.variant {
            Md3ButtonVariant::Elevated => elevated_theme.and_then(|theme_data| theme_data.style),
            Md3ButtonVariant::Filled | Md3ButtonVariant::Tonal => {
                filled_theme.and_then(|theme_data| theme_data.style)
            }
            Md3ButtonVariant::Outlined => outlined_theme.and_then(|theme_data| theme_data.style),
            Md3ButtonVariant::Text => text_theme.and_then(|theme_data| theme_data.style),
        };
        let theme_style = match spec.variant {
            Md3ButtonVariant::Elevated => theme
                .elevated_button_theme
                .as_ref()
                .and_then(|theme_data| theme_data.style),
            Md3ButtonVariant::Filled | Md3ButtonVariant::Tonal => theme
                .filled_button_theme
                .as_ref()
                .and_then(|theme_data| theme_data.style),
            Md3ButtonVariant::Outlined => theme
                .outlined_button_theme
                .as_ref()
                .and_then(|theme_data| theme_data.style),
            Md3ButtonVariant::Text => theme
                .text_button_theme
                .as_ref()
                .and_then(|theme_data| theme_data.style),
        };
        spec.style = spec
            .style
            .filled_from_opt(builder_style.as_ref())
            .filled_from_opt(theme_style.as_ref());
        // WP-31/BTN-01: style size/alignment fill (before the M2
        // `button_theme` layer below); see `live_layout`.
        super::live_layout::apply_style_geometry_fill(&mut spec);
        // WP-26-11/MAT-01: the M2 `ButtonThemeData` is the lowest
        // layer — sizes fill unset spec minima, its colours map onto
        // the style's per-state fill/overlay slots, `textTheme`
        // supplies the 16/24 dp padding and 2/4 dp radius defaults
        // when neither padding nor shape is themed, and its tap
        // target fills the unset spec slot.
        if let Some(button_theme) = theme.button_theme.as_ref() {
            if spec.minimum_width_dp.is_none() {
                spec.minimum_width_dp = button_theme.min_width_dp;
            }
            if spec.minimum_height_dp.is_none() {
                spec.minimum_height_dp = button_theme.height_dp;
            }
            let mut fallback_style =
                button_theme.filled_style(super::style::Md3ButtonStyle::empty());
            if fallback_style.padding_dp.is_none()
                && fallback_style.corner_radius_dp.is_none()
                && let Some(text_theme) = button_theme.text_theme
            {
                let horizontal = text_theme.horizontal_padding_dp();
                fallback_style.padding_dp = Some(
                    crate::foundations::state_property::Md3StateProperty::constant([
                        horizontal, 0.0, horizontal, 0.0,
                    ]),
                );
                fallback_style.corner_radius_dp = Some(text_theme.corner_radius_dp());
            }
            spec.style = spec.style.filled_from_opt(Some(&fallback_style));
            if spec.tap_target_size.is_none() {
                spec.tap_target_size = button_theme.tap_target_size.map(|target| match target {
                    crate::foundations::visual_density::Md3MaterialTapTargetSize::Padded => {
                        Md3TapTargetSize::Padded
                    }
                    crate::foundations::visual_density::Md3MaterialTapTargetSize::ShrinkWrap => {
                        Md3TapTargetSize::ShrinkWrap
                    }
                });
            }
        }
        let size = spec.size;
        let style = spec.style;
        // Spawn-time interaction state the per-state style slots
        // resolve against (WP-24-6/B01).
        let spawn_state =
            super::style::Md3ButtonStyle::spawn_state(spec.disabled, spec.is_selected());
        let disabled_state =
            super::style::Md3ButtonStyle::spawn_state(true, spec.toggle_state.is_selected());
        // `ButtonStyle.visualDensity` replaces the theme density
        // for this button (extent, padding, footprint).
        let density = style.visual_density.unwrap_or(theme.visual_density);
        // Style shape override (WP-31/BTN-02; `live_layout`).
        let corner_radii = super::live_layout::style_shape_radii(&style, corner_radii);
        let mut colors = spec.colors();
        if !spec.disabled
            && let Some(elevation) = style.elevation
        {
            colors.elevation = elevation;
        }
        let a11y = spec.a11y_meta();
        let (tier_height_dp, tier_min_width_dp) = common_button_extent(size, density);
        // Flutter resolves `minimumSize`/`maximumSize` and then applies the
        // theme visual density to the minima (`effectiveConstraints`:
        // `min + baseSizeAdjustment`, clamped to `[0, max]`;
        // `theme_data.dart` › `VisualDensity.effectiveConstraints`). The tier
        // defaults already carry the adjustment via `common_button_extent`;
        // explicit overrides get the same delta here. Maxima are untouched.
        let height_dp = spec.minimum_height_dp.map_or(tier_height_dp, |height| {
            (height + density.min_size_delta_y_dp()).max(0.0)
        });
        let height_dp = spec
            .maximum_height_dp
            .map_or(height_dp, |max_height| height_dp.min(max_height));
        // Flutter paints the 1 dp outline *inside* the button's padding
        // (the `Material` border overlays the outer edge of the padding
        // area, so the total width is `content + 2 * horizontal_padding`).
        // Taffy's border-box auto width instead adds the border outside
        // the padding, which made every bordered (outlined) common button
        // 2 dp wider than Flutter's. Subtracting the border from the
        // horizontal padding keeps the total width at the Flutter value;
        // the height is explicit, so the border already sits inside it.
        let border_dp = style
            .side_width_for(spawn_state)
            .unwrap_or_else(|| if colors.border.is_some() { 1.0 } else { 0.0 });
        // Variant- and icon-aware Flutter baseline padding
        // (`Md3ButtonVariant::baseline_padding_dp`); expressive tiers keep
        // their symmetric tier padding. The 1 dp border sits inside the
        // padding box, so it is subtracted from both horizontal edges.
        let has_icon = spec.icon.is_some() && spec.child.is_none();
        let text_scale = theme.effective_text_scale();
        // A style padding (`ButtonStyle.padding`, WP-24-6) replaces
        // the variant/tier padding; hostile sides clamp at zero.
        let mut padding = match style.padding_for(spawn_state) {
            Some(style_padding) => style_padding.map(|side| non_negative_or(side, 0.0)),
            None => {
                if matches!(size, Md3ButtonSize::Baseline) {
                    spec.variant.scaled_baseline_padding_dp(
                        has_icon,
                        spec.icon_alignment.is_end(),
                        text_scale,
                    )
                } else {
                    let horizontal = size.horizontal_padding_dp();
                    [horizontal, 0.0, horizontal, 0.0]
                }
            }
        };
        // WP-27-1/MAT-12: capture the runtime geometry binding from
        // the pre-delta padding (see `footprint`); stamped below once
        // the painted entity exists. Fixed-size buttons carry the
        // binding too; their tight axes ride `Md3ThemeGeometryHints`
        // (WP-30-1/B18).
        let mut geometry_binding = super::footprint::common_button_geometry_binding(
            &spec,
            &style,
            theme,
            density,
            tier_min_width_dp,
            tier_height_dp,
            padding,
            border_dp,
        );
        let fixed_size_hints = super::live_layout::fixed_size_hints(spec.fixed_size_dp);
        // Compact density lowers vertical padding (Flutter clamps the
        // density-adjusted padding at zero; horizontal padding is exempt).
        let vertical_delta = density.vertical_padding_delta_dp();
        padding[1] = (padding[1] + vertical_delta).max(0.0);
        padding[3] = (padding[3] + vertical_delta).max(0.0);
        padding[0] -= border_dp;
        padding[2] -= border_dp;
        // RTL (`button_style_button.dart` IconAlignment/Directionality):
        // logical start/end swap physical edges.
        if theme.direction.is_rtl() {
            padding.swap(0, 2);
        }
        let min_width_dp = spec.minimum_width_dp.map_or(tier_min_width_dp, |width| {
            (width + density.min_size_delta_x_dp()).max(0.0)
        });
        let min_width_dp = spec
            .maximum_width_dp
            .map_or(min_width_dp, |max_width| min_width_dp.min(max_width));
        let mut node = action_node(height_dp, min_width_dp, padding);
        if let Some(max_width) = spec.maximum_width_dp {
            node.max_width = Val::Px(max_width);
        }
        if let Some(max_height) = spec.maximum_height_dp {
            node.max_height = Val::Px(max_height);
        }
        if let Some(fixed_size) = spec.fixed_size_dp {
            // Flutter: `effectiveConstraints.constrain(fixedSize)`, then a
            // tight `min == max == size` per finite axis
            // (`button_style_button.dart:481-495`); this overrides the tier
            // minimum instead of leaving it in place. Shared with
            // `live_layout` (MD3-04) so spawn and runtime resolve identically.
            super::live_layout::apply_common_fixed_size(
                &mut node,
                fixed_size,
                min_width_dp,
                height_dp,
                spec.maximum_width_dp,
                spec.maximum_height_dp,
            );
        }
        let mut surface = ActionSurface::new(node, colors);
        surface.tap_footprint_dp = footprint_dp_for_density(
            density,
            resolve_tap_target_size(theme, spec.tap_target_size),
        );
        // Material buttons keep their outline while pressed: Flutter resolves
        // `ButtonStyle.shape` without the `pressed` state, so a round stadium
        // must not snap to a square radius. Expressive toggles still morph
        // when selected; the Flutter M3 baseline keeps its stadium in every
        // state.
        let pressed_radii = corner_radii;
        let selected_radii = if size.selection_morphs_shape() {
            masked_radii(
                match spec.shape {
                    Md3ButtonShape::Round => [size.selected_round_corner_dp(); 4],
                    Md3ButtonShape::Square => [height_dp * 0.5; 4],
                },
                corner_radii,
            )
        } else {
            corner_radii
        };
        surface.corner_radii = if spec.toggle_state.is_selected() {
            selected_radii
        } else {
            corner_radii
        };
        surface.morph = spec.shape.morph_shape();
        surface.a11y = a11y;
        surface.disabled = spec.disabled;
        surface.selected = spec.toggle_state.is_selected();
        if spec.child.is_some() {
            surface.label = None;
            surface.icon = None;
        } else {
            surface.label.clone_from(&spec.label);
            surface.icon.clone_from(&spec.icon);
        }
        // Per-state style colours (WP-24-6/B01): the spec fields win,
        // then the style property resolved on the spawn state, then
        // the variant palette. Disabled keeps its historical shape:
        // the resolved disabled background paints the container and
        // the resolved disabled foreground rides its own field.
        surface.container_color = if spec.disabled {
            style.background_for(spawn_state)
        } else {
            spec.container_color
                .or_else(|| style.background_for(spawn_state))
        };
        surface.disabled_foreground_color = style.foreground_for(disabled_state);
        surface.icon_color = style.icon_color;
        surface.border_color_override = style.side_color_for(spawn_state);
        surface.state_layer_tint = style.overlay_color;
        surface.state_layer_hover_tint = style.hover_overlay_color;
        surface.state_layer_focus_tint = style.focused_overlay_color;
        surface.state_layer_pressed_tint = style.pressed_overlay_color;
        surface.state_layer_alpha_scale = style.overlay_alpha;
        surface.shadow_color = style.shadow_for(spawn_state);
        surface.surface_tint_color = style.surface_tint_for(spawn_state);
        surface.enable_feedback = style.enable_feedback;
        surface.mouse_cursor = style.mouse_cursor;
        surface.content_color = if spec.disabled {
            None
        } else {
            spec.content_color
                .or_else(|| style.foreground_for(spawn_state))
        };
        surface.label_token = style
            .text_style_for(spawn_state)
            .unwrap_or_else(|| size.label_token());
        surface.icon_size_dp = style
            .icon_size_for(spawn_state)
            .unwrap_or_else(|| size.icon_size_dp());
        // RTL mirrors the leading edge: an icon aligned to `Start` sits at
        // the right in RTL, so the spawn order flips instead of reversing
        // the (contentless) row container.
        surface.icon_alignment =
            super::live_layout::physical_icon_alignment(&spec, theme.direction.is_rtl());
        surface.content_gap_dp = if matches!(size, Md3ButtonSize::Baseline) {
            super::types::scaled_icon_gap_dp(text_scale)
        } else {
            size.icon_label_gap_dp()
        };
        surface.shape = Some(Md3ActionShape::new(
            corner_radii,
            pressed_radii,
            selected_radii,
        ));
        if !spec.disabled && colors.elevation == ElevationLevel::Level0 {
            surface.hover_elevation = spec
                .variant
                .hover_elevation()
                .map(|hovered| Md3HoverElevation::new(colors.elevation, hovered));
        }
        if !spec.disabled
            && let Some(hovered) = style.hover_elevation
        {
            surface.hover_elevation = Some(Md3HoverElevation::new(colors.elevation, hovered));
        }
        // Per-state style elevations (WP-24-6) switch the surface to
        // the shared base binding; the variant hover level rides
        // along as its hover fallback.
        surface.base_elevation = button_style_base_elevation(
            &style,
            colors.elevation,
            if colors.elevation == ElevationLevel::Level0 {
                spec.variant.hover_elevation()
            } else {
                None
            },
        );

        if colors.border.is_some() || style.side_width_for(spawn_state).is_some() {
            surface.node.border = UiRect::all(Val::Px(border_dp));
        }

        // Issue #240: `fill_width` makes the painted surface follow the
        // root width, mirroring Flutter's tight-width behaviour (a
        // builder flag would miss the stretched-parent case); no sync
        // writes `flex_grow`, so later spec mutations keep it.
        let parts = spawn_action_parts(commands, parent, theme, surface, true);
        let root = parts.root;
        geometry_binding.painted_entity = Some(parts.painted);
        commands.entity(root).insert(geometry_binding);
        if let Some(hints) = fixed_size_hints {
            commands.entity(root).insert(hints);
        }

        if let Some(child) = spec.child {
            // Custom content lives on the painted surface, like the
            // built-in label/icon, so the whole painted box (not the
            // padded footprint) frames it.
            commands.entity(parts.painted).add_child(child);
        }
        if spec.autofocus && !spec.disabled {
            commands.entity(root).insert(AutoFocus);
        }

        let mut entity = commands.entity(root);
        entity.insert((spec.clone(), Md3ButtonMarker));
        if spec.toggle_state.is_selected() {
            entity.insert(Md3Selected);
        }
        if spec.disabled {
            entity.insert((Md3Disabled, InteractionDisabled));
        }
        // Registered unconditionally: a host may mutate `toggle_state` to
        // toggleable at runtime (the `Changed` sync repaints), and the
        // observer's own guard (`common.rs` on_common_button_activate)
        // already returns early for non-toggleable buttons.
        entity.observe(on_common_button_activate);
        if let Some(text) = &spec.tooltip {
            super::icon_button::attach_action_tooltip(commands, root, text, theme);
        }

        root
    }
}

impl From<CommonButton> for Md3CommonButton {
    fn from(spec: CommonButton) -> Self {
        Self {
            spec,
            elevated_theme: None,
            filled_theme: None,
            outlined_theme: None,
            text_theme: None,
        }
    }
}

/// Queries every toggle-button repaint needs, shared by the common-button
/// and icon-button observers and their `Changed` sync systems so the toggle
/// application below is written exactly once.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared by the sibling buttons modules (icon_actions, systems) through the private buttons facade; pub(crate) is the visibility ceiling, pub would expose this SystemParam in the public API"
)]
#[derive(SystemParam)]
pub(crate) struct ToggleButtonVisuals<'w, 's> {
    /// Root → painted-surface redirect for every action root (see
    /// [`Md3ActionPaintedSurface`]); visual mirrors key on the painted
    /// entity resolved through [`Self::painted_of`].
    pub(super) painted: Query<'w, 's, &'static Md3ActionPaintedSurface>,
    pub(super) children: Query<'w, 's, &'static Children>,
    pub(super) icons: Query<'w, 's, (), With<Md3ButtonIcon>>,
    /// Label and glyph text bodies for the runtime content syncs: every
    /// built-in child carries `Text`; icon children additionally carry
    /// [`Md3ButtonIcon`].
    pub(super) contents: Query<
        'w,
        's,
        (
            &'static mut Text,
            Option<&'static mut Md3ButtonIcon>,
            Option<&'static mut TextFont>,
        ),
    >,
    pub(super) hovers: Query<'w, 's, &'static Md3HoverElevation>,
    /// Existing base-elevation bindings, read by palette repaints so a
    /// toggle/sync preserves their per-state levels (pressed/focused/
    /// hover/disabled) while the resting level follows the new palette.
    pub(super) bases: Query<'w, 's, &'static Md3BaseElevation>,
    pub(super) shapes: Query<'w, 's, &'static Md3ActionShape>,
    pub(super) pressed: Query<'w, 's, (), With<Pressed>>,
    pub(super) palettes: Query<'w, 's, &'static Md3ActionPaletteTransition>,
    pub(super) backgrounds: Query<'w, 's, &'static BackgroundColor>,
    pub(super) borders: Query<'w, 's, &'static BorderColor>,
    pub(super) texts: Query<'w, 's, &'static TextColor>,
    pub(super) elevations: Query<'w, 's, &'static ThemeElevation>,
    pub(super) nodes: Query<'w, 's, &'static mut Node>,
    pub(super) spacings: Query<'w, 's, &'static mut LetterSpacing>,
    pub(super) line_heights: Query<'w, 's, &'static mut LineHeight>,
    pub(super) ripples: Query<'w, 's, &'static mut Md3RippleState>,
    /// The single-layer fade and the stacked highlights, repainted with
    /// the palette's per-state overlay roles on every toggle/sync (see
    /// `apply_state_layer_tokens`); explicit tints survive.
    pub(super) fades: Query<'w, 's, &'static mut Md3StateLayerFade>,
    pub(super) stackeds: Query<'w, 's, &'static mut Md3StackedHighlights>,
    pub(super) morphs: Query<'w, 's, &'static mut Md3ShapeMorphState>,
    pub(super) a11ys: Query<'w, 's, &'static mut Md3A11yMeta>,
    pub(super) tabs: Query<'w, 's, (), With<TabIndex>>,
}

impl ToggleButtonVisuals<'_, '_> {
    /// Resolves the painted inner surface of an action root, falling back
    /// to the root itself for surfaces without the redirect marker.
    pub(super) fn painted_of(&self, entity: Entity) -> Entity {
        self.painted
            .get(entity)
            .map_or(entity, |marker| marker.painted)
    }
}

/// Synchronises the disabled markers and tab stop of one action root.
///
/// Single implementation of the block the toggle visuals, the FAB
/// `Changed` sync, and the segmented sync all need: disabled inserts
/// [`Md3Disabled`] + `InteractionDisabled` and drops the tab stop;
/// enabled removes the markers and restores the tab stop only when
/// absent (`already_tabbable`), so a fresh focus ring never clears the
/// visibility the focus system just painted. The
/// `AutoDirectionalNavigation` marker rides the same enabled branch
/// (WP-25-5/B25, mirroring the spawn-time stamp in `surface.rs`):
/// the foundation directional feed collects marked entities by
/// geometry alone, so a runtime-disabled root must lose the marker
/// or it stays an arrow-key target, and a spawn-disabled root that
/// is later enabled must gain it or it never becomes one.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared by buttons/systems and the segmented spawn in actions/groups through the private buttons facade (buttons/mod.rs); pub(crate) is the visibility ceiling, pub would expose it in the public API"
)]
pub(crate) fn sync_disabled_markers(
    commands: &mut Commands,
    entity: Entity,
    disabled: bool,
    already_tabbable: bool,
) {
    if disabled {
        commands
            .entity(entity)
            .insert((Md3Disabled, InteractionDisabled))
            .remove::<(
                TabIndex,
                Md3FocusRing,
                bevy::ui::auto_directional_navigation::AutoDirectionalNavigation,
            )>();
    } else {
        commands
            .entity(entity)
            .remove::<(Md3Disabled, InteractionDisabled)>();
        if !already_tabbable {
            commands.entity(entity).insert((
                TabIndex(0),
                Md3FocusRing::new(),
                bevy::ui::auto_directional_navigation::AutoDirectionalNavigation::default(),
            ));
        }
    }
}

/// Applies one toggle-button selection state to every visual mirror.
///
/// The single implementation behind the common-button and icon-button
/// toggle observers and their programmatic `Changed` sync systems: the
/// palette/hover differences between the two families arrive as parameters
/// (`container_color`/`content_color` overrides, the custom `child` skip,
/// and the `hover_elevation` binding). Never emits [`Md3Toggled`] — callers
/// own activation events. A disabled application synchronises the blocking
/// markers, tab stop, and accessibility state and repaints the disabled
/// palette ([`disabled_action_colors`]: container `onSurface` 12 %,
/// content 38 %, border 12 % directed without a theme token, honouring the
/// style's disabled/side overrides) with the same 200 ms blend, so a
/// programmatic `disabled = true` mutation lands on exactly the colours a
/// button spawned disabled paints. `previous_colors` names the palette
/// visible before the flip so the 200 ms blend starts from it (the content
/// fallback reads the root `TextColor`, which toggle buttons do not
/// carry); sync callers pass the current colours.
pub(super) fn apply_toggle_button_visuals(
    visuals: &mut ToggleButtonVisuals,
    commands: &mut Commands,
    theme: &Md3Theme,
    entity: Entity,
    selected: bool,
    disabled: bool,
    colors: ActionColors,
    previous_colors: ActionColors,
    container_color: Option<Color>,
    content_color: Option<Color>,
    icon_color: Option<Color>,
    style: &super::style::Md3ButtonStyle,
    child: Option<Entity>,
    hover_elevation: Option<Md3HoverElevation>,
    supports_toggled: bool,
) {
    if selected {
        commands.entity(entity).insert(Md3Selected);
    } else {
        commands.entity(entity).remove::<Md3Selected>();
    }
    sync_disabled_markers(commands, entity, disabled, visuals.tabs.contains(entity));
    if let Ok(mut a11y) = visuals.a11ys.get_mut(entity) {
        a11y.selected = selected;
        // Common toggle buttons expose a checked state; icon toggles
        // expose `selected` only (Flutter parity, WP-8).
        a11y.toggled = supports_toggled.then_some(if selected {
            crate::core::a11y::Md3A11yToggled::True
        } else {
            crate::core::a11y::Md3A11yToggled::False
        });
        a11y.disabled = disabled;
    }
    // Disabled surfaces repaint the disabled tints (see the doc above);
    // enabled surfaces keep their explicit overrides, and a style side
    // colour paints the border directly in both states like at spawn.
    let (effective_container, effective_border, effective_content, effective_icon_color) =
        if disabled {
            let disabled_colors = disabled_action_colors(theme, colors, style);
            (
                disabled_colors.container,
                disabled_colors.border,
                Some(disabled_colors.content),
                None,
            )
        } else {
            (
                container_color,
                style_side_color(style, selected),
                content_color,
                icon_color,
            )
        };
    let scheme = theme.color_scheme();
    let painted = visuals.painted_of(entity);
    let from = PaletteFrom::capture(
        entity,
        painted,
        &visuals.palettes,
        &visuals.backgrounds,
        &visuals.borders,
        &visuals.texts,
        &visuals.elevations,
        effective_container.unwrap_or_else(|| {
            previous_colors
                .container
                .map_or(Color::NONE, |token| scheme.color(token))
        }),
        effective_content.unwrap_or_else(|| scheme.color(previous_colors.content)),
        previous_colors
            .border
            .map_or(Color::NONE, |token| scheme.color(token)),
        previous_colors.elevation.dp(),
    );
    apply_action_palette(
        commands,
        entity,
        painted,
        theme,
        colors,
        effective_container,
        effective_border,
        effective_content,
        effective_icon_color,
        child,
        visuals.children.get(painted).ok(),
        &visuals.icons,
        hover_elevation,
        visuals.bases.get(entity).ok().copied(),
        from,
        style.animation_duration(),
    );
    if let Some(shape) = visuals.shapes.get(entity).ok().copied() {
        let radii = shape.radii(visuals.pressed.get(entity).is_ok(), selected);
        retarget_action_shape(
            entity,
            painted,
            radii,
            shape.resting,
            &mut visuals.nodes,
            &mut visuals.ripples,
            &mut visuals.morphs,
        );
    }
    if let Ok(mut ripple) = visuals.ripples.get_mut(entity) {
        // Disabled applications pass the disabled colour row here: its
        // `onSurface` state-layer role (and the direct container tint,
        // which keeps the material base transparent) match the spawn-time
        // disabled ripple roles.
        apply_action_ripple(&mut ripple, colors, effective_container);
    }
    // Per-state overlay roles follow the new palette (a selection flip
    // swaps the hover/pressed/focus washes too); the style's overlay
    // alpha scale reapplies to the focus alpha like at spawn.
    let mut fade = visuals.fades.get_mut(entity).ok();
    let mut stacked = visuals.stackeds.get_mut(entity).ok();
    apply_state_layer_tokens(
        fade.as_deref_mut(),
        stacked.as_deref_mut(),
        colors,
        style.overlay_alpha.unwrap_or(1.0),
    );
}

/// Entity-scoped observer that flips a toggle common button.
fn on_common_button_activate(
    activate: On<Activate>,
    theme: Res<Md3Theme>,
    mut buttons: Query<(
        &mut CommonButton,
        &mut Md3InteractionState,
        Option<&Md3Disabled>,
    )>,
    mut visuals: ToggleButtonVisuals,
    mut commands: Commands,
) {
    let entity = activate.entity;
    let Ok((mut button, mut interaction, disabled)) = buttons.get_mut(entity) else {
        return;
    };
    if disabled.is_some() || button.disabled || !button.toggle_state.is_toggleable() {
        return;
    }
    // The blend must start from the palette visible before the flip: the
    // content fallback in `apply_toggle_button_visuals` reads the root
    // `TextColor`, which toggle buttons do not carry, so it has to name the
    // previous palette.
    let previous_colors = button.colors();
    button.toggle_state = button.toggle_state.toggled();
    interaction.selected = button.toggle_state.is_selected();
    let selected = button.toggle_state.is_selected();
    let colors = button.colors();
    let hover_elevation = visuals.hovers.get(entity).ok().copied();
    // Style per-state colours resolve on the live post-flip state
    // (WP-24-6/B01); the observer only runs enabled, so the disabled
    // slot comes from the `Changed` sync's disabled repaint.
    let flip_state = *interaction;
    let container_color = button
        .container_color
        .or_else(|| button.style.background_for(flip_state));
    let content_color = button
        .content_color
        .or_else(|| button.style.foreground_for(flip_state));
    apply_toggle_button_visuals(
        &mut visuals,
        &mut commands,
        &theme,
        entity,
        selected,
        button.disabled,
        colors,
        previous_colors,
        container_color,
        content_color,
        button.style.icon_color,
        &button.style,
        button.child,
        hover_elevation,
        true,
    );
    commands.trigger(Md3Toggled { entity, selected });
}

/// Spawns a common button of the given variant.
///
/// Shared helper behind the five variant convenience functions below.
fn spawn_variant_button(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    label: impl Into<String>,
    variant: Md3ButtonVariant,
) -> Entity {
    Md3CommonButton::new(label)
        .variant(variant)
        .spawn(commands, parent, theme)
}

/// Spawns a filled common button.
#[must_use]
pub fn md_filled_button(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    label: impl Into<String>,
) -> Entity {
    spawn_variant_button(commands, parent, theme, label, Md3ButtonVariant::Filled)
}

/// Spawns a tonal common button.
#[must_use]
pub fn md_tonal_button(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    label: impl Into<String>,
) -> Entity {
    spawn_variant_button(commands, parent, theme, label, Md3ButtonVariant::Tonal)
}

/// Spawns an outlined common button.
#[must_use]
pub fn md_outlined_button(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    label: impl Into<String>,
) -> Entity {
    spawn_variant_button(commands, parent, theme, label, Md3ButtonVariant::Outlined)
}

/// Spawns an elevated common button.
#[must_use]
pub fn md_elevated_button(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    label: impl Into<String>,
) -> Entity {
    spawn_variant_button(commands, parent, theme, label, Md3ButtonVariant::Elevated)
}

/// Spawns a text common button.
#[must_use]
pub fn md_text_button(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    label: impl Into<String>,
) -> Entity {
    spawn_variant_button(commands, parent, theme, label, Md3ButtonVariant::Text)
}

#[cfg(test)]
mod tests {
    use bevy::app::App;
    use bevy::prelude::MinimalPlugins;

    use super::{CommonButton, Md3CommonButton};
    use crate::Md3Plugin;
    use crate::foundations::theme::Md3Theme;

    #[test]
    fn button_spawn_survives_inverted_max_and_min_with_fixed_size() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(Md3Plugin);
        let parent = app.world_mut().spawn_empty().id();
        let theme = Md3Theme::default();
        // Maximum below the tier minimum, with a fixed size: must not
        // panic in `f32::clamp`.
        let inverted = {
            let mut commands = app.world_mut().commands();
            Md3CommonButton::new("OK")
                .fixed_size_dp(100.0, 50.0)
                .maximum_width_dp(10.0)
                .maximum_height_dp(10.0)
                .spawn(&mut commands, parent, &theme)
        };
        // NaN maxima are the remaining `clamp` panic path.
        let nan_maxima = {
            let mut commands = app.world_mut().commands();
            Md3CommonButton::new("OK")
                .fixed_size_dp(100.0, 50.0)
                .maximum_width_dp(f32::NAN)
                .maximum_height_dp(f32::NAN)
                .spawn(&mut commands, parent, &theme)
        };
        app.update();
        assert!(
            app.world().get::<CommonButton>(inverted).is_some(),
            "inverted-maximum button spawned"
        );
        assert!(
            app.world().get::<CommonButton>(nan_maxima).is_some(),
            "NaN-maximum button spawned"
        );
    }
}
