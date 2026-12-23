//! Slim `WidgetStateProperty` resolver (md-inputs WP-2, X1/C2).
//!
//! Flutter resolves widget values per [`Md3InteractionState`] through
//! `WidgetStateProperty` (`Widget -> Theme -> M3 defaults`,
//! `checkbox_theme.dart`, `radio_theme.dart`, `switch_theme.dart`,
//! `slider_theme.dart`). This module is the crate's Bevy-idiomatic
//! equivalent: a [`Md3StateProperty`] carries one optional value per
//! interaction state plus a default, and [`resolve_state_property`]
//! layers a widget-supplied property over an optional theme-resource
//! property. Builders store resolvers and write the resolved value at
//! spawn; runtime repaint follows the existing `Theme*Color` token
//! mirrors.
//!
//! Since WP-24-5 the four toggle/slider types and the input-border type
//! also live as [`Md3Theme`](super::theme::Md3Theme) fields (Flutter's
//! `ThemeData.checkboxTheme` etc.): spawns read the theme field under a
//! builder-supplied `theme_data` clone, which sits under the widget's own
//! property — `widget > builder theme > Md3Theme field > M3 default`,
//! with per-state fallthrough between the widget property and the
//! effective theme property.
//!
//! Inserting the standalone `*ThemeData` resource alone remains inert for
//! the toggle/slider types (spawns have no `World` access); it is kept as
//! the value type the theme field and the builder clones carry. The
//! input-decoration standalone resource is the exception: the text-field
//! visual sync reads it per frame and wins per field over the theme field
//! (WP-27-1).

use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::SemanticToken;
use crate::foundations::shape::ShapeSpec;
use bevy::color::Color;
use bevy::ecs::resource::Resource;
use bevy::ui::UiRect;
use bevy_ui_foundation::{WidgetState, WidgetStatesConstraint};

pub use super::state_resolver::Md3StateResolver;

/// Arbitrary literal-colour state property.
///
/// Flutter's `WidgetStateColor` (`widget_state.dart:231-318`) or
/// `WidgetStateProperty<Color?>`: resolves a plain [`Color`] per
/// interaction state instead of a scheme-derived [`SemanticToken`].
/// Use [`Md3StateResolver`] for composed constraints or `resolve_with`
/// closures over `Color`.
pub type Md3StateColor = Md3StateProperty<Color>;

/// Per-state property resolved against [`Md3InteractionState`].
///
/// Resolution order: `disabled > error > selected > pressed > dragged >
/// hovered > focused > scrolled_under > default`. The order mirrors the M3
/// default resolvers, which let the disabled palette win over every other
/// state (`checkbox_defaults_m3.g.dart`, `switch.dart:2254-2259`).
///
/// The dragged slot mirrors Flutter's `WidgetState.dragged`
/// (`widget_state.dart:168-218`, re-audit-3 F12): sliders and sheets
/// resolve a distinct value while being dragged.
///
/// The `scrolled_under` slot mirrors `WidgetState.scrolledUnder`
/// (`widget_state.dart:201-205`), populated from the
/// [`crate::core::interaction::Md3ScrolledUnder`] marker (MAT-06); like
/// Flutter, it adds no state-layer opacity of its own.
///
/// Use [`Md3StateResolver`] for arbitrary composed constraints, custom rule
/// order, or `resolve_with` closures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md3StateProperty<T> {
    /// Value used when no state-specific entry matches.
    pub default: Option<T>,
    /// Value while the widget is pressed.
    pub pressed: Option<T>,
    /// Value while the widget is being dragged.
    pub dragged: Option<T>,
    /// Value while the widget is hovered.
    pub hovered: Option<T>,
    /// Value while the widget owns focus.
    pub focused: Option<T>,
    /// Value while the widget is disabled.
    pub disabled: Option<T>,
    /// Value while the widget is selected/checked.
    pub selected: Option<T>,
    /// Value while the widget shows validation error styling.
    pub error: Option<T>,
    /// Value while content has scrolled underneath the surface
    /// (`WidgetState.scrolledUnder`, mirrored from the
    /// [`crate::core::interaction::Md3ScrolledUnder`] marker).
    pub scrolled_under: Option<T>,
}

impl<T: Copy> Copy for Md3StateProperty<T> {}

impl<T> Default for Md3StateProperty<T> {
    fn default() -> Self {
        Self {
            default: None,
            pressed: None,
            dragged: None,
            hovered: None,
            focused: None,
            disabled: None,
            selected: None,
            error: None,
            scrolled_under: None,
        }
    }
}

impl<T> Md3StateProperty<T> {
    /// Creates a property that always resolves to `value` (Flutter's
    /// `WidgetStatePropertyAll`).
    #[must_use]
    pub const fn constant(value: T) -> Self {
        Self {
            default: Some(value),
            pressed: None,
            dragged: None,
            hovered: None,
            focused: None,
            disabled: None,
            selected: None,
            error: None,
            scrolled_under: None,
        }
    }

