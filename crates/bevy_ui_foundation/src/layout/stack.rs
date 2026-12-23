//! `Stack`, `Positioned`, and `IndexedStack`.

use super::align::{Alignment, AlignmentDirectional};
use super::flex::{StackFit, TextDirection};
use super::runtime_direction::{PositionedDirectionNode, StackAlignmentNode};
use super::runtime_stack::{StackChildNode, StackNode};
use super::visibility::FocusExcluded;
use super::{non_negative_or, stack_alignment_styles};
use crate::core::{
    AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle, resolve_spawn_direction,
};
use crate::display::{EffectiveOpacity, UiOpacity};
use bevy::camera::visibility::Visibility;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::math::Rect;
use bevy::picking::Pickable;
use bevy::ui::{AlignSelf, Node, PositionType, Val};
use bevy_a11y::AccessibilityNode;

/// Relative stacking container, equivalent to Flutter's `Stack`.
///
/// The stack establishes a positioning context for its children. Every direct
/// child is laid out absolutely; children without explicit edge insets are
/// placed by the stack's alignment (Flutter's `Stack.alignment`, default
/// [`AlignmentDirectional::TopStart`]), while a [`Positioned`] keeps its own
/// edge offsets.
///
/// Use [`Self::fit`] to stretch non-positioned children to the stack size.
///
/// Flutter sizes a stack to its largest non-positioned child, or to the
/// biggest size its parent allows when it has only positioned children
/// (`rendering/stack.dart` › `_computeSize`). Bevy's layout engine does not
/// measure absolutely positioned children for an `auto` parent, so that
/// sizing is reconstructed one frame later by `sync_stack_runtime_system`
/// (registered by [`UiFoundationPlugin`](crate::UiFoundationPlugin)) from
/// the children's laid-out sizes.
///
/// An `auto` axis becomes the largest non-positioned child's extent plus this
/// stack's padding/border, or the parent's content extent when there are no
/// such children and the parent chain is definite. The target is floored by
/// the stack's own `min_*` bounds and clamped to a definite incoming maximum
/// (Flutter's `constraints.constrain` on the computed size, `stack.dart:651`).
///
/// Passthrough children fill a definite-sized stack (its own pixel size
/// included) to `100%` per definite axis. An explicit size via
/// [`Styled::size_px`]/[`Styled::size_full`] always wins and is never
/// rewritten.
pub struct Stack {
    style: UiStyle,
    fit: StackFit,
    alignment: StackAlignment,
    text_direction: Option<TextDirection>,
    children: Vec<AnyUiElement>,
}

/// How a [`Stack`] positions children without explicit edge insets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum StackAlignment {
    /// Resolved against the stack's [`TextDirection`] (Flutter's default).
    Directional(AlignmentDirectional),
    /// A physical alignment independent of text direction.
    Physical(Alignment),
}

impl Default for StackAlignment {
    fn default() -> Self {
        Self::Directional(AlignmentDirectional::TopStart)
    }
}

impl Stack {
    /// Creates an empty relative stacking container.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle {
                overflow: bevy::ui::Overflow::clip(),
                ..UiStyle::default()
            },
            fit: StackFit::Loose,
            alignment: StackAlignment::default(),
            text_direction: None,
            children: Vec::new(),
        }
    }

    /// Sets how non-positioned children are sized.
    #[must_use]
    pub const fn fit(mut self, fit: StackFit) -> Self {
        self.fit = fit;
        self
    }

    /// Sets a physical alignment for children without explicit edge insets.
    ///
    /// Flutter's `Stack.alignment` defaults to
    /// `AlignmentDirectional.topStart`; use [`Self::alignment_directional`] to
    /// keep start/end direction-aware.
    #[must_use]
    pub const fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = StackAlignment::Physical(alignment);
        self
    }

    /// Sets a direction-aware alignment for children without explicit edge
    /// insets, mirroring `AlignmentDirectional` (Flutter's default is
    /// [`AlignmentDirectional::TopStart`]).
    #[must_use]
    pub const fn alignment_directional(mut self, alignment: AlignmentDirectional) -> Self {
        self.alignment = StackAlignment::Directional(alignment);
        self
    }

    /// Sets the text direction used to resolve directional alignment. An
    /// explicit direction wins over an ambient
    /// [`Directionality`](super::Directionality); without either the spawn
    /// resolves the ambient direction, then LTR.
    #[must_use]
    pub const fn text_direction(mut self, direction: TextDirection) -> Self {
        self.text_direction = Some(direction);
        self
    }

    /// Enables or disables clipping of overflowing children.
    ///
    /// Flutter's `Stack` clips by default (`Clip.hardEdge`).
    #[must_use]
    pub const fn clip(mut self, clip: bool) -> Self {
        self.style.overflow = if clip {
            bevy::ui::Overflow::clip()
        } else {
            bevy::ui::Overflow::DEFAULT
        };
        self
    }
}

