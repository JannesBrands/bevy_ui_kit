//! Cupertino icon theme data (`cupertino/icon_theme_data.dart`).
//!
//! [`CupertinoIconThemeData`] mirrors Flutter's `CupertinoIconThemeData`
//! (`cupertino/icon_theme_data.dart:12-31`), which extends the widgets
//! `IconThemeData` (`widgets/icon_theme_data.dart:27-59`): an optional
//! glyph `size`, a dynamic `color`, an `opacity`, the variable-font axes
//! `fill`/`weight`/`grade`/`opticalSize`, and `applyTextScaling`. In
//! Flutter a `CupertinoTheme` implies an `IconTheme` whose colour is the
//! theme's `primaryColor` (`cupertino/theme.dart:124-130`), so the colour
//! fallback of this type is the theme's primary colour.
//!
//! The data is carried as the [`CupertinoThemeData::icon_theme`] field —
//! the ECS equivalent of Flutter's inherited `IconTheme` widget, sharing
//! the carrier the `text_theme` already rides — not as a second resource
//! path. Application delegates to Bevy `TextFont.font_variations` exactly
//! like the foundation `UiIcon` (`display/icon.rs` in
//! `bevy_ui_foundation`: `FILL`/`wght`/`GRAD`/`opsz` tags), so glyphs
//! stay plain `bevy_ui` text with no parallel renderer.
//!
//! One deliberate deviation from Flutter, documented here rather
//! than papered over:
//!
//! * `shadows` is not carried: Bevy text has no shadow equivalent, so
//!   there is nothing honest to map Flutter's `List<Shadow>` onto.
//!   WP-31/CUPF-03, stated explicitly: Bevy Ui 0.20 / Parley text
//!   layout exposes no shadow property (nor word-spacing or
//!   decoration-style/thickness properties — those four fields are
//!   carried data-only on
//!   [`super::text_theme::CupertinoTextStyle`], never projected).
//!   Unlike the text style, the icon theme carries no shadows
//!   field at all, so Flutter icon shadows are dropped at the
//!   theme boundary rather than silently stored; if Bevy/Parley
//!   grows a shadow property, a carried field can be added then.
//!
//! Resolution follows Flutter's `Icon.build` exactly (WP-28-1,
//! CUP-F06): the tentative size is the *explicit* widget size when
//! one was authored, else this theme's size, else the spawn's
//! fallback size (`size ?? iconTheme.size ?? fallback`,
//! `widgets/icon.dart:267-274`), and the text-scaling gate is the
//! nullable `applyTextScaling` resolved with `?? false`. The
//! default is still the empty (all-`None`) theme, not
//! `IconThemeData.fallback()`'s concrete 24 pt/black values (those
//! are available as [`CupertinoIconThemeData::fallback`]): every
//! existing spawn passes an explicit size and colour, so the empty
//! default leaves every spawn byte-identical.
//!
//! Application is live for spawns carrying a
//! [`CupertinoIconThemeBinding`](super::icons::CupertinoIconThemeBinding):
//! `sync_cupertino_icon_theme_system` re-derives size, opacity
//! dimming, colour, and variable-font axes from the effective
//! (scoped) theme whenever it changes, so runtime edits reach
//! already-spawned icons (the F-02 spawn-time boundary is lifted
//! for binding-carrying spawns). `opacity` is baked quadrant-wise
//! into the `CupertinoIconColor` binding
//! ([`CupertinoDynamicColor::scaled_alpha`]), so a light/dark
//! switch re-resolves the dimmed colour instead of restoring full
//! opacity; the live sync re-bakes it from the undimmed base.

use bevy::color::Color;
use bevy::text::{FontVariationTag, FontVariations};
use bevy_ui_foundation::UiStyle;

use super::colors::CupertinoDynamicColor;
use super::theme::CupertinoThemeData;

