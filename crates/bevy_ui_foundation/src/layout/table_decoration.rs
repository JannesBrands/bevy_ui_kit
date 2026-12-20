//! Table borders and row decorations (LAYOUT-01), mirroring Flutter's
//! `TableBorder` (`rendering/table_border.dart`), `Table.border` and
//! `TableRow.decoration` (`widgets/table.dart`), plus the overlay
//! children this crate paints them with.
//!
//! Flutter paints borders and row decorations inside `RenderTable::paint`
//! (`rendering/table.dart:1474-1520`): row decorations first, then the
//! cells, then [`TableBorder::paint`] — inner vertical lines, inner
//! horizontal lines, and finally the outer sides in top/right/bottom/
//! left order with left on top (`rendering/table_border.dart:282-336`).
//! Bevy has no paint pass to hook, so the port spawns absolutely
//! positioned overlay children on the table root instead:
//!
//! - one [`TableOverlayNode::RowDecoration`] child per row carrying a
//!   decoration, spawned *before* the cells so it paints behind them;
//! - border segments spawned *after* the cells so they paint on top:
//!   [`TableOverlayNode::VerticalInside`] per interior column boundary,
//!   [`TableOverlayNode::HorizontalInside`] per interior row boundary,
//!   then the outer sides in right/bottom/top/left order (left last,
//!   matching Flutter's paint order). When the outer sides are uniform
//!   and the border radius is non-zero, one full-size
//!   [`TableOverlayNode::BorderOuterRounded`] child with a real
//!   `Node::border` + `BorderRadius` replaces the four outer lines
//!   (Flutter's uniform-rounded `drawDRRect` path,
//!   `table_border.dart:143-149`); a non-uniform rounded outer border
//!   keeps the four side lines as a documented approximation.
//!
//! [`sync_table_decorations_system`] runs in `UiSystems::PostLayout`
//! after [`sync_table_runtime_system`](super::sync_table_runtime_system)
//! and sizes/positions every overlay from this frame's laid-out cell
//! rects (the usual one-pass write lag: the writes land in the next
//! layout pass). Geometry is computed in the root's *padding-box*
//! coordinates — Taffy's absolute-inset basis for a grid container
//! (insets start inside the root's own `Node::border`) — from logical
//! rects ([`logical_rect`](crate::core::logical_rect), i.e.
//! `UiGlobalTransform` centres and `ComputedNode` sizes scaled by each
//! node's `inverse_scale_factor`). Row bands are derived cumulatively
//! (each row starts at the previous row's maximum cell bottom, the
//! first at its cells' top edge), column boundaries from the laid-out
//! cell groups on both sides. Writes happen only when a value actually
//! changes (exact-epsilon comparison), so settled tables stay
//! write-free; a table without layout yet is left untouched instead of
//! panicking.
//!
//! The overlay *structure* is fixed at spawn: adding or removing a
//! border or row decoration after spawn does not create or destroy
//! overlay nodes. Mutating the stored configuration
//! ([`TableNode::border`](super::TableNode::border) sides,
//! [`TableNode::row_decorations`](super::TableNode::row_decorations))
//! does take effect on the next pass for the nodes that exist —
//! colours, thicknesses, radii and geometry re-derive from the stored
//! config, and overlays whose config disappeared collapse to zero
//! size.

use super::UiRect as LayoutUiRect;
use super::runtime_common::EXACT_F32_EPSILON;
use super::runtime_table::TableNode;
use crate::core::logical_rect;
use crate::numeric::{finite_or, lerp, lerp_srgba, non_negative_or};
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::{Commands, Query};
use bevy::math::{Rect, Vec2};
use bevy::picking::Pickable;
use bevy::ui::{
    BackgroundColor, BorderColor, BorderRadius, ComputedNode, CornerRadius, Node, PositionType,
    UiGlobalTransform, UiRect as BevyUiRect, Val,
};

/// Sanitizes a border-side width: finite values clamp at `0.0`,
/// non-finite values become `0.0` (an invisible side).
const fn sanitized_width(width: f32) -> f32 {
    non_negative_or(width, 0.0)
}

/// Sanitizes an animation/scale factor: non-positive or non-finite
/// factors collapse to `0.0`, mirroring Flutter's "negative values are
/// treated like zero" (`table_border.dart:209`).
const fn scale_factor(t: f32) -> f32 {
    if t.is_finite() && t > 0.0 { t } else { 0.0 }
}

/// Scales one corner-radius [`Val`]; only pixel/percent radii scale,
/// `Auto` (the circular shorthand) and viewport/font units pass
/// through unchanged.
fn scale_val(value: Val, t: f32) -> Val {
    match value {
        Val::Px(px) => Val::Px(sanitized_width(px * t)),
        Val::Percent(percent) => Val::Percent(sanitized_width(percent * t)),
        other => other,
    }
}

/// Scales one corner radius, preserving the `Auto` circular shorthand
/// on whichever axis carries it.
fn scale_corner(corner: CornerRadius, t: f32) -> CornerRadius {
    CornerRadius {
        x: scale_val(corner.x, t),
        y: scale_val(corner.y, t),
    }
}

