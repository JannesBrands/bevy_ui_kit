//! Painted-surface geometry and tap-target footprint resolution for the
//! action family.
//!
//! Flutter paints the `Material` inside `ConstrainedBox` constraints
//! derived from `ButtonStyle.minimumSize`, then wraps it in
//! `_InputPadding`, which grows the *layout* box to the 48 dp
//! `kMinInteractiveDimension` tap target while centring the painted
//! surface inside it (`button_style_button.dart:578-589,735-749`).
//!
//! Bevy picking hit-tests only a node's border box, so the footprint
//! cannot be reserved as [`Node::margin`] (the historical `action_node`
//! trick): margin lives outside the pick rect and the 4 dp strips around
//! a 40 dp surface stayed dead click area.
//!
//! The builders here therefore produce the *painted* node only;
//! [`super::surface::spawn_action_parts`] wraps it in the foundation's
//! outer tap-target node (`bevy_ui_foundation::tap_target_outer_node`),
//! floored at the footprint inside the pickable border box with the
//! painted surface centred in it.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are used by the sibling button modules through the facade paths"
)]

use bevy::prelude::{AlignItems, FlexDirection, JustifyContent, Node, UiRect, Val};

use crate::foundations::theme::Md3Theme;
use crate::foundations::theme_geometry_sync::Md3ThemeGeometryBinding;
use crate::foundations::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};

use super::types::{MIN_ACTION_TARGET_DP, Md3ButtonSize, Md3TapTargetSize};

/// Builds the painted horizontal action node whose visible height floors
/// at `height_dp` (`Auto` height plus `min_height`, so taller content
/// grows the surface instead of clipping — Flutter resolves
/// `minimumSize` as a minimum, `button_style_button.dart:473-480`).
///
/// `padding` is `[start, top, end, bottom]` in logical pixels (start/end
/// are physical left/right until the RTL pass mirrors them). The node
/// carries no margin: the tap-target footprint around it is the outer
/// node's floored border box (see the module docs), never margin on
/// the painted surface.
#[must_use]
pub(crate) fn action_node(height_dp: f32, min_width_dp: f32, padding: [f32; 4]) -> Node {
    Node {
        height: Val::Auto,
        min_height: Val::Px(height_dp),
        min_width: Val::Px(min_width_dp),
        padding: UiRect {
            left: Val::Px(padding[0]),
            top: Val::Px(padding[1]),
            right: Val::Px(padding[2]),
            bottom: Val::Px(padding[3]),
        },
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        flex_direction: FlexDirection::Row,
        column_gap: Val::Px(8.0),
        ..Node::default()
    }
}

/// Resolves the effective tap-target mode of one action spec.
///
/// The per-widget override wins, otherwise the theme's
/// `materialTapTargetSize` applies, mirroring Flutter's resolution
/// `widget tapTargetSize ?? theme.materialTapTargetSize`
/// (`button_style_button.dart:445-447`, `icon_button.dart:1155`,
/// `floating_action_button.dart:527-528`, `segmented_button.dart:660-662`,
/// `chip.dart:1490`).
pub(crate) const fn resolve_tap_target_size(
    theme: &Md3Theme,
    tap_target_size: Option<Md3TapTargetSize>,
) -> Md3TapTargetSize {
    match tap_target_size {
        Some(size) => size,
        None => match theme.material_tap_target_size {
            Md3MaterialTapTargetSize::Padded => Md3TapTargetSize::Padded,
            Md3MaterialTapTargetSize::ShrinkWrap => Md3TapTargetSize::ShrinkWrap,
        },
    }
}

/// Returns the density-adjusted tap-target footprint a spawn reserves.
///
/// `0` for shrink-wrap, otherwise the theme density's padded target
/// (48 dp standard, 40 dp compact — Flutter's `kMinInteractiveDimension`
/// plus the resolved density's `dy`, `button_style_button.dart:579-588`).
/// This is the footprint of the widgets whose defaults resolve their
/// visual density from the theme: common buttons and segmented buttons
/// (via the `TextButton` chain) and chips (`chip.dart:1490-1499`).
pub(crate) const fn tap_footprint_dp(theme: &Md3Theme, tap_target: Md3TapTargetSize) -> f32 {
    footprint_dp_for_density(theme.visual_density, tap_target)
}

/// Returns the density-adjusted tap-target footprint for an explicit
/// density (`ButtonStyle.visualDensity`, WP-24-6): `0` for
/// shrink-wrap, otherwise the density's padded target (`48 dp`
/// standard, `40 dp` compact). Used when a style pins its own
/// density over the theme's.
pub(crate) const fn footprint_dp_for_density(
    density: Md3VisualDensity,
    tap_target: Md3TapTargetSize,
) -> f32 {
    match tap_target {
        Md3TapTargetSize::ShrinkWrap => 0.0,
        Md3TapTargetSize::Padded => density.tap_target_dp(),
    }
}

