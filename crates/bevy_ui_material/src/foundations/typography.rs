//! Material Design 3 type scale tokens.
//!
//! The scale contains 15 baseline and 15 emphasized styles. Both sets share
//! the same family/size/line-height grid (`Display` to `Label`), while the
//! emphasized set raises the font weight for selected or otherwise highlighted
//! content. Values mirror the generated Compose `TypeScaleTokens`.
//!
//! Sizes and line heights are expressed in scale-independent pixels
//! (`sp`) and are multiplied by the active global text scale — the
//! foundation media query's scaler (WP-7), falling back to the
//! theme's `text_scale` while no media-query resource exists.
//! Tracking is expressed in `sp` too but, like Flutter, is not
//! scaled.
//!
//! [`sync_theme_typography_system`] is the runtime half of the scale: it
//! writes the token's size, line height, weight, tracking, and font handle
//! into the [`TextFont`], [`LineHeight`], and [`LetterSpacing`] components of
//! every text node bound to a [`ThemeTypography`], so Rust text advances and
//! line boxes match Flutter's `TextTheme`.
//!
//! Precedence and exclusions:
//!
//! - a [`ThemeTypographyStyle`] custom style on an ancestor outranks the
//!   token binding;
//! - a foundation `TextScaler` ancestor outranks the global factor;
//! - a [`ThemeTextScaleClamp`] ancestor narrows (or disables) the global
//!   text scale for its subtree;
//! - icons ([`Md3ButtonIcon`]) are excluded because their glyph font
//!   exposes its own weight axis.

use std::ops::DerefMut;

use bevy::color::Color;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut, SystemParam};
use bevy::prelude::{Component, Entity, Has, Without};
use bevy::text::TextColor;
use bevy::text::{
    FontSize, FontSource, FontStyle, FontWeight, LetterSpacing, LineHeight, TextFont,
};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::components::actions::Md3ButtonIcon;
use crate::core::assets::Md3ButtonIcon as Md3CoreButtonIcon;
use crate::core::assets::{FontRole, Md3FontRegistry, Md3TextFontOverride};
use crate::f32_to_usize;
use crate::foundations::scheme_cache::{Md3SchemeCache, resolve_scheme};
use crate::foundations::theme::{
    MAX_TEXT_SCALE, MAX_THEME_CONTEXT_DEPTH, MIN_TEXT_SCALE, Md3Theme, ThemeTextColor,
    ancestor_in_entity_set, nearest_mapped, sanitize_text_scale_range,
};
use crate::foundations::theme_scope::nearest_theme_scope_ref;
use crate::foundations::theme_transition::Md3TransitionalTheme;
use crate::foundations::typography_gate::{TypographyChangeGate, TypographyResourcePresence};
use bevy_ui_foundation::numeric::{finite_or, fraction_or, lerp as lerp_f32, positive_or};
use bevy_ui_foundation::{
    DimmedColors, MediaQueryData, MediaQueryDataComponent, TextScaler, compose_text_scale,
    nearest_media_query, nearest_text_scaler,
};

use crate::foundations::text_theme::{
    Md3DefaultTextStyle, Md3TextTheme, PartialTypeStyle, ThemeTypographyPatch,
};

/// Line-height ratio of Material's `BodyMedium` token (`20 / 14`).
///
/// Flutter's `Material` installs `textTheme.bodyMedium` as the ambient
/// `DefaultTextStyle`, so every raw `Text` that overrides only `fontSize`
/// inherits this multiplier (with `leadingDistribution: even`) instead of
/// keeping the engine's `1.2` default.
///
/// Widgets that render ad-hoc gallery text should therefore use
/// `size_sp * AMBIENT_LINE_HEIGHT_RATIO` as the line box.
pub const AMBIENT_LINE_HEIGHT_RATIO: f32 = 20.0 / 14.0;

/// A resolved Material Design 3 type style.
///
/// The `font_role` selects between the theme's brand typeface and its plain
/// text typeface; the remaining fields are the concrete typographic values.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct TypeStyle {
    /// Typeface family role (`Brand` for display/headline styles, otherwise `Plain`).
    pub font_role: FontRole,
    /// Font size in scale-independent pixels.
    pub size_sp: f32,
    /// Line height in scale-independent pixels.
    pub line_height_sp: f32,
    /// Letter spacing in scale-independent pixels; may be negative.
    pub tracking_sp: f32,
    /// Font weight (`400` regular, `500` medium, `700` bold).
    pub weight: u16,
}

impl TypeStyle {
    /// Builds a type style from its constituent token values.
    #[must_use]
    pub const fn new(
        font_role: FontRole,
        size_sp: f32,
        line_height_sp: f32,
        tracking_sp: f32,
        weight: u16,
    ) -> Self {
        Self {
            font_role,
            size_sp,
            line_height_sp,
            tracking_sp,
            weight,
        }
    }

    /// Returns the style's font weight as a Bevy [`FontWeight`].
    ///
    /// Material's `w400`/`w500`/`w700` map directly onto variable-font weights,
    /// which is how Flutter renders the same styles with the Inter variable
    /// font.
    #[must_use]
    pub const fn font_weight(self) -> FontWeight {
        FontWeight(self.weight)
    }

    /// Returns this style with only the font size replaced.
    ///
    /// Sanitised like the other numeric builders: a non-finite or
    /// non-positive size keeps the current size instead of collapsing
    /// the text run.
    #[must_use]
    pub const fn with_size_sp(mut self, size_sp: f32) -> Self {
        self.size_sp = positive_or(size_sp, self.size_sp);
        self
    }

    /// Returns this style with only the line height replaced.
    ///
    /// Non-finite or non-positive values keep the current line height.
    #[must_use]
    pub const fn with_line_height_sp(mut self, line_height_sp: f32) -> Self {
        self.line_height_sp = positive_or(line_height_sp, self.line_height_sp);
        self
    }

    /// Returns this style with only the letter tracking replaced.
    ///
    /// Tracking may be negative (Flutter's `displayLarge` is `-0.25`);
    /// only non-finite values keep the current tracking.
    #[must_use]
    pub const fn with_tracking_sp(mut self, tracking_sp: f32) -> Self {
        self.tracking_sp = finite_or(tracking_sp, self.tracking_sp);
        self
    }

    /// Returns this style with only the letter tracking replaced.
    ///
    /// Short alias of [`Self::with_tracking_sp`].
    #[must_use]
    pub const fn with_tracking(self, tracking_sp: f32) -> Self {
        self.with_tracking_sp(tracking_sp)
    }

    /// Returns this style with only the font weight replaced.
    ///
    /// The variable-font weight axis runs `1..=1000`, so the value is
    /// clamped into that range (Material tokens use `400`/`500`/`700`).
    #[must_use]
    pub const fn with_weight(mut self, weight: u16) -> Self {
        self.weight = if weight < 1 {
            1
        } else if weight > 1_000 {
            1_000
        } else {
            weight
        };
        self
    }

    /// Returns the style's tracking as a Bevy [`LetterSpacing`].
    ///
    /// Flutter's text scaler scales only the font size in the Dart layer:
    /// `text_style.dart:1424` applies `textScaler.scale` to `fontSize`, while
    /// `letterSpacing` is passed through unscaled (`text_style.dart:1367`).
    /// Tracking must therefore not follow the text scale.
    ///
    /// The `text_scale` parameter is retained for call-site compatibility and
    /// intentionally ignored: at scale `2.0` a `bodyMedium` style still
    /// reports `LetterSpacing::Px(0.25)`.
    #[must_use]
    pub const fn letter_spacing(self, _text_scale: f32) -> LetterSpacing {
        LetterSpacing::Px(self.tracking_sp)
    }

    /// Linearly interpolates between this style and `other` at `t`.
    ///
    /// Mirrors Flutter's `TextStyle.lerp` (`text_style.dart:1147-1336`)
    /// restricted to the fields this token carries:
    ///
    /// - size, line height, and tracking interpolate linearly; the
    ///   interpolated values pass through the sanitised `with_*` builders,
    ///   so a non-finite endpoint keeps this style's value;
    /// - the weight interpolates, then is rounded and clamped to the
    ///   `1..=1000` axis;
    /// - the `font_role` flips at the midpoint (`t < 0.5` keeps this style's
    ///   role), the analogue of Flutter's `fontFamily` step.
    ///
    /// `t` is clamped to `0.0..=1.0` with non-finite counting as `0.0`, and
    /// the endpoints are exact.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = fraction_or(t, 0.0);
        if t <= 0.0 {
            return self;
        }
        if t >= 1.0 {
            return other;
        }
        let weight = f32_to_usize(
            lerp_f32(f32::from(self.weight), f32::from(other.weight), t)
                .round()
                .clamp(1.0, 1_000.0),
        );
        Self {
            font_role: if t < 0.5 {
                self.font_role
            } else {
                other.font_role
            },
            size_sp: self.size_sp,
            line_height_sp: self.line_height_sp,
            tracking_sp: self.tracking_sp,
            weight: self.weight,
        }
        .with_size_sp(lerp_f32(self.size_sp, other.size_sp, t))
        .with_line_height_sp(lerp_f32(self.line_height_sp, other.line_height_sp, t))
        .with_tracking_sp(lerp_f32(self.tracking_sp, other.tracking_sp, t))
        .with_weight(u16::try_from(weight).unwrap_or(1_000))
    }

    /// Returns the line box as a multiple of the font size.
    ///
    /// Flutter expresses the M3 type scale as `TextStyle.height` multipliers
    /// (`labelSmall` is `11 / 1.45`, `bodyMedium` is `14 / 1.43`, ...). The
    /// ratio is what `leadingDistribution: even` distributes above and below
    /// the glyphs.
    #[must_use]
    pub const fn line_height_ratio(self) -> f32 {
        if self.size_sp > 0.0 {
            self.line_height_sp / self.size_sp
        } else {
            1.0
        }
    }
}

impl Default for TypeStyle {
    fn default() -> Self {
        TypeScaleToken::BodyMedium.style()
    }
}

/// One of the 30 Material Design 3 type scale tokens.
///
/// The first 15 variants are the baseline scale; the remaining 15 are their
/// emphasized counterparts. Sizes and line heights are identical within a
/// pair, so swapping a baseline token for its emphasized twin never reflows a
/// layout.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum TypeScaleToken {
    /// Display large, 57/64 sp.
    DisplayLarge,
    /// Display medium, 45/52 sp.
    DisplayMedium,
    /// Display small, 36/44 sp.
    DisplaySmall,
    /// Headline large, 32/40 sp.
    HeadlineLarge,
    /// Headline medium, 28/36 sp.
    HeadlineMedium,
    /// Headline small, 24/32 sp.
    HeadlineSmall,
    /// Title large, 22/28 sp.
    TitleLarge,
    /// Title medium, 16/24 sp.
    TitleMedium,
    /// Title small, 14/20 sp.
    TitleSmall,
    /// Body large, 16/24 sp.
    BodyLarge,
    /// Body medium, 14/20 sp.
    #[default]
    BodyMedium,
    /// Body small, 12/16 sp.
    BodySmall,
    /// Label large, 14/20 sp.
    LabelLarge,
    /// Label medium, 12/16 sp.
    LabelMedium,
    /// Label small, 11/16 sp.
    LabelSmall,
    /// Display large emphasized, 57/64 sp at weight 500.
    DisplayLargeEmphasized,
    /// Display medium emphasized, 45/52 sp at weight 500.
    DisplayMediumEmphasized,
    /// Display small emphasized, 36/44 sp at weight 500.
    DisplaySmallEmphasized,
    /// Headline large emphasized, 32/40 sp at weight 500.
    HeadlineLargeEmphasized,
    /// Headline medium emphasized, 28/36 sp at weight 500.
    HeadlineMediumEmphasized,
    /// Headline small emphasized, 24/32 sp at weight 500.
    HeadlineSmallEmphasized,
    /// Title large emphasized, 22/28 sp at weight 500.
    TitleLargeEmphasized,
    /// Title medium emphasized, 16/24 sp at weight 700.
    TitleMediumEmphasized,
    /// Title small emphasized, 14/20 sp at weight 700.
    TitleSmallEmphasized,
    /// Body large emphasized, 16/24 sp at weight 500.
    BodyLargeEmphasized,
    /// Body medium emphasized, 14/20 sp at weight 500.
    BodyMediumEmphasized,
    /// Body small emphasized, 12/16 sp at weight 500.
    BodySmallEmphasized,
    /// Label large emphasized, 14/20 sp at weight 700.
    LabelLargeEmphasized,
    /// Label medium emphasized, 12/16 sp at weight 700.
    LabelMediumEmphasized,
    /// Label small emphasized, 11/16 sp at weight 700.
    LabelSmallEmphasized,
}

impl TypeScaleToken {
    /// Every token in stable order: 15 baseline styles followed by 15 emphasized styles.
    pub const ALL: [Self; 30] = [
        Self::DisplayLarge,
        Self::DisplayMedium,
        Self::DisplaySmall,
        Self::HeadlineLarge,
        Self::HeadlineMedium,
        Self::HeadlineSmall,
        Self::TitleLarge,
        Self::TitleMedium,
        Self::TitleSmall,
        Self::BodyLarge,
        Self::BodyMedium,
        Self::BodySmall,
        Self::LabelLarge,
        Self::LabelMedium,
        Self::LabelSmall,
        Self::DisplayLargeEmphasized,
        Self::DisplayMediumEmphasized,
        Self::DisplaySmallEmphasized,
        Self::HeadlineLargeEmphasized,
        Self::HeadlineMediumEmphasized,
        Self::HeadlineSmallEmphasized,
        Self::TitleLargeEmphasized,
        Self::TitleMediumEmphasized,
        Self::TitleSmallEmphasized,
        Self::BodyLargeEmphasized,
        Self::BodyMediumEmphasized,
        Self::BodySmallEmphasized,
        Self::LabelLargeEmphasized,
        Self::LabelMediumEmphasized,
        Self::LabelSmallEmphasized,
    ];

