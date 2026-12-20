//! Translation of [`Md3LayoutSpec`] into native [`bevy::ui::Node`] properties.

use bevy::platform::collections::HashMap;

use bevy::ecs::entity::Entity;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::Changed;
use bevy::ecs::system::{Commands, Local, Query};
use bevy::ui::{
    AlignItems, FlexDirection, FlexWrap, JustifyContent, Node, Overflow, UiRect, Val, ZIndex,
};
use bevy_ui_foundation::{
    FlexChildKind, FlexContainerNode, LimitedBoxNode, OverflowBarNode, ScrollViewState, StackNode,
};

use crate::core::layout::{
    Md3Align, Md3Direction, Md3EdgeInsets, Md3LayoutSpec, Md3Overflow, Md3SizeMode,
};

/// Applies changed [`Md3LayoutSpec`] components to the entity's [`Node`].
///
/// The system preserves visual properties that were configured independently (background,
/// border radius, borders, ...) and only writes the fields owned by the layout specification.
/// A scrollable spec only maps to the node's scroll `Overflow`: this system never inserts
/// Bevy's stock `ScrollArea`, whose phase-blind wheel observer writes `ScrollPosition`
/// directly and would fight the foundation wheel/ballistic pipeline (see
/// `bevy_ui_foundation::scroll`). Scrollable entities carry a foundation
/// [`ScrollViewState`] instead, which is the single wheel/drag writer for its
/// `ScrollPosition`; a stale stock `ScrollArea` on such an entity is removed here so
/// exactly one writer remains. Breaking change for hosts that drove spec scrollables
/// through the stock wheel path: spawn the foundation scroll bundle
/// (`ScrollViewState` + `ScrollPosition`) with the spec instead.
///
/// Bounds ownership is tracked per entity: when a spec previously wrote a
/// `Some` bound and the new spec reports `None` for it, the node bound is
/// reset to [`Val::Auto`] (it previously kept the stale pixel bound
/// forever). Bounds that were never spec-owned (configured directly on the
/// node before any spec wrote them) are still preserved untouched. The
/// per-entity records are pruned through
/// [`RemovedComponents<Md3LayoutSpec>`] when the spec component is removed
/// or its entity despawns, so neither map grows with every entity that
/// ever carried a spec (PERF-MD3-01).
///
/// Field ownership (WP-13/A-18, WP-29-1/F-12, see
/// `bevy_ui_foundation::layout`): this apply owns only the spec fields
/// below and runs before layout. It never writes `Node::display`
/// (`Display` belongs to the visibility/runtime layer, so a hidden
/// dialog or sheet stays `Display::None`), and `padding`/`overflow` are
/// only written when the Node still holds the spec-applied value or the
/// corresponding spec field changed explicitly — a runtime mutation of
/// those Node fields is preserved across unrelated spec updates. An
/// entity carrying a foundation runtime marker (`FlexContainerNode`,
/// `StackNode`, `OverflowBarNode`, `LimitedBoxNode`, loose
/// `FlexChildKind`) additionally keeps its runtime-owned fields — the
/// guard built from those markers makes the apply preserve a
/// runtime-filled pixel main-axis/`Stack` extent instead of resetting it
/// to `auto`, skip the `OverflowBar`-owned direction/alignment/gap
/// writes, skip a `LimitedBox`-owned maximum (including its released-bound
/// reset), and leave a loose flex wrapper's `flex_grow` alone.
/// Explicit `Px`/`Percent` spec values still win; the `PostLayout`
/// runtime systems in turn never rewrite an explicit extent.
pub fn apply_bevy_ui_layout_system(
    mut commands: Commands,
    mut specs: Query<
        (
            Entity,
            &Md3LayoutSpec,
            Option<&mut Node>,
            Option<&ScrollViewState>,
        ),
        Changed<Md3LayoutSpec>,
    >,
    runtime_markers: Query<(
        Option<&FlexContainerNode>,
        Option<&StackNode>,
        Option<&FlexChildKind>,
        Option<&OverflowBarNode>,
        Option<&LimitedBoxNode>,
    )>,
    mut previous_bounds: Local<HashMap<Entity, [bool; 4]>>,
    mut previous_specs: Local<HashMap<Entity, Md3LayoutSpec>>,
    mut removed_specs: RemovedComponents<Md3LayoutSpec>,
) {
    // PERF-MD3-01: drop the per-entity records of every entity whose spec
    // was removed (including despawns) before applying any new spec, so
    // the `Local` maps stay bounded by live spec carriers instead of
    // every entity that ever carried one.
    prune_removed_layout_records(
        &mut previous_bounds,
        &mut previous_specs,
        removed_specs.read(),
    );
    for (entity, spec, node, scroll_state) in &mut specs {
        let mut guard = runtime_markers.get(entity).map_or_else(
            |_| SpecRuntimeGuard::default(),
            |(flex, stack, child_kind, overflow_bar, limited)| {
                SpecRuntimeGuard::from_markers(flex, stack, child_kind, overflow_bar, limited)
            },
        );
        let previous_spec = previous_specs.get(&entity).copied();
        if let Some(node_ref) = node.as_deref() {
            // Runtime-owned Node fields: when the node holds a value the
            // spec did not write (a pre-existing value on the first apply
            // or an external runtime edit), preserve it unless the spec
            // field itself changed explicitly since the previous apply.
            let explicit_padding = previous_spec.is_some_and(|prev| prev.padding != spec.padding);
            let explicit_overflow =
                previous_spec.is_some_and(|prev| prev.overflow != spec.overflow);
            // On the first apply a default Node field (`UiRect::ZERO` /
            // `Overflow::visible()`) yields to the spec, while a
            // non-default Node value (runtime/spawn preset) is preserved.
            let first_apply = previous_spec.is_none();
            guard.preserve_padding = node_ref.padding != padding_to_rect(spec.padding)
                && !explicit_padding
                && (!first_apply || node_ref.padding != UiRect::ZERO);
            guard.preserve_overflow = node_ref.overflow != overflow_to_bevy(spec.overflow)
                && !explicit_overflow
                && (!first_apply || node_ref.overflow != Overflow::visible());
        }
        let previous = previous_bounds.entry(entity).or_default();
        if let Some(mut node) = node {
            reset_released_bounds(spec, *previous, &mut node, guard);
            apply_spec_guarded(spec, &mut node, guard);
        } else {
            let mut node = Node::default();
            apply_spec_guarded(spec, &mut node, guard);
            commands.entity(entity).insert(node);
        }
        record_bounds(spec, previous);
        previous_specs.insert(entity, *spec);

        commands
            .entity(entity)
            .insert(ZIndex(spec.z_layer.z_index()));

        // Single-writer guard (WP-2/A-01): a foundation scroll root must
        // never also carry the stock `ScrollArea` wheel observer. The
        // spec apply itself no longer inserts it for any entity.
        if scroll_state.is_some() {
            commands
                .entity(entity)
                .remove::<bevy::ui_widgets::ScrollArea>();
        }
    }
}