/// Returns the tap-target footprint for widgets whose Flutter defaults
/// pin `VisualDensity.standard`.
///
/// That is `48 dp` while padded (the unadjusted
/// `kMinInteractiveDimension`) and `0` while shrink-wrapped, regardless of
/// the theme density. Icon buttons resolve `standard` in every M3
/// default style (`icon_button.dart:1152,1294,1436,1573`), and FABs go
/// through `RawMaterialButton`, whose own default is likewise
/// `VisualDensity.standard` (`button.dart:70,360-361,421-425`) — so a
/// compact desktop theme paints a 40 dp icon button/FAB inside a 48 dp
/// footprint instead of shrinking both to 32/40 dp.
pub(crate) const fn standard_tap_footprint_dp(tap_target: Md3TapTargetSize) -> f32 {
    match tap_target {
        Md3TapTargetSize::ShrinkWrap => 0.0,
        Md3TapTargetSize::Padded => MIN_ACTION_TARGET_DP,
    }
}

/// Minimum visual width of the Material 3 baseline button.
const BASELINE_MIN_WIDTH_DP: f32 = 64.0;

/// Returns the visible height and minimum width of a common button.
///
/// The painted height is the tier's [`Md3ButtonSize::height_dp`] for every
/// tier: Flutter's baseline `minimumSize` is `Size(64, 40)`
/// (`elevated_button_defaults_m3.g.dart` › `_ElevatedButtonDefaultsM3`) and
/// the expressive tiers are `64x32 / 64x40 / 64x56 / 64x96 / 64x136`
/// (`elevated_button_defaults_m3e.g.dart` › `minimumSize`); the 48 dp tap
/// target is padded *outside* that painted surface (see the module docs),
/// never painted.
///
/// Minimum width keeps the gallery mirror instead: the baseline tier keeps
/// `64 dp`, every expressive tier sizes down to the
/// [`MIN_ACTION_TARGET_DP`] (`48 dp`) floor (`actions.dart` ›
/// `_ActionSize.minWidth`), which the deterministic capture audit confirmed
/// (the old uniform `64 dp` made XS/S buttons `16 dp` too wide). The gallery
/// reference wins over the `material_ui` expressive `minimumSize` width
/// token.
pub(super) fn common_button_extent(size: Md3ButtonSize, density: Md3VisualDensity) -> (f32, f32) {
    let (height, min_width) = match size {
        Md3ButtonSize::Baseline => (size.height_dp(), BASELINE_MIN_WIDTH_DP),
        Md3ButtonSize::Xs
        | Md3ButtonSize::Small
        | Md3ButtonSize::Medium
        | Md3ButtonSize::Large
        | Md3ButtonSize::Xl => (size.height_dp(), MIN_ACTION_TARGET_DP),
    };
    (
        (height + density.min_size_delta_y_dp()).max(0.0),
        (min_width + density.min_size_delta_x_dp()).max(0.0),
    )
}

/// Resolves one painted axis minimum in logical pixels: the `min_*` extent
/// when it is a pixel value, else the explicit `width`/`height` pixel
/// extent (tight-sized painted surfaces such as FABs), else `0`.
///
/// This is the painted minimum the outer footprint inset is derived from
/// (`bevy_ui_foundation::footprint_inset`), mirroring Flutter's
/// `_InputPadding`, which reads the painted constraints'
/// `minWidth`/`minHeight` (`button_style_button.dart:580-584`).
#[must_use]
pub(crate) const fn painted_min_extent(node: &Node) -> (f32, f32) {
    /// Resolves one axis: the minimum pixel value, else the explicit
    /// pixel value, else `0`.
    const fn axis(minimum: Val, explicit: Val) -> f32 {
        match minimum {
            Val::Px(value) => value.max(0.0),
            _ => match explicit {
                Val::Px(value) => value.max(0.0),
                _ => 0.0,
            },
        }
    }
    (
        axis(node.min_width, node.width),
        axis(node.min_height, node.height),
    )
}

/// Maps a widget tap-target size onto the theme-wide policy type.
pub(crate) const fn tap_target_material(size: Md3TapTargetSize) -> Md3MaterialTapTargetSize {
    match size {
        Md3TapTargetSize::Padded => Md3MaterialTapTargetSize::Padded,
        Md3TapTargetSize::ShrinkWrap => Md3MaterialTapTargetSize::ShrinkWrap,
    }
}

