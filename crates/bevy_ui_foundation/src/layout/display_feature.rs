//! Display features (foldables/hinges/cutouts) and
//! [`DisplayFeatureSubScreen`], equivalent to Flutter's
//! `dart:ui.DisplayFeature` model
//! (`engine/src/flutter/lib/ui/platform_dispatcher.dart:2719-2832`),
//! `DisplayFeatureSubScreen`
//! (`widgets/display_feature_sub_screen.dart:54-257`), and
//! `MediaQueryData.removeDisplayFeatures`
//! (`widgets/media_query.dart:1202-1238`) under Bevy's layout model
//! (WP-9/A6/F1, ADAPT-02).
//!
//! Bevy/winit reports no display features of its own, so the values
//! are host-fed through [`MediaQueryData::display_features`] exactly
//! like the other platform fields; this module owns the pure
//! sub-screen arithmetic and the [`DisplayFeatureSubScreen`] builder.
//!
//! The builder turns the closest sub-screen into a `bevy_ui` wrapper
//! [`Node`](bevy::ui::Node) (Flutter composes a `Padding` widget the
//! same way, `display_feature_sub_screen.dart:110-118`): the wrapper's
//! padding is the sub-screen offset and the wrapper carries the
//! [`MediaQueryDataComponent`] for its subtree with the avoided
//! insets removed.
//!
//! The source view size and absolute feature bounds are kept exactly
//! like Flutter's `removeDisplayFeatures`
//! (`media_query.dart:1202-1238`, ADAPT-05). The selected sub-screen
//! itself is exposed as bookkeeping on
//! [`DisplayFeatureSubScreenNode::last_sub_screen`].
//!
//! Coordinates are logical pixels with the origin at the view's
//! top-left, matching `dart:ui.Rect` bounds as consumed by Flutter
//! (`platform_dispatcher.dart:2728-2739`).

use super::layout_builder::resolve_builder_direction;
use super::padding_delta::{
    PaddingDeltaLayer, PaddingDeltaSource, cleanup_padding_delta_layers, split_padding_addition,
    sync_padding_delta_layer,
};
use crate::core::{
    AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle, current_spawn_direction,
};
use crate::display::UiDirectionality;
use crate::layout::{TextDirection, UiRect};
use crate::media_query::{MediaQueryData, MediaQueryDataComponent, nearest_media_query};
use crate::numeric::{non_negative_or, positive_or};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::Without;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::Vec2;
use bevy::ui::{Node, UiRect as BevyUiRect, Val};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// An axis-aligned rectangle in logical pixels (Flutter's `Rect`),
/// stored as explicit edges.
///
/// Constructors sanitise: non-finite or negative coordinates
/// collapse to `0.0` and an inverted rectangle (`right < left` /
/// `bottom < top`) is normalised to the non-empty span, so corrupt
/// host values cannot poison the arithmetic.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DisplayRect {
    /// Left edge.
    pub left: f32,
    /// Top edge.
    pub top: f32,
    /// Right edge (invariant after sanitisation: `>= left`).
    pub right: f32,
    /// Bottom edge (invariant after sanitisation: `>= top`).
    pub bottom: f32,
}

impl DisplayRect {
    /// Creates a rectangle from explicit edges, sanitised (see the
    /// type docs).
    #[must_use]
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        let left = non_negative_or(left, 0.0);
        let top = non_negative_or(top, 0.0);
        let right = non_negative_or(right, 0.0).max(left);
        let bottom = non_negative_or(bottom, 0.0).max(top);
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Creates a rectangle from its top-left corner and extent
    /// (Flutter's `Rect.fromLTWH`,
    /// `display_feature_sub_screen.dart:208`).
    #[must_use]
    pub const fn from_ltwh(left: f32, top: f32, width: f32, height: f32) -> Self {
        Self::new(
            left,
            top,
            left + non_negative_or(width, 0.0),
            top + non_negative_or(height, 0.0),
        )
    }

    /// Returns a sanitised copy, repairing direct field writes.
    #[must_use]
    pub const fn sanitized(self) -> Self {
        Self::new(self.left, self.top, self.right, self.bottom)
    }

    /// Horizontal extent (`right - left` after sanitisation).
    #[must_use]
    pub const fn width(self) -> f32 {
        let rect = self.sanitized();
        rect.right - rect.left
    }

    /// Vertical extent (`bottom - top` after sanitisation).
    #[must_use]
    pub const fn height(self) -> f32 {
        let rect = self.sanitized();
        rect.bottom - rect.top
    }

    /// The shorter of [`Self::width`] and [`Self::height`] (Flutter's
    /// `Rect.shortestSide`, the input to the obstruction test in
    /// `display_feature_sub_screen.dart:136`).
    #[must_use]
    pub const fn shortest_side(self) -> f32 {
        let width = self.width();
        let height = self.height();
        if width < height { width } else { height }
    }

    /// The top-left corner as a [`Vec2`].
    #[must_use]
    pub const fn top_left(self) -> Vec2 {
        let rect = self.sanitized();
        Vec2::new(rect.left, rect.top)
    }

    /// The extent as a [`Vec2`] size.
    #[must_use]
    pub const fn size(self) -> Vec2 {
        Vec2::new(self.width(), self.height())
    }

    /// Returns `true` when the two rectangles share a positive-area
    /// overlap (Flutter's `Rect.overlaps`: strict edge tests, so
    /// rectangles that only touch along an edge do not overlap).
    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        let rect = self.sanitized();
        let other = other.sanitized();
        rect.left < other.right
            && rect.right > other.left
            && rect.top < other.bottom
            && rect.bottom > other.top
    }
}

/// Physical kind of a [`DisplayFeature`], mirroring `dart:ui`'s
/// `DisplayFeatureType` (`platform_dispatcher.dart:2790-2804`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum DisplayFeatureType {
    /// The feature is new and not yet known (the default).
    #[default]
    Unknown,
    /// A fold in a flexible screen without a physical gap; it does
    /// not obstruct drawing (`platform_dispatcher.dart:2794-2797`).
    Fold,
    /// A physical separation with a hinge between two panels; it
    /// obstructs (`platform_dispatcher.dart:2799-2800`).
    Hinge,
    /// A non-displaying area (camera/sensor housing); it obstructs
    /// (`platform_dispatcher.dart:2802-2803`).
    Cutout,
}

impl DisplayFeatureType {
    /// Every feature type in stable declaration order.
    pub const ALL: [Self; 4] = [Self::Unknown, Self::Fold, Self::Hinge, Self::Cutout];

    /// Returns `true` for [`Self::Unknown`].
    #[must_use]
    pub const fn is_unknown(self) -> bool {
        matches!(self, Self::Unknown)
    }

    /// Returns `true` for [`Self::Fold`].
    #[must_use]
    pub const fn is_fold(self) -> bool {
        matches!(self, Self::Fold)
    }

    /// Returns `true` for [`Self::Hinge`].
    #[must_use]
    pub const fn is_hinge(self) -> bool {
        matches!(self, Self::Hinge)
    }

    /// Returns `true` for [`Self::Cutout`].
    #[must_use]
    pub const fn is_cutout(self) -> bool {
        matches!(self, Self::Cutout)
    }

    /// Returns `true` when this kind physically obstructs the
    /// display: hinges and cutouts obstruct, folds do not
    /// (`platform_dispatcher.dart:2700-2702`).
    #[must_use]
    pub const fn obstructs(self) -> bool {
        matches!(self, Self::Hinge | Self::Cutout)
    }
}

/// Posture of a foldable feature, mirroring `dart:ui`'s
/// `DisplayFeatureState` (`platform_dispatcher.dart:2817-2832`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum DisplayFeatureState {
    /// The feature is a cutout or the state is not yet known (the
    /// default).
    #[default]
    Unknown,
    /// The device is completely open; the screens form a flat
    /// surface.
    PostureFlat,
    /// Intermediate fold angle: the screens face each other at a
    /// non-flat angle.
    PostureHalfOpened,
}

