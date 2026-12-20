//! `FittedBox`: scale and position a single child inside the box
//! (WP-14/F04).
//!
//! Flutter's `FittedBox` (`widgets/basic.dart:2122-2181`) lays its
//! child out unconstrained, sizes itself with
//! `constrainSizeAndAttemptToPreserveAspectRatio(childSize)` against
//! the incoming constraints (`rendering/proxy_box.dart:2914-2935`;
//! `scaleDown` loosens first, then constrains), and paints the child
//! through the [`applyBoxFit`] transform (`rendering/proxy_box.dart:
//! 2966-2982`): the source sub-rectangle that `fit` selects is scaled
//! onto the destination rectangle and both are inscribed by the
//! alignment.
//!
//! Bevy has no paint-time transform between a box and its child, so
//! this specialization splits the work like the other runtime sizing
//! passes: the outer node takes the fitted size (written in pixels
//! from the reconstructed incoming interval, WP-2) and the child
//! root keeps its *unscaled* layout — its `ComputedNode` is
//! unchanged, exactly like Flutter's child layout — while a
//! [`UiTransform`] scale plus translation on the child root
//! reproduces the paint transform. Bevy scales a `UiTransform`
//! about the node's centre, so the translation compensates that
//! pivot: `desired_topleft - layout_topleft - (child - scaled) / 2`
//! per axis, where `desired_topleft` is `dest_topleft -
//! scale * source_topleft` from Flutter's formula above. Picking
//! follows the same global transform, like Flutter's transformed
//! hit test (`rendering/proxy_box.dart:3024-3037`).
//!
//! The pass runs in `UiSystems::PostLayout` and therefore settles
//! one layout pass after the child's first measurement, with the
//! usual one-frame lag on resizes (the accepted Taffy boundary
//! documented in [`super`]).

use super::align::Alignment;
use super::box_constraints::BoxConstraints;
use super::runtime_common::{
    AXES, PassThroughNode, ProbeContext, RUNTIME_DELTA, RuntimeAxis, axis_index, content_extent,
    logical_size, margin_axis_px, padding_border_extent, parent_probe,
};
use super::runtime_flex::{FlexChildKind, FlexContainerNode};
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::{Commands, Query};
use bevy::math::Vec2;
use bevy::ui::{
    AlignItems, ComputedNode, JustifyContent, Node, Overflow, PositionType, UiTransform, Val, Val2,
};

/// How a [`FittedBox`] inscribes its child, mirroring Flutter's
/// `BoxFit` (`painting/box_fit.dart:22-79`).
///
/// This is the *layout* fitting policy of [`FittedBox`]; it is
/// distinct from [`UiImageFit`](crate::display::UiImageFit), which
/// only picks how Bevy scales a texture inside an image node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum FittedBoxFit {
    /// Distort the child to fill the box (`BoxFit.fill`).
    Fill,
    /// Scale uniformly to fit entirely inside the box (`BoxFit.contain`,
    /// Flutter's default).
    #[default]
    Contain,
    /// Scale uniformly to cover the box, cropping the overflow
    /// (`BoxFit.cover`).
    Cover,
    /// Show the full width, cropping or letterboxing vertically
    /// (`BoxFit.fitWidth`).
    FitWidth,
    /// Show the full height, cropping or letterboxing horizontally
    /// (`BoxFit.fitHeight`).
    FitHeight,
    /// Never scale the child; crop or letterbox it (`BoxFit.none`).
    None,
    /// Scale the child down to fit, but never up (`BoxFit.scaleDown`).
    ScaleDown,
}

/// Whether an extent can take part in a fit ratio: finite and
/// strictly positive (Flutter's `applyBoxFit` zero-size guard,
/// `painting/box_fit.dart:147-152`, plus a finiteness check so
/// `NaN`/`∞` extents never reach the divisions).
const fn positive_finite(value: f32) -> bool {
    value.is_finite() && value > 0.0
}

