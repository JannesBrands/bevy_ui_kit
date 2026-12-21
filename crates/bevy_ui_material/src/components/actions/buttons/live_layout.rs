//! Live layout resolution for common and icon buttons (WP-30-1/B18).
//!
//! The spawn paths resolve padding tables, RTL mirroring, content gaps,
//! label tokens, and icon sizes from the theme snapshot. These helpers
//! re-run the same arithmetic for the `Changed` / theme-dirty sync systems
//! so runtime `text_scale`, `direction`, size, and style mutations refresh
//! the painted node without a respawn.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and feed the sibling button sync systems"
)]

use bevy::prelude::{Node, Val};

use crate::foundations::button_style::Md3ButtonStyle;
use crate::foundations::theme::Md3Theme;
use crate::foundations::theme_geometry_sync::Md3ThemeGeometryHints;
use crate::foundations::typography::TypeScaleToken;
use crate::foundations::visual_density::Md3MaterialTapTargetSize;

use super::common::CommonButton;
use super::footprint::{common_button_extent, tap_target_material};
use super::icon_button::IconButton;
use super::types::{Md3IconAlignment, scaled_icon_gap_dp};

/// Constrains one finite fixed-size axis by its minimum/maximum
/// (`ButtonStyle.fixedSize` through `effectiveConstraints.constrain`,
/// MD3-04): a non-finite minimum repairs to `0.0`, a missing or
/// non-finite maximum is unbounded, and a finite maximum below the
/// minimum lifts to the minimum — so the clamp range is always valid
/// and finite-bounded above by construction. A `NaN` fixed value also
/// repairs to the (repaired) minimum instead of panicking `clamp`.
/// Shared by the spawn path (`common.rs`) and the live layout below so
/// both resolve fixed sizes identically.
pub(crate) const fn constrained_fixed_extent(fixed: f32, min: f32, max: Option<f32>) -> f32 {
    let safe_min = if min.is_finite() { min } else { 0.0 };
    if fixed.is_nan() {
        return safe_min;
    }
    let upper = match max {
        Some(maximum) if maximum.is_finite() => maximum.max(safe_min),
        _ => f32::INFINITY,
    };
    // Equal/inverted bounds (including `-0.0` vs `+0.0`) canonicalize to
    // the minimum so the inverted-max contract is bit-exact.
    if upper <= safe_min {
        return safe_min;
    }
    fixed.clamp(safe_min, upper)
}

/// Applies the shared fixed-size spawn geometry to `node` (`MD3-04`):
/// each finite axis becomes a tight min/max/width (or height) triple
/// constrained by [`constrained_fixed_extent`]; non-finite axes keep
/// the node's existing bounds.
pub(super) const fn apply_common_fixed_size(
    node: &mut Node,
    fixed_size_dp: [f32; 2],
    min_width_dp: f32,
    height_dp: f32,
    maximum_width_dp: Option<f32>,
    maximum_height_dp: Option<f32>,
) {
    let [fixed_width, fixed_height] = fixed_size_dp;
    if fixed_width.is_finite() {
        let constrained = constrained_fixed_extent(fixed_width, min_width_dp, maximum_width_dp);
        node.width = Val::Px(constrained);
        node.min_width = Val::Px(constrained);
        node.max_width = Val::Px(constrained);
    }
    if fixed_height.is_finite() {
        let constrained = constrained_fixed_extent(fixed_height, height_dp, maximum_height_dp);
        node.height = Val::Px(constrained);
        node.min_height = Val::Px(constrained);
        node.max_height = Val::Px(constrained);
    }
}

/// Builds the fixed-size geometry hints (`ButtonStyle.fixedSize` axes) for a
/// common button, if any finite axis is set.
pub(crate) fn fixed_size_hints(fixed_size_dp: Option<[f32; 2]>) -> Option<Md3ThemeGeometryHints> {
    let [width, height] = fixed_size_dp?;
    Some(Md3ThemeGeometryHints {
        fixed_width_dp: width.is_finite().then_some(width),
        fixed_height_dp: height.is_finite().then_some(height),
        ..Default::default()
    })
}

