//! Intrinsic sizing: `IntrinsicWidth` and `IntrinsicHeight`
//! (WP-27-1/C-L20; the companion `Baseline`/`IgnoreBaseline`
//! widgets live in the `baseline` module).
//!
//! Flutter's intrinsic widgets (`widgets/basic.dart:3826`, `:3901`;
//! `rendering/proxy_box.dart:638`, `:797`) measure the child with the
//! intrinsic protocol, tighten the child constraints on the intrinsic
//! axis (`min == max ==` the stepped intrinsic extent, clamped into
//! the incoming constraints by `tighten`), and size themselves to the
//! laid-out child.
//!
//! Bevy/Taffy has no intrinsic protocol and no mid-layout hook, so
//! this module follows the established foundation specialization
//! (the `FittedBox` probe pattern, WP-14; the table proxy pricing,
//! `runtime_table`):
//!
//! - **Probe measurement + tight stamps.** [`IntrinsicWidth`]/
//!   [`IntrinsicHeight`] spawn an inner probe node (unbounded child
//!   constraints, shrink pinned, overflow visible, marked
//!   [`PassThroughNode`] like the escape boxes). The child is first
//!   measured there at its natural size; [`sync_intrinsic_system`]
//!   (`PostLayout`) then stamps the inner probe tight on the intrinsic
//!   axis — and on the secondary axis when a step is set — with the
//!   stepped extent clamped into the reconstructed incoming interval
//!   ([`super::runtime_common::parent_probe`], WP-2), and writes the
//!   resulting outer pixel extents (recorded, so a host-chosen size
//!   always wins). Without a step the secondary extent stays `auto`, so
//!   the box wraps the child there. The stamps land in the next layout
//!   pass (see the `layout` module's "One-pass runtime timing
//!   (LAYOUT-05)" section).
//!   Hosts whose first frame must already be sized intrinsically should
//!   spawn explicit extents on the outer box instead of waiting for the
//!   probe round-trip. Because the tightened probe stays the measurement site, a
//!   content change that would alter the natural size is only picked
//!   up while the stepped target still admits it (a widened text
//!   re-measures its unwrapped width because the probe's tight
//!   minimum is the *stepped* extent, at or above the natural width);
//!   hosts that replace content wholesale should respawn the subtree
//!   or retune the marker's steps.
//!
//! The baseline half of WP-27-1 (`Baseline` margin stamps,
//! `IgnoreBaseline`, and the flex baseline pass's shared
//! extraction) lives in the `baseline` module.

use super::box_constraints::BoxConstraints;
use super::runtime_common::{
    AXES, EXACT_F32_EPSILON, PassThroughNode, ProbeContext, RUNTIME_DELTA, RuntimeAxis, axis_index,
    content_extent, logical_size, margin_axis_px, padding_border_extent, parent_probe,
};
use super::runtime_flex::{FlexChildKind, FlexContainerNode};
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::{Commands, Query};
use bevy::math::Vec2;
use bevy::ui::{AlignItems, BoxSizing, ComputedNode, JustifyContent, Node, Overflow, Val};

/// Sanitizes a step extent the way the Flutter widgets read it:
/// `None`, `0.0`, negative, and non-finite steps disable stepping
/// (`widgets/basic.dart` › `IntrinsicWidth`: a null or `0.0` step
/// leaves the extent unsnapped; the render object asserts `> 0.0`
/// for the stored value, `rendering/proxy_box.dart:644-645`).
const fn sanitize_step(step: Option<f32>) -> Option<f32> {
    match step {
        Some(value) if value.is_finite() && value > 0.0 => Some(value),
        _ => None,
    }
}

/// Snaps `value` up to a multiple of `step`, mirroring Flutter's
/// `RenderIntrinsicWidth._applyStep` (`rendering/proxy_box.dart:
/// 678-685`): `(input / step).ceil() * step`, with a null step
/// returning the input. Non-finite or negative inputs (which
/// Flutter asserts away) read as `0.0`.
#[must_use]
pub(super) const fn apply_step(value: f32, step: Option<f32>) -> f32 {
    let value = if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    };
    match sanitize_step(step) {
        Some(step) => (value / step).ceil() * step,
        None => value,
    }
}

/// The axis an intrinsic widget sizes tightly: the width for
/// [`IntrinsicWidth`], the height for [`IntrinsicHeight`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum IntrinsicAxis {
    /// Tighten the child's width to its (stepped) intrinsic width.
    #[default]
    Width,
    /// Tighten the child's height to its (stepped) intrinsic height.
    Height,
}

impl IntrinsicAxis {
    /// The other axis (the height for a width-intrinsic box, the
    /// width for a height-intrinsic one).
    #[must_use]
    pub(super) const fn secondary(self) -> Self {
        match self {
            Self::Width => Self::Height,
            Self::Height => Self::Width,
        }
    }

    /// The runtime axis of this intrinsic axis.
    #[must_use]
    pub(super) const fn runtime_axis(self) -> RuntimeAxis {
        match self {
            Self::Width => RuntimeAxis::Width,
            Self::Height => RuntimeAxis::Height,
        }
    }
}

