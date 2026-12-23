//! Overflow escape hatches: `OverflowBox`, `UnconstrainedBox`,
//! `SizedOverflowBox`, and `ConstraintsTransformBox` (WP-7, WP-21-2).
//!
//! Flutter's overflow boxes separate the size a box *reports* to its
//! parent from the constraints its child is laid out with
//! (`widgets/basic.dart` › `OverflowBox`/`UnconstrainedBox`/
//! `SizedOverflowBox`/`ConstraintsTransformBox`;
//! `rendering/shifted_box.dart` › `RenderConstrainedOverflowBox`,
//! `RenderSizedOverflowBox`, `RenderConstraintsTransformBox`).
//!
//! Bevy/Taffy has no incoming constraint probe at spawn time, so each
//! widget spawns an outer node sized by the request and an inner node.
//! [`sync_escape_boxes_system`](super::sync_escape_boxes_system)
//! (WP-21-2/C-03..C-05, `runtime_escape`) prices the incoming interval
//! from the ancestor styles in `PostLayout` and writes the Flutter
//! inner constraints onto the inner node in pixels:
//!
//! - [`OverflowBox`]: every bound is `authored ?? incoming`
//!   (`rendering/shifted_box.dart:708-714`); an unset bound therefore
//!   inherits the parent bound instead of staying unbounded, so a
//!   text/flex child wraps at the parent extent. With
//!   [`OverflowBoxFit::DeferToChild`] the outer extent is clamped to
//!   `constrain(child)` (`:760`).
//! - [`SizedOverflowBox`]: the inner node receives the full incoming
//!   interval and the outer extent is `constrain(requested)` (`:1113`).
//! - [`UnconstrainedBox`] / [`ConstraintsTransformBox`]: the inner
//!   node receives the transformed interval (one axis freed for
//!   `UnconstrainedBox`, the caller's closure for
//!   `ConstraintsTransformBox`) and the outer extent is
//!   `constrain(child)` (`:929-937`).
//!
//! Both nodes paint with visible overflow (unless
//! [`UnconstrainedBox::clip`]/[`ConstraintsTransformBox::clip`] asks
//! for a hard clip) so the child can draw past the outer box.
//!
//! The runtime writes inherit the one-layout-pass lag of every
//! post-layout system: the first frame lays the child out under the
//! spawn-time bounds (authored bounds for `OverflowBox`, unbounded for
//! the others), the priced bounds land in the next pass.
//!
//! Outer and inner nodes of every escape box carry
//! [`PassThroughNode`](super::runtime_common::PassThroughNode)
//! (WP-24-2/C-L01). This gives flex-parent qualification for an
//! `Expanded`/`Flexible` below the box: it walks through the pair to
//! the real flex container above it, instead of misreading the inner
//! node's default `Row` direction as the container axis.
//!
//! **Breaking** versus the pre-WP-21-2 widgets: `UnconstrainedBox`
//! (and the new `ConstraintsTransformBox`) now spawn an inner node
//! between the root and the child, like `OverflowBox` already did
//! since WP-7, so children are no longer direct children of the
//! `UnconstrainedBox` root; migrate `ChildOf` walks one level down.
//!
//! The marker components are public and host-retunable (like the other
//! runtime markers): adding fields to them is a breaking change.

use super::align::Alignment;
use super::box_constraints::BoxConstraints;
use super::runtime_alignment::CustomAlignmentNode;
use super::runtime_common::{PassThroughNode, px_bound};
use super::runtime_escape::{
    BoxConstraintsTransformFn, ConstraintsTransformBoxNode, OverflowBoxNode, SizedOverflowBoxNode,
    UnconstrainedBoxNode,
};
use super::wrap::Axis;
use super::{max_extent_val, min_extent_val, non_negative_or, sanitize_extent};
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use bevy::ui::{AlignItems, JustifyContent, Node, Overflow, Val};
use std::sync::Arc;

