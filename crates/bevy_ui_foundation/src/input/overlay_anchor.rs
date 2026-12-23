//! Overlay host and anchor placement math.

use crate::core::{MAX_ANCESTOR_WALK, UiStyle, ancestor_chain, logical_rect};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::ecs::system::Query;
use bevy::math::{Rect, Vec2};
use bevy::picking::Pickable;
use bevy::ui::{ComputedNode, Node, PositionType, UiGlobalTransform, Val, ZIndex};

/// Stacking order used by [`OverlayHost`], above regular UI content.
pub const OVERLAY_HOST_Z_INDEX: i32 = 1_000;

/// Default viewport margin kept by flip-to-fit overlay placement, in logical
/// pixels (Flutter's `positionDependentBox` default margin,
/// `painting/geometry.dart:48`).
pub const DEFAULT_OVERLAY_FLIP_MARGIN: f32 = 10.0;

/// Default padding kept between a menu panel and every viewport edge, in
/// logical pixels (Flutter's `CupertinoMenuAnchor.overlayPadding` default,
/// `EdgeInsets.all(8)`, `cupertino/menu_anchor.dart`).
pub const DEFAULT_MENU_OVERLAY_PADDING_DP: f32 = 8.0;

/// Default gap kept between a menu panel and its anchor along the
/// attachment direction, in logical pixels.
///
/// Flutter's `_MenuOverlayState._kAttachmentOffset` is `Offset(0, 8)`
/// scaled by the resolved vertical direction
/// (`cupertino/menu_anchor.dart:1402-1416`).
pub const DEFAULT_MENU_ATTACHMENT_OFFSET_DP: f32 = 8.0;

/// Full-viewport top-layer container for overlays, holding the ordered
/// overlay entry list (Flutter's `OverlayState`, `widgets/overlay.dart`).
///
/// Inserting this component onto a bare entity configures it as an
/// `PositionType::Absolute`, `100%` x `100%` node with
/// [`OVERLAY_HOST_Z_INDEX`] and `Pickable::IGNORE` through required
/// components. [`Self::spawn`] performs the same setup explicitly and returns
/// the created entity.
///
/// The entry list is the host's Z-order: later entries paint above earlier
/// ones. [`sync_overlay_host_entries_system`](super::sync_overlay_host_entries_system)
/// mirrors the list into the host's `Children` order each frame; entries are
/// expected to be spawned as children of the host (or reparented under it).
#[derive(Component, Debug, Default, Clone, PartialEq, Eq, Hash)]
#[require(
    Node = overlay_host_node(),
    ZIndex = ZIndex(OVERLAY_HOST_Z_INDEX),
    Pickable = Pickable::IGNORE
)]
pub struct OverlayHost {
    /// Entry entities in bottom-to-top Z-order.
    entries: Vec<Entity>,
}

impl OverlayHost {
    /// Creates an empty overlay host (no entries).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Spawns a configured overlay host, optionally parented under `parent`.
    #[must_use]
    pub fn spawn(commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let entity = overlay_host_style().spawn_node_entity(commands, parent);
        commands.entity(entity).insert(Self::new());
        entity
    }

    /// Returns the entry entities in bottom-to-top Z-order.
    #[must_use]
    pub fn entries(&self) -> &[Entity] {
        &self.entries
    }

    /// Returns `true` when `entry` is mounted in this host's entry list
    /// (Flutter's `OverlayEntry.mounted`, `widgets/overlay.dart:197`).
    #[must_use]
    pub fn is_mounted(&self, entry: Entity) -> bool {
        self.entries.contains(&entry)
    }

    /// Returns the topmost (last inserted) entry, if any.
    #[must_use]
    pub fn top_entry(&self) -> Option<Entity> {
        self.entries.last().copied()
    }

    /// Inserts `entry` on top of the stack (Flutter's
    /// `OverlayState.insert`, `widgets/overlay.dart:813`).
    ///
    /// Re-inserting an already-mounted entry moves it to the top instead of
    /// duplicating it.
    pub fn insert_entry(&mut self, entry: Entity) {
        self.remove_entry(entry);
        self.entries.push(entry);
    }

