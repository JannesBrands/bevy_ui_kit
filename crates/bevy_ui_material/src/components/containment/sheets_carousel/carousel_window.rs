//! Carousel features beyond WP-7 sizing: `infinite` modulo math,
//! `shrinkExtent` compression, and lazy windowed item spawning.
//!
//! Flutter's `CarouselView` exposes `infinite` (`carousel.dart:149`),
//! `shrinkExtent` (`:143`), `scrollDirection` (`:145`), `reverse`
//! (`:146`), and lazy `itemBuilder` constructors (`:244-324`). This
//! module carries the pure index/offset math plus the runtime systems
//! that keep the spawned item entities in sync with it:
//!
//! - [`wrapped_index_for`] / [`normalized_offset_for`] implement the
//!   infinite modulo: the logical scroll offset stays inside one
//!   item cycle and the active item is the offset's index modulo the
//!   item count (WP-8 simplification of Flutter's unbounded
//!   `childCount: null` infinite sliver, `carousel.dart:669-673` —
//!   no endless spawning).
//! - [`shrunk_extent_for`] is the static-proportion analogue of
//!   Flutter's dynamic first/last-item compression
//!   (`carousel.dart:825-867`): the leading item shrinks as it
//!   scrolls off-screen but never below `shrinkExtent`, and the
//!   entering item grows from `shrinkExtent` with the scroll
//!   progress. It is only applied while `shrink_extent_dp > 0`.
//! - [`Md3CarouselLazyRecipe`] + [`sync_carousel_lazy_window_system`]
//!   materialize only the items in a configurable `±cache_extent_items`
//!   window around the active index (default
//!   [`CAROUSEL_LAZY_WINDOW_RADIUS`], with pitch-sized spacers
//!   preserving the logical scroll extent), respawning as the active
//!   index moves — the windowed counterpart of Flutter's lazy
//!   `itemBuilder` / cache-extent-driven sliver (`carousel.dart:225-230`).
//! - The recipe also retains the host item-content builder
//!   (WP-21-2, Flutter `children`/`itemBuilder` content source), so
//!   eager spawns and lazy respawns rebuild identical item
//!   content, and [`sync_carousel_item_widths_system`] applies the
//!   weighted morphing extents of
//!   [`super::carousel_sizing::morphing_extent_at`] per frame.

use super::carousel::{Md3Carousel, Md3CarouselItemIndex, Md3CarouselState};
use super::carousel_drag::carousel_viewport_extent;
use super::carousel_drag::install_carousel_item_observers;
use super::carousel_extent::{Md3CarouselSlot, fixed_extent_slot};
use super::carousel_sizing::Md3CarouselSizing;
use super::carousel_sizing::resolve_item_extents;
use super::carousel_wrap::{wrap_copies, wrapped_start};
use crate::components::containment::{insets_to_rect, sanitize_radii};
use crate::core::interaction::Md3InteractionState;
use crate::core::layout::{Md3EdgeInsets, Md3ScrollViewport};
use crate::effects::ripple::Md3RippleState;
use crate::effects::state_layer::Md3StateLayerFade;
use crate::f32_to_usize;
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::shape::ShapeSpec;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use bevy::color::Color;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildSpawnerCommands, Children};
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, EntityCommands, Local, Query, Res};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::BVec2;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::ui::{AlignItems, BorderRadius, IgnoreScroll, Node, Overflow, PositionType, Val, Val2};
use bevy::ui_widgets::Button;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::numeric::finite_or;
use bevy_ui_foundation::{AnimatedTransformState, SpringScalar};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

/// Host item-content builder shared by the eager spawn and lazy
/// respawns.
///
/// Runs for one materialized item `index` and spawns the item's
/// content into the passed child spawner (the item button's child
/// space). Mirrors Flutter's `itemBuilder` (`carousel.dart:244-266`);
/// `Arc` so the lazy recipe component can retain and re-run it for
/// entering window items.
pub(super) type Md3CarouselItemBuilder =
    Arc<dyn Fn(&mut ChildSpawnerCommands<'_>, usize) + Send + Sync>;

/// Number of items materialized on each side of the active item in
/// lazy mode.
///
/// The default is 2: the items a peek layout can show plus one
/// overscan item per side. Flutter's lazy sliver builds only
/// visible/cached items (`carousel.dart:225-230`);
/// [`Md3Carousel::cache_extent_items`] overrides this default per
/// builder (SURF-05).
///
/// [`Md3Carousel::cache_extent_items`]: super::carousel::Md3Carousel::cache_extent_items
pub const CAROUSEL_LAZY_WINDOW_RADIUS: usize = 2;

/// Default space around each carousel item in density-independent
/// pixels (WP-27-2/F28).
///
/// Flutter pads every item by `effectivePadding`, defaulting to
/// `EdgeInsets.all(4.0)` (`carousel.dart:329-334,652-653`): the
/// item `Material` surface insets by this much inside its slot.
pub const CAROUSEL_ITEM_PADDING_DP: f32 = 4.0;

/// How item content clips to the item shape (WP-27-2/F28, Flutter
/// `CarouselView.itemClipBehavior`, `carousel.dart:345-354`).
///
/// `bevy_ui` has no shape-path clip for item subtrees, so every
/// clipping variant maps onto the rectangular `Overflow::clip()`
/// bound plus the foundation corner-cutout occluders that shape
/// the corners (WP-28-1/F28-rest, the card precedent);
/// [`Self::Visible`] (`Clip.none`) leaves content unclipped.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3CarouselItemClipBehavior {
    /// Clip with anti-aliased edges (Flutter `Clip.antiAlias`, the
    /// `CarouselView` default).
    #[default]
    AntiAlias,
    /// Clip with a hard edge (Flutter `Clip.hardEdge`).
    HardEdge,
    /// Clip through a save layer (Flutter
    /// `Clip.antiAliasWithSaveLayer`); paints like
    /// [`Self::AntiAlias`] in this backend.
    AntiAliasWithSaveLayer,
    /// Do not clip (Flutter `Clip.none`).
    Visible,
}

impl Md3CarouselItemClipBehavior {
    /// Returns `true` when content clips to the item bounds.
    #[must_use]
    pub const fn clips(self) -> bool {
        !matches!(self, Self::Visible)
    }

    /// `bevy_ui` overflow value for this behaviour.
    #[must_use]
    pub const fn overflow(self) -> Overflow {
        match self {
            Self::Visible => Overflow::visible(),
            Self::AntiAlias | Self::HardEdge | Self::AntiAliasWithSaveLayer => Overflow::clip(),
        }
    }
}

/// Per-state item overlay colours (WP-28-1/F28-rest, Flutter
/// `WidgetStateProperty<Color?>` `overlayColor`,
/// `carousel.dart:357-364,619-633`).
///
/// Each slot carries the concrete tint painted while the item is in
/// that interaction state; a `None` slot falls back to the next layer
/// (the theme's matching slot, then the resting `onSurface` token at
/// the M3 token alphas).
///
/// The alphas are pressed `0.10`, hovered `0.08`, focused `0.10`,
/// which are exactly Flutter's carousel defaults
/// (`carousel.dart:622-633`). The dragged state reuses the pressed
/// slot, mirroring [`Md3StateLayerFade::resolve_state_tint`].
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Md3CarouselItemOverlay {
    /// Overlay tint while pressed or dragged.
    pub pressed: Option<Color>,
    /// Overlay tint while hovered.
    pub hovered: Option<Color>,
    /// Overlay tint while keyboard-focused.
    pub focused: Option<Color>,
}

