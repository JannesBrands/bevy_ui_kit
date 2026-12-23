//! `SafeArea` insets and sync system.

use super::non_negative_or;
use super::padding_delta::{
    PaddingDeltaLayer, PaddingDeltaSource, cleanup_padding_delta_layers, split_padding_addition,
    sync_padding_delta_layer,
};
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use crate::media_query::MediaQueryDataComponent;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::Without;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Local, Query, Res};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::ui::{Node, UiRect as BevyUiRect, Val};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Insets read from the platform's obstructed screen regions.
///
/// This is a Bevy [`Resource`]; insert it once so [`sync_safe_area_system`] can
/// apply the insets to every [`SafeAreaNode`]. Each value is clamped to `>= 0.0`
/// by the constructors, [`Self::set`], and the sync system (which also defends
/// against direct field writes).
#[derive(Debug, Clone, Copy, PartialEq, Default, Resource)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct SafeAreaInsets {
    /// Inset from the top edge, in logical pixels.
    pub top: f32,
    /// Inset from the right edge, in logical pixels.
    pub right: f32,
    /// Inset from the bottom edge, in logical pixels.
    pub bottom: f32,
    /// Inset from the left edge, in logical pixels.
    pub left: f32,
}

impl SafeAreaInsets {
    /// Creates insets from explicit edge values, clamping each to `>= 0.0`.
    #[must_use]
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top: non_negative_or(top, 0.0),
            right: non_negative_or(right, 0.0),
            bottom: non_negative_or(bottom, 0.0),
            left: non_negative_or(left, 0.0),
        }
    }

    /// Creates uniform insets on all four edges, clamped to `>= 0.0`.
    #[must_use]
    pub const fn all(padding: f32) -> Self {
        Self::new(padding, padding, padding, padding)
    }

    /// Creates uniform insets on all four edges, clamped to `>= 0.0`.
    ///
    /// Naming alias of [`Self::all`]: the name the Md3 viewport
    /// context's inset type carried before it became a type alias of
    /// this foundation type (WP-10), kept so existing `uniform(...)`
    /// call sites keep compiling unchanged.
    #[must_use]
    pub const fn uniform(inset_dp: f32) -> Self {
        Self::all(inset_dp)
    }

    /// Returns a sanitised copy (every edge clamped to `>= 0.0`,
    /// non-finite edges to `0.0`) for values built by direct field
    /// writes that bypassed [`Self::new`].
    #[must_use]
    pub const fn sanitized(self) -> Self {
        Self::new(self.top, self.right, self.bottom, self.left)
    }

    /// Returns the combined horizontal inset (`left + right`).
    #[must_use]
    pub const fn horizontal(self) -> f32 {
        self.left + self.right
    }

    /// Returns the combined vertical inset (`top + bottom`).
    #[must_use]
    pub const fn vertical(self) -> f32 {
        self.top + self.bottom
    }

    /// Returns `true` when every edge is zero.
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.top == 0.0 && self.right == 0.0 && self.bottom == 0.0 && self.left == 0.0
    }

    /// Replaces all four insets, clamping each to `>= 0.0`.
    pub const fn set(&mut self, top: f32, right: f32, bottom: f32, left: f32) {
        self.top = non_negative_or(top, 0.0);
        self.right = non_negative_or(right, 0.0);
        self.bottom = non_negative_or(bottom, 0.0);
        self.left = non_negative_or(left, 0.0);
    }
}

/// Full platform insets before transient UI shrank them (Flutter's
/// `MediaQuery.viewPadding`).
///
/// This is a Bevy [`Resource`] like [`SafeAreaInsets`]; Bevy/winit has
/// no OS source for it on desktop, so hosts fill it.
///
/// A [`SafeAreaNode`] with `maintain_bottom_view_padding` reads its bottom
/// edge from here instead of from [`SafeAreaInsets`], mirroring Flutter's
/// `SafeArea.maintainBottomViewPadding` (`widgets/safe_area.dart:117-119`):
/// the bar keeps its bottom inset while the keyboard is open, where the
/// plain padding (`viewPadding - viewInsets`) has already collapsed.
#[derive(Debug, Clone, Copy, PartialEq, Default, Resource)]
pub struct ViewPaddingInsets {
    /// Inset from the top edge, in logical pixels.
    pub top: f32,
    /// Inset from the right edge, in logical pixels.
    pub right: f32,
    /// Inset from the bottom edge, in logical pixels.
    pub bottom: f32,
    /// Inset from the left edge, in logical pixels.
    pub left: f32,
}

impl ViewPaddingInsets {
    /// Creates insets from explicit edge values, clamping each to `>= 0.0`.
    #[must_use]
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top: non_negative_or(top, 0.0),
            right: non_negative_or(right, 0.0),
            bottom: non_negative_or(bottom, 0.0),
            left: non_negative_or(left, 0.0),
        }
    }

    /// Creates uniform insets on all four edges, clamped to `>= 0.0`.
    #[must_use]
    pub const fn all(padding: f32) -> Self {
        Self::new(padding, padding, padding, padding)
    }

    /// Replaces all four insets, clamping each to `>= 0.0`.
    pub const fn set(&mut self, top: f32, right: f32, bottom: f32, left: f32) {
        self.top = non_negative_or(top, 0.0);
        self.right = non_negative_or(right, 0.0);
        self.bottom = non_negative_or(bottom, 0.0);
        self.left = non_negative_or(left, 0.0);
    }
}

/// Transient system-UI insets such as the software keyboard (Flutter's
/// `MediaQuery.viewInsets`).
///
/// This is a Bevy [`Resource`] like [`SafeAreaInsets`] and
/// [`ViewPaddingInsets`]; Bevy/winit has no OS source for keyboard insets
/// on desktop, so hosts fill it.
///
/// [`sync_safe_area_system`] derives the usable padding as
/// `max(0, basis - view_insets)` per edge, where the basis is
/// [`ViewPaddingInsets`], falling back to the legacy [`SafeAreaInsets`]
/// value while no view padding is driven.
///
/// This is Flutter's `MediaQuery.padding` derivation
/// (`widgets/media_query.dart`: "padding is calculated by taking
/// `max(0.0, viewPadding - viewInsets)`").
///
/// The resource itself is never rewritten by the sync, so closing the
/// keyboard restores the full padding on its own.
#[derive(Debug, Clone, Copy, PartialEq, Default, Resource)]
pub struct ViewInsets {
    /// Inset from the top edge, in logical pixels.
    pub top: f32,
    /// Inset from the right edge, in logical pixels.
    pub right: f32,
    /// Inset from the bottom edge, in logical pixels.
    pub bottom: f32,
    /// Inset from the left edge, in logical pixels.
    pub left: f32,
}

