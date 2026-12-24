//! Runtime stack sizing: the post-layout half of Flutter's `RenderStack`.
//!
//! Flutter sizes a stack while laying out (`rendering/stack.dart` ›
//! `_computeSize`, `:622`): the largest non-positioned child wins, and a
//! stack with only positioned children takes the biggest size the incoming
//! constraints allow.
//!
//! Bevy/Taffy does not measure absolutely positioned children for an
//! `auto` parent, so [`sync_stack_runtime_system`] reconstructs Flutter's
//! sizing in `UiSystems::PostLayout` (WP-13/A-18) from this frame's fresh
//! [`ComputedNode`] sizes. Its `Node` writes land in the next layout pass:
//! the same accepted one-pass lag as `OverflowBar`
//! (`layout/overflow_bar.rs`).
//!
//! `RenderIndexedStack` measures every child the same way
//! (`rendering/stack.dart:765`, layout is O(N) even though only the
//! selected child paints), so hidden indexed children keep contributing
//! here. The same pass keeps the live [`StackNode::index`] selection
//! applied to the children (WP-8/C18).

use super::flex::StackFit;
use super::runtime_alignment::StackOffsetNode;
use super::runtime_common::{
    AXES, EXACT_F32_EPSILON, ParentProbe, PassThroughNode, ProbeContext, RuntimeAxis,
    RuntimeFillRecord, axis_index, content_extent, extent_changed, logical_size, margin_axis_px,
    padding_border_extent, parent_probe, set_extent, val_is_parent_independent,
};
use super::runtime_flex::{FlexChildKind, FlexContainerNode};
use super::stack::PositionedNode;
use super::visibility::FocusExcluded;
use crate::display::{EffectiveOpacity, UiOpacity};
use bevy::camera::visibility::Visibility;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::{Commands, Query};
use bevy::picking::Pickable;
use bevy::ui::{AlignSelf, ComputedNode, Node, PositionType, Val};
use bevy_a11y::AccessibilityNode;

/// Live stack state for a `Stack`/`IndexedStack` root.
///
/// Spawned by the stack widgets from their `fit` builder state and consumed
/// by [`sync_stack_runtime_system`]. The fields are public so hosts can
/// retune an existing stack at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct StackNode {
    /// How non-positioned children are sized (`Stack.fit`).
    pub fit: StackFit,
    /// Whether only one child is the display child (`IndexedStack`).
    pub indexed: bool,
    /// The display child of an [`IndexedStack`](super::IndexedStack), by
    /// position in the `Children` order (`None` shows nothing, Flutter's
    /// `index: null`).
    ///
    /// Live state (WP-8/C18): hosts retune an existing indexed stack by
    /// mutating this field.
    ///
    /// `sync_stack_runtime_system` flips the per-child `selected` state
    /// (visibility, opacity, `Pickable`, the a11y-hidden flag, and the
    /// [`FocusExcluded`] marker) to match on the next post-layout pass,
    /// mirroring Flutter's index setter (`rendering/stack.dart:785`).
    ///
    /// A plain [`Stack`](super::Stack) carries `None` and
    /// `indexed == false`, so the field is inert there.
    pub index: Option<usize>,
}

/// Pixel extent last written by [`sync_stack_runtime_system`] on a
/// [`StackNode`] root, per axis (WP-13 resize settling).
///
/// The stack sizes its `auto` axes in pixels, which makes the result
/// indistinguishable from a host-chosen pixel size on the `Node`
/// alone. This record is that distinction: a current extent equal to
/// the recorded fill is runtime-owned and is re-measured after a
/// resize, while any other pixel extent stays an explicit host choice.
///
/// Inserted and maintained by the runtime system; hosts should not
/// insert it by hand.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct StackFillNode {
    /// Runtime-filled width in logical pixels, if this system wrote it.
    pub width: Option<f32>,
    /// Runtime-filled height in logical pixels, if this system wrote it.
    pub height: Option<f32>,
}

