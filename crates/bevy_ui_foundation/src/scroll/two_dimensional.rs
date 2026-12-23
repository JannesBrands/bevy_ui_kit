//! Two-dimensional scroll composition (Flutter
//! `TwoDimensionalScrollable`, `widgets/two_dimensional_viewport.dart:140-205`;
//! found-scroll-sliver WP-9/FEHL-02, simplified).
//!
//! Compatibility composition: the two foundation views nested the
//! way any hand-nested pair nests, so wheel leftover forwarding
//! (innermost first, WP-5) already routes a vertical wheel over the
//! inner view to the outer one and a horizontal wheel to the inner
//! one.
//!
//! That is exactly the independent-two-axes behaviour the acceptance
//! tests pin. Continuous pointer drags/pans stay owned by the view
//! they started on; the true diagonal engine is the dedicated
//! viewport below.
//!
//! SCROLL-01: this nested composition is kept for FEHL-02 handle /
//! controller compatibility; the **true** single viewport engine is
//! [`super::two_dimensional_viewport::TwoDimensionalViewportView`]
//! (with [`super::two_dimensional_grid::TwoDimensionalGridView`] for
//! lazy fixed-cell grids).
//!
//! It owns independent diagonal cache geometry, per-vicinity lazy
//! child materialization, real 2D
//! [`ScrollMetricsSnapshot`](super::notifications::ScrollMetricsSnapshot)
//! and diagonal scrolling in one root.
//!
//! The nested pair still eagerly sizes one content block in both
//! axes (use the new engine for large 2D grids).
//!
//! [`ScrollView`]: super::view::ScrollView

use super::constants::MAX_HIERARCHY_DEPTH;
use super::control::ScrollHandle;
use super::control::ScrollTo;
use super::control::animate_scroll_to;
use super::control::jump_scroll_to;
use super::physics::ScrollAxis;
use super::physics::ScrollPhysics;
use super::state::ScrollViewState;
use super::view::ScrollView;
use crate::core::AnyUiElement;
use crate::core::IntoUiElement;
use crate::core::ParentElement;
use crate::core::Styled;
use crate::core::UiStyle;
use crate::motion::EasingCurve;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::message::MessageWriter;
use bevy::ecs::query::With;
use bevy::ecs::system::Commands;
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::ui::Val;

/// Marker on the outer (vertical) root of a
/// [`TwoDimensionalScrollView`].
///
/// [`sync_two_dimensional_handles_system`] reconciles the
/// [`TwoDimensionalHandles`] component from it. Inserted by the
/// builder at spawn; hosts composing the same nesting by hand may
/// insert it on their outer root to get the reconciled handles.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TwoDimensionalRoot;

/// The two scroll roots a [`TwoDimensionalScrollView`] composed.
///
/// Written onto the outer root by
/// [`sync_two_dimensional_handles_system`] on the first pass after
/// spawn (the builder spawns through `Commands` only, so the inner
/// entity — allocated inside the outer view's spawn — is
/// discovered by hierarchy walk, like the controller registry's
/// membership reconciliation).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TwoDimensionalHandles {
    /// The outer vertical scroll root (the entity the builder
    /// spawned; also the `TwoDimensionalScrollView` root itself).
    pub vertical: Entity,
    /// The inner horizontal scroll root inside the outer view's
    /// content wrapper.
    pub horizontal: Entity,
}

impl TwoDimensionalHandles {
    /// Handle driving the vertical (outer) view.
    #[must_use]
    pub const fn vertical_handle(self) -> ScrollHandle {
        ScrollHandle::new(self.vertical)
    }

    /// Handle driving the horizontal (inner) view.
    #[must_use]
    pub const fn horizontal_handle(self) -> ScrollHandle {
        ScrollHandle::new(self.horizontal)
    }
}

