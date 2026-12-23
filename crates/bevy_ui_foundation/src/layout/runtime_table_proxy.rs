//! Marker-aware unbounded proxy measurement for table intrinsics
//! (WP-28-2/C-L06, F-42).
//!
//! Flutter prices a table column from two distinct intrinsic queries
//! (`rendering/table.dart:1086-1103`):
//!
//! - `maxIntrinsicWidth` — the single-line / widest ideal width
//!   (`RenderParagraph.computeMaxIntrinsicWidth`, `paragraph.dart:818`);
//! - `minIntrinsicWidth` — the wrapped minimum width at which the cell
//!   still lays out without clipping (`RenderParagraph.computeMinIntrinsicWidth`,
//!   `paragraph.dart:804`).
//!
//! Bevy/Taffy has no per-cell intrinsic query, so
//! [`sync_cell_proxy`] keeps **two** hidden top-level proxy hosts per
//! priced cell (WP-28-2; the WP-22-6 proxy measured only the former as
//! both bounds):
//!
//! - [`ProxyMode::MaxContent`]: a grid host with one
//!   [`RepeatedGridTrack::max_content`] column and the cell clone's text
//!   forced to [`LineBreak::NoWrap`]; the measured width is the
//!   single-line maximum. A flex row would stretch an image to the height
//!   of the viewport and take its width from the aspect ratio.
//! - [`ProxyMode::MinContent`]: a grid host with one
//!   [`RepeatedGridTrack::min_content`] column and the cell clone's text
//!   forced to wrap ([`LineBreak::WordBoundary`]); Taffy asks its children
//!   for their min-content contribution, which for Bevy text resolves to
//!   `TextMeasureInfo::min` (the longest unbreakable run / wrapped
//!   minimum). Wrappable cells therefore shrink below their single-line
//!   width during the deficit-shed phase, exactly as in Flutter.
//!
//! Runtime markers (`AspectRatio`, `Wrap`, `FittedBox`, `Align`,
//! `SizedBox`/`ConstrainedBox`, escape boxes, `Grid`, flex/stack
//! containers, `IntrinsicWidth`/`IntrinsicHeight`, …) are mirrored onto
//! the proxy entities with their runtime-owned stamps reset, so the
//! ordinary `PostLayout` passes re-price them under the proxy's
//! unbounded interval instead of measuring the real cell's tightened
//! layout. Node fields the runtime passes own are restored from the
//! marker records while cloning (tight cell stamps, fill extents, wrap
//! bounds, aspect-ratio extents, custom-align absolute positioning,
//! aspect-ratio child stamps, intrinsic probe stamps, fractional inner
//! pixels, …).
//!
//! A copy is reset only when a part of its cell changed (`ProxyShape`).
//! Otherwise it keeps the layout the passes gave it.
//!
//! Documented boundaries: delegate-driven layouts (`Flow`,
//! `CustomMultiChildLayout`, `LayoutBuilder`/`OrientationBuilder`
//! rebuilds) and nested tables are not mirrored into proxies; their
//! authored `Node`/child geometry is measured as-is. A proxy marker
//! removed from a live source after the proxy was created is not removed
//! from the clone (a respawned cell gets a fresh host). Flex children
//! whose authored main extent was already overwritten by a tight
//! `Expanded`/`Flexible` allocation keep that runtime-derived style —
//! live runtime state cannot recover a pre-allocation authored value;
//! wrap children in an explicit sized box or measure those cells through
//! an intrinsic-free column when exact Flutter flex-fraction intrinsics
//! are required. These are the layout-only-clone limits of the table
//! proxy, narrowed here to the structural mirrors.

use super::align::{Alignment, ContainerFill};
use super::baseline::IgnoreBaselineNode;
use super::fitted::FittedBoxNode;
use super::intrinsic::{IntrinsicAxis, IntrinsicNode};
use super::overflow_bar::OverflowBarNode;
use super::runtime_alignment::CustomAlignmentNode;
use super::runtime_common::{EXACT_F32_EPSILON, PassThroughNode, RuntimeAxis, logical_size};
use super::runtime_direction::StackAlignmentNode;
use super::runtime_escape::{
    ConstraintsTransformBoxNode, OverflowBoxNode, SizedOverflowBoxNode, UnconstrainedBoxNode,
};
use super::runtime_flex::{FlexChildKind, FlexContainerNode, FlexFillNode};
use super::runtime_grid::GridNode;
use super::runtime_sizing::{
    AlignNode, AspectRatioNode, ConstrainedBoxNode, FractionalSizedBoxNode, LimitedBoxNode,
    SizedBoxNode,
};
use super::runtime_stack::{StackChildNode, StackFillNode, StackNode};
use super::runtime_wrap::WrapNode;
use super::stack::PositionedNode;
use crate::display::UiImageFillMarker;
use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, Query};
use bevy::picking::Pickable;
use bevy::text::{LetterSpacing, LineBreak, LineHeight, TextFont, TextLayout, TextSpan};
use bevy::ui::widget::{ImageNode, Text};
use bevy::ui::{
    AlignItems, ComputedNode, ContentSize, Display, JustifyContent, Node, PositionType,
    RepeatedGridTrack, UiRect, Val,
};
use std::collections::HashMap;

/// Which intrinsic bound one proxy host measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ProxyMode {
    /// Single-line / ideal intrinsic width (Flutter's `maxIntrinsicWidth`).
    MaxContent,
    /// Wrapped minimum intrinsic width (Flutter's `minIntrinsicWidth`).
    MinContent,
}

