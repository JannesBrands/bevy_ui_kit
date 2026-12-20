//! Flex direction enums, `Row`/`Column`/`Flex`, and flex children.

use super::runtime_direction::FlexDirectionNode;
use super::runtime_flex::{FlexChildKind, FlexContainerNode};
use super::{
    apply_flex_text_direction, apply_flex_vertical_direction, flex_style, non_negative_or,
};
use crate::core::{
    AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle, resolve_spawn_direction,
};
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ui::{AlignContent, AlignItems, FlexDirection, JustifyContent, Overflow, Val};

/// Horizontal reading direction used to resolve start/end alignments,
/// mirroring Flutter's `TextDirection`.
///
/// Direction-sensitive widgets resolve this value at spawn: an explicit
/// `text_direction(...)` wins, then the ambient
/// [`Directionality`](super::Directionality) of the enclosing spawn subtree
/// (`widgets/basic.dart:177`), then [`Self::Ltr`] as the documented
/// fallback — no assert, so standalone spawns stay legal. At runtime the
/// nearest [`UiDirectionality`](crate::display::UiDirectionality) ancestor
/// overrides the spawn-time direction on the next post-layout sync
/// ([`sync_layout_direction_system`](super::sync_layout_direction_system));
/// an explicit `text_direction(...)` still wins over both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum TextDirection {
    /// Left-to-right layout (the default when no directionality is supplied).
    #[default]
    Ltr,
    /// Right-to-left layout.
    Rtl,
}

impl TextDirection {
    /// Every direction in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Ltr, Self::Rtl];

    /// Returns `true` for right-to-left layout.
    #[must_use]
    pub const fn is_rtl(self) -> bool {
        matches!(self, Self::Rtl)
    }
}

/// Main-axis distribution, mirroring Flutter's `MainAxisAlignment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MainAxisAlignment {
    /// Pack children at the start of the main axis.
    #[default]
    Start,
    /// Pack children at the end of the main axis.
    End,
    /// Center children on the main axis.
    Center,
    /// Distribute children with equal gaps between them.
    SpaceBetween,
    /// Distribute children with equal gaps around them.
    SpaceAround,
    /// Distribute children with equal gaps between and around them.
    SpaceEvenly,
}

impl MainAxisAlignment {
    /// Converts this Flutter alignment into a Bevy [`JustifyContent`] value.
    #[must_use]
    pub const fn justify_content(self) -> JustifyContent {
        match self {
            Self::Start => JustifyContent::FlexStart,
            Self::End => JustifyContent::FlexEnd,
            Self::Center => JustifyContent::Center,
            Self::SpaceBetween => JustifyContent::SpaceBetween,
            Self::SpaceAround => JustifyContent::SpaceAround,
            Self::SpaceEvenly => JustifyContent::SpaceEvenly,
        }
    }

    /// Converts this Flutter alignment into a Bevy [`AlignContent`] value
    /// (used for `Wrap.runAlignment`).
    #[must_use]
    pub const fn align_content(self) -> AlignContent {
        match self {
            Self::Start => AlignContent::FlexStart,
            Self::End => AlignContent::FlexEnd,
            Self::Center => AlignContent::Center,
            Self::SpaceBetween => AlignContent::SpaceBetween,
            Self::SpaceAround => AlignContent::SpaceAround,
            Self::SpaceEvenly => AlignContent::SpaceEvenly,
        }
    }

    /// Resolves `start`/`end` against `text_direction`, leaving the
    /// direction-independent distributions unchanged.
    #[must_use]
    pub const fn resolve(self, text_direction: TextDirection) -> Self {
        match (self, text_direction) {
            (Self::Start, TextDirection::Rtl) => Self::End,
            (Self::End, TextDirection::Rtl) => Self::Start,
            _ => self,
        }
    }
}

/// Cross-axis alignment, mirroring Flutter's `CrossAxisAlignment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum CrossAxisAlignment {
    /// Align children to the start of the cross axis.
    Start,
    /// Align children to the end of the cross axis.
    End,
    /// Center children on the cross axis (Flutter's default).
    #[default]
    Center,
    /// Stretch children to fill the cross axis.
    Stretch,
    /// Align children by their text baseline.
    Baseline,
}

impl CrossAxisAlignment {
    /// Converts this Flutter alignment into a Bevy [`AlignItems`] value.
    #[must_use]
    pub const fn align_items(self) -> AlignItems {
        match self {
            Self::Start => AlignItems::FlexStart,
            Self::End => AlignItems::FlexEnd,
            Self::Center => AlignItems::Center,
            Self::Stretch => AlignItems::Stretch,
            Self::Baseline => AlignItems::Baseline,
        }
    }
}

