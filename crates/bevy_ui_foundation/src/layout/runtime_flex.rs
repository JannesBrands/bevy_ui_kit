//! Runtime flex helpers: `MainAxisSize.max` fill, flex-child tightening,
//! loose-flexible shrink-wrap, the non-flex shrink pin, and baseline alignment.
//!
//! Flutter's flex renderer hands every child constraints derived from the
//! incoming constraints (`rendering/flex.dart`): `_constraintsForFlexChild`
//! tightens tight children to their allocation and caps loose ones, and
//! `_computeSizes` sizes the container to `maxMainSize` when
//! `MainAxisSize.max` meets a finite maximum.
//!
//! Non-flex children are laid out unbounded on the main axis, so they never
//! shrink.
//!
//! Bevy/Taffy has no incoming-constraint probe, so
//! [`sync_flex_runtime_system`] reconstructs that behaviour in
//! `UiSystems::PostLayout` (WP-13/A-18) from this frame's fresh
//! [`ComputedNode`] sizes.
//!
//! Its `Node` writes land in the next layout pass: the one-pass lag Taffy
//! imposes, the same accepted lag as `OverflowBar`
//! (`layout/overflow_bar.rs`).

use super::baseline::{
    FlexBaselineNode, IgnoreBaselineNode, apply_margin_top_stamp, release_margin_top_stamp,
    subtree_baseline_distance, subtree_ignores_baseline,
};
use super::flex::MainAxisSize;
use super::runtime_common::{
    EXACT_F32_EPSILON, PassThroughNode, ProbeContext, RuntimeAxis, RuntimeFillRecord,
    axis_is_known_unbounded, content_extent, extent_changed, logical_size, margin_axis_px,
    parent_probe, set_extent, set_max_extent, val_is_parent_independent,
};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::{Commands, Query};
use bevy::text::TextLayoutInfo;
use bevy::ui::{
    AlignItems, AlignSelf, ComputedNode, Display, FlexDirection, Node, PositionType,
    UiGlobalTransform, Val,
};

/// Live flex-container state for a `Row`/`Column`/`Flex` root.
///
/// Spawned by the flex widgets from their `main_axis_size` builder state
/// (Flutter's default `MainAxisSize.max`, `widgets/basic.dart` › `Flex`)
/// and consumed by [`sync_flex_runtime_system`]. The fields are public so
/// hosts can retune an existing container at runtime; changing
/// `main_axis_size` to [`MainAxisSize::Min`] makes the system release a
/// runtime-filled `100%` main axis back to `auto`.
///
/// Adding `runtime_owns_main_extent` is a breaking field addition for
/// external struct literals (WP-4/C04); hosts constructing this marker
/// by hand set it from their spawn state exactly like the widgets do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct FlexContainerNode {
    /// Main-axis direction after text/vertical-direction resolution.
    pub direction: FlexDirection,
    /// Main-axis sizing policy (`mainAxisSize`).
    pub main_axis_size: MainAxisSize,
    /// Whether the runtime system owns the spawn-time main-axis extent
    /// (WP-4/C04): `true` when the widget spawned with
    /// [`MainAxisSize::Max`] and an `auto` or `100%` main extent.
    ///
    /// Only then may the system release a `100%` main extent back to `auto`
    /// under a known-unbounded axis (scrolling ancestor, or a marked flex
    /// parent whose main axis this container sits on as a non-flex child).
    ///
    /// Flutter hands non-flex children an unbounded main axis
    /// (`rendering/flex.dart:873`); a container inside an
    /// `Expanded`/`Flexible` wrapper receives that allocation instead and is
    /// never released this way (WP-25-8/C-L02).
    ///
    /// Unknown axes (grid/flex allocation the interval reconstruction cannot
    /// resolve) never release: the `100%` keeps resolving against the
    /// parent's final size there. A user `w_full()`/`h_full()` on a `Max`
    /// container is indistinguishable from the spawn `100%` and counts as
    /// owned.
    pub runtime_owns_main_extent: bool,
}