/// Removes the layout records of entities whose [`Md3LayoutSpec`] was
/// removed (PERF-MD3-01): both per-entity maps drop the entity, so a
/// despawned or spec-stripped entity leaves no stale record behind.
/// Entities that are not in either map are ignored.
fn prune_removed_layout_records(
    previous_bounds: &mut HashMap<Entity, [bool; 4]>,
    previous_specs: &mut HashMap<Entity, Md3LayoutSpec>,
    removed: impl Iterator<Item = Entity>,
) {
    for entity in removed {
        previous_bounds.remove(&entity);
        previous_specs.remove(&entity);
    }
}

/// Runtime-owned fields present on one entity (WP-13/A-18, WP-29-1/F-12),
/// derived from its foundation runtime markers plus the Node diff;
/// see the system docs.
#[derive(Debug, Clone, Copy, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each bool is one independent marker-owned field group from a distinct foundation marker; grouping them into enums would obscure the per-field guard"
)]
struct SpecRuntimeGuard {
    /// A `FlexContainerNode` fills this (row) main-axis extent.
    flex_main_axis_width: bool,
    /// A `FlexContainerNode` fills this (column) main-axis extent.
    flex_main_axis_height: bool,
    /// A `StackNode` owns both extents on its `auto` axes.
    stack: bool,
    /// An `OverflowBarNode` owns direction/alignment/gaps.
    overflow_bar: bool,
    /// A `LimitedBoxNode` cap owns `max_width`.
    limited_max_width: bool,
    /// A `LimitedBoxNode` cap owns `max_height`.
    limited_max_height: bool,
    /// A loose `FlexChildKind` wrapper owns `flex_grow`.
    loose_flex_child: bool,
    /// The Node's padding is runtime-owned and must not be reset by an
    /// unchanged spec.
    preserve_padding: bool,
    /// The Node's overflow is runtime-owned and must not be reset by an
    /// unchanged spec.
    preserve_overflow: bool,
}

impl SpecRuntimeGuard {
    /// Builds the guard from one entity's runtime markers.
    fn from_markers(
        flex: Option<&FlexContainerNode>,
        stack: Option<&StackNode>,
        child_kind: Option<&FlexChildKind>,
        overflow_bar: Option<&OverflowBarNode>,
        limited: Option<&LimitedBoxNode>,
    ) -> Self {
        let (flex_main_axis_width, flex_main_axis_height) =
            flex.map_or((false, false), |marker| match marker.direction {
                FlexDirection::Row | FlexDirection::RowReverse => (true, false),
                FlexDirection::Column | FlexDirection::ColumnReverse => (false, true),
            });
        Self {
            flex_main_axis_width,
            flex_main_axis_height,
            stack: stack.is_some(),
            overflow_bar: overflow_bar.is_some(),
            limited_max_width: limited.is_some_and(|marker| marker.max_width.is_some()),
            limited_max_height: limited.is_some_and(|marker| marker.max_height.is_some()),
            loose_flex_child: matches!(child_kind, Some(FlexChildKind::FlexibleLoose)),
            preserve_padding: false,
            preserve_overflow: false,
        }
    }

