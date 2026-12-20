//! Flat per-instance button style overrides (WP-24-6 / B01).
//!
//! Mirrors the productive subset of Flutter's `ButtonStyle`
//! (`material/button_style.dart`, fields at `:426-464`) as plain
//! `Option` fields instead of resolver closures: a closure API would
//! break this crate's `Clone`/`PartialEq` spec facade, while the
//! flat fields cover the overrides hosts actually set. Per-state
//! slots (foreground/background/shadow/surface-tint colour, padding,
//! text style, icon size) are [`Md3StateProperty`] values, resolved
//! at spawn against the widget's initial disabled/selected state and
//! re-resolved live on every interaction-state change for the colour
//! channels (foreground/background/shadow/surface tint, WP-28-1/B01).
//! Padding, text style, and icon size resolve from that style-state
//! snapshot and are refreshed by the spec/theme syncs (WP-30-1/B18), not
//! re-resolved per interaction state. Elevation carries the flat resting/hover slots plus
//! pressed/focused/disabled slots; overlay tints carry one flat slot
//! per interaction state.
//!
//! The type lives in the foundations because the button component
//! themes ([`super::component_themes_buttons`]) wrap it and
//! [`Md3Theme`](super::theme::Md3Theme) carries those themes; the
//! historical `components::actions::buttons::style` path re-exports
//! it unchanged.
//!
//! Resolution priority at spawn is *spec field → style → variant*,
//! and the style itself composes *widget style → builder
//! `theme_data(…)` style → `Md3Theme` variant style* through
//! [`Md3ButtonStyle::filled_from_opt`] (per-state fallthrough inside
//! every state property): the common-button spec's direct
//! `container_color` / `content_color` fields win over the style,
//! which wins over the variant defaults. The one documented
//! exception is the glyph colour, where Flutter's separate
//! `iconColor` property paints only the icon subtree: a style
//! `icon_color` therefore beats `content_color` for the glyph
//! entity while the label keeps the content colour. Toggle repaints
//! keep the variant palette with the style's disabled colours.
//!
//! Deliberately not modelled (same modelling rules as WP-24-5):
//! `splashFactory` (hosts attach the sibling `Md3SplashFactory`
//! component directly), `alignment`
//! / `clipBehavior` (the painted node centres and clips by default;
//! no builder slot exists), and the `backgroundBuilder` /
//! `foregroundBuilder` closures (they would break the cloneable
//! spec facade; pre-spawned child entities cover the use case).
//! `mouseCursor` is modelled as a per-state [`Md3StateProperty<MouseCursor>`]
//! and published as an [`Md3MouseCursor`](crate::core::interaction::Md3MouseCursor)
//! component on the action root (MAT-06/MAT-18).

use bevy::color::Color;
use bevy_ui_foundation::MouseCursor;
use bevy_ui_foundation::numeric::{fraction_or, lerp, lerp_srgba};

use crate::core::interaction::Md3InteractionState;

use super::elevation::ElevationLevel;
use super::shape::ShapeSpec;
use super::state_property::Md3StateProperty;
use super::typography::TypeScaleToken;
use super::visual_density::Md3VisualDensity;
use crate::Md3IconAlignment;

/// Portable `BorderSide` equivalent for a button outline
/// (`ButtonStyle.side`, `button_style.dart:321`; BTN-02).
///
/// The per-state property form lives on [`Md3ButtonStyle::side`]; the
/// legacy flat `side_width_dp`/`side_color` fields remain as the
/// fallback when the property does not resolve for a state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Md3ButtonSide {
    /// Outline width in logical pixels.
    pub width_dp: f32,
    /// Outline colour.
    pub color: Color,
}

impl Md3ButtonSide {
    /// Creates a button outline side from a width and colour.
    #[must_use]
    pub const fn new(width_dp: f32, color: Color) -> Self {
        Self { width_dp, color }
    }

    /// Blends this side towards `other` at `t` (width linearly, colour
    /// through sRGB), mirroring Flutter's `BorderSide.lerp`.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            width_dp: lerp(self.width_dp, other.width_dp, t),
            color: lerp_srgba(self.color, other.color, t),
        }
    }
}

