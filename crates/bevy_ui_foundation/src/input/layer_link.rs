//! `LayerLink` leader/follower positioning (Flutter's `LayerLink` +
//! `CompositedTransformFollower`, `rendering/layer.dart:2406-2463,2591-2622`
//! and `widgets/basic.dart:2022-2101`).
//!
//! Flutter shares one mutable `LayerLink` object between a
//! `CompositedTransformTarget` (leader) and its followers. ECS has no shared
//! mutable object, so the identity is a plain `u64` link id: [`LeaderLink`]
//! registers the leader entity under an id and [`FollowerLink`] follows the
//! leader registered under the same id. [`sync_layer_links_system`] rebuilds
//! the id -> leader-rect map every frame from the leaders' resolved
//! `ComputedNode` / `UiGlobalTransform` (the ECS equivalent of Flutter's
//! per-frame leader registration plus `leaderSize`, `layer.dart:2463`) and
//! writes follower positions as absolute `Node` offsets relative to the
//! follower's parent — the same previous-frame layout contract as the portal
//! positioning fallback. Bevy's own `Popover` delegation is untouched.
//!
//! Anchors are *fractions* of the leader/follower size (`0.0` = leading
//! edge, `0.5` = centre, `1.0` = trailing edge), which is Flutter's
//! `Alignment` mapped by `(alignment + 1) / 2`
//! (`CompositedTransformFollower.targetAnchor`/`followerAnchor`,
//! `basic.dart:2057-2076`; `Alignment.topLeft` is therefore `(0, 0)` here).

use super::overlay_anchor::{DEFAULT_OVERLAY_FLIP_MARGIN, ancestor_root_rect};
use crate::core::logical_rect;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::component::Component;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Query;
use bevy::math::{Rect, Vec2};
use bevy::ui::{ComputedNode, Display, Node, PositionType, UiGlobalTransform, Val};
use std::collections::HashMap;

/// Registers an entity as the leader of a layer link (Flutter's
/// `CompositedTransformTarget` / `LeaderLayer`, `basic.dart:1995-2019`).
///
/// Exactly one leader should carry a given `link` id at a time; when several
/// do, the last one visited in the frame wins (Flutter asserts a single
/// attached leader per link, `layer.dart:2412`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LeaderLink {
    /// Shared link identity matching the followers' [`FollowerLink::link`].
    pub link: u64,
}

impl LeaderLink {
    /// Creates a leader registration for `link`.
    #[must_use]
    pub const fn new(link: u64) -> Self {
        Self { link }
    }
}

/// Follower side of a layer link (Flutter's `CompositedTransformFollower` /
/// `FollowerLayer`, `basic.dart:2022-2101`).
///
/// [`sync_layer_links_system`] positions the follower so its
/// [`Self::follower_anchor`] fraction lines up with the leader's
/// [`Self::target_anchor`] fraction, plus [`Self::offset`]. When no leader
/// is registered under [`Self::link`] and [`Self::show_when_unlinked`] is
/// `false`, the follower is hidden (`Display::None`); when it is `true`
/// (Flutter's default, `basic.dart:2032`), the follower sits at
/// [`Self::unlinked_offset`] inside its parent.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct FollowerLink {
    /// Shared link identity matching the leader's [`LeaderLink::link`].
    pub link: u64,
    /// Fraction of the leader's size at which the follower anchors
    /// (`targetAnchor`; `(0, 0)` = leader's top-left).
    pub target_anchor: Vec2,
    /// Fraction of the follower's own size that lines up with
    /// [`Self::target_anchor`] (`followerAnchor`; `(0, 0)` = top-left).
    pub follower_anchor: Vec2,
    /// Extra offset applied after the anchors line up (`linkedOffset`).
    pub offset: Vec2,
    /// Whether the follower stays visible while unlinked (Flutter default
    /// `true`, `basic.dart:2032`; `layer.dart:2598`).
    pub show_when_unlinked: bool,
    /// Position inside the parent used while unlinked (`unlinkedOffset`).
    pub unlinked_offset: Vec2,
    /// Whether to flip anchor fractions per axis when the follower would
    /// overhang the root viewport (see [`layer_link_position_flipped`]).
    pub flip: bool,
    /// Viewport margin kept when [`Self::flip`] is set, in logical pixels
    /// (Flutter's `positionDependentBox` default `10.0`,
    /// `painting/geometry.dart:48`).
    pub margin: f32,
}

impl FollowerLink {
    /// Top-left anchor fraction (`Alignment.topLeft` mapped by
    /// `(alignment + 1) / 2`).
    pub const TOP_LEFT: Vec2 = Vec2::ZERO;
    /// Centre anchor fraction (`Alignment.center`).
    pub const CENTER: Vec2 = Vec2::splat(0.5);
    /// Bottom-right anchor fraction (`Alignment.bottomRight`).
    pub const BOTTOM_RIGHT: Vec2 = Vec2::ONE;