/// Scales a whole [`BorderRadius`] by `t` (Flutter's
/// `BorderRadius * t` in `TableBorder.scale`).
fn scale_radius(radius: BorderRadius, t: f32) -> BorderRadius {
    BorderRadius {
        top_left: scale_corner(radius.top_left, t),
        top_right: scale_corner(radius.top_right, t),
        bottom_right: scale_corner(radius.bottom_right, t),
        bottom_left: scale_corner(radius.bottom_left, t),
    }
}

/// Interpolates one corner-radius [`Val`]; mismatched kinds keep the
/// `a` value inside the open interval (a documented approximation —
/// pixel radii, the form this crate's borders use, interpolate
/// exactly).
fn lerp_val(from: Val, to: Val, factor: f32) -> Val {
    match (from, to) {
        (Val::Px(start), Val::Px(end)) => Val::Px(sanitized_width(lerp(start, end, factor))),
        (Val::Percent(start), Val::Percent(end)) => {
            Val::Percent(sanitized_width(lerp(start, end, factor)))
        }
        // Mismatched kinds (including the Auto circular shorthand):
        // step to `to` only at the far end of the interval.
        _ if factor >= 1.0 => to,
        _ => from,
    }
}

/// Whether a corner radius is in the circular shorthand form: an
/// explicit `y: Auto`, or the zero corner (whose `x == y == 0` reads
/// identically either way, so lerping it against a circular corner
/// keeps the shorthand instead of mixing `Px(0)` with `Auto`).
fn corner_is_circular(corner: CornerRadius) -> bool {
    corner.y == Val::Auto || (corner.x == Val::Px(0.0) && corner.y == Val::Px(0.0))
}

/// The vertical radius a corner effectively lerps with: the circular
/// shorthand resolves against its own `x`.
fn corner_effective_y(corner: CornerRadius) -> Val {
    if corner.y == Val::Auto {
        corner.x
    } else {
        corner.y
    }
}

/// Interpolates one corner radius; when both sides are circular
/// (see [`corner_is_circular`]) the result stays circular.
fn lerp_corner(a: CornerRadius, b: CornerRadius, t: f32) -> CornerRadius {
    CornerRadius {
        x: lerp_val(a.x, b.x, t),
        y: if corner_is_circular(a) && corner_is_circular(b) {
            Val::Auto
        } else {
            lerp_val(corner_effective_y(a), corner_effective_y(b), t)
        },
    }
}

/// Interpolates a whole [`BorderRadius`] (Flutter's
/// `BorderRadius.lerp`).
fn lerp_radius(a: BorderRadius, b: BorderRadius, t: f32) -> BorderRadius {
    BorderRadius {
        top_left: lerp_corner(a.top_left, b.top_left, t),
        top_right: lerp_corner(a.top_right, b.top_right, t),
        bottom_right: lerp_corner(a.bottom_right, b.bottom_right, t),
        bottom_left: lerp_corner(a.bottom_left, b.bottom_left, t),
    }
}

/// One side of a [`TableBorder`], mirroring Flutter's `BorderSide`.
///
/// Reduced to the two properties a table border paints with: a
/// colour and a width in logical pixels. Widths are sanitized at
/// construction (non-finite or negative widths become `0.0`); a side
/// is visible exactly when its sanitized width is positive — there is
/// no separate border style, the way Flutter's `BorderStyle.none`
/// case collapses to a zero-width side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TableBorderSide {
    /// Paint colour of this side.
    pub color: Color,
    /// Width of this side in logical pixels (sanitized by
    /// [`Self::new`] and the [`TableBorder`] constructors).
    pub width: f32,
}

impl TableBorderSide {
    /// The invisible side: zero width, black (Flutter's
    /// `BorderSide.none`, `borders.dart:129` — its colour is the
    /// `BorderSide` default black, unreachable while width is zero).
    pub const NONE: Self = Self {
        color: Color::BLACK,
        width: 0.0,
    };

    /// Creates a side of `width` logical pixels in `color`, sanitizing
    /// non-finite and negative widths to `0.0`.
    #[must_use]
    pub const fn new(width: f32, color: Color) -> Self {
        Self {
            color,
            width: sanitized_width(width),
        }
    }

    /// Whether this side paints anything (a positive sanitized width).
    #[must_use]
    pub const fn is_visible(self) -> bool {
        sanitized_width(self.width) > 0.0
    }

    /// The width this side actually occupies, sanitized (hosts may
    /// have written the public field directly).
    #[must_use]
    pub const fn effective_width(self) -> f32 {
        sanitized_width(self.width)
    }

    /// Returns this side with its width scaled by `t` (Flutter's
    /// `BorderSide.scale`, `borders.dart:207`): negative or
    /// non-finite factors collapse the side to invisible.
    #[must_use]
    pub fn scale(self, t: f32) -> Self {
        Self::new(self.effective_width() * scale_factor(t), self.color)
    }

    /// Linearly interpolates between two sides (Flutter's
    /// `BorderSide.lerp`): widths interpolate (clamped at zero),
    /// colours interpolate in sRGB space (`Color.lerp`).
    #[must_use]
    pub fn lerp(a: Self, b: Self, t: f32) -> Self {
        // Endpoints return the exact side (Flutter's `t == 0`/`t == 1`
        // early-outs): interpolating would round-trip the colour
        // through sRGB space and lose its exact representation.
        let t = if t.is_finite() { t } else { 0.0 };
        if t <= 0.0 {
            return Self::new(a.effective_width(), a.color);
        }
        if t >= 1.0 {
            return Self::new(b.effective_width(), b.color);
        }
        Self::new(
            lerp(a.effective_width(), b.effective_width(), t),
            lerp_srgba(a.color, b.color, t),
        )
    }
}