/// Main-axis sizing policy, mirroring Flutter's `MainAxisSize`.
///
/// [`Self::Max`] is Flutter's default and is expressed as a `100%` extent on
/// the main axis; [`Self::Min`] shrink-wraps the children. Flutter's `Max` only
/// fills a *bounded* main axis and shrink-wraps an unbounded one, which Bevy
/// cannot detect while building the widget: [`Column`] therefore starts with
/// `MainAxisSize::Min`-like `auto` height and [`Row`] with a `100%` width, and
/// both record the policy in a [`FlexContainerNode`] marker so
/// `sync_flex_runtime_system` can raise the `auto` main axis to a definite
/// parent's content extent in pixels (measured in `PostLayout`, WP-13;
/// the write settles in the next layout pass) while keeping the
/// shrink-wrap under `auto` parents. WP-4/C04: a spawn-time `100%` main
/// extent on a `Max` container is *runtime-owned* (recorded in the
/// marker's `runtime_owns_main_extent`): the runtime releases it back to
/// `auto` when the axis is known to be unbounded (a scrolling ancestor,
/// or a flex parent handing this container an unbounded main axis as a
/// non-flex child), so `main_axis_size(Max)` inside a scroll view
/// shrink-wraps like Flutter instead of resolving `100%` against the
/// scroll ancestor's final size. A user `w_full()`/`h_full()` on a `Max`
/// container is indistinguishable from that spawn value and is treated
/// as runtime-owned the same way (documented ambiguity); an explicit
/// pixel main size is never released.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MainAxisSize {
    /// Shrink-wrap the children.
    Min,
    /// Fill the available main-axis space (Flutter's default).
    #[default]
    Max,
}

/// How a flexible child is inscribed into its share of the main axis,
/// mirroring Flutter's `FlexFit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum FlexFit {
    /// The child may be smaller than the available space (Flutter's default).
    #[default]
    Loose,
    /// The child must fill the available space (`Expanded`).
    Tight,
}

/// How non-positioned children are sized inside a [`crate::layout::Stack`], mirroring
/// Flutter's `StackFit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum StackFit {
    /// Pass loose constraints to children (Flutter's default).
    #[default]
    Loose,
    /// Stretch children to the size of the stack.
    Expand,
    /// Pass the incoming constraints through unchanged.
    Passthrough,
}

/// Vertical ordering, mirroring Flutter's `VerticalDirection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum VerticalDirection {
    /// First child at the top (Flutter's default).
    #[default]
    Down,
    /// First child at the bottom.
    Up,
}

/// Which baseline a horizontal flex container aligns baseline children to,
/// mirroring Flutter's `TextBaseline` (`painting/text_painter.dart`).
///
/// Flutter's `Flex` asserts that `crossAxisAlignment: CrossAxisAlignment.baseline`
/// is always paired with an explicit `textBaseline`
/// (`widgets/basic.dart` › `Flex`, `rendering/flex.dart` › `textBaseline`
/// setter). Bevy 0.20's `AlignItems::Baseline` aligns on the alphabetic
/// baseline only and exposes no ideographic selection, so the value is
/// carried as spawn-time discipline (see [`Row::text_baseline`]) while the
/// engine mapping stays [`AlignItems::Baseline`] for both variants. Using
/// [`Self::Ideographic`] with baseline alignment asserts in debug builds
/// (WP-4/C21): the ideographic offset is a documented platform boundary
/// until a text-metrics pass exists (WP-13 spike), never a silent
/// alphabetic mapping in debug; release builds fall back to the
/// alphabetic alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum TextBaseline {
    /// Align on the alphabetic baseline (Flutter's usual form baseline).
    #[default]
    Alphabetic,
    /// Align on the ideographic baseline (accepted for parity; Bevy maps it
    /// to the same alphabetic alignment, asserted in debug builds when
    /// used with baseline alignment — see the enum docs).
    Ideographic,
}

/// Horizontal alignment used when an [`crate::layout::OverflowBar`] falls back to a column,
/// mirroring Flutter's `OverflowBarAlignment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum OverflowBarAlignment {
    /// Align children to the leading edge (Flutter's default).
    #[default]
    Start,
    /// Align children to the trailing edge.
    End,
    /// Center children horizontally.
    Center,
}

impl OverflowBarAlignment {
    /// Converts this alignment into a Bevy [`AlignItems`] value.
    #[must_use]
    pub const fn align_items(self) -> AlignItems {
        match self {
            Self::Start => AlignItems::FlexStart,
            Self::End => AlignItems::FlexEnd,
            Self::Center => AlignItems::Center,
        }
    }

    /// Resolves `start`/`end` against `text_direction`.
    #[must_use]
    pub const fn resolve(self, text_direction: TextDirection) -> Self {
        match (self, text_direction) {
            (Self::Start, TextDirection::Rtl) => Self::End,
            (Self::End, TextDirection::Rtl) => Self::Start,
            _ => self,
        }
    }
}

