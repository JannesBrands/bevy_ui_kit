//! Portal-positioning helpers for menu panels (md-surfaces WP-12).
//!
//! Split out of `menu.rs` for the LOC limit: the anchor-relative
//! rect math the display sync and the submenu panel sync share.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::menu_state::Md3MenuAnchor;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, UiGlobalTransform};

/// Logical top-left corner and size of a laid-out node, from its
/// [`ComputedNode`] + [`UiGlobalTransform`] (the emitter's rect math).
pub(super) fn logical_rect(computed: &ComputedNode, global: &UiGlobalTransform) -> (Vec2, Vec2) {
    let inverse = computed.inverse_scale_factor;
    let size = computed.size() * inverse;
    let center = global.translation * inverse;
    (center - size * 0.5, size)
}

/// Anchor-relative absolute insets for a popup panel.
///
/// Returns `(left, top, anchor_width)` in logical pixels relative to the
/// panel's parent border box. Entity anchors hang the panel below the anchor
/// (the foundation portal owns the actual placement; this sync contributes
/// the anchor width for the `crossAxisUnconstrained` width constraints);
/// cursor anchors place the panel at the cursor shifted by `effective_offset`.
///
/// Returns `None` for in-flow (`Parent`) menus and while the anchor or parent
/// has no laid-out size yet (headless hosts), leaving the spawn-time insets in
/// place.
pub(super) fn popup_panel_position(
    anchor: Md3MenuAnchor,
    effective_offset: Vec2,
    menu_entity: Entity,
    parents: &Query<&ChildOf>,
    anchors: &Query<(&ComputedNode, &UiGlobalTransform)>,
) -> Option<(f32, f32, Option<f32>)> {
    match anchor {
        Md3MenuAnchor::Parent => None,
        Md3MenuAnchor::Cursor(cursor) => {
            let cursor = cursor + effective_offset;
            // Parent-relative cursor placement (the crate's cursor API is
            // parent-relative, unlike the foundation portal's global
            // explicit positions), clamped so the panel stays inside the
            // parent rect once layout sizes exist (Flutter popup position
            // clamps with screen padding, `popup_menu.dart:856-907`).
            let clamped = match (
                parents.get(menu_entity).ok().map(ChildOf::parent),
                anchors.get(menu_entity).ok(),
            ) {
                (Some(parent_entity), Some((panel_computed, _))) => {
                    let panel_size = panel_computed.size() * panel_computed.inverse_scale_factor;
                    match anchors.get(parent_entity).ok() {
                        Some((parent_computed, _)) => {
                            let parent_size =
                                parent_computed.size() * parent_computed.inverse_scale_factor;
                            if parent_size.x > 0.0 && panel_size.x > 0.0 {
                                let max_x = (parent_size.x - panel_size.x).max(0.0);
                                let max_y = if parent_size.y > 0.0 && panel_size.y > 0.0 {
                                    (parent_size.y - panel_size.y).max(0.0)
                                } else {
                                    f32::MAX
                                };
                                Vec2::new(cursor.x.clamp(0.0, max_x), cursor.y.clamp(0.0, max_y))
                            } else {
                                cursor
                            }
                        }
                        None => cursor,
                    }
                }
                _ => cursor,
            };
            Some((clamped.x, clamped.y, None))
        }
        Md3MenuAnchor::Entity(anchor_entity) => {
            let parent_entity = parents.get(menu_entity).ok()?.parent();
            let (anchor_computed, anchor_global) = anchors.get(anchor_entity).ok()?;
            let (anchor_tl, anchor_size) = logical_rect(anchor_computed, anchor_global);
            let (parent_computed, parent_global) = anchors.get(parent_entity).ok()?;
            let (parent_tl, parent_size) = logical_rect(parent_computed, parent_global);
            if anchor_size.x <= 0.0
                || anchor_size.y <= 0.0
                || parent_size.x <= 0.0
                || parent_size.y <= 0.0
            {
                return None;
            }
            let relative = anchor_tl - parent_tl;
            // Entity-anchored panels are positioned by the foundation
            // `OverlayPortal` (below the anchor + flip-to-fit); this sync
            // only contributes the anchor width for the width constraints
            // (`menu_panel_width_constraints_dp`, F33).
            Some((relative.x, relative.y + anchor_size.y, Some(anchor_size.x)))
        }
    }
}