impl FittedBoxFit {
    /// The `applyBoxFit` source/destination pair for `input` fitted
    /// into `output`, mirroring Flutter's `applyBoxFit`
    /// (`painting/box_fit.dart:146-228`): returns `(source,
    /// destination)` sizes, both zero when either size is empty.
    #[must_use]
    pub const fn apply(self, input: Vec2, output: Vec2) -> (Vec2, Vec2) {
        if !positive_finite(input.x)
            || !positive_finite(input.y)
            || !positive_finite(output.x)
            || !positive_finite(output.y)
        {
            return (Vec2::ZERO, Vec2::ZERO);
        }
        match self {
            Self::Fill => (input, output),
            Self::Contain => {
                if output.x / output.y > input.x / input.y {
                    (input, Vec2::new(input.x * output.y / input.y, output.y))
                } else {
                    (input, Vec2::new(output.x, input.y * output.x / input.x))
                }
            }
            Self::Cover => {
                let source = if output.x / output.y > input.x / input.y {
                    Vec2::new(input.x, input.x * output.y / output.x)
                } else {
                    Vec2::new(input.y * output.x / output.y, input.y)
                };
                (source, output)
            }
            Self::FitWidth => {
                if output.x / output.y > input.x / input.y {
                    (Vec2::new(input.x, input.x * output.y / output.x), output)
                } else {
                    (input, Vec2::new(output.x, input.y * output.x / input.x))
                }
            }
            Self::FitHeight => {
                if output.x / output.y > input.x / input.y {
                    (input, Vec2::new(input.x * output.y / input.y, output.y))
                } else {
                    (Vec2::new(input.y * output.x / output.y, input.y), output)
                }
            }
            Self::None => {
                let size = Vec2::new(
                    if input.x < output.x {
                        input.x
                    } else {
                        output.x
                    },
                    if input.y < output.y {
                        input.y
                    } else {
                        output.y
                    },
                );
                (size, size)
            }
            Self::ScaleDown => {
                let mut destination = input;
                let aspect_ratio = input.x / input.y;
                if destination.y > output.y {
                    destination = Vec2::new(output.y * aspect_ratio, output.y);
                }
                if destination.x > output.x {
                    destination = Vec2::new(output.x, output.x / aspect_ratio);
                }
                (input, destination)
            }
        }
    }

    /// The per-axis scale `applyBoxFit` applies for this fit: the
    /// destination size over the source size (`rendering/
    /// proxy_box.dart:2970-2971`). Returns `Vec2::ONE` for empty or
    /// non-finite sizes, where Flutter's ratio is undefined and the
    /// child paints nothing.
    #[must_use]
    pub const fn scale(self, child: Vec2, own: Vec2) -> Vec2 {
        let (source, destination) = self.apply(child, own);
        if !positive_finite(source.x) || !positive_finite(source.y) {
            return Vec2::ONE;
        }
        Vec2::new(destination.x / source.x, destination.y / source.y)
    }
}

/// Flutter's `RenderFittedBox` own-size rule
/// (`rendering/proxy_box.dart:2918-2930`) on a content-box interval:
/// every fit except `scaleDown` preserves the child's aspect ratio
/// into `constraints`
/// (`BoxConstraints::constrain_size_and_attempt_to_preserve_aspect_ratio`,
/// WP-1); `scaleDown` loosens the interval first and constrains the
/// preserved size back into the original one, so a tight width still
/// stretches the box (`fitted_box_test.dart` › `BoxFit.scaleDown
/// matches size of child`: 200-wide tight, 100x50 child -> 200x50).
#[must_use]
pub(super) const fn fitted_own_size(
    fit: FittedBoxFit,
    constraints: BoxConstraints,
    child: Vec2,
) -> Vec2 {
    match fit {
        FittedBoxFit::ScaleDown => {
            let unconstrained = constraints
                .loosen()
                .constrain_size_and_attempt_to_preserve_aspect_ratio(child.x, child.y);
            constraints.constrain_size(unconstrained.x, unconstrained.y)
        }
        _ => constraints.constrain_size_and_attempt_to_preserve_aspect_ratio(child.x, child.y),
    }
}

/// The discrete alignment an `Alignment` snaps Taffy placement to
/// (its `align_items`/`justify_content` keywords), used to predict
/// where the unscaled child layout lands inside the outer box.
const fn snapped_alignment(alignment: Alignment) -> Alignment {
    match (alignment.justify_content(), alignment.align_items()) {
        (JustifyContent::Start, AlignItems::Start) => Alignment::TopLeft,
        (JustifyContent::Start, AlignItems::Center) => Alignment::CenterLeft,
        (JustifyContent::Start, AlignItems::End) => Alignment::BottomLeft,
        (JustifyContent::Center, AlignItems::Start) => Alignment::TopCenter,
        (JustifyContent::Center, AlignItems::End) => Alignment::BottomCenter,
        (JustifyContent::End, AlignItems::Start) => Alignment::TopRight,
        (JustifyContent::End, AlignItems::Center) => Alignment::CenterRight,
        (JustifyContent::End, AlignItems::End) => Alignment::BottomRight,
        // Center snapping, plus the unreachable other keyword
        // variants (`justify_content`/`align_items` only ever
        // return `Start`/`Center`/`End`).
        _ => Alignment::Center,
    }
}