/// Applies Flutter's baseline discipline to a flex style at spawn
/// (`rendering/flex.dart` › `_isBaselineAligned`, `:816`): baseline alignment
/// is only meaningful on a horizontal main axis, where it additionally
/// requires an explicit [`TextBaseline`]. A vertical container's baseline
/// alignment therefore maps to flex-start (Flutter aligns a vertical flex's
/// baseline children like `start`), and a horizontal container spawned with
/// [`AlignItems::Baseline`] but no `text_baseline` asserts in debug builds,
/// mirroring Flutter's `textBaseline` assertion. The selected baseline kind
/// itself has no engine mapping in Bevy 0.20 (alphabetic only), so it is
/// validated here and otherwise left to `AlignItems::Baseline`.
fn resolve_flex_baseline(style: &mut UiStyle, text_baseline: Option<TextBaseline>) {
    if style.align_items != AlignItems::Baseline {
        return;
    }
    match style.flex_direction {
        FlexDirection::Row | FlexDirection::RowReverse => {
            debug_assert!(
                text_baseline.is_some(),
                "CrossAxisAlignment::Baseline requires text_baseline(...) \
                 (Flutter asserts textBaseline != null for baseline alignment)"
            );
            // WP-4/C21: Bevy 0.20 exposes only the alphabetic baseline
            // (`painting/text_painter.dart` keeps alphabetic/ideographic
            // separate). Assert instead of silently mapping ideographic
            // in debug; release falls back to alphabetic (documented
            // boundary, WP-13 spike may add a metrics offset pass).
            debug_assert!(
                text_baseline != Some(TextBaseline::Ideographic),
                "TextBaseline::Ideographic is unsupported: Bevy aligns on the \
                 alphabetic baseline only; use TextBaseline::Alphabetic \
                 (Flutter text_painter.dart separates the two baselines)"
            );
        }
        FlexDirection::Column | FlexDirection::ColumnReverse => {
            style.align_items = AlignItems::FlexStart;
        }
    }
}

/// Whether the runtime system owns this container's spawn-time main-axis
/// extent (WP-4/C04): a [`MainAxisSize::Max`] container whose main extent
/// at spawn is `auto` (the [`Column`] default) or `100%` (the [`Row`]
/// default and explicit `main_axis_size(Max)`). Only an owned extent may
/// be filled in pixels under a definite parent and released from `100%`
/// back to `auto` under a known-unbounded axis; an explicit pixel extent
/// (or a `Min` container) is never owned. A `w_full()`/`h_full()` applied
/// to a `Max` container lands on the same `100%` spawn value and is
/// therefore treated as owned too (see [`MainAxisSize`]).
fn runtime_owns_main_extent(style: &UiStyle, main_axis_size: MainAxisSize) -> bool {
    if main_axis_size != MainAxisSize::Max {
        return false;
    }
    let extent = match style.flex_direction {
        FlexDirection::Row | FlexDirection::RowReverse => style.width,
        FlexDirection::Column | FlexDirection::ColumnReverse => style.height,
    };
    extent == Val::Auto || extent == Val::Percent(100.0)
}

/// Horizontal flex container, equivalent to Flutter's `Row`.
///
/// Defaults mirror `Flex`: children are centered on the cross axis and the row
/// fills the available width (`MainAxisSize.max`; the viewport bounds the
/// horizontal axis). The height stays `auto`, so the row takes the tallest
/// child's extent like Flutter's cross-axis sizing.
pub struct Row {
    style: UiStyle,
    text_direction: Option<TextDirection>,
    text_baseline: Option<TextBaseline>,
    vertical_direction: VerticalDirection,
    main_axis_size: MainAxisSize,
    children: Vec<AnyUiElement>,
}

