//! Lazy grid adapter (LAYOUT-02): a `GridView.builder`-style
//! wrapper over [`CustomScrollView`] + [`SliverSection::Grid`].
//!
//! The eager [`Grid`](crate::layout::Grid) CSS-grid widget lays out
//! every child; large/long grids should use this adapter to reuse
//! the sliver grid delegate's uniform-track arithmetic
//! (`SliverGridDelegate` — fixed column count or max cross-axis
//! extent with spacing, aspect ratio, and explicit main-axis extent)
//! while the viewport materializes only the visible rows plus cache
//! window. Scrolling, physics, scrollbars, controllers, restoration
//! and overscroll indicators behave exactly like
//! [`CustomScrollView`], because that is what this builder spawns.

use super::config::AxisDirection;
use super::config::ScrollConfig;
use super::control::ControllerId;
use super::overscroll_indicator::OverscrollIndicatorMode;
use super::physics::ScrollPhysics;
use super::sliver::SliverGridDelegate;
use super::sliver_view::CustomScrollView;
use super::sliver_view::SliverSection;
use crate::core::IntoUiElement;
use crate::core::Styled;
use crate::core::UiStyle;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;

/// Fluent builder for a lazy, scrolling grid (Flutter
/// `GridView.builder` / `SliverGrid` composition; LAYOUT-02).
///
/// The item factory receives the logical item index, [`Commands`] and
/// the item's parent section container, and returns the spawned item
/// entity (the same contract as
/// [`SliverSection::grid`]). Only items in the visible rows plus the
/// pixel cache extent are materialized, so a 10,000-item grid keeps a
/// bounded child count.
pub struct LazyGrid {
    /// Underlying sliver viewport configuration (already carrying the
    /// single grid section).
    view: CustomScrollView,
}

impl LazyGrid {
    /// Creates a lazy grid with `delegate` tile geometry and
    /// `item_count` items built by `build_item`.
    ///
    /// The viewport scrolls down by default and fills its parent;
    /// call [`Self::viewport_extent`] for headless/deterministic
    /// sizing.
    #[must_use]
    pub fn new(
        delegate: SliverGridDelegate,
        item_count: usize,
        build_item: impl Fn(usize, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self {
            view: CustomScrollView::new()
                .sliver(SliverSection::grid(delegate, item_count, build_item)),
        }
    }

    /// Sets the direction scroll offsets increase along.
    #[must_use]
    pub fn axis_direction(mut self, axis_direction: AxisDirection) -> Self {
        self.view = self.view.axis_direction(axis_direction);
        self
    }

    /// Sets the reversed-axis flag on the current axis (Flutter
    /// `ScrollView.reverse`).
    #[must_use]
    pub fn reverse(mut self, reverse: bool) -> Self {
        self.view = self.view.reverse(reverse);
        self
    }

    /// Pins the viewport extent in logical pixels (main and cross
    /// axes; the cross extent drives the delegate's column count
    /// until layout measures a real size).
    #[must_use]
    pub fn viewport_extent(mut self, extent: Vec2) -> Self {
        self.view = self.view.viewport_extent(extent);
        self
    }

    /// Sets the pixel cache extent beyond each viewport edge
    /// (`None` keeps the `0.8 × viewport` default with the `250 px`
    /// fallback).
    #[must_use]
    pub fn cache_extent_px(mut self, extent_px: f32) -> Self {
        self.view = self.view.cache_extent_px(extent_px);
        self
    }

    /// Sets the scroll physics policy (wins over the config's).
    #[must_use]
    pub fn physics(mut self, physics: ScrollPhysics) -> Self {
        self.view = self.view.physics(physics);
        self
    }

    /// Sets the per-view [`ScrollConfig`].
    #[must_use]
    pub fn scroll_config(mut self, config: ScrollConfig) -> Self {
        self.view = self.view.scroll_config(config);
        self
    }

    /// Enables or disables the built-in scrollbar overlay.
    #[must_use]
    pub fn show_scrollbar(mut self, show: bool) -> Self {
        self.view = self.view.show_scrollbar(show);
        self
    }

    /// Sets the initial scroll offset in logical pixels along the
    /// main axis.
    #[must_use]
    pub fn offset_px(mut self, offset_px: f32) -> Self {
        self.view = self.view.offset_px(offset_px);
        self
    }

    /// Attaches the spawned view to the multi-view scroll controller
    /// `id`.
    #[must_use]
    pub fn controller(mut self, id: impl Into<ControllerId>) -> Self {
        self.view = self.view.controller(id);
        self
    }

    /// Marks the spawned view as the primary scroll view.
    #[must_use]
    pub fn primary(mut self, primary: bool) -> Self {
        self.view = self.view.primary(primary);
        self
    }

    /// Keys this view's offset into the restoration store.
    #[must_use]
    pub fn restoration_id(mut self, id: &str) -> Self {
        self.view = self.view.restoration_id(id);
        self
    }

    /// Scopes [`Self::restoration_id`] into a named restoration bucket.
    #[must_use]
    pub fn restoration_bucket(mut self, bucket: &str) -> Self {
        self.view = self.view.restoration_bucket(bucket);
        self
    }

    /// Sets whether this view's offset participates in restoration.
    #[must_use]
    pub fn keep_scroll_offset(mut self, keep: bool) -> Self {
        self.view = self.view.keep_scroll_offset(keep);
        self
    }

    /// Sets the overscroll indicator paint mode.
    #[must_use]
    pub fn overscroll_indicator(mut self, mode: OverscrollIndicatorMode) -> Self {
        self.view = self.view.overscroll_indicator(mode);
        self
    }

    /// Sets the overscroll glow color.
    #[must_use]
    pub fn overscroll_glow_color(mut self, color: Color) -> Self {
        self.view = self.view.overscroll_glow_color(color);
        self
    }

    /// Sets whether the viewport shrink-wraps its main-axis extent to
    /// the laid-out content.
    #[must_use]
    pub fn shrink_wrap(mut self, shrink_wrap: bool) -> Self {
        self.view = self.view.shrink_wrap(shrink_wrap);
        self
    }
}

impl Default for LazyGrid {
    fn default() -> Self {
        Self::new(
            SliverGridDelegate::FixedCrossAxisCount {
                cross_axis_count: 2,
                main_axis_spacing_px: 0.0,
                cross_axis_spacing_px: 0.0,
                child_aspect_ratio: 1.0,
                main_axis_extent_px: None,
            },
            0,
            |_index, commands, _parent| commands.spawn_empty().id(),
        )
    }
}

impl Styled for LazyGrid {
    fn style_mut(&mut self) -> &mut UiStyle {
        self.view.style_mut()
    }
}

impl IntoUiElement for LazyGrid {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        self.view.spawn_into(commands, parent)
    }
}
