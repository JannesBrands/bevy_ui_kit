//! Theme interpolation (`Md3Theme::lerp`), the density preset lerp, and the
//! fluent `with_*` builders that complete [`Md3Theme`]'s `copyWith` surface.
//!
//! Flutter interpolates a whole theme with `ThemeData.lerp`
//! (`theme_data.dart:1938-1986`):
//!
//! - Colour fields blend channel-wise.
//! - The free `VisualDensity` pair blends linearly (`VisualDensity.lerp`,
//!   `theme_data.dart:1962`).
//! - Every discrete field (platform, tap-target size, splash factory, …)
//!   flips at the midpoint (`t < 0.5` keeps the source value).
//!
//! [`Md3Theme::lerp`] is the Bevy value equivalent on top of the existing
//! [`Md3ColorScheme::lerp`](crate::foundations::color::Md3ColorScheme::lerp)
//! (`color_scheme.dart:1281-1336`):
//!
//! - The endpoints are returned verbatim.
//! - The generation inputs (seed, effective contrast, text scale) blend
//!   continuously.
//! - Per-role colour overrides blend through their resolved scheme colours.
//! - Every discrete field flips at `t = 0.5`.
//!
//! Density and ink colours are continuous (WP-3): `visual_density` blends as
//! a free [`Md3VisualDensity`] pair, and the theme ink colours blend through
//! their resolved [`Md3InkColors`](super::theme_ink::Md3InkColors) values
//! (materialised as `Some` in the interior, endpoints exact), exactly like
//! `seed_color`.
//!
//! The deprecated two-preset [`Md3ThemeDensity`] keeps its nearest-preset
//! lerp for migration compatibility only.
//!
//! Runtime playback of a lerp (the `AnimatedTheme` equivalent) lives in
//! [`super::theme_transition`]; this module is the pure value function.

use bevy::color::Color;
use bevy_ui_foundation::date::Locale;
use bevy_ui_foundation::numeric::{fraction_or, lerp, lerp_srgba};

use crate::foundations::color::{ContrastLevel, SchemeVariant, SemanticToken};
use crate::foundations::component_theme_lerp::lerp_component_theme;
#[allow(
    deprecated,
    reason = "imports the deprecated preset enum for its compat lerp (WP-3)"
)]
use crate::foundations::theme::Md3ThemeDensity;
use crate::foundations::theme::{LayoutDirection, Md3Theme, ThemeMode};
use crate::foundations::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};

/// Picks the source value below the midpoint and the target value at or
/// above it — Flutter's `t < 0.5 ? a : b` rule for discrete `ThemeData`
/// fields (`theme_data.dart:1949-1961`).
fn discrete<T>(from: T, to: T, t: f32) -> T {
    if t < 0.5 { from } else { to }
}

#[allow(
    deprecated,
    reason = "the deprecated preset enum's compat lerp surface (WP-3)"
)]
impl Md3ThemeDensity {
    /// Returns the linearly interpolated `(horizontal, vertical)` pair
    /// between these two presets at `t` (clamped to `0.0..=1.0`,
    /// non-finite counting as `0.0`), mirroring Flutter's
    /// `VisualDensity.lerp` (`theme_data.dart:1962`,
    /// `painting/diagnostics.dart` `VisualDensity`).
    ///
    /// The pair is the exact continuous value even though this crate's
    /// preset enum cannot store it (see the module docs); at
    /// `t = 0.25` between [`Self::Standard`] (`0/0`) and
    /// [`Self::Compact`] (`-2/-2`) this returns `(-0.5, -0.5)`.
    #[must_use]
    pub fn lerped_values(self, other: Self, t: f32) -> (f32, f32) {
        let t = fraction_or(t, 0.0);
        (
            lerp(self.horizontal(), other.horizontal(), t),
            lerp(self.vertical(), other.vertical(), t),
        )
    }

    /// Returns `self` below `t = 0.5` and `other` from there on, the same
    /// discrete flip Flutter applies to its non-interpolable fields.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        if fraction_or(t, 0.0) < 0.5 {
            self
        } else {
            other
        }
    }
}

/// Blends the union of both themes' per-role overrides through their
/// resolved scheme colours.
///
/// Flutter materialises resolved colours in `ColorScheme.lerp`
/// (`color_scheme.dart:1327-1336`); the theme equivalent keeps the
/// *override list* shape but stores, per overridden role, the mix of
/// the two fully resolved scheme colours.
///
/// So a role overridden on only one side blends from that side's
/// generated colour toward the other side's override (and back),
/// instead of snapping. Roles come out in [`SemanticToken::ALL`] order
/// for a stable fingerprint.
fn lerp_color_overrides(from: &Md3Theme, to: &Md3Theme, t: f32) -> Vec<(SemanticToken, Color)> {
    let from_scheme = from.color_scheme();
    let to_scheme = to.color_scheme();
    let overridden = |theme: &Md3Theme, token: SemanticToken| {
        theme.color_overrides.iter().any(|(role, _)| *role == token)
    };
    // A baseline endpoint is not seed-generated, so regenerating the
    // interior from the blended inputs would jump away from its fixed
    // constants as soon as `t` leaves an endpoint. Materialising every
    // role keeps the interior a direct blend of the resolved endpoint
    // schemes (Flutter's `ColorScheme.lerp`), exactly like the
    // published transitional scheme.
    let materialise_all = from.uses_baseline_scheme() || to.uses_baseline_scheme();
    // `SemanticToken::ALL` holds the 43 seed-generated roles; the two
    // optional rendering roles are appended so overrides for them
    // blend (through their black fallback) instead of snapping.
    SemanticToken::ALL
        .into_iter()
        .chain([SemanticToken::Scrim, SemanticToken::Shadow])
        .filter(|token| materialise_all || overridden(from, *token) || overridden(to, *token))
        .map(|token| {
            (
                token,
                lerp_srgba(from_scheme.color(token), to_scheme.color(token), t),
            )
        })
        .collect()
}