/// Fills a common-button spec's unset size/alignment slots from its
/// resolved style (WP-31/BTN-01; spec field > style > variant — the
/// spec's default `Start` alignment counts as unset because the field
/// has no `Option` form). Runs at spawn before the M2 `button_theme`
/// layer, which stays the lowest fill; the runtime sync mirrors the
/// same fill in [`common_live_layout`].
pub(crate) fn apply_style_geometry_fill(spec: &mut CommonButton) {
    if spec.minimum_width_dp.is_none() {
        spec.minimum_width_dp = spec.style.minimum_size_dp.map(|size| size[0]);
    }
    if spec.minimum_height_dp.is_none() {
        spec.minimum_height_dp = spec.style.minimum_size_dp.map(|size| size[1]);
    }
    if spec.maximum_width_dp.is_none() {
        spec.maximum_width_dp = spec.style.maximum_size_dp.map(|size| size[0]);
    }
    if spec.maximum_height_dp.is_none() {
        spec.maximum_height_dp = spec.style.maximum_size_dp.map(|size| size[1]);
    }
    if spec.fixed_size_dp.is_none() {
        spec.fixed_size_dp = spec.style.fixed_size_dp;
    }
    if spec.icon_alignment == Md3IconAlignment::Start
        && let Some(alignment) = spec.style.icon_alignment
    {
        spec.icon_alignment = alignment;
    }
}

/// Resolves spawn corner radii under a style shape override
/// (WP-31/BTN-02): the per-corner `shape` spec (with the legacy
/// uniform radius folded in by `shape_for`) replaces every rounded
/// corner while group-flattened zero corners stay flat.
pub(crate) fn style_shape_radii(style: &Md3ButtonStyle, corner_radii: [f32; 4]) -> [f32; 4] {
    style.shape_for().map_or(corner_radii, |shape| {
        let shape_radii = shape.radii();
        let mut radii = corner_radii;
        for (index, corner) in radii.iter_mut().enumerate() {
            if *corner != 0.0 {
                *corner = shape_radii[index];
            }
        }
        radii
    })
}

/// Mirrors a spec icon alignment into physical order under RTL
/// (spawn parity with the logical start/end swap).
pub(crate) const fn physical_icon_alignment(spec: &CommonButton, rtl: bool) -> Md3IconAlignment {
    if rtl {
        match spec.icon_alignment {
            Md3IconAlignment::Start => Md3IconAlignment::End,
            Md3IconAlignment::End => Md3IconAlignment::Start,
        }
    } else {
        spec.icon_alignment
    }
}

/// Resolved geometry and content typography of a common button under one
/// effective theme/style/style-state snapshot.
pub(crate) struct CommonLiveLayout {
    pub(crate) node_width: Option<f32>,
    pub(crate) node_height: Option<f32>,
    pub(crate) node_min_width: f32,
    pub(crate) node_min_height: f32,
    pub(crate) node_max_width: Option<f32>,
    pub(crate) node_max_height: Option<f32>,
    pub(crate) padding_dp: [f32; 4],
    pub(crate) base_min_width_dp: f32,
    pub(crate) base_min_height_dp: f32,
    pub(crate) base_padding_dp: [f32; 4],
    pub(crate) max_width_dp: Option<f32>,
    pub(crate) max_height_dp: Option<f32>,
    pub(crate) fixed_width_dp: Option<f32>,
    pub(crate) fixed_height_dp: Option<f32>,
    pub(crate) tap_target_override: Option<Md3MaterialTapTargetSize>,
    pub(crate) content_gap_dp: f32,
    pub(crate) label_token: TypeScaleToken,
    pub(crate) icon_size_dp: f32,
}

