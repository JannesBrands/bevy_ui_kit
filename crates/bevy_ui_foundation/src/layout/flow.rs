//! `Flow`: paint-time positioning of children through a delegate
//! (WP-27-2/C-L21).
//!
//! Flutter's `Flow` (`widgets/basic.dart:6421`; `RenderFlow`,
//! `rendering/flow.dart:181-500`) sizes itself independently of its
//! children through `FlowDelegate.getSize`, lays every child out at
//! offset zero under `getConstraintsForChild(i, constraints)`, and
//! positions children only while painting.
//!
//! `paintChildren` calls `paintChild(i, transform:, opacity:)` per
//! child, which applies a matrix (usually a translation) and an
//! opacity layer, clipped to the flow bounds (`Clip.hardEdge` by
//! default). Repositioning is therefore a repaint, never a relayout
//! of the children.
//!
//! Bevy has no paint phase a delegate can hook and no matrix paint
//! transform between a box and its child, so this specialization
//! follows the stack pattern in `PostLayout` (WP-13/A-18):
//!
//! - children spawn absolutely positioned at the origin (Flutter's
//!   layout offset is always `Offset.zero`, `flow.dart:333`), so
//!   Taffy never flow-positions them and an `auto` flow root does
//!   not measure them;
//! - a child appended after spawn is absolutized by the runtime
//!   pass on its next stamp (see `stamp_child_position`), so
//!   appended children behave exactly like builder children;
//! - [`sync_flow_system`] prices the incoming interval (WP-2, see
//!   the `multi_child` module), calls the delegate's `getSize`
//!   closure and constrains the result into it;
//! - it stamps each child's `getConstraintsForChild` interval as
//!   pixel `min_*`/`max_*` bounds, then runs the `paintChildren`
//!   closure against a [`FlowPaintingContext`] built from this
//!   frame's container size and child measurements;
//! - a recorded paint lands on the child root as a [`UiTransform`]
//!   (translation/rotation/scale, compensated for Bevy's
//!   centre pivot so it reads as Flutter's origin-pivot matrix)
//!   plus a local [`UiOpacity`] — the same paint-transform split
//!   as `FittedBox` (WP-14);
//! - a child the delegate never paints is kept laid out at the
//!   origin but hidden, exactly like Flutter skipping its
//!   `paintChild` (no transform is recorded for it).
//!
//! Deliberate boundaries, shared with the other runtime passes: the
//! delegate runs in `PostLayout`, so `getChildSize` answers with
//! this frame's layout (one pass behind a constraint change), and
//! every write lands in the next layout pass.
//!
//! The delegate owns each child root's bounds, layout insets,
//! `UiTransform`, and local opacity while it stands in a `Flow`;
//! compose a child's own transform/opacity on a wrapper inside the
//! child.
//!
//! Delegate invalidation mirrors Flutter's `RenderFlow`:
//! [`FlowDelegate::should_relayout`] (default: `false` in Flutter;
//! here the default compares the opaque closure identities, so a
//! fresh `getSize`/`getConstraintsForChild` closure relayouts) and
//! [`FlowDelegate::should_repaint`] decide what a delegate swap
//! needs.
//!
//! The node carries explicit dirty requests, the ECS counterpart of
//! Flutter's repaint listenable: [`FlowNode::request_relayout`]
//! re-runs `getSize`, `getConstraintsForChild` and `paintChildren` on
//! the next pass, and [`FlowNode::request_repaint`] re-runs only
//! `paintChildren` (animation-driven transforms without a relayout).
//!
//! A settled flow with unchanged constraints, children and child
//! measurements skips all three closures; cached constraints,
//! placements and transforms are still re-applied delta-gated so the
//! delegate keeps ownership of its child roots. Antialiased clip
//! modes map to the hard clip like everywhere else in the foundation.
//!
//! `ListBody` (the other missing multi-child type in C-L21) is
//! deliberately not built here: see the module docs in
//! [`super`] for the documented `Column`-without-flex equivalence.

use super::box_constraints::BoxConstraints;
use super::multi_child::{
    price_multi_child_interval, resolve_own_size, stamp_child_constraints, stamp_child_position,
};
use super::runtime_common::{
    PassThroughNode, ProbeContext, RUNTIME_DELTA, RuntimeAxis, logical_size,
};
use super::runtime_flex::{FlexChildKind, FlexContainerNode};
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use crate::display::UiOpacity;
use crate::numeric::finite_or;
use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::{Commands, Query};
use bevy::math::{Rot2, Vec2};
use bevy::ui::{ComputedNode, Node, Overflow, PositionType, UiTransform, Val, Val2};
use std::sync::{Arc, OnceLock};

/// Sizes a [`Flow`] from the incoming constraints, mirroring
/// `FlowDelegate.getSize`.
pub type FlowGetSizeFn = Arc<dyn Fn(BoxConstraints) -> Vec2 + Send + Sync + 'static>;

/// Decides the constraints of one [`Flow`] child, mirroring
/// `FlowDelegate.getConstraintsForChild` (`rendering/flow.dart:92`).
pub type FlowGetConstraintsForChildFn =
    Arc<dyn Fn(usize, BoxConstraints) -> BoxConstraints + Send + Sync + 'static>;

/// Paints the children of a [`Flow`], mirroring
/// `FlowDelegate.paintChildren` (`rendering/flow.dart:113`).
pub type FlowPaintChildrenFn = Arc<dyn Fn(&mut FlowPaintingContext) + Send + Sync + 'static>;

