//! List container builder and spawn.

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::math::Vec2;
use bevy::ui::{
    BackgroundColor, FlexDirection, Node, Overflow, RelativeCursorPosition, ScrollPosition, Val,
};
use bevy_ui_foundation::{ScrollAxis, ScrollViewState};

use super::super::lists_virtual::{
    Md3VirtualListRecipe, spawn_generated_item, spawn_virtual_window_children, virtual_window,
};
use super::super::{Md3Divider, Md3DividerOrientation, size_mode_to_val};
use super::spec::{
    Md3ListItemKind, Md3ListItemLines, Md3ListItemSpec, Md3ListItemStyle, Md3ListState,
    Md3ListTitleAlignment, Md3VisualDensity,
};
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::layout::{
    Md3Direction, Md3LayoutSpec, Md3Overflow, Md3ScrollViewport, Md3SizeMode, Md3VirtualListState,
};
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use crate::usize_to_f32;

/// Builder for a Material Design 3 list container.
#[derive(Debug, Clone, PartialEq)]
pub struct Md3List {
    item_spec: Md3ListItemSpec,
    item_count: usize,
    virtual_state: Option<Md3VirtualListState>,
    viewport_height_dp: f32,
    scroll_offset_dp: f32,
    selected_index: Option<usize>,
    gap_dp: f32,
    width: Md3SizeMode,
    dense: bool,
    divide_tiles: bool,
    divider: Md3Divider,
}