impl Default for TableBorderSide {
    fn default() -> Self {
        Self::NONE
    }
}

/// Equality on the sanitized form (the width a host may have poked
/// directly is read through [`TableBorderSide::effective_width`]):
/// widths compare within the shared exact epsilon, colours exactly.
fn sides_match(a: TableBorderSide, b: TableBorderSide) -> bool {
    (a.effective_width() - b.effective_width()).abs() <= EXACT_F32_EPSILON && a.color == b.color
}

/// Border specification for a [`Table`](super::Table).
///
/// Mirrors Flutter's `TableBorder` (`rendering/table_border.dart:18`):
/// the four outer sides, the two interior sides
/// (`horizontal_inside` between rows, `vertical_inside` between
/// columns) and the corner radius applied when the outer sides are
/// uniform.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TableBorder {
    /// The top outer side.
    pub top: TableBorderSide,
    /// The right outer side.
    pub right: TableBorderSide,
    /// The bottom outer side.
    pub bottom: TableBorderSide,
    /// The left outer side.
    pub left: TableBorderSide,
    /// The interior sides between rows.
    pub horizontal_inside: TableBorderSide,
    /// The interior sides between columns.
    pub vertical_inside: TableBorderSide,
    /// Corner radius for a uniform outer border (see the module docs
    /// for when it applies; a non-uniform rounded outer border falls
    /// back to the four side lines).
    pub border_radius: BorderRadius,
}

impl TableBorder {
    /// Creates a border with no visible sides (Flutter's default
    /// `TableBorder()` — every side `BorderSide.none`).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            top: TableBorderSide::NONE,
            right: TableBorderSide::NONE,
            bottom: TableBorderSide::NONE,
            left: TableBorderSide::NONE,
            horizontal_inside: TableBorderSide::NONE,
            vertical_inside: TableBorderSide::NONE,
            border_radius: BorderRadius::ZERO,
        }
    }

    /// A uniform border with every side `width` logical pixels in
    /// `color` (Flutter's `TableBorder.all`; its defaults are black,
    /// one logical pixel).
    #[must_use]
    pub const fn all(width: f32, color: Color) -> Self {
        let side = TableBorderSide::new(width, color);
        Self {
            top: side,
            right: side,
            bottom: side,
            left: side,
            horizontal_inside: side,
            vertical_inside: side,
            border_radius: BorderRadius::ZERO,
        }
    }

    /// Creates a border whose interior sides use `inside` and whose
    /// outer sides use `outside` (Flutter's `TableBorder.symmetric`).
    #[must_use]
    pub const fn symmetric(inside: TableBorderSide, outside: TableBorderSide) -> Self {
        Self {
            top: outside,
            right: outside,
            bottom: outside,
            left: outside,
            horizontal_inside: inside,
            vertical_inside: inside,
            border_radius: BorderRadius::ZERO,
        }
    }

    /// Sets the top side (builder form of the public field).
    #[must_use]
    pub const fn with_top(mut self, side: TableBorderSide) -> Self {
        self.top = side;
        self
    }

    /// Sets the right side (builder form of the public field).
    #[must_use]
    pub const fn with_right(mut self, side: TableBorderSide) -> Self {
        self.right = side;
        self
    }

    /// Sets the bottom side (builder form of the public field).
    #[must_use]
    pub const fn with_bottom(mut self, side: TableBorderSide) -> Self {
        self.bottom = side;
        self
    }

    /// Sets the left side (builder form of the public field).
    #[must_use]
    pub const fn with_left(mut self, side: TableBorderSide) -> Self {
        self.left = side;
        self
    }

    /// Sets the interior horizontal side (builder form of the field).
    #[must_use]
    pub const fn with_horizontal_inside(mut self, side: TableBorderSide) -> Self {
        self.horizontal_inside = side;
        self
    }

    /// Sets the interior vertical side (builder form of the field).
    #[must_use]
    pub const fn with_vertical_inside(mut self, side: TableBorderSide) -> Self {
        self.vertical_inside = side;
        self
    }

    /// Sets the corner radius (builder form of the public field).
    #[must_use]
    pub const fn with_border_radius(mut self, radius: BorderRadius) -> Self {
        self.border_radius = radius;
        self
    }

    /// The widths of the outer sides as per-edge insets (Flutter's
    /// `TableBorder.dimensions`, `table_border.dart:93`): left, right,
    /// top and bottom widths, usable as padding to inset a box by the
    /// border. The crate's [`LayoutUiRect`] is the generic counterpart
    /// of Flutter's `EdgeInsets`.
    #[must_use]
    pub const fn dimensions(self) -> LayoutUiRect<f32> {
        LayoutUiRect::new(
            self.left.effective_width(),
            self.right.effective_width(),
            self.top.effective_width(),
            self.bottom.effective_width(),
        )
    }

    /// Whether all sides (outside and inside) are identical
    /// (`table_border.dart:99`).
    #[must_use]
    pub fn is_uniform(self) -> bool {
        sides_match(self.top, self.right)
            && sides_match(self.top, self.bottom)
            && sides_match(self.top, self.left)
            && sides_match(self.top, self.horizontal_inside)
            && sides_match(self.top, self.vertical_inside)
    }

    /// Whether all outer sides are identical
    /// (`table_border.dart:106` `_outerBorderIsUniform`).
    #[must_use]
    pub fn outer_is_uniform(self) -> bool {
        sides_match(self.top, self.right)
            && sides_match(self.top, self.bottom)
            && sides_match(self.top, self.left)
    }

    /// This border with every side width sanitized (the radius is
    /// carried through unchanged).
    const fn sanitized(self) -> Self {
        Self {
            top: TableBorderSide::new(self.top.width, self.top.color),
            right: TableBorderSide::new(self.right.width, self.right.color),
            bottom: TableBorderSide::new(self.bottom.width, self.bottom.color),
            left: TableBorderSide::new(self.left.width, self.left.color),
            horizontal_inside: TableBorderSide::new(
                self.horizontal_inside.width,
                self.horizontal_inside.color,
            ),
            vertical_inside: TableBorderSide::new(
                self.vertical_inside.width,
                self.vertical_inside.color,
            ),
            border_radius: self.border_radius,
        }
    }

    /// Whether the uniform-rounded paint path applies: outer sides
    /// uniform, visible, and a non-zero corner radius
    /// (`table_border.dart:143`).
    #[must_use]
    fn outer_is_uniform_rounded(self) -> bool {
        self.outer_is_uniform() && self.top.is_visible() && self.border_radius != BorderRadius::ZERO
    }

    /// Returns this border with every width and the corner radius
    /// scaled by `t` (Flutter's `TableBorder.scale`,
    /// `table_border.dart:217`); negative or non-finite factors
    /// collapse it to invisible.
    #[must_use]
    pub fn scale(self, t: f32) -> Self {
        let factor = scale_factor(t);
        Self {
            top: self.top.scale(factor),
            right: self.right.scale(factor),
            bottom: self.bottom.scale(factor),
            left: self.left.scale(factor),
            horizontal_inside: self.horizontal_inside.scale(factor),
            vertical_inside: self.vertical_inside.scale(factor),
            border_radius: scale_radius(self.border_radius, factor),
        }
    }

    /// Linearly interpolates between two borders (Flutter's
    /// `TableBorder.lerp`, `table_border.dart:235`): every side
    /// interpolates via [`TableBorderSide::lerp`] and the corner
    /// radius component-wise.
    #[must_use]
    pub fn lerp(a: Self, b: Self, t: f32) -> Self {
        // Endpoint early-outs mirroring `BorderSide.lerp` (see
        // [`TableBorderSide::lerp`]): the sanitized endpoint border.
        let t = if t.is_finite() { t } else { 0.0 };
        if t <= 0.0 {
            return a.sanitized();
        }
        if t >= 1.0 {
            return b.sanitized();
        }
        Self {
            top: TableBorderSide::lerp(a.top, b.top, t),
            right: TableBorderSide::lerp(a.right, b.right, t),
            bottom: TableBorderSide::lerp(a.bottom, b.bottom, t),
            left: TableBorderSide::lerp(a.left, b.left, t),
            horizontal_inside: TableBorderSide::lerp(a.horizontal_inside, b.horizontal_inside, t),
            vertical_inside: TableBorderSide::lerp(a.vertical_inside, b.vertical_inside, t),
            border_radius: lerp_radius(a.border_radius, b.border_radius, t),
        }
    }
}

