//! Slider builder colour and theme setters.
//!
//! Split from `slider.rs` for the line limit (WP-24-5). Holds the
//! `SliderThemeData` clone slot and the per-role widget colour properties,
//! resolved as `widget > builder theme > Md3Theme.slider_theme > M3 defaults`
//! at spawn and stored whole for the live repaint (WP-26-2/MAT-31).

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::picking::Pickable;
use bevy::ui::{BackgroundColor, BorderColor, BorderRadius, Node, PositionType, UiRect, Val};

use super::super::slider_indicator::SliderTrackInset;
use super::super::slider_paint::shape_border_radius;
use super::super::slider_state::{
    Md3ShowValueIndicator, Md3SliderAllowedInteraction, Md3SliderEndOverlay, Md3SliderGeneration,
    Md3SliderKind, Md3SliderMeasureThumb, Md3SliderOrientation, Md3SliderOverlay, Md3SliderSize,
    Md3SliderState, Md3SliderStyleProperties, Md3SliderTick, SLIDER_OVERLAY_DP,
    SLIDER_VALUE_BUBBLE_HEIGHT_DP, display_fraction, slider_percent, slider_secondary_track_color,
    slider_tick_color, slider_tick_is_active,
};
use super::Md3Slider;
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::shape::ShapeSpec;
use crate::foundations::state_layer::disabled_color_for;
use crate::foundations::state_property::{
    Md3SliderThemeData, Md3StateProperty, resolve_state_property,
};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor};
use bevy::ui_widgets::SliderThumb;

impl Md3Slider {
    /// Sets the component-theme overrides (`SliderThemeData`).
    ///
    /// WP-24-5. They resolve per interaction state, under the widget colour
    /// parameters below and over `Md3Theme::slider_theme`.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3SliderThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the active track colour role per interaction state
    /// (Flutter `Slider.activeTrackColor`).
    #[must_use]
    pub const fn active_track_color(mut self, color: Md3StateProperty<SemanticToken>) -> Self {
        self.active_track_color = Some(color);
        self
    }

    /// Sets the inactive track colour role per interaction state
    /// (Flutter `Slider.inactiveTrackColor`).
    #[must_use]
    pub const fn inactive_track_color(mut self, color: Md3StateProperty<SemanticToken>) -> Self {
        self.inactive_track_color = Some(color);
        self
    }

    /// Sets the secondary active track colour role per interaction
    /// state (Flutter `Slider.secondaryActiveTrackColor`).
    #[must_use]
    pub const fn secondary_active_track_color(
        mut self,
        color: Md3StateProperty<SemanticToken>,
    ) -> Self {
        self.secondary_active_track_color = Some(color);
        self
    }

    /// Sets the disabled active track colour role (Flutter
    /// `Slider.disabledActiveTrackColor`); resolved under the
    /// disabled alpha like the M3 disabled defaults.
    #[must_use]
    pub const fn disabled_active_track_color(
        mut self,
        color: Md3StateProperty<SemanticToken>,
    ) -> Self {
        self.disabled_active_track_color = Some(color);
        self
    }

    /// Sets the disabled inactive track colour role (Flutter
    /// `Slider.disabledInactiveTrackColor`).
    #[must_use]
    pub const fn disabled_inactive_track_color(
        mut self,
        color: Md3StateProperty<SemanticToken>,
    ) -> Self {
        self.disabled_inactive_track_color = Some(color);
        self
    }

    /// Sets the thumb colour role per interaction state (Flutter
    /// `Slider.thumbColor`).
    #[must_use]
    pub const fn thumb_color(mut self, color: Md3StateProperty<SemanticToken>) -> Self {
        self.thumb_color = Some(color);
        self
    }

    /// Sets the disabled thumb colour role (Flutter
    /// `Slider.disabledThumbColor`).
    #[must_use]
    pub const fn disabled_thumb_color(mut self, color: Md3StateProperty<SemanticToken>) -> Self {
        self.disabled_thumb_color = Some(color);
        self
    }

    /// Sets the value-indicator bubble fill role (Flutter
    /// `Slider.valueIndicatorColor`).
    #[must_use]
    pub const fn value_indicator_color(mut self, color: Md3StateProperty<SemanticToken>) -> Self {
        self.value_indicator_color = Some(color);
        self
    }

    /// Sets the track height in dp, winning over the theme slot.
    ///
    /// WP-27-1/MAT-31-Rest; Flutter `SliderThemeData.trackHeight`. It also
    /// wins over the generation thickness at spawn. Non-finite or
    /// non-positive input keeps the current value.
    #[must_use]
    pub const fn track_height(mut self, height_dp: f32) -> Self {
        if height_dp.is_finite() && height_dp > 0.0 {
            self.track_height_dp = Some(height_dp);
        }
        self
    }

