//! Material Design 3 elevation tokens.
//!
//! Elevation levels map to the six official shadow heights in
//! device-independent pixels. Hover and focus raise an element by one level,
//! clamped at [`ElevationLevel::Level5`].
//!
//! Material Design 3 expresses elevation primarily through the surface
//! container ladder and a surface tint; [`apply_surface_tint`] implements
//! Flutter's `ElevationOverlay.applySurfaceTint` opacity table without storing
//! a separate `SurfaceTint` semantic token.

use bevy_ui_foundation::flutter_box_shadow;
use bevy_ui_foundation::flutter_draw_shadow;
use bevy_ui_foundation::numeric::{fraction_or, non_negative_or};
use std::collections::HashSet;

use bevy::color::{Alpha, Color};
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::Changed;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::math::Vec2;
use bevy::prelude::Component;
use bevy::ui::BoxShadow;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{
    Md3SchemeCache, Md3Theme, SchemeCache, ancestor_in_entity_set, cached_color_scheme,
    resolve_scheme,
};
use crate::foundations::theme_scope::{ThemeScope, effective_theme_for_entity_opt};
use crate::foundations::theme_transition::Md3TransitionalTheme;

/// One of the six Material Design 3 elevation levels.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum ElevationLevel {
    /// Resting surface, `0 dp`.
    #[default]
    Level0,
    /// Raised surface, `1 dp`.
    Level1,
    /// Menu / card, `3 dp`.
    Level2,
    /// FAB / sheet, `6 dp`.
    Level3,
    /// Menu, `8 dp`.
    Level4,
    /// Modal / navigation drawer, `12 dp`.
    Level5,
}

impl ElevationLevel {
    /// Every level in ascending order.
    pub const ALL: [Self; 6] = [
        Self::Level0,
        Self::Level1,
        Self::Level2,
        Self::Level3,
        Self::Level4,
        Self::Level5,
    ];

    /// Returns the elevation height in device-independent pixels.
    #[must_use]
    pub const fn dp(self) -> f32 {
        match self {
            Self::Level0 => 0.0,
            Self::Level1 => 1.0,
            Self::Level2 => 3.0,
            Self::Level3 => 6.0,
            Self::Level4 => 8.0,
            Self::Level5 => 12.0,
        }
    }

    /// Returns the discrete level nearest a continuous elevation in
    /// `dp` (midpoint ties go to the higher level; non-finite and
    /// negative input collapse to [`Self::Level0`]).
    ///
    /// Flutter takes elevation as a free `double` (`card.dart:185`,
    /// `popup_menu.dart:1813-1838`, `bottom_sheet.dart:199`); hosts
    /// that need an exact in-between height such as 2, 4, or 10 dp
    /// bind one through [`ThemeElevation::at_dp`] instead — this
    /// helper only supplies the level half of that binding.
    #[must_use]
    pub const fn nearest(dp: f32) -> Self {
        if !dp.is_finite() || dp < 0.5 {
            Self::Level0
        } else if dp < 2.0 {
            Self::Level1
        } else if dp < 4.5 {
            Self::Level2
        } else if dp < 7.0 {
            Self::Level3
        } else if dp < 10.0 {
            Self::Level4
        } else {
            Self::Level5
        }
    }

