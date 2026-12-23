//! Alignment enums and box alignment widgets.

use super::box_constraints::BoxConstraints;
use super::flex::TextDirection;
use super::non_negative_or;
use super::runtime_alignment::CustomAlignmentNode;
use super::runtime_direction::PaddingDirectionNode;
use super::runtime_sizing::AlignNode;
use crate::core::{
    AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle, resolve_spawn_direction,
};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::{Commands, Query};
use bevy::math::Vec2;
use bevy::ui::{AlignItems, JustifyContent, Node, UiRect, Val};

/// General decorated box, equivalent to Flutter's `Container`.
///
/// Provides the full [`Styled`] surface for background, border, radius, padding,
/// sizing, and flex properties.
///
/// Sizing follows Flutter's `Container.build` (`widgets/container.dart:390-398`)
/// branch order:
///
/// 1. A childless container whose (effective) constraints are not tight
///    always takes the childless branch: `LimitedBox(0)` around
///    `ConstrainedBox.expand`, whether or not it carries a decoration or an
///    alignment. It expands to a bounded parent and collapses to `0` on an
///    unbounded axis.
///
///    The fill is recorded in a [`ContainerFill`] marker, so attaching a
///    child after spawn releases the filled axes again.
/// 2. Otherwise, a container with an [`alignment`](Self::alignment) *and* a
///    child expands so the alignment has room to position the child (in
///    Flutter the inner `Align`); an alignment without a child never fills
///    on its own (branch 1 governs that case).
///
/// Both fills only raise axes still set to `auto`, so an explicit size set
/// before *or after* [`Self::alignment`] wins over the fill. A decorated
/// container *with* a child and without an alignment shrink-wraps the
/// child, exactly like Flutter.
///
/// Hosts that used a naked empty container as a zero-sized spacer must
/// migrate to `SizedBox::shrink` (WP-7/C24): a naked childless container
/// now expands like every other childless container.
#[derive(Default)]
pub struct Container {
    style: UiStyle,
    alignment: Option<Alignment>,
    constraints: Option<BoxConstraints>,
    children: Vec<AnyUiElement>,
}

impl Container {
    /// Creates an empty decorated box.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Aligns the child within the container, mirroring `Container.alignment`.
    ///
    /// The alignment is stored and applied at spawn: it fills each `auto`
    /// axis to `100%` (like Flutter's inner `Align`), while an explicit
    /// [`Styled::width`]/[`Styled::height`] on either axis — set before or
    /// after this call — is kept instead of being overwritten.
    ///
    /// Discrete alignments map to Taffy keywords; a continuous
    /// [`Alignment::Custom`] positions the child at
    /// [`Alignment::along_offset`] through the shared runtime alignment
    /// pass (WP-29-1/C-L26).
    #[must_use]
    pub const fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = Some(alignment);
        self.style.align_items = alignment.align_items();
        self.style.justify_content = alignment.justify_content();
        self
    }

    /// Applies additional box constraints, mirroring `Container.constraints`.
    ///
    /// The constraints are stored and folded at spawn (Flutter folds the
    /// constructor's `width`/`height` into the constraints via `tighten`,
    /// `widgets/container.dart:282-285`).
    ///
    /// The effective constraints are `constraints.tighten(px_width, px_height)`
    /// over the pixel extents set via [`Styled::w_px`]/[`Styled::h_px`] (in
    /// either builder order), written onto the style as `min_*`/`max_*`, with
    /// the pixel extents themselves dropped to `auto` on tightened axes.
    ///
    /// `Container::constraints(...).w_px(150.0)` therefore clamps to the
    /// constraint maximum in either order. Min/max set directly through
    /// [`Styled`] builders are overwritten by the folded constraints.
    #[must_use]
    pub const fn constraints(mut self, constraints: BoxConstraints) -> Self {
        self.constraints = Some(constraints);
        self
    }

    /// Sets the background color (Flutter's `Container.color`).
    #[must_use]
    pub fn color(self, color: bevy::color::Color) -> Self {
        self.bg(color)
    }

    /// Enables or disables clipping to the container bounds.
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

