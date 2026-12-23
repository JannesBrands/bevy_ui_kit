//! Core composition traits (`IntoUiElement`, `RenderOnce`, `Styled`, `ParentElement`),
//! type-erased child container (`AnyUiElement`), and reusable `UiStyle` descriptor.

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Commands, Query};
use bevy::math::Rect;
use bevy::picking::Pickable;
use bevy::ui::{
    AlignContent, AlignItems, AlignSelf, BackgroundColor, BorderColor, BorderRadius, BoxSizing,
    ComputedNode, Display, FlexDirection, FlexWrap, GridAutoFlow, GridPlacement, GridTrack,
    InlineDirection, JustifyContent, JustifyItems, JustifySelf, Node, Overflow, OverflowClipMargin,
    PositionType, RepeatedGridTrack, UiGlobalTransform, UiRect, Val, ZIndex,
};

use crate::display::UiOpacity;

/// Upper bound on ancestor walks over the `ChildOf` hierarchy.
///
/// Every foundation walk that climbs parents (portal root resolution,
/// scroll hierarchy searches, and similar) stops after this many
/// steps, so a corrupted hierarchy cycle degrades to a bounded no-op
/// instead of an unbounded loop. Real UI trees are far shallower.
pub const MAX_ANCESTOR_WALK: usize = 1024;

/// `entity` and its ancestors, nearest first, at most [`MAX_ANCESTOR_WALK`]
/// entities, so that a cycle in the hierarchy cannot loop forever.
pub fn self_and_ancestors(
    entity: Entity,
    parents: &Query<&ChildOf>,
) -> impl Iterator<Item = Entity> {
    core::iter::successors(Some(entity), |entity| {
        parents.get(*entity).ok().map(ChildOf::parent)
    })
    .take(MAX_ANCESTOR_WALK)
}