impl ViewInsets {
    /// Creates insets from explicit edge values, clamping each to `>= 0.0`.
    #[must_use]
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top: non_negative_or(top, 0.0),
            right: non_negative_or(right, 0.0),
            bottom: non_negative_or(bottom, 0.0),
            left: non_negative_or(left, 0.0),
        }
    }

    /// Creates uniform insets on all four edges, clamped to `>= 0.0`.
    #[must_use]
    pub const fn all(insets: f32) -> Self {
        Self::new(insets, insets, insets, insets)
    }

    /// Replaces all four insets, clamping each to `>= 0.0`.
    pub const fn set(&mut self, top: f32, right: f32, bottom: f32, left: f32) {
        self.top = non_negative_or(top, 0.0);
        self.right = non_negative_or(right, 0.0);
        self.bottom = non_negative_or(bottom, 0.0);
        self.left = non_negative_or(left, 0.0);
    }
}

/// Returns a sanitised copy of `insets` (every edge clamped to `>= 0.0`,
/// non-finite edges to `0.0`) for values built by direct field writes.
const fn sanitized_insets(insets: SafeAreaInsets) -> SafeAreaInsets {
    insets.sanitized()
}

/// Returns `true` when every edge of `insets` is zero. `insets` must
/// already be sanitised.
const fn insets_are_zero(insets: SafeAreaInsets) -> bool {
    insets.is_zero()
}

/// Derives Flutter's `MediaQuery.padding` from a view-padding `basis`
/// and transient `view_insets`: `max(0, basis - view_insets)` per edge
/// (`widgets/media_query.dart`, padding derivation). Both inputs must
/// already be sanitised.
const fn derived_padding(basis: SafeAreaInsets, view_insets: SafeAreaInsets) -> SafeAreaInsets {
    SafeAreaInsets::new(
        (basis.top - view_insets.top).max(0.0),
        (basis.right - view_insets.right).max(0.0),
        (basis.bottom - view_insets.bottom).max(0.0),
        (basis.left - view_insets.left).max(0.0),
    )
}

/// Per-edge values, mirroring the shape of Bevy's `UiRect`.
///
/// Bevy's own `UiRect` is fixed to [`Val`] components, so this generic
/// counterpart carries flag sets such as the `UiRect<bool>` edge opt-ins of
/// [`SafeAreaNode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct UiRect<T> {
    /// Left edge value.
    pub left: T,
    /// Right edge value.
    pub right: T,
    /// Top edge value.
    pub top: T,
    /// Bottom edge value.
    pub bottom: T,
}

impl<T> UiRect<T> {
    /// Creates per-edge values from explicit edges.
    #[must_use]
    pub const fn new(left: T, right: T, top: T, bottom: T) -> Self {
        Self {
            left,
            right,
            top,
            bottom,
        }
    }
}

impl<T: Copy> UiRect<T> {
    /// Creates per-edge values with every edge set to `value`.
    #[must_use]
    pub const fn all(value: T) -> Self {
        Self {
            left: value,
            right: value,
            top: value,
            bottom: value,
        }
    }

    /// Creates per-edge values from a horizontal (`left`/`right`) and a
    /// vertical (`top`/`bottom`) value.
    #[must_use]
    pub const fn axes(horizontal: T, vertical: T) -> Self {
        Self {
            left: horizontal,
            right: horizontal,
            top: vertical,
            bottom: vertical,
        }
    }
}

/// Marks a node whose padding is driven by [`SafeAreaInsets`].
///
/// [`Self::edges`] opts a single edge into safe-area padding. All edges are
/// enabled by default.
///
/// The sync writes additively (Flutter's `SafeArea` wraps the child in a
/// `Padding`, `widgets/safe_area.dart:121-127`): the author's own padding
/// — captured in [`SafeAreaBase`] — is preserved and the safe-area term is
/// added on top, instead of replacing the padding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct SafeAreaNode {
    /// Per-edge opt-in flags (`top`/`right`/`bottom`/`left`).
    pub edges: UiRect<bool>,
    /// Whether the bottom edge reads [`ViewPaddingInsets`] instead of
    /// [`SafeAreaInsets`] (Flutter's `maintainBottomViewPadding`).
    pub maintain_bottom_view_padding: bool,
}

impl SafeAreaNode {
    /// Creates a safe-area node that applies every edge.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            edges: UiRect {
                top: true,
                right: true,
                bottom: true,
                left: true,
            },
            maintain_bottom_view_padding: false,
        }
    }

    /// Creates a safe-area node from explicit per-edge flags.
    #[must_use]
    pub const fn from_edges(edges: UiRect<bool>) -> Self {
        Self {
            edges,
            maintain_bottom_view_padding: false,
        }
    }

    /// Sets whether the bottom edge maintains the full view padding
    /// instead of the keyboard-shrunk padding.
    #[must_use]
    pub const fn maintain_bottom_view_padding(mut self, apply: bool) -> Self {
        self.maintain_bottom_view_padding = apply;
        self
    }

    /// Sets whether the top inset is applied.
    #[must_use]
    pub const fn top(mut self, apply: bool) -> Self {
        self.edges.top = apply;
        self
    }

    /// Sets whether the right inset is applied.
    #[must_use]
    pub const fn right(mut self, apply: bool) -> Self {
        self.edges.right = apply;
        self
    }

    /// Sets whether the bottom inset is applied.
    #[must_use]
    pub const fn bottom(mut self, apply: bool) -> Self {
        self.edges.bottom = apply;
        self
    }

    /// Sets whether the left inset is applied.
    #[must_use]
    pub const fn left(mut self, apply: bool) -> Self {
        self.edges.left = apply;
        self
    }
}

impl Default for SafeAreaNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Per-node minimum insets for [`SafeArea`], mirroring Flutter's `SafeArea.minimum`.
///
/// The term added on top of the author basis ([`SafeAreaBase`]) is
/// `max(enabled ? safe_area_inset : 0, minimum)` per edge: the minimum
/// floors the *added* term, so on a disabled edge the written padding is
/// `author_basis + minimum` (migration note: the pre-additive sync wrote
/// `max(existing_padding, minimum)` there).
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct SafeAreaMinimum(
    /// Minimum insets, already clamped to `>= 0.0` by the constructors.
    pub SafeAreaInsets,
);