impl Default for TableBorder {
    fn default() -> Self {
        Self::new()
    }
}

/// A lightweight row decoration for one [`TableRow`](super::TableRow).
///
/// Mirrors Flutter's `Decoration` slot on a row
/// (`widgets/table.dart:50`): painted behind the row's cells and
/// filling the row band the full width of the table. This port models
/// the portable core — an optional background colour and a corner
/// radius — not Flutter's full `BoxDecoration` (gradients, images,
/// shadows stay behind the host's own cell backgrounds).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TableRowDecoration {
    /// Background colour painted behind the row, if any. A decoration
    /// without a colour still spawns its (transparent) overlay, so a
    /// radius-only decoration keeps its structural slot.
    pub background_color: Option<Color>,
    /// Corner radius of the painted row band.
    pub border_radius: BorderRadius,
}

impl TableRowDecoration {
    /// Creates an empty decoration: no colour, square corners.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            background_color: None,
            border_radius: BorderRadius::ZERO,
        }
    }

    /// Creates a decoration painting `color` behind the row.
    #[must_use]
    pub const fn color(color: Color) -> Self {
        Self {
            background_color: Some(color),
            border_radius: BorderRadius::ZERO,
        }
    }

    /// Sets the background colour (builder form).
    #[must_use]
    pub const fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Sets the corner radius (builder form).
    #[must_use]
    pub const fn border_radius(mut self, radius: BorderRadius) -> Self {
        self.border_radius = radius;
        self
    }
}