/// The `(scale, translation)` pair reproducing Flutter's paint
/// transform (`rendering/proxy_box.dart:2969-2982`) on the child
/// root: `scale` is `dest / source` per axis, and `translation`
/// moves the centre-pivoted scaled child so its visual top-left
/// lands at `dest_topleft - scale * source_topleft` (the inscribe
/// offsets) instead of its Taffy layout top-left.
fn fitted_transform(
    fit: FittedBoxFit,
    alignment: Alignment,
    own: Vec2,
    child: Vec2,
) -> (Vec2, Vec2) {
    let (source, destination) = fit.apply(child, own);
    if !positive_finite(source.x) || !positive_finite(source.y) {
        return (Vec2::ONE, Vec2::ZERO);
    }
    let scale = Vec2::new(destination.x / source.x, destination.y / source.y);
    if !scale.x.is_finite() || !scale.y.is_finite() {
        return (Vec2::ONE, Vec2::ZERO);
    }
    let scaled = Vec2::new(child.x * scale.x, child.y * scale.y);
    let source_topleft = alignment.along_offset(child, source);
    let desired_topleft = alignment.along_offset(own, destination)
        - Vec2::new(source_topleft.x * scale.x, source_topleft.y * scale.y);
    let layout_topleft = snapped_alignment(alignment).along_offset(own, child);
    let translation =
        desired_topleft - layout_topleft - Vec2::new(child.x - scaled.x, child.y - scaled.y) * 0.5;
    (scale, translation)
}

/// Live fitted state of a [`FittedBox`] root.
///
/// Spawned by `FittedBox` on the outer root and consumed by
/// [`sync_fitted_boxes_system`]. The fields are public so hosts can
/// retune an existing box at runtime: changing `fit` or `alignment`
/// re-fits on the next `PostLayout` pass (the pass also re-asserts
/// the outer node's alignment keywords from `alignment`, so the
/// marker owns that placement). `owns_extents` is captured at spawn
/// (both outer axes were `auto`); when it is `false` the measured
/// outer size is authoritative and the pass never writes extents.
/// `applied_width`/`applied_height` record the border-box pixel
/// extents this pass last wrote, which is how it tells its own fill
/// from a host-chosen size.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct FittedBoxNode {
    /// How the child is inscribed into the box.
    pub fit: FittedBoxFit,
    /// Alignment of the fitted child (a continuous
    /// [`Alignment::Custom`] positions fractionally, like `Align`).
    pub alignment: Alignment,
    /// Whether the runtime pass owns the outer extents (both axes
    /// were `auto` at spawn).
    pub owns_extents: bool,
    /// Border-box width in logical pixels last written by the pass.
    pub applied_width: Option<f32>,
    /// Border-box height in logical pixels last written by the pass.
    pub applied_height: Option<f32>,
}

/// Scales and positions its child within itself (Flutter's
/// `FittedBox`, `widgets/basic.dart:2122-2181`).
///
/// Defaults follow Flutter: `fit: BoxFit.contain`,
/// `alignment: Alignment.center`, `clipBehavior: Clip.none`.
///
/// The child is laid out once at its natural size inside an inner
/// node (unbounded constraints, shrinking pinned, overflow
/// visible — the escape-box pattern) and is *not* resized: the
/// runtime pass scales its root through `UiTransform`, so the
/// child's `ComputedNode` — and every measurement other systems
/// take from it — stays at the natural size, exactly like
/// Flutter's paint-time transform. See the module docs for the
/// size rule, the centre-pivot translation, and the one-pass lag.
///
/// Field ownership: [`sync_fitted_boxes_system`] owns the outer
/// node's `width`/`height` (when it owns extents), its
/// `align_items`/`justify_content`, and the child root's
/// `UiTransform` scale/translation (rotation is preserved). A
/// child root carrying its own `UiTransform` (for example a
/// `TransformBox`) therefore loses its translation/scale to the
/// fit; compose transforms on a wrapper inside the child instead.
///
/// `FittedBox` is a single-child widget like Flutter's: only the
/// first child root is fitted; further children stay in the inner
/// row at natural size. An absolutely positioned first child is
/// measured for the box size but not transformed (its layout
/// position is the host's own insets, not the alignment inscribe).
pub struct FittedBox {
    style: UiStyle,
    fit: FittedBoxFit,
    alignment: Alignment,
    clip: bool,
    children: Vec<AnyUiElement>,
}

impl FittedBox {
    /// Creates a fitted box with `contain` fit and centered
    /// alignment (Flutter's defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                overflow: Overflow::visible(),
                ..UiStyle::default()
            },
            fit: FittedBoxFit::Contain,
            alignment: Alignment::Center,
            clip: false,
            children: Vec::new(),
        }
    }

    /// Sets how the child is inscribed into the box, mirroring
    /// `FittedBox.fit`.
    #[must_use]
    pub const fn fit(mut self, fit: FittedBoxFit) -> Self {
        self.fit = fit;
        self
    }

    /// Sets how the fitted child is aligned within the box,
    /// mirroring `FittedBox.alignment`.
    #[must_use]
    pub const fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self.style.align_items = alignment.align_items();
        self.style.justify_content = alignment.justify_content();
        self
    }

    /// Enables or disables clipping of the fitted child to the box
    /// bounds, mirroring `FittedBox.clipBehavior` (`Clip.hardEdge`
    /// when `true`, Flutter's default `Clip.none` when `false`).
    /// Antialiased clip modes have no `bevy_ui` equivalent and map
    /// to the same hard clip.
    #[must_use]
    pub const fn clip(mut self, clip: bool) -> Self {
        self.clip = clip;
        self
    }
}

