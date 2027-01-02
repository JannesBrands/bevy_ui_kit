//! Carousel layouts, state, and builder.

use super::carousel_controller::Md3CarouselController;
use super::carousel_drag::{install_carousel_root_observers, on_carousel_focused_input};
use super::carousel_sizing::{
    Md3CarouselSizing, first_max_weight_index, flex_controller_leading_index,
    flex_first_child_step, flex_initial_leading_index, morphing_extent_at, resolve_item_extents,
};
use super::carousel_window::{
    CAROUSEL_ITEM_PADDING_DP, Md3CarouselItemBuilder, Md3CarouselItemOverlay,
    Md3CarouselLazyRecipe, carousel_indices, cycle_extent_for, leading_spacer_extent,
    normalized_offset_for, resolve_carousel_clip_backdrop, resolve_carousel_item_radii,
    resolve_carousel_overlay, shrunk_extent_for, spawn_carousel_item, spawn_carousel_spacer,
    trailing_spacer_extent, wrapped_index_for,
};
use crate::components::containment::WindowedVelocity;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::layout::{
    Md3Direction, Md3EdgeInsets, Md3LayoutSpec, Md3Overflow, Md3ScrollViewport, Md3SizeMode,
};
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_more::Md3CarouselThemeData;
use crate::foundations::elevation::ThemeElevation;
use crate::foundations::theme::Md3Theme;
use crate::{f32_to_usize, usize_to_f32};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::math::Vec2;
use bevy::ui::{AlignItems, FlexDirection, Node, Overflow, ScrollPosition, Val};
use bevy_ui_foundation::{ScrollAxis, ScrollViewState};
use std::sync::Arc;

/// Corner radius of a carousel item in density-independent pixels.
///
/// Flutter's `CarouselView` wraps every item in a `Material` whose shape
/// defaults to a `RoundedRectangleBorder` with radius 28 dp
/// (`carousel.dart:345-347,611-620`). Hosts opt into another radius with
/// [`Md3Carousel::item_radius`].
pub const CAROUSEL_ITEM_RADIUS_DP: f32 = 28.0;

/// Nominal viewport width used when a carousel has not been measured yet.
///
/// `Md3Carousel::spawn` resolves item extents against this width
/// (`sheets_carousel.rs` spawn path), and headless apps never run layout.
pub(super) const CAROUSEL_NOMINAL_VIEWPORT_DP: f32 = 360.0;

/// One of the six Material Design 3 carousel layouts.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3CarouselLayout {
    /// Multi-browse layout with several peeking items.
    #[default]
    MultiBrowse,
    /// Uncontained layout where items can overflow the viewport.
    Uncontained,
    /// Uncontained layout with explicit aspect-ratio items.
    UncontainedMultiAspectRatio,
    /// Hero layout with one dominant item and a trailing peek.
    Hero,
    /// Center-aligned hero layout.
    CenterAlignedHero,
    /// Full-screen layout with one item per page.
    FullScreen,
}

impl Md3CarouselLayout {
    /// Every carousel layout in stable declaration order.
    pub const ALL: [Self; 6] = [
        Self::MultiBrowse,
        Self::Uncontained,
        Self::UncontainedMultiAspectRatio,
        Self::Hero,
        Self::CenterAlignedHero,
        Self::FullScreen,
    ];

    /// Item width as a percentage of the viewport.
    #[must_use]
    pub const fn item_width_percent(self) -> f32 {
        match self {
            Self::MultiBrowse => 40.0,
            Self::Uncontained => 80.0,
            Self::UncontainedMultiAspectRatio | Self::CenterAlignedHero => 70.0,
            Self::Hero => 85.0,
            Self::FullScreen => 100.0,
        }
    }

    /// Whether the active item is centred in the viewport.
    #[must_use]
    pub const fn aligns_center(self) -> bool {
        matches!(self, Self::CenterAlignedHero)
    }

    /// Whether neighbouring items are visible.
    #[must_use]
    pub const fn shows_peek(self) -> bool {
        !matches!(self, Self::FullScreen)
    }

    /// Default parallax strength, where `0.0` disables parallax.
    #[must_use]
    pub const fn parallax_amount(self) -> f32 {
        match self {
            Self::Hero => 0.15,
            Self::CenterAlignedHero => 0.2,
            Self::MultiBrowse
            | Self::Uncontained
            | Self::UncontainedMultiAspectRatio
            | Self::FullScreen => 0.0,
        }
    }

    /// Whether this layout supports parallax.
    #[must_use]
    pub const fn supports_parallax(self) -> bool {
        self.parallax_amount() > 0.0
    }

    /// Optional aspect ratio enforced on carousel items.
    #[must_use]
    pub const fn aspect_ratio(self) -> Option<f32> {
        match self {
            Self::UncontainedMultiAspectRatio => Some(16.0 / 9.0),
            Self::MultiBrowse
            | Self::Uncontained
            | Self::Hero
            | Self::CenterAlignedHero
            | Self::FullScreen => None,
        }
    }
}

/// Runtime state of a Material Design 3 carousel.
///
/// The `on_insert` hook mirrors a manually assigned state into the carousel's
/// [`Md3ScrollViewport`] so host code that does
/// `commands.entity(carousel).insert(state)` (the pattern used by toy states
/// and tests) keeps the visual viewport and the state machine aligned.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[component(on_insert = sync_carousel_viewport_on_insert)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "snap/infinite/reverse/lazy mirror independent Flutter CarouselView flags (carousel.dart:142-149)"
)]
pub struct Md3CarouselState {
    /// Active carousel layout.
    pub layout: Md3CarouselLayout,
    /// Index of the item considered active.
    pub active_index: usize,
    /// Main-axis scroll offset in density-independent pixels.
    pub scroll_offset: f32,
    /// Whether the carousel snaps to item boundaries.
    ///
    /// Flutter's `itemSnapping` defaults to `false`
    /// (`carousel.dart:142`); [`Md3CarouselState::new`] follows suit and
    /// snapping is opt-in via [`Md3CarouselState::with_snap`].
    pub snap: bool,
    /// Parallax strength in `0.0..=1.0`.
    pub parallax: f32,
    /// Total number of logical items.
    pub item_count: usize,
    /// Optional fixed item extent in density-independent pixels.
    ///
    /// Legacy mirror of [`Md3CarouselSizing::ItemExtent`]: the builders
    /// keep both in sync, and a positive value assigned directly still
    /// acts as a fixed extent while `sizing` is
    /// [`Md3CarouselSizing::Preset`] (see `effective_sizing`). Prefer
    /// setting `sizing` (or [`Md3CarouselState::with_item_extent`]).
    pub item_extent_dp: f32,
    /// How item extents are determined (Flutter `itemExtent` /
    /// `flexWeights` constructors); [`Md3CarouselSizing::Preset`] keeps
    /// the layout-percentage widths.
    pub sizing: Md3CarouselSizing,
    /// Gap between two items in density-independent pixels.
    pub gap_dp: f32,
    /// Whether scrolling loops infinitely (Flutter `infinite`,
    /// `carousel.dart:149`): the offset wraps modulo one item cycle
    /// and the active item is the wrapped index.
    pub infinite: bool,
    /// Main scroll axis (Flutter `scrollDirection` default
    /// horizontal, `carousel.dart:145`). [`ScrollAxis::Both`] behaves
    /// as horizontal — Flutter's `Axis` has no both variant.
    pub axis: ScrollAxis,
    /// Whether the scroll direction is reversed (Flutter `reverse`,
    /// `carousel.dart:146`): the layout packs from the trailing edge
    /// and drag/keyboard signs flip.
    pub reverse: bool,
    /// Minimum extent of the compressing first/entering items in dp
    /// (Flutter `shrinkExtent`, `carousel.dart:143`); `0.0` (the
    /// Flutter default) disables compression.
    pub shrink_extent_dp: f32,
    /// Whether only the active window of items is materialized
    /// (Flutter lazy `itemBuilder`, `carousel.dart:244-263`).
    pub lazy: bool,
    /// Whether collapsed weighted items may expand to the maximum
    /// weight while scrolling (Flutter `consumeMaxWeight`,
    /// `carousel.dart:212,414-425`; default `true` on the weighted
    /// constructors).
    ///
    /// Only consulted for flex-weight sizing: it deducts the first
    /// maximum-weight index from the leading index and lets the
    /// morphing window start before the leading item, so every item can
    /// occupy the maximum slot (the hero layouts). With `false` the
    /// layout keeps the static weight cycle anchored at the leading
    /// item.
    pub consume_max_weight: bool,
}