impl StackFillNode {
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

/// Per-child stack parent data for a direct stack child.
///
/// `positioned` mirrors Flutter's `StackParentData.isPositioned` (set by a
/// `Positioned` root, recognised through [`PositionedNode`]); `selected`
/// marks the single display child of an `IndexedStack` (always `true` for
/// a plain `Stack`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct StackChildNode {
    /// Whether the child is positioned (excluded from stack sizing).
    pub positioned: bool,
    /// Whether the child is the display child.
    pub selected: bool,
}

/// Effective positioned parent data for one stack child: a [`PositionedNode`]
/// root (spawned by `Positioned`) or an explicit `StackChildNode` flag wins;
/// an imperatively attached absolute child with insets or an explicit size
/// counts too, as Flutter would classify it.
fn is_positioned(
    child: Entity,
    child_info: &Query<(
        Option<&StackChildNode>,
        Option<&PositionedNode>,
        Option<&FocusExcluded>,
        Option<&StackOffsetNode>,
    )>,
    nodes: &Query<&mut Node>,
) -> bool {
    let Ok((child_marker, positioned, _, offset_marker)) = child_info.get(child) else {
        return false;
    };
    if positioned.is_some() {
        return true;
    }
    if let Some(child_marker) = child_marker {
        return child_marker.positioned;
    }
    // A runtime custom-alignment offset is not a Flutter `Positioned`
    // child: it stays a size-contributing stack child (WP-29-1/C-L22),
    // even when the offsets it carries would match the authored fallback.
    if offset_marker.is_some() {
        return false;
    }
    nodes.get(child).is_ok_and(|node| {
        // Flutter's `isPositioned` (`rendering/stack.dart:242`): any edge
        // inset *or* an explicit width/height counts (WP-8/C17) — an
        // imperative absolute child carrying only a size is positioned
        // and must not drive the stack size.
        node.position_type == PositionType::Absolute
            && (node.top != Val::Auto
                || node.right != Val::Auto
                || node.bottom != Val::Auto
                || node.left != Val::Auto
                || node.width != Val::Auto
                || node.height != Val::Auto)
    })
}

/// Absolutizes one imperatively appended stack child the way the
/// builder spawn path does (`layout/stack.rs`): a relative child
/// becomes absolute (with `100%` extents under `StackFit::Expand`)
/// and its `align_self` returns to `auto` so the stack alignment
/// owns it.
///
/// Already-absolute children (an appended `Positioned`, a hand-placed
/// absolute node) keep their insets and size untouched. Callers classify
/// `positioned` *before* this runs, so the expand fill written here
/// cannot reclassify the child as positioned.
fn adopt_appended_stack_child(child: Entity, fit: StackFit, nodes: &mut Query<&mut Node>) {
    let Ok(mut node) = nodes.get_mut(child) else {
        return;
    };
    if node.position_type == PositionType::Relative {
        node.position_type = PositionType::Absolute;
        if fit == StackFit::Expand {
            node.width = Val::Percent(100.0);
            node.height = Val::Percent(100.0);
        }
    }
    node.align_self = AlignSelf::Auto;
}

/// Resolves the stack's own `min_*` bound on `axis` to logical pixels
/// (WP-8/C16): pixel bounds directly, percentage bounds against the
/// reconstructed incoming-interval maximum (`rendering/box.dart` ›
/// `enforce` semantics for the bound), falling back to the effective
/// (measured-fallback) maximum while the interval itself is unknown.
///
/// `Auto` and unresolvable units contribute no floor.
fn own_min_px(min_bound: Val, interval_max: Option<f32>, effective_max: Option<f32>) -> f32 {
    match min_bound {
        Val::Px(px) if px.is_finite() => px.max(0.0),
        Val::Percent(percent) if percent.is_finite() && percent >= 0.0 => interval_max
            .or(effective_max)
            .map_or(0.0, |base| (percent / 100.0 * base).max(0.0)),
        _ => 0.0,
    }
}