    /// Sets the minimum range-thumb separation in dp, winning over the theme slot.
    ///
    /// WP-27-1/MAT-31-Rest; Flutter `minThumbSeparation`. It also wins over
    /// the generation separation; discrete sliders still separate by 0.
    /// Non-finite or negative input keeps the current value.
    #[must_use]
    pub const fn min_thumb_separation(mut self, separation_dp: f32) -> Self {
        if separation_dp.is_finite() && separation_dp >= 0.0 {
            self.min_thumb_separation_dp = Some(separation_dp);
        }
        self
    }

    /// Sets the active/inactive track gap in dp (WP-30-2; Flutter
    /// `SliderThemeData.trackGap`): wins over the generation default.
    /// Non-finite or negative input keeps the current value.
    #[must_use]
    pub const fn track_gap(mut self, gap_dp: f32) -> Self {
        if gap_dp.is_finite() && gap_dp >= 0.0 {
            self.track_gap_dp = Some(gap_dp);
        }
        self
    }

    /// Sets the thumb corner geometry (WP-27-1/MAT-31-Rest; Flutter
    /// `thumbShape` reduced to its corner radii).
    #[must_use]
    pub const fn thumb_shape(mut self, shape: ShapeSpec) -> Self {
        self.thumb_shape = Some(shape);
        self
    }

    /// Sets the track corner geometry (WP-27-1/MAT-31-Rest; Flutter
    /// `trackShape` reduced to its corner radii).
    #[must_use]
    pub const fn track_shape(mut self, shape: ShapeSpec) -> Self {
        self.track_shape = Some(shape);
        self
    }

    /// Sets the overlay-halo corner geometry (WP-27-1/MAT-31-Rest;
    /// Flutter `overlayShape` reduced to its corner radii).
    #[must_use]
    pub const fn overlay_shape(mut self, shape: ShapeSpec) -> Self {
        self.overlay_shape = Some(shape);
        self
    }

    /// Sets the tick-mark corner geometry (WP-27-1/MAT-31-Rest;
    /// Flutter `tickMarkShape` reduced to its corner radii).
    #[must_use]
    pub const fn tick_mark_shape(mut self, shape: ShapeSpec) -> Self {
        self.tick_mark_shape = Some(shape);
        self
    }

    /// Sets the value-indicator bubble corner geometry
    /// (WP-27-1/MAT-31-Rest; Flutter `valueIndicatorShape` reduced
    /// to its corner radii).
    #[must_use]
    pub const fn value_indicator_shape(mut self, shape: ShapeSpec) -> Self {
        self.value_indicator_shape = Some(shape);
        self
    }

    /// Sets the range-slider thumb corner geometry (WP-30-2;
    /// Flutter `SliderThemeData.rangeThumbShape` reduced to its
    /// corner radii); wins over [`Self::thumb_shape`] on range
    /// sliders.
    #[must_use]
    pub const fn range_thumb_shape(mut self, shape: ShapeSpec) -> Self {
        self.range_thumb_shape = Some(shape);
        self
    }

    /// Sets the range-slider track corner geometry (WP-30-2;
    /// Flutter `SliderThemeData.rangeTrackShape`); wins over
    /// [`Self::track_shape`] on range sliders.
    #[must_use]
    pub const fn range_track_shape(mut self, shape: ShapeSpec) -> Self {
        self.range_track_shape = Some(shape);
        self
    }

    /// Sets the range-slider tick-mark corner geometry (WP-30-2;
    /// Flutter `SliderThemeData.rangeTickMarkShape`); wins over
    /// [`Self::tick_mark_shape`] on range sliders.
    #[must_use]
    pub const fn range_tick_mark_shape(mut self, shape: ShapeSpec) -> Self {
        self.range_tick_mark_shape = Some(shape);
        self
    }

    /// Sets the range-slider value-indicator corner geometry
    /// (WP-30-2; Flutter `SliderThemeData.rangeValueIndicatorShape`);
    /// wins over [`Self::value_indicator_shape`] on range sliders.
    #[must_use]
    pub const fn range_value_indicator_shape(mut self, shape: ShapeSpec) -> Self {
        self.range_value_indicator_shape = Some(shape);
        self
    }
}