/// Queues a coupled instant jump of both axes.
///
/// FEHL-02's "gekoppeltes `ScrollTo`": `target.x` drives the
/// horizontal (inner) view, `target.y` the vertical (outer) one —
/// the same split [`TwoDimensionalScrollView::offsets`] spawns
/// with.
pub fn jump_two_dimensional_scroll_to(
    writer: &mut MessageWriter<ScrollTo>,
    handles: TwoDimensionalHandles,
    target: Vec2,
) {
    jump_scroll_to(
        writer,
        handles.horizontal_handle(),
        Vec2::new(target.x, 0.0),
    );
    jump_scroll_to(writer, handles.vertical_handle(), Vec2::new(0.0, target.y));
}

/// Queues a coupled animated scroll of both axes (see
/// [`jump_two_dimensional_scroll_to`]).
pub fn animate_two_dimensional_scroll_to(
    writer: &mut MessageWriter<ScrollTo>,
    handles: TwoDimensionalHandles,
    target: Vec2,
    duration_secs: f32,
    curve: EasingCurve,
) {
    animate_scroll_to(
        writer,
        handles.horizontal_handle(),
        Vec2::new(target.x, 0.0),
        duration_secs,
        curve,
    );
    animate_scroll_to(
        writer,
        handles.vertical_handle(),
        Vec2::new(0.0, target.y),
        duration_secs,
        curve,
    );
}

/// Reconciles [`TwoDimensionalHandles`] on every
/// [`TwoDimensionalRoot`].
///
/// Walks the root's subtree (bounded by the hierarchy-depth
/// guard) for the horizontal [`ScrollViewState`]
/// and writes the pair when it differs from the current component.
/// Registered by `UiFoundationPlugin` after
/// [`super::sync::sync_scroll_views_system`].
pub fn sync_two_dimensional_handles_system(
    mut commands: Commands,
    roots: Query<(Entity, Option<&TwoDimensionalHandles>), With<TwoDimensionalRoot>>,
    states: Query<&ScrollViewState>,
    children: Query<&Children>,
) {
    let mut inserts: Vec<(Entity, TwoDimensionalHandles)> = Vec::new();
    for (root, current) in &roots {
        let Some(horizontal) = find_horizontal_inner(root, &states, &children) else {
            continue;
        };
        let handles = TwoDimensionalHandles {
            vertical: root,
            horizontal,
        };
        if current != Some(&handles) {
            inserts.push((root, handles));
        }
    }
    for (root, handles) in inserts {
        commands.entity(root).insert(handles);
    }
}

/// Finds the first descendant (strictly below `root`) carrying a
/// horizontal [`ScrollViewState`], depth-first over `Children`.
fn find_horizontal_inner(
    root: Entity,
    states: &Query<&ScrollViewState>,
    children: &Query<&Children>,
) -> Option<Entity> {
    let mut stack: Vec<Entity> = children
        .get(root)
        .map_or(Vec::new(), |children| children.iter().copied().collect());
    let mut visited = 0_usize;
    while let Some(entity) = stack.pop() {
        visited += 1;
        if visited > MAX_HIERARCHY_DEPTH {
            break;
        }
        if states
            .get(entity)
            .is_ok_and(|state| state.axis == ScrollAxis::Horizontal)
        {
            return Some(entity);
        }
        if let Ok(children) = children.get(entity) {
            stack.extend(children.iter().copied());
        }
    }
    None
}

/// Fluent builder for the two-dimensional composition (see the
/// module docs for what this is and is not).
///
/// Holds the outer vertical and inner horizontal [`ScrollView`]
/// builders directly: [`Styled`] delegates to the outer root's
/// style (sizing the composition sizes the outer viewport; the
/// inner view stretches to its width), [`ParentElement`]
/// delegates to the inner view's content (the 2D block).
pub struct TwoDimensionalScrollView {
    /// Outer vertical view.
    vertical: ScrollView,
    /// Inner horizontal view holding the content.
    horizontal: ScrollView,
}

impl TwoDimensionalScrollView {
    /// Creates an empty two-dimensional composition.
    #[must_use]
    pub fn new() -> Self {
        Self {
            vertical: ScrollView::vertical(),
            horizontal: ScrollView::horizontal(),
        }
    }