/// Pixel extent last written by [`sync_flex_runtime_system`]'s
/// `MainAxisSize.max` fill on a [`FlexContainerNode`] root, per axis
/// (WP-13 resize settling).
///
/// The fill writes a pixel extent to break the percentage feedback
/// through shrink-wrapping ancestors, which makes it indistinguishable
/// from a host-chosen pixel size on the `Node` alone.
///
/// This record is that distinction: a current extent equal to the
/// recorded fill is runtime-owned and is re-evaluated (refilled after a
/// resize, released to `auto` under `MainAxisSize.min` or an indefinite
/// parent), while any other pixel extent stays an explicit host choice.
///
/// Inserted and maintained by the runtime system; hosts should not insert
/// it by hand.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct FlexFillNode {
    /// Runtime-filled width in logical pixels, if this system wrote it.
    pub width: Option<f32>,
    /// Runtime-filled height in logical pixels, if this system wrote it.
    pub height: Option<f32>,
}

impl FlexFillNode {
    /// The generic per-axis fill record behind this marker.
    const fn record(self) -> RuntimeFillRecord {
        RuntimeFillRecord {
            width: self.width,
            height: self.height,
        }
    }

    /// The recorded runtime-filled extent on `axis`, if any.
    #[must_use]
    const fn fill_of(self, axis: RuntimeAxis) -> Option<f32> {
        self.record().fill_of(axis)
    }

    /// Returns this record with the `axis` fill replaced by `value`.
    #[must_use]
    const fn with_fill(mut self, axis: RuntimeAxis, value: f32) -> Self {
        let record = self.record().with_fill(axis, value);
        self.width = record.width;
        self.height = record.height;
        self
    }
}

/// Which flex fit a direct flex child was built with.
///
/// Spawned on the `Expanded`/`Flexible` wrapper root; the runtime system
/// uses it to tighten or cap the wrapper's child and to shrink-wrap loose
/// wrappers, and to exempt wrappers from the non-flex shrink pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub enum FlexChildKind {
    /// Tight fit from `Expanded` (Flutter's tight `Flexible`).
    Expanded,
    /// Loose fit from `Flexible`/`FlexibleFit::Loose`.
    FlexibleLoose,
    /// Tight fit from `Flexible`/`FlexibleFit::Tight`.
    FlexibleTight,
}

/// The main axis a flex direction runs along: width for rows, height for
/// columns (including their `*Reverse` variants).
const fn axis_of(direction: FlexDirection) -> RuntimeAxis {
    match direction {
        FlexDirection::Row | FlexDirection::RowReverse => RuntimeAxis::Width,
        FlexDirection::Column | FlexDirection::ColumnReverse => RuntimeAxis::Height,
    }
}

/// Depth cap for the flex-parent qualification walk (mirrors the
/// definite-chain walk budget in `runtime_common`, which owns the
/// shared `axis_is_known_unbounded` predicate since WP-25-8/C-L02).
const MAX_UNBOUNDED_WALK: usize = 64;