impl DisplayFeatureState {
    /// Every feature state in stable declaration order.
    pub const ALL: [Self; 3] = [Self::Unknown, Self::PostureFlat, Self::PostureHalfOpened];

    /// Returns `true` for [`Self::Unknown`].
    #[must_use]
    pub const fn is_unknown(self) -> bool {
        matches!(self, Self::Unknown)
    }

    /// Returns `true` for [`Self::PostureFlat`].
    #[must_use]
    pub const fn is_posture_flat(self) -> bool {
        matches!(self, Self::PostureFlat)
    }

    /// Returns `true` for [`Self::PostureHalfOpened`].
    #[must_use]
    pub const fn is_posture_half_opened(self) -> bool {
        matches!(self, Self::PostureHalfOpened)
    }
}

/// One obstructing or posture-reporting region of the view
/// (Flutter's `dart:ui.DisplayFeature`,
/// `platform_dispatcher.dart:2719-2769`).
///
/// `bounds` are in logical pixels in view coordinates. Cutouts
/// always carry [`DisplayFeatureState::Unknown`] (Flutter asserts
/// this in debug builds, `platform_dispatcher.dart:2722-2726`);
/// [`Self::new`] and [`Self::sanitized`] enforce it by repair instead
/// of assertion.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DisplayFeature {
    /// The area the feature occupies, in view coordinates.
    pub bounds: DisplayRect,
    /// Physical kind of the feature.
    pub feature_type: DisplayFeatureType,
    /// Posture for folds and hinges; always
    /// [`DisplayFeatureState::Unknown`] for cutouts.
    pub state: DisplayFeatureState,
}

impl DisplayFeature {
    /// Creates a feature, sanitising the bounds and forcing a
    /// cutout's state to [`DisplayFeatureState::Unknown`].
    #[must_use]
    pub const fn new(
        bounds: DisplayRect,
        feature_type: DisplayFeatureType,
        state: DisplayFeatureState,
    ) -> Self {
        let state = if matches!(feature_type, DisplayFeatureType::Cutout) {
            DisplayFeatureState::Unknown
        } else {
            state
        };
        Self {
            bounds: bounds.sanitized(),
            feature_type,
            state,
        }
    }

    /// Returns a sanitised copy, repairing direct field writes.
    #[must_use]
    pub const fn sanitized(self) -> Self {
        Self::new(self.bounds, self.feature_type, self.state)
    }

    /// Returns `true` when this feature belongs in the avoid set:
    /// its [`DisplayRect::shortest_side`] is positive or it is
    /// half-opened (Flutter's obstruction test,
    /// `display_feature_sub_screen.dart:132-139`). A zero-area
    /// half-opened fold still splits the screen because content
    /// must not cross the crease.
    #[must_use]
    pub const fn obstructs(self) -> bool {
        self.sanitized().bounds.shortest_side() > 0.0
            || matches!(self.state, DisplayFeatureState::PostureHalfOpened)
    }
}

/// Corner radii of the physical display (Flutter's
/// `dart:ui.DisplayCornerRadii`, `platform_dispatcher.dart:2842-2889`).
///
/// Radii carried by [`MediaQueryData::display_corner_radii`] are in
/// logical pixels: Flutter converts the engine's physical-pixel
/// values by the device pixel ratio
/// (`_displayCornerRadiiFromView`, `media_query.dart:382-395`);
/// [`Self::from_physical`] is that conversion. A square corner has
/// radius `0.0`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DisplayCornerRadii {
    /// Top-left corner radius.
    pub top_left: f32,
    /// Top-right corner radius.
    pub top_right: f32,
    /// Bottom-right corner radius.
    pub bottom_right: f32,
    /// Bottom-left corner radius.
    pub bottom_left: f32,
}

impl DisplayCornerRadii {
    /// Creates radii from explicit corners, sanitising each to
    /// `>= 0.0` (non-finite collapses to `0.0`).
    #[must_use]
    pub const fn new(top_left: f32, top_right: f32, bottom_right: f32, bottom_left: f32) -> Self {
        Self {
            top_left: non_negative_or(top_left, 0.0),
            top_right: non_negative_or(top_right, 0.0),
            bottom_right: non_negative_or(bottom_right, 0.0),
            bottom_left: non_negative_or(bottom_left, 0.0),
        }
    }

    /// Returns a sanitised copy, repairing direct field writes.
    #[must_use]
    pub const fn sanitized(self) -> Self {
        Self::new(
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        )
    }

    /// Converts physical-pixel radii (the engine's units,
    /// `platform_dispatcher.dart:2854-2864`) into logical pixels by
    /// dividing by the device pixel ratio (Flutter's
    /// `_displayCornerRadiiFromView`, `media_query.dart:382-395`); a
    /// corrupt ratio falls back to `1.0`.
    #[must_use]
    pub const fn from_physical(physical: Self, device_pixel_ratio: f32) -> Self {
        let ratio = positive_or(device_pixel_ratio, 1.0);
        Self::new(
            physical.top_left / ratio,
            physical.top_right / ratio,
            physical.bottom_right / ratio,
            physical.bottom_left / ratio,
        )
    }
}

/// Returns the areas obstructed by `features` (Flutter's
/// `DisplayFeatureSubScreen.avoidBounds`).
///
/// Every feature whose shortest side is positive or that is
/// half-opened, in input order
/// (`display_feature_sub_screen.dart:128-139`).
#[must_use]
pub fn avoid_bounds(features: &[DisplayFeature]) -> Vec<DisplayRect> {
    features
        .iter()
        .copied()
        .map(DisplayFeature::sanitized)
        .filter(|feature| feature.obstructs())
        .map(|feature| feature.bounds)
        .collect()
}

/// Divides `wanted_bounds` along every rectangle in `avoid` that
/// spans a sub-screen (Flutter's `subScreensInBounds`).
///
/// A rectangle covering a screen's full height splits it
/// left/right, one covering the full width splits it top/bottom,
/// anything else leaves the screen untouched
/// (`display_feature_sub_screen.dart:196-243`). Rectangles are
/// processed in order, so later splits subdivide earlier
/// sub-screens.
#[must_use]
pub fn sub_screens_in_bounds(
    wanted_bounds: DisplayRect,
    avoid: &[DisplayRect],
) -> Vec<DisplayRect> {
    let mut sub_screens = vec![wanted_bounds.sanitized()];
    for bounds in avoid.iter().copied().map(DisplayRect::sanitized) {
        let mut next = Vec::new();
        for screen in &sub_screens {
            if screen.top >= bounds.top && screen.bottom <= bounds.bottom {
                // The feature splits the screen vertically.
                if screen.left < bounds.left {
                    next.push(DisplayRect::new(
                        screen.left,
                        screen.top,
                        bounds.left,
                        screen.bottom,
                    ));
                }
                if screen.right > bounds.right {
                    next.push(DisplayRect::new(
                        bounds.right,
                        screen.top,
                        screen.right,
                        screen.bottom,
                    ));
                }
            } else if screen.left >= bounds.left && screen.right <= bounds.right {
                // The feature splits the sub-screen horizontally.
                if screen.top < bounds.top {
                    next.push(DisplayRect::new(
                        screen.left,
                        screen.top,
                        screen.right,
                        bounds.top,
                    ));
                }
                if screen.bottom > bounds.bottom {
                    next.push(DisplayRect::new(
                        screen.left,
                        bounds.bottom,
                        screen.right,
                        screen.bottom,
                    ));
                }
            } else {
                next.push(*screen);
            }
        }
        sub_screens = next;
    }
    sub_screens
}

