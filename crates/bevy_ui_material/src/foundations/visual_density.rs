//! Free `VisualDensity` values and the theme-wide material tap-target size.
//!
//! Flutter models density as a free `(horizontal, vertical)` pair in
//! `-4.0..=4.0` with the presets `standard` (`0/0`), `comfortable`
//! (`-1/-1`), and `compact` (`-2/-2`) (`theme_data.dart:3183-3236`).
//!
//! It also has a platform-adaptive default: desktop platforms
//! (`linux`/`macOS`/`windows`) start `compact`, mobile platforms start
//! `standard` (`VisualDensity.defaultDensityForPlatform`,
//! `theme_data.dart:3238-3258`). [`Md3VisualDensity`] is that free value;
//! [`Md3Theme::visual_density`] carries it (see `foundations::theme`).
//!
//! [`Md3MaterialTapTargetSize`] mirrors Flutter's `MaterialTapTargetSize`
//! (`theme_data.dart:150-180`): `padded` keeps the density-adjusted
//! `48 dp` minimum interactive dimension (`constants.dart:27`,
//! `kMinInteractiveDimension = 48.0`), `shrinkWrap` imposes no minimum.
//!
//! Its platform default is `shrinkWrap` on desktop and `padded` elsewhere
//! (`theme_data.dart:403-410`).
//!
//! [`Md3Theme::visual_density`]: crate::foundations::theme::Md3Theme::visual_density

use bevy_ui_foundation::numeric::{fraction_or, lerp, non_negative_or};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Smallest density component Flutter allows (`VisualDensity.minimumDensity`,
/// `theme_data.dart:3195`).
pub const MIN_DENSITY: f32 = -4.0;

/// Largest density component Flutter allows (`VisualDensity.maximumDensity`,
/// `theme_data.dart:3198`).
pub const MAX_DENSITY: f32 = 4.0;

/// Logical pixels one density step represents (`VisualDensity.baseSizeAdjustment`
/// interval, `theme_data.dart:3307-3314`).
pub const DENSITY_INTERVAL_DP: f32 = 4.0;

/// Minimum interactive dimension in logical pixels before density adjustment
/// (Flutter `kMinInteractiveDimension`, `constants.dart:27`).
pub const MIN_INTERACTIVE_DIMENSION_DP: f32 = 48.0;

/// Returns `true` on desktop targets (Linux, macOS, Windows), mirroring
/// Flutter's `TargetPlatform` split in `defaultDensityForPlatform`
/// (`theme_data.dart:3254-3258`) and the `materialTapTargetSize` default
/// (`theme_data.dart:403-410`). Every other target (Android, iOS, Fuchsia,
/// web, …) takes the mobile default.
const fn is_desktop_platform() -> bool {
    cfg!(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "windows"
    ))
}

/// Sanitises one density component: non-finite values count as `0.0`
/// (standard), finite values clamp onto `-4.0..=4.0`
/// (`minimumDensity`/`maximumDensity`, `theme_data.dart:3195-3198`).
const fn sanitize_density_component(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(MIN_DENSITY, MAX_DENSITY)
    } else {
        0.0
    }
}

/// Free visual density: the `(horizontal, vertical)` pair every Material
/// component reads its size adjustments from (Flutter `VisualDensity`,
/// `theme_data.dart:3183-3314`).
///
/// Direct field writes are tolerated: every derived getter reads the
/// sanitised components ([`Self::sanitised`]), so an out-of-range or
/// non-finite stored value can never leak into layout. Equality compares
/// the stored fields, so prefer storing sanitised values (construct
/// through [`Self::custom`] or the presets).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Md3VisualDensity {
    /// Horizontal density component in `-4.0..=4.0` (Flutter
    /// `VisualDensity.horizontal`, default `0.0`).
    pub horizontal: f32,
    /// Vertical density component in `-4.0..=4.0` (Flutter
    /// `VisualDensity.vertical`, default `0.0`).
    pub vertical: f32,
}

impl Default for Md3VisualDensity {
    /// Flutter's `VisualDensity()` default constructor is `standard`
    /// (`0/0`, `theme_data.dart:3205`); the *theme* default is the
    /// platform-adaptive one ([`Self::ADAPTIVE_PLATFORM_DENSITY`]).
    fn default() -> Self {
        Self::STANDARD
    }
}