impl Default for FittedBox {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for FittedBox {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for FittedBox {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for FittedBox {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            fit,
            alignment,
            clip,
            children,
        } = self;
        if clip {
            style.overflow = Overflow::clip();
        } else if style.overflow == Overflow::DEFAULT {
            style.overflow = Overflow::visible();
        }
        // An explicit outer size (either axis) makes the measured
        // box authoritative, like `AspectRatio`'s non-owned path:
        // the pass then only scales the child into it.
        let owns_extents = style.width == Val::Auto && style.height == Val::Auto;
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert(FittedBoxNode {
            fit,
            alignment,
            owns_extents,
            applied_width: None,
            applied_height: None,
        });
        // Inner node carrying the child's natural layout (Flutter
        // lays the child out with `BoxConstraints()`:
        // unbounded). Start alignment keeps the child's layout
        // top-left at the inner origin, which the runtime pass's
        // translation math predicts.
        let inner = UiStyle {
            align_items: AlignItems::Start,
            justify_content: JustifyContent::Start,
            flex_shrink: 0.0,
            overflow: Overflow::visible(),
            ..UiStyle::default()
        }
        .spawn_node_entity(commands, Some(root));
        for child in children {
            let entity = child.spawn_into(commands, Some(inner));
            // Pin the natural measurement against the (possibly
            // smaller) outer box, like the escape hatches.
            commands
                .entity(entity)
                .entry::<Node>()
                .and_modify(|mut node| {
                    node.flex_shrink = 0.0;
                });
        }
        root
    }
}

/// The finite, non-negative pixel value of a bound, if it is one.
const fn px_bound(value: Val) -> Option<f32> {
    match value {
        Val::Px(px) if px.is_finite() => Some(px.max(0.0)),
        _ => None,
    }
}

/// Whether `current` is the pixel fill recorded for this axis.
fn px_matches_recorded(current: Val, recorded: Option<f32>) -> bool {
    match (current, recorded) {
        (Val::Px(px), Some(fill)) => (px - fill).abs() <= f32::EPSILON,
        _ => false,
    }
}

/// The priced content-box interval for one fitted box, plus the
/// snapshot values the extent writes need.
struct PricedInterval {
    constraints: BoxConstraints,
    pad_border: [f32; 2],
    priced: bool,
    content_high: [f32; 2],
    measured: [f32; 2],
    extents: [Val; 2],
}

/// Prices the content-box incoming interval for `entity`, like the
/// `AspectRatio` pass: minima are its own pixel `min_*` stamps (a
/// tight parent such as `SizedBox` stamps them in pixels earlier
/// in the same `PostLayout` chain) floored by the parent pixel
/// minimum; maxima are its pixel `max_*` stamps cut by the
/// reconstructed definite maximum (WP-2) minus own margins.
/// Padding/border deflate the interval into the content box the
/// fit inscribes into.
fn price_interval(
    entity: Entity,
    parents: &Query<&ChildOf>,
    children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    viewport: Vec2,
) -> Option<PricedInterval> {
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
    let (margin, extents, min_bounds, max_bounds) = nodes
        .get(entity)
        .map(|node| {
            (
                node.margin,
                [node.width, node.height],
                [node.min_width, node.min_height],
                [node.max_width, node.max_height],
            )
        })
        .ok()?;
    let pad_border = [0usize, 1].map(|index| {
        computed
            .get(entity)
            .map_or(0.0, |own| padding_border_extent(own, AXES[index]))
    });
    let measured = computed
        .get(entity)
        .map_or([f32::INFINITY, f32::INFINITY], |own| {
            [
                content_extent(own, RuntimeAxis::Width),
                content_extent(own, RuntimeAxis::Height),
            ]
        });
    let mut low = [0.0_f32; 2];
    let mut high = [f32::INFINITY; 2];
    for axis in AXES {
        let index = axis_index(axis);
        let mut axis_low = px_bound(min_bounds[index]).unwrap_or(0.0);
        if let Some(probe) = &probe {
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
    let content_low = [
        (low[0] - pad_border[0]).max(0.0),
        (low[1] - pad_border[1]).max(0.0),
    ];
    let content_high = [
        if high[0].is_finite() {
            (high[0] - pad_border[0]).max(content_low[0])
        } else {
            f32::INFINITY
        },
        if high[1].is_finite() {
            (high[1] - pad_border[1]).max(content_low[1])
        } else {
            f32::INFINITY
        },
    ];
    let constraints = BoxConstraints::new(
        content_low[0],
        content_high[0],
        content_low[1],
        content_high[1],
    );
    let priced = content_low[0] > 0.0
        || content_low[1] > 0.0
        || content_high[0].is_finite()
        || content_high[1].is_finite();
    Some(PricedInterval {
        constraints,
        pad_border,
        priced,
        content_high,
        measured,
        extents,
    })
}

/// Writes (or releases) the fitted outer extents per axis and
/// returns the own content size the fit inscribes into.
fn write_own_extents(
    entity: Entity,
    marker: &mut FittedBoxNode,
    interval: &PricedInterval,
    preserved: Vec2,
    inner_nat: Vec2,
    nodes: &mut Query<&mut Node>,
) -> Vec2 {
    let mut own = [0.0_f32; 2];
    for axis in AXES {
        let index = axis_index(axis);
        let recorded = match axis {
            RuntimeAxis::Width => marker.applied_width,
            RuntimeAxis::Height => marker.applied_height,
        };
        let current = interval.extents[index];
        // A host-chosen extent (anything but the `auto`/`100%`
        // spawn fills — a tight parent such as `SizedBox` stamps
        // `100%` on this root after spawn — and the pixel fill
        // this pass wrote) wins and is never rewritten.
        let host_extent = current != Val::Auto
            && current != Val::Percent(100.0)
            && !px_matches_recorded(current, recorded);
        // An axis the interval cannot price may still receive a
        // Taffy allocation (flex grow/stretch): a measured box
        // larger than both the preserved size and the inner
        // shrink-wrap baseline is that allocation, not a
        // shrink-wrap to defend. (The preserved height of a
        // `scaleDown` box can be *smaller* than the child's
        // natural height while the measured box still equals the
        // baseline — that is shrink-wrap, and the preserved size
        // must be written.)
        let inner_axis = [inner_nat.x, inner_nat.y][index];
        let preserved_axis = [preserved.x, preserved.y][index];
        let measured_axis = interval.measured[index];
        let allocation = !interval.content_high[index].is_finite()
            && measured_axis.is_finite()
            && measured_axis > preserved_axis + RUNTIME_DELTA
            && measured_axis > inner_axis + RUNTIME_DELTA;
        let write_axis = marker.owns_extents && interval.priced && !host_extent && !allocation;
        own[index] = if write_axis {
            preserved_axis
        } else {
            measured_axis
        };
        if write_axis {
            let target = own[index] + interval.pad_border[index];
            let settled = px_bound(current).is_some_and(|px| (px - target).abs() <= RUNTIME_DELTA);
            if !settled && let Ok(mut node) = nodes.get_mut(entity) {
                match axis {
                    RuntimeAxis::Width => node.width = Val::Px(target),
                    RuntimeAxis::Height => node.height = Val::Px(target),
                }
            }
            match axis {
                RuntimeAxis::Width => marker.applied_width = Some(target),
                RuntimeAxis::Height => marker.applied_height = Some(target),
            }
        } else if px_matches_recorded(current, recorded) {
            // The recorded pixel fill no longer prices (the
            // interval went indefinite, or an allocation took the
            // axis): release it back to `auto` so the measured
            // path owns the axis again.
            if let Ok(mut node) = nodes.get_mut(entity) {
                match axis {
                    RuntimeAxis::Width => node.width = Val::Auto,
                    RuntimeAxis::Height => node.height = Val::Auto,
                }
            }
            match axis {
                RuntimeAxis::Width => marker.applied_width = None,
                RuntimeAxis::Height => marker.applied_height = None,
            }
        } else if host_extent {
            // Drop the stale record; the host value stays.
            match axis {
                RuntimeAxis::Width => marker.applied_width = None,
                RuntimeAxis::Height => marker.applied_height = None,
            }
        }
    }
    Vec2::new(own[0], own[1])
}

/// Applies one fitted box: sizes the outer node from the incoming
/// interval (when owned) and writes the child's `UiTransform`.
#[allow(
    clippy::too_many_arguments,
    reason = "the pass shares the runtime query set with the other PostLayout systems"
)]
fn sync_one_fitted_box(
    entity: Entity,
    marker: &mut FittedBoxNode,
    children: Option<&Children>,
    inner_children: &Query<&Children>,
    parents: &Query<&ChildOf>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    transforms: &mut Query<&mut UiTransform>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    commands: &mut Commands,
    viewport: Vec2,
) {
    let Some(inner) = children.and_then(|children| children.iter().next().copied()) else {
        return;
    };
    let kind = inner_children
        .get(inner)
        .ok()
        .and_then(|children| children.iter().next().copied());
    // A present-but-unmeasured child must not price the box yet:
    // its natural size arrives with the first layout pass.
    if let Some(kind) = kind
        && computed.get(kind).is_err()
    {
        return;
    }
    let child_nat = kind.map_or(Vec2::ZERO, |kind| {
        computed.get(kind).map_or(Vec2::ZERO, |child| {
            Vec2::new(
                logical_size(child, RuntimeAxis::Width),
                logical_size(child, RuntimeAxis::Height),
            )
        })
    });
    // The inner box's measured size is the shrink-wrap baseline
    // (child plus its margins): an outer box larger than both the
    // preserved size and this baseline on an unpriced axis got a
    // Taffy allocation (flex grow/stretch), not a shrink-wrap.
    let inner_nat = computed.get(inner).map_or(child_nat, |inner_computed| {
        Vec2::new(
            logical_size(inner_computed, RuntimeAxis::Width),
            logical_size(inner_computed, RuntimeAxis::Height),
        )
    });
    let Some(interval) = price_interval(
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
    let preserved = fitted_own_size(marker.fit, interval.constraints, child_nat);

    // Re-assert the placement keywords from the marker so a
    // runtime retune of `alignment` moves the unscaled layout the
    // translation math predicts.
    if let Ok(mut node) = nodes.get_mut(entity) {
        let want_items = marker.alignment.align_items();
        if node.align_items != want_items {
            node.align_items = want_items;
        }
        let want_justify = marker.alignment.justify_content();
        if node.justify_content != want_justify {
            node.justify_content = want_justify;
        }
    }

    let own_size = write_own_extents(entity, marker, &interval, preserved, inner_nat, nodes);

    let Some(kind) = kind else {
        return;
    };
    // An absolutely positioned child keeps the insets its widget
    // chose; the alignment inscribe does not describe it.
    let is_relative = nodes
        .get(kind)
        .is_ok_and(|node| node.position_type == PositionType::Relative);
    if !is_relative {
        return;
    }
    let (scale, translation) =
        if child_nat.x > 0.0 && child_nat.y > 0.0 && own_size.x > 0.0 && own_size.y > 0.0 {
            fitted_transform(marker.fit, marker.alignment, own_size, child_nat)
        } else {
            (Vec2::ONE, Vec2::ZERO)
        };
    write_kind_transform(transforms, commands, kind, scale, translation);
}

/// Writes the fitted scale/translation onto the child root,
/// preserving any rotation, delta-gated like the other runtime
/// writes (a settled transform is read, never rewritten).
fn write_kind_transform(
    transforms: &mut Query<&mut UiTransform>,
    commands: &mut Commands,
    kind: Entity,
    scale: Vec2,
    translation: Vec2,
) {
    let settled = transforms.get(kind).is_ok_and(|transform| {
        (transform.scale.x - scale.x).abs() <= RUNTIME_DELTA
            && (transform.scale.y - scale.y).abs() <= RUNTIME_DELTA
            && matches!(transform.translation.x, Val::Px(px) if (px - translation.x).abs() <= RUNTIME_DELTA)
            && matches!(transform.translation.y, Val::Px(py) if (py - translation.y).abs() <= RUNTIME_DELTA)
    });
    if settled {
        return;
    }
    if let Ok(mut transform) = transforms.get_mut(kind) {
        transform.scale = scale;
        transform.translation = Val2::px(translation.x, translation.y);
    } else {
        commands.entity(kind).insert(UiTransform {
            translation: Val2::px(translation.x, translation.y),
            scale,
            rotation: bevy::math::Rot2::IDENTITY,
        });
    }
}

/// Applies the `FittedBox` fit to every [`FittedBoxNode`] in the
/// world.
///
/// Sizes the outer box from the reconstructed incoming interval
/// (`RenderFittedBox.performLayout`,
/// `rendering/proxy_box.dart:2914-2935`) and writes the fitted
/// `UiTransform` scale/translation onto the child root (the paint
/// transform of `rendering/proxy_box.dart:2966-2982`).
///
/// Runs in `UiSystems::PostLayout` (WP-13/A-18), registered by
/// [`UiFoundationPlugin`](crate::UiFoundationPlugin) immediately
/// after [`sync_sizing_boxes_system`](super::sync_sizing_boxes_system)
/// — a tight `SizedBox` parent stamps its pixel bounds in that
/// earlier pass, and this pass prices them in the same frame. Its
/// own writes land in the next layout pass (the accepted one-pass
/// lag). Hosts that skip the plugin should register it by hand in
/// `PostUpdate`/`UiSystems::PostLayout` after the sizing pass.
pub fn sync_fitted_boxes_system(
    mut fitted: Query<(Entity, &mut FittedBoxNode, Option<&Children>)>,
    inner_children: Query<&Children>,
    parents: Query<&ChildOf>,
    computed: Query<&ComputedNode>,
    mut nodes: Query<&mut Node>,
    mut transforms: Query<&mut UiTransform>,
    flex_containers: Query<&FlexContainerNode>,
    flex_children: Query<&FlexChildKind>,
    pass_throughs: Query<&PassThroughNode>,
    mut commands: Commands,
    context: ProbeContext,
) {
    for (entity, mut marker, children) in fitted.iter_mut() {
        sync_one_fitted_box(
            entity,
            &mut marker,
            children,
            &inner_children,
            &parents,
            &computed,
            &mut nodes,
            &mut transforms,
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
    use super::{FittedBoxFit, fitted_own_size, fitted_transform};
    use crate::layout::box_constraints::BoxConstraints;
    use bevy::math::Vec2;

    #[test]
    fn apply_box_fit_matches_flutters_source_and_destination() {
        // `painting/box_fit.dart:146-228` (`applyBoxFit`): pairs are
        // (source, destination).
        let child = Vec2::new(100.0, 50.0);
        let own = Vec2::new(200.0, 200.0);
        assert_eq!(
            FittedBoxFit::Fill.apply(child, own),
            (child, own),
            "fill distorts into the whole box"
        );
        assert_eq!(
            FittedBoxFit::Contain.apply(child, own),
            (child, Vec2::new(200.0, 100.0)),
            "contain letterboxes on the short axis"
        );
        assert_eq!(
            FittedBoxFit::Cover.apply(child, own),
            (Vec2::new(50.0, 50.0), own),
            "cover crops the source to the box aspect"
        );
        assert_eq!(
            FittedBoxFit::FitWidth.apply(child, own),
            (child, Vec2::new(200.0, 100.0)),
            "fitWidth letterboxes like contain here"
        );
        assert_eq!(
            FittedBoxFit::FitHeight.apply(child, own),
            (Vec2::new(50.0, 50.0), own),
            "fitHeight covers like cover here"
        );
        assert_eq!(
            FittedBoxFit::None.apply(Vec2::new(400.0, 50.0), own),
            (Vec2::new(200.0, 50.0), Vec2::new(200.0, 50.0)),
            "none crops both axes to the box"
        );
        assert_eq!(
            FittedBoxFit::ScaleDown.apply(child, own),
            (child, child),
            "scaleDown never enlarges"
        );
        assert_eq!(
            FittedBoxFit::ScaleDown.apply(Vec2::new(400.0, 200.0), own),
            (Vec2::new(400.0, 200.0), Vec2::new(200.0, 100.0)),
            "scaleDown shrinks an oversized child like contain"
        );
        assert_eq!(
            FittedBoxFit::Contain.apply(Vec2::ZERO, own),
            (Vec2::ZERO, Vec2::ZERO),
            "empty input fits to zero sizes"
        );
    }

    #[test]
    fn fit_scales_match_flutters_ratios() {
        // `rendering/proxy_box.dart:2970-2971`: scale is
        // destination/source per axis.
        let child = Vec2::new(100.0, 50.0);
        let own = Vec2::new(200.0, 200.0);
        assert_eq!(FittedBoxFit::Fill.scale(child, own), Vec2::new(2.0, 4.0));
        assert_eq!(FittedBoxFit::Contain.scale(child, own), Vec2::new(2.0, 2.0));
        assert_eq!(FittedBoxFit::Cover.scale(child, own), Vec2::new(4.0, 4.0));
        assert_eq!(
            FittedBoxFit::FitWidth.scale(child, own),
            Vec2::new(2.0, 2.0)
        );
        assert_eq!(
            FittedBoxFit::FitHeight.scale(child, own),
            Vec2::new(4.0, 4.0)
        );
        assert_eq!(
            FittedBoxFit::None.scale(Vec2::new(400.0, 50.0), own),
            Vec2::ONE,
            "none never scales"
        );
        assert_eq!(
            FittedBoxFit::ScaleDown.scale(child, own),
            Vec2::ONE,
            "scaleDown caps at 1 (min(1, contain))"
        );
        assert_eq!(
            FittedBoxFit::ScaleDown.scale(Vec2::new(400.0, 200.0), own),
            Vec2::new(0.5, 0.5)
        );
        assert_eq!(
            FittedBoxFit::Contain.scale(Vec2::ZERO, own),
            Vec2::ONE,
            "empty child keeps scale 1 instead of NaN"
        );
    }

    #[test]
    fn own_size_follows_render_fitted_box_layout() {
        // `rendering/proxy_box.dart:2914-2935`: tight constraints
        // return the smallest size; loose constraints preserve the
        // child size capped into the interval.
        let tight = BoxConstraints::tight(800.0, 600.0);
        assert_eq!(
            fitted_own_size(FittedBoxFit::Contain, tight, Vec2::new(100.0, 100.0)),
            Vec2::new(800.0, 600.0),
            "tight 800x600 around a 100x100 child (contain scale 6)"
        );
        let loose = BoxConstraints::loose(800.0, 600.0);
        assert_eq!(
            fitted_own_size(FittedBoxFit::Contain, loose, Vec2::new(100.0, 100.0)),
            Vec2::new(100.0, 100.0),
            "loose constraints keep the natural size"
        );
        assert_eq!(
            fitted_own_size(FittedBoxFit::Cover, loose, Vec2::new(1000.0, 100.0)),
            Vec2::new(800.0, 80.0),
            "an oversized child caps preserving aspect"
        );
        // Tight width only (`SizedBox(width: 200)` in the Flutter
        // tests): the minimum width raises the preserved size to
        // 200x100 for a 100x50 child.
        let tight_width = BoxConstraints::new(200.0, 200.0, 0.0, f32::INFINITY);
        assert_eq!(
            fitted_own_size(FittedBoxFit::Contain, tight_width, Vec2::new(100.0, 50.0)),
            Vec2::new(200.0, 100.0)
        );
        // `scaleDown` loosens first: a small child stays small
        // under a tight width? No — the final constrain re-applies
        // the tight width, giving 200x50 (`fitted_box_test.dart`
        // › `BoxFit.scaleDown matches size of child`).
        assert_eq!(
            fitted_own_size(FittedBoxFit::ScaleDown, tight_width, Vec2::new(100.0, 50.0)),
            Vec2::new(200.0, 50.0)
        );
        assert_eq!(
            fitted_own_size(FittedBoxFit::ScaleDown, loose, Vec2::new(100.0, 50.0)),
            Vec2::new(100.0, 50.0),
            "scaleDown does not upscale a loose box"
        );
        assert_eq!(
            fitted_own_size(FittedBoxFit::ScaleDown, loose, Vec2::new(1600.0, 1200.0)),
            Vec2::new(800.0, 600.0),
            "scaleDown caps an oversized child preserving aspect"
        );
        // No child / zero child: the smallest size.
        assert_eq!(
            fitted_own_size(FittedBoxFit::Contain, tight, Vec2::ZERO),
            Vec2::new(800.0, 600.0)
        );
    }

    #[test]
    fn transform_translation_compensates_the_centre_pivot() {
        use crate::layout::align::Alignment;

        // Centered contain, tight 800x600, child 100x100: scale 6,
        // and the unscaled child is already centred by layout, so
        // the centre pivot needs no translation.
        let (scale, translation) = fitted_transform(
            FittedBoxFit::Contain,
            Alignment::Center,
            Vec2::new(800.0, 600.0),
            Vec2::new(100.0, 100.0),
        );
        assert_eq!(scale, Vec2::new(6.0, 6.0));
        assert_eq!(translation, Vec2::ZERO);

        // Top-left contain: the scaled 600x600 child must land at
        // (0, 0); layout puts the unscaled child at (0, 0) and the
        // centre pivot pulls it to (-250, -250), so translation
        // compensates by (+250, +250).
        let (scale, translation) = fitted_transform(
            FittedBoxFit::Contain,
            Alignment::TopLeft,
            Vec2::new(800.0, 600.0),
            Vec2::new(100.0, 100.0),
        );
        assert_eq!(scale, Vec2::new(6.0, 6.0));
        assert_eq!(translation, Vec2::new(250.0, 250.0));

        // Cover centre, child 400x100 in 100x100: scale 1 and the
        // centred layout already crops symmetrically.
        let (scale, translation) = fitted_transform(
            FittedBoxFit::Cover,
            Alignment::Center,
            Vec2::new(100.0, 100.0),
            Vec2::new(400.0, 100.0),
        );
        assert_eq!(scale, Vec2::ONE);
        assert_eq!(translation, Vec2::ZERO);

        // Cover top-left: the visible slice is the child's left
        // edge, which the start layout already shows.
        let (scale, translation) = fitted_transform(
            FittedBoxFit::Cover,
            Alignment::TopLeft,
            Vec2::new(100.0, 100.0),
            Vec2::new(400.0, 100.0),
        );
        assert_eq!(scale, Vec2::ONE);
        assert_eq!(translation, Vec2::ZERO);

        // Cover bottom-right: the visible slice is the child's
        // right edge; layout puts the unscaled child at
        // (-300, 0), the desired visual top-left is (-300, 0).
        let (scale, translation) = fitted_transform(
            FittedBoxFit::Cover,
            Alignment::BottomRight,
            Vec2::new(100.0, 100.0),
            Vec2::new(400.0, 100.0),
        );
        assert_eq!(scale, Vec2::ONE);
        assert_eq!(translation, Vec2::ZERO);

        // Custom alignment inside a 200x100 box, child 50x50,
        // contain scale 2 (dest 100x100 scaled from 50): desired
        // visual top-left = along_offset(own, dest) =
        // ((200-100)*0.6, (100-100)*0.8) = (60, 0) for (0.2, 0.6)
        // (the y destination already fills the box height).
        // Snapped layout (justify Center, align End) places the
        // unscaled child at (75, 50); centre pivot pulls by
        // (50-100)/2 = -25 on both axes, so
        // t = desired - layout - (child - scaled)/2
        //   = (60-75+25, 0-50+25) = (10, -25).
        let (scale, translation) = fitted_transform(
            FittedBoxFit::Contain,
            Alignment::custom(0.2, 0.6),
            Vec2::new(200.0, 100.0),
            Vec2::new(50.0, 50.0),
        );
        assert_eq!(scale, Vec2::new(2.0, 2.0));
        assert!(
            (translation.x - 10.0).abs() <= 1e-3 && (translation.y + 25.0).abs() <= 1e-3,
            "custom translation should be (10, -25), got {translation}"
        );
    }
}