    /// Creates an empty property (resolves to `None` for every state).
    #[must_use]
    pub const fn empty() -> Self {
        Self::new()
    }

    /// Creates an empty property (resolves to `None` for every state).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            default: None,
            pressed: None,
            dragged: None,
            hovered: None,
            focused: None,
            disabled: None,
            selected: None,
            error: None,
            scrolled_under: None,
        }
    }

    /// Sets the fallback value used when no state entry matches.
    #[must_use]
    pub fn with_default(mut self, value: T) -> Self {
        self.default = Some(value);
        self
    }

    /// Sets the pressed-state value.
    #[must_use]
    pub fn with_pressed(mut self, value: T) -> Self {
        self.pressed = Some(value);
        self
    }

    /// Sets the dragged-state value (Flutter `WidgetState.dragged`,
    /// `widget_state.dart:168-218`).
    #[must_use]
    pub fn with_dragged(mut self, value: T) -> Self {
        self.dragged = Some(value);
        self
    }

    /// Sets the hovered-state value.
    #[must_use]
    pub fn with_hovered(mut self, value: T) -> Self {
        self.hovered = Some(value);
        self
    }

    /// Sets the focused-state value.
    #[must_use]
    pub fn with_focused(mut self, value: T) -> Self {
        self.focused = Some(value);
        self
    }

    /// Sets the disabled-state value.
    #[must_use]
    pub fn with_disabled(mut self, value: T) -> Self {
        self.disabled = Some(value);
        self
    }

    /// Sets the selected-state value.
    #[must_use]
    pub fn with_selected(mut self, value: T) -> Self {
        self.selected = Some(value);
        self
    }

    /// Sets the error-state value.
    #[must_use]
    pub fn with_error(mut self, value: T) -> Self {
        self.error = Some(value);
        self
    }

    /// Sets the scrolled-under value (Flutter `WidgetState.scrolledUnder`,
    /// `widget_state.dart:201-205`), resolved while content is scrolled
    /// underneath the surface.
    #[must_use]
    pub fn with_scrolled_under(mut self, value: T) -> Self {
        self.scrolled_under = Some(value);
        self
    }

    /// Returns the set slots as ordered constraint rules matching
    /// [`Self::resolve`]'s priority (`disabled > error > selected > pressed >
    /// dragged > hovered > focused > scrolled_under > any`).
    ///
    /// This is the sugar-to-constraints bridge: passing the result to
    /// [`Md3StateResolver::from_map`] resolves identically while allowing
    /// additional composed constraints anywhere in the order.
    #[must_use]
    pub fn to_rules(&self) -> Vec<(WidgetStatesConstraint, T)>
    where
        T: Clone,
    {
        let mut rules = Vec::new();
        let mut push = |state: Option<WidgetState>, value: &Option<T>| {
            if let Some(value) = value {
                let constraint = state.map_or_else(WidgetStatesConstraint::any, |state| {
                    WidgetStatesConstraint::from(state)
                });
                rules.push((constraint, value.clone()));
            }
        };
        push(Some(WidgetState::Disabled), &self.disabled);
        push(Some(WidgetState::Error), &self.error);
        push(Some(WidgetState::Selected), &self.selected);
        push(Some(WidgetState::Pressed), &self.pressed);
        push(Some(WidgetState::Dragged), &self.dragged);
        push(Some(WidgetState::Hovered), &self.hovered);
        push(Some(WidgetState::Focused), &self.focused);
        push(Some(WidgetState::ScrolledUnder), &self.scrolled_under);
        push(None, &self.default);
        rules
    }

    /// Returns this property with every unset slot filled from
    /// `fallback` (per-state builder-over-theme composition, WP-24-6):
    /// a widget property that overrides only the hovered state still
    /// inherits the theme's disabled/pressed/default entries, exactly
    /// like Flutter's `ButtonStyle.merge` resolver fallthrough
    /// (`button_style.dart` › `merge`).
    #[must_use]
    pub fn filled_from(&self, fallback: &Self) -> Self
    where
        T: Copy,
    {
        Self {
            default: self.default.or(fallback.default),
            pressed: self.pressed.or(fallback.pressed),
            dragged: self.dragged.or(fallback.dragged),
            hovered: self.hovered.or(fallback.hovered),
            focused: self.focused.or(fallback.focused),
            disabled: self.disabled.or(fallback.disabled),
            selected: self.selected.or(fallback.selected),
            error: self.error.or(fallback.error),
            scrolled_under: self.scrolled_under.or(fallback.scrolled_under),
        }
    }

    /// Resolves the value for `state`, or `None` when neither a matching
    /// state entry nor the default is set.
    ///
    /// Reads the compact foundation state flags and tests the slots in
    /// priority order (`disabled > error > selected > pressed > dragged >
    /// hovered > focused > scrolled_under > default`); [`Self::to_rules`]
    /// exposes the same order as [`WidgetStatesConstraint`] rules.
    #[must_use]
    pub const fn resolve(&self, state: Md3InteractionState) -> Option<&T> {
        let states = state.widget_states();
        if states.contains(WidgetState::Disabled)
            && let Some(value) = &self.disabled
        {
            return Some(value);
        }
        if states.contains(WidgetState::Error)
            && let Some(value) = &self.error
        {
            return Some(value);
        }
        if states.contains(WidgetState::Selected)
            && let Some(value) = &self.selected
        {
            return Some(value);
        }
        if states.contains(WidgetState::Pressed)
            && let Some(value) = &self.pressed
        {
            return Some(value);
        }
        if states.contains(WidgetState::Dragged)
            && let Some(value) = &self.dragged
        {
            return Some(value);
        }
        if states.contains(WidgetState::Hovered)
            && let Some(value) = &self.hovered
        {
            return Some(value);
        }
        if states.contains(WidgetState::Focused)
            && let Some(value) = &self.focused
        {
            return Some(value);
        }
        if states.contains(WidgetState::ScrolledUnder)
            && let Some(value) = &self.scrolled_under
        {
            return Some(value);
        }
        self.default.as_ref()
    }
}

