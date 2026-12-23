//! `CustomMultiChildLayout`: delegate-driven layout of many
//! children (WP-27-2/C-L21).
//!
//! Flutter's `CustomMultiChildLayout`
//! (`widgets/basic.dart:2692`; `RenderCustomMultiChildLayoutBox`,
//! `rendering/custom_layout.dart:309-430`) sizes itself through
//! `MultiChildLayoutDelegate.getSize`, then runs
//! `performLayout(size)` in which the delegate calls
//! `layoutChild(id, constraints)` exactly once per child and
//! `positionChild(id, offset)` to place it.
//!
//! Children are identified by a `LayoutId` each; the size returned by
//! `layoutChild` feeds the next child's constraints and position (the
//! `FollowTheLeader` example in `custom_layout.dart:81-99`).
//!
//! Bevy/Taffy exposes neither the incoming constraints nor a
//! mid-layout hook, so this specialization follows the
//! marker+runtime pattern of the other foundation passes
//! (WP-13/A-18):
//!
//! - children spawn absolutely positioned at the origin (like
//!   [`super::Stack`] children), and — unlike `LayoutBuilder` —
//!   the child entities are never rebuilt or despawned by the
//!   pass: the same entities stay direct children for the life
//!   of the layout (state, focus, and scroll survive a delegate
//!   retune). A child appended after spawn is absolutized by the
//!   runtime pass on its next stamp (see `stamp_child_position`),
//!   so appended children behave exactly like builder children;
//! - [`sync_custom_multi_child_layout_system`] prices the incoming
//!   interval (WP-2, see the `multi_child` module), calls the
//!   delegate's `getSize` closure and constrains the result into
//!   it, then runs the `performLayout` closure against a
//!   [`MultiChildLayoutContext`] built from this frame's container
//!   size and child measurements. `layoutChild` records the
//!   child's [`BoxConstraints`] (stamped onto the child root as
//!   pixel `min_*`/`max_*` bounds) and returns the child's
//!   measured size constrained into them; `positionChild` records
//!   the offset (stamped as pixel `left`/`top` insets);
//! - child identity is the child's index in the `Children` order
//!   — Bevy has no `LayoutId` parent-data widget, so indexes
//!   replace Flutter's ids (`0`, `1`, … in the Flutter tests are
//!   already indexes). Reordering children reassigns their ids;
//!   respawn to remap meaningfully.
//!
//! Deliberate boundaries: `layoutChild` cannot lay the child out
//! synchronously (no solver hook), so its return value is priced
//! from this frame's measurement constrained into the requested
//! interval.
//!
//! A tight request therefore reports the tight size immediately, and a
//! loose size settles one pass after a content change, like every runtime
//! pass here.
//!
//! A child the delegate forgets to lay out debug-asserts (Flutter throws
//! the same error, `custom_layout.dart:190-205`) and falls back to loose
//! container constraints at the origin; laying a child out twice
//! debug-asserts and keeps the first call.
//!
//! The delegate owns each child root's bounds and insets while it stands
//! in the layout.
//!
//! Delegate invalidation mirrors `RenderCustomMultiChildLayoutBox`: a
//! delegate swap is filtered through
//! [`CustomMultiChildLayoutDelegate::should_relayout`] (default: closure
//! identity of `getSize`/`performLayout`, so a fresh closure relayouts),
//! and [`CustomMultiChildLayoutNode::request_relayout`] is the ECS
//! counterpart of Flutter's relayout listenable (`markNeedsLayout`).
//!
//! A settled layout with unchanged constraints, children and child
//! measurements skips the delegate closures entirely; cached constraints
//! and offsets are still re-applied delta-gated so the delegate keeps
//! ownership of the child roots.

use super::box_constraints::BoxConstraints;
use super::multi_child::{
    price_multi_child_interval, resolve_own_size, stamp_child_constraints, stamp_child_position,
};
use super::runtime_common::{PassThroughNode, ProbeContext, RuntimeAxis, logical_size};
use super::runtime_flex::{FlexChildKind, FlexContainerNode};
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use crate::numeric::finite_or;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::ui::{AlignSelf, ComputedNode, Node, PositionType, Val};
use std::sync::{Arc, OnceLock};

