//! `Axis`, `Wrap`, and `Grid`.

use super::flex::{CrossAxisAlignment, MainAxisAlignment, TextDirection, VerticalDirection};
use super::non_negative_or;
use super::runtime_direction::WrapDirectionNode;
use super::runtime_grid::GridNode;
use super::runtime_wrap::WrapNode;
use crate::core::{
    AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle, resolve_spawn_direction,
};
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ui::{
    AlignItems, Display, FlexDirection, FlexWrap, JustifyContent, Node, Overflow,
    RepeatedGridTrack, Val,
};

/// Main-axis direction of a [`Wrap`], mirroring Flutter's `Axis`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Axis {
    /// Children flow horizontally and wrap into vertical runs (Flutter's default).
    #[default]
    Horizontal,
    /// Children flow vertically and wrap into horizontal runs.
    Vertical,
}

/// Cross-axis alignment of children within a [`Wrap`] run.
///
/// Mirrors Flutter's `WrapCrossAlignment`, where only `start`, `end`, and
/// `center` exist; Bevy's stretch/baseline stay available through the
/// documented [`Wrap::cross_alignment`] extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum WrapCrossAlignment {
    /// Align children to the start of the cross axis.
    #[default]
    Start,
    /// Align children to the end of the cross axis.
    End,
    /// Center children on the cross axis.
    Center,
}

impl WrapCrossAlignment {
    /// Converts this Flutter alignment into a Bevy [`AlignItems`] value.
    #[must_use]
    pub const fn align_items(self) -> AlignItems {
        match self {
            Self::Start => AlignItems::FlexStart,
            Self::End => AlignItems::FlexEnd,
            Self::Center => AlignItems::Center,
        }
    }
}

/// Wrapping flex container, equivalent to Flutter's `Wrap`.
///
/// Flutter defaults: horizontal direction, children and runs aligned to the
/// start, `spacing`/`runSpacing` of `0`. Spacing is the gap between children on
/// the main axis and run spacing the gap between runs on the cross axis, so the
/// Bevy row/column gaps swap when [`Self::direction`] changes.
///
/// [`Self::text_direction`] and [`Self::vertical_direction`] resolve at
/// spawn exactly like Flutter's `_areAxesFlipped`
/// (`rendering/wrap.dart:594`).
///
/// On either axis, a flipped main axis (RTL for a horizontal wrap, `up`
/// for a vertical one) reverses the flex direction
/// (`RowReverse`/`ColumnReverse`), and a flipped cross axis (`up`
/// horizontal, RTL vertical) selects [`FlexWrap::WrapReverse`].
///
/// Taffy's wrap-reverse flips the cross-start itself — run order,
/// run-alignment distribution, and within-run cross alignment all follow
/// — so no additional alignment mirroring is applied (mirroring would
/// double-flip the cross axis). A later change of an ancestor
/// [`UiDirectionality`](crate::display::UiDirectionality) re-runs the
/// same flip mapping through
/// [`sync_layout_direction_system`](super::sync_layout_direction_system).
pub struct Wrap {
    style: UiStyle,
    run_alignment: MainAxisAlignment,
    direction: Axis,
    text_direction: Option<TextDirection>,
    vertical_direction: VerticalDirection,
    spacing: f32,
    run_spacing: f32,
    children: Vec<AnyUiElement>,
}