/// Builds the runtime geometry binding of a common button from its
/// spawn inputs (WP-27-1/MAT-12).
///
/// It records the undensitised base minima and padding (post
/// border-subtraction and RTL swap, pre vertical density delta — the
/// binding re-applies the delta from the effective theme every frame),
/// with the spawn density and resolved tap policy as the sync baseline.
/// The caller stamps it on the root after `spawn_action_parts` and fills
/// `painted_entity`.
///
/// Fixed-size buttons also carry the binding (WP-30-1/B18): their tight
/// `fixedSize` axes travel in
/// [`Md3ThemeGeometryHints`](crate::Md3ThemeGeometryHints) and are
/// re-clamped by the geometry sync against the current density.
#[must_use]
pub(crate) fn common_button_geometry_binding(
    spec: &super::common::CommonButton,
    style: &crate::foundations::button_style::Md3ButtonStyle,
    theme: &Md3Theme,
    density: Md3VisualDensity,
    tier_min_width_dp: f32,
    tier_height_dp: f32,
    padding: [f32; 4],
    border_dp: f32,
) -> Md3ThemeGeometryBinding {
    let mut base_padding = padding;
    base_padding[0] -= border_dp;
    base_padding[2] -= border_dp;
    if theme.direction.is_rtl() {
        base_padding.swap(0, 2);
    }
    let base_min_width_dp = spec
        .minimum_width_dp
        .unwrap_or_else(|| (tier_min_width_dp - density.min_size_delta_x_dp()).max(0.0));
    let base_min_height_dp = spec
        .minimum_height_dp
        .unwrap_or_else(|| (tier_height_dp - density.min_size_delta_y_dp()).max(0.0));
    let mut binding =
        Md3ThemeGeometryBinding::new(base_min_width_dp, base_min_height_dp, base_padding);
    binding.density_override = style.visual_density;
    binding.max_width_dp = spec.maximum_width_dp;
    binding.max_height_dp = spec.maximum_height_dp;
    binding.tap_target_size = spec.tap_target_size.map(tap_target_material);
    binding
        .with_applied_geometry(
            density,
            tap_target_material(resolve_tap_target_size(theme, spec.tap_target_size)),
        )
        .adopting_baseline_on_first_sync()
}

#[cfg(test)]
mod tests {
    use super::{
        action_node, painted_min_extent, resolve_tap_target_size, standard_tap_footprint_dp,
        tap_footprint_dp,
    };
    use crate::foundations::theme::Md3Theme;
    use crate::foundations::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};

    use super::super::types::Md3TapTargetSize;

    #[test]
    fn action_node_paints_at_the_minimum_without_footprint_margin() {
        // Flutter's painted `Material` is exactly the `minimumSize` box
        // (`button_style_button.dart:595-613`); the 48 dp footprint is
        // outside it, so the painted node must not carry margin.
        let node = action_node(40.0, 64.0, [24.0, 0.0, 24.0, 0.0]);
        assert_eq!(node.min_height, bevy::ui::Val::Px(40.0));
        assert_eq!(node.min_width, bevy::ui::Val::Px(64.0));
        assert_eq!(node.height, bevy::ui::Val::Auto);
        assert_eq!(node.margin, bevy::ui::UiRect::ZERO);
        assert_eq!(painted_min_extent(&node), (64.0, 40.0));
    }

    #[test]
    fn resolve_tap_target_size_falls_back_to_the_theme_policy() {
        // Flutter: `widget tapTargetSize ?? theme.materialTapTargetSize`
        // (`button_style_button.dart:445-447`); an explicit per-widget
        // value always wins over the theme.
        let mut theme = Md3Theme {
            material_tap_target_size: Md3MaterialTapTargetSize::ShrinkWrap,
            ..Default::default()
        };
        assert_eq!(
            resolve_tap_target_size(&theme, None),
            Md3TapTargetSize::ShrinkWrap
        );
        assert_eq!(
            resolve_tap_target_size(&theme, Some(Md3TapTargetSize::Padded)),
            Md3TapTargetSize::Padded
        );

        theme.material_tap_target_size = Md3MaterialTapTargetSize::Padded;
        assert_eq!(
            resolve_tap_target_size(&theme, None),
            Md3TapTargetSize::Padded
        );
        assert_eq!(
            resolve_tap_target_size(&theme, Some(Md3TapTargetSize::ShrinkWrap)),
            Md3TapTargetSize::ShrinkWrap
        );
    }

    #[test]
    fn standard_footprint_ignores_compact_theme_density() {
        // IconButton/FAB defaults pin `VisualDensity.standard`
        // (`icon_button.dart:1152`, `button.dart:70`), so their padded
        // footprint stays at the 48 dp minimum under a compact theme,
        // while density-adjusted widgets (common buttons, chips) floor
        // at 40 dp (`48 + dy`, `button_style_button.dart:579-588`).
        let theme = Md3Theme {
            visual_density: Md3VisualDensity::COMPACT,
            material_tap_target_size: Md3MaterialTapTargetSize::Padded,
            ..Default::default()
        };
        assert_eq!(
            tap_footprint_dp(&theme, Md3TapTargetSize::Padded),
            40.0,
            "density-adjusted footprint follows the theme density"
        );
        assert_eq!(
            standard_tap_footprint_dp(Md3TapTargetSize::Padded),
            48.0,
            "standard-density footprint stays at kMinInteractiveDimension"
        );
        assert_eq!(standard_tap_footprint_dp(Md3TapTargetSize::ShrinkWrap), 0.0);
        assert_eq!(
            tap_footprint_dp(&theme, Md3TapTargetSize::ShrinkWrap),
            0.0,
            "shrink-wrap imposes no minimum either way"
        );
    }

    #[test]
    fn painted_min_extent_falls_back_to_the_tight_explicit_extent() {
        let mut node = action_node(40.0, 40.0, [8.0, 0.0, 8.0, 0.0]);
        node.min_width = bevy::ui::Val::Auto;
        node.width = bevy::ui::Val::Px(56.0);
        assert_eq!(painted_min_extent(&node).0, 56.0);
    }
}