/// Applies the runtime half of Flutter's flex layout to every
/// [`FlexContainerNode`] and [`FlexChildKind`] in the world.
///
/// Like [`update_overflow_bars_system`](super::update_overflow_bars_system),
/// this runs in `UiSystems::PostLayout` (WP-13/A-18), after the layout
/// pass, so the [`ComputedNode`] measurements are this frame's fresh
/// layout.
///
/// Fills, pins, and shrink-wraps apply to the next layout pass, so a
/// container settles in the first layout pass after a resize.
///
/// Hosts that register [`UiFoundationPlugin`](crate::UiFoundationPlugin)
/// get this system automatically; hosts that register systems by hand
/// should add it in `PostUpdate`/`UiSystems::PostLayout` alongside
/// `update_overflow_bars_system` (an `Update` registration measures the
/// previous frame instead).
///
/// The five behaviours, mirroring `rendering/flex.dart`:
///
/// - **`MainAxisSize.max` fill (bounded parents only).** A container whose
///   main-axis extent is `auto` or `100%` (the spawn state for a default
///   `Column`) is raised to its incoming maximum in pixels when that
///   maximum is definite.
///
///   The target is the reconstructed ancestor interval (WP-2,
///   `runtime_common::parent_probe`) — through a shrink-wrapping ancestor
///   that is the definite maximum above it, not the ancestor's measured
///   content.
///
///   It falls back to the parent's measured content extent on a definite
///   chain (`ParentProbe::is_definite`). Under an `auto` parent the
///   container keeps shrink-wrapping, which is exactly Flutter's unbounded
///   fallback (`idealMainSize`, `flex.dart:1290`).
///
///   [`MainAxisSize::Min`] is the opt-out: a `100%` main axis (or a
///   recorded [`FlexFillNode`] pixel fill, WP-13) is released back to
///   `auto`, and an explicit pixel/viewport main size always wins.
///
///   A recorded fill is likewise released when the parent goes indefinite,
///   and refilled when a definite parent resizes: the record is how the
///   system tells its own pixel fill from an explicit host pixel size.
///
///   WP-4/C04: a runtime-owned spawn `100%` (`runtime_owns_main_extent`)
///   is also released to `auto` when the axis is *known* unbounded
///   (scrolling ancestor or a marked flex parent's main axis, see
///   `axis_is_known_unbounded`).
///
///   This is Flutter's unbounded `Max` shrink-wrap (`flex.dart:1292`);
///   unknown axes keep the percentage resolving against the parent.
/// - **Non-flex children never shrink.** Direct children of a flex
///   container without a [`FlexChildKind`] marker whose `flex_shrink` is
///   still the default `1.0` are pinned to `0.0`, matching Flutter laying
///   non-flex children out with an unbounded main maximum (`flex.dart:873`).
///
///   An explicit non-default shrink factor is respected.
/// - **Tight flex children fill the main axis.** The child root of an
///   `Expanded`/`FlexibleTight` wrapper gets `100%` on the
///   wrapper-parent's main axis when its size there is `auto` (Flutter's
///   tight `_constraintsForFlexChild`, `flex.dart:893`); the cross axis is
///   left alone, replacing the static both-axes fill.
///
///   The flex parent is qualified through known pass-through proxy nodes
///   above the wrapper (`ConstrainedBox`/escape outer+inner pairs,
///   [`PassThroughNode`], WP-24-2/C-L01), whose default `Row` direction
///   must never be read as the container axis.
///
///   When the flex parent's axis is known, a tight fit also overrides an
///   explicit main-axis child size on a relative root (Flutter `enforce`
///   clamps the child's own constraints into the tight allocation,
///   re-audit C04); absolutely positioned roots keep their insets/sizing.
///
///   Without a flex parent the both-axes fallback applies and explicit
///   child sizes still win there.
/// - **Loose flex children are capped and shrink-wrapped.** A
///   `FlexibleLoose` child root's main-axis maximum becomes `100%` of the
///   wrapper when `auto`.
///
///   When the wrapper's laid-out content extent exceeds the child's, the
///   wrapper is fixed to `flex_basis` = child extent with `flex_grow = 0`,
///   so a loose child consumes only its own size instead of the whole
///   allocation.
/// - **Baseline rows align text baselines (WP-27-1/C-L20).** In a
///   horizontal container whose `align_items` is `Baseline`, every
///   participating direct child's margin-top is stamped (recorded in
///   [`FlexBaselineNode`]) so its text baseline meets the deepest baseline
///   distance among the participating children.
///
///   This is Flutter's `RenderFlex` baseline alignment
///   (`rendering/flex.dart` › `_computeBaselineExtent`). Bevy's measure
///   functions report no baselines to Taffy, so this margin pass is what
///   aligns them visibly.
///
///   Participating items are pinned to `align_self: FlexStart` first,
///   because Taffy's own baseline fallback (border-box height) would
///   otherwise cancel the margin stamp exactly.
///
///   A host `align_self` override other than `Auto`/`Baseline` opts the
///   item out entirely (Flutter's per-child `alignSelf`).
///
///   Children with no shaped text keep a zero cross offset, and
///   [`IgnoreBaselineNode`] children are excluded from the shared baseline
///   and pinned likewise (Flutter's `dy = 0` for baseline-less children).
///
///   Stamps are released (host margin and alignment restored, record
///   removed) when the container stops being baseline-aligned on the row
///   axis.
pub fn sync_flex_runtime_system(
    mut commands: Commands,
    parents: Query<&ChildOf>,
    containers: Query<(
        Entity,
        &FlexContainerNode,
        Option<&Children>,
        Option<&FlexFillNode>,
    )>,
    flex_children: Query<(Entity, &FlexChildKind, Option<&Children>)>,
    child_kinds: Query<&FlexChildKind>,
    container_markers: Query<&FlexContainerNode>,
    pass_throughs: Query<&PassThroughNode>,
    all_children: Query<&Children>,
    computed: Query<&ComputedNode>,
    transforms: Query<&UiGlobalTransform>,
    layouts: Query<&TextLayoutInfo>,
    ignore_markers: Query<&IgnoreBaselineNode>,
    mut baseline_stamps: Query<(Entity, &mut FlexBaselineNode)>,
    mut nodes: Query<&mut Node>,
    context: ProbeContext,
) {
    // Pass 1: container main-axis fill plus the non-flex shrink pin.
    sync_flex_containers(
        &mut commands,
        &containers,
        &child_kinds,
        &parents,
        &all_children,
        &container_markers,
        &pass_throughs,
        &computed,
        &mut nodes,
        &context,
    );
    // Pass 2: flex-child tightening/capping and loose shrink-wrap.
    sync_flex_children(
        &flex_children,
        &parents,
        &container_markers,
        &pass_throughs,
        &computed,
        &mut nodes,
    );
    // Pass 3: baseline margin stamps and IgnoreBaseline pinning.
    sync_flex_baseline(
        &mut commands,
        &containers,
        &parents,
        &child_kinds,
        &pass_throughs,
        &all_children,
        &computed,
        &transforms,
        &layouts,
        &ignore_markers,
        &mut baseline_stamps,
        &mut nodes,
    );
}