/// Identifies an overlay child spawned by a [`Table`](super::Table).
///
/// Every overlay carries this marker (see the module docs for the
/// spawn order) so the runtime passes can tell decoration nodes
/// apart from cells: the table runtime prices only cells and the
/// direction sync reverses only cells, while
/// [`sync_table_decorations_system`] sizes the overlays.
///
/// `boundary` indexes the interior lines zero-based: boundary `0` is
/// the first interior line (between column/row 0 and 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub enum TableOverlayNode {
    /// Row-decoration band for `row` (zero-based row index), spawned
    /// before the cells.
    RowDecoration {
        /// Zero-based row index this band paints behind.
        row: usize,
    },
    /// Interior horizontal line below row `boundary`, spawned after
    /// the cells (`TableBorder::horizontal_inside`).
    HorizontalInside {
        /// Zero-based interior boundary index.
        boundary: usize,
    },
    /// Interior vertical line right of column `boundary`, spawned
    /// after the cells (`TableBorder::vertical_inside`).
    VerticalInside {
        /// Zero-based interior boundary index.
        boundary: usize,
    },
    /// Outer top border line.
    BorderTop,
    /// Outer right border line.
    BorderRight,
    /// Outer bottom border line.
    BorderBottom,
    /// Outer left border line.
    BorderLeft,
    /// Full-size rounded outer border (`Node::border` +
    /// `BorderRadius`), spawned instead of the four outer lines when
    /// they are uniform with a non-zero radius.
    BorderOuterRounded,
}

/// Creates the shared initial absolute node for an overlay: pinned at
/// the padding-box origin with zero extent (the decoration sync
/// sizes it after the first layout) and no picking.
fn overlay_node(width: f32, height: f32, radius: BorderRadius) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        right: Val::Auto,
        bottom: Val::Auto,
        width: Val::Px(width),
        height: Val::Px(height),
        border_radius: radius,
        ..Node::DEFAULT
    }
}

/// Spawns the [`TableOverlayNode::RowDecoration`] children for every
/// `Some` row decoration, in row order, before the cells. Called by
/// `Table::spawn_into` right after the root (and its markers) exist.
pub(super) fn spawn_row_decoration_overlays(
    commands: &mut Commands,
    root: Entity,
    row_decorations: &[Option<TableRowDecoration>],
) {
    for (row, decoration) in row_decorations.iter().enumerate() {
        let Some(decoration) = decoration else {
            continue;
        };
        let color = decoration.background_color.unwrap_or(Color::NONE);
        commands.spawn((
            overlay_node(0.0, 0.0, decoration.border_radius),
            BackgroundColor(color),
            Pickable::IGNORE,
            TableOverlayNode::RowDecoration { row },
            ChildOf(root),
        ));
    }
}

/// Spawns the border overlay children after the cells: interior
/// vertical lines, interior horizontal lines, then the outer sides
/// (right/bottom/top/left, or one rounded full-size node). Called by
/// `Table::spawn_into` after the cells.
pub(super) fn spawn_border_overlays(
    commands: &mut Commands,
    root: Entity,
    border: Option<TableBorder>,
    row_count: usize,
    column_count: usize,
) {
    let Some(border) = border else {
        return;
    };
    let spawn_line = |commands: &mut Commands, kind: TableOverlayNode, side: TableBorderSide| {
        let along_width = matches!(kind, TableOverlayNode::HorizontalInside { .. });
        // Interior lines start with their thickness and zero length
        // along the table; the sync stretches them to the table
        // extent after layout.
        let (width, height) = if along_width {
            (0.0, side.effective_width())
        } else {
            (side.effective_width(), 0.0)
        };
        commands.spawn((
            overlay_node(width, height, BorderRadius::ZERO),
            BackgroundColor(side.color),
            Pickable::IGNORE,
            kind,
            ChildOf(root),
        ));
    };
    if border.vertical_inside.is_visible() {
        for boundary in 0..column_count.saturating_sub(1) {
            spawn_line(
                commands,
                TableOverlayNode::VerticalInside { boundary },
                border.vertical_inside,
            );
        }
    }
    if border.horizontal_inside.is_visible() {
        for boundary in 0..row_count.saturating_sub(1) {
            spawn_line(
                commands,
                TableOverlayNode::HorizontalInside { boundary },
                border.horizontal_inside,
            );
        }
    }
    if border.outer_is_uniform_rounded() {
        let side = border.top;
        let mut node = overlay_node(0.0, 0.0, border.border_radius);
        node.border = BevyUiRect::all(Val::Px(side.effective_width()));
        commands.spawn((
            node,
            BorderColor::all(side.color),
            Pickable::IGNORE,
            TableOverlayNode::BorderOuterRounded,
            ChildOf(root),
        ));
        return;
    }
    // Flutter paints the outer sides right, bottom, top, left (left
    // above the others); the spawn order mirrors that stacking.
    let outer = [
        (TableOverlayNode::BorderRight, border.right),
        (TableOverlayNode::BorderBottom, border.bottom),
        (TableOverlayNode::BorderTop, border.top),
        (TableOverlayNode::BorderLeft, border.left),
    ];
    for (kind, side) in outer {
        if side.is_visible() {
            // Outer lines start with their thickness along the edge
            // axis and zero length; the sync completes them.
            let (width, height) = match kind {
                TableOverlayNode::BorderTop | TableOverlayNode::BorderBottom => {
                    (0.0, side.effective_width())
                }
                _ => (side.effective_width(), 0.0),
            };
            commands.spawn((
                overlay_node(width, height, BorderRadius::ZERO),
                BackgroundColor(side.color),
                Pickable::IGNORE,
                kind,
                ChildOf(root),
            ));
        }
    }
}