/// Sizes a [`CustomMultiChildLayout`] from the incoming
/// constraints, mirroring `MultiChildLayoutDelegate.getSize`.
pub type MultiChildGetSizeFn = Arc<dyn Fn(BoxConstraints) -> Vec2 + Send + Sync + 'static>;

/// Lays out and positions the children of a
/// [`CustomMultiChildLayout`], mirroring
/// `MultiChildLayoutDelegate.performLayout`
/// (`rendering/custom_layout.dart:286-290`).
pub type MultiChildPerformLayoutFn =
    Arc<dyn Fn(&mut MultiChildLayoutContext) + Send + Sync + 'static>;

/// Decides whether replacing one [`CustomMultiChildLayoutDelegate`]
/// requires a new layout pass, mirroring
/// `MultiChildLayoutDelegate.shouldRelayout`
/// (`rendering/custom_layout.dart:291-297`).
///
/// The arguments are `(new, old)`.
pub type MultiChildShouldRelayoutFn = Arc<
    dyn Fn(&CustomMultiChildLayoutDelegate, &CustomMultiChildLayoutDelegate) -> bool
        + Send
        + Sync
        + 'static,
>;

/// The layout-time view of a [`CustomMultiChildLayout`] handed to the delegate.
///
/// Mirrors the `layoutChild`/`positionChild`/`hasChild` surface of
/// `MultiChildLayoutDelegate` (`rendering/custom_layout.dart:122-210`).
///
/// Child ids are indexes into the child list (see the module docs). The
/// context is valid for one `performLayout` invocation inside
/// [`sync_custom_multi_child_layout_system`].
#[derive(Debug, Clone, PartialEq)]
pub struct MultiChildLayoutContext {
    size: Vec2,
    child_sizes: Vec<Vec2>,
    constraints: Vec<Option<BoxConstraints>>,
    offsets: Vec<Option<Vec2>>,
}

impl MultiChildLayoutContext {
    /// Creates a context for one layout pass over `child_sizes`
    /// inside a container of `size`.
    fn new(size: Vec2, child_sizes: Vec<Vec2>) -> Self {
        let count = child_sizes.len();
        Self {
            size,
            child_sizes,
            constraints: vec![None; count],
            offsets: vec![None; count],
        }
    }

    /// The size `performLayout` lays out in (Flutter's
    /// `performLayout(size)` argument — the delegate's `getSize`
    /// result constrained into the incoming interval).
    #[must_use]
    pub const fn size(&self) -> Vec2 {
        self.size
    }

    /// The number of children the delegate may address.
    #[must_use]
    pub const fn child_count(&self) -> usize {
        self.child_sizes.len()
    }

    /// Whether a child with `index` exists (Flutter's
    /// `hasChild`, `rendering/custom_layout.dart:141` — here the
    /// id is the child's index).
    #[must_use]
    pub fn has_child(&self, index: usize) -> bool {
        self.child_sizes.get(index).is_some()
    }

    /// The size of child `index` as laid out this frame, or
    /// `None` when out of range. `layoutChild`'s return value is
    /// this size constrained into the requested interval.
    #[must_use]
    pub fn get_child_size(&self, index: usize) -> Option<Vec2> {
        self.child_sizes.get(index).copied()
    }