impl Md3CarouselState {
    /// Creates an empty carousel state for `layout`.
    #[must_use]
    pub const fn new(layout: Md3CarouselLayout) -> Self {
        Self {
            layout,
            active_index: 0,
            scroll_offset: 0.0,
            // Flutter `itemSnapping` defaults to false
            // (`carousel.dart:142`).
            snap: false,
            parallax: layout.parallax_amount(),
            item_count: 0,
            item_extent_dp: 0.0,
            sizing: Md3CarouselSizing::Preset,
            gap_dp: 0.0,
            // Flutter defaults (`carousel.dart:143-149`).
            infinite: false,
            axis: ScrollAxis::Horizontal,
            reverse: false,
            shrink_extent_dp: 0.0,
            lazy: false,
            // Flutter weighted constructors default
            // `consumeMaxWeight = true` (`carousel.dart:212,315`).
            consume_max_weight: true,
        }
    }

    /// Sets the active index.
    #[must_use]
    pub const fn with_active_index(mut self, active_index: usize) -> Self {
        self.active_index = active_index;
        self
    }

    /// Enables or disables snapping.
    #[must_use]
    pub const fn with_snap(mut self, snap: bool) -> Self {
        self.snap = snap;
        self
    }

    /// Sets the parallax strength.
    #[must_use]
    pub const fn with_parallax(mut self, parallax: f32) -> Self {
        self.parallax = parallax;
        self
    }

    /// Sets the gap between two items in density-independent pixels.
    #[must_use]
    pub const fn with_gap(mut self, gap_dp: f32) -> Self {
        self.gap_dp = gap_dp;
        self
    }

    /// Enables or disables infinite looping (Flutter `infinite`,
    /// `carousel.dart:149`).
    #[must_use]
    pub const fn with_infinite(mut self, infinite: bool) -> Self {
        self.infinite = infinite;
        self
    }

    /// Sets the main scroll axis (Flutter `scrollDirection`,
    /// `carousel.dart:145`); [`ScrollAxis::Both`] falls back to
    /// horizontal in [`Self::effective_axis`].
    #[must_use]
    pub const fn with_axis(mut self, axis: ScrollAxis) -> Self {
        self.axis = axis;
        self
    }

    /// Enables or disables reversed scrolling (Flutter `reverse`,
    /// `carousel.dart:146`).
    #[must_use]
    pub const fn with_reverse(mut self, reverse: bool) -> Self {
        self.reverse = reverse;
        self
    }

    /// Sets `shrinkExtent` in dp (Flutter `carousel.dart:143`).
    #[must_use]
    pub const fn with_shrink_extent(mut self, shrink_extent_dp: f32) -> Self {
        self.shrink_extent_dp = shrink_extent_dp;
        self
    }

    /// Enables or disables lazy windowed item spawning (Flutter
    /// lazy `itemBuilder` constructors, `carousel.dart:244-324`).
    #[must_use]
    pub const fn with_lazy(mut self, lazy: bool) -> Self {
        self.lazy = lazy;
        self
    }

    /// Enables or disables `consumeMaxWeight` (Flutter
    /// `carousel.dart:212`): collapsed flex items may expand to the
    /// maximum weight while scrolling.
    #[must_use]
    pub const fn with_consume_max_weight(mut self, consume_max_weight: bool) -> Self {
        self.consume_max_weight = consume_max_weight;
        self
    }

    /// Whether the main scroll axis is vertical.
    #[must_use]
    pub const fn is_vertical(&self) -> bool {
        matches!(self.axis, ScrollAxis::Vertical)
    }

    /// The scroll axis in effect: vertical stays vertical, every
    /// other value (including [`ScrollAxis::Both`]) is horizontal,
    /// matching Flutter's two-value `Axis` (`carousel.dart:145`).
    #[must_use]
    pub const fn effective_axis(&self) -> ScrollAxis {
        if self.is_vertical() {
            ScrollAxis::Vertical
        } else {
            ScrollAxis::Horizontal
        }
    }

    /// Projects a main-axis length onto the scroll axis vector.
    #[must_use]
    pub const fn main_vec(&self, value: f32) -> Vec2 {
        if self.is_vertical() {
            Vec2::new(0.0, value)
        } else {
            Vec2::new(value, 0.0)
        }
    }

    /// Main-axis component of a viewport extent vector (width when
    /// horizontal, height when vertical).
    ///
    /// The `viewport_width` parameters of the offset math below are this
    /// main-axis extent.
    #[must_use]
    pub const fn main_extent_of(&self, viewport: Vec2) -> f32 {
        if self.is_vertical() {
            viewport.y
        } else {
            viewport.x
        }
    }

    /// Item index wrapped into `0..item_count` when infinite,
    /// clamped otherwise (0 for an empty carousel).
    #[must_use]
    pub const fn wrapped_index(&self, index: usize) -> usize {
        wrapped_index_for(self.item_count, index, self.infinite)
    }

    /// Extent of one full item cycle (all items plus one gap each);
    /// infinite offsets are normalized modulo this value.
    #[must_use]
    pub const fn cycle_extent(&self, viewport_width: f32) -> f32 {
        cycle_extent_for(self, viewport_width)
    }

    /// Item extent after `shrinkExtent` compression (see the
    /// `shrinkExtent` field); equals [`Self::item_extent_at`] when
    /// `shrink_extent_dp <= 0`.
    #[must_use]
    pub const fn shrunk_item_extent_at(&self, index: usize, viewport_width: f32) -> f32 {
        shrunk_extent_for(self, index, viewport_width)
    }

    /// Dynamic weighted extent of item `index` at the current scroll
    /// offset (Flutter `_buildItemExtent`, `carousel.dart:1074-1120`).
    ///
    /// For flex-weight sizing this is the morphing formula of
    /// [`morphing_extent_at`], including the `consumeMaxWeight` window
    /// deduction and the effective `shrinkExtent` floor. For every other
    /// sizing it is the static [`Self::item_extent_at`].
    ///
    /// The runtime width sync applies this per frame, so flex items
    /// grow/shrink while scrolling instead of keeping their spawn
    /// proportions.
    #[must_use]
    pub fn morphing_item_extent_at(&self, index: usize, viewport_width: f32) -> f32 {
        morphing_extent_at(
            &self.effective_sizing(),
            self.consume_max_weight,
            self.shrink_extent_dp,
            self.scroll_offset,
            index,
            viewport_width,
            self.gap_dp.max(0.0),
            self.item_count,
            self.infinite,
        )
        .unwrap_or_else(|| self.item_extent_at(index, viewport_width))
    }

    /// Scroll offset `CarouselController.animateToItem(index)` targets
    /// for `viewport_width` (Flutter `_getTargetOffset`,
    /// `carousel.dart:1985-2014`).
    ///
    /// Flex sizing steps by the first child's extent: the target item
    /// itself leads with `consumeMaxWeight`, or the max-slot deduction
    /// applies without it. Every other sizing settles on
    /// [`Self::offset_for_index`].
    ///
    /// The result is not clamped here; callers normalize it into the
    /// legal scroll range.
    #[must_use]
    pub fn controller_target_offset(&self, index: usize, viewport_width: f32) -> f32 {
        let sizing = self.effective_sizing();
        flex_controller_leading_index(&sizing, self.consume_max_weight, index, self.item_count)
            .map_or_else(
                || self.offset_for_index(index, viewport_width),
                |leading| {
                    usize_to_f32(leading)
                        * flex_first_child_step(&sizing, viewport_width, self.gap_dp)
                },
            )
    }