    /// Whether the width extent is runtime-owned on this entity.
    const fn preserves_width(self) -> bool {
        self.flex_main_axis_width || self.stack
    }

    /// Whether the height extent is runtime-owned on this entity.
    const fn preserves_height(self) -> bool {
        self.flex_main_axis_height || self.stack
    }
}

/// The spec extent for one axis, preserving a runtime-filled pixel
/// value when the spec would reset the axis to `auto` (WP-13 guard).
/// A fresh node (`auto`) and any explicit spec value pass through.
const fn preserved_extent(spec_value: Val, current: Val, preserve: bool) -> Val {
    if preserve && matches!(spec_value, Val::Auto) && matches!(current, Val::Px(_)) {
        current
    } else {
        spec_value
    }
}

/// Resets node bounds a previous spec owned but the new spec releases
/// (`Some` → `None`) back to [`Val::Auto`], and records nothing yet
/// ([`record_bounds`] runs after the spec itself is applied). A
/// `LimitedBox`-owned maximum is never reset (WP-13 guard).
const fn reset_released_bounds(
    spec: &Md3LayoutSpec,
    previous: [bool; 4],
    node: &mut Node,
    guard: SpecRuntimeGuard,
) {
    if previous[0] && spec.min_width.is_none() {
        node.min_width = Val::Auto;
    }
    if previous[1] && spec.max_width.is_none() && !guard.limited_max_width {
        node.max_width = Val::Auto;
    }
    if previous[2] && spec.min_height.is_none() {
        node.min_height = Val::Auto;
    }
    if previous[3] && spec.max_height.is_none() && !guard.limited_max_height {
        node.max_height = Val::Auto;
    }
}

/// Records which bounds the just-applied spec owns.
const fn record_bounds(spec: &Md3LayoutSpec, previous: &mut [bool; 4]) {
    previous[0] = spec.min_width.is_some();
    previous[1] = spec.max_width.is_some();
    previous[2] = spec.min_height.is_some();
    previous[3] = spec.max_height.is_some();
}

/// Converts backend-neutral insets into a native [`UiRect`] (logical px).
impl From<Md3EdgeInsets> for UiRect {
    fn from(insets: Md3EdgeInsets) -> Self {
        padding_to_rect(insets)
    }
}

/// Converts a native [`UiRect`] back into backend-neutral insets.
///
/// Non-pixel sides (`Percent`, `Auto`) have no dp equivalent and become
/// `0.0`; negative/non-finite pixel sides clamp to `0.0` via the same
/// sanitisation `apply_spec` applies.
impl From<UiRect> for Md3EdgeInsets {
    fn from(rect: UiRect) -> Self {
        Self::new(
            px_or_zero(rect.top),
            px_or_zero(rect.right),
            px_or_zero(rect.bottom),
            px_or_zero(rect.left),
        )
    }
}

/// Extracts a sanitised pixel length from a [`Val`] (`0.0` for non-px).
const fn px_or_zero(value: Val) -> f32 {
    match value {
        Val::Px(px) if px.is_finite() => px.max(0.0),
        _ => 0.0,
    }
}

/// Writes every backend-neutral layout field of `spec` into `node`.
///
/// Minimum and maximum extents are only written when the specification owns
/// them. A `None` bound leaves the value on the node untouched, so properties
/// that a component configured directly on its [`Node`] — for example a
/// dialog's percentage `max_width` — survive subsequent specification writes.
/// Freshly created nodes already default to [`Val::Auto`] for every bound.
#[cfg(test)]
const fn apply_spec(spec: &Md3LayoutSpec, node: &mut Node) {
    apply_spec_guarded(
        spec,
        node,
        SpecRuntimeGuard {
            flex_main_axis_width: false,
            flex_main_axis_height: false,
            stack: false,
            overflow_bar: false,
            limited_max_width: false,
            limited_max_height: false,
            loose_flex_child: false,
            preserve_padding: false,
            preserve_overflow: false,
        },
    );
}

