//! Material `TextTheme` as a value, partial per-role styles, and the
//! `Typography` aggregate (WP-7: F08, F09, M8).
//!
//! Flutter's `TextTheme` (`material/text_theme.dart:106-148`) is a group
//! of fifteen optional `TextStyle`s with `merge`/`copyWith`/`apply`/
//! `lerp` (`text_theme.dart:273-694`); `Typography`
//! (`material/typography.dart:175-327`) bundles the colour themes
//! (`black`/`white`) with the geometry themes (`englishLike`, `dense`,
//! `tall`).
//!
//! This module is the Bevy value equivalent:
//!
//! * [`PartialTypeStyle`] is a sparse `TextStyle` patch — every field
//!   `Option`, so [`PartialTypeStyle::merge_over`] inherits unset fields
//!   from the layer below (Flutter `TextStyle.merge`,
//!   `painting/text_style.dart:1078`) instead of the former
//!   complete-style-wins behaviour.
//! * [`Md3TextTheme`] carries one patch per baseline slot. Resolving a
//!   token applies its slot patch *field-wise* over the token style
//!   ([`Md3TextTheme::resolved_style`]); unset fields keep the token
//!   values — the WP-7 acceptance criterion.
//! * [`Md3Typography`] mirrors Flutter's aggregate: `black`/`white`
//!   carry family and slot colours (per platform variant, WP-28-1/
//!   MAT-04), the geometry themes carry the metrics.
//! * The concrete [`TypeStyle`] still has no colour field, so the
//!   patch colour is written to `TextColor` by the typography sync
//!   unless a `ThemeTextColor` binding on the same entity wins
//!   (Flutter's explicit widget colour outranks the theme style).
//! * Bevy limits are explicit, not silent (WP-7 step 6 / M8): fields
//!   the Bevy text stack cannot carry are *not offered* here. This
//!   covers `TextStyle.shadows`, `textBaseline` (`dense`'s ideographic
//!   baseline), `leadingDistribution`, word spacing, decoration
//!   colour/style, background/foreground paints and OpenType features
//!   beyond what `TextFont` exposes.
//! * What Bevy does carry (`TextFont.style`) is offered: `italic`.
//!   True per-glyph multi-font shaping is also a Bevy limit (one
//!   `FontSource` per run); the `fontFamilyFallback` chain picks one
//!   registered family handle per node, first available wins.
//!
//! Resolution in the typography sync, lowest to highest precedence:
//! token style → theme [`Md3TextTheme`] slot → ancestor
//! [`ThemeTypographyPatch`] layers (root-first, nearest last) →
//! legacy [`ThemeTypographyStyle`](super::typography::ThemeTypographyStyle)
//! complete style.
//!
//! Font family names resolve slot/patch family → theme `font_family` →
//! their fallback lists → role family.

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy_ui_foundation::numeric::{finite_or, fraction_or, lerp as lerp_f32, lerp_srgba};

use crate::core::assets::FontRole;
use crate::foundations::color::Md3ColorScheme;
use crate::foundations::theme::Md3Theme;
use crate::foundations::typography::{TypeScaleToken, TypeStyle};
use crate::foundations::typography_aggregate::Md3TargetPlatform;

/// A sparse text-style patch: every carried field is optional.
///
/// Semantically Flutter's `TextStyle` with `inherit: true`
/// (`painting/text_style.dart`): unset fields inherit from the layer
/// below when the patch is merged ([`Self::merge_over_partial`]) or
/// applied to a concrete style ([`Self::apply_to`]).
///
/// Colour *is* a field (WP-28-1/MAT-04/05 — Flutter's `black`/`white`
/// slot colours and `TextTheme.apply` display/body colours live here),
/// but the concrete [`TypeStyle`] cannot carry it, so
/// [`Self::apply_to`] drops it and the typography sync writes it to
/// `TextColor` instead.
///
/// Decoration and the other fields Bevy cannot carry are not offered
/// at all (see the module docs); `italic` maps onto Bevy's
/// `TextFont.style`.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct PartialTypeStyle {
    /// Font size in scale-independent pixels (`TextStyle.fontSize`).
    pub size_sp: Option<f32>,
    /// Line height in scale-independent pixels (`TextStyle.height`
    /// expressed through [`TypeStyle::line_height_ratio`]).
    pub line_height_sp: Option<f32>,
    /// Letter tracking in sp; may be negative.
    pub tracking_sp: Option<f32>,
    /// Font weight on the `1..=1000` variable-font axis.
    pub weight: Option<u16>,
    /// Brand/plain typeface role (`TextStyle.fontFamily` role half).
    pub font_role: Option<FontRole>,
    /// Concrete family name, resolved by name through the font
    /// registry (`TextStyle.fontFamily`).
    pub font_family: Option<String>,
    /// Ordered fallback family names (`TextStyle.fontFamilyFallback`);
    /// an empty list means "unset" (the theme chain applies instead).
    pub font_family_fallback: Vec<String>,
    /// Italic slant (`TextStyle.fontStyle` → Bevy `TextFont.style`).
    pub italic: Option<bool>,
    /// Text colour (`TextStyle.color`); `None` leaves the colour to
    /// the scheme/`ThemeTextColor` binding (WP-28-1/MAT-04).
    pub color: Option<Color>,
}

impl PartialTypeStyle {
    /// Creates an empty patch (inherits everything).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates the fully-set patch equivalent to `style`
    /// (`TextStyle` → patch, used by the baseline constructors).
    /// Family and italic stay unset: a concrete [`TypeStyle`] carries
    /// neither, so they continue to inherit.
    #[must_use]
    pub const fn from_type_style(style: TypeStyle) -> Self {
        Self {
            size_sp: Some(style.size_sp),
            line_height_sp: Some(style.line_height_sp),
            tracking_sp: Some(style.tracking_sp),
            weight: Some(style.weight),
            font_role: Some(style.font_role),
            font_family: None,
            font_family_fallback: Vec::new(),
            italic: None,
            color: None,
        }
    }

    /// Returns this patch with only the font size set.
    #[must_use]
    pub const fn with_size_sp(mut self, size_sp: f32) -> Self {
        self.size_sp = Some(size_sp);
        self
    }

    /// Returns this patch with only the line height set.
    #[must_use]
    pub const fn with_line_height_sp(mut self, line_height_sp: f32) -> Self {
        self.line_height_sp = Some(line_height_sp);
        self
    }

    /// Returns this patch with only the tracking set.
    #[must_use]
    pub const fn with_tracking_sp(mut self, tracking_sp: f32) -> Self {
        self.tracking_sp = Some(tracking_sp);
        self
    }

    /// Returns this patch with only the weight set.
    #[must_use]
    pub const fn with_weight(mut self, weight: u16) -> Self {
        self.weight = Some(weight);
        self
    }

    /// Returns this patch with only the font role set.
    #[must_use]
    pub const fn with_font_role(mut self, font_role: FontRole) -> Self {
        self.font_role = Some(font_role);
        self
    }

    /// Returns this patch with only the family name set.
    #[must_use]
    pub fn with_font_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// Returns this patch with the fallback family list replaced.
    #[must_use]
    pub fn with_font_family_fallback(mut self, fallbacks: Vec<String>) -> Self {
        self.font_family_fallback = fallbacks;
        self
    }

    /// Returns this patch with only the italic flag set.
    #[must_use]
    pub const fn with_italic(mut self, italic: bool) -> Self {
        self.italic = Some(italic);
        self
    }