    /// Asks child `index` to lay out under `constraints` and returns its
    /// size: the child's measured size constrained into the normalized
    /// interval.
    ///
    /// Flutter lays the child out synchronously and returns its fresh size
    /// (`rendering/custom_layout.dart:146-182`); here the stamp lands in the
    /// next layout pass, so a tight request reports the tight size now and a
    /// loose size settles a pass later.
    ///
    /// Must be called exactly once per child per pass — a second call
    /// debug-asserts and is ignored.
    pub fn layout_child(&mut self, index: usize, constraints: BoxConstraints) -> Vec2 {
        let normalized = constraints.normalize();
        debug_assert!(
            self.child_sizes.get(index).is_some(),
            "layoutChild called for a non-existent child {index} \
             ({} children)",
            self.child_sizes.len()
        );
        let Some(slot) = self.constraints.get_mut(index) else {
            return normalized.smallest();
        };
        debug_assert!(
            slot.is_none(),
            "Each child must be laid out exactly once \
             (child {index} was laid out more than once)"
        );
        if slot.is_none() {
            *slot = Some(normalized);
        }
        let measured = self.child_sizes[index];
        normalized.constrain_size(measured.x, measured.y)
    }

    /// Specifies child `index`'s origin relative to this layout's
    /// origin (Flutter's `positionChild`,
    /// `rendering/custom_layout.dart:192-210`); non-finite
    /// components read as `0.0`. Children never positioned stay
    /// at the origin. Calling it more than once keeps the last
    /// offset, like Flutter's parent-data write.
    pub fn position_child(&mut self, index: usize, offset: Vec2) {
        debug_assert!(
            self.child_sizes.get(index).is_some(),
            "positionChild called for a non-existent child {index} \
             ({} children)",
            self.child_sizes.len()
        );
        if let Some(slot) = self.offsets.get_mut(index) {
            *slot = Some(Vec2::new(
                finite_or(offset.x, 0.0),
                finite_or(offset.y, 0.0),
            ));
        }
    }
}

/// The delegate behind a [`CustomMultiChildLayout`], mirroring Flutter's delegate as closures.
///
/// Mirrors Flutter's `MultiChildLayoutDelegate`
/// (`rendering/custom_layout.dart:122-304`).
///
/// Delegate swaps are filtered through [`Self::should_relayout`] like
/// `RenderCustomMultiChildLayoutBox.delegate`
/// (`rendering/custom_layout.dart:372-382`); the relayout listenable is the
/// explicit [`CustomMultiChildLayoutNode::request_relayout`].
///
/// The default predicate compares closure identities (a fresh
/// `getSize`/`performLayout` closure requests relayout); supply a predicate
/// when the delegate carries comparable state.
#[derive(Clone)]
pub struct CustomMultiChildLayoutDelegate {
    sizer: MultiChildGetSizeFn,
    performer: MultiChildPerformLayoutFn,
    should_relayout: MultiChildShouldRelayoutFn,
}

impl std::fmt::Debug for CustomMultiChildLayoutDelegate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CustomMultiChildLayoutDelegate")
            .field("get_size", &"<fn>")
            .field("perform_layout", &"<fn>")
            .field("should_relayout", &"<fn>")
            .finish()
    }
}

/// Flutter's default `getSize`: the biggest size the constraints
/// allow (`rendering/custom_layout.dart:282`).
const fn multi_child_default_size(constraints: BoxConstraints) -> Vec2 {
    constraints.biggest()
}

/// Lays every child out loose in the container at the origin —
/// the fallback `performLayout` when a delegate supplies none.
fn multi_child_default_perform(context: &mut MultiChildLayoutContext) {
    let size = context.size();
    let loose = BoxConstraints::loose(size.x, size.y);
    for index in 0..context.child_count() {
        context.layout_child(index, loose);
        context.position_child(index, Vec2::ZERO);
    }
}

/// Default `shouldRelayout`: closure-identity comparison of the
/// layout-affecting closures (`getSize`, `performLayout`).
fn multi_child_default_should_relayout(
    new: &CustomMultiChildLayoutDelegate,
    old: &CustomMultiChildLayoutDelegate,
) -> bool {
    !Arc::ptr_eq(&new.sizer, &old.sizer) || !Arc::ptr_eq(&new.performer, &old.performer)
}