impl Default for Stack {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Stack {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Stack {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Stack {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            fit,
            alignment,
            text_direction,
            children,
        } = self;
        let spawn_direction = resolve_spawn_direction(text_direction);
        let resolved = match alignment {
            StackAlignment::Directional(alignment) => alignment.resolve(spawn_direction),
            StackAlignment::Physical(alignment) => alignment,
        };
        // Taffy positions absolutely positioned children with auto insets from
        // the container's main/cross-axis alignment, which is exactly how
        // Flutter's `RenderStack` aligns non-positioned children. A
        // continuous custom alignment resets to start/start: its exact
        // offsets come from `sync_custom_alignment_system`.
        let (justify, align) = stack_alignment_styles(resolved);
        style.justify_content = justify;
        style.align_items = align;
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert((
            StackNode {
                fit,
                indexed: false,
                index: None,
            },
            StackAlignmentNode::new(alignment, text_direction, spawn_direction, resolved),
        ));
        for child in children {
            let child_entity = child.spawn_into(commands, Some(root));
            commands.entity(child_entity).insert(StackChildNode {
                positioned: false,
                selected: true,
            });
            commands
                .entity(child_entity)
                .entry::<Node>()
                .and_modify(move |mut node| {
                    if node.position_type == PositionType::Relative {
                        node.position_type = PositionType::Absolute;
                        if fit == StackFit::Expand {
                            node.width = Val::Percent(100.0);
                            node.height = Val::Percent(100.0);
                        }
                    }
                    // The stack's alignment owns children without explicit
                    // insets; a child's own align-self must not override it.
                    node.align_self = AlignSelf::Auto;
                });
        }
        root
    }
}

/// Marker for positioned stack parent data.
///
/// Inserted by [`Positioned`] spawn only when the child is positioned in
/// Flutter's sense (`StackParentData.isPositioned`,
/// `rendering/stack.dart:242`): at least one edge inset or an explicit
/// size remained after start/end resolution and the both-edges
/// precedence below.
///
/// Positioned children do not contribute to the stack's runtime-measured
/// size; a naked `Positioned::new()` (no insets, no size) is an ordinary
/// Stack-aligned child and does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct PositionedNode;

/// Absolutely positioned child container, equivalent to Flutter's `Positioned`.
///
/// Offsets are optional and default to [`Val::Auto`]; call [`Self::fill`] to pin
/// all four edges and stretch the child to the size of its containing stack.
/// [`Self::start`]/[`Self::end`] mirror `PositionedDirectional` and resolve
/// against [`Self::text_direction`] when the element is spawned.
///
/// Per axis, at most two of the leading edge, trailing edge, and explicit
/// size should be set — Flutter asserts this (`widgets/basic.dart` ›
/// `Positioned`, mirrored by a debug assert at spawn).
///
/// When both edges are set anyway, the edges win and the explicit
/// width/height is discarded at spawn, matching Flutter's
/// `positionedChildConstraints` (`rendering/stack.dart:254`, where both
/// edges derive the tight size and `width`/`height` are ignored); with only
/// one edge set, the explicit size is respected.
///
/// The precedence runs exactly once at spawn, after start/end resolution,
/// so `start`/`end` and `left`/`right`/`top`/`bottom` follow the same rule.
/// An explicit size may be given through [`Self::width`]/[`Self::height`]
/// or the `Styled` size setters (`w_px`, `size_px`, …); both paths feed the
/// same spawn-time rule, with the later call winning when both are used.
///
/// Classification (WP-8/C17): a child is *positioned* only when, after
/// that resolution, at least one inset or an explicit width/height is
/// set — Flutter's `isPositioned` is exactly "any of
/// top/right/bottom/left/width/height non-null" (`stack.dart:242`).
///
/// A naked `Positioned::new()` therefore contributes to its stack's size
/// like any other non-positioned child, and an explicit size alone
/// (no insets) already makes it positioned.
pub struct Positioned {
    style: UiStyle,
    start: Val,
    end: Val,
    width: Option<Val>,
    height: Option<Val>,
    text_direction: Option<TextDirection>,
    children: Vec<AnyUiElement>,
}

impl Positioned {
    /// Creates an absolutely positioned container without explicit edge offsets.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle {
                position_type: PositionType::Absolute,
                ..UiStyle::default()
            },
            start: Val::Auto,
            end: Val::Auto,
            width: None,
            height: None,
            text_direction: None,
            children: Vec::new(),
        }
    }

    /// Creates a positioned container from a rectangle, mirroring Flutter's
    /// `Positioned.fromRect`: the rect's left/top become the leading/top
    /// insets and its size becomes the explicit width/height in pixels
    /// (right/bottom stay unset). Negative sizes clamp to `0.0`.
    #[must_use]
    pub fn from_rect(rect: Rect) -> Self {
        Self::new()
            .left(Val::Px(rect.min.x))
            .top(Val::Px(rect.min.y))
            .width(Val::Px(non_negative_or(rect.width(), 0.0)))
            .height(Val::Px(non_negative_or(rect.height(), 0.0)))
    }

    /// Sets the leading offset, mirroring `PositionedDirectional.start`.
    ///
    /// The inset is written to `left` in LTR and `right` in RTL.
    #[must_use]
    pub const fn start(mut self, start: Val) -> Self {
        self.start = start;
        self
    }

    /// Sets the trailing offset, mirroring `PositionedDirectional.end`.
    ///
    /// The inset is written to `right` in LTR and `left` in RTL.
    #[must_use]
    pub const fn end(mut self, end: Val) -> Self {
        self.end = end;
        self
    }

    /// Sets the text direction used to resolve [`Self::start`]/[`Self::end`].
    /// An explicit direction wins over an ambient
    /// [`Directionality`](super::Directionality); without either the spawn
    /// resolves the ambient direction, then LTR.
    #[must_use]
    pub const fn text_direction(mut self, direction: TextDirection) -> Self {
        self.text_direction = Some(direction);
        self
    }

    /// Sets the explicit width, mirroring `Positioned.width`.
    ///
    /// Discarded at spawn when both horizontal edges are set (see the type
    /// docs). `Val::Auto` counts as unset.
    #[must_use]
    #[allow(
        clippy::same_name_method,
        reason = "const inherent setter shadows the non-const Styled default so Positioned can be built in const contexts (same pattern as SizedBox)"
    )]
    pub const fn width(mut self, width: Val) -> Self {
        self.width = Some(width);
        self.style.width = width;
        self
    }

    /// Sets the explicit height, mirroring `Positioned.height`.
    ///
    /// Discarded at spawn when both vertical edges are set (see the type
    /// docs). `Val::Auto` counts as unset.
    #[must_use]
    #[allow(
        clippy::same_name_method,
        reason = "const inherent setter shadows the non-const Styled default so Positioned can be built in const contexts (same pattern as SizedBox)"
    )]
    pub const fn height(mut self, height: Val) -> Self {
        self.height = Some(height);
        self.style.height = height;
        self
    }

    /// Sets the top offset.
    #[must_use]
    pub const fn top(mut self, top: Val) -> Self {
        self.style.top = top;
        self
    }

    /// Sets the right offset.
    #[must_use]
    pub const fn right(mut self, right: Val) -> Self {
        self.style.right = right;
        self
    }

    /// Sets the bottom offset.
    #[must_use]
    pub const fn bottom(mut self, bottom: Val) -> Self {
        self.style.bottom = bottom;
        self
    }

    /// Sets the left offset.
    #[must_use]
    pub const fn left(mut self, left: Val) -> Self {
        self.style.left = left;
        self
    }

    /// Pins all four edges to zero so the child fills its containing stack.
    #[must_use]
    pub const fn fill(mut self) -> Self {
        self.style.top = Val::Px(0.0);
        self.style.right = Val::Px(0.0);
        self.style.bottom = Val::Px(0.0);
        self.style.left = Val::Px(0.0);
        self
    }
}