/// [`apply_spec`] with the runtime-field guard: fields owned by the
/// entity's foundation runtime markers (see [`SpecRuntimeGuard`]) and
/// runtime-mutated `padding`/`overflow` are preserved instead of being
/// overwritten by the spec. `Node::display` is never written: the
/// visibility/runtime layer owns it (WP-29-1/F-12).
const fn apply_spec_guarded(spec: &Md3LayoutSpec, node: &mut Node, guard: SpecRuntimeGuard) {
    node.width = preserved_extent(
        size_mode_to_val(spec.width),
        node.width,
        guard.preserves_width(),
    );
    node.height = preserved_extent(
        size_mode_to_val(spec.height),
        node.height,
        guard.preserves_height(),
    );
    if let Some(min_width) = spec.min_width {
        node.min_width = min_extent_to_val(min_width);
    }
    if let Some(min_height) = spec.min_height {
        node.min_height = min_extent_to_val(min_height);
    }
    if let Some(max_width) = spec.max_width
        && !guard.limited_max_width
    {
        node.max_width = max_extent_to_val(max_width);
    }
    if let Some(max_height) = spec.max_height
        && !guard.limited_max_height
    {
        node.max_height = max_extent_to_val(max_height);
    }
    if !guard.overflow_bar {
        node.flex_direction = direction_to_bevy(spec.direction);
        let gap = sanitize_length(spec.gap_dp);
        node.row_gap = Val::Px(gap);
        node.column_gap = Val::Px(gap);
        node.justify_content = justify_to_bevy(spec.justify);
        node.align_items = align_to_bevy(spec.align);
    }
    node.flex_wrap = if spec.wrap {
        FlexWrap::Wrap
    } else {
        FlexWrap::NoWrap
    };
    if !guard.loose_flex_child {
        node.flex_grow = if spec.width.is_grow() || spec.height.is_grow() {
            1.0
        } else {
            0.0
        };
    }
    if !guard.preserve_padding {
        node.padding = padding_to_rect(spec.padding);
    }
    if !guard.preserve_overflow {
        node.overflow = overflow_to_bevy(spec.overflow);
    }
}

/// Maps a minimum extent like the foundation crate's `min_extent_val`:
/// finite values clamp to `>= 0.0` pixels, an infinite minimum means
/// "fill the parent" (`Percent(100)`), everything else collapses to
/// `0.0`. Never writes a non-finite pixel length into the node.
const fn min_extent_to_val(value: f32) -> Val {
    if value.is_finite() {
        Val::Px(value.max(0.0))
    } else if value > 0.0 {
        Val::Percent(100.0)
    } else {
        Val::Px(0.0)
    }
}

/// Maps a maximum extent like the foundation crate's `max_extent_val`:
/// finite values clamp to `>= 0.0` pixels, non-finite maxima are
/// unbounded (`Auto`) — never `Px(∞)`.
const fn max_extent_to_val(value: f32) -> Val {
    if value.is_finite() {
        Val::Px(value.max(0.0))
    } else {
        Val::Auto
    }
}

/// Sanitises one explicit length: non-finite or negative → `0.0`.
const fn sanitize_length(length_dp: f32) -> f32 {
    if length_dp.is_finite() {
        length_dp.max(0.0)
    } else {
        0.0
    }
}

/// Resolves an [`Md3SizeMode`] into a [`Val`].
///
/// `Grow` is expressed through [`Node::flex_grow`] and therefore keeps the intrinsic length
/// (`Val::Auto`); the other modes carry an explicit length. Payloads are
/// sanitised first, so direct struct literals cannot leak `NaN`/negative
/// lengths into the layout engine.
const fn size_mode_to_val(mode: Md3SizeMode) -> Val {
    match mode.sanitized() {
        Md3SizeMode::Fit | Md3SizeMode::Grow => Val::Auto,
        Md3SizeMode::Fixed(dp) => Val::Px(dp),
        Md3SizeMode::Percent(percent) => Val::Percent(percent),
    }
}

/// Resolves [`Md3Direction`] into a [`FlexDirection`].
const fn direction_to_bevy(direction: Md3Direction) -> FlexDirection {
    match direction {
        Md3Direction::Row => FlexDirection::Row,
        Md3Direction::Column => FlexDirection::Column,
        Md3Direction::RowReverse => FlexDirection::RowReverse,
        Md3Direction::ColumnReverse => FlexDirection::ColumnReverse,
    }
}

/// Resolves [`Md3Align`] for the main axis into a [`JustifyContent`].
const fn justify_to_bevy(align: Md3Align) -> JustifyContent {
    match align {
        Md3Align::Start => JustifyContent::FlexStart,
        Md3Align::Center => JustifyContent::Center,
        Md3Align::End => JustifyContent::FlexEnd,
        Md3Align::Stretch => JustifyContent::Stretch,
        Md3Align::SpaceBetween => JustifyContent::SpaceBetween,
    }
}

/// Resolves [`Md3Align`] for the cross axis into an [`AlignItems`].
///
/// Cross-axis distribution has no `SpaceBetween` equivalent in flexbox, so the closest visual
/// result (`Stretch`) is used.
const fn align_to_bevy(align: Md3Align) -> AlignItems {
    match align {
        Md3Align::Start => AlignItems::FlexStart,
        Md3Align::Center => AlignItems::Center,
        Md3Align::End => AlignItems::FlexEnd,
        Md3Align::Stretch | Md3Align::SpaceBetween => AlignItems::Stretch,
    }
}