impl Row {
    /// Creates an empty horizontal flex container.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: flex_style(FlexDirection::Row),
            text_direction: None,
            text_baseline: None,
            vertical_direction: VerticalDirection::Down,
            main_axis_size: MainAxisSize::Max,
            children: Vec::new(),
        }
    }

    /// Resolves start/end alignment against `text_direction`, mirroring
    /// Flutter's `Flex.textDirection`: right-to-left spawns the node with
    /// `InlineDirection::Rtl` (Taffy flips flex-start/-end itself) instead
    /// of reversing the flex direction. An explicit direction always wins
    /// over an ambient [`Directionality`](super::Directionality); without
    /// either call the spawn resolves the ambient direction, then LTR.
    #[must_use]
    pub const fn text_direction(mut self, direction: TextDirection) -> Self {
        self.text_direction = Some(direction);
        self
    }

    /// Sets the vertical ordering, mirroring Flutter's
    /// `Flex.verticalDirection` (default `down`). On a horizontal flex,
    /// `up` flips the cross axis at spawn.
    #[must_use]
    pub const fn vertical_direction(mut self, direction: VerticalDirection) -> Self {
        self.vertical_direction = direction;
        self
    }

    /// Sets which baseline baseline-aligned children align to, mirroring
    /// Flutter's `Flex.textBaseline`.
    ///
    /// Required (asserted in debug builds at spawn) when
    /// [`Self::cross_axis_alignment`] is [`CrossAxisAlignment::Baseline`],
    /// exactly like Flutter's assertion that a baseline cross alignment
    /// carries a `textBaseline`. Bevy 0.20 aligns on the alphabetic baseline
    /// only: [`TextBaseline::Alphabetic`] maps to `AlignItems::Baseline`,
    /// and [`TextBaseline::Ideographic`] asserts in debug builds at spawn
    /// (WP-4/C21 documented boundary, alphabetic fallback in release).
    #[must_use]
    pub const fn text_baseline(mut self, baseline: TextBaseline) -> Self {
        self.text_baseline = Some(baseline);
        self
    }

    /// Enables or disables clipping of overflowing children to the row
    /// bounds, mirroring Flutter's `Flex.clipBehavior` (default: visible).
    #[must_use]
    pub const fn clip(mut self, clip: bool) -> Self {
        self.style.overflow = if clip {
            Overflow::clip()
        } else {
            Overflow::DEFAULT
        };
        self
    }

    /// Sets the main-axis (horizontal) distribution of children.
    #[must_use]
    pub const fn main_axis_alignment(mut self, alignment: MainAxisAlignment) -> Self {
        self.style.justify_content = alignment.justify_content();
        self
    }

    /// Sets the cross-axis (vertical) alignment of children.
    ///
    /// [`CrossAxisAlignment::Baseline`] maps to Bevy's baseline alignment
    /// and requires [`Self::text_baseline`] (asserted at spawn in debug
    /// builds, like Flutter).
    #[must_use]
    pub const fn cross_axis_alignment(mut self, alignment: CrossAxisAlignment) -> Self {
        self.style.align_items = alignment.align_items();
        self
    }

    /// Sets the main-axis gap between adjacent children in logical pixels.
    #[must_use]
    pub const fn spacing(mut self, px: f32) -> Self {
        self.style.column_gap = Val::Px(non_negative_or(px, 0.0));
        self
    }

    /// Sets the main-axis sizing policy.
    #[must_use]
    pub const fn main_axis_size(mut self, size: MainAxisSize) -> Self {
        self.main_axis_size = size;
        self.style.width = match size {
            MainAxisSize::Max => Val::Percent(100.0),
            MainAxisSize::Min => Val::Auto,
        };
        self
    }
}

impl Default for Row {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Row {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Row {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Row {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            text_direction,
            text_baseline,
            vertical_direction,
            main_axis_size,
            children,
        } = self;
        let base_inline_direction = style.direction;
        let spawn_direction = resolve_spawn_direction(text_direction);
        apply_flex_text_direction(&mut style, spawn_direction);
        apply_flex_vertical_direction(&mut style, vertical_direction);
        resolve_flex_baseline(&mut style, text_baseline);
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert((
            FlexContainerNode {
                direction: style.flex_direction,
                main_axis_size,
                runtime_owns_main_extent: runtime_owns_main_extent(&style, main_axis_size),
            },
            FlexDirectionNode::new(text_direction, spawn_direction, base_inline_direction),
        ));
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Vertical flex container, equivalent to Flutter's `Column`.
///
/// The spawn height stays `auto` (Flutter's `MainAxisSize.max` under an
/// unbounded height, e.g. inside a scroll view or a `Wrap` run), but the
/// default marker policy is [`MainAxisSize::Max`]: with
/// [`UiFoundationPlugin`](crate::UiFoundationPlugin) registered,
/// `sync_flex_runtime_system` raises the height to a definite parent's
/// content height -- so a default column spreads its children over a
/// bounded parent, while an `auto` parent (a scrolling page, a card, a
/// `Wrap` run) keeps the shrink-wrap that a static `100%` height would
/// break. [`Self::main_axis_size`] with [`MainAxisSize::Min`] is the
/// explicit opt-out that keeps the column at content height everywhere.
pub struct Column {
    style: UiStyle,
    text_direction: Option<TextDirection>,
    vertical_direction: VerticalDirection,
    main_axis_size: MainAxisSize,
    children: Vec<AnyUiElement>,
}

impl Column {
    /// Creates an empty vertical flex container.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: flex_style(FlexDirection::Column),
            text_direction: None,
            vertical_direction: VerticalDirection::Down,
            main_axis_size: MainAxisSize::Max,
            children: Vec::new(),
        }
    }