impl Default for Positioned {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Positioned {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Positioned {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Positioned {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            start,
            end,
            width,
            height,
            text_direction,
            children,
        } = self;
        let base_left = style.left;
        let base_right = style.right;
        let spawn_direction = resolve_spawn_direction(text_direction);
        let rtl = spawn_direction == TextDirection::Rtl;
        if start != Val::Auto {
            if rtl {
                style.right = start;
            } else {
                style.left = start;
            }
        }
        if end != Val::Auto {
            if rtl {
                style.left = end;
            } else {
                style.right = end;
            }
        }
        // Centralized per-axis precedence (see the type docs): resolve the
        // explicit size from whichever setter path the caller used — the
        // inherent field and the mirrored style extent agree unless a
        // `Styled` size setter ran last, in which case the style wins, so
        // the style extent is consulted first — then apply Flutter's rule
        // exactly once: both edges set discards the explicit size.
        let explicit_width = (style.width != Val::Auto)
            .then_some(style.width)
            .or_else(|| width.filter(|value| *value != Val::Auto));
        let explicit_height = (style.height != Val::Auto)
            .then_some(style.height)
            .or_else(|| height.filter(|value| *value != Val::Auto));
        let has_left = style.left != Val::Auto;
        let has_right = style.right != Val::Auto;
        let has_top = style.top != Val::Auto;
        let has_bottom = style.bottom != Val::Auto;
        debug_assert!(
            !(has_left && has_right && explicit_width.is_some()),
            "Positioned sets at most two of left/right/width \
             (Flutter asserts left == null || right == null || width == null)"
        );
        debug_assert!(
            !(has_top && has_bottom && explicit_height.is_some()),
            "Positioned sets at most two of top/bottom/height \
             (Flutter asserts top == null || bottom == null || height == null)"
        );
        if has_left && has_right {
            style.width = Val::Auto;
        } else if let Some(width) = explicit_width {
            style.width = width;
        }
        if has_top && has_bottom {
            style.height = Val::Auto;
        } else if let Some(height) = explicit_height {
            style.height = height;
        }
        // WP-8/C17: positioned only when an inset or a surviving
        // explicit size remains (`stack.dart:242`) — a naked
        // `Positioned::new()` is measured as a non-positioned child.
        let is_positioned = has_left
            || has_right
            || has_top
            || has_bottom
            || style.width != Val::Auto
            || style.height != Val::Auto;
        let root = style.spawn_node_entity(commands, parent);
        if is_positioned {
            commands.entity(root).insert(PositionedNode);
        }
        if start != Val::Auto || end != Val::Auto {
            commands.entity(root).insert(PositionedDirectionNode::new(
                text_direction,
                spawn_direction,
                start,
                end,
                base_left,
                base_right,
            ));
        }
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// A stack that shows a single child from a list, equivalent to Flutter's
/// `IndexedStack`.
///
/// Non-selected children stay alive and *laid out* in the entity tree --
/// Flutter's `RenderIndexedStack` measures every child even though only
/// the selected one paints (`rendering/stack.dart:765`) -- but are hidden
/// from painting, picking, and assistive technology.
///
/// A non-selected child root gets [`Visibility::Hidden`], zero
/// local/effective opacity, [`Pickable::IGNORE`], a hidden
/// `AccessibilityNode`, and a [`FocusExcluded`] marker. That is the same
/// maintain-size hide pattern as `Visibility` in `layout/visibility.rs`:
/// Bevy 0.20's layout pass ignores the `Visibility` component, so the
/// child keeps its computed size while `Display::None` would have removed
/// it.
///
/// As with [`Stack`], children are absolutely positioned and an
/// `auto`-sized stack is measured by `sync_stack_runtime_system` to the
/// largest child, selected or not; an explicit size always wins.
///
/// The display index is live state: it is seeded into
/// [`StackNode::index`](super::runtime_stack::StackNode) at spawn, and
/// mutating that component after spawn flips every child's selection in
/// the next post-layout pass (and back again, with no component residue),
/// mirroring Flutter's index setter (`rendering/stack.dart:785`).
pub struct IndexedStack {
    style: UiStyle,
    index: Option<usize>,
    fit: StackFit,
    alignment: StackAlignment,
    text_direction: Option<TextDirection>,
    children: Vec<AnyUiElement>,
}

impl IndexedStack {
    /// Creates a stack that shows the child at `index`.
    #[must_use]
    pub fn new(index: usize) -> Self {
        Self {
            style: UiStyle {
                overflow: bevy::ui::Overflow::clip(),
                ..UiStyle::default()
            },
            index: Some(index),
            fit: StackFit::Loose,
            alignment: StackAlignment::default(),
            text_direction: None,
            children: Vec::new(),
        }
    }