/// Resolves [`Md3Overflow`] into a [`bevy::ui::Overflow`].
const fn overflow_to_bevy(overflow: Md3Overflow) -> Overflow {
    match overflow {
        Md3Overflow::Visible => Overflow::visible(),
        Md3Overflow::Clip => Overflow::clip(),
        Md3Overflow::ScrollX => Overflow::scroll_x(),
        Md3Overflow::ScrollY => Overflow::scroll_y(),
        Md3Overflow::ScrollBoth => Overflow::scroll(),
    }
}

/// Resolves [`Md3EdgeInsets`] into a [`UiRect`] using logical pixels.
///
/// Every side is sanitised (negative/non-finite → `0.0`) so direct struct
/// literals cannot hand negative padding to the layout engine.
const fn padding_to_rect(insets: Md3EdgeInsets) -> UiRect {
    UiRect::new(
        Val::Px(sanitize_length(insets.left)),
        Val::Px(sanitize_length(insets.right)),
        Val::Px(sanitize_length(insets.top)),
        Val::Px(sanitize_length(insets.bottom)),
    )
}

#[cfg(test)]
mod tests {
    use super::{SpecRuntimeGuard, apply_spec, apply_spec_guarded, prune_removed_layout_records};
    use crate::core::layout::{
        Md3Direction, Md3EdgeInsets, Md3LayoutSpec, Md3Overflow, Md3SizeMode,
    };
    use bevy::ui::{FlexDirection, Node, Val};

    #[test]
    fn size_and_direction_map_to_node_fields() {
        let spec = Md3LayoutSpec {
            width: Md3SizeMode::Fixed(120.0),
            height: Md3SizeMode::Percent(50.0),
            direction: Md3Direction::Column,
            overflow: Md3Overflow::Clip,
            ..Md3LayoutSpec::default()
        };
        let mut node = Node::default();

        apply_spec(&spec, &mut node);

        assert_eq!(node.width, Val::Px(120.0));
        assert_eq!(node.height, Val::Percent(50.0));
        assert_eq!(node.flex_direction, FlexDirection::Column);
        assert_eq!(node.overflow, bevy::ui::Overflow::clip());
    }

    #[test]
    fn reversed_row_maps_to_the_reversed_flex_axis() {
        // Flutter mirrors list-tile slot order in RTL (`list_tile.dart:1668-1685`);
        // the bridge must surface `Md3Direction::RowReverse` as bevy's reversed
        // row axis instead of flattening it back to a plain row.
        let spec = Md3LayoutSpec {
            direction: Md3Direction::RowReverse,
            ..Md3LayoutSpec::default()
        };
        let mut node = Node::default();

        apply_spec(&spec, &mut node);

        assert_eq!(node.flex_direction, FlexDirection::RowReverse);
    }

    #[test]
    fn infinite_bounds_map_like_the_foundation_extents() {
        // Infinite maxima are unbounded (`Auto`, never `Px(∞)`); an
        // infinite minimum fills the parent (`Percent(100)`), matching
        // the foundation `min_extent_val`/`max_extent_val` semantics.
        let spec = Md3LayoutSpec {
            min_width: Some(f32::INFINITY),
            max_width: Some(f32::INFINITY),
            min_height: Some(f32::INFINITY),
            max_height: Some(f32::INFINITY),
            ..Md3LayoutSpec::default()
        };
        let mut node = Node::default();

        apply_spec(&spec, &mut node);

        assert_eq!(node.min_width, Val::Percent(100.0));
        assert_eq!(node.max_width, Val::Auto);
        assert_eq!(node.min_height, Val::Percent(100.0));
        assert_eq!(node.max_height, Val::Auto);
    }

    #[test]
    fn column_reverse_maps_to_the_reversed_flex_axis() {
        let spec = Md3LayoutSpec {
            direction: Md3Direction::ColumnReverse,
            ..Md3LayoutSpec::default()
        };
        let mut node = Node::default();

        apply_spec(&spec, &mut node);

        assert_eq!(node.flex_direction, FlexDirection::ColumnReverse);
    }

    #[test]
    fn grow_enables_flex_grow_without_forcing_a_length() {
        let spec = Md3LayoutSpec {
            width: Md3SizeMode::Grow,
            ..Md3LayoutSpec::default()
        };
        let mut node = Node::default();

        apply_spec(&spec, &mut node);

        assert_eq!(node.width, Val::Auto);
        assert_eq!(node.flex_grow, 1.0);
    }

    #[test]
    fn unspecified_bounds_keep_the_values_configured_on_the_node() {
        let spec = Md3LayoutSpec::default();
        let mut node = Node {
            max_width: Val::Percent(92.0),
            min_height: Val::Px(56.0),
            ..Node::default()
        };

        apply_spec(&spec, &mut node);

        assert_eq!(node.max_width, Val::Percent(92.0));
        assert_eq!(node.min_height, Val::Px(56.0));
        assert_eq!(node.min_width, Val::Auto);
        assert_eq!(node.max_height, Val::Auto);
    }