impl Md3VisualDensity {
    /// Flutter `VisualDensity.standard`: no adjustment (`0/0`,
    /// `theme_data.dart:3205`).
    pub const STANDARD: Self = Self {
        horizontal: 0.0,
        vertical: 0.0,
    };

    /// Flutter `VisualDensity.comfortable`: `-1/-1`
    /// (`theme_data.dart:3215`).
    pub const COMFORTABLE: Self = Self {
        horizontal: -1.0,
        vertical: -1.0,
    };

    /// Flutter `VisualDensity.compact`: `-2/-2` (`theme_data.dart:3225`).
    pub const COMPACT: Self = Self {
        horizontal: -2.0,
        vertical: -2.0,
    };

    /// The three named presets in stable order.
    pub const ALL: [Self; 3] = [Self::STANDARD, Self::COMFORTABLE, Self::COMPACT];

    /// Flutter `VisualDensity.adaptivePlatformDensity`
    /// (`theme_data.dart:3238-3258`): [`Self::COMPACT`] on desktop
    /// platforms, [`Self::STANDARD`] elsewhere.
    pub const ADAPTIVE_PLATFORM_DENSITY: Self = if is_desktop_platform() {
        Self::COMPACT
    } else {
        Self::STANDARD
    };

    /// Creates a free density pair, clamping each component onto
    /// `-4.0..=4.0` (`theme_data.dart:3195-3198`); a non-finite component
    /// counts as `0.0`.
    #[must_use]
    pub const fn custom(horizontal: f32, vertical: f32) -> Self {
        Self {
            horizontal: sanitize_density_component(horizontal),
            vertical: sanitize_density_component(vertical),
        }
    }

    /// Returns this density with both components sanitised (see the
    /// struct docs); every derived getter applies this first.
    #[must_use]
    pub const fn sanitised(self) -> Self {
        Self::custom(self.horizontal, self.vertical)
    }

    /// Sanitised horizontal component (`0.0` standard, `-1.0`
    /// comfortable, `-2.0` compact; `theme_data.dart:3203-3228`).
    #[must_use]
    pub const fn horizontal(self) -> f32 {
        sanitize_density_component(self.horizontal)
    }

    /// Sanitised vertical component (`0.0` standard, `-1.0`
    /// comfortable, `-2.0` compact; `theme_data.dart:3203-3228`).
    #[must_use]
    pub const fn vertical(self) -> f32 {
        sanitize_density_component(self.vertical)
    }

    /// Returns `true` when both sanitised components are `0.0`
    /// ([`Self::STANDARD`], Flutter `VisualDensity.standard`).
    #[must_use]
    pub const fn is_standard(self) -> bool {
        self.horizontal().to_bits() == 0.0f32.to_bits()
            && self.vertical().to_bits() == 0.0f32.to_bits()
    }

    /// Returns `true` when both sanitised components are `-2.0`
    /// ([`Self::COMPACT`], Flutter `VisualDensity.compact`).
    #[must_use]
    pub const fn is_compact(self) -> bool {
        self.horizontal().to_bits() == (-2.0f32).to_bits()
            && self.vertical().to_bits() == (-2.0f32).to_bits()
    }

    /// Flutter's `baseSizeAdjustment` (`theme_data.dart:3307-3314`): each
    /// component's delta in logical pixels, `(horizontal * 4, vertical * 4)`.
    #[must_use]
    pub const fn base_size_adjustment_dp(self) -> (f32, f32) {
        (
            self.horizontal() * DENSITY_INTERVAL_DP,
            self.vertical() * DENSITY_INTERVAL_DP,
        )
    }

    /// Horizontal minimum-size delta in logical pixels (`horizontal * 4`,
    /// `theme_data.dart:3307-3314`).
    #[must_use]
    pub const fn min_size_delta_x_dp(self) -> f32 {
        self.horizontal() * DENSITY_INTERVAL_DP
    }