    /// Inserts `entry` at `index` in bottom-to-top order, clamped to the
    /// list bounds (Flutter's `OverlayState.insertAll` insertion index,
    /// `widgets/overlay.dart:771-782`).
    pub fn insert_entry_at(&mut self, index: usize, entry: Entity) {
        self.remove_entry(entry);
        let index = index.min(self.entries.len());
        self.entries.insert(index, entry);
    }

    /// Inserts `entry` directly below `below` (Flutter's `insert(...,
    /// below: ...)`); a missing `below` reference falls back to the bottom
    /// of the stack.
    pub fn insert_entry_below(&mut self, entry: Entity, below: Entity) {
        self.remove_entry(entry);
        let index = self
            .entries
            .iter()
            .position(|candidate| *candidate == below)
            .unwrap_or(0);
        self.entries.insert(index, entry);
    }

    /// Inserts `entry` directly above `above` (Flutter's `insert(...,
    /// above: ...)`); a missing `above` reference falls back to the top of
    /// the stack.
    pub fn insert_entry_above(&mut self, entry: Entity, above: Entity) {
        self.remove_entry(entry);
        let index = self
            .entries
            .iter()
            .position(|candidate| *candidate == above)
            .map_or(self.entries.len(), |position| position + 1);
        self.entries.insert(index, entry);
    }

    /// Removes `entry` from the list without despawning it (Flutter's
    /// `OverlayState.remove` / `OverlayEntry.remove`,
    /// `widgets/overlay.dart:284`), returning whether it was mounted.
    pub fn remove_entry(&mut self, entry: Entity) -> bool {
        let Some(index) = self
            .entries
            .iter()
            .position(|candidate| *candidate == entry)
        else {
            return false;
        };
        self.entries.remove(index);
        true
    }

    /// Moves `entry` to the top of the stack (its Z-order becomes highest),
    /// returning whether it was mounted (Flutter's `OverlayState.rearrange`
    /// for a single entry, `widgets/overlay.dart:842`).
    pub fn bring_to_front(&mut self, entry: Entity) -> bool {
        if !self.remove_entry(entry) {
            return false;
        }
        self.entries.push(entry);
        true
    }
}

/// Returns the laid-out rect of the topmost ancestor of `start` (the root UI
/// node of its subtree), in logical pixels.
///
/// Used as the viewport for child-of-anchor portals and layer-link
/// followers, whose immediate parent rect is the anchor itself and therefore
/// cannot serve as the clamp/flip viewport.
pub(super) fn ancestor_root_rect(
    start: Entity,
    child_ofs: &Query<&ChildOf>,
    nodes: &Query<(&ComputedNode, &UiGlobalTransform)>,
) -> Option<Rect> {
    let root = ancestor_chain(child_ofs, start, MAX_ANCESTOR_WALK)
        .last()
        .copied()
        .unwrap_or(start);
    let (computed, transform) = nodes.get(root).ok()?;
    Some(logical_rect(computed, transform))
}

/// Side of the anchor a portal is placed on, mirroring Flutter's
/// `CompositedTransformFollower` anchors used by menus and tooltips.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AnchorSide {
    /// Below the anchor (dropdown / menu default).
    #[default]
    Below,
    /// Above the anchor (menu flipping upward).
    Above,
    /// To the left of the anchor.
    Left,
    /// To the right of the anchor.
    Right,
}

/// Cross-axis alignment of a portal relative to its [`AnchorSide`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AnchorAlign {
    /// Align leading edges (`start`).
    #[default]
    Start,
    /// Center on the anchor (`center`).
    Center,
    /// Align trailing edges (`end`).
    End,
}

/// Placement of an anchored [`crate::input::OverlayPortal`] relative to its anchor entity.
///
/// Mirrors Flutter's overlay follower / `DropdownMenu` positioning without the
/// `CompositedTransformTarget` machinery: [`crate::input::position_overlay_portals_system`]
/// reads the anchor's resolved rect and writes absolute `left` / `top` on the
/// portal node.
///
/// When the portal root is a child of its anchor and the placement is
/// expressible in Bevy's `PopoverPlacement` terms (see the
/// `main_axis_gap` / `cross_axis_offset` helpers), the foundation
/// delegates positioning to Bevy's popover placement system instead; the pure
/// [`anchored_position`] / [`anchored_position_in_viewport`] math below then
/// serves as the overflow oracle and the fallback for every other shape.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OverlayAnchorPlacement {
    /// Which side of the anchor the portal is placed on.
    pub side: AnchorSide,
    /// Cross-axis alignment against the anchor.
    pub align: AnchorAlign,
    /// Extra logical-pixel offset applied after alignment.
    pub offset: Vec2,
}