/// Spawn-resolved slider theme tokens.
///
/// WP-24-5. The effective theme clone plus the eight role tokens resolved
/// as `widget > builder theme > Md3Theme.slider_theme` against the spawn
/// interaction; `None` keeps the generation defaults.
///
/// These seed only the initial paint. The live repaint resolves the whole
/// properties from [`Md3Slider::style_properties`] instead.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Md3SliderThemeTokens {
    /// Effective theme clone (padding slot reads from here).
    pub(super) theme_data: Md3SliderThemeData,
    /// Active track role.
    pub(super) active_track: Option<SemanticToken>,
    /// Inactive track role.
    pub(super) inactive_track: Option<SemanticToken>,
    /// Secondary active track role.
    pub(super) secondary_track: Option<SemanticToken>,
    /// Disabled active track role.
    pub(super) disabled_active_track: Option<SemanticToken>,
    /// Disabled inactive track role.
    pub(super) disabled_inactive_track: Option<SemanticToken>,
    /// Thumb role.
    pub(super) thumb: Option<SemanticToken>,
    /// Disabled thumb role.
    pub(super) disabled_thumb: Option<SemanticToken>,
    /// Value-indicator bubble role.
    pub(super) value_indicator: Option<SemanticToken>,
    /// Track height override (WP-27-1/MAT-31-Rest).
    pub(super) track_height_dp: Option<f32>,
    /// Minimum thumb separation override (MAT-31-Rest).
    pub(super) min_thumb_separation_dp: Option<f32>,
    /// Thumb corner geometry (MAT-31-Rest).
    pub(super) thumb_shape: Option<ShapeSpec>,
    /// Track corner geometry (MAT-31-Rest).
    pub(super) track_shape: Option<ShapeSpec>,
    /// Overlay-halo corner geometry (MAT-31-Rest).
    pub(super) overlay_shape: Option<ShapeSpec>,
    /// Tick-mark corner geometry (MAT-31-Rest).
    pub(super) tick_mark_shape: Option<ShapeSpec>,
    /// Value-indicator bubble corner geometry (MAT-31-Rest).
    pub(super) value_indicator_shape: Option<ShapeSpec>,
}