impl Styled for Container {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Container {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

/// A [`Container`] axis filled to `100%` at spawn by the childless branch
/// (see the type docs), pending release in
/// [`release_container_fill_system`].
///
/// The fill is a spawn-time decision: hosts commonly spawn a container and
/// attach children afterwards, so "no children" at spawn does not prove the
/// container stays empty.
///
/// The marker records exactly which axes the fill raised from `auto`; the
/// runtime system releases those axes back to `auto` once children appear
/// (Flutter shrink-wraps a decorated container *with* a child), and removes
/// the marker. A container that never gains children keeps the expansion,
/// matching Flutter's childless branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct ContainerFill {
    /// `true` when the width axis was raised from `auto` to `100%`.
    pub width: bool,
    /// `true` when the height axis was raised from `auto` to `100%`.
    pub height: bool,
}

/// Releases spawn-time [`ContainerFill`] axes back to `auto` once the
/// container has children.
///
/// Only axes still sitting at exactly `100%` are released, so a host that
/// retuned the extent after spawn keeps its value; the marker is removed
/// either way (the release decision is one-shot, like the other runtime
/// sizing systems).
///
/// Registered by `UiFoundationPlugin` in `UiSystems::PostLayout`
/// (WP-13/A-18), alongside the flex/stack runtime systems; the release
/// therefore lands in the next layout pass after the children appear.
pub fn release_container_fill_system(
    fills: Query<(Entity, &ContainerFill)>,
    children: Query<&Children>,
    mut nodes: Query<&mut Node>,
    mut commands: Commands,
) {
    for (entity, fill) in &fills {
        let has_children = children
            .get(entity)
            .is_ok_and(|children| !children.is_empty());
        if !has_children {
            continue;
        }
        if let Ok(mut node) = nodes.get_mut(entity) {
            if fill.width && node.width == Val::Percent(100.0) {
                node.width = Val::Auto;
            }
            if fill.height && node.height == Val::Percent(100.0) {
                node.height = Val::Auto;
            }
        }
        commands.entity(entity).remove::<ContainerFill>();
    }
}

/// The finite pixel extent of an explicit [`Val::Px`] size, if any.
const fn px_extent(value: Val) -> Option<f32> {
    match value {
        Val::Px(px) => Some(px),
        _ => None,
    }
}

impl IntoUiElement for Container {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            alignment,
            constraints,
            children,
        } = self;
        // Flutter folds the constructor's `width`/`height` into the
        // constraints (`tighten`, `widgets/container.dart:282-285`): the
        // pixel extents become tight bounds clamped into the stored
        // interval, in either builder order, and the extents themselves
        // drop to `auto` on the tightened axes (the tight min/max carry
        // the size). Percentage/viewport extents are not pixel sizes and
        // pass through untouched.
        let px_width = px_extent(style.width);
        let px_height = px_extent(style.height);
        let effective = constraints.unwrap_or_default().tighten(px_width, px_height);
        let mut tightened_width = false;
        let mut tightened_height = false;
        if constraints.is_some() {
            effective.apply_to(&mut style);
            if px_width.is_some() {
                style.width = Val::Auto;
                tightened_width = true;
            }
            if px_height.is_some() {
                style.height = Val::Auto;
                tightened_height = true;
            }
        }
        // Branch order mirrors `Container.build`
        // (`widgets/container.dart:390-397`): the childless branch comes
        // first and is governed only by tightness of the effective
        // constraints; the `Align` branch applies only with a child.
        // Only untightened `auto` axes are filled, so an explicit
        // width/height (or a tightened axis) wins in either builder
        // order. The childless branch records a [`ContainerFill`] marker
        // (unless an alignment keeps the expansion meaningful with a
        // later child) so the fill can be released if the host attaches
        // children after spawn; the `Align` branch keeps its expansion
        // with a child, so it carries no marker.
        let custom_alignment = match alignment {
            Some(alignment @ Alignment::Custom { .. }) => Some(alignment),
            _ => None,
        };
        if custom_alignment.is_some() {
            // Continuous alignment is positioned exclusively by the
            // runtime `along_offset` pass (like `Align`/shifted boxes),
            // so the keywords must not add a snapped second placement.
            style.align_items = AlignItems::Start;
            style.justify_content = JustifyContent::Start;
        }
        let childless_fill = children.is_empty() && !effective.is_tight();
        let aligned_fill = alignment.is_some() && !children.is_empty();
        let fill = childless_fill || aligned_fill;
        let mut filled_width = false;
        let mut filled_height = false;
        if fill {
            if style.width == Val::Auto && !tightened_width {
                style.width = Val::Percent(100.0);
                filled_width = true;
            }
            if style.height == Val::Auto && !tightened_height {
                style.height = Val::Percent(100.0);
                filled_height = true;
            }
        }
        let root = style.spawn_node_entity(commands, parent);
        if let Some(alignment) = custom_alignment {
            commands
                .entity(root)
                .insert(CustomAlignmentNode::new(alignment));
        }
        if childless_fill && alignment.is_none() && (filled_width || filled_height) {
            commands.entity(root).insert(ContainerFill {
                width: filled_width,
                height: filled_height,
            });
        }
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Returns whether a padding edge value is invalid (non-finite or negative),
/// mirroring Flutter's `EdgeInsets` debug assert.
fn padding_edge_is_invalid(value: Val) -> bool {
    match value {
        Val::Px(edge) | Val::Percent(edge) | Val::Vh(edge) | Val::Vw(edge) => {
            !(edge.is_finite() && edge >= 0.0)
        }
        _ => false,
    }
}

/// Clamps one padding edge to a finite, non-negative value, preserving any
/// unit variant Flutter's `EdgeInsets` would accept.
const fn clamped_padding_edge(value: Val) -> Val {
    match value {
        Val::Px(edge) => Val::Px(non_negative_or(edge, 0.0)),
        Val::Percent(edge) => Val::Percent(non_negative_or(edge, 0.0)),
        Val::Vh(edge) => Val::Vh(non_negative_or(edge, 0.0)),
        Val::Vw(edge) => Val::Vw(non_negative_or(edge, 0.0)),
        other => other,
    }
}

/// Adds a padding inset around its children, equivalent to Flutter's `Padding`.
///
/// Physical constructors ([`Self::all`], [`Self::only`], [`Self::rect`]) are
/// direction-independent.
///
/// [`Self::directional`] stores start/end insets that resolve against
/// [`Self::text_direction`] at spawn (Flutter's `EdgeInsetsDirectional` under
/// `Directionality`): in RTL the start inset lands on the physical right edge.
#[derive(Default)]
pub struct Padding {
    style: UiStyle,
    text_direction: Option<TextDirection>,
    directional_insets: Option<(f32, f32, f32, f32)>,
    children: Vec<AnyUiElement>,
}

impl Padding {
    /// Creates padding that is uniform on all four sides.
    #[must_use]
    pub fn new(px: f32) -> Self {
        Self::all(px)
    }

