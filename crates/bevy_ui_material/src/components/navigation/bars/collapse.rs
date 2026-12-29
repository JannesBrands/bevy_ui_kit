//! App-bar collapse interpolation (extracted from `app_bar.rs` for
//! the 1,000-line file limit, WP-20-1 loc-check split).

use super::app_bar::{
    Md3AppBarBottom, Md3AppBarCollapse, Md3AppBarState, Md3AppBarTitle, Md3AppBarToolbarRow,
};
use crate::foundations::typography::{ThemeTypography, TypeScaleToken};
use bevy::ecs::change_detection::{DetectChangesMut, Mut};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::lifecycle::Insert;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Local, Query};
use bevy::ui::{Node, Val};
use bevy_ui_foundation::CollapseLink;

/// Applies one bar's collapse fraction (WP-5, N-04): interpolates the
/// root height between the variant's expanded and collapsed heights,
/// swaps the title token at the halfway point, and scales the
/// expanded-title bottom padding.
#[allow(
    clippy::too_many_arguments,
    reason = "one helper shared by the Insert observer and the Update sync"
)]
fn apply_app_bar_collapse(
    root: Entity,
    fraction: f32,
    states: &Query<&Md3AppBarState>,
    bottoms: &Query<&Md3AppBarBottom>,
    links: &Query<&CollapseLink>,
    rows: &Query<&Md3AppBarToolbarRow>,
    nodes: &mut Query<&mut Node>,
    parents: &Query<&ChildOf>,
    children: &Query<&Children>,
    titles: &mut Query<&mut ThemeTypography, bevy::ecs::query::With<Md3AppBarTitle>>,
    bases: &mut Query<&mut crate::foundations::safe_area_sync::Md3SafeAreaBase>,
    stack: &mut Vec<Entity>,
) {
    let Ok(state) = states.get(root) else {
        return;
    };
    let variant = state.variant;
    let bottom_height = bottoms.get(root).map_or(0.0, |bottom| bottom.height_dp);
    // WP-21-2: a linked bar interpolates between the link's
    // expanded/collapsed toolbar portions (its totals minus the
    // bottom strip) so explicit toolbar/collapsed/expanded heights
    // paint exactly; unlinked bars keep the variant pair.
    let (expanded, collapsed) = links.get(root).map_or_else(
        |_| (variant.height_dp(), variant.collapsed_height_dp()),
        |link| {
            (
                portion_height(link.expanded_dp, bottom_height, variant.height_dp()),
                portion_height(
                    link.collapsed_dp,
                    bottom_height,
                    variant.collapsed_height_dp(),
                ),
            )
        },
    );
    // WP-11 stretch: negative fractions extrapolate the height
    // linearly past `expanded` (bounded to one collapse range here;
    // the sliver adapter clamps its stretch floor to the same bound).
    // WP-21-2 scroll-off: fractions above `1.0` are kept until the
    // total height (toolbar portion plus bottom strip) reaches
    // `0.0` (`expanded_total / range` — the bottom strip scrolls
    // off with the bar unless a pinned link stops the fraction
    // earlier). Non-finite fractions from a host write fall back
    // to expanded.
    let range = (expanded - collapsed).max(0.0);
    let expanded_total = expanded + bottom_height;
    let max_fraction = if range > 0.0 {
        (expanded_total / range).max(1.0)
    } else {
        1.0
    };
    let fraction = if fraction.is_finite() {
        fraction.clamp(-1.0, max_fraction)
    } else {
        0.0
    };
    // Zero-range linked bars (expanded == collapsed, e.g. a small
    // sliver whose toolbar height was configured explicitly) have
    // no collapse travel: the foundation fraction there tracks the
    // scroll-off progress (`shrink / expanded`), so the portion
    // height is `expanded * (1 - fraction)` instead (WP-21-2).
    let raw_height = if range <= 0.0 && links.get(root).is_ok() {
        f32::mul_add(-fraction, expanded, expanded) + bottom_height
    } else {
        f32::mul_add(collapsed - expanded, fraction, expanded) + bottom_height
    };
    let height = raw_height.max(0.0);
    apply_root_collapse_height(root, Val::Px(height), nodes, bases);
    // WP-21-2 (NAV-03): the toolbar row follows the interpolated
    // toolbar portion instead of keeping its spawn `min_height`
    // (112/152 dp for flexible bars), so a collapsed bar's row no
    // longer paints past the root height; Flutter holds the toolbar
    // at its toolbar height while the flexible space shrinks.
    let toolbar_portion = Val::Px((height - bottom_height).max(0.0));
    if let Ok(own_children) = children.get(root) {
        for &child in own_children {
            if rows.get(child).is_ok()
                && let Ok(mut row_node) = nodes.get_mut(child)
            {
                set_node_height(&mut row_node, toolbar_portion);
            }
        }
    }
    // Title token + body bottom padding, found via descendant search.
    let token = if fraction >= 0.5 {
        TypeScaleToken::TitleLarge
    } else {
        variant.expanded_title_token()
    };
    stack.clear();
    if let Ok(own_children) = children.get(root) {
        stack.extend(own_children.iter().copied());
    }
    while let Some(entity) = stack.pop() {
        if let Ok(mut typography) = titles.get_mut(entity) {
            typography.set_if_neq(ThemeTypography(token));
            if let Ok(parent) = parents.get(entity)
                && let Ok(mut body_node) = nodes.get_mut(parent.parent())
            {
                // Negative (stretch) fractions keep the expanded
                // padding: only the height extrapolates. The base is
                // the effective padding for the token's line height
                // (the flexible-region clamp, as at spawn).
                let padding_factor = (1.0 - fraction).clamp(0.0, 1.0);
                let base_padding =
                    variant.effective_expanded_title_padding_dp(token.style().line_height_sp);
                let desired_padding = Val::Px(base_padding * padding_factor);
                body_node
                    .reborrow()
                    .map_unchanged(|node| &mut node.padding.bottom)
                    .set_if_neq(desired_padding);
            }
            break;
        }
        if let Ok(grandchildren) = children.get(entity) {
            stack.extend(grandchildren.iter().copied());
        }
    }
}