impl Md3CarouselItemOverlay {
    /// Creates an empty overlay with no per-state tint set.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pressed: None,
            hovered: None,
            focused: None,
        }
    }

    /// Creates a uniform overlay painting `color` in every state
    /// (the historical single-tint `overlay_color` form).
    #[must_use]
    pub const fn uniform(color: Color) -> Self {
        Self {
            pressed: Some(color),
            hovered: Some(color),
            focused: Some(color),
        }
    }

    /// Creates a per-state overlay from one optional colour per state.
    #[must_use]
    pub const fn per_state(
        pressed: Option<Color>,
        hovered: Option<Color>,
        focused: Option<Color>,
    ) -> Self {
        Self {
            pressed,
            hovered,
            focused,
        }
    }

    /// Sets the pressed/dragged tint (see [`Self::pressed`]).
    #[must_use]
    pub const fn with_pressed(mut self, color: Color) -> Self {
        self.pressed = Some(color);
        self
    }

    /// Sets the hovered tint (see [`Self::hovered`]).
    #[must_use]
    pub const fn with_hovered(mut self, color: Color) -> Self {
        self.hovered = Some(color);
        self
    }

    /// Sets the focused tint (see [`Self::focused`]).
    #[must_use]
    pub const fn with_focused(mut self, color: Color) -> Self {
        self.focused = Some(color);
        self
    }

    /// Returns this overlay with every unset slot filled from
    /// `fallback` (per-state builder-over-theme composition, mirroring
    /// `WidgetStateProperty` fallthrough).
    #[must_use]
    pub const fn filled_from(self, fallback: Self) -> Self {
        Self {
            pressed: match self.pressed {
                Some(color) => Some(color),
                None => fallback.pressed,
            },
            hovered: match self.hovered {
                Some(color) => Some(color),
                None => fallback.hovered,
            },
            focused: match self.focused {
                Some(color) => Some(color),
                None => fallback.focused,
            },
        }
    }

    /// Builds an overlay from the theme-data slots (WP-28-1/F28-rest):
    /// the uniform `overlay_color` fills every state first, then the
    /// per-state slots override their own state.
    #[must_use]
    pub const fn from_theme_slots(
        uniform: Option<Color>,
        pressed: Option<Color>,
        hovered: Option<Color>,
        focused: Option<Color>,
    ) -> Self {
        let base = match uniform {
            Some(color) => Self::uniform(color),
            None => Self::new(),
        };
        Self {
            pressed: match pressed {
                Some(color) => Some(color),
                None => base.pressed,
            },
            hovered: match hovered {
                Some(color) => Some(color),
                None => base.hovered,
            },
            focused: match focused {
                Some(color) => Some(color),
                None => base.focused,
            },
        }
    }
}

/// Resolves the per-state item overlay from the builder overlay
/// over the theme-data slots (WP-28-1/F28-rest); each builder slot
/// wins over its theme counterpart.
pub(super) const fn resolve_carousel_overlay(
    widget: Md3CarouselItemOverlay,
    theme: &crate::foundations::component_themes_more::Md3CarouselThemeData,
) -> Md3CarouselItemOverlay {
    widget.filled_from(Md3CarouselItemOverlay::from_theme_slots(
        theme.overlay_color,
        theme.pressed_overlay_color,
        theme.hovered_overlay_color,
        theme.focused_overlay_color,
    ))
}

/// Resolves the shape-clip backdrop: builder colour over theme
/// colour over the scheme `surface` default (WP-28-1/F28-rest).
pub(super) const fn resolve_carousel_clip_backdrop(
    widget: Option<Color>,
    theme: Option<Color>,
    surface: Color,
) -> Color {
    match widget {
        Some(color) => color,
        None => match theme {
            Some(color) => color,
            None => surface,
        },
    }
}

/// Resolves the per-corner item radii: the widget shape/radius
/// (last of `.shape()`/`.item_radius()` wins) over the theme shape
/// over the 28 dp default; a theme shape whose corners are all
/// non-finite/negative keeps the default radii.
pub(super) fn resolve_carousel_item_radii(
    widget_radii: [f32; 4],
    shape_explicit: bool,
    theme_shape: Option<ShapeSpec>,
) -> [f32; 4] {
    if shape_explicit {
        return widget_radii;
    }
    theme_shape.map_or(widget_radii, |shape| {
        let radii = shape.radii();
        if radii
            .iter()
            .any(|radius| radius.is_finite() && *radius >= 0.0)
        {
            radii
        } else {
            widget_radii
        }
    })
}

/// Index of `index` inside the item cycle for an infinite carousel
/// (`index % item_count`), or the clamped index otherwise.
pub(super) const fn wrapped_index_for(item_count: usize, index: usize, infinite: bool) -> usize {
    if item_count == 0 {
        0
    } else if infinite {
        index % item_count
    } else if index < item_count {
        index
    } else {
        item_count - 1
    }
}

/// Logical extent of one full item cycle in dp: every item plus one
/// gap per item (the gap between the last item and the wrapped first
/// item). Infinite offsets wrap within this range.
pub(super) const fn cycle_extent_for(state: &Md3CarouselState, viewport_main: f32) -> f32 {
    if state.item_count == 0 {
        0.0
    } else {
        state.content_width(viewport_main) + state.gap_dp.max(0.0)
    }
}

/// Brings `offset` into the legal range for `state`: modulo the
/// cycle extent when infinite (`carousel.dart:669-673` unbounded
/// scroll, kept inside one cycle here), clamped otherwise.
pub(super) const fn normalized_offset_for(
    state: &Md3CarouselState,
    offset: f32,
    viewport_main: f32,
) -> f32 {
    if state.infinite {
        let cycle = cycle_extent_for(state, viewport_main);
        if cycle > 0.0 && offset.is_finite() {
            // `rem_euclid` is not const-stable; spell it out.
            let mut wrapped = offset % cycle;
            if wrapped < 0.0 {
                wrapped += cycle;
            }
            return wrapped;
        }
        0.0
    } else {
        offset.clamp(0.0, state.max_scroll(viewport_main))
    }
}

/// Extent of item `index` after `shrinkExtent` compression.
///
/// Returns the base [`Md3CarouselState::item_extent_at`] unchanged
/// unless `shrink_extent_dp > 0`.
///
/// Otherwise, mirroring Flutter's fixed-extent compression
/// (`carousel.dart:851-864`): the leading (first visible) item
/// shrinks by the distance it has scrolled off-screen, floored at
/// `shrinkExtent`, and the entering item (the first item past the
/// visible span) grows from `shrinkExtent` proportionally to the
/// scroll progress inside the leading pitch. Middle items keep
/// their base extent.
#[allow(clippy::cast_precision_loss, reason = "item indices are small")]
pub(super) const fn shrunk_extent_for(
    state: &Md3CarouselState,
    index: usize,
    viewport_main: f32,
) -> f32 {
    let base = state.item_extent_at(index, viewport_main);
    let shrink = state.shrink_extent_dp;
    if state.item_count == 0 || base <= 0.0 || !shrink.is_finite() || shrink <= 0.0 {
        return base;
    }
    let floor = shrink.min(base);
    let pitch = state.item_pitch(viewport_main);
    if pitch <= 0.0 {
        return base;
    }
    let first = state.leading_index(viewport_main);
    let wrapped = wrapped_index_for(state.item_count, index, state.infinite);
    let first_start = state.offset_for_index(first, viewport_main);
    let offscreen = (state.scroll_offset - first_start).clamp(0.0, pitch);
    let progress = offscreen / pitch;
    if wrapped == first {
        return (base - offscreen.min(base)).max(floor);
    }
    let raw_visible = f32_to_usize((viewport_main.max(0.0) / pitch).ceil());
    let visible_count = if raw_visible < 1 { 1 } else { raw_visible };
    if visible_count < state.item_count {
        let entering = wrapped_index_for(state.item_count, first + visible_count, state.infinite);
        if wrapped == entering {
            return progress.mul_add(base - floor, floor);
        }
    }
    base
}

