//! Size and box-constraint widgets.

use super::align::Alignment;
use super::box_constraints::BoxConstraints;
use super::runtime_alignment::CustomAlignmentNode;
use super::runtime_common::PassThroughNode;
use super::runtime_sizing::{
    AspectRatioNode, ConstrainedBoxNode, FractionalSizedBoxNode, LimitedBoxNode,
    SizedBoxAxisExtent, SizedBoxNode,
};
use super::{
    force_auto_fill_after_spawn, fraction_val, max_extent_val, non_negative_or, sanitize_extent,
    sanitize_ratio,
};
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ui::{AlignItems, JustifyContent, Overflow, PositionType, Val};

/// Fixed-size box with an optional child, equivalent to Flutter's `SizedBox`.
///
/// Flutter builds `SizedBox` from `BoxConstraints.tightFor(width, height)`
/// (`widgets/basic.dart` › `SizedBox._additionalConstraints`) enforced into
/// the incoming constraints (`RenderConstrainedBox` in
/// `rendering/proxy_box.dart`), so the child receives tight constraints on
/// every axis that has a concrete size and an explicit child size *loses*
/// against the box size. At spawn, an axis set to a concrete [`Val`] fills
/// an `auto` child root to `100%` of this box and stamps tight
/// `min`/`max` of `100%` on the child root; an unset (`auto`) axis passes
/// through unchanged. `sync_sizing_boxes_system` then records the concrete
/// axes in a [`SizedBoxNode`] marker and rewrites the enforced pixel
/// extent onto the box and its children one frame later, so an oversized
/// box clamps into a definite parent and a child sized `200` inside
/// `SizedBox(100)` computes at `100`.
#[derive(Default)]
pub struct SizedBox {
    style: UiStyle,
    children: Vec<AnyUiElement>,
}

impl SizedBox {
    /// Creates an unsized box.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a box that is as large as its parent allows.
    #[must_use]
    pub fn expand() -> Self {
        Self {
            style: UiStyle {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..UiStyle::default()
            },
            children: Vec::new(),
        }
    }

    /// Creates a box with the given logical size.
    #[must_use]
    pub fn from_size(width: f32, height: f32) -> Self {
        let mut sized = Self::new();
        sized.style.width = Val::Px(non_negative_or(width, 0.0));
        sized.style.height = Val::Px(non_negative_or(height, 0.0));
        sized
    }

    /// Sets the width.
    #[must_use]
    #[allow(
        clippy::same_name_method,
        reason = "const inherent setter shadows the non-const Styled default so SizedBox can be built in const contexts"
    )]
    pub const fn width(mut self, width: Val) -> Self {
        self.style.width = width;
        self
    }

    /// Sets the height.
    #[must_use]
    #[allow(
        clippy::same_name_method,
        reason = "const inherent setter shadows the non-const Styled default so SizedBox can be built in const contexts"
    )]
    pub const fn height(mut self, height: Val) -> Self {
        self.style.height = height;
        self
    }

    /// Sets a square size in logical pixels.
    #[must_use]
    pub const fn square(mut self, size: f32) -> Self {
        let size = non_negative_or(size, 0.0);
        self.style.width = Val::Px(size);
        self.style.height = Val::Px(size);
        self
    }

    /// Creates a zero-sized box, equivalent to Flutter's `SizedBox.shrink`.
    #[must_use]
    pub const fn shrink(mut self) -> Self {
        self.style.width = Val::Px(0.0);
        self.style.height = Val::Px(0.0);
        self
    }
}