impl Md3Slider {
    /// Resolves the effective theme tokens for `spawn` (see the
    /// struct docs); `disabled` seeds the spawn interaction state.
    #[allow(
        clippy::too_many_lines,
        reason = "one cohesive per-field resolution of the complete slider theme token set"
    )]
    pub(super) fn resolve_theme_tokens(
        &self,
        theme: &Md3Theme,
        disabled: bool,
    ) -> Md3SliderThemeTokens {
        // WP-24-5: effective slider theme = builder clone filled
        // from `Md3Theme.slider_theme`; widget colour properties win
        // per state over it (`widget > builder theme > Md3Theme
        // field > M3 defaults`, `slider_theme.dart`).
        let mut theme_data = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.slider_theme.as_ref());
        // WP-27-1: builder geometry overrides win over the effective
        // theme data (widget > builder theme > Md3Theme.slider_theme)
        // and feed both the themed spawn paint and the state fields.
        if let Some(height) = self.track_height_dp {
            theme_data.track_height_dp = Some(height);
        }
        if let Some(separation) = self.min_thumb_separation_dp {
            theme_data.min_thumb_separation_dp = Some(separation);
        }
        if let Some(gap) = self.track_gap_dp {
            theme_data.track_gap_dp = Some(gap);
        }
        if let Some(shape) = self.thumb_shape {
            theme_data.thumb_shape = Some(shape);
            theme_data.range_thumb_shape = Some(shape);
        }
        if let Some(shape) = self.track_shape {
            theme_data.track_shape = Some(shape);
            theme_data.range_track_shape = Some(shape);
        }
        if let Some(shape) = self.range_thumb_shape {
            theme_data.range_thumb_shape = Some(shape);
        }
        if let Some(shape) = self.range_track_shape {
            theme_data.range_track_shape = Some(shape);
        }
        if let Some(shape) = self.overlay_shape {
            theme_data.overlay_shape = Some(shape);
        }
        if let Some(shape) = self.tick_mark_shape {
            theme_data.tick_mark_shape = Some(shape);
            theme_data.range_tick_mark_shape = Some(shape);
        }
        if let Some(shape) = self.range_tick_mark_shape {
            theme_data.range_tick_mark_shape = Some(shape);
        }
        if let Some(shape) = self.value_indicator_shape {
            theme_data.value_indicator_shape = Some(shape);
            theme_data.range_value_indicator_shape = Some(shape);
        }
        if let Some(shape) = self.range_value_indicator_shape {
            theme_data.range_value_indicator_shape = Some(shape);
        }
        let spawn_interaction = Md3InteractionState {
            disabled,
            ..Md3InteractionState::new()
        };
        let resolve_token =
            |widget: Option<&Md3StateProperty<SemanticToken>>,
             theme_property: Option<&Md3StateProperty<SemanticToken>>| {
                resolve_state_property(widget, theme_property, spawn_interaction).copied()
            };
        let active_track = resolve_token(
            self.active_track_color.as_ref(),
            theme_data.active_track_color.as_ref(),
        );
        let inactive_track = resolve_token(
            self.inactive_track_color.as_ref(),
            theme_data.inactive_track_color.as_ref(),
        );
        let secondary_track = resolve_token(
            self.secondary_active_track_color.as_ref(),
            theme_data.secondary_active_track_color.as_ref(),
        );
        let disabled_active_track = resolve_token(
            self.disabled_active_track_color.as_ref(),
            theme_data.disabled_active_track_color.as_ref(),
        );
        let disabled_inactive_track = resolve_token(
            self.disabled_inactive_track_color.as_ref(),
            theme_data.disabled_inactive_track_color.as_ref(),
        );
        let thumb = resolve_token(self.thumb_color.as_ref(), theme_data.thumb_color.as_ref());
        let disabled_thumb = resolve_token(
            self.disabled_thumb_color.as_ref(),
            theme_data.disabled_thumb_color.as_ref(),
        );
        let value_indicator = resolve_token(
            self.value_indicator_color.as_ref(),
            theme_data.value_indicator_color.as_ref(),
        );
        // WP-27-1/MAT-31-Rest: geometry slots resolve widget >
        // builder theme > `Md3Theme.slider_theme` (already merged
        // into `theme_data`); validity repairs happen where the
        // state reads them (`track_thickness_dp`, separation).
        let track_height_dp = theme_data.track_height_dp;
        let min_thumb_separation_dp = theme_data.min_thumb_separation_dp;
        let thumb_shape = theme_data.thumb_shape;
        let track_shape = theme_data.track_shape;
        let overlay_shape = theme_data.overlay_shape;
        let tick_mark_shape = theme_data.tick_mark_shape;
        let value_indicator_shape = theme_data.value_indicator_shape;
        Md3SliderThemeTokens {
            theme_data,
            active_track,
            inactive_track,
            secondary_track,
            disabled_active_track,
            disabled_inactive_track,
            thumb,
            disabled_thumb,
            value_indicator,
            track_height_dp,
            min_thumb_separation_dp,
            thumb_shape,
            track_shape,
            overlay_shape,
            tick_mark_shape,
            value_indicator_shape,
        }
    }

    /// Builds the live style properties stored on the spawned root.
    ///
    /// WP-26-2/MAT-31. Per role, the widget property is filled from the
    /// effective theme property (`widget > builder theme >
    /// Md3Theme.slider_theme`, with per-state fallthrough); the advance loop
    /// resolves it against the living interaction.
    pub(super) fn style_properties(
        &self,
        theme_data: &Md3SliderThemeData,
    ) -> Md3SliderStyleProperties {
        /// Resolves one role's property: widget states win over theme states.
        fn effective(
            widget: Option<&Md3StateProperty<SemanticToken>>,
            theme_property: Option<&Md3StateProperty<SemanticToken>>,
        ) -> Option<Md3StateProperty<SemanticToken>> {
            match (widget, theme_property) {
                (Some(widget), Some(theme_property)) => Some(widget.filled_from(theme_property)),
                (Some(widget), None) => Some(*widget),
                (None, Some(theme_property)) => Some(*theme_property),
                (None, None) => None,
            }
        }
        Md3SliderStyleProperties {
            active_track: effective(
                self.active_track_color.as_ref(),
                theme_data.active_track_color.as_ref(),
            ),
            inactive_track: effective(
                self.inactive_track_color.as_ref(),
                theme_data.inactive_track_color.as_ref(),
            ),
            secondary_track: effective(
                self.secondary_active_track_color.as_ref(),
                theme_data.secondary_active_track_color.as_ref(),
            ),
            disabled_active_track: effective(
                self.disabled_active_track_color.as_ref(),
                theme_data.disabled_active_track_color.as_ref(),
            ),
            disabled_inactive_track: effective(
                self.disabled_inactive_track_color.as_ref(),
                theme_data.disabled_inactive_track_color.as_ref(),
            ),
            thumb: effective(self.thumb_color.as_ref(), theme_data.thumb_color.as_ref()),
            disabled_thumb: effective(
                self.disabled_thumb_color.as_ref(),
                theme_data.disabled_thumb_color.as_ref(),
            ),
            // WP-27-1: theme-only roles (no widget setters exist for
            // the disabled secondary segment or the overlay halo).
            disabled_secondary_track: theme_data.disabled_secondary_active_track_color,
            overlay: theme_data.overlay_color,
            value_indicator: effective(
                self.value_indicator_color.as_ref(),
                theme_data.value_indicator_color.as_ref(),
            ),
        }
    }
}

impl Md3Slider {
    /// Sets an accessible label.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// Builder state setters (WP-27-1 split from `slider/mod.rs` for
/// the LOC limit): the plain state-field setters.
impl Md3Slider {
    /// Sets the layout family.
    #[must_use]
    pub const fn kind(mut self, kind: Md3SliderKind) -> Self {
        self.state.kind = kind;
        self
    }

    /// Sets the track axis.
    #[must_use]
    pub const fn orientation(mut self, orientation: Md3SliderOrientation) -> Self {
        self.state.orientation = orientation;
        self
    }