/// Resolves `widget > theme` for one property slot.
///
/// The widget property wins when it resolves to a value for `state`;
/// otherwise the theme property is consulted, so a widget property that
/// only overrides one state still inherits the rest from the theme.
#[must_use]
pub fn resolve_state_property<'a, T>(
    widget: Option<&'a Md3StateProperty<T>>,
    theme: Option<&'a Md3StateProperty<T>>,
    state: Md3InteractionState,
) -> Option<&'a T> {
    widget
        .and_then(|property| property.resolve(state))
        .or_else(|| theme.and_then(|property| property.resolve(state)))
}

/// Resolves a copyable token through `widget > theme > fallback`.
#[must_use]
pub fn resolve_token<T: Copy>(
    widget: Option<&Md3StateProperty<T>>,
    theme: Option<&Md3StateProperty<T>>,
    state: Md3InteractionState,
    fallback: T,
) -> T {
    resolve_state_property(widget, theme, state)
        .copied()
        .unwrap_or(fallback)
}

/// Resolves a value through `widget > theme` resolver layers.
///
/// Each layer is an [`Md3StateResolver`] (field sugar, ordered constraint
/// rules, or `resolve_with` closure); a layer that resolves to `None`
/// defers to the next one, matching [`resolve_state_property`].
#[must_use]
pub fn resolve_state_resolver<T: Clone>(
    widget: Option<&Md3StateResolver<T>>,
    theme: Option<&Md3StateResolver<T>>,
    state: Md3InteractionState,
) -> Option<T> {
    widget
        .and_then(|resolver| resolver.resolve(state))
        .or_else(|| theme.and_then(|resolver| resolver.resolve(state)))
}

/// Optional checkbox theme overrides (`CheckboxThemeData`,
/// `checkbox_theme.dart:56-103`, simplified to the Bevy-portable
/// fields).
///
/// Carried by [`Md3Theme::checkbox_theme`](super::theme::Md3Theme::checkbox_theme)
/// and by the builder's `theme_data` clone; every checkbox that does
/// not supply its own builder property reads it at spawn.
///
/// Flutter's `mouseCursor`/`splashRadius`/`materialTapTargetSize`/
/// `visualDensity` theme fields are not modelled: the cursor follows
/// the backend marker derivation, the splash radius follows the node
/// geometry, and the tap target/density come from the theme-wide
/// `Md3Theme` fields (WP-24-5).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3CheckboxThemeData {
    /// Fill colour of the indicator box (`CheckboxThemeData.fillColor`).
    pub fill_color: Option<Md3StateProperty<SemanticToken>>,
    /// Border colour of the indicator box (`CheckboxThemeData.side`
    /// colour; the 2 dp stroke width stays crate-fixed).
    pub border_color: Option<Md3StateProperty<SemanticToken>>,
    /// Check glyph colour (`CheckboxThemeData.checkColor`).
    pub check_color: Option<Md3StateProperty<SemanticToken>>,
    /// Hover/press overlay tint role (`CheckboxThemeData.overlayColor`).
    pub overlay_color: Option<Md3StateProperty<SemanticToken>>,
    /// Indicator corner geometry (`CheckboxThemeData.shape`); only the
    /// top-left radius is portable to the square indicator node.
    pub shape: Option<ShapeSpec>,
}

impl Md3CheckboxThemeData {
    /// Returns this theme with `None` fields filled from `fallback`
    /// (per-field builder-over-theme composition, WP-24-5).
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.fill_color.is_none() {
                self.fill_color.clone_from(&fallback.fill_color);
            }
            if self.border_color.is_none() {
                self.border_color.clone_from(&fallback.border_color);
            }
            if self.check_color.is_none() {
                self.check_color.clone_from(&fallback.check_color);
            }
            if self.overlay_color.is_none() {
                self.overlay_color.clone_from(&fallback.overlay_color);
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
        }
        self
    }
}