/// Decides whether replacing one [`FlowDelegate`] with another
/// requires a layout pass, mirroring `FlowDelegate.shouldRelayout`
/// (`rendering/flow.dart:119`).
///
/// The arguments are `(new, old)`.
pub type FlowShouldRelayoutFn =
    Arc<dyn Fn(&FlowDelegate, &FlowDelegate) -> bool + Send + Sync + 'static>;

/// Decides whether replacing one [`FlowDelegate`] with another
/// requires a repaint without a relayout, mirroring
/// `FlowDelegate.shouldRepaint` (`rendering/flow.dart:134`).
///
/// The arguments are `(new, old)`.
pub type FlowShouldRepaintFn =
    Arc<dyn Fn(&FlowDelegate, &FlowDelegate) -> bool + Send + Sync + 'static>;

/// How one [`Flow`] child is painted (Flutter's `paintChild` arguments).
///
/// Mirrors `paintChild(i, transform:, opacity:)`
/// (`rendering/flow.dart:46-55`): the `Matrix4` of Flutter is
/// decomposed into the translation, clockwise rotation (radians),
/// and scale a [`UiTransform`] carries, applied about the child's
/// top-left corner (the matrix origin), not its centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlowChildPaint {
    /// Translation in logical pixels from the layout origin.
    pub translation: Vec2,
    /// Clockwise rotation in radians about the top-left corner.
    pub rotation_rad: f32,
    /// Per-axis scale about the top-left corner.
    pub scale: Vec2,
    /// Local opacity in `0.0..=1.0` (Flutter's `opacity` argument;
    /// `0.0` paints nothing but keeps the recorded transform).
    pub opacity: f32,
}

impl Default for FlowChildPaint {
    fn default() -> Self {
        Self {
            translation: Vec2::ZERO,
            rotation_rad: 0.0,
            scale: Vec2::ONE,
            opacity: 1.0,
        }
    }
}

impl FlowChildPaint {
    /// Creates an identity paint translated by `translation`
    /// (Flutter's `Matrix4.translationValues(x, y, 0.0)`).
    #[must_use]
    pub const fn new(translation: Vec2) -> Self {
        Self {
            translation,
            rotation_rad: 0.0,
            scale: Vec2::ONE,
            opacity: 1.0,
        }
    }

    /// Sets the translation in logical pixels.
    #[must_use]
    pub const fn translation(mut self, translation: Vec2) -> Self {
        self.translation = translation;
        self
    }

    /// Sets the clockwise rotation in radians.
    #[must_use]
    pub const fn rotation_rad(mut self, rotation_rad: f32) -> Self {
        self.rotation_rad = rotation_rad;
        self
    }

    /// Sets the per-axis scale.
    #[must_use]
    pub const fn scale(mut self, scale: Vec2) -> Self {
        self.scale = scale;
        self
    }

    /// Sets the local opacity, clamped to `0.0..=1.0`
    /// (non-finite reads as fully opaque).
    #[must_use]
    pub const fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = UiStyle::sanitize_opacity(opacity);
        self
    }
}

/// The paint-time view of a [`Flow`] handed to the delegate.
///
/// Mirrors `FlowPaintingContext` (`rendering/flow.dart:29-56`):
/// the container size, per-child measurements, and the
/// `paintChild` recording call.
///
/// The context is valid for one delegate invocation inside
/// [`sync_flow_system`]; painting a child twice (or an out-of-range
/// index) debug-asserts, like Flutter's `paintChild` error
/// (`rendering/flow.dart:365-373`).
#[derive(Debug, Clone, PartialEq)]
pub struct FlowPaintingContext {
    size: Vec2,
    child_sizes: Vec<Vec2>,
    placements: Vec<Option<FlowChildPaint>>,
}

impl FlowPaintingContext {
    /// Creates a context for one paint pass over `child_sizes`
    /// inside a container of `size`.
    fn new(size: Vec2, child_sizes: Vec<Vec2>) -> Self {
        let placements = vec![None; child_sizes.len()];
        Self {
            size,
            child_sizes,
            placements,
        }
    }

    /// The size of the flow container (Flutter's
    /// `FlowPaintingContext.size`).
    #[must_use]
    pub const fn size(&self) -> Vec2 {
        self.size
    }

    /// The number of children available to paint.
    #[must_use]
    pub const fn child_count(&self) -> usize {
        self.child_sizes.len()
    }

    /// The size of the `index`th child as laid out this frame, or
    /// `None` when `index` is out of range (Flutter's
    /// `getChildSize`, `rendering/flow.dart:350-356`).
    #[must_use]
    pub fn get_child_size(&self, index: usize) -> Option<Vec2> {
        self.child_sizes.get(index).copied()
    }

    /// Records how the `index`th child is painted this pass
    /// (Flutter's `paintChild`). Children never recorded stay
    /// laid out at the origin but hidden (see the module docs).
    pub fn paint_child(&mut self, index: usize, paint: FlowChildPaint) {
        debug_assert!(
            self.child_sizes.get(index).is_some(),
            "Flow delegate painted a non-existent child {index} \
             ({} children)",
            self.child_sizes.len()
        );
        if let Some(slot) = self.placements.get_mut(index) {
            debug_assert!(
                slot.is_none(),
                "Cannot call paintChild twice for child {index} \
                 (Flutter asserts the same, rendering/flow.dart:365-373)"
            );
            if slot.is_none() {
                *slot = Some(paint);
            }
        }
    }
}