    /// Sets the allowed pointer interactions.
    ///
    /// WP-10/T30; Flutter `allowedInteraction`. One of tap-and-slide
    /// (default), tap-only, slide-only, or slide-thumb-only. Keyboard and
    /// assistive-technology adjustments stay available in every mode.
    #[must_use]
    pub const fn allowed_interaction(mut self, interaction: Md3SliderAllowedInteraction) -> Self {
        self.state.allowed_interaction = interaction;
        self
    }

    /// Sets the size step.
    ///
    /// Deprecated in favour of generation-driven sizing (WP-6/SL1):
    /// track thickness and handle shape now come from
    /// [`Self::generation`]; the size step remains as the 2023 handle
    /// diameter override table.
    #[must_use]
    pub const fn size(mut self, size: Md3SliderSize) -> Self {
        self.state.size = size;
        self
    }

    /// Sets the visual generation (WP-6/SL1): 2023 (4 dp track, round
    /// thumb) or 2024 (16 dp track, 4×44 handle, gap, stop dot).
    #[must_use]
    pub const fn generation(mut self, generation: Md3SliderGeneration) -> Self {
        self.state.generation = generation;
        self
    }

    /// Sets the explicit track length in logical pixels (WP-6/SL2).
    ///
    /// Without a length the root takes `Percent(100)` of its parent
    /// with a 192 dp minimum fallback (Flutter's unbounded preference:
    /// 144 dp track + 48 dp overlay, `slider.dart:1216,1700`).
    #[must_use]
    pub const fn length(mut self, length_dp: f32) -> Self {
        if length_dp.is_finite() && length_dp >= 0.0 {
            self.length_dp = Some(length_dp);
        }
        self
    }