    /// Creates padding that is uniform on all four sides.
    #[must_use]
    pub fn all(px: f32) -> Self {
        Self {
            style: UiStyle {
                padding: UiRect::all(Val::Px(non_negative_or(px, 0.0))),
                ..UiStyle::default()
            },
            text_direction: None,
            directional_insets: None,
            children: Vec::new(),
        }
    }

    /// Creates padding with separate horizontal (`x`) and vertical (`y`) insets.
    #[must_use]
    pub fn xy(x: f32, y: f32) -> Self {
        Self::symmetric(x, y)
    }

    /// Creates padding with separate horizontal and vertical insets.
    #[must_use]
    pub fn symmetric(horizontal: f32, vertical: f32) -> Self {
        Self {
            style: UiStyle {
                padding: UiRect::axes(
                    Val::Px(non_negative_or(horizontal, 0.0)),
                    Val::Px(non_negative_or(vertical, 0.0)),
                ),
                ..UiStyle::default()
            },
            text_direction: None,
            directional_insets: None,
            children: Vec::new(),
        }
    }

    /// Creates padding with independent edge insets, mirroring `EdgeInsets.only`.
    #[must_use]
    pub fn only(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self::rect(UiRect::px(
            non_negative_or(left, 0.0),
            non_negative_or(right, 0.0),
            non_negative_or(top, 0.0),
            non_negative_or(bottom, 0.0),
        ))
    }

