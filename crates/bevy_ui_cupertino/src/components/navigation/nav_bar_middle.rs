//! Post-layout middle-title inset sync for the navigation bar
//! (CUP-06): centres the middle title in the full toolbar width,
//! clamped by the measured leading/trailing slots, mirroring
//! Flutter's `NavigationToolbar` layout.

use super::nav_bar::{
    CupertinoNavBarLeading, CupertinoNavBarMiddle, CupertinoNavBarRow, CupertinoNavBarTrailing,
};
use super::{
    ChildOf, Children, Entity, NAV_BAR_MIDDLE_SPACING_DP, Node, ParamSet, Query, Val, With,
};
use bevy::ui::ComputedNode;

/// Logical (density-independent) width of a laid-out slot node:
/// the physical `ComputedNode` size scaled by its
/// `inverse_scale_factor`. `None` until a layout pass has run or
/// for degenerate geometry, so callers keep their spawn-time
/// approximation until a real measurement exists (CUP-06).
pub(super) fn measured_slot_width_dp(computed: &ComputedNode) -> Option<f32> {
    let inverse = computed.inverse_scale_factor;
    if !inverse.is_finite() || inverse <= 0.0 {
        return None;
    }
    let width = computed.size().x * inverse;
    (width.is_finite() && width > 0.0).then_some(width)
}

/// Physical `(left, right)` insets of the centred middle title for a
/// laid-out row (Flutter's `NavigationToolbar` layout,
/// `widgets/navigation_toolbar.dart:143-157` in the SDK): the title is
/// centred in the *full* toolbar width, then clamped so it keeps
/// `middleSpacing` (6 dp, `cupertino/nav_bar.dart:1849`) from the
/// leading and trailing slots — right-clamped first, then
/// left-clamped. `start` below is measured from the start edge (the
/// left in LTR, the right in RTL); the returned insets are physical.
pub(super) fn middle_insets_dp(
    row_width_dp: f32,
    leading_width_dp: f32,
    trailing_width_dp: f32,
    title_width_dp: f32,
    is_rtl: bool,
) -> (f32, f32) {
    let centred_start = (row_width_dp - title_width_dp) / 2.0;
    let start = if centred_start + title_width_dp
        > row_width_dp - trailing_width_dp - NAV_BAR_MIDDLE_SPACING_DP
    {
        row_width_dp - trailing_width_dp - NAV_BAR_MIDDLE_SPACING_DP - title_width_dp
    } else if centred_start < leading_width_dp + NAV_BAR_MIDDLE_SPACING_DP {
        leading_width_dp + NAV_BAR_MIDDLE_SPACING_DP
    } else {
        centred_start
    };
    let end_inset = row_width_dp - title_width_dp - start;
    if is_rtl {
        (end_inset.max(0.0), start.max(0.0))
    } else {
        (start.max(0.0), end_inset.max(0.0))
    }
}

/// Post-layout middle-title inset sync (CUP-06).
///
/// The spawn code only approximates the slot widths from the configured
/// slot kinds (centred between them); this pass replaces the
/// approximation with the measured slot, row, and title widths once
/// layout supplies them, placing the title by
/// [`middle_insets_dp`]. It keeps the spawn values untouched until
/// every measurement exists. Writes land only on divergence, so an
/// idle bar stays untouched.
///
/// It rides `sync_cupertino_nav_bar_fonts_system` (the nav bar's registered
/// `Update` pass in this module) rather than a new system, keeping the plugin
/// registration untouched.
pub(super) fn sync_nav_bar_middle_insets(
    is_rtl: bool,
    mut middles: Query<(Entity, &mut Node), With<CupertinoNavBarMiddle>>,
    row_children: &Query<&Children>,
    parents: &Query<&ChildOf>,
    // Bundled so the fonts system stays under the system-parameter
    // limit: row, any-node (the title text), leading slot, trailing.
    slots: &mut ParamSet<(
        Query<&ComputedNode, With<CupertinoNavBarRow>>,
        Query<&ComputedNode>,
        Query<&ComputedNode, With<CupertinoNavBarLeading>>,
        Query<&ComputedNode, With<CupertinoNavBarTrailing>>,
    )>,
) {
    for (entity, mut node) in &mut middles {
        let Ok(row) = parents.get(entity).map(ChildOf::parent) else {
            continue;
        };
        let Some(row_width) = slots.p0().get(row).ok().and_then(measured_slot_width_dp) else {
            continue;
        };
        let Ok(children) = row_children.get(row) else {
            continue;
        };
        // An absent measurement for a spawned slot container reads as
        // its laid-out zero width; a slot that was never spawned keeps
        // the spawn-time approximation.
        let mut leading_width: Option<f32> = None;
        let mut trailing_width: Option<f32> = None;
        for child in children {
            if let Ok(computed) = slots.p2().get(*child) {
                leading_width = Some(measured_slot_width_dp(computed).unwrap_or(0.0));
            } else if let Ok(computed) = slots.p3().get(*child) {
                trailing_width = Some(measured_slot_width_dp(computed).unwrap_or(0.0));
            }
        }
        let (Some(leading_width), Some(trailing_width)) = (leading_width, trailing_width) else {
            continue;
        };
        let Ok(title_children) = row_children.get(entity) else {
            continue;
        };
        let mut title_width: Option<f32> = None;
        for child in title_children {
            if let Ok(computed) = slots.p1().get(*child) {
                title_width = measured_slot_width_dp(computed);
                break;
            }
        }
        let Some(title_width) = title_width else {
            continue;
        };
        let (left, right) = middle_insets_dp(
            row_width,
            leading_width,
            trailing_width,
            title_width,
            is_rtl,
        );
        let expected_left = Val::Px(left);
        if node.left != expected_left {
            node.left = expected_left;
        }
        let expected_right = Val::Px(right);
        if node.right != expected_right {
            node.right = expected_right;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::middle_insets_dp;

    #[test]
    fn middle_insets_centre_in_full_width_and_clamp_by_slots() {
        // `widgets/navigation_toolbar.dart:143-157`: centred in the
        // full width first, then clamped 6 dp from each slot.
        // Centred (312 dp row, 84 dp leading, 48 dp trailing, 61 dp
        // title): start (312-61)/2 = 125.5 clears both slots.
        assert_eq!(
            middle_insets_dp(312.0, 84.0, 48.0, 61.0, false),
            (125.5, 125.5)
        );
        // Too wide for the trailing side: right-clamped to 6 dp from
        // the trailing slot (312-48-6-250 = 8 from the start edge).
        assert_eq!(
            middle_insets_dp(312.0, 84.0, 48.0, 250.0, false),
            (8.0, 54.0)
        );
        // Too wide for the leading side: left-clamped to 6 dp from
        // the leading slot (150+6 = 156 from the start edge).
        assert_eq!(
            middle_insets_dp(312.0, 150.0, 10.0, 100.0, false),
            (156.0, 56.0)
        );
        // RTL mirrors the physical insets of the left-clamped case.
        assert_eq!(
            middle_insets_dp(312.0, 150.0, 10.0, 100.0, true),
            (56.0, 156.0)
        );
    }
}