/// Collects `start` leaf-to-root over `ChildOf` links (`start` first,
/// root last), stopping at the first repeat (cycle guard) or when the
/// chain already holds more than `cap` entities. This is the exact
/// guard the focus/shortcut chain walks used before this helper existed.
///
/// On a corrupted cycle the chain ends at the entity before the repeat
/// instead of walking `cap` hops around the cycle.
#[must_use]
pub(crate) fn ancestor_chain(parents: &Query<&ChildOf>, start: Entity, cap: usize) -> Vec<Entity> {
    let mut chain: Vec<Entity> = Vec::new();
    let mut current = Some(start);
    while let Some(entity) = current {
        if chain.contains(&entity) || chain.len() > cap {
            break;
        }
        chain.push(entity);
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    chain
}

/// Depth of `entity` in the `ChildOf` hierarchy (0 at a root), counting
/// at most `cap` parent hops so a corrupted cycle terminates.
#[must_use]
pub(crate) fn hierarchy_depth(parents: &Query<&ChildOf>, entity: Entity, cap: usize) -> usize {
    let mut depth = 0_usize;
    let mut current = entity;
    for _ in 0..cap {
        match parents.get(current) {
            Ok(parent) => {
                depth += 1;
                current = parent.parent();
            }
            Err(_) => break,
        }
    }
    depth
}

/// Resolved logical-pixel rect of a laid-out UI node: the
/// `UiGlobalTransform` centre and `ComputedNode` size, both scaled by
/// `scale` (the node's inverse scale factor, or a caller-resolved
/// fallback — see [`logical_rect`]). Callers that historically used
/// their own sanitized scale keep passing it here unchanged.
#[must_use]
pub(crate) fn logical_rect_with_scale(
    computed: &ComputedNode,
    transform: &UiGlobalTransform,
    scale: f32,
) -> Rect {
    Rect::from_center_size(transform.translation * scale, computed.size() * scale)
}

/// Resolved logical-pixel rect using the node's own
/// `ComputedNode::inverse_scale_factor` field as the scale (no
/// fallback sanitisation — callers that need one use
/// [`logical_rect_with_scale`] with their resolved scale).
#[must_use]
pub(crate) fn logical_rect(computed: &ComputedNode, transform: &UiGlobalTransform) -> Rect {
    logical_rect_with_scale(computed, transform, computed.inverse_scale_factor)
}

thread_local! {
    /// Ambient text directions of the synchronous spawn recursion currently
    /// in flight on this thread (innermost last).
    ///
    /// [`Directionality`] pushes its direction here while it spawns its
    /// children. Deferred spawn paths ([`crate::layout::LayoutBuilder`],
    /// reactive builders) re-push the direction captured at their own
    /// spawn (WP-3/C01, the Bevy equivalent of Flutter's inherited
    /// `Directionality`, `packages/flutter/lib/src/widgets/basic.dart:177`).
    static SPAWN_DIRECTION_STACK: std::cell::RefCell<Vec<crate::layout::TextDirection>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// RAII guard keeping one ambient spawn direction pushed.
///
/// Dropping the guard pops the direction again — also during unwinding, so
/// a panicking widget spawn cannot leak a stale direction into later spawns
/// on the same thread. Bind it (`let _guard = …`) for the whole scope that
/// should see the direction; `let _ = …` would drop it immediately.
#[must_use = "the spawn-direction guard must stay alive for the guarded spawn scope"]
pub(crate) struct SpawnDirectionGuard;

impl Drop for SpawnDirectionGuard {
    fn drop(&mut self) {
        // `try_with` (not `with`): during thread teardown the storage may
        // already be destroyed while unwinding still runs this destructor.
        let _ = SPAWN_DIRECTION_STACK.try_with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}

/// Pushes `direction` as the ambient spawn direction until the returned
/// guard is dropped (see [`SpawnDirectionGuard`]).
pub(crate) fn push_spawn_direction(direction: crate::layout::TextDirection) -> SpawnDirectionGuard {
    SPAWN_DIRECTION_STACK.with(|stack| stack.borrow_mut().push(direction));
    SpawnDirectionGuard
}

/// Returns the ambient spawn direction of the synchronous spawn recursion
/// currently in flight on this thread, or `None` outside any
/// [`Directionality`](crate::layout::Directionality) scope.
///
/// This is the spawn-time equivalent of Flutter's `Directionality.maybeOf`
/// (`packages/flutter/lib/src/widgets/basic.dart:224`). Custom
/// [`IntoUiElement`] implementations can read it while spawning to
/// resolve their own start/end behaviour.
///
/// The value is only meaningful during a synchronous `spawn_into`
/// recursion; outside one it is always `None`.
#[must_use]
pub fn current_spawn_direction() -> Option<crate::layout::TextDirection> {
    SPAWN_DIRECTION_STACK.with(|stack| stack.borrow().last().copied())
}

/// Resolves the effective text direction for one widget spawn: an explicit
/// widget direction always wins, then the ambient
/// [`current_spawn_direction`], then [`TextDirection::Ltr`](crate::layout::TextDirection::Ltr)
/// as the documented fallback.
///
/// Flutter asserts when a direction is required but no `Directionality`
/// ancestor exists (`Directionality.of`, `widgets/basic.dart:202`).
///
/// These widgets deliberately do not assert. Standalone widget spawns
/// outside any `Directionality` subtree are legitimate in Bevy, and the
/// LTR fallback matches their previous behaviour (WP-3/C01).
#[must_use]
pub(crate) fn resolve_spawn_direction(
    explicit: Option<crate::layout::TextDirection>,
) -> crate::layout::TextDirection {
    explicit
        .or_else(current_spawn_direction)
        .unwrap_or(crate::layout::TextDirection::Ltr)
}

/// Runs `run` with `direction` pushed as the ambient spawn direction when
/// it is `Some`, and without touching the ambient stack when it is `None`
/// (the surrounding context — normally none during a system run — then
/// applies unchanged).
pub(crate) fn with_spawn_direction<R>(
    direction: Option<crate::layout::TextDirection>,
    run: impl FnOnce() -> R,
) -> R {
    match direction {
        Some(direction) => {
            let _guard = push_spawn_direction(direction);
            run()
        }
        None => run(),
    }
}

/// Reusable styling descriptor applied by [`Styled`] builders onto Bevy UI nodes.
///
/// The layout fields mirror every field of Bevy's `Node` (Bevy 0.20):
/// [`Self::to_node`] writes each field explicitly with no `..Default`
/// fallback, so a future upstream `Node` field fails to compile here
/// instead of silently dropping.
///
/// The trailing visual fields (`background`, `border_color`,
/// `opacity`, `z_index`, `pickable_ignore`) are foundation extras
/// that map onto separate components at spawn, not `Node` fields.
#[derive(Debug, Clone, PartialEq)]
pub struct UiStyle {
    /// Display mode (`Flex`, `Grid`, `Block`, `None`).
    pub display: Display,
    /// Whether `width`/`height` describe the border box or the content box.
    pub box_sizing: BoxSizing,
    /// Positioning mode (`Relative` or `Absolute`).
    pub position_type: PositionType,
    /// Top inset when positioned.
    pub top: Val,
    /// Right inset when positioned.
    pub right: Val,
    /// Bottom inset when positioned.
    pub bottom: Val,
    /// Left inset when positioned.
    pub left: Val,
    /// Preferred width.
    pub width: Val,
    /// Preferred height.
    pub height: Val,
    /// Minimum width.
    pub min_width: Val,
    /// Minimum height.
    pub min_height: Val,
    /// Maximum width.
    pub max_width: Val,
    /// Maximum height.
    pub max_height: Val,
    /// Aspect ratio (`width / height`), if constrained.
    pub aspect_ratio: Option<f32>,
    /// Inner padding.
    pub padding: UiRect,
    /// Outer margin.
    pub margin: UiRect,
    /// Border thickness.
    pub border: UiRect,
    /// Corner radii.
    pub border_radius: BorderRadius,
    /// Flex direction.
    pub flex_direction: FlexDirection,
    /// Flex wrapping behavior.
    pub flex_wrap: FlexWrap,
    /// Flex grow factor.
    pub flex_grow: f32,
    /// Flex shrink factor.
    pub flex_shrink: f32,
    /// Flex basis.
    pub flex_basis: Val,
    /// Cross-axis alignment of children.
    pub align_items: AlignItems,
    /// Inline-axis alignment of grid items within their grid areas
    /// (no effect on flex containers).
    pub justify_items: JustifyItems,
    /// Main-axis justification of children.
    pub justify_content: JustifyContent,
    /// Distribution of flex lines / grid rows within the container.
    pub align_content: AlignContent,
    /// Inline axis direction (`Ltr` or `Rtl`) used to resolve
    /// start/end and flex-start/flex-end against the writing mode.
    pub direction: InlineDirection,
    /// Self alignment override.
    pub align_self: AlignSelf,
    /// Inline-axis self justification within the grid area (`Auto`
    /// inherits the parent's `justify_items`).
    pub justify_self: JustifySelf,
    /// Vertical gap between rows.
    pub row_gap: Val,
    /// Horizontal gap between columns.
    pub column_gap: Val,
    /// Overflow clipping / scrolling axes.
    pub overflow: Overflow,
    /// Logical-pixel space reserved for scrollbars on scroll/auto axes.
    pub scrollbar_width: f32,
    /// Bounds used to determine where clipped content is cut.
    pub overflow_clip_margin: OverflowClipMargin,
    /// Placement flow for automatically placed grid items.
    pub grid_auto_flow: GridAutoFlow,
    /// Explicit grid row tracks.
    pub grid_template_rows: Vec<RepeatedGridTrack>,
    /// Explicit grid column tracks.
    pub grid_template_columns: Vec<RepeatedGridTrack>,
    /// Sizes of implicitly created grid rows.
    pub grid_auto_rows: Vec<GridTrack>,
    /// Sizes of implicitly created grid columns.
    pub grid_auto_columns: Vec<GridTrack>,
    /// Grid row start and span of this item.
    pub grid_row: GridPlacement,
    /// Grid column start and span of this item.
    pub grid_column: GridPlacement,
    /// Optional fill color.
    pub background: Option<Color>,
    /// Optional border color.
    pub border_color: Option<Color>,
    /// Optional local opacity clamped to `0.0..=1.0`.
    pub opacity: Option<f32>,
    /// Optional explicit stacking order.
    pub z_index: Option<ZIndex>,
    /// Whether pointer picking passes through this node.
    pub pickable_ignore: bool,
}

impl Default for UiStyle {
    fn default() -> Self {
        Self {
            display: Display::Flex,
            box_sizing: BoxSizing::DEFAULT,
            position_type: PositionType::Relative,
            top: Val::Auto,
            right: Val::Auto,
            bottom: Val::Auto,
            left: Val::Auto,
            width: Val::Auto,
            height: Val::Auto,
            min_width: Val::Auto,
            min_height: Val::Auto,
            max_width: Val::Auto,
            max_height: Val::Auto,
            aspect_ratio: None,
            padding: UiRect::ZERO,
            margin: UiRect::ZERO,
            border: UiRect::ZERO,
            border_radius: BorderRadius::ZERO,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::NoWrap,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: Val::Auto,
            align_items: AlignItems::Default,
            justify_items: JustifyItems::DEFAULT,
            justify_content: JustifyContent::Default,
            align_content: AlignContent::DEFAULT,
            direction: InlineDirection::Ltr,
            align_self: AlignSelf::Auto,
            justify_self: JustifySelf::DEFAULT,
            row_gap: Val::Px(0.0),
            column_gap: Val::Px(0.0),
            overflow: Overflow::DEFAULT,
            scrollbar_width: 0.0,
            overflow_clip_margin: OverflowClipMargin::DEFAULT,
            grid_auto_flow: GridAutoFlow::DEFAULT,
            grid_template_rows: Vec::new(),
            grid_template_columns: Vec::new(),
            grid_auto_rows: Vec::new(),
            grid_auto_columns: Vec::new(),
            grid_row: GridPlacement::DEFAULT,
            grid_column: GridPlacement::DEFAULT,
            background: None,
            border_color: None,
            opacity: None,
            z_index: None,
            pickable_ignore: false,
        }
    }
}

impl UiStyle {
    /// Converts layout properties into a Bevy [`Node`].
    ///
    /// Every `Node` field is written explicitly (no `..Default`
    /// fallback): if Bevy adds a layout field, this literal stops
    /// compiling until the field is mirrored on [`UiStyle`], so new
    /// fields can never be silently lost on the way through.
    #[must_use]
    pub fn to_node(&self) -> Node {
        Node {
            display: self.display,
            box_sizing: self.box_sizing,
            position_type: self.position_type,
            overflow: self.overflow,
            scrollbar_width: self.scrollbar_width,
            overflow_clip_margin: self.overflow_clip_margin,
            left: self.left,
            right: self.right,
            top: self.top,
            bottom: self.bottom,
            width: self.width,
            height: self.height,
            min_width: self.min_width,
            min_height: self.min_height,
            max_width: self.max_width,
            max_height: self.max_height,
            aspect_ratio: self.aspect_ratio,
            align_items: self.align_items,
            justify_items: self.justify_items,
            align_self: self.align_self,
            justify_self: self.justify_self,
            align_content: self.align_content,
            justify_content: self.justify_content,
            direction: self.direction,
            margin: self.margin,
            padding: self.padding,
            border: self.border,
            border_radius: self.border_radius,
            flex_direction: self.flex_direction,
            flex_wrap: self.flex_wrap,
            flex_grow: self.flex_grow,
            flex_shrink: self.flex_shrink,
            flex_basis: self.flex_basis,
            row_gap: self.row_gap,
            column_gap: self.column_gap,
            grid_auto_flow: self.grid_auto_flow,
            grid_template_rows: self.grid_template_rows.clone(),
            grid_template_columns: self.grid_template_columns.clone(),
            grid_auto_rows: self.grid_auto_rows.clone(),
            grid_auto_columns: self.grid_auto_columns.clone(),
            grid_row: self.grid_row,
            grid_column: self.grid_column,
        }
    }

    /// Clamps `opacity` into `0.0..=1.0`, falling back to `1.0` for non-finite values.
    #[must_use]
    pub const fn sanitize_opacity(opacity: f32) -> f32 {
        crate::numeric::clamp_or(opacity, 0.0, 1.0, 1.0)
    }

    /// Spawns a base Bevy UI entity configured from this style, attaching it to `parent` if given.
    pub fn spawn_node_entity(&self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let mut entity = commands.spawn(self.to_node());
        if let Some(parent_entity) = parent {
            entity.insert(ChildOf(parent_entity));
        }
        if let Some(bg) = self.background {
            entity.insert(BackgroundColor(bg));
        }
        if let Some(border_color) = self.border_color {
            entity.insert(BorderColor::all(border_color));
        }
        if let Some(z) = self.z_index {
            entity.insert(z);
        }
        if self.pickable_ignore {
            entity.insert(Pickable::IGNORE);
        }
        if let Some(opacity) = self.opacity {
            // Materialize the styled opacity like the display/motion helper
            // `attach_local_opacity` does: re-inserting the same component
            // with the same value from those widgets is an idempotent
            // replacement, never a double attenuation.
            entity.insert(UiOpacity(Self::sanitize_opacity(opacity)));
        }
        entity.id()
    }
}

/// Core conversion trait implemented by every composable UI primitive and recipe.
pub trait IntoUiElement: Sized + 'static {
    /// Spawns this element (and any descendants) into the Bevy world, optionally
    /// parented under `parent`, returning the root [`Entity`].
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity;

    /// Converts this element into a type-erased [`AnyUiElement`] for heterogeneous child lists.
    #[must_use]
    fn into_any(self) -> AnyUiElement {
        AnyUiElement::new(self)
    }
}

/// Stateless component recipe (modeled on `gpui-kit`'s `RenderOnce`).
///
/// Types implementing [`RenderOnce`] describe their UI tree purely from value fields
/// with zero runtime entity-store overhead.
pub trait RenderOnce: Sized + 'static {
    /// Concrete element produced by [`Self::render`].
    type Output: IntoUiElement;

    /// Builds the UI subtree for this stateless component.
    #[must_use]
    fn render(self) -> Self::Output;

    /// Spawns the rendered output directly into `commands`.
    fn spawn_once(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        self.render().spawn_into(commands, parent)
    }
}

/// Boxed spawn callback used by [`AnyUiElement`].
type SpawnFn = Box<dyn FnOnce(&mut Commands, Option<Entity>) -> Entity>;

/// Type-erased UI element allowing heterogeneous children in [`ParentElement::child`].
pub struct AnyUiElement {
    /// Erased spawn closure for the wrapped element.
    spawn_fn: SpawnFn,
}

impl AnyUiElement {
    /// Wraps any [`IntoUiElement`] into a type-erased [`AnyUiElement`].
    #[must_use]
    pub fn new(element: impl IntoUiElement) -> Self {
        Self {
            spawn_fn: Box::new(move |commands, parent| element.spawn_into(commands, parent)),
        }
    }

    /// Creates an [`AnyUiElement`] from a custom spawn closure.
    #[must_use]
    pub fn from_fn(
        spawn_fn: impl FnOnce(&mut Commands, Option<Entity>) -> Entity + 'static,
    ) -> Self {
        Self {
            spawn_fn: Box::new(spawn_fn),
        }
    }
}

impl IntoUiElement for AnyUiElement {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        (self.spawn_fn)(commands, parent)
    }

    fn into_any(self) -> AnyUiElement {
        self
    }
}