    /// Returns the level nearest the linearly interpolated elevation height
    /// at `t`.
    ///
    /// `t` is clamped to `0.0..=1.0` (non-finite counts as `0.0`) and the
    /// endpoints are exact. This mirrors Flutter's continuous `lerpDouble` on
    /// elevation values (`theme_data.dart` › `CardThemeData.lerp` et al.)
    /// projected onto the six discrete levels: the interpolated `dp` height
    /// picks the closest level, and exact ties go to the higher level (the
    /// `t < 0.5` midpoint rule applied to heights).
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = fraction_or(t, 0.0);
        if t <= 0.0 {
            return self;
        }
        if t >= 1.0 {
            return other;
        }
        let target = (other.dp() - self.dp()).mul_add(t, self.dp());
        let mut best = Self::Level0;
        let mut best_distance = f32::INFINITY;
        for level in Self::ALL {
            let distance = (level.dp() - target).abs();
            // `<=` keeps the higher level on an exact tie.
            if distance <= best_distance {
                best = level;
                best_distance = distance;
            }
        }
        best
    }

    /// Returns the next level up, saturating at [`Self::Level5`].
    ///
    /// Used for hover and focus feedback.
    #[must_use]
    pub const fn elevate_one(self) -> Self {
        match self {
            Self::Level0 => Self::Level1,
            Self::Level1 => Self::Level2,
            Self::Level2 => Self::Level3,
            Self::Level3 => Self::Level4,
            Self::Level4 | Self::Level5 => Self::Level5,
        }
    }

    /// Returns the Material 3 surface-tint opacity for this level.
    ///
    /// Source: Flutter `material/elevation_overlay.dart` ›
    /// `_surfaceTintElevationOpacities` (`0.0`, `0.05`, `0.08`, `0.11`,
    /// `0.12`, `0.14` for levels 0 to 5).
    #[must_use]
    pub const fn surface_tint_opacity(self) -> f32 {
        match self {
            Self::Level0 => 0.0,
            Self::Level1 => 0.05,
            Self::Level2 => 0.08,
            Self::Level3 => 0.11,
            Self::Level4 => 0.12,
            Self::Level5 => 0.14,
        }
    }

    /// Builds the `bevy_ui` drop shadow for this level.
    ///
    /// Flutter's `Material` (and with it cards, buttons, dialogs, FABs)
    /// and `PhysicalModel` paint their elevation with
    /// `Canvas.drawShadow`, not with `BoxShadow`s: Skia draws a centred
    /// ambient shadow plus a spot shadow projected from a light above
    /// the surface. [`Self::box_shadow_at_dp`] therefore delegates to
    /// `bevy_ui_foundation::flutter_draw_shadow`, which rebuilds that
    /// ambient + spot model as two Bevy layers (alphas `0.039`/`0.25`
    /// of `shadow_color`, tonal-adjusted; see that function for the
    /// calibrated geometry).
    ///
    /// The colour's own alpha scales both layer alphas, so a fully
    /// transparent colour (`Color::NONE`, Flutter's
    /// `Colors.transparent` shadow default for M3 dialogs) builds
    /// invisible layers. [`Self::Level0`] renders no shadow at all,
    /// which `bevy_ui` expresses as an empty [`BoxShadow`].
    ///
    /// Widgets that in Flutter really paint `BoxShadow`s from the
    /// `kElevationToShadow` table (the `DropdownButton` menu, the
    /// switch thumb) do not belong here; they use
    /// [`Self::box_shadow_table_at_dp`] instead.
    #[must_use]
    pub fn box_shadow(self, shadow_color: Color) -> BoxShadow {
        flutter_draw_shadow(self.dp(), shadow_color)
    }

    /// Builds the drop shadow for a continuous elevation in `dp`.
    ///
    /// Material animates elevation changes (for example a `1 → 3 dp` hover
    /// raise on an elevated button) instead of snapping them. The
    /// `drawShadow` model behind [`Self::box_shadow`] is linear in `dp`
    /// (see `flutter_draw_shadow`), so every intermediate height of a
    /// 200 ms hover/press tween paints the shadow Flutter paints at
    /// that height, with no anchor kinks.
    ///
    /// The discrete M3 [`Self::box_shadow`] levels delegate to the same
    /// model at their [`Self::dp`]. Non-finite or non-positive values
    /// return the empty [`BoxShadow`]; there is no upper clamp, matching
    /// `drawShadow`'s linear growth with elevation.
    #[must_use]
    pub fn box_shadow_at_dp(dp: f32, shadow_color: Color) -> BoxShadow {
        flutter_draw_shadow(dp, shadow_color)
    }

    /// Builds the drop shadow from Flutter's `kElevationToShadow`
    /// `BoxShadow` table (`material/shadows.dart`) at a continuous
    /// elevation in `dp`, converted with
    /// `bevy_ui_foundation::flutter_box_shadow`.
    ///
    /// This is **not** the `Material` elevation shadow: only widgets
    /// that paint real `BoxShadow`s from the table use it — in Flutter
    /// the `DropdownButton` menu (`dropdown.dart` ›
    /// `_DropdownMenuPainter`, elevation `8` by default) and the
    /// switch thumb (`switch.dart` › `thumbShadow`, `kElevationToShadow[0]`
    /// under M3, `[1]` under M2). Every `Material`/`PhysicalModel`
    /// elevation goes through [`Self::box_shadow_at_dp`] instead.
    ///
    /// Between the table's anchors (0/1/2/3/4/6/8/9/12/16/24 dp) the
    /// `(alpha, y, spread, blur)` tokens interpolate linearly, like
    /// Flutter's `BoxShadow.lerpList`; values at or below zero return
    /// the empty [`BoxShadow`], values above `24 dp` clamp to the
    /// 24 dp anchor. The colour's own alpha scales each layer alpha
    /// before the conversion, as a Flutter `BoxShadow` colour would.
    #[must_use]
    pub fn box_shadow_table_at_dp(dp: f32, shadow_color: Color) -> BoxShadow {
        if !dp.is_finite() || dp <= 0.0 {
            return BoxShadow::default();
        }
        let dp = dp.min(24.0);

        let (lower_dp, upper_dp) = bracket_anchors(dp);
        let span = upper_dp - lower_dp;
        let t = if span > 0.0 {
            ((dp - lower_dp) / span).clamp(0.0, 1.0)
        } else {
            1.0
        };

        // Interpolate the Flutter tokens layer by layer, then convert
        // each resulting BoxShadow to Bevy values.
        let lower_layers = anchor_layers(lower_dp);
        let upper_layers = anchor_layers(upper_dp);
        let count = lower_layers.len().max(upper_layers.len());
        let layer_at = |layers: &[(f32, f32, f32, f32)], index: usize| {
            layers.get(index).copied().unwrap_or((0.0, 0.0, 0.0, 0.0))
        };
        let lerp = |start: f32, end: f32| (end - start).mul_add(t, start);

        BoxShadow(
            (0..count)
                .map(|index| {
                    let (lower_alpha, lower_y, lower_spread, lower_blur) =
                        layer_at(lower_layers, index);
                    let (upper_alpha, upper_y, upper_spread, upper_blur) =
                        layer_at(upper_layers, index);
                    flutter_box_shadow(
                        shadow_color
                            .with_alpha(shadow_color.alpha() * lerp(lower_alpha, upper_alpha)),
                        Vec2::new(0.0, lerp(lower_y, upper_y)),
                        lerp(lower_blur, upper_blur),
                        lerp(lower_spread, upper_spread),
                    )
                })
                .collect(),
        )
    }
}

/// Flutter `kElevationToShadow` anchor elevations (`material/shadows.dart`).
const ELEVATION_ANCHOR_DPS: [f32; 11] = [0.0, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 9.0, 12.0, 16.0, 24.0];

/// Returns the `(alpha, y_offset, spread, blur)` layers for one anchor
/// elevation, transcribed from Flutter's `kElevationToShadow`
/// (`material/shadows.dart`): umbra `0x33` (0.20), penumbra `0x24` (0.14),
/// ambient `0x1F` (0.12); omitted spreads are `0.0`.
const fn anchor_layers(dp: f32) -> &'static [(f32, f32, f32, f32)] {
    match dp {
        1.0 => &[
            (0.20, 2.0, -1.0, 1.0),
            (0.14, 1.0, 0.0, 1.0),
            (0.12, 1.0, 0.0, 3.0),
        ],
        2.0 => &[
            (0.20, 3.0, -2.0, 1.0),
            (0.14, 2.0, 0.0, 2.0),
            (0.12, 1.0, 0.0, 5.0),
        ],
        3.0 => &[
            (0.20, 3.0, -2.0, 3.0),
            (0.14, 3.0, 0.0, 4.0),
            (0.12, 1.0, 0.0, 8.0),
        ],
        4.0 => &[
            (0.20, 2.0, -1.0, 4.0),
            (0.14, 4.0, 0.0, 5.0),
            (0.12, 1.0, 0.0, 10.0),
        ],
        6.0 => &[
            (0.20, 3.0, -1.0, 5.0),
            (0.14, 6.0, 0.0, 10.0),
            (0.12, 1.0, 0.0, 18.0),
        ],
        8.0 => &[
            (0.20, 5.0, -3.0, 5.0),
            (0.14, 8.0, 1.0, 10.0),
            (0.12, 3.0, 2.0, 14.0),
        ],
        9.0 => &[
            (0.20, 5.0, -3.0, 6.0),
            (0.14, 9.0, 1.0, 12.0),
            (0.12, 3.0, 2.0, 16.0),
        ],
        12.0 => &[
            (0.20, 7.0, -4.0, 8.0),
            (0.14, 12.0, 2.0, 17.0),
            (0.12, 5.0, 4.0, 22.0),
        ],
        16.0 => &[
            (0.20, 8.0, -5.0, 10.0),
            (0.14, 16.0, 2.0, 24.0),
            (0.12, 6.0, 5.0, 30.0),
        ],
        24.0 => &[
            (0.20, 11.0, -7.0, 15.0),
            (0.14, 24.0, 3.0, 38.0),
            (0.12, 9.0, 8.0, 46.0),
        ],
        _ => &[],
    }
}