/// Desired geometry/visuals for one overlay on one pass, in
/// padding-box coordinates (the absolute-inset basis computed by
/// [`sync_table_decorations_system`]).
struct OverlayDesired {
    /// Left inset in logical pixels.
    left: f32,
    /// Top inset in logical pixels.
    top: f32,
    /// Width in logical pixels.
    width: f32,
    /// Height in logical pixels.
    height: f32,
    /// Background colour to enforce, if this overlay kind paints one.
    background: Option<Color>,
    /// Border colour to enforce (rounded outer overlay only).
    border_color: Option<Color>,
    /// Border radius to enforce, if this overlay kind carries one.
    border_radius: Option<BorderRadius>,
    /// Uniform `Node::border` width to enforce (rounded outer only).
    border_width: Option<f32>,
}

impl OverlayDesired {
    /// A collapsed (invisible) overlay: zero extent at the origin.
    const HIDDEN: Self = Self {
        left: 0.0,
        top: 0.0,
        width: 0.0,
        height: 0.0,
        background: None,
        border_color: None,
        border_radius: None,
        border_width: None,
    };

    /// A positioned rect with no visual enforcement (the sync still
    /// sizes it and keeps its spawn-time paint).
    const fn rect(left: f32, top: f32, width: f32, height: f32) -> Self {
        Self {
            left,
            top,
            width,
            height,
            background: None,
            border_color: None,
            border_radius: None,
            border_width: None,
        }
    }
}

/// Whether a [`Val`] bound already holds `desired` logical pixels
/// (within the shared exact epsilon) so steady-state passes stay
/// write-free.
fn px_settled(current: Val, desired: f32) -> bool {
    matches!(current, Val::Px(px) if (px - desired).abs() <= EXACT_F32_EPSILON)
}

/// Writes `desired` into a pixel [`Val`] field only when it differs.
fn set_px(field: &mut Val, desired: f32) {
    let desired = finite_or(desired, 0.0);
    if !px_settled(*field, desired) {
        *field = Val::Px(desired);
    }
}

/// The laid-out cell rects and table extents one decoration pass
/// prices every overlay from, all in padding-box coordinates.
struct TableGeometry {
    /// Padding-box width of the table root (logical pixels).
    table_width: f32,
    /// Padding-box height of the table root (logical pixels).
    table_height: f32,
    /// Per-row `(top, bottom)` bands, derived cumulatively.
    row_bands: Vec<(f32, f32)>,
    /// Interior column boundary x positions (between columns).
    column_boundaries: Vec<f32>,
}

/// Sizes and positions every [`TableOverlayNode`] child of every
/// [`TableNode`] root from this frame's laid-out cells (module docs).
///
/// Registered by `UiFoundationPlugin` in `UiSystems::PostLayout`
/// after [`sync_table_runtime_system`](super::sync_table_runtime_system),
/// so the geometry follows the table runtime's priced tracks with
/// the usual one-pass write lag. Tables without layout yet (no
/// `ComputedNode`/`UiGlobalTransform`, or a zero-size root) are
/// skipped gracefully — their overlays keep whatever size they had
/// (zero at spawn) instead of erroring.
pub fn sync_table_decorations_system(
    mut commands: Commands,
    tables: Query<(Entity, &TableNode, Option<&Children>)>,
    overlays: Query<&TableOverlayNode>,
    computed: Query<&ComputedNode>,
    transforms: Query<&UiGlobalTransform>,
    mut nodes: Query<&mut Node>,
    mut backgrounds: Query<&mut BackgroundColor>,
    mut border_colors: Query<&mut BorderColor>,
) {
    for (root, table, kids) in &tables {
        let Some(kids) = kids else {
            continue;
        };
        // Partition the direct children into cells and overlays. The
        // overlays keep their spawn positions; only the cells price
        // the geometry.
        let mut cells: Vec<Entity> = Vec::new();
        let mut overlay_entities: Vec<(Entity, TableOverlayNode)> = Vec::new();
        for child in kids.iter().copied() {
            if let Ok(kind) = overlays.get(child) {
                overlay_entities.push((child, *kind));
            } else {
                cells.push(child);
            }
        }
        if overlay_entities.is_empty() {
            continue;
        }
        let Some(geometry) = table_geometry(root, table, &cells, &computed, &transforms) else {
            continue;
        };
        let border = table.border;
        let rounded_active = border.is_some_and(TableBorder::outer_is_uniform_rounded);
        for (entity, kind) in overlay_entities {
            let desired = overlay_desired(kind, table, border, rounded_active, &geometry);
            apply_overlay_desired(
                &mut commands,
                entity,
                &desired,
                &mut nodes,
                &mut backgrounds,
                &mut border_colors,
            );
        }
    }
}