/// Pins a just-spawned child root against flex shrinking, so an escape
/// hatch's child keeps its natural size instead of being squeezed into
/// the outer box (Flutter's unbounded child constraints).
fn pin_child_shrink(commands: &mut Commands, entity: Entity) {
    commands
        .entity(entity)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.flex_shrink = 0.0;
        });
}

/// Converts an authored overflow bound into a stored pixel extent:
/// finite values clamp to `>= 0.0`, infinite/NaN values clear the bound
/// (Flutter's `null` bound = fall back to the parent's extent).
const fn stored_bound(value: f32) -> Option<f32> {
    let sanitized = sanitize_extent(value);
    if sanitized.is_finite() {
        Some(sanitized)
    } else {
        None
    }
}

/// Sizing policy for an [`OverflowBox`], mirroring Flutter's `OverflowBoxFit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum OverflowBoxFit {
    /// Fill the space the parent makes available (Flutter's default).
    #[default]
    Max,
    /// Shrink-wrap to the child within the parent's constraints.
    DeferToChild,
}

/// Imposes different constraints on its child than it receives, allowing the
/// child to overflow, equivalent to Flutter's `OverflowBox`
/// (`rendering/shifted_box.dart` › `RenderConstrainedOverflowBox`).
///
/// The outer node is sized by `fit` ([`OverflowBoxFit::Max`] fills the
/// parent's content box on each `auto` axis at spawn; `DeferToChild`
/// shrink-wraps and its outer extent is clamped to
/// `constrain(child)` by the runtime pass) and paints with visible
/// overflow.
///
/// An inner node carries the child's bounds with `flex_shrink: 0`.
/// Each authored bound (see the `min_width`/`max_width`/`min_height`/
/// `max_height` setters) wins, and every *unset* bound inherits the
/// corresponding incoming parent bound at runtime
/// (`_minWidth ?? constraints.minWidth` and friends,
/// `rendering/shifted_box.dart:708-714`) instead of staying unbounded.
///
/// So `OverflowBox::new()` in a 100 px parent lays a text child out
/// 100 px wide; it does not overflow until the authored bounds (or the
/// child's own explicit size) say so. The child is laid out inside the
/// inner node, so e.g. `max_width(1000.0)` in a 100-wide parent really
/// gives the child 1000 px of room.
///
/// **Breaking** versus the pre-WP-7 widget: the bounds moved from the
/// outer node to a new inner entity, so children are no longer direct
/// children of the [`OverflowBox`] root.
pub struct OverflowBox {
    style: UiStyle,
    fit: OverflowBoxFit,
    alignment: Alignment,
    min_width: Option<f32>,
    max_width: Option<f32>,
    min_height: Option<f32>,
    max_height: Option<f32>,
    children: Vec<AnyUiElement>,
}

impl OverflowBox {
    /// Creates an overflow box with centered alignment and no overridden bounds.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                overflow: Overflow::visible(),
                ..UiStyle::default()
            },
            fit: OverflowBoxFit::Max,
            alignment: Alignment::Center,
            min_width: None,
            max_width: None,
            min_height: None,
            max_height: None,
            children: Vec::new(),
        }
    }

    /// Sets how the box is sized relative to its parent and child.
    #[must_use]
    pub const fn fit(mut self, fit: OverflowBoxFit) -> Self {
        self.fit = fit;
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

    /// Sets the minimum width given to the child in logical pixels;
    /// [`f32::INFINITY`] clears the bound (the child then inherits the
    /// parent's minimum at runtime). Stored for the inner node — see
    /// the type docs.
    #[must_use]
    pub const fn min_width(mut self, width: f32) -> Self {
        self.min_width = stored_bound(width);
        self
    }

    /// Sets the maximum width given to the child in logical pixels;
    /// [`f32::INFINITY`] clears the bound (the child then inherits the
    /// parent's maximum at runtime).
    #[must_use]
    pub const fn max_width(mut self, width: f32) -> Self {
        self.max_width = stored_bound(width);
        self
    }

    /// Sets the minimum height given to the child in logical pixels;
    /// [`f32::INFINITY`] clears the bound (the child then inherits the
    /// parent's minimum at runtime).
    #[must_use]
    pub const fn min_height(mut self, height: f32) -> Self {
        self.min_height = stored_bound(height);
        self
    }

    /// Sets the maximum height given to the child in logical pixels;
    /// [`f32::INFINITY`] clears the bound (the child then inherits the
    /// parent's maximum at runtime).
    #[must_use]
    pub const fn max_height(mut self, height: f32) -> Self {
        self.max_height = stored_bound(height);
        self
    }
}