/// The inset-free author padding a [`SafeAreaNode`] is folded over.
///
/// Flutter composes `SafeArea` (a `Padding` wrapper) *around* the child's
/// own padding (`widgets/safe_area.dart:121-127`); this fused-node model
/// keeps the two terms apart explicitly.
///
/// [`sync_safe_area_system`] writes `author_basis + safe_area_term` per
/// edge, where the author basis is this component's `padding`.
///
/// The [`SafeArea`] builder captures its style padding here at spawn. A bare
/// [`SafeAreaNode`] inserted by hand (the Cupertino insert paths) has no base
/// yet, so the first sync sight captures the node's current padding. Insert
/// the node (and this base, when it differs from the spawned padding) before
/// the first frame runs the sync, or already-folded values become the basis.
///
/// A later host edit to `Node.padding` is detected as drift (the live
/// padding no longer matches what the sync last wrote) and re-captured as
/// the new author basis, so host edits survive instead of being overwritten
/// by the stale snapshot (ADAPT-12). Hosts can also change the basis
/// explicitly by writing this component.
///
/// A positive safe-area term on a pixel basis sums in pixels; a
/// non-pixel (`Percent`/`Auto`) basis stays verbatim on the owner node
/// and the positive dp term is carried by a synthetic
/// [`PaddingDeltaLayer`] child around the owner's children, so the
/// authored percent/auto value and the inset both apply in layout
/// (ADAPT-12, ADAPT-30).
///
/// A zero term also preserves the basis verbatim, so a percent author
/// padding survives zero insets untouched.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct SafeAreaBase {
    /// Node padding before any safe-area inset is added.
    pub padding: bevy::ui::UiRect,
}

impl SafeAreaBase {
    /// Creates an author basis from explicit padding.
    #[must_use]
    pub const fn new(padding: bevy::ui::UiRect) -> Self {
        Self { padding }
    }

    /// Captures the inset-free author padding of `node`.
    #[must_use]
    pub const fn capture(node: &Node) -> Self {
        Self {
            padding: node.padding,
        }
    }
}

/// Safe-area container, equivalent to Flutter's `SafeArea`.
///
/// Spawns a [`SafeAreaNode`] so [`sync_safe_area_system`] can add the current
/// [`SafeAreaInsets`] on top of the style padding, which is captured as the
/// [`SafeAreaBase`] author basis at spawn.
///
/// The style padding the builder carries is therefore *added to*, never
/// replaced — set it only for padding that should sit inside the safe-area
/// term, like Flutter's inner `Padding` inside `SafeArea`.
#[derive(Default)]
pub struct SafeArea {
    style: UiStyle,
    node: SafeAreaNode,
    minimum: Option<SafeAreaInsets>,
    children: Vec<AnyUiElement>,
}

impl SafeArea {
    /// Creates a container that applies every safe-area edge.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets whether the top inset is applied.
    #[must_use]
    pub const fn top(mut self, apply: bool) -> Self {
        self.node = self.node.top(apply);
        self
    }

    /// Sets whether the right inset is applied.
    #[must_use]
    pub const fn right(mut self, apply: bool) -> Self {
        self.node = self.node.right(apply);
        self
    }

    /// Sets whether the bottom inset is applied.
    #[must_use]
    pub const fn bottom(mut self, apply: bool) -> Self {
        self.node = self.node.bottom(apply);
        self
    }

    /// Sets whether the left inset is applied.
    #[must_use]
    pub const fn left(mut self, apply: bool) -> Self {
        self.node = self.node.left(apply);
        self
    }

    /// Sets minimum insets that floor the added safe-area term even when
    /// the platform inset is smaller (or the edge is disabled).
    #[must_use]
    pub const fn minimum(mut self, minimum: SafeAreaInsets) -> Self {
        self.minimum = Some(minimum);
        self
    }

    /// Sets whether the bottom edge maintains the full view padding
    /// ([`ViewPaddingInsets`]) instead of the shrunk padding, mirroring
    /// Flutter's `SafeArea.maintainBottomViewPadding`
    /// (`widgets/safe_area.dart`).
    #[must_use]
    pub const fn maintain_bottom_view_padding(mut self, apply: bool) -> Self {
        self.node = self.node.maintain_bottom_view_padding(apply);
        self
    }
}

impl IntoUiElement for SafeArea {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            node,
            minimum,
            children,
        } = self;
        let root = style.spawn_node_entity(commands, parent);
        commands
            .entity(root)
            .insert((node, SafeAreaBase::new(style.padding)));
        if let Some(minimum) = minimum {
            commands.entity(root).insert(SafeAreaMinimum(minimum));
        }
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