/// Returns the screen-space distance from `point` to `rect`
/// (Flutter's `_distanceFromPointToRect`).
///
/// Zero inside, the axis gap beside an edge row/column, and the
/// corner distance in the diagonal regions
/// (`display_feature_sub_screen.dart:155-194`). The anchor is not
/// capped here; callers clamp it with [`cap_anchor_point`] first,
/// like Flutter's build.
#[must_use]
pub fn distance_from_point_to_rect(point: Vec2, rect: DisplayRect) -> f32 {
    let rect = rect.sanitized();
    if point.x < rect.left {
        if point.y < rect.top {
            point.distance(Vec2::new(rect.left, rect.top))
        } else if point.y > rect.bottom {
            point.distance(Vec2::new(rect.left, rect.bottom))
        } else {
            rect.left - point.x
        }
    } else if point.x > rect.right {
        if point.y < rect.top {
            point.distance(Vec2::new(rect.right, rect.top))
        } else if point.y > rect.bottom {
            point.distance(Vec2::new(rect.right, rect.bottom))
        } else {
            point.x - rect.right
        }
    } else if point.y < rect.top {
        rect.top - point.y
    } else if point.y > rect.bottom {
        point.y - rect.bottom
    } else {
        0.0
    }
}

/// Clamps an anchor point into `[0, size]` per axis (Flutter's
/// `_capOffset`).
///
/// Points already inside pass verbatim; `+inf` lands on the far
/// edge (the infinite-anchor case of Flutter's tests), negative
/// and NaN coordinates land on `0.0` here instead of propagating
/// (`display_feature_sub_screen.dart:245-257`).
#[must_use]
pub const fn cap_anchor_point(anchor: Vec2, size: Vec2) -> Vec2 {
    Vec2::new(
        cap_coordinate(anchor.x, size.x),
        cap_coordinate(anchor.y, size.y),
    )
}

/// Returns the sub-screen closest to `anchor` (Flutter's
/// `_closestToAnchorPoint`).
///
/// The first screen wins ties. `None` for an empty slice — Flutter
/// indexes `first` and would throw on an empty list; the builder
/// falls back to the full bounds instead
/// (`display_feature_sub_screen.dart:141-153`).
#[must_use]
pub fn closest_sub_screen(sub_screens: &[DisplayRect], anchor: Vec2) -> Option<DisplayRect> {
    let mut screens = sub_screens.iter().copied().map(DisplayRect::sanitized);
    let mut closest = screens.next()?;
    let mut closest_distance = distance_from_point_to_rect(anchor, closest);
    for screen in screens {
        let distance = distance_from_point_to_rect(anchor, screen);
        if distance < closest_distance {
            closest = screen;
            closest_distance = distance;
        }
    }
    Some(closest)
}

/// Clamps one anchor coordinate into `[0.0, maximum]`.
const fn cap_coordinate(value: f32, maximum: f32) -> f32 {
    let maximum = non_negative_or(maximum, 0.0);
    if value.is_nan() || value < 0.0 {
        0.0
    } else if value > maximum {
        maximum
    } else {
        value
    }
}

/// Resolves the builder anchor per Flutter's fallback
/// (`display_feature_sub_screen.dart:92-99,121-126`, capped at
/// `:103-106`): an explicit anchor wins (capped into the size), and
/// an explicit RTL override wins over the ambient direction.
///
/// The resolved `direction` picks the right edge for
/// [`TextDirection::Rtl`] (Flutter reads
/// `Directionality.of(context)` and uses `Offset.infinite`-x there)
/// and the origin for LTR/missing direction. ADAPT-06.
const fn resolved_anchor(
    node: &DisplayFeatureSubScreenNode,
    size: Vec2,
    direction: Option<TextDirection>,
) -> Vec2 {
    if let Some(anchor) = node.anchor_point {
        return cap_anchor_point(anchor, size);
    }
    let rtl_fallback = match node.rtl_fallback_override {
        Some(explicit) => explicit,
        None => node.rtl_fallback || matches!(direction, Some(TextDirection::Rtl)),
    };
    if rtl_fallback {
        Vec2::new(non_negative_or(size.x, 0.0), 0.0)
    } else {
        Vec2::ZERO
    }
}

/// Live configuration of a [`DisplayFeatureSubScreen`].
///
/// The anchor choice plus the author padding captured at spawn,
/// and the last values the resolve system computed (bookkeeping
/// for hosts, the `OrientationBuilderNode::last_*` pattern).
#[derive(Debug, Clone, PartialEq, Component)]
pub struct DisplayFeatureSubScreenNode {
    /// Explicit anchor picking the sub-screen, in view coordinates;
    /// `None` falls back to the resolved direction (top-left for LTR,
    /// top-right for RTL) or an explicit fallback override.
    pub anchor_point: Option<Vec2>,
    /// Forces the top-right sub-screen fallback regardless of the
    /// resolved direction. Default `false`; the legacy explicit field
    /// is kept as a one-way RTL override for direct field writes.
    pub rtl_fallback: bool,
    /// Explicit fallback override set by the builder/fluent
    /// [`Self::with_rtl_fallback`] (both `Some(true)` and `Some(false)`
    /// win over the ambient direction). `None` resolves from
    /// [`Self::rtl_fallback`] and the per-pass direction
    /// (ADAPT-06).
    pub rtl_fallback_override: Option<bool>,
    /// Ambient text direction captured at spawn from a
    /// [`Directionality`](super::Directionality) scope
    /// (`current_spawn_direction`), the fallback beneath the runtime
    /// [`UiDirectionality`](crate::display::UiDirectionality) track
    /// (the `LayoutBuilderNode::direction` pattern, ADAPT-06).
    pub direction: Option<TextDirection>,
    /// Direction the resolve system last resolved for this wrapper
    /// (nearest runtime `UiDirectionality` over the spawn capture).
    pub last_direction: Option<TextDirection>,
    /// Wrapper padding the author styled, before any sub-screen
    /// offset is added (captured from the builder's style at spawn;
    /// pixel edges sum with the offset, while non-pixel edges keep
    /// their authored basis on the wrapper and carry the sub-screen
    /// offset on a synthetic [`PaddingDeltaLayer`] child so the offset
    /// is never dropped, ADAPT-30).
    pub author_padding: bevy::ui::UiRect,
    /// Sub-screen the resolve system last selected. The child media
    /// query keeps the source view size and absolute bounds
    /// (ADAPT-05); this field carries the selected sub-screen extent
    /// for hosts and wrapper-padding bookkeeping.
    pub last_sub_screen: Option<DisplayRect>,
    /// Resolved wrapper padding offsets (left/top/right/bottom
    /// amounts of the selected sub-screen within the view). Edge
    /// amounts, not a [`DisplayRect`]: a right sub-screen has a
    /// large left amount and a zero right amount, which edge
    /// normalisation would corrupt.
    pub last_offsets: Option<UiRect<f32>>,
    /// Child media query the apply system last published on this
    /// entity: the source size and absolute feature bounds are
    /// unchanged, while `padding`/`view_padding`/`view_insets`
    /// follow [`MediaQueryData::remove_display_features`]
    /// (ADAPT-05).
    pub last_child_data: Option<MediaQueryData>,
}

impl DisplayFeatureSubScreenNode {
    /// Creates configuration with no explicit anchor (direction-based
    /// fallback), no override, and zero author padding.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            anchor_point: None,
            rtl_fallback: false,
            rtl_fallback_override: None,
            direction: None,
            last_direction: None,
            author_padding: bevy::ui::UiRect::ZERO,
            last_sub_screen: None,
            last_offsets: None,
            last_child_data: None,
        }
    }

    /// Returns a copy with the anchor point replaced.
    #[must_use]
    pub const fn with_anchor_point(mut self, anchor: Vec2) -> Self {
        self.anchor_point = Some(anchor);
        self
    }

    /// Returns a copy with the RTL fallback explicitly forced to
    /// `rtl_fallback` (overriding the ambient direction either way).
    #[must_use]
    pub const fn with_rtl_fallback(mut self, rtl_fallback: bool) -> Self {
        self.rtl_fallback = rtl_fallback;
        self.rtl_fallback_override = Some(rtl_fallback);
        self
    }
}

impl Default for DisplayFeatureSubScreenNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Positions its children inside the display sub-screen closest to
/// the anchor, avoiding features that split the screen (Flutter's
/// `DisplayFeatureSubScreen`, `display_feature_sub_screen.dart:54-119`).
///
/// Spawns a wrapper node whose padding is the sub-screen offset
/// (Flutter's `Padding` composition, `:110-118`) plus any author
/// padding from the builder style (a non-pixel author basis keeps the
/// offset on a synthetic [`PaddingDeltaLayer`] child, ADAPT-30), and a
/// [`MediaQueryDataComponent`] holding
/// [`MediaQueryData::remove_display_features`] applied for the
/// sub-screen.
///
/// Like Flutter's `removeDisplayFeatures`
/// (`media_query.dart:1202-1238`), the published child media query
/// keeps the full source view size and absolute feature bounds; only
/// the avoided padding/view-padding/view-inset edges shrink, and the
/// selected sub-screen extent stays visible on
/// [`DisplayFeatureSubScreenNode::last_sub_screen`].
///
/// The resolve/apply system pair recomputes both whenever the source
/// media query, display features, posture, or resolved direction
/// changes (resource resize, ancestor pane value, runtime
/// [`UiDirectionality`](crate::display::UiDirectionality) toggle), so
/// a posture/direction change repads in place without respawning
/// children.
///
/// A missing anchor resolves from the ambient direction
/// (Flutter's `Directionality.of`: LTR top-left, RTL top-right,
/// `display_feature_sub_screen.dart:92-99,121-126`, ADAPT-06),
/// captured at spawn under a
/// [`Directionality`](super::Directionality) scope and re-resolved
/// each pass from the nearest runtime
/// [`UiDirectionality`](crate::display::UiDirectionality) ancestor.
///
/// [`Self::rtl_fallback`] remains an explicit override.
///
/// With no splitting features the wrapper is a passthrough: zero
/// padding and the source media query unchanged.
#[derive(Default)]
pub struct DisplayFeatureSubScreen {
    style: UiStyle,
    node: DisplayFeatureSubScreenNode,
    children: Vec<AnyUiElement>,
}

impl DisplayFeatureSubScreen {
    /// Creates a sub-screen wrapper with the direction-based fallback
    /// anchor (LTR top-left, RTL top-right, ADAPT-06).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the anchor point picking the sub-screen (Flutter's
    /// `anchorPoint`, `display_feature_sub_screen.dart:59-78`):
    /// inside a sub-screen picks it, otherwise the closest edge
    /// wins. The point is capped into the view size at resolve
    /// time, so an infinite anchor selects the bottom-right
    /// sub-screen like Flutter's tests.
    #[must_use]
    pub const fn anchor_point(mut self, anchor: Vec2) -> Self {
        self.node.anchor_point = Some(anchor);
        self
    }

    /// Sets or clears the anchor point (`None` restores the
    /// direction-based fallback: top-left for LTR, top-right for RTL).
    #[must_use]
    pub const fn anchor_point_opt(mut self, anchor: Option<Vec2>) -> Self {
        self.node.anchor_point = anchor;
        self
    }

    /// Explicitly forces (`true`) or suppresses (`false`) the RTL
    /// top-right fallback regardless of the resolved
    /// [`Directionality`](super::Directionality)/runtime
    /// [`UiDirectionality`](crate::display::UiDirectionality)
    /// (ADAPT-06); without a call the fallback follows the ambient
    /// direction.
    #[must_use]
    pub const fn rtl_fallback(mut self, rtl_fallback: bool) -> Self {
        self.node.rtl_fallback = rtl_fallback;
        self.node.rtl_fallback_override = Some(rtl_fallback);
        self
    }
}

impl std::fmt::Debug for DisplayFeatureSubScreen {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DisplayFeatureSubScreen")
            .field("style", &self.style)
            .field("node", &self.node)
            .finish_non_exhaustive()
    }
}

impl Styled for DisplayFeatureSubScreen {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for DisplayFeatureSubScreen {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for DisplayFeatureSubScreen {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            mut node,
            children,
        } = self;
        node.author_padding = style.padding;
        node.direction = current_spawn_direction();
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert((
            node,
            MediaQueryDataComponent::new(MediaQueryData::default()),
        ));
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Resolves the selected sub-screen of every
/// [`DisplayFeatureSubScreenNode`] into its `last_*` bookkeeping.
///
/// The source media query is the nearest value *above* the wrapper
/// (a pane ancestor component shadows the resource, WP-6), falling
/// back to the [`MediaQueryData`] resource and finally to defaults.
/// The wrapper's own component is the published output, never the
/// source.
///
/// The ambient direction resolves per pass
/// (ADAPT-06) through the nearest runtime
/// [`UiDirectionality`](crate::display::UiDirectionality) ancestor,
/// falling back to the direction captured at spawn, so a direction
/// toggle repads in place like Flutter's build-time
/// `Directionality.of`.
///
/// Runs every pass with equality-guarded writes
/// (the safe-area sync's shape: host feature/posture updates arrive
/// through the resource or an ancestor component, whose `Changed`
/// signals have no single broadcast to gate on).
///
/// The child data published downstream is
/// [`MediaQueryData::remove_display_features`] applied to the source:
/// source size and absolute feature bounds stay untouched (ADAPT-05),
/// matching Flutter's `removeDisplayFeatures`
/// (`media_query.dart:1202-1238`).
///
/// Companion of [`apply_display_feature_sub_screens_system`]:
/// `UiFoundationPlugin` registers the pair chained in `Update`
/// after the media-query syncs; hosts scheduling by hand must run
/// resolve before apply in the same frame.
pub fn resolve_display_feature_sub_screens_system(
    parents: Query<&ChildOf>,
    directions: Query<&UiDirectionality>,
    components: Query<&MediaQueryDataComponent>,
    media: Option<Res<MediaQueryData>>,
    mut roots: Query<(Entity, &mut DisplayFeatureSubScreenNode)>,
) {
    for (entity, mut node) in &mut roots {
        let source = parents
            .get(entity)
            .ok()
            .map(ChildOf::parent)
            .and_then(|parent| nearest_media_query(parent, &components, &parents))
            .or_else(|| media.as_deref().cloned())
            .unwrap_or_default()
            .sanitized();
        let size = source.size;
        let direction = resolve_builder_direction(entity, &directions, &parents, node.direction);
        let anchor = resolved_anchor(&node, size, direction);
        let wanted = DisplayRect::new(0.0, 0.0, size.x, size.y);
        let sub_screens = sub_screens_in_bounds(wanted, &avoid_bounds(&source.display_features));
        let sub_screen = closest_sub_screen(&sub_screens, anchor).unwrap_or(wanted);
        let offsets = UiRect::new(
            sub_screen.left,
            size.x - sub_screen.right,
            sub_screen.top,
            size.y - sub_screen.bottom,
        );
        let child = source.remove_display_features(sub_screen);
        if node.last_direction != direction {
            node.last_direction = direction;
        }
        if node.last_sub_screen != Some(sub_screen) {
            node.last_sub_screen = Some(sub_screen);
        }
        if node.last_offsets != Some(offsets) {
            node.last_offsets = Some(offsets);
        }
        if node.last_child_data.as_ref() != Some(&child) {
            node.last_child_data = Some(child);
        }
    }
}

/// Publishes the resolved sub-screen onto the wrapper nodes.
///
/// The `Node.padding` becomes author padding plus sub-screen offsets
/// (a non-pixel author edge keeps its basis on the wrapper and carries
/// the offset in a synthetic [`PaddingDeltaLayer`] child, ADAPT-30).
///
/// The [`MediaQueryDataComponent`] becomes the source media query
/// with [`MediaQueryData::remove_display_features`] applied (source
/// size and absolute feature bounds preserved, ADAPT-05; inserted when
/// a hand-spawned node lacks one).
///
/// Children are never respawned — a posture or direction change only
/// repads.
///
/// Companion of [`resolve_display_feature_sub_screens_system`];
/// see its docs for the registration contract.
pub fn apply_display_feature_sub_screens_system(
    mut commands: Commands,
    mut roots: Query<
        (
            Entity,
            &DisplayFeatureSubScreenNode,
            &mut Node,
            Option<&mut MediaQueryDataComponent>,
        ),
        Without<PaddingDeltaLayer>,
    >,
    children: Query<&Children>,
    mut delta_layers: Query<(Entity, &PaddingDeltaLayer, &mut Node)>,
) {
    let mut seen_owners: Vec<Entity> = Vec::new();
    for (entity, node, mut style_node, mut child_component) in &mut roots {
        let (Some(offsets), Some(child_data)) = (node.last_offsets, node.last_child_data.as_ref())
        else {
            continue;
        };
        let author = node.author_padding;
        let (top, delta_top) = split_padding_addition(author.top, offsets.top);
        let (right, delta_right) = split_padding_addition(author.right, offsets.right);
        let (bottom, delta_bottom) = split_padding_addition(author.bottom, offsets.bottom);
        let (left, delta_left) = split_padding_addition(author.left, offsets.left);
        let padding = BevyUiRect::new(left, right, top, bottom);
        if padding != style_node.padding {
            style_node.padding = padding;
        }
        match child_component.as_deref_mut() {
            Some(existing) => {
                if existing.0 != *child_data {
                    existing.0 = child_data.clone();
                }
            }
            None => {
                commands
                    .entity(entity)
                    .insert(MediaQueryDataComponent::new(child_data.clone()));
            }
        }
        let delta_padding = BevyUiRect::new(
            Val::Px(delta_left),
            Val::Px(delta_right),
            Val::Px(delta_top),
            Val::Px(delta_bottom),
        );
        sync_padding_delta_layer(
            &mut commands,
            entity,
            &style_node,
            delta_padding,
            PaddingDeltaSource::DisplayFeature,
            &mut delta_layers,
            &children,
        );
        seen_owners.push(entity);
    }
    cleanup_padding_delta_layers(
        &mut commands,
        &mut delta_layers,
        &children,
        |owner, source| {
            source != PaddingDeltaSource::DisplayFeature || seen_owners.contains(&owner)
        },
    );
}

#[cfg(test)]
mod tests {
    use super::{
        DisplayCornerRadii, DisplayFeature, DisplayFeatureState, DisplayFeatureSubScreen,
        DisplayFeatureSubScreenNode, DisplayFeatureType, DisplayRect,
        apply_display_feature_sub_screens_system, avoid_bounds, cap_anchor_point,
        closest_sub_screen, distance_from_point_to_rect,
        resolve_display_feature_sub_screens_system, sub_screens_in_bounds,
    };
    use crate::core::{IntoUiElement, ParentElement, Styled};
    use crate::display::UiDirectionality;
    use crate::layout::{Directionality, SizedBox, TextDirection};
    use crate::media_query::{MediaQueryData, MediaQueryDataComponent};
    use bevy::app::{App, Update};
    use bevy::ecs::schedule::IntoScheduleConfigs;
    use bevy::math::Vec2;
    use bevy::ui::{Node, UiRect as BevyUiRect, Val};