impl Default for OverflowBox {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for OverflowBox {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for OverflowBox {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for OverflowBox {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            fit,
            alignment,
            min_width,
            max_width,
            min_height,
            max_height,
            children,
        } = self;
        let custom_alignment = matches!(alignment, Alignment::Custom { .. });
        if custom_alignment {
            style.align_items = AlignItems::Start;
            style.justify_content = JustifyContent::Start;
        }
        style.overflow = Overflow::visible();
        if fit == OverflowBoxFit::Max {
            // `OverflowBoxFit::max` sizes the box to the largest extent
            // the parent allows; percent fills express that statically.
            // An explicitly sized outer axis always wins.
            if style.width == Val::Auto {
                style.width = Val::Percent(100.0);
            }
            if style.height == Val::Auto {
                style.height = Val::Percent(100.0);
            }
        }
        let root = style.spawn_node_entity(commands, parent);
        if custom_alignment {
            commands
                .entity(root)
                .insert(CustomAlignmentNode::new(alignment));
        }
        commands.entity(root).insert(PassThroughNode);
        commands.entity(root).insert(OverflowBoxNode {
            min_width,
            max_width,
            min_height,
            max_height,
            fit,
            applied_width: None,
            applied_height: None,
        });
        // Inner node carrying the child's bounds (Flutter lays the
        // child out under the overridden constraints while the outer
        // box keeps the parent's size). Authored bounds are stamped at
        // spawn for the first frame; unset bounds stay `auto` until
        // the runtime pass fills them with the incoming parent bounds
        // (`rendering/shifted_box.dart:708-714`, WP-21-2/C-03).
        let inner = UiStyle {
            min_width: min_width.map_or(Val::Auto, min_extent_val),
            max_width: max_width.map_or(Val::Auto, max_extent_val),
            min_height: min_height.map_or(Val::Auto, min_extent_val),
            max_height: max_height.map_or(Val::Auto, max_extent_val),
            flex_shrink: 0.0,
            overflow: Overflow::visible(),
            ..UiStyle::default()
        }
        .spawn_node_entity(commands, Some(root));
        commands.entity(inner).insert(PassThroughNode);
        for child in children {
            child.spawn_into(commands, Some(inner));
        }
        root
    }
}

/// Lets its child render at its natural size (Flutter's
/// `UnconstrainedBox`, `widgets/basic.dart:3172-3233`).
///
/// The outer box shrink-wraps (`auto` + `flex_shrink: 0` + zero pixel
/// minima, which disable Taffy's min-content floor).
///
/// An inner node carries the transformed constraints: with no
/// [`constrained_axis`](Self::constrained_axis) both axes are freed
/// (`0..∞`, so the child keeps its natural size past a narrow parent).
///
/// With `Some(Axis::Horizontal)` the width axis *retains* the incoming
/// parent interval (the child wraps/clamps at the parent width) while
/// the height is freed, and vice versa. These are Flutter's
/// `_axisToTransform` (`widthUnconstrained`/`heightUnconstrained`
/// presets, `widgets/basic.dart:3004-3023`, `:3218-3233`), priced by
/// the runtime pass instead of the former spawn-time `100%` fill.
///
/// The outer extent is clamped to `constrain(child)` per axis
/// (`rendering/shifted_box.dart:929-937`), so the box reports at most
/// the parent extent on a freed axis while the child overflows
/// visibly.
///
/// Overflow paints visibly unless [`clip`](Self::clip) asks for a hard
/// clip (Flutter's `Clip.none` default / `hardEdge`).
///
/// **Breaking** versus the pre-WP-21-2 widget: children now spawn
/// under a new inner node (see the module docs), and `constrained_axis`
/// no longer stamps a `100%` outer extent at spawn.
pub struct UnconstrainedBox {
    style: UiStyle,
    constrained_axis: Option<Axis>,
    alignment: Alignment,
    clip: bool,
    children: Vec<AnyUiElement>,
}

impl UnconstrainedBox {
    /// Creates an unconstrained box with centered alignment.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.0,
                min_width: Val::Px(0.0),
                min_height: Val::Px(0.0),
                overflow: Overflow::visible(),
                ..UiStyle::default()
            },
            constrained_axis: None,
            alignment: Alignment::Center,
            clip: false,
            children: Vec::new(),
        }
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

    /// Retains the parent constraint on `axis` (`Some(Axis::Horizontal)`
    /// keeps the width interval constrained and leaves the height
    /// unconstrained, and vice versa), mirroring Flutter's
    /// `UnconstrainedBox.constrainedAxis` (`widgets/basic.dart:3218`).
    ///
    /// Applied by the runtime pass to the inner node — see the type
    /// docs.
    #[must_use]
    pub const fn constrained_axis(mut self, axis: Option<Axis>) -> Self {
        self.constrained_axis = axis;
        self
    }

    /// Enables or disables clipping of the overflowing child to the
    /// outer box bounds, mirroring `UnconstrainedBox.clipBehavior`
    /// (`Clip.hardEdge` when `true`, Flutter's default `Clip.none`
    /// when `false`). Bevy has no antialiased clip mode here, so
    /// `true` is a hard clip.
    #[must_use]
    pub const fn clip(mut self, clip: bool) -> Self {
        self.clip = clip;
        self
    }
}