    /// Creates a follower for `link` with Flutter's defaults: both anchors
    /// at the top-left, no offsets, shown while unlinked, no flipping, and
    /// the default [`DEFAULT_OVERLAY_FLIP_MARGIN`] flip margin.
    #[must_use]
    pub const fn new(link: u64) -> Self {
        Self {
            link,
            target_anchor: Self::TOP_LEFT,
            follower_anchor: Self::TOP_LEFT,
            offset: Vec2::ZERO,
            show_when_unlinked: true,
            unlinked_offset: Vec2::ZERO,
            flip: false,
            margin: DEFAULT_OVERLAY_FLIP_MARGIN,
        }
    }

    /// Sets the leader anchor fraction.
    #[must_use]
    pub const fn target_anchor(mut self, anchor: Vec2) -> Self {
        self.target_anchor = anchor;
        self
    }

    /// Sets the follower anchor fraction.
    #[must_use]
    pub const fn follower_anchor(mut self, anchor: Vec2) -> Self {
        self.follower_anchor = anchor;
        self
    }

    /// Sets the linked offset applied after the anchors line up.
    #[must_use]
    pub const fn offset(mut self, offset: Vec2) -> Self {
        self.offset = offset;
        self
    }

    /// Sets whether the follower shows while no leader is registered.
    #[must_use]
    pub const fn show_when_unlinked(mut self, show: bool) -> Self {
        self.show_when_unlinked = show;
        self
    }

    /// Sets the position inside the parent used while unlinked.
    #[must_use]
    pub const fn unlinked_offset(mut self, offset: Vec2) -> Self {
        self.unlinked_offset = offset;
        self
    }

    /// Sets whether overhanging followers flip their anchor fractions
    /// instead of only being clamped into the viewport.
    #[must_use]
    pub const fn flip(mut self, flip: bool) -> Self {
        self.flip = flip;
        self
    }

    /// Sets the viewport margin kept while [`Self::flip`] is enabled; a
    /// non-finite or negative margin becomes `0.0`.
    #[must_use]
    pub const fn margin(mut self, margin: f32) -> Self {
        self.margin = if margin.is_finite() && margin > 0.0 {
            margin
        } else {
            0.0
        };
        self
    }
}

impl Default for FollowerLink {
    fn default() -> Self {
        Self::new(0)
    }
}

/// Returns the top-left position aligning `follower_anchor` of a follower.
///
/// The follower of `size` aligns its `follower_anchor` fraction with the
/// leader's `target_anchor` fraction, plus `offset` (Flutter:
/// `CompositedTransformFollower` brings the two anchor points together,
/// `basic.dart:1989-1992`).
#[must_use]
pub fn layer_link_position(
    leader: Rect,
    size: Vec2,
    target_anchor: Vec2,
    follower_anchor: Vec2,
    offset: Vec2,
) -> Vec2 {
    leader.min + leader.size() * target_anchor - size * follower_anchor + offset
}

/// Returns [`layer_link_position`], flipping anchor fractions per axis when
/// the follower would overhang `viewport` (shrunk by `margin`).
///
/// Per axis, when the plain position overhangs the inner viewport and the
/// mirrored fraction pair (`1 - fraction` on that axis for both anchors)
/// fits, the mirrored position wins (`targetAnchor=bottomLeft` with
/// `followerAnchor=topLeft` below a leader near the bottom edge flips to
/// the leader's top edge — the fractional form of
/// `positionDependentBox`'s side flip, `painting/geometry.dart:42-72`).
/// Both axes are evaluated independently, then the result is shifted back
/// inside the inner viewport.
#[must_use]
pub fn layer_link_position_flipped(
    leader: Rect,
    size: Vec2,
    target_anchor: Vec2,
    follower_anchor: Vec2,
    offset: Vec2,
    viewport: Rect,
    margin: f32,
) -> Vec2 {
    let margin = if margin.is_finite() && margin > 0.0 {
        margin
    } else {
        0.0
    };
    let inner = Rect::new(
        viewport.min.x + margin,
        viewport.min.y + margin,
        viewport.max.x - margin,
        viewport.max.y - margin,
    );
    let plain = layer_link_position(leader, size, target_anchor, follower_anchor, offset);
    let fits_x = |x: f32| x >= inner.min.x && x + size.x <= inner.max.x;
    let fits_y = |y: f32| y >= inner.min.y && y + size.y <= inner.max.y;
    let mirror_x = layer_link_position(
        leader,
        size,
        Vec2::new(1.0 - target_anchor.x, target_anchor.y),
        Vec2::new(1.0 - follower_anchor.x, follower_anchor.y),
        offset,
    );
    let mirror_y = layer_link_position(
        leader,
        size,
        Vec2::new(target_anchor.x, 1.0 - target_anchor.y),
        Vec2::new(follower_anchor.x, 1.0 - follower_anchor.y),
        offset,
    );
    let x = if fits_x(plain.x) || !fits_x(mirror_x.x) {
        plain.x
    } else {
        mirror_x.x
    };
    let y = if fits_y(plain.y) || !fits_y(mirror_y.y) {
        plain.y
    } else {
        mirror_y.y
    };
    Vec2::new(
        shift_axis_into_viewport(x, size.x, inner.min.x, inner.max.x),
        shift_axis_into_viewport(y, size.y, inner.min.y, inner.max.y),
    )
}