impl OverlayAnchorPlacement {
    /// Creates a placement with the default side / alignment and no offset.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Places the portal below the anchor (menu / dropdown default).
    #[must_use]
    pub const fn below_start() -> Self {
        Self {
            side: AnchorSide::Below,
            align: AnchorAlign::Start,
            offset: Vec2::ZERO,
        }
    }

    /// Sets the anchor side.
    #[must_use]
    pub const fn side(mut self, side: AnchorSide) -> Self {
        self.side = side;
        self
    }

    /// Sets the cross-axis alignment.
    #[must_use]
    pub const fn align(mut self, align: AnchorAlign) -> Self {
        self.align = align;
        self
    }

    /// Sets an extra offset in logical pixels.
    #[must_use]
    pub const fn offset(mut self, offset: Vec2) -> Self {
        self.offset = offset;
        self
    }

    /// Offset component along the placement's cross axis, in logical pixels.
    ///
    /// Bevy's `PopoverPlacement` carries only a scalar `gap` along the side
    /// direction, so a non-zero cross-axis offset cannot be delegated to
    /// Bevy's popover placement and keeps foundation positioning.
    #[must_use]
    pub(crate) const fn cross_axis_offset(self) -> f32 {
        match self.side {
            AnchorSide::Below | AnchorSide::Above => self.offset.x,
            AnchorSide::Left | AnchorSide::Right => self.offset.y,
        }
    }

    /// Signed Bevy `gap` reproducing this placement's main-axis offset.
    ///
    /// Bevy measures `gap` outward from the anchor along `side` (below:
    /// `anchor.max.y + gap`; above: `anchor.min.y - gap`; right:
    /// `anchor.max.x + gap`; left: `anchor.min.x - gap`), so the foundation
    /// offset component flips sign for the `Above` / `Left` sides. Positive
    /// and negative gaps are both accepted by Bevy's placement math.
    #[must_use]
    pub(crate) const fn main_axis_gap(self) -> f32 {
        match self.side {
            AnchorSide::Below => self.offset.y,
            AnchorSide::Above => -self.offset.y,
            AnchorSide::Right => self.offset.x,
            AnchorSide::Left => -self.offset.x,
        }
    }
}

/// Returns the top-left position for a portal of `size` placed next to
/// `anchor`, in the same coordinate space as `anchor`.
///
/// This is the pure positioning core of [`crate::input::position_overlay_portals_system`] and
/// is usable for tooltips, menus, and popovers in any layout backend.
#[must_use]
pub fn anchored_position(anchor: Rect, size: Vec2, placement: OverlayAnchorPlacement) -> Vec2 {
    let mut position = match placement.side {
        AnchorSide::Below => Vec2::new(anchor.min.x, anchor.max.y),
        AnchorSide::Above => Vec2::new(anchor.min.x, anchor.min.y - size.y),
        AnchorSide::Left => Vec2::new(anchor.min.x - size.x, anchor.min.y),
        AnchorSide::Right => Vec2::new(anchor.max.x, anchor.min.y),
    };
    match placement.side {
        AnchorSide::Below | AnchorSide::Above => {
            position.x = match placement.align {
                AnchorAlign::Start => anchor.min.x,
                AnchorAlign::Center => size.x.mul_add(-0.5, anchor.center().x),
                AnchorAlign::End => anchor.max.x - size.x,
            };
        }
        AnchorSide::Left | AnchorSide::Right => {
            position.y = match placement.align {
                AnchorAlign::Start => anchor.min.y,
                AnchorAlign::Center => size.y.mul_add(-0.5, anchor.center().y),
                AnchorAlign::End => anchor.max.y - size.y,
            };
        }
    }
    position + placement.offset
}