impl Styled for SizedBox {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for SizedBox {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for SizedBox {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self { style, children } = self;
        // Flutter's `tightFor` is partial: only an axis with a concrete
        // extent tightens the child on that axis.
        let fill_width = style.width != Val::Auto;
        let fill_height = style.height != Val::Auto;
        let marker = SizedBoxNode {
            width: sized_axis_extent(style.width),
            height: sized_axis_extent(style.height),
        };
        let root = style.spawn_node_entity(commands, parent);
        if marker.width.is_some() || marker.height.is_some() {
            commands.entity(root).insert(marker);
        }
        for child in children {
            let entity = child.spawn_into(commands, Some(root));
            force_auto_fill_after_spawn(commands, entity, fill_width, fill_height);
            // Tight-fit stamp: an explicitly sized child loses against
            // the box size (Flutter's tight child constraints); the
            // runtime pass replaces the percentage with the enforced
            // pixel extent.
            stamp_bounds_after_spawn(
                commands,
                entity,
                fill_width.then_some(Val::Percent(100.0)),
                fill_width.then_some(Val::Percent(100.0)),
                fill_height.then_some(Val::Percent(100.0)),
                fill_height.then_some(Val::Percent(100.0)),
            );
        }
        root
    }
}

impl std::fmt::Debug for SizedBox {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SizedBox")
            .field("style", &self.style)
            .finish_non_exhaustive()
    }
}

/// Captures one concrete [`SizedBox`] axis extent for its runtime
/// marker; `auto` axes pass through (`None`).
const fn sized_axis_extent(value: Val) -> Option<SizedBoxAxisExtent> {
    match value {
        Val::Px(px) if px.is_finite() => Some(SizedBoxAxisExtent::Px(px.max(0.0))),
        Val::Percent(percent) if percent.is_finite() => {
            Some(SizedBoxAxisExtent::Percent(percent.max(0.0)))
        }
        Val::Auto => None,
        _ => Some(SizedBoxAxisExtent::Other),
    }
}

/// Whether one authored min/max bound deviates from the default
/// interval (`min = 0`, `max = ∞`): any non-`auto` bound except a zero
/// minimum does.
const fn bound_deviates(value: Val, is_min: bool) -> bool {
    match value {
        Val::Auto => false,
        Val::Px(px) => !is_min || px != 0.0,
        Val::Percent(percent) => !is_min || percent != 0.0,
        _ => true,
    }
}

/// Extracts the authored pixel bound for a [`ConstrainedBoxNode`]
/// marker: finite pixels directly, tight-at-infinity (`100%` minima
/// from `BoxConstraints::expand`, or an infinite pixel bound) as
/// [`f32::INFINITY`]; percentages below `100%` and viewport/font units
/// have no pixel price here and stay spawn-only (`None`).
const fn authored_bound(value: Val) -> Option<f32> {
    match value {
        Val::Px(px) if px.is_finite() => Some(px.max(0.0)),
        Val::Px(_) => Some(f32::INFINITY),
        Val::Percent(percent) if percent.is_finite() && percent >= 100.0 => Some(f32::INFINITY),
        _ => None,
    }
}

/// Stamps the given `min_*`/`max_*` bounds (`Some` entries only) onto a
/// just-spawned child root, mirroring the tight child constraints
/// Flutter hands to single-child render objects. Only relatively
/// positioned roots are stamped: an absolute root keeps the sizing its
/// widget chose. No entity is inserted, so the hierarchy stays exactly
/// as spawned.
fn stamp_bounds_after_spawn(
    commands: &mut Commands,
    entity: Entity,
    min_width: Option<Val>,
    max_width: Option<Val>,
    min_height: Option<Val>,
    max_height: Option<Val>,
) {
    if min_width.is_none() && max_width.is_none() && min_height.is_none() && max_height.is_none() {
        return;
    }
    commands
        .entity(entity)
        .entry::<bevy::ui::Node>()
        .and_modify(move |mut node| {
            if node.position_type != PositionType::Relative {
                return;
            }
            if let Some(value) = min_width {
                node.min_width = value;
            }
            if let Some(value) = max_width {
                node.max_width = value;
            }
            if let Some(value) = min_height {
                node.min_height = value;
            }
            if let Some(value) = max_height {
                node.max_height = value;
            }
        });
}