/// Returns the anchor pair bracketing a continuous elevation already
/// clamped to `0.0..=24.0`; exact anchors bracket onto themselves.
const fn bracket_anchors(dp: f32) -> (f32, f32) {
    let mut lower = 0.0_f32;
    let mut upper = 24.0_f32;
    let mut index = 0;
    while index < ELEVATION_ANCHOR_DPS.len() {
        let anchor = ELEVATION_ANCHOR_DPS[index];
        if anchor <= dp {
            lower = anchor;
        }
        if anchor >= dp {
            upper = anchor;
            break;
        }
        index += 1;
    }
    (lower, upper)
}

/// Returns the pair of discrete levels bracketing a continuous elevation.
///
/// `dp` is assumed already clamped to `0.0..=12.0`; exact levels bracket
/// onto themselves as `(level, level)`.
const fn bracket_levels(dp: f32) -> (ElevationLevel, ElevationLevel) {
    let mut lower = ElevationLevel::Level0;
    let mut upper = ElevationLevel::Level5;
    let mut index = 0;
    while index < ElevationLevel::ALL.len() {
        let level = ElevationLevel::ALL[index];
        if level.dp() <= dp {
            lower = level;
        }
        if level.dp() >= dp {
            upper = level;
            break;
        }
        index += 1;
    }
    (lower, upper)
}

/// Returns the Material 3 surface-tint opacity for a continuous elevation.
///
/// Interpolates the six-level table of
/// [`ElevationLevel::surface_tint_opacity`] and clamps outside `0..=12 dp`.
#[must_use]
pub fn surface_tint_opacity_at_dp(dp: f32) -> f32 {
    if !dp.is_finite() || dp <= 0.0 {
        return 0.0;
    }
    let dp = dp.min(ElevationLevel::Level5.dp());
    let (lower, upper) = bracket_levels(dp);
    let span = upper.dp() - lower.dp();
    let t = if span > 0.0 {
        ((dp - lower.dp()) / span).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let lower_opacity = lower.surface_tint_opacity();
    (upper.surface_tint_opacity() - lower_opacity).mul_add(t, lower_opacity)
}

/// Applies the Material 3 surface tint at `elevation_dp`.
///
/// Mirrors Flutter `ElevationOverlay.applySurfaceTint`
/// (`material/elevation_overlay.dart:31-38`): a `None` tint, or one exactly
/// `Colors.transparent` ([`Color::NONE`]), returns `surface` unchanged.
///
/// Otherwise the tint — its alpha *replaced* by the elevation-derived opacity
/// (`surfaceTint.withOpacity(opacity)`, RGB kept) — is composited *over* the
/// surface with premultiplied source-over alpha blending (Flutter's
/// `Color.alphaBlend`).
///
/// For opaque colours this reproduces the previous `Color::mix` result; for
/// translucent inputs the result alpha and channels follow source-over instead
/// of a straight channel lerp. A tint whose alpha is `0` but whose RGB is not
/// black still applies (Flutter's equality check is against
/// `Colors.transparent` exactly).
#[must_use]
pub fn apply_surface_tint(surface: Color, surface_tint: Option<Color>, elevation_dp: f32) -> Color {
    let Some(tint) = surface_tint else {
        return surface;
    };
    if tint == Color::NONE {
        return surface;
    }
    let opacity = surface_tint_opacity_at_dp(elevation_dp);
    if opacity <= 0.0 {
        return surface;
    }
    // Blend in sRGB space (Flutter `Color.alphaBlend` operates on the
    // stored components; this also keeps the opaque case identical to
    // the previous `Color::mix` result).
    let surface_srgba = surface.to_srgba();
    let tint_srgba = tint.to_srgba();
    // Flutter `withOpacity` replaces the tint alpha outright; it does
    // not scale the tint's own alpha (`elevation_overlay.dart:33-36`).
    let foreground_alpha = opacity;
    let background_alpha = surface_srgba.alpha;
    let out_alpha = background_alpha.mul_add(1.0 - foreground_alpha, foreground_alpha);
    if out_alpha <= 0.0 {
        return Color::NONE;
    }
    let background_weight = background_alpha * (1.0 - foreground_alpha);
    let blend = |foreground: f32, background: f32| {
        background.mul_add(background_weight, foreground * foreground_alpha) / out_alpha
    };
    Color::from(bevy::color::Srgba {
        red: blend(tint_srgba.red, surface_srgba.red),
        green: blend(tint_srgba.green, surface_srgba.green),
        blue: blend(tint_srgba.blue, surface_srgba.blue),
        alpha: out_alpha,
    })
}

/// Binds an entity's shadow height to an [`ElevationLevel`], optionally
/// at a continuous `dp` height between levels.
///
/// Flutter's `elevation` is a free `double` (`card.dart:185`, `dialog.dart`,
/// `bottom_sheet.dart:199`, `popup_menu.dart:1813-1838`): intermediate
/// heights such as 2, 4, or 10 dp are ordinary values, not the six M3 rungs.
///
/// [`Self::new`] keeps the discrete level (the historical binding);
/// [`Self::at_dp`] carries the exact height in [`Self::override_dp`] alongside
/// the nearest level, and the shadow sync resolves the override through
/// [`ElevationLevel::box_shadow_at_dp`] — Flutter's `drawShadow`
/// ambient + spot model at exactly that height (or through
/// [`ElevationLevel::box_shadow_table_at_dp`] on entities carrying
/// [`ThemeElevationBoxShadowTable`]).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ThemeElevation {
    /// Discrete M3 level half of the binding (nearest level for a
    /// continuous override).
    pub level: ElevationLevel,
    /// Exact continuous height in `dp`, when bound through
    /// [`Self::at_dp`]; `None` resolves to [`Self::level`]'s height.
    pub override_dp: Option<f32>,
}