    /// Creates padding with directional insets, mirroring Flutter's
    /// `EdgeInsetsDirectional.only(start: ..., top: ..., end: ..., bottom: ...)`.
    ///
    /// The start/end insets resolve against [`Self::text_direction`] at
    /// spawn. Negative or non-finite insets clamp to `0.0` (asserted in
    /// debug).
    #[must_use]
    pub fn directional(start: f32, top: f32, end: f32, bottom: f32) -> Self {
        debug_assert!(
            start.is_finite()
                && start >= 0.0
                && top.is_finite()
                && top >= 0.0
                && end.is_finite()
                && end >= 0.0
                && bottom.is_finite()
                && bottom >= 0.0,
            "Padding::directional insets must be finite and >= 0.0"
        );
        Self {
            style: UiStyle::default(),
            text_direction: None,
            directional_insets: Some((
                non_negative_or(start, 0.0),
                non_negative_or(top, 0.0),
                non_negative_or(end, 0.0),
                non_negative_or(bottom, 0.0),
            )),
            children: Vec::new(),
        }
    }

    /// Sets the text direction used to resolve [`Self::directional`] insets,
    /// mirroring the ambient `Directionality` Flutter reads
    /// (`widgets/basic.dart:2340`, `Padding` reads `Directionality.maybeOf`).
    ///
    /// An explicit direction wins over an ambient
    /// [`Directionality`](super::Directionality); without either the spawn
    /// resolves the ambient direction, then LTR. Physical padding is
    /// unaffected.
    #[must_use]
    pub const fn text_direction(mut self, direction: TextDirection) -> Self {
        self.text_direction = Some(direction);
        self
    }