/// Sanitizes a non-negative logical-pixel extent for a [`Styled`] setter:
/// invalid values (negative, non-finite) clamp to `0.0` and assert in debug
/// builds, mirroring Flutter's debug asserts on negative sizes/insets.
fn sanitize_non_negative_px(value: f32, name: &str) -> f32 {
    debug_assert!(
        value.is_finite() && value >= 0.0,
        "Styled {name} must be finite and >= 0.0, got {value}"
    );
    crate::numeric::non_negative_or(value, 0.0)
}

/// Sanitizes a margin extent: finite negative margins are legitimate layout
/// input and pass through untouched, non-finite values fall back to `0.0`
/// (asserted in debug builds).
///
/// Negative margins are a deliberate Bevy/`Taffy` extension, not
/// Flutter parity: Flutter asserts `margin.isNonNegative` in the
/// `Container` constructor (`widgets/container.dart:271`).
///
/// Ported Flutter containers therefore never overlap their neighbours
/// via margins, while this crate's `margin` setter (and `Taffy`'s
/// negative margins generally) may. Code translated 1:1 from Flutter
/// should keep margins non-negative; the freedom exists for
/// Bevy-native layouts.
fn sanitize_margin_px(value: f32) -> f32 {
    debug_assert!(
        value.is_finite(),
        "Styled margin must be finite (negative values are allowed), got {value}"
    );
    crate::numeric::finite_or(value, 0.0)
}