    /// Sets the physics of both axes (Flutter
    /// `TwoDimensionalScrollable.physics` applied per offset).
    #[must_use]
    pub fn physics(mut self, physics: ScrollPhysics) -> Self {
        self.vertical = self.vertical.physics(physics);
        self.horizontal = self.horizontal.physics(physics);
        self
    }

    /// Sets only the outer (vertical) view's physics.
    #[must_use]
    pub fn vertical_physics(mut self, physics: ScrollPhysics) -> Self {
        self.vertical = self.vertical.physics(physics);
        self
    }

    /// Sets only the inner (horizontal) view's physics.
    #[must_use]
    pub fn horizontal_physics(mut self, physics: ScrollPhysics) -> Self {
        self.horizontal = self.horizontal.physics(physics);
        self
    }

    /// Pins both views' extents from one 2D viewport/content pair:
    /// the outer view gets `viewport` with content
    /// `(viewport.x, content.y)`, the inner view `viewport` with
    /// content `(content.x, viewport.y)` — like
    /// [`ScrollView::extents`] per axis, disabling auto-measure on
    /// both.
    #[must_use]
    pub fn extents(mut self, viewport: Vec2, content: Vec2) -> Self {
        self.vertical = self
            .vertical
            .extents(viewport, Vec2::new(viewport.x, content.y));
        self.horizontal = self
            .horizontal
            .extents(viewport, Vec2::new(content.x, viewport.y));
        self
    }

    /// Sets both axes' initial offsets: `offset.x` is the inner
    /// (horizontal) view's, `offset.y` the outer (vertical) one's.
    #[must_use]
    pub fn offsets(mut self, offset: Vec2) -> Self {
        self.vertical = self.vertical.offset(Vec2::new(0.0, offset.y));
        self.horizontal = self.horizontal.offset(Vec2::new(offset.x, 0.0));
        self
    }

    /// Sets the smallest legal offset on both views (WP-9;
    /// `offset.x` is the horizontal minimum, `offset.y` the
    /// vertical — the same split as [`Self::offsets`]).
    #[must_use]
    pub fn min_extent(mut self, min_extent: Vec2) -> Self {
        self.vertical = self.vertical.min_extent(min_extent);
        self.horizontal = self.horizontal.min_extent(min_extent);
        self
    }

    /// Sets the one-shot anchor placement fraction on both views
    /// (WP-9; see [`ScrollView::anchor`]).
    #[must_use]
    pub fn anchor(mut self, anchor: f32) -> Self {
        self.vertical = self.vertical.anchor(anchor);
        self.horizontal = self.horizontal.anchor(anchor);
        self
    }

    /// Enables or disables the built-in scrollbar overlay on both
    /// views.
    #[must_use]
    pub fn show_scrollbar(mut self, show: bool) -> Self {
        self.vertical = self.vertical.show_scrollbar(show);
        self.horizontal = self.horizontal.show_scrollbar(show);
        self
    }

    /// Pins the composition's outer size (shortcut for styling the
    /// outer root through [`Styled`]).
    #[must_use]
    pub fn size(mut self, width: Val, height: Val) -> Self {
        self.vertical.style_mut().width = width;
        self.vertical.style_mut().height = height;
        self
    }
}

impl Default for TwoDimensionalScrollView {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for TwoDimensionalScrollView {
    fn style_mut(&mut self) -> &mut UiStyle {
        self.vertical.style_mut()
    }
}

impl ParentElement for TwoDimensionalScrollView {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        self.horizontal.children_mut()
    }
}

impl IntoUiElement for TwoDimensionalScrollView {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            vertical,
            horizontal,
        } = self;
        // The inner view becomes the outer view's single content
        // child (it lands inside the outer content wrapper, so the
        // outer vertical scroll carries the whole 2D block and the
        // inner horizontal scroll pans it sideways — the FEHL-02
        // composition).
        let vertical = vertical.child(horizontal);
        let root = vertical.spawn_into(commands, parent);
        commands.entity(root).insert(TwoDimensionalRoot);
        root
    }
}