impl Styled for SafeArea {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for SafeArea {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

/// Maximum ancestors the consumption walk in [`sync_safe_area_system`]
/// follows before giving up (malformed-hierarchy guard).
const MAX_SAFE_AREA_ANCESTORS: usize = 64;

/// Adds the derived padding on top of the author basis of every
/// [`SafeAreaNode`].
///
/// The global padding source is derived, never read verbatim: the basis is
/// [`ViewPaddingInsets`], falling back to the legacy [`SafeAreaInsets`]
/// value while no view padding is driven (the struct is all-zero). The
/// derived padding is `max(0, basis - view_insets)` per edge, Flutter's
/// `MediaQuery.padding` derivation (`widgets/media_query.dart`).
///
/// Legacy hosts that only ever set [`SafeAreaInsets`] therefore keep
/// working unchanged: zero basis and zero view insets derive back to the
/// legacy value. A host that drives only [`ViewInsets`] (the keyboard)
/// shrinks the legacy padding and restores it when the keyboard closes,
/// because the basis resources are read-only here and never overwritten
/// with shrunk values.
///
/// Semantics mirror Flutter's `SafeArea` (`widgets/safe_area.dart:110-127`)
/// and `MediaQueryData.removePadding`
/// (`widgets/media_query.dart`, `removePadding`):
///
/// * Additive write: per edge the effective padding is
///   `author_basis + max(edge_enabled ? source : 0, minimum)`, where the
///   author basis comes from [`SafeAreaBase`] (captured from the node's
///   padding on first sight when the component is absent) and the
///   minimum defaults to `0` without a [`SafeAreaMinimum`] component.
/// * A disabled edge without a minimum therefore keeps its author
///   padding, and repeated syncs re-derive from the basis instead of
///   accreting. Pixel author bases sum on the node; a non-pixel
///   (`Percent`/`Auto`) edge keeps its basis and puts the positive dp
///   term on a synthetic [`PaddingDeltaLayer`] child so neither term is
///   lost (ADAPT-30).
/// * This is the same additive policy Md3's safe-area fold uses; the
///   two used to disagree (Md3 summed, the foundation sync replaced
///   enabled edges and floored disabled ones).
/// * Residual consumption: two residuals are carried per edge down the
///   ancestor walk, the remaining derived padding and the remaining view
///   padding. An enabled ancestor removes its padding *source* amount
///   (its residual padding before minimum, author basis, and the
///   `maintain_bottom_view_padding` substitution) from both:
///   `residual_view = max(0, residual_view - residual_padding)`,
///   `residual_padding = 0`.
/// * So an outer bottom with shrunk padding `0` against a view padding of
///   `34` leaves the inner node a view residual of `34`, while an outer
///   padding of `34` leaves `0`: the exact `removePadding` arithmetic.
///   Residuals are recomputed from the resources every frame, so toggling
///   an ancestor's edges re-derives descendants immediately.
/// * A node with `maintain_bottom_view_padding` reads its bottom source
///   from the residual view padding instead of the residual padding
///   (Flutter's `maintainBottomViewPadding`,
///   `widgets/safe_area.dart:117-119`).
/// * Per-subtree shadowing (WP-24-3/ADAPT-01): the residuals start from
///   the nearest [`MediaQueryDataComponent`]
///   ([`nearest_media_query`](crate::media_query::nearest_media_query)).
///   A pane, display-feature sub-screen, scaffold body, or window
///   ancestor's `padding`/`view_padding` replaces the global
///   resource-derived pair, exactly like Flutter's `SafeArea` reading
///   `MediaQuery.paddingOf(context)` (`widgets/safe_area.dart:115`).
/// * The ancestor-consumption replay then only covers `SafeAreaNode`
///   ancestors *below* that hosting entity: everything above it is
///   already reflected in the hosted value (the scaffold body surgery and
///   the display-feature `removeDisplayFeatures` publish their reduced
///   values there), so replaying it would subtract twice. With no hosting
///   ancestor the global pair and the full replay apply, as before.
/// * Auto-maintained per-window components mirror the resource fields
///   (ADAPT-04), so they never shadow the resource with creation-time
///   defaults.
///
/// Insets are sanitized here as well, so direct writes to the resource
/// fields cannot produce negative or non-finite padding.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive per-edge resolution shared by all four edges; splitting would duplicate the consumption bookkeeping"
)]
#[allow(
    clippy::implicit_hasher,
    reason = "the Local HashSet is system-private scratch state, not a caller-facing hasher-generic API"
)]
pub fn sync_safe_area_system(
    mut commands: Commands,
    insets: Res<SafeAreaInsets>,
    view_padding: Option<Res<ViewPaddingInsets>>,
    view_insets: Option<Res<ViewInsets>>,
    parents: Query<&ChildOf>,
    ancestors: Query<&SafeAreaNode>,
    media_components: Query<&MediaQueryDataComponent>,
    mut nodes: Query<
        (
            Entity,
            &SafeAreaNode,
            Option<&SafeAreaMinimum>,
            Option<&SafeAreaBase>,
            &mut Node,
        ),
        Without<PaddingDeltaLayer>,
    >,
    children: Query<&Children>,
    mut delta_layers: Query<(Entity, &PaddingDeltaLayer, &mut Node)>,
    mut applied_padding: Local<HashMap<Entity, BevyUiRect>>,
    mut seen_owners: Local<HashSet<Entity>>,
    mut chain: Local<Vec<Entity>>,
) {
    // Reused scratch (PERF-FND-02): cleared, never reallocated per run.
    seen_owners.clear();
    let legacy = sanitized_insets(*insets);
    let basis = view_padding.as_deref().map_or(legacy, |view| {
        let view = sanitized_insets(SafeAreaInsets::new(
            view.top,
            view.right,
            view.bottom,
            view.left,
        ));
        if insets_are_zero(view) { legacy } else { view }
    });
    let transient = view_insets.map_or_else(SafeAreaInsets::default, |view| {
        sanitized_insets(SafeAreaInsets::new(
            view.top,
            view.right,
            view.bottom,
            view.left,
        ))
    });
    let derived = derived_padding(basis, transient);

    // Scratch chain reused across nodes and runs (cleared per node).
    for (entity, safe_area, minimum, base, mut node) in &mut nodes {
        // Ancestor consumption, root-first: walk up collecting the
        // chain, then replay it so each enabled ancestor removes its
        // padding source amount from both residuals (Flutter's
        // `MediaQuery.removePadding`: the view padding drops by the
        // *padding* amount, not by the wrapper amount actually applied).
        chain.clear();
        let mut current = parents.get(entity).ok().map(ChildOf::parent);
        let mut depth = 0;
        while let Some(parent) = current {
            if depth >= MAX_SAFE_AREA_ANCESTORS {
                break;
            }
            chain.push(parent);
            current = parents.get(parent).ok().map(ChildOf::parent);
            depth += 1;
        }
        // Nearest-media-query shadowing (ADAPT-01): a hosted
        // component at or above this node replaces the global
        // residual pair, and only `SafeAreaNode` ancestors below the
        // host replay consumption (the hosted value already reflects
        // everything above it). `chain` is nearest-first, so the
        // host's index is also the replay count.
        let self_hosted = media_components
            .get(entity)
            .ok()
            .map(|host| host.0.clone().sanitized());
        let (mut residual_padding, mut residual_view, replay) = if let Some(host) = self_hosted {
            (host.padding(), host.view_padding, 0)
        } else if let Some(host_index) = chain
            .iter()
            .position(|ancestor| media_components.get(*ancestor).is_ok())
        {
            let host = chain
                .get(host_index)
                .and_then(|ancestor| media_components.get(*ancestor).ok())
                .map_or_else(Default::default, |host| host.0.clone().sanitized());
            (host.padding(), host.view_padding, host_index)
        } else {
            (derived, basis, chain.len())
        };
        for ancestor_entity in chain.iter().take(replay).rev() {
            let Ok(ancestor) = ancestors.get(*ancestor_entity) else {
                continue;
            };
            if ancestor.edges.top {
                residual_view.top = (residual_view.top - residual_padding.top).max(0.0);
                residual_padding.top = 0.0;
            }
            if ancestor.edges.right {
                residual_view.right = (residual_view.right - residual_padding.right).max(0.0);
                residual_padding.right = 0.0;
            }
            if ancestor.edges.bottom {
                residual_view.bottom = (residual_view.bottom - residual_padding.bottom).max(0.0);
                residual_padding.bottom = 0.0;
            }
            if ancestor.edges.left {
                residual_view.left = (residual_view.left - residual_padding.left).max(0.0);
                residual_padding.left = 0.0;
            }
        }

        let minimum_insets = minimum.copied();
        let min_top = minimum_insets.map_or(0.0, |m| non_negative_or(m.0.top, 0.0));
        let min_right = minimum_insets.map_or(0.0, |m| non_negative_or(m.0.right, 0.0));
        let min_bottom = minimum_insets.map_or(0.0, |m| non_negative_or(m.0.bottom, 0.0));
        let min_left = minimum_insets.map_or(0.0, |m| non_negative_or(m.0.left, 0.0));

        // `maintainBottomViewPadding` reads the residual view padding
        // (Flutter's viewPadding), not the keyboard-shrunk residual.
        let bottom_source = if safe_area.maintain_bottom_view_padding {
            residual_view.bottom
        } else {
            residual_padding.bottom
        };

        // Author basis: the stored base wins unless the live node drifted
        // from what this system last wrote (a host `Node.padding` edit).
        // Drift re-captures every changed edge as the new author basis
        // instead of overwriting it with the stale snapshot, while the
        // untouched edges keep their stored basis (so unchanged folded
        // edges are never double-added; ADAPT-12). A bare node is
        // captured on first sight.
        let (author_padding, recapture) = match (base, applied_padding.get(&entity)) {
            (Some(base), Some(last)) => {
                let mut padding = base.padding;
                let top_drifted = node.padding.top != last.top;
                if top_drifted {
                    padding.top = node.padding.top;
                }
                let right_drifted = node.padding.right != last.right;
                if right_drifted {
                    padding.right = node.padding.right;
                }
                let bottom_drifted = node.padding.bottom != last.bottom;
                if bottom_drifted {
                    padding.bottom = node.padding.bottom;
                }
                let left_drifted = node.padding.left != last.left;
                if left_drifted {
                    padding.left = node.padding.left;
                }
                (
                    padding,
                    top_drifted || right_drifted || bottom_drifted || left_drifted,
                )
            }
            (Some(base), None) => (base.padding, false),
            (None, _) => (node.padding, true),
        };
        if recapture {
            commands
                .entity(entity)
                .insert(SafeAreaBase::new(author_padding));
        }

        let addition = |enabled: bool, source: f32, minimum: f32| {
            (if enabled { source } else { 0.0 }).max(minimum)
        };
        let (top, delta_top) = split_padding_addition(
            author_padding.top,
            addition(safe_area.edges.top, residual_padding.top, min_top),
        );
        let (right, delta_right) = split_padding_addition(
            author_padding.right,
            addition(safe_area.edges.right, residual_padding.right, min_right),
        );
        let (bottom, delta_bottom) = split_padding_addition(
            author_padding.bottom,
            addition(safe_area.edges.bottom, bottom_source, min_bottom),
        );
        let (left, delta_left) = split_padding_addition(
            author_padding.left,
            addition(safe_area.edges.left, residual_padding.left, min_left),
        );
        let padding = BevyUiRect::new(left, right, top, bottom);
        if padding != node.padding {
            node.padding = padding;
        }
        applied_padding.insert(entity, padding);
        let delta_padding = BevyUiRect::new(
            Val::Px(delta_left),
            Val::Px(delta_right),
            Val::Px(delta_top),
            Val::Px(delta_bottom),
        );
        sync_padding_delta_layer(
            &mut commands,
            entity,
            &node,
            delta_padding,
            PaddingDeltaSource::FoundationSafeArea,
            &mut delta_layers,
            &children,
        );
        seen_owners.insert(entity);
    }
    cleanup_padding_delta_layers(
        &mut commands,
        &mut delta_layers,
        &children,
        |owner, source| {
            source != PaddingDeltaSource::FoundationSafeArea || seen_owners.contains(&owner)
        },
    );
    // PERF-FND-02: prune last-written snapshots of owners that left
    // the query (despawned or `SafeAreaNode` removed) so
    // `applied_padding` cannot grow without bound over the app's life.
    // A returning entity re-captures its basis on first sight (the
    // `(None, _)` / drift arms above), so pruning is lossless.
    applied_padding.retain(|entity, _| seen_owners.contains(entity));
}