/// Positions a portal of `size` relative to an arbitrary anchor point.
///
/// Flutter's overlay followers anchor to a local [`Offset`](Vec2) rather than a
/// widget rect; this treats the point as a zero-sized anchor so `below` starts
/// at the point, `above` ends at it, and the cross-axis alignment still applies.
#[must_use]
pub fn anchored_position_at(anchor: Vec2, size: Vec2, placement: OverlayAnchorPlacement) -> Vec2 {
    anchored_position(Rect::from_center_size(anchor, Vec2::ZERO), size, placement)
}

/// Returns the top-left position for a portal of `size` next to `anchor`,
/// shifted back inside `viewport` when it overhangs.
///
/// Mirrors Flutter's `DesktopTextSelectionToolbarLayoutDelegate.getPositionForChild`:
/// the child is first placed on the requested side by [`anchored_position`] and
/// then translated back by any overhang on the leading or trailing edge.
#[must_use]
pub fn anchored_position_in_viewport(
    anchor: Rect,
    size: Vec2,
    placement: OverlayAnchorPlacement,
    viewport: Rect,
) -> Vec2 {
    let position = anchored_position(anchor, size, placement);
    Vec2::new(
        shift_into_viewport(position.x, size.x, viewport.min.x, viewport.max.x),
        shift_into_viewport(position.y, size.y, viewport.min.y, viewport.max.y),
    )
}

/// Returns the top-left position for a portal of `size` next to `anchor`,
/// flipping sides when the requested side does not fit the viewport.
///
/// Mirrors Flutter's `positionDependentBox`
/// (`painting/geometry.dart:42-72`, used by `Tooltip`): the child is placed
/// below the target when `preferBelow` and it fits below, above when it does
/// not fit below but fits above (and symmetrically for a `preferAbove`
/// placement), horizontally centred on the target and kept at least
/// `margin` from the container edges. Flutter's default margin there is
/// `10.0` ([`DEFAULT_OVERLAY_FLIP_MARGIN`]); callers opt into flipping by
/// passing the margin they want, so [`anchored_position_in_viewport`] keeps
/// its margin-free clamp for every existing placement. The flipped placement
/// mirrors the main-axis offset (a `+offset` gap below the anchor becomes a
/// `-offset` gap above it) and, on the cross axis, mirrors the alignment
/// (`Start` <-> `End`) when the chosen placement would overhang — both axes
/// can flip. When neither side fits the requested side wins and the
/// [`anchored_position_in_viewport`] shift clamps the child inside.
#[must_use]
pub fn anchored_position_flipped(
    anchor: Rect,
    size: Vec2,
    placement: OverlayAnchorPlacement,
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
    let requested = anchored_position(anchor, size, placement);
    let flipped_placement = match placement.side {
        AnchorSide::Below => placement
            .side(AnchorSide::Above)
            .offset(Vec2::new(placement.offset.x, -placement.offset.y)),
        AnchorSide::Above => placement
            .side(AnchorSide::Below)
            .offset(Vec2::new(placement.offset.x, -placement.offset.y)),
        AnchorSide::Left => placement
            .side(AnchorSide::Right)
            .offset(Vec2::new(-placement.offset.x, placement.offset.y)),
        AnchorSide::Right => placement
            .side(AnchorSide::Left)
            .offset(Vec2::new(-placement.offset.x, placement.offset.y)),
    };
    let flipped = anchored_position(anchor, size, flipped_placement);
    let fits_on_side = |side: AnchorSide, position: Vec2| match side {
        AnchorSide::Below => position.y + size.y <= inner.max.y,
        AnchorSide::Above => position.y >= inner.min.y,
        AnchorSide::Left => position.x >= inner.min.x,
        AnchorSide::Right => position.x + size.x <= inner.max.x,
    };
    let chosen_placement = if fits_on_side(placement.side, requested)
        || !fits_on_side(flipped_placement.side, flipped)
    {
        placement
    } else {
        flipped_placement
    };
    let chosen = anchored_position(anchor, size, chosen_placement);
    // Cross-axis flip (WP-12/FOK-10): when the chosen placement overhangs
    // the inner viewport on the cross axis, mirror the cross-axis alignment
    // (`Start` <-> `End`; `Center` is its own mirror) and keep the mirrored
    // placement when it fits on that axis. The main axis already flipped
    // above, so both axes can flip before the final margin clamp.
    let mirrored_placement = chosen_placement.align(mirror_align(chosen_placement.align));
    let mirrored = anchored_position(anchor, size, mirrored_placement);
    let cross_fits = |position: Vec2| match chosen_placement.side {
        AnchorSide::Below | AnchorSide::Above => {
            position.x >= inner.min.x && position.x + size.x <= inner.max.x
        }
        AnchorSide::Left | AnchorSide::Right => {
            position.y >= inner.min.y && position.y + size.y <= inner.max.y
        }
    };
    let chosen = if cross_fits(chosen) || !cross_fits(mirrored) {
        chosen
    } else {
        mirrored
    };
    Vec2::new(
        shift_into_viewport(chosen.x, size.x, inner.min.x, inner.max.x),
        shift_into_viewport(chosen.y, size.y, inner.min.y, inner.max.y),
    )
}