/// The delegate behind a [`Flow`], mirroring Flutter's `FlowDelegate` as closures.
///
/// Mirrors `FlowDelegate` (`rendering/flow.dart:64-141`). Delegate
/// swaps are filtered through [`Self::should_relayout`] and
/// [`Self::should_repaint`] like `RenderFlow.delegate`
/// (`rendering/flow.dart:208-228`); the repaint listenable is the
/// explicit [`FlowNode::request_repaint`] /
/// [`FlowNode::request_relayout`] pair.
///
/// Because Rust closures are opaque, the default predicates compare
/// closure identities: a new `getSize`/`getConstraintsForChild`
/// closure requests relayout and a new `paintChildren` closure
/// requests repaint. Supply predicates when a delegate carries
/// comparable state.
#[derive(Clone)]
pub struct FlowDelegate {
    sizer: FlowGetSizeFn,
    child_constraints: FlowGetConstraintsForChildFn,
    painter: FlowPaintChildrenFn,
    should_relayout: FlowShouldRelayoutFn,
    should_repaint: FlowShouldRepaintFn,
}

impl std::fmt::Debug for FlowDelegate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FlowDelegate")
            .field("get_size", &"<fn>")
            .field("get_constraints_for_child", &"<fn>")
            .field("paint_children", &"<fn>")
            .field("should_relayout", &"<fn>")
            .field("should_repaint", &"<fn>")
            .finish()
    }
}

/// Flutter's default `getSize`: the biggest size the constraints
/// allow (`rendering/flow.dart:80`).
const fn flow_default_size(constraints: BoxConstraints) -> Vec2 {
    constraints.biggest()
}

/// Flutter's default `getConstraintsForChild`: the incoming
/// constraints unchanged (`rendering/flow.dart:92`).
const fn flow_default_constraints(_index: usize, constraints: BoxConstraints) -> BoxConstraints {
    constraints
}

/// Paints every child at its layout origin with identity
/// transform and full opacity (the pass's fallback when a
/// delegate supplies no paint closure).
fn flow_paint_all(context: &mut FlowPaintingContext) {
    for index in 0..context.child_count() {
        context.paint_child(index, FlowChildPaint::default());
    }
}

/// Default `shouldRelayout`: closure-identity comparison of the
/// layout-affecting closures (`getSize`, `getConstraintsForChild`).
fn flow_default_should_relayout(new: &FlowDelegate, old: &FlowDelegate) -> bool {
    !Arc::ptr_eq(&new.sizer, &old.sizer)
        || !Arc::ptr_eq(&new.child_constraints, &old.child_constraints)
}

/// Default `shouldRepaint`: closure-identity comparison of the paint
/// closure (a layout change repaints on its own, as in Flutter).
fn flow_default_should_repaint(new: &FlowDelegate, old: &FlowDelegate) -> bool {
    !Arc::ptr_eq(&new.painter, &old.painter)
}

/// Shared default closures, so two freshly built default delegates
/// compare equal through [`FlowDelegate::same_callbacks`].
fn flow_defaults() -> &'static FlowDelegate {
    static DEFAULTS: OnceLock<FlowDelegate> = OnceLock::new();
    DEFAULTS.get_or_init(|| FlowDelegate {
        sizer: Arc::new(flow_default_size),
        child_constraints: Arc::new(flow_default_constraints),
        painter: Arc::new(flow_paint_all),
        should_relayout: Arc::new(flow_default_should_relayout),
        should_repaint: Arc::new(flow_default_should_repaint),
    })
}

impl FlowDelegate {
    /// Creates a delegate whose `paintChildren` closure is
    /// `paint_children`, with Flutter's default `getSize`
    /// (biggest) and `getConstraintsForChild` (incoming).
    #[must_use]
    pub fn new(paint_children: impl Fn(&mut FlowPaintingContext) + Send + Sync + 'static) -> Self {
        let defaults = flow_defaults();
        Self {
            sizer: Arc::clone(&defaults.sizer),
            child_constraints: Arc::clone(&defaults.child_constraints),
            painter: Arc::new(paint_children),
            should_relayout: Arc::clone(&defaults.should_relayout),
            should_repaint: Arc::clone(&defaults.should_repaint),
        }
    }

    /// Replaces the `getSize` closure (Flutter's `getSize`
    /// override, `rendering/flow.dart:80`): the returned size is
    /// constrained into the incoming interval by the pass
    /// (`rendering/flow.dart:267-270`).
    #[must_use]
    pub fn get_size(
        mut self,
        get_size: impl Fn(BoxConstraints) -> Vec2 + Send + Sync + 'static,
    ) -> Self {
        self.sizer = Arc::new(get_size);
        self
    }

    /// Replaces the `getConstraintsForChild` closure (Flutter's
    /// override, `rendering/flow.dart:92`): per child index and
    /// the incoming constraints, the interval that child is laid
    /// out under.
    #[must_use]
    pub fn constraints_for_child(
        mut self,
        constraints_for_child: impl Fn(usize, BoxConstraints) -> BoxConstraints + Send + Sync + 'static,
    ) -> Self {
        self.child_constraints = Arc::new(constraints_for_child);
        self
    }

    /// Replaces the `paintChildren` closure.
    #[must_use]
    pub fn paint_children(
        mut self,
        paint_children: impl Fn(&mut FlowPaintingContext) + Send + Sync + 'static,
    ) -> Self {
        self.painter = Arc::new(paint_children);
        self
    }

    /// Replaces the `shouldRelayout` predicate (Flutter
    /// `FlowDelegate.shouldRelayout`, `rendering/flow.dart:119`): called
    /// as `predicate(new, old)` when the marker's delegate changes.
    #[must_use]
    pub fn should_relayout(
        mut self,
        predicate: impl Fn(&Self, &Self) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.should_relayout = Arc::new(predicate);
        self
    }