/// The child constraints an intrinsic box hands its child,
/// mirroring Flutter's `_childConstraints`
/// (`rendering/proxy_box.dart:726-734` for the width box,
/// `:826-831` for the height box): the primary axis is tightened to
/// the stepped `maxIntrinsic` extent (already the tight value, so
/// `min == max` — Flutter's `computeMinIntrinsicWidth` returns
/// `getMaxIntrinsicWidth` for the width box, `:687-689`, and
/// symmetrically for the height box, `:819-821`), the secondary
/// axis is tightened only when its step is set, and an already
/// tight incoming axis is kept. [`BoxConstraints::tighten`] clamps
/// every tightened extent into the incoming interval.
///
/// `kind_size` is the child's measured size in the unbounded probe
/// (its `maxIntrinsic` proxy on both axes — Bevy has no separate
/// min-content measurement, the documented table-proxy
/// approximation); `inner_size` is the probe's measured size
/// (child plus margins), which supplies the secondary extent: for
/// the width box Flutter prices the stepped height at the incoming
/// `maxWidth`, and the probe iteration prices it at the laid-out
/// child under the tightened width instead (the two-frame
/// approximation in the module docs).
#[must_use]
pub(super) const fn intrinsic_child_constraints(
    axis: IntrinsicAxis,
    kind_size: Vec2,
    inner_size: Vec2,
    step_width: Option<f32>,
    step_height: Option<f32>,
    incoming: BoxConstraints,
) -> BoxConstraints {
    let primary_value = match axis {
        IntrinsicAxis::Width => apply_step(kind_size.x, step_width),
        IntrinsicAxis::Height => apply_step(kind_size.y, step_height),
    };
    let (secondary_step, secondary_raw) = match axis.secondary() {
        IntrinsicAxis::Width => (sanitize_step(step_width), inner_size.x),
        IntrinsicAxis::Height => (sanitize_step(step_height), inner_size.y),
    };
    let secondary_value = match secondary_step {
        Some(step) => Some(apply_step(secondary_raw, Some(step))),
        None => None,
    };
    match axis {
        IntrinsicAxis::Width => incoming.tighten(Some(primary_value), secondary_value),
        IntrinsicAxis::Height => incoming.tighten(secondary_value, Some(primary_value)),
    }
}

/// The outer content-box size an intrinsic box reports: the
/// stepped primary extent (from the child's measured size) and the
/// stepped secondary extent (from the probe's measured size,
/// i.e. the child's height at the tightened width), clamped into
/// the incoming interval — Flutter's `size = constraints
/// .constrain(childSize)` after laying the child out under
/// [`intrinsic_child_constraints`]
/// (`rendering/proxy_box.dart:736-748`, `:833-843`).
#[must_use]
pub(super) const fn intrinsic_target_size(
    axis: IntrinsicAxis,
    kind_size: Vec2,
    inner_size: Vec2,
    step_width: Option<f32>,
    step_height: Option<f32>,
    incoming: BoxConstraints,
) -> Vec2 {
    let (width_source, height_source) = match axis {
        IntrinsicAxis::Width => (kind_size.x, inner_size.y),
        IntrinsicAxis::Height => (inner_size.x, kind_size.y),
    };
    incoming.constrain_size(
        apply_step(width_source, step_width),
        apply_step(height_source, step_height),
    )
}

/// Live intrinsic state of an [`IntrinsicWidth`]/[`IntrinsicHeight`]
/// root.
///
/// Spawned by the intrinsic widgets and consumed by
/// [`sync_intrinsic_system`]. The fields are public so hosts can
/// retune an existing box at runtime — changing `step_width`/
/// `step_height` re-prices on the next `PostLayout` pass (the pass
/// also re-reads `axis`, though hosts should treat the axis as
/// spawn-captured). The `applied_*` fields record the pixel extents
/// (outer border-box, inner-probe content-box) this pass last
/// wrote, which is how it tells its own stamps from host choices;
/// hosts must not edit them. Adding fields here is a breaking
/// change for external struct literals.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct IntrinsicNode {
    /// Which axis is tightened to the intrinsic extent.
    pub axis: IntrinsicAxis,
    /// Width step in logical pixels (`None` = unsnapped).
    pub step_width: Option<f32>,
    /// Height step in logical pixels (`None` = unsnapped).
    pub step_height: Option<f32>,
    /// Border-box width last written on the outer node, if any.
    pub applied_width: Option<f32>,
    /// Border-box height last written on the outer node, if any.
    pub applied_height: Option<f32>,
    /// Content-box width last stamped tight on the inner probe.
    pub applied_inner_width: Option<f32>,
    /// Content-box height last stamped tight on the inner probe.
    pub applied_inner_height: Option<f32>,
}