    /// Vertical minimum-size delta in logical pixels (`vertical * 4`,
    /// `theme_data.dart:3307-3314`).
    #[must_use]
    pub const fn min_size_delta_y_dp(self) -> f32 {
        self.vertical() * DENSITY_INTERVAL_DP
    }

    /// Legacy symmetric minimum-size delta: the *vertical* delta
    /// ([`Self::min_size_delta_y_dp`]). The former two-preset enum was
    /// symmetric by construction, so one scalar served both axes; with
    /// free asymmetric densities prefer the per-axis deltas.
    #[must_use]
    pub const fn min_size_delta_dp(self) -> f32 {
        self.min_size_delta_y_dp()
    }

    /// Density-adjusted padded tap-target width: `48 dp` plus the
    /// horizontal delta (standard `48`, comfortable `44`, compact `40`;
    /// Flutter `kMinInteractiveDimension`, `constants.dart:27`, adjusted by
    /// `baseSizeAdjustment.dx`, `theme_data.dart:3307-3314`).
    #[must_use]
    pub const fn tap_target_width_dp(self) -> f32 {
        (MIN_INTERACTIVE_DIMENSION_DP + self.min_size_delta_x_dp()).max(0.0)
    }

    /// Density-adjusted padded tap-target height: `48 dp` plus the
    /// vertical delta (standard `48`, comfortable `44`, compact `40`).
    #[must_use]
    pub const fn tap_target_height_dp(self) -> f32 {
        (MIN_INTERACTIVE_DIMENSION_DP + self.min_size_delta_y_dp()).max(0.0)
    }

    /// Legacy symmetric tap target: the *height* target
    /// ([`Self::tap_target_height_dp`]); prefer the per-axis targets for
    /// asymmetric densities.
    #[must_use]
    pub const fn tap_target_dp(self) -> f32 {
        self.tap_target_height_dp()
    }

    /// Vertical padding delta in logical pixels (`vertical * 4`), clamped
    /// at `0` by callers: Flutter adds the full density `dy` to each
    /// vertical padding edge and clamps the result at zero, while the
    /// horizontal `dx` never reduces padding
    /// (`button_style_button.dart:456,500-506`).
    #[must_use]
    pub const fn vertical_padding_delta_dp(self) -> f32 {
        self.min_size_delta_y_dp()
    }

    /// Vertical size adjustment in logical pixels (`vertical * 4`): the
    /// amount `RenderListTile` adds to its default tile height
    /// (`list_tile.dart:1493-1500`), so a compact tile is 8 dp shorter
    /// than the standard tier and a comfortable one 4 dp shorter.
    #[must_use]
    pub const fn height_adjustment_dp(self) -> f32 {
        self.min_size_delta_y_dp()
    }

    /// Horizontal-gap adjustment in logical pixels: Flutter's effective
    /// title gap is `horizontalTitleGap + visualDensity.horizontal * 2.0`
    /// (`list_tile.dart:1407`).
    #[must_use]
    pub const fn horizontal_gap_adjustment_dp(self) -> f32 {
        self.horizontal() * 2.0
    }

    /// Applies the density deltas to a minimum `(width, height)`, clamped
    /// at zero — the unbounded-maximum form of Flutter's
    /// `VisualDensity.effectiveConstraints` (`theme_data.dart:3326-3345`).
    /// A non-finite or negative input size counts as `0.0`.
    #[must_use]
    pub fn effective_min_size_dp(self, width_dp: f32, height_dp: f32) -> (f32, f32) {
        let (delta_x, delta_y) = self.base_size_adjustment_dp();
        (
            (non_negative_or(width_dp, 0.0) + delta_x).max(0.0),
            (non_negative_or(height_dp, 0.0) + delta_y).max(0.0),
        )
    }

    /// Linearly interpolates between two densities (Flutter
    /// `VisualDensity.lerp`, `theme_data.dart:3316-3324`). `t` clamps to
    /// `0.0..=1.0` (non-finite counts as `0.0`), matching the crate's
    /// other lerp helpers; endpoints are exact.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = fraction_or(t, 0.0).clamp(0.0, 1.0);
        Self::custom(
            lerp(self.horizontal(), other.horizontal(), t),
            lerp(self.vertical(), other.vertical(), t),
        )
    }
}