    #[test]
    fn explicit_bounds_are_written_to_the_node() {
        let spec = Md3LayoutSpec {
            max_width: Some(320.0),
            min_height: Some(48.0),
            ..Md3LayoutSpec::default()
        };
        let mut node = Node::default();

        apply_spec(&spec, &mut node);

        assert_eq!(node.max_width, Val::Px(320.0));
        assert_eq!(node.min_height, Val::Px(48.0));
    }

    #[test]
    fn guard_preserves_runtime_filled_extent_and_explicit_spec_wins() {
        // WP-13/A-18 field ownership: a `FlexContainerNode` column's
        // main-axis (height) pixel fill is runtime-owned, so a spec
        // that would reset it to `auto` leaves it alone; the cross
        // axis stays spec-owned. An explicit spec size still wins.
        let guard = SpecRuntimeGuard {
            flex_main_axis_height: true,
            ..SpecRuntimeGuard::default()
        };
        let spec = Md3LayoutSpec {
            direction: Md3Direction::Column,
            ..Md3LayoutSpec::default()
        };
        let mut node = Node {
            width: Val::Px(123.0),
            height: Val::Px(400.0),
            ..Node::default()
        };

        apply_spec_guarded(&spec, &mut node, guard);

        assert_eq!(node.height, Val::Px(400.0), "runtime fill preserved");
        assert_eq!(node.width, Val::Auto, "cross axis remains spec-owned");

        let explicit = Md3LayoutSpec {
            height: Md3SizeMode::Fixed(120.0),
            ..spec
        };
        apply_spec_guarded(&explicit, &mut node, guard);
        assert_eq!(node.height, Val::Px(120.0), "explicit spec extent wins");
    }

    #[test]
    fn guard_preserves_overflow_bar_limited_and_loose_fields() {
        // WP-13/A-18: `OverflowBarNode` owns direction/alignment/
        // gaps, `LimitedBoxNode` owns its capped maximum, and a loose
        // flex wrapper owns `flex_grow` — the spec apply must not
        // rewrite any of them on a marker entity.
        let guard = SpecRuntimeGuard {
            overflow_bar: true,
            limited_max_width: true,
            loose_flex_child: true,
            ..SpecRuntimeGuard::default()
        };
        let spec = Md3LayoutSpec {
            direction: Md3Direction::Row,
            width: Md3SizeMode::Grow,
            gap_dp: 9.0,
            max_width: Some(320.0),
            min_width: Some(10.0),
            ..Md3LayoutSpec::default()
        };
        let mut node = Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(3.0),
            column_gap: Val::Px(3.0),
            max_width: Val::Px(222.0),
            flex_grow: 0.0,
            ..Node::default()
        };

        apply_spec_guarded(&spec, &mut node, guard);