/// Spawns one intrinsic box: the styled outer root carrying the
/// [`IntrinsicNode`] marker, the unbounded inner probe node
/// ([`PassThroughNode`], shrink pinned), and the children inside
/// the probe with their natural measurement pinned against flex
/// shrinking — the `FittedBox` spawn shape.
fn spawn_intrinsic(
    commands: &mut Commands,
    parent: Option<Entity>,
    mut style: UiStyle,
    axis: IntrinsicAxis,
    step_width: Option<f32>,
    step_height: Option<f32>,
    children: Vec<AnyUiElement>,
) -> Entity {
    if style.overflow == Overflow::DEFAULT {
        style.overflow = Overflow::visible();
    }
    let root = style.spawn_node_entity(commands, parent);
    commands.entity(root).insert((
        IntrinsicNode {
            axis,
            step_width: sanitize_step(step_width),
            step_height: sanitize_step(step_height),
            applied_width: None,
            applied_height: None,
            applied_inner_width: None,
            applied_inner_height: None,
        },
        PassThroughNode,
    ));
    let inner = UiStyle {
        align_items: AlignItems::Start,
        justify_content: JustifyContent::Start,
        flex_shrink: 0.0,
        overflow: Overflow::visible(),
        ..UiStyle::default()
    }
    .spawn_node_entity(commands, Some(root));
    commands.entity(inner).insert(PassThroughNode);
    for child in children {
        let entity = child.spawn_into(commands, Some(inner));
        commands
            .entity(entity)
            .entry::<Node>()
            .and_modify(|mut node| {
                node.flex_shrink = 0.0;
            });
    }
    root
}

/// Sizes its child to the child's intrinsic width (Flutter's
/// `IntrinsicWidth`, `widgets/basic.dart:3826-3869`;
/// `RenderIntrinsicWidth`, `rendering/proxy_box.dart:638-770`).
///
/// The child is measured in an unbounded inner probe and then
/// tightened to its stepped intrinsic width (`min == max`, so
/// Flutter's minimum and maximum intrinsic widths of this box both
/// equal the stepped maximum — `computeMinIntrinsicWidth` returns
/// `getMaxIntrinsicWidth`): with `step_width` set the width snaps
/// up to a multiple of the step, with `step_height` set the height
/// tightens to the stepped height at that width; unset axes keep
/// the child's laid-out size under the tightened width. The box
/// itself reports that size, clamped into the incoming
/// constraints (a tight incoming width always wins).
///
/// See the module docs for the probe measurement, the one-pass
/// lag, and the content-change boundary. `Styled` on this widget
/// styles the outer node; an explicit outer extent on an axis
/// wins over the runtime target there (the child still tightens
/// to it).
pub struct IntrinsicWidth {
    style: UiStyle,
    step_width: Option<f32>,
    step_height: Option<f32>,
    children: Vec<AnyUiElement>,
}

impl IntrinsicWidth {
    /// Creates an intrinsic-width box with no steps (Flutter's
    /// defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle {
                overflow: Overflow::visible(),
                ..UiStyle::default()
            },
            step_width: None,
            step_height: None,
            children: Vec::new(),
        }
    }

    /// Snaps the child's width up to a multiple of `step`,
    /// mirroring `IntrinsicWidth.stepWidth` (a `0.0` step disables
    /// snapping, like Flutter's null-equivalent `0.0`).
    #[must_use]
    pub const fn step_width(mut self, step: f32) -> Self {
        debug_assert!(
            step >= 0.0,
            "IntrinsicWidth.step_width must not be negative (Flutter asserts stepWidth >= 0.0)"
        );
        self.step_width = sanitize_step(Some(step));
        self
    }

    /// Snaps the child's height up to a multiple of `step` and
    /// tightens the height to it, mirroring
    /// `IntrinsicWidth.stepHeight` (a `0.0` step disables it).
    #[must_use]
    pub const fn step_height(mut self, step: f32) -> Self {
        debug_assert!(
            step >= 0.0,
            "IntrinsicWidth.step_height must not be negative (Flutter asserts stepHeight >= 0.0)"
        );
        self.step_height = sanitize_step(Some(step));
        self
    }
}