/// Shared default closures, so two freshly built default delegates
/// compare equal through [`CustomMultiChildLayoutDelegate::same_callbacks`].
fn multi_child_defaults() -> &'static CustomMultiChildLayoutDelegate {
    static DEFAULTS: OnceLock<CustomMultiChildLayoutDelegate> = OnceLock::new();
    DEFAULTS.get_or_init(|| CustomMultiChildLayoutDelegate {
        sizer: Arc::new(multi_child_default_size),
        performer: Arc::new(multi_child_default_perform),
        should_relayout: Arc::new(multi_child_default_should_relayout),
    })
}

impl CustomMultiChildLayoutDelegate {
    /// Creates a delegate whose `performLayout` closure is
    /// `perform_layout`, with Flutter's default `getSize`
    /// (biggest).
    #[must_use]
    pub fn new(
        perform_layout: impl Fn(&mut MultiChildLayoutContext) + Send + Sync + 'static,
    ) -> Self {
        let defaults = multi_child_defaults();
        Self {
            sizer: Arc::clone(&defaults.sizer),
            performer: Arc::new(perform_layout),
            should_relayout: Arc::clone(&defaults.should_relayout),
        }
    }

    /// Replaces the `getSize` closure (Flutter's `getSize`
    /// override, `rendering/custom_layout.dart:282`): the
    /// returned size is constrained into the incoming interval
    /// by the pass (`rendering/custom_layout.dart:360-363`), so
    /// a tight parent always wins over the delegate's size.
    #[must_use]
    pub fn get_size(
        mut self,
        get_size: impl Fn(BoxConstraints) -> Vec2 + Send + Sync + 'static,
    ) -> Self {
        self.sizer = Arc::new(get_size);
        self
    }

    /// Replaces the `performLayout` closure.
    #[must_use]
    pub fn perform_layout(
        mut self,
        perform_layout: impl Fn(&mut MultiChildLayoutContext) + Send + Sync + 'static,
    ) -> Self {
        self.performer = Arc::new(perform_layout);
        self
    }

    /// Replaces the `shouldRelayout` predicate (Flutter
    /// `MultiChildLayoutDelegate.shouldRelayout`,
    /// `rendering/custom_layout.dart:291-297`): called as
    /// `predicate(new, old)` when the marker's delegate changes.
    #[must_use]
    pub fn should_relayout(
        mut self,
        predicate: impl Fn(&Self, &Self) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.should_relayout = Arc::new(predicate);
        self
    }

    /// Whether `self` (the new delegate) needs a relayout compared to
    /// `old` (`shouldRelayout`).
    #[must_use]
    pub fn relayouts_from(&self, old: &Self) -> bool {
        (self.should_relayout)(self, old)
    }

    /// Whether both delegates share every closure identity (an
    /// unchanged clone), so no invalidation callback needs to run.
    fn same_callbacks(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.sizer, &other.sizer)
            && Arc::ptr_eq(&self.performer, &other.performer)
            && Arc::ptr_eq(&self.should_relayout, &other.should_relayout)
    }

    /// The delegate's raw `getSize` result for `constraints`
    /// (before the pass constrains it into the interval).
    #[must_use]
    pub fn size_for(&self, constraints: BoxConstraints) -> Vec2 {
        (self.sizer)(constraints)
    }

    /// Runs the delegate's `performLayout` closure over `context`.
    pub fn perform(&self, context: &mut MultiChildLayoutContext) {
        (self.performer)(context);
    }
}

impl Default for CustomMultiChildLayoutDelegate {
    fn default() -> Self {
        multi_child_defaults().clone()
    }
}

/// Layout inputs that force [`sync_custom_multi_child_layout_system`]
/// to re-run the delegate closures when they change.
#[derive(Clone, PartialEq)]
struct CustomLayoutInputs {
    constraints: BoxConstraints,
    extents: [Val; 2],
    pad_border: [f32; 2],
    measured_content: [f32; 2],
    children: Vec<Entity>,
    child_sizes: Vec<Vec2>,
}

