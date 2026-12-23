//! Content-wrapper and scrollbar paint helpers for the scroll
//! sync pass.
//!
//! Extracted from `sync.rs` (WP-3/SCROLL-04; scrollbar track/thumb
//! geometry since WP-8): past-edge wrapper translation (bouncing
//! overscroll and the legal negative share of a nonzero-minimum view,
//! WP-9), reversed-wrapper flex correction, and the track pin /
//! painted-thumb geometry.

use super::config::ScrollConfig;
use super::constants::MAX_HIERARCHY_DEPTH;
use super::drag::ScrollDragTracker;
use super::drag::ScrollPanTracker;
use super::fixed_extent::FixedExtentSnap;
use super::overscroll_indicator::OverscrollIndicator;
use super::page_snap::PageSnap;
use super::physics::ScrollAxis;
use super::policy::ScrollBallisticOverride;
use super::scrollbar::ScrollViewScrollbarThumb;
use super::scrollbar::ScrollViewScrollbarTrack;
use super::scrollbar::ScrollbarSide;
use super::scrollbar::ScrollbarVisibility;
use super::state::ScrollViewState;
use super::view::ScrollContentWrapper;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::change_detection::Ref;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::With;
use bevy::ecs::query::Without;
use bevy::ecs::system::Commands;
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::ui::BackgroundColor;
use bevy::ui::ComputedNode;
use bevy::ui::Node;
use bevy::ui::RelativeCursorPosition;
use bevy::ui::ScrollPosition;
use bevy::ui::UiTransform;
use bevy::ui::Val;
use bevy::ui::Val2;
use std::collections::HashMap;

/// Paints the past-edge portion of an offset through the
/// content wrapper's `UiTransform` translation.
///
/// Extracted from
/// [`sync_scroll_views_system`](super::sync::sync_scroll_views_system)
/// and generalized by WP-9 from bouncing-only to any past-paint-edge
/// share. WP-24-9 also writes the stretch-indicator scale plus its
/// anchor compensation here, since both share the one transform.
///
/// `ScrollPosition` stays at the paint-clamped target; only the
/// remainder lands here, written only when the desired translation
/// changes.
///
/// Spike outcome (WP-3): the plan's relative-inset mechanism
/// (`top/left` on the wrapper) does not survive Bevy's scroll
/// layout. The shifted wrapper shrinks the scrollable content
/// extent, so the layout clamps `ScrollPosition` further and
/// the inset is (at best) half-applied (measured: 100 px of
/// 150 px painted).
///
/// A transform is applied after layout, does not feed the scroll clamp,
/// and is inherited by the wrapper's children including their picking
/// geometry.
pub(super) fn paint_past_edge_wrapper(
    entity: Entity,
    target: Vec2,
    paint_target: Vec2,
    paint_signs: Vec2,
    stretch_scale: Vec2,
    stretch_anchor: Vec2,
    wrapper_by_root: &HashMap<Entity, Entity>,
    wrappers: &mut Query<
        (
            Entity,
            &ChildOf,
            Option<&mut UiTransform>,
            Option<&mut Node>,
            Option<&ComputedNode>,
        ),
        (
            With<ScrollContentWrapper>,
            Without<ScrollViewScrollbarTrack>,
            Without<ScrollViewScrollbarThumb>,
        ),
    >,
    commands: &mut Commands,
) {
    if let Some(wrapper) = wrapper_by_root.get(&entity).copied()
        && let Ok((_, _, transform, _, computed)) = wrappers.get_mut(wrapper)
    {
        let overscroll = target - paint_target;
        // `paint_signs` is `-1` per component normally and `+1` on
        // a paint-mirrored scroll axis (SCROLL-04/WP-3), where the
        // mirrored `ScrollPosition` already shifted the content
        // the other way — see `ScrollViewState::paint_signs`.
        let base = paint_signs * overscroll;
        // Stretch anchor compensation (WP-24-9): scaling about the
        // wrapper center would drag the pulled edge along; shift so
        // the anchor content point stays put. Paint-mirrored axes
        // (sign `+1`) keep the plain scale — their content
        // coordinates run opposite the painted ones.
        let compensation =
            stretch_anchor_offset(stretch_scale, stretch_anchor, computed, paint_signs);
        let desired = Val2::new(
            Val::Px(base.x + compensation.x),
            Val::Px(base.y + compensation.y),
        );
        match transform {
            Some(mut transform) => {
                if transform.translation != desired {
                    transform.translation = desired;
                }
                if transform.scale != stretch_scale {
                    transform.scale = stretch_scale;
                }
            }
            None => {
                if overscroll != Vec2::ZERO || stretch_scale != Vec2::ONE {
                    let mut inserted = UiTransform::from_translation(desired);
                    inserted.scale = stretch_scale;
                    commands.entity(wrapper).insert(inserted);
                }
            }
        }
    }
}