impl Default for IntrinsicWidth {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for IntrinsicWidth {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for IntrinsicWidth {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for IntrinsicWidth {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        spawn_intrinsic(
            commands,
            parent,
            self.style,
            IntrinsicAxis::Width,
            self.step_width,
            self.step_height,
            self.children,
        )
    }
}

/// Sizes its child to the child's intrinsic height.
///
/// Flutter's `IntrinsicHeight` (`widgets/basic.dart:3901-3910`;
/// `RenderIntrinsicHeight`, `rendering/proxy_box.dart:797-843`):
/// the child is measured unbounded, then tightened to its
/// intrinsic height (`min == max`, `computeMinIntrinsicHeight`
/// returning `getMaxIntrinsicHeight`), so a child that would
/// expand infinitely (a `Column` with `MainAxisSize::Max` under
/// unbounded height) instead sizes to its content height, and a
/// `Row` inside gives all its children the tallest child's
/// height; the box reports the clamped child size.
///
/// Flutter's widget carries no step parameters; `step_width`/
/// `step_height` here mirror [`IntrinsicWidth`]'s (WP-13) and are
/// `None` by default, which is exactly Flutter's behaviour — see
/// the module docs for the measurement and lag rules.
pub struct IntrinsicHeight {
    style: UiStyle,
    step_width: Option<f32>,
    step_height: Option<f32>,
    children: Vec<AnyUiElement>,
}

impl IntrinsicHeight {
    /// Creates an intrinsic-height box with no steps (Flutter's
    /// defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle {
                overflow: Overflow::visible(),
                ..UiStyle::default()
            },
            step_width: None,
            step_height: None,
            children: Vec::new(),
        }
    }

    /// Snaps the tightened width (secondary axis) up to a multiple
    /// of `step` and tightens the width to it — the
    /// [`IntrinsicWidth`] step extension (Flutter's
    /// `IntrinsicHeight` has no width step; a `0.0` step disables
    /// it).
    #[must_use]
    pub const fn step_width(mut self, step: f32) -> Self {
        debug_assert!(
            step >= 0.0,
            "IntrinsicHeight.step_width must not be negative (steps are non-negative)"
        );
        self.step_width = sanitize_step(Some(step));
        self
    }

    /// Snaps the child's height up to a multiple of `step`,
    /// mirroring the [`IntrinsicWidth`] step on its tightened
    /// axis (a `0.0` step disables snapping).
    #[must_use]
    pub const fn step_height(mut self, step: f32) -> Self {
        debug_assert!(
            step >= 0.0,
            "IntrinsicHeight.step_height must not be negative (steps are non-negative)"
        );
        self.step_height = sanitize_step(Some(step));
        self
    }
}

impl Default for IntrinsicHeight {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for IntrinsicHeight {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for IntrinsicHeight {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for IntrinsicHeight {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        spawn_intrinsic(
            commands,
            parent,
            self.style,
            IntrinsicAxis::Height,
            self.step_width,
            self.step_height,
            self.children,
        )
    }
}

/// Whether two pixel values agree within the runtime delta.
pub(super) const fn px_near(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() <= RUNTIME_DELTA && actual.is_finite() && expected.is_finite()
}

/// The finite, non-negative pixel value of a bound, if it is one.
const fn px_bound(value: Val) -> Option<f32> {
    match value {
        Val::Px(px) if px.is_finite() => Some(px.max(0.0)),
        _ => None,
    }
}

/// Whether `current` is the pixel value recorded for an axis.
fn px_matches_recorded(current: Val, recorded: Option<f32>) -> bool {
    match (current, recorded) {
        (Val::Px(px), Some(value)) => (px - value).abs() <= EXACT_F32_EPSILON,
        _ => false,
    }
}

/// The content-box incoming interval priced for one intrinsic box,
/// plus the outer style snapshot the extent writes need.
struct IntrinsicPricing {
    interval: BoxConstraints,
    pad_border: [f32; 2],
    measured_content: [f32; 2],
    extents: [Val; 2],
    content_box: bool,
}

/// Prices the content-box incoming interval for `entity` (the
/// `FittedBox` pricing shape): pixel minima from its own bounds
/// floored by the probe interval/fallback minima, pixel maxima
/// cut by the reconstructed definite maximum (WP-2) minus its
/// margins; padding/border deflate the interval for a border-box
/// root.
#[allow(
    clippy::too_many_arguments,
    reason = "the pricing shares the runtime query set with the other PostLayout systems"
)]
fn price_intrinsic_interval(
    entity: Entity,
    parents: &Query<&ChildOf>,
    children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    viewport: Vec2,
) -> Option<IntrinsicPricing> {
    let probe = parent_probe(
        entity,
        parents,
        children,
        computed,
        nodes,
        flex_containers,
        flex_children,
        pass_throughs,
        viewport,
    );
    let node = nodes.get(entity).ok()?;
    let (margin, extents, min_bounds, max_bounds, content_box) = (
        node.margin,
        [node.width, node.height],
        [node.min_width, node.min_height],
        [node.max_width, node.max_height],
        node.box_sizing == BoxSizing::ContentBox,
    );
    let own_computed = computed.get(entity).ok()?;
    let pad_border = [0usize, 1].map(|index| padding_border_extent(own_computed, AXES[index]));
    let measured_content = [
        content_extent(own_computed, RuntimeAxis::Width),
        content_extent(own_computed, RuntimeAxis::Height),
    ];
    // A flex parent's own pixel `min_*` bounds the parent, not this
    // child: Flutter's `Flex` hands children loose intervals (tight
    // only through a flex allocation, which arrives as this node's
    // own stamped bounds), so a `Column` panel with `min_height`
    // must not price its intrinsic child at the panel minimum.
    // Non-flex parents keep the parent-minimum floor below.
    let parent_is_flex = parents
        .get(entity)
        .is_ok_and(|child_of| flex_containers.get(child_of.parent()).is_ok());
    let mut low = [0.0_f32; 2];
    let mut high = [f32::INFINITY; 2];
    for axis in AXES {
        let index = axis_index(axis);
        let mut axis_low = px_bound(min_bounds[index]).unwrap_or(0.0);
        if let Some(probe) = &probe
            && !parent_is_flex
        {
            // Note: the reconstructed interval's minimum is NOT a
            // child minimum — for a pixel parent it reads tight at
            // the parent's content extent, which would force every
            // intrinsic box to its parent's size (the `FittedBox`
            // pricing reads only maxima plus pixel minima). Tight
            // allocations arrive as this node's own pixel bounds
            // (a tight `SizedBox` parent stamps them) or through
            // the measured-content host path below.
            axis_low = axis_low.max(probe.fallback_min_px[index]);
        }
        let mut axis_high = px_bound(max_bounds[index]).unwrap_or(f32::INFINITY);
        if let Some(probe) = &probe
            && let Some(max) = probe.effective_max(axis)
        {
            let available =
                (max - margin_axis_px(&margin, axis, probe.percent_base_width())).max(0.0);
            axis_high = axis_high.min(available);
        }
        low[index] = axis_low.min(axis_high);
        high[index] = axis_high;
    }
    if content_box {
        return Some(IntrinsicPricing {
            interval: BoxConstraints::new(low[0], high[0], low[1], high[1]),
            pad_border,
            measured_content,
            extents,
            content_box,
        });
    }
    let deflate = |value: f32, pad: f32| {
        if value.is_finite() {
            (value - pad).max(0.0)
        } else {
            f32::INFINITY
        }
    };
    let content_low = [
        deflate(low[0], pad_border[0]),
        deflate(low[1], pad_border[1]),
    ];
    let content_high = [
        deflate(high[0], pad_border[0]).max(content_low[0]),
        deflate(high[1], pad_border[1]).max(content_low[1]),
    ];
    Some(IntrinsicPricing {
        interval: BoxConstraints::new(
            content_low[0],
            content_high[0],
            content_low[1],
            content_high[1],
        ),
        pad_border,
        measured_content,
        extents,
        content_box,
    })
}