#[cfg(test)]
mod tests {
    use super::{
        PaddingDeltaLayer, SafeAreaBase, SafeAreaInsets, SafeAreaMinimum, SafeAreaNode, ViewInsets,
        ViewPaddingInsets, derived_padding, insets_are_zero, sanitized_insets,
        split_padding_addition, sync_safe_area_system,
    };
    use bevy::app::{App, Update};
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::prelude::Node;
    use bevy::ui::{UiRect as BevyUiRect, Val};

    fn test_app(insets: SafeAreaInsets) -> App {
        let mut app = App::new();
        app.insert_resource(insets)
            .insert_resource(ViewPaddingInsets::default())
            .insert_resource(ViewInsets::default())
            .add_systems(Update, sync_safe_area_system);
        app
    }

    /// Spawns a plain [`SafeAreaNode`] and returns its entity.
    fn spawn_node(app: &mut App) -> bevy::ecs::entity::Entity {
        app.world_mut()
            .spawn((SafeAreaNode::new(), Node::default()))
            .id()
    }

    fn padding_px(app: &App, entity: bevy::ecs::entity::Entity) -> (f32, f32, f32, f32) {
        let padding = app.world().get::<Node>(entity).map(|node| node.padding);
        let Some(padding) = padding else {
            return (f32::NAN, f32::NAN, f32::NAN, f32::NAN);
        };
        let px = |value: Val| match value {
            Val::Px(px) => px,
            _ => f32::NAN,
        };
        (
            px(padding.top),
            px(padding.right),
            px(padding.bottom),
            px(padding.left),
        )
    }

    #[test]
    fn minimum_applies_on_disabled_edges_like_flutter() {
        // Flutter `SafeArea.build` (`safe_area.dart:117-122`):
        // `max(enabled ? padding : 0, minimum)` per edge is the added
        // term, so a disabled edge with a minimum still receives the
        // minimum on top of its (here zero) author basis.
        let mut app = test_app(SafeAreaInsets::default());
        let node = app
            .world_mut()
            .spawn((
                SafeAreaNode::new().left(false),
                SafeAreaMinimum(SafeAreaInsets::new(0.0, 0.0, 0.0, 20.0)),
                Node::default(),
            ))
            .id();
        app.update();
        assert_eq!(padding_px(&app, node).3, 20.0);
    }

    #[test]
    fn disabled_edge_without_minimum_keeps_author_padding() {
        let mut app = test_app(SafeAreaInsets::new(10.0, 10.0, 10.0, 10.0));
        let node = app
            .world_mut()
            .spawn((
                SafeAreaNode::new().left(false),
                Node {
                    padding: BevyUiRect::all(Val::Px(7.0)),
                    ..Default::default()
                },
            ))
            .id();
        app.update();
        let (_, _, _, left) = padding_px(&app, node);
        assert_eq!(left, 7.0);
    }