/// Deprecated two-preset density enum, superseded by [`Md3VisualDensity`].
///
/// It was moved from `foundations::theme` in WP-24-5 (re-exported at the
/// historical path) when the component-theme fields landed there. The free
/// [`Md3VisualDensity`] value (`foundations::visual_density`, Flutter
/// `VisualDensity` `theme_data.dart:3183-3236`) replaces it.
///
/// Migration:
/// * `Md3ThemeDensity::Standard` → [`Md3VisualDensity::STANDARD`]
/// * `Md3ThemeDensity::Compact` → [`Md3VisualDensity::COMPACT`]
/// * or `Md3VisualDensity::from(density)` for dynamic values.
///
/// [`crate::foundations::theme::Md3Theme::visual_density`] now carries the
/// free value, so hosts can also set comfortable (`-1/-1`) and arbitrary
/// asymmetric pairs in `-4.0..=4.0`.
#[deprecated(
    note = "use Md3VisualDensity (STANDARD/COMFORTABLE/COMPACT/custom) instead; Md3Theme.visual_density now carries the free value (WP-3)"
)]
#[allow(
    deprecated,
    reason = "variant definitions of the deprecated enum itself (WP-3)"
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[non_exhaustive]
pub enum Md3ThemeDensity {
    /// Standard density: no adjustment (Flutter `VisualDensity.standard`).
    #[default]
    Standard,
    /// Compact density for dense desktop panels (Flutter
    /// `VisualDensity.compact`, `-2/-2`).
    Compact,
}

#[allow(
    deprecated,
    reason = "the deprecated enum's own compat surface (WP-3 migration)"
)]
impl Md3ThemeDensity {
    /// Every preset in stable order.
    pub const ALL: [Self; 2] = [Self::Standard, Self::Compact];

    /// Returns `true` for [`Self::Compact`].
    #[must_use]
    pub const fn is_compact(self) -> bool {
        matches!(self, Self::Compact)
    }

    /// Horizontal `VisualDensity` value (`theme_data.dart:3203-3228`).
    ///
    /// `0.0` for [`Self::Standard`], `-2.0` for [`Self::Compact`].
    /// Consumers that follow Flutter's density term (for example the
    /// menu row padding, `menu_anchor.dart:4196-4225`) read the raw
    /// value instead of the derived size deltas below.
    #[must_use]
    pub const fn horizontal(self) -> f32 {
        match self {
            Self::Standard => 0.0,
            Self::Compact => -2.0,
        }
    }

    /// Vertical `VisualDensity` value (`theme_data.dart:3203-3228`):
    /// `0.0` for [`Self::Standard`], `-2.0` for [`Self::Compact`].
    #[must_use]
    pub const fn vertical(self) -> f32 {
        match self {
            Self::Standard => 0.0,
            Self::Compact => -2.0,
        }
    }

    /// Minimum-size adjustment in logical pixels, applied to both axes
    /// (Flutter density `-2` lowers a `64x40` minimum to `56x32`).
    #[must_use]
    pub const fn min_size_delta_dp(self) -> f32 {
        match self {
            Self::Standard => 0.0,
            Self::Compact => -8.0,
        }
    }

    /// Padded tap-target footprint in logical pixels (`48` standard,
    /// `40` compact), mirroring Flutter's density-adjusted
    /// `kMinInteractiveDimension`.
    #[must_use]
    pub const fn tap_target_dp(self) -> f32 {
        match self {
            Self::Standard => 48.0,
            Self::Compact => 40.0,
        }
    }

    /// Vertical padding adjustment in logical pixels, clamped at `0` by
    /// callers (Flutter adds the density `dy` to the padding and clamps
    /// the result at zero; the horizontal `dx` never reduces padding).
    /// `dy` is the full `vertical * 4` size adjustment
    /// (`theme_data.dart:3307-3314`, applied at
    /// `button_style_button.dart:456,500-506`), so compact (`-2`) lowers
    /// vertical padding by `8 dp` — the same value
    /// [`Md3VisualDensity::vertical_padding_delta_dp`] reports for the
    /// migrated preset.
    #[must_use]
    pub const fn vertical_padding_delta_dp(self) -> f32 {
        match self {
            Self::Standard => 0.0,
            Self::Compact => -8.0,
        }
    }
}