/// Exact spawn arithmetic for a common button, shared by the runtime sync.
#[allow(
    clippy::too_many_lines,
    reason = "mirrors the cohesive spawn layout arithmetic (tier extents, padding stages, RTL, fixed size, content gap, typography)"
)]
pub(crate) fn common_live_layout(
    spec: &CommonButton,
    style: &Md3ButtonStyle,
    theme: &Md3Theme,
) -> CommonLiveLayout {
    let state = Md3ButtonStyle::spawn_state(spec.disabled, spec.is_selected());
    let density = style.visual_density.unwrap_or(theme.visual_density);
    let (tier_height_dp, tier_min_width_dp) = common_button_extent(spec.size, density);
    // WP-31/BTN-01: style size/alignment slots fill unset spec
    // geometry (spec > style), mirroring the spawn fill.
    let eff_min_width_dp = spec
        .minimum_width_dp
        .or_else(|| style.minimum_size_dp.map(|size| size[0]));
    let eff_min_height_dp = spec
        .minimum_height_dp
        .or_else(|| style.minimum_size_dp.map(|size| size[1]));
    let eff_max_width_dp = spec
        .maximum_width_dp
        .or_else(|| style.maximum_size_dp.map(|size| size[0]));
    let eff_max_height_dp = spec
        .maximum_height_dp
        .or_else(|| style.maximum_size_dp.map(|size| size[1]));
    let eff_fixed_size_dp = spec.fixed_size_dp.or(style.fixed_size_dp);
    let eff_icon_end = spec.icon_alignment.is_end()
        || (spec.icon_alignment == Md3IconAlignment::Start
            && style.icon_alignment.is_some_and(Md3IconAlignment::is_end));
    let base_min_width_dp = spec
        .minimum_width_dp
        .unwrap_or_else(|| (tier_min_width_dp - density.min_size_delta_x_dp()).max(0.0));
    let base_min_height_dp = spec
        .minimum_height_dp
        .unwrap_or_else(|| (tier_height_dp - density.min_size_delta_y_dp()).max(0.0));
    let mut min_width_dp = eff_min_width_dp.map_or(tier_min_width_dp, |width| {
        (width + density.min_size_delta_x_dp()).max(0.0)
    });
    min_width_dp = spec
        .maximum_width_dp
        .map_or(min_width_dp, |max_width| min_width_dp.min(max_width));
    let mut height_dp = eff_min_height_dp.map_or(tier_height_dp, |height| {
        (height + density.min_size_delta_y_dp()).max(0.0)
    });
    height_dp = spec
        .maximum_height_dp
        .map_or(height_dp, |max_height| height_dp.min(max_height));
    let border_dp = style.side_width_for(state).unwrap_or_else(|| {
        if spec.colors().border.is_some() {
            1.0
        } else {
            0.0
        }
    });
    let has_icon = spec.icon.is_some() && spec.child.is_none();
    let text_scale = theme.effective_text_scale();
    let raw_padding = style.padding_for(state).map_or_else(
        || {
            if matches!(spec.size, super::types::Md3ButtonSize::Baseline) {
                spec.variant
                    .scaled_baseline_padding_dp(has_icon, eff_icon_end, text_scale)
            } else {
                let horizontal = spec.size.horizontal_padding_dp();
                [horizontal, 0.0, horizontal, 0.0]
            }
        },
        |style_padding| {
            style_padding.map(|side| if side.is_finite() { side.max(0.0) } else { 0.0 })
        },
    );
    let mut base_padding_dp = raw_padding;
    base_padding_dp[0] -= border_dp;
    base_padding_dp[2] -= border_dp;
    if theme.direction.is_rtl() {
        base_padding_dp.swap(0, 2);
    }
    let mut padding_dp = base_padding_dp;
    let vertical_delta = density.vertical_padding_delta_dp();
    padding_dp[1] = (raw_padding[1] + vertical_delta).max(0.0);
    padding_dp[3] = (raw_padding[3] + vertical_delta).max(0.0);

    let fixed_width_dp =
        eff_fixed_size_dp.and_then(|[width, _]| width.is_finite().then_some(width));
    let fixed_height_dp =
        eff_fixed_size_dp.and_then(|[_, height]| height.is_finite().then_some(height));
    let node_width = fixed_width_dp
        .map(|fixed| constrained_fixed_extent(fixed, min_width_dp, spec.maximum_width_dp));
    let node_height = fixed_height_dp
        .map(|fixed| constrained_fixed_extent(fixed, height_dp, spec.maximum_height_dp));
    let node_min_width = node_width.unwrap_or(min_width_dp);
    let node_min_height = node_height.unwrap_or(height_dp);
    let node_max_width = node_width.or(eff_max_width_dp);
    let node_max_height = node_height.or(eff_max_height_dp);

    let content_gap_dp = if matches!(spec.size, super::types::Md3ButtonSize::Baseline) {
        scaled_icon_gap_dp(text_scale)
    } else {
        spec.size.icon_label_gap_dp()
    };
    let label_token = style
        .text_style_for(state)
        .unwrap_or_else(|| spec.size.label_token());
    let icon_size_dp = style
        .icon_size_for(state)
        .unwrap_or_else(|| spec.size.icon_size_dp());
    CommonLiveLayout {
        node_width,
        node_height,
        node_min_width,
        node_min_height,
        node_max_width,
        node_max_height,
        padding_dp,
        base_min_width_dp,
        base_min_height_dp,
        base_padding_dp,
        max_width_dp: eff_max_width_dp,
        max_height_dp: eff_max_height_dp,
        fixed_width_dp,
        fixed_height_dp,
        tap_target_override: spec.tap_target_size.map(tap_target_material),
        content_gap_dp,
        label_token,
        icon_size_dp,
    }
}