    /// Resolves start/end alignment against `text_direction`, mirroring
    /// Flutter's `Flex.textDirection`: right-to-left spawns the node with
    /// `InlineDirection::Rtl` (Taffy flips flex-start/-end itself) instead
    /// of reversing the flex direction. An explicit direction always wins
    /// over an ambient [`Directionality`](super::Directionality); without
    /// either call the spawn resolves the ambient direction, then LTR.
    #[must_use]
    pub const fn text_direction(mut self, direction: TextDirection) -> Self {
        self.text_direction = Some(direction);
        self
    }

    /// Sets the vertical ordering, mirroring Flutter's
    /// `Flex.verticalDirection` (default `down`). On a vertical flex, `up`
    /// places the first child at the bottom (`ColumnReverse`) at spawn.
    #[must_use]
    pub const fn vertical_direction(mut self, direction: VerticalDirection) -> Self {
        self.vertical_direction = direction;
        self
    }

    /// Enables or disables clipping of overflowing children to the column
    /// bounds, mirroring Flutter's `Flex.clipBehavior` (default: visible).
    #[must_use]
    pub const fn clip(mut self, clip: bool) -> Self {
        self.style.overflow = if clip {
            Overflow::clip()
        } else {
            Overflow::DEFAULT
        };
        self
    }

    /// Sets the main-axis (vertical) distribution of children.
    #[must_use]
    pub const fn main_axis_alignment(mut self, alignment: MainAxisAlignment) -> Self {
        self.style.justify_content = alignment.justify_content();
        self
    }

    /// Sets the cross-axis (horizontal) alignment of children.
    ///
    /// [`CrossAxisAlignment::Baseline`] maps to flex-start: baseline
    /// alignment is only defined on a horizontal main axis, and Flutter
    /// aligns a vertical flex's baseline children like `start`
    /// (`rendering/flex.dart` › `_isBaselineAligned`).
    #[must_use]
    pub const fn cross_axis_alignment(mut self, alignment: CrossAxisAlignment) -> Self {
        self.style.align_items = match alignment {
            CrossAxisAlignment::Baseline => AlignItems::FlexStart,
            other => other.align_items(),
        };
        self
    }

    /// Sets the main-axis gap between adjacent children in logical pixels.
    #[must_use]
    pub const fn spacing(mut self, px: f32) -> Self {
        self.style.row_gap = Val::Px(non_negative_or(px, 0.0));
        self
    }

    /// Sets the main-axis sizing policy.
    #[must_use]
    pub const fn main_axis_size(mut self, size: MainAxisSize) -> Self {
        self.main_axis_size = size;
        self.style.height = match size {
            MainAxisSize::Max => Val::Percent(100.0),
            MainAxisSize::Min => Val::Auto,
        };
        self
    }
}

impl Default for Column {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Column {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Column {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Column {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            text_direction,
            vertical_direction,
            main_axis_size,
            children,
        } = self;
        let base_inline_direction = style.direction;
        let spawn_direction = resolve_spawn_direction(text_direction);
        apply_flex_text_direction(&mut style, spawn_direction);
        apply_flex_vertical_direction(&mut style, vertical_direction);
        // A vertical flex has no baseline alignment (see
        // `resolve_flex_baseline`); this also covers a `Baseline` written
        // through `Styled` after `cross_axis_alignment`.
        resolve_flex_baseline(&mut style, None);
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert((
            FlexContainerNode {
                direction: style.flex_direction,
                main_axis_size,
                runtime_owns_main_extent: runtime_owns_main_extent(&style, main_axis_size),
            },
            FlexDirectionNode::new(text_direction, spawn_direction, base_inline_direction),
        ));
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Direction-agnostic flex container, equivalent to Flutter's `Flex`.
pub struct Flex {
    style: UiStyle,
    text_direction: Option<TextDirection>,
    text_baseline: Option<TextBaseline>,
    vertical_direction: VerticalDirection,
    main_axis_size: MainAxisSize,
    children: Vec<AnyUiElement>,
}

impl Flex {
    /// Creates an empty flex container in `direction`.
    #[must_use]
    pub fn new(direction: FlexDirection) -> Self {
        Self {
            style: flex_style(direction),
            text_direction: None,
            text_baseline: None,
            vertical_direction: VerticalDirection::Down,
            main_axis_size: MainAxisSize::Max,
            children: Vec::new(),
        }
    }

    /// Creates an empty horizontal flex container.
    #[must_use]
    pub fn row() -> Self {
        Self::new(FlexDirection::Row)
    }