    /// Creates padding from an explicit [`UiRect`].
    ///
    /// Numeric edges clamp to finite, non-negative values (asserted in
    /// debug), like Flutter's `EdgeInsets` contract.
    #[must_use]
    pub fn rect(rect: UiRect) -> Self {
        let edges = [rect.left, rect.right, rect.top, rect.bottom];
        debug_assert!(
            edges.iter().all(|edge| !padding_edge_is_invalid(*edge)),
            "Padding rect edges must be finite and >= 0.0, got {rect:?}"
        );
        Self {
            style: UiStyle {
                padding: UiRect {
                    left: clamped_padding_edge(rect.left),
                    right: clamped_padding_edge(rect.right),
                    top: clamped_padding_edge(rect.top),
                    bottom: clamped_padding_edge(rect.bottom),
                },
                ..UiStyle::default()
            },
            text_direction: None,
            directional_insets: None,
            children: Vec::new(),
        }
    }
}

impl Styled for Padding {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Padding {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Padding {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            text_direction,
            directional_insets,
            children,
        } = self;
        let direction_marker = if let Some((start, top, end, bottom)) = directional_insets {
            let spawn_direction = resolve_spawn_direction(text_direction);
            let (left, right) = match spawn_direction {
                TextDirection::Ltr => (start, end),
                TextDirection::Rtl => (end, start),
            };
            style.padding = UiRect::px(left, right, top, bottom);
            Some(PaddingDirectionNode::new(
                text_direction,
                spawn_direction,
                start,
                end,
            ))
        } else {
            None
        };
        let root = style.spawn_node_entity(commands, parent);
        if let Some(marker) = direction_marker {
            commands.entity(root).insert(marker);
        }
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Returns the effective runtime factor for one `Align`/`Center` axis:
/// a set factor manages the axis only when the spawn extent is still the
/// `auto`/full-size default — an explicitly sized axis (pixels or a
/// non-`100%` percentage) keeps its size and drops the factor.
fn managed_align_factor(factor: Option<f32>, extent: Val) -> Option<f32> {
    match factor {
        Some(factor) if extent == Val::Auto || extent == Val::Percent(100.0) => Some(factor),
        _ => None,
    }
}

/// Whether an `Align`/`Center` spawn extent is the runtime-owned
/// full-size default (`auto` or `100%`): unfactored axes in this state
/// expand and are owned by the runtime pass (`RenderAlign`'s biggest
/// rule, `rendering/shifted_box.dart:454-456`).
fn is_expand_extent(extent: Val) -> bool {
    extent == Val::Auto || extent == Val::Percent(100.0)
}

/// Spawns an `Align`/`Center` root: factored axes start `auto`
/// (shrink-wrap), and every root carries an [`AlignNode`] marker for
/// `sync_sizing_boxes_system`.
///
/// Factored axes keep the factor rule. Unfactored full-size axes record
/// `expand`, so the runtime pass fills a definite parent in pixels and
/// releases a known-unbounded axis (scroll) back to `auto` instead of
/// leaving a static `100%` against an auto-sized parent (WP-7/C15). A
/// continuous [`Alignment::Custom`] is positioned fractionally by the same
/// pass.
fn spawn_align_like(
    mut style: UiStyle,
    alignment: Alignment,
    width_factor: Option<f32>,
    height_factor: Option<f32>,
    children: Vec<AnyUiElement>,
    commands: &mut Commands,
    parent: Option<Entity>,
) -> Entity {
    let width_factor = managed_align_factor(width_factor, style.width);
    let height_factor = managed_align_factor(height_factor, style.height);
    let expand_width = width_factor.is_none() && is_expand_extent(style.width);
    let expand_height = height_factor.is_none() && is_expand_extent(style.height);
    if width_factor.is_some() {
        style.width = Val::Auto;
    }
    if height_factor.is_some() {
        style.height = Val::Auto;
    }
    let root = style.spawn_node_entity(commands, parent);
    let factored = width_factor.is_some() || height_factor.is_some();
    commands.entity(root).insert(AlignNode {
        width_factor,
        height_factor,
        expand_width,
        expand_height,
        alignment,
        applied_width: None,
        applied_height: None,
        custom_position_applied: false,
    });
    for child in children {
        let child_entity = child.spawn_into(commands, Some(root));
        if factored {
            // Flutter lays the Align child out loose *before* sizing the
            // box to `child * factor`, so the child keeps its natural
            // size and overflows a shrunken box. Pinning the shrink keeps
            // the measured child extent stable across frames (an
            // unpinned flex child would shrink into the factored outer
            // box and halve the target every frame).
            commands
                .entity(child_entity)
                .entry::<Node>()
                .and_modify(|mut child_node| {
                    child_node.flex_shrink = 0.0;
                });
        }
    }
    root
}

/// Asserts a Flutter `Align` factor contract (finite, `>= 0.0`), like
/// Flutter's `widthFactor`/`heightFactor` asserts.
fn assert_align_factor(factor: f32) {
    debug_assert!(
        factor.is_finite() && factor >= 0.0,
        "Align width/height factors must be finite and >= 0.0, got {factor}"
    );
}

/// Centered container, equivalent to Flutter's `Center`.
///
/// Centers children on both axes and expands to fill the parent by
/// default. [`Self::width_factor`]/[`Self::height_factor`] shrink-wrap
/// an axis to that multiple of the child's extent at runtime (Flutter's
/// `Center(widthFactor: ..., heightFactor: ...)`), one frame of lag
/// like the other runtime sizing systems.
pub struct Center {
    style: UiStyle,
    width_factor: Option<f32>,
    height_factor: Option<f32>,
    children: Vec<AnyUiElement>,
}

impl Center {
    /// Creates a full-size container that centers its children.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..UiStyle::default()
            },
            width_factor: None,
            height_factor: None,
            children: Vec::new(),
        }
    }

    /// Sets the width multiple of the child, mirroring `Center.widthFactor`.
    ///
    /// The outer width becomes `factor * child width` (clamped to a
    /// definite parent), resolved by `sync_sizing_boxes_system` one
    /// frame after layout. An explicitly sized width wins and the
    /// factor is dropped for that axis.
    #[must_use]
    pub fn width_factor(mut self, factor: f32) -> Self {
        assert_align_factor(factor);
        self.width_factor = Some(non_negative_or(factor, 0.0));
        self
    }