impl ProxyMode {
    /// The text line-break policy the clone uses for this mode.
    const fn linebreak(self) -> LineBreak {
        match self {
            Self::MaxContent => LineBreak::NoWrap,
            Self::MinContent => LineBreak::WordBoundary,
        }
    }
}

/// Layout-relevant non-`Node` components a proxy clone copies from its
/// source entity: text shaping and image sizing are the only non-`Node`
/// leaf inputs Taffy measures.
pub(super) type ProxyParts<'a> = (
    Option<&'a Text>,
    Option<&'a TextFont>,
    Option<&'a TextLayout>,
    Option<&'a LetterSpacing>,
    Option<&'a LineHeight>,
    Option<&'a ImageNode>,
    Option<&'a TextSpan>,
    Has<UiImageFillMarker>,
    Option<Ref<'a, ContentSize>>,
    Option<&'a ProxyShape>,
);

/// Runtime layout markers mirrored into proxy clones (group A): flex,
/// stack, align/aspect/wrap/fitted/intrinsic and grid state.
pub(super) type ProxyMarkersA<'a> = (
    Option<&'a FlexContainerNode>,
    Option<&'a FlexChildKind>,
    Option<&'a PassThroughNode>,
    Option<&'a StackNode>,
    Option<&'a StackChildNode>,
    Option<&'a PositionedNode>,
    Option<&'a AlignNode>,
    Option<&'a AspectRatioNode>,
    Option<&'a WrapNode>,
    Option<&'a FittedBoxNode>,
    Option<&'a IntrinsicNode>,
    Option<&'a GridNode>,
    Option<&'a StackAlignmentNode>,
    Option<&'a CustomAlignmentNode>,
);

/// Runtime layout markers mirrored into proxy clones (group B): sizing,
/// escape boxes, fill records (source-only bookkeeping) and overflow bars.
pub(super) type ProxyMarkersB<'a> = (
    Option<&'a SizedBoxNode>,
    Option<&'a LimitedBoxNode>,
    Option<&'a ConstrainedBoxNode>,
    Option<&'a FractionalSizedBoxNode>,
    Option<&'a OverflowBoxNode>,
    Option<&'a SizedOverflowBoxNode>,
    Option<&'a UnconstrainedBoxNode>,
    Option<&'a ConstraintsTransformBoxNode>,
    Option<&'a FlexFillNode>,
    Option<&'a StackFillNode>,
    Option<&'a OverflowBarNode>,
    Option<&'a IgnoreBaselineNode>,
    Option<&'a ContainerFill>,
);

/// Marks a hidden top-level proxy host spawned by
/// [`sync_table_runtime_system`](super::sync_table_runtime_system) to
/// measure one cell untightened. The host's single child is the cell's
/// layout-only clone; the record exists so orphaned hosts (their source
/// cell or table despawned) are swept instead of leaking into the layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct TableProxyHost {
    /// The measured cell this host's clone mirrors.
    pub(super) source: Entity,
}

/// The style and markers a proxy received from its source, before the
/// `PostLayout` passes priced it.
///
/// Comparing the source with this record instead of the priced proxy
/// tells whether the source changed.
#[derive(Debug, Clone, PartialEq, Component)]
pub struct ProxyShape {
    /// Normalized style of the source.
    node: Node,
    /// Markers of the source without runtime-owned records.
    markers: SourceMarkers,
}

/// The proxies of one cell, collected by [`sync_proxy_subtree`].
#[derive(Default)]
struct ProxySync {
    /// Every proxy with a `Node` and the shape its source asks for.
    shapes: Vec<(Entity, ProxyShape)>,
    /// Whether any part of the source changed since the last sync.
    changed: bool,
}

/// Owned snapshot of one source entity's runtime markers (queried
/// immutably so node normalization and marker insertion share one read).
#[derive(Debug, Clone, Default, PartialEq)]
struct SourceMarkers {
    flex_container: Option<FlexContainerNode>,
    flex_child: Option<FlexChildKind>,
    pass_through: Option<PassThroughNode>,
    stack: Option<StackNode>,
    stack_child: Option<StackChildNode>,
    positioned: Option<PositionedNode>,
    align: Option<AlignNode>,
    aspect_ratio: Option<AspectRatioNode>,
    wrap: Option<WrapNode>,
    fitted: Option<FittedBoxNode>,
    intrinsic: Option<IntrinsicNode>,
    grid: Option<GridNode>,
    stack_alignment: Option<StackAlignmentNode>,
    custom_alignment: Option<CustomAlignmentNode>,
    sized_box: Option<SizedBoxNode>,
    limited: Option<LimitedBoxNode>,
    constrained: Option<ConstrainedBoxNode>,
    fractional: Option<FractionalSizedBoxNode>,
    overflow_box: Option<OverflowBoxNode>,
    sized_overflow: Option<SizedOverflowBoxNode>,
    unconstrained: Option<UnconstrainedBoxNode>,
    transformed: Option<ConstraintsTransformBoxNode>,
    flex_fill: Option<FlexFillNode>,
    stack_fill: Option<StackFillNode>,
    overflow_bar: Option<OverflowBarNode>,
    ignore_baseline: Option<IgnoreBaselineNode>,
    container_fill: Option<ContainerFill>,
}