/// Cached delegate outputs and invalidation snapshot of a
/// [`CustomMultiChildLayoutNode`].
#[derive(Clone)]
struct CustomLayoutCache {
    /// Delegate snapshot last checked for swap invalidation.
    seen_delegate: CustomMultiChildLayoutDelegate,
    /// Inputs of the last layout pass (`None` before the first pass).
    layout_inputs: Option<CustomLayoutInputs>,
    /// Child constraints produced by the last layout pass (by index).
    child_constraints: Vec<BoxConstraints>,
    /// Child offsets produced by the last layout pass (by index).
    child_offsets: Vec<Vec2>,
}

/// Live custom-layout state of a [`CustomMultiChildLayout`] root.
///
/// Spawned by [`CustomMultiChildLayout`] and consumed by
/// [`sync_custom_multi_child_layout_system`].
///
/// `delegate` is public so hosts can swap the closures on a live layout
/// (the next pass filters the swap through `shouldRelayout` — Flutter's
/// delegate setter); `applied_*` record the border-box pixel extents the
/// pass last wrote.
///
/// Use [`Self::request_relayout`] to model Flutter's relayout listenable /
/// dirty notification. Adding fields here is a breaking change for external
/// struct literals.
#[derive(Clone, Component)]
pub struct CustomMultiChildLayoutNode {
    /// The delegate sizing the layout and placing its children.
    pub delegate: CustomMultiChildLayoutDelegate,
    /// Border-box width in logical pixels last written by the pass.
    pub applied_width: Option<f32>,
    /// Border-box height in logical pixels last written by the pass.
    pub applied_height: Option<f32>,
    relayout_pending: bool,
    cache: CustomLayoutCache,
}

impl CustomMultiChildLayoutNode {
    /// Marks the layout for a delegate relayout on the next pass (the
    /// ECS counterpart of Flutter's relayout listenable /
    /// `markNeedsLayout`): `getSize` and `performLayout` re-run even
    /// when constraints, children and child sizes are unchanged.
    pub const fn request_relayout(&mut self) {
        self.relayout_pending = true;
    }
}

impl std::fmt::Debug for CustomMultiChildLayoutNode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CustomMultiChildLayoutNode")
            .field("delegate", &self.delegate)
            .field("applied_width", &self.applied_width)
            .field("applied_height", &self.applied_height)
            .field("relayout_pending", &self.relayout_pending)
            .field("cache", &"<cache>")
            .finish()
    }
}

/// Sizes and positions its children through a delegate,
/// equivalent to Flutter's `CustomMultiChildLayout`
/// (`widgets/basic.dart:2692`).
///
/// The delegate's `getSize` fixes the container size independent of the
/// children (Flutter's rule — a size that must derive from child sizes is a
/// custom render object there, and a `Stack`-measured or flex layout here).
///
/// `performLayout` then decides every child's constraints (`layoutChild`)
/// and offset (`positionChild`) by index.
///
/// Unlike [`super::LayoutBuilder`], child entities are preserved across
/// delegate retunes and resizes — only their `Node` bounds and insets are
/// restamped.
///
/// Field ownership: [`sync_custom_multi_child_layout_system`]
/// owns the root's runtime-sized `width`/`height` and each child
/// root's `min_*`/`max_*` bounds and `left`/`top` insets.
pub struct CustomMultiChildLayout {
    style: UiStyle,
    delegate: CustomMultiChildLayoutDelegate,
    children: Vec<AnyUiElement>,
}

impl CustomMultiChildLayout {
    /// Creates a custom multi-child layout driven by `delegate`.
    #[must_use]
    pub fn new(delegate: CustomMultiChildLayoutDelegate) -> Self {
        Self {
            style: UiStyle::default(),
            delegate,
            children: Vec::new(),
        }
    }

    /// Creates a layout with the default delegate (biggest size;
    /// every child loose in the container at the origin).
    #[must_use]
    pub fn new_default() -> Self {
        Self::new(CustomMultiChildLayoutDelegate::default())
    }