/// Spawn-time item indices for one carousel: the configured lazy
/// window when `lazy` is set, otherwise every item.
#[must_use]
pub(super) fn carousel_indices(state: &Md3CarouselState, cache_extent_items: usize) -> Vec<usize> {
    if state.lazy {
        carousel_lazy_window_with_radius(
            state.item_count,
            state.active_index,
            state.infinite,
            cache_extent_items,
        )
    } else {
        (0..state.item_count).collect()
    }
}

/// Logical item indices materialized around `active_index` in lazy
/// mode using the default [`CAROUSEL_LAZY_WINDOW_RADIUS`] window.
#[cfg(test)]
#[must_use]
pub(super) fn carousel_lazy_window(
    item_count: usize,
    active_index: usize,
    infinite: bool,
) -> Vec<usize> {
    carousel_lazy_window_with_radius(
        item_count,
        active_index,
        infinite,
        CAROUSEL_LAZY_WINDOW_RADIUS,
    )
}

/// Logical item indices materialized around `active_index` in lazy
/// mode: the active item ±`cache_extent_items`, clamped to the item
/// range, or wrapped modulo the item count when infinite (sorted and
/// deduplicated so spawn order is ascending).
///
/// A radius at or above `item_count` materializes every item; `0`
/// materializes only the active item.
#[must_use]
pub(super) fn carousel_lazy_window_with_radius(
    item_count: usize,
    active_index: usize,
    infinite: bool,
    cache_extent_items: usize,
) -> Vec<usize> {
    if item_count == 0 {
        return Vec::new();
    }
    // i64 keeps the leading edge of the window representable before
    // item 0 (and rem_euclid wrapping for the infinite case).
    #[allow(clippy::cast_possible_wrap, clippy::cast_precision_loss)]
    let active = wrapped_index_for(item_count, active_index, infinite) as i64;
    #[allow(clippy::cast_possible_wrap)]
    let radius = cache_extent_items.min(item_count) as i64;
    #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
    let count = item_count as i64;
    let mut window = Vec::new();
    let mut logical = active - radius;
    while logical <= active + radius {
        if infinite {
            #[allow(
                clippy::cast_sign_loss,
                clippy::cast_possible_truncation,
                reason = "rem_euclid result is inside 0..item_count, which fits usize by construction"
            )]
            let wrapped = logical.rem_euclid(count.max(1)) as usize;
            window.push(wrapped);
        } else if logical >= 0 && logical < count {
            #[allow(
                clippy::cast_sign_loss,
                clippy::cast_possible_truncation,
                reason = "logical is range-checked into 0..item_count above"
            )]
            window.push(logical as usize);
        }
        logical += 1;
    }
    if infinite {
        window.sort_unstable();
        window.dedup();
    }
    window
}

/// Extent in dp of the laid-out items before `index` plus the gaps
/// between them (`index * gap` when every prefixed item contributes
/// its trailing gap) — the layout offset of item `index` before any
/// center-alignment leading shift.
pub(super) fn prefix_extent(state: &Md3CarouselState, index: usize, viewport_main: f32) -> f32 {
    let mut prefix = 0.0_f32;
    let mut i = 0_usize;
    while i < index.min(state.item_count) {
        prefix += state.item_extent_at(i, viewport_main) + state.gap_dp.max(0.0);
        i += 1;
    }
    prefix
}

/// Main-axis size of the leading spacer replacing the items before
/// `first`: their extents plus the gaps between them (the flex gap
/// between spacer and first window item accounts for the rest).
pub(super) fn leading_spacer_extent(
    state: &Md3CarouselState,
    first: usize,
    viewport_main: f32,
) -> f32 {
    if first == 0 {
        0.0
    } else {
        (prefix_extent(state, first, viewport_main) - state.gap_dp.max(0.0)).max(0.0)
    }
}

/// Main-axis size of the trailing spacer replacing the items from
/// `end` to the last item.
pub(super) fn trailing_spacer_extent(
    state: &Md3CarouselState,
    end: usize,
    viewport_main: f32,
) -> f32 {
    if end >= state.item_count {
        0.0
    } else {
        let prefix = prefix_extent(state, end, viewport_main);
        let total = prefix_extent(state, state.item_count, viewport_main);
        (total - prefix - state.gap_dp.max(0.0)).max(0.0)
    }
}

/// Spawn recipe of one carousel item, captured at build time so the
/// eager spawn, the lazy initial window, and lazy respawns all build
/// identical item subtrees through [`spawn_carousel_item`].
#[derive(Component, Clone)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the recipe is an internal spawn recipe; pub would leak it through the private module's public re-exports"
)]
pub(crate) struct Md3CarouselLazyRecipe {
    /// Surface role painted on every item.
    pub(super) item_token: SemanticToken,
    /// Item corner radii `[tl, tr, br, bl]` in dp (WP-27-2/F28:
    /// the full `shape`, not only the uniform radius).
    pub(super) item_radii: [f32; 4],
    /// Concrete item fill colour (Flutter `backgroundColor`
    /// `Color` form, WP-27-2/F28); `None` paints the token role.
    pub(super) background_color: Option<Color>,
    /// Item elevation binding (Flutter `elevation`, default
    /// `0.0`); `None` binds an explicit flat `0 dp`.
    pub(super) elevation: Option<ThemeElevation>,
    /// Space around each item surface (Flutter `padding`, default
    /// `EdgeInsets.all(4.0)`), applied as the surface child's margin
    /// inside its extent-sized slot wrapper (WP-28-1/F38), so the
    /// slot footprint stays exactly the item extent.
    pub(super) padding: Md3EdgeInsets,
    /// Per-state overlay tints (Flutter `overlayColor` as a
    /// `WidgetStateProperty`, WP-28-1/F28-rest); empty slots keep the
    /// `onSurface` token.
    pub(super) overlay: Md3CarouselItemOverlay,
    /// Backdrop colour for the item shape-clip occluders
    /// (WP-28-1/F28-rest), resolved at spawn against the scheme
    /// `surface` unless the host overrides it.
    pub(super) clip_backdrop_color: Color,
    /// Whether items carry the ink splash surface (Flutter
    /// `enableSplash`, default `true`); `false` spawns gesture-only
    /// items with no ripple/state-layer components.
    pub(super) enable_splash: bool,
    /// Item content clip behaviour (Flutter `itemClipBehavior`,
    /// default `Clip.antiAlias`).
    pub(super) item_clip_behavior: Md3CarouselItemClipBehavior,
    /// Whether the main axis is vertical (item extents on `height`).
    pub(super) vertical: bool,
    /// Aspect ratio enforced on preset-sized items, when any.
    pub(super) aspect_ratio: Option<f32>,
    /// Layout-preset percentage used when no fixed/flex extent
    /// overrides it.
    pub(super) preset_percent: f32,
    /// Absolute item extents resolved at spawn against the nominal
    /// viewport (empty for preset sizing).
    pub(super) resolved_widths: Vec<f32>,
    /// Whether the layout supports parallax shifts.
    pub(super) supports_parallax: bool,
    /// Parallax strength in `0.0..=1.0`.
    pub(super) parallax: f32,
    /// Host item-content builder (Flutter `itemBuilder` /
    /// `children`, `carousel.dart:151,244-266`), if any. Kept in
    /// the recipe so lazy respawns rebuild identical content;
    /// `None` spawns the empty placeholder items.
    pub(super) item_builder: Option<Md3CarouselItemBuilder>,
    /// Lazy window extent per side in items (SURF-05; defaults to
    /// [`CAROUSEL_LAZY_WINDOW_RADIUS`]).
    pub(super) cache_extent_items: usize,
}