/// Migration bridge from the former two-preset density enum:
/// `Md3ThemeDensity::Standard` → [`Md3VisualDensity::STANDARD`],
/// `Md3ThemeDensity::Compact` → [`Md3VisualDensity::COMPACT`].
#[allow(
    deprecated,
    reason = "the From bridge is the sanctioned migration path off the deprecated preset enum (WP-3)"
)]
impl From<Md3ThemeDensity> for Md3VisualDensity {
    fn from(density: Md3ThemeDensity) -> Self {
        match density {
            Md3ThemeDensity::Standard => Self::STANDARD,
            Md3ThemeDensity::Compact => Self::COMPACT,
        }
    }
}

/// Theme-wide minimum tap-target policy (Flutter `MaterialTapTargetSize`,
/// `theme_data.dart:150-180`).
///
/// Per-widget builder tap-target types (`Md3TapTargetSize` in the button
/// and toggle builders) stay the per-surface override; this theme field is
/// the default enforcement finds in `Md3Theme` (touch-target enforcement
/// in `core::a11y`), mirroring how Flutter resolves
/// `widget style ?? theme.materialTapTargetSize`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[non_exhaustive]
pub enum Md3MaterialTapTargetSize {
    /// Footprint padded to the density-adjusted 48 dp minimum (Flutter
    /// `padded`, the mobile default, `theme_data.dart:404-406`).
    Padded,
    /// Footprint equals the painted size; no minimum is enforced (Flutter
    /// `shrinkWrap`, the desktop default, `theme_data.dart:407-409`).
    ShrinkWrap,
}

impl Md3MaterialTapTargetSize {
    /// Flutter's platform default (`theme_data.dart:400-410`):
    /// [`Self::ShrinkWrap`] on desktop platforms, [`Self::Padded`]
    /// elsewhere.
    pub const PLATFORM_DEFAULT: Self = if is_desktop_platform() {
        Self::ShrinkWrap
    } else {
        Self::Padded
    };

    /// Every variant in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Padded, Self::ShrinkWrap];

    /// Returns `true` for [`Self::ShrinkWrap`].
    #[must_use]
    pub const fn is_shrink_wrap(self) -> bool {
        matches!(self, Self::ShrinkWrap)
    }

    /// Returns `true` when this policy enforces a minimum tap target
    /// ([`Self::Padded`]).
    #[must_use]
    pub const fn enforces_minimum(self) -> bool {
        !self.is_shrink_wrap()
    }

    /// Minimum layout footprint this policy enforces under `density`:
    /// `0` (no minimum) while shrink-wrapped, otherwise the density's
    /// padded tap target ([`Md3VisualDensity::tap_target_dp`]).
    #[must_use]
    pub const fn footprint_min_dp(self, density: Md3VisualDensity) -> f32 {
        match self {
            Self::ShrinkWrap => 0.0,
            Self::Padded => density.tap_target_dp(),
        }
    }
}

impl Default for Md3MaterialTapTargetSize {
    /// The platform default ([`Self::PLATFORM_DEFAULT`]), like Flutter's
    /// `ThemeData` constructor default (`theme_data.dart:403-410`).
    fn default() -> Self {
        Self::PLATFORM_DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_DENSITY, MIN_DENSITY, Md3MaterialTapTargetSize, Md3VisualDensity};

    #[test]
    fn presets_match_flutter_visual_density() {
        // theme_data.dart:3205 standard (0,0), :3215 comfortable (-1,-1),
        // :3225 compact (-2,-2).
        assert_eq!(Md3VisualDensity::STANDARD.horizontal(), 0.0);
        assert_eq!(Md3VisualDensity::STANDARD.vertical(), 0.0);
        assert_eq!(Md3VisualDensity::COMFORTABLE.horizontal(), -1.0);
        assert_eq!(Md3VisualDensity::COMFORTABLE.vertical(), -1.0);
        assert_eq!(Md3VisualDensity::COMPACT.horizontal(), -2.0);
        assert_eq!(Md3VisualDensity::COMPACT.vertical(), -2.0);
        assert_eq!(Md3VisualDensity::default(), Md3VisualDensity::STANDARD);
        assert!(Md3VisualDensity::STANDARD.is_standard());
        assert!(Md3VisualDensity::COMPACT.is_compact());
        assert!(!Md3VisualDensity::COMFORTABLE.is_standard());
        assert!(!Md3VisualDensity::COMFORTABLE.is_compact());
    }