    /// Leading item a controller `initialItem` starts from
    /// (Flutter `_getInitialLeadingItem`, `carousel.dart:592-599`).
    ///
    /// Flex sizing deducts the first maximum-weight index; other
    /// sizings lead with the item.
    #[must_use]
    pub fn leading_for_initial_item(&self, initial_item: usize) -> usize {
        flex_initial_leading_index(&self.effective_sizing(), initial_item, self.item_count)
            .unwrap_or_else(|| wrapped_index_for(self.item_count, initial_item, self.infinite))
    }

    /// Sets how item extents are determined, keeping the legacy
    /// `item_extent_dp` mirror in sync.
    #[must_use]
    pub const fn with_sizing(mut self, sizing: Md3CarouselSizing) -> Self {
        self.sizing = sizing;
        self.item_extent_dp = sizing.fixed_dp();
        self
    }

    /// Sets a fixed item extent in density-independent pixels
    /// (Flutter `itemExtent`, `carousel.dart:150`).
    #[must_use]
    pub const fn with_item_extent(mut self, item_extent_dp: f32) -> Self {
        self.sizing = Md3CarouselSizing::ItemExtent(item_extent_dp);
        self.item_extent_dp = self.sizing.fixed_dp();
        self
    }

    /// The sizing actually in effect.
    ///
    /// An explicit `sizing` wins; a positive legacy `item_extent_dp`
    /// assigned directly acts as [`Md3CarouselSizing::ItemExtent`]
    /// while `sizing` is preset.
    pub(crate) const fn effective_sizing(&self) -> Md3CarouselSizing {
        match self.sizing {
            Md3CarouselSizing::Preset => {
                if self.item_extent_dp > 0.0 {
                    Md3CarouselSizing::ItemExtent(self.item_extent_dp)
                } else {
                    Md3CarouselSizing::Preset
                }
            }
            sizing => sizing,
        }
    }

    /// Whether the effective sizing is non-empty flex weights.
    pub(crate) const fn has_flex_weights(&self) -> bool {
        matches!(
            self.effective_sizing(),
            Md3CarouselSizing::FlexWeights { len: n, .. } if n > 0
        )
    }

    /// Resolves the extent of item `index` for `viewport_width`.
    ///
    /// Fixed sizing returns its extent for every index, flex sizing
    /// resolves the cycling weight proportion
    /// ([`Md3CarouselSizing::FlexWeights`]), and preset sizing returns
    /// the layout percentage of the viewport.
    #[must_use]
    pub const fn item_extent_at(&self, index: usize, viewport_width: f32) -> f32 {
        match self
            .effective_sizing()
            .extent_at(index, viewport_width, self.gap_dp.max(0.0))
        {
            Some(extent) => extent,
            None => viewport_width.max(0.0) * self.layout.item_width_percent() / 100.0,
        }
    }

    /// Resolves the (uniform) item extent for `viewport_width`.
    ///
    /// Preset and fixed sizings answer their uniform extent. Flex
    /// sizing has no single extent, so this returns the mean resolved
    /// extent over all items (`0.0` when empty) — legacy callers that
    /// need one pitch-like value; per-item values come from
    /// [`Md3CarouselState::item_extent_at`].
    #[must_use]
    pub const fn item_extent(&self, viewport_width: f32) -> f32 {
        if self.has_flex_weights() {
            if self.item_count == 0 {
                return 0.0;
            }
            let mut sum = 0.0_f32;
            let mut index = 0_usize;
            while index < self.item_count {
                sum += self.item_extent_at(index, viewport_width);
                index += 1;
            }
            sum / usize_to_f32(self.item_count)
        } else {
            self.item_extent_at(0, viewport_width)
        }
    }

    /// Main-axis distance from one item's leading edge to the next one.
    ///
    /// This is the item extent plus the configured gap; snapping, paging, and
    /// parallax all step by this pitch so a gapped carousel stays aligned with
    /// its laid-out children.
    #[must_use]
    pub const fn item_pitch(&self, viewport_width: f32) -> f32 {
        self.item_extent(viewport_width) + self.gap_dp.max(0.0)
    }

    /// Total laid-out main-axis extent of all items including the gaps between
    /// them.
    #[must_use]
    pub const fn content_width(&self, viewport_width: f32) -> f32 {
        if self.has_flex_weights() {
            // Variable extents: sum the resolved per-item widths.
            let mut sum = 0.0_f32;
            let mut index = 0_usize;
            while index < self.item_count {
                sum += self.item_extent_at(index, viewport_width);
                index += 1;
            }
            if self.item_count == 0 {
                sum
            } else {
                usize_to_f32(self.item_count - 1).mul_add(self.gap_dp.max(0.0), sum)
            }
        } else if self.item_count == 0 {
            0.0
        } else {
            usize_to_f32(self.item_count - 1).mul_add(
                self.gap_dp.max(0.0),
                usize_to_f32(self.item_count) * self.item_extent(viewport_width),
            )
        }
    }

    /// Maximum legal scroll offset for `viewport_width`.
    ///
    /// Infinite carousels report the cycle extent instead: Flutter's
    /// max scroll offset is unbounded (`carousel.dart:1277-1279`),
    /// and the crate keeps the offset inside `0..cycle_extent`, so
    /// the cycle is the bound normalizing offsets wrap at.
    #[must_use]
    pub const fn max_scroll(&self, viewport_width: f32) -> f32 {
        if self.infinite {
            return cycle_extent_for(self, viewport_width);
        }
        (self.content_width(viewport_width) - viewport_width.max(0.0)).max(0.0)
    }

    /// Scroll offset that brings `index` into the active position.
    ///
    /// When infinite, `index` wraps modulo the item count (Flutter
    /// wraps the built item as `index % itemCount`,
    /// `carousel.dart:602-605`) and the result is normalized into
    /// the item cycle instead of clamped to `max_scroll`.
    #[must_use]
    pub const fn offset_for_index(&self, index: usize, viewport_width: f32) -> f32 {
        let extent = self.item_extent(viewport_width);
        let pitch = self.item_pitch(viewport_width);
        let leading = if self.layout.aligns_center() {
            (viewport_width.max(0.0) - extent).max(0.0) / 2.0
        } else {
            0.0
        };
        let clamped_index = wrapped_index_for(self.item_count, index, self.infinite);
        if self.has_flex_weights() {
            // Variable extents: walk the prefix sum up to the target.
            let mut prefix = 0.0_f32;
            let mut i = 0_usize;
            while i < clamped_index {
                prefix += self.item_extent_at(i, viewport_width) + self.gap_dp.max(0.0);
                i += 1;
            }
            let flex_leading = if self.layout.aligns_center() {
                (viewport_width.max(0.0) - self.item_extent_at(clamped_index, viewport_width))
                    .max(0.0)
                    / 2.0
            } else {
                0.0
            };
            let raw = (prefix - flex_leading).max(0.0);
            return normalized_offset_for(self, raw, viewport_width);
        }
        let raw = usize_to_f32(clamped_index)
            .mul_add(pitch, -leading)
            .max(0.0);
        normalized_offset_for(self, raw, viewport_width)
    }

    /// Activates `index` and updates the scroll offset for `viewport_width`.
    ///
    /// When infinite, the index wraps into `0..item_count`; otherwise it is
    /// clamped. An empty carousel always resolves to index 0.
    pub const fn set_active(&mut self, index: usize, viewport_width: f32) {
        self.active_index = wrapped_index_for(self.item_count, index, self.infinite);
        self.scroll_offset = self.offset_for_index(self.active_index, viewport_width);
    }

    /// Clamps the scroll offset to the legal range (modulo the item
    /// cycle when infinite).
    pub const fn clamp_scroll(&mut self, viewport_width: f32) {
        self.scroll_offset = normalized_offset_for(self, self.scroll_offset, viewport_width);
    }