/// Resolved padding, icon size, and label token of an icon button under one
/// effective theme/style/style-state snapshot.
pub(crate) struct IconLiveLayout {
    pub(crate) padding_dp: [f32; 4],
    pub(crate) icon_size_dp: f32,
    pub(crate) label_token: TypeScaleToken,
}

/// Mirrors the icon-button spawn's style/tier padding and glyph sizing.
pub(crate) fn icon_live_layout(
    spec: &IconButton,
    style: &Md3ButtonStyle,
    theme: &Md3Theme,
) -> IconLiveLayout {
    let state = Md3ButtonStyle::spawn_state(spec.disabled, spec.is_selected());
    let size = spec.size;
    let padding_dp = spec
        .padding_dp
        .unwrap_or_else(|| size.horizontal_padding_dp() * 0.5);
    let padding =
        style
            .padding_for(state)
            .map_or([padding_dp, 0.0, padding_dp, 0.0], |mut padding| {
                padding = padding.map(|side| if side.is_finite() { side.max(0.0) } else { 0.0 });
                if theme.direction.is_rtl() {
                    padding.swap(0, 2);
                }
                padding
            });
    IconLiveLayout {
        padding_dp: padding,
        icon_size_dp: style
            .icon_size_for(state)
            .unwrap_or_else(|| size.icon_button_icon_size_dp()),
        label_token: style
            .text_style_for(state)
            .unwrap_or_else(|| size.label_token()),
    }
}

#[cfg(test)]
mod tests {
    use super::constrained_fixed_extent;

    #[test]
    fn constrained_fixed_extent_clamps_and_repairs_bounds() {
        // MD3-04: inside the range the fixed value passes through,
        // outside it clamps to the nearer bound.
        assert_eq!(constrained_fixed_extent(50.0, 10.0, Some(100.0)), 50.0);
        assert_eq!(constrained_fixed_extent(150.0, 10.0, Some(100.0)), 100.0);
        assert_eq!(constrained_fixed_extent(5.0, 10.0, Some(100.0)), 10.0);
        // An inverted maximum lifts to the minimum instead of
        // panicking `clamp`.
        assert_eq!(constrained_fixed_extent(50.0, 80.0, Some(10.0)), 80.0);
        // Missing/non-finite maxima are unbounded.
        assert_eq!(constrained_fixed_extent(150.0, 10.0, None), 150.0);
        assert_eq!(constrained_fixed_extent(150.0, 10.0, Some(f32::NAN)), 150.0);
        assert_eq!(
            constrained_fixed_extent(150.0, 10.0, Some(f32::INFINITY)),
            150.0
        );
        assert_eq!(
            constrained_fixed_extent(150.0, 10.0, Some(f32::NEG_INFINITY)),
            150.0
        );
        // A non-finite minimum repairs to `0.0`.
        assert_eq!(constrained_fixed_extent(50.0, f32::NAN, Some(100.0)), 50.0);
        assert_eq!(constrained_fixed_extent(-5.0, f32::NAN, Some(100.0)), 0.0);
        assert_eq!(
            constrained_fixed_extent(50.0, f32::INFINITY, Some(100.0)),
            50.0
        );
        assert_eq!(
            constrained_fixed_extent(50.0, f32::NEG_INFINITY, Some(100.0)),
            50.0
        );
        // A NaN fixed value repairs to the repaired minimum.
        assert_eq!(constrained_fixed_extent(f32::NAN, 10.0, Some(100.0)), 10.0);
    }
}