    /// Flutter's canonical vertical hinge (`display_feature_sub_screen_test.dart:17`):
    /// bounds `390..410` split an 800x600 view (tester default size).
    fn vertical_hinge() -> DisplayFeature {
        DisplayFeature::new(
            DisplayRect::new(390.0, 0.0, 410.0, 600.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        )
    }

    /// Flutter's canonical horizontal hinge
    /// (`display_feature_sub_screen_test.dart:99`).
    fn horizontal_hinge() -> DisplayFeature {
        DisplayFeature::new(
            DisplayRect::new(0.0, 290.0, 800.0, 310.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        )
    }

    #[test]
    fn rect_sanitises_and_derives_extents() {
        // Corrupt edges collapse to 0, inverted spans normalise.
        assert_eq!(
            DisplayRect::new(-5.0, f32::NAN, 10.0, 5.0),
            DisplayRect::new(0.0, 0.0, 10.0, 5.0)
        );
        assert_eq!(
            DisplayRect::new(50.0, 50.0, 10.0, 10.0),
            DisplayRect::new(50.0, 50.0, 50.0, 50.0)
        );
        let rect = DisplayRect::from_ltwh(410.0, 310.0, 390.0, 290.0);
        assert_eq!(rect, DisplayRect::new(410.0, 310.0, 800.0, 600.0));
        assert_eq!(rect.width(), 390.0);
        assert_eq!(rect.height(), 290.0);
        assert_eq!(rect.shortest_side(), 290.0);
        assert_eq!(rect.size(), Vec2::new(390.0, 290.0));
        assert_eq!(rect.top_left(), Vec2::new(410.0, 310.0));
        // Flutter `Rect.overlaps` is strict: touching edges do not overlap.
        assert!(!DisplayRect::new(0.0, 0.0, 390.0, 600.0).overlaps(vertical_hinge().bounds));
        assert!(DisplayRect::new(0.0, 0.0, 391.0, 600.0).overlaps(vertical_hinge().bounds));
    }

    #[test]
    fn feature_sanitisation_forces_cutout_state_unknown() {
        // `platform_dispatcher.dart:2722-2726` asserts this pairing;
        // here it is repaired.
        let cutout = DisplayFeature::new(
            DisplayRect::new(100.0, 0.0, 200.0, 100.0),
            DisplayFeatureType::Cutout,
            DisplayFeatureState::PostureFlat,
        );
        assert_eq!(cutout.state, DisplayFeatureState::Unknown);
        let mut corrupt = vertical_hinge();
        corrupt.bounds.right = -1.0;
        // The -1 collapses to 0, then the span normalises to the
        // left edge: a zero-width feature at x = 390.
        assert_eq!(
            corrupt.sanitized().bounds,
            DisplayRect::new(390.0, 0.0, 390.0, 600.0)
        );
        assert!(DisplayFeatureType::Hinge.obstructs());
        assert!(DisplayFeatureType::Cutout.obstructs());
        assert!(!DisplayFeatureType::Fold.obstructs());
        assert!(!DisplayFeatureType::Unknown.obstructs());
    }

    #[test]
    fn corner_radii_convert_from_physical_pixels() {
        // `_displayCornerRadiiFromView` divides physical radii by
        // the device pixel ratio (`media_query.dart:382-395`).
        let physical = DisplayCornerRadii::new(10.0, 20.0, 30.0, 40.0);
        assert_eq!(
            DisplayCornerRadii::from_physical(physical, 2.0),
            DisplayCornerRadii::new(5.0, 10.0, 15.0, 20.0)
        );
        // A corrupt ratio falls back to 1.0.
        assert_eq!(DisplayCornerRadii::from_physical(physical, 0.0), physical);
        assert_eq!(
            DisplayCornerRadii::new(-4.0, f32::NAN, 30.0, 40.0),
            DisplayCornerRadii::new(0.0, 0.0, 30.0, 40.0)
        );
    }

    #[test]
    fn avoid_bounds_matches_flutter_obstruction_test() {
        // `display_feature_sub_screen.dart:132-139`: shortest side
        // > 0 OR half-opened. The zero-height fold from Flutter's
        // half-opened test (`display_feature_sub_screen_test.dart:202-206`)
        // obstructs only because of its posture.
        let half_opened_fold = DisplayFeature::new(
            DisplayRect::new(0.0, 300.0, 800.0, 300.0),
            DisplayFeatureType::Fold,
            DisplayFeatureState::PostureHalfOpened,
        );
        let flat_fold = DisplayFeature::new(
            DisplayRect::new(0.0, 300.0, 800.0, 300.0),
            DisplayFeatureType::Fold,
            DisplayFeatureState::PostureFlat,
        );
        let line_cutout = DisplayFeature::new(
            DisplayRect::new(100.0, 0.0, 100.0, 100.0),
            DisplayFeatureType::Cutout,
            DisplayFeatureState::Unknown,
        );
        assert_eq!(
            avoid_bounds(&[vertical_hinge(), flat_fold, half_opened_fold, line_cutout]),
            vec![
                DisplayRect::new(390.0, 0.0, 410.0, 600.0),
                DisplayRect::new(0.0, 300.0, 800.0, 300.0),
            ]
        );
        assert!(!flat_fold.obstructs());
        assert!(half_opened_fold.obstructs());
    }

    #[test]
    fn vertical_hinge_splits_into_left_and_right_sub_screens() {
        // Hinge `390..410` over the full height of an 800x600 view
        // (`display_feature_sub_screen_test.dart:16-20`) leaves the
        // left `0..390` and right `410..800` screens.
        let wanted = DisplayRect::new(0.0, 0.0, 800.0, 600.0);
        assert_eq!(
            sub_screens_in_bounds(wanted, &avoid_bounds(&[vertical_hinge()])),
            vec![
                DisplayRect::new(0.0, 0.0, 390.0, 600.0),
                DisplayRect::new(410.0, 0.0, 800.0, 600.0),
            ]
        );
        // Horizontal hinge `290..310` (`:99`) splits top/bottom.
        assert_eq!(
            sub_screens_in_bounds(wanted, &avoid_bounds(&[horizontal_hinge()])),
            vec![
                DisplayRect::new(0.0, 0.0, 800.0, 290.0),
                DisplayRect::new(0.0, 310.0, 800.0, 600.0),
            ]
        );
    }

    #[test]
    fn multiple_hinges_split_sequentially() {
        // Flutter's multiple-feature case (`:122-153`): horizontal
        // then vertical hinge produce four quadrants, the
        // bottom-right being 390x290 at (410, 310).
        let wanted = DisplayRect::new(0.0, 0.0, 800.0, 600.0);
        let subs = sub_screens_in_bounds(
            wanted,
            &avoid_bounds(&[horizontal_hinge(), vertical_hinge()]),
        );
        assert_eq!(
            subs,
            vec![
                DisplayRect::new(0.0, 0.0, 390.0, 290.0),
                DisplayRect::new(410.0, 0.0, 800.0, 290.0),
                DisplayRect::new(0.0, 310.0, 390.0, 600.0),
                DisplayRect::new(410.0, 310.0, 800.0, 600.0),
            ]
        );
        let anchor = cap_anchor_point(Vec2::new(1000.0, 1000.0), wanted.size());
        assert_eq!(
            closest_sub_screen(&subs, anchor),
            Some(DisplayRect::new(410.0, 310.0, 800.0, 600.0))
        );
    }

    #[test]
    fn non_splitting_features_leave_the_full_screen() {
        // Flutter's non-splitting case (`:155-194`): two cutouts
        // that span neither dimension plus a flat zero-height fold
        // leave the whole 800x600 screen.
        let wanted = DisplayRect::new(0.0, 0.0, 800.0, 600.0);
        let features = [
            DisplayFeature::new(
                DisplayRect::new(100.0, 0.0, 700.0, 100.0),
                DisplayFeatureType::Cutout,
                DisplayFeatureState::Unknown,
            ),
            DisplayFeature::new(
                DisplayRect::new(100.0, 500.0, 700.0, 600.0),
                DisplayFeatureType::Cutout,
                DisplayFeatureState::Unknown,
            ),
            DisplayFeature::new(
                DisplayRect::new(0.0, 300.0, 800.0, 300.0),
                DisplayFeatureType::Fold,
                DisplayFeatureState::PostureFlat,
            ),
        ];
        assert_eq!(
            sub_screens_in_bounds(wanted, &avoid_bounds(&features)),
            vec![wanted]
        );
        assert_eq!(closest_sub_screen(&[], Vec2::ZERO), None);
    }

    #[test]
    fn half_opened_zero_height_fold_splits_horizontally() {
        // `display_feature_sub_screen_test.dart:196-224`: the
        // (0,300,800,300) half-opened fold splits top/bottom even
        // at zero height.
        let wanted = DisplayRect::new(0.0, 0.0, 800.0, 600.0);
        let fold = DisplayFeature::new(
            DisplayRect::new(0.0, 300.0, 800.0, 300.0),
            DisplayFeatureType::Fold,
            DisplayFeatureState::PostureHalfOpened,
        );
        let subs = sub_screens_in_bounds(wanted, &avoid_bounds(&[fold]));
        assert_eq!(
            subs,
            vec![
                DisplayRect::new(0.0, 0.0, 800.0, 300.0),
                DisplayRect::new(0.0, 300.0, 800.0, 600.0),
            ]
        );
    }

    #[test]
    fn closest_screen_and_anchor_capping_match_flutter() {
        // Anchor inside the right screen (`:36-63`): (600, 300)
        // picks the 390-wide right screen at (410, 0).
        let wanted = DisplayRect::new(0.0, 0.0, 800.0, 600.0);
        let subs = sub_screens_in_bounds(wanted, &avoid_bounds(&[vertical_hinge()]));
        assert_eq!(
            closest_sub_screen(&subs, Vec2::new(600.0, 300.0)),
            Some(DisplayRect::new(410.0, 0.0, 800.0, 600.0))
        );
        // In the hinge gap both edges are 10dp away; the first
        // screen wins the tie (strict `<` replacement, `:147`).
        assert_eq!(
            closest_sub_screen(&subs, Vec2::new(400.0, 300.0)),
            Some(DisplayRect::new(0.0, 0.0, 390.0, 600.0))
        );
        // `_capOffset` (`:245-257`): infinite lands on the far
        // edge (`:65-92`), out-of-range clamps, NaN falls to 0 here.
        assert_eq!(
            cap_anchor_point(
                Vec2::new(f32::INFINITY, f32::INFINITY),
                Vec2::new(800.0, 600.0)
            ),
            Vec2::new(800.0, 600.0)
        );
        assert_eq!(
            cap_anchor_point(Vec2::new(-10.0, 700.0), Vec2::new(800.0, 600.0)),
            Vec2::new(0.0, 600.0)
        );
        assert_eq!(
            cap_anchor_point(Vec2::new(f32::NAN, 300.0), Vec2::new(800.0, 600.0)),
            Vec2::new(0.0, 300.0)
        );
    }

    #[test]
    fn distance_to_rect_covers_all_nine_regions() {
        // `_distanceFromPointToRect` (`:155-194`).
        let rect = DisplayRect::new(100.0, 100.0, 200.0, 200.0);
        assert_eq!(
            distance_from_point_to_rect(Vec2::new(150.0, 150.0), rect),
            0.0
        );
        assert_eq!(
            distance_from_point_to_rect(Vec2::new(50.0, 150.0), rect),
            50.0
        );
        assert_eq!(
            distance_from_point_to_rect(Vec2::new(150.0, 50.0), rect),
            50.0
        );
        assert_eq!(
            distance_from_point_to_rect(Vec2::new(250.0, 150.0), rect),
            50.0
        );
        assert_eq!(
            distance_from_point_to_rect(Vec2::new(150.0, 250.0), rect),
            50.0
        );
        // Corner region: (50,50) to (100,100) is sqrt(5000) ~= 70.71.
        let corner = distance_from_point_to_rect(Vec2::new(50.0, 50.0), rect);
        assert!(corner > 70.0 && corner < 71.0);
    }

    fn sub_screen_app(data: MediaQueryData) -> App {
        let mut app = App::new();
        app.insert_resource(data).add_systems(
            Update,
            (
                resolve_display_feature_sub_screens_system,
                apply_display_feature_sub_screens_system,
            )
                .chain(),
        );
        app
    }

    fn hinge_media() -> MediaQueryData {
        MediaQueryData::new(Vec2::new(800.0, 600.0), 1.0)
            .with_display_features(vec![vertical_hinge()])
    }

    fn root_padding(app: &App, root: bevy::ecs::entity::Entity) -> (f32, f32, f32, f32) {
        let padding = app.world().get::<Node>(root).map(|node| node.padding);
        let Some(padding) = padding else {
            return (f32::NAN, f32::NAN, f32::NAN, f32::NAN);
        };
        let px = |value: Val| match value {
            Val::Px(px) => px,
            _ => f32::NAN,
        };
        (
            px(padding.top),
            px(padding.right),
            px(padding.bottom),
            px(padding.left),
        )
    }

    fn root_child_data(app: &App, root: bevy::ecs::entity::Entity) -> Option<MediaQueryData> {
        app.world()
            .get::<MediaQueryDataComponent>(root)
            .map(|component| component.0.clone())
    }

    fn spawn_builder(app: &mut App, builder: DisplayFeatureSubScreen) -> bevy::ecs::entity::Entity {
        let mut commands = app.world_mut().commands();
        let root = builder.spawn_into(&mut commands, None);
        app.world_mut().flush();
        root
    }

    #[test]
    fn builder_pads_to_left_sub_screen_and_keeps_full_view_media() {
        // Default anchor is top-left (`:34-39` LTR fallback): the
        // 390..410 hinge lands the wrapper padding on the right
        // (`800 - 390 = 410`), and the child media query keeps the
        // full 800x600 view size with the splitting hinge removed
        // (Flutter's `removeDisplayFeatures`, ADAPT-05).
        let mut app = sub_screen_app(hinge_media());
        let root = spawn_builder(
            &mut app,
            DisplayFeatureSubScreen::new().child(SizedBox::new()),
        );
        let child = app
            .world()
            .get::<bevy::ecs::hierarchy::Children>(root)
            .and_then(|children| children.first().copied());
        app.update();

        assert_eq!(root_padding(&app, root), (0.0, 410.0, 0.0, 0.0));
        let child_data = root_child_data(&app, root).unwrap_or_default();
        assert_eq!(child_data.size, Vec2::new(800.0, 600.0));
        assert_eq!(child_data.display_features, Vec::new());
        assert_eq!(
            app.world()
                .get::<DisplayFeatureSubScreenNode>(root)
                .and_then(|node| node.last_sub_screen),
            Some(DisplayRect::new(0.0, 0.0, 390.0, 600.0)),
            "the selected sub-screen stays exposed as extra info"
        );

        // A posture/feature update repads in place: the hinge
        // moves, the same entities survive (no respawn), and the
        // child media query still carries the full view size.
        app.world_mut()
            .resource_mut::<MediaQueryData>()
            .display_features = vec![DisplayFeature::new(
            DisplayRect::new(190.0, 0.0, 210.0, 600.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        )];
        app.update();
        assert_eq!(root_padding(&app, root), (0.0, 610.0, 0.0, 0.0));
        assert_eq!(
            root_child_data(&app, root).unwrap_or_default().size,
            Vec2::new(800.0, 600.0)
        );
        assert_eq!(
            app.world()
                .get::<DisplayFeatureSubScreenNode>(root)
                .and_then(|node| node.last_sub_screen),
            Some(DisplayRect::new(0.0, 0.0, 190.0, 600.0))
        );
        assert!(app.world().get::<Node>(root).is_some());
        assert_eq!(
            app.world()
                .get::<bevy::ecs::hierarchy::Children>(root)
                .and_then(|children| children.first().copied()),
            child,
            "the child entity is stable across feature updates"
        );
        assert!(child.is_some_and(|entity| app.world().get::<Node>(entity).is_some()));

        // Half-opened zero-height fold replaces the hinge: the
        // top sub-screen (300 tall) is selected by default.
        app.world_mut()
            .resource_mut::<MediaQueryData>()
            .display_features = vec![DisplayFeature::new(
            DisplayRect::new(0.0, 300.0, 800.0, 300.0),
            DisplayFeatureType::Fold,
            DisplayFeatureState::PostureHalfOpened,
        )];
        app.update();
        assert_eq!(root_padding(&app, root), (0.0, 0.0, 300.0, 0.0));
        assert_eq!(
            root_child_data(&app, root).unwrap_or_default().size,
            Vec2::new(800.0, 600.0)
        );
        assert_eq!(
            app.world()
                .get::<DisplayFeatureSubScreenNode>(root)
                .and_then(|node| node.last_sub_screen),
            Some(DisplayRect::new(0.0, 0.0, 800.0, 300.0))
        );
    }

    #[test]
    fn child_media_keeps_view_size_and_absolute_feature_bounds() {
        // Flutter `removeDisplayFeatures` never rewrites `size` and
        // keeps the surviving features' absolute view coordinates
        // (`media_query.dart:1202-1238`, `display_feature_sub_screen.dart:117`)
        // — only padding/viewPadding/viewInsets shrink (ADAPT-05).
        let left_cutout = DisplayFeature::new(
            DisplayRect::new(100.0, 10.0, 150.0, 60.0),
            DisplayFeatureType::Cutout,
            DisplayFeatureState::Unknown,
        );
        let right_cutout = DisplayFeature::new(
            DisplayRect::new(500.0, 10.0, 560.0, 60.0),
            DisplayFeatureType::Cutout,
            DisplayFeatureState::Unknown,
        );
        let source = MediaQueryData::new(Vec2::new(800.0, 600.0), 1.0)
            .with_view_padding(crate::layout::SafeAreaInsets::new(20.0, 12.0, 30.0, 10.0))
            .with_display_features(vec![vertical_hinge(), left_cutout, right_cutout]);

        let mut app = sub_screen_app(source);
        let left_root = spawn_builder(&mut app, DisplayFeatureSubScreen::new());
        let right_root = spawn_builder(
            &mut app,
            DisplayFeatureSubScreen::new().anchor_point(Vec2::new(600.0, 300.0)),
        );
        app.update();

        let left = root_child_data(&app, left_root).unwrap_or_default();
        assert_eq!(
            left.size,
            Vec2::new(800.0, 600.0),
            "child media query keeps the full source view size"
        );
        assert_eq!(
            left.display_features,
            vec![left_cutout],
            "left sub-screen keeps the left cutout with absolute bounds"
        );
        assert_eq!(
            left.view_padding,
            crate::layout::SafeAreaInsets::new(20.0, 0.0, 30.0, 10.0),
            "the right edge shrinks to zero for the left sub-screen; left stays"
        );

        let right = root_child_data(&app, right_root).unwrap_or_default();
        assert_eq!(right.size, Vec2::new(800.0, 600.0));
        assert_eq!(
            right.display_features,
            vec![right_cutout],
            "right sub-screen keeps the right cutout at x 500..560, not rebased"
        );
        assert_eq!(
            right.view_padding,
            crate::layout::SafeAreaInsets::new(20.0, 12.0, 30.0, 0.0),
            "the left edge shrinks by the avoided 0..410 cut"
        );
    }

    #[test]
    fn builder_anchor_and_rtl_fallback_pick_the_right_sub_screen() {
        // Explicit anchor inside the right screen (`:51-63`).
        let mut app = sub_screen_app(hinge_media());
        let root = spawn_builder(
            &mut app,
            DisplayFeatureSubScreen::new().anchor_point(Vec2::new(600.0, 300.0)),
        );
        app.update();
        assert_eq!(root_padding(&app, root), (0.0, 0.0, 0.0, 410.0));
        assert_eq!(
            root_child_data(&app, root).unwrap_or_default().size,
            Vec2::new(800.0, 600.0)
        );

        // Explicit RTL override (`:72-76`): no anchor, top-right
        // sub-screen regardless of the ambient direction.
        let mut app = sub_screen_app(hinge_media());
        let root = spawn_builder(&mut app, DisplayFeatureSubScreen::new().rtl_fallback(true));
        app.update();
        assert_eq!(root_padding(&app, root), (0.0, 0.0, 0.0, 410.0));

        // Infinite anchor caps to the bottom-right (`:77-92`).
        let mut app = sub_screen_app(hinge_media());
        let root = spawn_builder(
            &mut app,
            DisplayFeatureSubScreen::new().anchor_point(Vec2::new(f32::INFINITY, f32::INFINITY)),
        );
        app.update();
        assert_eq!(root_padding(&app, root), (0.0, 0.0, 0.0, 410.0));
    }

    #[test]
    fn directionality_drives_the_fallback_anchor() {
        // Spawn-time `Directionality` capture (Flutter's
        // `Directionality.of`, `:92-99,121-126`, ADAPT-06): RTL
        // picks the top-right sub-screen without any manual flag.
        let mut app = sub_screen_app(hinge_media());
        let mut commands = app.world_mut().commands();
        let rtl_root = Directionality::rtl()
            .child(DisplayFeatureSubScreen::new())
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        app.update();
        assert_eq!(
            root_padding(&app, rtl_root),
            (0.0, 0.0, 0.0, 410.0),
            "spawn-captured RTL picks the top-right sub-screen"
        );
        assert_eq!(
            app.world()
                .get::<DisplayFeatureSubScreenNode>(rtl_root)
                .map(|node| node.direction),
            Some(Some(TextDirection::Rtl))
        );

        let mut app = sub_screen_app(hinge_media());
        let mut commands = app.world_mut().commands();
        let ltr_root = Directionality::ltr()
            .child(DisplayFeatureSubScreen::new())
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        app.update();
        assert_eq!(root_padding(&app, ltr_root), (0.0, 410.0, 0.0, 0.0));

        // Runtime `UiDirectionality` wins over the spawn capture and
        // repads in place when toggled (the ADAPT-11 track).
        let mut app = sub_screen_app(hinge_media());
        let parent = app.world_mut().spawn(UiDirectionality::ltr()).id();
        let mut commands = app.world_mut().commands();
        let root = DisplayFeatureSubScreen::new().spawn_into(&mut commands, Some(parent));
        app.world_mut().flush();
        app.update();
        assert_eq!(root_padding(&app, root), (0.0, 410.0, 0.0, 0.0));
        if let Some(mut direction) = app
            .world_mut()
            .entity_mut(parent)
            .get_mut::<UiDirectionality>()
        {
            *direction = UiDirectionality::rtl();
        }
        app.update();
        assert_eq!(
            root_padding(&app, root),
            (0.0, 0.0, 0.0, 410.0),
            "runtime RTL toggle repads without respawning"
        );
        assert_eq!(
            app.world()
                .get::<DisplayFeatureSubScreenNode>(root)
                .and_then(|node| node.last_direction),
            Some(TextDirection::Rtl)
        );

        // Explicit `rtl_fallback(false)` is an override that wins
        // over the RTL ancestor; `rtl_fallback(true)` wins over LTR.
        let forced_ltr =
            spawn_builder(&mut app, DisplayFeatureSubScreen::new().rtl_fallback(false));
        app.update();
        assert_eq!(root_padding(&app, forced_ltr), (0.0, 410.0, 0.0, 0.0));
        if let Some(mut direction) = app
            .world_mut()
            .entity_mut(parent)
            .get_mut::<UiDirectionality>()
        {
            *direction = UiDirectionality::ltr();
        }
        let forced_rtl = spawn_builder(&mut app, DisplayFeatureSubScreen::new().rtl_fallback(true));
        app.update();
        assert_eq!(
            root_padding(&app, forced_rtl),
            (0.0, 0.0, 0.0, 410.0),
            "explicit RTL override wins over the LTR ancestor"
        );
    }

    #[test]
    fn builder_without_features_is_a_passthrough() {
        // Empty feature list: zero padding and the source media
        // query published unchanged (byte-identical child data).
        let source = MediaQueryData::new(Vec2::new(800.0, 600.0), 2.0);
        let mut app = sub_screen_app(source.clone());
        let root = spawn_builder(&mut app, DisplayFeatureSubScreen::new());
        app.update();
        assert_eq!(root_padding(&app, root), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(root_child_data(&app, root), Some(source.sanitized()));
    }

    #[test]
    fn resolve_reads_the_nearest_ancestor_above_the_wrapper() {
        // A pane component above the wrapper shadows the (empty)
        // resource: the hinge comes from the pane, and the
        // wrapper's own published component never feeds back.
        let mut app = sub_screen_app(MediaQueryData::default());
        let pane = app
            .world_mut()
            .spawn(MediaQueryDataComponent::new(hinge_media()))
            .id();
        let mut commands = app.world_mut().commands();
        let root = DisplayFeatureSubScreen::new().spawn_into(&mut commands, Some(pane));
        app.world_mut().flush();
        app.update();
        assert_eq!(root_padding(&app, root), (0.0, 410.0, 0.0, 0.0));
        app.update();
        assert_eq!(
            root_padding(&app, root),
            (0.0, 410.0, 0.0, 0.0),
            "stable, no feedback loop"
        );
    }

    #[test]
    fn bare_node_gets_a_component_and_author_padding_sums() {
        // Hand-spawned node without a component: apply inserts
        // one; a pixel author basis adds to the offset (the
        // `add_to_author_padding` policy), here 7 + 410 right and
        // 3 + 0 top.
        let mut app = sub_screen_app(hinge_media());
        let root = app
            .world_mut()
            .spawn((
                DisplayFeatureSubScreenNode::new().with_anchor_point(Vec2::new(600.0, 300.0)),
                Node {
                    padding: BevyUiRect::ZERO,
                    ..Default::default()
                },
            ))
            .id();
        if let Some(mut node) = app
            .world_mut()
            .entity_mut(root)
            .get_mut::<DisplayFeatureSubScreenNode>()
        {
            node.author_padding = BevyUiRect::ZERO;
            node.author_padding.right = Val::Px(7.0);
            node.author_padding.top = Val::Px(3.0);
        }
        app.update();
        // Right screen: left offset 410 on the left edge.
        assert_eq!(root_padding(&app, root), (3.0, 7.0, 0.0, 410.0));
        assert!(app.world().get::<MediaQueryDataComponent>(root).is_some());
    }

    #[test]
    fn styled_padding_becomes_the_author_basis() {
        // The builder's style padding is captured as author basis
        // at spawn (like `SafeArea`'s `SafeAreaBase`): 5px on the
        // left adds to the 410 left offset of the right sub-screen.
        let mut app = sub_screen_app(hinge_media());
        let mut author_rect = BevyUiRect::ZERO;
        author_rect.left = Val::Px(5.0);
        let root = spawn_builder(
            &mut app,
            DisplayFeatureSubScreen::new()
                .anchor_point(Vec2::new(600.0, 300.0))
                .padding_rect(author_rect),
        );
        app.update();
        assert_eq!(root_padding(&app, root), (0.0, 0.0, 0.0, 415.0));
    }

    #[test]
    fn node_builders_round_trip() {
        // `DisplayFeatureSubScreenNode` fluent setters + builder
        // `anchor_point_opt` clear.
        let node = DisplayFeatureSubScreenNode::new()
            .with_anchor_point(Vec2::new(10.0, 20.0))
            .with_rtl_fallback(true);
        assert_eq!(node.anchor_point, Some(Vec2::new(10.0, 20.0)));
        assert!(node.rtl_fallback);
        assert_eq!(node.rtl_fallback_override, Some(true));
        let builder = DisplayFeatureSubScreen::new()
            .anchor_point(Vec2::ZERO)
            .anchor_point_opt(None)
            .rtl_fallback(false);
        let mut app = sub_screen_app(hinge_media());
        let root = spawn_builder(&mut app, builder);
        app.update();
        assert_eq!(root_padding(&app, root), (0.0, 410.0, 0.0, 0.0));
    }
}