    /// Returns this patch with only the text colour set.
    #[must_use]
    pub const fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Returns `true` when no field is set (merging it changes nothing).
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.size_sp.is_none()
            && self.line_height_sp.is_none()
            && self.tracking_sp.is_none()
            && self.weight.is_none()
            && self.font_role.is_none()
            && self.font_family.is_none()
            && self.font_family_fallback.is_empty()
            && self.italic.is_none()
            && self.color.is_none()
    }

    /// Returns a repaired copy: non-positive or non-finite sizes and
    /// line heights become unset, non-finite tracking becomes unset,
    /// the weight clamps to `1..=1000`, blank family names drop out.
    ///
    /// Direct field writes are expected (the fields are public), so
    /// every read path in the sync sanitises through here first.
    #[must_use]
    pub fn sanitized(self) -> Self {
        let positive = |value: Option<f32>| {
            value.filter(|candidate| candidate.is_finite() && *candidate > 0.0)
        };
        Self {
            size_sp: positive(self.size_sp),
            line_height_sp: positive(self.line_height_sp),
            tracking_sp: self.tracking_sp.filter(|value| value.is_finite()),
            weight: self.weight.map(|weight| weight.clamp(1, 1_000)),
            font_role: self.font_role,
            font_family: self.font_family.filter(|name| !name.trim().is_empty()),
            font_family_fallback: self
                .font_family_fallback
                .into_iter()
                .filter(|name| !name.trim().is_empty())
                .collect(),
            italic: self.italic,
            color: self.color.filter(|color| {
                let srgba = color.to_srgba();
                srgba.red.is_finite()
                    && srgba.green.is_finite()
                    && srgba.blue.is_finite()
                    && srgba.alpha.is_finite()
            }),
        }
    }

    /// Applies this patch field-wise over `base` (`TextStyle.merge`
    /// semantics, `text_style.dart:1078`): set fields win, unset fields
    /// inherit the base values.
    ///
    /// A size-only patch over the `BodyMedium` token keeps its weight
    /// and tracking and scales the inherited line box by the size
    /// ratio, because Flutter's `TextStyle.height` is a `fontSize`
    /// multiplier (`text_style.dart:133-134,1022,1035-1037,1084-1112`,
    /// MAT-27). An explicit `line_height_sp` on the patch still wins
    /// verbatim.
    ///
    /// The patch colour is dropped here ([`TypeStyle`] carries none);
    /// read it through [`Self::color`] / `Md3TextTheme::resolved_color`.
    #[must_use]
    pub fn apply_to(self, base: TypeStyle) -> TypeStyle {
        let patch = self.sanitized();
        let mut resolved = base;
        if let Some(size_sp) = patch.size_sp {
            resolved = resolved.with_size_sp(size_sp);
        }
        if let Some(line_height_sp) = patch.line_height_sp {
            resolved = resolved.with_line_height_sp(line_height_sp);
        } else if patch.size_sp.is_some() && base.size_sp > 0.0 {
            let scaled = base.line_height_sp * (resolved.size_sp / base.size_sp);
            resolved = resolved.with_line_height_sp(scaled);
        }
        if let Some(tracking_sp) = patch.tracking_sp {
            resolved = resolved.with_tracking_sp(tracking_sp);
        }
        if let Some(weight) = patch.weight {
            resolved = resolved.with_weight(weight);
        }
        if let Some(font_role) = patch.font_role {
            resolved.font_role = font_role;
        }
        resolved
    }

    /// Layers this patch over another patch (`TextStyle.merge` on
    /// sparse styles): every set field of `self` wins, every unset
    /// field — including an empty fallback list — inherits `base`.
    ///
    /// When `self` changes only `size_sp` and leaves `line_height_sp`
    /// unset, the inherited line height scales with the size ratio
    /// (Flutter's multiplier semantics, MAT-27): merging a 30 sp host
    /// patch over the 14/20 sp `englishLike` slot yields a 42.86 sp
    /// line box, not the unscaled 20 sp.
    ///
    /// An explicit line height on `self` wins verbatim.
    #[must_use]
    pub fn merge_over_partial(self, base: Self) -> Self {
        let this = self.sanitized();
        let base = base.sanitized();
        let line_height_sp = if this.line_height_sp.is_none()
            && let (Some(size_sp), Some(base_size_sp), Some(base_line_height_sp)) =
                (this.size_sp, base.size_sp, base.line_height_sp)
            && base_size_sp > 0.0
        {
            Some(base_line_height_sp * (size_sp / base_size_sp))
        } else {
            this.line_height_sp.or(base.line_height_sp)
        };
        Self {
            size_sp: this.size_sp.or(base.size_sp),
            line_height_sp,
            tracking_sp: this.tracking_sp.or(base.tracking_sp),
            weight: this.weight.or(base.weight),
            font_role: this.font_role.or(base.font_role),
            font_family: this.font_family.or(base.font_family),
            font_family_fallback: if this.font_family_fallback.is_empty() {
                base.font_family_fallback
            } else {
                this.font_family_fallback
            },
            italic: this.italic.or(base.italic),
            color: this.color.or(base.color),
        }
    }

    /// Alias of [`Self::merge_over_partial`] reading as the plan's
    /// `merge_over` operation: `patch.merge_over(below)`.
    #[must_use]
    pub fn merge_over(self, base: Self) -> Self {
        self.merge_over_partial(base)
    }

    /// Linearly interpolates between two patches (Flutter
    /// `TextStyle.lerp`, `text_style.dart:1147-1336`, restricted to
    /// the carried fields).
    ///
    /// Numeric fields interpolate when set on both sides and take the
    /// one set side otherwise (Flutter's null rule). Discrete fields
    /// (`font_role`, family, fallback, italic) flip at `t = 0.5`,
    /// deferring to the other side when the chosen side is unset.
    ///
    /// `t` clamps to `0.0..=1.0` with non-finite counting as `0.0`;
    /// endpoints are exact.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = fraction_or(t, 0.0);
        if t <= 0.0 {
            return self;
        }
        if t >= 1.0 {
            return other;
        }
        let this = self.sanitized();
        let other = other.sanitized();
        let numeric = |a: Option<f32>, b: Option<f32>| match (a, b) {
            (Some(a), Some(b)) => Some(lerp_f32(a, b, t)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        let weight = match (this.weight, other.weight) {
            (Some(a), Some(b)) => Some(
                u16::try_from(crate::f32_to_usize(
                    lerp_f32(f32::from(a), f32::from(b), t)
                        .round()
                        .clamp(1.0, 1_000.0),
                ))
                .unwrap_or(1_000),
            ),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        let discrete = |a: Option<FontRole>, b: Option<FontRole>| {
            if t < 0.5 { a.or(b) } else { b.or(a) }
        };
        Self {
            size_sp: numeric(this.size_sp, other.size_sp),
            line_height_sp: numeric(this.line_height_sp, other.line_height_sp),
            tracking_sp: numeric(this.tracking_sp, other.tracking_sp),
            weight,
            font_role: discrete(this.font_role, other.font_role),
            font_family: if t < 0.5 {
                this.font_family
                    .clone()
                    .or_else(|| other.font_family.clone())
            } else {
                other
                    .font_family
                    .clone()
                    .or_else(|| this.font_family.clone())
            },
            font_family_fallback: if t < 0.5 {
                if this.font_family_fallback.is_empty() {
                    other.font_family_fallback
                } else {
                    this.font_family_fallback
                }
            } else if other.font_family_fallback.is_empty() {
                this.font_family_fallback
            } else {
                other.font_family_fallback
            },
            italic: if t < 0.5 {
                this.italic.or(other.italic)
            } else {
                other.italic.or(this.italic)
            },
            color: match (this.color, other.color) {
                (Some(from), Some(to)) => Some(lerp_srgba(from, to, t)),
                (Some(from), None) => Some(from),
                (None, Some(to)) => Some(to),
                (None, None) => None,
            },
        }
        .sanitized()
    }

    /// Applies Flutter `TextStyle.apply` factors to the *set* fields
    /// (`text_style.dart:970-1050`, WP-28-1/MAT-05 + WP-29-1/MAT-05).
    ///
    /// Size and tracking scale by their factor, then shift by their
    /// delta. The font weight shifts by `font_weight_delta` *index
    /// steps* on Flutter's `FontWeight.values` ladder (`w100..w900`,
    /// clamped — see [`shifted_font_weight`]).
    ///
    /// The line height is recomputed in Flutter's multiplier units with
    /// the *post-transform* size:
    /// `new_size * (height * height_factor + height_delta)`. Here
    /// `height` is the style's multiplier and `height_delta` is in
    /// multiplier units, *not* sp.
    ///
    /// Flutter applies `fontSize` and `height` independently and
    /// derives the rendered line box from the resulting pair
    /// (`text_style.dart:1022,1035-1037`, `height` is a multiple of
    /// `fontSize`), so scaling the size scales the line box too.
    ///
    /// At `bodyMedium` (14sp, height `1.43`, `typography.dart:2110`)
    /// `height_delta: 0.2` therefore yields `14 * 1.63 = 22.82sp`, never
    /// `20.2sp`; with `font_size_factor: 2.0, font_size_delta: 1.0,
    /// height_factor: 0.5` the size becomes `29sp` and the line box
    /// `29 * 0.715 = 20.735sp`.
    ///
    /// The pre-transform size (or the slot token's size for a sparse
    /// patch) derives the multiplier. It is the canonical Flutter table
    /// value when the patch still carries the baseline token's
    /// size/line-height pair, and the derived `line_height_sp / size_sp`
    /// quotient otherwise.
    ///
    /// Unset fields stay unset; a set family/fallback replaces; a set
    /// display/body colour replaces the slot colour of its group
    /// (`display_group` — see [`Md3TextTheme::apply`]).
    fn apply_factors(
        self,
        apply: &Md3TextThemeApply,
        token: TypeScaleToken,
        display_group: bool,
    ) -> Self {
        let apply = apply.clone().sanitized();
        let mut patch = self.sanitized();
        let original_size_sp = patch.size_sp;
        if let Some(size_sp) = patch.size_sp {
            patch.size_sp = Some(size_sp.mul_add(apply.font_size_factor, apply.font_size_delta));
        }
        if let Some(tracking_sp) = patch.tracking_sp {
            patch.tracking_sp =
                Some(tracking_sp.mul_add(apply.letter_spacing_factor, apply.letter_spacing_delta));
        }
        if let Some(line_height_sp) = patch.line_height_sp {
            let baseline = token.style();
            let effective_size_sp = original_size_sp.unwrap_or(baseline.size_sp);
            let post_transform_size_sp = patch.size_sp.unwrap_or(effective_size_sp);
            let matches_baseline = (line_height_sp - baseline.line_height_sp).abs() < 1.0e-4
                && original_size_sp
                    .is_none_or(|size_sp| (size_sp - baseline.size_sp).abs() < 1.0e-4);
            let multiplier = if matches_baseline {
                flutter_baseline_height_multiplier(token)
            } else if effective_size_sp > 0.0 {
                line_height_sp / effective_size_sp
            } else {
                1.0
            };
            patch.line_height_sp = Some(
                post_transform_size_sp
                    * apply.height_factor.mul_add(multiplier, apply.height_delta),
            );
        }
        if let Some(weight) = patch.weight
            && apply.font_weight_delta != 0
        {
            patch.weight = Some(shifted_font_weight(weight, apply.font_weight_delta));
        }
        if apply.font_family.is_some() {
            patch.font_family = apply.font_family;
        }
        if !apply.font_family_fallback.is_empty() {
            patch.font_family_fallback = apply.font_family_fallback;
        }
        let group_color = if display_group {
            apply.display_color
        } else {
            apply.body_color
        };
        if group_color.is_some() {
            patch.color = group_color;
        }
        patch.sanitized()
    }
}

/// Flutter's canonical `height` multipliers for the fifteen baseline
/// styles (`typography.dart:2097-2111`, `_M3Typography.englishLike`).
const fn flutter_baseline_height_multiplier(token: TypeScaleToken) -> f32 {
    match token.baseline_token() {
        TypeScaleToken::DisplayLarge => 1.12,
        TypeScaleToken::DisplayMedium => 1.16,
        TypeScaleToken::DisplaySmall => 1.22,
        TypeScaleToken::HeadlineLarge => 1.25,
        TypeScaleToken::HeadlineMedium => 1.29,
        TypeScaleToken::HeadlineSmall | TypeScaleToken::LabelMedium | TypeScaleToken::BodySmall => {
            1.33
        }
        TypeScaleToken::TitleLarge => 1.27,
        TypeScaleToken::TitleMedium | TypeScaleToken::BodyLarge => 1.50,
        TypeScaleToken::LabelSmall => 1.45,
        // titleSmall/labelLarge/bodyMedium are 1.43 as well.
        _ => 1.43,
    }
}

/// Shifts `weight` by `delta` index steps on Flutter's
/// `FontWeight.values` ladder (`text_style.dart:1023-1028`).
///
/// The ladder is `w100..w900` (indices `0..=8`), the shifted index
/// clamps to the ladder ends, and the result is the ladder weight.
/// Bevy weights between ladder steps (from a `lerp`, e.g. `550`)
/// first round to the nearest step.
fn shifted_font_weight(weight: u16, delta: i32) -> u16 {
    let index = crate::f32_to_i32(
        ((f32::from(weight) - 100.0) / 100.0)
            .round()
            .clamp(0.0, 8.0),
    );
    let shifted = (index + delta).clamp(0, 8);
    u16::try_from((shifted + 1) * 100).unwrap_or(900)
}

/// Parameters of [`Md3TextTheme::apply`] (Flutter `TextTheme.apply`,
/// `text_theme.dart:393-410`).
///
/// This Bevy patch value also carries the style-level
/// `fontWeightDelta` of `TextStyle.apply` (`text_style.dart:982`),
/// which Flutter's `TextTheme.apply` does not forward but applies
/// per slot here (WP-28-1/MAT-05).
///
/// `display_color` lands on the display slots, `headline_large`/
/// `headline_medium` and `body_small`; `body_color` on the rest
/// (`text_theme.dart:386-388,412-667`).
///
/// Decoration parameters and word-spacing factors exist in Flutter's
/// `apply` but are deliberately *not* offered: Bevy has no decoration
/// component to carry them and exposes only letter spacing (module
/// docs). `height_delta` is in Flutter multiplier units (see
/// `PartialTypeStyle::apply_factors`).
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Md3TextThemeApply {
    /// Replacement `fontFamily` for every present slot.
    pub font_family: Option<String>,
    /// Replacement `fontFamilyFallback` (empty = keep existing).
    pub font_family_fallback: Vec<String>,
    /// Multiplicative font-size factor (default `1.0`).
    pub font_size_factor: f32,
    /// Additive font-size delta in sp (default `0.0`).
    pub font_size_delta: f32,
    /// Multiplicative letter-spacing factor (default `1.0`).
    pub letter_spacing_factor: f32,
    /// Additive letter-spacing delta in sp (default `0.0`).
    pub letter_spacing_delta: f32,
    /// Multiplicative line-height factor (default `1.0`).
    pub height_factor: f32,
    /// Additive line-height delta in *multiplier units* (default
    /// `0.0`): `0.2` at `bodyMedium` (height `1.43`) yields
    /// `14 * 1.63 = 22.82sp` (`text_style.dart:1035-1037`).
    pub height_delta: f32,
    /// Font-weight index shift on Flutter's `FontWeight.values`
    /// ladder (`w100..w900`, clamped; default `0`):
    /// applied to `TextStyle` by `TextStyle.apply`
    /// (`text_style.dart:982,1023-1028`), exposed here per slot.
    pub font_weight_delta: i32,
    /// Replacement colour for the display-group slots
    /// (`TextTheme.apply(displayColor: …)`, `text_theme.dart:405`):
    /// display large/medium/small, headline large/medium, body small.
    pub display_color: Option<Color>,
    /// Replacement colour for the remaining slots
    /// (`TextTheme.apply(bodyColor: …)`, `text_theme.dart:406`).
    pub body_color: Option<Color>,
}

impl Md3TextThemeApply {
    /// Creates neutral parameters (identity transform).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            font_family: None,
            font_family_fallback: Vec::new(),
            font_size_factor: 1.0,
            font_size_delta: 0.0,
            letter_spacing_factor: 1.0,
            letter_spacing_delta: 0.0,
            height_factor: 1.0,
            height_delta: 0.0,
            font_weight_delta: 0,
            display_color: None,
            body_color: None,
        }
    }

    /// Returns a repaired copy: non-finite factors collapse to the
    /// neutral `1.0`, non-finite deltas to `0.0`, blank names drop.
    #[must_use]
    pub fn sanitized(self) -> Self {
        let factor = |value: f32| finite_or(value, 1.0);
        let delta = |value: f32| finite_or(value, 0.0);
        let colour = |value: Option<Color>| {
            value.filter(|color| {
                let srgba = color.to_srgba();
                srgba.red.is_finite()
                    && srgba.green.is_finite()
                    && srgba.blue.is_finite()
                    && srgba.alpha.is_finite()
            })
        };
        Self {
            font_family: self.font_family.filter(|name| !name.trim().is_empty()),
            font_family_fallback: self
                .font_family_fallback
                .into_iter()
                .filter(|name| !name.trim().is_empty())
                .collect(),
            font_size_factor: factor(self.font_size_factor),
            font_size_delta: delta(self.font_size_delta),
            letter_spacing_factor: factor(self.letter_spacing_factor),
            letter_spacing_delta: delta(self.letter_spacing_delta),
            height_factor: factor(self.height_factor),
            height_delta: delta(self.height_delta),
            font_weight_delta: self.font_weight_delta,
            display_color: colour(self.display_color),
            body_color: colour(self.body_color),
        }
    }

    /// Returns these parameters with the family name set.
    #[must_use]
    pub fn with_font_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// Returns these parameters with the fallback list set.
    #[must_use]
    pub fn with_font_family_fallback(mut self, fallbacks: Vec<String>) -> Self {
        self.font_family_fallback = fallbacks;
        self
    }

    /// Returns these parameters with the font-size factor set.
    #[must_use]
    pub const fn with_font_size_factor(mut self, factor: f32) -> Self {
        self.font_size_factor = factor;
        self
    }

    /// Returns these parameters with the font-size delta set.
    #[must_use]
    pub const fn with_font_size_delta(mut self, delta: f32) -> Self {
        self.font_size_delta = delta;
        self
    }

    /// Returns these parameters with the letter-spacing factor set.
    #[must_use]
    pub const fn with_letter_spacing_factor(mut self, factor: f32) -> Self {
        self.letter_spacing_factor = factor;
        self
    }

    /// Returns these parameters with the letter-spacing delta set.
    #[must_use]
    pub const fn with_letter_spacing_delta(mut self, delta: f32) -> Self {
        self.letter_spacing_delta = delta;
        self
    }

    /// Returns these parameters with the height factor set.
    #[must_use]
    pub const fn with_height_factor(mut self, factor: f32) -> Self {
        self.height_factor = factor;
        self
    }

    /// Returns these parameters with the height delta set.
    #[must_use]
    pub const fn with_height_delta(mut self, delta: f32) -> Self {
        self.height_delta = delta;
        self
    }

    /// Returns these parameters with the font-weight index delta set
    /// (`fontWeightDelta`, `text_style.dart:982`).
    #[must_use]
    pub const fn with_font_weight_delta(mut self, delta: i32) -> Self {
        self.font_weight_delta = delta;
        self
    }

    /// Returns these parameters with the display-group colour set
    /// (`displayColor`, `text_theme.dart:405`).
    #[must_use]
    pub const fn with_display_color(mut self, color: Color) -> Self {
        self.display_color = Some(color);
        self
    }

    /// Returns these parameters with the body-group colour set
    /// (`bodyColor`, `text_theme.dart:406`).
    #[must_use]
    pub const fn with_body_color(mut self, color: Color) -> Self {
        self.body_color = Some(color);
        self
    }
}