impl Default for UnconstrainedBox {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for UnconstrainedBox {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for UnconstrainedBox {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for UnconstrainedBox {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            constrained_axis,
            alignment,
            clip,
            children,
        } = self;
        let custom_alignment = matches!(alignment, Alignment::Custom { .. });
        if custom_alignment {
            style.align_items = AlignItems::Start;
            style.justify_content = JustifyContent::Start;
        }
        style.overflow = if clip {
            Overflow::clip()
        } else {
            Overflow::visible()
        };
        style.flex_shrink = 0.0;
        if style.min_width == Val::Auto {
            style.min_width = Val::Px(0.0);
        }
        if style.min_height == Val::Auto {
            style.min_height = Val::Px(0.0);
        }
        let root = style.spawn_node_entity(commands, parent);
        if custom_alignment {
            commands
                .entity(root)
                .insert(CustomAlignmentNode::new(alignment));
        }
        commands.entity(root).insert(PassThroughNode);
        commands.entity(root).insert(UnconstrainedBoxNode {
            constrained_axis,
            applied_width: None,
            applied_height: None,
        });
        // Inner node carrying the transformed constraints (the runtime
        // pass writes the retained axis's incoming interval here and
        // frees the other axis, WP-21-2/C-05); at spawn it is
        // unbounded, matching the freed axes.
        let inner = UiStyle {
            flex_shrink: 0.0,
            overflow: Overflow::visible(),
            ..UiStyle::default()
        }
        .spawn_node_entity(commands, Some(root));
        commands.entity(inner).insert(PassThroughNode);
        for child in children {
            let entity = child.spawn_into(commands, Some(inner));
            pin_child_shrink(commands, entity);
        }
        root
    }
}

/// A fixed-size widget that lets its child overflow it (Flutter's
/// `SizedOverflowBox`, `rendering/shifted_box.dart` ›
/// `RenderSizedOverflowBox`).
///
/// The outer node attempts the requested pixel size: the runtime pass
/// rewrites it to `constraints.constrain(requestedSize)` each frame it
/// owns the extent (`:1113-1116`), so an 800 px box in a 100 px parent
/// reports 100 px (and grows back to 800 px when the parent does),
/// while an explicit host extent retune after spawn always wins.
///
/// The inner node receives the *full incoming* parent interval (not
/// the requested size), so the child wraps at the parent extent, is
/// laid out beyond the requested bounds with flex shrinking pinned,
/// and paints with visible overflow past the requested box.
pub struct SizedOverflowBox {
    style: UiStyle,
    alignment: Alignment,
    children: Vec<AnyUiElement>,
}

impl SizedOverflowBox {
    /// Creates a box of the given logical size (negative and non-finite
    /// extents sanitize to `0.0`).
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        Self::from_size(Vec2::new(width, height))
    }