/// Imposes additional constraints on its child, equivalent to Flutter's
/// `ConstrainedBox`.
///
/// Flutter lays the child out with the enforced constraints
/// (`rendering/proxy_box.dart` › `RenderConstrainedBox.performLayout`):
/// the additional constraints are clamped into the incoming interval
/// (`rendering/box.dart` › `enforce`, every bound). Bevy has no
/// incoming-constraint value at spawn time, so this version inserts an
/// inner pass-through node whenever any authored bound deviates from
/// the default interval — carrying the authored bounds verbatim — and
/// records the full authored interval in a [`ConstrainedBoxNode`]
/// marker on the inner node. At spawn, each deviating bound is also
/// stamped onto the child root. `sync_sizing_boxes_system` then writes
/// the enforced interval in pixels onto the outer root, the inner
/// node, and the child roots one frame later (see the marker docs);
/// an indefinite parent keeps the authored finite bounds. Outer and
/// inner nodes are marked pass-through for flex-parent qualification
/// (WP-24-2/C-L01): an `Expanded` below this box qualifies against the
/// flex container *above* the box, not against these nodes' default
/// `Row` direction.
pub struct ConstrainedBox {
    style: UiStyle,
    children: Vec<AnyUiElement>,
}

impl ConstrainedBox {
    /// Creates a box that imposes `constraints` on its children.
    ///
    /// The constraints are normalized first (maxima rise to at least the
    /// minima), matching Flutter's `normalize` for hand-built literals.
    #[must_use]
    pub fn new(constraints: BoxConstraints) -> Self {
        let mut style = UiStyle::default();
        constraints.apply_to(&mut style);
        Self {
            style,
            children: Vec::new(),
        }
    }
}

impl Default for ConstrainedBox {
    fn default() -> Self {
        Self::new(BoxConstraints::default())
    }
}

impl Styled for ConstrainedBox {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for ConstrainedBox {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for ConstrainedBox {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self { style, children } = self;
        // An inner pass-through node appears as soon as any authored
        // bound deviates from the default interval (`0..∞`) — tight
        // finite pixels, loose maxima/minima, percentages, and the
        // tight-at-infinity `expand` form alike.
        let dev_min_width = bound_deviates(style.min_width, true);
        let dev_max_width = bound_deviates(style.max_width, false);
        let dev_min_height = bound_deviates(style.min_height, true);
        let dev_max_height = bound_deviates(style.max_height, false);
        let deviates = dev_min_width || dev_max_width || dev_min_height || dev_max_height;
        let root = style.spawn_node_entity(commands, parent);
        // The outer root is one half of the pass-through pair (with
        // the inner node below): flex-parent qualification walks
        // through both to the real container (WP-24-2/C-L01).
        commands.entity(root).insert(PassThroughNode);
        if children.is_empty() || !deviates {
            for child in children {
                child.spawn_into(commands, Some(root));
            }
            return root;
        }
        // Inner pass-through node: it carries the authored bounds
        // verbatim (the values already applied to the outer root);
        // the runtime pass replaces the pixel bounds with the enforced
        // interval.
        let inner = UiStyle {
            min_width: style.min_width,
            max_width: style.max_width,
            min_height: style.min_height,
            max_height: style.max_height,
            ..UiStyle::default()
        }
        .spawn_node_entity(commands, Some(root));
        commands.entity(inner).insert(PassThroughNode);
        commands.entity(inner).insert(ConstrainedBoxNode {
            min_width: authored_bound(style.min_width),
            max_width: authored_bound(style.max_width),
            min_height: authored_bound(style.min_height),
            max_height: authored_bound(style.max_height),
        });
        for child in children {
            let entity = child.spawn_into(commands, Some(inner));
            // Spawn-time form of the enforced bounds: each deviating
            // authored bound lands on the child root (a tight bound
            // therefore stamps min = max); the runtime pass rewrites
            // the pixel interval against the incoming constraints.
            stamp_bounds_after_spawn(
                commands,
                entity,
                dev_min_width.then_some(style.min_width),
                dev_max_width.then_some(style.max_width),
                dev_min_height.then_some(style.min_height),
                dev_max_height.then_some(style.max_height),
            );
            // An `auto` child root on a tight axis also fills the
            // inner box statically, like the other tight fits.
            let tight_width = dev_min_width
                && dev_max_width
                && authored_bound(style.min_width) == authored_bound(style.max_width)
                && authored_bound(style.min_width).is_some();
            let tight_height = dev_min_height
                && dev_max_height
                && authored_bound(style.min_height) == authored_bound(style.max_height)
                && authored_bound(style.min_height).is_some();
            force_auto_fill_after_spawn(commands, entity, tight_width, tight_height);
        }
        root
    }
}

/// Returns the finite pixel extent of a [`Val`], for spawn-time marker
/// extraction; non-pixel or non-finite extents have no finite pixel cap.
const fn finite_px(value: Val) -> Option<f32> {
    match value {
        Val::Px(px) if px.is_finite() => Some(px.max(0.0)),
        _ => None,
    }
}

/// Limits its size only in an unbounded axis, equivalent to Flutter's
/// `LimitedBox`.
///
/// Flutter caps an axis only when the incoming constraint on it is
/// unbounded (`rendering/proxy_box.dart` › `_limitConstraints`). Bevy
/// cannot probe the incoming bounds at spawn, so the caps are applied as
/// maximum extents at spawn and recorded in a [`LimitedBoxNode`] marker;
/// `sync_sizing_boxes_system` then neutralises a cap to `auto` while the
/// parent chain is definite on that axis (a bounded parent's size wins)
/// and restores it while the axis is indefinite — including under a
/// scroll ancestor, whose axis is unbounded. One frame of lag applies,
/// like the other runtime sizing systems.
pub struct LimitedBox {
    style: UiStyle,
    children: Vec<AnyUiElement>,
}

impl LimitedBox {
    /// Creates a box with the given maximum extents in logical pixels.
    #[must_use]
    pub fn new(max_width: f32, max_height: f32) -> Self {
        Self {
            style: UiStyle {
                max_width: max_extent_val(sanitize_extent(max_width)),
                max_height: max_extent_val(sanitize_extent(max_height)),
                ..UiStyle::default()
            },
            children: Vec::new(),
        }
    }