/// Per-instance button style overrides for common and icon buttons.
///
/// Every field is optional; `None` leaves the variant/spec resolution
/// untouched. Construct with a struct literal plus
/// `..Default::default()`, [`Self::empty`], or the fluent setters.
/// The legacy flat `disabled_*` fields predate the per-state
/// properties: for a disabled surface the property's `disabled`
/// slot wins, then the legacy field, then the property's other
/// slots (see the `*_for` resolvers).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Md3ButtonStyle {
    /// Foreground colour while disabled, replacing the `onSurface` 38 %
    /// tint (`ButtonStyle.disabledForegroundColor`).
    pub disabled_foreground_color: Option<Color>,
    /// Container colour while disabled, replacing the `onSurface` 12 %
    /// tint (`ButtonStyle.disabledBackgroundColor`).
    pub disabled_background_color: Option<Color>,
    /// Icon glyph colour, separate from the label foreground
    /// (`ButtonStyle.iconColor`).
    pub icon_color: Option<Color>,
    /// State-layer/ripple overlay tint, replacing the variant overlay
    /// role (`ButtonStyle.overlayColor`).
    pub overlay_color: Option<Color>,
    /// Multiplier for the state-layer alphas (hover/focus/pressed),
    /// clamped to `0.0..=1.0` at spawn (`ButtonStyle.overlayColor` alpha).
    pub overlay_alpha: Option<f32>,
    /// Outline width in logical pixels (`ButtonStyle.side` width).
    pub side_width_dp: Option<f32>,
    /// Outline colour (`ButtonStyle.side` colour).
    pub side_color: Option<Color>,
    /// Resting elevation override (`ButtonStyle.elevation` default slot).
    pub elevation: Option<ElevationLevel>,
    /// Hover elevation override (`ButtonStyle.elevation` while hovered).
    pub hover_elevation: Option<ElevationLevel>,
    /// Pressed elevation override (`ButtonStyle.elevation` while pressed).
    pub pressed_elevation: Option<ElevationLevel>,
    /// Focused elevation override (`ButtonStyle.elevation` while focused).
    pub focused_elevation: Option<ElevationLevel>,
    /// Disabled elevation override (`ButtonStyle.elevation` while disabled).
    pub disabled_elevation: Option<ElevationLevel>,
    /// Corner radius override in logical pixels, applied to every
    /// non-flattened corner (`ButtonStyle.shape` radius).
    pub corner_radius_dp: Option<f32>,
    /// Per-state foreground colour (`ButtonStyle.foregroundColor`):
    /// the label/icon colour per interaction state. A spec
    /// `content_color` still wins over the style.
    pub foreground_color: Option<Md3StateProperty<Color>>,
    /// Per-state container colour (`ButtonStyle.backgroundColor`).
    /// A spec `container_color` still wins over the style.
    pub background_color: Option<Md3StateProperty<Color>>,
    /// Per-state shadow colour (`ButtonStyle.shadowColor`), routed
    /// through the painted surface's `ThemeShadowColor` elevation
    /// channel like the card/dialog themes.
    pub shadow_color: Option<Md3StateProperty<Color>>,
    /// Per-state surface tint colour (`ButtonStyle.surfaceTintColor`),
    /// blended over the container role at the resting elevation's
    /// M3 tint opacity (`apply_surface_tint`). Only contained
    /// surfaces have a container to tint.
    pub surface_tint_color: Option<Md3StateProperty<Color>>,
    /// Per-state content padding `[start, top, end, bottom]` in
    /// logical pixels (`ButtonStyle.padding`); replaces the
    /// variant/tier padding at spawn (density, border, and RTL
    /// passes still apply on top).
    pub padding_dp: Option<Md3StateProperty<[f32; 4]>>,
    /// Per-state label type scale (`ButtonStyle.textStyle`); only
    /// the scale token is portable, colour stays in the foreground
    /// slots.
    pub text_style: Option<Md3StateProperty<TypeScaleToken>>,
    /// Per-state icon glyph edge length in logical pixels
    /// (`ButtonStyle.iconSize`); non-finite or negative resolved
    /// values are ignored at spawn.
    pub icon_size_dp: Option<Md3StateProperty<f32>>,
    /// Visual density override (`ButtonStyle.visualDensity`):
    /// replaces the theme density for this button's extent,
    /// padding, and tap footprint. Icon buttons, whose M3 defaults
    /// pin `standard`, only apply the density when set explicitly.
    pub visual_density: Option<Md3VisualDensity>,
    /// Overlay tint while hovered (`ButtonStyle.overlayColor`
    /// hovered slot); beats [`Self::overlay_color`] for the hover
    /// layer only.
    pub hover_overlay_color: Option<Color>,
    /// Overlay tint while focused (`ButtonStyle.overlayColor`
    /// focused slot).
    pub focused_overlay_color: Option<Color>,
    /// Overlay tint while pressed (`ButtonStyle.overlayColor`
    /// pressed slot); also tints the splash disc RGB.
    pub pressed_overlay_color: Option<Color>,
    /// Palette-transition duration in seconds for toggle/`Changed`
    /// repaints (`ButtonStyle.animationDuration`); `None` keeps the
    /// `200 ms` token, reduced motion still snaps. Non-finite or
    /// negative values clamp to a snap at spawn.
    pub animation_duration_secs: Option<f32>,
    /// Whether activation emits the foundation feedback request
    /// (`ButtonStyle.enableFeedback`); `None` (the default) enables
    /// it, `Some(false)` suppresses it.
    pub enable_feedback: Option<bool>,
    /// Per-state mouse cursor (`ButtonStyle.mouseCursor`,
    /// `button_style.dart:459`): published as an
    /// [`Md3MouseCursor`](crate::core::interaction::Md3MouseCursor) component
    /// on the spawned action root so the backend resolves it before its
    /// marker-derived cursor.
    pub mouse_cursor: Option<Md3StateProperty<MouseCursor>>,
    /// Icon placement relative to the label (`ButtonStyle.iconAlignment`,
    /// `button_style.dart:315`; BTN-01). Applied under the spec's own
    /// `icon_alignment` (a spec holding the default `Start` counts as
    /// unset, since the spec field has no `Option` form).
    pub icon_alignment: Option<Md3IconAlignment>,
    /// Minimum painted size `[width, height]` in logical pixels
    /// (`ButtonStyle.minimumSize`, BTN-01; the flat portable form of
    /// Flutter's per-state `Size` property). Fills the spec's unset
    /// minimum width/height at spawn.
    pub minimum_size_dp: Option<[f32; 2]>,
    /// Maximum painted size `[width, height]` in logical pixels
    /// (`ButtonStyle.maximumSize`, BTN-01). Fills the spec's unset
    /// maximum width/height at spawn.
    pub maximum_size_dp: Option<[f32; 2]>,
    /// Tight painted size `[width, height]` in logical pixels
    /// (`ButtonStyle.fixedSize`, BTN-01). Fills the spec's unset
    /// `fixed_size_dp` at spawn.
    pub fixed_size_dp: Option<[f32; 2]>,
    /// Per-state outline side (`ButtonStyle.side`,
    /// `WidgetStateProperty<BorderSide?>`, BTN-02). Wins over the
    /// legacy `side_width_dp`/`side_color` fallback per channel when
    /// it resolves for a state.
    pub side: Option<Md3StateProperty<Md3ButtonSide>>,
    /// Per-corner outline shape (`ButtonStyle.shape`, BTN-02); wins
    /// over the legacy uniform `corner_radius_dp`, which stays as the
    /// fallback when unset.
    pub shape: Option<ShapeSpec>,
}