/// Optional radio theme overrides (`RadioThemeData`,
/// `radio_theme.dart:44-107`, completed in WP-27-1/MAT-01-Rest).
///
/// Carried by [`Md3Theme::radio_theme`](super::theme::Md3Theme::radio_theme)
/// and by the builder's `theme_data` clone (WP-24-5). Fields whose
/// builder slot has no unset state (the dot diameter and the
/// tap-target size default to the Flutter defaults) resolve only
/// while the builder still holds its default — see the radio spawn.
///
/// Flutter's `mouseCursor` stays unmodelled: the cursor follows the
/// backend marker derivation (MAT-18), not a theme paint slot.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3RadioThemeData {
    /// Ring and dot fill colour (`RadioThemeData.fillColor`).
    pub fill_color: Option<Md3StateProperty<SemanticToken>>,
    /// Hover/press overlay tint role (`RadioThemeData.overlayColor`).
    pub overlay_color: Option<Md3StateProperty<SemanticToken>>,
    /// Splash disc radius in dp (`RadioThemeData.splashRadius`;
    /// Flutter default `kRadialReactionRadius` = 18 dp follows the
    /// tap-target box when unset).
    pub splash_radius_dp: Option<f32>,
    /// Theme tap-target override (`RadioThemeData.materialTapTargetSize`).
    pub material_tap_target_size:
        Option<crate::foundations::visual_density::Md3MaterialTapTargetSize>,
    /// Density override (`RadioThemeData.visualDensity`); wins over
    /// the theme-wide density for the tap-target box.
    pub visual_density: Option<crate::foundations::visual_density::Md3VisualDensity>,
    /// Background tint role behind the ring (`RadioThemeData.backgroundColor`;
    /// Flutter default transparent in all states).
    pub background_color: Option<Md3StateProperty<SemanticToken>>,
    /// Ring side colour role (`RadioThemeData.side` colour half; the
    /// dot keeps `fill_color`).
    pub side_color: Option<Md3StateProperty<SemanticToken>>,
    /// Ring side width in dp (`RadioThemeData.side` width half;
    /// Flutter M3 default is the crate's 2 dp stroke).
    pub side_width_dp: Option<f32>,
    /// Dot radius per interaction state in dp
    /// (`RadioThemeData.innerRadius`; Flutter default 4.5 dp, a Ø9 dot).
    pub inner_radius: Option<Md3StateProperty<f32>>,
}

impl Md3RadioThemeData {
    /// Returns this theme with `None` fields filled from `fallback`
    /// (per-field builder-over-theme composition, WP-24-5).
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.fill_color.is_none() {
                self.fill_color.clone_from(&fallback.fill_color);
            }
            if self.overlay_color.is_none() {
                self.overlay_color.clone_from(&fallback.overlay_color);
            }
            if self.splash_radius_dp.is_none() {
                self.splash_radius_dp = fallback.splash_radius_dp;
            }
            if self.material_tap_target_size.is_none() {
                self.material_tap_target_size = fallback.material_tap_target_size;
            }
            if self.visual_density.is_none() {
                self.visual_density = fallback.visual_density;
            }
            if self.background_color.is_none() {
                self.background_color.clone_from(&fallback.background_color);
            }
            if self.side_color.is_none() {
                self.side_color.clone_from(&fallback.side_color);
            }
            if self.side_width_dp.is_none() {
                self.side_width_dp = fallback.side_width_dp;
            }
            if self.inner_radius.is_none() {
                self.inner_radius.clone_from(&fallback.inner_radius);
            }
        }
        self
    }
}

/// Optional switch theme overrides (`SwitchThemeData`,
/// `switch_theme.dart:56-100`, simplified).
///
/// Carried by [`Md3Theme::switch_theme`](super::theme::Md3Theme::switch_theme)
/// and by the builder's `theme_data` clone (WP-24-5).
///
/// Flutter's `thumbIcon`/`padding` theme fields are builder-owned here
/// (the builder's `with_icons` flag and the fixed track geometry), and
/// `splashRadius`/`materialTapTargetSize` come from node geometry and
/// the theme-wide tap-target field respectively.
///
/// The thumb shadow elevation (WP-27-1/MAT-16) models Flutter's internal
/// `_SwitchConfig.thumbShadow` (`switch.dart:1489,2017,2373`): the
/// spawn resolves it to a `ThemeElevation` binding on the thumb, so
/// `Some(0.0)` paints no shadow and `None` keeps the M3 default
/// (elevation 0 dp, `kElevationToShadow[0]` = empty).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3SwitchThemeData {
    /// Track fill colour (`SwitchThemeData.trackColor`).
    pub track_color: Option<Md3StateProperty<SemanticToken>>,
    /// Thumb fill colour (`SwitchThemeData.thumbColor`).
    pub thumb_color: Option<Md3StateProperty<SemanticToken>>,
    /// Track outline colour (`SwitchThemeData.trackOutlineColor`).
    pub track_outline_color: Option<Md3StateProperty<SemanticToken>>,
    /// Track outline width in dp per interaction state
    /// (`SwitchThemeData.trackOutlineWidth`); non-finite or negative
    /// resolved values repair to the builder's width at spawn.
    pub track_outline_width: Option<Md3StateProperty<f32>>,
    /// Hover/press overlay tint role (`SwitchThemeData.overlayColor`).
    pub overlay_color: Option<Md3StateProperty<SemanticToken>>,
    /// Thumb shadow elevation in dp; non-finite or negative resolved
    /// values repair to the M3 default (0 dp) at spawn.
    pub thumb_shadow_elevation_dp: Option<f32>,
}