/// Whether a flex direction runs its main axis horizontally.
const fn is_row_direction(direction: FlexDirection) -> bool {
    matches!(direction, FlexDirection::Row | FlexDirection::RowReverse)
}

/// Pins a baseline-pass flex item to the cross start (Flutter's
/// `dy = 0` for a child without a baseline).
///
/// For participating items the pin also stops Taffy's own baseline
/// alignment from double-applying: Taffy falls back to each item's
/// border-box height as a pseudo-baseline, so a margin stamp alone would
/// be cancelled exactly by its offset.
fn pin_cross_start(item: Entity, nodes: &mut Query<&mut Node>) {
    if let Ok(mut node) = nodes.get_mut(item)
        && node.align_self != AlignSelf::FlexStart
    {
        node.align_self = AlignSelf::FlexStart;
    }
}

/// Pass 3 of [`sync_flex_runtime_system`]: baseline alignment for
/// horizontal `AlignItems::Baseline` containers (module docs in
/// `intrinsic`): release stamps whose container stopped
/// qualifying, pin ignored items, then stamp every remaining
/// child's margin-top so its baseline distance meets the deepest.
#[allow(
    clippy::too_many_arguments,
    reason = "the baseline pass shares the runtime query set with the other passes"
)]
#[allow(
    clippy::too_many_lines,
    reason = "release sweep, ignore pinning, and margin stamping share the container/stamp queries"
)]
fn sync_flex_baseline(
    commands: &mut Commands,
    containers: &Query<(
        Entity,
        &FlexContainerNode,
        Option<&Children>,
        Option<&FlexFillNode>,
    )>,
    parents: &Query<&ChildOf>,
    child_kinds: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    all_children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    transforms: &Query<&UiGlobalTransform>,
    layouts: &Query<&TextLayoutInfo>,
    ignore_markers: &Query<&IgnoreBaselineNode>,
    stamps: &mut Query<(Entity, &mut FlexBaselineNode)>,
    nodes: &mut Query<&mut Node>,
) {
    // Release sweep: a stamp whose parent is no longer a
    // baseline-aligned row container gives its host margin and
    // alignment back.
    for (entity, mut stamp) in stamps.iter_mut() {
        let Some(parent) = parents.get(entity).ok().map(ChildOf::parent) else {
            continue;
        };
        let qualifies = containers
            .get(parent)
            .is_ok_and(|(_, marker, _, _)| is_row_direction(marker.direction))
            && nodes
                .get(parent)
                .is_ok_and(|node| node.align_items == AlignItems::Baseline);
        if qualifies {
            continue;
        }
        let FlexBaselineNode {
            base_margin_top,
            applied_margin_top,
        } = &mut *stamp;
        if let Ok(mut node) = nodes.get_mut(entity) {
            release_margin_top_stamp(
                node.reborrow().map_unchanged(|node| &mut node.margin.top),
                *base_margin_top,
                applied_margin_top,
            );
            if node.align_self == AlignSelf::FlexStart {
                node.align_self = AlignSelf::Auto;
            }
        }
        commands.entity(entity).remove::<FlexBaselineNode>();
    }

    for (entity, marker, children, _fill) in containers.iter() {
        if !is_row_direction(marker.direction) {
            continue;
        }
        if !nodes
            .get(entity)
            .is_ok_and(|node| node.align_items == AlignItems::Baseline)
        {
            continue;
        }
        let Some(children) = children else {
            continue;
        };
        // Collect the items first: the deepest baseline distance
        // prices every stamp in this row. An item participates
        // unless it is baseline-ignored or carries a host
        // `align_self` override other than `Auto`/`Baseline` (or
        // our own earlier `FlexStart` pin, recognised by its
        // stamp record) — Flutter's per-child `alignSelf` wins
        // over the container's baseline alignment.
        let mut items: Vec<(Entity, bool, bool, Option<f32>)> = Vec::with_capacity(children.len());
        let mut deepest: Option<f32> = None;
        for child in children {
            let ignored = subtree_ignores_baseline(
                *child,
                ignore_markers,
                child_kinds,
                pass_throughs,
                all_children,
            );
            let has_record = stamps.get(*child).is_ok();
            let own_align = nodes
                .get(*child)
                .map_or(AlignSelf::Auto, |node| node.align_self);
            let participating = !ignored
                && (has_record || matches!(own_align, AlignSelf::Auto | AlignSelf::Baseline));
            let distance = if participating {
                subtree_baseline_distance(*child, all_children, computed, transforms, layouts)
            } else {
                None
            };
            if let Some(distance) = distance {
                deepest = Some(deepest.map_or(distance, |best| best.max(distance)));
            }
            items.push((*child, ignored, participating, distance));
        }

        for (item, ignored, participating, distance) in items {
            let has_record = stamps.get(item).is_ok();
            let (mut base, mut applied) = stamps.get_mut(item).map_or((None, None), |stamp| {
                (stamp.1.base_margin_top, stamp.1.applied_margin_top)
            });
            if ignored {
                pin_cross_start(item, nodes);
                if has_record {
                    // Release any margin stamp but keep the record:
                    // it is what lets a later disqualifying release
                    // restore the host alignment.
                    if let Ok(mut node) = nodes.get_mut(item) {
                        release_margin_top_stamp(
                            node.reborrow().map_unchanged(|node| &mut node.margin.top),
                            base,
                            &mut applied,
                        );
                    }
                    if let Ok(mut stamp) = stamps.get_mut(item) {
                        stamp.1.base_margin_top = base;
                        stamp.1.applied_margin_top = applied;
                    }
                } else {
                    commands.entity(item).insert(FlexBaselineNode::default());
                }
                continue;
            }
            if !participating {
                // Host `align_self` override: release a stale stamp
                // and leave the alignment exactly as the host set it.
                if has_record {
                    if let Ok(mut node) = nodes.get_mut(item) {
                        release_margin_top_stamp(
                            node.reborrow().map_unchanged(|node| &mut node.margin.top),
                            base,
                            &mut applied,
                        );
                    }
                    commands.entity(item).remove::<FlexBaselineNode>();
                }
                continue;
            }
            // Participating item: pin to the cross start so the
            // margin stamp below is the only cross offset (see
            // `pin_cross_start`), then stamp its baseline onto
            // the deepest one (a zero extra for baseline-less
            // items, which top-align like Flutter's `dy = 0`).
            pin_cross_start(item, nodes);
            let extra = match (distance, deepest) {
                (Some(distance), Some(deepest)) => (deepest - distance).max(0.0),
                _ => 0.0,
            };
            let changed = nodes.get_mut(item).is_ok_and(|mut node| {
                apply_margin_top_stamp(
                    node.reborrow().map_unchanged(|node| &mut node.margin.top),
                    &mut base,
                    &mut applied,
                    extra,
                )
            });
            let recorded = if changed || applied.is_some() {
                if let Ok(mut stamp) = stamps.get_mut(item) {
                    stamp.1.base_margin_top = base;
                    stamp.1.applied_margin_top = applied;
                } else {
                    commands.entity(item).insert(FlexBaselineNode {
                        base_margin_top: base,
                        applied_margin_top: applied,
                    });
                }
                true
            } else {
                false
            };
            if !recorded && !has_record {
                // A non-pixel (percentage) margin cannot be stamped;
                // the default record still marks our pin for release.
                commands.entity(item).insert(FlexBaselineNode::default());
            }
        }
    }
}

