//! FAB theme geometry resolution (WP-28-1/B02+B26).
//!
//! Shared helpers for the standard and extended FAB spawns and the
//! extended-FAB runtime sync: resolves `FloatingActionButtonThemeData`'s
//! constraint family (`sizeConstraints`/`smallSizeConstraints`/
//! `largeSizeConstraints`/`extendedSizeConstraints`), the extended
//! padding/label token/icon-label spacing, and the runtime geometry
//! binding stamped on extended FABs (`Md3ThemeGeometryBinding`).

#![allow(
    clippy::redundant_pub_crate,
    reason = "shared helpers live in a crate-private module consumed by fab.rs and buttons/extended_fab_sync.rs"
)]

use bevy::ecs::component::Component;

use crate::components::actions::buttons::Md3TapTargetSize;
use crate::components::actions::buttons::footprint::tap_target_material;
use crate::components::actions::buttons::resolve_tap_target_size;
use crate::core::layout::Md3EdgeInsets;
use crate::foundations::component_themes::{
    Md3FabSizeConstraints, Md3FloatingActionButtonThemeData,
};
use crate::foundations::theme::{LayoutDirection, Md3Theme};
use crate::foundations::theme_geometry_sync::Md3ThemeGeometryBinding;
use crate::foundations::typography::TypeScaleToken;
use crate::foundations::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};

use super::fab::{ExtendedFab, Fab, Md3ExtendedFabSize, Md3FabSize};

/// Sanitises a base extent and clamps it into the optional bounds.
fn constrain_extent(base: f32, min: Option<f32>, max: Option<f32>) -> f32 {
    let base = if base.is_finite() && base >= 0.0 {
        base
    } else {
        0.0
    };
    let min = min.unwrap_or(0.0);
    let max = max.unwrap_or(f32::INFINITY);
    base.clamp(min, max)
}

/// Resolves the painted square of a standard FAB from its tier/override
/// diameter and the theme's per-size `BoxConstraints` slots
/// (`floating_action_button_theme.dart:151-165`): the base diameter is
/// constrained per axis by the matching slot (`sizeConstraints` for the
/// standard and expressive medium tiers, `smallSizeConstraints` for
/// small, `largeSizeConstraints` for large). Unset slots keep the tier
/// diameter.
#[must_use]
pub(crate) fn fab_painted_size(
    size: Md3FabSize,
    diameter_override_dp: Option<f32>,
    theme_data: &Md3FloatingActionButtonThemeData,
) -> (f32, f32) {
    let base = diameter_override_dp
        .filter(|value| value.is_finite() && *value >= 0.0)
        .unwrap_or_else(|| size.diameter_dp());
    let constraints = match size {
        Md3FabSize::Small => theme_data.small_size_constraints,
        Md3FabSize::Large => theme_data.large_size_constraints,
        Md3FabSize::Standard | Md3FabSize::Medium => theme_data.size_constraints,
    }
    .map(Md3FabSizeConstraints::sanitised);
    let Some(constraints) = constraints else {
        return (base, base);
    };
    (
        constrain_extent(base, constraints.min_width_dp, constraints.max_width_dp),
        constrain_extent(base, constraints.min_height_dp, constraints.max_height_dp),
    )
}

/// Resolved extended-FAB theme geometry carried on the root (WP-28-1/B02,
/// WP-29-1/B28): the runtime `Changed` sync re-applies the same
/// padding/constraint, label-token, and content-gap resolution the spawn
/// used without needing the builder's private `theme_data` clone.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3ExtendedFabThemeGeometry {
    /// Extended content padding (`extendedPadding`), logical left/right.
    pub(crate) padding: Option<Md3EdgeInsets>,
    /// Extended size constraints (`extendedSizeConstraints`).
    pub(crate) size_constraints: Option<Md3FabSizeConstraints>,
    /// Theme-level label token (`extendedTextStyle`), when set.
    pub(crate) label_token: Option<TypeScaleToken>,
    /// Resolved icon-to-label gap in dp (`extendedIconLabelSpacing` or
    /// Flutter's `8 dp` default).
    pub(crate) content_gap_dp: f32,
}

impl Default for Md3ExtendedFabThemeGeometry {
    fn default() -> Self {
        Self {
            padding: None,
            size_constraints: None,
            label_token: None,
            content_gap_dp: 8.0,
        }
    }
}