/// Source-marker lookup for one subtree entity.
fn markers_of(
    entity: Entity,
    markers_a: &Query<ProxyMarkersA<'_>>,
    markers_b: &Query<ProxyMarkersB<'_>>,
) -> SourceMarkers {
    let Ok((
        flex_container,
        flex_child,
        pass_through,
        stack,
        stack_child,
        positioned,
        align,
        aspect_ratio,
        wrap,
        fitted,
        intrinsic,
        grid,
        stack_alignment,
        custom_alignment,
    )) = markers_a.get(entity)
    else {
        return SourceMarkers::default();
    };
    let Ok((
        sized_box,
        limited,
        constrained,
        fractional,
        overflow_box,
        sized_overflow,
        unconstrained,
        transformed,
        flex_fill,
        stack_fill,
        overflow_bar,
        ignore_baseline,
        container_fill,
    )) = markers_b.get(entity)
    else {
        return SourceMarkers::default();
    };
    SourceMarkers {
        flex_container: flex_container.copied(),
        flex_child: flex_child.copied(),
        pass_through: pass_through.copied(),
        stack: stack.copied(),
        stack_child: stack_child.copied(),
        positioned: positioned.copied(),
        align: align.copied(),
        aspect_ratio: aspect_ratio.copied(),
        wrap: wrap.copied(),
        fitted: fitted.copied(),
        intrinsic: intrinsic.copied(),
        grid: grid.copied(),
        stack_alignment: stack_alignment.copied(),
        custom_alignment: custom_alignment.copied(),
        sized_box: sized_box.copied(),
        limited: limited.copied(),
        constrained: constrained.copied(),
        fractional: fractional.copied(),
        overflow_box: overflow_box.copied(),
        sized_overflow: sized_overflow.copied(),
        unconstrained: unconstrained.copied(),
        transformed: transformed.cloned(),
        flex_fill: flex_fill.copied(),
        stack_fill: stack_fill.copied(),
        overflow_bar: overflow_bar.copied(),
        ignore_baseline: ignore_baseline.copied(),
        container_fill: container_fill.copied(),
    }
}

/// How a proxy child's position and runtime alignment insets are
/// normalized against its parent's mirrored marker state.
#[derive(Debug, Clone, Copy, Default)]
enum ChildPositioning {
    /// Keep the copied placement and insets.
    #[default]
    Keep,
    /// The first child of a custom-aligned `Align` was made absolute by
    /// the sizing pass; restore its relative spawn position.
    Relative,
    /// Parent is a stack clone: non-positioned children become relative
    /// grid items so the proxy measures the widest child without relying
    /// on a runtime stack fill that the next mirror pass overwrites
    /// (WP-29-1/C-L22).
    StackItem,
    /// Parent carries runtime custom-alignment offsets on its direct
    /// children; release the copied relative insets (WP-29-1).
    ClearInsets,
}

/// Per-child runtime-state restorations derived from the parent's
/// marker records.
#[derive(Debug, Clone, Copy, Default)]
struct ChildRestore {
    /// Position/inset restoration for this child.
    positioning: ChildPositioning,
    /// The child of an `AspectRatio` received tight pixel stamps from
    /// the ratio pass; release them for unbounded measurement.
    aspect_child: bool,
    /// The inner probe of an `IntrinsicWidth`/`IntrinsicHeight` carries
    /// the parent's last tight stamps on its intrinsic axis.
    intrinsic_inner_width: Option<f32>,
    intrinsic_inner_height: Option<f32>,
    /// The inner node of a `FractionallySizedBox` carries the last pixel
    /// extent the sizing pass wrote; restore its percentage factor.
    fractional_inner: Option<(Option<f32>, Option<f32>)>,
}

/// Whether `current` is the pixel value `recorded` (within the exact
/// comparison epsilon every runtime pass shares).
fn px_matches(current: Val, recorded: Option<f32>) -> bool {
    matches!(
        (current, recorded),
        (Val::Px(px), Some(value)) if (px - value).abs() <= EXACT_F32_EPSILON
    )
}

/// Releases a recorded runtime-owned pixel extent back to `auto`.
fn clear_owned_extent(current: &mut Val, recorded: Option<f32>) {
    if px_matches(*current, recorded) {
        *current = Val::Auto;
    }
}

/// Releases a recorded runtime-owned pixel bound back to `auto`.
fn clear_owned_bound(current: &mut Val, recorded: Option<f32>) {
    if px_matches(*current, recorded) {
        *current = Val::Auto;
    }
}

/// Releases relative insets stamped by a runtime alignment pass.
const fn clear_runtime_insets(node: &mut Node) {
    node.left = Val::Auto;
    node.right = Val::Auto;
    node.top = Val::Auto;
    node.bottom = Val::Auto;
}

/// Restores a child made absolute by the runtime custom-align pass to
/// the relative position its widget spawned with.
const fn restore_relative_position(node: &mut Node) {
    if matches!(node.position_type, PositionType::Absolute) {
        node.position_type = PositionType::Relative;
        node.left = Val::Auto;
        node.right = Val::Auto;
        node.top = Val::Auto;
        node.bottom = Val::Auto;
    }
}

/// Clears a tight-or-full aspect-ratio child bound back to `auto` so
/// the proxy measures the child's intrinsic size, not the real column.
const fn clear_aspect_child_bound(value: &mut Val) {
    match *value {
        Val::Px(_) => *value = Val::Auto,
        Val::Percent(percent) if (percent - 100.0).abs() <= EXACT_F32_EPSILON => {
            *value = Val::Auto;
        }
        _ => {}
    }
}