impl Wrap {
    /// Creates an empty wrapping row.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle {
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::FlexStart,
                justify_content: JustifyContent::FlexStart,
                ..UiStyle::default()
            },
            run_alignment: MainAxisAlignment::Start,
            direction: Axis::Horizontal,
            text_direction: None,
            vertical_direction: VerticalDirection::Down,
            spacing: 0.0,
            run_spacing: 0.0,
            children: Vec::new(),
        }
    }

    /// Sets the main axis, mirroring `Wrap.direction`.
    #[must_use]
    #[allow(
        clippy::same_name_method,
        reason = "pre-existing inherent axis setter (Flutter Wrap.direction); it shadows the Styled inline-direction setter by design"
    )]
    pub const fn direction(mut self, direction: Axis) -> Self {
        self.direction = direction;
        self.style.flex_direction = match direction {
            Axis::Horizontal => FlexDirection::Row,
            Axis::Vertical => FlexDirection::Column,
        };
        self.apply_spacing();
        self
    }

    /// Sets the text direction, mirroring `Wrap.textDirection`. Resolved at
    /// spawn together with [`Self::vertical_direction`], so builder order
    /// does not matter: RTL flips a horizontal wrap's main axis and a
    /// vertical wrap's cross (run) axis. An explicit direction always wins
    /// over an ambient [`Directionality`](super::Directionality); without
    /// either the spawn resolves the ambient direction, then LTR (Flutter's
    /// default when unset).
    #[must_use]
    pub const fn text_direction(mut self, direction: TextDirection) -> Self {
        self.text_direction = Some(direction);
        self
    }

    /// Sets the vertical direction, mirroring `Wrap.verticalDirection`
    /// (Flutter's default is `down`). Resolved at spawn together with
    /// [`Self::text_direction`]: `up` flips a vertical wrap's main axis
    /// and a horizontal wrap's cross (run) axis.
    #[must_use]
    pub const fn vertical_direction(mut self, direction: VerticalDirection) -> Self {
        self.vertical_direction = direction;
        self
    }

    /// Sets the cross-axis distribution of runs, mirroring `Wrap.runAlignment`.
    #[must_use]
    pub const fn run_alignment(mut self, alignment: MainAxisAlignment) -> Self {
        self.run_alignment = alignment;
        self
    }

    /// Sets the gap between children within a run in logical pixels.
    #[must_use]
    pub const fn spacing(mut self, px: f32) -> Self {
        self.spacing = non_negative_or(px, 0.0);
        self.apply_spacing();
        self
    }

    /// Sets the gap between runs in logical pixels.
    #[must_use]
    pub const fn run_spacing(mut self, px: f32) -> Self {
        self.run_spacing = non_negative_or(px, 0.0);
        self.apply_spacing();
        self
    }

    /// Writes the main-axis spacing into the matching flex gap.
    const fn apply_spacing(&mut self) {
        let main = Val::Px(self.spacing);
        let cross = Val::Px(self.run_spacing);
        match self.direction {
            Axis::Horizontal => {
                self.style.column_gap = main;
                self.style.row_gap = cross;
            }
            Axis::Vertical => {
                self.style.row_gap = main;
                self.style.column_gap = cross;
            }
        }
    }

    /// Sets the main-axis distribution of children within each run.
    #[must_use]
    pub const fn alignment(mut self, alignment: MainAxisAlignment) -> Self {
        self.style.justify_content = alignment.justify_content();
        self
    }

    /// Sets the cross-axis alignment of children within each run.
    ///
    /// This is the Bevy-side extension of Flutter's `Wrap`: besides the
    /// [`WrapCrossAlignment`] values it also accepts stretch and baseline.
    /// When both this setter and [`Self::wrap_cross_alignment`] are used,
    /// the later call wins.
    #[must_use]
    pub const fn cross_alignment(mut self, alignment: CrossAxisAlignment) -> Self {
        self.style.align_items = alignment.align_items();
        self
    }

    /// Sets the cross-axis alignment of children within each run, mirroring
    /// Flutter's `Wrap.crossAxisAlignment` (`start`/`end`/`center` only).
    /// When both this setter and [`Self::cross_alignment`] are used, the
    /// later call wins.
    #[must_use]
    pub const fn wrap_cross_alignment(mut self, alignment: WrapCrossAlignment) -> Self {
        self.style.align_items = alignment.align_items();
        self
    }

    /// Enables or disables clipping of overflowing children to the wrap
    /// bounds, mirroring Flutter's `Wrap.clipBehavior` (default: visible).
    #[must_use]
    pub const fn clip(mut self, clip: bool) -> Self {
        self.style.overflow = if clip {
            Overflow::clip()
        } else {
            Overflow::DEFAULT
        };
        self
    }
}