/// Flips one indexed-stack child's components to its `selected` state
/// (WP-8/C18, the runtime half of the spawn hide in `layout/stack.rs`).
///
/// Only the *transition* is applied (the caller diffs against
/// `StackChildNode::selected`), so a settled child keeps whatever its
/// widget/motion systems wrote.
///
/// Deselection sets/inserts `Visibility::Hidden`, zero
/// `UiOpacity`/`EffectiveOpacity`, `Pickable::IGNORE`, the a11y-hidden
/// *flag* (existing `AccessibilityNode` props are preserved — only
/// `set_hidden` flips), and [`FocusExcluded`].
///
/// Selection restores `Visibility::Inherited` and a full
/// `EffectiveOpacity` in place (the forms the opacity propagation pass
/// itself maintains — removing `EffectiveOpacity` would be re-inserted
/// at `1.0` there anyway). It also removes the inserted
/// `UiOpacity`/`Pickable` (absence is Bevy's default for both), and
/// clears the a11y-hidden flag in place.
#[allow(
    clippy::too_many_arguments,
    reason = "one transition pass over the five hide components; grouping the queries would hide the per-component presence handling"
)]
fn apply_indexed_selection(
    child: Entity,
    selected: bool,
    commands: &mut Commands,
    visibilities: &mut Query<&mut Visibility>,
    opacities: &mut Query<&mut UiOpacity>,
    effective_opacities: &mut Query<&mut EffectiveOpacity>,
    pickables: &mut Query<&mut Pickable>,
    accessibility_nodes: &mut Query<&mut AccessibilityNode>,
    child_info: &Query<(
        Option<&StackChildNode>,
        Option<&PositionedNode>,
        Option<&FocusExcluded>,
        Option<&StackOffsetNode>,
    )>,
) {
    // `Visibility` (paint): hidden while deselected, inherited once
    // selected again (the restore form the other runtime toggles use).
    match visibilities.get_mut(child) {
        Ok(mut visibility) => {
            *visibility = if selected {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
        Err(_) if !selected => {
            commands.entity(child).insert(Visibility::Hidden);
        }
        Err(_) => {}
    }
    // Local/effective opacity: zero while deselected, removed on restore.
    match opacities.get_mut(child) {
        Ok(mut opacity) => {
            if selected {
                commands.entity(child).remove::<UiOpacity>();
            } else {
                opacity.0 = 0.0;
            }
        }
        Err(_) if !selected => {
            commands.entity(child).insert(UiOpacity(0.0));
        }
        Err(_) => {}
    }
    match effective_opacities.get_mut(child) {
        Ok(mut opacity) => {
            // Restore in place at full opacity: the propagation pass
            // owns this component and would re-insert `1.0` on a
            // selected child whose local opacity was removed.
            opacity.0 = if selected { 1.0 } else { 0.0 };
        }
        Err(_) if !selected => {
            commands.entity(child).insert(EffectiveOpacity(0.0));
        }
        Err(_) => {}
    }
    // Picking: ignored while deselected, removed (default pickable) on restore.
    match pickables.get_mut(child) {
        Ok(mut pickable) => {
            if selected {
                commands.entity(child).remove::<Pickable>();
            } else {
                *pickable = Pickable::IGNORE;
            }
        }
        Err(_) if !selected => {
            commands.entity(child).insert(Pickable::IGNORE);
        }
        Err(_) => {}
    }
    // Assistive technology: flip only the hidden flag on an existing
    // node so host-owned semantics props survive the toggle; insert a
    // default hidden node only when the child carries none.
    match accessibility_nodes.get_mut(child) {
        Ok(mut node) => {
            if selected {
                if node.0.is_hidden() {
                    node.0.clear_hidden();
                }
            } else if !node.0.is_hidden() {
                node.0.set_hidden();
            }
        }
        Err(_) if !selected => {
            let mut fresh = AccessibilityNode::default();
            fresh.0.set_hidden();
            commands.entity(child).insert(fresh);
        }
        Err(_) => {}
    }
    // Focus: excluded while deselected (Flutter `ExcludeFocus` around
    // hidden indexed children, `widgets/indexed_stack.dart:453`).
    let excluded = child_info
        .get(child)
        .is_ok_and(|(_, _, excluded, _)| excluded.is_some());
    if selected && excluded {
        commands.entity(child).remove::<FocusExcluded>();
    } else if !selected && !excluded {
        commands.entity(child).insert(FocusExcluded);
    }
}

/// Applies Flutter's stack sizing to every [`StackNode`] in the world.
///
/// Like [`update_overflow_bars_system`](super::update_overflow_bars_system),
/// this runs in `UiSystems::PostLayout` (WP-13/A-18), so it measures
/// this frame's fresh layout and a stack reaches its measured size in
/// the first layout pass after spawn or resize.
///
/// Hosts that register
/// [`UiFoundationPlugin`](crate::UiFoundationPlugin) get this system
/// automatically.
///
/// Per `auto` axis of the stack root (explicit pixel/percentage sizes are
/// never rewritten; a pixel extent equal to the recorded
/// [`StackFillNode`] fill is runtime-owned and re-measured, WP-13),
/// the target border-box extent is:
///
/// - `StackFit::Expand`: the parent's content extent when the parent chain
///   is definite on that axis (Flutter tightens expand children to
///   `constraints.biggest`, `stack.dart:633`), otherwise `0` (Flutter
///   asserts on the unbounded size, `stack.dart:662`; the runtime keeps
///   the documented shrink-to-minimum deviation instead of failing);
/// - `StackFit::Passthrough` with a definite parent: the parent's content
///   extent (floored by the incoming interval minimum, WP-8/C16);
/// - otherwise the largest directly measured extent over the
///   non-positioned children (hidden `IndexedStack` children included)
///   plus the stack's own padding/border;
/// - with no non-positioned children: the parent's content extent when
///   definite, otherwise padding/border only (an empty stack — Flutter
///   takes `biggest`/`smallest` there, `stack.dart:624`; the unbounded
///   empty stack stays a documented deviation).
///
/// Every target is then floored by the stack's own `min_*` bound
/// (percentage minima resolved against the incoming interval maximum,
/// WP-8/C16) and clamped to the definite incoming maximum minus the
/// stack's margins.
///
/// That is Flutter's `constraints.constrain` on the computed size
/// (`stack.dart:651`), with the floor winning a min/max conflict the way
/// `normalize` raises the maximum (`rendering/box.dart`).
///
/// Passthrough fill (WP-8/C16) keys off the stack's *definite* size per
/// axis, decided independently of the stack's own extent. A runtime
/// parent-biggest fill, a host pixel/viewport extent, or a percentage
/// extent over a definite parent chain all make the axis definite.
///
/// Non-positioned children with an `auto` axis then receive `100%` — so
/// a passthrough child fills a pixel-sized stack too, not only a
/// parent-biggest one.
///
/// (Flutter passes its incoming constraints through unchanged,
/// `stack.dart:634`; definiteness of the stack's own size stands in for
/// that interval here.)
///
/// Indexed selection (WP-8/C18): for an `indexed` stack whose
/// [`StackNode::index`] no longer matches a child's
/// `StackChildNode::selected`, the child's hide components are flipped
/// to the new state in this pass (see `apply_indexed_selection`) and
/// the marker is updated; settled children are untouched.
///
/// Appended children (WP audit): a direct child attached after spawn
/// without a `StackChildNode` is adopted on the next pass. It is
/// absolutized exactly like a builder child (`StackFit::Expand` fills it
/// to `100%`), marked, and (for an indexed stack) selected/hidden by
/// position, so `spawn_into(Some(stack))` behaves like the builder path.
///
/// A child appended as `Positioned` (or otherwise already absolute with
/// insets or a size) keeps its positioned classification and offsets.
///
/// Writes are delta-gated, so a settled stack is left untouched.
#[allow(
    clippy::too_many_lines,
    reason = "one gated pass: measuring non-positioned children and deciding both stack axes share the resolved queries and writes"
)]
pub fn sync_stack_runtime_system(
    mut commands: Commands,
    parents: Query<&ChildOf>,
    stacks: Query<(
        Entity,
        &StackNode,
        Option<&Children>,
        Option<&StackFillNode>,
    )>,
    // One combined probe for the three per-child markers this pass
    // tests (selection, positioned classification, focus exclusion):
    // separate queries would push the system past Bevy's
    // 16-parameter limit (WP-24-2).
    child_info: Query<(
        Option<&StackChildNode>,
        Option<&PositionedNode>,
        Option<&FocusExcluded>,
        Option<&StackOffsetNode>,
    )>,
    computed: Query<&ComputedNode>,
    mut nodes: Query<&mut Node>,
    flex_containers: Query<&FlexContainerNode>,
    flex_children: Query<&FlexChildKind>,
    pass_throughs: Query<&PassThroughNode>,
    all_children: Query<&Children>,
    mut visibilities: Query<&mut Visibility>,
    mut opacities: Query<&mut UiOpacity>,
    mut effective_opacities: Query<&mut EffectiveOpacity>,
    mut pickables: Query<&mut Pickable>,
    mut accessibility_nodes: Query<&mut AccessibilityNode>,
    context: ProbeContext,
) {
    for (entity, marker, children, fill) in &stacks {
        let Some(children) = children else {
            continue;
        };
        // Indexed selection (WP-8/C18): flip each child whose live
        // `StackNode::index` disagrees with its spawned `selected`
        // marker. A child imperatively attached without a marker is
        // aligned (and marked) on this pass, so hosts can append to an
        // indexed stack after spawn. Plain stacks never toggle.
        if marker.indexed {
            for (position, child) in children.iter().enumerate() {
                let child = *child;
                let selected = marker.index == Some(position);
                let current = child_info
                    .get(child)
                    .ok()
                    .and_then(|(marker, _, _, _)| marker)
                    .copied();
                if current.is_some_and(|current| current.selected == selected) {
                    continue;
                }
                let positioned = current.map_or_else(
                    || is_positioned(child, &child_info, &nodes),
                    |current| current.positioned,
                );
                if current.is_none() {
                    // Appended after spawn: absolutize like a builder
                    // child before the selection lands, so the page
                    // is stack-aligned instead of a relative flex slot.
                    adopt_appended_stack_child(child, marker.fit, &mut nodes);
                }
                apply_indexed_selection(
                    child,
                    selected,
                    &mut commands,
                    &mut visibilities,
                    &mut opacities,
                    &mut effective_opacities,
                    &mut pickables,
                    &mut accessibility_nodes,
                    &child_info,
                );
                commands.entity(child).insert(StackChildNode {
                    positioned,
                    selected,
                });
            }
        } else {
            // Plain-stack adoption: a direct child appended after
            // spawn (`spawn_into(Some(stack))`, `ChildOf`) carries no
            // `StackChildNode` (the builder spawn inserts one per
            // child). Adopt it on this pass exactly like a builder
            // child — absolutize (expand fill under `StackFit::Expand`)
            // and mark it non-positioned/selected, classified before
            // the absolutize so an appended `Positioned` keeps its
            // positioned status and insets.
            for child in children {
                let child = *child;
                let has_marker = child_info
                    .get(child)
                    .ok()
                    .and_then(|(marker, _, _, _)| marker)
                    .is_some();
                if has_marker {
                    continue;
                }
                let positioned = is_positioned(child, &child_info, &nodes);
                adopt_appended_stack_child(child, marker.fit, &mut nodes);
                commands.entity(child).insert(StackChildNode {
                    positioned,
                    selected: true,
                });
            }
        }
        let Ok(own_computed) = computed.get(entity) else {
            continue;
        };
        let own_padding_border = [
            padding_border_extent(own_computed, RuntimeAxis::Width),
            padding_border_extent(own_computed, RuntimeAxis::Height),
        ];
        let own_content = [
            content_extent(own_computed, RuntimeAxis::Width),
            content_extent(own_computed, RuntimeAxis::Height),
        ];
        let own_actual = [
            logical_size(own_computed, RuntimeAxis::Width),
            logical_size(own_computed, RuntimeAxis::Height),
        ];
        let (own_extent, own_min, own_margin) = match nodes.get(entity) {
            Ok(node) => (
                [node.width, node.height],
                [node.min_width, node.min_height],
                node.margin,
            ),
            Err(_) => continue,
        };
        // An axis is runtime-sized when it is still `auto` or when it
        // holds the pixel value this system last filled (recorded in
        // `StackFillNode`, WP-13): the latter lets a settled stack
        // follow a parent resize instead of freezing at its first
        // fill, while any other pixel/percentage extent stays an
        // explicit host choice.
        let mut fillable = [false; 2];
        for axis in AXES {
            let index = axis_index(axis);
            let recorded = fill.and_then(|fill| fill.fill_of(axis));
            fillable[index] = own_extent[index] == Val::Auto
                || matches!(own_extent[index], Val::Px(px) if recorded.is_some_and(|filled| (filled - px).abs() <= EXACT_F32_EPSILON));
        }

        // Parent-biggest comes from the reconstructed incoming interval
        // (WP-2): through a shrink-wrapping parent the definite maximum
        // above it is the stack's biggest size (`stack.dart:631`), not
        // the parent's measured content. Unresolvable axes fall back to
        // the measured parent content on a definite chain.
        let probe = parent_probe(
            entity,
            &parents,
            &all_children,
            &computed,
            &nodes,
            &flex_containers,
            &flex_children,
            &pass_throughs,
            context.viewport_for(entity),
        );
        let parent_content = probe.map_or([0.0_f32; 2], |probe| probe.fallback_content);
        let percent_base_width = probe.map_or(0.0, ParentProbe::percent_base_width);
        let mut definite = [false; 2];
        let mut parent_max = [0.0_f32; 2];
        for axis in AXES {
            let index = axis_index(axis);
            definite[index] = probe.is_some_and(|probe| probe.is_definite(axis));
            parent_max[index] = probe
                .and_then(|probe| probe.effective_max(axis))
                .unwrap_or(parent_content[index]);
        }

        // Measure the non-positioned children (hidden indexed children
        // included: Flutter lays out every child, `stack.dart:765`).
        let mut has_non_positioned = false;
        let mut largest = [0.0_f32; 2];
        for child in children {
            let child = *child;
            if is_positioned(child, &child_info, &nodes) {
                continue;
            }
            has_non_positioned = true;
            let Ok(child_computed) = computed.get(child) else {
                continue;
            };
            let child_margin = match nodes.get(child) {
                Ok(node) => node.margin,
                Err(_) => continue,
            };
            for axis in AXES {
                let index = axis_index(axis);
                let extent = logical_size(child_computed, axis)
                    + margin_axis_px(
                        &child_margin,
                        axis,
                        own_content[axis_index(RuntimeAxis::Width)],
                    );
                largest[index] = largest[index].max(extent.max(0.0));
            }
        }

        // Decide the parent-biggest axes first: passthrough fills keys off it.
        let mut parent_biggest = [false; 2];
        let mut targets = [0.0_f32; 2];
        for axis in AXES {
            let index = axis_index(axis);
            if !fillable[index] {
                continue;
            }
            let own_margin_px = margin_axis_px(&own_margin, axis, percent_base_width);
            let parent_target = (parent_max[index] - own_margin_px).max(0.0);
            let raw_target = match marker.fit {
                StackFit::Expand => {
                    parent_biggest[index] = definite[index];
                    if definite[index] { parent_target } else { 0.0 }
                }
                StackFit::Passthrough if definite[index] => {
                    parent_biggest[index] = true;
                    parent_target
                }
                _ if has_non_positioned => largest[index] + own_padding_border[index],
                _ if definite[index] => {
                    parent_biggest[index] = true;
                    parent_target
                }
                _ => own_padding_border[index],
            };
            // WP-8/C16 floors and clamp: the stack's own `min_*` bound
            // (percentage minima against the reconstructed interval
            // maximum) floors every target — Flutter starts `_computeSize`
            // at `constraints.minWidth/minHeight` (`stack.dart:628`) and
            // a host-stamped minimum is this box's incoming minimum in
            // Bevy's model. A passthrough target additionally floors at
            // the incoming interval minimum (minus margins), and a
            // definite target clamps to the incoming maximum the way
            // `constrain` caps the computed size (`stack.dart:651`),
            // with the floor winning a min/max conflict.
            let interval = probe.map(|probe| probe.interval(axis));
            let floor_px = own_min_px(
                own_min[index],
                interval.and_then(|interval| interval.max),
                probe.and_then(|probe| probe.effective_max(axis)),
            );
            let floor_px = if marker.fit == StackFit::Passthrough {
                let parent_min_px = interval
                    .and_then(|interval| interval.min)
                    .map_or(0.0, |min| (min - own_margin_px).max(0.0));
                floor_px.max(parent_min_px)
            } else {
                floor_px
            };
            let mut target = raw_target.max(floor_px);
            if definite[index] {
                target = target.min(parent_target.max(floor_px));
            }
            targets[index] = target;
        }

        let mut fill_record = fill.copied().unwrap_or(StackFillNode {
            width: None,
            height: None,
        });
        let mut fill_changed = false;
        for axis in AXES {
            let index = axis_index(axis);
            if !fillable[index] {
                continue;
            }
            let target = targets[index];
            let already =
                matches!(own_extent[index], Val::Px(current) if !extent_changed(current, target));
            // A stale recorded fill must be rewritten even when the
            // layout already shrinks/stretches the box to the target
            // (the computed size masks the wrong style value); an
            // `auto` axis whose computed size already matches is left
            // automatic instead of being frozen at the target.
            if already
                || (own_extent[index] == Val::Auto && !extent_changed(own_actual[index], target))
            {
                continue;
            }
            if let Ok(mut node) = nodes.get_mut(entity) {
                set_extent(&mut node, axis, Val::Px(target));
                fill_record = fill_record.with_fill(axis, target);
                fill_changed = true;
            }
        }
        if fill_changed {
            commands.entity(entity).insert(fill_record);
        }

        // Passthrough fill (WP-8/C16): per axis, independently of the
        // stack's own extent kind. An axis counts as definite-sized when
        // - the runtime just sized this (still fillable) axis to the
        //   parent's biggest extent, or
        // - the host extent is a finite pixel / parent-independent
        //   (viewport/font) size, or
        // - the host extent is a percentage over a definite parent
        //   chain (reconstructed interval or measured fallback).
        // A recorded runtime fill from the largest-child branch is
        // `fillable`, so it never promotes itself to definite here.
        let mut stack_definite = parent_biggest;
        for axis in AXES {
            let index = axis_index(axis);
            if fillable[index] {
                continue;
            }
            stack_definite[index] = match own_extent[index] {
                Val::Px(px) => px.is_finite(),
                value if val_is_parent_independent(value) => true,
                Val::Percent(_) => definite[index],
                _ => false,
            };
        }
        if marker.fit == StackFit::Passthrough && stack_definite.iter().any(|flag| *flag) {
            for child in children {
                let child = *child;
                if is_positioned(child, &child_info, &nodes) {
                    continue;
                }
                let Ok(mut child_node) = nodes.get_mut(child) else {
                    continue;
                };
                for axis in AXES {
                    if stack_definite[axis_index(axis)] && axis.extent(&child_node) == Val::Auto {
                        set_extent(&mut child_node, axis, Val::Percent(100.0));
                    }
                }
            }
        }
    }
}