    /// Sets the height multiple of the child, mirroring
    /// `Center.heightFactor`. See [`Self::width_factor`].
    #[must_use]
    pub fn height_factor(mut self, factor: f32) -> Self {
        assert_align_factor(factor);
        self.height_factor = Some(non_negative_or(factor, 0.0));
        self
    }
}

impl Default for Center {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Center {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Center {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Center {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            width_factor,
            height_factor,
            children,
        } = self;
        spawn_align_like(
            style,
            Alignment::Center,
            width_factor,
            height_factor,
            children,
            commands,
            parent,
        )
    }
}

/// Content alignment, equivalent to Flutter's `Alignment`
/// (`painting/alignment.dart:315-370`).
///
/// The nine discrete corners/edges/center keep their Flutter factors;
/// [`Self::Custom`] carries continuous factors like Flutter's
/// `Alignment(x, y)` constructor, including extrapolation outside
/// `-1.0..=1.0`. Because the custom factors are floats, `Alignment` is
/// only [`PartialEq`], not `Eq` (WP-7/C02) — compare with `==` or
/// [`Self::factors`] instead of using it where `Eq` is required.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub enum Alignment {
    /// Align to the top-left corner.
    TopLeft,
    /// Align to the top edge, centered horizontally.
    TopCenter,
    /// Align to the top-right corner.
    TopRight,
    /// Align to the left edge, centered vertically.
    CenterLeft,
    /// Center on both axes (Flutter's widget default).
    #[default]
    Center,
    /// Align to the right edge, centered vertically.
    CenterRight,
    /// Align to the bottom-left corner.
    BottomLeft,
    /// Align to the bottom edge, centered horizontally.
    BottomCenter,
    /// Align to the bottom-right corner.
    BottomRight,
    /// Continuous alignment factors, mirroring Flutter's
    /// `Alignment(x, y)`: `-1.0` is the left/top edge, `1.0` the
    /// right/bottom edge, `0.0` the center; values outside that range
    /// extrapolate.
    ///
    /// [`Align`]/[`Center`], [`Container`], stacks, and the
    /// fractional/escape boxes position children fractionally from these
    /// factors (`along_offset`); [`Self::align_items`]/
    /// [`Self::justify_content`] still provide the nearest discrete Taffy
    /// keyword for standalone style mapping.
    Custom {
        /// Horizontal factor (`-1.0` left, `1.0` right).
        x: f32,
        /// Vertical factor (`-1.0` top, `1.0` bottom).
        y: f32,
    },
}

impl Alignment {
    /// Creates a continuous alignment, mirroring Flutter's
    /// `Alignment(x, y)` (`painting/alignment.dart:317`): values are
    /// not limited to `-1.0..=1.0` and extrapolate linearly.
    ///
    /// Debug-asserts that both factors are finite, like Flutter's
    /// alignment consumers assume; non-finite factors position nothing
    /// useful and are rejected in debug builds.
    #[must_use]
    pub const fn custom(x: f32, y: f32) -> Self {
        debug_assert!(
            x.is_finite() && y.is_finite(),
            "Alignment factors must be finite"
        );
        Self::Custom { x, y }
    }

    /// The continuous factors of this alignment as `(x, y)`, mirroring
    /// Flutter's `Alignment.x`/`Alignment.y`
    /// (`painting/alignment.dart:326-334`): `-1.0` is left/top, `0.0`
    /// center, `1.0` right/bottom.
    #[must_use]
    pub const fn factors(self) -> Vec2 {
        match self {
            Self::TopLeft => Vec2::new(-1.0, -1.0),
            Self::TopCenter => Vec2::new(0.0, -1.0),
            Self::TopRight => Vec2::new(1.0, -1.0),
            Self::CenterLeft => Vec2::new(-1.0, 0.0),
            Self::Center => Vec2::new(0.0, 0.0),
            Self::CenterRight => Vec2::new(1.0, 0.0),
            Self::BottomLeft => Vec2::new(-1.0, 1.0),
            Self::BottomCenter => Vec2::new(0.0, 1.0),
            Self::BottomRight => Vec2::new(1.0, 1.0),
            Self::Custom { x, y } => Vec2::new(x, y),
        }
    }