impl ThemeElevation {
    /// Creates a discrete elevation binding at `level`.
    #[must_use]
    pub const fn new(level: ElevationLevel) -> Self {
        Self {
            level,
            override_dp: None,
        }
    }

    /// Creates a continuous elevation binding at exactly `dp`.
    ///
    /// Non-finite or negative input collapses to `0.0` dp. The level
    /// half is [`ElevationLevel::nearest`] of the sanitised height;
    /// hover/focus raises ([`Self::hovered`]) operate on that level
    /// and clear the override.
    #[must_use]
    pub const fn at_dp(dp: f32) -> Self {
        let dp = non_negative_or(dp, 0.0);
        Self {
            level: ElevationLevel::nearest(dp),
            override_dp: Some(dp),
        }
    }

    /// Returns the discrete level half of the binding.
    #[must_use]
    pub const fn level(self) -> ElevationLevel {
        self.level
    }

    /// Returns `true` when this binding carries a continuous height.
    #[must_use]
    pub const fn is_continuous(self) -> bool {
        self.override_dp.is_some()
    }

    /// Returns the shadow height in `dp` (the continuous override when
    /// present, otherwise the level's height).
    #[must_use]
    pub const fn dp(self) -> f32 {
        match self.override_dp {
            Some(dp) => dp,
            None => self.level.dp(),
        }
    }

    /// Returns the binding raised by one level, clamped at level 5.
    ///
    /// A continuous override clears: the raised binding is the next
    /// discrete level above the binding's level half.
    #[must_use]
    pub const fn hovered(self) -> Self {
        Self::new(self.level.elevate_one())
    }
}

impl From<ElevationLevel> for ThemeElevation {
    fn from(level: ElevationLevel) -> Self {
        Self::new(level)
    }
}

impl From<f32> for ThemeElevation {
    fn from(dp: f32) -> Self {
        Self::at_dp(dp)
    }
}

/// Per-entity shadow colour overriding the theme's shadow role.
///
/// Flutter's `Material.shadowColor` is a per-widget property: the M3 dialog
/// defaults it to `Colors.transparent`
/// (`_DialogDefaultsM3.shadowColor`, `material/dialog.dart`), so a basic
/// dialog carries its 6 dp elevation with no painted shadow.
///
/// Entities spawn this component next to their [`ThemeElevation`] when they
/// need that behaviour; [`sync_theme_elevation_shadows_system`] then builds
/// the shadow from this colour instead of the theme's shadow role, and a
/// fully transparent colour suppresses the shadow layer entirely (no
/// `BoxShadow` component is written), exactly like
/// [`ElevationLevel::Level0`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct ThemeShadowColor(pub Color);

impl ThemeShadowColor {
    /// Creates a shadow-colour binding.
    #[must_use]
    pub const fn new(color: Color) -> Self {
        Self(color)
    }

    /// Returns the bound shadow colour.
    #[must_use]
    pub const fn color(self) -> Color {
        self.0
    }

    /// Returns `true` when this colour paints no shadow.
    ///
    /// A non-finite or zero alpha collapses to invisible, matching the
    /// sanitisation elsewhere in the crate.
    #[must_use]
    pub fn is_transparent(self) -> bool {
        !self.0.alpha().is_finite() || self.0.alpha() <= f32::EPSILON
    }
}

/// Marks a [`ThemeElevation`] entity whose shadow Flutter paints from
/// the `kElevationToShadow` `BoxShadow` table instead of `drawShadow`.
///
/// Almost every elevation in Flutter goes through `Material` /
/// `PhysicalModel` and therefore `Canvas.drawShadow` (ambient + spot,
/// [`ElevationLevel::box_shadow_at_dp`]). The exceptions are widgets
/// that paint a `BoxDecoration`-style shadow list verbatim:
///
/// * the `DropdownButton` menu (`dropdown.dart` ›
///   `_DropdownMenuPainter`: `boxShadow: kElevationToShadow[elevation]`),
/// * the switch thumb (`switch.dart` › `thumbShadow`:
///   `kElevationToShadow[0]` under M3, `[1]` under M2, painted as
///   `BoxShadow`s in `_paintCupertinoThumbShadowAndBorder` style).
///
/// Entities spawn this marker next to their [`ThemeElevation`] for
/// those cases; [`sync_theme_elevation_shadows_system`] then builds
/// the shadow through [`ElevationLevel::box_shadow_table_at_dp`].
/// Popup menus, `MenuAnchor`/`DropdownMenu` panels, cards, dialogs
/// and buttons do **not** carry it — in Flutter they are `Material`s.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ThemeElevationBoxShadowTable;