impl std::fmt::Debug for Md3CarouselLazyRecipe {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Md3CarouselLazyRecipe")
            .field("item_token", &self.item_token)
            .field("item_radii", &self.item_radii)
            .field("background_color", &self.background_color)
            .field("elevation", &self.elevation)
            .field("padding", &self.padding)
            .field("overlay", &self.overlay)
            .field("clip_backdrop_color", &self.clip_backdrop_color)
            .field("enable_splash", &self.enable_splash)
            .field("item_clip_behavior", &self.item_clip_behavior)
            .field("vertical", &self.vertical)
            .field("aspect_ratio", &self.aspect_ratio)
            .field("preset_percent", &self.preset_percent)
            .field("resolved_widths", &self.resolved_widths)
            .field("supports_parallax", &self.supports_parallax)
            .field("parallax", &self.parallax)
            .field("has_item_builder", &self.item_builder.is_some())
            .field("cache_extent_items", &self.cache_extent_items)
            .finish()
    }
}

/// Spawns one carousel item for `index` and returns its slot entity.
///
/// WP-28-1/F38 slot wrapper (Flutter `Padding(Material(...))`,
/// `carousel.dart:655-664`): the slot is a margin-free flex item
/// carrying [`Md3CarouselItemIndex`] and the full laid-out item
/// extent (the width-sync and lazy-window systems key on it), and
/// the painted surface button is its only child, inset by the item
/// `padding` as its margin.
///
/// Margin lives *outside* a node's border box, so the WP-27-2 form
/// — padding margin on the surface itself — grew every item
/// footprint by the left+right padding while the scroll math kept
/// pitching by `extent + gap`, drifting 8 dp per item at the 4 dp
/// default. Inside the slot the footprint is exactly the extent
/// again.
///
/// `parallax_fraction` is the item's parallax shift as a fraction
/// of its extent (zero unless the layout supports parallax); it is
/// applied to the whole slot on the main axis.
pub(super) fn spawn_carousel_item(
    parent: &mut ChildSpawnerCommands<'_>,
    carousel_entity: Entity,
    index: usize,
    recipe: &Md3CarouselLazyRecipe,
    background: Color,
    is_active: bool,
    parallax_fraction: f32,
) -> Entity {
    // WP-27-2/F28: per-corner item shape (`shape`), item padding as
    // the surface margin inside its slot, the item clip behaviour,
    // the continuous item elevation, and the concrete/token fill.
    let radii = sanitize_radii(recipe.item_radii);
    let main_size = recipe.resolved_widths.get(index).map_or_else(
        || Val::Percent(recipe.preset_percent),
        |extent| Val::Px(*extent),
    );
    let mut slot_node = Node {
        width: if recipe.vertical {
            Val::Percent(100.0)
        } else {
            main_size
        },
        height: if recipe.vertical {
            main_size
        } else {
            Val::Percent(100.0)
        },
        // The surface fills the slot minus its margin on both axes:
        // flex-grow owns the slot's row main axis and stretch (set
        // here) owns the cross axis, margins subtracted either way.
        align_items: AlignItems::Stretch,
        flex_shrink: 0.0,
        ..Node::default()
    };
    slot_node.aspect_ratio = recipe.aspect_ratio;
    // The slot itself never paints or picks: the padding ring is
    // outside the Flutter `Material` hit area, exactly like the
    // pre-wrapper margin ring was outside the surface border box.
    let mut slot = parent.spawn((Md3CarouselItemIndex(index), Pickable::IGNORE, slot_node));
    let concrete_background = recipe.background_color;
    let clip_behavior = recipe.item_clip_behavior;
    let overlay = recipe.overlay;
    let backdrop = recipe.clip_backdrop_color;
    // Flutter's item `Material.elevation` (default `0.0`).
    let elevation = recipe
        .elevation
        .unwrap_or_else(|| ThemeElevation::at_dp(0.0));
    slot.with_children(|child| {
        let mut item = child.spawn((
            Button,
            PickingInteraction::default(),
            crate::core::a11y::Md3FocusRing::new(),
            Md3InteractionState::new(),
            elevation,
            bevy::ui::BackgroundColor(concrete_background.unwrap_or(background)),
            Node {
                // Single flex child of the slot: basis `0` + grow
                // fills the slot's main size minus the padding
                // margin, and the slot's stretch alignment fills
                // the cross size the same way (Flutter `Padding`
                // around the `Material`, `carousel.dart:655-664`).
                flex_grow: 1.0,
                flex_basis: Val::Px(0.0),
                margin: insets_to_rect(recipe.padding),
                border_radius: BorderRadius::px(radii[0], radii[1], radii[2], radii[3]),
                overflow: clip_behavior.overflow(),
                ..Node::default()
            },
        ));
        // The token binding repaints with the scheme; a concrete fill
        // is a spawn snapshot without one (the card `color()` precedent).
        if concrete_background.is_none() {
            item.insert(ThemeBackgroundColor::new(recipe.item_token));
        }
        // Flutter `enableSplash` (`carousel.dart:637-651`): with splash
        // disabled the item is gesture-only — no InkWell overlay, no
        // ripple state — but taps still page and report. A concrete
        // fill also drops the ripple's opaque token base so only the
        // splash/state layers paint over the snapshot colour.
        if recipe.enable_splash {
            let mut ripple = Md3RippleState::new(recipe.item_token)
                .with_state_layer(SemanticToken::OnSurface)
                .with_corner_radii_array(radii);
            if concrete_background.is_some() {
                ripple.base_alpha = 0.0;
            }
            item.insert((carousel_item_fade(overlay), ripple));
        }
        if is_active {
            item.insert(TabIndex(0));
        }
        install_carousel_item_observers(&mut item, carousel_entity, index);
        if let Some(builder) = &recipe.item_builder {
            // Host-provided item content (Flutter `children` /
            // `itemBuilder`): the builder populates the surface
            // button's child space for this index.
            item.with_children(|child| builder(child, index));
        }
        // WP-28-1/F28-rest: `itemClipBehavior` clips the item
        // content to the item shape (`carousel.dart:618-621`). The
        // rectangular `Overflow::clip()` bound gains the foundation
        // corner-cutout occluders (the card precedent, WP-27-1/F05)
        // so content bleeding into the corners cuts along the
        // shape arc instead of the rectangle.
        if clip_behavior.clips() {
            let surface = item.id();
            bevy_ui_foundation::spawn_shape_clip_occluders(
                item.commands_mut(),
                surface,
                radii,
                backdrop,
            );
        }
    });
    insert_carousel_parallax(&mut slot, recipe, parallax_fraction);
    slot.id()
}

/// State-layer fade for one item surface (WP-28-1/F28-rest).
///
/// `overlayColor` per interaction state (`WidgetStateProperty`,
/// `carousel.dart:619-633`) binds onto the fade's per-state tints;
/// the resting alphas stay the M3 tokens (pressed `0.10`, hovered
/// `0.08`, focused `0.10` — Flutter's carousel defaults).
fn carousel_item_fade(overlay: Md3CarouselItemOverlay) -> Md3StateLayerFade {
    let mut fade = Md3StateLayerFade::default();
    if let Some(pressed) = overlay.pressed {
        fade = fade.with_pressed_tint(pressed);
    }
    if let Some(hovered) = overlay.hovered {
        fade = fade.with_hover_tint(hovered);
    }
    if let Some(focused) = overlay.focused {
        fade = fade.with_focus_tint(focused);
    }
    fade
}