    /// Snaps the scroll offset to the closest item boundary.
    pub const fn snap_to_nearest(&mut self, viewport_width: f32) {
        if !self.snap {
            return;
        }
        if self.has_flex_weights() {
            // Variable extents have no uniform pitch to round by: pick
            // the boundary nearest the current offset (ties go to the
            // later item, matching the uniform rounding rule).
            if self.item_count == 0 {
                return;
            }
            let mut best_index = 0_usize;
            let mut best_distance = f32::MAX;
            let mut index = 0_usize;
            while index < self.item_count {
                let distance =
                    (self.offset_for_index(index, viewport_width) - self.scroll_offset).abs();
                if distance <= best_distance {
                    best_distance = distance;
                    best_index = index;
                }
                index += 1;
            }
            self.scroll_offset = self.offset_for_index(best_index, viewport_width);
            return;
        }
        let pitch = self.item_pitch(viewport_width);
        if pitch <= 0.0 {
            return;
        }
        let leading = if self.layout.aligns_center() {
            (viewport_width.max(0.0) - self.item_extent(viewport_width)).max(0.0) / 2.0
        } else {
            0.0
        };
        let nearest = f32_to_usize(((self.scroll_offset + leading) / pitch).round().max(0.0));
        self.scroll_offset = self.offset_for_index(nearest, viewport_width);
    }

    /// Index of the leading item at the current scroll offset.
    ///
    /// Mirrors Flutter's `_CarouselPosition.leadingItem`
    /// (`carousel.dart` in the Flutter reference, `leadingItem` getter):
    /// `getItemFromPixels(pixels, viewport).toInt()` truncates the
    /// fractional page `pixels / itemExtent`, so the leading item only
    /// advances once it has completely left the viewport. The crate
    /// measures in pitches (extent + gap), matching the gallery's
    /// `itemExtent: width + gap`.
    ///
    /// `_CarouselViewState._handleScroll` reports exactly this index
    /// through `onIndexChanged` on every scroll change, so a live drag
    /// updates the active index as soon as a whole pitch has been
    /// crossed, before any settle.
    #[must_use]
    pub const fn leading_index(&self, viewport_width: f32) -> usize {
        if self.item_count == 0 {
            return 0;
        }
        if self.has_flex_weights() {
            // Largest item whose (prefix-sum) boundary has been crossed
            // — the variable-extent form of the uniform truncation.
            let target = if self.infinite {
                normalized_offset_for(self, self.scroll_offset, viewport_width)
            } else {
                self.scroll_offset.max(0.0)
            };
            let mut prefix = 0.0_f32;
            let mut result = 0_usize;
            let mut index = 0_usize;
            while index < self.item_count {
                let flex_leading = if self.layout.aligns_center() {
                    (viewport_width.max(0.0) - self.item_extent_at(index, viewport_width)).max(0.0)
                        / 2.0
                } else {
                    0.0
                };
                if prefix - flex_leading <= target {
                    result = index;
                }
                prefix += self.item_extent_at(index, viewport_width) + self.gap_dp.max(0.0);
                index += 1;
            }
            if self.consume_max_weight {
                // Flutter's leadingItem deducts the first
                // maximum-weight index when consumeMaxWeight is on
                // (`carousel.dart:1721-1723`): the max-slot item is
                // `firstMaxWeightIndex` places past the leading
                // item, so the visible leading item sits earlier.
                // The crate applies the same deduction to its
                // prefix-sum leading item (its scroll range stays
                // the WP-7 static model), clamped at 0.
                let first_max = match self.effective_sizing() {
                    Md3CarouselSizing::FlexWeights { weights, len } => {
                        first_max_weight_index(&weights, len)
                    }
                    Md3CarouselSizing::Preset | Md3CarouselSizing::ItemExtent(_) => 0,
                };
                result = result.saturating_sub(first_max);
            }
            return result;
        }
        let pitch = self.item_pitch(viewport_width);
        if pitch <= 0.0 {
            return wrapped_index_for(self.item_count, self.active_index, self.infinite);
        }
        let leading = if self.layout.aligns_center() {
            (viewport_width.max(0.0) - self.item_extent(viewport_width)).max(0.0) / 2.0
        } else {
            0.0
        };
        let raw_leading = ((self.scroll_offset.max(0.0) + leading) / pitch).max(0.0);
        let leading = f32_to_usize(raw_leading);
        if self.infinite {
            // The offset may sit anywhere inside the cycle (or past
            // it when assigned directly): the leading item is the
            // raw index modulo the item count.
            leading % self.item_count
        } else if leading < self.item_count {
            leading
        } else {
            self.item_count - 1
        }
    }

    /// Per-item parallax shift in density-independent pixels.
    #[must_use]
    pub const fn parallax_shift(&self, index: usize, viewport_width: f32) -> f32 {
        if self.parallax <= 0.0 || !self.layout.supports_parallax() {
            return 0.0;
        }
        if self.has_flex_weights() {
            // Variable extents: the item centre sits at its prefix sum
            // plus half of its own resolved extent.
            let mut prefix = 0.0_f32;
            let mut i = 0_usize;
            while i < index {
                prefix += self.item_extent_at(i, viewport_width) + self.gap_dp.max(0.0);
                i += 1;
            }
            let item_center =
                prefix + self.item_extent_at(index, viewport_width) / 2.0 - self.scroll_offset;
            let viewport_center = viewport_width.max(0.0) / 2.0;
            return (viewport_center - item_center) * self.parallax;
        }
        let extent = self.item_extent(viewport_width);
        let pitch = self.item_pitch(viewport_width);
        let item_center = usize_to_f32(index).mul_add(pitch, extent / 2.0) - self.scroll_offset;
        let viewport_center = viewport_width.max(0.0) / 2.0;
        (viewport_center - item_center) * self.parallax
    }
}

/// Stable logical index of a carousel item.
///
/// WP-28-1/F38: the component lives on the item's slot wrapper, the
/// margin-free direct child of the carousel root whose size is exactly
/// the item extent (Flutter's `Padding` slot, `carousel.dart:655-664`).
///
/// The painted surface button (fill, ripple, focus ring, roving tab
/// stop, host content) is the slot's only child.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3CarouselItemIndex(pub usize);

/// Duration of a programmatic carousel page change in seconds.
///
/// Source: Flutter `CarouselController.animateToItem` defaults to 300 ms
/// with `Curves.ease` (`carousel.dart:1951,1960-1961`).
pub const CAROUSEL_ANIMATE_TO_ITEM_SECS: f32 = 0.300;

/// Cubic-bezier control points `(x1, y1, x2, y2)` of Flutter's
/// `Curves.ease` (`curves.dart:1520`).
///
/// This is the default curve of `CarouselController.animateToItem`
/// (`carousel.dart:1961`).
pub const CAROUSEL_ANIMATE_TO_ITEM_CURVE_POINTS: [f32; 4] = [0.25, 0.1, 0.25, 1.0];

/// Release velocity above which a carousel drag counts as a fling, in dp/s.
///
/// Mirrors the velocity tolerance in Flutter's
/// `CarouselScrollPhysics._getTargetPixels` (`carousel.dart`): a release
/// faster than the tolerance biases the snap target half an item towards
/// the fling direction instead of settling on the nearest page.
pub(super) const CAROUSEL_FLING_VELOCITY_DP_S: f32 = 100.0;

/// Bookkeeping for an in-flight carousel drag.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub(super) struct Md3CarouselDragTracker {
    /// Scroll offset when the drag started.
    pub(super) start_offset: f32,
    /// Signed main-axis travel accumulated before acceptance
    /// (#390, contested drags only).
    pub(super) pending: f32,
    /// Whether a contested drag has accepted (pending discarded).
    pub(super) accepted: bool,
    /// Whether this drag was decided uncontested at drag start
    /// (#390): nothing on the hit→carousel path competes, so the
    /// full press-relative distance applies from the first sample.
    pub(super) uncontested: bool,
    /// Press-relative main-axis distance at acceptance; contested
    /// drags apply only the travel beyond it.
    pub(super) accept_distance: f32,
    /// Main-axis scroll velocity in dp/s (positive = scrolling forward),
    /// estimated over the last few drag events.
    pub(super) velocity: WindowedVelocity,
}