/// Chainable layout and visual styling methods (`gpui-kit` / Flutter ergonomics).
pub trait Styled: Sized {
    /// Mutable access to the underlying [`UiStyle`].
    fn style_mut(&mut self) -> &mut UiStyle;

    /// Sets explicit width.
    #[must_use]
    fn width(mut self, width: Val) -> Self {
        self.style_mut().width = width;
        self
    }

    /// Sets explicit width in logical pixels.
    ///
    /// Negative or non-finite values clamp to `0.0` (asserted in debug).
    #[must_use]
    fn w_px(self, px: f32) -> Self {
        self.width(Val::Px(sanitize_non_negative_px(px, "width")))
    }

    /// Sets width to `100%`.
    #[must_use]
    fn w_full(self) -> Self {
        self.width(Val::Percent(100.0))
    }

    /// Sets explicit height.
    #[must_use]
    fn height(mut self, height: Val) -> Self {
        self.style_mut().height = height;
        self
    }

    /// Sets explicit height in logical pixels.
    ///
    /// Negative or non-finite values clamp to `0.0` (asserted in debug).
    #[must_use]
    fn h_px(self, px: f32) -> Self {
        self.height(Val::Px(sanitize_non_negative_px(px, "height")))
    }

    /// Sets height to `100%`.
    #[must_use]
    fn h_full(self) -> Self {
        self.height(Val::Percent(100.0))
    }