/// Keeps [`BoxShadow`] in sync with [`ThemeElevation`] and [`Md3Theme`].
///
/// Entities with a non-zero [`ThemeElevation`] receive a [`BoxShadow`] built by
/// [`ElevationLevel::box_shadow_at_dp`] at the binding's effective height
/// (continuous overrides included) using the theme's shadow role — or by
/// [`ElevationLevel::box_shadow_table_at_dp`] when the entity carries
/// [`ThemeElevationBoxShadowTable`]. When the entity also binds a
/// [`ThemeShadowColor`], that override wins instead
/// (Flutter's per-widget `Material.shadowColor`; M3 dialogs bind a transparent
/// one, so their elevation paints no shadow).
///
/// The shadow role resolves per entity like `Theme.of` (nearest `ThemeScope`,
/// then the transitional theme, then the global resource). Existing shadows are
/// rewritten only when the level, the override, or the theme changed, and a
/// value is written only when it differs from the expected one, so idle frames
/// stay write-free. Level 0 entities keep no shadow component at all.
///
/// The system only touches ECS data and therefore runs in fully headless apps
/// without render, window, or asset resources.
pub fn sync_theme_elevation_shadows_system(
    theme: Res<Md3Theme>,
    transitional_theme: Option<Res<Md3TransitionalTheme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    mut commands: Commands,
    parents: Query<&ChildOf>,
    scopes: Query<&ThemeScope>,
    changed_scopes: Query<Entity, Changed<ThemeScope>>,
    mut removed_scopes: RemovedComponents<ThemeScope>,
    mut elevations: Query<(
        Entity,
        Ref<ThemeElevation>,
        Option<Ref<ThemeShadowColor>>,
        Option<Ref<ThemeElevationBoxShadowTable>>,
        Option<&mut BoxShadow>,
    )>,
) {
    let theme_changed = theme.is_changed()
        || scheme_cache.is_none()
        || transitional_theme.as_ref().is_some_and(Res::is_changed)
        || transitional_theme
            .as_deref()
            .is_some_and(Md3TransitionalTheme::is_active);
    // Scope roots whose ThemeScope changed or was removed this
    // frame (WP-24-4): their subtrees re-resolve the shadow role
    // against the new nearest scope.
    let mut scope_changed: HashSet<Entity> = changed_scopes.iter().collect();
    scope_changed.extend(removed_scopes.read());
    // The theme shadow role is the same for every unscoped entity
    // in this run; resolve it lazily once instead of per entity
    // (without a shared scheme cache, `resolve_scheme` regenerates
    // the full scheme). Scoped/transitional entities resolve
    // through the one-entry `scoped_cache` cell instead.
    let mut theme_shadow_role: Option<Color> = None;
    let mut scoped_cache: SchemeCache = None;

    for (entity, level, shadow_color, table_shadow, shadow) in &mut elevations {
        let elevation = *level;
        // Zero height — and a fully transparent shadow-colour override —
        // is the absence of a shadow: it must remove any component this
        // system (the owner of `BoxShadow` for `ThemeElevation`
        // entities) previously wrote, and idle shadowless entities
        // without one must not be revisited every frame.
        let shadow_suppressed = elevation.dp() <= f32::EPSILON
            || shadow_color.as_deref().is_some_and(|c| c.is_transparent());
        let override_changed = shadow_color.as_ref().is_some_and(DetectChanges::is_changed);
        let table_changed = table_shadow.as_ref().is_some_and(DetectChanges::is_changed);
        let needs_update = theme_changed
            || level.is_changed()
            || override_changed
            || table_changed
            || ancestor_in_entity_set(entity, &scope_changed, &parents)
            || (shadow.is_none() && !shadow_suppressed)
            || (shadow.is_some() && shadow_suppressed);
        if !needs_update {
            continue;
        }

        if shadow_suppressed {
            if shadow.is_some() {
                commands.entity(entity).remove::<BoxShadow>();
            }
            continue;
        }

        let shadow_role = shadow_color.as_deref().map_or_else(
            || {
                effective_theme_for_entity_opt(
                    entity,
                    &scopes,
                    &parents,
                    transitional_theme.as_deref(),
                    None,
                )
                .map_or_else(
                    || {
                        *theme_shadow_role.get_or_insert_with(|| {
                            resolve_scheme(&theme, scheme_cache.as_deref_mut())
                                .color(SemanticToken::Shadow)
                        })
                    },
                    |effective| {
                        cached_color_scheme(&effective, &mut scoped_cache)
                            .color(SemanticToken::Shadow)
                    },
                )
            },
            |override_color| override_color.color(),
        );
        let expected = if table_shadow.is_some() {
            ElevationLevel::box_shadow_table_at_dp(elevation.dp(), shadow_role)
        } else {
            ElevationLevel::box_shadow_at_dp(elevation.dp(), shadow_role)
        };

        if shadow.is_none() {
            commands.entity(entity).insert(expected);
        } else if let Some(mut shadow) = shadow
            && *shadow != expected
        {
            *shadow = expected;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ElevationLevel, ThemeElevation, ThemeShadowColor, apply_surface_tint,
        surface_tint_opacity_at_dp,
    };
    use bevy::color::{Alpha, Color, Mix as _};
    use bevy::ui::Val;

    #[test]
    fn levels_match_the_m3_shadow_heights() {
        let expected = [
            (ElevationLevel::Level0, 0.0),
            (ElevationLevel::Level1, 1.0),
            (ElevationLevel::Level2, 3.0),
            (ElevationLevel::Level3, 6.0),
            (ElevationLevel::Level4, 8.0),
            (ElevationLevel::Level5, 12.0),
        ];
        assert_eq!(ElevationLevel::ALL.len(), expected.len());
        for (level, dp) in expected {
            assert_eq!(level.dp(), dp);
        }
    }

    #[test]
    #[allow(
        clippy::panic,
        reason = "unit-test helper extracts pixel geometry; a non-pixel variant must fail the test"
    )]
    fn continuous_binding_carries_the_exact_dp_height() {
        // Flutter `elevation` is a free double (`card.dart:185`): 2, 4,
        // and 10 dp are exact bindings, not the nearest M3 rung. The
        // level half is the nearest level (ties up); the shadow resolves
        // at the exact height through the drawShadow model.
        for (dp, level) in [
            (2.0, ElevationLevel::Level2),
            (4.0, ElevationLevel::Level2),
            (10.0, ElevationLevel::Level5),
        ] {
            let binding = ThemeElevation::at_dp(dp);
            assert_eq!(binding.dp(), dp);
            assert_eq!(binding.level(), level);
            assert!(binding.is_continuous());
            assert_eq!(binding.level, level);
        }
        // 2 dp paints the drawShadow model at exactly 2 dp (centred
        // ambient, spot projected to y = 1.2986 * 2) — not the discrete
        // Level2 (3 dp) shadow, which the nearest-level half alone
        // would produce.
        let shadow =
            ElevationLevel::box_shadow_at_dp(ThemeElevation::at_dp(2.0).dp(), Color::BLACK);
        let ys: Vec<f32> = shadow
            .0
            .iter()
            .map(|layer| match layer.y_offset {
                Val::Px(px) => px,
                other => panic!("expected pixel geometry, got {other:?}"),
            })
            .collect();
        assert_eq!(ys.len(), 2, "ambient + spot");
        assert_eq!(ys[0], 0.0, "ambient is centred");
        assert!(
            (ys[1] - 2.5972).abs() < 1e-3,
            "spot offset at 2 dp: {}",
            ys[1]
        );
        assert_ne!(
            shadow,
            ElevationLevel::Level2.box_shadow(Color::BLACK),
            "2 dp must not collapse onto the 3 dp level shadow"
        );
        // Sanitisation: negative/non-finite collapse to 0 dp.
        assert_eq!(ThemeElevation::at_dp(-3.0).dp(), 0.0);
        assert_eq!(ThemeElevation::at_dp(f32::NAN).dp(), 0.0);
        // Hover raises the level half and clears the override.
        let hovered = ThemeElevation::at_dp(2.0).hovered();
        assert_eq!(hovered.level(), ElevationLevel::Level3);
        assert!(!hovered.is_continuous());
        assert_eq!(hovered.dp(), 6.0);
    }

    #[test]
    fn elevate_one_saturates_at_level_five() {
        assert_eq!(ElevationLevel::Level0.elevate_one(), ElevationLevel::Level1);
        assert_eq!(ElevationLevel::Level4.elevate_one(), ElevationLevel::Level5);
        assert_eq!(ElevationLevel::Level5.elevate_one(), ElevationLevel::Level5);
        assert_eq!(
            ThemeElevation::new(ElevationLevel::Level5).hovered().dp(),
            12.0
        );
    }

    #[test]
    fn level_zero_builds_an_empty_shadow() {
        assert_eq!(ElevationLevel::Level0.box_shadow(Color::BLACK).0.len(), 0);
    }

    #[test]
    #[allow(
        clippy::panic,
        reason = "unit-test helper extracts pixel geometry; a non-pixel variant must fail the test"
    )]
    fn continuous_elevation_paints_draw_shadow_layers() {
        // Flutter `Material` elevation is `Canvas.drawShadow`, not the
        // `kElevationToShadow` table: a centred ambient layer plus a
        // spot layer projected down. Pin the calibrated geometry at
        // the parity-measured heights (1/3/6/12 dp):
        // (dp, ambient sigma, ambient spread, spot sigma, spot spread,
        // spot y). The old table model painted three umbra/penumbra/
        // ambient BoxShadow layers here and fails this pin.
        let expected: [(f32, f32, f32, f32, f32, f32); 4] = [
            (1.0, 0.5861, -0.2161, 0.8393, -0.1972, 1.2986),
            (3.0, 0.9447, 0.4169, 2.8705, -0.5972, 3.8958),
            (6.0, 1.4826, 1.3664, 5.9173, -1.1972, 7.7916),
            (12.0, 2.5584, 3.2654, 12.0109, -2.3972, 15.5832),
        ];
        let px = |value: &Val| match value {
            Val::Px(px) => *px,
            other => panic!("expected pixel geometry, got {other:?}"),
        };
        let linear = |alpha: f32| 1.0 - (1.0 - alpha).powf(2.2);
        for (dp, amb_sigma, amb_spread, spot_sigma, spot_spread, spot_y) in expected {
            let shadow = ElevationLevel::box_shadow_at_dp(dp, Color::BLACK);
            assert_eq!(shadow.0.len(), 2, "{dp} dp layer count");
            let (ambient, spot) = (&shadow.0[0], &shadow.0[1]);
            assert!(
                (ambient.color.alpha() - linear(0.039)).abs() < 1e-6,
                "{dp} dp ambient alpha"
            );
            assert!(
                (spot.color.alpha() - linear(0.25)).abs() < 1e-6,
                "{dp} dp spot alpha"
            );
            assert_eq!(px(&ambient.y_offset), 0.0, "{dp} dp ambient y");
            assert!(
                (px(&ambient.blur_radius) - amb_sigma).abs() < 1e-3,
                "{dp} dp ambient sigma"
            );
            assert!(
                (px(&ambient.spread_radius) - amb_spread).abs() < 1e-3,
                "{dp} dp ambient spread"
            );
            assert!((px(&spot.y_offset) - spot_y).abs() < 1e-3, "{dp} dp spot y");
            assert!(
                (px(&spot.spread_radius) - spot_spread).abs() < 1e-3,
                "{dp} dp spot spread"
            );
            assert!(
                (px(&spot.blur_radius) - spot_sigma).abs() < 1e-3,
                "{dp} dp spot sigma"
            );
            assert_eq!(spot.x_offset, Val::Px(0.0));
        }
        assert_eq!(
            ElevationLevel::box_shadow_at_dp(0.0, Color::BLACK).0.len(),
            0
        );
        // No upper clamp: drawShadow grows linearly past the old table's
        // 24 dp anchor instead of saturating there.
        let at_24 = ElevationLevel::box_shadow_at_dp(24.0, Color::BLACK);
        let at_99 = ElevationLevel::box_shadow_at_dp(99.0, Color::BLACK);
        assert_ne!(at_99, at_24, "99 dp must not clamp to the 24 dp shadow");
    }

    #[test]
    #[allow(
        clippy::panic,
        reason = "unit-test helper extracts pixel geometry; a non-pixel variant must fail the test"
    )]
    fn continuous_elevation_has_no_anchor_kinks() {
        // Hover/press tweens sample every intermediate height, so the
        // painted geometry must move steadily: quarter-dp steps change
        // every parameter by at most its per-dp slope, and the second
        // difference vanishes at the old table anchors (1/2/3/4/6 dp),
        // where the former anchor interpolation kinked.
        let px = |value: &Val| match value {
            Val::Px(px) => *px,
            other => panic!("expected pixel geometry, got {other:?}"),
        };
        let spot = |dp: f32| {
            let shadow = ElevationLevel::box_shadow_at_dp(dp, Color::BLACK);
            [
                px(&shadow.0[1].blur_radius),
                px(&shadow.0[1].spread_radius),
                px(&shadow.0[1].y_offset),
            ]
        };
        let mut previous = spot(0.5);
        let mut dp = 0.5;
        for _ in 1..=46 {
            dp += 0.25;
            let current = spot(dp);
            for (now, before) in current.iter().zip(previous.iter()) {
                assert!(
                    (now - before).abs() <= 0.45,
                    "jump at {dp} dp: {before} -> {now}"
                );
            }
            previous = current;
        }
        for anchor in [1.0_f32, 2.0, 3.0, 4.0, 6.0] {
            let [blur, spread, y] = spot(anchor);
            let [blur_lo, spread_lo, y_lo] = spot(anchor - 0.25);
            let [blur_hi, spread_hi, y_hi] = spot(anchor + 0.25);
            assert!(
                (2.0_f32.mul_add(-blur, blur_hi) + blur_lo).abs() < 1e-3,
                "blur kink at {anchor} dp"
            );
            assert!(
                (2.0_f32.mul_add(-spread, spread_hi) + spread_lo).abs() < 1e-3,
                "spread kink at {anchor} dp"
            );
            assert!(
                (2.0_f32.mul_add(-y, y_hi) + y_lo).abs() < 1e-3,
                "offset kink at {anchor} dp"
            );
        }
        // Between levels the spot offset interpolates strictly
        // (the 1 -> 3 dp hover raise passes through 2 dp).
        let mid_y = px(&ElevationLevel::box_shadow_at_dp(2.0, Color::BLACK).0[1].y_offset);
        let one_y = px(&ElevationLevel::Level1.box_shadow(Color::BLACK).0[1].y_offset);
        let two_y = px(&ElevationLevel::Level2.box_shadow(Color::BLACK).0[1].y_offset);
        assert!(
            mid_y > one_y && mid_y < two_y,
            "2 dp spot offset interpolates: {mid_y}"
        );
    }

    #[test]
    fn shadow_colour_alpha_scales_the_layer_alphas() {
        // Flutter's M3 dialog shadow colour is transparent
        // (`_DialogDefaultsM3.shadowColor`, `material/dialog.dart`):
        // the colour's own alpha multiplies each drawShadow factor
        // (ambient 0.039, spot 0.25), so transparent builds invisible
        // layers and a half-alpha colour halves the sRGB alphas
        // (stored alphas are the linear-space conversions) .
        let transparent = ElevationLevel::Level3.box_shadow(Color::NONE);
        assert!(transparent.0.iter().all(|layer| layer.color.alpha() == 0.0));
        let linear = |alpha: f32| 1.0 - (1.0 - alpha).powf(2.2);
        let half = ElevationLevel::Level3.box_shadow(Color::BLACK.with_alpha(0.5));
        assert!((half.0[0].color.alpha() - linear(0.039 * 0.5)).abs() < 1e-6);
        assert!((half.0[1].color.alpha() - linear(0.25 * 0.5)).abs() < 1e-6);
        assert!(
            ThemeShadowColor::new(Color::NONE).is_transparent(),
            "fully transparent counts as shadowless"
        );
        assert!(!ThemeShadowColor::new(Color::BLACK).is_transparent());
    }

    #[test]
    fn raised_levels_build_their_shadow_layers() {
        // Every raised level paints Flutter's drawShadow pair
        // (ambient + spot); only level 0 is shadowless.
        let expected = [
            (ElevationLevel::Level1, 2),
            (ElevationLevel::Level2, 2),
            (ElevationLevel::Level3, 2),
            (ElevationLevel::Level4, 2),
            (ElevationLevel::Level5, 2),
        ];
        for (level, layers) in expected {
            assert_eq!(level.box_shadow(Color::BLACK).0.len(), layers, "{level:?}");
        }
    }

    #[test]
    fn discrete_levels_match_the_continuous_anchors() {
        // Single source of truth: every discrete level's shadow is
        // exactly the continuous drawShadow model at the level's dp —
        // `Level2` (3 dp) included.
        for level in ElevationLevel::ALL {
            assert_eq!(
                level.box_shadow(Color::BLACK),
                ElevationLevel::box_shadow_at_dp(level.dp(), Color::BLACK),
                "{level:?} at {} dp",
                level.dp()
            );
        }
    }

    #[test]
    #[allow(
        clippy::panic,
        reason = "unit-test helper extracts pixel geometry; a non-pixel variant must fail the test"
    )]
    #[allow(
        clippy::too_many_lines,
        reason = "the ten-anchor Flutter table pin is one cohesive transcription check"
    )]
    fn elevation_table_converts_k_elevation_to_shadow() {
        // The genuine BoxShadow widgets (DropdownButton menu, switch
        // thumb) keep Flutter's exact `kElevationToShadow` tokens
        // (`material/shadows.dart`): (alpha, y, spread, blur) per
        // layer, umbra / penumbra / ambient — converted to Bevy values
        // (linear-space alpha, radius-to-sigma blur), not passed
        // through raw.
        let anchors: [(f32, [(f32, f32, f32, f32); 3]); 10] = [
            (
                1.0,
                [
                    (0.20, 2.0, -1.0, 1.0),
                    (0.14, 1.0, 0.0, 1.0),
                    (0.12, 1.0, 0.0, 3.0),
                ],
            ),
            (
                2.0,
                [
                    (0.20, 3.0, -2.0, 1.0),
                    (0.14, 2.0, 0.0, 2.0),
                    (0.12, 1.0, 0.0, 5.0),
                ],
            ),
            (
                3.0,
                [
                    (0.20, 3.0, -2.0, 3.0),
                    (0.14, 3.0, 0.0, 4.0),
                    (0.12, 1.0, 0.0, 8.0),
                ],
            ),
            (
                4.0,
                [
                    (0.20, 2.0, -1.0, 4.0),
                    (0.14, 4.0, 0.0, 5.0),
                    (0.12, 1.0, 0.0, 10.0),
                ],
            ),
            (
                6.0,
                [
                    (0.20, 3.0, -1.0, 5.0),
                    (0.14, 6.0, 0.0, 10.0),
                    (0.12, 1.0, 0.0, 18.0),
                ],
            ),
            (
                8.0,
                [
                    (0.20, 5.0, -3.0, 5.0),
                    (0.14, 8.0, 1.0, 10.0),
                    (0.12, 3.0, 2.0, 14.0),
                ],
            ),
            (
                9.0,
                [
                    (0.20, 5.0, -3.0, 6.0),
                    (0.14, 9.0, 1.0, 12.0),
                    (0.12, 3.0, 2.0, 16.0),
                ],
            ),
            (
                12.0,
                [
                    (0.20, 7.0, -4.0, 8.0),
                    (0.14, 12.0, 2.0, 17.0),
                    (0.12, 5.0, 4.0, 22.0),
                ],
            ),
            (
                16.0,
                [
                    (0.20, 8.0, -5.0, 10.0),
                    (0.14, 16.0, 2.0, 24.0),
                    (0.12, 6.0, 5.0, 30.0),
                ],
            ),
            (
                24.0,
                [
                    (0.20, 11.0, -7.0, 15.0),
                    (0.14, 24.0, 3.0, 38.0),
                    (0.12, 9.0, 8.0, 46.0),
                ],
            ),
        ];
        let px = |value: &Val| match value {
            Val::Px(px) => *px,
            other => panic!("expected pixel geometry, got {other:?}"),
        };
        let linear = |alpha: f32| 1.0 - (1.0 - alpha).powf(2.2);
        for (dp, expected) in anchors {
            let shadow = ElevationLevel::box_shadow_table_at_dp(dp, Color::BLACK);
            assert_eq!(shadow.0.len(), 3, "{dp} dp table layer count");
            for (style, &(alpha, y, spread, blur)) in shadow.0.iter().zip(expected.iter()) {
                assert!(
                    (style.color.alpha() - linear(alpha)).abs() < 1e-6,
                    "{dp} dp alpha"
                );
                assert_eq!(px(&style.y_offset), y, "{dp} dp y");
                assert_eq!(px(&style.spread_radius), spread, "{dp} dp spread");
                let expected_sigma = blur.mul_add(0.577_35, 0.5);
                assert!(
                    (px(&style.blur_radius) - expected_sigma).abs() < 1e-6,
                    "{dp} dp sigma"
                );
                assert_eq!(style.x_offset, Val::Px(0.0));
            }
        }
        // The table model is a different shadow from drawShadow at the
        // same height (three converted layers vs ambient + spot).
        assert_ne!(
            ElevationLevel::box_shadow_table_at_dp(6.0, Color::BLACK),
            ElevationLevel::box_shadow_at_dp(6.0, Color::BLACK),
            "table and drawShadow models must not collapse at 6 dp"
        );
        // Between anchors the Flutter tokens interpolate (1.5 dp sits
        // halfway between the 1 dp and 2 dp umbra offsets).
        let midpoint = ElevationLevel::box_shadow_table_at_dp(1.5, Color::BLACK);
        assert_eq!(px(&midpoint.0[0].y_offset), 2.5);
        // Above 24 dp the table clamps to its last anchor.
        assert_eq!(
            ElevationLevel::box_shadow_table_at_dp(99.0, Color::BLACK),
            ElevationLevel::box_shadow_table_at_dp(24.0, Color::BLACK)
        );
        assert_eq!(
            ElevationLevel::box_shadow_table_at_dp(0.0, Color::BLACK)
                .0
                .len(),
            0
        );
    }

    #[test]
    fn surface_tint_follows_the_m3_opacity_table() {
        assert_eq!(ElevationLevel::Level0.surface_tint_opacity(), 0.0);
        assert_eq!(ElevationLevel::Level1.surface_tint_opacity(), 0.05);
        assert_eq!(ElevationLevel::Level2.surface_tint_opacity(), 0.08);
        assert_eq!(ElevationLevel::Level3.surface_tint_opacity(), 0.11);
        assert_eq!(ElevationLevel::Level4.surface_tint_opacity(), 0.12);
        assert_eq!(ElevationLevel::Level5.surface_tint_opacity(), 0.14);

        assert_eq!(surface_tint_opacity_at_dp(-1.0), 0.0);
        assert_eq!(surface_tint_opacity_at_dp(f32::NAN), 0.0);
        assert!((surface_tint_opacity_at_dp(2.0) - 0.065).abs() < 1.0e-6);
        assert_eq!(surface_tint_opacity_at_dp(99.0), 0.14);

        let surface = Color::srgb_u8(0xF0, 0xF0, 0xF0);
        let tint = Color::srgb_u8(0x38, 0x8E, 0x3C);
        assert_eq!(apply_surface_tint(surface, None, 3.0), surface);
        assert_eq!(apply_surface_tint(surface, Some(Color::NONE), 3.0), surface);
        assert_ne!(apply_surface_tint(surface, Some(tint), 3.0), surface);
        assert_eq!(apply_surface_tint(surface, Some(tint), 0.0), surface);

        // Opaque colours: source-over equals the previous linear mix.
        let opacity = surface_tint_opacity_at_dp(3.0);
        let mixed = surface.mix(&tint, opacity).to_linear();
        let blended = apply_surface_tint(surface, Some(tint), 3.0).to_linear();
        assert!((mixed.red - blended.red).abs() < 1.0e-6);
        assert!((mixed.green - blended.green).abs() < 1.0e-6);
        assert!((mixed.blue - blended.blue).abs() < 1.0e-6);
        assert_eq!(blended.alpha, 1.0);

        // Translucent colours: premultiplied source-over, not a channel
        // lerp. Flutter `withOpacity` *replaces* the tint alpha
        // (`elevation_overlay.dart:33-36`), so fg alpha = opacity
        // (0.08 at 3 dp), not `tint.alpha * opacity`;
        // out alpha = fg + 0.5*(1-fg).
        let translucent_surface = Color::srgba(1.0, 0.0, 0.0, 0.5);
        let translucent_tint = Color::srgba(0.0, 0.0, 1.0, 0.5);
        let result =
            apply_surface_tint(translucent_surface, Some(translucent_tint), 3.0).to_linear();
        let foreground_alpha = opacity;
        let expected_alpha = 0.5f32.mul_add(1.0 - foreground_alpha, foreground_alpha);
        assert!((result.alpha - expected_alpha).abs() < 1.0e-6);
        // The background (red) dominates at this weak foreground alpha,
        // and the straight lerp below keeps alpha at 0.5 instead.
        assert!(result.red > result.blue);
        let straight = translucent_surface
            .mix(&translucent_tint, opacity)
            .to_linear();
        assert!((straight.alpha - result.alpha).abs() > 1.0e-3);

        // A tint with alpha 0 but non-black RGB is not
        // `Colors.transparent`, so Flutter still applies it: replacing
        // its alpha with 0.08 tints opaque white towards red.
        let white = Color::srgba(1.0, 1.0, 1.0, 1.0);
        let transparent_red = Color::srgba(1.0, 0.0, 0.0, 0.0);
        assert_ne!(transparent_red, Color::NONE);
        let tinted = apply_surface_tint(white, Some(transparent_red), 3.0).to_srgba();
        assert_ne!(tinted, white.to_srgba());
        assert!((tinted.red - 1.0).abs() < 1.0e-6);
        assert!((tinted.green - (1.0 - opacity)).abs() < 1.0e-6);
        assert!((tinted.blue - (1.0 - opacity)).abs() < 1.0e-6);
        assert_eq!(tinted.alpha, 1.0);
    }
}