/// Computes one table's [`TableGeometry`], or `None` when the root
/// has no layout yet / no extent (the caller then leaves every
/// overlay untouched). Cell rects are logical (`logical_rect` per
/// node, honouring each node's `inverse_scale_factor`) relative to
/// the root's padding-box origin — the basis Taffy absolute insets
/// resolve against for a grid container.
fn table_geometry(
    root: Entity,
    table: &TableNode,
    cells: &[Entity],
    computed: &Query<&ComputedNode>,
    transforms: &Query<&UiGlobalTransform>,
) -> Option<TableGeometry> {
    let root_computed = computed.get(root).ok()?;
    let root_transform = transforms.get(root).ok()?;
    let root_rect = logical_rect(root_computed, root_transform);
    let inv = root_computed.inverse_scale_factor();
    let border = root_computed.border;
    let border_left = sanitized_width(border.min_inset.x * inv);
    let border_top = sanitized_width(border.min_inset.y * inv);
    let border_right = sanitized_width(border.max_inset.x * inv);
    let border_bottom = sanitized_width(border.max_inset.y * inv);
    let table_width = sanitized_width(root_rect.width() - border_left - border_right);
    let table_height = sanitized_width(root_rect.height() - border_top - border_bottom);
    if table_width <= 0.0 || table_height <= 0.0 {
        return None;
    }
    let origin = root_rect.min + Vec2::new(border_left, border_top);

    let column_count = table.columns.len();
    if column_count == 0 || cells.is_empty() {
        return Some(TableGeometry {
            table_width,
            table_height,
            row_bands: Vec::new(),
            column_boundaries: Vec::new(),
        });
    }
    // Laid-out cell rects relative to the padding-box origin; a cell
    // whose layout is missing keeps its slot but prices nothing.
    let rects: Vec<Option<Rect>> = cells
        .iter()
        .map(|cell| {
            let cell_computed = computed.get(*cell).ok()?;
            let cell_transform = transforms.get(*cell).ok()?;
            let rect = logical_rect(cell_computed, cell_transform);
            Some(Rect::from_corners(rect.min - origin, rect.max - origin))
        })
        .collect();

    let row_count = cells.len().div_ceil(column_count);
    // Row bands cumulatively: a row starts where the previous row's
    // deepest cell bottom ended; the first row starts at its cells'
    // top edge (0 in content-box terms for a top-aligned first row).
    let mut row_bands: Vec<(f32, f32)> = Vec::with_capacity(row_count);
    let mut next_top: Option<f32> = None;
    for row in 0..row_count {
        let mut min_top: Option<f32> = None;
        let mut max_bottom: Option<f32> = None;
        for rect in row_rects(&rects, row, column_count) {
            min_top = Some(min_top.map_or(rect.min.y, |best| best.min(rect.min.y)));
            max_bottom = Some(max_bottom.map_or(rect.max.y, |best| best.max(rect.max.y)));
        }
        let top = next_top.unwrap_or_else(|| min_top.unwrap_or(0.0));
        let bottom = max_bottom.unwrap_or(top);
        row_bands.push((top, bottom));
        next_top = Some(bottom);
    }
    // Interior column boundaries in the middle of the gap between
    // the neighbouring laid-out cell groups (the shared edge when
    // the columns touch, Flutter's plain case).
    let mut column_boundaries: Vec<f32> = Vec::with_capacity(column_count - 1);
    for boundary in 0..column_count - 1 {
        let mut prev_right: Option<f32> = None;
        let mut next_left: Option<f32> = None;
        for (index, rect) in rects.iter().enumerate() {
            let Some(rect) = rect else {
                continue;
            };
            match index % column_count {
                column if column == boundary => {
                    prev_right = Some(prev_right.map_or(rect.max.x, |best| best.max(rect.max.x)));
                }
                column if column == boundary + 1 => {
                    next_left = Some(next_left.map_or(rect.min.x, |best| best.min(rect.min.x)));
                }
                _ => {}
            }
        }
        let boundary_x = match (prev_right, next_left) {
            (Some(prev), Some(next)) => prev.midpoint(next),
            (Some(prev), None) => prev,
            (None, Some(next)) => next,
            (None, None) => 0.0,
        };
        column_boundaries.push(finite_or(boundary_x, 0.0));
    }
    Some(TableGeometry {
        table_width,
        table_height,
        row_bands,
        column_boundaries,
    })
}

/// The present laid-out rects of one row of flattened cells.
fn row_rects(rects: &[Option<Rect>], row: usize, column_count: usize) -> Vec<Rect> {
    let start = row.saturating_mul(column_count);
    rects
        .iter()
        .skip(start)
        .take(column_count)
        .filter_map(|rect| *rect)
        .collect()
}