    /// Sets slider padding (WP-6/SL5, Flutter `Slider.padding`),
    /// applied as the root node's padding.
    #[must_use]
    pub const fn padding(mut self, padding: UiRect) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Sets the semantic value formatter (WP-7/SL5, Flutter
    /// `semanticFormatterCallback`): formats the a11y value text.
    #[must_use]
    pub const fn semantic_formatter(mut self, formatter: fn(f32) -> String) -> Self {
        self.state.semantic_formatter = Some(formatter);
        self
    }

    /// Sets the range start/end bubble labels (WP-7/RS1, Flutter
    /// `RangeLabels(start, end)`).
    #[must_use]
    pub fn value_labels(mut self, start: impl Into<String>, end: impl Into<String>) -> Self {
        self.state.label_start = Some(start.into());
        self.state.label_end = Some(end.into());
        self
    }

    /// Sets the secondary track value (WP-6/SL5).
    #[must_use]
    pub const fn secondary_track_value(mut self, value: f32) -> Self {
        if value.is_finite() {
            self.state.secondary_track_value = Some(value);
        }
        self
    }

    /// Sets the inclusive bounds.
    #[must_use]
    pub const fn bounds(mut self, min: f32, max: f32) -> Self {
        self.state.set_bounds(min, max);
        self
    }

    /// Sets the initial active value without snapping it to discrete steps.
    ///
    /// Flutter preserves the value supplied to a discrete `Slider` until the
    /// user interacts with it; snapping only happens through
    /// [`Md3SliderState::set_value`].
    #[must_use]
    pub const fn value(mut self, value: f32) -> Self {
        if value.is_finite() {
            let upper = if self.state.kind.is_range() {
                self.state.range_end
            } else {
                self.state.max
            };
            self.state.value = value.clamp(self.state.min, upper.max(self.state.min));
        }
        self
    }

    /// Sets the upper value of a range slider.
    #[must_use]
    pub const fn range_end(mut self, value: f32) -> Self {
        let _snapped = self.state.set_range_end(value);
        self
    }

    /// Enables discrete steps.
    #[must_use]
    pub const fn steps(mut self, steps: Option<u32>) -> Self {
        self.state.steps = steps;
        self
    }

    /// Reserves an inset icon at the leading edge.
    #[must_use]
    pub const fn inset_icon(mut self) -> Self {
        self.state.inset_icon = true;
        self
    }

    /// Shows the current value as a label.
    #[must_use]
    pub const fn value_label(mut self) -> Self {
        self.state.value_label = true;
        self
    }

    /// Selects when the value indicator is shown.
    ///
    /// Enables the indicator and replaces [`Md3SliderState::show_value_indicator`],
    /// mirroring `Slider.showValueIndicator`.
    #[must_use]
    pub const fn show_value_indicator(mut self, mode: Md3ShowValueIndicator) -> Self {
        self.state.value_label = true;
        self.state.show_value_indicator = mode;
        self
    }

    /// Overrides the indicator text with a caller-supplied label.
    ///
    /// Flutter renders `Slider.label` verbatim; without an override the crate
    /// formats the numeric value. (WP-6/SL4: the label is now owned as a
    /// `String` so it can be rebuilt dynamically.)
    #[must_use]
    pub fn value_label_text(mut self, label: impl Into<String>) -> Self {
        self.state.value_label = true;
        self.state.label_text = Some(label.into());
        self
    }

    /// Disables user input.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.state.disabled = true;
        self
    }
}

/// Stamps the themed geometry overrides onto the slider state.
///
/// WP-27-1, split for the line limit. `trackHeight`, `thumbSize` and
/// `minThumbSeparation` land on the state fields the geometry methods
/// consult, under any builder-set state values.
pub(super) const fn stamp_geometry_overrides(
    state: &mut Md3SliderState,
    theme_data: &Md3SliderThemeData,
) {
    if state.track_height_dp.is_none() {
        state.track_height_dp = theme_data.track_height_dp;
    }
    if state.thumb_size_dp.is_none() {
        state.thumb_size_dp = theme_data.thumb_size_dp;
    }
    if state.min_thumb_separation_dp.is_none() {
        state.min_thumb_separation_dp = theme_data.min_thumb_separation_dp;
    }
}

/// Resolves the themed track corner radius and thumb shape for the
/// spawn (WP-27-1): range shapes fall back to the standard shapes on
/// range sliders when unset.
#[must_use]
pub(super) fn spawn_shapes(
    theme_data: &Md3SliderThemeData,
    is_range: bool,
    track_thickness: f32,
) -> (BorderRadius, Option<ShapeSpec>) {
    let track_shape = if is_range {
        theme_data.range_track_shape.or(theme_data.track_shape)
    } else {
        theme_data.track_shape
    };
    let thumb_shape = if is_range {
        theme_data.range_thumb_shape.or(theme_data.thumb_shape)
    } else {
        theme_data.thumb_shape
    };
    (
        shape_border_radius(track_shape, track_thickness, track_thickness / 2.0),
        thumb_shape,
    )
}

/// Resolves one themed tick-mark token at spawn (WP-27-1): the
/// disabled pair while disabled, else the active/inactive pair by
/// span membership.
#[must_use]
pub(super) fn themed_tick_token(
    theme_data: &Md3SliderThemeData,
    disabled: bool,
    active: bool,
) -> Option<SemanticToken> {
    let interaction = Md3InteractionState {
        disabled,
        ..Md3InteractionState::new()
    };
    let resolve = |property: &Option<Md3StateProperty<SemanticToken>>| {
        property
            .as_ref()
            .and_then(|property| property.resolve(interaction))
            .copied()
    };
    if disabled {
        if active {
            resolve(&theme_data.disabled_active_tick_mark_color)
        } else {
            resolve(&theme_data.disabled_inactive_tick_mark_color)
        }
    } else if active {
        resolve(&theme_data.active_tick_mark_color)
    } else {
        resolve(&theme_data.inactive_tick_mark_color)
    }
}

/// Resolves the themed disabled secondary-track token at spawn
/// (WP-27-1 `disabledSecondaryActiveTrackColor`).
#[must_use]
pub(super) fn disabled_secondary_token(theme_data: &Md3SliderThemeData) -> Option<SemanticToken> {
    theme_data
        .disabled_secondary_active_track_color
        .as_ref()
        .and_then(|property| {
            property.resolve(Md3InteractionState {
                disabled: true,
                ..Md3InteractionState::new()
            })
        })
        .copied()
}

/// Resolves one tick-mark colour at spawn (WP-27-1): the themed
/// token wins opaque over the generation default.
#[must_use]
pub(super) fn themed_tick_color(
    scheme: &Md3ColorScheme,
    state: &Md3SliderState,
    position: f32,
    start: f32,
    span: f32,
    themed_token: Option<SemanticToken>,
) -> Color {
    themed_token.map_or_else(
        || {
            slider_tick_color(
                scheme,
                state.generation,
                position,
                start,
                span,
                state.disabled,
            )
        },
        |token| scheme.color(token),
    )
}

/// Resolves the themed tick-mark corner radius (WP-27-1).
#[must_use]
pub(super) fn themed_tick_radius(shape: Option<ShapeSpec>, dot_size: f32) -> BorderRadius {
    shape_border_radius(shape, dot_size, dot_size / 2.0)
}

/// Resolves the bubble border rect for a themed stroke (WP-27-1):
/// a 1 dp outline when a stroke token is set, else no border.
#[must_use]
pub(super) const fn bubble_border(stroke_token: Option<SemanticToken>) -> UiRect {
    if stroke_token.is_some() {
        UiRect::all(Val::Px(1.0))
    } else {
        UiRect::ZERO
    }
}

/// Resolves the disabled secondary-track colour at spawn (WP-27-1):
/// the themed token at the generation disabled alpha, else the
/// generation default.
#[must_use]
pub(super) fn disabled_secondary_color(
    theme_data: &Md3SliderThemeData,
    scheme: &Md3ColorScheme,
    generation: Md3SliderGeneration,
) -> Color {
    disabled_secondary_token(theme_data).map_or_else(
        || slider_secondary_track_color(scheme, generation, true),
        |token| {
            disabled_color_for(
                scheme,
                scheme.color(token),
                if generation.is_2024() { 0.38 } else { 0.12 },
            )
        },
    )
}

/// Resolves the themed thumb corner radius (WP-27-1).
#[must_use]
pub(super) fn themed_thumb_radius(
    thumb_shape: Option<ShapeSpec>,
    handle_along: f32,
    handle_cross: f32,
) -> BorderRadius {
    shape_border_radius(
        thumb_shape,
        handle_along.min(handle_cross),
        handle_along / 2.0,
    )
}

/// Resolves the themed overlay halo corner radius (WP-27-1).
#[must_use]
pub(super) fn themed_overlay_radius(theme_data: &Md3SliderThemeData) -> BorderRadius {
    shape_border_radius(
        theme_data.overlay_shape,
        SLIDER_OVERLAY_DP,
        SLIDER_OVERLAY_DP / 2.0,
    )
}

/// Stamps the themed tick binding on an enabled tick node (WP-27-1).
pub(super) fn stamp_tick_binding(
    commands: &mut Commands,
    tick_entity: Entity,
    disabled: bool,
    themed_token: Option<SemanticToken>,
) {
    if !disabled && let Some(token) = themed_token {
        commands
            .entity(tick_entity)
            .insert(ThemeBackgroundColor::new(token));
    }
}

/// Stamps the themed bubble stroke on the value-indicator bubble
/// (WP-27-1).
pub(super) fn stamp_bubble_stroke(
    commands: &mut Commands,
    bubble: Entity,
    scheme: &Md3ColorScheme,
    stroke_token: Option<SemanticToken>,
) {
    if let Some(token) = stroke_token {
        commands.entity(bubble).insert((
            BorderColor::all(scheme.color(token)),
            ThemeBorderColor::new(token),
        ));
    }
}

/// Resolves one tick's paint at spawn (WP-27-1): colour, corner
/// radius, and the binding token for `stamp_tick_binding`.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "tick inputs are independent spawn values; grouping them would invent a throwaway config type used once"
)]
pub(super) fn themed_tick_paint(
    theme_data: &Md3SliderThemeData,
    scheme: &Md3ColorScheme,
    state: &Md3SliderState,
    position: f32,
    start: f32,
    span: f32,
    dot_size: f32,
    active: bool,
) -> (Color, BorderRadius, Option<SemanticToken>) {
    let token = themed_tick_token(theme_data, state.disabled, active);
    (
        themed_tick_color(scheme, state, position, start, span, token),
        themed_tick_radius(state.tick_mark_shape, dot_size),
        token,
    )
}