impl Md3SwitchThemeData {
    /// Returns this theme with `None` fields filled from `fallback`
    /// (per-field builder-over-theme composition, WP-24-5).
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.track_color.is_none() {
                self.track_color.clone_from(&fallback.track_color);
            }
            if self.thumb_color.is_none() {
                self.thumb_color.clone_from(&fallback.thumb_color);
            }
            if self.track_outline_color.is_none() {
                self.track_outline_color
                    .clone_from(&fallback.track_outline_color);
            }
            if self.track_outline_width.is_none() {
                self.track_outline_width
                    .clone_from(&fallback.track_outline_width);
            }
            if self.overlay_color.is_none() {
                self.overlay_color.clone_from(&fallback.overlay_color);
            }
            if self.thumb_shadow_elevation_dp.is_none() {
                self.thumb_shadow_elevation_dp = fallback.thumb_shadow_elevation_dp;
            }
        }
        self
    }
}

/// Optional slider theme overrides (`SliderThemeData`,
/// `slider_theme.dart:279-660`, completed in WP-27-1/MAT-01-Rest to
/// the Bevy-portable fields).
///
/// Carried by [`Md3Theme::slider_theme`](super::theme::Md3Theme::slider_theme)
/// and by the builder's `theme_data` clone.
///
/// Shapes map onto the painted nodes' corner radii (`ShapeSpec` clamped
/// to the painted extent, the crate's `BorderRadius` equivalent of
/// Flutter's component shapes).
///
/// `trackHeight`/`thumbSize`/`minThumbSeparation`/`trackGap` land on the
/// slider state at spawn and govern every repaint through it; the 2024
/// pressed-state thumb narrowing is generation-owned geometry resolved
/// by the advance loop.
///
/// Deliberately absent: `year2023` (the builder's generation field),
/// `allowedInteraction`/`mouseCursor`/`thumbSelector` (builder and
/// backend slots), `showValueIndicator` and `valueIndicatorTextStyle`
/// (builder slots), the range-thumb selector functions, and
/// `overlappingShapeStrokeColor` (the crate paints no overlapping-shape
/// indicator).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3SliderThemeData {
    /// Track height in dp (`SliderThemeData.trackHeight`); wins over
    /// the generation track thickness when set.
    pub track_height_dp: Option<f32>,
    /// Thumb size as `[along-track, cross-track]` in dp
    /// (`SliderThemeData.thumbSize`).
    pub thumb_size_dp: Option<[f32; 2]>,
    /// Minimum range-thumb separation in dp
    /// (`SliderThemeData.minThumbSeparation`).
    pub min_thumb_separation_dp: Option<f32>,
    /// Gap between the active and inactive track segments around the
    /// thumb in dp (`SliderThemeData.trackGap`); unset keeps the
    /// generation default (6 dp on 2024, 0 on 2023).
    pub track_gap_dp: Option<f32>,
    /// Thumb corner geometry (`SliderThemeData.thumbShape`).
    pub thumb_shape: Option<ShapeSpec>,
    /// Track corner geometry (`SliderThemeData.trackShape`).
    pub track_shape: Option<ShapeSpec>,
    /// Tick-mark corner geometry (`SliderThemeData.tickMarkShape`).
    pub tick_mark_shape: Option<ShapeSpec>,
    /// Overlay halo corner geometry (`SliderThemeData.overlayShape`).
    pub overlay_shape: Option<ShapeSpec>,
    /// Value-indicator bubble corner geometry
    /// (`SliderThemeData.valueIndicatorShape`).
    pub value_indicator_shape: Option<ShapeSpec>,
    /// Range thumb corner geometry (`SliderThemeData.rangeThumbShape`);
    /// falls back to `thumb_shape` on range sliders when unset.
    pub range_thumb_shape: Option<ShapeSpec>,
    /// Range track corner geometry (`SliderThemeData.rangeTrackShape`);
    /// falls back to `track_shape` on range sliders when unset.
    pub range_track_shape: Option<ShapeSpec>,
    /// Range tick-mark corner geometry
    /// (`SliderThemeData.rangeTickMarkShape`); falls back to
    /// `tick_mark_shape` on range sliders when unset.
    pub range_tick_mark_shape: Option<ShapeSpec>,
    /// Range value-indicator bubble corner geometry
    /// (`SliderThemeData.rangeValueIndicatorShape`); falls back to
    /// `value_indicator_shape` on range sliders when unset.
    pub range_value_indicator_shape: Option<ShapeSpec>,
    /// Active track segment colour (`SliderThemeData.activeTrackColor`).
    pub active_track_color: Option<Md3StateProperty<SemanticToken>>,
    /// Inactive track segment colour
    /// (`SliderThemeData.inactiveTrackColor`).
    pub inactive_track_color: Option<Md3StateProperty<SemanticToken>>,
    /// Secondary active track segment colour
    /// (`SliderThemeData.secondaryActiveTrackColor`, the segment
    /// spanning towards `secondaryTrackValue`).
    pub secondary_active_track_color: Option<Md3StateProperty<SemanticToken>>,
    /// Disabled active track segment colour
    /// (`SliderThemeData.disabledActiveTrackColor`); resolved under
    /// the disabled alpha like the M3 disabled defaults.
    pub disabled_active_track_color: Option<Md3StateProperty<SemanticToken>>,
    /// Disabled secondary active track segment colour
    /// (`SliderThemeData.disabledSecondaryActiveTrackColor`).
    pub disabled_secondary_active_track_color: Option<Md3StateProperty<SemanticToken>>,
    /// Disabled inactive track segment colour
    /// (`SliderThemeData.disabledInactiveTrackColor`).
    pub disabled_inactive_track_color: Option<Md3StateProperty<SemanticToken>>,
    /// Active tick-mark colour (`SliderThemeData.activeTickMarkColor`).
    pub active_tick_mark_color: Option<Md3StateProperty<SemanticToken>>,
    /// Inactive tick-mark colour
    /// (`SliderThemeData.inactiveTickMarkColor`).
    pub inactive_tick_mark_color: Option<Md3StateProperty<SemanticToken>>,
    /// Disabled active tick-mark colour
    /// (`SliderThemeData.disabledActiveTickMarkColor`).
    pub disabled_active_tick_mark_color: Option<Md3StateProperty<SemanticToken>>,
    /// Disabled inactive tick-mark colour
    /// (`SliderThemeData.disabledInactiveTickMarkColor`).
    pub disabled_inactive_tick_mark_color: Option<Md3StateProperty<SemanticToken>>,
    /// Thumb colour (`SliderThemeData.thumbColor`).
    pub thumb_color: Option<Md3StateProperty<SemanticToken>>,
    /// Disabled thumb colour (`SliderThemeData.disabledThumbColor`).
    pub disabled_thumb_color: Option<Md3StateProperty<SemanticToken>>,
    /// Overlay halo tint role (`SliderThemeData.overlayColor`).
    pub overlay_color: Option<Md3StateProperty<SemanticToken>>,
    /// Value-indicator bubble fill colour
    /// (`SliderThemeData.valueIndicatorColor`).
    pub value_indicator_color: Option<Md3StateProperty<SemanticToken>>,
    /// Value-indicator bubble stroke colour
    /// (`SliderThemeData.valueIndicatorStrokeColor`); paints a 1 dp
    /// bubble border when set.
    pub value_indicator_stroke_color: Option<Md3StateProperty<SemanticToken>>,
    /// Root padding (`SliderThemeData.padding`), under the builder's
    /// own `padding` parameter.
    pub padding: Option<UiRect>,
}