impl Default for Wrap {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Wrap {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Wrap {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

/// Resolves a [`Wrap`]'s text/vertical directions into Bevy flex values,
/// mirroring Flutter's `_areAxesFlipped` (`rendering/wrap.dart:594`): the
/// main axis flips for RTL (horizontal) / `up` (vertical), the cross axis
/// for `up` (horizontal) / RTL (vertical). A flipped main axis reverses the
/// flex direction; a flipped cross axis selects [`FlexWrap::WrapReverse`]
/// (which Taffy applies to run order, run distribution, and within-run
/// cross alignment alike), leaving a `nowrap` style untouched.
pub(super) fn wrap_flipped_directions(
    flex_direction: FlexDirection,
    flex_wrap: FlexWrap,
    text_direction: TextDirection,
    vertical_direction: VerticalDirection,
) -> (FlexDirection, FlexWrap) {
    let horizontal = matches!(
        flex_direction,
        FlexDirection::Row | FlexDirection::RowReverse
    );
    let flip_main = (horizontal && text_direction == TextDirection::Rtl)
        || (!horizontal && vertical_direction == VerticalDirection::Up);
    let flip_cross = (horizontal && vertical_direction == VerticalDirection::Up)
        || (!horizontal && text_direction == TextDirection::Rtl);
    let flex_direction = if flip_main {
        match flex_direction {
            FlexDirection::Row => FlexDirection::RowReverse,
            FlexDirection::RowReverse => FlexDirection::Row,
            FlexDirection::Column => FlexDirection::ColumnReverse,
            FlexDirection::ColumnReverse => FlexDirection::Column,
        }
    } else {
        flex_direction
    };
    let flex_wrap = if flip_cross && flex_wrap == FlexWrap::Wrap {
        FlexWrap::WrapReverse
    } else {
        flex_wrap
    };
    (flex_direction, flex_wrap)
}

impl IntoUiElement for Wrap {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            run_alignment,
            text_direction,
            vertical_direction,
            children,
            ..
        } = self;
        let base_flex_direction = style.flex_direction;
        let base_flex_wrap = style.flex_wrap;
        let spawn_direction = resolve_spawn_direction(text_direction);
        let (flex_direction, flex_wrap) = wrap_flipped_directions(
            base_flex_direction,
            base_flex_wrap,
            spawn_direction,
            vertical_direction,
        );
        style.flex_direction = flex_direction;
        style.flex_wrap = flex_wrap;
        style.align_content = run_alignment.align_content();
        let root = style.spawn_node_entity(commands, parent);
        // The runtime marker (WP-11/C30): `sync_wrap_runtime_system`
        // stamps the definite incoming interval onto the wrap's
        // native `min_*`/`max_*` bounds and records its own stamps
        // here; the `auto` extents are never rewritten (WP-22-4/F-07).
        commands.entity(root).insert((
            WrapNode::default(),
            WrapDirectionNode::new(
                text_direction,
                spawn_direction,
                base_flex_direction,
                base_flex_wrap,
                vertical_direction,
            ),
        ));
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// CSS grid container with a fixed number of equal-width columns.
///
/// Equivalent to a Flutter `GridView` with a fixed `crossAxisCount`.
/// Configure spacing with [`Styled::gap`] or the axis-specific
/// [`Self::main_axis_spacing`]/[`Self::cross_axis_spacing`] builders.
///
/// The delegate parameters from Flutter's grid delegates are available:
/// [`Self::child_aspect_ratio`] stamps the ratio onto auto children at
/// spawn, [`Self::main_axis_extent`] fixes the row height, and
/// [`Self::max_cross_axis_extent`] lets `sync_grid_runtime_system`
/// derive the column count from the measured width (one frame of lag,
/// like the other runtime systems).
///
/// Following `SliverGridDelegateWithFixedCrossAxisCount`
/// (`rendering/sliver_grid.dart:353-357`), the child aspect ratio
/// defaults to `1.0`: children without a height of their own spawn as
/// square tiles (unless [`Self::main_axis_extent`] is set, which takes
/// precedence over the ratio in Flutter's tile math,
/// `mainAxisExtent ?? cross / ratio`).
///
/// There is deliberately no lazy building, scrolling, or cache — this
/// stays an eager CSS grid; large lazy grids belong in
/// [`crate::scroll::LazyGrid`] (LAYOUT-02, the `CustomScrollView` +
/// sliver-grid adapter) or [`crate::VirtualGridView`] for fixed-extent
/// grids.
pub struct Grid {
    style: UiStyle,
    columns: u16,
    child_aspect_ratio: Option<f32>,
    main_axis_extent: Option<f32>,
    max_cross_axis_extent: Option<f32>,
    children: Vec<AnyUiElement>,
}

impl Grid {
    /// Creates a grid with `columns` equal-width flexible columns.
    ///
    /// A column count of `0` is clamped to `1` (asserted in debug builds,
    /// like Flutter's `crossAxisCount > 0`).
    #[must_use]
    pub fn new(columns: u16) -> Self {
        debug_assert!(columns > 0, "Grid columns must be > 0, got {columns}");
        Self {
            style: UiStyle::default(),
            columns: columns.max(1),
            child_aspect_ratio: None,
            main_axis_extent: None,
            max_cross_axis_extent: None,
            children: Vec::new(),
        }
    }