/// Spawns one tick mark with its themed paint.
///
/// Split out for the line limit (WP-27-1). Position and margin placement
/// mirror the slider spawn, then the themed binding stamps on enabled ticks.
#[allow(
    clippy::too_many_arguments,
    reason = "tick inputs are independent spawn values; grouping them would invent a throwaway config type used once"
)]
pub(super) fn spawn_themed_tick(
    commands: &mut Commands,
    slider: Entity,
    theme_data: &Md3SliderThemeData,
    scheme: &Md3ColorScheme,
    state: &Md3SliderState,
    position: f32,
    start: f32,
    span: f32,
    dot_size: f32,
    vertical: bool,
    rtl: bool,
    inset: SliderTrackInset,
) {
    let dot_offset = Val::Px(-dot_size / 2.0);
    let tick_is_active = slider_tick_is_active(position, start, span);
    let (tick_color, tick_radius, themed_tick_token) = themed_tick_paint(
        theme_data,
        scheme,
        state,
        position,
        start,
        span,
        dot_size,
        tick_is_active,
    );
    let (dot_left, dot_top, dot_bottom, dot_margin) = if vertical {
        (
            Val::Percent(50.0),
            Val::Auto,
            slider_percent(inset.position(position)),
            UiRect {
                left: dot_offset,
                bottom: dot_offset,
                ..UiRect::ZERO
            },
        )
    } else {
        (
            slider_percent(inset.position(display_fraction(position, rtl))),
            Val::Percent(50.0),
            Val::Auto,
            UiRect {
                left: dot_offset,
                top: dot_offset,
                ..UiRect::ZERO
            },
        )
    };
    let tick_entity = commands
        .spawn((
            Md3SliderTick { position },
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(dot_size),
                height: Val::Px(dot_size),
                left: dot_left,
                top: dot_top,
                bottom: dot_bottom,
                margin: dot_margin,
                border_radius: tick_radius,
                ..Node::default()
            },
            BackgroundColor(tick_color),
            Pickable::IGNORE,
            ChildOf(slider),
        ))
        .id();
    stamp_tick_binding(commands, tick_entity, state.disabled, themed_tick_token);
}