    /// The offset of a `child`-sized box aligned inside a
    /// `container`-sized box, mirroring Flutter's
    /// `Alignment.alongOffset(size - childSize)`
    /// (`rendering/shifted_box.dart:370`, `painting/alignment.dart:421-425`):
    /// `(container - child) * (factor + 1) / 2` per axis, so
    /// [`Self::TopLeft`] yields `(0, 0)`, [`Self::Center`] half the
    /// free space, and extrapolated factors move the child outside
    /// the container.
    #[must_use]
    pub const fn along_offset(self, container: Vec2, child: Vec2) -> Vec2 {
        let factors = self.factors();
        Vec2::new(
            (container.x - child.x) * (factors.x + 1.0) * 0.5,
            (container.y - child.y) * (factors.y + 1.0) * 0.5,
        )
    }

    /// Cross-axis [`AlignItems`] value for this alignment.
    ///
    /// Physical `Start`/`End` (not flex-relative `FlexStart`/`FlexEnd`),
    /// so a reversed flex direction set through [`Styled`] cannot flip
    /// a physical alignment the way Flutter's never does (WP-7/C02).
    /// Continuous factors snap to the nearest discrete value.
    #[must_use]
    pub const fn align_items(self) -> AlignItems {
        let y = self.factors().y;
        if y < -0.5 {
            AlignItems::Start
        } else if y > 0.5 {
            AlignItems::End
        } else {
            AlignItems::Center
        }
    }

    /// Main-axis [`JustifyContent`] value for this alignment.
    ///
    /// Physical `Start`/`End`; continuous factors snap to the nearest
    /// discrete value.
    #[must_use]
    pub const fn justify_content(self) -> JustifyContent {
        let x = self.factors().x;
        if x < -0.5 {
            JustifyContent::Start
        } else if x > 0.5 {
            JustifyContent::End
        } else {
            JustifyContent::Center
        }
    }
}

/// Direction-aware alignment, mirroring Flutter's
/// `AlignmentDirectional` (`painting/alignment.dart`).
///
/// The horizontal `Start`/`End` component resolves against a [`TextDirection`]
/// through [`Self::resolve`], while the vertical component stays physical.
/// Like [`Alignment`], it carries a continuous [`Self::Custom`] variant and
/// loses `Eq`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub enum AlignmentDirectional {
    /// Top edge, leading horizontally (Flutter's default).
    #[default]
    TopStart,
    /// Top edge, centered horizontally.
    TopCenter,
    /// Top edge, trailing horizontally.
    TopEnd,
    /// Center vertically, leading horizontally.
    CenterStart,
    /// Center on both axes.
    Center,
    /// Center vertically, trailing horizontally.
    CenterEnd,
    /// Bottom edge, leading horizontally.
    BottomStart,
    /// Bottom edge, centered horizontally.
    BottomCenter,
    /// Bottom edge, trailing horizontally.
    BottomEnd,
    /// Continuous direction-aware factors, mirroring Flutter's
    /// `AlignmentDirectional(x, y)`: `x` increases toward the trailing
    /// edge, so [`Self::resolve`] mirrors it under RTL (`x -> -x`).
    Custom {
        /// Horizontal start-relative factor.
        x: f32,
        /// Vertical factor (`-1.0` top, `1.0` bottom).
        y: f32,
    },
}

impl AlignmentDirectional {
    /// Creates a continuous direction-aware alignment, mirroring
    /// Flutter's `AlignmentDirectional(x, y)`. Debug-asserts finite
    /// factors, like [`Alignment::custom`].
    #[must_use]
    pub const fn custom(x: f32, y: f32) -> Self {
        debug_assert!(
            x.is_finite() && y.is_finite(),
            "AlignmentDirectional factors must be finite"
        );
        Self::Custom { x, y }
    }