/// The fifteen baseline Material text styles as optional patches
/// (Flutter `TextTheme`, `text_theme.dart:121-231`).
///
/// Slots hold [`PartialTypeStyle`]s, not concrete styles: an empty
/// slot — or a slot with only some fields set — inherits the rest
/// from the token when resolved ([`Self::resolved_style`]), which is
/// Flutter's `TextStyle.merge` inheritance (`text_theme.dart:360-381`).
///
/// Emphasized Bevy tokens share their baseline twin's slot; see
/// [`Self::resolved_style`] for the weight rule.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Md3TextTheme {
    /// Largest display style slot.
    pub display_large: Option<PartialTypeStyle>,
    /// Middle display style slot.
    pub display_medium: Option<PartialTypeStyle>,
    /// Smallest display style slot.
    pub display_small: Option<PartialTypeStyle>,
    /// Largest headline style slot.
    pub headline_large: Option<PartialTypeStyle>,
    /// Middle headline style slot.
    pub headline_medium: Option<PartialTypeStyle>,
    /// Smallest headline style slot.
    pub headline_small: Option<PartialTypeStyle>,
    /// Largest title style slot.
    pub title_large: Option<PartialTypeStyle>,
    /// Middle title style slot.
    pub title_medium: Option<PartialTypeStyle>,
    /// Smallest title style slot.
    pub title_small: Option<PartialTypeStyle>,
    /// Largest body style slot.
    pub body_large: Option<PartialTypeStyle>,
    /// Middle body style slot (Flutter's ambient default style slot).
    pub body_medium: Option<PartialTypeStyle>,
    /// Smallest body style slot.
    pub body_small: Option<PartialTypeStyle>,
    /// Largest label slot.
    pub label_large: Option<PartialTypeStyle>,
    /// Middle label slot.
    pub label_medium: Option<PartialTypeStyle>,
    /// Smallest label slot.
    pub label_small: Option<PartialTypeStyle>,
}

impl Md3TextTheme {
    /// Creates an empty theme: every slot unset, so every token
    /// resolves exactly as the built-in token table dictates.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates the theme whose slots are fully set from the fifteen
    /// baseline tokens — Flutter's `_M3Typography.englishLike`
    /// (`typography.dart:2097-2111`): sizes, line heights, tracking
    /// and weights straight from [`TypeScaleToken::style`].
    #[must_use]
    pub fn english_like_2021() -> Self {
        let full = |token: TypeScaleToken| Some(PartialTypeStyle::from_type_style(token.style()));
        Self {
            display_large: full(TypeScaleToken::DisplayLarge),
            display_medium: full(TypeScaleToken::DisplayMedium),
            display_small: full(TypeScaleToken::DisplaySmall),
            headline_large: full(TypeScaleToken::HeadlineLarge),
            headline_medium: full(TypeScaleToken::HeadlineMedium),
            headline_small: full(TypeScaleToken::HeadlineSmall),
            title_large: full(TypeScaleToken::TitleLarge),
            title_medium: full(TypeScaleToken::TitleMedium),
            title_small: full(TypeScaleToken::TitleSmall),
            body_large: full(TypeScaleToken::BodyLarge),
            body_medium: full(TypeScaleToken::BodyMedium),
            body_small: full(TypeScaleToken::BodySmall),
            label_large: full(TypeScaleToken::LabelLarge),
            label_medium: full(TypeScaleToken::LabelMedium),
            label_small: full(TypeScaleToken::LabelSmall),
        }
    }

    /// Alias of [`Self::english_like_2021`].
    #[must_use]
    pub fn baseline() -> Self {
        Self::english_like_2021()
    }

    /// The `dense` geometry theme: identical metrics to
    /// [`Self::english_like_2021`]. Flutter's dense differs only by
    /// `textBaseline: ideographic` (`typography.dart:2114-2149`);
    /// Bevy's text stack has no baseline field to carry it, so the
    /// difference is a documented no-op here (WP-7 step 6).
    #[must_use]
    pub fn dense() -> Self {
        Self::english_like_2021()
    }

    /// The `tall` geometry theme: identical metrics to
    /// [`Self::english_like_2021`] (Flutter's tall differs only by
    /// script-baseline handling Bevy cannot carry — see [`Self::dense`]).
    #[must_use]
    pub fn tall() -> Self {
        Self::english_like_2021()
    }

    /// A colour theme in the shape of Flutter's `Typography.black`
    /// for Android/Fuchsia (`blackMountainView`,
    /// `typography.dart:376-471`).
    ///
    /// Every slot is a patch carrying only the `Roboto` family and its
    /// slot colour (`black54` for the display group, `black87` for most
    /// body slots, opaque black for
    /// `titleSmall`/`labelMedium`/`labelSmall`).
    ///
    /// Geometry (size, height, tracking, weight) stays unset so it
    /// inherits from the geometry theme when merged. Since
    /// WP-28-1/MAT-04 the slot colours are recorded on the patch; for
    /// other platforms use [`Self::black_for_platform`].
    #[must_use]
    pub fn black() -> Self {
        Self::black_for_platform(Md3TargetPlatform::Android)
    }

    /// The light counterpart of [`Self::black`] (Flutter
    /// `Typography.white` / `whiteMountainView`,
    /// `typography.dart:472-567`): `Roboto` with `white70` display
    /// slots and opaque white body slots.
    #[must_use]
    pub fn white() -> Self {
        Self::white_for_platform(Md3TargetPlatform::Android)
    }

    /// Returns the slot patch for `token`; emphasized tokens read
    /// their baseline twin's slot (`TextTheme` has fifteen slots).
    #[must_use]
    pub const fn slot(&self, token: TypeScaleToken) -> Option<&PartialTypeStyle> {
        match token.baseline_token() {
            TypeScaleToken::DisplayLarge => self.display_large.as_ref(),
            TypeScaleToken::DisplayMedium => self.display_medium.as_ref(),
            TypeScaleToken::DisplaySmall => self.display_small.as_ref(),
            TypeScaleToken::HeadlineLarge => self.headline_large.as_ref(),
            TypeScaleToken::HeadlineMedium => self.headline_medium.as_ref(),
            TypeScaleToken::HeadlineSmall => self.headline_small.as_ref(),
            TypeScaleToken::TitleLarge => self.title_large.as_ref(),
            TypeScaleToken::TitleMedium => self.title_medium.as_ref(),
            TypeScaleToken::TitleSmall => self.title_small.as_ref(),
            TypeScaleToken::BodyLarge => self.body_large.as_ref(),
            TypeScaleToken::BodyMedium => self.body_medium.as_ref(),
            TypeScaleToken::BodySmall => self.body_small.as_ref(),
            TypeScaleToken::LabelLarge => self.label_large.as_ref(),
            TypeScaleToken::LabelMedium => self.label_medium.as_ref(),
            TypeScaleToken::LabelSmall => self.label_small.as_ref(),
            _ => None,
        }
    }

    /// Returns the mutable slot for `token`'s baseline twin.
    const fn slot_mut(&mut self, token: TypeScaleToken) -> &mut Option<PartialTypeStyle> {
        match token.baseline_token() {
            TypeScaleToken::DisplayLarge => &mut self.display_large,
            TypeScaleToken::DisplayMedium => &mut self.display_medium,
            TypeScaleToken::DisplaySmall => &mut self.display_small,
            TypeScaleToken::HeadlineLarge => &mut self.headline_large,
            TypeScaleToken::HeadlineMedium => &mut self.headline_medium,
            TypeScaleToken::HeadlineSmall => &mut self.headline_small,
            TypeScaleToken::TitleLarge => &mut self.title_large,
            TypeScaleToken::TitleMedium => &mut self.title_medium,
            TypeScaleToken::TitleSmall => &mut self.title_small,
            TypeScaleToken::BodyLarge => &mut self.body_large,
            TypeScaleToken::BodySmall => &mut self.body_small,
            TypeScaleToken::LabelLarge => &mut self.label_large,
            TypeScaleToken::LabelMedium => &mut self.label_medium,
            TypeScaleToken::LabelSmall => &mut self.label_small,
            _ => &mut self.body_medium,
        }
    }

    /// Replaces the slot for `token` (emphasized tokens write their
    /// baseline twin) — Flutter `TextTheme.copyWith` for one slot
    /// (`text_theme.dart:273-307`). Use [`Self::merge`] to layer a
    /// patch over the existing slot instead of replacing it.
    #[must_use]
    pub fn with_slot(mut self, token: TypeScaleToken, patch: PartialTypeStyle) -> Self {
        *self.slot_mut(token) = Some(patch);
        self
    }