/// The recorded outer fill on one axis of an [`IntrinsicNode`].
const fn applied_outer(marker: &IntrinsicNode, axis: RuntimeAxis) -> Option<f32> {
    match axis {
        RuntimeAxis::Width => marker.applied_width,
        RuntimeAxis::Height => marker.applied_height,
    }
}

/// Records the outer fill written on one axis.
const fn set_applied_outer(marker: &mut IntrinsicNode, axis: RuntimeAxis, value: Option<f32>) {
    match axis {
        RuntimeAxis::Width => marker.applied_width = value,
        RuntimeAxis::Height => marker.applied_height = value,
    }
}

/// The recorded inner-probe tight stamp on one axis.
const fn applied_inner(marker: &IntrinsicNode, axis: RuntimeAxis) -> Option<f32> {
    match axis {
        RuntimeAxis::Width => marker.applied_inner_width,
        RuntimeAxis::Height => marker.applied_inner_height,
    }
}

/// Records the inner-probe tight stamp written on one axis.
const fn set_applied_inner(marker: &mut IntrinsicNode, axis: RuntimeAxis, value: Option<f32>) {
    match axis {
        RuntimeAxis::Width => marker.applied_inner_width = value,
        RuntimeAxis::Height => marker.applied_inner_height = value,
    }
}

/// Whether the inner probe's bounds on `axis` are still ours to
/// stamp: auto bounds, or the exact tight pixel pair this pass
/// recorded.
fn inner_stamp_owned(node: &Node, axis: RuntimeAxis, recorded: Option<f32>) -> bool {
    let (min, max) = match axis {
        RuntimeAxis::Width => (node.min_width, node.max_width),
        RuntimeAxis::Height => (node.min_height, node.max_height),
    };
    (min == Val::Auto && max == Val::Auto)
        || (px_matches_recorded(min, recorded) && px_matches_recorded(max, recorded))
}

/// Releases the recorded outer fill and inner stamps (the child
/// went away): pixel values this pass wrote return to `auto`, host
/// values are untouched.
fn release_intrinsic_stamps(
    entity: Entity,
    inner: Option<Entity>,
    marker: &mut IntrinsicNode,
    nodes: &mut Query<&mut Node>,
) {
    for axis in AXES {
        if let Ok(mut node) = nodes.get_mut(entity) {
            let current = axis.extent(&node);
            if px_matches_recorded(current, applied_outer(marker, axis)) {
                match axis {
                    RuntimeAxis::Width => node.width = Val::Auto,
                    RuntimeAxis::Height => node.height = Val::Auto,
                }
            }
        }
        set_applied_outer(marker, axis, None);
        if let Some(inner) = inner
            && let Ok(mut node) = nodes.get_mut(inner)
            && inner_stamp_owned(&node, axis, applied_inner(marker, axis))
            && applied_inner(marker, axis).is_some()
        {
            match axis {
                RuntimeAxis::Width => {
                    node.min_width = Val::Auto;
                    node.max_width = Val::Auto;
                }
                RuntimeAxis::Height => {
                    node.min_height = Val::Auto;
                    node.max_height = Val::Auto;
                }
            }
        }
        set_applied_inner(marker, axis, None);
    }
}