#[cfg(test)]
mod property_tests {
    use super::{apply_common_fixed_size, constrained_fixed_extent};
    use bevy::prelude::{Node, Val};
    use proptest::prelude::*;

    fn any_f32() -> impl Strategy<Value = f32> {
        prop_oneof![
            Just(f32::NAN),
            Just(f32::INFINITY),
            Just(f32::NEG_INFINITY),
            Just(0.0_f32),
            Just(-0.0_f32),
            Just(f32::MIN),
            Just(f32::MAX),
            Just(f32::MIN_POSITIVE),
            Just(-f32::MIN_POSITIVE),
            Just(f32::from_bits(1)),
            Just(-f32::from_bits(1)),
            Just(f32::from_bits(0x007f_ffff)),
            -1.0e12_f32..1.0e12_f32,
            -1.0_f32..1.0_f32,
        ]
    }

    fn finite_f32() -> impl Strategy<Value = f32> {
        prop_oneof![
            Just(0.0_f32),
            Just(-0.0_f32),
            Just(f32::MIN),
            Just(f32::MAX),
            Just(f32::MIN_POSITIVE),
            Just(-f32::MIN_POSITIVE),
            Just(f32::from_bits(1)),
            Just(-f32::from_bits(1)),
            Just(f32::from_bits(0x007f_ffff)),
            -1.0e12_f32..1.0e12_f32,
            -1.0_f32..1.0_f32,
        ]
    }

    fn non_finite_f32() -> impl Strategy<Value = f32> {
        prop_oneof![Just(f32::NAN), Just(f32::INFINITY), Just(f32::NEG_INFINITY),]
    }

    fn any_option_f32() -> impl Strategy<Value = Option<f32>> {
        prop_oneof![Just(None), any_f32().prop_map(Some)]
    }

    fn unbounded_max() -> impl Strategy<Value = Option<f32>> {
        prop_oneof![
            Just(None),
            Just(Some(f32::NAN)),
            Just(Some(f32::INFINITY)),
            Just(Some(f32::NEG_INFINITY)),
        ]
    }

    const fn px_bits(value: Val) -> Option<u32> {
        match value {
            Val::Px(px) => Some(px.to_bits()),
            _ => None,
        }
    }