impl Md3List {
    /// Creates an empty baseline standard list with a 600 dp viewport.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            item_spec: Md3ListItemSpec::baseline(Md3ListItemLines::OneLine),
            item_count: 0,
            virtual_state: None,
            viewport_height_dp: 600.0,
            scroll_offset_dp: 0.0,
            selected_index: None,
            gap_dp: 0.0,
            width: Md3SizeMode::Percent(100.0),
            dense: false,
            divide_tiles: false,
            divider: Md3Divider::new(),
        }
    }

    /// Replaces the item specification used for generated items.
    #[must_use]
    pub const fn item_spec(mut self, spec: Md3ListItemSpec) -> Self {
        self.item_spec = spec;
        self
    }

    /// Selects the baseline or expressive list generation.
    #[must_use]
    pub const fn style(mut self, style: Md3ListItemStyle) -> Self {
        self.item_spec.style = style;
        self
    }

    /// Selects the standard or segmented list grouping.
    #[must_use]
    pub const fn kind(mut self, kind: Md3ListItemKind) -> Self {
        self.item_spec.kind = kind;
        self
    }

    /// Selects the item height tier.
    #[must_use]
    pub const fn lines(mut self, lines: Md3ListItemLines) -> Self {
        self.item_spec.lines = lines;
        self
    }

    /// Selects the visual density preset for generated items (Flutter
    /// `visualDensity`, `list_tile.dart:513`).
    #[must_use]
    pub const fn visual_density(mut self, visual_density: Md3VisualDensity) -> Self {
        self.item_spec.visual_density = visual_density;
        self
    }

    /// Sets the title alignment for generated items' slots (Flutter
    /// `titleAlignment`, `list_tile.dart:764`).
    #[must_use]
    pub const fn title_alignment(mut self, title_alignment: Md3ListTitleAlignment) -> Self {
        self.item_spec.title_alignment = title_alignment;
        self
    }

    /// Sets an explicit minimum tile height in dp for generated items
    /// (Flutter `minTileHeight`, `list_tile.dart:750`).
    #[must_use]
    pub const fn min_tile_height(mut self, min_tile_height: f32) -> Self {
        self.item_spec.min_tile_height = Some(min_tile_height);
        self
    }

    /// Materializes `count` logical items.
    ///
    /// This is intended for short lists. Long lists should use
    /// [`Self::virtualized`] instead. Generated items carry the headline
    /// `Item {index}`; hosts that need custom item content spawn their own
    /// [`Md3ListItem`](super::item::Md3ListItem) children under a plain
    /// parent instead of generating items through this builder.
    #[must_use]
    pub const fn items(mut self, count: usize) -> Self {
        self.item_count = count;
        self.virtual_state = None;
        self
    }

    /// Enables windowed virtualization for `total` logical items.
    ///
    /// `item_height_dp` should match the configured item height tier, for
    /// example [`ONE_LINE_HEIGHT_DP`](super::spec::ONE_LINE_HEIGHT_DP) for
    /// [`Md3ListItemLines::OneLine`].
    #[must_use]
    pub const fn virtualized(mut self, total: usize, item_height_dp: f32, overscan: usize) -> Self {
        self.item_count = total;
        self.virtual_state = Some(Md3VirtualListState::new(total, item_height_dp, overscan));
        self
    }

    /// Enables windowed virtualization deriving the overscan from a
    /// pixel cache extent (WP-13/SCROLL-17, mirroring the foundation
    /// `VirtualListState`).
    ///
    /// `cache_extent_px` is Flutter's `cacheExtent` in logical pixels
    /// (`rendering/viewport.dart:294-303`), or `None` for the
    /// `0.8 × viewport` / `250 px` resolution. The item overscan is then
    /// `ceil(cache / pitch)` instead of a hard-passed item count.
    #[must_use]
    pub const fn virtualized_cached(
        mut self,
        total: usize,
        item_height_dp: f32,
        cache_extent_px: Option<f32>,
    ) -> Self {
        self.item_count = total;
        self.virtual_state = Some(Md3VirtualListState::new_with_cache_extent(
            total,
            item_height_dp,
            cache_extent_px,
        ));
        self
    }

    /// Uses an explicitly configured virtual list state.
    #[must_use]
    pub const fn virtual_state(mut self, state: Md3VirtualListState) -> Self {
        self.item_count = state.total_items;
        self.virtual_state = Some(state);
        self
    }

    /// Sets the height of the scroll viewport in density-independent pixels.
    #[must_use]
    pub const fn viewport_height(mut self, viewport_height_dp: f32) -> Self {
        self.viewport_height_dp = viewport_height_dp;
        self
    }

    /// Sets the initial vertical scroll offset in density-independent pixels.
    #[must_use]
    pub const fn scroll_offset(mut self, scroll_offset_dp: f32) -> Self {
        self.scroll_offset_dp = scroll_offset_dp;
        self
    }

    /// Marks the item at `index` as selected.
    #[must_use]
    pub const fn selected_index(mut self, index: usize) -> Self {
        self.selected_index = Some(index);
        self
    }

    /// Sets the gap between items in density-independent pixels.
    #[must_use]
    pub const fn gap(mut self, gap_dp: f32) -> Self {
        self.gap_dp = gap_dp;
        self
    }

    /// Sets the list width request.
    #[must_use]
    pub const fn width(mut self, width: Md3SizeMode) -> Self {
        self.width = width;
        self
    }

    /// Uses Flutter's dense height tier for generated items.
    #[must_use]
    pub const fn dense(mut self, dense: bool) -> Self {
        self.dense = dense;
        self
    }

    /// Inserts a divider between generated items (Flutter's
    /// `ListTile.divideTiles` helper, `list_tile.dart:782-805`).
    ///
    /// The divider spawns only between items — never before the first or
    /// after the last — and a list of zero or one item gets none, exactly
    /// like the helper returning its input unchanged.
    ///
    /// Flutter paints the line as a bottom border inside each tile; this
    /// crate instead spawns the configured [`Md3Divider`] as its own row
    /// between items (plan WP-5), so the divider's extent and the extra
    /// flex gap around it count toward the list's scroll extent.
    ///
    /// Only the materialized (non-virtualized) spawn path honours the
    /// flag: virtualized windows have a fixed pitch and ignore it.
    #[must_use]
    pub const fn divide_tiles(mut self, divide_tiles: bool) -> Self {
        self.divide_tiles = divide_tiles;
        self
    }

    /// Sets the divider spawned between items when
    /// [`Self::divide_tiles`] is enabled.
    ///
    /// The divider is always laid out horizontally; its leading/trailing
    /// insets follow the divider's own directional resolution, so RTL
    /// themes mirror the insets to the physical right/left edges.
    #[must_use]
    pub const fn divider(mut self, divider: Md3Divider) -> Self {
        self.divider = divider;
        self
    }

    /// Overrides the between-items divider with an explicit colour
    /// (Flutter `divideTiles(color: ...)`, `list_tile.dart:785`).
    ///
    /// Equivalent to [`Self::divider`] with
    /// [`Md3Divider::with_color`]; later [`Self::divider`] calls replace it.
    #[must_use]
    pub const fn divider_color(mut self, color: Color) -> Self {
        self.divider = self.divider.with_color(color);
        self
    }

    /// Spawns the list and its windowed or complete set of item children.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            item_spec,
            item_count,
            mut virtual_state,
            viewport_height_dp,
            scroll_offset_dp,
            selected_index,
            gap_dp,
            width,
            dense,
            divide_tiles,
            divider,
        } = self;

        let scheme = theme.color_scheme();
        let viewport_height_dp = viewport_height_dp.max(0.0);
        let scroll_offset_dp = scroll_offset_dp.max(0.0);
        let gap_dp = gap_dp.max(0.0);
        // The pitch follows the spec's target height (density/minimum
        // aware) so generated items and the logical scroll extent agree.
        let item_height_dp = item_spec.target_height_dp(dense).max(0.0);
        // The pitch includes the inter-item gap, so windowed spacers keep the
        // logical scroll extent and the visible items' positions in sync with
        // the flex layout (`row_gap`) instead of drifting by one gap per item.
        let pitch_dp = item_height_dp + gap_dp;
        let total_items = virtual_state
            .as_ref()
            .map_or(item_count, |state| state.total_items);
        // Between-item dividers are extra column children on the
        // materialized path: each adds its extent plus one more `row_gap`
        // adjacency (item→divider and divider→item replace the single
        // item→item gap). Virtualized windows keep their fixed pitch and
        // ignore `divide_tiles` (see [`Self::divide_tiles`]).
        let divider_count = if divide_tiles && virtual_state.is_none() && total_items > 1 {
            total_items - 1
        } else {
            0
        };
        let divider_extent_dp = if divider_count > 0 {
            divider.resolved_extent_dp()
        } else {
            0.0
        };
        let content_height_dp = if total_items == 0 {
            0.0
        } else {
            (usize_to_f32(total_items - 1))
                .mul_add(gap_dp, usize_to_f32(total_items) * item_height_dp)
                + usize_to_f32(divider_count).mul_add(divider_extent_dp + gap_dp, 0.0)
        };

        // WP-2/A-01 + WP-13/SCROLL-17: the list scrolls through the
        // foundation bundle (`ScrollViewState` + `ScrollPosition` +
        // Material `ScrollConfig` + drag observers below), never the
        // stock `ScrollArea` wheel path the spec apply used to insert.
        // The extents are the builder's logical ones (the virtual
        // window's spacers keep the laid-out content extent equal to
        // them), so auto-measure stays off, exactly like the carousel.
        // The viewport's `bounce` opt-in (false for lists) translates
        // into the config physics at spawn via `md3_scroll_config`.
        let bounce = false;
        let scroll_config = crate::md3_scroll_config(bounce);
        let mut scroll_view = ScrollViewState::default();
        scroll_view.axis = ScrollAxis::Vertical;
        scroll_view.offset = Vec2::new(0.0, scroll_offset_dp);
        scroll_view.content_extent = Vec2::new(0.0, content_height_dp);
        scroll_view.viewport_extent = Vec2::new(0.0, viewport_height_dp);
        scroll_view.auto_measure = false;
        scroll_view.apply_effective_physics(&scroll_config.effective_physics());

        let visible_window = virtual_state.as_mut().map(|state| {
            state.visible_range = virtual_window(
                state.total_items,
                pitch_dp,
                scroll_offset_dp,
                viewport_height_dp,
                // WP-13: explicit overscan wins; otherwise it derives
                // from the pixel cache extent (foundation formula).
                state.effective_overscan(viewport_height_dp, pitch_dp),
            );
            state.visible_range.clone()
        });

        let mut entity = parent.spawn((
            ThemeBackgroundColor::new(SemanticToken::Surface),
            BackgroundColor(scheme.color(SemanticToken::Surface)),
            Md3ListState { selected_index },
            Md3LayoutSpec {
                width,
                height: Md3SizeMode::Fixed(viewport_height_dp),
                direction: Md3Direction::Column,
                gap_dp,
                overflow: Md3Overflow::ScrollY,
                ..Md3LayoutSpec::default()
            },
            Node {
                width: size_mode_to_val(width),
                height: Val::Px(viewport_height_dp),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(gap_dp),
                overflow: Overflow::scroll_y(),
                ..Node::default()
            },
            Md3A11yMeta::new(Md3A11yRole::List)
                .with_label(md3_builtin_label(&theme.locale, Md3BuiltInLabel::List)),
            Md3ScrollViewport {
                offset: Vec2::new(0.0, scroll_offset_dp),
                content_size: Vec2::new(0.0, content_height_dp),
                viewport_size: Vec2::new(0.0, viewport_height_dp),
                bounce,
            },
            ScrollPosition(Vec2::new(0.0, scroll_offset_dp)),
            scroll_view,
            scroll_config,
            RelativeCursorPosition::default(),
        ));
        // WP-13/SCROLL-17: pointer drags (with fling gating and
        // notifications) run through the foundation observers, exactly
        // like a builder-spawned `ScrollView` root.
        let list_root = entity.id();
        bevy_ui_foundation::register_scroll_drag_observers(entity.commands_mut(), list_root);

        if let Some(state) = virtual_state {
            entity.insert((
                state,
                Md3VirtualListRecipe {
                    item_spec,
                    dense,
                    gap_dp,
                    pitch_dp,
                    viewport_height_dp,
                },
            ));
        }

        entity.with_children(|child| {
            if let Some(window) = visible_window {
                spawn_virtual_window_children(
                    child,
                    theme,
                    item_spec,
                    dense,
                    selected_index,
                    window,
                    total_items,
                    pitch_dp,
                    gap_dp,
                );
            } else {
                for index in 0..item_count {
                    spawn_generated_item(
                        child,
                        theme,
                        item_spec,
                        index,
                        selected_index == Some(index),
                        dense,
                    );
                    // `divideTiles` wraps every tile but the last
                    // (`list_tile.dart:804`): the divider lands strictly
                    // between items, never after the final one.
                    if divide_tiles && index + 1 < item_count {
                        let _ = divider
                            .orientation(Md3DividerOrientation::Horizontal)
                            .spawn(child, theme);
                    }
                }
            }
        });

        // WP-24-9/SCROLL-02: the Material overscroll glow (scheme
        // secondary) paints on the list root from the foundation
        // overscroll emissions, spawned last like other overlays;
        // windowed reconciliations that despawn the edge nodes are
        // healed by the paint sync.
        bevy_ui_foundation::scroll::spawn_overscroll_indicator(
            entity.commands_mut(),
            list_root,
            ScrollAxis::Vertical,
            crate::material_overscroll_indicator(theme),
        );

        entity.id()
    }
}

impl Default for Md3List {
    fn default() -> Self {
        Self::new()
    }
}