    /// Returns `true` for the 15 emphasized variants.
    #[must_use]
    pub const fn is_emphasized(self) -> bool {
        matches!(
            self,
            Self::DisplayLargeEmphasized
                | Self::DisplayMediumEmphasized
                | Self::DisplaySmallEmphasized
                | Self::HeadlineLargeEmphasized
                | Self::HeadlineMediumEmphasized
                | Self::HeadlineSmallEmphasized
                | Self::TitleLargeEmphasized
                | Self::TitleMediumEmphasized
                | Self::TitleSmallEmphasized
                | Self::BodyLargeEmphasized
                | Self::BodyMediumEmphasized
                | Self::BodySmallEmphasized
                | Self::LabelLargeEmphasized
                | Self::LabelMediumEmphasized
                | Self::LabelSmallEmphasized
        )
    }

    /// Returns `true` for the 15 baseline variants.
    #[must_use]
    pub const fn is_baseline(self) -> bool {
        !self.is_emphasized()
    }

    /// Returns the 15 baseline (non-emphasized) tokens in stable
    /// [`Self::ALL`] order — the slots of a `TextTheme`
    /// (Flutter `text_theme.dart:121-137`, WP-7/F08).
    #[must_use]
    pub const fn baseline_tokens() -> [Self; 15] {
        [
            Self::DisplayLarge,
            Self::DisplayMedium,
            Self::DisplaySmall,
            Self::HeadlineLarge,
            Self::HeadlineMedium,
            Self::HeadlineSmall,
            Self::TitleLarge,
            Self::TitleMedium,
            Self::TitleSmall,
            Self::BodyLarge,
            Self::BodyMedium,
            Self::BodySmall,
            Self::LabelLarge,
            Self::LabelMedium,
            Self::LabelSmall,
        ]
    }

    /// Returns the baseline twin of this token: emphasized variants
    /// map to their non-emphasized counterpart, baseline variants
    /// map to themselves. `TextTheme` slots are keyed by baseline
    /// tokens (WP-7/F08).
    #[must_use]
    pub const fn baseline_token(self) -> Self {
        match self {
            Self::DisplayLargeEmphasized => Self::DisplayLarge,
            Self::DisplayMediumEmphasized => Self::DisplayMedium,
            Self::DisplaySmallEmphasized => Self::DisplaySmall,
            Self::HeadlineLargeEmphasized => Self::HeadlineLarge,
            Self::HeadlineMediumEmphasized => Self::HeadlineMedium,
            Self::HeadlineSmallEmphasized => Self::HeadlineSmall,
            Self::TitleLargeEmphasized => Self::TitleLarge,
            Self::TitleMediumEmphasized => Self::TitleMedium,
            Self::TitleSmallEmphasized => Self::TitleSmall,
            Self::BodyLargeEmphasized => Self::BodyLarge,
            Self::BodyMediumEmphasized => Self::BodyMedium,
            Self::BodySmallEmphasized => Self::BodySmall,
            Self::LabelLargeEmphasized => Self::LabelLarge,
            Self::LabelMediumEmphasized => Self::LabelMedium,
            Self::LabelSmallEmphasized => Self::LabelSmall,
            Self::DisplayLarge
            | Self::DisplayMedium
            | Self::DisplaySmall
            | Self::HeadlineLarge
            | Self::HeadlineMedium
            | Self::HeadlineSmall
            | Self::TitleLarge
            | Self::TitleMedium
            | Self::TitleSmall
            | Self::BodyLarge
            | Self::BodyMedium
            | Self::BodySmall
            | Self::LabelLarge
            | Self::LabelMedium
            | Self::LabelSmall => self,
        }
    }

    /// Resolves this token to its concrete [`TypeStyle`].
    #[must_use]
    pub const fn style(self) -> TypeStyle {
        match self {
            Self::DisplayLarge => brand(57.0, 64.0, -0.25, 400),
            Self::DisplayMedium => brand(45.0, 52.0, 0.0, 400),
            Self::DisplaySmall => brand(36.0, 44.0, 0.0, 400),
            Self::HeadlineLarge => brand(32.0, 40.0, 0.0, 400),
            Self::HeadlineMedium => brand(28.0, 36.0, 0.0, 400),
            Self::HeadlineSmall => brand(24.0, 32.0, 0.0, 400),
            Self::TitleLarge => brand(22.0, 28.0, 0.0, 400),
            Self::TitleMedium => plain(16.0, 24.0, 0.15, 500),
            Self::TitleSmall | Self::LabelLarge => plain(14.0, 20.0, 0.1, 500),
            Self::BodyLarge => plain(16.0, 24.0, 0.5, 400),
            Self::BodyMedium => plain(14.0, 20.0, 0.25, 400),
            Self::BodySmall => plain(12.0, 16.0, 0.4, 400),
            Self::LabelMedium => plain(12.0, 16.0, 0.5, 500),
            Self::LabelSmall => plain(11.0, 16.0, 0.5, 500),
            Self::DisplayLargeEmphasized => brand(57.0, 64.0, -0.25, 500),
            Self::DisplayMediumEmphasized => brand(45.0, 52.0, 0.0, 500),
            Self::DisplaySmallEmphasized => brand(36.0, 44.0, 0.0, 500),
            Self::HeadlineLargeEmphasized => brand(32.0, 40.0, 0.0, 500),
            Self::HeadlineMediumEmphasized => brand(28.0, 36.0, 0.0, 500),
            Self::HeadlineSmallEmphasized => brand(24.0, 32.0, 0.0, 500),
            Self::TitleLargeEmphasized => brand(22.0, 28.0, 0.0, 500),
            Self::TitleMediumEmphasized => plain(16.0, 24.0, 0.15, 700),
            Self::TitleSmallEmphasized | Self::LabelLargeEmphasized => plain(14.0, 20.0, 0.1, 700),
            Self::BodyLargeEmphasized => plain(16.0, 24.0, 0.5, 500),
            Self::BodyMediumEmphasized => plain(14.0, 20.0, 0.25, 500),
            Self::BodySmallEmphasized => plain(12.0, 16.0, 0.4, 500),
            Self::LabelMediumEmphasized => plain(12.0, 16.0, 0.5, 700),
            Self::LabelSmallEmphasized => plain(11.0, 16.0, 0.5, 700),
        }
    }
}

/// Builds a style using the brand typeface.
const fn brand(size_sp: f32, line_height_sp: f32, tracking_sp: f32, weight: u16) -> TypeStyle {
    TypeStyle::new(
        FontRole::Brand,
        size_sp,
        line_height_sp,
        tracking_sp,
        weight,
    )
}

/// Builds a style using the plain text typeface.
const fn plain(size_sp: f32, line_height_sp: f32, tracking_sp: f32, weight: u16) -> TypeStyle {
    TypeStyle::new(
        FontRole::Plain,
        size_sp,
        line_height_sp,
        tracking_sp,
        weight,
    )
}

/// Binds an entity's text to a type scale token resolved by the active theme.
///
/// Constructed through [`Self::new`]; the wrapped token stays readable as
/// `.0`.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ThemeTypography(pub TypeScaleToken);

impl ThemeTypography {
    /// Creates a binding for `token`.
    #[must_use]
    pub const fn new(token: TypeScaleToken) -> Self {
        Self(token)
    }

    /// Resolves the bound token to its concrete style.
    #[must_use]
    pub const fn style(self) -> TypeStyle {
        self.0.style()
    }
}

/// Records the last slot colour [`sync_theme_typography_system`] wrote to
/// an entity's `TextColor` (WP-30-1/MAT-24).
///
/// Presence marks the entity's `TextColor` as owned by the typography
/// sync. While the live `TextColor` equals the recorded colour, every
/// theme/scope/transitional slot-colour change rewrites it, so light ↔ dark
/// and `AnimatedTheme` transitions follow `onSurface` instead of freezing on
/// the first slot colour.
///
/// If the host changes `TextColor` after a sync write, the mismatch converts
/// the entity to [`Md3TextColorExplicit`] and the host colour wins from then
/// on.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3AppliedTextColor(pub Color);

/// Opts an entity out of the typography sync's slot-colour writes
/// (WP-30-1/MAT-24).
///
/// The sync's fallback heuristic still treats Bevy's required default
/// `TextColor::WHITE` as "unset" and non-white host colours as explicit;
/// attach this marker to protect a deliberately white `TextColor` (or any
/// host-chosen colour) without relying on the sentinel.
///
/// A [`ThemeTextColor`] binding also owns the colour path independently.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Md3TextColorExplicit;

/// Binds an entity subtree to a concrete custom [`TypeStyle`].
///
/// This is the user-defined counterpart of [`ThemeTypography`]: where the
/// token binding can only pick one of the 30 fixed styles, a custom style
/// built from a token through the sanitised `with_*` builders (or
/// [`TypeStyle::lerp`]) carries host-specific sizes, weights, and tracking
/// without forking the token table.
///
/// Flutter's equivalent is an explicit `TextStyle` installed through
/// `DefaultTextStyle`/`TextTheme.merge` (`text_theme.dart`, `typography.dart`).
///
/// Precedence: in [`sync_theme_typography_system`] the nearest custom style
/// at or above a text node outranks every token binding in its subtree. A
/// custom style on a subtree root therefore overrides the token a widget
/// binds deeper inside that subtree, while neighbouring subtrees without the
/// component keep their token.
///
/// Colour is deliberately not part of the style: it stays the separate
/// `ThemeTextColor` binding.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct ThemeTypographyStyle(pub TypeStyle);

impl ThemeTypographyStyle {
    /// Creates a binding for `style`.
    #[must_use]
    pub const fn new(style: TypeStyle) -> Self {
        Self(style)
    }

    /// Returns the wrapped custom style.
    #[must_use]
    pub const fn style(self) -> TypeStyle {
        self.0
    }
}

/// Per-subtree clamp (or opt-out) for the theme text scale.
///
/// Flutter gives every subtree its own `TextScaler`
/// (`media_query.dart`, `text_scaler.dart:62-134`):
/// `TextScaler.noScaling` (`text_scaler.dart:32`) keeps descendants at
/// their base size whatever the ambient scale is, and
/// `.clamp(minScaleFactor:, maxScaleFactor:)` narrows the ambient factor
/// for that subtree.
///
/// This component is the ECS equivalent: the nearest clamp at or above a
/// text node is resolved by [`sync_theme_typography_system`] against the
/// global text scale (the media-query scaler, with the theme factor as
/// fallback), so HUDs and fixed-format panels can opt out of accessibility
/// scaling (or narrow it) without changing the global scale.
///
/// Build it through [`Self::new`] (enabled clamp) or [`Self::no_scaling`]
/// (disabled scaling); the fields stay readable and writable for hosts that
/// drive the clamp from settings, and [`Self::sanitized`] repairs direct
/// writes.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct ThemeTextScaleClamp {
    /// Inclusive lower bound of the subtree scale factor.
    pub min: f32,
    /// Inclusive upper bound of the subtree scale factor.
    pub max: f32,
    /// Whether the clamp applies at all.
    ///
    /// `false` is Flutter's `TextScaler.noScaling`: the resolved factor
    /// is `1.0` regardless of the theme scale and of `min`/`max`.
    pub enabled: bool,
}

impl Default for ThemeTextScaleClamp {
    /// The default clamp is the theme's default window, enabled — it
    /// leaves the default global scale untouched.
    fn default() -> Self {
        Self::new(MIN_TEXT_SCALE, MAX_TEXT_SCALE)
    }
}

impl ThemeTextScaleClamp {
    /// Creates an enabled clamp for `(min, max)`.
    ///
    /// The bounds are sanitised by the shared range rule
    /// (`sanitize_text_scale_range`): a finite pair with
    /// `0.0 <= min <= max` and `max > 0.0` is kept, anything else
    /// falls back to the default window.
    #[must_use]
    pub const fn new(min: f32, max: f32) -> Self {
        let (min, max) = sanitize_text_scale_range(min, max);
        Self {
            min,
            max,
            enabled: true,
        }
    }

    /// Creates Flutter's `TextScaler.noScaling` clamp (`enabled: false`):
    /// descendants keep their base size at any theme scale.
    #[must_use]
    pub const fn no_scaling() -> Self {
        Self {
            min: 1.0,
            max: 1.0,
            enabled: false,
        }
    }

    /// Returns this clamp with the enabled flag replaced.
    #[must_use]
    pub const fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Returns this clamp with its bounds sanitised the same way as
    /// [`Self::new`] (the enabled flag is preserved).
    ///
    /// This repairs a clamp assembled or mutated through direct field
    /// writes, mirroring the theme's effective-value repair.
    #[must_use]
    pub const fn sanitized(self) -> Self {
        let (min, max) = sanitize_text_scale_range(self.min, self.max);
        Self {
            min,
            max,
            enabled: self.enabled,
        }
    }

    /// Resolves this clamp against the theme's global text scale.
    ///
    /// A disabled clamp resolves to `1.0` (no scaling); an enabled clamp
    /// clamps the (non-finite-repaired) global factor into its sanitised
    /// bounds.
    #[must_use]
    pub const fn resolve(self, global_scale: f32) -> f32 {
        if !self.enabled {
            return 1.0;
        }
        let (min, max) = sanitize_text_scale_range(self.min, self.max);
        finite_or(global_scale, 1.0).clamp(min, max)
    }

    /// Returns the sanitised `(min, max)` bounds for composition with
    /// a foundation `TextScaler` (WP-7/F10): a disabled clamp encodes
    /// as `(1.0, 1.0)`, which pins any scaler result to `1.0` —
    /// exactly Flutter's `TextScaler.noScaling` wrapped by
    /// `withClampedTextScaling` (`text_scaler.dart:32,62-134`).
    #[must_use]
    pub const fn bounds(self) -> (f32, f32) {
        if self.enabled {
            sanitize_text_scale_range(self.min, self.max)
        } else {
            (1.0, 1.0)
        }
    }
}

/// Returns the nearest [`ThemeTypography`] binding at or above `entity`.
///
/// Widget roots carry the binding (for example a button's `LabelLarge`),
/// while the rendered text may sit several levels below it, so the lookup
/// uses the shared ancestor walk at [`MAX_THEME_CONTEXT_DEPTH`]
/// instead of the previous typography-local cap of 4, which silently
/// missed bindings on deep hosts.
#[must_use]
pub fn nearest_typography(
    entity: Entity,
    typographies: &Query<&ThemeTypography>,
    parents: &Query<&ChildOf>,
) -> Option<ThemeTypography> {
    nearest_mapped(
        entity,
        typographies,
        parents,
        MAX_THEME_CONTEXT_DEPTH,
        |binding| *binding,
    )
}