    /// Returns this theme with the display-large slot replaced.
    #[must_use]
    pub fn with_display_large(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::DisplayLarge, patch)
    }

    /// Returns this theme with the display-medium slot replaced.
    #[must_use]
    pub fn with_display_medium(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::DisplayMedium, patch)
    }

    /// Returns this theme with the display-small slot replaced.
    #[must_use]
    pub fn with_display_small(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::DisplaySmall, patch)
    }

    /// Returns this theme with the headline-large slot replaced.
    #[must_use]
    pub fn with_headline_large(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::HeadlineLarge, patch)
    }

    /// Returns this theme with the headline-medium slot replaced.
    #[must_use]
    pub fn with_headline_medium(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::HeadlineMedium, patch)
    }

    /// Returns this theme with the headline-small slot replaced.
    #[must_use]
    pub fn with_headline_small(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::HeadlineSmall, patch)
    }

    /// Returns this theme with the title-large slot replaced.
    #[must_use]
    pub fn with_title_large(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::TitleLarge, patch)
    }

    /// Returns this theme with the title-medium slot replaced.
    #[must_use]
    pub fn with_title_medium(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::TitleMedium, patch)
    }

    /// Returns this theme with the title-small slot replaced.
    #[must_use]
    pub fn with_title_small(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::TitleSmall, patch)
    }

    /// Returns this theme with the body-large slot replaced.
    #[must_use]
    pub fn with_body_large(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::BodyLarge, patch)
    }

    /// Returns this theme with the body-medium slot replaced.
    #[must_use]
    pub fn with_body_medium(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::BodyMedium, patch)
    }

    /// Returns this theme with the body-small slot replaced.
    #[must_use]
    pub fn with_body_small(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::BodySmall, patch)
    }

    /// Returns this theme with the label-large slot replaced.
    #[must_use]
    pub fn with_label_large(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::LabelLarge, patch)
    }

    /// Returns this theme with the label-medium slot replaced.
    #[must_use]
    pub fn with_label_medium(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::LabelMedium, patch)
    }

    /// Returns this theme with the label-small slot replaced.
    #[must_use]
    pub fn with_label_small(self, patch: PartialTypeStyle) -> Self {
        self.with_slot(TypeScaleToken::LabelSmall, patch)
    }

    /// Merges `other` over this theme slot-wise (Flutter
    /// `TextTheme.merge`, `text_theme.dart:360-381`): `other`'s set
    /// fields win, its unset fields and absent slots inherit this
    /// theme's values.
    #[must_use]
    pub fn merge(self, other: Self) -> Self {
        /// Merges one slot pair, `above` over `below`.
        fn merge_slot(
            below: Option<PartialTypeStyle>,
            above: Option<PartialTypeStyle>,
        ) -> Option<PartialTypeStyle> {
            match (below, above) {
                (Some(below), Some(above)) => Some(above.merge_over_partial(below)),
                (Some(below), None) => Some(below),
                (None, Some(above)) => Some(above),
                (None, None) => None,
            }
        }
        Self {
            display_large: merge_slot(self.display_large, other.display_large),
            display_medium: merge_slot(self.display_medium, other.display_medium),
            display_small: merge_slot(self.display_small, other.display_small),
            headline_large: merge_slot(self.headline_large, other.headline_large),
            headline_medium: merge_slot(self.headline_medium, other.headline_medium),
            headline_small: merge_slot(self.headline_small, other.headline_small),
            title_large: merge_slot(self.title_large, other.title_large),
            title_medium: merge_slot(self.title_medium, other.title_medium),
            title_small: merge_slot(self.title_small, other.title_small),
            body_large: merge_slot(self.body_large, other.body_large),
            body_medium: merge_slot(self.body_medium, other.body_medium),
            body_small: merge_slot(self.body_small, other.body_small),
            label_large: merge_slot(self.label_large, other.label_large),
            label_medium: merge_slot(self.label_medium, other.label_medium),
            label_small: merge_slot(self.label_small, other.label_small),
        }
    }

    /// Applies `apply`'s factors to every *present* slot (Flutter
    /// `TextTheme.apply`, `text_theme.dart:393-668`). Absent slots
    /// stay absent — `apply` transforms existing styles, it does not
    /// materialise new ones; start from [`Self::english_like_2021`]
    /// for a fully-populated transformed theme.
    #[must_use]
    pub fn apply(self, apply: &Md3TextThemeApply) -> Self {
        /// Applies `apply` to one present slot, leaving absent slots absent.
        fn transform(
            slot: Option<PartialTypeStyle>,
            token: TypeScaleToken,
            display_group: bool,
            apply: &Md3TextThemeApply,
        ) -> Option<PartialTypeStyle> {
            slot.map(|patch| patch.apply_factors(apply, token, display_group))
        }
        // Display-group slots (`text_theme.dart:386-388,412-667`):
        // displayLarge/Medium/Small, headlineLarge/Medium, bodySmall
        // take `display_color`; the remaining nine take `body_color`.
        Self {
            display_large: transform(
                self.display_large,
                TypeScaleToken::DisplayLarge,
                true,
                apply,
            ),
            display_medium: transform(
                self.display_medium,
                TypeScaleToken::DisplayMedium,
                true,
                apply,
            ),
            display_small: transform(
                self.display_small,
                TypeScaleToken::DisplaySmall,
                true,
                apply,
            ),
            headline_large: transform(
                self.headline_large,
                TypeScaleToken::HeadlineLarge,
                true,
                apply,
            ),
            headline_medium: transform(
                self.headline_medium,
                TypeScaleToken::HeadlineMedium,
                true,
                apply,
            ),
            headline_small: transform(
                self.headline_small,
                TypeScaleToken::HeadlineSmall,
                false,
                apply,
            ),
            title_large: transform(self.title_large, TypeScaleToken::TitleLarge, false, apply),
            title_medium: transform(self.title_medium, TypeScaleToken::TitleMedium, false, apply),
            title_small: transform(self.title_small, TypeScaleToken::TitleSmall, false, apply),
            body_large: transform(self.body_large, TypeScaleToken::BodyLarge, false, apply),
            body_medium: transform(self.body_medium, TypeScaleToken::BodyMedium, false, apply),
            body_small: transform(self.body_small, TypeScaleToken::BodySmall, true, apply),
            label_large: transform(self.label_large, TypeScaleToken::LabelLarge, false, apply),
            label_medium: transform(self.label_medium, TypeScaleToken::LabelMedium, false, apply),
            label_small: transform(self.label_small, TypeScaleToken::LabelSmall, false, apply),
        }
    }

    /// Linearly interpolates between two themes slot-wise (Flutter
    /// `TextTheme.lerp`, `text_theme.dart:673-694`). Endpoints are
    /// exact. A slot present on one side only stays that side's
    /// patch through the interior (Flutter's null rule; presence
    /// itself flips at the endpoint).
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        /// Interpolates one slot pair, keeping a slot present on only one side.
        fn lerp_slot(
            below: Option<PartialTypeStyle>,
            above: Option<PartialTypeStyle>,
            t: f32,
        ) -> Option<PartialTypeStyle> {
            match (below, above) {
                (Some(below), Some(above)) => Some(below.lerp(above, t)),
                (Some(below), None) => Some(below),
                (None, Some(above)) => Some(above),
                (None, None) => None,
            }
        }
        let t = fraction_or(t, 0.0);
        if t <= 0.0 {
            return self;
        }
        if t >= 1.0 {
            return other;
        }
        Self {
            display_large: lerp_slot(self.display_large, other.display_large, t),
            display_medium: lerp_slot(self.display_medium, other.display_medium, t),
            display_small: lerp_slot(self.display_small, other.display_small, t),
            headline_large: lerp_slot(self.headline_large, other.headline_large, t),
            headline_medium: lerp_slot(self.headline_medium, other.headline_medium, t),
            headline_small: lerp_slot(self.headline_small, other.headline_small, t),
            title_large: lerp_slot(self.title_large, other.title_large, t),
            title_medium: lerp_slot(self.title_medium, other.title_medium, t),
            title_small: lerp_slot(self.title_small, other.title_small, t),
            body_large: lerp_slot(self.body_large, other.body_large, t),
            body_medium: lerp_slot(self.body_medium, other.body_medium, t),
            body_small: lerp_slot(self.body_small, other.body_small, t),
            label_large: lerp_slot(self.label_large, other.label_large, t),
            label_medium: lerp_slot(self.label_medium, other.label_medium, t),
            label_small: lerp_slot(self.label_small, other.label_small, t),
        }
    }

    /// Optional-theme lerp for `Md3Theme::lerp` fields: two present
    /// themes lerp, one present theme survives the interior (its
    /// presence flips at the endpoints, which the caller returns
    /// verbatim), none stays `None`.
    #[must_use]
    pub fn lerp_option(below: Option<Self>, above: Option<Self>, t: f32) -> Option<Self> {
        match (below, above) {
            (Some(below), Some(above)) => Some(below.lerp(above, t)),
            (Some(below), None) => Some(below),
            (None, Some(above)) => Some(above),
            (None, None) => None,
        }
    }

    /// Resolves `token` through this theme: the slot patch applies
    /// field-wise over the token style, so unset fields inherit the
    /// token (WP-7 acceptance: merge inherits unset fields).
    ///
    /// Emphasized tokens read their baseline twin's slot. A slot
    /// weight equal to the *baseline* twin's weight (the common case
    /// of a fully-populated baseline theme) does not clobber the
    /// emphasized weight.
    ///
    /// The Bevy emphasized scale exists only on tokens and has no
    /// Flutter `TextTheme` slot, so silently losing it when a host
    /// installs the stock theme would be a regression.
    ///
    /// A slot weight that differs from the baseline twin's weight is
    /// a deliberate host choice and applies to emphasized tokens too.
    #[must_use]
    pub fn resolved_style(&self, token: TypeScaleToken) -> TypeStyle {
        let base = token.style();
        let Some(patch) = self.slot(token).cloned() else {
            return base;
        };
        let baseline_weight = token.baseline_token().style().weight;
        let mut resolved = patch.clone().apply_to(base);
        if token.is_emphasized() && patch.sanitized().weight == Some(baseline_weight) {
            resolved.weight = base.weight;
        }
        resolved
    }

    /// Resolves `token`'s slot colour (WP-28-1/MAT-04): the patch
    /// colour the typography sync writes to `TextColor`, or `None`
    /// when the slot carries none (the scheme binding then governs).
    #[must_use]
    pub fn resolved_color(&self, token: TypeScaleToken) -> Option<Color> {
        self.slot(token)
            .and_then(|patch| patch.clone().sanitized().color)
    }
}

/// Script geometry category (Flutter `ScriptCategory`,
/// `material_localizations.dart` / `typography.dart:286-293`).
///
/// Flutter picks one of the three geometry themes per locale;
/// [`Md3Typography::geometry_theme`] does the same.
///
/// Dense/tall geometry differs from English only in baseline handling
/// Bevy cannot carry (documented no-op in [`Md3TextTheme::dense`]),
/// but the category selection itself is preserved so hosts routing by
/// locale keep working when Bevy grows the field.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ScriptCategory {
    /// English-like scripts: the default metrics.
    #[default]
    EnglishLike,
    /// Dense scripts (Chinese, Japanese, Korean).
    Dense,
    /// Tall scripts (Arabic, Indic, Thai, …).
    Tall,
}

impl Md3ScriptCategory {
    /// Classifies a BCP-47-ish language tag (or bare language subtag)
    /// the way Flutter's localizations do for the common scripts:
    /// `zh`/`ja`/`ko` are dense; `ar`/`fa`/`hi`/`th`/`bn`/`ur` and the
    /// other Indic scripts are tall; everything else is English-like.
    /// This is a deliberately small table (WP-7 simplification) — the
    /// full per-locale `MaterialLocalizations.scriptCategory` table
    /// is not reproduced.
    #[must_use]
    pub fn for_language_tag(tag: &str) -> Self {
        let language = tag
            .split(['-', '_'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match language.as_str() {
            "zh" | "ja" | "ko" => Self::Dense,
            "ar" | "fa" | "hi" | "th" | "bn" | "ur" | "ta" | "te" | "ml" | "mr" | "gu" | "pa"
            | "ne" | "si" | "my" | "km" | "lo" => Self::Tall,
            _ => Self::EnglishLike,
        }
    }

    /// Classifies a foundation [`Locale`](bevy_ui_foundation::date::Locale).
    #[must_use]
    pub fn for_locale(locale: &bevy_ui_foundation::date::Locale) -> Self {
        Self::for_language_tag(locale.language())
    }
}

/// Flutter's `Typography` aggregate (`typography.dart:175-327`):
/// colour themes plus per-script geometry themes.
///
/// The `black`/`white` themes carry family and slot colours (the
/// platform variants of WP-28-1/MAT-04); the geometry themes are
/// identical metrics, differing only in baseline handling Bevy
/// cannot carry.
///
/// Hosts that need the Flutter distinction can still route by
/// [`Md3ScriptCategory`] and replace any theme wholesale.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Md3Typography {
    /// Dark-glyph colour theme (slot patches carry family + colour).
    pub black: Md3TextTheme,
    /// Light-glyph colour theme (slot patches carry family + colour).
    pub white: Md3TextTheme,
    /// English-like geometry theme.
    pub english_like: Md3TextTheme,
    /// Dense-script geometry theme (baseline difference is a no-op).
    pub dense: Md3TextTheme,
    /// Tall-script geometry theme (baseline difference is a no-op).
    pub tall: Md3TextTheme,
}

impl Md3Typography {
    /// Creates the aggregate with every theme empty (all tokens
    /// resolve from the built-in table).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds the Material 2021 aggregate (`typography.dart:175-207`):
    /// the Android `black`/`white` (`MountainView`) family/colour
    /// themes, and the English-like metrics for all three geometry
    /// themes.
    ///
    /// Flutter's factory defaults `platform` to Android; for other
    /// platforms (and for the scheme-applied slot colours of
    /// `material2021(platform:, colorScheme:)`) use
    /// [`Self::material_2021_for`].
    #[must_use]
    pub fn material_2021() -> Self {
        Self::material_2021_for(Md3TargetPlatform::Android, None)
    }