/// Restores runtime-owned fields of one cloned [`Node`] using the
/// source entity's marker records (module docs).
#[allow(
    clippy::too_many_lines,
    reason = "the normalization is one marker-by-marker mirror table; splitting it would duplicate the dispatch for each marker"
)]
fn normalize_node(
    node: &mut Node,
    markers: &SourceMarkers,
    is_cell_root: bool,
    recorded_min: Option<f32>,
    recorded_max: Option<f32>,
    restore: ChildRestore,
) {
    if is_cell_root {
        node.position_type = PositionType::Relative;
        node.margin = UiRect::default();
        if px_matches(node.min_width, recorded_min) {
            node.min_width = Val::Auto;
        }
        if px_matches(node.max_width, recorded_max) {
            node.max_width = Val::Auto;
        }
    }
    match restore.positioning {
        ChildPositioning::Keep => {}
        ChildPositioning::Relative => restore_relative_position(node),
        ChildPositioning::StackItem => {
            if markers.positioned.is_none()
                && !markers.stack_child.is_some_and(|marker| marker.positioned)
            {
                node.position_type = PositionType::Relative;
                clear_runtime_insets(node);
            }
        }
        ChildPositioning::ClearInsets => clear_runtime_insets(node),
    }
    if restore.aspect_child && matches!(node.position_type, PositionType::Relative) {
        clear_aspect_child_bound(&mut node.min_width);
        clear_aspect_child_bound(&mut node.max_width);
        clear_aspect_child_bound(&mut node.min_height);
        clear_aspect_child_bound(&mut node.max_height);
    }
    clear_owned_bound(&mut node.min_width, restore.intrinsic_inner_width);
    clear_owned_bound(&mut node.max_width, restore.intrinsic_inner_width);
    clear_owned_bound(&mut node.min_height, restore.intrinsic_inner_height);
    clear_owned_bound(&mut node.max_height, restore.intrinsic_inner_height);
    if let Some((width_factor, height_factor)) = restore.fractional_inner {
        node.width = width_factor.map_or(Val::Auto, |factor| Val::Percent(factor * 100.0));
        node.height = height_factor.map_or(Val::Auto, |factor| Val::Percent(factor * 100.0));
    }
    if let Some(fill) = &markers.flex_fill {
        clear_owned_extent(&mut node.width, fill.width);
        clear_owned_extent(&mut node.height, fill.height);
    }
    if let Some(fill) = &markers.stack_fill {
        clear_owned_extent(&mut node.width, fill.width);
        clear_owned_extent(&mut node.height, fill.height);
    }
    if let Some(marker) = &markers.align {
        clear_owned_extent(&mut node.width, marker.applied_width);
        clear_owned_extent(&mut node.height, marker.applied_height);
        if marker.expand_width && node.width == Val::Percent(100.0) {
            node.width = Val::Auto;
        }
        if marker.expand_height && node.height == Val::Percent(100.0) {
            node.height = Val::Auto;
        }
    }
    if let Some(marker) = &markers.aspect_ratio {
        clear_owned_extent(&mut node.width, marker.applied_width);
        clear_owned_extent(&mut node.height, marker.applied_height);
        if node.aspect_ratio.is_none() && marker.ratio.is_finite() && marker.ratio > 0.0 {
            node.aspect_ratio = Some(marker.ratio);
        }
    }
    if let Some(marker) = &markers.wrap {
        clear_owned_bound(&mut node.min_width, marker.applied_min_width);
        clear_owned_bound(&mut node.max_width, marker.applied_max_width);
        clear_owned_bound(&mut node.min_height, marker.applied_min_height);
        clear_owned_bound(&mut node.max_height, marker.applied_max_height);
    }
    if let Some(marker) = &markers.fitted {
        clear_owned_extent(&mut node.width, marker.applied_width);
        clear_owned_extent(&mut node.height, marker.applied_height);
    }
    if let Some(marker) = &markers.intrinsic {
        clear_owned_extent(&mut node.width, marker.applied_width);
        clear_owned_extent(&mut node.height, marker.applied_height);
    }
    if let Some(marker) = &markers.fractional {
        clear_owned_bound(&mut node.max_width, marker.applied_outer_max_width);
        clear_owned_bound(&mut node.max_height, marker.applied_outer_max_height);
    }
    if let Some(marker) = &markers.overflow_box {
        clear_owned_extent(&mut node.width, marker.applied_width);
        clear_owned_extent(&mut node.height, marker.applied_height);
    }
    if let Some(marker) = &markers.sized_overflow {
        clear_owned_extent(&mut node.width, marker.applied_width);
        clear_owned_extent(&mut node.height, marker.applied_height);
    }
    if let Some(marker) = &markers.unconstrained {
        clear_owned_extent(&mut node.width, marker.applied_width);
        clear_owned_extent(&mut node.height, marker.applied_height);
    }
    if let Some(marker) = &markers.transformed {
        clear_owned_extent(&mut node.width, marker.applied_width);
        clear_owned_extent(&mut node.height, marker.applied_height);
    }
    if markers.stack.is_some() {
        // Intrinsic width of a stack is its widest non-positioned child
        // (`rendering/stack.dart` › `_computeSize`): a single-column grid
        // of relative children prices exactly that, whereas the real
        // absolute stack needs a runtime fill the mirror pass cannot keep
        // across frames (WP-29-1/C-L22).
        node.display = Display::Grid;
        node.grid_template_columns = vec![RepeatedGridTrack::auto(1_u16)];
        node.grid_template_rows.clear();
        node.justify_content = JustifyContent::Start;
        node.align_items = AlignItems::Start;
    }
    if let Some(marker) = &markers.overflow_bar {
        if marker.width_is_runtime_fill && node.width == Val::Percent(100.0) {
            node.width = Val::Auto;
        }
        // The proxy forces `horizontal = true`; reset the copied Node to
        // the matching horizontal row layout so a bar whose source cell
        // was in the vertical overflow layout measures its single-line
        // row width (`overflow_bar.dart:392-415`, WP-29-1/C-L24).
        let mut horizontal = *marker;
        horizontal.width_is_runtime_fill = false;
        horizontal.apply_horizontal(node);
    }
    if let Some(fill) = &markers.container_fill {
        if fill.width && node.width == Val::Percent(100.0) {
            node.width = Val::Auto;
        }
        if fill.height && node.height == Val::Percent(100.0) {
            node.height = Val::Auto;
        }
    }
}