    /// Sets both width and height in logical pixels.
    #[must_use]
    fn size_px(self, width: f32, height: f32) -> Self {
        self.w_px(width).h_px(height)
    }

    /// Sets width and height to `100%`.
    #[must_use]
    fn size_full(self) -> Self {
        self.w_full().h_full()
    }

    /// Sets minimum width and height in logical pixels.
    ///
    /// Negative or non-finite values clamp to `0.0` (asserted in debug).
    #[must_use]
    fn min_size_px(mut self, width: f32, height: f32) -> Self {
        let style = self.style_mut();
        style.min_width = Val::Px(sanitize_non_negative_px(width, "min_width"));
        style.min_height = Val::Px(sanitize_non_negative_px(height, "min_height"));
        self
    }

    /// Sets uniform padding on all four sides in logical pixels.
    ///
    /// Negative or non-finite values clamp to `0.0` (asserted in debug).
    #[must_use]
    fn padding(mut self, px: f32) -> Self {
        self.style_mut().padding = UiRect::all(Val::Px(sanitize_non_negative_px(px, "padding")));
        self
    }

    /// Sets horizontal (`x`) and vertical (`y`) padding in logical pixels.
    ///
    /// Negative or non-finite values clamp to `0.0` (asserted in debug).
    #[must_use]
    fn padding_xy(mut self, x: f32, y: f32) -> Self {
        let x = sanitize_non_negative_px(x, "padding_x");
        let y = sanitize_non_negative_px(y, "padding_y");
        self.style_mut().padding = UiRect::axes(Val::Px(x), Val::Px(y));
        self
    }