    /// Sets the maximum width in logical pixels.
    #[must_use]
    pub const fn max_width(mut self, width: f32) -> Self {
        self.style.max_width = max_extent_val(sanitize_extent(width));
        self
    }

    /// Sets the maximum height in logical pixels.
    #[must_use]
    pub const fn max_height(mut self, height: f32) -> Self {
        self.style.max_height = max_extent_val(sanitize_extent(height));
        self
    }
}

impl Default for LimitedBox {
    fn default() -> Self {
        Self::new(f32::INFINITY, f32::INFINITY)
    }
}

impl Styled for LimitedBox {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for LimitedBox {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for LimitedBox {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self { style, children } = self;
        // The marker captures the caps as finally styled (the `max_width`/
        // `max_height` builders and any `Styled` maximum override alike);
        // the runtime system owns them from here on.
        let marker = LimitedBoxNode {
            max_width: finite_px(style.max_width),
            max_height: finite_px(style.max_height),
        };
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert(marker);
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Sizes its child to a fraction of the available space and aligns it,
/// equivalent to Flutter's `FractionallySizedBox`.
///
/// Flutter's render box gives the *child* a tight extent of
/// `factor * constraints.max` on each fractional axis and then sizes
/// itself to the child (`size = constraints.constrain(child.size)`,
/// `rendering/shifted_box.dart` ›
/// `RenderFractionallySizedOverflowBox.performLayout`): under loose
/// incoming constraints a `0.5` box in an 800-wide parent is 400 wide,
/// not 800. The model here keeps an inner fractional node at the factor
/// percentage of an `auto` outer box (which shrink-wraps it), and
/// `sync_sizing_boxes_system` sizes the inner node in pixels to
/// `factor * parent content` on definite axes one frame later (see
/// `runtime_sizing` for why the inner node, not the outer extent, is
/// written) and tightens the child onto it. An axis with a `None`
/// factor passes the incoming constraint through unchanged (inner at
/// `100%`). Factors are clamped to `>= 0.0`; a factor above `1` keeps
/// its full inner extent and overflows the outer box like Flutter
/// (the outer box is capped at the parent extent at runtime and
/// spawns with visible overflow, so the child paints past it). On an
/// indefinite axis the inner percentage of the `auto` outer resolves to
/// the child's own size, so the box shrink-wraps the child.
pub struct FractionallySizedBox {
    style: UiStyle,
    alignment: Alignment,
    width_factor: Option<f32>,
    height_factor: Option<f32>,
    children: Vec<AnyUiElement>,
}

impl FractionallySizedBox {
    /// Creates a fractionally sized box without factors.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..UiStyle::default()
            },
            alignment: Alignment::Center,
            width_factor: None,
            height_factor: None,
            children: Vec::new(),
        }
    }