    /// Replaces the `shouldRepaint` predicate (Flutter
    /// `FlowDelegate.shouldRepaint`, `rendering/flow.dart:134`): called
    /// as `predicate(new, old)` when the marker's delegate changes and
    /// `shouldRelayout` is false.
    #[must_use]
    pub fn should_repaint(
        mut self,
        predicate: impl Fn(&Self, &Self) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.should_repaint = Arc::new(predicate);
        self
    }

    /// Whether `self` (the new delegate) needs a relayout compared to
    /// `old` (`shouldRelayout`).
    #[must_use]
    pub fn relayouts_from(&self, old: &Self) -> bool {
        (self.should_relayout)(self, old)
    }

    /// Whether `self` (the new delegate) needs a repaint compared to
    /// `old` (`shouldRepaint`).
    #[must_use]
    pub fn repaints_from(&self, old: &Self) -> bool {
        (self.should_repaint)(self, old)
    }

    /// Whether both delegates share every closure identity (an
    /// unchanged clone), so no invalidation callback needs to run.
    fn same_callbacks(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.sizer, &other.sizer)
            && Arc::ptr_eq(&self.child_constraints, &other.child_constraints)
            && Arc::ptr_eq(&self.painter, &other.painter)
            && Arc::ptr_eq(&self.should_relayout, &other.should_relayout)
            && Arc::ptr_eq(&self.should_repaint, &other.should_repaint)
    }

    /// The delegate's raw `getSize` result for `constraints`
    /// (before the pass constrains it into the interval).
    #[must_use]
    pub fn size_for(&self, constraints: BoxConstraints) -> Vec2 {
        (self.sizer)(constraints)
    }

    /// The delegate's child constraints for `index` under the
    /// incoming `constraints`.
    #[must_use]
    pub fn constraints_for(&self, index: usize, constraints: BoxConstraints) -> BoxConstraints {
        (self.child_constraints)(index, constraints)
    }

    /// Runs the delegate's paint closure over `context`.
    pub fn paint(&self, context: &mut FlowPaintingContext) {
        (self.painter)(context);
    }
}

impl Default for FlowDelegate {
    fn default() -> Self {
        flow_defaults().clone()
    }
}

/// Layout inputs that force [`sync_flow_system`] to re-run the
/// delegate's sizing/constraint closures when they change.
#[derive(Clone, PartialEq)]
struct FlowLayoutInputs {
    constraints: BoxConstraints,
    extents: [Val; 2],
    pad_border: [f32; 2],
    measured_content: [f32; 2],
    children: Vec<Entity>,
}

/// Cached delegate outputs and invalidation snapshot of a [`FlowNode`].
#[derive(Clone)]
struct FlowCache {
    /// Delegate snapshot last checked for swap invalidation.
    seen_delegate: FlowDelegate,
    /// Inputs of the last layout pass (`None` before the first pass).
    layout_inputs: Option<FlowLayoutInputs>,
    /// Child constraints produced by the last layout pass (by index).
    child_constraints: Vec<BoxConstraints>,
    /// Child measurements used by the last paint pass (by index).
    child_sizes: Vec<Vec2>,
    /// Paint placements produced by the last paint pass (by index).
    placements: Vec<Option<FlowChildPaint>>,
    /// Container size passed to the delegate's paint context.
    own_size: Vec2,
    /// Whether a paint pass has produced placements yet.
    painted: bool,
}

/// Live flow state of a [`Flow`] root.
///
/// Spawned by [`Flow`] and consumed by [`sync_flow_system`].
/// `delegate` is public so hosts can swap the closures on a live
/// flow (the next pass filters the swap through its
/// `shouldRelayout`/`shouldRepaint` predicates); `applied_*` record
/// the border-box pixel extents the pass last wrote, which is how
/// it tells its own fill from a host-chosen size.
///
/// Use [`Self::request_relayout`] and [`Self::request_repaint`] to
/// model Flutter's repaint listenable / dirty notification. Adding
/// fields here is a breaking change for external struct literals.
#[derive(Clone, Component)]
pub struct FlowNode {
    /// The delegate pricing size, child constraints, and paint.
    pub delegate: FlowDelegate,
    /// Border-box width in logical pixels last written by the pass.
    pub applied_width: Option<f32>,
    /// Border-box height in logical pixels last written by the pass.
    pub applied_height: Option<f32>,
    relayout_pending: bool,
    repaint_pending: bool,
    cache: FlowCache,
}

impl FlowNode {
    /// Marks the flow for a full delegate relayout on the next pass
    /// (the ECS counterpart of Flutter's `markNeedsLayout` /
    /// relayout notification): `getSize`, `getConstraintsForChild`
    /// and `paintChildren` all re-run even when constraints and
    /// children are unchanged.
    pub const fn request_relayout(&mut self) {
        self.relayout_pending = true;
        self.repaint_pending = true;
    }

    /// Marks the flow for a repaint-only pass on the next pass (the
    /// ECS counterpart of a `FlowDelegate(repaint:)` listenable
    /// tick): `paintChildren` re-runs against the cached container
    /// size and fresh child measurements without re-running
    /// `getSize`/`getConstraintsForChild`.
    pub const fn request_repaint(&mut self) {
        self.repaint_pending = true;
    }
}

impl std::fmt::Debug for FlowNode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FlowNode")
            .field("delegate", &self.delegate)
            .field("applied_width", &self.applied_width)
            .field("applied_height", &self.applied_height)
            .field("relayout_pending", &self.relayout_pending)
            .field("repaint_pending", &self.repaint_pending)
            .field("cache", &"<cache>")
            .finish()
    }
}