    /// Sets the width/height ratio stamped onto each child root at
    /// spawn when the child carries no ratio of its own, mirroring
    /// `SliverGridDelegate`'s `childAspectRatio`.
    ///
    /// Flutter's default is `1.0` (`rendering/sliver_grid.dart:353`):
    /// without this setter — and without [`Self::main_axis_extent`],
    /// which takes precedence over the ratio — children spawn with the
    /// `1.0` stamp, so an auto-height child becomes a square tile.
    ///
    /// An *explicit* ratio additionally makes the runtime system write
    /// tight pixel row tracks (tile height = tile width / ratio) and
    /// tighten each child's height to its tile.
    ///
    /// Non-finite/non-positive ratios are dropped (asserted in debug
    /// builds), leaving the `1.0` default; there is no opt-out setter —
    /// hosts that need content-height rows set explicit child heights or
    /// a [`Self::main_axis_extent`].
    #[must_use]
    pub fn child_aspect_ratio(mut self, ratio: f32) -> Self {
        debug_assert!(
            ratio.is_finite() && ratio > 0.0,
            "Grid child_aspect_ratio must be finite and positive, got {ratio}"
        );
        self.child_aspect_ratio = (ratio.is_finite() && ratio > 0.0).then_some(ratio);
        self
    }

    /// Fixes the row height in logical pixels (`mainAxisExtent`):
    /// rows spawn as fixed pixel tracks sized for the current child
    /// count, and the runtime system re-derives them when the column
    /// count changes. Non-finite/negative extents are dropped
    /// (asserted in debug builds).
    #[must_use]
    pub fn main_axis_extent(mut self, extent: f32) -> Self {
        debug_assert!(
            extent.is_finite() && extent >= 0.0,
            "Grid main_axis_extent must be finite and >= 0, got {extent}"
        );
        self.main_axis_extent = extent.is_finite().then(|| non_negative_or(extent, 0.0));
        self
    }

    /// Caps the tile width in logical pixels
    /// (`maxCrossAxisExtent`): `sync_grid_runtime_system` derives the
    /// column count from the measured content width as
    /// `max(1, ceil(width / (extent + spacing)))`
    /// (`rendering/sliver_grid.dart:504-508`, so every tile stays at
    /// most `extent` wide), so the fixed count from [`Self::new`] is only
    /// the pre-measurement fallback.
    ///
    /// Non-finite/non-positive extents are dropped (asserted in debug
    /// builds).
    #[must_use]
    pub fn max_cross_axis_extent(mut self, extent: f32) -> Self {
        debug_assert!(
            extent.is_finite() && extent > 0.0,
            "Grid max_cross_axis_extent must be finite and positive, got {extent}"
        );
        self.max_cross_axis_extent = (extent.is_finite() && extent > 0.0).then_some(extent);
        self
    }