    #[test]
    fn nested_safe_areas_consume_ancestor_insets() {
        // Flutter wraps the child in `MediaQuery.removePadding`, so the
        // inner safe area sees zero on edges the outer one maintained.
        let mut app = test_app(SafeAreaInsets::new(10.0, 0.0, 0.0, 24.0));
        let outer = app
            .world_mut()
            .spawn((SafeAreaNode::new(), Node::default()))
            .id();
        let inner = app
            .world_mut()
            .spawn((ChildOf(outer), SafeAreaNode::new(), Node::default()))
            .id();
        let inner_min = app
            .world_mut()
            .spawn((
                ChildOf(outer),
                SafeAreaNode::new(),
                SafeAreaMinimum(SafeAreaInsets::new(0.0, 0.0, 0.0, 5.0)),
                Node::default(),
            ))
            .id();
        app.update();
        assert_eq!(padding_px(&app, outer), (10.0, 0.0, 0.0, 24.0));
        assert_eq!(padding_px(&app, inner), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(padding_px(&app, inner_min).3, 5.0);
    }

    #[test]
    fn maintain_bottom_view_padding_reads_view_padding() {
        let mut app = test_app(SafeAreaInsets::new(0.0, 0.0, 0.0, 0.0));
        app.insert_resource(ViewPaddingInsets::new(0.0, 0.0, 34.0, 0.0));
        // Keyboard open (300 dp): the plain derived padding collapses to
        // zero (`max(0, 34 - 300)`), the maintained edge keeps the basis.
        app.insert_resource(ViewInsets::new(0.0, 0.0, 300.0, 0.0));
        let maintained = app
            .world_mut()
            .spawn((
                SafeAreaNode::new().maintain_bottom_view_padding(true),
                Node::default(),
            ))
            .id();
        let plain = app
            .world_mut()
            .spawn((SafeAreaNode::new(), Node::default()))
            .id();
        app.update();
        assert_eq!(padding_px(&app, maintained).2, 34.0);
        assert_eq!(padding_px(&app, plain).2, 0.0);
    }

    #[test]
    fn nested_maintained_bottom_keeps_residual_view_padding() {
        // A7 regression: Flutter `removePadding`
        // (`media_query.dart:1101-1106`) reduces the *view* padding by
        // the removed `padding` amount only. With the keyboard open the
        // derived padding collapses to 0 against a 34 dp view padding,
        // so an enabled outer bottom consumes 0 and the inner
        // `maintainBottomViewPadding` still reads 34
        // (`safe_area.dart:117-119`) — the old boolean consumption
        // forced it to 0.
        let mut app = test_app(SafeAreaInsets::default());
        app.insert_resource(ViewPaddingInsets::new(0.0, 0.0, 34.0, 0.0));
        app.insert_resource(ViewInsets::new(0.0, 0.0, 300.0, 0.0));
        let outer = app
            .world_mut()
            .spawn((SafeAreaNode::new(), Node::default()))
            .id();
        let inner = app
            .world_mut()
            .spawn((
                ChildOf(outer),
                SafeAreaNode::new().maintain_bottom_view_padding(true),
                Node::default(),
            ))
            .id();
        app.update();
        assert_eq!(padding_px(&app, outer).2, 0.0);
        assert_eq!(padding_px(&app, inner).2, 34.0);
    }

    #[test]
    fn nested_maintained_bottom_is_consumed_when_outer_padding_covers_it() {
        // Same `removePadding` arithmetic with no keyboard: the outer
        // padding source is the full 34 dp, so the residual view
        // padding is `max(0, 34 - 34) = 0` and the inner maintained
        // edge gets nothing.
        let mut app = test_app(SafeAreaInsets::default());
        app.insert_resource(ViewPaddingInsets::new(0.0, 0.0, 34.0, 0.0));
        let outer = app
            .world_mut()
            .spawn((SafeAreaNode::new(), Node::default()))
            .id();
        let inner = app
            .world_mut()
            .spawn((
                ChildOf(outer),
                SafeAreaNode::new().maintain_bottom_view_padding(true),
                Node::default(),
            ))
            .id();
        app.update();
        assert_eq!(padding_px(&app, outer).2, 34.0);
        assert_eq!(padding_px(&app, inner).2, 0.0);
    }

    #[test]
    fn enabled_edges_add_insets_to_author_padding_without_accreting() {
        // Additive write (A10): author padding 7 px stays and the 10 px
        // inset is added on top (17), re-derived from the captured
        // basis every frame instead of accreting or replacing.
        let mut app = test_app(SafeAreaInsets::new(10.0, 10.0, 10.0, 10.0));
        let node = app
            .world_mut()
            .spawn((
                SafeAreaNode::new(),
                Node {
                    padding: BevyUiRect::all(Val::Px(7.0)),
                    ..Default::default()
                },
            ))
            .id();
        app.update();
        assert_eq!(padding_px(&app, node), (17.0, 17.0, 17.0, 17.0));
        app.update();
        assert_eq!(padding_px(&app, node), (17.0, 17.0, 17.0, 17.0));
        let captured = app.world().get::<SafeAreaBase>(node).map(|b| b.padding);
        assert_eq!(captured, Some(BevyUiRect::all(Val::Px(7.0))));
    }

    #[test]
    fn disabled_edge_with_minimum_adds_minimum_to_author_padding() {
        // The minimum floors the *added* term: a disabled edge writes
        // `author_basis + minimum` (7 + 20), where the pre-additive
        // sync wrote `max(existing, minimum)` (20).
        let mut app = test_app(SafeAreaInsets::new(10.0, 10.0, 10.0, 10.0));
        let node = app
            .world_mut()
            .spawn((
                SafeAreaNode::new().left(false),
                SafeAreaMinimum(SafeAreaInsets::new(0.0, 0.0, 0.0, 20.0)),
                Node {
                    padding: BevyUiRect::all(Val::Px(7.0)),
                    ..Default::default()
                },
            ))
            .id();
        app.update();
        let (top, _, _, left) = padding_px(&app, node);
        assert_eq!(left, 27.0);
        assert_eq!(top, 17.0);
    }

    #[test]
    fn explicit_safe_area_base_overrides_the_spawned_padding() {
        // The Cupertino dialog/action-sheet fused-node pattern: the
        // spawned bottom padding (44) only exists so the layout is
        // right before the first sync; the seeded base carries bottom
        // 0 and the 44 dp floor lives in the minimum, so the synced
        // bottom is `0 + max(34, 44) = 44`, not 44 + 44.
        let mut app = test_app(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0));
        let node = app
            .world_mut()
            .spawn((
                SafeAreaNode::new().left(false).right(false).top(false),
                SafeAreaMinimum(SafeAreaInsets::new(0.0, 0.0, 44.0, 0.0)),
                SafeAreaBase::new(BevyUiRect::new(
                    Val::Px(40.0),
                    Val::Px(40.0),
                    Val::Px(44.0),
                    Val::ZERO,
                )),
                Node {
                    padding: BevyUiRect::new(
                        Val::Px(40.0),
                        Val::Px(40.0),
                        Val::Px(44.0),
                        Val::Px(44.0),
                    ),
                    ..Default::default()
                },
            ))
            .id();
        app.update();
        assert_eq!(padding_px(&app, node), (44.0, 40.0, 44.0, 40.0));
    }