    /// Sets explicit padding rect.
    #[must_use]
    fn padding_rect(mut self, rect: UiRect) -> Self {
        self.style_mut().padding = rect;
        self
    }

    /// Sets uniform margin on all four sides in logical pixels.
    ///
    /// Finite negative margins are legitimate and pass through; non-finite
    /// values fall back to `0.0` (asserted in debug).
    ///
    /// Negative margins are a documented Bevy extension: Flutter's
    /// `Container` asserts non-negative margins
    /// (`widgets/container.dart:271`).
    #[must_use]
    fn margin(mut self, px: f32) -> Self {
        self.style_mut().margin = UiRect::all(Val::Px(sanitize_margin_px(px)));
        self
    }

    /// Sets both row and column gap in logical pixels.
    ///
    /// Negative or non-finite values clamp to `0.0` (asserted in debug).
    #[must_use]
    fn gap(mut self, px: f32) -> Self {
        let px = sanitize_non_negative_px(px, "gap");
        let style = self.style_mut();
        style.row_gap = Val::Px(px);
        style.column_gap = Val::Px(px);
        self
    }

    /// Sets flex grow factor.
    ///
    /// Negative or non-finite values clamp to `0.0` (asserted in debug),
    /// so an invalid factor can never reach Taffy unsanitized.
    #[must_use]
    fn flex_grow(mut self, grow: f32) -> Self {
        self.style_mut().flex_grow = sanitize_non_negative_px(grow, "flex_grow");
        self
    }