/// Applies one intrinsic box: prices the incoming interval,
/// stamps the inner probe tight, and writes the outer extents.
#[allow(
    clippy::too_many_arguments,
    reason = "the pass shares the runtime query set with the other PostLayout systems"
)]
#[allow(
    clippy::too_many_lines,
    reason = "pricing, host-extent resolution, inner stamps, and outer writes share the one box"
)]
fn sync_one_intrinsic(
    entity: Entity,
    marker: &mut IntrinsicNode,
    children: Option<&Children>,
    inner_children: &Query<&Children>,
    parents: &Query<&ChildOf>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    viewport: Vec2,
) {
    let Some(inner) = children.and_then(|kids| kids.iter().next().copied()) else {
        release_intrinsic_stamps(entity, None, marker, nodes);
        return;
    };
    let kind = inner_children
        .get(inner)
        .ok()
        .and_then(|kids| kids.iter().next().copied());
    let Some(kind) = kind else {
        release_intrinsic_stamps(entity, Some(inner), marker, nodes);
        return;
    };
    // A present-but-unmeasured child must not price the box yet:
    // its natural size arrives with the first layout pass.
    let (Ok(kind_computed), Ok(inner_computed)) = (computed.get(kind), computed.get(inner)) else {
        return;
    };
    let kind_size = Vec2::new(
        logical_size(kind_computed, RuntimeAxis::Width),
        logical_size(kind_computed, RuntimeAxis::Height),
    );
    let inner_size = Vec2::new(
        logical_size(inner_computed, RuntimeAxis::Width),
        logical_size(inner_computed, RuntimeAxis::Height),
    );
    let Some(pricing) = price_intrinsic_interval(
        entity,
        parents,
        inner_children,
        computed,
        nodes,
        flex_containers,
        flex_children,
        pass_throughs,
        viewport,
    ) else {
        return;
    };
    let axis = marker.axis;
    let child_constraints = intrinsic_child_constraints(
        axis,
        kind_size,
        inner_size,
        marker.step_width,
        marker.step_height,
        pricing.interval,
    );
    let mut target = intrinsic_target_size(
        axis,
        kind_size,
        inner_size,
        marker.step_width,
        marker.step_height,
        pricing.interval,
    );

    // Per-axis decisions: a host-chosen outer extent (anything but
    // `auto` and this pass's recorded fill) is authoritative — the
    // tight target on that axis becomes the measured/host extent
    // instead of the intrinsic one, and the outer write is skipped.
    let mut host_sized = [false; 2];
    let mut host_target = [0.0_f32; 2];
    for ax in AXES {
        let index = axis_index(ax);
        let current = pricing.extents[index];
        host_sized[index] =
            current != Val::Auto && !px_matches_recorded(current, applied_outer(marker, ax));
        if host_sized[index] {
            host_target[index] = match current {
                Val::Px(px) if px.is_finite() && !pricing.content_box => {
                    (px.max(0.0) - pricing.pad_border[index]).max(0.0)
                }
                Val::Px(px) if px.is_finite() => px.max(0.0),
                _ => pricing.measured_content[index],
            };
            if host_target[index].is_finite() {
                match ax {
                    RuntimeAxis::Width => target.x = host_target[index],
                    RuntimeAxis::Height => target.y = host_target[index],
                }
            }
        }
    }

    // Tight-stamp the inner probe: always on the primary axis,
    // additionally on the secondary axis when its step is set or
    // the host sized that axis (a tight incoming extent passes
    // through unchanged in Flutter's `_childConstraints`).
    let primary = axis.runtime_axis();
    let secondary = axis.secondary().runtime_axis();
    for ax in [primary, secondary] {
        let index = axis_index(ax);
        let step_set = match ax {
            RuntimeAxis::Width => marker.step_width.is_some(),
            RuntimeAxis::Height => marker.step_height.is_some(),
        };
        let stamp = ax == primary || step_set || host_sized[index];
        if !stamp {
            continue;
        }
        let value = if host_sized[index] {
            host_target[index]
        } else {
            match ax {
                RuntimeAxis::Width => child_constraints.min_width,
                RuntimeAxis::Height => child_constraints.min_height,
            }
        };
        if !value.is_finite() {
            continue;
        }
        let recorded = applied_inner(marker, ax);
        let Ok(mut inner_node) = nodes.get_mut(inner) else {
            continue;
        };
        if !inner_stamp_owned(&inner_node, ax, recorded) {
            continue;
        }
        let settled = px_matches_recorded(
            match ax {
                RuntimeAxis::Width => inner_node.min_width,
                RuntimeAxis::Height => inner_node.min_height,
            },
            Some(value),
        );
        if !settled {
            match ax {
                RuntimeAxis::Width => {
                    inner_node.min_width = Val::Px(value);
                    inner_node.max_width = Val::Px(value);
                }
                RuntimeAxis::Height => {
                    inner_node.min_height = Val::Px(value);
                    inner_node.max_height = Val::Px(value);
                }
            }
        }
        set_applied_inner(marker, ax, Some(value));
    }

    // Write the outer extents (border-box pixels) on axes the host
    // did not size; a recorded fill is re-evaluated, anything else
    // is a host choice (handled above).
    for ax in AXES {
        let index = axis_index(ax);
        if host_sized[index] {
            set_applied_outer(marker, ax, None);
            continue;
        }
        let step_set = match ax {
            RuntimeAxis::Width => marker.step_width.is_some(),
            RuntimeAxis::Height => marker.step_height.is_some(),
        };
        if ax == secondary && !step_set {
            // The box wraps the child here. A pixel extent copied from the
            // child would limit a child that fills the incoming extent, and
            // both would swap their sizes on every frame.
            if applied_outer(marker, ax).is_some()
                && let Ok(mut node) = nodes.get_mut(entity)
            {
                match ax {
                    RuntimeAxis::Width => node.width = Val::Auto,
                    RuntimeAxis::Height => node.height = Val::Auto,
                }
            }
            set_applied_outer(marker, ax, None);
            continue;
        }
        let content_target = match ax {
            RuntimeAxis::Width => target.x,
            RuntimeAxis::Height => target.y,
        };
        if !content_target.is_finite() {
            continue;
        }
        let border_target = if pricing.content_box {
            content_target
        } else {
            content_target + pricing.pad_border[index]
        };
        let current = pricing.extents[index];
        let settled = px_matches_recorded(current, Some(border_target))
            || px_bound(current).is_some_and(|px| px_near(px, border_target));
        if !settled && let Ok(mut node) = nodes.get_mut(entity) {
            match ax {
                RuntimeAxis::Width => node.width = Val::Px(border_target),
                RuntimeAxis::Height => node.height = Val::Px(border_target),
            }
        }
        set_applied_outer(marker, ax, Some(border_target));
    }
}