/// Translation that keeps `anchor` (a content coordinate in px)
/// fixed when the wrapper scales about its center: the scaled
/// point moves by `(scale - 1) * (anchor - center)`, so compensate
/// by the opposite. Zero without a measured wrapper size or on
/// paint-mirrored axes.
fn stretch_anchor_offset(
    stretch_scale: Vec2,
    stretch_anchor: Vec2,
    computed: Option<&ComputedNode>,
    paint_signs: Vec2,
) -> Vec2 {
    let Some(node) = computed else {
        return Vec2::ZERO;
    };
    let component = |scale: f32, anchor: f32, size: f32, sign: f32| {
        if sign < 0.0 {
            (1.0 - scale) * size.mul_add(-0.5, anchor)
        } else {
            0.0
        }
    };
    Vec2::new(
        component(
            stretch_scale.x,
            stretch_anchor.x,
            node.size.x,
            paint_signs.x,
        ),
        component(
            stretch_scale.y,
            stretch_anchor.y,
            node.size.y,
            paint_signs.y,
        ),
    )
}

/// Re-points one view's content-wrapper flex at the direction its
/// current axis direction requires (SCROLL-04/WP-3): a live
/// `reverse`/explicit-direction config toggle flips the wrapper
/// between the spawn base direction and the reverse flex without a
/// respawn. Only builder-spawned flex content follows; hand-built
/// and virtual roots keep their host-owned wrapper direction.
pub(super) fn fix_wrapper_flex(
    entity: Entity,
    state: &ScrollViewState,
    wrapper_by_root: &HashMap<Entity, Entity>,
    wrappers: &mut Query<
        (
            Entity,
            &ChildOf,
            Option<&mut UiTransform>,
            Option<&mut Node>,
            Option<&ComputedNode>,
        ),
        (
            With<ScrollContentWrapper>,
            Without<ScrollViewScrollbarTrack>,
            Without<ScrollViewScrollbarThumb>,
        ),
    >,
) {
    if !state.flex_content {
        return;
    }
    let Some(wrapper) = wrapper_by_root.get(&entity).copied() else {
        return;
    };
    let Ok((_, _, _, Some(mut node), _)) = wrappers.get_mut(wrapper) else {
        return;
    };
    let desired = state.desired_wrapper_flex();
    if node.flex_direction != desired {
        node.flex_direction = desired;
    }
}
/// Pins one bar's track node.
///
/// Cross thickness and cross-axis margin inset from the pinned edge
/// (WP-8/FEHL-06), main-axis start inset (the track padding), and the
/// painted length (viewport main extent minus both paddings,
/// WP-9/S-20). The main-axis margin does not move the track node; it
/// shrinks the thumb's traversable travel inside it (`thumb_state`).
pub(super) fn pin_track_geometry(
    mut node: Mut<'_, Node>,
    visibility: &ScrollbarVisibility,
    state: &ScrollViewState,
) {
    let thickness = visibility.thickness;
    let (pad_start, _pad_end) = visibility.resolved_track_padding();
    let cross_margin = Val::Px(visibility.resolved_cross_axis_margin_px());
    if visibility.axis == ScrollAxis::Horizontal {
        node.reborrow()
            .map_unchanged(|node| &mut node.height)
            .set_if_neq(Val::Px(thickness));
        match visibility.side {
            ScrollbarSide::Start => {
                node.reborrow()
                    .map_unchanged(|node| &mut node.top)
                    .set_if_neq(cross_margin);
                node.reborrow()
                    .map_unchanged(|node| &mut node.bottom)
                    .set_if_neq(Val::Auto);
            }
            ScrollbarSide::End => {
                node.reborrow()
                    .map_unchanged(|node| &mut node.bottom)
                    .set_if_neq(cross_margin);
                node.reborrow()
                    .map_unchanged(|node| &mut node.top)
                    .set_if_neq(Val::Auto);
            }
        }
        node.reborrow()
            .map_unchanged(|node| &mut node.left)
            .set_if_neq(Val::Px(pad_start));
        // Pin the track length to the measured viewport extent in px
        // instead of relying on `Percent(100)` resolution: while a
        // flex/percent parent is still indefinite (spawn/resize
        // frames) the percentage can resolve against the content
        // height, stretching the track (and its thumb) far beyond the
        // viewport and over neighbouring chrome.
        if state.viewport_extent.x > 0.0 {
            node.reborrow()
                .map_unchanged(|node| &mut node.width)
                .set_if_neq(Val::Px(visibility.track_length_px(state.viewport_extent.x)));
        }
    } else {
        node.reborrow()
            .map_unchanged(|node| &mut node.width)
            .set_if_neq(Val::Px(thickness));
        match visibility.side {
            ScrollbarSide::Start => {
                node.reborrow()
                    .map_unchanged(|node| &mut node.left)
                    .set_if_neq(cross_margin);
                node.reborrow()
                    .map_unchanged(|node| &mut node.right)
                    .set_if_neq(Val::Auto);
            }
            ScrollbarSide::End => {
                node.reborrow()
                    .map_unchanged(|node| &mut node.right)
                    .set_if_neq(cross_margin);
                node.reborrow()
                    .map_unchanged(|node| &mut node.left)
                    .set_if_neq(Val::Auto);
            }
        }
        node.reborrow()
            .map_unchanged(|node| &mut node.top)
            .set_if_neq(Val::Px(pad_start));
        if state.viewport_extent.y > 0.0 {
            node.reborrow()
                .map_unchanged(|node| &mut node.height)
                .set_if_neq(Val::Px(visibility.track_length_px(state.viewport_extent.y)));
        }
    }
}