/// Inserts `desired` on `proxy` only when it differs from the marker
/// the clone already carries: an unconditional insert ticks change
/// detection, so idle measuring copies re-priced every frame
/// (issue #57).
fn insert_marker_if_neq<T>(
    commands: &mut Commands,
    proxy: Entity,
    desired: Option<T>,
    current: Option<T>,
) where
    T: Component + PartialEq,
{
    if let Some(desired) = desired
        && current.as_ref() != Some(&desired)
    {
        commands.entity(proxy).insert(desired);
    }
}

impl SourceMarkers {
    /// The markers a proxy starts with: runtime-owned records are reset,
    /// so the `PostLayout` passes price them in the proxy's unbounded
    /// interval.
    fn proxied(mut self) -> Self {
        if let Some(marker) = &mut self.align {
            marker.applied_width = None;
            marker.applied_height = None;
            marker.custom_position_applied = false;
            if matches!(marker.alignment, Alignment::Custom { .. }) {
                // Intrinsics of RenderPositionedBox ignore alignment offsets;
                // a discrete alignment keeps the proxy child in flex flow.
                marker.alignment = Alignment::TopLeft;
            }
        }
        if let Some(marker) = &mut self.aspect_ratio {
            marker.applied_width = None;
            marker.applied_height = None;
            // The proxy's incoming interval is intentionally unbounded; take
            // the render object's native-ratio fallback instead of the
            // born-unbounded assertion (`runtime_sizing`).
            marker.has_been_priced = true;
        }
        self.wrap = self.wrap.map(|_| WrapNode::default());
        if let Some(marker) = &mut self.fitted {
            marker.applied_width = None;
            marker.applied_height = None;
        }
        if let Some(marker) = &mut self.intrinsic {
            marker.applied_width = None;
            marker.applied_height = None;
            marker.applied_inner_width = None;
            marker.applied_inner_height = None;
        }
        self.stack_alignment = self.stack_alignment.map(StackAlignmentNode::proxied);
        self.custom_alignment = self.custom_alignment.map(CustomAlignmentNode::proxied);
        if let Some(marker) = &mut self.fractional {
            marker.applied_outer_max_width = None;
            marker.applied_outer_max_height = None;
        }
        if let Some(marker) = &mut self.overflow_box {
            marker.applied_width = None;
            marker.applied_height = None;
        }
        if let Some(marker) = &mut self.sized_overflow {
            marker.applied_width = None;
            marker.applied_height = None;
        }
        if let Some(marker) = &mut self.unconstrained {
            marker.applied_width = None;
            marker.applied_height = None;
        }
        if let Some(marker) = &mut self.transformed {
            marker.applied_width = None;
            marker.applied_height = None;
        }
        if let Some(marker) = &mut self.overflow_bar {
            marker.horizontal = true;
            marker.width_is_runtime_fill = false;
        }
        // The fill records only describe the source.
        self.flex_fill = None;
        self.stack_fill = None;
        self.container_fill = None;
        self
    }
}

/// Inserts the markers that differ from the ones `proxy` already carries.
fn insert_markers(
    commands: &mut Commands,
    proxy: Entity,
    markers: SourceMarkers,
    current: SourceMarkers,
) {
    macro_rules! insert {
        ($($field:ident),+ $(,)?) => {
            $(insert_marker_if_neq(commands, proxy, markers.$field, current.$field);)+
        };
    }
    insert!(
        flex_container,
        flex_child,
        pass_through,
        stack,
        stack_child,
        positioned,
        align,
        aspect_ratio,
        wrap,
        fitted,
        intrinsic,
        grid,
        stack_alignment,
        custom_alignment,
        sized_box,
        limited,
        constrained,
        fractional,
        overflow_box,
        sized_overflow,
        unconstrained,
        transformed,
        overflow_bar,
        ignore_baseline,
    );
}

/// Gives `proxy` the unpriced style and markers of its source again.
fn reset_proxy(
    commands: &mut Commands,
    proxy: Entity,
    shape: ProxyShape,
    nodes: &Query<&mut Node>,
    markers_a: &Query<ProxyMarkersA<'_>>,
    markers_b: &Query<ProxyMarkersB<'_>>,
) {
    if !nodes.get(proxy).is_ok_and(|current| *current == shape.node) {
        commands.entity(proxy).insert(shape.node.clone());
    }
    let current = markers_of(proxy, markers_a, markers_b);
    insert_markers(commands, proxy, shape.markers.clone(), current);
    commands.entity(proxy).insert(shape);
}