/// Prices and stamps every [`IntrinsicNode`] box in the world.
///
/// Runs in `UiSystems::PostLayout`, registered by
/// [`UiFoundationPlugin`](crate::UiFoundationPlugin) immediately
/// after [`sync_fitted_boxes_system`](super::sync_fitted_boxes_system)
/// — a tight `SizedBox` parent stamps its pixel bounds in the
/// earlier sizing pass, and this pass prices them in the same
/// frame. Its own writes land in the next layout pass (the
/// accepted one-pass lag). Hosts that skip the plugin should register it by
/// hand in `PostUpdate`/`UiSystems::PostLayout` after the sizing
/// pass.
pub fn sync_intrinsic_system(
    mut boxes: Query<(Entity, &mut IntrinsicNode, Option<&Children>)>,
    inner_children: Query<&Children>,
    parents: Query<&ChildOf>,
    computed: Query<&ComputedNode>,
    mut nodes: Query<&mut Node>,
    flex_containers: Query<&FlexContainerNode>,
    flex_children: Query<&FlexChildKind>,
    pass_throughs: Query<&PassThroughNode>,
    context: ProbeContext,
) {
    for (entity, mut marker, children) in boxes.iter_mut() {
        sync_one_intrinsic(
            entity,
            &mut marker,
            children,
            &inner_children,
            &parents,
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
    use super::{
        IntrinsicAxis, apply_step, intrinsic_child_constraints, intrinsic_target_size,
        sanitize_step,
    };
    use crate::layout::box_constraints::BoxConstraints;
    use bevy::math::Vec2;

    fn close(actual: f32, expected: f32) -> bool {
        (actual - expected).abs() <= 1e-4
    }

    #[test]
    fn step_sanitizing_follows_the_flutters_null_rules() {
        // `widgets/basic.dart` › `IntrinsicWidth`: null or 0.0 steps
        // disable snapping; the render object asserts > 0.0 for a
        // stored step (`rendering/proxy_box.dart:644-645`).
        assert_eq!(sanitize_step(None), None);
        assert_eq!(sanitize_step(Some(0.0)), None);
        assert_eq!(sanitize_step(Some(-1.0)), None);
        assert_eq!(sanitize_step(Some(f32::NAN)), None);
        assert_eq!(sanitize_step(Some(f32::INFINITY)), None);
        assert_eq!(sanitize_step(Some(16.0)), Some(16.0));
    }

    #[test]
    fn apply_step_snaps_up_to_multiples() {
        // `rendering/proxy_box.dart:678-685` (`_applyStep`):
        // (input / step).ceil() * step.
        assert!(close(apply_step(50.0, Some(16.0)), 64.0));
        assert!(close(apply_step(64.0, Some(16.0)), 64.0));
        assert!(close(apply_step(65.0, Some(16.0)), 80.0));
        assert!(close(apply_step(50.0, None), 50.0));
        assert!(close(apply_step(50.0, Some(0.0)), 50.0), "0.0 step = null");
        assert!(close(apply_step(0.0, Some(16.0)), 0.0));
        // `intrinsic_width_test.dart` › `Intrinsic stepWidth,
        // stepHeight`: a 100x50 child stays 100x50 with no steps
        // *and* with 0.0 steps.
        assert!(close(apply_step(100.0, None), 100.0));
        assert!(close(apply_step(100.0, Some(0.0)), 100.0));
        assert!(close(apply_step(50.0, Some(0.0)), 50.0));
    }

    #[test]
    fn intrinsic_width_tightens_min_equals_max_on_the_width() {
        // `RenderIntrinsicWidth.computeMinIntrinsicWidth` returns
        // `getMaxIntrinsicWidth` (`proxy_box.dart:687-689`), so a
        // width-inside query sees min == max == the stepped
        // intrinsic width; the height stays loose without a
        // stepHeight (`_childConstraints`, `:726-734`).
        let loose = BoxConstraints::loose(800.0, 600.0);
        let child = intrinsic_child_constraints(
            IntrinsicAxis::Width,
            Vec2::new(100.0, 50.0),
            Vec2::new(100.0, 50.0),
            None,
            None,
            loose,
        );
        assert!(close(child.min_width, 100.0));
        assert!(close(child.max_width, 100.0), "min == max on the width");
        assert!(close(child.min_height, 0.0), "height loose without a step");
        assert!(close(child.max_height, 600.0), "incoming height kept");

        // stepWidth 16 / stepHeight 16 snap both axes tight.
        let stepped = intrinsic_child_constraints(
            IntrinsicAxis::Width,
            Vec2::new(100.0, 50.0),
            Vec2::new(100.0, 50.0),
            Some(16.0),
            Some(16.0),
            loose,
        );
        assert!(close(stepped.min_width, 112.0) && close(stepped.max_width, 112.0));
        assert!(close(stepped.min_height, 64.0) && close(stepped.max_height, 64.0));

        // A tight incoming width is kept (tighten clamps into the
        // incoming interval).
        let tight_incoming = BoxConstraints::new(80.0, 80.0, 0.0, f32::INFINITY);
        let clamped = intrinsic_child_constraints(
            IntrinsicAxis::Width,
            Vec2::new(100.0, 50.0),
            Vec2::new(100.0, 50.0),
            None,
            None,
            tight_incoming,
        );
        assert!(close(clamped.min_width, 80.0) && close(clamped.max_width, 80.0));

        // A smaller incoming maximum caps the stepped width.
        let capped = intrinsic_child_constraints(
            IntrinsicAxis::Width,
            Vec2::new(100.0, 50.0),
            Vec2::new(100.0, 50.0),
            None,
            None,
            BoxConstraints::loose(60.0, 600.0),
        );
        assert!(close(capped.max_width, 60.0) && close(capped.min_width, 60.0));
    }

    #[test]
    fn intrinsic_height_tightens_min_equals_max_on_the_height() {
        // `RenderIntrinsicHeight.computeMinIntrinsicHeight`
        // returns `getMaxIntrinsicHeight` (`proxy_box.dart:
        // 819-821`); the width stays loose without a step
        // (`_childConstraints`, `:826-831`).
        let loose = BoxConstraints::loose(800.0, 600.0);
        let child = intrinsic_child_constraints(
            IntrinsicAxis::Height,
            Vec2::new(100.0, 50.0),
            Vec2::new(100.0, 50.0),
            None,
            None,
            loose,
        );
        assert!(close(child.min_height, 50.0) && close(child.max_height, 50.0));
        assert!(close(child.min_width, 0.0), "width loose without a step");
        assert!(close(child.max_width, 800.0), "incoming width kept");

        // The WP-27-1 step extension snaps the tightened height.
        let stepped = intrinsic_child_constraints(
            IntrinsicAxis::Height,
            Vec2::new(100.0, 50.0),
            Vec2::new(100.0, 50.0),
            None,
            Some(16.0),
            loose,
        );
        assert!(close(stepped.min_height, 64.0) && close(stepped.max_height, 64.0));

        // Target sizes: the box reports constrain(childSize) under
        // the tightened constraints.
        let size = intrinsic_target_size(
            IntrinsicAxis::Height,
            Vec2::new(100.0, 50.0),
            Vec2::new(100.0, 50.0),
            None,
            Some(16.0),
            loose,
        );
        assert!(close(size.x, 100.0) && close(size.y, 64.0));
        let width_size = intrinsic_target_size(
            IntrinsicAxis::Width,
            Vec2::new(100.0, 50.0),
            Vec2::new(100.0, 80.0),
            Some(16.0),
            None,
            loose,
        );
        assert!(
            close(width_size.x, 112.0) && close(width_size.y, 80.0),
            "width box: stepped width, probe height at that width"
        );
    }
}