/// Arms the slot's parallax spring (whole slot shifts, padding
/// ring included) when the layout supports parallax.
fn insert_carousel_parallax(
    slot: &mut EntityCommands<'_>,
    recipe: &Md3CarouselLazyRecipe,
    parallax_fraction: f32,
) {
    if !(recipe.supports_parallax && recipe.parallax > 0.0) {
        return;
    }
    let (offset_x, offset_y, translation_x, translation_y) = if recipe.vertical {
        (
            None,
            Some(SpringScalar::new(parallax_fraction)),
            Val::ZERO,
            Val::Percent(parallax_fraction * 100.0),
        )
    } else {
        (
            Some(SpringScalar::new(parallax_fraction)),
            None,
            Val::Percent(parallax_fraction * 100.0),
            Val::ZERO,
        )
    };
    slot.insert((
        AnimatedTransformState {
            offset_x,
            offset_y,
            ..AnimatedTransformState::default()
        },
        bevy::ui::UiTransform::from_translation(Val2::new(translation_x, translation_y)),
    ));
}

/// Spawns one stateless pitch spacer preserving the logical scroll
/// extent beside a lazy window.
pub(super) fn spawn_carousel_spacer(
    parent: &mut ChildSpawnerCommands<'_>,
    main_extent_dp: f32,
    vertical: bool,
) -> Entity {
    let main = Val::Px(main_extent_dp.max(0.0));
    parent
        .spawn((Node {
            width: if vertical { Val::Percent(100.0) } else { main },
            height: if vertical { main } else { Val::Percent(100.0) },
            flex_shrink: 0.0,
            ..Node::default()
        },))
        .id()
}

/// Re-resolves item extents as the viewport or scroll offset moves.
///
/// Fixed/flex extents re-resolve when the measured viewport main
/// extent changes; weighted morphing (`_buildItemExtent`,
/// `carousel.dart:1074-1120`) applies whenever the scroll offset
/// moves; `shrinkExtent` compression applies when no flex weights do.
///
/// Spawn resolves [`super::carousel::Md3CarouselState::sizing`]
/// widths once against the nominal 360 dp viewport because no
/// measured extent exists yet. Once layout publishes a real extent
/// on the scroll viewport (the same source drag handling resolves
/// against), this system re-resolves the absolute item extents for
/// the new extent; preset sizing resolves to no override and keeps
/// its percentage extents untouched — unless `shrink_extent_dp > 0`,
/// in which case compressed absolute extents win on the main axis.
///
/// Flex weights morph per frame from the logical scroll offset
/// (see [`super::carousel_sizing::morphing_extent_at`]), including
/// the `consumeMaxWeight` window deduction; their `shrinkExtent`
/// floor rides the morphing formula's effective shrink extent.
/// Headless hosts that never measure keep the nominal spawn widths.
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by containment/mod.rs through the pub(crate) re-export in the private sheets_carousel module; pub(crate) keeps the registration crate-internal, pub would expose the system in the public API"
)]
pub(crate) fn sync_carousel_item_widths_system(
    mut commands: Commands,
    mut carousels: Query<(
        Entity,
        &Md3CarouselState,
        &Md3ScrollViewport,
        Option<&ScrollViewState>,
        &Children,
    )>,
    mut items: Query<(&Md3CarouselItemIndex, &mut Node, Has<IgnoreScroll>)>,
    mut last_keys: Local<HashMap<Entity, (f32, f32, bool, f32)>>,
) {
    let mut seen = HashSet::new();
    for (entity, state, viewport, scroll, children) in &mut carousels {
        seen.insert(entity);
        let width = carousel_viewport_extent(viewport, state.is_vertical());
        if width <= 0.0 {
            continue;
        }
        let key = (
            width,
            state.scroll_offset,
            state.consume_max_weight,
            state.shrink_extent_dp,
        );
        // A looping row is placed by hand: it follows the rendered
        // offset and its slots can change under an unchanged key.
        if !state.infinite && last_keys.get(&entity) == Some(&key) {
            continue;
        }
        last_keys.insert(entity, key);
        let shrink_active = state.shrink_extent_dp.is_finite() && state.shrink_extent_dp > 0.0;
        let resolved = resolve_item_extents(
            state.effective_sizing(),
            width,
            state.gap_dp.max(0.0),
            state.item_count,
        );
        let flex_morphing = state.has_flex_weights();
        if resolved.is_empty() && !shrink_active && !flex_morphing && !state.infinite {
            continue;
        }
        // Flutter squeezes the edge items of `itemExtent` sizing.
        let fixed = match state.effective_sizing() {
            Md3CarouselSizing::ItemExtent(_) => resolved.first().copied(),
            _ => None,
        };
        let offset = scroll.map_or(state.scroll_offset, |scroll| {
            state.main_extent_of(scroll.offset)
        });
        let mut copies: HashMap<usize, usize> = HashMap::new();
        for child in children.iter().copied() {
            if let Ok((index, mut node, ignores_scroll)) = items.get_mut(child) {
                let start = state.infinite.then(|| {
                    let copy = copies.entry(index.0).or_default();
                    let start = wrapped_start(state, index.0, *copy, offset, width);
                    *copy += 1;
                    place_slot(&mut node, state, start);
                    if !ignores_scroll {
                        commands.entity(child).insert(IgnoreScroll(BVec2::TRUE));
                    }
                    start
                });
                if let Some(extent) = fixed {
                    // The looping row counts its slots from the offset.
                    let (offset, position) =
                        start.map_or((state.scroll_offset, index.0), |start| {
                            let pitch = extent + state.gap_dp.max(0.0);
                            (offset, f32_to_usize(((offset + start) / pitch).round()))
                        });
                    let slot = fixed_extent_slot(
                        offset,
                        position,
                        width,
                        extent,
                        state.gap_dp,
                        state.shrink_extent_dp,
                    );
                    apply_slot(&mut node, state, slot);
                    continue;
                }
                let extent = if flex_morphing {
                    // Weighted morphing supersedes the static
                    // proportions and the fixed shrink path; its
                    // effective-shrink floor covers shrinkExtent.
                    Some(state.morphing_item_extent_at(index.0, width))
                } else if shrink_active {
                    Some(shrunk_extent_for(state, index.0, width))
                } else {
                    resolved.get(index.0).copied()
                };
                if let Some(extent) = extent {
                    let next = Val::Px(extent);
                    if state.is_vertical() {
                        if node.height != next {
                            node.height = next;
                        }
                    } else if node.width != next {
                        node.width = next;
                    }
                }
            }
        }
    }
    last_keys.retain(|entity, _| seen.contains(entity));
}

/// Places a slot of a looping row `start` dp from the leading edge.
fn place_slot(node: &mut Mut<'_, Node>, state: &Md3CarouselState, start: f32) {
    let main = Val::Px(start);
    let (left, right, top, bottom) = match (state.is_vertical(), state.reverse) {
        (false, false) => (main, Val::Auto, Val::ZERO, Val::Auto),
        (false, true) => (Val::Auto, main, Val::ZERO, Val::Auto),
        (true, false) => (Val::ZERO, Val::Auto, main, Val::Auto),
        (true, true) => (Val::ZERO, Val::Auto, Val::Auto, main),
    };
    if node.position_type != PositionType::Absolute {
        node.position_type = PositionType::Absolute;
    }
    if (node.left, node.right, node.top, node.bottom) != (left, right, top, bottom) {
        (node.left, node.right, node.top, node.bottom) = (left, right, top, bottom);
    }
}

/// Writes a squeezed slot onto its node, along the scroll axis.
fn apply_slot(node: &mut Mut<'_, Node>, state: &Md3CarouselState, slot: Md3CarouselSlot) {
    let (before, extent, after) = (
        Val::Px(slot.before),
        Val::Px(slot.extent),
        Val::Px(slot.after),
    );
    let (leading, trailing) = if state.reverse {
        (after, before)
    } else {
        (before, after)
    };
    let mut margin = node.margin;
    if state.is_vertical() {
        (margin.top, margin.bottom) = (leading, trailing);
        if node.height != extent {
            node.height = extent;
        }
    } else {
        (margin.left, margin.right) = (leading, trailing);
        if node.width != extent {
            node.width = extent;
        }
    }
    if node.margin != margin {
        node.margin = margin;
    }
}