    /// Creates a box that uses the same fraction on both axes.
    #[must_use]
    pub fn uniform(factor: f32) -> Self {
        Self::new().width_factor(factor).height_factor(factor)
    }

    /// Sets the width fraction.
    #[must_use]
    pub const fn width_factor(mut self, factor: f32) -> Self {
        self.width_factor = Some(non_negative_or(factor, 0.0));
        self
    }

    /// Sets the height fraction.
    #[must_use]
    pub const fn height_factor(mut self, factor: f32) -> Self {
        self.height_factor = Some(non_negative_or(factor, 0.0));
        self
    }

    /// Sets the alignment of the child within the box. A continuous
    /// [`Alignment::Custom`] is positioned fractionally through
    /// [`Alignment::along_offset`] by `sync_custom_alignment_system`;
    /// discrete alignments stay Taffy keywords.
    #[must_use]
    pub const fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self.style.align_items = alignment.align_items();
        self.style.justify_content = alignment.justify_content();
        self
    }
}

impl Default for FractionallySizedBox {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for FractionallySizedBox {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for FractionallySizedBox {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for FractionallySizedBox {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            alignment,
            width_factor,
            height_factor,
            children,
        } = self;
        let custom_alignment = matches!(alignment, Alignment::Custom { .. });
        if custom_alignment {
            style.align_items = AlignItems::Start;
            style.justify_content = JustifyContent::Start;
        }
        let fractional = width_factor.is_some() || height_factor.is_some();
        // Flutter sizes the outer box to its (fractionally tight) child,
        // so a fractional axis keeps its `auto` outer extent and
        // shrink-wraps the inner node; the runtime sizing system then
        // sizes the inner node against a definite parent (see the type
        // docs). An axis without a factor keeps its `auto` size so the
        // incoming constraint passes through (Flutter's
        // `_getInnerConstraints` only overrides the fractional axes). An
        // explicitly sized outer axis keeps the classic percentage model
        // and drops out of the runtime marker.
        let marker_width_factor = if style.width == Val::Auto {
            width_factor
        } else {
            None
        };
        let marker_height_factor = if style.height == Val::Auto {
            height_factor
        } else {
            None
        };
        let mut style = style;
        // A fractional child may overflow the outer box (factor above
        // `1`), so the outer box shows overflow unless the host chose
        // an explicit overflow style.
        if fractional && style.overflow == Overflow::DEFAULT {
            style.overflow = Overflow::visible();
        }
        let root = style.spawn_node_entity(commands, parent);
        if custom_alignment {
            commands
                .entity(root)
                .insert(CustomAlignmentNode::new(alignment));
        }
        if marker_width_factor.is_some() || marker_height_factor.is_some() {
            commands.entity(root).insert(FractionalSizedBoxNode {
                width_factor: marker_width_factor,
                height_factor: marker_height_factor,
                applied_outer_max_width: None,
                applied_outer_max_height: None,
            });
        }
        if !fractional {
            for child in children {
                child.spawn_into(commands, Some(root));
            }
            return root;
        }