/// Spawns one hidden unbounded proxy host for `source` plus the clone
/// root the cell subtree is mirrored into, returning both entities (the
/// host is stored on the table's [`TableNode`](super::TableNode)).
fn spawn_proxy_host(commands: &mut Commands, source: Entity, mode: ProxyMode) -> (Entity, Entity) {
    let column = match mode {
        ProxyMode::MaxContent => RepeatedGridTrack::max_content(1_u16),
        ProxyMode::MinContent => RepeatedGridTrack::min_content(1_u16),
    };
    let host_style = Node {
        display: Display::Grid,
        grid_template_columns: vec![column],
        position_type: PositionType::Absolute,
        ..Default::default()
    };
    let host = commands
        .spawn((
            host_style,
            Visibility::Hidden,
            Pickable::IGNORE,
            PassThroughNode,
            TableProxyHost { source },
        ))
        .id();
    let clone_root = commands.spawn((Visibility::Hidden, Pickable::IGNORE)).id();
    commands.entity(host).add_child(clone_root);
    (host, clone_root)
}

/// Whether an existing proxy [`TextLayout`] already matches the
/// desired one (`TextLayout` has no derived equality; its two fields
/// are the whole value).
fn layout_matches(current: Option<&TextLayout>, desired: TextLayout) -> bool {
    current.is_some_and(|existing| {
        existing.justify == desired.justify && existing.linebreak == desired.linebreak
    })
}

/// Whether an existing proxy [`ImageNode`] already matches the source
/// one (`ImageNode` has no derived equality; every field compares).
fn image_matches(current: Option<&ImageNode>, desired: &ImageNode) -> bool {
    current.is_some_and(|existing| {
        existing.color == desired.color
            && existing.image == desired.image
            && existing.texture_atlas == desired.texture_atlas
            && existing.flip_x == desired.flip_x
            && existing.flip_y == desired.flip_y
            && existing.rect == desired.rect
            && existing.image_mode == desired.image_mode
            && existing.visual_box == desired.visual_box
    })
}

/// Copies the text and image components of `source` that differ on `proxy`.
/// Returns whether anything differed or the source was measured again.
fn sync_leaf_parts(
    commands: &mut Commands,
    source: Entity,
    proxy: Entity,
    mode: ProxyMode,
    proxy_parts: &Query<ProxyParts<'_>>,
) -> bool {
    let Ok((text, font, layout, spacing, line_height, image, span, fill, size, _)) =
        proxy_parts.get(source)
    else {
        return false;
    };
    // A loaded font or image changes the size without changing the source.
    let mut changed = size.is_some_and(|size| size.is_changed());
    let (
        current_text,
        current_font,
        current_layout,
        current_spacing,
        current_line_height,
        current_image,
        current_span,
        current_fill,
        _,
        _,
    ) = proxy_parts.get(proxy).unwrap_or_default();
    if let Some(text) = text {
        if current_text != Some(text) {
            commands.entity(proxy).insert(text.clone());
            changed = true;
        }
        let mut desired_layout = layout.copied().unwrap_or_default();
        desired_layout.linebreak = mode.linebreak();
        if !layout_matches(current_layout, desired_layout) {
            commands.entity(proxy).insert(desired_layout);
            changed = true;
        }
    }
    if let Some(span) = span
        && current_span.is_none_or(|current| current.0 != span.0)
    {
        commands.entity(proxy).insert(span.clone());
        changed = true;
    }
    if text.is_some() || span.is_some() {
        if let Some(font) = font
            && current_font != Some(font)
        {
            commands.entity(proxy).insert(font.clone());
            changed = true;
        }
        if let Some(spacing) = spacing
            && current_spacing != Some(spacing)
        {
            commands.entity(proxy).insert(*spacing);
            changed = true;
        }
        if let Some(line_height) = line_height
            && current_line_height != Some(line_height)
        {
            commands.entity(proxy).insert(*line_height);
            changed = true;
        }
    }
    if let Some(image) = image {
        if !image_matches(current_image, image) {
            commands.entity(proxy).insert(image.clone());
            changed = true;
        }
        // Bevy does not measure images that fill their node, see
        // `sync_fill_image_content_size_system`.
        if fill && !current_fill {
            commands.entity(proxy).insert(UiImageFillMarker::default());
            changed = true;
        }
    }
    changed
}

/// Mirrors the text spans below a text, which have no `Node`.
fn sync_proxy_spans(
    commands: &mut Commands,
    source: Entity,
    proxy: Entity,
    mode: ProxyMode,
    children: &Query<&Children>,
    proxy_parts: &Query<ProxyParts<'_>>,
) -> bool {
    let mut changed = sync_leaf_parts(commands, source, proxy, mode, proxy_parts);
    let source_kids = children.get(source).map_or(&[][..], |kids| &kids[..]);
    let proxy_kids = children.get(proxy).map_or(&[][..], |kids| &kids[..]);
    changed |= source_kids.len() != proxy_kids.len();
    for (index, source_child) in source_kids.iter().enumerate() {
        let proxy_child = proxy_kids.get(index).copied().unwrap_or_else(|| {
            let child = commands.spawn_empty().id();
            commands.entity(proxy).add_child(child);
            child
        });
        changed |= sync_proxy_spans(
            commands,
            *source_child,
            proxy_child,
            mode,
            children,
            proxy_parts,
        );
    }
    for stale in proxy_kids.iter().skip(source_kids.len()) {
        commands.entity(*stale).despawn();
    }
    changed
}