/// Pass 1 of [`sync_flex_runtime_system`]: the non-flex shrink pin and
/// the `MainAxisSize.max` container fill/release for every container.
#[allow(
    clippy::too_many_lines,
    reason = "fill gates, indefinite-parent release, and the fill write share the container queries"
)]
fn sync_flex_containers(
    commands: &mut Commands,
    containers: &Query<(
        Entity,
        &FlexContainerNode,
        Option<&Children>,
        Option<&FlexFillNode>,
    )>,
    child_kinds: &Query<&FlexChildKind>,
    parents: &Query<&ChildOf>,
    all_children: &Query<&Children>,
    container_markers: &Query<&FlexContainerNode>,
    pass_throughs: &Query<&PassThroughNode>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    context: &ProbeContext,
) {
    for (entity, marker, children, fill) in containers.iter() {
        if let Some(children) = children {
            for child in children {
                if child_kinds.get(*child).is_ok() {
                    continue;
                }
                if let Ok(mut child_node) = nodes.get_mut(*child)
                    && (child_node.flex_shrink - 1.0).abs() <= EXACT_F32_EPSILON
                {
                    child_node.flex_shrink = 0.0;
                }
            }
        }

        let axis = axis_of(marker.direction);
        let (current, margin) = match nodes.get(entity) {
            Ok(node) => (axis.extent(node), node.margin),
            Err(_) => continue,
        };

        // A pixel extent equal to the recorded runtime fill is owned
        // by this system (WP-13): it is refilled after a resize and
        // released below, instead of freezing at the first fill. Any
        // other pixel extent is an explicit host choice and wins.
        let recorded_fill = fill.and_then(|fill| fill.fill_of(axis));
        let runtime_filled = matches!(current, Val::Px(px) if recorded_fill.is_some_and(|filled| (filled - px).abs() <= EXACT_F32_EPSILON));

        if marker.main_axis_size == MainAxisSize::Min {
            if (current == Val::Percent(100.0) || runtime_filled)
                && let Ok(mut node) = nodes.get_mut(entity)
            {
                set_extent(&mut node, axis, Val::Auto);
                if runtime_filled {
                    commands.entity(entity).remove::<FlexFillNode>();
                }
            }
            continue;
        }
        if val_is_parent_independent(current) && !runtime_filled {
            continue;
        }
        // Only `auto`, the `100%` spawn value, and a recorded runtime
        // fill are runtime-fillable; any other percentage is explicit.
        if matches!(current, Val::Percent(percent) if (percent - 100.0).abs() > EXACT_F32_EPSILON) {
            continue;
        }
        // The fill target is the reconstructed incoming maximum
        // (WP-2): through a shrink-wrapping ancestor that is the
        // definite maximum above it, not the ancestor's measured
        // content. Axes the reconstruction cannot resolve fall back
        // to the measured parent content on a definite chain.
        let Some(probe) = parent_probe(
            entity,
            parents,
            all_children,
            computed,
            nodes,
            container_markers,
            child_kinds,
            pass_throughs,
            context.viewport_for(entity),
        ) else {
            continue;
        };
        let Some(parent_max) = probe.effective_max(axis) else {
            // The parent went indefinite: release a recorded runtime
            // fill back to `auto` so the container shrink-wraps again
            // (Flutter's unbounded `MainAxisSize.max` fallback,
            // `flex.dart:1290`) instead of freezing at a stale pixel
            // size. An explicit extent is never released.
            if runtime_filled && let Ok(mut node) = nodes.get_mut(entity) {
                set_extent(&mut node, axis, Val::Auto);
                commands.entity(entity).remove::<FlexFillNode>();
            } else if marker.runtime_owns_main_extent
                && current == Val::Percent(100.0)
                && axis_is_known_unbounded(
                    entity,
                    axis,
                    parents,
                    nodes,
                    container_markers,
                    child_kinds,
                )
                && let Ok(mut node) = nodes.get_mut(entity)
            {
                // WP-4/C04: release the owned spawn `100%` (explicit
                // `main_axis_size(Max)` and the `Row` default) on a
                // known-unbounded axis — a scrolling ancestor, or a
                // marked flex parent whose main axis this container
                // sits on as a non-flex child. Unknown axes keep the
                // percentage (it resolves against the parent's final
                // size, the pre-WP-2 fallback behaviour).
                set_extent(&mut node, axis, Val::Auto);
            }
            continue;
        };
        if parent_max <= 0.0 {
            continue;
        }
        let target =
            (parent_max - margin_axis_px(&margin, axis, probe.percent_base_width())).max(0.0);
        let Ok(own_computed) = computed.get(entity) else {
            continue;
        };
        if !extent_changed(logical_size(own_computed, axis), target) {
            continue;
        }
        if let Ok(mut node) = nodes.get_mut(entity) {
            set_extent(&mut node, axis, Val::Px(target));
            // Record the fill so a later resize can tell this pixel
            // extent from an explicit host choice (WP-13).
            let record = fill.copied().unwrap_or(FlexFillNode {
                width: None,
                height: None,
            });
            commands
                .entity(entity)
                .insert(record.with_fill(axis, target));
        }
    }
}