    /// Sets the gap between rows in logical pixels, mirroring the
    /// delegate's `mainAxisSpacing` (`rendering/sliver_grid.dart:351`):
    /// the main axis of a vertical grid is vertical, so this writes
    /// `row_gap`.
    ///
    /// Non-finite/negative values become `0` (asserted in debug builds).
    /// When both this setter and [`Styled::gap`] are used, the later call
    /// wins on the axis it writes.
    #[must_use]
    pub fn main_axis_spacing(mut self, px: f32) -> Self {
        debug_assert!(
            px.is_finite() && px >= 0.0,
            "Grid main_axis_spacing must be finite and >= 0, got {px}"
        );
        self.style.row_gap = Val::Px(non_negative_or(px, 0.0));
        self
    }

    /// Sets the gap between columns in logical pixels, mirroring the
    /// delegate's `crossAxisSpacing` (`rendering/sliver_grid.dart:349`):
    /// the cross axis of a vertical grid is horizontal, so this writes
    /// `column_gap`.
    ///
    /// Non-finite/negative values become `0` (asserted in debug builds).
    /// When both this setter and [`Styled::gap`] are used, the later call
    /// wins on the axis it writes.
    #[must_use]
    pub fn cross_axis_spacing(mut self, px: f32) -> Self {
        debug_assert!(
            px.is_finite() && px >= 0.0,
            "Grid cross_axis_spacing must be finite and >= 0, got {px}"
        );
        self.style.column_gap = Val::Px(non_negative_or(px, 0.0));
        self
    }
}

impl IntoUiElement for Grid {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            columns,
            child_aspect_ratio,
            main_axis_extent,
            max_cross_axis_extent,
            children,
        } = self;
        let child_count = children.len();
        style.display = Display::Grid;
        style.grid_template_columns = vec![RepeatedGridTrack::flex(columns, 1.0)];
        if let Some(extent) = main_axis_extent {
            let row_count = child_count.div_ceil(usize::from(columns.max(1))).max(1);
            let row_count = u16::try_from(row_count).unwrap_or(u16::MAX);
            style.grid_template_rows = vec![RepeatedGridTrack::px(row_count, extent)];
        }
        let root = style.spawn_node_entity(commands, parent);
        // The marker is always spawned (WP-11/C20): hosts retune the
        // delegate parameters on the live entity, and imperatively
        // attached children are picked up by the runtime passes. The
        // row count seeds from the spawn-time tracks above (`0` when
        // no main-axis extent seeded row tracks).
        let rows = main_axis_extent.map_or(0, |_| {
            let row_count = child_count.div_ceil(usize::from(columns.max(1))).max(1);
            u16::try_from(row_count).unwrap_or(u16::MAX)
        });
        commands.entity(root).insert(GridNode {
            columns,
            max_cross_axis_extent,
            main_axis_extent,
            rows,
            child_aspect_ratio,
        });
        // Flutter's tile height is `mainAxisExtent ?? cross / ratio`
        // (`rendering/sliver_grid.dart:399`): a set main-axis extent
        // suppresses the ratio stamp entirely, otherwise the explicit
        // ratio — or Flutter's `1.0` default — stamps onto children
        // that carry no ratio of their own (WP-11/C20, re-audit C12).
        let stamp_ratio = if main_axis_extent.is_some() {
            None
        } else {
            Some(child_aspect_ratio.unwrap_or(1.0))
        };
        for child in children {
            let entity = child.spawn_into(commands, Some(root));
            if let Some(ratio) = stamp_ratio {
                commands
                    .entity(entity)
                    .entry::<Node>()
                    .and_modify(move |mut node| {
                        if node.aspect_ratio.is_none() {
                            node.aspect_ratio = Some(ratio);
                        }
                    });
            }
        }
        root
    }
}

impl Styled for Grid {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Grid {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}