/// Keeps the materialized item entities of a lazy or looping carousel
/// equal to the configured window around the active index, repeated as
/// often as a looping row needs to fill its viewport.
///
/// Runs every frame over those carousels (registered by
/// [`super::super::Md3ContainmentPlugin`]) but only touches a
/// carousel whose window actually changed: rows still inside the
/// window keep their entity, entering indices spawn through
/// [`spawn_carousel_item`] (the same recipe as the spawn path),
/// leaving indices and the stateless spacers are recreated, and the
/// child sequence is replaced wholesale when the projected order
/// differs from the logical window order.
///
/// Without a [`Md3Theme`] resource the window is left stale rather
/// than spawning unthemed items.
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by containment/mod.rs through the pub(crate) re-export in the private sheets_carousel module; pub(crate) keeps the registration crate-internal, pub would expose the system in the public API"
)]
#[allow(
    clippy::too_many_lines,
    reason = "cohesive window diff: bootstrap check, despawn/spawn sets, spacer recreation, and child reorder"
)]
pub(crate) fn sync_carousel_lazy_window_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    mut carousels: Query<(
        Entity,
        &Md3CarouselState,
        &Md3CarouselLazyRecipe,
        &Md3ScrollViewport,
        Option<&Children>,
    )>,
    indices: Query<&Md3CarouselItemIndex>,
    mut last_windows: Local<HashMap<Entity, Vec<usize>>>,
) {
    let mut seen = HashSet::new();
    for (entity, state, recipe, viewport, children) in &mut carousels {
        seen.insert(entity);
        let viewport_main = carousel_viewport_extent(viewport, state.is_vertical());
        let window = carousel_indices(state, recipe.cache_extent_items);
        let desired = window.repeat(wrap_copies(state, viewport_main));
        let current_children: Vec<Entity> =
            children.map_or_else(Vec::new, |children| children.iter().copied().collect());
        let current_rows: Vec<usize> = current_children
            .iter()
            .filter_map(|child| indices.get(*child).ok().map(|index| index.0))
            .collect();
        if last_windows.get(&entity) == Some(&desired) && current_rows == desired {
            continue;
        }
        let Some(theme) = theme.as_deref() else {
            continue;
        };
        let background = theme.color_scheme().color(recipe.item_token);
        let first = desired.first().copied().unwrap_or(0);
        let end = desired.last().map_or(first, |last| last + 1);
        let leading = if state.infinite {
            0.0
        } else {
            leading_spacer_extent(state, first, viewport_main)
        };
        let trailing = if state.infinite {
            0.0
        } else {
            trailing_spacer_extent(state, end, viewport_main)
        };

        // Retained rows keep their entity; everything else (rows
        // leaving the window and the old spacers) despawns.
        let mut retained: HashMap<usize, VecDeque<Entity>> = HashMap::new();
        let mut despawns: Vec<Entity> = Vec::new();
        for child in &current_children {
            match indices.get(*child) {
                Ok(index) => retained.entry(index.0).or_default().push_back(*child),
                Err(_) => despawns.push(*child),
            }
        }
        let mut rows: Vec<Option<Entity>> = desired
            .iter()
            .map(|index| retained.get_mut(index).and_then(VecDeque::pop_front))
            .collect();
        despawns.extend(retained.into_values().flatten());
        for child in &despawns {
            commands.entity(*child).despawn();
        }

        let entering: Vec<(usize, usize)> = desired
            .iter()
            .copied()
            .enumerate()
            .filter(|(position, _)| rows[*position].is_none())
            .collect();
        let active_index = state.active_index;
        let vertical = state.is_vertical();
        let mut spawned_leading: Option<Entity> = None;
        let mut spawned_trailing: Option<Entity> = None;
        let mut spawned_rows: Vec<(usize, Entity)> = Vec::new();
        if leading > 0.0 || !entering.is_empty() || trailing > 0.0 {
            commands.entity(entity).with_children(|child| {
                if leading > 0.0 {
                    spawned_leading = Some(spawn_carousel_spacer(child, leading, vertical));
                }
                for (position, index) in &entering {
                    let fraction = if recipe.supports_parallax && recipe.parallax > 0.0 {
                        let extent = state.item_extent_at(*index, viewport_main);
                        if extent > 0.0 {
                            state.parallax_shift(*index, viewport_main) / extent
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    };
                    let row = spawn_carousel_item(
                        child,
                        entity,
                        *index,
                        recipe,
                        background,
                        // The first copy holds the tab stop.
                        *index == active_index
                            && desired.iter().position(|row| row == index) == Some(*position),
                        fraction,
                    );
                    spawned_rows.push((*position, row));
                }
                if trailing > 0.0 {
                    spawned_trailing = Some(spawn_carousel_spacer(child, trailing, vertical));
                }
            });
        }
        for (position, row) in spawned_rows.iter().copied() {
            rows[position] = Some(row);
        }

        let mut desired_children: Vec<Entity> = Vec::with_capacity(desired.len() + 2);
        if leading > 0.0
            && let Some(spacer) = spawned_leading
        {
            desired_children.push(spacer);
        }
        desired_children.extend(rows.into_iter().flatten());
        if trailing > 0.0
            && let Some(spacer) = spawned_trailing
        {
            desired_children.push(spacer);
        }
        let mut projected: Vec<Entity> = current_children
            .iter()
            .copied()
            .filter(|child| !despawns.contains(child))
            .collect();
        if leading > 0.0
            && let Some(spacer) = spawned_leading
        {
            projected.push(spacer);
        }
        projected.extend(spawned_rows.iter().map(|(_, row)| *row));
        if trailing > 0.0
            && let Some(spacer) = spawned_trailing
        {
            projected.push(spacer);
        }
        if projected != desired_children {
            commands.entity(entity).replace_children(&desired_children);
        }
        last_windows.insert(entity, desired);
    }
    last_windows.retain(|entity, _| seen.contains(entity));
}

// ---------------------------------------------------------------------------
// WP-27-2/F28: builder setters for the item surface slots. The impl
// lives here (not in `carousel.rs`) to keep that module under the
// LOC limit; the fields it touches are `pub(super)` on the builder.
// ---------------------------------------------------------------------------

impl Md3Carousel {
    /// Sets how many items the lazy window keeps materialized on each
    /// side of the active item (SURF-05; default
    /// [`CAROUSEL_LAZY_WINDOW_RADIUS`] = 2).
    ///
    /// `0` materializes only the active item; values at or above the
    /// item count materialize the whole carousel. Ignored unless
    /// [`Md3Carousel::lazy`] is enabled.
    #[must_use]
    pub const fn cache_extent_items(mut self, cache_extent_items: usize) -> Self {
        self.cache_extent_items = cache_extent_items;
        self
    }

    /// Alias for [`Md3Carousel::cache_extent_items`].
    #[must_use]
    pub const fn with_cache_extent_items(self, cache_extent_items: usize) -> Self {
        self.cache_extent_items(cache_extent_items)
    }

    /// Sets the carousel item corner radius in density-independent pixels.
    ///
    /// Defaults to Flutter's 28 dp (`carousel.dart:345-347,611-620`, see
    /// [`CAROUSEL_ITEM_RADIUS_DP`](crate::components::containment::CAROUSEL_ITEM_RADIUS_DP)).
    #[must_use]
    pub const fn item_radius(mut self, radius_dp: f32) -> Self {
        self.item_radius_dp = radius_dp;
        self.item_radius_explicit = true;
        // WP-27-2/F28: a uniform radius also resets the per-corner
        // shape slot, so the last of `item_radius`/`shape` wins.
        self.item_radii = [radius_dp; 4];
        self.item_shape_explicit = true;
        self
    }

    /// Overrides the carousel item surface role.
    ///
    /// Flutter paints items with `colorScheme.surface`
    /// (`carousel.dart:610-612`), which is also the crate default
    /// (WP-28-1/F28-rest).
    #[must_use]
    pub const fn item_color(mut self, token: SemanticToken) -> Self {
        self.item_token = token;
        self.item_token_explicit = true;
        self
    }

    /// Sets the component-theme overrides (`CarouselThemeData`,
    /// WP-24-5) resolved under the explicit `item_color`/
    /// `item_radius` parameters and over `Md3Theme::carousel_theme`.
    #[must_use]
    pub const fn theme_data(
        mut self,
        theme_data: crate::foundations::component_themes_more::Md3CarouselThemeData,
    ) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the space around each item surface (Flutter
    /// `CarouselView.padding`, `carousel.dart:329-334,652-653`).
    ///
    /// Applied as the surface child's margin inside its extent-sized
    /// slot wrapper (WP-28-1/F38), so the item footprint — and with
    /// it the `extent + gap` pitch — is unchanged by the padding.
    /// Defaults to `EdgeInsets.all(4.0)`; wins over
    /// `Md3CarouselThemeData::padding`.
    #[must_use]
    pub const fn padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.padding = Some(sanitize_padding(padding));
        self
    }

    /// Sets a uniform item padding in dp (see [`Self::padding`]);
    /// non-finite input collapses to `0.0` per edge.
    #[must_use]
    pub const fn padding_dp(mut self, padding_dp: f32) -> Self {
        let padding_dp = finite_or(padding_dp, 0.0);
        self.padding = Some(Md3EdgeInsets::all(padding_dp));
        self
    }

    /// Sets the concrete item fill colour (Flutter
    /// `CarouselView.backgroundColor` `Color` form,
    /// `carousel.dart:336-340,610-618`).
    ///
    /// Paints as a spawn snapshot without the token binding and wins
    /// over [`Self::item_color`] and both theme background slots.
    #[must_use]
    pub const fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Sets the item elevation level (Flutter
    /// `CarouselView.elevation`, `carousel.dart:342-344`): bound
    /// onto every item's `ThemeElevation`. The Flutter default is
    /// `0.0` (flat items).
    #[must_use]
    pub const fn elevation(mut self, level: ElevationLevel) -> Self {
        self.elevation = Some(ThemeElevation::new(level));
        self
    }

    /// Sets the item elevation from a continuous height in dp
    /// (Flutter's `elevation` double); binds through
    /// [`ThemeElevation::at_dp`] like every other surface builder.
    #[must_use]
    pub const fn elevation_dp(mut self, elevation_dp: f32) -> Self {
        self.elevation = Some(ThemeElevation::at_dp(elevation_dp));
        self
    }

    /// Sets the full item shape (Flutter `CarouselView.shape`,
    /// `carousel.dart:346-348`).
    ///
    /// All four corner radii resolve onto every item surface and its
    /// ripple corners. Wins over [`Self::item_radius`] when called
    /// last and over the theme shape either way. The Flutter default
    /// is a uniform `28 dp` rounded rectangle.
    #[must_use]
    pub const fn shape(mut self, shape: ShapeSpec) -> Self {
        self.item_radii = shape.radii();
        self.item_shape_explicit = true;
        self
    }

    /// Alias for [`Self::shape`] using the item-surface name.
    #[must_use]
    pub const fn item_shape(self, shape: ShapeSpec) -> Self {
        self.shape(shape)
    }

    /// Sets a uniform pressed/hovered/focused overlay tint for item
    /// surfaces (Flutter `overlayColor`, `carousel.dart:355-364,
    /// 637-651`).
    ///
    /// The same concrete tint paints in every state over the resting
    /// alphas (`0.10` pressed, `0.08` hovered, `0.10` focused — the
    /// Flutter defaults this builder keeps). For per-state tints use
    /// [`Self::overlay_colors`] or the individual pressed/hovered/
    /// focused setters below.
    #[must_use]
    pub const fn overlay_color(mut self, color: Color) -> Self {
        self.overlay = Md3CarouselItemOverlay::uniform(color);
        self
    }

    /// Sets the per-state item overlay colours (Flutter
    /// `overlayColor` as a `WidgetStateProperty<Color?>`,
    /// `carousel.dart:357-364,619-633`, WP-28-1/F28-rest).
    ///
    /// Each state with a `Some` tint paints that colour while
    /// pressed, hovered, or focused; `None` slots fall back to the
    /// theme's matching slot and finally the `onSurface` token.
    #[must_use]
    pub const fn overlay_colors(mut self, overlay: Md3CarouselItemOverlay) -> Self {
        self.overlay = overlay;
        self
    }

    /// Sets the overlay tint used while an item is pressed (or
    /// dragged); see [`Self::overlay_colors`].
    #[must_use]
    pub const fn pressed_overlay_color(mut self, color: Color) -> Self {
        self.overlay.pressed = Some(color);
        self
    }

    /// Sets the overlay tint used while an item is hovered; see
    /// [`Self::overlay_colors`].
    #[must_use]
    pub const fn hovered_overlay_color(mut self, color: Color) -> Self {
        self.overlay.hovered = Some(color);
        self
    }

    /// Sets the overlay tint used while an item is keyboard-focused;
    /// see [`Self::overlay_colors`].
    #[must_use]
    pub const fn focused_overlay_color(mut self, color: Color) -> Self {
        self.overlay.focused = Some(color);
        self
    }

    /// Sets the backdrop colour painted outside the item shape arcs
    /// by the shape-clip occluders (WP-28-1/F28-rest, the card
    /// `clip_backdrop_color` precedent).
    ///
    /// This is the colour that paints behind the item surfaces.
    /// Defaults to the scheme `surface`; wins over
    /// `Md3CarouselThemeData::clip_backdrop_color`.
    #[must_use]
    pub const fn clip_backdrop_color(mut self, color: Color) -> Self {
        self.clip_backdrop_color = Some(color);
        self
    }

    /// Enables or disables the item ink splash (Flutter `enableSplash`,
    /// default `true`, `carousel.dart:430-438,637-651`).
    ///
    /// `false` spawns gesture-only items (no ripple or state-layer
    /// components) whose taps still page and still report
    /// [`Md3CarouselItemTapped`](crate::core::events::Md3CarouselItemTapped).
    #[must_use]
    pub const fn enable_splash(mut self, enable_splash: bool) -> Self {
        self.enable_splash = enable_splash;
        self
    }

    /// Sets how item content clips to the item shape (Flutter
    /// `itemClipBehavior`, default `Clip.antiAlias`,
    /// `carousel.dart:350-354`).
    #[must_use]
    pub const fn item_clip_behavior(mut self, clip_behavior: Md3CarouselItemClipBehavior) -> Self {
        self.item_clip_behavior = Some(clip_behavior);
        self
    }
}

/// Sanitises item-padding insets: non-finite edges collapse to
/// `0.0` (negative finite edges pass through as an outset margin).
const fn sanitize_padding(padding: Md3EdgeInsets) -> Md3EdgeInsets {
    Md3EdgeInsets::new(
        finite_or(padding.top, 0.0),
        finite_or(padding.right, 0.0),
        finite_or(padding.bottom, 0.0),
        finite_or(padding.left, 0.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::containment::sheets_carousel::Md3CarouselLayout;
    use bevy::math::Vec2;

    fn state_with(count: usize) -> Md3CarouselState {
        let mut state = Md3CarouselState::new(Md3CarouselLayout::MultiBrowse);
        state.item_count = count;
        state.gap_dp = 0.0;
        state
    }

    #[test]
    fn infinite_wraps_index_and_offset_at_both_ends() {
        // Flutter infinite: the item builder wraps `index % itemCount`
        // (`carousel.dart:602-605`) and the scroll extent is unbounded
        // (`:1277-1279`); the crate keeps the offset inside one cycle.
        let mut state = state_with(3).with_infinite(true);
        // extent 40 % of 1000 = 400, pitch 400, cycle 1200.
        assert_eq!(state.wrapped_index(3), 0, "after the last item wraps to 0");
        assert_eq!(state.wrapped_index(4), 1);
        assert_eq!(state.offset_for_index(3, 1_000.0), 0.0);
        assert_eq!(state.offset_for_index(4, 1_000.0), 400.0);

        state.scroll_offset = 1_300.0;
        assert_eq!(
            state.leading_index(1_000.0),
            0,
            "1300 mod 1200 = 100 -> item 0"
        );
        state.scroll_offset = 1_700.0;
        assert_eq!(
            state.leading_index(1_000.0),
            1,
            "1700 mod 1200 = 500 -> item 1"
        );

        state.set_active(5, 1_000.0);
        assert_eq!(state.active_index, 2, "set_active wraps modulo the count");
        assert_eq!(state.scroll_offset, 800.0);

        // Normalizing a negative (before-first) offset wraps to the
        // tail of the cycle instead of clamping to zero.
        state.scroll_offset = -100.0;
        state.clamp_scroll(1_000.0);
        assert_eq!(state.scroll_offset, 1_100.0);
        assert_eq!(state.leading_index(1_000.0), 2);
    }

    #[test]
    fn non_infinite_clamps_instead_of_wrapping() {
        let mut state = state_with(3);
        state.set_active(99, 1_000.0);
        assert_eq!(state.active_index, 2);
        assert_eq!(state.wrapped_index(99), 2);
        state.scroll_offset = 1_700.0;
        assert_eq!(state.leading_index(1_000.0), 2, "clamped to the last item");
    }

    #[test]
    fn shrink_compresses_leading_and_entering_items() {
        // Flutter fixed-extent shrink (`carousel.dart:851-864`): the
        // first visible item loses extent as it scrolls off-screen
        // (floored at shrinkExtent) and the entering item grows back.
        let mut state = state_with(5).with_shrink_extent(100.0);
        // extent 400, pitch 400, viewport 1000 -> 3 visible slots.
        state.scroll_offset = 0.0;
        assert_eq!(state.shrunk_item_extent_at(0, 1_000.0), 400.0, "progress 0");
        assert_eq!(
            state.shrunk_item_extent_at(3, 1_000.0),
            100.0,
            "entering at floor"
        );

        state.scroll_offset = 200.0;
        assert_eq!(
            state.shrunk_item_extent_at(0, 1_000.0),
            200.0,
            "progress 0.5"
        );
        assert_eq!(
            state.shrunk_item_extent_at(3, 1_000.0),
            250.0,
            "entering halfway grown"
        );
        assert_eq!(
            state.shrunk_item_extent_at(1, 1_000.0),
            400.0,
            "middle items keep their base extent"
        );

        state.scroll_offset = 380.0;
        assert_eq!(
            state.shrunk_item_extent_at(0, 1_000.0),
            100.0,
            "floored at shrinkExtent (Flutter `carousel.dart:853`)"
        );

        // shrinkExtent 0 (the Flutter default, `carousel.dart:143`)
        // disables compression entirely.
        let plain = state_with(5);
        let mut scrolled = plain;
        scrolled.scroll_offset = 200.0;
        assert_eq!(scrolled.shrunk_item_extent_at(0, 1_000.0), 400.0);
    }

    #[test]
    fn lazy_window_clamps_and_wraps() {
        assert_eq!(carousel_lazy_window(10, 5, false), vec![3, 4, 5, 6, 7]);
        assert_eq!(carousel_lazy_window(10, 0, false), vec![0, 1, 2]);
        assert_eq!(carousel_lazy_window(10, 9, false), vec![7, 8, 9]);
        assert_eq!(carousel_lazy_window(0, 0, false), Vec::<usize>::new());
        // Infinite wraps the window around both ends and sorts it.
        assert_eq!(carousel_lazy_window(10, 0, true), vec![0, 1, 2, 8, 9]);
        assert_eq!(carousel_lazy_window(10, 9, true), vec![0, 1, 7, 8, 9]);
        assert_eq!(carousel_lazy_window(3, 1, true), vec![0, 1, 2]);
    }

    #[test]
    fn lazy_window_uses_configured_cache_extent_items() {
        // SURF-05: per-builder cache_extent_items overrides ±2.
        assert_eq!(carousel_lazy_window_with_radius(10, 5, false, 0), vec![5]);
        assert_eq!(
            carousel_lazy_window_with_radius(10, 5, false, 4),
            vec![1, 2, 3, 4, 5, 6, 7, 8, 9]
        );
        assert_eq!(
            carousel_lazy_window_with_radius(10, 0, false, 3),
            vec![0, 1, 2, 3]
        );
        // Infinite wraps the widened window modulo the count.
        assert_eq!(
            carousel_lazy_window_with_radius(5, 0, true, 3),
            vec![0, 1, 2, 3, 4]
        );
        // Radius at or above count materializes every item once.
        assert_eq!(
            carousel_lazy_window_with_radius(4, 2, false, 99),
            vec![0, 1, 2, 3]
        );
    }

    #[test]
    fn overlay_uniform_per_state_and_theme_slots_resolve() {
        // WP-28-1/F28-rest: Flutter's `overlayColor` resolves per
        // widget state (`carousel.dart:619-633`); the uniform form
        // paints one tint everywhere, per-state slots override
        // their own state, and builder-over-theme fills per slot.
        let uniform = Color::srgb(0.1, 0.2, 0.3);
        let pressed = Color::srgb(0.9, 0.1, 0.1);
        let hovered = Color::srgb(0.1, 0.9, 0.1);
        let focused = Color::srgb(0.1, 0.1, 0.9);

        let all = Md3CarouselItemOverlay::uniform(uniform);
        assert_eq!(all.pressed, Some(uniform));
        assert_eq!(all.hovered, Some(uniform));
        assert_eq!(all.focused, Some(uniform));

        let themed = Md3CarouselItemOverlay::from_theme_slots(
            Some(uniform),
            Some(pressed),
            None,
            Some(focused),
        );
        assert_eq!(themed.pressed, Some(pressed), "per-state theme slot wins");
        assert_eq!(themed.hovered, Some(uniform), "uniform fills its state");
        assert_eq!(themed.focused, Some(focused));

        let widget = Md3CarouselItemOverlay::new().with_hovered(hovered);
        let merged = widget.filled_from(themed);
        assert_eq!(merged.hovered, Some(hovered), "builder slot wins per state");
        assert_eq!(merged.pressed, Some(pressed), "theme fills the rest");
        assert_eq!(merged.focused, Some(focused));

        let direct = Md3CarouselItemOverlay::per_state(Some(pressed), None, Some(focused));
        assert_eq!(direct.hovered, None, "unset slots stay unset");
        let pressed_only = Md3CarouselItemOverlay::new().with_pressed(pressed);
        assert_eq!(pressed_only.pressed, Some(pressed));
    }

    #[test]
    fn main_vec_projects_onto_the_scroll_axis() {
        let horizontal = state_with(3);
        assert_eq!(horizontal.main_vec(42.0), Vec2::new(42.0, 0.0));
        assert_eq!(horizontal.main_extent_of(Vec2::new(300.0, 700.0)), 300.0);

        let vertical = state_with(3).with_axis(bevy_ui_foundation::ScrollAxis::Vertical);
        assert!(vertical.is_vertical());
        assert_eq!(vertical.main_vec(42.0), Vec2::new(0.0, 42.0));
        assert_eq!(vertical.main_extent_of(Vec2::new(300.0, 700.0)), 700.0);
    }
}