/// Main axis of `entity`'s flex parent (WP-24-2/C-L01).
///
/// Walks the ancestors, skipping known pass-through proxy nodes
/// ([`PassThroughNode`] — the `ConstrainedBox`/escape outer+inner pairs,
/// whose default `Row` direction is not a container axis), and qualifies
/// against the first unmarked ancestor: a [`FlexContainerNode`] marker wins
/// (the resolved spawn direction), otherwise an unmarked `Display::Flex`
/// node's own direction counts exactly as the old direct-parent check did.
///
/// `None` when the walk breaks, exhausts its budget in pass-through nodes,
/// or stops at a non-flex ancestor — the caller keeps the both-axes
/// fallback.
fn flex_parent_axis(
    entity: Entity,
    parents: &Query<&ChildOf>,
    container_markers: &Query<&FlexContainerNode>,
    pass_throughs: &Query<&PassThroughNode>,
    nodes: &Query<&mut Node>,
) -> Option<RuntimeAxis> {
    let mut cursor = parents.get(entity).ok()?.parent();
    for _ in 0..MAX_UNBOUNDED_WALK {
        if pass_throughs.get(cursor).is_err() {
            if let Ok(marker) = container_markers.get(cursor) {
                return Some(axis_of(marker.direction));
            }
            return nodes.get(cursor).ok().and_then(|parent_node| {
                (parent_node.display == Display::Flex).then(|| axis_of(parent_node.flex_direction))
            });
        }
        cursor = parents.get(cursor).ok()?.parent();
    }
    None
}