/// Positions its children efficiently through a delegate,
/// equivalent to Flutter's `Flow` (`widgets/basic.dart:6421`).
///
/// Defaults follow Flutter: the delegate's `getSize` sizes the
/// container (the default delegate takes the biggest size), each
/// child is laid out at the origin under the delegate's child
/// constraints, and `paintChildren` places it with a transform and
/// opacity.
///
/// Clipping defaults to a hard clip (`Clip.hardEdge`); call
/// [`clip`](Self::clip) with `false` for Flutter's `Clip.none`.
///
/// Field ownership: [`sync_flow_system`] owns the root's
/// runtime-sized `width`/`height`, each child root's bounds,
/// layout insets (pinned to the origin), `UiTransform`, local
/// opacity, and paint visibility.
///
/// A child root carrying its own `UiTransform`/`UiOpacity`
/// therefore loses them to the paint; compose them on a wrapper
/// inside the child instead.
pub struct Flow {
    style: UiStyle,
    delegate: FlowDelegate,
    clip: bool,
    children: Vec<AnyUiElement>,
}

impl Flow {
    /// Creates a flow driven by `delegate` with hard-edge
    /// clipping (Flutter's defaults).
    #[must_use]
    pub fn new(delegate: FlowDelegate) -> Self {
        Self {
            // The spawn applies the clip default (like `FittedBox`):
            // pre-stamping `Overflow::clip()` here would defeat a
            // later `.clip(false)`.
            style: UiStyle::default(),
            delegate,
            clip: true,
            children: Vec::new(),
        }
    }

    /// Creates a flow with the default delegate (biggest size,
    /// incoming child constraints, every child painted at its
    /// origin) — the stack-shaped origin layout `Flow` falls
    /// back to without a paint closure.
    #[must_use]
    pub fn new_default() -> Self {
        Self::new(FlowDelegate::default())
    }

    /// Replaces the delegate (Flutter's `delegate` field; the
    /// render object re-prices from the new closures on the next
    /// pass).
    #[must_use]
    pub fn delegate(mut self, delegate: FlowDelegate) -> Self {
        self.delegate = delegate;
        self
    }

    /// Enables or disables clipping of the painted children to
    /// the flow bounds, mirroring `Flow.clipBehavior`
    /// (`Clip.hardEdge` when `true`, the default; `Clip.none`
    /// when `false`). Antialiased modes have no `bevy_ui`
    /// equivalent and map to the same hard clip.
    #[must_use]
    pub const fn clip(mut self, clip: bool) -> Self {
        self.clip = clip;
        self
    }
}

impl Default for Flow {
    fn default() -> Self {
        Self::new_default()
    }
}

impl Styled for Flow {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Flow {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Flow {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            delegate,
            clip,
            children,
        } = self;
        if clip {
            style.overflow = Overflow::clip();
        } else if style.overflow == Overflow::DEFAULT {
            style.overflow = Overflow::visible();
        }
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert(FlowNode {
            cache: FlowCache {
                seen_delegate: delegate.clone(),
                layout_inputs: None,
                child_constraints: Vec::new(),
                child_sizes: Vec::new(),
                placements: Vec::new(),
                own_size: Vec2::ZERO,
                painted: false,
            },
            delegate,
            applied_width: None,
            applied_height: None,
            relayout_pending: false,
            repaint_pending: false,
        });
        for child in children {
            let entity = child.spawn_into(commands, Some(root));
            // Flutter lays flow children out at Offset.zero
            // (`rendering/flow.dart:333`); absolute positioning
            // keeps Taffy from flow-placing them and keeps an
            // auto-sized flow from measuring them, like `Stack`.
            commands
                .entity(entity)
                .entry::<Node>()
                .and_modify(|mut node| {
                    node.position_type = PositionType::Absolute;
                    node.left = Val::Px(0.0);
                    node.top = Val::Px(0.0);
                    node.right = Val::Auto;
                    node.bottom = Val::Auto;
                });
        }
        root
    }
}

/// The [`UiTransform`] reproducing a [`FlowChildPaint`] on a child
/// of `child_size`: Bevy transforms about the node centre, Flutter
/// matrices act about the top-left origin, so the translation
/// compensates by `(R·S − I)·centre` — the painted centre lands
/// where Flutter's matrix puts it. Non-finite paint components
/// read as identity.
fn flow_paint_transform(paint: FlowChildPaint, child_size: Vec2) -> UiTransform {
    let translation = Vec2::new(
        finite_or(paint.translation.x, 0.0),
        finite_or(paint.translation.y, 0.0),
    );
    let rotation = Rot2::radians(finite_or(paint.rotation_rad, 0.0));
    let scale = Vec2::new(finite_or(paint.scale.x, 1.0), finite_or(paint.scale.y, 1.0));
    let centre = Vec2::new(
        finite_or(child_size.x, 0.0).max(0.0) * 0.5,
        finite_or(child_size.y, 0.0).max(0.0) * 0.5,
    );
    let scaled_centre = Vec2::new(centre.x * scale.x, centre.y * scale.y);
    let rotated_centre = rotation * scaled_centre;
    let compensated = translation + rotated_centre - centre;
    UiTransform {
        translation: Val2::px(compensated.x, compensated.y),
        scale,
        rotation,
    }
}

/// The container size a flow reports: the delegate's size
/// constrained into the incoming interval (Flutter's `_getSize`,
/// `rendering/flow.dart:267-270`).
#[must_use]
pub(super) const fn flow_constrained_size(
    delegate_size: Vec2,
    constraints: BoxConstraints,
) -> Vec2 {
    constraints.constrain_size(delegate_size.x, delegate_size.y)
}