/// Fills one optional state property from `fallback` per slot:
/// the widget's set slots win, the theme's fill the gaps
/// (`ButtonStyle.merge` fallthrough).
fn fill_property<T: Copy>(
    widget: Option<Md3StateProperty<T>>,
    theme: Option<Md3StateProperty<T>>,
) -> Option<Md3StateProperty<T>> {
    match (widget, theme) {
        (Some(property), Some(fallback)) => Some(property.filled_from(&fallback)),
        (property, None) | (None, property) => property,
    }
}

/// Midpoint flip for discrete lerp slots (Flutter `t < 0.5 ? a : b`).
fn flip<T>(from: T, to: T, t: f32) -> T {
    if t < 0.5 { from } else { to }
}

/// One-sided optionals flip at the midpoint; both-set optionals
/// delegate to `blend` (the `component_theme_lerp` rule).
fn opt_blend<T: Clone>(
    from: Option<T>,
    to: Option<T>,
    t: f32,
    blend: impl Fn(T, T, f32) -> T,
) -> Option<T> {
    match (from, to) {
        (Some(a), Some(b)) => Some(blend(a, b, t)),
        (a, b) => flip(a, b, t),
    }
}

fn opt_color(from: Option<Color>, to: Option<Color>, t: f32) -> Option<Color> {
    opt_blend(from, to, t, lerp_srgba)
}

fn opt_f32(from: Option<f32>, to: Option<f32>, t: f32) -> Option<f32> {
    opt_blend(from, to, t, lerp)
}

fn opt_elevation(
    from: Option<ElevationLevel>,
    to: Option<ElevationLevel>,
    t: f32,
) -> Option<ElevationLevel> {
    opt_blend(from, to, t, ElevationLevel::lerp)
}

fn opt_size_pair(from: Option<[f32; 2]>, to: Option<[f32; 2]>, t: f32) -> Option<[f32; 2]> {
    opt_blend(from, to, t, |a, b, t| {
        [lerp(a[0], b[0], t), lerp(a[1], b[1], t)]
    })
}