        let inner = UiStyle {
            width: width_factor.map_or(Val::Percent(100.0), fraction_val),
            height: height_factor.map_or(Val::Percent(100.0), fraction_val),
            // The inner node may exceed the (runtime-capped) outer box;
            // never let the flex container shrink it back.
            flex_shrink: 0.0,
            ..UiStyle::default()
        }
        .spawn_node_entity(commands, Some(root));
        for child in children {
            let entity = child.spawn_into(commands, Some(inner));
            // Flutter hands the child *tight* constraints sized to the
            // fraction, so an intrinsically sized child still fills the
            // fractional box. Bevy only stretches the cross axis of a flex
            // container, hence the explicit `100%` on the main axis as well.
            force_auto_fill_after_spawn(commands, entity, true, true);
            // Tight-fit stamp on the fractional axes only: an explicit
            // child size loses against the fraction, while a
            // pass-through axis keeps the child's own size.
            stamp_bounds_after_spawn(
                commands,
                entity,
                width_factor.is_some().then_some(Val::Percent(100.0)),
                width_factor.is_some().then_some(Val::Percent(100.0)),
                height_factor.is_some().then_some(Val::Percent(100.0)),
                height_factor.is_some().then_some(Val::Percent(100.0)),
            );
        }
        root
    }
}

/// Constrains its children to a width-over-height ratio, equivalent to Flutter's `AspectRatio`.
///
/// The ratio is asserted finite and positive in debug (like Flutter's
/// `aspectRatio > 0` assert in `widgets/basic.dart` › `AspectRatio`) and
/// stays on Taffy's `aspect_ratio` as the spawn/fallback sizing. Flutter
/// sizes the box itself with the `_applyAspectRatio` iteration
/// (`rendering/proxy_box.dart`): the largest allowed width first (or the
/// height when the width is unbounded), then the maxima/minima in
/// order — so `AspectRatio(2.0)` with a small child in a loose 800×600
/// parent is 800×400, tight constraints return the smallest size, and
/// doubly-unbounded constraints are an error. When both box axes are
/// `auto` at spawn, an [`AspectRatioNode`] marker lets
/// `sync_sizing_boxes_system` run that iteration on the reconstructed
/// incoming interval and write pixel extents (dropping Taffy's ratio
/// while the interval prices the box, and restoring it — with the
/// pixel extents released back to `auto` — when the interval becomes
/// doubly unbounded); with an explicit axis the box keeps Taffy's
/// ratio. Either way the
/// child is laid out tight (`BoxConstraints.tight(size)` in Flutter):
/// an `auto` child root fills to `100%`, tight `min`/`max` stamps make
/// an explicit child size lose, and the runtime pass rewrites the
/// stamps in pixels.
pub struct AspectRatio {
    style: UiStyle,
    children: Vec<AnyUiElement>,
}

impl AspectRatio {
    /// Creates a ratio-constrained container.
    ///
    /// Non-finite and non-positive ratios disable the constraint (asserted
    /// in debug builds, like Flutter's `AspectRatio.aspectRatio > 0`).
    #[must_use]
    pub fn new(ratio: f32) -> Self {
        debug_assert!(
            ratio.is_finite() && ratio > 0.0,
            "AspectRatio ratio must be finite and positive, got {ratio}"
        );
        Self {
            style: UiStyle {
                aspect_ratio: sanitize_ratio(ratio),
                ..UiStyle::default()
            },
            children: Vec::new(),
        }
    }
}

impl Default for AspectRatio {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl Styled for AspectRatio {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for AspectRatio {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for AspectRatio {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self { style, children } = self;
        // The final styled ratio (builders may have retuned it);
        // invalid ratios disable the constraint entirely, as before.
        let ratio = style.aspect_ratio.and_then(sanitize_ratio);
        let owns_extents = ratio.is_some() && style.width == Val::Auto && style.height == Val::Auto;
        let root = style.spawn_node_entity(commands, parent);
        if let Some(ratio) = ratio {
            commands.entity(root).insert(AspectRatioNode {
                ratio,
                owns_extents,
                applied_width: None,
                applied_height: None,
                has_been_priced: false,
            });
        }
        for child in children {
            let entity = child.spawn_into(commands, Some(root));
            force_auto_fill_after_spawn(commands, entity, true, true);
            if ratio.is_some() {
                // Tight child stamps: an explicit child size loses
                // against the ratio box size.
                stamp_bounds_after_spawn(
                    commands,
                    entity,
                    Some(Val::Percent(100.0)),
                    Some(Val::Percent(100.0)),
                    Some(Val::Percent(100.0)),
                    Some(Val::Percent(100.0)),
                );
            }
        }
        root
    }
}