/// Returns the nearest custom [`ThemeTypographyStyle`] at or above `entity`.
///
/// The walk uses the shared ancestor walk at [`MAX_THEME_CONTEXT_DEPTH`],
/// like [`nearest_typography`].
#[must_use]
pub fn nearest_custom_typography_style(
    entity: Entity,
    styles: &Query<&ThemeTypographyStyle>,
    parents: &Query<&ChildOf>,
) -> Option<TypeStyle> {
    nearest_mapped(
        entity,
        styles,
        parents,
        MAX_THEME_CONTEXT_DEPTH,
        |binding| binding.style(),
    )
}

/// Returns the nearest [`ThemeTextScaleClamp`] at or above `entity`.
///
/// The walk uses the shared ancestor walk at [`MAX_THEME_CONTEXT_DEPTH`],
/// like [`nearest_typography`].
#[must_use]
pub fn nearest_text_scale_clamp(
    entity: Entity,
    clamps: &Query<&ThemeTextScaleClamp>,
    parents: &Query<&ChildOf>,
) -> Option<ThemeTextScaleClamp> {
    nearest_mapped(entity, clamps, parents, MAX_THEME_CONTEXT_DEPTH, |clamp| {
        *clamp
    })
}

/// Collects every [`ThemeTypographyPatch`] at or above `entity`,
/// root-first (farthest ancestor first, nearest last) so the sync
/// can layer them field-wise in merge order (WP-7/F08).
fn ancestor_typography_patches(
    entity: Entity,
    patches: &Query<&ThemeTypographyPatch>,
    parents: &Query<&ChildOf>,
) -> Vec<PartialTypeStyle> {
    let mut collected = Vec::new();
    let mut current = Some(entity);
    for _ in 0..MAX_THEME_CONTEXT_DEPTH {
        let Some(node) = current else {
            break;
        };
        if let Ok(patch) = patches.get(node) {
            collected.push(patch.patch().clone());
        }
        current = parents.get(node).ok().map(ChildOf::parent);
    }
    collected.reverse();
    collected
}

/// Returns the nearest [`Md3DefaultTextStyle`] patch at or above
/// `entity` (the opt-in ambient default, WP-7/MAT-12).
#[must_use]
pub fn nearest_default_text_style(
    entity: Entity,
    defaults: &Query<&Md3DefaultTextStyle>,
    parents: &Query<&ChildOf>,
) -> Option<PartialTypeStyle> {
    nearest_mapped(
        entity,
        defaults,
        parents,
        MAX_THEME_CONTEXT_DEPTH,
        |style| style.patch().clone(),
    )
}

/// The typography components that apply to one text node.
struct TypographyBinding {
    /// Nearest [`ThemeTypography`] token.
    token: Option<TypeScaleToken>,
    /// Nearest [`ThemeTypographyStyle`], a complete style.
    legacy: Option<TypeStyle>,
    /// Nearest [`Md3DefaultTextStyle`] patch.
    default_patch: Option<PartialTypeStyle>,
}

impl TypographyBinding {
    /// Looks up the components at or above `entity`; `None` when the node
    /// has no typography. `token_override` replaces the token lookup.
    fn find(
        entity: Entity,
        styles: &Query<&ThemeTypographyStyle>,
        typographies: &Query<&ThemeTypography>,
        defaults: &Query<&Md3DefaultTextStyle>,
        parents: &Query<&ChildOf>,
        token_override: Option<TypeScaleToken>,
    ) -> Option<Self> {
        let binding = Self {
            token: token_override.or_else(|| {
                nearest_typography(entity, typographies, parents).map(|binding| binding.0)
            }),
            legacy: nearest_custom_typography_style(entity, styles, parents),
            default_patch: nearest_default_text_style(entity, defaults, parents),
        };
        let bound =
            binding.token.is_some() || binding.legacy.is_some() || binding.default_patch.is_some();
        bound.then_some(binding)
    }
}

/// Resolved geometry plus the patch-derived extras (`italic`, family
/// chain) the concrete [`TypeStyle`] cannot carry (WP-7/F08).
struct ResolvedTypography {
    /// Style after all layers are applied.
    style: TypeStyle,
    /// Effective patch after all layers (family/italic/fallback source).
    patch: PartialTypeStyle,
}

/// Resolves the style for a text node field-wise (WP-7/F08), lowest
/// to highest precedence:
///
/// 1. the nearest [`ThemeTypography`] token style;
/// 2. the theme's effective (localized, WP-28-1/MAT-04)
///    `Md3TextTheme` slot for that token — with a typography
///    aggregate installed this is geometry-for-locale below
///    colour-theme below host `text_theme`;
/// 3. ancestor [`ThemeTypographyPatch`] layers, root-first;
/// 4. the nearest legacy [`ThemeTypographyStyle`] — a *complete*
///    style, still the final override for back-compat.
///
/// Without a token, the legacy style resolves the node on its own
/// (previous behaviour); with neither, an opt-in
/// [`Md3DefaultTextStyle`] ancestor makes `BodyMedium` (through the
/// theme slot) the base, then applies its patch last among the
/// patch layers.
fn resolve_typography(
    entity: Entity,
    binding: TypographyBinding,
    localized: &Md3TextTheme,
    patches: &Query<&ThemeTypographyPatch>,
    parents: &Query<&ChildOf>,
) -> ResolvedTypography {
    let TypographyBinding {
        token,
        legacy,
        default_patch,
    } = binding;
    let base_token = token.or_else(|| {
        default_patch
            .is_some()
            .then_some(TypeScaleToken::BodyMedium)
    });
    // Effective extras patch: localized theme slot, then ancestor
    // patches root-first, then (ambient only) the default patch.
    // Localization (WP-28-1/MAT-04 + WP-29-1/MAT-04) selects the
    // geometry theme for the *effective theme's locale* — dense/tall
    // scripts resolve their own geometry when a host installs one —
    // and carries the default/host black/white family and slot
    // colours on the patch.
    let mut patch = base_token
        .and_then(|token| localized.slot(token).cloned())
        .unwrap_or_default();
    for ancestor in ancestor_typography_patches(entity, patches, parents) {
        patch = ancestor.merge_over_partial(patch);
    }
    if token.is_none()
        && let Some(default_patch) = default_patch
    {
        patch = default_patch.merge_over_partial(patch);
    }
    let style = legacy.unwrap_or_else(|| {
        let token = base_token.unwrap_or_default();
        let base_style = localized.resolved_style(token);
        patch.clone().apply_to(base_style)
    });
    ResolvedTypography {
        style,
        patch: patch.sanitized(),
    }
}

/// Resolves the effective localized theme for a sync pass:
/// `typography: None` uses Flutter's derived default aggregate, whose
/// slot colours need the effective scheme; the shared scheme cache
/// keeps that one generation per theme change, not per entity.
fn localized_theme_for_sync(
    theme: &Md3Theme,
    scheme_cache: Option<&mut Md3SchemeCache>,
) -> Md3TextTheme {
    let scheme = theme
        .typography
        .is_none()
        .then(|| resolve_scheme(theme, scheme_cache));
    theme.effective_text_theme_with_scheme(scheme.as_ref())
}

/// Applies one resolved typography style to a single text node's geometry
/// (font handle, size, weight, tracking, line height, italic).
#[allow(
    clippy::too_many_arguments,
    reason = "one idempotent write pass over a text node's font/spacing/line-height fields; bundling the query/context arguments would only relocate the same signature"
)]
fn apply_typography_geometry(
    entity: Entity,
    effective: &Md3Theme,
    resolved: &ResolvedTypography,
    media_text_scale: Option<f32>,
    font_registry: Option<&Md3FontRegistry>,
    text_scale_clamps: &Query<&ThemeTextScaleClamp>,
    text_scalers: &Query<&TextScaler>,
    media_components: &Query<&MediaQueryDataComponent>,
    parents: &Query<&ChildOf>,
    mut font: impl DerefMut<Target = TextFont>,
    mut spacing: impl DerefMut<Target = LetterSpacing>,
    line_height: Option<impl DerefMut<Target = LineHeight>>,
    commands: &mut Commands<'_, '_>,
) {
    let style = resolved.style;
    let global_text_scale = media_text_scale.unwrap_or_else(|| effective.effective_text_scale());
    // WP-7/F10 composition: foundation scaler first, Md3 clamp
    // as the outer wrap (`clamp.resolve(scaler.resolve(global))`),
    // so a nearer scaler can no longer suppress the clamp.
    let scaler = nearest_text_scaler(entity, text_scalers, parents);
    let clamp = nearest_text_scale_clamp(entity, text_scale_clamps, parents)
        .map(ThemeTextScaleClamp::bounds);
    let global_text_scale = nearest_media_query(entity, media_components, parents)
        .map_or(global_text_scale, |nearest| {
            nearest.text_scaler.resolve_factor(1.0)
        });
    let text_scale = compose_text_scale(global_text_scale, scaler.as_ref(), clamp);
    let weight = style.font_weight();
    let tracking = style.letter_spacing(text_scale);
    let scaled_size = style.size_sp * text_scale;
    let font_size = FontSize::Px(scaled_size);
    // Value-equal to `line_height_sp * text_scale` at the scaled
    // size, but expressed as the style ratio so Bevy derives the
    // pixel height from the (possibly host-adjusted) font size.
    let expected_line_height = LineHeight::RelativeToFont(style.line_height_ratio());

    if let Some(registry) = font_registry {
        // WP-7/F09 chain: effective patch family → theme family →
        // patch fallbacks → theme fallbacks → role family.
        // Missing names are skipped by the registry walk.
        let patch = &resolved.patch;
        // One concatenated chain (the registry falls back to the
        // role family last): patch family → theme family → patch
        // fallbacks → theme fallbacks. A single call is essential
        // — chaining two calls would let the first call's internal
        // role fallback shadow the theme family/fallbacks
        // entirely, and picking one fallback list would drop the
        // other level's entries.
        let names = patch
            .font_family
            .iter()
            .chain(&effective.font_family)
            .chain(&patch.font_family_fallback)
            .chain(&effective.font_family_fallback)
            .map(String::as_str);
        let handle = registry.font_for_names(names, style.font_role, style.weight);
        if let Some(handle) = handle
            && !matches!(&font.font, FontSource::Handle(existing) if existing == handle)
        {
            font.font = FontSource::Handle(handle.clone());
        }
    }
    // Italic (`TextStyle.fontStyle` → Bevy `TextFont.style`):
    // only written when a layer actually sets it, so host-chosen
    // slants on unpatched nodes are never clobbered.
    if let Some(italic) = resolved.patch.italic {
        let slant = if italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        };
        if font.style != slant {
            font.style = slant;
        }
    }
    if font.weight != weight {
        font.weight = weight;
    }
    if !matches!(
        font.font_size,
        FontSize::Px(px) if (px - scaled_size).abs() < 1.0e-4
    ) {
        font.font_size = font_size;
    }
    if *spacing != tracking {
        *spacing = tracking;
    }
    match line_height {
        Some(mut line_height) => {
            if *line_height != expected_line_height {
                *line_height = expected_line_height;
            }
        }
        None => {
            commands.entity(entity).insert(expected_line_height);
        }
    }
}

/// Shared typography resolver/sync queries for action content syncs that
/// change a text node's root [`ThemeTypography`] token after the `Update`
/// typography pass already ran (extended FAB, common buttons, icon buttons).
#[derive(SystemParam)]
pub(crate) struct TypographySyncContext<'w, 's> {
    /// Read-only token bindings for the caller's root update check and
    /// explicit token override lookup.
    pub(crate) typographies: Query<'w, 's, &'static ThemeTypography>,
    custom_styles: Query<'w, 's, &'static ThemeTypographyStyle>,
    patches: Query<'w, 's, &'static ThemeTypographyPatch>,
    defaults: Query<'w, 's, &'static Md3DefaultTextStyle>,
    text_scale_clamps: Query<'w, 's, &'static ThemeTextScaleClamp>,
    text_scalers: Query<'w, 's, &'static TextScaler>,
    media_components: Query<'w, 's, &'static MediaQueryDataComponent>,
    media: Option<Res<'w, MediaQueryData>>,
    font_registry: Option<Res<'w, Md3FontRegistry>>,
    font_override: Option<Res<'w, Md3TextFontOverride>>,
    scheme_cache: Option<ResMut<'w, Md3SchemeCache>>,
}

impl TypographySyncContext<'_, '_> {
    /// Resolves and applies the typography of one text entity in the same
    /// frame. `token_override` stands in for the ancestor token lookup when
    /// the caller just rewrote the root binding with deferred commands.
    #[allow(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        reason = "same per-node write pass as sync_theme_typography_system, called from runtime content syncs"
    )]
    pub(crate) fn apply_to_text(
        &mut self,
        entity: Entity,
        effective: &Md3Theme,
        token_override: Option<TypeScaleToken>,
        parents: &Query<&ChildOf>,
        font: &mut TextFont,
        spacing: &mut LetterSpacing,
        line_height: Option<&mut LineHeight>,
        commands: &mut Commands<'_, '_>,
    ) {
        let Self {
            typographies,
            custom_styles,
            patches,
            defaults,
            text_scale_clamps,
            text_scalers,
            media_components,
            media,
            font_registry,
            font_override,
            scheme_cache,
        } = self;
        let media_text_scale = media
            .as_deref()
            .map(|media| media.text_scaler.resolve_factor(1.0));
        let Some(binding) = TypographyBinding::find(
            entity,
            custom_styles,
            typographies,
            defaults,
            parents,
            token_override,
        ) else {
            return;
        };
        let localized = localized_theme_for_sync(effective, scheme_cache.as_deref_mut());
        let resolved = resolve_typography(entity, binding, &localized, patches, parents);
        apply_typography_geometry(
            entity,
            effective,
            &resolved,
            media_text_scale,
            font_registry.as_deref().filter(|_| font_override.is_none()),
            text_scale_clamps,
            text_scalers,
            media_components,
            parents,
            font,
            spacing,
            line_height,
            commands,
        );
    }
}