    /// Replaces the delegate (Flutter's `delegate` field; the
    /// render object re-prices from the new closures on the next
    /// pass).
    #[must_use]
    pub fn delegate(mut self, delegate: CustomMultiChildLayoutDelegate) -> Self {
        self.delegate = delegate;
        self
    }
}

impl Default for CustomMultiChildLayout {
    fn default() -> Self {
        Self::new_default()
    }
}

impl Styled for CustomMultiChildLayout {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for CustomMultiChildLayout {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for CustomMultiChildLayout {
    fn spawn_into(
        self,
        commands: &mut bevy::ecs::system::Commands,
        parent: Option<Entity>,
    ) -> Entity {
        let Self {
            style,
            delegate,
            children,
        } = self;
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert(CustomMultiChildLayoutNode {
            cache: CustomLayoutCache {
                seen_delegate: delegate.clone(),
                layout_inputs: None,
                child_constraints: Vec::new(),
                child_offsets: Vec::new(),
            },
            delegate,
            applied_width: None,
            applied_height: None,
            relayout_pending: false,
        });
        for child in children {
            let entity = child.spawn_into(commands, Some(root));
            // The delegate positions every child by index, so the
            // children spawn absolute at the origin — the stack
            // pattern — and Taffy never flow-places them.
            commands
                .entity(entity)
                .entry::<Node>()
                .and_modify(|mut node| {
                    node.position_type = PositionType::Absolute;
                    node.left = Val::Px(0.0);
                    node.top = Val::Px(0.0);
                    node.right = Val::Auto;
                    node.bottom = Val::Auto;
                    node.align_self = AlignSelf::Auto;
                });
        }
        root
    }
}

/// Applies one custom multi-child layout: prices the interval,
/// sizes the root, runs `performLayout`, and stamps the recorded
/// child constraints and offsets.
#[allow(
    clippy::too_many_arguments,
    reason = "the pass shares the runtime query set with the other PostLayout systems"
)]
fn sync_one_custom_multi_child_layout(
    entity: Entity,
    marker: &mut CustomMultiChildLayoutNode,
    children: Option<&Children>,
    parents: &Query<&ChildOf>,
    all_children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    viewport: Vec2,
) {
    let Some(priced) = price_multi_child_interval(
        entity,
        parents,
        all_children,
        computed,
        nodes,
        flex_containers,
        flex_children,
        pass_throughs,
        viewport,
    ) else {
        return;
    };
    let kids: Vec<Entity> = children.map_or_default(|children| children.iter().copied().collect());
    let child_sizes: Vec<Vec2> = kids
        .iter()
        .map(|child| {
            computed.get(*child).map_or(Vec2::ZERO, |own| {
                Vec2::new(
                    logical_size(own, RuntimeAxis::Width),
                    logical_size(own, RuntimeAxis::Height),
                )
            })
        })
        .collect();

    // Flutter's delegate setter (`rendering/custom_layout.dart:372-382`).
    let mut needs_relayout = marker.relayout_pending;
    if !marker.delegate.same_callbacks(&marker.cache.seen_delegate) {
        let old = marker.cache.seen_delegate.clone();
        if marker.delegate.relayouts_from(&old) {
            needs_relayout = true;
        }
        marker.cache.seen_delegate = marker.delegate.clone();
    }
    marker.relayout_pending = false;

    let inputs = CustomLayoutInputs {
        constraints: priced.constraints,
        extents: priced.extents,
        pad_border: priced.pad_border,
        measured_content: priced.measured_content,
        children: kids.clone(),
        child_sizes: child_sizes.clone(),
    };
    if marker.cache.layout_inputs.as_ref() != Some(&inputs) {
        needs_relayout = true;
    }
    if needs_relayout {
        let delegate_size = marker.delegate.size_for(priced.constraints);
        let mut applied = [marker.applied_width, marker.applied_height];
        let own_size = resolve_own_size(entity, nodes, &priced, delegate_size, &mut applied);
        marker.applied_width = applied[0];
        marker.applied_height = applied[1];

        let mut context = MultiChildLayoutContext::new(own_size, child_sizes);
        marker.delegate.perform(&mut context);

        let mut constraints = Vec::with_capacity(kids.len());
        let mut offsets = Vec::with_capacity(kids.len());
        for index in 0..kids.len() {
            // Flutter throws ("Each child must be laid out exactly
            // once", `custom_layout.dart:190-205`); the Bevy pass
            // debug-asserts the same contract and falls back to loose
            // container constraints.
            let laid_out = context.constraints[index].is_some();
            debug_assert!(
                laid_out,
                "CustomMultiChildLayout delegate forgot to lay out \
                 child {index} (each child must be laid out exactly once)"
            );
            constraints.push(
                context.constraints[index]
                    .unwrap_or_else(|| BoxConstraints::loose(own_size.x, own_size.y)),
            );
            offsets.push(context.offsets[index].unwrap_or(Vec2::ZERO));
        }
        marker.cache.child_constraints = constraints;
        marker.cache.child_offsets = offsets;
        marker.cache.layout_inputs = Some(inputs);
    }

    // Re-apply the cached delegate outputs delta-gated every pass so
    // the delegate keeps ownership of the child roots even when no
    // closure re-ran this frame.
    for (index, child) in kids.into_iter().enumerate() {
        if let Some(constraints) = marker.cache.child_constraints.get(index).copied() {
            stamp_child_constraints(nodes, child, constraints);
        }
        let offset = marker
            .cache
            .child_offsets
            .get(index)
            .copied()
            .unwrap_or(Vec2::ZERO);
        stamp_child_position(nodes, child, offset);
    }
}