    /// Returns the geometry theme for `category` (Flutter
    /// `geometryThemeFor`, `typography.dart:287-293`).
    #[must_use]
    pub const fn geometry_theme(&self, category: Md3ScriptCategory) -> &Md3TextTheme {
        match category {
            Md3ScriptCategory::EnglishLike => &self.english_like,
            Md3ScriptCategory::Dense => &self.dense,
            Md3ScriptCategory::Tall => &self.tall,
        }
    }

    /// Resolves the effective text theme for `category` and `dark`
    /// (Flutter's `localize` merge order,
    /// `theme_data.dart:1760-1763`).
    ///
    /// The geometry theme sits *below* and the matching `black`/`white`
    /// colour theme above it, so slot colours and family intent win
    /// where set and geometry fills the rest (`typography.dart:254-284`).
    /// Host overrides layer on top through [`Self::localized_text_theme`].
    #[must_use]
    pub fn text_theme_for(&self, category: Md3ScriptCategory, dark: bool) -> Md3TextTheme {
        self.localized_text_theme(category, dark, None)
    }

    /// Returns this aggregate with the black theme replaced.
    #[must_use]
    pub fn with_black(mut self, black: Md3TextTheme) -> Self {
        self.black = black;
        self
    }

    /// Returns this aggregate with the white theme replaced.
    #[must_use]
    pub fn with_white(mut self, white: Md3TextTheme) -> Self {
        self.white = white;
        self
    }

    /// Returns this aggregate with the English-like theme replaced.
    #[must_use]
    pub fn with_english_like(mut self, english_like: Md3TextTheme) -> Self {
        self.english_like = english_like;
        self
    }

    /// Returns this aggregate with the dense theme replaced.
    #[must_use]
    pub fn with_dense(mut self, dense: Md3TextTheme) -> Self {
        self.dense = dense;
        self
    }

    /// Returns this aggregate with the tall theme replaced.
    #[must_use]
    pub fn with_tall(mut self, tall: Md3TextTheme) -> Self {
        self.tall = tall;
        self
    }

    /// Linearly interpolates all five themes (Flutter
    /// `Typography.lerp`, `typography.dart:316-327`); endpoints are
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
            black: self.black.lerp(other.black, t),
            white: self.white.lerp(other.white, t),
            english_like: self.english_like.lerp(other.english_like, t),
            dense: self.dense.lerp(other.dense, t),
            tall: self.tall.lerp(other.tall, t),
        }
    }
}

/// Binds an entity subtree to a field-wise [`PartialTypeStyle`] patch.
///
/// This is the WP-7 ancestor layer between the theme slot and the
/// legacy complete style: patches on ancestors apply root-first
/// (farthest first, nearest last), each inheriting the fields it
/// leaves unset from the layers below.
///
/// It mirrors Flutter's nested `DefaultTextStyle.merge` chain
/// (`material.dart` ambient style).
#[derive(Component, Debug, Default, Clone, PartialEq)]
pub struct ThemeTypographyPatch(pub PartialTypeStyle);

impl ThemeTypographyPatch {
    /// Creates a patch binding for `patch`.
    #[must_use]
    pub const fn new(patch: PartialTypeStyle) -> Self {
        Self(patch)
    }

    /// Returns the wrapped patch.
    #[must_use]
    pub const fn patch(&self) -> &PartialTypeStyle {
        &self.0
    }
}

/// Opt-in ambient default style for a subtree (WP-7/MAT-12).
///
/// Flutter's `Material` widget installs `textTheme.bodyMedium` as
/// the ambient `DefaultTextStyle` (`material.dart:476-477`), so raw
/// `Text` nodes inherit its geometry. The Md3 sync deliberately does
/// *not* do this unconditionally — it would overwrite host-chosen
/// `TextFont` sizes on every unbound text node.
///
/// Attaching this component opts a subtree in: unbound text nodes
/// resolve against the `BodyMedium` token (through the theme slot
/// first), then this patch field-wise. Nodes with token/custom
/// bindings ignore it.
#[derive(Component, Debug, Default, Clone, PartialEq)]
pub struct Md3DefaultTextStyle(pub PartialTypeStyle);

impl Md3DefaultTextStyle {
    /// Creates an ambient default binding for `patch`.
    #[must_use]
    pub const fn new(patch: PartialTypeStyle) -> Self {
        Self(patch)
    }

    /// Returns the wrapped patch.
    #[must_use]
    pub const fn patch(&self) -> &PartialTypeStyle {
        &self.0
    }
}

impl Md3Theme {
    /// Sets the theme-wide text theme (`ThemeData.textTheme`,
    /// `theme_data.dart` text-theme field; `None` resolves every
    /// token from the built-in table).
    pub fn set_text_theme(&mut self, text_theme: Option<Md3TextTheme>) {
        self.text_theme = text_theme;
    }

    /// Returns this theme with the text theme set (fluent builder).
    #[must_use]
    pub fn with_text_theme(mut self, text_theme: Md3TextTheme) -> Self {
        self.text_theme = Some(text_theme);
        self
    }

    /// Sets the primary text theme (`ThemeData.primaryTextTheme`,
    /// WP-28-1/MAT-04).
    ///
    /// This is a *separate* theme Flutter merges its own default under
    /// (`theme_data.dart:508-525`), and navigation surfaces (`AppBar`)
    /// read it directly through `effective_primary_text_theme`.
    ///
    /// It is deliberately *not* the typography sync's fallback any
    /// more: the sync resolves the localized `textTheme` (see
    /// [`Self::effective_text_theme`]).
    pub fn set_primary_text_theme(&mut self, text_theme: Option<Md3TextTheme>) {
        self.primary_text_theme = text_theme;
    }

    /// Returns this theme with the primary text theme set (fluent).
    #[must_use]
    pub fn with_primary_text_theme(mut self, text_theme: Md3TextTheme) -> Self {
        self.primary_text_theme = Some(text_theme);
        self
    }

    /// Returns the localized text theme the typography sync resolves
    /// through (WP-28-1/MAT-04 + WP-29-1/MAT-04, Flutter's `Theme.of` +
    /// `ThemeData.localize`, `theme.dart:136-153` +
    /// `theme_data.dart:463-525,1743-1766`):
    ///
    /// * the aggregate is [`Self::typography`] when set, otherwise
    ///   Flutter's `ThemeData` default
    ///   `Typography.material2021(platform: current, colorScheme: effective scheme)`
    ///   (`theme_data.dart:505-507`);
    /// * the `typography: None` field is the sentinel for that derived
    ///   default, so it follows the theme's effective scheme
    ///   (appearance, seed, overrides) instead of freezing colours at
    ///   construction time;
    /// * the geometry theme for [`Self::locale`](Md3Theme::locale)'s
    ///   script category is merged *below* the brightness colour theme
    ///   (`black`/`white`), which is merged below the host
    ///   [`Self::text_theme`];
    /// * host fields always win, unset fields inherit geometry, then
    ///   colour (the default thus supplies platform family and
    ///   `black`/`white` slot colours, e.g. `onSurface` in the
    ///   effective appearance).
    ///
    /// `primary_text_theme` is *not* consulted — Flutter keeps it
    /// separate (`theme_data.dart:524-525`) and `AppBar`-style
    /// surfaces read [`Self::effective_primary_text_theme`] instead.
    ///
    /// The result is owned because localization merges three layers
    /// into a fresh value; the sync recomputes it per entity from the
    /// effective (scoped/transitional/global) theme.
    ///
    /// The `Option` return is kept for API compatibility and is always
    /// `Some` since the default aggregate is always resolvable.
    #[must_use]
    pub fn effective_text_theme(&self) -> Option<Md3TextTheme> {
        Some(self.effective_text_theme_with_scheme(None))
    }

    /// Localized text theme resolved with a caller-supplied effective
    /// scheme for the `typography: None` default path.
    ///
    /// The typography sync uses this so the default aggregate reuses
    /// the shared scheme cache instead of regenerating it per entity.
    /// When a host aggregate is installed the scheme is not consulted;
    /// when none is supplied the theme's own scheme is computed.
    #[must_use]
    pub(crate) fn effective_text_theme_with_scheme(
        &self,
        scheme: Option<&Md3ColorScheme>,
    ) -> Md3TextTheme {
        let category = Md3ScriptCategory::for_locale(&self.locale);
        let font_family = self.font_family.as_deref();
        let font_family_fallback = self.effective_font_family_fallback();
        if let Some(typography) = self.typography.as_ref() {
            return typography.localized_text_theme_with_font(
                category,
                self.is_dark(),
                self.text_theme.clone(),
                font_family,
                &font_family_fallback,
            );
        }
        let scheme = scheme.copied().unwrap_or_else(|| self.color_scheme());
        Md3Typography::material_2021_for(self.effective_target_platform(), Some(&scheme))
            .localized_text_theme_with_font(
                category,
                self.is_dark(),
                self.text_theme.clone(),
                font_family,
                &font_family_fallback,
            )
    }

    /// Resolves `token` through the effective (localized) text
    /// theme (which always includes Flutter's default aggregate or
    /// the host's [`Self::typography`]).
    #[must_use]
    pub fn resolved_text_style(&self, token: TypeScaleToken) -> TypeStyle {
        self.effective_text_theme()
            .map_or_else(|| token.style(), |theme| theme.resolved_style(token))
    }

    /// Sets the theme-wide primary font family name
    /// (`ThemeData.fontFamily`, `theme_data.dart:510-517`). `None`
    /// (or a blank name, repaired on read) leaves resolution to the
    /// slot/patch families and the registry role families.
    pub fn set_font_family(&mut self, family: Option<String>) {
        self.font_family = family;
    }

    /// Returns this theme with the primary font family set (fluent).
    #[must_use]
    pub fn with_font_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// Sets the theme-wide fallback family chain
    /// (`ThemeData.fontFamilyFallback`), consulted in order after
    /// the slot/theme family; missing names are skipped by the
    /// registry (WP-7/F09).
    pub fn set_font_family_fallback(&mut self, fallbacks: Vec<String>) {
        self.font_family_fallback = fallbacks;
    }

    /// Returns this theme with the fallback family chain set (fluent).
    #[must_use]
    pub fn with_font_family_fallback(mut self, fallbacks: Vec<String>) -> Self {
        self.font_family_fallback = fallbacks;
        self
    }

    /// Returns the sanitised fallback chain (blank names dropped) —
    /// the read path the sync uses, so direct field writes cannot
    /// smuggle blank names into registry lookups.
    #[must_use]
    pub fn effective_font_family_fallback(&self) -> Vec<String> {
        self.font_family_fallback
            .iter()
            .filter(|name| !name.trim().is_empty())
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Md3ScriptCategory, Md3TextTheme, Md3TextThemeApply, Md3Typography, PartialTypeStyle,
    };
    use crate::core::assets::FontRole;
    use crate::foundations::theme::Md3Theme;
    use crate::foundations::typography::TypeScaleToken;