    #[test]
    fn author_padding_addition_preserves_non_pixel_basis_at_zero() {
        assert_eq!(
            split_padding_addition(Val::Px(7.0), 3.0),
            (Val::Px(10.0), 0.0)
        );
        assert_eq!(
            split_padding_addition(Val::Percent(10.0), 0.0),
            (Val::Percent(10.0), 0.0)
        );
        assert_eq!(split_padding_addition(Val::Auto, 0.0), (Val::Auto, 0.0));
        // A positive dp term cannot sum with a percentage/auto: the
        // non-pixel author basis survives on the owner and the dp term
        // moves to the synthetic delta layer (ADAPT-12, ADAPT-30).
        assert_eq!(
            split_padding_addition(Val::Percent(10.0), 3.0),
            (Val::Percent(10.0), 3.0)
        );
        assert_eq!(split_padding_addition(Val::Auto, 5.0), (Val::Auto, 5.0));
        assert_eq!(
            split_padding_addition(Val::Px(-4.0), 2.0),
            (Val::Px(2.0), 0.0)
        );
        assert_eq!(
            split_padding_addition(Val::Px(7.0), f32::NAN),
            (Val::Px(7.0), 0.0)
        );
    }

    #[test]
    fn derived_padding_clamps_per_edge_like_flutter() {
        // Flutter `MediaQuery.padding = max(0, viewPadding - viewInsets)`
        // (`widgets/media_query.dart`): the keyboard case (300 dp) collapses
        // only the bottom edge into negative territory, which clamps to 0.
        let basis = SafeAreaInsets::new(24.0, 0.0, 34.0, 12.0);
        let keyboard = SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0);
        assert_eq!(
            derived_padding(basis, keyboard),
            SafeAreaInsets::new(24.0, 0.0, 0.0, 12.0)
        );
        assert_eq!(derived_padding(basis, SafeAreaInsets::default()), basis);
        assert!(insets_are_zero(sanitized_insets(SafeAreaInsets::new(
            -1.0,
            f32::NAN,
            f32::INFINITY,
            0.0
        ))));
    }

    #[test]
    fn view_insets_only_derive_from_the_legacy_basis() {
        // Only `viewInsets` driven: the legacy `SafeAreaInsets` is the
        // basis, so the keyboard shrinks just the bottom edge and closing
        // it restores the full padding (the sync never rewrites inputs).
        let mut app = test_app(SafeAreaInsets::new(47.0, 0.0, 34.0, 0.0));
        app.insert_resource(ViewInsets::new(0.0, 0.0, 300.0, 0.0));
        let node = spawn_node(&mut app);
        app.update();
        assert_eq!(padding_px(&app, node), (47.0, 0.0, 0.0, 0.0));

        app.world_mut()
            .resource_mut::<ViewInsets>()
            .set(0.0, 0.0, 0.0, 0.0);
        app.update();
        assert_eq!(padding_px(&app, node), (47.0, 0.0, 34.0, 0.0));
    }

    #[test]
    fn view_padding_only_is_the_basis() {
        // Only `viewPadding` driven: it becomes the padding verbatim
        // (Flutter's derivation with zero view insets).
        let mut app = test_app(SafeAreaInsets::default());
        app.insert_resource(ViewPaddingInsets::new(24.0, 0.0, 34.0, 12.0));
        let node = spawn_node(&mut app);
        app.update();
        assert_eq!(padding_px(&app, node), (24.0, 0.0, 34.0, 12.0));
    }

    #[test]
    fn view_padding_and_view_insets_shrink_partially() {
        // Both driven: the padding is `max(0, viewPadding - viewInsets)`
        // per edge (Flutter `MediaQuery.padding`, `media_query.dart`) —
        // a 20 dp keyboard against a 34 dp basis leaves 14 dp, and the
        // left edge whose inset covers the basis collapses to zero.
        let mut app = test_app(SafeAreaInsets::default());
        app.insert_resource(ViewPaddingInsets::new(24.0, 0.0, 34.0, 12.0));
        app.insert_resource(ViewInsets::new(4.0, 0.0, 20.0, 12.0));
        let node = spawn_node(&mut app);
        app.update();
        assert_eq!(padding_px(&app, node), (20.0, 0.0, 14.0, 0.0));
    }

    #[test]
    fn neither_view_insets_nor_view_padding_keeps_the_legacy_padding() {
        // The pre-existing legacy path: only `SafeAreaInsets` set, the
        // other two resources stay zero, and the padding is verbatim.
        let mut app = test_app(SafeAreaInsets::new(10.0, 8.0, 34.0, 12.0));
        let node = spawn_node(&mut app);
        app.update();
        app.update();
        assert_eq!(padding_px(&app, node), (10.0, 8.0, 34.0, 12.0));
    }

    #[test]
    fn view_insets_sanitise_like_their_neighbours() {
        // Direct field writes bypassing the constructors collapse to 0 in
        // the sync, exactly like the neighbouring resources.
        let mut app = test_app(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0));
        let node = spawn_node(&mut app);
        app.world_mut().resource_mut::<ViewInsets>().bottom = f32::NAN;
        app.world_mut().resource_mut::<ViewInsets>().top = -12.0;
        app.update();
        assert_eq!(padding_px(&app, node), (0.0, 0.0, 34.0, 0.0));

        assert_eq!(
            ViewInsets::new(-1.0, f32::NAN, 300.0, f32::INFINITY),
            ViewInsets::new(0.0, 0.0, 300.0, 0.0)
        );
        assert_eq!(ViewInsets::all(5.0), ViewInsets::new(5.0, 5.0, 5.0, 5.0));
    }

    #[test]
    fn nearest_media_query_shadows_the_global_insets() {
        use crate::media_query::{MediaQueryData, MediaQueryDataComponent};

        // Flutter's `SafeArea` reads `MediaQuery.paddingOf(context)`
        // (`widgets/safe_area.dart:115`): a scaffold-body ancestor
        // hosting the `_BodyBuilder` surgery (`scaffold.dart:977-982`,
        // top = app-bar 64, bottom = bottom widgets 80) wins over the
        // global resources, so the inner safe area adds the hosted
        // 80/64 once instead of the global 34/10 (no double count).
        let mut app = test_app(SafeAreaInsets::new(10.0, 10.0, 34.0, 10.0));
        let body_data = MediaQueryData::default()
            .with_view_padding(SafeAreaInsets::new(24.0, 0.0, 34.0, 12.0))
            .with_view_insets(SafeAreaInsets::new(4.0, 0.0, 300.0, 12.0))
            .with_padding(SafeAreaInsets::new(64.0, 0.0, 80.0, 0.0));
        assert_eq!(
            body_data.padding(),
            SafeAreaInsets::new(64.0, 0.0, 80.0, 0.0)
        );
        let body = app
            .world_mut()
            .spawn((MediaQueryDataComponent(body_data), Node::default()))
            .id();
        let inner = app
            .world_mut()
            .spawn((ChildOf(body), SafeAreaNode::new(), Node::default()))
            .id();
        app.update();
        assert_eq!(padding_px(&app, inner), (64.0, 0.0, 80.0, 0.0));
    }

    #[test]
    fn nearest_media_query_supplies_the_maintained_view_padding_residual() {
        use crate::media_query::{MediaQueryData, MediaQueryDataComponent};

        // `maintainBottomViewPadding` reads the hosted view padding
        // (`safe_area.dart:117-119`): with the keyboard open the
        // hosted derived padding collapses to 0, but the maintained
        // edge keeps the hosted 34 basis — not the global legacy 99.
        let mut app = test_app(SafeAreaInsets::new(0.0, 0.0, 99.0, 0.0));
        let body_data = MediaQueryData::default()
            .with_view_padding(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
        let body = app
            .world_mut()
            .spawn((MediaQueryDataComponent(body_data), Node::default()))
            .id();
        let inner = app
            .world_mut()
            .spawn((
                ChildOf(body),
                SafeAreaNode::new().maintain_bottom_view_padding(true),
                Node::default(),
            ))
            .id();
        app.update();
        assert_eq!(padding_px(&app, inner).2, 34.0);
    }

    #[test]
    fn safe_area_ancestors_above_the_media_query_host_do_not_replay() {
        use crate::media_query::{MediaQueryData, MediaQueryDataComponent};

        // The consumption replay covers only ancestors below the
        // hosting entity: the hosted value already reflects
        // everything above it (scaffold surgery / display-feature
        // removal publish reduced values), so an outer safe area
        // must not subtract a second time from the hosted padding.
        let mut app = test_app(SafeAreaInsets::new(10.0, 0.0, 0.0, 0.0));
        let outer = app
            .world_mut()
            .spawn((SafeAreaNode::new(), Node::default()))
            .id();
        let body_data =
            MediaQueryData::default().with_padding(SafeAreaInsets::new(64.0, 0.0, 0.0, 0.0));
        let body = app
            .world_mut()
            .spawn((
                ChildOf(outer),
                MediaQueryDataComponent(body_data),
                Node::default(),
            ))
            .id();
        let inner = app
            .world_mut()
            .spawn((ChildOf(body), SafeAreaNode::new(), Node::default()))
            .id();
        app.update();
        assert_eq!(padding_px(&app, outer).0, 10.0);
        assert_eq!(padding_px(&app, inner).0, 64.0);
    }

    #[test]
    fn non_pixel_author_padding_survives_positive_insets() {
        // ADAPT-12: fusing a dp inset into Percent/Auto author padding
        // must not collapse the basis to Px(inset); the non-pixel basis
        // survives verbatim (the fused-node deviation from Flutter's
        // wrapper Padding composition).
        let mut app = test_app(SafeAreaInsets::new(10.0, 10.0, 10.0, 10.0));
        let node = app
            .world_mut()
            .spawn((
                SafeAreaNode::new(),
                Node {
                    padding: BevyUiRect::new(
                        Val::Percent(25.0),
                        Val::Auto,
                        Val::Percent(50.0),
                        Val::Auto,
                    ),
                    ..Default::default()
                },
            ))
            .id();
        app.update();
        let padding = app
            .world()
            .get::<Node>(node)
            .map_or_default(|node| node.padding);
        assert_eq!(padding.left, Val::Percent(25.0));
        assert_eq!(padding.right, Val::Auto);
        assert_eq!(padding.top, Val::Percent(50.0));
        assert_eq!(padding.bottom, Val::Auto);
    }

    #[test]
    fn non_pixel_padding_delta_layer_round_trips_with_insets() {
        // ADAPT-30: the layer carries the dp inset while active and is
        // unwrapped again when the inset clears, restoring the direct
        // child hierarchy and keeping the percent basis on the owner.
        let mut app = test_app(SafeAreaInsets::new(0.0, 0.0, 0.0, 10.0));
        let node = app
            .world_mut()
            .spawn((
                SafeAreaNode::new(),
                Node {
                    padding: BevyUiRect::new(Val::Percent(25.0), Val::ZERO, Val::ZERO, Val::ZERO),
                    ..Default::default()
                },
            ))
            .id();
        let child = app.world_mut().spawn((ChildOf(node), Node::default())).id();
        app.update();
        let layer = app
            .world()
            .get::<ChildOf>(child)
            .map_or(node, ChildOf::parent);
        assert_ne!(layer, node, "child moved into the delta layer");
        assert_eq!(
            app.world()
                .get::<PaddingDeltaLayer>(layer)
                .map(|layer| layer.owner),
            Some(node)
        );
        assert_eq!(
            app.world().get::<Node>(layer).map(|node| node.padding.left),
            Some(Val::Px(10.0))
        );
        app.world_mut()
            .resource_mut::<SafeAreaInsets>()
            .set(0.0, 0.0, 0.0, 0.0);
        app.update();
        assert_eq!(
            app.world().get::<ChildOf>(child).map(ChildOf::parent),
            Some(node),
            "child returns to the owner once the inset clears"
        );
        assert!(app.world().get_entity(layer).is_err());
        assert_eq!(
            app.world().get::<Node>(node).map(|node| node.padding.left),
            Some(Val::Percent(25.0))
        );
    }

    #[test]
    fn host_node_edit_recaptures_the_author_basis() {
        // ADAPT-12 drift re-capture: a host writing Node.padding after
        // spawn becomes the new author basis instead of the stale
        // captured snapshot overwriting it on the next sync.
        let mut app = test_app(SafeAreaInsets::new(10.0, 10.0, 10.0, 10.0));
        let node = spawn_node(&mut app);
        app.update();
        assert_eq!(padding_px(&app, node), (10.0, 10.0, 10.0, 10.0));

        if let Some(mut ui_node) = app.world_mut().entity_mut(node).get_mut::<Node>() {
            ui_node.padding.left = Val::Px(32.0);
        }
        app.update();
        assert_eq!(padding_px(&app, node).3, 42.0, "32 host + 10 inset");
        assert_eq!(
            app.world()
                .get::<SafeAreaBase>(node)
                .map(|base| base.padding.left),
            Some(Val::Px(32.0)),
            "drift re-captured the host padding as the author basis"
        );

        // A later inset change re-derives from the new basis without
        // accreting the previous output.
        app.world_mut()
            .resource_mut::<SafeAreaInsets>()
            .set(5.0, 5.0, 5.0, 5.0);
        app.update();
        assert_eq!(padding_px(&app, node).3, 37.0, "32 host + 5 inset");
    }
}