impl Md3ButtonStyle {
    /// Creates a style with every override unset (the `Default` value,
    /// usable in constant constructors).
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            disabled_foreground_color: None,
            disabled_background_color: None,
            icon_color: None,
            overlay_color: None,
            overlay_alpha: None,
            side_width_dp: None,
            side_color: None,
            elevation: None,
            hover_elevation: None,
            pressed_elevation: None,
            focused_elevation: None,
            disabled_elevation: None,
            corner_radius_dp: None,
            foreground_color: None,
            background_color: None,
            shadow_color: None,
            surface_tint_color: None,
            padding_dp: None,
            text_style: None,
            icon_size_dp: None,
            visual_density: None,
            hover_overlay_color: None,
            focused_overlay_color: None,
            pressed_overlay_color: None,
            animation_duration_secs: None,
            enable_feedback: None,
            mouse_cursor: None,
            icon_alignment: None,
            minimum_size_dp: None,
            maximum_size_dp: None,
            fixed_size_dp: None,
            side: None,
            shape: None,
        }
    }

    /// Returns this style with `None` fields filled from `fallback`
    /// (per-field, and per-slot inside state properties): the
    /// widget style wins, the theme style fills the gaps.
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.disabled_foreground_color.is_none() {
                self.disabled_foreground_color = fallback.disabled_foreground_color;
            }
            if self.disabled_background_color.is_none() {
                self.disabled_background_color = fallback.disabled_background_color;
            }
            if self.icon_color.is_none() {
                self.icon_color = fallback.icon_color;
            }
            if self.overlay_color.is_none() {
                self.overlay_color = fallback.overlay_color;
            }
            if self.overlay_alpha.is_none() {
                self.overlay_alpha = fallback.overlay_alpha;
            }
            if self.side_width_dp.is_none() {
                self.side_width_dp = fallback.side_width_dp;
            }
            if self.side_color.is_none() {
                self.side_color = fallback.side_color;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.hover_elevation.is_none() {
                self.hover_elevation = fallback.hover_elevation;
            }
            if self.pressed_elevation.is_none() {
                self.pressed_elevation = fallback.pressed_elevation;
            }
            if self.focused_elevation.is_none() {
                self.focused_elevation = fallback.focused_elevation;
            }
            if self.disabled_elevation.is_none() {
                self.disabled_elevation = fallback.disabled_elevation;
            }
            if self.corner_radius_dp.is_none() {
                self.corner_radius_dp = fallback.corner_radius_dp;
            }
            self.foreground_color = fill_property(self.foreground_color, fallback.foreground_color);
            self.background_color = fill_property(self.background_color, fallback.background_color);
            self.shadow_color = fill_property(self.shadow_color, fallback.shadow_color);
            self.surface_tint_color =
                fill_property(self.surface_tint_color, fallback.surface_tint_color);
            self.padding_dp = fill_property(self.padding_dp, fallback.padding_dp);
            self.text_style = fill_property(self.text_style, fallback.text_style);
            self.icon_size_dp = fill_property(self.icon_size_dp, fallback.icon_size_dp);
            if self.visual_density.is_none() {
                self.visual_density = fallback.visual_density;
            }
            if self.hover_overlay_color.is_none() {
                self.hover_overlay_color = fallback.hover_overlay_color;
            }
            if self.focused_overlay_color.is_none() {
                self.focused_overlay_color = fallback.focused_overlay_color;
            }
            if self.pressed_overlay_color.is_none() {
                self.pressed_overlay_color = fallback.pressed_overlay_color;
            }
            if self.animation_duration_secs.is_none() {
                self.animation_duration_secs = fallback.animation_duration_secs;
            }
            if self.enable_feedback.is_none() {
                self.enable_feedback = fallback.enable_feedback;
            }
            if self.mouse_cursor.is_none() {
                self.mouse_cursor = fallback.mouse_cursor;
            }
            if self.icon_alignment.is_none() {
                self.icon_alignment = fallback.icon_alignment;
            }
            if self.minimum_size_dp.is_none() {
                self.minimum_size_dp = fallback.minimum_size_dp;
            }
            if self.maximum_size_dp.is_none() {
                self.maximum_size_dp = fallback.maximum_size_dp;
            }
            if self.fixed_size_dp.is_none() {
                self.fixed_size_dp = fallback.fixed_size_dp;
            }
            self.side = fill_property(self.side, fallback.side);
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
        }
        self
    }

    /// Builds the spawn-time interaction state the per-state slots
    /// resolve against: the widget's disabled/selected flags (the
    /// only states a spawn can observe). Runtime syncs pass the live
    /// [`Md3InteractionState`] instead.
    #[must_use]
    pub(crate) const fn spawn_state(disabled: bool, selected: bool) -> Md3InteractionState {
        Md3InteractionState {
            disabled,
            hovered: false,
            focused: false,
            pressed: false,
            dragged: false,
            selected,
            error: false,
            scrolled_under: false,
        }
    }

    /// Resolves the foreground colour for `state`: the property's
    /// disabled slot, then the legacy `disabled_foreground_color`,
    /// then the property's remaining resolution.
    #[must_use]
    pub(crate) const fn foreground_for(&self, state: Md3InteractionState) -> Option<Color> {
        if state.disabled {
            if let Some(property) = self.foreground_color
                && let Some(color) = property.disabled
            {
                return Some(color);
            }
            if let Some(color) = self.disabled_foreground_color {
                return Some(color);
            }
        }
        match self.foreground_color {
            Some(property) => match property.resolve(state) {
                Some(color) => Some(*color),
                None => None,
            },
            None => None,
        }
    }

    /// Resolves the background colour for `state` (the
    /// [`Self::foreground_for`] rule over the background slots).
    #[must_use]
    pub(crate) const fn background_for(&self, state: Md3InteractionState) -> Option<Color> {
        if state.disabled {
            if let Some(property) = self.background_color
                && let Some(color) = property.disabled
            {
                return Some(color);
            }
            if let Some(color) = self.disabled_background_color {
                return Some(color);
            }
        }
        match self.background_color {
            Some(property) => match property.resolve(state) {
                Some(color) => Some(*color),
                None => None,
            },
            None => None,
        }
    }

    /// Resolves the shadow colour for `state`.
    #[must_use]
    pub(crate) const fn shadow_for(&self, state: Md3InteractionState) -> Option<Color> {
        match self.shadow_color {
            Some(property) => match property.resolve(state) {
                Some(color) => Some(*color),
                None => None,
            },
            None => None,
        }
    }

    /// Resolves the surface tint colour for `state`.
    #[must_use]
    pub(crate) const fn surface_tint_for(&self, state: Md3InteractionState) -> Option<Color> {
        match self.surface_tint_color {
            Some(property) => match property.resolve(state) {
                Some(color) => Some(*color),
                None => None,
            },
            None => None,
        }
    }

    /// Resolves the content padding for `state`.
    #[must_use]
    pub(crate) const fn padding_for(&self, state: Md3InteractionState) -> Option<[f32; 4]> {
        match self.padding_dp {
            Some(property) => match property.resolve(state) {
                Some(padding) => Some(*padding),
                None => None,
            },
            None => None,
        }
    }

    /// Resolves the label type scale for `state`.
    #[must_use]
    pub(crate) const fn text_style_for(
        &self,
        state: Md3InteractionState,
    ) -> Option<TypeScaleToken> {
        match self.text_style {
            Some(property) => match property.resolve(state) {
                Some(token) => Some(*token),
                None => None,
            },
            None => None,
        }
    }

    /// Resolves the icon size for `state`; non-finite or negative
    /// values are ignored (the tier size applies instead).
    #[must_use]
    pub(crate) const fn icon_size_for(&self, state: Md3InteractionState) -> Option<f32> {
        match self.icon_size_dp {
            Some(property) => match property.resolve(state) {
                Some(size) if size.is_finite() && *size >= 0.0 => Some(*size),
                _ => None,
            },
            None => None,
        }
    }

    /// Resolves the outline side for `state`: the per-state property
    /// when it resolves, otherwise the legacy flat pair when both
    /// halves are set (`ButtonStyle.side`, BTN-02).
    #[must_use]
    pub(crate) const fn side_for(&self, state: Md3InteractionState) -> Option<Md3ButtonSide> {
        if let Some(property) = self.side
            && let Some(side) = property.resolve(state)
        {
            return Some(*side);
        }
        match (self.side_width_dp, self.side_color) {
            (Some(width_dp), Some(color)) => Some(Md3ButtonSide { width_dp, color }),
            _ => None,
        }
    }

    /// Resolves the outline width for `state`: the property's width
    /// when finite and non-negative, else the legacy flat width.
    #[must_use]
    pub(crate) const fn side_width_for(&self, state: Md3InteractionState) -> Option<f32> {
        if let Some(side) = self.side_for(state)
            && side.width_dp.is_finite()
            && side.width_dp >= 0.0
        {
            return Some(side.width_dp);
        }
        match self.side_width_dp {
            Some(width) if width.is_finite() && width >= 0.0 => Some(width),
            _ => None,
        }
    }

    /// Resolves the outline colour for `state`: the property's colour
    /// when set, else the legacy flat colour.
    #[must_use]
    pub(crate) const fn side_color_for(&self, state: Md3InteractionState) -> Option<Color> {
        if let Some(side) = self.side_for(state) {
            return Some(side.color);
        }
        self.side_color
    }

    /// Resolves the corner shape: the per-corner `shape` spec when
    /// set, otherwise the legacy uniform `corner_radius_dp` as a
    /// symmetric spec (BTN-02).
    #[must_use]
    pub(crate) const fn shape_for(&self) -> Option<ShapeSpec> {
        match (self.shape, self.corner_radius_dp) {
            (Some(shape), _) => Some(shape),
            (None, Some(radius)) => Some(ShapeSpec::symmetrical(radius)),
            (None, None) => None,
        }
    }

    /// Resolves the palette-transition duration in seconds: unset
    /// stays `None` (callers pass the token default); a set value
    /// clamps at `0.0` (a snap), matching Flutter's clamped
    /// `Duration`.
    #[must_use]
    pub(crate) const fn animation_duration(&self) -> Option<f32> {
        match self.animation_duration_secs {
            Some(secs) if secs.is_finite() => Some(if secs < 0.0 { 0.0 } else { secs }),
            Some(_) => Some(0.0),
            None => None,
        }
    }

    /// Blends this style towards `other` at `t` (Flutter's
    /// `ButtonStyle.lerp` counterpart for the component-theme
    /// lerp): concrete colours, dp values, elevations, and the
    /// density blend continuously when both sides set them;
    /// state-property slots and one-sided slots flip at the
    /// midpoint (the `component_theme_lerp` rule). Endpoints are
    /// exact.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = fraction_or(t, 0.0);
        if t <= 0.0 {
            return self;
        }
        if t >= 1.0 {
            return other;
        }
        Self {
            disabled_foreground_color: opt_color(
                self.disabled_foreground_color,
                other.disabled_foreground_color,
                t,
            ),
            disabled_background_color: opt_color(
                self.disabled_background_color,
                other.disabled_background_color,
                t,
            ),
            icon_color: opt_color(self.icon_color, other.icon_color, t),
            overlay_color: opt_color(self.overlay_color, other.overlay_color, t),
            overlay_alpha: opt_f32(self.overlay_alpha, other.overlay_alpha, t),
            side_width_dp: opt_f32(self.side_width_dp, other.side_width_dp, t),
            side_color: opt_color(self.side_color, other.side_color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            hover_elevation: opt_elevation(self.hover_elevation, other.hover_elevation, t),
            pressed_elevation: opt_elevation(self.pressed_elevation, other.pressed_elevation, t),
            focused_elevation: opt_elevation(self.focused_elevation, other.focused_elevation, t),
            disabled_elevation: opt_elevation(self.disabled_elevation, other.disabled_elevation, t),
            corner_radius_dp: opt_f32(self.corner_radius_dp, other.corner_radius_dp, t),
            foreground_color: opt_blend(self.foreground_color, other.foreground_color, t, flip),
            background_color: opt_blend(self.background_color, other.background_color, t, flip),
            shadow_color: opt_blend(self.shadow_color, other.shadow_color, t, flip),
            surface_tint_color: opt_blend(
                self.surface_tint_color,
                other.surface_tint_color,
                t,
                flip,
            ),
            padding_dp: opt_blend(self.padding_dp, other.padding_dp, t, flip),
            text_style: opt_blend(self.text_style, other.text_style, t, flip),
            icon_size_dp: opt_blend(self.icon_size_dp, other.icon_size_dp, t, flip),
            visual_density: opt_blend(self.visual_density, other.visual_density, t, |a, b, t| {
                a.lerp(b, t)
            }),
            hover_overlay_color: opt_color(self.hover_overlay_color, other.hover_overlay_color, t),
            focused_overlay_color: opt_color(
                self.focused_overlay_color,
                other.focused_overlay_color,
                t,
            ),
            pressed_overlay_color: opt_color(
                self.pressed_overlay_color,
                other.pressed_overlay_color,
                t,
            ),
            animation_duration_secs: opt_f32(
                self.animation_duration_secs,
                other.animation_duration_secs,
                t,
            ),
            enable_feedback: opt_blend(self.enable_feedback, other.enable_feedback, t, flip),
            mouse_cursor: opt_blend(self.mouse_cursor, other.mouse_cursor, t, flip),
            icon_alignment: opt_blend(self.icon_alignment, other.icon_alignment, t, flip),
            minimum_size_dp: opt_size_pair(self.minimum_size_dp, other.minimum_size_dp, t),
            maximum_size_dp: opt_size_pair(self.maximum_size_dp, other.maximum_size_dp, t),
            fixed_size_dp: opt_size_pair(self.fixed_size_dp, other.fixed_size_dp, t),
            side: opt_blend(self.side, other.side, t, flip),
            shape: opt_blend(self.shape, other.shape, t, ShapeSpec::lerp),
        }
    }

    /// Sets the disabled foreground colour.
    #[must_use]
    pub const fn disabled_foreground_color(mut self, color: Color) -> Self {
        self.disabled_foreground_color = Some(color);
        self
    }

    /// Sets the disabled background colour.
    #[must_use]
    pub const fn disabled_background_color(mut self, color: Color) -> Self {
        self.disabled_background_color = Some(color);
        self
    }

    /// Sets the separate icon glyph colour.
    #[must_use]
    pub const fn icon_color(mut self, color: Color) -> Self {
        self.icon_color = Some(color);
        self
    }

    /// Sets the overlay tint colour.
    #[must_use]
    pub const fn overlay_color(mut self, color: Color) -> Self {
        self.overlay_color = Some(color);
        self
    }

    /// Sets the overlay-tint colour used while hovered.
    #[must_use]
    pub const fn hover_overlay_color(mut self, color: Color) -> Self {
        self.hover_overlay_color = Some(color);
        self
    }

    /// Sets the overlay-tint colour used while focused.
    #[must_use]
    pub const fn focused_overlay_color(mut self, color: Color) -> Self {
        self.focused_overlay_color = Some(color);
        self
    }

    /// Sets the overlay-tint colour used while pressed.
    #[must_use]
    pub const fn pressed_overlay_color(mut self, color: Color) -> Self {
        self.pressed_overlay_color = Some(color);
        self
    }

    /// Sets the overlay alpha multiplier.
    #[must_use]
    pub const fn overlay_alpha(mut self, alpha: f32) -> Self {
        self.overlay_alpha = Some(alpha);
        self
    }

    /// Sets the outline width in logical pixels.
    #[must_use]
    pub const fn side_width_dp(mut self, width_dp: f32) -> Self {
        self.side_width_dp = Some(width_dp);
        self
    }

    /// Sets the outline colour.
    #[must_use]
    pub const fn side_color(mut self, color: Color) -> Self {
        self.side_color = Some(color);
        self
    }

    /// Sets the resting elevation.
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.elevation = Some(elevation);
        self
    }

    /// Sets the hover elevation.
    #[must_use]
    pub const fn hover_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.hover_elevation = Some(elevation);
        self
    }

    /// Sets the pressed elevation.
    #[must_use]
    pub const fn pressed_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.pressed_elevation = Some(elevation);
        self
    }

    /// Sets the focused elevation.
    #[must_use]
    pub const fn focused_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.focused_elevation = Some(elevation);
        self
    }

    /// Sets the disabled elevation.
    #[must_use]
    pub const fn disabled_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.disabled_elevation = Some(elevation);
        self
    }

    /// Sets the corner radius override in logical pixels.
    #[must_use]
    pub const fn corner_radius_dp(mut self, radius_dp: f32) -> Self {
        self.corner_radius_dp = Some(radius_dp);
        self
    }

    /// Sets the foreground colour in every state
    /// (`WidgetStatePropertyAll`); assign [`Self::foreground_color`]
    /// directly for a per-state property.
    #[must_use]
    pub const fn foreground_color(mut self, color: Color) -> Self {
        self.foreground_color = Some(Md3StateProperty::constant(color));
        self
    }

    /// Sets the background colour in every state; assign
    /// [`Self::background_color`] directly for a per-state property.
    #[must_use]
    pub const fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(Md3StateProperty::constant(color));
        self
    }

    /// Sets the shadow colour in every state; assign
    /// [`Self::shadow_color`] directly for a per-state property.
    #[must_use]
    pub const fn shadow_color(mut self, color: Color) -> Self {
        self.shadow_color = Some(Md3StateProperty::constant(color));
        self
    }

    /// Sets the surface tint colour in every state; assign
    /// [`Self::surface_tint_color`] directly for a per-state property.
    #[must_use]
    pub const fn surface_tint_color(mut self, color: Color) -> Self {
        self.surface_tint_color = Some(Md3StateProperty::constant(color));
        self
    }

    /// Sets the content padding `[start, top, end, bottom]` in
    /// every state; assign [`Self::padding_dp`] directly for a
    /// per-state property.
    #[must_use]
    pub const fn padding_dp(mut self, padding: [f32; 4]) -> Self {
        self.padding_dp = Some(Md3StateProperty::constant(padding));
        self
    }

    /// Sets the label type scale in every state; assign
    /// [`Self::text_style`] directly for a per-state property.
    #[must_use]
    pub const fn text_style(mut self, token: TypeScaleToken) -> Self {
        self.text_style = Some(Md3StateProperty::constant(token));
        self
    }

    /// Sets the icon glyph size in every state; assign
    /// [`Self::icon_size_dp`] directly for a per-state property.
    #[must_use]
    pub const fn icon_size_dp(mut self, size_dp: f32) -> Self {
        self.icon_size_dp = Some(Md3StateProperty::constant(size_dp));
        self
    }

    /// Sets the visual density override.
    #[must_use]
    pub const fn visual_density(mut self, density: Md3VisualDensity) -> Self {
        self.visual_density = Some(density);
        self
    }

    /// Sets the palette-transition duration in seconds.
    #[must_use]
    pub const fn animation_duration_secs(mut self, secs: f32) -> Self {
        self.animation_duration_secs = Some(secs);
        self
    }

    /// Sets whether activation emits the foundation feedback request.
    #[must_use]
    pub const fn enable_feedback(mut self, enable_feedback: bool) -> Self {
        self.enable_feedback = Some(enable_feedback);
        self
    }

    /// Sets the per-state mouse cursor (`ButtonStyle.mouseCursor`);
    /// assign [`Self::mouse_cursor`] to an arbitrary property.
    #[must_use]
    pub const fn mouse_cursor(mut self, cursor: Md3StateProperty<MouseCursor>) -> Self {
        self.mouse_cursor = Some(cursor);
        self
    }

    /// Sets the icon placement relative to the label
    /// (`ButtonStyle.iconAlignment`, BTN-01).
    #[must_use]
    pub const fn icon_alignment(mut self, alignment: Md3IconAlignment) -> Self {
        self.icon_alignment = Some(alignment);
        self
    }

    /// Sets the minimum painted size (`ButtonStyle.minimumSize`).
    #[must_use]
    pub const fn minimum_size_dp(mut self, width_dp: f32, height_dp: f32) -> Self {
        self.minimum_size_dp = Some([width_dp, height_dp]);
        self
    }

    /// Sets the maximum painted size (`ButtonStyle.maximumSize`).
    #[must_use]
    pub const fn maximum_size_dp(mut self, width_dp: f32, height_dp: f32) -> Self {
        self.maximum_size_dp = Some([width_dp, height_dp]);
        self
    }

    /// Sets the tight painted size (`ButtonStyle.fixedSize`).
    #[must_use]
    pub const fn fixed_size_dp(mut self, width_dp: f32, height_dp: f32) -> Self {
        self.fixed_size_dp = Some([width_dp, height_dp]);
        self
    }

    /// Sets the outline side in every state
    /// (`WidgetStatePropertyAll<BorderSide?>`); assign [`Self::side`]
    /// directly for a per-state property (BTN-02).
    #[must_use]
    pub const fn side(mut self, side: Md3ButtonSide) -> Self {
        self.side = Some(Md3StateProperty::constant(side));
        self
    }

    /// Sets the per-corner outline shape (`ButtonStyle.shape`, BTN-02).
    #[must_use]
    pub const fn shape(mut self, shape: ShapeSpec) -> Self {
        self.shape = Some(shape);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::Md3ButtonStyle;
    use crate::core::interaction::Md3InteractionState;
    use crate::foundations::state_property::Md3StateProperty;
    use bevy::color::Color;

    #[test]
    fn per_state_resolvers_fall_through_disabled_then_default() {
        // Flutter `ButtonStyle` resolvers: the disabled entry wins
        // while disabled (`filled_button.dart` disabled colours),
        // the default otherwise.
        let style = Md3ButtonStyle::empty().foreground_color(Color::srgb_u8(0x10, 0x10, 0x10));
        let style = Md3ButtonStyle {
            foreground_color: style
                .foreground_color
                .map(|property| property.with_disabled(Color::srgb_u8(0x90, 0x90, 0x90))),
            ..style
        };
        let enabled = Md3ButtonStyle::spawn_state(false, false);
        let disabled = Md3ButtonStyle::spawn_state(true, false);
        assert_eq!(
            style.foreground_for(enabled),
            Some(Color::srgb_u8(0x10, 0x10, 0x10))
        );
        assert_eq!(
            style.foreground_for(disabled),
            Some(Color::srgb_u8(0x90, 0x90, 0x90)),
            "the disabled slot wins while disabled"
        );

        // The legacy flat disabled field sits between the property's
        // disabled slot and its default.
        let legacy = Md3ButtonStyle::empty()
            .foreground_color(Color::srgb_u8(0x10, 0x10, 0x10))
            .disabled_foreground_color(Color::srgb_u8(0x50, 0x50, 0x50));
        assert_eq!(
            legacy.foreground_for(disabled),
            Some(Color::srgb_u8(0x50, 0x50, 0x50))
        );
        assert_eq!(
            legacy.foreground_for(enabled),
            Some(Color::srgb_u8(0x10, 0x10, 0x10))
        );

        // Selected slot (toggle styles) resolves only while selected.
        let selected_style = Md3ButtonStyle {
            background_color: Some(
                Md3StateProperty::constant(Color::srgb_u8(0x20, 0x20, 0x20))
                    .with_selected(Color::srgb_u8(0x30, 0x30, 0x30)),
            ),
            ..Md3ButtonStyle::empty()
        };
        assert_eq!(
            selected_style.background_for(Md3ButtonStyle::spawn_state(false, true)),
            Some(Color::srgb_u8(0x30, 0x30, 0x30))
        );
        assert_eq!(
            selected_style.background_for(Md3InteractionState::new()),
            Some(Color::srgb_u8(0x20, 0x20, 0x20))
        );
    }

    #[test]
    fn filled_from_opt_merges_state_properties_per_slot() {
        // Widget-over-theme composition (WP-24-6): a widget property
        // that only sets the hovered slot inherits the theme's
        // disabled and default slots.
        let widget = Md3ButtonStyle {
            foreground_color: Some(
                Md3StateProperty::new().with_hovered(Color::srgb_u8(0xAA, 0, 0)),
            ),
            ..Md3ButtonStyle::empty()
        };
        let theme = Md3ButtonStyle::empty()
            .foreground_color(Color::srgb_u8(0x10, 0x10, 0x10))
            .disabled_foreground_color(Color::srgb_u8(0x90, 0x90, 0x90))
            .icon_size_dp(30.0);
        let filled = widget.filled_from_opt(Some(&theme));
        let hovered = Md3InteractionState {
            hovered: true,
            ..Md3InteractionState::new()
        };
        assert_eq!(
            filled.foreground_for(hovered),
            Some(Color::srgb_u8(0xAA, 0, 0)),
            "the widget hovered slot wins"
        );
        assert_eq!(
            filled.foreground_for(Md3ButtonStyle::spawn_state(true, false)),
            Some(Color::srgb_u8(0x90, 0x90, 0x90)),
            "the theme legacy disabled field fills the disabled state"
        );
        assert_eq!(
            filled.foreground_for(Md3InteractionState::new()),
            Some(Color::srgb_u8(0x10, 0x10, 0x10)),
            "the theme default fills the resting state"
        );
        assert_eq!(
            filled.icon_size_for(Md3InteractionState::new()),
            Some(30.0),
            "a wholly unset widget slot inherits the theme value"
        );
    }

    #[test]
    fn style_lerp_blends_colours_and_flips_property_slots() {
        let from = Md3ButtonStyle::empty()
            .icon_color(Color::srgb(0.0, 0.0, 0.0))
            .corner_radius_dp(4.0)
            .foreground_color(Color::srgb_u8(0x10, 0x10, 0x10));
        let to = Md3ButtonStyle::empty()
            .icon_color(Color::srgb(1.0, 1.0, 1.0))
            .corner_radius_dp(28.0)
            .foreground_color(Color::srgb_u8(0xF0, 0xF0, 0xF0));
        assert_eq!(from.lerp(to, 0.0), from, "endpoint t = 0 is verbatim");
        assert_eq!(from.lerp(to, 1.0), to, "endpoint t = 1 is verbatim");
        let mid = from.lerp(to, 0.5);
        assert_eq!(mid.icon_color, Some(Color::srgb(0.5, 0.5, 0.5)));
        assert_eq!(mid.corner_radius_dp, Some(16.0));
        // State-property slots flip at the midpoint whole (the
        // component-theme lerp rule for `Md3StateProperty` slots).
        assert_eq!(
            mid.foreground_color, to.foreground_color,
            "property slots take the target at t = 0.5"
        );
        let early = from.lerp(to, 0.25);
        assert_eq!(early.foreground_color, from.foreground_color);
    }
}