/// Mirrors a newly inserted [`Md3CarouselState`] into the scroll viewport
/// and the animated scroll state, cancelling any running page animation.
fn sync_carousel_viewport_on_insert(mut world: DeferredWorld, context: HookContext) {
    let Some(state) = world.get::<Md3CarouselState>(context.entity).copied() else {
        return;
    };
    let next = state.main_vec(state.scroll_offset);
    if let Some(mut viewport) = world.get_mut::<Md3ScrollViewport>(context.entity)
        && viewport.offset != next
    {
        viewport.offset = next;
    }
    if let Some(mut scroll) = world.get_mut::<ScrollViewState>(context.entity) {
        scroll.stop_animation();
        scroll.stop_momentum();
        scroll.offset = next;
    }
}

/// Builder for a Material Design 3 carousel.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "snap/infinite/reverse/lazy mirror independent Flutter CarouselView flags (carousel.dart:142-149)"
)]
pub struct Md3Carousel {
    layout: Md3CarouselLayout,
    item_count: usize,
    sizing: Md3CarouselSizing,
    active_index: usize,
    snap: bool,
    parallax: f32,
    gap_dp: f32,
    height_dp: f32,
    pub(super) item_radius_dp: f32,
    pub(super) item_radius_explicit: bool,
    /// Per-corner item radii from `.shape()` (WP-27-2/F28).
    pub(super) item_radii: [f32; 4],
    /// Whether `.shape()`/`.item_shape()` was called.
    pub(super) item_shape_explicit: bool,
    pub(super) item_token: SemanticToken,
    pub(super) item_token_explicit: bool,
    /// Concrete item fill (WP-27-2/F28 `.background_color()`).
    pub(super) background_color: Option<bevy::color::Color>,
    /// Item elevation binding (WP-27-2/F28).
    pub(super) elevation: Option<ThemeElevation>,
    /// Item padding (WP-27-2/F28; `None` = theme or the 4 dp default).
    pub(super) padding: Option<Md3EdgeInsets>,
    /// Per-state item overlay tints (WP-28-1/F28-rest).
    pub(super) overlay: Md3CarouselItemOverlay,
    /// Shape-clip backdrop override (WP-28-1/F28-rest; `None` =
    /// theme or the scheme `surface`).
    pub(super) clip_backdrop_color: Option<bevy::color::Color>,
    /// Item splash gate (WP-27-2/F28 `enableSplash`, default `true`).
    pub(super) enable_splash: bool,
    /// Item clip behaviour (WP-27-2/F28; `None` = theme or default).
    pub(super) item_clip_behavior: Option<super::carousel_window::Md3CarouselItemClipBehavior>,
    pub(super) theme_data: Option<Md3CarouselThemeData>,
    infinite: bool,
    axis: ScrollAxis,
    reverse: bool,
    shrink_extent_dp: f32,
    lazy: bool,
    pub(super) cache_extent_items: usize,
    consume_max_weight: bool,
    controller: Option<Md3CarouselController>,
}

impl Md3Carousel {
    /// Creates an empty carousel for `layout`.
    #[must_use]
    pub const fn new(layout: Md3CarouselLayout) -> Self {
        Self {
            layout,
            item_count: 0,
            sizing: Md3CarouselSizing::Preset,
            active_index: 0,
            // Flutter `itemSnapping` defaults to false
            // (`carousel.dart:142,207`).
            snap: false,
            parallax: layout.parallax_amount(),
            gap_dp: 0.0,
            height_dp: 240.0,
            item_radius_dp: CAROUSEL_ITEM_RADIUS_DP,
            item_radius_explicit: false,
            item_radii: [CAROUSEL_ITEM_RADIUS_DP; 4],
            item_shape_explicit: false,
            // Flutter paints items with `colorScheme.surface`
            // (`carousel.dart:610-612`, WP-28-1/F28-rest).
            item_token: SemanticToken::Surface,
            item_token_explicit: false,
            background_color: None,
            elevation: None,
            padding: None,
            overlay: Md3CarouselItemOverlay::new(),
            clip_backdrop_color: None,
            // Flutter `enableSplash` defaults to true
            // (`carousel.dart:148`).
            enable_splash: true,
            item_clip_behavior: None,
            theme_data: None,
            // Flutter defaults (`carousel.dart:143-149`).
            infinite: false,
            axis: ScrollAxis::Horizontal,
            reverse: false,
            shrink_extent_dp: 0.0,
            lazy: false,
            cache_extent_items: super::carousel_window::CAROUSEL_LAZY_WINDOW_RADIUS,
            // Flutter weighted constructors default
            // `consumeMaxWeight = true` (`carousel.dart:212,315`).
            consume_max_weight: true,
            controller: None,
        }
    }

    /// Sets the number of logical items.
    #[must_use]
    pub const fn items(mut self, item_count: usize) -> Self {
        self.item_count = item_count;
        self
    }

    /// Sets a fixed item extent in density-independent pixels
    /// (Flutter `itemExtent`, `carousel.dart:150`), overriding the
    /// layout-preset percentage widths at spawn.
    #[must_use]
    pub const fn item_extent(mut self, item_extent_dp: f32) -> Self {
        self.sizing = Md3CarouselSizing::ItemExtent(item_extent_dp);
        self
    }

    /// Alias for [`Md3Carousel::item_extent`] (fixed item extent).
    #[must_use]
    pub const fn with_item_extent(self, item_extent_dp: f32) -> Self {
        self.item_extent(item_extent_dp)
    }

    /// Sets relative flex weights (Flutter `flexWeights`,
    /// `carousel.dart:216,448-457`), overriding the layout-preset
    /// percentage widths at spawn.
    ///
    /// The list length is the visible-item cycle: item extents are
    /// resolved once at spawn from the nominal viewport width (see
    /// [`resolve_item_extents`]) and do not re-resolve on resize.
    /// Weights beyond `MAX_CAROUSEL_FLEX_WEIGHTS` are truncated;
    /// non-positive weights equal-split the cycle.
    #[must_use]
    pub const fn flex_weights(mut self, weights: &[i32]) -> Self {
        self.sizing = Md3CarouselSizing::flex_weights(weights);
        self
    }

    /// Alias for [`Md3Carousel::flex_weights`].
    #[must_use]
    pub const fn with_flex_weights(self, weights: &[i32]) -> Self {
        self.flex_weights(weights)
    }

    /// Sets the item sizing mode directly.
    #[must_use]
    pub const fn sizing(mut self, sizing: Md3CarouselSizing) -> Self {
        self.sizing = sizing;
        self
    }

    /// Sets the initially active index.
    #[must_use]
    pub const fn active_index(mut self, active_index: usize) -> Self {
        self.active_index = active_index;
        self
    }

    /// Enables or disables snapping.
    #[must_use]
    pub const fn snap(mut self, snap: bool) -> Self {
        self.snap = snap;
        self
    }

    /// Sets the parallax strength.
    #[must_use]
    pub const fn parallax(mut self, parallax: f32) -> Self {
        self.parallax = parallax;
        self
    }

    /// Sets the gap between items in density-independent pixels, on top
    /// of the item padding. Defaults to `0`: Flutter's `CarouselView` has
    /// no such setting, its items are spaced by their padding alone.
    #[must_use]
    pub const fn gap(mut self, gap_dp: f32) -> Self {
        self.gap_dp = gap_dp;
        self
    }

    /// Enables infinite looping (Flutter `infinite`,
    /// `carousel.dart:149`): offsets wrap modulo the item cycle and
    /// the active index wraps with them.
    #[must_use]
    pub const fn infinite(mut self, infinite: bool) -> Self {
        self.infinite = infinite;
        self
    }