    /// Resolves the horizontal start/end component against `text_direction`.
    #[must_use]
    pub const fn resolve(self, text_direction: TextDirection) -> Alignment {
        let rtl = match text_direction {
            TextDirection::Ltr => false,
            TextDirection::Rtl => true,
        };
        match self {
            Self::TopStart => {
                if rtl {
                    Alignment::TopRight
                } else {
                    Alignment::TopLeft
                }
            }
            Self::TopCenter => Alignment::TopCenter,
            Self::TopEnd => {
                if rtl {
                    Alignment::TopLeft
                } else {
                    Alignment::TopRight
                }
            }
            Self::CenterStart => {
                if rtl {
                    Alignment::CenterRight
                } else {
                    Alignment::CenterLeft
                }
            }
            Self::Center => Alignment::Center,
            Self::CenterEnd => {
                if rtl {
                    Alignment::CenterLeft
                } else {
                    Alignment::CenterRight
                }
            }
            Self::BottomStart => {
                if rtl {
                    Alignment::BottomRight
                } else {
                    Alignment::BottomLeft
                }
            }
            Self::BottomCenter => Alignment::BottomCenter,
            Self::BottomEnd => {
                if rtl {
                    Alignment::BottomLeft
                } else {
                    Alignment::BottomRight
                }
            }
            Self::Custom { x, y } => Alignment::Custom {
                x: if rtl { -x } else { x },
                y,
            },
        }
    }
}

/// Aligns its children according to an [`Alignment`], equivalent to Flutter's
/// `Align`.
///
/// Flutter's `Align` expands to the incoming constraints when they are bounded
/// and shrink-wraps otherwise. Bevy cannot inspect the incoming bounds, so the
/// node fills its parent on both axes by default; override either axis with
/// [`Styled::width`]/[`Styled::height`] when shrink-wrapping is required.
///
/// Set [`Self::width_factor`]/[`Self::height_factor`] to size an axis to that
/// multiple of the child's extent at runtime (Flutter's
/// `Align(widthFactor: ..., heightFactor: ...)` shrink-wrap rule,
/// `rendering/shifted_box.dart` › `RenderAlign`), resolved one frame after
/// layout by `sync_sizing_boxes_system`.
pub struct Align {
    style: UiStyle,
    alignment: Alignment,
    width_factor: Option<f32>,
    height_factor: Option<f32>,
    children: Vec<AnyUiElement>,
}

impl Align {
    /// Creates an alignment container for `alignment`.
    ///
    /// A continuous [`Alignment::Custom`] positions the first child
    /// fractionally at runtime (absolute insets from
    /// [`Alignment::along_offset`]); discrete alignments are placed by
    /// Taffy's alignment keywords at spawn.
    #[must_use]
    pub fn new(alignment: Alignment) -> Self {
        Self {
            style: UiStyle {
                align_items: alignment.align_items(),
                justify_content: alignment.justify_content(),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..UiStyle::default()
            },
            alignment,
            width_factor: None,
            height_factor: None,
            children: Vec::new(),
        }
    }

    /// Sets the width multiple of the child, mirroring `Align.widthFactor`.
    ///
    /// The outer width becomes `factor * child width` (plus own
    /// padding/border, clamped to a definite parent), resolved by
    /// `sync_sizing_boxes_system` one frame after layout. An explicitly
    /// sized width wins and the factor is dropped for that axis.
    #[must_use]
    pub fn width_factor(mut self, factor: f32) -> Self {
        assert_align_factor(factor);
        self.width_factor = Some(non_negative_or(factor, 0.0));
        self
    }

    /// Sets the height multiple of the child, mirroring
    /// `Align.heightFactor`. See [`Self::width_factor`].
    #[must_use]
    pub fn height_factor(mut self, factor: f32) -> Self {
        assert_align_factor(factor);
        self.height_factor = Some(non_negative_or(factor, 0.0));
        self
    }
}

impl Default for Align {
    fn default() -> Self {
        Self::new(Alignment::default())
    }
}

impl Styled for Align {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Align {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Align {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            alignment,
            width_factor,
            height_factor,
            children,
        } = self;
        spawn_align_like(
            style,
            alignment,
            width_factor,
            height_factor,
            children,
            commands,
            parent,
        )
    }
}