/// Returns the top-left position for a menu panel of `size` anchored to
/// `anchor` inside `viewport`.
///
/// Mirrors Flutter's Cupertino menu layout delegate
/// (`_MenuLayoutDelegate`, `cupertino/menu_anchor.dart:1225-1369`
/// together with the ratio resolution in
/// `_MenuOverlayState._resolvePosition`, `:940-976`).
///
/// The preferred side comes from the anchor's midpoint ratios inside the
/// viewport: below when the midpoint sits in the upper 55 % of the
/// viewport height (the menu slightly favours below near the vertical
/// centre), above otherwise; horizontally the panel aligns to the
/// anchor's start edge in the left 40 %, its end edge in the right 40 %,
/// and centred between. The attachment point is the anchor point named by
/// that alignment pushed `attachment_offset` away from the anchor along
/// the vertical direction (applied by the caller, [`DEFAULT_MENU_ATTACHMENT_OFFSET_DP`]
/// by default), and the panel hangs from it on the opposite alignment.
/// When the desired position overhangs the viewport shrunk by
/// `overlay_padding` on the main axis, the position flips across the
/// anchor's midpoint (`flip = 2 * center - desired - size`); when the
/// flipped position overhangs too, the panel clamps to the corresponding
/// viewport edge instead. A panel at least as wide as the viewport pins
/// to the padded start edge (and shifts vertically on the axis of least
/// anchor overlap), and a panel at least as tall as the viewport pins to
/// the padded top edge. Non-finite or negative padding/offset inputs
/// sanitise to `0.0`; a degenerate viewport keeps the unclamped desired
/// position.
#[must_use]
pub fn anchored_menu_position(
    anchor: Rect,
    size: Vec2,
    viewport: Rect,
    overlay_padding: f32,
    attachment_offset: f32,
) -> Vec2 {
    let padding = sanitize_menu_padding(overlay_padding);
    let offset = sanitize_menu_padding(attachment_offset);
    // `_resolvePosition`: ratios of the anchor midpoint inside the
    // overlay (viewport-relative here, the overlay origin is 0 in
    // Flutter), then the side/alignment they select.
    let midpoint = anchor.center();
    let viewport_width = viewport.width();
    let viewport_height = viewport.height();
    let x_ratio = if viewport_width > 0.0 {
        (midpoint.x - viewport.min.x) / viewport_width
    } else {
        0.5
    };
    let y_ratio = if viewport_height > 0.0 {
        (midpoint.y - viewport.min.y) / viewport_height
    } else {
        0.5
    };
    let dy: f32 = if y_ratio < 0.55 { 1.0 } else { -1.0 };
    let dx: f32 = if x_ratio < 0.4 {
        -1.0
    } else if x_ratio > 0.6 {
        1.0
    } else {
        0.0
    };
    // `Alignment(dx, dy).withinRect(anchorRect) + _kAttachmentOffset * dy`
    // and `desired = attachmentPoint - Alignment(dx, -dy).alongSize(size)`;
    // `(value + 1) / 2` is the alignment fraction along each axis.
    let fraction_x = f32::midpoint(dx, 1.0);
    let fraction_y = f32::midpoint(dy, 1.0);
    let attachment_x = fraction_x.mul_add(anchor.width(), anchor.min.x);
    let attachment_y = offset.mul_add(dy, fraction_y.mul_add(anchor.height(), anchor.min.y));
    let desired_x = fraction_x.mul_add(-size.x, attachment_x);
    let desired_y = f32::midpoint(-dy, 1.0).mul_add(-size.y, attachment_y);
    if viewport_width <= 0.0 || viewport_height <= 0.0 {
        return Vec2::new(desired_x, desired_y);
    }
    // `_positionChild`: horizontal placement resolves first because the
    // vertical overlap avoidance below reads its outcome.
    let mut x = desired_x;
    let mut has_horizontal_overlap = false;
    if size.x >= viewport_width {
        x = viewport.min.x + padding;
        has_horizontal_overlap = true;
    } else if x < viewport.min.x + padding {
        let flip_x = midpoint.x.mul_add(2.0, -desired_x - size.x);
        if flip_x > viewport.max.x - size.x - padding || flip_x < viewport.min.x + padding {
            x = viewport.min.x + padding;
            has_horizontal_overlap = true;
        } else {
            x = flip_x;
        }
    } else if x > viewport.max.x - size.x - padding {
        let flip_x = midpoint.x.mul_add(2.0, -desired_x - size.x);
        if flip_x < viewport.min.x + padding || flip_x > viewport.max.x - size.x - padding {
            x = viewport.max.x - size.x - padding;
            has_horizontal_overlap = true;
        } else {
            x = flip_x;
        }
    }
    if size.y >= viewport_height {
        return Vec2::new(x, viewport.min.y + padding);
    }
    let mut y = desired_y;
    if has_horizontal_overlap && anchor.width() > 0.0 && anchor.height() > 0.0 {
        // Both horizontal edges overlap: shift vertically by the smaller
        // overlap so the panel stops covering the anchor.
        let below = anchor.max.y - y;
        let above = y + size.y - anchor.min.y;
        if below > 0.0 && above > 0.0 {
            y = if below > above {
                anchor.min.y - size.y
            } else {
                anchor.max.y
            };
        }
    }
    let over_top = |candidate: f32| candidate < viewport.min.y + padding;
    let over_bottom = |candidate: f32| candidate > viewport.max.y - size.y - padding;
    if over_top(y) {
        let flip_y = midpoint.y.mul_add(2.0, -desired_y - size.y);
        y = if over_top(flip_y) || over_bottom(flip_y) {
            viewport.min.y + padding
        } else {
            flip_y
        };
    } else if over_bottom(y) {
        let flip_y = midpoint.y.mul_add(2.0, -desired_y - size.y);
        y = if over_top(flip_y) || over_bottom(flip_y) {
            viewport.max.y - size.y - padding
        } else {
            flip_y
        };
    }
    Vec2::new(x, y)
}