    /// Sets the main scroll axis (Flutter `scrollDirection`,
    /// `carousel.dart:145`); [`ScrollAxis::Both`] behaves as
    /// horizontal.
    #[must_use]
    pub const fn axis(mut self, axis: ScrollAxis) -> Self {
        self.axis = axis;
        self
    }

    /// Alias for [`Md3Carousel::axis`] using Flutter's
    /// `scrollDirection` name (`carousel.dart:145`).
    #[must_use]
    pub const fn scroll_direction(self, axis: ScrollAxis) -> Self {
        self.axis(axis)
    }

    /// Enables reversed scrolling (Flutter `reverse`,
    /// `carousel.dart:146`): items pack from the trailing edge and
    /// drag/keyboard signs flip.
    #[must_use]
    pub const fn reverse(mut self, reverse: bool) -> Self {
        self.reverse = reverse;
        self
    }

    /// Sets `shrinkExtent` in dp (Flutter `carousel.dart:143`): the
    /// minimum extent the leading/entering items compress to while
    /// scrolling. `0.0` (the default) disables compression.
    #[must_use]
    pub const fn shrink_extent(mut self, shrink_extent_dp: f32) -> Self {
        self.shrink_extent_dp = shrink_extent_dp;
        self
    }

    /// Alias for [`Md3Carousel::shrink_extent`].
    #[must_use]
    pub const fn with_shrink_extent(self, shrink_extent_dp: f32) -> Self {
        self.shrink_extent(shrink_extent_dp)
    }

    /// Enables lazy windowed spawning (Flutter lazy `itemBuilder`,
    /// `carousel.dart:244-263`): only the active item ±
    /// [`Self::cache_extent_items`] window is materialized and
    /// respawns as the page moves.
    #[must_use]
    pub const fn lazy(mut self, lazy: bool) -> Self {
        self.lazy = lazy;
        self
    }

    /// Enables or disables `consumeMaxWeight` (Flutter
    /// `carousel.dart:212,414-425`, default `true`): collapsed
    /// flex-weighted items may expand to the maximum weight while
    /// scrolling. Only consulted for [`Self::flex_weights`]
    /// sizing.
    #[must_use]
    pub const fn consume_max_weight(mut self, consume_max_weight: bool) -> Self {
        self.consume_max_weight = consume_max_weight;
        self
    }

    /// Alias for [`Md3Carousel::consume_max_weight`].
    #[must_use]
    pub const fn with_consume_max_weight(self, consume_max_weight: bool) -> Self {
        self.consume_max_weight(consume_max_weight)
    }

    /// Attaches a [`Md3CarouselController`] (Flutter's `controller`
    /// parameter, `carousel.dart:144,393`).
    ///
    /// Its `initial_item` determines the first fully expanded item at
    /// spawn. For flex weights the leading item is
    /// `initialItem - firstMaxWeightIndex` (`carousel.dart:588-599`).
    ///
    /// The controller is inserted as a component on the carousel entity
    /// so hosts can drive `animateToItem` through it afterwards. It
    /// takes precedence over [`Self::active_index`] for the spawn
    /// position.
    #[must_use]
    pub const fn controller(mut self, controller: Md3CarouselController) -> Self {
        self.controller = Some(controller);
        self
    }

    /// Shorthand for [`Self::controller`] with a bare initial
    /// item (Flutter `CarouselController(initialItem:)`,
    /// `carousel.dart:1902-1905`).
    #[must_use]
    pub const fn initial_item(mut self, initial_item: usize) -> Self {
        self.controller = Some(Md3CarouselController::new(initial_item));
        self
    }

    /// Sets the carousel height in density-independent pixels.
    #[must_use]
    pub const fn height(mut self, height_dp: f32) -> Self {
        self.height_dp = height_dp;
        self
    }

    // `item_radius`/`item_color`/`theme_data` setters live with the
    // other item-surface setters in `carousel_window.rs` (LOC limit).