/// Pass 2 of [`sync_flex_runtime_system`]: flex-child tightening and
/// capping plus the loose-child shrink-wrap.
#[allow(
    clippy::too_many_lines,
    reason = "axis resolution, tight/loose writes, and shrink-wrap share the wrapper queries"
)]
fn sync_flex_children(
    flex_children: &Query<(Entity, &FlexChildKind, Option<&Children>)>,
    parents: &Query<&ChildOf>,
    container_markers: &Query<&FlexContainerNode>,
    pass_throughs: &Query<&PassThroughNode>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
) {
    for (entity, kind, children) in flex_children.iter() {
        let Some(children) = children else {
            continue;
        };
        if children.is_empty() {
            continue;
        }
        let axis = flex_parent_axis(entity, parents, container_markers, pass_throughs, nodes);
        // `(axis, is_known_main)`: the known-main entry is the flex
        // parent's own axis — only there does a tight fit override an
        // explicit child size (see the system docs). The no-flex-parent
        // fallback keeps the `auto`-only gate on both axes.
        let axis_options: [Option<(RuntimeAxis, bool)>; 2] = axis.map_or(
            [
                Some((RuntimeAxis::Width, false)),
                Some((RuntimeAxis::Height, false)),
            ],
            |main| [Some((main, true)), None],
        );

        for child in children {
            for (axis, known_main) in axis_options.into_iter().flatten() {
                let Ok(mut child_node) = nodes.get_mut(*child) else {
                    continue;
                };
                match kind {
                    FlexChildKind::Expanded | FlexChildKind::FlexibleTight => {
                        if known_main {
                            // Flutter tight `enforce` (`flex.dart:893`):
                            // the allocation wins over an explicit
                            // main-axis child size; absolute roots keep
                            // the insets/sizing their widget chose.
                            if child_node.position_type == PositionType::Relative
                                && axis.extent(&child_node) != Val::Percent(100.0)
                            {
                                set_extent(&mut child_node, axis, Val::Percent(100.0));
                            }
                        } else if axis.extent(&child_node) == Val::Auto {
                            set_extent(&mut child_node, axis, Val::Percent(100.0));
                        }
                    }
                    FlexChildKind::FlexibleLoose => {
                        if axis.max_extent(&child_node) == Val::Auto {
                            set_max_extent(&mut child_node, axis, Val::Percent(100.0));
                        }
                    }
                }
            }
        }

        if *kind != FlexChildKind::FlexibleLoose {
            continue;
        }
        let Some(axis) = axis else {
            continue;
        };
        let Some(first_child) = children.iter().next().copied() else {
            continue;
        };
        let (Ok(wrapper_computed), Ok(child_computed)) =
            (computed.get(entity), computed.get(first_child))
        else {
            continue;
        };
        // `content_extent` (border box minus padding/border), not
        // `ComputedNode::content_size` -- the latter is the intrinsic
        // content size (already the child's extent) and would never
        // show the wrapper outgrowing a loose child.
        let wrapper_content = content_extent(wrapper_computed, axis);
        let child_extent = logical_size(child_computed, axis)
            + nodes.get(first_child).map_or(0.0, |child_node| {
                margin_axis_px(&child_node.margin, axis, wrapper_content)
            });
        if !extent_changed(wrapper_content, child_extent) {
            continue;
        }
        let Ok(mut wrapper_node) = nodes.get_mut(entity) else {
            continue;
        };
        let settled = matches!(wrapper_node.flex_basis, Val::Px(basis) if !extent_changed(basis, child_extent))
            && wrapper_node.flex_grow == 0.0;
        if !settled {
            wrapper_node.flex_basis = Val::Px(child_extent);
            wrapper_node.flex_grow = 0.0;
        }
    }
}