    proptest! {
        #[test]
        fn constrained_fixed_extent_stays_finite_and_bounded_for_finite_max(
            fixed in any_f32(),
            min in any_f32(),
            max in finite_f32(),
        ) {
            let safe_min = if min.is_finite() { min } else { 0.0 };
            let upper = max.max(safe_min);
            let result = constrained_fixed_extent(fixed, min, Some(max));
            prop_assert!(result.is_finite());
            prop_assert!(result >= safe_min && result <= upper);
        }

        #[test]
        fn constrained_fixed_extent_ordered_finite_bounds_clamp(
            fixed in finite_f32(),
            min in finite_f32(),
            max in finite_f32(),
        ) {
            let (low, high) = if min <= max { (min, max) } else { (max, min) };
            let result = constrained_fixed_extent(fixed, low, Some(high));
            if low < high {
                prop_assert_eq!(result.to_bits(), fixed.clamp(low, high).to_bits());
            }
            prop_assert!(result >= low && result <= high);
        }

        #[test]
        fn constrained_fixed_extent_inverted_finite_max_lifts_to_min(
            fixed in any_f32(),
            a in finite_f32(),
            b in finite_f32(),
        ) {
            let (min, max) = if b <= a { (a, b) } else { (b, a) };
            let result = constrained_fixed_extent(fixed, min, Some(max));
            prop_assert!(result.is_finite());
            prop_assert_eq!(result.to_bits(), min.to_bits());
        }

        #[test]
        fn constrained_fixed_extent_treats_non_finite_max_like_unbounded(
            fixed in any_f32(),
            min in any_f32(),
            max_choice in unbounded_max(),
        ) {
            let choice = constrained_fixed_extent(fixed, min, max_choice);
            let unbounded = constrained_fixed_extent(fixed, min, None);
            prop_assert_eq!(choice.to_bits(), unbounded.to_bits());
        }

        #[test]
        fn constrained_fixed_extent_unbounded_keeps_finite_fixed_above_min(
            fixed in finite_f32(),
            min in any_f32(),
            max_choice in unbounded_max(),
        ) {
            let safe_min = if min.is_finite() { min } else { 0.0 };
            let result = constrained_fixed_extent(fixed, min, max_choice);
            prop_assert!(result.is_finite());
            prop_assert!(result >= safe_min);
        }

        #[test]
        fn constrained_fixed_extent_non_finite_min_repairs_to_zero(
            fixed in any_f32(),
            min in non_finite_f32(),
            max in any_option_f32(),
        ) {
            let result = constrained_fixed_extent(fixed, min, max);
            let repaired = constrained_fixed_extent(fixed, 0.0, max);
            prop_assert_eq!(result.to_bits(), repaired.to_bits());
        }

        #[test]
        fn constrained_fixed_extent_nan_fixed_returns_repaired_min(
            min in any_f32(),
            max in any_option_f32(),
        ) {
            let safe_min = if min.is_finite() { min } else { 0.0 };
            let result = constrained_fixed_extent(f32::NAN, min, max);
            prop_assert_eq!(result.to_bits(), safe_min.to_bits());
        }

        #[test]
        fn apply_common_fixed_size_constrains_finite_axes_and_preserves_non_finite_axes(
            fixed_width in any_f32(),
            fixed_height in any_f32(),
            min_width in any_f32(),
            height in any_f32(),
            max_width in any_option_f32(),
            max_height in any_option_f32(),
        ) {
            let mut node = Node {
                width: Val::Px(11.0),
                min_width: Val::Px(12.0),
                max_width: Val::Px(13.0),
                height: Val::Px(14.0),
                min_height: Val::Px(15.0),
                max_height: Val::Px(16.0),
                ..Node::default()
            };
            apply_common_fixed_size(
                &mut node,
                [fixed_width, fixed_height],
                min_width,
                height,
                max_width,
                max_height,
            );
            if fixed_width.is_finite() {
                let expected =
                    Some(constrained_fixed_extent(fixed_width, min_width, max_width).to_bits());
                prop_assert_eq!(px_bits(node.width), expected);
                prop_assert_eq!(px_bits(node.min_width), expected);
                prop_assert_eq!(px_bits(node.max_width), expected);
            } else {
                prop_assert_eq!(px_bits(node.width), Some(11.0_f32.to_bits()));
                prop_assert_eq!(px_bits(node.min_width), Some(12.0_f32.to_bits()));
                prop_assert_eq!(px_bits(node.max_width), Some(13.0_f32.to_bits()));
            }
            if fixed_height.is_finite() {
                let expected =
                    Some(constrained_fixed_extent(fixed_height, height, max_height).to_bits());
                prop_assert_eq!(px_bits(node.height), expected);
                prop_assert_eq!(px_bits(node.min_height), expected);
                prop_assert_eq!(px_bits(node.max_height), expected);
            } else {
                prop_assert_eq!(px_bits(node.height), Some(14.0_f32.to_bits()));
                prop_assert_eq!(px_bits(node.min_height), Some(15.0_f32.to_bits()));
                prop_assert_eq!(px_bits(node.max_height), Some(16.0_f32.to_bits()));
            }
        }
    }
}