    /// Spawns the carousel and its placeholder item children.
    #[must_use]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        self.spawn_inner(parent, theme, None)
    }

    /// Spawns the carousel with host-provided item content.
    ///
    /// Mirrors Flutter's `children`/`itemBuilder` content source
    /// (`carousel.dart:151,244-266,601-665`): `item_builder` runs for
    /// every materialized item index and spawns the item's widget tree
    /// into the item surface button's child space (the surface is the
    /// only child of the extent-sized slot wrapper, WP-28-1/F38), so
    /// hosts deliver real item widgets (images, labels, cards) instead
    /// of the empty placeholder buttons [`Self::spawn`] creates.
    ///
    /// Items keep their Material surface (radius 28, background token,
    /// ripple) and clip their content to the item shape (Flutter
    /// `itemClipBehavior: Clip.antiAlias`, `carousel.dart:354,618`); the
    /// content is responsible for filling the item surface itself, like
    /// a Flutter child under the item constraints.
    ///
    /// In lazy mode the builder is retained in the spawn recipe and
    /// re-run for entering window items (Flutter's lazy `itemBuilder`
    /// re-invocation).
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn_with_item_builder<F>(
        self,
        parent: &mut ChildSpawnerCommands<'_>,
        theme: &Md3Theme,
        item_builder: F,
    ) -> Entity
    where
        F: Fn(&mut ChildSpawnerCommands<'_>, usize) + Send + Sync + 'static,
    {
        self.spawn_inner(
            parent,
            theme,
            Some(Arc::new(item_builder) as Md3CarouselItemBuilder),
        )
    }

    /// Shared spawn body for [`Self::spawn`] /
    /// [`Self::spawn_with_item_builder`].
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    fn spawn_inner(
        self,
        parent: &mut ChildSpawnerCommands<'_>,
        theme: &Md3Theme,
        item_builder: Option<Md3CarouselItemBuilder>,
    ) -> Entity {
        let scheme = theme.color_scheme();
        let mut active_index = if self.item_count == 0 {
            0
        } else {
            self.active_index.min(self.item_count - 1)
        };
        let mut state = Md3CarouselState {
            layout: self.layout,
            active_index,
            scroll_offset: 0.0,
            snap: self.snap,
            parallax: self.parallax,
            item_count: self.item_count,
            item_extent_dp: self.sizing.fixed_dp(),
            sizing: self.sizing,
            gap_dp: self.gap_dp.max(0.0),
            infinite: self.infinite,
            axis: self.axis,
            reverse: self.reverse,
            shrink_extent_dp: self.shrink_extent_dp,
            lazy: self.lazy,
            consume_max_weight: self.consume_max_weight,
        };
        // Start the viewport at the active item instead of always at zero, so
        // `active_index(n)` is reflected by the initial scroll position.
        // A controller's `initial_item` takes precedence: flex
        // sizing deducts the first maximum-weight index for the
        // leading item and steps the target by first-child extents
        // (Flutter `_getInitialLeadingItem`/`_getTargetOffset`,
        // `carousel.dart:592-599,1985-2014`), so the initial item
        // occupies the maximum-weight slot.
        let controller = self.controller.map(|controller| {
            let initial_item = if self.item_count == 0 {
                0
            } else {
                controller.initial_item.min(self.item_count - 1)
            };
            Md3CarouselController::new(initial_item)
        });
        if let Some(controller) = controller {
            let initial = controller.initial_item;
            if state.has_flex_weights() {
                active_index = state.leading_for_initial_item(initial);
                state.active_index = active_index;
                state.scroll_offset = normalized_offset_for(
                    &state,
                    state.controller_target_offset(initial, CAROUSEL_NOMINAL_VIEWPORT_DP),
                    CAROUSEL_NOMINAL_VIEWPORT_DP,
                );
            } else {
                active_index = initial;
                state.active_index = active_index;
                state.scroll_offset =
                    state.offset_for_index(active_index, CAROUSEL_NOMINAL_VIEWPORT_DP);
            }
        } else {
            state.scroll_offset =
                state.offset_for_index(active_index, CAROUSEL_NOMINAL_VIEWPORT_DP);
        }
        let content_width = state.content_width(CAROUSEL_NOMINAL_VIEWPORT_DP);
        let initial_offset = state.main_vec(state.scroll_offset);
        // The primitives scroll state owns the rendered offset: page changes
        // animate through `animate_to` (300 ms `Curves.ease`) while
        // `Md3CarouselState::scroll_offset` carries the logical target.
        // Since WP-2 there is no mirror back into `Md3ScrollViewport`:
        // it stays the host-desired input (written by the state hook and
        // drags, projected into `ScrollPosition` by the backend apply),
        // and readers of the live rendered offset use
        // `ScrollViewState::offset`/`ScrollPosition` directly. The spec
        // apply never inserts the stock `ScrollArea` either (WP-2/A-01),
        // so this root's only wheel writer is the foundation system.
        let mut scroll_view = ScrollViewState::default();
        scroll_view.axis = state.effective_axis();
        scroll_view.offset = initial_offset;
        // Infinite: unbounded content extent, matching Flutter's
        // infinite max scroll offset (`carousel.dart:1277-1279`) so
        // offsets inside the modulo cycle are never clamped back.
        scroll_view.content_extent = state.main_vec(if state.infinite {
            f32::INFINITY
        } else {
            content_width
        });
        scroll_view.viewport_extent = state.main_vec(CAROUSEL_NOMINAL_VIEWPORT_DP);
        scroll_view.auto_measure = false;
        let nominal_state = state;
        // Flutter `scrollDirection`/`reverse` (`carousel.dart:145-146`)
        // map onto the container flex direction; the logical offset
        // math stays index-based in both orientations.
        let (spec_direction, flex_direction, spec_overflow, root_overflow) =
            match (state.is_vertical(), state.reverse) {
                (false, false) => (
                    Md3Direction::Row,
                    FlexDirection::Row,
                    Md3Overflow::ScrollX,
                    Overflow::scroll_x(),
                ),
                (false, true) => (
                    Md3Direction::RowReverse,
                    FlexDirection::RowReverse,
                    Md3Overflow::ScrollX,
                    Overflow::scroll_x(),
                ),
                (true, false) => (
                    Md3Direction::Column,
                    FlexDirection::Column,
                    Md3Overflow::ScrollY,
                    Overflow::scroll_y(),
                ),
                (true, true) => (
                    Md3Direction::ColumnReverse,
                    FlexDirection::ColumnReverse,
                    Md3Overflow::ScrollY,
                    Overflow::scroll_y(),
                ),
            };
        let (column_gap, row_gap) = if state.is_vertical() {
            (Val::ZERO, Val::Px(self.gap_dp))
        } else {
            (Val::Px(self.gap_dp), Val::ZERO)
        };

        let mut entity = parent.spawn((
            state,
            Md3CarouselDragTracker::default(),
            ScrollPosition(initial_offset),
            scroll_view,
            Md3ScrollViewport {
                offset: initial_offset,
                // Infinite content stays unbounded here too, so the
                // backend projection never clamps a modulo-cycle
                // offset into the finite content range.
                content_size: state.main_vec(if state.infinite {
                    f32::INFINITY
                } else {
                    content_width
                }),
                viewport_size: Vec2::ZERO,
                bounce: false,
            },
            Md3LayoutSpec {
                width: Md3SizeMode::Percent(100.0),
                height: Md3SizeMode::Fixed(self.height_dp),
                direction: spec_direction,
                gap_dp: self.gap_dp,
                overflow: spec_overflow,
                ..Md3LayoutSpec::default()
            },
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(self.height_dp),
                flex_direction,
                align_items: AlignItems::Stretch,
                column_gap,
                row_gap,
                overflow: root_overflow,
                ..Node::default()
            },
            Md3A11yMeta::new(Md3A11yRole::Generic)
                .with_label(md3_builtin_label(&theme.locale, Md3BuiltInLabel::Carousel)),
        ));

        let carousel_entity = entity.id();
        if let Some(controller) = controller {
            entity.insert(controller);
        }
        install_carousel_root_observers(&mut entity, carousel_entity);
        entity.observe(on_carousel_focused_input);

        // Fixed/flex sizing resolves absolute item extents against the
        // nominal viewport (no measured extent exists at spawn); preset
        // sizing resolves to no override and keeps percentage extents.
        // The recipe lets lazy respawns rebuild identical items later.
        // WP-24-5: effective item surface = builder theme filled
        // from `Md3Theme.carousel_theme`, under the explicit
        // `item_color`/`item_radius` parameters. A non-finite theme
        // radius (e.g. `ShapeToken::Full`) keeps the builder radius.
        let theme_data = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.carousel_theme.as_ref());
        let item_token = if self.item_token_explicit {
            self.item_token
        } else {
            theme_data.background_color.unwrap_or(self.item_token)
        };
        // WP-27-2/F28: per-corner item shape — widget shape/radius
        // (last call wins between the two setters) over the theme
        // shape's corners over the 28 dp default. A theme shape
        // whose corners are all non-finite/negative keeps the
        // default radii; individual bad corners sanitise to `0.0`
        // in the item spawn.
        let item_radii = resolve_carousel_item_radii(
            self.item_radii,
            self.item_shape_explicit,
            theme_data.shape,
        );
        let recipe = Md3CarouselLazyRecipe {
            item_token,
            item_radii,
            background_color: self.background_color.or(theme_data.background_color_value),
            elevation: self
                .elevation
                .or_else(|| theme_data.elevation_dp.map(ThemeElevation::at_dp)),
            padding: self
                .padding
                .or(theme_data.padding)
                .unwrap_or(Md3EdgeInsets::all(CAROUSEL_ITEM_PADDING_DP)),
            // WP-28-1/F28-rest: per-state overlay resolution —
            // builder slots win per state over the theme slots
            // over the `onSurface` token defaults.
            overlay: resolve_carousel_overlay(self.overlay, &theme_data),
            clip_backdrop_color: resolve_carousel_clip_backdrop(
                self.clip_backdrop_color,
                theme_data.clip_backdrop_color,
                scheme.color(SemanticToken::Surface),
            ),
            enable_splash: self.enable_splash,
            item_clip_behavior: self
                .item_clip_behavior
                .or(theme_data.item_clip_behavior)
                .unwrap_or_default(),
            vertical: state.is_vertical(),
            aspect_ratio: self.layout.aspect_ratio(),
            preset_percent: self.layout.item_width_percent(),
            resolved_widths: resolve_item_extents(
                self.sizing,
                CAROUSEL_NOMINAL_VIEWPORT_DP,
                self.gap_dp.max(0.0),
                self.item_count,
            ),
            supports_parallax: self.layout.supports_parallax(),
            parallax: self.parallax,
            item_builder,
            cache_extent_items: self.cache_extent_items,
        };
        let background = scheme.color(item_token);
        let spawn_indices = carousel_indices(&state, self.cache_extent_items);
        // Looping rows need the recipe for their copies.
        if self.lazy || self.infinite {
            entity.insert(recipe.clone());
        }
        let leading_spacer = if self.lazy && !self.infinite {
            spawn_indices.first().map_or(0.0, |first| {
                leading_spacer_extent(&nominal_state, *first, CAROUSEL_NOMINAL_VIEWPORT_DP)
            })
        } else {
            0.0
        };
        let trailing_spacer = if self.lazy && !self.infinite {
            let end = spawn_indices.last().map_or(0, |last| last + 1);
            trailing_spacer_extent(&nominal_state, end, CAROUSEL_NOMINAL_VIEWPORT_DP)
        } else {
            0.0
        };
        let vertical = nominal_state.is_vertical();
        entity.with_children(|child| {
            if leading_spacer > 0.0 {
                spawn_carousel_spacer(child, leading_spacer, vertical);
            }
            for &index in &spawn_indices {
                // Parallax layouts shift each item by
                // `Md3CarouselState::parallax_shift` of its distance from
                // the viewport centre; the shift is a spring-driven
                // fractional offset settled at spawn and retargeted
                // whenever the page settles (tap/drag release).
                let fraction = if self.layout.supports_parallax() && self.parallax > 0.0 {
                    let extent = nominal_state.item_extent_at(index, CAROUSEL_NOMINAL_VIEWPORT_DP);
                    if extent > 0.0 {
                        nominal_state.parallax_shift(index, CAROUSEL_NOMINAL_VIEWPORT_DP) / extent
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                spawn_carousel_item(
                    child,
                    carousel_entity,
                    index,
                    &recipe,
                    background,
                    index == active_index,
                    fraction,
                );
            }
            if trailing_spacer > 0.0 {
                spawn_carousel_spacer(child, trailing_spacer, vertical);
            }
        });

        entity.id()
    }
}