    /// Creates an empty vertical flex container.
    #[must_use]
    pub fn column() -> Self {
        Self::new(FlexDirection::Column)
    }

    /// Sets the main-axis distribution of children.
    #[must_use]
    pub const fn main_axis_alignment(mut self, alignment: MainAxisAlignment) -> Self {
        self.style.justify_content = alignment.justify_content();
        self
    }

    /// Sets the cross-axis alignment of children.
    ///
    /// On a vertical flex, [`CrossAxisAlignment::Baseline`] maps to
    /// flex-start (baseline alignment is horizontal-only in Flutter);
    /// the spawn-time resolution also covers a direction changed through
    /// `Styled` afterwards.
    #[must_use]
    pub const fn cross_axis_alignment(mut self, alignment: CrossAxisAlignment) -> Self {
        let vertical = matches!(
            self.style.flex_direction,
            FlexDirection::Column | FlexDirection::ColumnReverse
        );
        self.style.align_items = match alignment {
            CrossAxisAlignment::Baseline if vertical => AlignItems::FlexStart,
            other => other.align_items(),
        };
        self
    }

    /// Sets which baseline baseline-aligned children align to, mirroring
    /// Flutter's `Flex.textBaseline`.
    ///
    /// Required (asserted in debug builds at spawn) for a horizontal flex
    /// whose cross-axis alignment is [`CrossAxisAlignment::Baseline`];
    /// Bevy 0.20 aligns on the alphabetic baseline only, and
    /// [`TextBaseline::Ideographic`] asserts in debug builds (WP-4/C21
    /// documented boundary, alphabetic fallback in release).
    #[must_use]
    pub const fn text_baseline(mut self, baseline: TextBaseline) -> Self {
        self.text_baseline = Some(baseline);
        self
    }

    /// Resolves start/end alignment against `text_direction`, mirroring
    /// Flutter's `Flex.textDirection`: right-to-left spawns the node with
    /// `InlineDirection::Rtl` (Taffy flips flex-start/-end itself) instead
    /// of reversing the flex direction. An explicit direction always wins
    /// over an ambient [`Directionality`](super::Directionality); without
    /// either call the spawn resolves the ambient direction, then LTR.
    #[must_use]
    pub const fn text_direction(mut self, direction: TextDirection) -> Self {
        self.text_direction = Some(direction);
        self
    }

    /// Sets the vertical ordering, mirroring Flutter's
    /// `Flex.verticalDirection` (default `down`): `up` reverses a vertical
    /// main axis or flips the cross axis of a horizontal one at spawn.
    #[must_use]
    pub const fn vertical_direction(mut self, direction: VerticalDirection) -> Self {
        self.vertical_direction = direction;
        self
    }

    /// Enables or disables clipping of overflowing children to the flex
    /// bounds, mirroring Flutter's `Flex.clipBehavior` (default: visible).
    #[must_use]
    pub const fn clip(mut self, clip: bool) -> Self {
        self.style.overflow = if clip {
            Overflow::clip()
        } else {
            Overflow::DEFAULT
        };
        self
    }

    /// Sets the gap between adjacent children in logical pixels, mirroring
    /// Flutter's `Flex.spacing` (`widgets/basic.dart:5383`): the gap applies
    /// only between children *in the main axis* (`rendering/flex.dart:633`),
    /// so a horizontal flex writes `column_gap` and a vertical one
    /// `row_gap` (WP-4/C28) — the cross-axis gap is left untouched and a
    /// later `Styled` wrap cannot turn this into run spacing. The
    /// direction is read at builder call time; changing direction through
    /// `Styled` afterwards keeps this spawn-time choice, like `Wrap`.
    #[must_use]
    pub const fn spacing(mut self, px: f32) -> Self {
        let px = Val::Px(non_negative_or(px, 0.0));
        match self.style.flex_direction {
            FlexDirection::Row | FlexDirection::RowReverse => {
                self.style.column_gap = px;
            }
            FlexDirection::Column | FlexDirection::ColumnReverse => {
                self.style.row_gap = px;
            }
        }
        self
    }