/// Applies the delegate layout to every
/// [`CustomMultiChildLayoutNode`] in the world.
///
/// Runs in `UiSystems::PostLayout`, registered by
/// [`UiFoundationPlugin`](crate::UiFoundationPlugin) after
/// [`sync_flow_system`](super::sync_flow_system) (the chained runtime tuple
/// is full; these passes register beside it) so a tight parent's pixel
/// stamps from the sizing pass price the incoming interval in the same
/// frame.
///
/// Its own writes land in the next layout pass (the accepted one-pass lag).
/// Hosts that skip the plugin should register it by hand in
/// `PostUpdate`/`UiSystems::PostLayout` after the sizing pass.
pub fn sync_custom_multi_child_layout_system(
    mut layouts: Query<(Entity, &mut CustomMultiChildLayoutNode, Option<&Children>)>,
    parents: Query<&ChildOf>,
    all_children: Query<&Children>,
    computed: Query<&ComputedNode>,
    mut nodes: Query<&mut Node>,
    flex_containers: Query<&FlexContainerNode>,
    flex_children: Query<&FlexChildKind>,
    pass_throughs: Query<&PassThroughNode>,
    context: ProbeContext,
) {
    for (entity, mut marker, children) in layouts.iter_mut() {
        sync_one_custom_multi_child_layout(
            entity,
            &mut marker,
            children,
            &parents,
            &all_children,
            &computed,
            &mut nodes,
            &flex_containers,
            &flex_children,
            &pass_throughs,
            context.viewport_for(entity),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{MultiChildLayoutContext, multi_child_default_size};
    use crate::layout::box_constraints::BoxConstraints;
    use bevy::math::Vec2;

    fn test_context() -> MultiChildLayoutContext {
        // `custom_multi_child_layout_test.dart` › buildFrame:
        // 150x100 and 100x200 children in a 200x300 layout.
        MultiChildLayoutContext::new(
            Vec2::new(200.0, 300.0),
            vec![Vec2::new(150.0, 100.0), Vec2::new(100.0, 200.0)],
        )
    }

    #[test]
    fn delegate_swap_predicates_follow_closure_changes() {
        use super::CustomMultiChildLayoutDelegate;

        let default_a = CustomMultiChildLayoutDelegate::default();
        let default_b = CustomMultiChildLayoutDelegate::default();
        assert!(!default_a.relayouts_from(&default_b));

        let resized = CustomMultiChildLayoutDelegate::default().get_size(|_| Vec2::new(10.0, 20.0));
        assert!(resized.relayouts_from(&default_b));

        let performed = CustomMultiChildLayoutDelegate::new(|context| {
            let size = context.size();
            context.layout_child(0, BoxConstraints::loose(size.x, size.y));
        });
        assert!(performed.relayouts_from(&default_b));

        let suppressed = CustomMultiChildLayoutDelegate::new(|_| {}).should_relayout(|_, _| false);
        assert!(!suppressed.relayouts_from(&default_b));
    }

    #[test]
    fn default_size_is_the_biggest_size() {
        // `rendering/custom_layout.dart:282`.
        let loose = BoxConstraints::loose(800.0, 600.0);
        assert_eq!(multi_child_default_size(loose), Vec2::new(800.0, 600.0));
    }

    #[test]
    fn layout_child_returns_the_measured_size_constrained() {
        let mut context = test_context();
        assert_eq!(context.size(), Vec2::new(200.0, 300.0));
        assert_eq!(context.child_count(), 2);
        assert!(context.has_child(0) && context.has_child(1));
        assert!(!context.has_child(2));
        assert_eq!(context.get_child_size(0), Some(Vec2::new(150.0, 100.0)));
        assert_eq!(context.get_child_size(2), None);

        // `TestMultiChildLayoutDelegate.performLayout`:
        // `performLayoutSize0`/`1` are the loose laid-out sizes.
        let loose = BoxConstraints::loose(context.size().x, context.size().y);
        assert_eq!(context.layout_child(0, loose), Vec2::new(150.0, 100.0));
        assert_eq!(context.layout_child(1, loose), Vec2::new(100.0, 200.0));

        // FollowTheLeader: the follower's tight request reports
        // the leader's size back, however large it measures.
        let mut context = test_context();
        let leader = context.layout_child(0, loose);
        assert_eq!(
            context.layout_child(1, BoxConstraints::tight(leader.x, leader.y)),
            Vec2::new(150.0, 100.0)
        );
        // A maximum caps the reported size the same way.
        let mut context = test_context();
        assert_eq!(
            context.layout_child(1, BoxConstraints::new(0.0, 80.0, 0.0, 90.0),),
            Vec2::new(80.0, 90.0),
            "layoutChild returns constrain(measured) into the request"
        );
    }

    #[test]
    fn follow_the_leader_positions_match_the_flutter_example() {
        // `rendering/custom_layout.dart:86-99`: leader loose at
        // (0, 0); follower tight at the leader's size, placed at
        // size - leaderSize = (200-150, 300-100) = (50, 200).
        let mut context = test_context();
        let size = context.size();
        let mut leader = Vec2::ZERO;
        if context.has_child(0) {
            leader = context.layout_child(0, BoxConstraints::loose(size.x, size.y));
            context.position_child(0, Vec2::ZERO);
        }
        if context.has_child(1) {
            context.layout_child(1, BoxConstraints::tight(leader.x, leader.y));
            context.position_child(1, size - leader);
        }
        assert_eq!(
            context.constraints[0],
            Some(BoxConstraints::loose(200.0, 300.0))
        );
        assert_eq!(
            context.constraints[1],
            Some(BoxConstraints::tight(150.0, 100.0))
        );
        assert_eq!(context.offsets[0], Some(Vec2::ZERO));
        assert_eq!(context.offsets[1], Some(Vec2::new(50.0, 200.0)));
    }

    #[test]
    #[should_panic(expected = "laid out exactly once")]
    fn laying_out_a_child_twice_debug_asserts() {
        // `custom_multi_child_layout_test.dart` › `layoutChild
        // more than once`.
        let mut context = test_context();
        let loose = BoxConstraints::loose(200.0, 300.0);
        context.layout_child(0, loose);
        context.layout_child(0, loose);
    }
}