/// Sanitises a menu padding/offset input: finite and non-negative values
/// pass through, everything else collapses to `0.0`.
fn sanitize_menu_padding(value: f32) -> f32 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        0.0
    }
}

/// Mirrors a cross-axis alignment (`Start` <-> `End`); `Center` is unchanged.
const fn mirror_align(align: AnchorAlign) -> AnchorAlign {
    match align {
        AnchorAlign::Start => AnchorAlign::End,
        AnchorAlign::Center => AnchorAlign::Center,
        AnchorAlign::End => AnchorAlign::Start,
    }
}

/// Translates one axis back inside `min..=max` by its overhang.
///
/// A child larger than the viewport keeps Flutter's behavior: it is aligned to
/// the trailing edge after the leading-edge correction, so both corrections
/// apply in order.
pub(super) fn shift_into_viewport(value: f32, size: f32, min: f32, max: f32) -> f32 {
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

/// Returns the style used by [`OverlayHost`].
fn overlay_host_style() -> UiStyle {
    UiStyle {
        position_type: PositionType::Absolute,
        top: Val::Px(0.0),
        right: Val::Px(0.0),
        bottom: Val::Px(0.0),
        left: Val::Px(0.0),
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        z_index: Some(ZIndex(OVERLAY_HOST_Z_INDEX)),
        pickable_ignore: true,
        ..UiStyle::default()
    }
}

/// Returns the node used by [`OverlayHost`]'s required-component default.
fn overlay_host_node() -> Node {
    overlay_host_style().to_node()
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::float_cmp,
        reason = "exact positions are the contract of the ported delegate math"
    )]
    use super::{
        DEFAULT_MENU_ATTACHMENT_OFFSET_DP, DEFAULT_MENU_OVERLAY_PADDING_DP, anchored_menu_position,
    };
    use bevy::math::{Rect, Vec2};

    /// Flutter reference viewport for the cases below (400x800 overlay).
    fn viewport() -> Rect {
        Rect::new(0.0, 0.0, 400.0, 800.0)
    }

    #[test]
    fn menu_position_below_anchor_in_upper_left_with_attachment_gap() {
        // Anchor midpoint ratio (0.19, 0.15): below, start-aligned; the
        // panel top sits attachment_offset below the anchor bottom
        // (`menu_anchor.dart:940-976`, `_kAttachmentOffset`).
        let anchor = Rect::new(16.0, 100.0, 136.0, 144.0);
        let position = anchored_menu_position(
            anchor,
            Vec2::new(250.0, 132.0),
            viewport(),
            DEFAULT_MENU_OVERLAY_PADDING_DP,
            DEFAULT_MENU_ATTACHMENT_OFFSET_DP,
        );
        assert_eq!(position, Vec2::new(16.0, 152.0));
    }

    #[test]
    fn menu_position_above_anchor_near_bottom() {
        // Midpoint ratio y = 0.90 >= 0.55: the panel grows upward, its
        // bottom attachment_offset above the anchor top.
        let anchor = Rect::new(16.0, 700.0, 136.0, 744.0);
        let position =
            anchored_menu_position(anchor, Vec2::new(250.0, 200.0), viewport(), 8.0, 8.0);
        assert_eq!(position, Vec2::new(16.0, 492.0));
    }

    #[test]
    fn menu_position_centered_horizontally_in_middle_band() {
        // Midpoint ratio x = 0.5: centred on the anchor midpoint.
        let anchor = Rect::new(140.0, 100.0, 260.0, 144.0);
        let position =
            anchored_menu_position(anchor, Vec2::new(250.0, 132.0), viewport(), 8.0, 8.0);
        assert_eq!(position.x, 75.0);
        assert_eq!(position.y, 152.0);
    }

    #[test]
    fn menu_position_flips_across_anchor_when_desired_overhangs_bottom() {
        // Donor case from `_positionChild`: midpoint ratio y = 0.54 keeps
        // the below preference, a 480-tall panel does not fit below, and
        // the flip across the anchor midpoint (1080 - 570 - 480 = 30)
        // fits above.
        let anchor = Rect::new(16.0, 518.0, 136.0, 562.0);
        let viewport = Rect::new(0.0, 0.0, 400.0, 1000.0);
        let position = anchored_menu_position(anchor, Vec2::new(250.0, 480.0), viewport, 8.0, 8.0);
        assert_eq!(position.y, 30.0);
    }

    #[test]
    fn menu_position_clamps_to_padded_edge_when_flip_also_overhangs() {
        // The 700-tall panel fits neither below (desired 152) nor above
        // (flip -608): `_positionChild` pins it to the padded bottom.
        let anchor = Rect::new(16.0, 100.0, 136.0, 144.0);
        let position =
            anchored_menu_position(anchor, Vec2::new(250.0, 700.0), viewport(), 8.0, 8.0);
        assert_eq!(position.y, 92.0);
    }

    #[test]
    fn menu_position_clamps_left_when_flip_would_overhang_right() {
        // Desired x = 0 overhangs the 8dp padded left edge; the flip
        // (2*20 - 0 - 250) overhangs the right edge too, so the panel
        // pins to the padded start (8, ...).
        let anchor = Rect::new(0.0, 100.0, 40.0, 144.0);
        let position =
            anchored_menu_position(anchor, Vec2::new(250.0, 132.0), viewport(), 8.0, 8.0);
        assert_eq!(position.x, 8.0);
    }

    #[test]
    fn menu_position_oversized_panel_pins_to_padded_top() {
        // A panel at least as tall as the viewport pins to the padded
        // top edge (`_positionChild` early return).
        let anchor = Rect::new(16.0, 100.0, 136.0, 144.0);
        let position =
            anchored_menu_position(anchor, Vec2::new(250.0, 900.0), viewport(), 8.0, 8.0);
        assert_eq!(position.y, 8.0);
    }
}