/// Resolves the themed value-indicator bubble stroke token and
/// corner radius at spawn (WP-27-1).
#[must_use]
pub(super) fn themed_bubble(
    theme_data: &Md3SliderThemeData,
    shape: Option<ShapeSpec>,
) -> (Option<SemanticToken>, BorderRadius) {
    let stroke = theme_data
        .value_indicator_stroke_color
        .as_ref()
        .and_then(|property| property.resolve(Md3InteractionState::new()))
        .copied();
    let radius = shape_border_radius(
        shape,
        SLIDER_VALUE_BUBBLE_HEIGHT_DP,
        SLIDER_VALUE_BUBBLE_HEIGHT_DP / 2.0,
    );
    (stroke, radius)
}

/// Spawns the invisible native-mapping measure thumb at the thumb
/// position (see `Md3SliderMeasureThumb`): a `2 * inset`-sized
/// `SliderThumb` descendant makes `bevy_ui_widgets` tap/drag mapping
/// inset by the overlay radius at both ends, exactly Flutter's
/// track-rect mapping. Spawned before the handles so the descendant
/// search finds it first; asymmetric explicit padding cannot be
/// expressed this way and measures zero (the old full-root mapping).
pub(super) fn spawn_measure_thumb(
    commands: &mut Commands,
    slider: Entity,
    vertical: bool,
    fraction: f32,
    inset: SliderTrackInset,
) {
    let measure_edge = if (inset.start_dp - inset.end_dp).abs() <= f32::EPSILON {
        inset.start_dp * 2.0
    } else {
        0.0
    };
    let measure_half = Val::Px(-measure_edge / 2.0);
    let (measure_left, measure_top, measure_bottom, measure_margin) = if vertical {
        (
            Val::Percent(50.0),
            Val::Auto,
            slider_percent(inset.position(fraction)),
            UiRect {
                left: measure_half,
                bottom: measure_half,
                ..UiRect::ZERO
            },
        )
    } else {
        (
            slider_percent(inset.position(fraction)),
            Val::Percent(50.0),
            Val::Auto,
            UiRect {
                left: measure_half,
                top: measure_half,
                ..UiRect::ZERO
            },
        )
    };
    commands.spawn((
        Md3SliderMeasureThumb,
        SliderThumb,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Px(measure_edge),
            height: Val::Px(measure_edge),
            left: measure_left,
            top: measure_top,
            bottom: measure_bottom,
            margin: measure_margin,
            ..Node::default()
        },
        BackgroundColor(Color::NONE),
        Pickable::IGNORE,
        ChildOf(slider),
    ));
}

/// Spawns the per-thumb overlay halos (`slider.dart`
/// `_SliderOverlayShape`, `range_slider.dart:1897-1929`): a 48 dp
/// circle centred on each thumb, below the handles so the thumbs
/// paint over them.
pub(super) fn spawn_overlay_discs(
    commands: &mut Commands,
    slider: Entity,
    vertical: bool,
    rtl: bool,
    fraction: f32,
    end_fraction: Option<f32>,
    inset: SliderTrackInset,
    theme_data: &Md3SliderThemeData,
) {
    // State-layer halos around the thumbs (`slider.dart`
    // `_SliderOverlayShape`, `range_slider.dart:1897-1929`): a 48 dp
    // circle centred on each thumb whose alpha the 100 ms reaction
    // drives while that thumb is hovered or selected. They spawn
    // below the handles so the thumbs paint over the halos.
    let overlay_half = SLIDER_OVERLAY_DP / 2.0;
    for (disc_fraction, disc_upper) in
        core::iter::once((fraction, false)).chain(end_fraction.map(|end| (end, true)))
    {
        let (overlay_left, overlay_top, overlay_bottom, overlay_margin) = if vertical {
            (
                Val::Percent(50.0),
                Val::Auto,
                slider_percent(inset.position(disc_fraction)),
                UiRect {
                    left: Val::Px(-overlay_half),
                    bottom: Val::Px(-overlay_half),
                    ..UiRect::ZERO
                },
            )
        } else {
            (
                slider_percent(inset.position(display_fraction(disc_fraction, rtl))),
                Val::Percent(50.0),
                Val::Auto,
                UiRect {
                    left: Val::Px(-overlay_half),
                    top: Val::Px(-overlay_half),
                    ..UiRect::ZERO
                },
            )
        };
        let disc = commands
            .spawn((
                Md3SliderOverlay { slider },
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(SLIDER_OVERLAY_DP),
                    height: Val::Px(SLIDER_OVERLAY_DP),
                    left: overlay_left,
                    top: overlay_top,
                    bottom: overlay_bottom,
                    margin: overlay_margin,
                    border_radius: themed_overlay_radius(theme_data),
                    ..Node::default()
                },
                BackgroundColor(Color::NONE),
                Pickable::IGNORE,
                ChildOf(slider),
            ))
            .id();
        if disc_upper {
            commands.entity(disc).insert(Md3SliderEndOverlay);
        }
    }
}