    #[test]
    fn custom_clamps_to_the_flutter_range_and_repairs_non_finite() {
        // minimumDensity -4 / maximumDensity 4 (theme_data.dart:3195-3198).
        assert_eq!(MIN_DENSITY.to_bits(), (-4.0f32).to_bits());
        assert_eq!(MAX_DENSITY.to_bits(), 4.0f32.to_bits());
        assert_eq!(
            Md3VisualDensity::custom(99.0, -99.0),
            Md3VisualDensity {
                horizontal: 4.0,
                vertical: -4.0,
            }
        );
        assert_eq!(
            Md3VisualDensity::custom(f32::NAN, f32::INFINITY),
            Md3VisualDensity::STANDARD
        );
        // Direct field writes are repaired on read through the getters.
        let stored = Md3VisualDensity {
            horizontal: 42.0,
            vertical: f32::NAN,
        };
        assert_eq!(stored.horizontal(), 4.0);
        assert_eq!(stored.vertical(), 0.0);
        assert_eq!(stored.sanitised(), Md3VisualDensity::custom(4.0, 0.0));
    }

    #[test]
    fn tap_targets_are_48_44_40_and_asymmetric_per_axis() {
        // kMinInteractiveDimension 48 (constants.dart:27) plus the
        // baseSizeAdjustment delta (h*4 / v*4, theme_data.dart:3307-3314):
        // standard 48, comfortable 44, compact 40.
        assert_eq!(Md3VisualDensity::STANDARD.tap_target_dp(), 48.0);
        assert_eq!(Md3VisualDensity::COMFORTABLE.tap_target_dp(), 44.0);
        assert_eq!(Md3VisualDensity::COMPACT.tap_target_dp(), 40.0);
        assert_eq!(Md3VisualDensity::STANDARD.tap_target_width_dp(), 48.0);
        assert_eq!(Md3VisualDensity::COMFORTABLE.tap_target_height_dp(), 44.0);

        // Asymmetric custom density: +1 horizontal widens by 4 dp, -2
        // vertical shrinks by 8 dp, independently per axis.
        let asymmetric = Md3VisualDensity::custom(1.0, -2.0);
        assert_eq!(asymmetric.tap_target_width_dp(), 52.0);
        assert_eq!(asymmetric.tap_target_height_dp(), 40.0);
        assert_eq!(asymmetric.min_size_delta_x_dp(), 4.0);
        assert_eq!(asymmetric.min_size_delta_y_dp(), -8.0);
        assert_eq!(asymmetric.vertical_padding_delta_dp(), -8.0);
        assert_eq!(asymmetric.height_adjustment_dp(), -8.0);
        assert_eq!(asymmetric.horizontal_gap_adjustment_dp(), 2.0);
        assert_eq!(asymmetric.base_size_adjustment_dp(), (4.0, -8.0));
        // The legacy symmetric accessors read the vertical axis.
        assert_eq!(asymmetric.min_size_delta_dp(), -8.0);
        assert_eq!(asymmetric.tap_target_dp(), 40.0);
        assert_eq!(asymmetric.effective_min_size_dp(64.0, 40.0), (68.0, 32.0));
        // effectiveConstraints clamps at zero (theme_data.dart:3326-3345).
        assert_eq!(
            Md3VisualDensity::COMPACT.effective_min_size_dp(4.0, 4.0),
            (0.0, 0.0)
        );
    }