impl Md3SliderThemeData {
    /// Returns this theme with `None` fields filled from `fallback`
    /// (per-field builder-over-theme composition, WP-24-5).
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "one field-wise fallback fill for the complete slider theme geometry and colour set"
    )]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.track_height_dp.is_none() {
                self.track_height_dp = fallback.track_height_dp;
            }
            if self.thumb_size_dp.is_none() {
                self.thumb_size_dp = fallback.thumb_size_dp;
            }
            if self.min_thumb_separation_dp.is_none() {
                self.min_thumb_separation_dp = fallback.min_thumb_separation_dp;
            }
            if self.track_gap_dp.is_none() {
                self.track_gap_dp = fallback.track_gap_dp;
            }
            if self.thumb_shape.is_none() {
                self.thumb_shape = fallback.thumb_shape;
            }
            if self.track_shape.is_none() {
                self.track_shape = fallback.track_shape;
            }
            if self.tick_mark_shape.is_none() {
                self.tick_mark_shape = fallback.tick_mark_shape;
            }
            if self.overlay_shape.is_none() {
                self.overlay_shape = fallback.overlay_shape;
            }
            if self.value_indicator_shape.is_none() {
                self.value_indicator_shape = fallback.value_indicator_shape;
            }
            if self.range_thumb_shape.is_none() {
                self.range_thumb_shape = fallback.range_thumb_shape;
            }
            if self.range_track_shape.is_none() {
                self.range_track_shape = fallback.range_track_shape;
            }
            if self.range_tick_mark_shape.is_none() {
                self.range_tick_mark_shape = fallback.range_tick_mark_shape;
            }
            if self.range_value_indicator_shape.is_none() {
                self.range_value_indicator_shape = fallback.range_value_indicator_shape;
            }
            if self.active_track_color.is_none() {
                self.active_track_color
                    .clone_from(&fallback.active_track_color);
            }
            if self.inactive_track_color.is_none() {
                self.inactive_track_color
                    .clone_from(&fallback.inactive_track_color);
            }
            if self.secondary_active_track_color.is_none() {
                self.secondary_active_track_color
                    .clone_from(&fallback.secondary_active_track_color);
            }
            if self.disabled_active_track_color.is_none() {
                self.disabled_active_track_color
                    .clone_from(&fallback.disabled_active_track_color);
            }
            if self.disabled_secondary_active_track_color.is_none() {
                self.disabled_secondary_active_track_color
                    .clone_from(&fallback.disabled_secondary_active_track_color);
            }
            if self.disabled_inactive_track_color.is_none() {
                self.disabled_inactive_track_color
                    .clone_from(&fallback.disabled_inactive_track_color);
            }
            if self.active_tick_mark_color.is_none() {
                self.active_tick_mark_color
                    .clone_from(&fallback.active_tick_mark_color);
            }
            if self.inactive_tick_mark_color.is_none() {
                self.inactive_tick_mark_color
                    .clone_from(&fallback.inactive_tick_mark_color);
            }
            if self.disabled_active_tick_mark_color.is_none() {
                self.disabled_active_tick_mark_color
                    .clone_from(&fallback.disabled_active_tick_mark_color);
            }
            if self.disabled_inactive_tick_mark_color.is_none() {
                self.disabled_inactive_tick_mark_color
                    .clone_from(&fallback.disabled_inactive_tick_mark_color);
            }
            if self.thumb_color.is_none() {
                self.thumb_color.clone_from(&fallback.thumb_color);
            }
            if self.disabled_thumb_color.is_none() {
                self.disabled_thumb_color
                    .clone_from(&fallback.disabled_thumb_color);
            }
            if self.overlay_color.is_none() {
                self.overlay_color.clone_from(&fallback.overlay_color);
            }
            if self.value_indicator_color.is_none() {
                self.value_indicator_color
                    .clone_from(&fallback.value_indicator_color);
            }
            if self.value_indicator_stroke_color.is_none() {
                self.value_indicator_stroke_color
                    .clone_from(&fallback.value_indicator_stroke_color);
            }
            if self.padding.is_none() {
                self.padding = fallback.padding;
            }
        }
        self
    }
}