impl Default for Md3Carousel {
    fn default() -> Self {
        Self::new(Md3CarouselLayout::MultiBrowse)
    }
}

#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "inline tests assert on the fixture entities they spawned"
)]
#[cfg(test)]
mod tests {
    use super::*;
    use bevy::app::App;
    use bevy::ecs::hierarchy::Children;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use bevy::input_focus::tab_navigation::TabIndex;
    use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
    use bevy::prelude::MinimalPlugins;

    fn arrow(key_code: KeyCode, logical_key: Key) -> KeyboardInput {
        KeyboardInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
    }

    #[test]
    fn arrow_keys_page_move_tab_stop_and_focus() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<InputFocus>();
        let theme = Md3Theme::default();
        let root = app.world_mut().spawn(Node::default()).id();
        let mut carousel = Entity::PLACEHOLDER;
        {
            let mut commands = app.world_mut().commands();
            commands.entity(root).with_children(|child| {
                carousel = Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
                    .items(3)
                    .spawn(child, &theme);
            });
        }
        app.world_mut().flush();
        app.update();

        let items: Vec<Entity> = app
            .world()
            .get::<Children>(carousel)
            .expect("carousel items")
            .iter()
            .copied()
            .collect();
        assert_eq!(items.len(), 3);
        // WP-28-1/F38: the tab stop and keyboard focus live on the
        // surface button (the slot wrapper's only child), not on
        // the extent-sized slot carrying the item index.
        let surfaces: Vec<Entity> = items
            .iter()
            .map(|slot| {
                app.world()
                    .get::<Children>(*slot)
                    .expect("slot surface")
                    .iter()
                    .next()
                    .copied()
                    .expect("surface button")
            })
            .collect();
        let tab_stops = |app: &App| -> Vec<Entity> {
            surfaces
                .iter()
                .copied()
                .filter(|item| app.world().get::<TabIndex>(*item).is_some())
                .collect()
        };
        assert_eq!(
            tab_stops(&app),
            vec![surfaces[0]],
            "active item starts as tab stop"
        );

        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(surfaces[0], FocusCause::Navigated);
        app.world_mut().trigger(FocusedInput::new(
            surfaces[0],
            arrow(KeyCode::ArrowRight, Key::ArrowRight),
            Entity::PLACEHOLDER,
        ));
        app.world_mut().flush();
        app.update();

        let state = *app
            .world()
            .get::<Md3CarouselState>(carousel)
            .expect("carousel state");
        assert_eq!(state.active_index, 1, "ArrowRight pages forward");
        assert_eq!(
            tab_stops(&app),
            vec![surfaces[1]],
            "tab stop follows the page"
        );
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(surfaces[1]),
            "focus follows the page"
        );

        app.world_mut().trigger(FocusedInput::new(
            surfaces[1],
            arrow(KeyCode::ArrowLeft, Key::ArrowLeft),
            Entity::PLACEHOLDER,
        ));
        app.world_mut().flush();
        app.update();
        let state = *app
            .world()
            .get::<Md3CarouselState>(carousel)
            .expect("carousel state");
        assert_eq!(state.active_index, 0, "ArrowLeft pages back");
        assert_eq!(tab_stops(&app), vec![surfaces[0]]);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(surfaces[0])
        );
    }

    #[test]
    fn flex_sizing_resolves_prefix_offsets() {
        // Flutter weighted example geometry (`carousel.dart:171-179`):
        // weights [1, 6, 1] over 800 dp give 100 / 600 / 100 per cycle.
        let mut state = Md3CarouselState::new(Md3CarouselLayout::MultiBrowse)
            .with_sizing(Md3CarouselSizing::flex_weights(&[1, 6, 1]))
            .with_snap(true);
        state.item_count = 5;
        assert_eq!(state.item_extent_at(0, 800.0), 100.0);
        assert_eq!(state.item_extent_at(1, 800.0), 600.0);
        assert_eq!(
            state.item_extent_at(3, 800.0),
            100.0,
            "weights cycle per item"
        );
        assert_eq!(state.item_extent_at(4, 800.0), 600.0);
        assert_eq!(state.content_width(800.0), 1_500.0);
        assert_eq!(
            state.item_extent(800.0),
            300.0,
            "mean extent for uniform callers"
        );
        assert_eq!(state.offset_for_index(1, 800.0), 100.0);
        assert_eq!(state.offset_for_index(2, 800.0), 700.0);
        assert_eq!(
            state.offset_for_index(4, 800.0),
            700.0,
            "clamped to max_scroll"
        );

        // WP-21-2: with consumeMaxWeight (the default) the leading
        // index deducts the first maximum-weight index (1 for
        // [1, 6, 1]), mirroring Flutter's leadingItem getter
        // (`carousel.dart:1721-1723`): the static prefix leading
        // items 1 and 2 report as leading items 0 and 1.
        state.scroll_offset = 150.0;
        assert_eq!(state.leading_index(800.0), 0);
        state.scroll_offset = 700.0;
        assert_eq!(state.leading_index(800.0), 1);

        state.scroll_offset = 650.0;
        state.snap_to_nearest(800.0);
        assert_eq!(state.scroll_offset, 700.0);

        // Gapped flex: extents share the viewport minus one cycle of gaps.
        let mut gapped = Md3CarouselState::new(Md3CarouselLayout::MultiBrowse)
            .with_sizing(Md3CarouselSizing::flex_weights(&[1, 1]))
            .with_gap(10.0);
        gapped.item_count = 4;
        assert_eq!(gapped.item_extent_at(0, 210.0), 100.0);
        assert_eq!(gapped.content_width(210.0), 430.0);
        assert_eq!(gapped.offset_for_index(1, 210.0), 110.0);
        assert_eq!(gapped.offset_for_index(2, 210.0), 220.0);
        gapped.scroll_offset = 115.0;
        assert_eq!(gapped.leading_index(210.0), 1);

        // Center-aligned flex leads by half of the target item extent.
        let mut centered = Md3CarouselState::new(Md3CarouselLayout::CenterAlignedHero)
            .with_sizing(Md3CarouselSizing::flex_weights(&[1, 1]));
        centered.item_count = 3;
        assert_eq!(centered.offset_for_index(0, 400.0), 0.0);
        assert_eq!(centered.offset_for_index(1, 400.0), 100.0);
    }

    #[test]
    fn fixed_sizing_wins_over_layout_preset() {
        let state = Md3CarouselState::new(Md3CarouselLayout::MultiBrowse).with_item_extent(120.0);
        assert_eq!(state.item_extent(1_000.0), 120.0);
        assert_eq!(state.sizing, Md3CarouselSizing::ItemExtent(120.0));
        assert_eq!(state.item_extent_dp, 120.0, "legacy mirror stays in sync");

        // Direct legacy field assignment still acts as a fixed extent.
        let mut legacy = Md3CarouselState::new(Md3CarouselLayout::MultiBrowse);
        legacy.item_extent_dp = 90.0;
        assert_eq!(legacy.item_extent(1_000.0), 90.0);
    }
}