/// Icon theme carried by [`CupertinoThemeData`].
///
/// Every field is optional (`None` inherits the spawn caller's value,
/// exactly like Flutter's nullable `IconThemeData` fields); the theme
/// default keeps all of them `None`, so installing no icon theme changes
/// no spawn at all. Sealed (`#[non_exhaustive]`): build by customising
/// [`CupertinoIconThemeData::default()`] through the `with_*` builders,
/// like [`super::text_theme::CupertinoTextThemeData`]. The fields stay
/// public for reading and in-place adjustment of an existing instance.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[non_exhaustive]
pub struct CupertinoIconThemeData {
    /// Glyph size in logical pixels; used when the spawn carries
    /// no explicit size (Flutter's `IconThemeData.size`,
    /// `widgets/icon.dart:271`: `size ?? iconTheme.size` — an
    /// explicit widget size always wins over this field).
    pub size: Option<f32>,
    /// Dynamic glyph colour. Resolution precedence at spawn: an explicit
    /// spawn colour wins, then this colour, then the theme's primary
    /// colour (Flutter's implied `IconTheme(primaryColor)`,
    /// `cupertino/theme.dart:124-130`).
    pub color: Option<CupertinoDynamicColor>,
    /// Opacity multiplier clamped into `0.0..=1.0` on read
    /// ([`Self::resolved_opacity`]); `None` is fully opaque. Baked into
    /// the icon colour binding at spawn (see the module docs).
    pub opacity: Option<f32>,
    /// Variable-font `FILL` axis (Flutter's `IconThemeData.fill`,
    /// typically `0.0..=1.0`).
    pub fill: Option<f32>,
    /// Variable-font `wght` axis (Flutter's `IconThemeData.weight`,
    /// typically `1..=1000`).
    pub weight: Option<f32>,
    /// Variable-font `GRAD` axis (Flutter's `IconThemeData.grade`).
    pub grade: Option<f32>,
    /// Variable-font `opsz` axis (Flutter's `IconThemeData.opticalSize`).
    pub optical_size: Option<f32>,
    /// Whether the glyph size scales with the theme text scale
    /// (Flutter's nullable `IconThemeData.applyTextScaling`,
    /// `widgets/icon_theme_data.dart:90-105`; WP-28-1, CUP-F06).
    ///
    /// `None` inherits the merged-over fallback's value (and
    /// resolves to `false` when nothing sets it — Flutter's
    /// `?? false`), so an explicit `Some(false)` can veto a
    /// fallback's `Some(true)`, which the former plain-`bool`
    /// OR-merge could never express. Read the effective gate
    /// through [`Self::resolved_apply_text_scaling`].
    pub apply_text_scaling: Option<bool>,
}

/// Sanitises an authored glyph size: finite values floor at `0.0`,
/// non-finite values collapse to `0.0` (the same corrupt-input policy
/// as [`CupertinoThemeData::scaled_font_size`]).
const fn sanitized_size(size: f32) -> f32 {
    if size.is_finite() { size.max(0.0) } else { 0.0 }
}

/// Keeps a variable-font axis value only when finite (the foundation
/// `UiIcon` builder policy): a non-finite authored axis is dropped
/// rather than handed to the font engine.
const fn finite_axis(value: f32) -> Option<f32> {
    if value.is_finite() { Some(value) } else { None }
}

impl CupertinoIconThemeData {
    /// Returns the theme with [`Self::size`] replaced (sanitised:
    /// negative floors to `0.0`, non-finite collapses to `0.0`).
    #[must_use]
    pub const fn with_size(mut self, size: f32) -> Self {
        self.size = Some(sanitized_size(size));
        self
    }