    #[test]
    fn merge_inherits_unset_fields_from_the_token() {
        // WP-7 acceptance + WP-30-1/MAT-27: a size-only slot patch over
        // BodyMedium keeps the token's weight (400) and tracking (0.25),
        // and keeps Flutter's line-height multiplier (`height = 1.43`,
        // `text_style.dart:133-134,1022,1035-1037`) so a 20sp size gets
        // 20 / 14 * 20 = 28.5714sp instead of the unscaled 20sp.
        let theme =
            Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_size_sp(20.0));
        let resolved = theme.resolved_style(TypeScaleToken::BodyMedium);
        assert_eq!(resolved.size_sp, 20.0);
        assert_eq!(resolved.weight, 400);
        assert_eq!(resolved.tracking_sp, 0.25);
        let expected_line = 20.0_f32 / 14.0 * 20.0;
        assert!(
            (resolved.line_height_sp - expected_line).abs() < 1.0e-4,
            "expected 28.5714sp (20 * 20/14), got {}",
            resolved.line_height_sp
        );
        // An explicit line height in the patch still wins verbatim.
        let explicit = Md3TextTheme::new().with_body_medium(
            PartialTypeStyle::new()
                .with_size_sp(20.0)
                .with_line_height_sp(24.0),
        );
        assert_eq!(
            explicit
                .resolved_style(TypeScaleToken::BodyMedium)
                .line_height_sp,
            24.0
        );
        // An empty theme resolves the raw token.
        assert_eq!(
            Md3TextTheme::new().resolved_style(TypeScaleToken::BodyMedium),
            TypeScaleToken::BodyMedium.style()
        );
    }

    #[test]
    fn geometry_merge_scales_inherited_line_height_for_size_overrides() {
        // WP-30-1/MAT-27: merging a size-only host patch over the
        // fully-populated geometry slot scales the inherited line box,
        // matching Flutter's `Theme.of().textTheme.bodyMedium.copyWith(
        // fontSize: 30)` (`height = 1.43` -> 30 * 1.4286 = 42.857sp).
        let geometry = Md3TextTheme::english_like_2021();
        let host = Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_size_sp(30.0));
        let merged = geometry.merge(host);
        let resolved = merged.resolved_style(TypeScaleToken::BodyMedium);
        assert_eq!(resolved.size_sp, 30.0);
        let expected_line = 30.0_f32 / 14.0 * 20.0;
        assert!(
            (resolved.line_height_sp - expected_line).abs() < 1.0e-4,
            "expected 42.857sp, got {}",
            resolved.line_height_sp
        );
        // The theme-level default path uses the same merge.
        let theme = Md3Theme::default().with_text_theme(
            Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_size_sp(30.0)),
        );
        let effective = theme.effective_text_theme().unwrap_or_default();
        assert!(
            (effective
                .resolved_style(TypeScaleToken::BodyMedium)
                .line_height_sp
                - expected_line)
                .abs()
                < 1.0e-4
        );
    }

    #[test]
    fn baseline_theme_resolves_every_token_bit_exactly() {
        // `englishLike2021` (`typography.dart:2097-2111`) through the
        // patch machinery must reproduce the token table values.
        let theme = Md3TextTheme::english_like_2021();
        for token in TypeScaleToken::ALL
            .into_iter()
            .filter(|token| token.is_baseline())
        {
            assert_eq!(theme.resolved_style(token), token.style(), "{token:?}");
        }
        // Emphasized weights survive a stock baseline theme (no
        // Flutter slot exists for them; see `resolved_style` docs).
        for token in TypeScaleToken::ALL
            .into_iter()
            .filter(|token| token.is_emphasized())
        {
            assert_eq!(theme.resolved_style(token), token.style(), "{token:?}");
        }
    }

    #[test]
    fn deliberate_slot_weight_still_applies_to_emphasized_tokens() {
        let theme = Md3TextTheme::new().with_title_medium(PartialTypeStyle::new().with_weight(300));
        assert_eq!(
            theme
                .resolved_style(TypeScaleToken::TitleMediumEmphasized)
                .weight,
            300
        );
        assert_eq!(
            theme.resolved_style(TypeScaleToken::TitleMedium).weight,
            300
        );
    }

    #[test]
    fn partial_lerp_endpoints_midpoint_and_one_sided_fields() {
        // Flutter `TextStyle.lerp` (`text_style.dart:1147-1336`):
        // numerics interpolate, discrete fields flip at 0.5, a field
        // set on one side only survives the interior.
        let from = PartialTypeStyle::new()
            .with_size_sp(10.0)
            .with_weight(400)
            .with_font_role(FontRole::Plain)
            .with_italic(false);
        let to = PartialTypeStyle::new()
            .with_size_sp(20.0)
            .with_weight(700)
            .with_font_role(FontRole::Brand)
            .with_font_family("Roboto");
        assert_eq!(from.clone().lerp(to.clone(), 0.0), from);
        assert_eq!(from.clone().lerp(to.clone(), 1.0), to);
        assert_eq!(from.clone().lerp(to.clone(), f32::NAN), from);
        let mid = from.clone().lerp(to.clone(), 0.5);
        assert_eq!(mid.size_sp, Some(15.0));
        assert_eq!(mid.weight, Some(550));
        assert_eq!(mid.font_role, Some(FontRole::Brand));
        assert_eq!(mid.font_family.as_deref(), Some("Roboto"));
        assert_eq!(mid.italic, Some(false), "one-sided discrete survives");
        let early = from.lerp(to, 0.25);
        assert_eq!(early.font_role, Some(FontRole::Plain));
        assert_eq!(early.font_family.as_deref(), Some("Roboto"));
    }

    #[test]
    fn text_theme_lerp_endpoints_are_exact() {
        let from = Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_size_sp(12.0));
        let to = Md3TextTheme::english_like_2021();
        assert_eq!(from.clone().lerp(to.clone(), 0.0), from);
        assert_eq!(from.clone().lerp(to.clone(), 1.0), to);
        let mid = from.lerp(to, 0.5);
        // BodyMedium size 12 (patch) -> 14 (baseline slot): midpoint 13.
        assert_eq!(mid.resolved_style(TypeScaleToken::BodyMedium).size_sp, 13.0);
    }

    #[test]
    fn merge_layers_patches_field_wise() {
        // Flutter `TextTheme.merge` (`text_theme.dart:360-381`):
        // other's set fields win, unset fields inherit.
        let base = Md3TextTheme::english_like_2021();
        let over = Md3TextTheme::new()
            .with_body_medium(PartialTypeStyle::new().with_size_sp(18.0).with_italic(true));
        let merged = base.merge(over);
        let resolved = merged.resolved_style(TypeScaleToken::BodyMedium);
        assert_eq!(resolved.size_sp, 18.0);
        assert_eq!(resolved.weight, 400, "weight inherits the base slot");
        assert_eq!(resolved.tracking_sp, 0.25);
        assert_eq!(
            merged
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|p| p.italic),
            Some(true)
        );
        // Slots the overlay never touched stay at baseline.
        assert_eq!(
            merged.resolved_style(TypeScaleToken::LabelLarge),
            TypeScaleToken::LabelLarge.style()
        );
    }

    #[test]
    fn apply_scales_present_slots_only() {
        // Flutter `TextTheme.apply` (`text_theme.dart:393-668`):
        // factors transform present styles; absent slots stay absent.
        let theme = Md3TextTheme::english_like_2021().apply(
            &Md3TextThemeApply::new()
                .with_font_size_factor(2.0)
                .with_font_size_delta(1.0)
                .with_height_factor(0.5)
                .with_font_family("Inter"),
        );
        let body = theme
            .slot(TypeScaleToken::BodyMedium)
            .cloned()
            .unwrap_or_default();
        assert_eq!(body.size_sp, Some(29.0), "14sp * 2 + 1");
        // WP-29-1/MAT-05: Flutter applies size and height factors
        // independently and renders size * height multiplier, so the
        // line box uses the post-transform size:
        // 29 * (1.43 * 0.5) = 20.735sp (`text_style.dart:1022,1035-1037`).
        assert!(
            body.line_height_sp
                .is_some_and(|line| (line - 20.735).abs() < 1.0e-4),
            "29 * (1.43 * 0.5) = 20.735, got {:?}",
            body.line_height_sp
        );
        assert_eq!(body.font_family.as_deref(), Some("Inter"));
        let sparse =
            Md3TextTheme::new().apply(&Md3TextThemeApply::new().with_font_size_factor(2.0));
        assert_eq!(sparse.slot(TypeScaleToken::BodyMedium), None);
    }

    #[test]
    fn apply_font_size_factors_rescale_the_line_height() {
        // WP-29-1/MAT-05: Flutter's `TextStyle.apply` transforms
        // `fontSize` and `height` (a multiplier) independently, then
        // layout multiplies the two (`text_style.dart:1022,1035-1037`).
        // bodyMedium is 14sp at height 1.43 (`typography.dart:2110`):
        // fontSizeFactor 2.0 -> 28sp with line box 28 * 1.43 = 40.04sp.
        let factor = Md3TextTheme::english_like_2021()
            .apply(&Md3TextThemeApply::new().with_font_size_factor(2.0));
        let factor_body = factor
            .slot(TypeScaleToken::BodyMedium)
            .cloned()
            .unwrap_or_default();
        assert_eq!(factor_body.size_sp, Some(28.0));
        assert!(
            factor_body
                .line_height_sp
                .is_some_and(|line| (line - 40.04).abs() < 1.0e-4),
            "28 * 1.43 = 40.04, got {:?}",
            factor_body.line_height_sp
        );

        // fontSizeDelta 1.0 -> 15sp with line box 15 * 1.43 = 21.45sp.
        let delta = Md3TextTheme::english_like_2021()
            .apply(&Md3TextThemeApply::new().with_font_size_delta(1.0));
        let delta_body = delta
            .slot(TypeScaleToken::BodyMedium)
            .cloned()
            .unwrap_or_default();
        assert_eq!(delta_body.size_sp, Some(15.0), "14sp + 1");
        assert!(
            delta_body
                .line_height_sp
                .is_some_and(|line| (line - 21.45).abs() < 1.0e-4),
            "15 * 1.43 = 21.45, got {:?}",
            delta_body.line_height_sp
        );

        // A custom non-baseline patch derives its multiplier from the
        // pre-transform pair (20sp / 28sp = 1.4) and scales the line
        // box with the post-transform 40sp: 40 * 1.4 = 56sp.
        let custom = Md3TextTheme::new()
            .with_body_medium(
                PartialTypeStyle::new()
                    .with_size_sp(20.0)
                    .with_line_height_sp(28.0),
            )
            .apply(&Md3TextThemeApply::new().with_font_size_factor(2.0));
        let custom_line = custom
            .slot(TypeScaleToken::BodyMedium)
            .and_then(|patch| patch.line_height_sp)
            .unwrap_or_default();
        assert!((custom_line - 56.0).abs() < 1.0e-4, "got {custom_line}");
    }

    #[test]
    fn partial_sanitizes_corrupt_fields_to_unset() {
        let patch = PartialTypeStyle {
            size_sp: Some(-4.0),
            line_height_sp: Some(f32::NAN),
            tracking_sp: Some(f32::INFINITY),
            weight: Some(0),
            font_role: None,
            font_family: Some("  ".to_owned()),
            font_family_fallback: vec![String::new(), "Roboto".to_owned()],
            italic: None,
            color: Some(bevy::color::Color::srgba(f32::NAN, 0.0, 0.0, 1.0)),
        }
        .sanitized();
        assert_eq!(patch.size_sp, None);
        assert_eq!(patch.line_height_sp, None);
        assert_eq!(patch.tracking_sp, None);
        assert_eq!(patch.weight, Some(1));
        assert_eq!(patch.font_family, None);
        assert_eq!(patch.font_family_fallback, vec!["Roboto".to_owned()]);
        assert_eq!(patch.color, None, "non-finite colour drops out");
        // Applied to a token, every corrupt field is inert except
        // the clamped weight (0 → 1, the documented sanitiser rule).
        let resolved = patch.apply_to(TypeScaleToken::BodyMedium.style());
        assert_eq!(resolved, TypeScaleToken::BodyMedium.style().with_weight(1));
    }

    #[test]
    fn typography_geometry_and_colour_layers_compose() {
        // Flutter `Typography.material2021` (`typography.dart:175-207`)
        // localizes geometry under black/white; here the family
        // intent must survive over fully-set geometry slots.
        let typography = Md3Typography::material_2021();
        let resolved = typography.text_theme_for(Md3ScriptCategory::EnglishLike, false);
        assert_eq!(
            resolved.resolved_style(TypeScaleToken::BodyMedium),
            TypeScaleToken::BodyMedium.style()
        );
        assert_eq!(
            resolved
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|patch| patch.font_family.as_deref()),
            Some("Roboto")
        );
        assert_eq!(
            typography.geometry_theme(Md3ScriptCategory::Dense),
            typography.geometry_theme(Md3ScriptCategory::EnglishLike)
        );
        assert_eq!(
            Md3ScriptCategory::for_language_tag("zh-Hans"),
            Md3ScriptCategory::Dense
        );
        assert_eq!(
            Md3ScriptCategory::for_language_tag("ar-EG"),
            Md3ScriptCategory::Tall
        );
        assert_eq!(
            Md3ScriptCategory::for_language_tag("en-US"),
            Md3ScriptCategory::EnglishLike
        );
    }

    #[test]
    fn theme_text_theme_fields_round_trip_and_lerp_endpoints() {
        // `ThemeData.textTheme`/`primaryTextTheme`/`fontFamily`/
        // `fontFamilyFallback` (`theme_data.dart`) as Md3Theme fields.
        let theme = Md3Theme::default()
            .with_text_theme(Md3TextTheme::english_like_2021())
            .with_font_family("Roboto")
            .with_font_family_fallback(vec!["Noto Sans".to_owned()]);
        assert_eq!(theme.font_family.as_deref(), Some("Roboto"));
        assert_eq!(
            theme.effective_font_family_fallback(),
            vec!["Noto Sans".to_owned()]
        );
        assert_eq!(
            theme.resolved_text_style(TypeScaleToken::BodyMedium),
            TypeScaleToken::BodyMedium.style()
        );
        let other = Md3Theme::default();
        assert_eq!(theme.clone().lerp(other.clone(), 0.0), theme);
        assert_eq!(theme.lerp(other.clone(), 1.0), other);
    }

    #[test]
    fn apply_height_delta_uses_flutter_multiplier_units() {
        // WP-28-1/MAT-05: Flutter `heightDelta` is in multiplier
        // units (`text_style.dart:1035-1037`). bodyMedium is 14sp
        // at height 1.43 (`typography.dart:2110`), so
        // heightDelta 0.2 yields 14 * 1.63 = 22.82sp — never the
        // old absolute-delta result 20.2sp.
        let theme = Md3TextTheme::english_like_2021()
            .apply(&Md3TextThemeApply::new().with_height_delta(0.2));
        let line_height_sp = theme
            .slot(TypeScaleToken::BodyMedium)
            .and_then(|patch| patch.line_height_sp)
            .unwrap_or_default();
        assert!(
            (line_height_sp - 22.82).abs() < 1.0e-4,
            "expected 22.82sp, got {line_height_sp}"
        );
        assert!(
            (theme
                .resolved_style(TypeScaleToken::BodyMedium)
                .line_height_sp
                - 22.82)
                .abs()
                < 1.0e-4
        );
        // A custom (non-baseline) patch derives its own multiplier:
        // size 20 / line 28 is height 1.4, so +0.1 gives 20 * 1.5.
        let custom = Md3TextTheme::new()
            .with_body_medium(
                PartialTypeStyle::new()
                    .with_size_sp(20.0)
                    .with_line_height_sp(28.0),
            )
            .apply(&Md3TextThemeApply::new().with_height_delta(0.1));
        let custom_line = custom
            .slot(TypeScaleToken::BodyMedium)
            .and_then(|patch| patch.line_height_sp)
            .unwrap_or_default();
        assert!((custom_line - 30.0).abs() < 1.0e-4, "got {custom_line}");
    }

    #[test]
    fn apply_font_weight_delta_shifts_the_flutter_index_ladder() {
        // WP-28-1/MAT-05: `FontWeight.values` is w100..w900
        // (`text_style.dart:1023-1028`); w500 shifted by -2 is w300.
        let shifted = Md3TextTheme::english_like_2021()
            .apply(&Md3TextThemeApply::new().with_font_weight_delta(-2));
        assert_eq!(
            shifted
                .slot(TypeScaleToken::LabelLarge)
                .and_then(|patch| patch.weight),
            Some(300),
            "w500 - 2 steps = w300"
        );
        assert_eq!(
            shifted
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|patch| patch.weight),
            Some(200),
            "w400 - 2 steps = w200"
        );
        // Clamped at the ladder ends, never wrapping or leaving it.
        let clamped_high = Md3TextTheme::english_like_2021()
            .apply(&Md3TextThemeApply::new().with_font_weight_delta(9));
        assert_eq!(
            clamped_high
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|patch| patch.weight),
            Some(900)
        );
        let clamped_low = Md3TextTheme::english_like_2021()
            .apply(&Md3TextThemeApply::new().with_font_weight_delta(-9));
        assert_eq!(
            clamped_low
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|patch| patch.weight),
            Some(100)
        );
        // Unset weights stay unset (sparse patch semantics).
        let sparse = Md3TextTheme::new()
            .with_body_medium(PartialTypeStyle::new().with_size_sp(18.0))
            .apply(&Md3TextThemeApply::new().with_font_weight_delta(2));
        assert_eq!(
            sparse
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|patch| patch.weight),
            None
        );
    }

    #[test]
    fn apply_display_and_body_colours_split_their_slot_groups() {
        // WP-28-1/MAT-05: `displayColor` -> displayLarge/Medium/
        // Small, headlineLarge/Medium, bodySmall; `bodyColor` ->
        // the rest (`text_theme.dart:386-388,412-667`).
        let display = bevy::color::Color::srgba_u8(0x11, 0x22, 0x33, 0xFF);
        let body = bevy::color::Color::srgba_u8(0xAA, 0xBB, 0xCC, 0xFF);
        let theme = Md3TextTheme::english_like_2021().apply(
            &Md3TextThemeApply::new()
                .with_display_color(display)
                .with_body_color(body),
        );
        for token in [
            TypeScaleToken::DisplayLarge,
            TypeScaleToken::DisplayMedium,
            TypeScaleToken::DisplaySmall,
            TypeScaleToken::HeadlineLarge,
            TypeScaleToken::HeadlineMedium,
            TypeScaleToken::BodySmall,
        ] {
            assert_eq!(theme.resolved_color(token), Some(display), "{token:?}");
        }
        for token in [
            TypeScaleToken::HeadlineSmall,
            TypeScaleToken::TitleLarge,
            TypeScaleToken::TitleMedium,
            TypeScaleToken::TitleSmall,
            TypeScaleToken::BodyLarge,
            TypeScaleToken::BodyMedium,
            TypeScaleToken::LabelLarge,
            TypeScaleToken::LabelMedium,
            TypeScaleToken::LabelSmall,
        ] {
            assert_eq!(theme.resolved_color(token), Some(body), "{token:?}");
        }
    }

    #[test]
    fn platform_black_white_variants_carry_family_and_slot_colours() {
        // WP-28-1/MAT-04: the five Flutter platform pairs
        // (`typography.dart:218-226,376-1383`).
        use crate::foundations::typography_aggregate::Md3TargetPlatform;

        let black54 = bevy::color::Color::srgba_u8(0, 0, 0, 0x8A);
        // Flutter `Colors.black87 = Color(0xDD000000)`
        // (`material/colors.dart:310`, WP-29-1/MAT-22).
        let black87 = bevy::color::Color::srgba_u8(0, 0, 0, 0xDD);
        let white70 = bevy::color::Color::srgba_u8(255, 255, 255, 0xB3);

        let mountain = Md3TextTheme::black_mountain_view();
        assert_eq!(
            mountain
                .slot(TypeScaleToken::DisplayLarge)
                .and_then(|patch| patch.font_family.as_deref()),
            Some("Roboto")
        );
        assert_eq!(
            mountain.resolved_color(TypeScaleToken::DisplayLarge),
            Some(black54)
        );
        assert_eq!(
            mountain.resolved_color(TypeScaleToken::BodySmall),
            Some(black54)
        );
        assert_eq!(
            mountain.resolved_color(TypeScaleToken::BodyMedium),
            Some(black87)
        );
        // The six `black87` slots of `blackMountainView`
        // (`typography.dart:408-443,450-459`, WP-29-1/MAT-22).
        for token in [
            TypeScaleToken::HeadlineSmall,
            TypeScaleToken::TitleLarge,
            TypeScaleToken::TitleMedium,
            TypeScaleToken::BodyLarge,
            TypeScaleToken::BodyMedium,
            TypeScaleToken::LabelLarge,
        ] {
            assert_eq!(
                mountain.resolved_color(token),
                Some(bevy::color::Color::srgba_u8(0, 0, 0, 0xDD)),
                "{token:?} uses black87 (alpha 0xDD)"
            );
        }
        assert_eq!(
            mountain.resolved_color(TypeScaleToken::TitleSmall),
            Some(bevy::color::Color::BLACK)
        );
        assert_eq!(
            Md3TextTheme::white_mountain_view().resolved_color(TypeScaleToken::DisplayLarge),
            Some(white70)
        );
        assert_eq!(
            Md3TextTheme::white_mountain_view().resolved_color(TypeScaleToken::BodyMedium),
            Some(bevy::color::Color::WHITE)
        );

        let redmond = Md3TextTheme::black_for_platform(Md3TargetPlatform::Windows);
        assert_eq!(
            redmond
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|patch| patch.font_family.as_deref()),
            Some("Segoe UI")
        );
        let redwood = Md3TextTheme::white_for_platform(Md3TargetPlatform::MacOs);
        assert_eq!(
            redwood
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|patch| patch.font_family.as_deref()),
            Some(".AppleSystemUIFont")
        );
        let cupertino = Md3TextTheme::black_cupertino();
        assert_eq!(
            cupertino
                .slot(TypeScaleToken::DisplayLarge)
                .and_then(|patch| patch.font_family.as_deref()),
            Some("CupertinoSystemDisplay")
        );
        assert_eq!(
            cupertino
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|patch| patch.font_family.as_deref()),
            Some("CupertinoSystemText")
        );
        // The compat constructors are the Android twins.
        assert_eq!(Md3TextTheme::black(), mountain);
        assert_eq!(
            Md3TargetPlatform::from_db_str("windows"),
            Md3TargetPlatform::Windows
        );
        assert_eq!(Md3TargetPlatform::ALL.len(), 6);
    }

    #[test]
    fn material_2021_for_applies_scheme_colours_uniformly() {
        // WP-28-1/MAT-04: `material2021(platform:, colorScheme:)`
        // applies dark/light glyph colours to *every* slot through
        // display+body (`typography.dart:197-206`).
        use crate::foundations::color::Md3ColorScheme;
        use crate::foundations::typography_aggregate::Md3TargetPlatform;

        let light = Md3ColorScheme::default_light();
        let aggregate = Md3Typography::material_2021_for(Md3TargetPlatform::Android, Some(&light));
        assert_eq!(
            aggregate.black.resolved_color(TypeScaleToken::DisplayLarge),
            Some(light.on_surface)
        );
        assert_eq!(
            aggregate.black.resolved_color(TypeScaleToken::BodyMedium),
            Some(light.on_surface)
        );
        assert_eq!(
            aggregate.white.resolved_color(TypeScaleToken::BodyMedium),
            Some(light.surface)
        );
        let dark = Md3ColorScheme::default_dark();
        let dark_aggregate =
            Md3Typography::material_2021_for(Md3TargetPlatform::Linux, Some(&dark));
        assert_eq!(
            dark_aggregate
                .black
                .resolved_color(TypeScaleToken::BodyMedium),
            Some(dark.surface)
        );
        assert_eq!(
            dark_aggregate
                .white
                .resolved_color(TypeScaleToken::BodyMedium),
            Some(dark.on_surface)
        );
        // Without a scheme the platform opacities survive.
        let plain = Md3Typography::material_2021_for(Md3TargetPlatform::Android, None);
        assert_eq!(
            plain.black.resolved_color(TypeScaleToken::DisplayLarge),
            Some(bevy::color::Color::srgba_u8(0, 0, 0, 0x8A))
        );
    }

    #[test]
    fn theme_typography_localizes_but_primary_is_not_a_fallback() {
        // WP-28-1/MAT-04: `Md3Theme.typography` localizes per
        // locale script category (dense geometry under zh), and
        // `primaryTextTheme` no longer feeds the general sync.
        let typography = Md3Typography::material_2021().with_dense(
            Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_size_sp(30.0)),
        );
        let zh = Md3Theme::default()
            .with_typography(typography.clone())
            .with_locale(bevy_ui_foundation::date::Locale::parse("zh-Hans").unwrap_or_default());
        assert_eq!(
            zh.resolved_text_style(TypeScaleToken::BodyMedium).size_sp,
            30.0
        );
        let effective = zh.effective_text_theme().unwrap_or_default();
        assert_eq!(
            effective.resolved_color(TypeScaleToken::BodyMedium),
            Some(bevy::color::Color::srgba_u8(0, 0, 0, 0xDD)),
            "black87 body colour rides under the host geometry"
        );

        let en = Md3Theme::default().with_typography(typography);
        assert_eq!(
            en.resolved_text_style(TypeScaleToken::BodyMedium).size_sp,
            14.0
        );

        // Primary only: still not a fallback for the general text
        // theme. WP-29-1/MAT-04: `effective_text_theme` now resolves
        // Flutter's default aggregate (14sp bodyMedium, black theme
        // colour), so the primary 99sp never leaks in.
        let primary_only = Md3Theme::default().with_primary_text_theme(
            Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_size_sp(99.0)),
        );
        let general = primary_only.effective_text_theme().unwrap_or_default();
        assert_eq!(
            general
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|p| p.size_sp),
            Some(14.0),
            "default geometry carries the 14sp baseline, not the primary 99sp patch"
        );
        assert_eq!(
            primary_only
                .resolved_text_style(TypeScaleToken::BodyMedium)
                .size_sp,
            14.0,
            "default token table, not the primary theme"
        );
        // But the primary reads directly, localized.
        let primary = primary_only
            .effective_primary_text_theme()
            .unwrap_or_default();
        assert_eq!(
            primary.resolved_style(TypeScaleToken::BodyMedium).size_sp,
            99.0
        );
    }

    #[test]
    fn default_typography_resolves_scheme_colours_and_family_under_host_patches() {
        // WP-29-1/MAT-04: `ThemeData` defaults `typography` to
        // `Typography.material2021(platform: platform,
        // colorScheme: colorScheme)` (`theme_data.dart:505-507`),
        // then merges the host text theme over the default colour
        // theme (`theme_data.dart:523-525`). With `typography: None`
        // the default aggregate is synthesized from the effective
        // scheme, so both appearance and overrides feed it.
        use crate::foundations::theme::ThemeMode;
        use crate::foundations::typography_aggregate::Md3TargetPlatform;

        let light = Md3Theme::default().with_mode(ThemeMode::Light);
        let light_scheme = light.color_scheme();
        let light_theme = light.effective_text_theme().unwrap_or_default();
        let body = light_theme
            .slot(TypeScaleToken::BodyMedium)
            .cloned()
            .unwrap_or_default();
        assert_eq!(body.color, Some(light_scheme.on_surface));
        assert_eq!(
            body.font_family.as_deref(),
            Md3TextTheme::black_for_platform(Md3TargetPlatform::current())
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|patch| patch.font_family.as_deref()),
            "platform default family under the host"
        );
        assert_eq!(
            light_theme.resolved_style(TypeScaleToken::BodyMedium),
            TypeScaleToken::BodyMedium.style(),
            "default geometry matches the baseline token table"
        );

        // Dark appearance: Flutter selects the white colour theme,
        // whose scheme-applied slot colour is still onSurface.
        let dark = Md3Theme::default().with_mode(ThemeMode::Dark);
        let dark_scheme = dark.color_scheme();
        assert_eq!(
            dark.effective_text_theme()
                .unwrap_or_default()
                .resolved_color(TypeScaleToken::BodyMedium),
            Some(dark_scheme.on_surface)
        );

        // Host patches merge over the default family/colour layer.
        let patched = Md3Theme::default()
            .with_mode(ThemeMode::Light)
            .with_text_theme(
                Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_size_sp(30.0)),
            );
        let effective = patched.effective_text_theme().unwrap_or_default();
        let body = effective
            .slot(TypeScaleToken::BodyMedium)
            .cloned()
            .unwrap_or_default();
        assert_eq!(body.size_sp, Some(30.0), "host patch wins");
        assert_eq!(
            body.color,
            Some(patched.color_scheme().on_surface),
            "unset host colour inherits the default black theme"
        );
        assert_eq!(
            body.font_family.as_deref(),
            Md3TextTheme::black_for_platform(Md3TargetPlatform::current())
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|patch| patch.font_family.as_deref()),
            "unset host family inherits the default platform family"
        );
    }

    #[test]
    fn primary_text_theme_defaults_follow_primary_colour_brightness() {
        // WP-29-1/MAT-04: Flutter picks the default primary text
        // theme by the *primary colour's* estimated brightness
        // (`primaryIsDark = estimateBrightnessForColor(primaryColor)
        // == dark`, threshold `(L + 0.05)^2 > 0.15`,
        // `theme_data.dart:463-466,1773-1788`), not the theme's
        // appearance, and merges the host primary theme over it.
        use crate::foundations::color::SemanticToken;
        use crate::foundations::theme::ThemeMode;
        use crate::foundations::typography_aggregate::Md3TargetPlatform;
        use bevy::color::Color;

        let dark_primary = Md3Theme::default()
            .with_mode(ThemeMode::Light)
            .with_color_override(SemanticToken::Primary, Color::BLACK);
        let scheme = dark_primary.color_scheme();
        assert_eq!(scheme.primary, Color::BLACK);
        assert_eq!(
            dark_primary
                .effective_primary_text_theme()
                .unwrap_or_default()
                .resolved_color(TypeScaleToken::BodyMedium),
            Some(scheme.surface),
            "dark primary selects the white theme (light-scheme surface slots)"
        );

        let light_primary = Md3Theme::default()
            .with_mode(ThemeMode::Light)
            .with_color_override(SemanticToken::Primary, Color::WHITE);
        let scheme = light_primary.color_scheme();
        assert_eq!(scheme.primary, Color::WHITE);
        assert_eq!(
            light_primary
                .effective_primary_text_theme()
                .unwrap_or_default()
                .resolved_color(TypeScaleToken::BodyMedium),
            Some(scheme.on_surface),
            "light primary selects the black theme (light-scheme onSurface slots)"
        );

        // Default primary layer sits under a host primary patch.
        let host = Md3Theme::default()
            .with_mode(ThemeMode::Light)
            .with_primary_text_theme(
                Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_size_sp(99.0)),
            );
        let primary = host.effective_primary_text_theme().unwrap_or_default();
        let patch = primary
            .slot(TypeScaleToken::BodyMedium)
            .cloned()
            .unwrap_or_default();
        assert_eq!(patch.size_sp, Some(99.0), "host primary patch wins");
        assert_eq!(
            patch.font_family.as_deref(),
            Md3TextTheme::white_for_platform(Md3TargetPlatform::current())
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|slot| slot.font_family.as_deref()),
            "default white-theme family stays under the host primary patch"
        );
        assert!(
            patch.color.is_some(),
            "default primary colour stays under the host primary patch"
        );

        // WP-30-1/MAT-04-Rest: in M3 dark mode the primary surface colour
        // is `colorScheme.surface` (`theme_data.dart:446-452`), so a
        // default dark theme estimates primary as dark and selects
        // `typography.white` -> light `onSurface` glyphs. The scheme's
        // `primary` role is light, which previously picked `black` and
        // left the dark surface colour on the dark theme.
        let dark = Md3Theme::default().with_mode(ThemeMode::Dark);
        let dark_scheme = dark.color_scheme();
        assert!(
            dark_scheme.is_dark,
            "dark mode generates a dark colour scheme"
        );
        assert_eq!(
            dark.effective_primary_text_theme()
                .unwrap_or_default()
                .resolved_color(TypeScaleToken::BodyMedium),
            Some(dark_scheme.on_surface),
            "dark primarySurfaceColor selects typography.white (onSurface slots)"
        );
        // Even an explicit light/dark `primary` override does not change
        // M3's dark `primarySurfaceColor = surface` selection.
        let dark_override = dark.with_color_override(SemanticToken::Primary, Color::BLACK);
        let dark_override_scheme = dark_override.color_scheme();
        assert_eq!(
            dark_override
                .effective_primary_text_theme()
                .unwrap_or_default()
                .resolved_color(TypeScaleToken::BodyMedium),
            Some(dark_override_scheme.on_surface),
            "dark theme keeps primarySurfaceColor = surface despite a primary override"
        );

        // Host `fontFamily` applies over the selected default colour theme
        // (`theme_data.dart:510-517`, MAT-23) for the primary text theme too.
        let fonted = Md3Theme::default()
            .with_mode(ThemeMode::Light)
            .with_font_family("Inter")
            .with_font_family_fallback(vec!["Noto Sans".to_owned()]);
        let primary = fonted.effective_primary_text_theme().unwrap_or_default();
        let patch = primary
            .slot(TypeScaleToken::BodyMedium)
            .cloned()
            .unwrap_or_default();
        assert_eq!(patch.font_family.as_deref(), Some("Inter"));
        assert_eq!(patch.font_family_fallback, vec!["Noto Sans".to_owned()]);
    }

    #[test]
    fn theme_font_family_overrides_default_aggregate_before_host_merge() {
        // WP-30-1/MAT-23 (`theme_data.dart:505-525`): `fontFamily` /
        // `fontFamilyFallback` apply to the selected default colour
        // theme before the host `textTheme` merges, so the platform
        // family (Roboto) is overridden by the theme family while an
        // explicit host slot family still wins.
        use crate::foundations::typography_aggregate::Md3TargetPlatform;

        let light = Md3Theme::default().with_mode(crate::foundations::theme::ThemeMode::Light);
        let plain = light.effective_text_theme().unwrap_or_default();
        assert_eq!(
            plain
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|patch| patch.font_family.as_deref()),
            Md3TextTheme::black_for_platform(Md3TargetPlatform::current())
                .slot(TypeScaleToken::BodyMedium)
                .and_then(|patch| patch.font_family.as_deref()),
            "platform default family without a theme override"
        );

        let themed = light
            .with_font_family("Inter")
            .with_font_family_fallback(vec!["Noto Sans".to_owned()]);
        let effective = themed.effective_text_theme().unwrap_or_default();
        let body = effective
            .slot(TypeScaleToken::BodyMedium)
            .cloned()
            .unwrap_or_default();
        assert_eq!(body.font_family.as_deref(), Some("Inter"));
        assert_eq!(body.font_family_fallback, vec!["Noto Sans".to_owned()]);
        assert_eq!(
            body.color,
            Some(themed.color_scheme().on_surface),
            "default scheme slot colour survives the family override"
        );

        let host_patch = Md3TextTheme::new().with_body_medium(
            PartialTypeStyle::new()
                .with_font_family("Fira Sans")
                .with_size_sp(18.0),
        );
        let with_host = themed.clone().with_text_theme(host_patch);
        let body = with_host
            .effective_text_theme()
            .unwrap_or_default()
            .slot(TypeScaleToken::BodyMedium)
            .cloned()
            .unwrap_or_default();
        assert_eq!(
            body.font_family.as_deref(),
            Some("Fira Sans"),
            "explicit host textTheme family wins over ThemeData.fontFamily"
        );
        assert_eq!(
            body.font_family_fallback,
            vec!["Noto Sans".to_owned()],
            "host patch without fallback inherits the theme fallback"
        );

        // A host-supplied typography aggregate's black/white themes are
        // also overridden by `ThemeData.fontFamily` before the merge
        // (`typography ??=` must not skip the `fontFamily` apply).
        let aggregate = Md3Typography::material_2021();
        let themed_aggregate = themed.with_typography(aggregate);
        let body = themed_aggregate
            .effective_text_theme()
            .unwrap_or_default()
            .slot(TypeScaleToken::BodyMedium)
            .cloned()
            .unwrap_or_default();
        assert_eq!(body.font_family.as_deref(), Some("Inter"));
    }

    #[test]
    fn partial_colour_merges_and_lerps() {
        // WP-28-1/MAT-04/05: patch colour inherits field-wise and
        // lerps in sRGB like Flutter's `TextStyle.lerp` colour.
        let red = bevy::color::Color::srgba_u8(0xFF, 0, 0, 255);
        let blue = bevy::color::Color::srgba_u8(0, 0, 0xFF, 255);
        let base = PartialTypeStyle::new().with_color(red).with_size_sp(10.0);
        let over = PartialTypeStyle::new().with_size_sp(12.0);
        let merged = over.merge_over_partial(base.clone());
        assert_eq!(merged.color, Some(red));
        assert_eq!(merged.size_sp, Some(12.0));
        let mid = PartialTypeStyle::new()
            .with_color(red)
            .lerp(PartialTypeStyle::new().with_color(blue), 0.5);
        assert_eq!(
            mid.color,
            Some(bevy_ui_foundation::numeric::lerp_srgba(red, blue, 0.5))
        );
        assert_eq!(base.with_color(red).color, Some(red));
    }
}