impl Md3Theme {
    /// Linearly interpolates between this theme and `other` at `t`,
    /// mirroring Flutter's `ThemeData.lerp` (`theme_data.dart:1938-1986`).
    ///
    /// `t` is clamped to `0.0..=1.0` (non-finite counts as `0.0`). The
    /// endpoints are exact: `lerp(other, 0.0)` returns `self` and
    /// `lerp(other, 1.0)` returns `other`, stored optionals included.
    ///
    /// Continuous fields blend linearly:
    ///
    /// - The seed colour (sRGB, like Flutter's `Color.lerp`).
    /// - The *effective* contrast level (the sanitised
    ///   [`Self::contrast_value`] when set, otherwise the preset value),
    ///   stored back as a continuous `contrast_value`.
    /// - The effective text scale.
    /// - The free visual-density pair (`VisualDensity.lerp`,
    ///   `theme_data.dart:1962`).
    /// - The theme ink colours through their resolved values (`Color.lerp`
    ///   on `hoverColor`/`focusColor`/`highlightColor`/`splashColor`/
    ///   `disabledColor`, `theme_data.dart:1967-1979`), stored back as
    ///   `Some` mixes in the interior.
    /// - The surface tint through its resolved values (`ColorScheme.lerp`'s
    ///   `surfaceTint`, `color_scheme.dart:1327-1336`), likewise
    ///   materialised as `Some` in the interior (WP-28-1/MAT-07).
    /// - The per-role colour overrides (through their resolved scheme
    ///   colours, see the module docs).
    /// - The typography aggregate, slot-wise (`Typography.lerp`,
    ///   `theme_data.dart:1986`).
    /// - The `text_theme` and `primary_text_theme` slots, slot-wise
    ///   (`TextTheme.lerp`, `text_theme.dart:673-694`).
    ///
    /// Discrete fields flip at the midpoint (`t < 0.5` keeps this
    /// theme's value), exactly like Flutter's `t < 0.5 ? a : b` fields:
    ///
    /// - Appearance mode and its system hint.
    /// - The preset contrast enum (the continuous value above is what
    ///   scheme generation reads).
    /// - Scheme variant, platform, reduced-motion flag, layout direction,
    ///   locale, and the pointer-profile hint.
    /// - `materialTapTargetSize` (`theme_data.dart:1956`).
    /// - `splashFactory` (`theme_data.dart:1960`, WP-28-1/MAT-09).
    /// - Font family names (`theme_data.dart:1938-1986`).
    ///
    /// Component-theme fields blend through their per-type counterparts
    /// (`theme_data.dart:1989-2070`; WP-24-5, see [`lerp_component_theme`]).
    ///
    /// This is a pure value operation: it touches no ECS state. For an
    /// animated runtime switch, drive a
    /// [`Md3ThemeTransition`](super::theme_transition::Md3ThemeTransition)
    /// instead, which feeds the same scheme blend into the colour sync.
    #[must_use]
    #[allow(
        deprecated,
        reason = "reads and writes the deprecated legacy text_scale field once; the lerp is its sanctioned value path until removal (WP-10)"
    )]
    #[allow(
        clippy::too_many_lines,
        reason = "exhaustive ThemeData.lerp field table mirroring theme_data.dart:1938-2070 (one line per field)"
    )]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = fraction_or(t, 0.0);
        if t <= 0.0 {
            return self;
        }
        if t >= 1.0 {
            return other;
        }
        // The interior stays unset only when both endpoints are unset,
        // so a baseline-to-baseline blend keeps following the baseline
        // constants (with every role materialised above); any explicit
        // seed blends through the effective seeds.
        let seed_color = match (self.seed_color, other.seed_color) {
            (None, None) => None,
            _ => Some(lerp_srgba(
                self.effective_seed_color(),
                other.effective_seed_color(),
                t,
            )),
        };
        let contrast_value = Some(lerp(
            self.effective_contrast_value(),
            other.effective_contrast_value(),
            t,
        ));
        // Resolved before the moves below: overrides blend through the
        // fully generated schemes of both endpoints.
        let color_overrides = lerp_color_overrides(&self, &other, t);
        let text_scale = lerp(self.effective_text_scale(), other.effective_text_scale(), t);
        // Ink colours blend through their resolved values (Flutter's
        // ThemeData fields are concrete colours, theme_data.dart:1967-1979);
        // the interior stores the mixes as Some, endpoints stay exact.
        let from_ink = self.ink_colors();
        let to_ink = other.ink_colors();
        let lerp_ink = |from: Color, to: Color| Some(lerp_srgba(from, to, t));
        // Surface tint blends through its resolved values (Flutter's
        // concrete `surfaceTint` field), like the ink colours above;
        // typography blends slot-wise per theme (`Typography.lerp`).
        let surface_tint = Some(lerp_srgba(
            self.color_scheme().surface_tint(),
            other.color_scheme().surface_tint(),
            t,
        ));
        let typography = match (self.typography.clone(), other.typography.clone()) {
            (Some(from), Some(to)) => Some(from.lerp(to, t)),
            (Some(from), None) => Some(from),
            (None, Some(to)) => Some(to),
            (None, None) => None,
        };
        Self {
            mode: discrete(self.mode, other.mode, t),
            system_is_dark: discrete(self.system_is_dark, other.system_is_dark, t),
            preferred_touch_profile: discrete(
                self.preferred_touch_profile,
                other.preferred_touch_profile,
                t,
            ),
            platform: discrete(self.platform, other.platform, t),
            contrast: discrete(self.contrast, other.contrast, t),
            contrast_value,
            variant: discrete(self.variant, other.variant, t),
            seed_color,
            color_overrides,
            surface_tint,
            reduced_motion: discrete(self.reduced_motion, other.reduced_motion, t),
            text_scale,
            direction: discrete(self.direction, other.direction, t),
            visual_density: self.visual_density.lerp(other.visual_density, t),
            material_tap_target_size: discrete(
                self.material_tap_target_size,
                other.material_tap_target_size,
                t,
            ),
            hover_color: lerp_ink(from_ink.hover, to_ink.hover),
            focus_color: lerp_ink(from_ink.focus, to_ink.focus),
            highlight_color: lerp_ink(from_ink.highlight, to_ink.highlight),
            splash_color: lerp_ink(from_ink.splash, to_ink.splash),
            disabled_color: lerp_ink(from_ink.disabled, to_ink.disabled),
            // splashFactory is discrete in Flutter's lerp
            // (theme_data.dart:1960).
            splash_factory: discrete(self.splash_factory, other.splash_factory, t),
            // WP-7/F08: text themes lerp slot-wise (`TextTheme.lerp`,
            // `text_theme.dart:673-694`); font family names are
            // discrete and flip at the midpoint like Flutter's
            // `fontFamily` (`theme_data.dart:1938-1986`).
            text_theme: crate::foundations::text_theme::Md3TextTheme::lerp_option(
                self.text_theme,
                other.text_theme,
                t,
            ),
            primary_text_theme: crate::foundations::text_theme::Md3TextTheme::lerp_option(
                self.primary_text_theme,
                other.primary_text_theme,
                t,
            ),
            typography,
            font_family: discrete(self.font_family, other.font_family, t),
            font_family_fallback: discrete(
                self.font_family_fallback,
                other.font_family_fallback,
                t,
            ),
            locale: discrete(self.locale, other.locale, t),
            // WP-24-5/MAT-01: component themes blend through their
            // per-type counterparts (`theme_data.dart:1989-2070`):
            // colours/dps/shapes continuously, token slots at the
            // midpoint — see `component_theme_lerp`.
            app_bar_theme: lerp_component_theme(self.app_bar_theme, other.app_bar_theme, t),
            badge_theme: lerp_component_theme(self.badge_theme, other.badge_theme, t),
            banner_theme: lerp_component_theme(self.banner_theme, other.banner_theme, t),
            bottom_sheet_theme: lerp_component_theme(
                self.bottom_sheet_theme,
                other.bottom_sheet_theme,
                t,
            ),
            card_theme: lerp_component_theme(self.card_theme, other.card_theme, t),
            carousel_theme: lerp_component_theme(self.carousel_theme, other.carousel_theme, t),
            checkbox_theme: lerp_component_theme(self.checkbox_theme, other.checkbox_theme, t),
            chip_theme: lerp_component_theme(self.chip_theme, other.chip_theme, t),
            data_table_theme: lerp_component_theme(
                self.data_table_theme,
                other.data_table_theme,
                t,
            ),
            date_picker_theme: lerp_component_theme(
                self.date_picker_theme,
                other.date_picker_theme,
                t,
            ),
            dialog_theme: lerp_component_theme(self.dialog_theme, other.dialog_theme, t),
            divider_theme: lerp_component_theme(self.divider_theme, other.divider_theme, t),
            elevated_button_theme: lerp_component_theme(
                self.elevated_button_theme,
                other.elevated_button_theme,
                t,
            ),
            expansion_tile_theme: lerp_component_theme(
                self.expansion_tile_theme,
                other.expansion_tile_theme,
                t,
            ),
            filled_button_theme: lerp_component_theme(
                self.filled_button_theme,
                other.filled_button_theme,
                t,
            ),
            floating_action_button_theme: lerp_component_theme(
                self.floating_action_button_theme,
                other.floating_action_button_theme,
                t,
            ),
            icon_button_theme: lerp_component_theme(
                self.icon_button_theme,
                other.icon_button_theme,
                t,
            ),
            icon_theme: lerp_component_theme(self.icon_theme, other.icon_theme, t),
            input_decoration_theme: lerp_component_theme(
                self.input_decoration_theme,
                other.input_decoration_theme,
                t,
            ),
            input_border_theme: lerp_component_theme(
                self.input_border_theme,
                other.input_border_theme,
                t,
            ),
            list_tile_theme: lerp_component_theme(self.list_tile_theme, other.list_tile_theme, t),
            menu_theme: lerp_component_theme(self.menu_theme, other.menu_theme, t),
            navigation_bar_theme: lerp_component_theme(
                self.navigation_bar_theme,
                other.navigation_bar_theme,
                t,
            ),
            navigation_drawer_theme: lerp_component_theme(
                self.navigation_drawer_theme,
                other.navigation_drawer_theme,
                t,
            ),
            navigation_rail_theme: lerp_component_theme(
                self.navigation_rail_theme,
                other.navigation_rail_theme,
                t,
            ),
            outlined_button_theme: lerp_component_theme(
                self.outlined_button_theme,
                other.outlined_button_theme,
                t,
            ),
            primary_icon_theme: lerp_component_theme(
                self.primary_icon_theme,
                other.primary_icon_theme,
                t,
            ),
            progress_indicator_theme: lerp_component_theme(
                self.progress_indicator_theme,
                other.progress_indicator_theme,
                t,
            ),
            radio_theme: lerp_component_theme(self.radio_theme, other.radio_theme, t),
            search_bar_theme: lerp_component_theme(
                self.search_bar_theme,
                other.search_bar_theme,
                t,
            ),
            search_view_theme: lerp_component_theme(
                self.search_view_theme,
                other.search_view_theme,
                t,
            ),
            segmented_button_theme: lerp_component_theme(
                self.segmented_button_theme,
                other.segmented_button_theme,
                t,
            ),
            slider_theme: lerp_component_theme(self.slider_theme, other.slider_theme, t),
            snack_bar_theme: lerp_component_theme(self.snack_bar_theme, other.snack_bar_theme, t),
            switch_theme: lerp_component_theme(self.switch_theme, other.switch_theme, t),
            tab_bar_theme: lerp_component_theme(self.tab_bar_theme, other.tab_bar_theme, t),
            text_button_theme: lerp_component_theme(
                self.text_button_theme,
                other.text_button_theme,
                t,
            ),
            toggle_buttons_theme: lerp_component_theme(
                self.toggle_buttons_theme,
                other.toggle_buttons_theme,
                t,
            ),
            time_picker_theme: lerp_component_theme(
                self.time_picker_theme,
                other.time_picker_theme,
                t,
            ),
            tooltip_theme: lerp_component_theme(self.tooltip_theme, other.tooltip_theme, t),
            // WP-26-11/MAT-01-Rest: the remaining component fields
            // blend through their per-type counterparts like the
            // WP-24-5 set above.
            bottom_app_bar_theme: lerp_component_theme(
                self.bottom_app_bar_theme,
                other.bottom_app_bar_theme,
                t,
            ),
            bottom_navigation_bar_theme: lerp_component_theme(
                self.bottom_navigation_bar_theme,
                other.bottom_navigation_bar_theme,
                t,
            ),
            button_theme: lerp_component_theme(self.button_theme, other.button_theme, t),
            drawer_theme: lerp_component_theme(self.drawer_theme, other.drawer_theme, t),
            dropdown_menu_theme: lerp_component_theme(
                self.dropdown_menu_theme,
                other.dropdown_menu_theme,
                t,
            ),
            menu_bar_theme: lerp_component_theme(self.menu_bar_theme, other.menu_bar_theme, t),
            menu_anchor_theme: lerp_component_theme(
                self.menu_anchor_theme,
                other.menu_anchor_theme,
                t,
            ),
            menu_button_theme: lerp_component_theme(
                self.menu_button_theme,
                other.menu_button_theme,
                t,
            ),
            text_selection_theme: lerp_component_theme(
                self.text_selection_theme,
                other.text_selection_theme,
                t,
            ),
            scrollbar_theme: lerp_component_theme(self.scrollbar_theme, other.scrollbar_theme, t),
            // WP-31/THEME-01: action icons flip at the midpoint via
            // their per-type lerp (discrete icon ids).
            action_icon_theme: lerp_component_theme(
                self.action_icon_theme,
                other.action_icon_theme,
                t,
            ),
        }
    }

    /// Returns this theme with the appearance preference set.
    ///
    /// Fluent counterpart of [`Self::set_mode`].
    #[must_use]
    pub const fn with_mode(mut self, mode: ThemeMode) -> Self {
        self.mode = mode;
        self
    }

    /// Returns this theme with the host operating-system dark-mode hint
    /// set.
    ///
    /// Fluent counterpart of [`Self::set_system_is_dark`].
    #[must_use]
    pub const fn with_system_is_dark(mut self, system_is_dark: bool) -> Self {
        self.system_is_dark = system_is_dark;
        self
    }

    /// Clears the preset contrast (and any continuous
    /// [`Self::contrast_value`]), returning this input to the unset
    /// state of [`Self::uses_baseline_scheme`].
    pub const fn clear_contrast(&mut self) {
        self.contrast = None;
        self.contrast_value = None;
    }

    /// Clears the scheme variant back to the unset state of
    /// [`Self::uses_baseline_scheme`].
    pub const fn clear_variant(&mut self) {
        self.variant = None;
    }

    /// Clears the seed colour back to the unset state of
    /// [`Self::uses_baseline_scheme`].
    pub const fn clear_seed_color(&mut self) {
        self.seed_color = None;
    }

    /// Returns this theme with the preset contrast level set.
    ///
    /// Fluent counterpart of [`Self::set_contrast`]: also clears any
    /// continuous [`Self::contrast_value`] override, so the enum is
    /// the single source again.
    #[must_use]
    pub const fn with_contrast(mut self, contrast: ContrastLevel) -> Self {
        self.contrast = Some(contrast);
        self.contrast_value = None;
        self
    }

    /// Returns this theme with the scheme variant set.
    ///
    /// Fluent counterpart of [`Self::set_variant`].
    #[must_use]
    pub const fn with_variant(mut self, variant: SchemeVariant) -> Self {
        self.variant = Some(variant);
        self
    }

    /// Returns this theme with the seed colour set.
    ///
    /// Fluent counterpart of [`Self::set_seed_color`].
    #[must_use]
    pub const fn with_seed_color(mut self, seed_color: Color) -> Self {
        self.seed_color = Some(seed_color);
        self
    }

    /// Returns this theme with the reduced-motion flag set.
    ///
    /// Fluent counterpart of [`Self::set_reduced_motion`].
    #[must_use]
    pub const fn with_reduced_motion(mut self, reduced_motion: bool) -> Self {
        self.reduced_motion = reduced_motion;
        self
    }

    /// Returns this theme with the writing direction set.
    ///
    /// Fluent counterpart of [`Self::set_direction`].
    #[must_use]
    pub const fn with_direction(mut self, direction: LayoutDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Returns this theme with the free visual density set (Flutter
    /// `VisualDensity`, `theme_data.dart:3183-3236`).
    #[must_use]
    pub const fn with_visual_density(mut self, visual_density: Md3VisualDensity) -> Self {
        self.visual_density = visual_density;
        self
    }

    /// Returns this theme with the material tap-target policy set
    /// (Flutter `materialTapTargetSize`, `theme_data.dart:403-410`).
    ///
    /// Fluent counterpart of [`Self::set_material_tap_target_size`].
    #[must_use]
    pub const fn with_material_tap_target_size(
        mut self,
        material_tap_target_size: Md3MaterialTapTargetSize,
    ) -> Self {
        self.material_tap_target_size = material_tap_target_size;
        self
    }

    /// Returns this theme with the locale set.
    ///
    /// Fluent counterpart of [`Self::set_locale`].
    #[must_use]
    pub fn with_locale(mut self, locale: Locale) -> Self {
        self.locale = locale;
        self
    }
}

#[cfg(test)]
mod tests {
    #[allow(
        deprecated,
        reason = "imports the deprecated preset enum for its compat-lerp test (WP-3)"
    )]
    use super::Md3ThemeDensity;
    use bevy::color::Color;
    use bevy_ui_foundation::date::Locale;
    use bevy_ui_foundation::numeric::lerp_srgba;

    use crate::foundations::color::{ContrastLevel, Md3ColorScheme, SchemeVariant, SemanticToken};
    use crate::foundations::theme::{LayoutDirection, Md3Theme, ThemeMode};
    use crate::foundations::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};

    fn endpoint_themes() -> (Md3Theme, Md3Theme) {
        let from = Md3Theme::default()
            .with_mode(ThemeMode::Light)
            .with_seed_color(Color::srgb_u8(0x67, 0x50, 0xA4))
            .with_variant(SchemeVariant::TonalSpot)
            .with_direction(LayoutDirection::Ltr)
            .with_visual_density(Md3VisualDensity::STANDARD)
            .with_material_tap_target_size(Md3MaterialTapTargetSize::Padded)
            .with_reduced_motion(false);
        let to = Md3Theme::default()
            .with_mode(ThemeMode::Dark)
            .with_system_is_dark(true)
            .with_seed_color(Color::srgb_u8(0x00, 0x80, 0x40))
            .with_contrast(ContrastLevel::High)
            .with_variant(SchemeVariant::Vibrant)
            .with_direction(LayoutDirection::Rtl)
            .with_visual_density(Md3VisualDensity::COMPACT)
            .with_material_tap_target_size(Md3MaterialTapTargetSize::ShrinkWrap)
            .with_reduced_motion(true)
            .with_locale(Locale::parse("de-DE").unwrap_or_default());
        (from, to)
    }

    #[test]
    fn lerp_endpoints_are_exact() {
        // Flutter returns the endpoint themes verbatim at t = 0/1
        // (`ThemeData.lerp` builds `a`/`b` fields; `ColorScheme.lerp`
        // stores the resolved values only in the interior).
        let (from, to) = endpoint_themes();
        let from_overridden = from
            .clone()
            .with_color_override(SemanticToken::Primary, Color::srgb_u8(0xB0, 0x00, 0x00));
        let to_overridden = to
            .clone()
            .with_color_override(SemanticToken::Primary, Color::srgb_u8(0x00, 0x00, 0xB0));
        assert_eq!(
            from_overridden.clone().lerp(to_overridden.clone(), 0.0),
            from_overridden
        );
        assert_eq!(
            from_overridden.lerp(to_overridden.clone(), 1.0),
            to_overridden
        );
        // Out-of-range and non-finite t collapse onto the endpoints.
        assert_eq!(from.clone().lerp(to.clone(), -3.0), from);
        assert_eq!(from.clone().lerp(to.clone(), 7.0), to);
        assert_eq!(from.clone().lerp(to, f32::NAN), from);
    }

    #[test]
    fn discrete_fields_flip_at_the_midpoint() {
        // Flutter: `t < 0.5 ? a : b` for every non-interpolable field
        // (`theme_data.dart:1949-1961`).
        let (from, to) = endpoint_themes();
        let early = from.clone().lerp(to.clone(), 0.49);
        assert_eq!(early.mode, ThemeMode::Light);
        assert_eq!(early.variant, Some(SchemeVariant::TonalSpot));
        assert_eq!(early.direction, LayoutDirection::Ltr);
        assert!(!early.reduced_motion);
        assert_eq!(early.locale.as_str(), "en");
        // materialTapTargetSize flips at the midpoint too
        // (theme_data.dart:1956).
        assert_eq!(
            early.material_tap_target_size,
            Md3MaterialTapTargetSize::Padded
        );

        let late = from.lerp(to, 0.5);
        assert_eq!(
            late.material_tap_target_size,
            Md3MaterialTapTargetSize::ShrinkWrap
        );
        assert_eq!(late.mode, ThemeMode::Dark);
        assert_eq!(late.variant, Some(SchemeVariant::Vibrant));
        assert_eq!(late.direction, LayoutDirection::Rtl);
        assert!(late.reduced_motion);
        assert_eq!(late.locale.as_str(), "de-DE");
        assert_eq!(late.contrast, Some(ContrastLevel::High));
    }

    #[test]
    fn continuous_fields_blend_linearly() {
        let (mut from, mut to) = endpoint_themes();
        from.set_text_scale(1.0);
        to.set_text_scale(2.0);
        let mid = from.clone().lerp(to, 0.5);
        // Seed: exact sRGB midpoint of #6750A4 and #008040.
        assert_eq!(
            mid.seed_color,
            Some(lerp_srgba(
                Color::srgb_u8(0x67, 0x50, 0xA4),
                Color::srgb_u8(0x00, 0x80, 0x40),
                0.5
            ))
        );
        // Effective contrast 0.0 (Standard) -> 1.0 (High) blends to 0.5.
        assert_eq!(mid.contrast_value, Some(0.5));
        assert_eq!(mid.effective_contrast_value(), 0.5);
        // Effective text scale blends on the sanitised values.
        assert_eq!(mid.effective_text_scale(), 1.5);
    }

    #[test]
    #[allow(
        deprecated,
        reason = "pins the deprecated preset enum's migration-compat lerp (WP-3)"
    )]
    fn density_pair_lerps_linearly_and_the_preset_flips_at_the_midpoint() {
        // Flutter presets: standard (0,0), compact (-2,-2)
        // (`theme_data.dart:3203-3228`); `VisualDensity.lerp` is linear.
        assert_eq!(
            Md3ThemeDensity::Standard.lerped_values(Md3ThemeDensity::Compact, 0.25),
            (-0.5, -0.5)
        );
        assert_eq!(
            Md3ThemeDensity::Compact.lerped_values(Md3ThemeDensity::Standard, 0.75),
            (-0.5, -0.5)
        );
        assert_eq!(
            Md3ThemeDensity::Standard.lerp(Md3ThemeDensity::Compact, 0.25),
            Md3ThemeDensity::Standard
        );
        assert_eq!(
            Md3ThemeDensity::Standard.lerp(Md3ThemeDensity::Compact, 0.5),
            Md3ThemeDensity::Compact
        );
        assert_eq!(
            Md3ThemeDensity::Compact.lerp(Md3ThemeDensity::Standard, 0.75),
            Md3ThemeDensity::Standard
        );
        assert_eq!(
            Md3ThemeDensity::Compact.lerp(Md3ThemeDensity::Standard, 0.5),
            Md3ThemeDensity::Standard
        );
        assert_eq!(
            Md3ThemeDensity::Compact.lerp(Md3ThemeDensity::Compact, 0.3),
            Md3ThemeDensity::Compact
        );
    }

    #[test]
    fn density_and_ink_colours_blend_continuously() {
        // VisualDensity.lerp is linear (theme_data.dart:1962): the
        // standard->compact midpoint is exactly comfortable (-1,-1), and
        // an asymmetric pair blends per component.
        let (from, to) = endpoint_themes();
        let quarter = from.clone().lerp(to.clone(), 0.25);
        assert_eq!(quarter.visual_density, Md3VisualDensity::custom(-0.5, -0.5));
        let mid = from.clone().lerp(to.clone(), 0.5);
        assert_eq!(mid.visual_density, Md3VisualDensity::COMFORTABLE);

        // Ink colours blend through their resolved values
        // (theme_data.dart:1967-1979): light defaults -> dark defaults.
        let from_ink = from.ink_colors();
        let to_ink = to.ink_colors();
        assert_eq!(
            mid.hover_color,
            Some(lerp_srgba(from_ink.hover, to_ink.hover, 0.5))
        );
        assert_eq!(
            mid.focus_color,
            Some(lerp_srgba(from_ink.focus, to_ink.focus, 0.5))
        );
        assert_eq!(
            mid.highlight_color,
            Some(lerp_srgba(from_ink.highlight, to_ink.highlight, 0.5))
        );
        assert_eq!(
            mid.splash_color,
            Some(lerp_srgba(from_ink.splash, to_ink.splash, 0.5))
        );
        assert_eq!(
            mid.disabled_color,
            Some(lerp_srgba(from_ink.disabled, to_ink.disabled, 0.5))
        );

        // Explicit overrides blend verbatim from the stored colours.
        let custom_from = Color::srgba_u8(0x10, 0x20, 0x30, 0x40);
        let custom_to = Color::srgba_u8(0x50, 0x60, 0x70, 0x80);
        let from = from.with_hover_color(Some(custom_from));
        let to = to.with_hover_color(Some(custom_to));
        let blended = from.lerp(to, 0.5);
        assert_eq!(
            blended.hover_color,
            Some(lerp_srgba(custom_from, custom_to, 0.5))
        );
    }

    #[test]
    fn overrides_blend_through_their_resolved_colours() {
        let red = Color::srgb_u8(0xB0, 0x00, 0x00);
        let blue = Color::srgb_u8(0x00, 0x00, 0xB0);
        let green = Color::srgb_u8(0x00, 0xB0, 0x00);
        let (from, to) = endpoint_themes();
        let from = from.with_color_override(SemanticToken::Primary, red);
        let to = to
            .with_color_override(SemanticToken::Primary, blue)
            .with_color_override(SemanticToken::Scrim, green);
        let mid = from.lerp(to, 0.5);
        let scheme = mid.color_scheme();
        // Primary was overridden on both sides: exact resolved mix.
        assert_eq!(scheme.primary, lerp_srgba(red, blue, 0.5));
        // Scrim was overridden only on the target side: it blends from
        // the source scheme's resolved fallback (black) to green.
        assert_eq!(
            scheme.color(SemanticToken::Scrim),
            lerp_srgba(Color::BLACK, green, 0.5)
        );
        // Roles neither side overrode keep following generation from
        // the blended inputs: dark appearance (discrete flip at 0.5),
        // effective contrast 0.5, target variant (discrete flip).
        let generated = Md3ColorScheme::from_seed_with_contrast(
            mid.effective_seed_color(),
            true,
            0.5,
            SchemeVariant::Vibrant,
        );
        assert_eq!(scheme.tertiary, generated.tertiary);
    }

    #[test]
    fn fluent_builders_chain_and_contrast_clears_the_continuous_value() {
        let theme = Md3Theme::default()
            .with_contrast_value(Some(0.25))
            .with_contrast(ContrastLevel::Medium);
        assert_eq!(theme.contrast_value, None);
        assert_eq!(theme.effective_contrast_value(), 0.5);

        let theme = Md3Theme::default()
            .with_mode(ThemeMode::Dark)
            .with_system_is_dark(false)
            .with_variant(SchemeVariant::Rainbow)
            .with_seed_color(Color::srgb_u8(0x12, 0x34, 0x56))
            .with_reduced_motion(true)
            .with_direction(LayoutDirection::Rtl)
            .with_visual_density(Md3VisualDensity::COMPACT)
            .with_material_tap_target_size(Md3MaterialTapTargetSize::ShrinkWrap)
            .with_locale(Locale::parse("ar-EG").unwrap_or_default());
        assert_eq!(theme.mode, ThemeMode::Dark);
        assert!(!theme.system_is_dark);
        assert_eq!(theme.variant, Some(SchemeVariant::Rainbow));
        assert_eq!(theme.seed_color, Some(Color::srgb_u8(0x12, 0x34, 0x56)));
        assert!(theme.reduced_motion);
        assert_eq!(theme.direction, LayoutDirection::Rtl);
        assert_eq!(theme.visual_density, Md3VisualDensity::COMPACT);
        assert_eq!(
            theme.material_tap_target_size,
            Md3MaterialTapTargetSize::ShrinkWrap
        );
        assert_eq!(theme.locale.as_str(), "ar-EG");
    }

    #[test]
    fn baseline_endpoints_blend_through_their_resolved_schemes() {
        // Neither endpoint is seed-generated, so the interior must be a
        // direct blend of the fixed baseline constants — regenerating
        // from the blended effective inputs would jump to the generated
        // scheme (primary `#65558F`) just after an endpoint.
        let from = Md3Theme::default().with_mode(ThemeMode::Light);
        let to = Md3Theme::default().with_mode(ThemeMode::Dark);
        let light = Md3ColorScheme::default_light();
        let dark = Md3ColorScheme::default_dark();
        for t in [0.25, 0.5] {
            let mid = from.clone().lerp(to.clone(), t);
            assert_eq!(mid.color_scheme(), light.lerp(dark, t), "t = {t}");
        }

        // A baseline endpoint against an explicit seed blends the same
        // resolved way instead of snapping to generation.
        let seeded = Md3Theme::default()
            .with_mode(ThemeMode::Dark)
            .with_seed_color(Color::srgb_u8(0x67, 0x50, 0xA4));
        let mid = from.lerp(seeded.clone(), 0.25);
        assert_eq!(mid.color_scheme(), light.lerp(seeded.color_scheme(), 0.25));
        // Just past the baseline endpoint the primary is still near the
        // baseline primary, not the generated `#65558F`.
        assert_ne!(mid.color_scheme().primary, seeded.color_scheme().primary);
    }

    #[test]
    fn surface_tint_override_fallback_and_lerp() {
        // WP-28-1/MAT-07: the theme field wins in `color_scheme()`,
        // unset falls back to the (overridden) primary getter, and
        // the lerp blends the resolved tints continuously.
        let tint = Color::srgb_u8(0x12, 0x34, 0x56);
        let primary_override = Color::srgb_u8(0xB0, 0x00, 0x00);
        let base = Md3Theme::default().with_mode(ThemeMode::Light);
        let tinted = base.clone().with_surface_tint(Some(tint));
        assert_eq!(tinted.color_scheme().surface_tint, Some(tint));
        assert_eq!(tinted.color_scheme().surface_tint(), tint);
        assert_eq!(tinted.effective_surface_tint(), tint);
        // Clearing restores the getter fallback to primary.
        let cleared = tinted.clone().with_surface_tint(None);
        assert_eq!(
            cleared.color_scheme().surface_tint(),
            cleared.color_scheme().primary
        );
        // An overridden primary moves the fallback when unset.
        let overridden = base
            .clone()
            .with_color_override(SemanticToken::Primary, primary_override);
        assert_eq!(overridden.color_scheme().surface_tint(), primary_override);
        // ...but an explicit tint still wins over that override.
        let both = overridden.with_surface_tint(Some(tint));
        assert_eq!(both.color_scheme().surface_tint(), tint);

        // Lerp: interior mixes the resolved tints and materialises
        // Some; endpoints stay exact.
        let other_tint = Color::srgb_u8(0x65, 0x43, 0x21);
        let other = base.with_surface_tint(Some(other_tint));
        assert_eq!(
            tinted.clone().lerp(other.clone(), 0.0).surface_tint,
            Some(tint)
        );
        assert_eq!(
            other.clone().lerp(tinted.clone(), 0.0).surface_tint,
            Some(other_tint)
        );
        let mid = tinted.lerp(other, 0.5);
        assert_eq!(mid.surface_tint, Some(lerp_srgba(tint, other_tint, 0.5)));
        assert_eq!(
            mid.color_scheme().surface_tint(),
            lerp_srgba(tint, other_tint, 0.5)
        );
    }

    #[test]
    fn splash_factory_flips_discretely_at_the_midpoint() {
        // WP-28-1/MAT-09: `splashFactory: t < 0.5 ? a : b`
        // (`theme_data.dart:1960`); the effective getter defaults.
        use crate::effects::ripple::Md3SplashFactory;

        let from = Md3Theme::default().with_splash_factory(Some(Md3SplashFactory::NoSplash));
        let to = Md3Theme::default().with_splash_factory(Some(Md3SplashFactory::InkSparkle));
        assert_eq!(from.effective_splash_factory(), Md3SplashFactory::NoSplash);
        assert_eq!(
            Md3Theme::default().effective_splash_factory(),
            Md3SplashFactory::DEFAULT
        );
        assert_eq!(
            from.clone().lerp(to.clone(), 0.49).splash_factory,
            Some(Md3SplashFactory::NoSplash)
        );
        assert_eq!(
            from.clone().lerp(to.clone(), 0.5).splash_factory,
            Some(Md3SplashFactory::InkSparkle)
        );
        assert_eq!(from.clone().lerp(to.clone(), 0.0), from);
        assert_eq!(
            from.lerp(to, 1.0).splash_factory,
            Some(Md3SplashFactory::InkSparkle)
        );
        // Fluent/setter round-trip.
        let mut theme = Md3Theme::default();
        theme.set_splash_factory(Some(Md3SplashFactory::InkRipple));
        assert_eq!(theme.splash_factory, Some(Md3SplashFactory::InkRipple));
    }

    #[test]
    fn typography_field_lerps_slot_wise_with_exact_endpoints() {
        // WP-28-1/MAT-04: `ThemeData.typography` lerps through
        // `Typography.lerp` (`theme_data.dart:1986`); a one-sided
        // aggregate survives the interior (presence flips only at
        // the endpoints, like the text themes).
        use crate::foundations::text_theme::{Md3TextTheme, Md3Typography, PartialTypeStyle};
        use crate::foundations::typography::TypeScaleToken;

        let from_typography = Md3Typography::material_2021();
        let to_typography = Md3Typography::material_2021().with_english_like(
            Md3TextTheme::english_like_2021()
                .with_body_medium(PartialTypeStyle::new().with_size_sp(28.0)),
        );
        let from = Md3Theme::default().with_typography(from_typography);
        let to = Md3Theme::default().with_typography(to_typography);
        assert_eq!(from.clone().lerp(to.clone(), 0.0), from);
        assert_eq!(from.clone().lerp(to.clone(), 1.0), to);
        let mid = from.clone().lerp(to.clone(), 0.5);
        let mid_typography = mid.typography.unwrap_or_default();
        assert_eq!(
            mid_typography
                .text_theme_for(
                    crate::foundations::text_theme::Md3ScriptCategory::EnglishLike,
                    false
                )
                .resolved_style(TypeScaleToken::BodyMedium)
                .size_sp,
            21.0,
            "14 -> 28 at the midpoint, colour layers untouched"
        );
        // One-sided aggregate survives the interior.
        let bare = Md3Theme::default();
        let interior = bare.clone().lerp(to.clone(), 0.25);
        assert_eq!(interior.typography, to.typography);
        assert_eq!(from.clone().lerp(bare, 0.25).typography, from.typography);
    }
}