        assert_eq!(node.flex_direction, FlexDirection::Column);
        assert_eq!(node.row_gap, Val::Px(3.0));
        assert_eq!(node.column_gap, Val::Px(3.0));
        assert_eq!(node.max_width, Val::Px(222.0));
        assert_eq!(node.flex_grow, 0.0);
        assert_eq!(
            node.min_width,
            Val::Px(10.0),
            "unguarded bounds still apply"
        );
    }

    /// Builds the headless backend app for the WP-2 scroll-writer tests:
    /// foundation wheel/sync systems plus the Md3 `bevy_ui` backend.
    fn scroll_writer_app() -> bevy::app::App {
        use bevy::input::mouse::MouseWheel;
        use bevy::prelude::MinimalPlugins;

        let mut app = bevy::app::App::new();
        app.add_plugins(MinimalPlugins);
        app.add_message::<MouseWheel>();
        app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
        app.add_plugins(crate::Md3BevyUiPlugin);
        app
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "test assertions on the spawned fixture entities"
    )]
    fn scrollable_spec_never_gains_stock_scroll_area() {
        // WP-2/A-01: a scrollable spec maps to the node's scroll
        // overflow only. The apply must never insert Bevy's stock
        // `ScrollArea` — neither on a foundation scroll root (which
        // would double-consume wheel input) nor on a bare spec entity.
        use bevy::math::Vec2;
        use bevy::ui::{Node, Overflow, RelativeCursorPosition, ScrollPosition};
        use bevy::ui_widgets::ScrollArea;
        use bevy_ui_foundation::{ScrollAxis, ScrollViewState};

        let mut app = scroll_writer_app();

        let mut scroll_view = ScrollViewState::default();
        scroll_view.axis = ScrollAxis::Horizontal;
        scroll_view.content_extent = Vec2::new(1_000.0, 0.0);
        scroll_view.viewport_extent = Vec2::new(200.0, 0.0);
        scroll_view.auto_measure = false;
        let root = app
            .world_mut()
            .spawn((
                Md3LayoutSpec {
                    overflow: Md3Overflow::ScrollX,
                    ..Md3LayoutSpec::default()
                },
                scroll_view,
                ScrollPosition(Vec2::ZERO),
                RelativeCursorPosition::default(),
                Node::default(),
            ))
            .id();
        let bare = app
            .world_mut()
            .spawn((
                Md3LayoutSpec {
                    overflow: Md3Overflow::ScrollY,
                    ..Md3LayoutSpec::default()
                },
                Node::default(),
            ))
            .id();

        app.update();
        app.update();

        assert!(
            !app.world().entity(root).contains::<ScrollArea>(),
            "foundation scroll root must never carry the stock ScrollArea"
        );
        assert!(
            !app.world().entity(bare).contains::<ScrollArea>(),
            "spec apply must not insert ScrollArea for bare spec entities either"
        );
        assert_eq!(
            app.world().entity(root).get::<Node>().unwrap().overflow,
            Overflow::scroll_x(),
            "the spec still maps to the node scroll overflow"
        );
        assert_eq!(
            app.world().entity(bare).get::<Node>().unwrap().overflow,
            Overflow::scroll_y(),
            "the spec still maps to the node scroll overflow"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "test assertions on the spawned fixture entities"
    )]
    fn wheel_event_moves_foundation_offset_exactly_once() {
        // WP-2/A-01 acceptance: one injected line-notch moves the
        // foundation offset by exactly Flutter's 53 px desktop step
        // (`kScrollOffsetMultiplier`, `scrollable.dart:968`
        // `pointerScroll`) — consumed by the foundation wheel system
        // alone, never double-consumed by a stock `ScrollArea`
        // observer on the same entity.
        use bevy::ecs::entity::Entity;
        use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
        use bevy::input::touch::TouchPhase;
        use bevy::math::Vec2;
        use bevy::ui::{RelativeCursorPosition, ScrollPosition};
        use bevy::ui_widgets::ScrollArea;
        use bevy_ui_foundation::{ScrollAxis, ScrollViewState};

        let mut app = scroll_writer_app();

        let mut scroll_view = ScrollViewState::default();
        scroll_view.axis = ScrollAxis::Horizontal;
        scroll_view.content_extent = Vec2::new(1_000.0, 0.0);
        scroll_view.viewport_extent = Vec2::new(200.0, 0.0);
        scroll_view.auto_measure = false;
        let root = app
            .world_mut()
            .spawn((
                Md3LayoutSpec {
                    overflow: Md3Overflow::ScrollX,
                    ..Md3LayoutSpec::default()
                },
                scroll_view,
                ScrollPosition(Vec2::ZERO),
                RelativeCursorPosition::default(),
            ))
            .id();
        app.update();
        assert!(
            !app.world().entity(root).contains::<ScrollArea>(),
            "precondition: no stock wheel consumer on the root"
        );

        app.world_mut().write_message(MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 1.0,
            y: 0.0,
            window: Entity::PLACEHOLDER,
            phase: TouchPhase::Moved,
        });
        app.update();

        let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
        assert!(
            (state.offset.x - 53.0).abs() < 1e-3,
            "one notch moves the offset exactly once (53 px), got {}",
            state.offset.x
        );
        let position = app.world().entity(root).get::<ScrollPosition>().unwrap();
        assert!(
            (position.0.x - 53.0).abs() < 1e-3,
            "ScrollPosition follows the single consumption, got {}",
            position.0.x
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "test assertions on the spawned fixture entities"
    )]
    fn spec_and_flex_container_coexist_without_overwriting_the_fill() {
        // WP-13/A-18 acceptance: an entity carrying both an
        // `Md3LayoutSpec` and a foundation `FlexContainerNode` keeps
        // the runtime-owned main-axis fill. The spec apply runs
        // before layout and the flex fill in `PostLayout`; the guard
        // preserves the filled pixel height across a spec change, so
        // the child lays out at the filled height in the very next
        // pass instead of collapsing to the spec's `auto` for a frame.
        // Flutter fills the finite maximum in the same layout
        // (`rendering/flex.dart:1290` › `idealMainSize`).
        use bevy::asset::AssetApp as _;
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::ui::{AlignItems, ComputedNode};
        use bevy_ui_foundation::{FlexContainerNode, MainAxisSize};

        let mut app = bevy::app::App::new();
        app.add_plugins((
            bevy::prelude::MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::input::InputPlugin,
            bevy::picking::PickingPlugin,
            bevy::picking::InteractionPlugin,
            bevy::text::TextPlugin,
            bevy::ui::UiPlugin,
            bevy_ui_foundation::UiFoundationPlugin,
            crate::Md3BevyUiPlugin,
        ));
        app.init_asset::<bevy::image::Image>();
        app.init_asset::<bevy::image::TextureAtlasLayout>();
        app.update();

        let parent = app
            .world_mut()
            .spawn(Node {
                width: Val::Px(200.0),
                height: Val::Px(400.0),
                align_items: AlignItems::FlexStart,
                ..Node::default()
            })
            .id();
        let child = app
            .world_mut()
            .spawn((
                ChildOf(parent),
                Md3LayoutSpec {
                    direction: Md3Direction::Column,
                    ..Md3LayoutSpec::default()
                },
                FlexContainerNode {
                    direction: FlexDirection::Column,
                    main_axis_size: MainAxisSize::Max,
                    // Hand-built marker on an `auto`-height node: the
                    // spawn state the flex widgets record as owned.
                    runtime_owns_main_extent: true,
                },
                Node {
                    flex_direction: FlexDirection::Column,
                    ..Node::default()
                },
            ))
            .id();

        app.update();
        app.update();
        app.update();
        assert_eq!(
            app.world().entity(child).get::<Node>().unwrap().height,
            Val::Px(400.0),
            "precondition: PostLayout flex fill settled at the parent height"
        );

        // A spec change that only touches a spec-owned field
        // (padding) must not reset the runtime-owned fill.
        app.world_mut()
            .entity_mut(child)
            .get_mut::<Md3LayoutSpec>()
            .unwrap()
            .padding = Md3EdgeInsets::new(12.0, 0.0, 0.0, 0.0);
        app.update();

        let node = app.world().entity(child).get::<Node>().unwrap();
        assert_eq!(
            node.height,
            Val::Px(400.0),
            "runtime fill preserved by the guard"
        );
        assert_eq!(
            node.padding.top,
            Val::Px(12.0),
            "spec padding still applies"
        );
        let computed = app
            .world()
            .entity(child)
            .get::<ComputedNode>()
            .unwrap()
            .size()
            .y;
        assert!(
            (computed - 400.0).abs() < 1.0,
            "child lays out at the filled height in the pass after the spec change, got {computed}"
        );
    }

    #[test]
    fn prune_removed_layout_records_drops_only_removed_entities() {
        // PERF-MD3-01: the records of removed/despawned entities leave
        // both maps, live records and unknown entities are untouched.
        use bevy::ecs::entity::Entity;
        use bevy::ecs::world::World;
        use bevy::platform::collections::HashMap;

        let mut world = World::new();
        let removed_a = world.spawn_empty().id();
        let kept = world.spawn_empty().id();
        let removed_b = world.spawn_empty().id();
        let never_recorded = world.spawn_empty().id();
        let spec = Md3LayoutSpec {
            max_width: Some(320.0),
            ..Md3LayoutSpec::default()
        };
        let mut previous_bounds: HashMap<Entity, [bool; 4]> = HashMap::default();
        let mut previous_specs: HashMap<Entity, Md3LayoutSpec> = HashMap::default();
        for entity in [removed_a, kept, removed_b] {
            previous_bounds.insert(entity, [false, true, false, false]);
            previous_specs.insert(entity, spec);
        }

        prune_removed_layout_records(
            &mut previous_bounds,
            &mut previous_specs,
            [removed_a, removed_b, never_recorded].into_iter(),
        );

        assert!(!previous_bounds.contains_key(&removed_a));
        assert!(!previous_specs.contains_key(&removed_a));
        assert!(!previous_bounds.contains_key(&removed_b));
        assert!(!previous_specs.contains_key(&removed_b));
        assert_eq!(
            previous_bounds.get(&kept),
            Some(&[false, true, false, false])
        );
        assert_eq!(previous_specs.get(&kept), Some(&spec));
        assert_eq!(previous_bounds.len(), 1);
        assert_eq!(previous_specs.len(), 1);
    }

    #[test]
    fn despawning_a_spec_entity_prunes_its_layout_records() {
        // PERF-MD3-01 acceptance: despawning a spec carrier runs the
        // `RemovedComponents` prune without resurrecting the entity or
        // leaking its bound ownership into a later spawn.
        use bevy::prelude::MinimalPlugins;

        let mut app = bevy::app::App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::Md3BevyUiPlugin);

        let first = app
            .world_mut()
            .spawn((
                Md3LayoutSpec {
                    max_width: Some(320.0),
                    ..Md3LayoutSpec::default()
                },
                Node::default(),
            ))
            .id();
        app.update();
        assert!(
            app.world()
                .get::<Node>(first)
                .is_some_and(|node| node.max_width == Val::Px(320.0)),
            "precondition: the spec bound was applied"
        );

        app.world_mut().despawn(first);
        app.update();
        app.update();
        assert!(
            app.world().get::<Node>(first).is_none(),
            "the despawned entity stays gone"
        );

        // A fresh entity whose node preset a bound the spec does not
        // own keeps it: no stale record resets it to `Auto`.
        let second = app
            .world_mut()
            .spawn((
                Md3LayoutSpec::default(),
                Node {
                    max_width: Val::Percent(92.0),
                    ..Node::default()
                },
            ))
            .id();
        app.update();
        assert!(
            app.world()
                .get::<Node>(second)
                .is_some_and(|node| node.max_width == Val::Percent(92.0)),
            "the respawned entity starts from a fresh record"
        );
    }
}