    /// Sets cross-axis alignment of children.
    #[must_use]
    fn align_items(mut self, align: AlignItems) -> Self {
        self.style_mut().align_items = align;
        self
    }

    /// Sets main-axis justification of children.
    #[must_use]
    fn justify_content(mut self, justify: JustifyContent) -> Self {
        self.style_mut().justify_content = justify;
        self
    }

    /// Sets the inline-axis alignment of grid items within their areas.
    #[must_use]
    fn justify_items(mut self, justify: JustifyItems) -> Self {
        self.style_mut().justify_items = justify;
        self
    }

    /// Sets this item's inline-axis self justification within its grid area.
    #[must_use]
    fn justify_self(mut self, justify: JustifySelf) -> Self {
        self.style_mut().justify_self = justify;
        self
    }

    /// Sets the distribution of flex lines / grid rows in the container.
    #[must_use]
    fn align_content(mut self, align: AlignContent) -> Self {
        self.style_mut().align_content = align;
        self
    }

    /// Sets the inline axis direction (`Ltr`/`Rtl`) for this node.
    ///
    /// Widgets with their own inherent `direction` setter (a different
    /// domain type) keep resolving to that inherent method; this trait
    /// method is reachable for every other [`Styled`] widget.
    #[must_use]
    fn direction(mut self, direction: InlineDirection) -> Self {
        self.style_mut().direction = direction;
        self
    }

    /// Sets whether width/height describe the border box or content box.
    #[must_use]
    fn box_sizing(mut self, box_sizing: BoxSizing) -> Self {
        self.style_mut().box_sizing = box_sizing;
        self
    }

    /// Sets this grid item's column placement (start and span).
    #[must_use]
    fn grid_column(mut self, placement: GridPlacement) -> Self {
        self.style_mut().grid_column = placement;
        self
    }

    /// Sets this grid item's row placement (start and span).
    #[must_use]
    fn grid_row(mut self, placement: GridPlacement) -> Self {
        self.style_mut().grid_row = placement;
        self
    }

    /// Sets background fill color.
    #[must_use]
    fn bg(mut self, color: Color) -> Self {
        self.style_mut().background = Some(color);
        self
    }