    #[test]
    fn lerp_is_continuous_through_the_comfortable_preset() {
        // VisualDensity.lerp is linear per component
        // (theme_data.dart:3316-3324): the standard->compact midpoint is
        // exactly the comfortable preset.
        assert_eq!(
            Md3VisualDensity::STANDARD.lerp(Md3VisualDensity::COMPACT, 0.5),
            Md3VisualDensity::COMFORTABLE
        );
        assert_eq!(
            Md3VisualDensity::STANDARD.lerp(Md3VisualDensity::COMPACT, 0.25),
            Md3VisualDensity::custom(-0.5, -0.5)
        );
        assert_eq!(
            Md3VisualDensity::COMPACT.lerp(Md3VisualDensity::STANDARD, 0.0),
            Md3VisualDensity::COMPACT
        );
        assert_eq!(
            Md3VisualDensity::COMPACT.lerp(Md3VisualDensity::STANDARD, 1.0),
            Md3VisualDensity::STANDARD
        );
        assert_eq!(
            Md3VisualDensity::STANDARD.lerp(Md3VisualDensity::COMPACT, f32::NAN),
            Md3VisualDensity::STANDARD
        );
    }

    #[test]
    #[allow(
        deprecated,
        reason = "pins the deprecated-enum migration bridge (WP-3)"
    )]
    fn from_theme_density_round_trips_both_presets() {
        use crate::foundations::theme::Md3ThemeDensity;

        assert_eq!(
            Md3VisualDensity::from(Md3ThemeDensity::Standard),
            Md3VisualDensity::STANDARD
        );
        assert_eq!(
            Md3VisualDensity::from(Md3ThemeDensity::Compact),
            Md3VisualDensity::COMPACT
        );
        // The deprecated enum's derived deltas agree with the migrated
        // free values: compact `dy` is the full `-2 * 4 = -8 dp`
        // (`theme_data.dart:3307-3314`).
        assert_eq!(
            Md3ThemeDensity::Compact.vertical_padding_delta_dp(),
            Md3VisualDensity::COMPACT.vertical_padding_delta_dp()
        );
        assert_eq!(Md3ThemeDensity::Compact.vertical_padding_delta_dp(), -8.0);
        assert_eq!(
            Md3ThemeDensity::Compact.min_size_delta_dp(),
            Md3VisualDensity::COMPACT.min_size_delta_y_dp()
        );
        assert_eq!(
            Md3ThemeDensity::Compact.tap_target_dp(),
            Md3VisualDensity::COMPACT.tap_target_dp()
        );
    }

    #[test]
    fn platform_defaults_follow_desktop_vs_mobile() {
        // defaultDensityForPlatform (theme_data.dart:3254-3258) and the
        // materialTapTargetSize default (theme_data.dart:403-410) share
        // the desktop/mobile split.
        if cfg!(any(
            target_os = "linux",
            target_os = "macos",
            target_os = "windows"
        )) {
            assert_eq!(
                Md3VisualDensity::ADAPTIVE_PLATFORM_DENSITY,
                Md3VisualDensity::COMPACT
            );
            assert_eq!(
                Md3MaterialTapTargetSize::PLATFORM_DEFAULT,
                Md3MaterialTapTargetSize::ShrinkWrap
            );
        } else {
            assert_eq!(
                Md3VisualDensity::ADAPTIVE_PLATFORM_DENSITY,
                Md3VisualDensity::STANDARD
            );
            assert_eq!(
                Md3MaterialTapTargetSize::PLATFORM_DEFAULT,
                Md3MaterialTapTargetSize::Padded
            );
        }
        assert_eq!(
            Md3MaterialTapTargetSize::default(),
            Md3MaterialTapTargetSize::PLATFORM_DEFAULT
        );
    }

    #[test]
    fn tap_target_size_footprint_respects_density_and_shrink_wrap() {
        assert_eq!(
            Md3MaterialTapTargetSize::Padded.footprint_min_dp(Md3VisualDensity::STANDARD),
            48.0
        );
        assert_eq!(
            Md3MaterialTapTargetSize::Padded.footprint_min_dp(Md3VisualDensity::COMPACT),
            40.0
        );
        assert_eq!(
            Md3MaterialTapTargetSize::ShrinkWrap.footprint_min_dp(Md3VisualDensity::STANDARD),
            0.0
        );
        assert!(Md3MaterialTapTargetSize::Padded.enforces_minimum());
        assert!(!Md3MaterialTapTargetSize::ShrinkWrap.enforces_minimum());
        assert!(Md3MaterialTapTargetSize::ShrinkWrap.is_shrink_wrap());
    }
}