    /// Creates a box of the given logical `size`.
    #[must_use]
    pub fn from_size(size: Vec2) -> Self {
        Self {
            style: UiStyle {
                width: Val::Px(non_negative_or(size.x, 0.0)),
                height: Val::Px(non_negative_or(size.y, 0.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.0,
                overflow: Overflow::visible(),
                ..UiStyle::default()
            },
            alignment: Alignment::Center,
            children: Vec::new(),
        }
    }

    /// Sets the alignment of the (overflowing) child within the box.
    /// A continuous [`Alignment::Custom`] is positioned fractionally
    /// through [`Alignment::along_offset`] by
    /// `sync_custom_alignment_system`; discrete alignments stay Taffy
    /// keywords.
    #[must_use]
    pub const fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self.style.align_items = alignment.align_items();
        self.style.justify_content = alignment.justify_content();
        self
    }
}

impl Styled for SizedOverflowBox {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for SizedOverflowBox {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for SizedOverflowBox {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            alignment,
            children,
        } = self;
        let custom_alignment = matches!(alignment, Alignment::Custom { .. });
        if custom_alignment {
            style.align_items = AlignItems::Start;
            style.justify_content = JustifyContent::Start;
        }
        // The requested size is the spawn pixel extent (Flutter's
        // `requestedSize`); a non-pixel extent retuned through
        // `Styled` keeps the classic static behaviour on that axis.
        let requested_width = px_bound(style.width);
        let requested_height = px_bound(style.height);
        let root = style.spawn_node_entity(commands, parent);
        if custom_alignment {
            commands
                .entity(root)
                .insert(CustomAlignmentNode::new(alignment));
        }
        commands.entity(root).insert(PassThroughNode);
        commands.entity(root).insert(SizedOverflowBoxNode {
            requested_width,
            requested_height,
            applied_width: None,
            applied_height: None,
        });
        let inner = UiStyle {
            flex_shrink: 0.0,
            overflow: Overflow::visible(),
            ..UiStyle::default()
        }
        .spawn_node_entity(commands, Some(root));
        commands.entity(inner).insert(PassThroughNode);
        for child in children {
            let entity = child.spawn_into(commands, Some(inner));
            pin_child_shrink(commands, entity);
        }
        root
    }
}

/// Applies an arbitrary transform to the constraints it passes to its
/// child (Flutter's `ConstraintsTransformBox`,
/// `widgets/basic.dart:2972-3170`), the generalisation behind
/// [`UnconstrainedBox`].
///
/// The child is laid out under `transform(incoming)` on an inner node;
/// the runtime pass prices the incoming interval ([`BoxConstraints`]
/// from the ancestor styles) and writes the transformed ends onto the
/// inner node in pixels, then clamps the outer extent to
/// `constrain(child)` (`rendering/shifted_box.dart:929-937`).
///
/// Preset constructors mirror Flutter's static transforms
/// (`widgets/basic.dart:2996-3053`):
///
/// - [`unmodified`](Self::unmodified)
/// - [`unconstrained`](Self::unconstrained)
/// - [`width_unconstrained`](Self::width_unconstrained)
/// - [`height_unconstrained`](Self::height_unconstrained)
/// - [`max_width_unconstrained`](Self::max_width_unconstrained)
/// - [`max_height_unconstrained`](Self::max_height_unconstrained)
/// - [`max_unconstrained`](Self::max_unconstrained)
///
/// [`new`](Self::new) takes a custom closure.
///
/// Overflow paints visibly unless [`clip`](Self::clip) asks for a hard
/// clip (Flutter's default `Clip.none`; the debug overflow indicator
/// has no `bevy_ui` equivalent and is not drawn).
///
/// The transform must return normalized constraints (Flutter asserts
/// `isNormalized`); the pass normalizes the result defensively.
pub struct ConstraintsTransformBox {
    style: UiStyle,
    transform: BoxConstraintsTransformFn,
    alignment: Alignment,
    clip: bool,
    children: Vec<AnyUiElement>,
}

impl ConstraintsTransformBox {
    /// Creates a box laying its child out under
    /// `transform(incoming)`, mirroring Flutter's required
    /// `constraintsTransform` argument.
    #[must_use]
    pub fn new(
        transform: impl Fn(BoxConstraints) -> BoxConstraints + Send + Sync + 'static,
    ) -> Self {
        Self::with_transform(Arc::new(transform))
    }