/// Mirrors the layout-only shape of `source`'s subtree into the proxy
/// entity `proxy` (module docs): collects the normalized `Node` style and
/// the runtime layout markers with their stamps reset in `sync`, and
/// copies the text/image components of [`ProxyParts`], recursing into
/// children positionally — extra proxy children are despawned, missing
/// ones are spawned. The text clone's line-break mode distinguishes the
/// two intrinsic probes: `NoWrap` for the max-content probe,
/// `WordBoundary` for the wrapped min-content probe.
#[allow(
    clippy::too_many_arguments,
    reason = "the proxy mirror threads the layout query set explicitly, like `parent_probe` itself"
)]
#[allow(
    clippy::too_many_lines,
    reason = "the recursive mirror is one shape copy: node normalization, marker insertion, leaf parts, and positional child sync share the same source/proxy pair"
)]
fn sync_proxy_subtree(
    commands: &mut Commands,
    sync: &mut ProxySync,
    source: Entity,
    proxy: Entity,
    is_cell_root: bool,
    recorded_min: Option<f32>,
    recorded_max: Option<f32>,
    mode: ProxyMode,
    restore: ChildRestore,
    children: &Query<&Children>,
    nodes: &Query<&mut Node>,
    proxy_parts: &Query<ProxyParts<'_>>,
    markers_a: &Query<ProxyMarkersA<'_>>,
    markers_b: &Query<ProxyMarkersB<'_>>,
) {
    let Some(mut node_clone) = nodes.get(source).ok().cloned() else {
        sync.changed |= sync_proxy_spans(commands, source, proxy, mode, children, proxy_parts);
        return;
    };
    let source_markers = markers_of(source, markers_a, markers_b);
    // The minimum width of an `IntrinsicWidth` is its maximum width
    // (`RenderIntrinsicWidth.computeMinIntrinsicWidth`), so its text never
    // wraps.
    let mode = match &source_markers.intrinsic {
        Some(marker) if marker.axis == IntrinsicAxis::Width => ProxyMode::MaxContent,
        _ => mode,
    };
    normalize_node(
        &mut node_clone,
        &source_markers,
        is_cell_root,
        recorded_min,
        recorded_max,
        restore,
    );
    let shape = ProxyShape {
        node: node_clone,
        markers: source_markers.clone().proxied(),
    };
    sync.changed |= !proxy_parts
        .get(proxy)
        .is_ok_and(|(.., current)| current == Some(&shape));
    sync.shapes.push((proxy, shape));
    sync.changed |= sync_leaf_parts(commands, source, proxy, mode, proxy_parts);
    let source_kids: Vec<Entity> = children
        .get(source)
        .map_or_else(|_| Vec::new(), |kids| kids.iter().copied().collect());
    let proxy_kids: Vec<Entity> = children
        .get(proxy)
        .map_or_else(|_| Vec::new(), |kids| kids.iter().copied().collect());
    sync.changed |= source_kids.len() != proxy_kids.len();
    let aspect_child = source_markers.aspect_ratio.is_some();
    let child_positioning = if source_markers.stack.is_some() {
        ChildPositioning::StackItem
    } else if source_markers.custom_alignment.is_some() {
        ChildPositioning::ClearInsets
    } else {
        ChildPositioning::Keep
    };
    for (index, source_child) in source_kids.iter().enumerate() {
        let mut child_restore = ChildRestore {
            aspect_child,
            positioning: child_positioning,
            ..ChildRestore::default()
        };
        if index == 0 {
            if let Some(align) = &source_markers.align
                && align.custom_position_applied
                && matches!(align.alignment, Alignment::Custom { .. })
            {
                child_restore.positioning = ChildPositioning::Relative;
            }
            if let Some(intrinsic) = &source_markers.intrinsic {
                child_restore.intrinsic_inner_width = intrinsic.applied_inner_width;
                child_restore.intrinsic_inner_height = intrinsic.applied_inner_height;
            }
            if let Some(fractional) = &source_markers.fractional {
                child_restore.fractional_inner =
                    Some((fractional.width_factor, fractional.height_factor));
            }
        }
        if let Some(proxy_child) = proxy_kids.get(index).copied() {
            sync_proxy_subtree(
                commands,
                sync,
                *source_child,
                proxy_child,
                false,
                None,
                None,
                mode,
                child_restore,
                children,
                nodes,
                proxy_parts,
                markers_a,
                markers_b,
            );
        } else {
            let proxy_child = commands.spawn((Visibility::Hidden, Pickable::IGNORE)).id();
            commands.entity(proxy).add_child(proxy_child);
            sync_proxy_subtree(
                commands,
                sync,
                *source_child,
                proxy_child,
                false,
                None,
                None,
                mode,
                child_restore,
                children,
                nodes,
                proxy_parts,
                markers_a,
                markers_b,
            );
        }
    }
    for stale in proxy_kids.iter().skip(source_kids.len()) {
        commands.entity(*stale).despawn();
    }
}

/// The untightened measured width of the clone under `host`, if the
/// proxy has been laid out at all (its clone root carries a
/// `ComputedNode`). The source cell's margin is *not* included; the
/// caller re-adds it against the table's percent base.
pub(super) fn proxy_measured(
    host: Entity,
    children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
) -> Option<f32> {
    let clone_root = children.get(host).ok()?.iter().next().copied()?;
    let clone_computed = computed.get(clone_root).ok()?;
    Some(logical_size(clone_computed, RuntimeAxis::Width))
}