    /// Returns the theme with [`Self::color`] replaced.
    #[must_use]
    pub const fn with_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.color = Some(color);
        self
    }

    /// Returns the theme with [`Self::opacity`] replaced (sanitised into
    /// `0.0..=1.0`, non-finite becomes `1.0`, like
    /// [`UiStyle::sanitize_opacity`]).
    #[must_use]
    pub const fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = Some(UiStyle::sanitize_opacity(opacity));
        self
    }

    /// Returns the theme with the `FILL` variable-font axis replaced
    /// (a non-finite value clears the axis).
    #[must_use]
    pub const fn with_fill(mut self, fill: f32) -> Self {
        self.fill = finite_axis(fill);
        self
    }

    /// Returns the theme with the `wght` variable-font axis replaced
    /// (a non-finite value clears the axis).
    #[must_use]
    pub const fn with_weight(mut self, weight: f32) -> Self {
        self.weight = finite_axis(weight);
        self
    }

    /// Returns the theme with the `GRAD` variable-font axis replaced
    /// (a non-finite value clears the axis).
    #[must_use]
    pub const fn with_grade(mut self, grade: f32) -> Self {
        self.grade = finite_axis(grade);
        self
    }

    /// Returns the theme with the `opsz` variable-font axis replaced
    /// (a non-finite value clears the axis).
    #[must_use]
    pub const fn with_optical_size(mut self, optical_size: f32) -> Self {
        self.optical_size = finite_axis(optical_size);
        self
    }

    /// Returns the theme with [`Self::apply_text_scaling`] replaced
    /// by an explicit gate (`Some(false)` vetoes text scaling even
    /// over a scaling fallback, WP-28-1/CUP-F06).
    #[must_use]
    pub const fn with_apply_text_scaling(mut self, apply_text_scaling: bool) -> Self {
        self.apply_text_scaling = Some(apply_text_scaling);
        self
    }

    /// Returns the theme with [`Self::apply_text_scaling`] replaced
    /// by `apply_text_scaling` verbatim (`None` clears the gate back
    /// to inherited, Flutter's nullable field).
    #[must_use]
    pub const fn with_apply_text_scaling_option(
        mut self,
        apply_text_scaling: Option<bool>,
    ) -> Self {
        self.apply_text_scaling = apply_text_scaling;
        self
    }

    /// The effective text-scaling gate: [`Self::apply_text_scaling`]
    /// when set, else `false` (Flutter's
    /// `applyTextScaling ?? false`, `widgets/icon.dart:267`).
    #[must_use]
    pub const fn resolved_apply_text_scaling(&self) -> bool {
        matches!(self.apply_text_scaling, Some(true))
    }

    /// Flutter's ambient fallback theme (`IconThemeData.fallback()`,
    /// `widgets/icon_theme_data.dart:46-59`): 24 pt, FILL 0.0,
    /// weight 400, GRAD 0.0, opsz 48.0, black, opacity 1.0, no text
    /// scaling. The plain [`Self::default`] stays empty (see the
    /// module docs); this constructor is for hosts that want the
    /// concrete ambient values.
    #[must_use]
    pub const fn fallback() -> Self {
        Self {
            size: Some(24.0),
            color: Some(CupertinoDynamicColor::new(Color::BLACK)),
            opacity: Some(1.0),
            fill: Some(0.0),
            weight: Some(400.0),
            grade: Some(0.0),
            optical_size: Some(48.0),
            apply_text_scaling: Some(false),
        }
    }

    /// Layers this theme over `fallback`: every `Some` field of `self`
    /// wins and `None` fields inherit the fallback's (Flutter's
    /// `IconThemeData.merge`, `widgets/icon_theme_data.dart:90-105`,
    /// mirrored with the layering direction named at the call site).
    /// The now-nullable `apply_text_scaling` merges like every other
    /// field, so an explicit `Some(false)` vetoes a scaling
    /// fallback (WP-28-1, CUP-F06).
    #[must_use]
    pub const fn merged_over(&self, fallback: Self) -> Self {
        Self {
            size: match self.size {
                Some(size) => Some(size),
                None => fallback.size,
            },
            color: match self.color {
                Some(color) => Some(color),
                None => fallback.color,
            },
            opacity: match self.opacity {
                Some(opacity) => Some(opacity),
                None => fallback.opacity,
            },
            fill: match self.fill {
                Some(fill) => Some(fill),
                None => fallback.fill,
            },
            weight: match self.weight {
                Some(weight) => Some(weight),
                None => fallback.weight,
            },
            grade: match self.grade {
                Some(grade) => Some(grade),
                None => fallback.grade,
            },
            optical_size: match self.optical_size {
                Some(optical_size) => Some(optical_size),
                None => fallback.optical_size,
            },
            apply_text_scaling: match self.apply_text_scaling {
                Some(gate) => Some(gate),
                None => fallback.apply_text_scaling,
            },
        }
    }

    /// The effective opacity multiplier: the sanitised [`Self::opacity`],
    /// or `1.0` when unset (Flutter's fallback opacity).
    #[must_use]
    pub const fn resolved_opacity(&self) -> f32 {
        match self.opacity {
            Some(opacity) => UiStyle::sanitize_opacity(opacity),
            None => 1.0,
        }
    }

    /// Resolves [`Self::color`] against `theme`, when set (Flutter's
    /// `CupertinoDynamicColor.maybeResolve` step in
    /// `CupertinoIconThemeData.resolve`, `cupertino/icon_theme_data.dart:20-24`).
    #[must_use]
    pub const fn resolved_color(&self, theme: &CupertinoThemeData) -> Option<Color> {
        match &self.color {
            Some(color) => Some(theme.resolved_color(color)),
            None => None,
        }
    }

    /// The dynamic colour a themed spawn with no explicit colour uses:
    /// [`Self::color`] when set, else the theme's primary colour
    /// (Flutter's implied `IconTheme(primaryColor)`,
    /// `cupertino/theme.dart:124-130`).
    #[must_use]
    pub const fn color_or_primary(&self, theme: &CupertinoThemeData) -> CupertinoDynamicColor {
        match self.color {
            Some(color) => color,
            None => theme.primary_color,
        }
    }

    /// Dims `color` by [`Self::resolved_opacity`] quadrant-wise, so the
    /// spawn-time `CupertinoIconColor` binding carries the dimming
    /// through later runtime re-resolution. With no opacity set the
    /// colour passes through untouched.
    #[must_use]
    pub fn dimmed_color(&self, color: CupertinoDynamicColor) -> CupertinoDynamicColor {
        match self.opacity {
            None => color,
            Some(_) => color.scaled_alpha(self.resolved_opacity()),
        }
    }

    /// The `TextFont.font_variations` for the set variable-font axes,
    /// built exactly like the foundation `UiIcon` (`FILL`/`wght`/`GRAD`/
    /// `opsz` tags, non-finite axes skipped). An empty theme yields the
    /// default empty variations, so default spawns stay identical.
    #[must_use]
    pub fn font_variations(&self) -> FontVariations {
        let mut builder = FontVariations::builder();
        if let Some(fill) = self.fill
            && fill.is_finite()
        {
            builder = builder.set(FontVariationTag::new(b"FILL"), fill);
        }
        if let Some(weight) = self.weight
            && weight.is_finite()
        {
            builder = builder.set(FontVariationTag::WEIGHT, weight);
        }
        if let Some(grade) = self.grade
            && grade.is_finite()
        {
            builder = builder.set(FontVariationTag::new(b"GRAD"), grade);
        }
        if let Some(optical_size) = self.optical_size
            && optical_size.is_finite()
        {
            builder = builder.set(FontVariationTag::OPTICAL_SIZE, optical_size);
        }
        builder.build()
    }

    /// The tentative base size (Flutter's `tentativeIconSize`,
    /// `widgets/icon.dart:271`): the explicit widget size when
    /// authored, else [`Self::size`], else the spawn's fallback
    /// size — every candidate sanitised.
    const fn base_size(&self, explicit_size: Option<f32>, fallback_size: f32) -> f32 {
        match explicit_size {
            Some(size) => sanitized_size(size),
            None => match self.size {
                Some(size) => sanitized_size(size),
                None => sanitized_size(fallback_size),
            },
        }
    }

    /// Resolves the glyph size for an *explicit* widget size
    /// (Flutter's `size ?? iconTheme.size`, `widgets/icon.dart:271`):
    /// `caller_size` is the authored widget size and always wins
    /// over [`Self::size`]; the resolved text-scaling gate then
    /// multiplies by the theme's effective text scale (Flutter's
    /// `MediaQuery.textScaler.scale(tentativeIconSize)` step gated
    /// on `applyTextScaling`, `widgets/icon.dart:267-274`). The
    /// default theme returns the caller size untouched. Spawns with
    /// no explicit size use [`Self::resolved_size_with_explicit`].
    #[must_use]
    pub const fn resolved_size(&self, caller_size: f32, theme: &CupertinoThemeData) -> f32 {
        self.resolved_size_with_explicit(Some(caller_size), caller_size, theme)
    }

    /// [`Self::resolved_size`] with the explicit widget size as an
    /// option (WP-28-1, CUP-F06): `explicit_size ?? self.size ??
    /// fallback_size`, then the text-scaling gate against `theme`'s
    /// effective scale. Internal widget spawns pass `None` plus
    /// their widget-default fallback; host-authored widget sizes
    /// pass `Some`.
    #[must_use]
    pub const fn resolved_size_with_explicit(
        &self,
        explicit_size: Option<f32>,
        fallback_size: f32,
        theme: &CupertinoThemeData,
    ) -> f32 {
        let base = self.base_size(explicit_size, fallback_size);
        if self.resolved_apply_text_scaling() {
            theme.scaled_font_size(base)
        } else {
            base
        }
    }

    /// [`Self::resolved_size_with_explicit`] against an explicit
    /// resolved text-scale `factor` (the per-entity factor a live
    /// font sync already computed, subtree scalers included)
    /// instead of the theme factor. Crate-internal.
    #[must_use]
    pub(crate) const fn resolved_size_with_explicit_and_factor(
        &self,
        explicit_size: Option<f32>,
        fallback_size: f32,
        factor: f32,
    ) -> f32 {
        let base = self.base_size(explicit_size, fallback_size);
        if self.resolved_apply_text_scaling() && factor.is_finite() {
            (base * factor).max(0.0)
        } else {
            base
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::color::{Alpha as _, Color};
    use bevy::text::{FontVariationTag, FontVariations};

    use super::CupertinoIconThemeData;
    use crate::foundations::colors::{
        CupertinoBrightness, CupertinoColors, CupertinoDynamicColor, CupertinoUserInterfaceLevel,
    };
    use crate::foundations::theme::CupertinoThemeData;

    /// Dynamic colour whose eight quadrants carry distinct alphas, so a
    /// quadrant-wise dimming can be pinned per appearance.
    fn alpha_probe() -> CupertinoDynamicColor {
        let mut probe = CupertinoDynamicColor::new(Color::srgba(1.0, 0.0, 0.0, 0.8));
        probe.dark_color = Color::srgba(0.0, 1.0, 0.0, 0.6);
        probe.high_contrast_color = Color::srgba(0.0, 0.0, 1.0, 0.4);
        probe.dark_high_contrast_color = Color::srgba(1.0, 1.0, 0.0, 0.2);
        probe.elevated_color = Color::srgba(1.0, 0.0, 1.0, 0.9);
        probe.dark_elevated_color = Color::srgba(0.0, 1.0, 1.0, 0.7);
        probe.high_contrast_elevated_color = Color::srgba(0.5, 0.5, 0.5, 0.5);
        probe.dark_high_contrast_elevated_color = Color::srgba(0.25, 0.25, 0.25, 0.3);
        probe
    }

    #[test]
    fn default_theme_is_empty_and_resolves_like_no_theme() {
        // Flutter's implied `IconTheme` in a bare `CupertinoTheme`
        // carries only `primaryColor` (`cupertino/theme.dart:124-130`);
        // our zero-value theme must therefore resolve every spawn input
        // to the caller's own values, byte-identical to the pre-theme
        // behaviour.
        let theme_data = CupertinoThemeData::default().with_text_scale(2.0);
        let icon_theme = CupertinoIconThemeData::default();
        assert_eq!(icon_theme.size, None);
        assert_eq!(icon_theme.color, None);
        assert_eq!(icon_theme.opacity, None);
        assert_eq!(icon_theme.fill, None);
        assert_eq!(icon_theme.weight, None);
        assert_eq!(icon_theme.grade, None);
        assert_eq!(icon_theme.optical_size, None);
        assert_eq!(icon_theme.apply_text_scaling, None);
        assert!(
            !icon_theme.resolved_apply_text_scaling(),
            "an unset gate resolves to false (Flutter `?? false`)"
        );

        assert_eq!(icon_theme.resolved_opacity().to_bits(), 1.0_f32.to_bits());
        assert_eq!(icon_theme.resolved_color(&theme_data), None);
        assert_eq!(
            icon_theme.color_or_primary(&theme_data),
            CupertinoColors::ACTIVE_BLUE
        );
        let color = alpha_probe();
        assert_eq!(icon_theme.dimmed_color(color), color);
        assert_eq!(
            icon_theme.font_variations(),
            FontVariations::default(),
            "no axes set resolves to the default empty variations"
        );
        // Caller size passes through unscaled even at theme scale 2.0
        // (`applyTextScaling` defaults false, `widgets/icon.dart:267`).
        assert_eq!(icon_theme.resolved_size(20.0, &theme_data), 20.0);
    }

    #[test]
    fn merged_over_layers_some_fields_over_the_fallback() {
        // Flutter `IconThemeData.merge` (`widgets/icon_theme_data.dart:
        // 90-105`): the merging layer's non-null fields win, nulls
        // inherit — including the nullable scaling gate (WP-28-1).
        let fallback = CupertinoIconThemeData::default()
            .with_size(24.0)
            .with_color(CupertinoColors::SYSTEM_RED)
            .with_opacity(0.8)
            .with_fill(0.0)
            .with_weight(400.0)
            .with_grade(0.0)
            .with_optical_size(48.0);
        let over = CupertinoIconThemeData::default()
            .with_color(CupertinoColors::SYSTEM_BLUE)
            .with_weight(700.0)
            .with_apply_text_scaling(true);
        let merged = over.merged_over(fallback);
        assert_eq!(merged.size, Some(24.0), "unset inherits the fallback");
        assert_eq!(
            merged.color,
            Some(CupertinoColors::SYSTEM_BLUE),
            "set wins over the fallback"
        );
        assert_eq!(merged.opacity, Some(0.8));
        assert_eq!(merged.fill, Some(0.0));
        assert_eq!(merged.weight, Some(700.0), "set wins over the fallback");
        assert_eq!(merged.grade, Some(0.0));
        assert_eq!(merged.optical_size, Some(48.0));
        assert_eq!(
            merged.apply_text_scaling,
            Some(true),
            "self's explicit gate wins over the fallback"
        );

        // Nullable-gate merge table (WP-28-1/CUP-F06): `Some` wins
        // over the fallback — including an explicit `Some(false)`
        // veto, which the former bool-OR merge could not express.
        let unset = CupertinoIconThemeData::default();
        let off = CupertinoIconThemeData::default().with_apply_text_scaling(false);
        let on = CupertinoIconThemeData::default().with_apply_text_scaling(true);
        assert_eq!(unset.merged_over(unset).apply_text_scaling, None);
        assert_eq!(on.merged_over(off).apply_text_scaling, Some(true));
        assert_eq!(
            off.merged_over(on).apply_text_scaling,
            Some(false),
            "explicit false vetoes the scaling fallback"
        );
        assert_eq!(unset.merged_over(on).apply_text_scaling, Some(true));
        assert_eq!(off.merged_over(unset).apply_text_scaling, Some(false));
        assert!(
            !off.merged_over(on).resolved_apply_text_scaling(),
            "the vetoed gate resolves to false"
        );

        // Clearing the gate back to inherited.
        let cleared = on.with_apply_text_scaling_option(None);
        assert_eq!(cleared.apply_text_scaling, None);
        assert_eq!(cleared.merged_over(on).apply_text_scaling, Some(true));
    }

    #[test]
    fn builders_sanitise_like_the_foundation_policies() {
        let icon_theme = CupertinoIconThemeData::default()
            .with_size(-3.0)
            .with_opacity(1.5)
            .with_fill(f32::NAN);
        assert_eq!(icon_theme.size, Some(0.0), "negative size floors to 0");
        assert_eq!(icon_theme.opacity, Some(1.0), "opacity clamps to 1.0");
        assert_eq!(icon_theme.fill, None, "non-finite axis clears");

        // Direct field writes bypass the builders; resolution still
        // repairs them (the theme's effective-read policy).
        let mut direct = CupertinoIconThemeData {
            size: Some(f32::NAN),
            opacity: Some(2.5),
            ..CupertinoIconThemeData::default()
        };
        let theme = CupertinoThemeData::default();
        // WP-28-1/CUP-F06: the explicit caller size wins, so a
        // corrupt theme size is only repaired (to 0.0) on the
        // size-less path.
        assert_eq!(direct.resolved_size(20.0, &theme), 20.0);
        assert_eq!(
            direct.resolved_size_with_explicit(None, 20.0, &theme),
            0.0,
            "a non-finite theme size sanitises to 0 without an explicit size"
        );
        assert_eq!(direct.resolved_opacity().to_bits(), 1.0_f32.to_bits());
        direct.opacity = Some(f32::NAN);
        assert_eq!(direct.resolved_opacity().to_bits(), 1.0_f32.to_bits());
        direct.opacity = Some(-0.5);
        assert_eq!(direct.resolved_opacity().to_bits(), 0.0_f32.to_bits());
    }

    #[test]
    fn size_resolution_explicit_widget_size_wins_and_gates_text_scaling() {
        // Flutter `widgets/icon.dart:267-274` (WP-28-1/CUP-F06): the
        // tentative size is `widget size ?? iconTheme.size ??
        // fallback`, then scaled by the ambient scaler only when
        // the resolved `applyTextScaling` gate holds. An explicit
        // widget size always beats the theme size.
        let theme = CupertinoThemeData::default().with_text_scale(2.0);

        let plain = CupertinoIconThemeData::default();
        assert_eq!(plain.resolved_size(20.0, &theme), 20.0);
        assert_eq!(
            plain.resolved_size_with_explicit(None, 24.0, &theme),
            24.0,
            "no explicit size and no theme size: the fallback stands"
        );

        let scaling = CupertinoIconThemeData::default().with_apply_text_scaling(true);
        assert_eq!(
            scaling.resolved_size(20.0, &theme),
            40.0,
            "applyTextScaling multiplies the explicit size by the theme scale"
        );

        let sized = CupertinoIconThemeData::default().with_size(10.0);
        assert_eq!(
            sized.resolved_size(20.0, &theme),
            20.0,
            "the explicit widget size wins over the theme size"
        );
        assert_eq!(
            sized.resolved_size_with_explicit(None, 24.0, &theme),
            10.0,
            "without an explicit size the theme size wins over the fallback"
        );
        assert_eq!(
            sized.resolved_size_with_explicit(Some(20.0), 24.0, &theme),
            20.0
        );

        let sized_scaling = sized.with_apply_text_scaling(true);
        assert_eq!(
            sized_scaling.resolved_size_with_explicit(None, 24.0, &theme),
            20.0,
            "the scaled theme size: 10 at scale 2.0"
        );
        assert_eq!(
            sized_scaling.resolved_size(20.0, &theme),
            40.0,
            "the scaled explicit size: 20 at scale 2.0"
        );

        // An explicit veto gate holds both paths unscaled.
        let vetoed = sized_scaling.with_apply_text_scaling(false);
        assert_eq!(vetoed.resolved_size_with_explicit(None, 24.0, &theme), 10.0);
        assert_eq!(vetoed.resolved_size(20.0, &theme), 20.0);

        // The factor form (live font syncs): same precedence and
        // gate against the entity's resolved factor.
        assert_eq!(
            scaling.resolved_size_with_explicit_and_factor(Some(20.0), 24.0, 3.0),
            60.0
        );
        assert_eq!(
            plain.resolved_size_with_explicit_and_factor(Some(20.0), 24.0, 3.0),
            20.0
        );
        assert_eq!(
            sized_scaling.resolved_size_with_explicit_and_factor(None, 24.0, 0.0),
            0.0
        );
        assert_eq!(
            sized.resolved_size_with_explicit_and_factor(None, 24.0, 3.0),
            10.0,
            "theme size without the gate ignores the factor"
        );
    }

    #[test]
    fn fallback_matches_flutter_icon_theme_data_fallback() {
        // `widgets/icon_theme_data.dart:46-59`: 24 pt, fill 0.0,
        // weight 400, grade 0.0, opticalSize 48.0, black, opacity
        // 1.0, applyTextScaling false.
        let fallback = CupertinoIconThemeData::fallback();
        assert_eq!(fallback.size, Some(24.0));
        assert_eq!(
            fallback.color,
            Some(CupertinoDynamicColor::new(Color::BLACK))
        );
        assert_eq!(fallback.opacity, Some(1.0));
        assert_eq!(fallback.fill, Some(0.0));
        assert_eq!(fallback.weight, Some(400.0));
        assert_eq!(fallback.grade, Some(0.0));
        assert_eq!(fallback.optical_size, Some(48.0));
        assert_eq!(fallback.apply_text_scaling, Some(false));
        assert!(!fallback.resolved_apply_text_scaling());
        let theme = CupertinoThemeData::default();
        assert_eq!(
            fallback.resolved_size_with_explicit(None, 20.0, &theme),
            24.0,
            "the fallback size serves a size-less icon"
        );
    }

    #[test]
    fn opacity_dims_every_quadrant_of_the_binding_colour() {
        // Flutter applies the icon theme opacity to the resolved glyph
        // colour (`widgets/icon.dart` opacity step); baking it into the
        // dynamic binding quadrant-wise keeps the dimming under every
        // appearance a runtime switch can land on.
        let icon_theme = CupertinoIconThemeData::default().with_opacity(0.5);
        let dimmed = icon_theme.dimmed_color(alpha_probe());
        let quadrants: [(CupertinoBrightness, bool, CupertinoUserInterfaceLevel, f32); 8] = [
            (
                CupertinoBrightness::Light,
                false,
                CupertinoUserInterfaceLevel::Base,
                0.8,
            ),
            (
                CupertinoBrightness::Dark,
                false,
                CupertinoUserInterfaceLevel::Base,
                0.6,
            ),
            (
                CupertinoBrightness::Light,
                true,
                CupertinoUserInterfaceLevel::Base,
                0.4,
            ),
            (
                CupertinoBrightness::Dark,
                true,
                CupertinoUserInterfaceLevel::Base,
                0.2,
            ),
            (
                CupertinoBrightness::Light,
                false,
                CupertinoUserInterfaceLevel::Elevated,
                0.9,
            ),
            (
                CupertinoBrightness::Dark,
                false,
                CupertinoUserInterfaceLevel::Elevated,
                0.7,
            ),
            (
                CupertinoBrightness::Light,
                true,
                CupertinoUserInterfaceLevel::Elevated,
                0.5,
            ),
            (
                CupertinoBrightness::Dark,
                true,
                CupertinoUserInterfaceLevel::Elevated,
                0.3,
            ),
        ];
        for (brightness, high_contrast, level, alpha) in quadrants {
            let resolved = dimmed.resolve(brightness, high_contrast, level);
            assert_eq!(
                resolved.alpha().to_bits(),
                (alpha * 0.5).to_bits(),
                "quadrant alpha {alpha} must halve"
            );
        }
        assert_eq!(icon_theme.resolved_opacity().to_bits(), 0.5_f32.to_bits());
    }

    #[test]
    fn colour_resolution_falls_back_to_the_theme_primary() {
        // `cupertino/theme.dart:124-130`: the implied IconTheme colour
        // is the theme primary, so a custom primary recolours themed
        // icons with no icon-theme colour of their own.
        let theme = CupertinoThemeData::default()
            .with_brightness(CupertinoBrightness::Dark)
            .with_primary_color(CupertinoColors::SYSTEM_RED);
        let plain = CupertinoIconThemeData::default();
        assert_eq!(plain.resolved_color(&theme), None);
        assert_eq!(
            plain.color_or_primary(&theme),
            CupertinoColors::SYSTEM_RED,
            "fallback follows the (custom) primary"
        );

        let tinted = CupertinoIconThemeData::default().with_color(alpha_probe());
        assert_eq!(tinted.color_or_primary(&theme), alpha_probe());
        assert_eq!(
            tinted.resolved_color(&theme),
            Some(alpha_probe().dark_color),
            "dark quadrant resolves against the dark theme"
        );
    }

    #[test]
    fn font_variations_carry_only_the_set_axes() {
        // The tag set mirrors the foundation `UiIcon` spawn
        // (`display/icon.rs`): FILL, wght (WEIGHT), GRAD, opsz
        // (OPTICAL_SIZE).
        let full = CupertinoIconThemeData::default()
            .with_fill(1.0)
            .with_weight(700.0)
            .with_grade(-50.0)
            .with_optical_size(20.0);
        let expected = FontVariations::builder()
            .set(FontVariationTag::new(b"FILL"), 1.0)
            .set(FontVariationTag::WEIGHT, 700.0)
            .set(FontVariationTag::new(b"GRAD"), -50.0)
            .set(FontVariationTag::OPTICAL_SIZE, 20.0)
            .build();
        assert_eq!(full.font_variations(), expected);

        let weight_only = CupertinoIconThemeData::default().with_weight(400.0);
        let expected = FontVariations::builder()
            .set(FontVariationTag::WEIGHT, 400.0)
            .build();
        assert_eq!(weight_only.font_variations(), expected);

        // A directly-assigned non-finite axis never reaches the font.
        let corrupt = CupertinoIconThemeData {
            fill: Some(f32::INFINITY),
            ..CupertinoIconThemeData::default()
        };
        assert_eq!(corrupt.font_variations(), FontVariations::default());
    }
}