    /// Sets the main-axis sizing policy.
    #[must_use]
    pub const fn main_axis_size(mut self, size: MainAxisSize) -> Self {
        self.main_axis_size = size;
        let main_is_width = matches!(
            self.style.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        );
        let value = match size {
            MainAxisSize::Max => Val::Percent(100.0),
            MainAxisSize::Min => Val::Auto,
        };
        if main_is_width {
            self.style.width = value;
        } else {
            self.style.height = value;
        }
        self
    }
}

impl Default for Flex {
    fn default() -> Self {
        Self::row()
    }
}

impl Styled for Flex {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Flex {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Flex {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            text_direction,
            text_baseline,
            vertical_direction,
            main_axis_size,
            children,
        } = self;
        let base_inline_direction = style.direction;
        let spawn_direction = resolve_spawn_direction(text_direction);
        apply_flex_text_direction(&mut style, spawn_direction);
        apply_flex_vertical_direction(&mut style, vertical_direction);
        resolve_flex_baseline(&mut style, text_baseline);
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert((
            FlexContainerNode {
                direction: style.flex_direction,
                main_axis_size,
                runtime_owns_main_extent: runtime_owns_main_extent(&style, main_axis_size),
            },
            FlexDirectionNode::new(text_direction, spawn_direction, base_inline_direction),
        ));
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Child container that grows to fill the main axis, equivalent to Flutter's `Expanded`.
///
/// Flutter's tight allocation forces the child to fill its share of the
/// flex main axis (`rendering/flex.dart` › `_constraintsForFlexChild` hands
/// tight constraints to a `FlexFit.tight` child, and `enforce` clamps an
/// explicit child size into that tight allocation). The wrapper carries a
/// [`FlexChildKind::Expanded`] marker and `sync_flex_runtime_system` fills
/// the child root to `100%` on the *main* axis only (the cross axis is
/// left alone), replacing the earlier static both-axes fill; when the
/// flex parent's axis is known this also overrides an explicit main-axis
/// child size (WP-4, re-audit C04 tight fit). Without a flex parent the
/// runtime system falls back to filling both `auto` axes and explicit
/// sizes still win there.
///
/// A factor of `0.0` (or a non-finite factor, clamped to `0.0`) makes the
/// child *inflexible* instead of collapsing it (WP-4/C27, Flutter
/// `Flexible.flex`: "If zero, the child is inflexible and determines its
/// own size", `widgets/basic.dart:6000`): the wrapper spawns as an
/// ordinary container with no [`FlexChildKind`] marker and
/// `flex_basis: auto`, decided from the final `flex_grow` at spawn so a
/// later [`Self::flex`] or `Styled::flex_grow` override is honoured.
pub struct Expanded {
    style: UiStyle,
    children: Vec<AnyUiElement>,
}

impl Expanded {
    /// Creates an expanded container with `flex_grow: 1.0` and a zero flex basis.
    #[must_use]
    pub fn new() -> Self {
        Self::with_flex(1.0)
    }

    /// Creates an expanded container with an explicit flex factor.
    ///
    /// A factor of `0.0` spawns an inflexible ordinary container
    /// (`flex_basis: auto`, no flex-child marker; WP-4/C27). Negative or
    /// non-finite factors assert in debug builds and clamp to that same
    /// inflexible `0.0` in release.
    #[must_use]
    pub fn with_flex(factor: f32) -> Self {
        debug_assert!(
            factor.is_finite() && factor >= 0.0,
            "Expanded flex must be finite and >= 0.0, got {factor}; \
             0.0 is a legal inflexible factor (Flutter Flexible.flex)"
        );
        let grow = non_negative_or(factor, 0.0);
        Self {
            style: UiStyle {
                flex_grow: grow,
                flex_basis: if grow > 0.0 { Val::Px(0.0) } else { Val::Auto },
                ..UiStyle::default()
            },
            children: Vec::new(),
        }
    }

    /// Sets the flex factor, mirroring `Expanded(flex: ...)`.
    ///
    /// `0.0` (or a clamped non-finite/negative value) makes the wrapper
    /// inflexible at spawn; a positive factor restores the zero basis of
    /// a tight flex child (WP-4/C27).
    #[must_use]
    pub const fn flex(mut self, factor: f32) -> Self {
        self.style.flex_grow = non_negative_or(factor, 0.0);
        self.style.flex_basis = if self.style.flex_grow > 0.0 {
            Val::Px(0.0)
        } else {
            Val::Auto
        };
        self
    }
}

impl Default for Expanded {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Expanded {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Expanded {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Expanded {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            children,
        } = self;
        // WP-4/C27: decided on the final `flex_grow` (builders and any
        // `Styled` override have all run by now). A non-positive or
        // non-finite factor is an inflexible ordinary container — no
        // marker, `auto` basis — never a collapsed `Px(0)` basis child.
        let active = style.flex_grow.is_finite() && style.flex_grow > 0.0;
        if !active {
            style.flex_grow = 0.0;
            style.flex_basis = Val::Auto;
        }
        let root = style.spawn_node_entity(commands, parent);
        if active {
            commands.entity(root).insert(FlexChildKind::Expanded);
        }
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Child container that grows by a configurable factor.
///
/// Equivalent to Flutter's `Flexible`; [`FlexFit`] selects between the default
/// loose fit and the tight fit used by [`Expanded`].
///
/// The wrapper carries a [`FlexChildKind`] marker for its fit and
/// `sync_flex_runtime_system` applies it directionally: a loose fit caps
/// the child's still-`auto` main-axis maximum at `100%` of this wrapper
/// ("can be at most as large as the available space",
/// `widgets/basic.dart` › `Flexible`) and shrink-wraps a wrapper that
/// grew past its child back onto the child's extent, while a tight fit
/// fills the main axis like [`Expanded`]. Without a flex parent the
/// runtime fallback caps/fills both axes. Explicit child sizes and maxima
/// always win there; on a known flex main axis a tight fit overrides an
/// explicit main-axis child size (Flutter tight `enforce`).
///
/// A factor of `0.0` (or a clamped non-finite factor) makes the child
/// inflexible regardless of fit (WP-4/C27, `widgets/basic.dart:6000`):
/// no marker is spawned and the basis stays `auto`, decided from the
/// final `flex_grow` at spawn.
pub struct Flexible {
    style: UiStyle,
    fit: FlexFit,
    children: Vec<AnyUiElement>,
}

impl Flexible {
    /// Creates a flexible container with the given grow factor using a loose fit.
    ///
    /// A factor of `0.0` spawns an inflexible ordinary container
    /// (`flex_basis: auto`, no flex-child marker; WP-4/C27). Negative or
    /// non-finite factors assert in debug builds and clamp to that same
    /// inflexible `0.0` in release.
    #[must_use]
    pub fn new(factor: f32) -> Self {
        Self::with_fit(factor, FlexFit::Loose)
    }