/// Applies the resolved style's size, line height, weight, tracking, and
/// font handle to the bound text nodes.
///
/// Flutter renders every `TextTheme` style with those properties. The crate
/// used to apply only the size at spawn time (and then only weight/tracking
/// at runtime), which left labels narrower than Flutter and ignored runtime
/// `text_scale` changes.
///
/// The system is idempotent: values are written only when they differ, so
/// idle frames stay write-free.
///
/// The pass is also change-gated, like the colour sync
/// (`crate::foundations::theme::sync_theme_colors_system`): a text node
/// is only re-resolved when one of its inputs changed — the global or
/// transitional theme, the media query (resource or ancestor
/// component), the font registry or font override, the node's own
/// font/spacing/line-height/colour components, any ancestor binding
/// ([`ThemeTypography`], [`ThemeTypographyStyle`],
/// [`Md3DefaultTextStyle`], [`ThemeTypographyPatch`],
/// [`ThemeTextScaleClamp`], foundation [`TextScaler`],
/// [`ThemeScope`](crate::foundations::theme_scope::ThemeScope),
/// [`MediaQueryDataComponent`]), a reparenting, or the slot-colour
/// ownership markers. Changed *and removed* components count, as do
/// resource insertions and removals, so every input re-resolves its
/// subtree in the same frame it changes; idle frames never walk an
/// ancestor chain.
///
/// Resolution per text node (WP-7/F08, field-wise, lowest first):
///
/// 1. the nearest [`ThemeTypography`] token binding;
/// 2. the theme's effective *localized*
///    [`Md3TextTheme`] slot patch
///    for that token (WP-28-1/MAT-04: with a `typography`
///    aggregate, geometry-for-locale below colour theme below
///    host `text_theme`; `primary_text_theme` is never a fallback)
///    — unset fields inherit the token;
/// 3. ancestor [`ThemeTypographyPatch`] layers, root-first,
///    nearest last, each field-wise;
/// 4. the nearest legacy [`ThemeTypographyStyle`] complete style,
///    still the final override (its geometry wins wholesale; the
///    patch layers below it contribute only family/italic extras).
///
/// The theme driving steps 2 and the font chain resolves per
/// entity: nearest `ThemeScope`, then a published transitional
/// theme (the running `AnimatedTheme` blend), then the global
/// `Md3Theme` resource.
///
/// With no token and no legacy style, an opt-in
/// [`Md3DefaultTextStyle`] ancestor makes `BodyMedium` the base
/// (MAT-12); other unbound host text is left untouched.
///
/// * Font handle: when an [`Md3FontRegistry`] resource is present, the
///   family chain resolves in order (`font_for_family_chain`, WP-7/F09):
///   effective patch family → theme `font_family` → patch fallback list →
///   theme fallback list → role family. Missing names are skipped.
///   - The node's existing font, including a host-custom font, is left
///     untouched when nothing resolves.
///   - While an `Md3TextFontOverride` is installed the registry is not
///     consulted, so the two never overwrite each other.
/// * Italic: written to `TextFont.style` only when the effective
///   patch sets it (WP-7/M8, `fontStyle`).
/// * Colour: the localized slot colour is written to `TextColor` when the
///   effective patch sets one. It is the platform `black54`/`white70`…
///   opacities or a scheme-applied `displayColor`/`bodyColor`
///   (WP-28-1/MAT-04/05; default aggregate colours since WP-29-1/MAT-04).
///   - It is skipped when the entity carries a [`ThemeTextColor`] binding
///     (the colour sync owns that write path) or
///     [`Md3TextColorExplicit`].
///   - Sync-written colours are tracked with [`Md3AppliedTextColor`] so
///     later theme changes update them (MAT-24); a host edit after a sync
///     write converts the entity to explicit ownership.
///   - Bevy's required `TextColor::default()` is `Color::WHITE`, so white
///     acts as the unset placeholder on first sync, and non-white host
///     colours (for example the M3 disabled `onSurface` 38 % tints) stay
///     protected.
///   - Attach [`Md3TextColorExplicit`] to protect a deliberate white host
///     colour.
///   - Slots without a colour leave `TextColor` untouched.
///   - Explicit widget colours outrank the theme style, as in Flutter's
///     `TextStyle.merge`.
/// * Scale: the global factor is the nearest media query's `text_scaler`
///   resolved against `1.0` (Flutter's `MediaQueryData.textScaler`,
///   `media_query.dart:222`):
///   - a hosted [`MediaQueryDataComponent`] ancestor shadows the resource
///     (WP-24-3/ADAPT-01);
///   - the [`MediaQueryData`] resource applies whenever it exists;
///   - otherwise the theme's effective (sanitised, unclamped) scale is the
///     fallback. The Md3 projection sync mirrors the theme factor into the
///     media query while no host media value is driven, so theme-only hosts
///     keep scaling through the one source.
///
///   The effective factor is `compose_text_scale(global, nearest_scaler,
///   nearest_clamp)`: the foundation scaler resolves first and the nearest
///   [`ThemeTextScaleClamp`] wraps the result (WP-7/F10,
///   `withClampedTextScaling`, `text_scaler.dart:62-134`), so both stages
///   compose.
///
///   Only `fontSize` scales (Flutter scales just the size in the Dart layer,
///   `text_style.dart:1424`): tracking is written unscaled, and the line
///   height is the style's ratio ([`LineHeight::RelativeToFont`]) so it
///   follows the scaled size without the sync multiplying pixels itself.
///
/// A missing [`LineHeight`] component is inserted on the first run; text nodes
/// spawned through `bevy::text::Text` already carry one as a required
/// component.
///
/// Icons are skipped: their Material Symbols face has a weight axis that would
/// thicken the glyph instead of the text.
#[allow(
    clippy::too_many_lines,
    reason = "one idempotent write pass over each text node's font/spacing/line-height/colour fields; splitting would thread the same query/commands context through helpers"
)]
pub fn sync_theme_typography_system(
    theme: Res<Md3Theme>,
    transitional_theme: Option<Res<Md3TransitionalTheme>>,
    media: Option<Res<MediaQueryData>>,
    (font_registry, font_override): (
        Option<Res<Md3FontRegistry>>,
        Option<Res<Md3TextFontOverride>>,
    ),
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    mut commands: Commands,
    mut resource_presence: Local<TypographyResourcePresence>,
    mut gate: TypographyChangeGate,
    mut texts: Query<
        (
            Entity,
            &mut TextFont,
            &mut LetterSpacing,
            Option<&mut LineHeight>,
            Option<&mut TextColor>,
            Has<ThemeTextColor>,
            Has<Md3TextColorExplicit>,
            Option<&mut Md3AppliedTextColor>,
            DimmedColors,
        ),
        // Exclude icons under both the canonical core marker and the
        // legacy components marker (the components definition becomes a
        // re-export shim of the core type in the central wave-2 migration,
        // after which the legacy half of this filter is removed).
        (Without<Md3ButtonIcon>, Without<Md3CoreButtonIcon>),
    >,
) {
    // Change gate (issue #251), mirroring `sync_theme_colors_system`:
    // a text node re-resolves only when a resource it reads changed,
    // appeared, or was removed, when the node or an ancestor carries a
    // component whose change/removal feeds the resolution, or when the
    // node's own painted components were written externally. Idle
    // frames collect empty change sets and skip every ancestor walk.
    // Each operand evaluated separately: `observe` must record the
    // presence every run, or a later short-circuited frame would lose
    // the flip (and with it, a resource removal).
    let mut present_bits = 0u8;
    if media.is_some() {
        present_bits |= TypographyResourcePresence::MEDIA;
    }
    if font_registry.is_some() {
        present_bits |= TypographyResourcePresence::FONT_REGISTRY;
    }
    if font_override.is_some() {
        present_bits |= TypographyResourcePresence::FONT_OVERRIDE;
    }
    if transitional_theme.is_some() {
        present_bits |= TypographyResourcePresence::TRANSITIONAL_THEME;
    }
    let presence_flipped = resource_presence.observe(present_bits);
    let global_dirty = theme.is_changed()
        || presence_flipped
        || transitional_theme
            .as_ref()
            .is_some_and(|theme| theme.is_changed() || theme.is_active())
        || media.as_ref().is_some_and(DetectChanges::is_changed)
        || font_registry
            .as_ref()
            .is_some_and(DetectChanges::is_changed)
        || font_override
            .as_ref()
            .is_some_and(DetectChanges::is_changed);
    let (ancestor_changed, self_changed) = gate.collect();
    // WP-7 (A12): one global source per entity — nearest hosted media
    // query scaler (ADAPT-01), else resource, else theme factor fallback.
    let media_text_scale = media
        .as_deref()
        .map(|media| media.text_scaler.resolve_factor(1.0));
    // WP-24-4: driving theme per entity — nearest ThemeScope, then
    // published transitional theme, then global resource.
    let transitional = transitional_theme
        .as_deref()
        .and_then(Md3TransitionalTheme::theme);
    // Localized text theme per theme scope (`None` is the app theme), built
    // once per run instead of once per text.
    let mut localized_themes: Vec<(Option<Entity>, Md3TextTheme)> = Vec::new();
    for (
        entity,
        font,
        spacing,
        line_height,
        mut text_color,
        has_text_color_binding,
        has_explicit_color,
        applied_text_color,
        dimmed,
    ) in &mut texts
    {
        // Idle skip: no resource, ancestor binding, hierarchy link, or
        // painted component changed for this node, so the previous
        // resolution still stands. A missing `LineHeight` always runs
        // (it is inserted below), and externally written components
        // re-resolve exactly as the ungated pass rewrote them.
        if !global_dirty
            && !self_changed.contains(&entity)
            && !ancestor_in_entity_set(entity, &ancestor_changed, &gate.parents)
            && !font.is_changed()
            && !spacing.is_changed()
            && line_height.is_some()
            && !line_height.as_ref().is_some_and(DetectChanges::is_changed)
            && !text_color.as_ref().is_some_and(DetectChanges::is_changed)
            && !applied_text_color
                .as_ref()
                .is_some_and(DetectChanges::is_changed)
        {
            continue;
        }
        let Some(binding) = TypographyBinding::find(
            entity,
            &gate.custom_styles,
            &gate.typographies,
            &gate.defaults,
            &gate.parents,
            None,
        ) else {
            continue;
        };
        let (scope, effective) = nearest_theme_scope_ref(entity, &gate.scopes, &gate.parents)
            .map_or_else(
                || (None, transitional.as_ref().unwrap_or(&theme)),
                |(scope, theme)| (Some(scope), theme),
            );
        let known = localized_themes.iter().position(|(key, _)| *key == scope);
        let index = known.unwrap_or_else(|| {
            let localized = localized_theme_for_sync(effective, scheme_cache.as_deref_mut());
            localized_themes.push((scope, localized));
            localized_themes.len() - 1
        });
        let localized = &localized_themes[index].1;
        let resolved = resolve_typography(entity, binding, localized, &gate.patches, &gate.parents);
        // Slot colour (`TextStyle.color` → `TextColor`): only when
        // a layer sets one; never over a `ThemeTextColor` binding
        // (the colour sync owns that write path) or an explicit
        // host/widget colour ([`Md3TextColorExplicit`], or a
        // non-white `TextColor` without sync ownership; Bevy's
        // required default is `Color::WHITE`). Sync-written colours
        // carry [`Md3AppliedTextColor`] so every later theme/scope/
        // transition change rewrites them (WP-30-1/MAT-24), while a
        // host edit after the sync adopts [`Md3TextColorExplicit`].
        if !has_text_color_binding
            && !has_explicit_color
            && let (Some(text_color), Some(color)) = (text_color.as_mut(), resolved.patch.color)
        {
            if let Some(mut applied) = applied_text_color {
                if dimmed.shows_text(text_color, applied.0) {
                    if !dimmed.shows_text(text_color, color) {
                        text_color.0 = color;
                    }
                    if applied.0 != color {
                        applied.0 = color;
                    }
                } else {
                    commands
                        .entity(entity)
                        .remove::<Md3AppliedTextColor>()
                        .insert(Md3TextColorExplicit);
                }
            } else if text_color.0 == Color::WHITE {
                if text_color.0 != color {
                    text_color.0 = color;
                }
                commands.entity(entity).insert(Md3AppliedTextColor(color));
            }
        }
        apply_typography_geometry(
            entity,
            effective,
            &resolved,
            media_text_scale,
            font_registry.as_deref().filter(|_| font_override.is_none()),
            &gate.text_scale_clamps,
            &gate.text_scalers,
            &gate.media_components,
            &gate.parents,
            font,
            spacing,
            line_height,
            &mut commands,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ThemeTextScaleClamp, ThemeTypography, TypeScaleToken, TypeStyle,
        sync_theme_typography_system,
    };
    use crate::foundations::theme::Md3Theme;
    use bevy::app::{App, Update};
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::text::{FontSize, LetterSpacing, LineHeight, TextFont};

    /// App running only the gated typography sync on a default theme.
    fn gated_app() -> App {
        let mut app = App::new();
        app.insert_resource(Md3Theme::default())
            .add_systems(Update, sync_theme_typography_system);
        app
    }

    /// Runs four frames so spawn writes and their one echo pass settle.
    fn settle(app: &mut App) {
        for _ in 0..4 {
            app.update();
        }
    }

    /// Spawns a bound text node (white `TextColor`, 1.0 line height).
    fn spawn_bound_text(app: &mut App, parent: Option<Entity>, token: TypeScaleToken) -> Entity {
        use bevy::text::TextColor;
        let mut entity = app.world_mut().spawn((
            TextFont::default(),
            LetterSpacing::default(),
            LineHeight::RelativeToFont(1.0),
            TextColor::default(),
            ThemeTypography::new(token),
        ));
        if let Some(parent) = parent {
            entity.insert(ChildOf(parent));
        }
        entity.id()
    }

    fn font_px(app: &App, entity: Entity) -> Option<f32> {
        match app
            .world()
            .get::<TextFont>(entity)
            .map(|font| font.font_size)
        {
            Some(FontSize::Px(px)) => Some(px),
            _ => None,
        }
    }

    #[test]
    fn all_contains_fifteen_baseline_and_fifteen_emphasized_tokens() {
        assert_eq!(TypeScaleToken::ALL.len(), 30);
        assert_eq!(
            TypeScaleToken::ALL
                .iter()
                .filter(|token| token.is_baseline())
                .count(),
            15
        );
        assert_eq!(
            TypeScaleToken::ALL
                .iter()
                .filter(|token| token.is_emphasized())
                .count(),
            15
        );
    }

    #[test]
    fn display_large_matches_the_m3_baseline() {
        let style = TypeScaleToken::DisplayLarge.style();
        assert_eq!(style.size_sp, 57.0);
        assert_eq!(style.line_height_sp, 64.0);
        assert_eq!(style.tracking_sp, -0.25);
        assert_eq!(style.weight, 400);
    }

    #[test]
    fn label_small_matches_the_m3_baseline() {
        let style = TypeScaleToken::LabelSmall.style();
        assert_eq!(style.size_sp, 11.0);
        assert_eq!(style.line_height_sp, 16.0);
        assert_eq!(style.tracking_sp, 0.5);
        assert_eq!(style.weight, 500);
    }

    #[test]
    fn line_height_ratios_match_flutters_effective_text_heights() {
        // Flutter's generated M3 type scale expresses these as `height`
        // multipliers with `leadingDistribution: even`.
        for (token, ratio) in [
            (TypeScaleToken::DisplayLarge, 1.12),
            (TypeScaleToken::HeadlineMedium, 1.29),
            (TypeScaleToken::TitleLarge, 1.27),
            (TypeScaleToken::TitleMedium, 1.50),
            (TypeScaleToken::BodyMedium, 1.43),
            (TypeScaleToken::LabelSmall, 1.45),
        ] {
            let actual = token.style().line_height_ratio();
            assert!(
                (actual - ratio).abs() < 0.02,
                "{token:?}: {actual} vs {ratio}"
            );
        }
        // The ambient bodyMedium ratio is the one raw `Text` inherits.
        assert!((super::AMBIENT_LINE_HEIGHT_RATIO - 1.43).abs() < 0.01);
    }

    #[test]
    fn styles_expose_bevy_weight_and_tracking() {
        // `material_ui` 1.12 `TextTheme` styles: `titleMedium` is `w500` at
        // `letterSpacing: 0.15`, `bodyMedium` is `w400` at `0.25`. Flutter
        // scales only `fontSize` through the text scaler
        // (`text_style.dart:1424`); `letterSpacing` passes through
        // unscaled (`text_style.dart:1367`), so a scale of `2.0` leaves
        // the tracking values untouched.
        let title = TypeScaleToken::TitleMedium.style();
        assert_eq!(title.font_weight(), bevy::text::FontWeight(500));
        assert_eq!(title.letter_spacing(1.0), LetterSpacing::Px(0.15));
        assert_eq!(title.letter_spacing(2.0), LetterSpacing::Px(0.15));

        let body = TypeScaleToken::BodyMedium.style();
        assert_eq!(body.font_weight(), bevy::text::FontWeight(400));
        assert_eq!(body.letter_spacing(1.0), LetterSpacing::Px(0.25));
        assert_eq!(body.letter_spacing(2.0), LetterSpacing::Px(0.25));
    }

    #[test]
    fn style_builders_replace_one_field_and_sanitise() {
        // Flutter `TextStyle.copyWith` (`text_style.dart:877-919`) copies
        // every unset field; the `with_*` builders are the token-level
        // equivalent for the fields `TypeStyle` carries.
        let base = TypeScaleToken::BodyMedium.style();
        let custom = base
            .with_size_sp(20.0)
            .with_line_height_sp(28.0)
            .with_tracking_sp(-0.5)
            .with_weight(700);
        assert_eq!(custom.size_sp, 20.0);
        assert_eq!(custom.line_height_sp, 28.0);
        assert_eq!(custom.tracking_sp, -0.5);
        assert_eq!(custom.weight, 700);
        assert_eq!(custom.font_role, base.font_role);

        // `with_tracking` is the short alias of `with_tracking_sp`.
        assert_eq!(base.with_tracking(0.75), base.with_tracking_sp(0.75));

        // Sanitisation: non-positive sizes and non-finite tracking keep
        // the current values; the weight clamps to the 1..=1000 axis.
        assert_eq!(base.with_size_sp(0.0).size_sp, base.size_sp);
        assert_eq!(base.with_size_sp(f32::NAN).size_sp, base.size_sp);
        assert_eq!(
            base.with_line_height_sp(-4.0).line_height_sp,
            base.line_height_sp
        );
        assert_eq!(
            base.with_tracking_sp(f32::INFINITY).tracking_sp,
            base.tracking_sp
        );
        assert_eq!(base.with_weight(0).weight, 1);
        assert_eq!(base.with_weight(4_000).weight, 1_000);
    }

    #[test]
    fn style_lerp_interpolates_endpoints_midpoint_and_role_step() {
        // Flutter `TextStyle.lerp` (`text_style.dart:1289-1336`):
        // `fontSize`/`letterSpacing`/`height` interpolate linearly,
        // `fontWeight` lerps, and discrete fields such as `fontFamily`
        // flip at `t = 0.5` — here the `font_role` analogue.
        let from = TypeScaleToken::BodyMedium.style();
        let to = TypeScaleToken::TitleMediumEmphasized.style();
        assert_eq!(from.lerp(to, 0.0), from);
        assert_eq!(from.lerp(to, 1.0), to);
        assert_eq!(from.lerp(to, f32::NAN), from);

        let mid = from.lerp(to, 0.5);
        assert_eq!(mid.size_sp, 15.0);
        assert_eq!(mid.line_height_sp, 22.0);
        assert_eq!(mid.tracking_sp, 0.2);
        // Weight 400 -> 700 at the midpoint rounds to 550.
        assert_eq!(mid.weight, 550);
        assert_eq!(mid.font_role, to.font_role);
        assert_eq!(from.lerp(to, 0.25).font_role, from.font_role);

        // Brand -> plain flips at the midpoint as well.
        let display = TypeScaleToken::DisplayLarge.style();
        assert_eq!(display.lerp(from, 0.25).font_role, display.font_role);
        assert_eq!(display.lerp(from, 0.75).font_role, from.font_role);
    }

    #[test]
    fn text_scale_clamp_resolves_against_the_global_scale() {
        // Flutter `TextScaler.noScaling` (`text_scaler.dart:32`) and
        // `.clamp(minScaleFactor:, maxScaleFactor:)` (`:62-134`).
        assert_eq!(ThemeTextScaleClamp::no_scaling().resolve(2.0), 1.0);
        assert_eq!(
            ThemeTextScaleClamp::new(0.5, 1.0).resolve(2.0),
            1.0,
            "an enabled clamp narrows the global factor"
        );
        assert_eq!(ThemeTextScaleClamp::new(0.5, 3.0).resolve(2.0), 2.0);
        assert_eq!(ThemeTextScaleClamp::new(1.5, 3.0).resolve(1.0), 1.5);
        assert_eq!(
            ThemeTextScaleClamp::new(0.5, 3.0)
                .with_enabled(false)
                .resolve(2.0),
            1.0
        );
        // Direct field writes are repaired by `sanitized`.
        let repaired = ThemeTextScaleClamp {
            min: f32::NAN,
            max: 1.0,
            enabled: true,
        }
        .sanitized();
        assert_eq!(repaired, ThemeTextScaleClamp::new(0.5, 3.0));
        assert_eq!(
            ThemeTextScaleClamp::default(),
            ThemeTextScaleClamp::new(0.5, 3.0)
        );
    }

    #[test]
    fn emphasized_twins_keep_size_and_raise_weight() {
        for token in TypeScaleToken::ALL {
            if !token.is_emphasized() {
                continue;
            }
            let baseline = match token {
                TypeScaleToken::DisplayLargeEmphasized => TypeScaleToken::DisplayLarge,
                TypeScaleToken::DisplayMediumEmphasized => TypeScaleToken::DisplayMedium,
                TypeScaleToken::DisplaySmallEmphasized => TypeScaleToken::DisplaySmall,
                TypeScaleToken::HeadlineLargeEmphasized => TypeScaleToken::HeadlineLarge,
                TypeScaleToken::HeadlineMediumEmphasized => TypeScaleToken::HeadlineMedium,
                TypeScaleToken::HeadlineSmallEmphasized => TypeScaleToken::HeadlineSmall,
                TypeScaleToken::TitleLargeEmphasized => TypeScaleToken::TitleLarge,
                TypeScaleToken::TitleMediumEmphasized => TypeScaleToken::TitleMedium,
                TypeScaleToken::TitleSmallEmphasized => TypeScaleToken::TitleSmall,
                TypeScaleToken::BodyLargeEmphasized => TypeScaleToken::BodyLarge,
                TypeScaleToken::BodyMediumEmphasized => TypeScaleToken::BodyMedium,
                TypeScaleToken::BodySmallEmphasized => TypeScaleToken::BodySmall,
                TypeScaleToken::LabelLargeEmphasized => TypeScaleToken::LabelLarge,
                TypeScaleToken::LabelMediumEmphasized => TypeScaleToken::LabelMedium,
                TypeScaleToken::LabelSmallEmphasized => TypeScaleToken::LabelSmall,
                _ => continue,
            };
            let emphasized = token.style();
            let plain = baseline.style();
            assert_eq!(emphasized.size_sp, plain.size_sp);
            assert_eq!(emphasized.line_height_sp, plain.line_height_sp);
            assert!(emphasized.weight > plain.weight);
        }
    }

    #[test]
    fn default_style_is_body_medium() {
        assert_eq!(TypeStyle::default(), TypeScaleToken::BodyMedium.style());
    }

    #[test]
    fn text_scaler_ancestor_governs_the_sync_factor() {
        use super::{ThemeTypography, TypeScaleToken, sync_theme_typography_system};
        use crate::foundations::theme::Md3Theme;
        use bevy::app::{App, Update};
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::text::{FontSize, LetterSpacing, LineHeight, TextFont};
        use bevy_ui_foundation::TextScaler;

        let mut theme = Md3Theme::default();
        theme.set_text_scale(2.0);
        let mut app = App::new();
        app.insert_resource(theme)
            .add_systems(Update, sync_theme_typography_system);

        let spawn_text =
            |app: &mut bevy::ecs::world::World, parent: Option<Entity>, token: TypeScaleToken| {
                let mut entity = app.spawn((
                    TextFont::default(),
                    LetterSpacing::default(),
                    LineHeight::RelativeToFont(1.0),
                    ThemeTypography::new(token),
                ));
                if let Some(parent) = parent {
                    entity.insert(ChildOf(parent));
                }
                entity.id()
            };

        // No ancestor scaler: the global 2.0 applies to BodyMedium (14sp).
        let plain = spawn_text(app.world_mut(), None, TypeScaleToken::BodyMedium);
        // `TextScaler.noScaling` ancestor (`text_scaler.dart:32`) holds
        // the base size despite the global 2.0.
        let no_scaling_parent = app.world_mut().spawn(TextScaler::no_scaling()).id();
        let held = spawn_text(
            app.world_mut(),
            Some(no_scaling_parent),
            TypeScaleToken::BodyMedium,
        );
        // A 1.3-clamped label ancestor (`navigation_bar.dart:31`) caps
        // LabelMedium (12sp) at 1.3x instead of the global 2.0.
        let clamped_parent = app.world_mut().spawn(TextScaler::clamped_max(1.3)).id();
        let label = spawn_text(
            app.world_mut(),
            Some(clamped_parent),
            TypeScaleToken::LabelMedium,
        );
        // A linear ancestor *replaces* the global factor instead of
        // multiplying it (Flutter `MediaQuery` nesting,
        // `text_scaler.dart:20-45`): BodyMedium under `Linear(3.0)`
        // renders at 3x despite the theme's global 2.0, never at 6x.
        let linear_parent = app.world_mut().spawn(TextScaler::linear(3.0)).id();
        let replaced = spawn_text(
            app.world_mut(),
            Some(linear_parent),
            TypeScaleToken::BodyMedium,
        );

        app.update();

        let font_size = |app: &App, entity: Entity| match app
            .world()
            .get::<TextFont>(entity)
            .map(|font| font.font_size)
        {
            Some(FontSize::Px(px)) => px,
            _ => f32::NAN,
        };
        assert_eq!(font_size(&app, plain), 28.0);
        assert_eq!(font_size(&app, held), 14.0);
        assert_eq!(font_size(&app, label), 12.0 * 1.3);
        assert_eq!(font_size(&app, replaced), 42.0);

        // Line height is the style ratio (20/14), decoupled from pixels;
        // tracking stays unscaled (0.25sp at every factor).
        let world = app.world();
        assert_eq!(
            world.get::<LineHeight>(plain),
            Some(&LineHeight::RelativeToFont(20.0 / 14.0))
        );
        assert_eq!(
            world.get::<LetterSpacing>(plain),
            Some(&LetterSpacing::Px(0.25))
        );
    }

    #[test]
    fn media_query_scaler_governs_the_global_factor_over_the_theme() {
        // WP-7/A12: with the foundation media-query resource present
        // its `text_scaler` (Flutter `MediaQueryData.textScaler`,
        // `media_query.dart:222`) is the global factor — the theme
        // factor (here `1.0`) no longer drives typography. Without
        // the resource the theme factor remains the fallback (the
        // sibling test above covers that path). Ancestor scalers
        // resolve against the media global exactly as they did
        // against the theme global.
        use super::{ThemeTypography, TypeScaleToken, sync_theme_typography_system};
        use crate::foundations::theme::Md3Theme;
        use bevy::app::{App, Update};
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::text::{FontSize, LetterSpacing, LineHeight, TextFont};
        use bevy_ui_foundation::{MediaQueryData, TextScaler};

        let media = MediaQueryData::default().with_text_scaler(TextScaler::linear(2.0));
        let mut app = App::new();
        app.insert_resource(Md3Theme::default())
            .insert_resource(media)
            .add_systems(Update, sync_theme_typography_system);

        let spawn_text =
            |app: &mut bevy::ecs::world::World, parent: Option<Entity>, token: TypeScaleToken| {
                let mut entity = app.spawn((
                    TextFont::default(),
                    LetterSpacing::default(),
                    LineHeight::RelativeToFont(1.0),
                    ThemeTypography::new(token),
                ));
                if let Some(parent) = parent {
                    entity.insert(ChildOf(parent));
                }
                entity.id()
            };

        // No ancestor scaler: the media-query global 2.0 applies to
        // BodyMedium (14sp → 28px) despite the theme's 1.0.
        let plain = spawn_text(app.world_mut(), None, TypeScaleToken::BodyMedium);
        // A 1.3-clamped ancestor caps the media global at 1.3
        // instead of the theme global (label 12sp → 15.6px).
        let clamped_parent = app.world_mut().spawn(TextScaler::clamped_max(1.3)).id();
        let label = spawn_text(
            app.world_mut(),
            Some(clamped_parent),
            TypeScaleToken::LabelMedium,
        );
        // `NoScaling` ignores the media global entirely.
        let held_parent = app.world_mut().spawn(TextScaler::no_scaling()).id();
        let held = spawn_text(
            app.world_mut(),
            Some(held_parent),
            TypeScaleToken::BodyMedium,
        );

        app.update();

        let font_size = |app: &App, entity: Entity| match app
            .world()
            .get::<TextFont>(entity)
            .map(|font| font.font_size)
        {
            Some(FontSize::Px(px)) => px,
            _ => f32::NAN,
        };
        assert_eq!(font_size(&app, plain), 28.0);
        assert_eq!(font_size(&app, label), 12.0 * 1.3);
        assert_eq!(font_size(&app, held), 14.0);
    }

    #[test]
    fn scaler_and_md3_clamp_compose_in_sync() {
        // WP-7/F10 acceptance: global 2.0 + foundation `Linear(3.0)`
        // scaler + Md3 clamp 1.3 ⇒ 1.3 (`withClampedTextScaling`,
        // `text_scaler.dart:62-134`). The clamp wraps the scaler
        // result instead of being suppressed by it.
        use super::{
            ThemeTextScaleClamp, ThemeTypography, TypeScaleToken, sync_theme_typography_system,
        };
        use crate::foundations::theme::Md3Theme;
        use bevy::app::{App, Update};
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::text::{FontSize, LetterSpacing, LineHeight, TextFont};
        use bevy_ui_foundation::TextScaler;

        let mut theme = Md3Theme::default();
        theme.set_text_scale(2.0);
        let mut app = App::new();
        app.insert_resource(theme)
            .add_systems(Update, sync_theme_typography_system);

        let parent = app
            .world_mut()
            .spawn((TextScaler::linear(3.0), ThemeTextScaleClamp::new(0.5, 1.3)))
            .id();
        let text = app
            .world_mut()
            .spawn((
                TextFont::default(),
                LetterSpacing::default(),
                LineHeight::RelativeToFont(1.0),
                ThemeTypography::new(TypeScaleToken::BodyMedium),
                ChildOf(parent),
            ))
            .id();
        let held_parent = app
            .world_mut()
            .spawn((TextScaler::linear(3.0), ThemeTextScaleClamp::no_scaling()))
            .id();
        let held = app
            .world_mut()
            .spawn((
                TextFont::default(),
                LetterSpacing::default(),
                LineHeight::RelativeToFont(1.0),
                ThemeTypography::new(TypeScaleToken::BodyMedium),
                ChildOf(held_parent),
            ))
            .id();

        app.update();

        let font_size = |entity| match app.world().get::<TextFont>(entity) {
            Some(TextFont {
                font_size: FontSize::Px(px),
                ..
            }) => *px,
            _ => f32::NAN,
        };
        assert_eq!(font_size(text), 14.0 * 1.3);
        assert_eq!(font_size(held), 14.0);
    }

    #[test]
    fn text_theme_slot_and_ancestor_patch_layer_fieldwise() {
        // WP-7/F08 + MAT-12: token → theme slot (size 20 only) →
        // ancestor patch (tracking 1.0 only) keeps token weight 400;
        // the legacy complete style still wins over both wholesale.
        use super::{
            ThemeTypography, ThemeTypographyStyle, TypeScaleToken, sync_theme_typography_system,
        };
        use crate::foundations::text_theme::{
            Md3TextTheme, PartialTypeStyle, ThemeTypographyPatch,
        };
        use crate::foundations::theme::Md3Theme;
        use bevy::app::{App, Update};
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::text::{FontSize, FontWeight, LetterSpacing, LineHeight, TextFont};

        let theme = Md3Theme::default().with_text_theme(
            Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_size_sp(20.0)),
        );
        let mut app = App::new();
        app.insert_resource(theme)
            .add_systems(Update, sync_theme_typography_system);

        let patch_root = app
            .world_mut()
            .spawn(ThemeTypographyPatch::new(
                PartialTypeStyle::new().with_tracking_sp(1.0),
            ))
            .id();
        let patched = app
            .world_mut()
            .spawn((
                TextFont::default(),
                LetterSpacing::default(),
                LineHeight::RelativeToFont(1.0),
                ThemeTypography::new(TypeScaleToken::BodyMedium),
                ChildOf(patch_root),
            ))
            .id();

        let legacy_root = app.world_mut().spawn(ChildOf(patch_root)).id();
        app.world_mut()
            .entity_mut(legacy_root)
            .insert(ThemeTypographyStyle::new(
                TypeScaleToken::TitleMedium
                    .style()
                    .with_size_sp(22.0)
                    .with_tracking_sp(0.3),
            ));
        let legacy_text = app
            .world_mut()
            .spawn((
                TextFont::default(),
                LetterSpacing::default(),
                LineHeight::RelativeToFont(1.0),
                ChildOf(legacy_root),
            ))
            .id();

        app.update();

        let world = app.world();
        let patched_font = world.get::<TextFont>(patched);
        assert_eq!(
            patched_font.map(|font| font.font_size),
            Some(FontSize::Px(20.0))
        );
        assert_eq!(patched_font.map(|font| font.weight), Some(FontWeight(400)));
        assert_eq!(
            world.get::<LetterSpacing>(patched),
            Some(&LetterSpacing::Px(1.0))
        );
        let legacy_font = world.get::<TextFont>(legacy_text);
        assert_eq!(
            legacy_font.map(|font| font.font_size),
            Some(FontSize::Px(22.0))
        );
        assert_eq!(
            world.get::<LetterSpacing>(legacy_text),
            Some(&LetterSpacing::Px(0.3))
        );
    }

    #[test]
    fn font_family_chain_skips_missing_names_in_sync() {
        // WP-7/F09 acceptance: theme `fontFamily` names a missing
        // family, the fallback list supplies Roboto — the sync must
        // skip "Missing" and land on the Roboto handle, not the
        // plain-role handle.
        use super::{ThemeTypography, TypeScaleToken, sync_theme_typography_system};
        use crate::core::assets::{Md3FontFamily, Md3FontRegistry};
        use crate::foundations::theme::Md3Theme;
        use bevy::app::{App, Update};
        use bevy::asset::Assets;
        use bevy::prelude::Font;
        use bevy::text::{FontSource, LetterSpacing, LineHeight, TextFont};

        let mut fonts = Assets::<Font>::default();
        let roboto = fonts.add(Font::from_bytes(Vec::new()));
        let plain_role = fonts.add(Font::from_bytes(Vec::new()));
        let registry = Md3FontRegistry::new()
            .with_plain(
                Md3FontFamily::new()
                    .with_family_name("Plain Role")
                    .with_regular(plain_role.clone()),
            )
            .with_named_family(
                Md3FontFamily::new()
                    .with_family_name("Roboto")
                    .with_regular(roboto.clone()),
            );
        let theme = Md3Theme::default()
            .with_font_family("Missing")
            .with_font_family_fallback(vec!["Roboto".to_owned()]);
        let mut app = App::new();
        app.insert_resource(theme)
            .insert_resource(registry)
            .add_systems(Update, sync_theme_typography_system);
        let text = app
            .world_mut()
            .spawn((
                TextFont::default(),
                LetterSpacing::default(),
                LineHeight::RelativeToFont(1.0),
                ThemeTypography::new(TypeScaleToken::BodyMedium),
            ))
            .id();

        app.update();

        assert_eq!(
            app.world()
                .get::<TextFont>(text)
                .map(|font| font.font.clone()),
            Some(FontSource::Handle(roboto))
        );
        assert_ne!(
            app.world()
                .get::<TextFont>(text)
                .map(|font| font.font.clone()),
            Some(FontSource::Handle(plain_role))
        );
    }

    #[test]
    fn nearest_media_query_scaler_shadows_the_resource_in_typography() {
        // ADAPT-01: the global factor comes from the nearest hosted
        // media query (Flutter `MediaQuery.of(context).textScaler`),
        // so a pane scaler (2.0) wins over the resource (1.5) inside
        // the pane; BodyMedium is 14sp either way.
        use super::{ThemeTypography, TypeScaleToken, sync_theme_typography_system};
        use crate::foundations::theme::Md3Theme;
        use bevy::app::{App, Update};
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::text::{FontSize, LetterSpacing, LineHeight, TextFont};
        use bevy_ui_foundation::{MediaQueryData, MediaQueryDataComponent, TextScaler};

        let mut app = App::new();
        app.insert_resource(Md3Theme::default())
            .insert_resource(MediaQueryData::default().with_text_scaler(TextScaler::linear(1.5)))
            .add_systems(Update, sync_theme_typography_system);
        let pane = app
            .world_mut()
            .spawn(MediaQueryDataComponent(
                MediaQueryData::default().with_text_scaler(TextScaler::linear(2.0)),
            ))
            .id();
        let text = |app: &mut App, parent: Option<Entity>| {
            let mut entity = app.world_mut().spawn((
                TextFont::default(),
                LetterSpacing::default(),
                LineHeight::RelativeToFont(1.0),
                ThemeTypography::new(TypeScaleToken::BodyMedium),
            ));
            if let Some(parent) = parent {
                entity.insert(ChildOf(parent));
            }
            entity.id()
        };
        let pane_text = text(&mut app, Some(pane));
        let orphan_text = text(&mut app, None);
        app.update();
        let size_of = |app: &App, entity: Entity| {
            app.world()
                .get::<TextFont>(entity)
                .map(|font| font.font_size)
        };
        assert_eq!(size_of(&app, pane_text), Some(FontSize::Px(28.0)));
        assert_eq!(size_of(&app, orphan_text), Some(FontSize::Px(21.0)));
    }

    #[test]
    fn italic_patch_and_ambient_default_reach_unbound_text() {
        // WP-7/M8 + MAT-12: an italic patch writes `TextFont.style`;
        // an opt-in `Md3DefaultTextStyle` ancestor makes unbound
        // text resolve through BodyMedium (size 18 from the patch,
        // token weight/tracking inherited), while text outside the
        // ambient subtree stays untouched.
        use super::{ThemeTypography, TypeScaleToken, sync_theme_typography_system};
        use crate::foundations::text_theme::{
            Md3DefaultTextStyle, PartialTypeStyle, ThemeTypographyPatch,
        };
        use crate::foundations::theme::Md3Theme;
        use bevy::app::{App, Update};
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::text::{FontSize, FontStyle, FontWeight, LetterSpacing, LineHeight, TextFont};

        let mut app = App::new();
        app.insert_resource(Md3Theme::default())
            .add_systems(Update, sync_theme_typography_system);

        let italic_root = app
            .world_mut()
            .spawn(ThemeTypographyPatch::new(
                PartialTypeStyle::new().with_italic(true),
            ))
            .id();
        let italic_text = app
            .world_mut()
            .spawn((
                TextFont::default(),
                LetterSpacing::default(),
                LineHeight::RelativeToFont(1.0),
                ThemeTypography::new(TypeScaleToken::BodyMedium),
                ChildOf(italic_root),
            ))
            .id();

        let ambient_root = app
            .world_mut()
            .spawn(Md3DefaultTextStyle::new(
                PartialTypeStyle::new().with_size_sp(18.0),
            ))
            .id();
        let ambient_text = app
            .world_mut()
            .spawn((
                TextFont::default(),
                LetterSpacing::default(),
                LineHeight::RelativeToFont(1.0),
                ChildOf(ambient_root),
            ))
            .id();
        let plain_text = app
            .world_mut()
            .spawn((
                TextFont::default(),
                LetterSpacing::default(),
                LineHeight::RelativeToFont(1.0),
            ))
            .id();

        app.update();

        let world = app.world();
        assert_eq!(
            world.get::<TextFont>(italic_text).map(|font| font.style),
            Some(FontStyle::Italic)
        );
        assert_eq!(
            world
                .get::<TextFont>(italic_text)
                .map(|font| font.font_size),
            Some(FontSize::Px(14.0))
        );
        assert_eq!(
            world
                .get::<TextFont>(ambient_text)
                .map(|font| font.font_size),
            Some(FontSize::Px(18.0))
        );
        assert_eq!(
            world.get::<TextFont>(ambient_text).map(|font| font.weight),
            Some(FontWeight(400))
        );
        assert_eq!(
            world.get::<LetterSpacing>(ambient_text),
            Some(&LetterSpacing::Px(0.25))
        );
        assert_ne!(
            world.get::<TextFont>(plain_text).map(|font| font.font_size),
            Some(FontSize::Px(18.0)),
            "unbound text outside an ambient subtree stays untouched"
        );
    }

    // Issue #251: the sync must not re-resolve settled texts on idle
    // frames, and must re-resolve in the same frame any single input
    // changes. The idle proof corrupts the painted components through
    // `bypass_change_detection`: a re-resolution would overwrite the
    // corruption, so its survival counts the skipped work exactly
    // (the ungated pass fails this), and the change ticks prove no
    // component was marked on idle frames either.

    #[test]
    fn idle_frames_do_not_reresolve_settled_texts() {
        use bevy::ecs::change_detection::{DetectChangesMut, Tick};
        use bevy::text::TextColor;

        let mut app = gated_app();
        let root = app
            .world_mut()
            .spawn(ThemeTypography::new(TypeScaleToken::BodyMedium))
            .id();
        let texts: Vec<Entity> = (0..3)
            .map(|_| {
                app.world_mut()
                    .spawn((
                        TextFont::default(),
                        LetterSpacing::default(),
                        LineHeight::RelativeToFont(1.0),
                        TextColor::default(),
                        ChildOf(root),
                    ))
                    .id()
            })
            .collect();
        settle(&mut app);
        assert_eq!(font_px(&app, texts[0]), Some(14.0));

        let ticks = |app: &App, entity: Entity| {
            let entity = app.world().entity(entity);
            (
                entity.get_change_ticks::<TextFont>(),
                entity.get_change_ticks::<LetterSpacing>(),
                entity.get_change_ticks::<LineHeight>(),
                entity.get_change_ticks::<TextColor>(),
            )
        };
        let tick_of = |ticks: Option<bevy::ecs::change_detection::ComponentTicks>| {
            ticks.map(|ticks| ticks.changed)
        };
        let settled: Vec<(Option<Tick>, Option<Tick>, Option<Tick>, Option<Tick>)> = texts
            .iter()
            .map(|&entity| {
                let (font, spacing, line, color) = ticks(&app, entity);
                (
                    tick_of(font),
                    tick_of(spacing),
                    tick_of(line),
                    tick_of(color),
                )
            })
            .collect();

        // Corrupt every painted component without marking it changed:
        // any re-resolution on the next frames would restore it.
        for &entity in &texts {
            if let Some(mut font) = app.world_mut().get_mut::<TextFont>(entity) {
                font.bypass_change_detection().font_size = FontSize::Px(999.0);
            }
            if let Some(mut spacing) = app.world_mut().get_mut::<LetterSpacing>(entity) {
                *spacing.bypass_change_detection() = LetterSpacing::Px(9.0);
            }
            if let Some(mut line) = app.world_mut().get_mut::<LineHeight>(entity) {
                *line.bypass_change_detection() = LineHeight::RelativeToFont(9.0);
            }
        }
        for _ in 0..3 {
            app.update();
        }
        for (index, &entity) in texts.iter().enumerate() {
            assert_eq!(
                font_px(&app, entity),
                Some(999.0),
                "idle frame re-resolved text {index}"
            );
            let (font, spacing, line, color) = ticks(&app, entity);
            assert_eq!(
                (
                    tick_of(font),
                    tick_of(spacing),
                    tick_of(line),
                    tick_of(color)
                ),
                settled[index],
                "idle frame marked text {index} changed"
            );
        }

        // A newly spawned text still resolves on its first frame.
        let fresh = spawn_bound_text(&mut app, Some(root), TypeScaleToken::DisplayLarge);
        app.update();
        assert_eq!(font_px(&app, fresh), Some(57.0));
    }

    #[test]
    fn external_writes_to_painted_components_reresolve() {
        let mut app = gated_app();
        let text = spawn_bound_text(&mut app, None, TypeScaleToken::BodyMedium);
        settle(&mut app);

        if let Some(mut font) = app.world_mut().get_mut::<TextFont>(text) {
            font.font_size = FontSize::Px(99.0);
        }
        app.update();
        assert_eq!(font_px(&app, text), Some(14.0));

        if let Some(mut spacing) = app.world_mut().get_mut::<LetterSpacing>(text) {
            *spacing = LetterSpacing::Px(9.0);
        }
        app.update();
        assert_eq!(
            app.world().get::<LetterSpacing>(text),
            Some(&LetterSpacing::Px(0.25))
        );

        if let Some(mut line) = app.world_mut().get_mut::<LineHeight>(text) {
            *line = LineHeight::RelativeToFont(9.0);
        }
        app.update();
        assert_eq!(
            app.world().get::<LineHeight>(text),
            Some(&LineHeight::RelativeToFont(20.0 / 14.0))
        );
    }

    #[test]
    fn binding_change_insertion_and_removal_reresolve() {
        let mut app = gated_app();
        let outer = app
            .world_mut()
            .spawn(ThemeTypography::new(TypeScaleToken::DisplayLarge))
            .id();
        let mid = app
            .world_mut()
            .spawn((
                ThemeTypography::new(TypeScaleToken::BodyMedium),
                ChildOf(outer),
            ))
            .id();
        let text = spawn_bound_text(&mut app, Some(mid), TypeScaleToken::BodyMedium);
        // The text's own binding is nearest; drop it so the ancestors drive.
        app.world_mut().entity_mut(text).remove::<ThemeTypography>();
        settle(&mut app);
        assert_eq!(font_px(&app, text), Some(14.0), "nearest mid binding");

        app.world_mut().entity_mut(mid).remove::<ThemeTypography>();
        app.update();
        assert_eq!(font_px(&app, text), Some(57.0), "outer after removal");

        app.world_mut()
            .entity_mut(mid)
            .insert(ThemeTypography::new(TypeScaleToken::TitleLarge));
        app.update();
        assert_eq!(font_px(&app, text), Some(22.0), "mid after reinsertion");

        app.world_mut()
            .entity_mut(text)
            .insert(ThemeTypography::new(TypeScaleToken::DisplaySmall));
        app.update();
        assert_eq!(font_px(&app, text), Some(36.0), "self binding change");
    }

    #[test]
    fn custom_style_change_and_removal_reresolve() {
        use super::ThemeTypographyStyle;
        let mut app = gated_app();
        let root = app.world_mut().spawn_empty().id();
        let text = spawn_bound_text(&mut app, Some(root), TypeScaleToken::BodyMedium);
        app.world_mut()
            .entity_mut(root)
            .insert(ThemeTypographyStyle::new(
                TypeScaleToken::BodyMedium.style().with_size_sp(20.0),
            ));
        settle(&mut app);
        assert_eq!(font_px(&app, text), Some(20.0));

        if let Some(mut style) = app.world_mut().get_mut::<ThemeTypographyStyle>(root) {
            style.0 = TypeScaleToken::BodyMedium.style().with_size_sp(26.0);
        }
        app.update();
        assert_eq!(font_px(&app, text), Some(26.0), "custom style changed");

        app.world_mut()
            .entity_mut(root)
            .remove::<ThemeTypographyStyle>();
        app.update();
        assert_eq!(font_px(&app, text), Some(14.0), "token after removal");
    }

    #[test]
    fn default_text_style_change_and_removal_reresolve() {
        use crate::foundations::text_theme::{Md3DefaultTextStyle, PartialTypeStyle};
        let mut app = gated_app();
        let outer = app
            .world_mut()
            .spawn(Md3DefaultTextStyle::new(
                PartialTypeStyle::new().with_size_sp(18.0),
            ))
            .id();
        let mid = app
            .world_mut()
            .spawn((
                Md3DefaultTextStyle::new(PartialTypeStyle::new().with_size_sp(22.0)),
                ChildOf(outer),
            ))
            .id();
        let text = app
            .world_mut()
            .spawn((
                TextFont::default(),
                LetterSpacing::default(),
                LineHeight::RelativeToFont(1.0),
                ChildOf(mid),
            ))
            .id();
        settle(&mut app);
        assert_eq!(font_px(&app, text), Some(22.0), "nearest default");

        app.world_mut()
            .entity_mut(mid)
            .remove::<Md3DefaultTextStyle>();
        app.update();
        assert_eq!(
            font_px(&app, text),
            Some(18.0),
            "outer default after removal"
        );

        if let Some(mut style) = app.world_mut().get_mut::<Md3DefaultTextStyle>(outer) {
            style.0 = PartialTypeStyle::new().with_size_sp(24.0);
        }
        app.update();
        assert_eq!(font_px(&app, text), Some(24.0), "outer default changed");
    }

    #[test]
    fn patch_change_and_removal_reresolve() {
        use crate::foundations::text_theme::{PartialTypeStyle, ThemeTypographyPatch};
        let mut app = gated_app();
        let root = app
            .world_mut()
            .spawn(ThemeTypographyPatch::new(
                PartialTypeStyle::new().with_tracking_sp(1.0),
            ))
            .id();
        let text = spawn_bound_text(&mut app, Some(root), TypeScaleToken::BodyMedium);
        settle(&mut app);
        assert_eq!(
            app.world().get::<LetterSpacing>(text),
            Some(&LetterSpacing::Px(1.0))
        );

        if let Some(mut patch) = app.world_mut().get_mut::<ThemeTypographyPatch>(root) {
            *patch = ThemeTypographyPatch::new(PartialTypeStyle::new().with_tracking_sp(2.0));
        }
        app.update();
        assert_eq!(
            app.world().get::<LetterSpacing>(text),
            Some(&LetterSpacing::Px(2.0)),
            "patch changed"
        );

        app.world_mut()
            .entity_mut(root)
            .remove::<ThemeTypographyPatch>();
        app.update();
        assert_eq!(
            app.world().get::<LetterSpacing>(text),
            Some(&LetterSpacing::Px(0.25)),
            "token tracking after patch removal"
        );
    }

    #[test]
    fn theme_scope_add_change_and_removal_reresolve() {
        use crate::foundations::text_theme::{Md3TextTheme, PartialTypeStyle};
        use crate::foundations::theme_scope::ThemeScope;
        let scoped = |size: f32| {
            ThemeScope::new(Md3Theme::default().with_text_theme(
                Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_size_sp(size)),
            ))
        };
        let mut app = gated_app();
        let root = app.world_mut().spawn_empty().id();
        let text = spawn_bound_text(&mut app, Some(root), TypeScaleToken::BodyMedium);
        settle(&mut app);
        assert_eq!(font_px(&app, text), Some(14.0));

        app.world_mut().entity_mut(root).insert(scoped(20.0));
        app.update();
        assert_eq!(font_px(&app, text), Some(20.0), "scope added");

        if let Some(mut scope) = app.world_mut().get_mut::<ThemeScope>(root) {
            scope.set_theme(scoped(26.0).0);
        }
        app.update();
        assert_eq!(font_px(&app, text), Some(26.0), "scope changed");

        app.world_mut().entity_mut(root).remove::<ThemeScope>();
        app.update();
        assert_eq!(
            font_px(&app, text),
            Some(14.0),
            "global after scope removal"
        );
    }

    #[test]
    fn global_theme_scale_change_reresolves() {
        let mut app = gated_app();
        let text = spawn_bound_text(&mut app, None, TypeScaleToken::BodyMedium);
        settle(&mut app);
        assert_eq!(font_px(&app, text), Some(14.0));

        app.world_mut()
            .resource_mut::<Md3Theme>()
            .set_text_scale(2.0);
        app.update();
        assert_eq!(font_px(&app, text), Some(28.0), "theme scale changed");

        app.world_mut()
            .resource_mut::<Md3Theme>()
            .set_text_scale(1.0);
        app.update();
        assert_eq!(font_px(&app, text), Some(14.0), "theme scale restored");
    }

    #[test]
    fn locale_change_reresolves_localized_geometry() {
        use crate::foundations::text_theme::{Md3TextTheme, Md3Typography, PartialTypeStyle};
        use crate::foundations::typography_aggregate::Md3TargetPlatform;
        use bevy_ui_foundation::date::Locale;

        let typography = Md3Typography::material_2021_for(Md3TargetPlatform::Android, None)
            .with_dense(
                Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_size_sp(30.0)),
            );
        let theme = Md3Theme::default()
            .with_typography(typography)
            .with_locale(Locale::parse("zh-Hans").unwrap_or_default());
        let mut app = App::new();
        app.insert_resource(theme)
            .add_systems(Update, sync_theme_typography_system);
        let text = spawn_bound_text(&mut app, None, TypeScaleToken::BodyMedium);
        settle(&mut app);
        assert_eq!(font_px(&app, text), Some(30.0), "dense zh geometry");

        app.world_mut()
            .resource_mut::<Md3Theme>()
            .set_locale(Locale::parse("en-US").unwrap_or_default());
        app.update();
        assert_eq!(
            font_px(&app, text),
            Some(14.0),
            "english geometry after locale"
        );
    }

    #[test]
    fn transitional_theme_publish_change_clear_and_removal_reresolve() {
        use crate::foundations::theme_transition::Md3TransitionalTheme;
        let scaled = |scale: f32| {
            let mut theme = Md3Theme::default();
            theme.set_text_scale(scale);
            theme
        };
        let mut app = gated_app();
        let text = spawn_bound_text(&mut app, None, TypeScaleToken::BodyMedium);
        settle(&mut app);
        assert_eq!(font_px(&app, text), Some(14.0));

        app.insert_resource(Md3TransitionalTheme::new(scaled(2.0)));
        app.update();
        assert_eq!(font_px(&app, text), Some(28.0), "transitional published");

        app.world_mut()
            .resource_mut::<Md3TransitionalTheme>()
            .set(scaled(3.0));
        app.update();
        assert_eq!(font_px(&app, text), Some(42.0), "transitional changed");

        app.world_mut()
            .resource_mut::<Md3TransitionalTheme>()
            .clear();
        app.update();
        assert_eq!(font_px(&app, text), Some(14.0), "transitional cleared");

        app.world_mut()
            .insert_resource(Md3TransitionalTheme::new(scaled(2.0)));
        settle(&mut app);
        assert_eq!(font_px(&app, text), Some(28.0), "transitional republished");

        app.world_mut().remove_resource::<Md3TransitionalTheme>();
        app.update();
        assert_eq!(
            font_px(&app, text),
            Some(14.0),
            "transitional resource removed"
        );
    }

    #[test]
    fn media_query_resource_insert_change_and_removal_reresolve() {
        use bevy_ui_foundation::{MediaQueryData, TextScaler};
        let mut app = gated_app();
        let text = spawn_bound_text(&mut app, None, TypeScaleToken::BodyMedium);
        settle(&mut app);
        assert_eq!(font_px(&app, text), Some(14.0), "theme fallback");

        app.world_mut()
            .insert_resource(MediaQueryData::default().with_text_scaler(TextScaler::linear(2.0)));
        app.update();
        assert_eq!(font_px(&app, text), Some(28.0), "media resource inserted");

        app.world_mut().resource_mut::<MediaQueryData>().text_scaler = TextScaler::linear(3.0);
        app.update();
        assert_eq!(font_px(&app, text), Some(42.0), "media resource changed");

        app.world_mut().remove_resource::<MediaQueryData>();
        app.update();
        assert_eq!(
            font_px(&app, text),
            Some(14.0),
            "theme fallback after media removal"
        );
    }

    #[test]
    fn media_query_component_change_and_removal_reresolve() {
        use bevy_ui_foundation::{MediaQueryData, MediaQueryDataComponent, TextScaler};
        let mut app = gated_app();
        let root = app
            .world_mut()
            .spawn(MediaQueryDataComponent(
                MediaQueryData::default().with_text_scaler(TextScaler::linear(2.0)),
            ))
            .id();
        let text = spawn_bound_text(&mut app, Some(root), TypeScaleToken::BodyMedium);
        settle(&mut app);
        assert_eq!(font_px(&app, text), Some(28.0));

        if let Some(mut media) = app.world_mut().get_mut::<MediaQueryDataComponent>(root) {
            media.0.text_scaler = TextScaler::linear(3.0);
        }
        app.update();
        assert_eq!(font_px(&app, text), Some(42.0), "media component changed");

        app.world_mut()
            .entity_mut(root)
            .remove::<MediaQueryDataComponent>();
        app.update();
        assert_eq!(font_px(&app, text), Some(14.0), "fallback after removal");
    }

    #[test]
    fn text_scaler_ancestor_change_and_removal_reresolve() {
        use bevy_ui_foundation::TextScaler;
        let mut app = gated_app();
        let root = app.world_mut().spawn(TextScaler::linear(2.0)).id();
        let text = spawn_bound_text(&mut app, Some(root), TypeScaleToken::BodyMedium);
        settle(&mut app);
        assert_eq!(font_px(&app, text), Some(28.0));

        if let Some(mut scaler) = app.world_mut().get_mut::<TextScaler>(root) {
            *scaler = TextScaler::linear(3.0);
        }
        app.update();
        assert_eq!(font_px(&app, text), Some(42.0), "scaler changed");

        app.world_mut().entity_mut(root).remove::<TextScaler>();
        app.update();
        assert_eq!(
            font_px(&app, text),
            Some(14.0),
            "global after scaler removal"
        );
    }

    #[test]
    fn text_scale_clamp_change_and_removal_reresolve() {
        let mut app = gated_app();
        app.world_mut()
            .resource_mut::<Md3Theme>()
            .set_text_scale(2.0);
        let root = app
            .world_mut()
            .spawn(ThemeTextScaleClamp::new(0.5, 1.3))
            .id();
        let text = spawn_bound_text(&mut app, Some(root), TypeScaleToken::BodyMedium);
        settle(&mut app);
        assert_eq!(font_px(&app, text), Some(14.0 * 1.3));

        if let Some(mut clamp) = app.world_mut().get_mut::<ThemeTextScaleClamp>(root) {
            clamp.max = 1.5;
        }
        app.update();
        assert_eq!(font_px(&app, text), Some(14.0 * 1.5), "clamp changed");

        app.world_mut()
            .entity_mut(root)
            .remove::<ThemeTextScaleClamp>();
        app.update();
        assert_eq!(
            font_px(&app, text),
            Some(28.0),
            "global after clamp removal"
        );
    }

    #[test]
    fn reparenting_self_ancestor_and_detach_reresolve() {
        use bevy_ui_foundation::TextScaler;
        let mut app = gated_app();
        let scaled_root = app.world_mut().spawn(TextScaler::linear(2.0)).id();
        let plain_root = app.world_mut().spawn_empty().id();
        let mid = app.world_mut().spawn(ChildOf(scaled_root)).id();
        let text = spawn_bound_text(&mut app, Some(mid), TypeScaleToken::BodyMedium);
        settle(&mut app);
        assert_eq!(font_px(&app, text), Some(28.0), "under scaled ancestor");

        app.world_mut().entity_mut(mid).insert(ChildOf(plain_root));
        app.update();
        assert_eq!(font_px(&app, text), Some(14.0), "ancestor reparented away");

        app.world_mut()
            .entity_mut(text)
            .insert(ChildOf(scaled_root));
        app.update();
        assert_eq!(
            font_px(&app, text),
            Some(28.0),
            "text reparented under scaler"
        );

        app.world_mut().entity_mut(text).remove::<ChildOf>();
        app.update();
        assert_eq!(font_px(&app, text), Some(14.0), "detached to the root");
    }

    #[test]
    fn font_registry_insert_and_change_reresolve() {
        use crate::core::assets::{Md3FontFamily, Md3FontRegistry};
        use bevy::asset::Assets;
        use bevy::prelude::Font;
        use bevy::text::FontSource;

        let mut fonts = Assets::<Font>::default();
        let roboto = fonts.add(Font::from_bytes(Vec::new()));
        let roboto_v2 = fonts.add(Font::from_bytes(Vec::new()));
        let theme = Md3Theme::default().with_font_family("Roboto");
        let mut app = gated_app();
        app.world_mut().insert_resource(theme);
        let text = spawn_bound_text(&mut app, None, TypeScaleToken::BodyMedium);
        settle(&mut app);
        assert_ne!(
            app.world()
                .get::<TextFont>(text)
                .map(|font| font.font.clone()),
            Some(FontSource::Handle(roboto.clone())),
            "no registry yet"
        );

        let registry = Md3FontRegistry::new().with_named_family(
            Md3FontFamily::new()
                .with_family_name("Roboto")
                .with_regular(roboto.clone()),
        );
        app.world_mut().insert_resource(registry);
        app.update();
        assert_eq!(
            app.world()
                .get::<TextFont>(text)
                .map(|font| font.font.clone()),
            Some(FontSource::Handle(roboto)),
            "registry inserted"
        );

        {
            let mut registry = app.world_mut().resource_mut::<Md3FontRegistry>();
            *registry = registry.clone().with_named_family(
                Md3FontFamily::new()
                    .with_family_name("Roboto")
                    .with_regular(roboto_v2.clone()),
            );
        }
        app.update();
        assert_eq!(
            app.world()
                .get::<TextFont>(text)
                .map(|font| font.font.clone()),
            Some(FontSource::Handle(roboto_v2)),
            "registry changed"
        );
    }

    #[test]
    fn font_override_removal_reresolves_registry_font() {
        use crate::core::assets::{Md3FontFamily, Md3FontRegistry, Md3TextFontOverride};
        use bevy::asset::Assets;
        use bevy::prelude::Font;
        use bevy::text::FontSource;

        let mut fonts = Assets::<Font>::default();
        let roboto = fonts.add(Font::from_bytes(Vec::new()));
        let forced = fonts.add(Font::from_bytes(Vec::new()));
        let theme = Md3Theme::default().with_font_family("Roboto");
        let mut app = gated_app();
        app.world_mut().insert_resource(theme);
        app.world_mut()
            .insert_resource(Md3TextFontOverride::new(forced));
        app.world_mut().insert_resource(
            Md3FontRegistry::new().with_named_family(
                Md3FontFamily::new()
                    .with_family_name("Roboto")
                    .with_regular(roboto.clone()),
            ),
        );
        let text = spawn_bound_text(&mut app, None, TypeScaleToken::BodyMedium);
        settle(&mut app);
        assert_ne!(
            app.world()
                .get::<TextFont>(text)
                .map(|font| font.font.clone()),
            Some(FontSource::Handle(roboto.clone())),
            "override suppresses the registry lookup"
        );

        app.world_mut().remove_resource::<Md3TextFontOverride>();
        app.update();
        assert_eq!(
            app.world()
                .get::<TextFont>(text)
                .map(|font| font.font.clone()),
            Some(FontSource::Handle(roboto)),
            "registry resolves again after override removal"
        );
    }

    #[test]
    fn line_height_removal_reresolves() {
        let mut app = gated_app();
        let text = spawn_bound_text(&mut app, None, TypeScaleToken::BodyMedium);
        settle(&mut app);

        app.world_mut().entity_mut(text).remove::<LineHeight>();
        app.update();
        assert_eq!(
            app.world().get::<LineHeight>(text),
            Some(&LineHeight::RelativeToFont(20.0 / 14.0)),
            "missing line height reinserted"
        );
    }

    #[test]
    fn icon_marker_removal_reresolves() {
        use crate::core::assets::Md3ButtonIcon as CoreButtonIcon;
        use crate::core::assets::{Md3ButtonIcon, Md3IconId};
        let mut app = gated_app();
        let text = app
            .world_mut()
            .spawn((
                TextFont {
                    font_size: FontSize::Px(99.0),
                    ..Default::default()
                },
                LetterSpacing::default(),
                LineHeight::RelativeToFont(1.0),
                ThemeTypography::new(TypeScaleToken::BodyMedium),
                Md3ButtonIcon {
                    icon: Md3IconId::Add,
                },
            ))
            .id();
        settle(&mut app);
        assert_eq!(font_px(&app, text), Some(99.0), "icon excluded");

        app.world_mut().entity_mut(text).remove::<Md3ButtonIcon>();
        app.update();
        assert_eq!(font_px(&app, text), Some(14.0), "text after icon removal");

        app.world_mut().entity_mut(text).insert(CoreButtonIcon {
            icon: Md3IconId::Add,
        });
        if let Some(mut font) = app.world_mut().get_mut::<TextFont>(text) {
            font.font_size = FontSize::Px(77.0);
        }
        app.update();
        assert_eq!(font_px(&app, text), Some(77.0), "core icon excluded");

        app.world_mut().entity_mut(text).remove::<CoreButtonIcon>();
        app.update();
        assert_eq!(
            font_px(&app, text),
            Some(14.0),
            "text after core icon removal"
        );
    }

    #[test]
    fn explicit_colour_marker_removal_reresolves_slot_colour() {
        use super::Md3TextColorExplicit;
        use bevy::text::TextColor;
        let mut app = gated_app();
        let text = spawn_bound_text(&mut app, None, TypeScaleToken::BodyMedium);
        app.world_mut()
            .entity_mut(text)
            .insert(Md3TextColorExplicit);
        settle(&mut app);
        let white = app.world().get::<TextColor>(text).map(|color| color.0);
        assert_eq!(
            white,
            Some(bevy::color::Color::WHITE),
            "explicit protects white"
        );

        app.world_mut()
            .entity_mut(text)
            .remove::<Md3TextColorExplicit>();
        app.update();
        let applied = app.world().get::<super::Md3AppliedTextColor>(text).copied();
        assert!(
            applied.is_some(),
            "slot colour applied after explicit removal"
        );
        assert_eq!(
            app.world().get::<TextColor>(text).map(|color| color.0),
            applied.map(|record| record.0),
            "text colour follows the applied slot colour"
        );
    }

    #[test]
    fn applied_colour_removal_reresolves_slot_colour() {
        use bevy::ecs::change_detection::DetectChangesMut;
        use bevy::text::TextColor;
        let mut app = gated_app();
        let text = spawn_bound_text(&mut app, None, TypeScaleToken::BodyMedium);
        settle(&mut app);
        let applied = app
            .world()
            .get::<super::Md3AppliedTextColor>(text)
            .copied()
            .unwrap_or(super::Md3AppliedTextColor(bevy::color::Color::WHITE));
        assert_ne!(
            applied.0,
            bevy::color::Color::WHITE,
            "slot colour recorded at settle"
        );

        // Bypass back to the white placeholder so only the marker
        // removal can trigger the re-application.
        if let Some(mut color) = app.world_mut().get_mut::<TextColor>(text) {
            color.bypass_change_detection().0 = bevy::color::Color::WHITE;
        }
        app.world_mut()
            .entity_mut(text)
            .remove::<super::Md3AppliedTextColor>();
        app.update();
        assert_eq!(
            app.world().get::<TextColor>(text).map(|color| color.0),
            Some(applied.0),
            "slot colour re-applied after marker removal"
        );
        assert_eq!(
            app.world().get::<super::Md3AppliedTextColor>(text).copied(),
            Some(applied),
            "applied marker restored"
        );
    }

    #[test]
    fn theme_text_colour_removal_reresolves_slot_colour() {
        use crate::foundations::color::SemanticToken;
        use crate::foundations::theme::ThemeTextColor;
        use bevy::color::Color;
        use bevy::ecs::change_detection::DetectChangesMut;
        use bevy::text::TextColor;
        let mut app = gated_app();
        let text = spawn_bound_text(&mut app, None, TypeScaleToken::BodyMedium);
        settle(&mut app);
        assert!(
            app.world()
                .get::<super::Md3AppliedTextColor>(text)
                .is_some()
        );

        app.world_mut()
            .entity_mut(text)
            .insert(ThemeTextColor::new(SemanticToken::OnSurface));
        app.update();
        if let Some(mut color) = app.world_mut().get_mut::<TextColor>(text) {
            color.bypass_change_detection().0 = Color::srgb(1.0, 0.0, 0.0);
        }
        app.world_mut().entity_mut(text).remove::<ThemeTextColor>();
        app.update();
        assert!(
            app.world()
                .get::<super::Md3TextColorExplicit>(text)
                .is_some(),
            "mismatched colour converts to explicit once the binding is gone"
        );
        assert!(
            app.world()
                .get::<super::Md3AppliedTextColor>(text)
                .is_none(),
            "applied record dropped on conversion"
        );
    }

    #[test]
    fn host_text_colour_edit_converts_to_explicit() {
        use bevy::color::Color;
        use bevy::text::TextColor;
        let mut app = gated_app();
        let text = spawn_bound_text(&mut app, None, TypeScaleToken::BodyMedium);
        settle(&mut app);

        if let Some(mut color) = app.world_mut().get_mut::<TextColor>(text) {
            color.0 = Color::srgb(1.0, 0.0, 0.0);
        }
        app.update();
        assert_eq!(
            app.world().get::<TextColor>(text).map(|color| color.0),
            Some(Color::srgb(1.0, 0.0, 0.0)),
            "host colour kept"
        );
        assert!(
            app.world()
                .get::<super::Md3TextColorExplicit>(text)
                .is_some()
        );
        assert!(
            app.world()
                .get::<super::Md3AppliedTextColor>(text)
                .is_none()
        );
    }

    #[test]
    fn dimmed_capture_change_reresolves_slot_colour_path() {
        use bevy::color::Alpha as _;
        use bevy::ecs::change_detection::DetectChangesMut;
        use bevy::text::TextColor;
        use bevy_ui_foundation::{BaseTextColor, EffectiveOpacity};
        let mut app = gated_app();
        let text = spawn_bound_text(&mut app, None, TypeScaleToken::BodyMedium);
        settle(&mut app);
        let applied = app
            .world()
            .get::<super::Md3AppliedTextColor>(text)
            .copied()
            .unwrap_or(super::Md3AppliedTextColor(bevy::color::Color::WHITE));
        assert_ne!(
            applied.0,
            bevy::color::Color::WHITE,
            "slot colour recorded at settle"
        );

        app.world_mut()
            .entity_mut(text)
            .insert((BaseTextColor(applied.0), EffectiveOpacity(0.5)));
        if let Some(mut color) = app.world_mut().get_mut::<TextColor>(text) {
            color.bypass_change_detection().0 = applied.0.with_alpha(applied.0.alpha() * 0.5);
        }
        app.update();
        assert!(
            app.world()
                .get::<super::Md3TextColorExplicit>(text)
                .is_none(),
            "dimmed colour still shows the applied record"
        );

        if let Some(mut opacity) = app.world_mut().get_mut::<EffectiveOpacity>(text) {
            opacity.0 = 0.8;
        }
        app.update();
        assert!(
            app.world()
                .get::<super::Md3TextColorExplicit>(text)
                .is_some(),
            "factor change breaks the dimmed match and converts to explicit"
        );
    }
}