    /// Creates a box with the identity transform (Flutter's
    /// `ConstraintsTransformBox.unmodified`): the child receives the
    /// incoming constraints unchanged.
    #[must_use]
    pub fn unmodified() -> Self {
        Self::with_transform(Arc::new(transform_unmodified))
    }

    /// Creates a box freeing both axes (Flutter's
    /// `ConstraintsTransformBox.unconstrained`): the child renders at
    /// its natural size, like an [`UnconstrainedBox`] without a
    /// constrained axis.
    #[must_use]
    pub fn unconstrained() -> Self {
        Self::with_transform(Arc::new(transform_unconstrained))
    }

    /// Creates a box removing the width constraints (Flutter's
    /// `widthUnconstrained`, `widgets/basic.dart:3012`): the height
    /// interval is retained.
    #[must_use]
    pub fn width_unconstrained() -> Self {
        Self::with_transform(Arc::new(transform_width_unconstrained))
    }

    /// Creates a box removing the height constraints (Flutter's
    /// `heightUnconstrained`, `widgets/basic.dart:3021`): the width
    /// interval is retained.
    #[must_use]
    pub fn height_unconstrained() -> Self {
        Self::with_transform(Arc::new(transform_height_unconstrained))
    }

    /// Creates a box removing only the maximum width (Flutter's
    /// `maxWidthUnconstrained`, `widgets/basic.dart:3039`): the child
    /// keeps its natural width or the incoming minimum, whichever is
    /// larger.
    #[must_use]
    pub fn max_width_unconstrained() -> Self {
        Self::with_transform(Arc::new(transform_max_width_unconstrained))
    }

    /// Creates a box removing only the maximum height (Flutter's
    /// `maxHeightUnconstrained`, `widgets/basic.dart:3046`).
    #[must_use]
    pub fn max_height_unconstrained() -> Self {
        Self::with_transform(Arc::new(transform_max_height_unconstrained))
    }

    /// Creates a box removing both maxima (Flutter's
    /// `maxUnconstrained`, `widgets/basic.dart:3053`).
    #[must_use]
    pub fn max_unconstrained() -> Self {
        Self::with_transform(Arc::new(transform_max_unconstrained))
    }