/// Writes `height`/`min_height` on a node only where they differ, so
/// a resting bar does not mark its layout changed every frame.
fn set_node_height(node: &mut Mut<'_, Node>, height: Val) {
    node.reborrow()
        .map_unchanged(|node| &mut node.height)
        .set_if_neq(height);
    node.reborrow()
        .map_unchanged(|node| &mut node.min_height)
        .set_if_neq(height);
}

/// Applies the root collapse height, comparing before writing
/// (issue #63): the sync runs every frame, so an unconditional write
/// marks the root changed even at rest. Steady state is either the
/// inset-free value on the node or, under a safe-area fold, the
/// fold's applied (folded) geometry over a base already holding the
/// desired inset-free height — comparing the node alone would
/// rewrite a folded bar every frame.
fn apply_root_collapse_height(
    root: Entity,
    desired_height: Val,
    nodes: &mut Query<&mut Node>,
    bases: &mut Query<&mut crate::foundations::safe_area_sync::Md3SafeAreaBase>,
) {
    let height_steady = match (nodes.get(root), bases.get(root)) {
        (Ok(node), Ok(base)) => {
            base.height() == desired_height
                && base.min_height() == desired_height
                && ((node.height == desired_height && node.min_height == desired_height)
                    || (node.height == base.applied_height()
                        && node.min_height == base.applied_min_height()))
        }
        (Ok(node), Err(_)) => node.height == desired_height && node.min_height == desired_height,
        _ => false,
    };
    if height_steady {
        return;
    }
    if let Ok(mut node) = nodes.get_mut(root) {
        set_node_height(&mut node, desired_height);
    }
    // Keep the safe-area base composing instead of reverting the
    // collapse height: retune only the inset-free heights (the fold
    // owns padding/width drift and the applied geometry).
    // Recapturing the whole base from the node here would import
    // the folded padding into the base, accreting the inset.
    if let Ok(mut base) = bases.get_mut(root) {
        if base.height() != desired_height {
            base.set_height(desired_height);
        }
        if base.min_height() != desired_height {
            base.set_min_height(desired_height);
        }
    }
}

/// Toolbar portion of a link total height (`total - bottom`),
/// falling back to `fallback` for non-finite or negative results
/// (a host-mutated link must not poison the interpolation).
fn portion_height(total_dp: f32, bottom_dp: f32, fallback: f32) -> f32 {
    let portion = total_dp - bottom_dp;
    if portion.is_finite() && portion >= 0.0 {
        portion
    } else {
        fallback
    }
}

/// Insert observer applying [`Md3AppBarCollapse`] in the insertion frame.
#[allow(
    clippy::too_many_arguments,
    reason = "observer carries the same queries as the collapse sync"
)]
pub(super) fn on_app_bar_collapse_inserted(
    insert: On<Insert<Md3AppBarCollapse>>,
    collapses: Query<&Md3AppBarCollapse>,
    states: Query<&Md3AppBarState>,
    bottoms: Query<&Md3AppBarBottom>,
    links: Query<&CollapseLink>,
    rows: Query<&Md3AppBarToolbarRow>,
    mut nodes: Query<&mut Node>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut titles: Query<&mut ThemeTypography, bevy::ecs::query::With<Md3AppBarTitle>>,
    mut bases: Query<&mut crate::foundations::safe_area_sync::Md3SafeAreaBase>,
) {
    let Ok(collapse) = collapses.get(insert.entity) else {
        return;
    };
    let fraction = collapse.fraction;
    apply_app_bar_collapse(
        insert.entity,
        fraction,
        &states,
        &bottoms,
        &links,
        &rows,
        &mut nodes,
        &parents,
        &children,
        &mut titles,
        &mut bases,
        &mut Vec::new(),
    );
}

/// Frame sync for [`Md3AppBarCollapse`] mutations (hosts drive the
/// fraction from their scroll offset each frame).
#[allow(
    clippy::too_many_arguments,
    reason = "sync carries the same queries as the collapse observer"
)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "re-exported through `bars` for the navigation plugin registration"
)]
pub(crate) fn sync_app_bar_collapse_system(
    collapses: Query<(Entity, &Md3AppBarCollapse)>,
    states: Query<&Md3AppBarState>,
    bottoms: Query<&Md3AppBarBottom>,
    links: Query<&CollapseLink>,
    rows: Query<&Md3AppBarToolbarRow>,
    mut nodes: Query<&mut Node>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut titles: Query<&mut ThemeTypography, bevy::ecs::query::With<Md3AppBarTitle>>,
    mut bases: Query<&mut crate::foundations::safe_area_sync::Md3SafeAreaBase>,
    mut descendant_stack: Local<Vec<Entity>>,
) {
    let roots: Vec<(Entity, f32)> = collapses
        .iter()
        .map(|(entity, collapse)| (entity, collapse.fraction))
        .collect();
    for (root, fraction) in roots {
        apply_app_bar_collapse(
            root,
            fraction,
            &states,
            &bottoms,
            &links,
            &rows,
            &mut nodes,
            &parents,
            &children,
            &mut titles,
            &mut bases,
            &mut descendant_stack,
        );
    }
}