/// Writes one child's painted transform, delta-gated like the
/// other runtime writes (a settled transform is read, never
/// rewritten); inserts the component when the child carries none.
fn write_flow_transform(
    transforms: &mut Query<&mut UiTransform>,
    commands: &mut Commands,
    child: Entity,
    desired: UiTransform,
) {
    let settled = transforms.get(child).is_ok_and(|current| {
        (current.scale.x - desired.scale.x).abs() <= RUNTIME_DELTA
            && (current.scale.y - desired.scale.y).abs() <= RUNTIME_DELTA
            && (current.rotation.as_radians() - desired.rotation.as_radians()).abs()
                <= RUNTIME_DELTA
            && matches!(
                (current.translation.x, desired.translation.x),
                (Val::Px(a), Val::Px(b)) if (a - b).abs() <= RUNTIME_DELTA
            )
            && matches!(
                (current.translation.y, desired.translation.y),
                (Val::Px(a), Val::Px(b)) if (a - b).abs() <= RUNTIME_DELTA
            )
    });
    if settled {
        return;
    }
    if let Ok(mut transform) = transforms.get_mut(child) {
        *transform = desired;
    } else {
        commands.entity(child).insert(desired);
    }
}

/// Writes one child's local opacity, delta-gated; inserts the
/// component when the child carries none. The effective opacity
/// of the subtree is derived by the opacity propagation pass on
/// its next `Update` run, like every other local stamp.
fn write_flow_opacity(
    opacities: &mut Query<&mut UiOpacity>,
    commands: &mut Commands,
    child: Entity,
    opacity: f32,
) {
    let opacity = UiStyle::sanitize_opacity(opacity);
    if let Ok(mut current) = opacities.get_mut(child) {
        if (current.0 - opacity).abs() > RUNTIME_DELTA {
            current.0 = opacity;
        }
    } else {
        commands.entity(child).insert(UiOpacity(opacity));
    }
}

/// Applies one flow: prices the interval, sizes the root, stamps
/// child constraints, and lands the delegate's paint.
#[allow(
    clippy::too_many_arguments,
    reason = "the pass shares the runtime query set with the other PostLayout systems"
)]
#[allow(
    clippy::too_many_lines,
    reason = "pricing, delegate sizing, and the paint landing share the one flow box"
)]
fn sync_one_flow(
    entity: Entity,
    marker: &mut FlowNode,
    children: Option<&Children>,
    parents: &Query<&ChildOf>,
    all_children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    transforms: &mut Query<&mut UiTransform>,
    opacities: &mut Query<&mut UiOpacity>,
    visibilities: &mut Query<&mut Visibility>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    commands: &mut Commands,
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

    // Flutter's delegate setter (`rendering/flow.dart:208-228`):
    // `shouldRelayout` wins over `shouldRepaint`; an unchanged clone
    // needs neither.
    let mut needs_relayout = marker.relayout_pending;
    let mut needs_repaint = marker.repaint_pending;
    if !marker.delegate.same_callbacks(&marker.cache.seen_delegate) {
        let old = marker.cache.seen_delegate.clone();
        if marker.delegate.relayouts_from(&old) {
            needs_relayout = true;
            needs_repaint = true;
        } else if marker.delegate.repaints_from(&old) {
            needs_repaint = true;
        }
        marker.cache.seen_delegate = marker.delegate.clone();
    }
    marker.relayout_pending = false;
    marker.repaint_pending = false;

    let inputs = FlowLayoutInputs {
        constraints: priced.constraints,
        extents: priced.extents,
        pad_border: priced.pad_border,
        measured_content: priced.measured_content,
        children: kids.clone(),
    };
    if marker.cache.layout_inputs.as_ref() != Some(&inputs) {
        needs_relayout = true;
    }
    if needs_relayout {
        // Flutter's `_getSize` (`rendering/flow.dart:269`): constrain
        // the delegate size into the incoming interval before sizing;
        // `resolve_own_size` re-constrains idempotently for the shared
        // multi-child extent writer.
        let delegate_size = flow_constrained_size(
            marker.delegate.size_for(priced.constraints),
            priced.constraints,
        );
        let mut applied = [marker.applied_width, marker.applied_height];
        let own_size = resolve_own_size(entity, nodes, &priced, delegate_size, &mut applied);
        marker.applied_width = applied[0];
        marker.applied_height = applied[1];
        let constraints = (0..kids.len())
            .map(|index| marker.delegate.constraints_for(index, priced.constraints))
            .collect();
        marker.cache.own_size = own_size;
        marker.cache.child_constraints = constraints;
        marker.cache.layout_inputs = Some(inputs);
        // A layout pass always repaints in Flutter.
        needs_repaint = true;
    }
    if marker.cache.child_sizes != child_sizes {
        // `FlowPaintingContext.getChildSize` (and the origin-pivot
        // transform compensation) reads the measured child sizes, so a
        // child resize repaints even when the layout inputs held.
        needs_repaint = true;
    }
    if needs_repaint || !marker.cache.painted {
        let mut context = FlowPaintingContext::new(marker.cache.own_size, child_sizes.clone());
        marker.delegate.paint(&mut context);
        marker.cache.placements = context.placements;
        marker.cache.child_sizes = child_sizes;
        marker.cache.painted = true;
    }

    // Re-apply the cached delegate outputs delta-gated every pass so
    // the delegate keeps ownership of the child roots even when no
    // closure re-ran this frame.
    for (index, child) in kids.into_iter().enumerate() {
        let child_constraints = marker
            .cache
            .child_constraints
            .get(index)
            .copied()
            .unwrap_or_else(|| marker.delegate.constraints_for(index, priced.constraints));
        stamp_child_constraints(nodes, child, child_constraints);
        stamp_child_position(nodes, child, Vec2::ZERO);
        let placement = marker.cache.placements.get(index).copied().flatten();
        let child_size = marker
            .cache
            .child_sizes
            .get(index)
            .copied()
            .unwrap_or(Vec2::ZERO);
        if let Some(paint) = placement {
            let desired = flow_paint_transform(paint, child_size);
            write_flow_transform(transforms, commands, child, desired);
            write_flow_opacity(opacities, commands, child, paint.opacity);
            // A previously skipped child becomes painted:
            // restore the inherited visibility this pass owns.
            if let Ok(mut visibility) = visibilities.get_mut(child)
                && *visibility == Visibility::Hidden
            {
                *visibility = Visibility::Inherited;
            }
        } else {
            // Never painted by the delegate: laid out at the
            // origin (Flutter's zero offset) but not painted —
            // hidden, untransformed, fully transparent.
            write_flow_transform(transforms, commands, child, UiTransform::IDENTITY);
            write_flow_opacity(opacities, commands, child, 0.0);
            match visibilities.get_mut(child) {
                Ok(mut visibility) => {
                    visibility.set_if_neq(Visibility::Hidden);
                }
                Err(_) => {
                    commands.entity(child).insert(Visibility::Hidden);
                }
            }
        }
    }
}