    /// Builds a box around `transform` with centered alignment, no
    /// clipping, and the shared shrink-wrapping style.
    fn with_transform(transform: BoxConstraintsTransformFn) -> Self {
        Self {
            style: UiStyle {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.0,
                min_width: Val::Px(0.0),
                min_height: Val::Px(0.0),
                overflow: Overflow::visible(),
                ..UiStyle::default()
            },
            transform,
            alignment: Alignment::Center,
            clip: false,
            children: Vec::new(),
        }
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

    /// Enables or disables clipping of the overflowing child to the
    /// outer box bounds, mirroring `ConstraintsTransformBox.clipBehavior`
    /// (`Clip.hardEdge` when `true`, Flutter's default `Clip.none`
    /// when `false`).
    #[must_use]
    pub const fn clip(mut self, clip: bool) -> Self {
        self.clip = clip;
        self
    }
}

impl Styled for ConstraintsTransformBox {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for ConstraintsTransformBox {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for ConstraintsTransformBox {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            transform,
            alignment,
            clip,
            children,
        } = self;
        let custom_alignment = matches!(alignment, Alignment::Custom { .. });
        if custom_alignment {
            style.align_items = AlignItems::Start;
            style.justify_content = JustifyContent::Start;
        }
        style.overflow = if clip {
            Overflow::clip()
        } else {
            Overflow::visible()
        };
        style.flex_shrink = 0.0;
        if style.min_width == Val::Auto {
            style.min_width = Val::Px(0.0);
        }
        if style.min_height == Val::Auto {
            style.min_height = Val::Px(0.0);
        }
        let root = style.spawn_node_entity(commands, parent);
        if custom_alignment {
            commands
                .entity(root)
                .insert(CustomAlignmentNode::new(alignment));
        }
        commands.entity(root).insert(PassThroughNode);
        commands.entity(root).insert(ConstraintsTransformBoxNode {
            transform,
            applied_width: None,
            applied_height: None,
        });
        let inner = UiStyle {
            flex_shrink: 0.0,
            overflow: Overflow::visible(),
            ..UiStyle::default()
        }
        .spawn_node_entity(commands, Some(root));
        commands.entity(inner).insert(PassThroughNode);
        for child in children {
            let entity = child.spawn_into(commands, Some(inner));
            pin_child_shrink(commands, entity);
        }
        root
    }
}

/// Flutter's `ConstraintsTransformBox.unmodified`
/// (`widgets/basic.dart:2996`): the identity transform.
const fn transform_unmodified(constraints: BoxConstraints) -> BoxConstraints {
    constraints.normalize()
}

/// Flutter's `ConstraintsTransformBox.unconstrained`
/// (`widgets/basic.dart:3004`): no constraints on either dimension.
const fn transform_unconstrained(_constraints: BoxConstraints) -> BoxConstraints {
    BoxConstraints::new(0.0, f32::INFINITY, 0.0, f32::INFINITY)
}

/// Flutter's `ConstraintsTransformBox.widthUnconstrained`
/// (`widgets/basic.dart:3012`): only the height bounds remain.
const fn transform_width_unconstrained(constraints: BoxConstraints) -> BoxConstraints {
    constraints.height_constraints()
}

/// Flutter's `ConstraintsTransformBox.heightUnconstrained`
/// (`widgets/basic.dart:3021`): only the width bounds remain.
const fn transform_height_unconstrained(constraints: BoxConstraints) -> BoxConstraints {
    constraints.width_constraints()
}

/// Flutter's `ConstraintsTransformBox.maxWidthUnconstrained`
/// (`widgets/basic.dart:3039`): the maximum width is removed.
const fn transform_max_width_unconstrained(constraints: BoxConstraints) -> BoxConstraints {
    constraints.copy_with(None, Some(f32::INFINITY), None, None)
}

/// Flutter's `ConstraintsTransformBox.maxHeightUnconstrained`
/// (`widgets/basic.dart:3046`): the maximum height is removed.
const fn transform_max_height_unconstrained(constraints: BoxConstraints) -> BoxConstraints {
    constraints.copy_with(None, None, None, Some(f32::INFINITY))
}

/// Flutter's `ConstraintsTransformBox.maxUnconstrained`
/// (`widgets/basic.dart:3053`): both maxima are removed.
const fn transform_max_unconstrained(constraints: BoxConstraints) -> BoxConstraints {
    constraints.copy_with(None, Some(f32::INFINITY), None, Some(f32::INFINITY))
}