/// The desired rect/visuals for one overlay kind under the table's
/// stored configuration (module docs: visuals re-derive every pass,
/// so a host mutating `TableNode::border`/`row_decorations` takes
/// effect on existing nodes; a kind whose configuration vanished
/// collapses to [`OverlayDesired::HIDDEN`]).
#[allow(
    clippy::too_many_lines,
    reason = "one match arm per overlay kind over the same stored-config derivation; splitting would thread the border/geometry context through a helper"
)]
fn overlay_desired(
    kind: TableOverlayNode,
    table: &TableNode,
    border: Option<TableBorder>,
    rounded_active: bool,
    geometry: &TableGeometry,
) -> OverlayDesired {
    let border = border.unwrap_or_default();
    let side = |candidate: TableBorderSide| TableBorderSide::new(candidate.width, candidate.color);
    match kind {
        TableOverlayNode::RowDecoration { row } => {
            let Some(decoration) = table.row_decorations.get(row).copied().flatten() else {
                return OverlayDesired::HIDDEN;
            };
            let Some((top, bottom)) = geometry.row_bands.get(row).copied() else {
                return OverlayDesired::HIDDEN;
            };
            OverlayDesired {
                left: 0.0,
                top,
                width: geometry.table_width,
                height: (bottom - top).max(0.0),
                background: Some(decoration.background_color.unwrap_or(Color::NONE)),
                border_color: None,
                border_radius: Some(decoration.border_radius),
                border_width: None,
            }
        }
        TableOverlayNode::VerticalInside { boundary } => {
            let side = side(border.vertical_inside);
            let Some(&x) = geometry.column_boundaries.get(boundary) else {
                return OverlayDesired::HIDDEN;
            };
            if !side.is_visible() {
                let mut hidden = OverlayDesired::HIDDEN;
                hidden.background = Some(side.color);
                return hidden;
            }
            let width = side.effective_width();
            OverlayDesired {
                left: x - width / 2.0,
                top: 0.0,
                width,
                height: geometry.table_height,
                background: Some(side.color),
                border_color: None,
                border_radius: None,
                border_width: None,
            }
        }
        TableOverlayNode::HorizontalInside { boundary } => {
            let side = side(border.horizontal_inside);
            let Some(&(_, y)) = geometry.row_bands.get(boundary) else {
                return OverlayDesired::HIDDEN;
            };
            if !side.is_visible() {
                let mut hidden = OverlayDesired::HIDDEN;
                hidden.background = Some(side.color);
                return hidden;
            }
            let height = side.effective_width();
            OverlayDesired {
                left: 0.0,
                top: y - height / 2.0,
                width: geometry.table_width,
                height,
                background: Some(side.color),
                border_color: None,
                border_radius: None,
                border_width: None,
            }
        }
        TableOverlayNode::BorderTop
        | TableOverlayNode::BorderRight
        | TableOverlayNode::BorderBottom
        | TableOverlayNode::BorderLeft => {
            if rounded_active {
                return OverlayDesired::HIDDEN;
            }
            let side = side(match kind {
                TableOverlayNode::BorderTop => border.top,
                TableOverlayNode::BorderRight => border.right,
                TableOverlayNode::BorderBottom => border.bottom,
                _ => border.left,
            });
            if !side.is_visible() {
                let mut hidden = OverlayDesired::HIDDEN;
                hidden.background = Some(side.color);
                return hidden;
            }
            let thickness = side.effective_width();
            let rect = match kind {
                TableOverlayNode::BorderTop => {
                    OverlayDesired::rect(0.0, 0.0, geometry.table_width, thickness)
                }
                TableOverlayNode::BorderBottom => OverlayDesired::rect(
                    0.0,
                    geometry.table_height - thickness,
                    geometry.table_width,
                    thickness,
                ),
                TableOverlayNode::BorderLeft => {
                    OverlayDesired::rect(0.0, 0.0, thickness, geometry.table_height)
                }
                _ => OverlayDesired::rect(
                    geometry.table_width - thickness,
                    0.0,
                    thickness,
                    geometry.table_height,
                ),
            };
            OverlayDesired {
                background: Some(side.color),
                ..rect
            }
        }
        TableOverlayNode::BorderOuterRounded => {
            if !rounded_active {
                let mut hidden = OverlayDesired::HIDDEN;
                hidden.border_radius = Some(BorderRadius::ZERO);
                hidden.border_width = Some(0.0);
                return hidden;
            }
            let side = side(border.top);
            OverlayDesired {
                left: 0.0,
                top: 0.0,
                width: geometry.table_width,
                height: geometry.table_height,
                background: None,
                border_color: Some(side.color),
                border_radius: Some(border.border_radius),
                border_width: Some(side.effective_width()),
            }
        }
    }
}

/// Applies one overlay's desired state, writing only the fields that
/// actually differ (settled frames stay write-free).
fn apply_overlay_desired(
    commands: &mut Commands,
    entity: Entity,
    desired: &OverlayDesired,
    nodes: &mut Query<&mut Node>,
    backgrounds: &mut Query<&mut BackgroundColor>,
    border_colors: &mut Query<&mut BorderColor>,
) {
    if let Ok(mut node) = nodes.get_mut(entity) {
        if node.position_type != PositionType::Absolute {
            node.position_type = PositionType::Absolute;
        }
        set_px(&mut node.left, desired.left);
        set_px(&mut node.top, desired.top);
        set_px(&mut node.width, desired.width);
        set_px(&mut node.height, desired.height);
        if node.right != Val::Auto {
            node.right = Val::Auto;
        }
        if node.bottom != Val::Auto {
            node.bottom = Val::Auto;
        }
        if let Some(radius) = desired.border_radius
            && node.border_radius != radius
        {
            node.border_radius = radius;
        }
        if let Some(width) = desired.border_width {
            let rect = BevyUiRect::all(Val::Px(width));
            if node.border != rect {
                node.border = rect;
            }
        }
    }
    if let Some(color) = desired.background {
        match backgrounds.get_mut(entity) {
            Ok(mut background) => {
                if background.0 != color {
                    background.0 = color;
                }
            }
            Err(_) => {
                commands.entity(entity).insert(BackgroundColor(color));
            }
        }
    }
    if let Some(color) = desired.border_color {
        let desired_border = BorderColor::all(color);
        match border_colors.get_mut(entity) {
            Ok(mut border_color) => {
                if *border_color != desired_border {
                    *border_color = desired_border;
                }
            }
            Err(_) => {
                commands.entity(entity).insert(desired_border);
            }
        }
    }
}