impl Md3ExtendedFabThemeGeometry {
    /// Extracts the extended-FAB geometry slots from resolved theme data.
    #[must_use]
    pub(crate) fn from_theme_data(theme_data: &Md3FloatingActionButtonThemeData) -> Self {
        Self {
            padding: theme_data.extended_padding,
            size_constraints: theme_data.extended_size_constraints,
            label_token: theme_data.extended_text_style,
            content_gap_dp: extended_fab_icon_label_spacing_dp(theme_data),
        }
    }

    /// Resolves the label token for `size`: the theme override wins over
    /// the tier token (`extended_fab_label_token`).
    #[must_use]
    pub(crate) const fn resolved_label_token(self, size: Md3ExtendedFabSize) -> TypeScaleToken {
        match self.label_token {
            Some(token) => token,
            None => size.label_token(),
        }
    }
}

/// Resolves the extended-FAB painted height from its tier and the theme's
/// `extendedSizeConstraints` height bounds.
#[must_use]
pub(crate) fn extended_fab_height_dp(
    size: Md3ExtendedFabSize,
    constraints: Option<&Md3FabSizeConstraints>,
) -> f32 {
    let base = size.height_dp();
    constraints
        .copied()
        .map(Md3FabSizeConstraints::sanitised)
        .map_or(base, |constraints| {
            constrain_extent(base, constraints.min_height_dp, constraints.max_height_dp)
        })
}

/// Resolves the extended-FAB minimum width: the square collapsed basis
/// (`height`), constrained by the theme's width bounds.
#[must_use]
pub(crate) fn extended_fab_min_width_dp(
    height: f32,
    constraints: Option<&Md3FabSizeConstraints>,
) -> f32 {
    constraints
        .copied()
        .map(Md3FabSizeConstraints::sanitised)
        .map_or(height, |constraints| {
            constrain_extent(height, constraints.min_width_dp, constraints.max_width_dp)
        })
}

/// Resolves the physical `[left, top, right, bottom]` padding of an
/// extended FAB: zero while collapsed, the theme's `extendedPadding`
/// resolved for `direction` (logical left/right edges) when set, else
/// the tier's directional leading/trailing padding (label-only FABs
/// start at `20 dp`, `floating_action_button.dart:466`).
#[must_use]
pub(crate) fn extended_fab_padding_dp(
    expanded: bool,
    has_icon: bool,
    size: Md3ExtendedFabSize,
    direction: LayoutDirection,
    theme_padding: Option<Md3EdgeInsets>,
) -> [f32; 4] {
    if !expanded {
        return [0.0; 4];
    }
    if let Some(insets) = theme_padding {
        let resolved = insets.resolve(direction);
        let sanitise = |value: f32| {
            if value.is_finite() {
                value.max(0.0)
            } else {
                0.0
            }
        };
        return [
            sanitise(resolved.left),
            sanitise(resolved.top),
            sanitise(resolved.right),
            sanitise(resolved.bottom),
        ];
    }
    let leading = if has_icon {
        size.leading_padding_dp()
    } else {
        20.0
    };
    let trailing = size.trailing_padding_dp();
    match direction {
        LayoutDirection::Ltr => [leading, 0.0, trailing, 0.0],
        LayoutDirection::Rtl => [trailing, 0.0, leading, 0.0],
    }
}

/// Resolves the extended-FAB icon-to-label spacing in dp; unset or
/// invalid values keep Flutter's `8 dp` default
/// (`floating_action_button.dart:564-567`).
#[must_use]
pub(crate) fn extended_fab_icon_label_spacing_dp(
    theme_data: &Md3FloatingActionButtonThemeData,
) -> f32 {
    theme_data
        .extended_icon_label_spacing
        .filter(|spacing| spacing.is_finite() && *spacing >= 0.0)
        .unwrap_or(8.0)
}

/// Maps the resolved tap-target mode into the theme-wide policy type.
const fn resolved_material_tap_target(
    theme: &Md3Theme,
    size: Option<Md3TapTargetSize>,
) -> Md3MaterialTapTargetSize {
    match resolve_tap_target_size(theme, size) {
        Md3TapTargetSize::Padded => Md3MaterialTapTargetSize::Padded,
        Md3TapTargetSize::ShrinkWrap => Md3MaterialTapTargetSize::ShrinkWrap,
    }
}