    /// Creates a flexible container with an explicit grow factor and fit.
    #[must_use]
    pub fn with_fit(factor: f32, fit: FlexFit) -> Self {
        debug_assert!(
            factor.is_finite() && factor >= 0.0,
            "Flexible flex must be finite and >= 0.0, got {factor}; \
             0.0 is a legal inflexible factor (Flutter Flexible.flex)"
        );
        let grow = non_negative_or(factor, 0.0);
        Self {
            style: UiStyle {
                flex_grow: grow,
                flex_basis: if grow <= 0.0 {
                    Val::Auto
                } else {
                    match fit {
                        FlexFit::Loose => Val::Auto,
                        FlexFit::Tight => Val::Px(0.0),
                    }
                },
                ..UiStyle::default()
            },
            fit,
            children: Vec::new(),
        }
    }

    /// Sets the fit, mirroring `Flexible(fit: ...)`.
    ///
    /// An inflexible (`0.0`) factor keeps the `auto` basis regardless of
    /// fit (WP-4/C27); the spawn decision re-checks the final factor.
    #[must_use]
    pub const fn fit(mut self, fit: FlexFit) -> Self {
        self.fit = fit;
        self.style.flex_basis = if self.style.flex_grow <= 0.0 {
            Val::Auto
        } else {
            match fit {
                FlexFit::Loose => Val::Auto,
                FlexFit::Tight => Val::Px(0.0),
            }
        };
        self
    }
}

impl Default for Flexible {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl Styled for Flexible {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Flexible {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Flexible {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            fit,
            children,
        } = self;
        // WP-4/C27: same final-factor decision as `Expanded` — a
        // non-positive/non-finite factor spawns an inflexible ordinary
        // container (no marker, `auto` basis) for either fit.
        let active = style.flex_grow.is_finite() && style.flex_grow > 0.0;
        if !active {
            style.flex_grow = 0.0;
            style.flex_basis = Val::Auto;
        }
        let root = style.spawn_node_entity(commands, parent);
        if active {
            commands.entity(root).insert(match fit {
                FlexFit::Loose => FlexChildKind::FlexibleLoose,
                FlexFit::Tight => FlexChildKind::FlexibleTight,
            });
        }
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Empty flex filler, equivalent to Flutter's `Spacer`.
#[derive(Debug)]
pub struct Spacer {
    style: UiStyle,
}

impl Spacer {
    /// Creates a spacer with `flex_grow: 1.0`.
    #[must_use]
    pub fn new() -> Self {
        Self::flex(1.0)
    }

    /// Creates a spacer with an explicit flex factor, mirroring `Spacer(flex: ...)`.
    ///
    /// Non-finite or negative factors are clamped to `0.0`; factors that are
    /// not positive assert in debug builds, like Flutter's `flex > 0`.
    #[must_use]
    pub fn flex(factor: f32) -> Self {
        debug_assert!(
            factor.is_finite() && factor > 0.0,
            "Spacer flex must be finite and > 0.0, got {factor}"
        );
        Self {
            style: UiStyle {
                flex_grow: non_negative_or(factor, 0.0),
                ..UiStyle::default()
            },
        }
    }
}

impl Default for Spacer {
    fn default() -> Self {
        Self::new()
    }
}

impl_leaf_widget!(Spacer);