/// Synchronizes one cell's proxy host for one intrinsic mode (spawning
/// a fresh host/clone when the slot is empty or points at another cell),
/// mirroring the source subtree and returning the host entity for the
/// slot (the caller stores it only on difference, so idle frames do
/// not tick the table record — issue #57).
#[allow(
    clippy::too_many_arguments,
    reason = "the per-cell proxy sync threads the table pass query set explicitly, like `sync_proxy_subtree`"
)]
pub(super) fn sync_cell_proxy(
    commands: &mut Commands,
    source: Entity,
    recorded_min: Option<f32>,
    recorded_max: Option<f32>,
    slot: Option<Entity>,
    mode: ProxyMode,
    host_source: &HashMap<Entity, Entity>,
    children: &Query<&Children>,
    nodes: &Query<&mut Node>,
    proxy_parts: &Query<ProxyParts<'_>>,
    markers_a: &Query<ProxyMarkersA<'_>>,
    markers_b: &Query<ProxyMarkersB<'_>>,
) -> Entity {
    let (host, fresh_clone) = match slot {
        Some(existing) if host_source.get(&existing).copied() == Some(source) => (existing, None),
        Some(stale) => {
            if host_source.contains_key(&stale) {
                commands.entity(stale).despawn();
            }
            let (host, clone) = spawn_proxy_host(commands, source, mode);
            (host, Some(clone))
        }
        None => {
            let (host, clone) = spawn_proxy_host(commands, source, mode);
            (host, Some(clone))
        }
    };
    let clone_root = fresh_clone.or_else(|| {
        children
            .get(host)
            .ok()
            .and_then(|kids| kids.iter().next().copied())
            .or_else(|| {
                let clone = commands.spawn((Visibility::Hidden, Pickable::IGNORE)).id();
                commands.entity(host).add_child(clone);
                Some(clone)
            })
    });
    if let Some(clone_root) = clone_root {
        let mut sync = ProxySync::default();
        sync_proxy_subtree(
            commands,
            &mut sync,
            source,
            clone_root,
            true,
            recorded_min,
            recorded_max,
            mode,
            ChildRestore::default(),
            children,
            nodes,
            proxy_parts,
            markers_a,
            markers_b,
        );
        // The passes price the whole copy again as soon as one part of the
        // cell changed. Otherwise the copy keeps its priced layout, so an
        // idle table does not lay it out again every frame.
        if sync.changed {
            for (proxy, shape) in sync.shapes {
                reset_proxy(commands, proxy, shape, nodes, markers_a, markers_b);
            }
        }
    }
    host
}

/// Re-aligns one proxy slot vector with the table's current cell count:
/// stale hosts beyond the new length are despawned (orphaned hosts were
/// already swept by the table pass), missing slots are appended as
/// `None`.
pub(super) fn resize_proxy_slots(
    commands: &mut Commands,
    slots: &mut Vec<Option<Entity>>,
    cell_count: usize,
    host_source: &HashMap<Entity, Entity>,
) {
    if slots.len() > cell_count {
        for stale in slots.drain(cell_count..).flatten() {
            if host_source.contains_key(&stale) {
                commands.entity(stale).despawn();
            }
        }
    } else if slots.len() < cell_count {
        slots.resize(cell_count, None);
    }
}

#[cfg(test)]
mod tests {
    use super::{ChildRestore, SourceMarkers, normalize_node};
    use crate::layout::{
        MainAxisAlignment, OverflowBarAlignment, OverflowBarNode, TextDirection, VerticalDirection,
    };
    use bevy::ui::{AlignItems, AlignSelf, FlexDirection, JustifyContent, Node, Val};

    #[test]
    fn overflow_bar_proxy_reset_uses_horizontal_row_fields() {
        // A source bar captured in the vertical overflow layout must be
        // measured as its single-line horizontal row
        // (`overflow_bar.dart:392-415`, WP-29-1/C-L24).
        let mut node = Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexEnd,
            align_self: AlignSelf::Stretch,
            justify_content: JustifyContent::FlexStart,
            column_gap: Val::Px(0.0),
            row_gap: Val::Px(6.0),
            width: Val::Percent(100.0),
            ..Node::default()
        };
        let markers = SourceMarkers {
            overflow_bar: Some(OverflowBarNode {
                spacing: 8.0,
                alignment: Some(MainAxisAlignment::End),
                overflow_spacing: 6.0,
                overflow_alignment: OverflowBarAlignment::End,
                overflow_direction: VerticalDirection::Down,
                text_direction: TextDirection::Rtl,
                horizontal: false,
                width_is_runtime_fill: true,
            }),
            ..SourceMarkers::default()
        };

        normalize_node(
            &mut node,
            &markers,
            false,
            None,
            None,
            ChildRestore::default(),
        );

        assert_eq!(node.width, Val::Auto, "runtime 100% width released");
        assert_eq!(node.flex_direction, FlexDirection::RowReverse);
        assert_eq!(node.align_items, AlignItems::Center);
        assert_eq!(node.align_self, AlignSelf::Auto);
        assert_eq!(node.justify_content, JustifyContent::FlexEnd);
        assert_eq!(node.column_gap, Val::Px(8.0));
        assert_eq!(node.row_gap, Val::Px(0.0));
    }
}