/// Looks up the nearest [`ScrollViewState`] ancestor and returns its
/// thumb geometry for a bar axis.
///
/// The axis is declared by the track at `start` (WP-9: a `Both` view's
/// two bars each read their own axis; tracks without a
/// [`ScrollbarVisibility`] fall back to the view axis with the larger
/// range, as before). Returns track-relative `(size, start)` fractions:
/// the overscroll-dependent minimum thumb length and the main-axis
/// margin inset are already folded in (WP-8/SCROLL-15/FEHL-06).
pub(super) fn thumb_state(
    start: Entity,
    parents: &Query<&ChildOf>,
    views: &Query<(
        Entity,
        &mut ScrollViewState,
        &mut ScrollPosition,
        Option<&ComputedNode>,
        Option<&RelativeCursorPosition>,
        Option<&mut PageSnap>,
        Option<&mut FixedExtentSnap>,
        Option<&mut ScrollDragTracker>,
        Option<&mut ScrollPanTracker>,
        Option<Ref<'_, ScrollConfig>>,
        Option<&ScrollBallisticOverride>,
        Option<&OverscrollIndicator>,
    )>,
    bars: &mut Query<
        (
            &ChildOf,
            &mut ScrollbarVisibility,
            &mut Node,
            &mut BackgroundColor,
            Option<&Children>,
        ),
        (
            With<ScrollViewScrollbarTrack>,
            Without<ScrollViewScrollbarThumb>,
        ),
    >,
) -> Option<(ScrollAxis, f32, f32)> {
    let mut current = start;
    for _ in 0..MAX_HIERARCHY_DEPTH {
        if let Ok((_, state, _, _, _, _, _, _, _, _, _, _)) = views.get(current) {
            // The track at `start` declares this bar's axis and
            // geometry inputs.
            let bar = bars
                .get_mut(start)
                .ok()
                .map(|(_, visibility, _, _, _)| (visibility.axis, *visibility));
            let axis = bar.map_or(state.axis, |(axis, _)| axis);
            // Paint-mirrored views (SCROLL-04/WP-3) paint the thumb
            // at the mirrored track position, like Flutter's
            // `_isReversed ? 1 - fractionPast : fractionPast`
            // (`widgets/scrollbar.dart:704`): pixels 0 sits at the
            // track's bottom/right end.
            let mirror = |normalized: f32| {
                if state.paint_mirrored() && axis == state.axis {
                    1.0 - normalized
                } else {
                    normalized
                }
            };
            if let Some((_, visibility)) = bar {
                let viewport_main = match axis {
                    ScrollAxis::Horizontal => state.viewport_extent.x,
                    _ => state.viewport_extent.y,
                };
                let track_length = visibility.track_length_px(viewport_main);
                if track_length > 0.0 && track_length.is_finite() {
                    let traversable = visibility.traversable_track_length_px(viewport_main);
                    if traversable <= 0.0 {
                        // Flutter skips painting entirely when the
                        // margins eat the whole track
                        // (`widgets/scrollbar.dart:655-657`).
                        return Some((axis, 0.0, 0.0));
                    }
                    // WP-8/SCROLL-15: the painted extent (with its
                    // overscroll-dependent minimum) comes from the
                    // one shared source the drag ratio and the
                    // track-tap centre also read; convert the
                    // traversable-space fraction into track-node
                    // fractions, margin inset included.
                    let (fraction, normalized) =
                        visibility.painted_thumb_fraction_and_offset(state);
                    let thumb_px = fraction.clamp(0.0, 1.0) * traversable;
                    let size_fraction = thumb_px / track_length;
                    let start_px = mirror(normalized).mul_add(
                        traversable - thumb_px,
                        visibility.resolved_main_axis_margin_px(),
                    );
                    return Some((
                        axis,
                        size_fraction.clamp(0.0, 1.0),
                        (start_px / track_length).clamp(0.0, 1.0),
                    ));
                }
            }
            let (fraction, normalized) = state.thumb_fraction_and_offset_for(axis);
            let start_fraction = mirror(normalized) * (1.0 - fraction);
            return Some((axis, fraction, start_fraction));
        }
        let parent = parents.get(current).ok()?;
        current = parent.parent();
    }
    None
}