/// Applies the `Flow` delegate to every [`FlowNode`] in the world.
///
/// Runs in `UiSystems::PostLayout`, registered by
/// [`UiFoundationPlugin`](crate::UiFoundationPlugin) after
/// [`sync_baseline_system`](super::sync_baseline_system) (the
/// chained runtime tuple is full; this pass registers beside it)
/// so a tight parent's pixel stamps from the sizing pass price the
/// incoming interval in the same frame.
///
/// Its own writes land in the next layout pass (the accepted
/// one-pass lag). Hosts that skip the plugin should register it by
/// hand in `PostUpdate`/`UiSystems::PostLayout` after the sizing
/// pass.
#[allow(
    clippy::too_many_arguments,
    reason = "the pass shares the runtime query set with the other PostLayout systems"
)]
pub fn sync_flow_system(
    mut commands: Commands,
    mut flows: Query<(Entity, &mut FlowNode, Option<&Children>)>,
    parents: Query<&ChildOf>,
    all_children: Query<&Children>,
    computed: Query<&ComputedNode>,
    mut nodes: Query<&mut Node>,
    mut transforms: Query<&mut UiTransform>,
    mut opacities: Query<&mut UiOpacity>,
    mut visibilities: Query<&mut Visibility>,
    flex_containers: Query<&FlexContainerNode>,
    flex_children: Query<&FlexChildKind>,
    pass_throughs: Query<&PassThroughNode>,
    context: ProbeContext,
) {
    for (entity, mut marker, children) in flows.iter_mut() {
        sync_one_flow(
            entity,
            &mut marker,
            children,
            &parents,
            &all_children,
            &computed,
            &mut nodes,
            &mut transforms,
            &mut opacities,
            &mut visibilities,
            &flex_containers,
            &flex_children,
            &pass_throughs,
            &mut commands,
            context.viewport_for(entity),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{FlowChildPaint, FlowPaintingContext, flow_constrained_size, flow_paint_transform};
    use crate::layout::box_constraints::BoxConstraints;
    use bevy::math::{Rot2, Vec2};
    use bevy::ui::{UiTransform, Val};

    fn close(actual: f32, expected: f32) -> bool {
        (actual - expected).abs() <= 1e-4
    }

    #[test]
    fn child_paint_defaults_to_identity() {
        let paint = FlowChildPaint::default();
        assert_eq!(paint.translation, Vec2::ZERO);
        assert_eq!(paint.rotation_rad, 0.0);
        assert_eq!(paint.scale, Vec2::ONE);
        assert_eq!(paint.opacity, 1.0);
        assert_eq!(
            FlowChildPaint::new(Vec2::new(3.0, 4.0)),
            FlowChildPaint {
                translation: Vec2::new(3.0, 4.0),
                ..FlowChildPaint::default()
            }
        );
        assert_eq!(FlowChildPaint::default().opacity(2.0).opacity, 1.0);
        assert_eq!(FlowChildPaint::default().opacity(-1.0).opacity, 0.0);
        assert_eq!(FlowChildPaint::default().opacity(f32::NAN).opacity, 1.0);
    }

    #[test]
    fn delegate_swap_predicates_follow_closure_changes() {
        use super::FlowDelegate;

        let default_a = FlowDelegate::default();
        let default_b = FlowDelegate::default();
        assert!(!default_a.relayouts_from(&default_b));
        assert!(!default_a.repaints_from(&default_b));

        let repaint_only = FlowDelegate::new(|_| {});
        assert!(!repaint_only.relayouts_from(&default_b));
        assert!(repaint_only.repaints_from(&default_b));

        let constraints_changed =
            FlowDelegate::default().constraints_for_child(|_, constraints| constraints.loosen());
        assert!(constraints_changed.relayouts_from(&default_b));

        let resized = FlowDelegate::default().get_size(BoxConstraints::smallest);
        assert!(resized.relayouts_from(&default_b));

        let overridden = FlowDelegate::new(|_| {})
            .should_relayout(|_, _| false)
            .should_repaint(|_, _| false);
        assert!(!overridden.relayouts_from(&default_b));
        assert!(!overridden.repaints_from(&default_b));

        let forced = FlowDelegate::new(|_| {})
            .should_relayout(|_, _| false)
            .should_repaint(|_, _| true);
        assert!(!forced.relayouts_from(&default_b));
        assert!(forced.repaints_from(&default_b));
    }

    #[test]
    fn size_is_constrained_into_the_incoming_interval() {
        // `rendering/flow.dart:269`: `constraints.constrain(
        // delegate.getSize(constraints))`.
        let loose = BoxConstraints::loose(800.0, 600.0);
        assert_eq!(
            flow_constrained_size(Vec2::new(200.0, 300.0), loose),
            Vec2::new(200.0, 300.0),
            "a fixed delegate size inside loose constraints (custom_layout_test PreferredSize shape)"
        );
        assert_eq!(
            flow_constrained_size(loose.biggest(), loose),
            Vec2::new(800.0, 600.0),
            "the default biggest size fills definite constraints"
        );
        assert_eq!(
            flow_constrained_size(Vec2::new(1000.0, 700.0), loose),
            Vec2::new(800.0, 600.0),
            "an oversized delegate size clamps to the interval"
        );
        let tight = BoxConstraints::tight(800.0, 600.0);
        assert_eq!(
            flow_constrained_size(Vec2::new(200.0, 300.0), tight),
            Vec2::new(800.0, 600.0),
            "tight incoming constraints win over the delegate size"
        );
    }

    #[test]
    fn paint_context_records_the_test_flow_cascade() {
        // `flow_test.dart` › `TestFlowDelegate`: children 100x100,
        // `dy` starts at the start offset and advances by 75% of
        // each child height: 0, 75, 150, 225, ...
        let mut context =
            FlowPaintingContext::new(Vec2::new(800.0, 600.0), vec![Vec2::new(100.0, 100.0); 4]);
        assert_eq!(context.size(), Vec2::new(800.0, 600.0));
        assert_eq!(context.child_count(), 4);
        assert_eq!(context.get_child_size(2), Some(Vec2::new(100.0, 100.0)));
        assert_eq!(context.get_child_size(4), None);
        assert_eq!(context.get_child_size(usize::MAX), None);
        let mut dy = 0.0;
        for index in 0..context.child_count() {
            context.paint_child(index, FlowChildPaint::new(Vec2::new(0.0, dy)));
            let height = context.get_child_size(index).map_or(0.0, |size| size.y);
            dy = 0.75_f32.mul_add(height, dy);
        }
        let ys: Vec<f32> = context
            .placements
            .iter()
            .map(|paint| paint.map_or(f32::NAN, |paint| paint.translation.y))
            .collect();
        assert_eq!(ys, vec![0.0, 75.0, 150.0, 225.0]);
    }

    #[test]
    #[should_panic(expected = "paintChild twice")]
    fn painting_a_child_twice_debug_asserts() {
        // `flow_test.dart` › `paintChild gets called twice`:
        // Flutter asserts (throws in debug) on the duplicate.
        let mut context = FlowPaintingContext::new(Vec2::ZERO, vec![Vec2::new(100.0, 100.0)]);
        context.paint_child(0, FlowChildPaint::default());
        context.paint_child(0, FlowChildPaint::default());
    }

    #[test]
    fn paint_transform_compensates_the_centre_pivot() {
        // Pure translation: no compensation.
        let transform = flow_paint_transform(
            FlowChildPaint::new(Vec2::new(0.0, 75.0)),
            Vec2::new(100.0, 100.0),
        );
        assert_eq!(transform.scale, Vec2::ONE);
        assert_eq!(transform.rotation, Rot2::IDENTITY);
        assert!(matches!(transform.translation.x, Val::Px(px) if close(px, 0.0)));
        assert!(matches!(transform.translation.y, Val::Px(py) if close(py, 75.0)));

        // Scale 2 about the origin: centre (50, 25) -> (100, 50),
        // so Bevy's centre pivot needs +(50, 25) on top of the
        // requested translation (10, 20) = (60, 45).
        let transform = flow_paint_transform(
            FlowChildPaint::new(Vec2::new(10.0, 20.0)).scale(Vec2::new(2.0, 2.0)),
            Vec2::new(100.0, 50.0),
        );
        assert_eq!(transform.scale, Vec2::new(2.0, 2.0));
        assert!(matches!(transform.translation.x, Val::Px(px) if close(px, 60.0)));
        assert!(matches!(transform.translation.y, Val::Px(py) if close(py, 45.0)));

        // Rotation 90° (clockwise in screen space, Bevy's Rot2
        // convention) of a 100x50 child about the origin:
        // centre (50, 25) rotates to (-25, 50), compensation
        // (-75, 25) on top of translation (0, 0).
        let transform = flow_paint_transform(
            FlowChildPaint::default().rotation_rad(std::f32::consts::FRAC_PI_2),
            Vec2::new(100.0, 50.0),
        );
        assert!(close(
            transform.rotation.as_radians(),
            std::f32::consts::FRAC_PI_2
        ));
        assert!(matches!(transform.translation.x, Val::Px(px) if close(px, -75.0)));
        assert!(matches!(transform.translation.y, Val::Px(py) if close(py, 25.0)));

        // Non-finite paint components read as identity.
        let transform = flow_paint_transform(
            FlowChildPaint {
                translation: Vec2::new(f32::NAN, f32::INFINITY),
                rotation_rad: f32::NAN,
                scale: Vec2::new(f32::INFINITY, f32::NAN),
                opacity: 1.0,
            },
            Vec2::new(100.0, 50.0),
        );
        assert_eq!(transform, UiTransform::IDENTITY);
    }
}