/// Input-decoration theme (complete `InputDecorationThemeData`,
/// WP-27-1/MAT-01-Rest): re-exported here so the WP-24-5 paths
/// (`foundations::state_property::Md3InputBorderThemeData`) keep
/// working; the canonical home is
/// [`super::input_decoration_theme`].
pub use super::input_decoration_theme::{Md3InputBorderThemeData, Md3InputDecorationThemeData};

#[cfg(test)]
mod tests {
    use super::{
        Md3StateProperty, Md3StateResolver, resolve_state_property, resolve_state_resolver,
        resolve_token,
    };
    use crate::core::interaction::Md3InteractionState;
    use crate::foundations::color::SemanticToken;
    use bevy_ui_foundation::{WidgetState, WidgetStatesConstraint};

    #[allow(
        clippy::fn_params_excessive_bools,
        reason = "test matrix helper; each bool is an independent interaction flag"
    )]
    fn state(
        disabled: bool,
        error: bool,
        selected: bool,
        pressed: bool,
        hovered: bool,
        focused: bool,
    ) -> Md3InteractionState {
        Md3InteractionState {
            disabled,
            hovered,
            focused,
            pressed,
            selected,
            error,
            ..Md3InteractionState::new()
        }
    }

    #[test]
    fn resolver_precedence_disabled_error_selected_pressed_dragged_hovered_focused_default() {
        // Flutter `WidgetStateProperty.resolveWith` order in the M3
        // default resolvers: disabled wins over everything else. The
        // dragged slot sits between pressed and hovered, mirroring
        // `WidgetState.dragged` (`widget_state.dart:168-218`).
        let property = Md3StateProperty::constant(SemanticToken::Primary)
            .with_focused(SemanticToken::Secondary)
            .with_hovered(SemanticToken::Tertiary)
            .with_dragged(SemanticToken::SecondaryContainer)
            .with_pressed(SemanticToken::Error)
            .with_selected(SemanticToken::Surface)
            .with_error(SemanticToken::Outline)
            .with_disabled(SemanticToken::OnSurface);
        let all = state(true, true, true, true, true, true);
        assert_eq!(
            property.resolve(all),
            Some(&SemanticToken::OnSurface),
            "disabled beats every other state"
        );
        let no_disabled = state(false, true, true, true, true, true);
        assert_eq!(property.resolve(no_disabled), Some(&SemanticToken::Outline));
        let selected = state(false, false, true, true, true, true);
        assert_eq!(property.resolve(selected), Some(&SemanticToken::Surface));
        let pressed = state(false, false, false, true, true, true);
        assert_eq!(property.resolve(pressed), Some(&SemanticToken::Error));
        let dragged = Md3InteractionState {
            dragged: true,
            hovered: true,
            focused: true,
            ..Md3InteractionState::new()
        };
        assert_eq!(
            property.resolve(dragged),
            Some(&SemanticToken::SecondaryContainer),
            "dragged beats hovered and focused, loses to pressed"
        );
        let hovered = state(false, false, false, false, true, true);
        assert_eq!(property.resolve(hovered), Some(&SemanticToken::Tertiary));
        let focused = state(false, false, false, false, false, true);
        assert_eq!(
            property.resolve(focused),
            Some(&SemanticToken::Secondary),
            "focused beats the default"
        );
        let resting = Md3InteractionState::new();
        assert_eq!(property.resolve(resting), Some(&SemanticToken::Primary));
    }

    #[test]
    fn widget_property_beats_theme_resource_beats_default() {
        let widget = Md3StateProperty::constant(SemanticToken::Error);
        let theme = Md3StateProperty::constant(SemanticToken::Primary)
            .with_pressed(SemanticToken::Secondary);
        let pressed = state(false, false, false, true, false, false);
        assert_eq!(
            resolve_state_property(Some(&widget), Some(&theme), pressed),
            Some(&SemanticToken::Error),
            "widget default wins over the theme pressed entry"
        );
        let partial = Md3StateProperty::new().with_hovered(SemanticToken::Tertiary);
        assert_eq!(
            resolve_state_property(Some(&partial), Some(&theme), pressed),
            Some(&SemanticToken::Secondary),
            "unresolved widget falls through to the theme state entry"
        );
        assert_eq!(
            resolve_token(None, None, pressed, SemanticToken::Surface),
            SemanticToken::Surface,
            "no properties keeps the M3 default"
        );
    }

    #[test]
    fn scrolled_under_slot_resolves_and_composes_through_filled_from() {
        let property = Md3StateProperty::constant(SemanticToken::Surface)
            .with_scrolled_under(SemanticToken::SurfaceContainerHigh);
        let scrolled = Md3InteractionState {
            scrolled_under: true,
            ..Md3InteractionState::new()
        };
        assert_eq!(
            property.resolve(scrolled),
            Some(&SemanticToken::SurfaceContainerHigh),
            "WidgetState.scrolledUnder resolves the dedicated slot"
        );
        assert_eq!(
            property.resolve(Md3InteractionState::new()),
            Some(&SemanticToken::Surface),
            "resting keeps the default"
        );

        // A widget property that only patches hovered inherits the
        // theme's scrolled-under slot through `filled_from`.
        let theme = Md3StateProperty::new().with_scrolled_under(SemanticToken::Tertiary);
        let widget = Md3StateProperty::new().with_hovered(SemanticToken::Error);
        let merged = widget.filled_from(&theme);
        assert_eq!(merged.resolve(scrolled), Some(&SemanticToken::Tertiary));
        assert_eq!(
            merged.resolve(Md3InteractionState {
                hovered: true,
                ..Md3InteractionState::new()
            }),
            Some(&SemanticToken::Error)
        );
    }

    #[test]
    fn state_resolver_layers_compose_widget_over_theme_over_fallback() {
        let widget = Md3StateResolver::from_map([
            (
                WidgetState::Pressed & !WidgetState::Disabled,
                SemanticToken::Tertiary,
            ),
            (WidgetStatesConstraint::any(), SemanticToken::Error),
        ]);
        let theme = Md3StateResolver::fields(
            Md3StateProperty::new()
                .with_scrolled_under(SemanticToken::SurfaceContainerHighest)
                .with_pressed(SemanticToken::Primary),
        );
        let pressed = Md3InteractionState {
            pressed: true,
            ..Md3InteractionState::new()
        };
        assert_eq!(
            resolve_state_resolver(Some(&widget), Some(&theme), pressed),
            Some(SemanticToken::Tertiary),
            "widget constraint rule wins over theme field slot"
        );
        let scrolled = Md3InteractionState {
            scrolled_under: true,
            ..Md3InteractionState::new()
        };
        assert_eq!(
            resolve_state_resolver(Some(&widget), Some(&theme), scrolled),
            Some(SemanticToken::Error),
            "widget any rule resolves before theme"
        );
        assert_eq!(
            resolve_state_resolver(None, Some(&theme), scrolled),
            Some(SemanticToken::SurfaceContainerHighest)
        );
        assert_eq!(
            resolve_state_resolver::<SemanticToken>(None, None, scrolled),
            None
        );
    }
}