    /// Creates a stack that shows none of its children (Flutter's `index: null`).
    #[must_use]
    pub fn hidden() -> Self {
        Self::new(0).clear_index()
    }

    /// Selects the child to show.
    #[must_use]
    pub const fn index(mut self, index: usize) -> Self {
        self.index = Some(index);
        self
    }

    /// Shows nothing, as Flutter does when `index` is `null`.
    #[must_use]
    pub const fn clear_index(mut self) -> Self {
        self.index = None;
        self
    }

    /// Sets how non-positioned children are sized.
    #[must_use]
    pub const fn fit(mut self, fit: StackFit) -> Self {
        self.fit = fit;
        self
    }

    /// Enables or disables clipping of overflowing children.
    ///
    /// Flutter's `IndexedStack` clips by default (`Clip.hardEdge`,
    /// `widgets/basic.dart:4762`), like [`Stack::clip`].
    #[must_use]
    pub const fn clip(mut self, clip: bool) -> Self {
        self.style.overflow = if clip {
            bevy::ui::Overflow::clip()
        } else {
            bevy::ui::Overflow::DEFAULT
        };
        self
    }

    /// Sets a physical alignment for children without explicit edge insets.
    #[must_use]
    pub const fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = StackAlignment::Physical(alignment);
        self
    }