/// Builds the runtime geometry binding of a standard FAB (WP-29-1/B18):
/// the painted diameter is the undensitised base, the FAB pins
/// `VisualDensity.standard` (`button.dart:70`), and an unset widget
/// tap-target policy follows the effective theme's
/// `materialTapTargetSize`.
#[must_use]
pub(crate) fn standard_fab_geometry_binding(
    width_dp: f32,
    height_dp: f32,
    fab: &Fab,
    theme: &Md3Theme,
) -> Md3ThemeGeometryBinding {
    let resolved_tap = resolved_material_tap_target(theme, fab.tap_target_size);
    let mut binding = Md3ThemeGeometryBinding::new(width_dp, height_dp, [0.0; 4])
        .with_density_override(Md3VisualDensity::STANDARD)
        .with_applied_geometry(Md3VisualDensity::STANDARD, resolved_tap)
        .adopting_baseline_on_first_sync();
    binding.tap_target_size = fab.tap_target_size.map(tap_target_material);
    binding
}

/// Builds the theme geometry binding of an extended FAB from its current
/// spec state (expanded/collapsed, icon presence, size, tap target) and
/// the resolved theme geometry slots. The FAB defaults pin
/// `VisualDensity.standard` (`floating_action_button.dart:584`,
/// `button.dart:70`), so the binding carries a standard density override;
/// the widget tap-target policy stays unpinned so an unset value follows
/// the effective theme's `materialTapTargetSize` at runtime.
#[must_use]
pub(crate) fn extended_fab_geometry_binding(
    fab: &ExtendedFab,
    geometry: Option<&Md3ExtendedFabThemeGeometry>,
    theme: &Md3Theme,
) -> Md3ThemeGeometryBinding {
    let constraints = geometry
        .and_then(|geometry| geometry.size_constraints)
        .map(Md3FabSizeConstraints::sanitised);
    let height = extended_fab_height_dp(fab.size, constraints.as_ref());
    let min_width = extended_fab_min_width_dp(height, constraints.as_ref());
    let padding = extended_fab_padding_dp(
        fab.expanded,
        fab.icon.is_some(),
        fab.size,
        theme.direction,
        geometry.and_then(|geometry| geometry.padding),
    );
    let resolved_tap = resolved_material_tap_target(theme, fab.tap_target_size);
    let mut binding = Md3ThemeGeometryBinding::new(min_width, height, padding)
        .with_density_override(Md3VisualDensity::STANDARD)
        .with_applied_geometry(Md3VisualDensity::STANDARD, resolved_tap)
        .adopting_baseline_on_first_sync();
    binding.tap_target_size = fab.tap_target_size.map(tap_target_material);
    binding
}

/// Exact bitwise float equality for the binding-basis dirty check.
const fn same_f32(left: f32, right: f32) -> bool {
    left.to_bits() == right.to_bits()
}

/// Exact bitwise equality of optional logical extents.
const fn same_opt_f32(left: Option<f32>, right: Option<f32>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => same_f32(left, right),
        (None, None) => true,
        _ => false,
    }
}

/// Re-stamps an extended FAB's binding without resetting its adopted
/// baseline while the base geometry is unchanged (WP-29-1/B18). When the
/// spec geometry itself changes, the new binding keeps
/// `adopt_baseline_on_first_sync = false` so the geometry sync reconciles
/// it against the effective theme instead of skipping the write.
#[must_use]
pub(crate) fn restamp_extended_fab_geometry_binding(
    mut binding: Md3ThemeGeometryBinding,
    previous: Option<&Md3ThemeGeometryBinding>,
) -> Md3ThemeGeometryBinding {
    if let Some(previous) = previous
        && same_f32(previous.base_min_width_dp, binding.base_min_width_dp)
        && same_f32(previous.base_min_height_dp, binding.base_min_height_dp)
        && previous.base_padding_dp.map(f32::to_bits) == binding.base_padding_dp.map(f32::to_bits)
        && same_opt_f32(previous.max_width_dp, binding.max_width_dp)
        && same_opt_f32(previous.max_height_dp, binding.max_height_dp)
        && previous.density_override == binding.density_override
        && previous.tap_target_size == binding.tap_target_size
        && previous.painted_entity == binding.painted_entity
    {
        binding.applied_density = previous.applied_density;
        binding.applied_tap_target_size = previous.applied_tap_target_size;
        binding.baseline_synced = previous.baseline_synced;
        binding.adopt_baseline_on_first_sync = previous.adopt_baseline_on_first_sync;
    } else {
        binding.adopt_baseline_on_first_sync = false;
        binding.baseline_synced = false;
    }
    binding
}