/// Translates one axis back inside `min..=max` by its overhang (the leading
/// correction applies first, then the trailing one, so an oversized child
/// ends up trailing-aligned like Flutter's toolbar delegate clamp).
fn shift_axis_into_viewport(value: f32, size: f32, min: f32, max: f32) -> f32 {
    if !value.is_finite() || !size.is_finite() || !min.is_finite() || !max.is_finite() {
        return value;
    }
    let mut value = value;
    if value < min {
        value += min - value;
    }
    if value + size > max {
        value -= value + size - max;
    }
    value
}

/// Positions every [`FollowerLink`] entity against its [`LeaderLink`]
/// leader, or hides/relocates it while unlinked (see [`FollowerLink`]).
///
/// Leader rects are re-registered each frame from `ComputedNode` +
/// `UiGlobalTransform`, so a follower tracks leader layout, transform
/// animation, and resizes on the next frame (the same one-frame contract as
/// [`position_overlay_portals_system`](super::position_overlay_portals_system)'s
/// foundation path; Bevy's same-frame `Popover` compositing does not apply
/// to this foundation follower). Follower writes are absolute `left`/`top`
/// relative to the follower's parent (or global coordinates when the
/// follower has no laid-out parent), and are skipped when already correct.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: separate queries per role keep the leader map and follower writes borrow-safe"
)]
pub fn sync_layer_links_system(
    leaders: Query<(&LeaderLink, &ComputedNode, &UiGlobalTransform)>,
    mut followers: Query<(
        &FollowerLink,
        &mut Node,
        Option<&ComputedNode>,
        Option<&ChildOf>,
    )>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    child_ofs: Query<&ChildOf>,
) {
    let mut leader_rects: HashMap<u64, Rect> = HashMap::new();
    for (leader, computed, transform) in &leaders {
        leader_rects.insert(leader.link, logical_rect(computed, transform));
    }

    for (follower, mut node, computed, child_of) in &mut followers {
        let inverse = computed.map_or(1.0, |computed| computed.inverse_scale_factor);
        let inverse = if inverse.is_finite() && inverse > 0.0 {
            inverse
        } else {
            1.0
        };
        let size = computed.map_or(Vec2::ZERO, |computed| computed.size() * inverse);
        let parent = child_of.map(ChildOf::parent);
        let parent_origin = parent.and_then(|parent| nodes.get(parent).ok()).map_or(
            Vec2::ZERO,
            |(parent_computed, parent_transform)| {
                logical_rect(parent_computed, parent_transform).min
            },
        );

        let Some(&leader_rect) = leader_rects.get(&follower.link) else {
            if follower.show_when_unlinked {
                if node.display != Display::Flex {
                    node.display = Display::Flex;
                }
                write_absolute(&mut node, follower.unlinked_offset);
            } else if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };

        if node.display == Display::None {
            node.display = Display::Flex;
        }
        let global = if follower.flip {
            parent
                .and_then(|parent| ancestor_root_rect(parent, &child_ofs, &nodes))
                .map_or_else(
                    || {
                        layer_link_position(
                            leader_rect,
                            size,
                            follower.target_anchor,
                            follower.follower_anchor,
                            follower.offset,
                        )
                    },
                    |viewport| {
                        layer_link_position_flipped(
                            leader_rect,
                            size,
                            follower.target_anchor,
                            follower.follower_anchor,
                            follower.offset,
                            viewport,
                            follower.margin,
                        )
                    },
                )
        } else {
            layer_link_position(
                leader_rect,
                size,
                follower.target_anchor,
                follower.follower_anchor,
                follower.offset,
            )
        };
        write_absolute(&mut node, global - parent_origin);
    }
}

/// Writes absolute `left`/`top` on `node` when they (or the position type)
/// differ from `local`.
fn write_absolute(node: &mut Mut<'_, Node>, local: Vec2) {
    let left = Val::Px(local.x);
    let top = Val::Px(local.y);
    if node.position_type != PositionType::Absolute {
        node.position_type = PositionType::Absolute;
    }
    if node.left != left {
        node.left = left;
    }
    if node.top != top {
        node.top = top;
    }
}