    /// Sets a direction-aware alignment for children without explicit edge
    /// insets (Flutter's default is [`AlignmentDirectional::TopStart`]).
    #[must_use]
    pub const fn alignment_directional(mut self, alignment: AlignmentDirectional) -> Self {
        self.alignment = StackAlignment::Directional(alignment);
        self
    }

    /// Sets the text direction used to resolve directional alignment. An
    /// explicit direction wins over an ambient
    /// [`Directionality`](super::Directionality); without either the spawn
    /// resolves the ambient direction, then LTR.
    #[must_use]
    pub const fn text_direction(mut self, direction: TextDirection) -> Self {
        self.text_direction = Some(direction);
        self
    }
}

impl Default for IndexedStack {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Styled for IndexedStack {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for IndexedStack {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for IndexedStack {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            index,
            fit,
            alignment,
            text_direction,
            children,
        } = self;
        let spawn_direction = resolve_spawn_direction(text_direction);
        let resolved = match alignment {
            StackAlignment::Directional(alignment) => alignment.resolve(spawn_direction),
            StackAlignment::Physical(alignment) => alignment,
        };
        let (justify, align) = stack_alignment_styles(resolved);
        style.justify_content = justify;
        style.align_items = align;
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert((
            StackNode {
                fit,
                indexed: true,
                index,
            },
            StackAlignmentNode::new(alignment, text_direction, spawn_direction, resolved),
        ));
        for (child_index, child) in children.into_iter().enumerate() {
            let selected = index == Some(child_index);
            let child_entity = child.spawn_into(commands, Some(root));
            commands.entity(child_entity).insert(StackChildNode {
                positioned: false,
                selected,
            });
            // Hide without removing from layout (see the type docs): the
            // child keeps its computed size and keeps contributing to the
            // stack's measured size, but does not paint, pick, or announce.
            if !selected {
                let mut accessibility = AccessibilityNode::default();
                accessibility.0.set_hidden();
                commands.entity(child_entity).insert((
                    Visibility::Hidden,
                    UiOpacity(0.0),
                    EffectiveOpacity(0.0),
                    Pickable::IGNORE,
                    FocusExcluded,
                    accessibility,
                ));
            }
            commands
                .entity(child_entity)
                .entry::<Node>()
                .and_modify(move |mut node| {
                    if node.position_type == PositionType::Relative {
                        node.position_type = PositionType::Absolute;
                        if fit == StackFit::Expand {
                            node.width = Val::Percent(100.0);
                            node.height = Val::Percent(100.0);
                        }
                    }
                    node.align_self = AlignSelf::Auto;
                });
        }
        root
    }
}