    /// Sets uniform border width in logical pixels and border color.
    ///
    /// Negative or non-finite widths clamp to `0.0` (asserted in debug).
    #[must_use]
    fn border(mut self, width_px: f32, color: Color) -> Self {
        let width_px = sanitize_non_negative_px(width_px, "border_width");
        let style = self.style_mut();
        style.border = UiRect::all(Val::Px(width_px));
        style.border_color = Some(color);
        self
    }

    /// Sets uniform corner radius in logical pixels.
    ///
    /// Negative or non-finite radii clamp to `0.0` (asserted in debug).
    #[must_use]
    fn rounded(mut self, radius_px: f32) -> Self {
        let radius_px = sanitize_non_negative_px(radius_px, "border_radius");
        self.style_mut().border_radius = BorderRadius::all(Val::Px(radius_px));
        self
    }

    /// Sets local opacity (clamped to `0.0..=1.0`).
    #[must_use]
    fn opacity(mut self, opacity: f32) -> Self {
        self.style_mut().opacity = Some(UiStyle::sanitize_opacity(opacity));
        self
    }

    /// Sets an explicit [`ZIndex`].
    #[must_use]
    fn z_index(mut self, z: i32) -> Self {
        self.style_mut().z_index = Some(ZIndex(z));
        self
    }

    /// Marks the node with [`Pickable::IGNORE`] so pointer events pass through.
    #[must_use]
    fn pickable_ignore(mut self) -> Self {
        self.style_mut().pickable_ignore = true;
        self
    }
}

/// Chainable child composition trait (modeled on `gpui-kit`'s `ParentElement`).
pub trait ParentElement: Sized {
    /// Mutable access to the queued child list.
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement>;

    /// Appends a single child element.
    #[must_use]
    fn child(mut self, child: impl IntoUiElement) -> Self {
        self.children_mut().push(child.into_any());
        self
    }

    /// Appends an iterator of child elements.
    #[must_use]
    fn children<I, E>(mut self, children: I) -> Self
    where
        I: IntoIterator<Item = E>,
        E: IntoUiElement,
    {
        self.children_mut()
            .extend(children.into_iter().map(IntoUiElement::into_any));
        self
    }

    /// Conditionally transforms `self` when `condition` is `true`.
    #[must_use]
    fn when(self, condition: bool, f: impl FnOnce(Self) -> Self) -> Self {
        if condition { f(self) } else { self }
    }

    /// Conditionally transforms `self` when `option` is `Some(value)`.
    #[must_use]
    fn when_some<T>(self, option: Option<T>, f: impl FnOnce(Self, T) -> Self) -> Self {
        if let Some(value) = option {
            f(self, value)
        } else {
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_ANCESTOR_WALK, self_and_ancestors};
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::world::World;

    #[test]
    fn self_and_ancestors_yields_entity_then_ancestors_nearest_first() {
        let mut world = World::new();
        let root = world.spawn_empty().id();
        let middle = world.spawn(ChildOf(root)).id();
        let leaf = world.spawn(ChildOf(middle)).id();
        let mut parents = world.query::<&ChildOf>();
        let ancestors: Vec<_> = self_and_ancestors(leaf, &parents.query(&world)).collect();
        assert_eq!(ancestors, vec![leaf, middle, root]);
    }

    #[test]
    fn self_and_ancestors_stops_at_the_walk_bound() {
        let mut world = World::new();
        let root = world.spawn_empty().id();
        let mut current = root;
        for _ in 0..=MAX_ANCESTOR_WALK {
            current = world.spawn(ChildOf(current)).id();
        }
        let mut parents = world.query::<&ChildOf>();
        let ancestors: Vec<_> = self_and_ancestors(current, &parents.query(&world)).collect();
        assert_eq!(ancestors.len(), MAX_ANCESTOR_WALK);
        assert_eq!(ancestors.first(), Some(&current));
        assert!(!ancestors.contains(&root));
    }
}
