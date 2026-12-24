//! Safe-area consumption for navigation and sheet surfaces.
//!
//! [`Md3ViewportContext::safe_area`](crate::foundations::breakpoints::Md3ViewportContext::safe_area)
//! carries the platform insets (mirrored from the foundation
//! `SafeAreaInsets` resource by `sync_md3_viewport_context_system`).
//!
//! A resource alone moves no layout: this module is the runtime half that
//! turns those insets into [`Node`] padding and heights. It is the Bevy
//! equivalent of the `SafeArea` widgets Flutter wraps its bars in:
//!
//! * `AppBar(primary: true)` wraps the bar in `SafeArea(bottom: false)`
//!   (`material/app_bar.dart:1189-1190`), i.e. the top inset is added on
//!   top of the toolbar height.
//! * `NavigationBar` wraps its fixed-height `SizedBox` in a `SafeArea`
//!   (`material/navigation_bar.dart:291-292`), i.e. the bar grows by the
//!   bottom inset while the content box keeps its height.
//! * `NavigationRail` wraps its column in a start-side `SafeArea`
//!   (`material/navigation_rail.dart:556-558`).
//! * `BottomAppBar` wraps its content in a `SafeArea`
//!   (`material/bottom_app_bar.dart:230`).
//! * `DrawerHeader` explicitly builds `height: statusBarHeight + 161`
//!   and adds the status-bar height to its top padding
//!   (`material/drawer_header.dart:84-90`).
//! * A dismissed `DrawerController` widens its edge-drag detector by the
//!   start-side padding (`material/drawer.dart:653-661`).
//!
//! The Bevy model has no `MediaQuery` widget tree, so each surface instead
//! carries a [`Md3SafeAreaPolicy`] component describing which edges it
//! maintains.
//!
//! [`sync_md3_safe_area_system`] runs in `Update` directly after the
//! viewport sync and rewrites the marked roots from a captured base
//! geometry plus the effective inset, so at zero insets the layout is
//! byte-identical to a widget that never heard of safe areas, and a later
//! inset change re-derives the node from the base instead of accumulating
//! padding frame over frame.
//!
//! Explicit per-edge builder overrides on the policy win over the viewport
//! value for that edge, and also apply when no viewport resource exists at
//! all (the system takes the context as an `Option`).
//!
//! The effective viewport insets resolve per surface from its nearest
//! hosted ancestor (WP-24-3/ADAPT-01): a foundation
//! `MediaQueryDataComponent` (pane, scaffold body, display-feature
//! sub-screen, window) or an `Md3ViewportContextComponent` (adaptive
//! pane, window), whichever host is closer.
//!
//! This mirrors Flutter's `MediaQuery.paddingOf(context)`
//! (`widgets/safe_area.dart:115`) and only then falls back to the
//! [`Md3ViewportContext`] resource. A scaffold body therefore folds its
//! `_BodyBuilder` surgery values, not the window's full insets a second
//! time.
//!
//! Auto-derived pane contexts are transparent in that walk
//! (WP-25-1/ADAPT-23): the adaptive pane sync marks the zero-inset
//! contexts it derives for classification with
//! [`Md3AutoPaneViewportContext`], and this fold skips marked contexts.
//!
//! A `NavigationBar` the adaptive sync spawns inside a measured pane
//! therefore keeps the window bottom safe area instead of folding the
//! pane's classification zeros, matching Flutter, where the pane's
//! `LayoutBuilder` leaves `MediaQuery.padding` untouched for its subtree.
//!
//! The resolution also carries each host's `viewPadding` basis alongside
//! its derived padding, so a policy with
//! [`Md3SafeAreaPolicy::maintain_bottom_view_padding`] reads the full
//! bottom basis under an open keyboard
//! (`widgets/safe_area.dart:117-119`, WP-25-1/ADAPT-11).

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::ui::{Node, UiRect, Val};
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{
    MediaQueryDataComponent, PaddingDeltaLayer, PaddingDeltaSource, cleanup_padding_delta_layers,
    split_padding_addition, sync_padding_delta_layer,
};

use crate::foundations::breakpoints::{
    Md3AutoPaneViewportContext, Md3ViewportContext, Md3ViewportContextComponent, SafeAreaInsets,
};

/// Collapses a non-finite or negative inset to `0.0`.
///
/// Mirrors the sanitisation the viewport sync applies when it mirrors
/// the foundation resource, so direct field writes on either resource
/// (or on a policy) can never poison the arithmetic.
pub(crate) const fn sanitize_safe_area_inset(inset_dp: f32) -> f32 {
    positive_or(inset_dp, 0.0)
}

/// Which viewport edges a surface keeps clear of system UI, and how the
/// resulting inset is folded into its [`Node`].
///
/// Attach one to a widget root (the navigation and sheet builders do
/// this for their surfaces); [`sync_md3_safe_area_system`] then keeps
/// the node's padding — and, for fixed-height bars, its height — in
/// step with [`Md3ViewportContext::safe_area`].
///
/// The geometry the inset is added to is captured from the node on the
/// first frame the policy is seen (see
/// [`capture_md3_safe_area_bases_system`]), so hosts that insert a
/// policy by hand should do so before the first frame runs the sync, or
/// the already-adjusted values become the base.
///
/// The geometry folding is deliberately boring: for a maintained edge the
/// *padding* grows by the inset, and when [`Self::extend_height`] is set
/// the fixed (or minimum) height grows by the same amount. That is exactly
/// Flutter's `height + MediaQuery.padding` preferred-size contract for bars
/// (`material/app_bar.dart:1189-1190`, `material/drawer_header.dart:84-90`).
///
/// With [`Self::extend_width`] the maintained horizontal insets grow the
/// fixed width instead of the padding — the drawer's edge-drag strip
/// (`material/drawer.dart:653-661`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity policy; each flag mirrors an independent SafeArea/AppBar property"
)]
pub struct Md3SafeAreaPolicy {
    /// Keep clear of the top inset (`AppBar.primary` default `true` in
    /// Flutter, `material/app_bar.dart:213`).
    pub maintain_top: bool,
    /// Keep clear of the bottom inset (`NavigationBar` /
    /// `BottomAppBar` bottom bars, `material/navigation_bar.dart:291-292`,
    /// `material/bottom_app_bar.dart:230`).
    pub maintain_bottom: bool,
    /// Read the maintained bottom inset from the full `viewPadding`
    /// basis instead of the keyboard-shrunk `padding` (Flutter's
    /// `SafeArea.maintainBottomViewPadding`,
    /// `widgets/safe_area.dart:117-119`; `NavigationBar` forwards its
    /// own property of the same name,
    /// `material/navigation_bar.dart:121,266-292`).
    ///
    /// Only substitutes the bottom *source*: with
    /// [`Self::maintain_bottom`] off the bottom resolves to zero
    /// exactly like Flutter's `Padding` around a disabled edge, and
    /// a hard [`Self::bottom_inset_dp`] override still wins.
    pub maintain_bottom_view_padding: bool,
    /// Keep clear of the inset on the *start* edge (the left edge in
    /// LTR, the right edge in RTL; `NavigationRail`,
    /// `material/navigation_rail.dart:556-558`).
    pub maintain_start: bool,
    /// Keep clear of the inset on the *end* edge (the right edge in
    /// LTR, the left edge in RTL).
    pub maintain_end: bool,
    /// Whether the start edge is the node's left edge.
    ///
    /// Spawn sites resolve this from the theme direction; the drawer
    /// edge-strip sync keeps it current when the theme direction flips
    /// at runtime.
    pub start_on_left: bool,
    /// Grow a pixel `height`/`min_height` by the maintained vertical
    /// insets, in addition to growing the padding.
    pub extend_height: bool,
    /// Grow a pixel `width` by the maintained horizontal insets
    /// instead of growing the start/end padding.
    pub extend_width: bool,
    /// Hard top inset in `dp`; wins over the viewport value for the
    /// top edge and applies even without a viewport resource.
    pub top_inset_dp: Option<f32>,
    /// Hard bottom inset in `dp`; wins over the viewport value for
    /// the bottom edge.
    pub bottom_inset_dp: Option<f32>,
    /// Hard start-edge inset in `dp`; wins over the viewport value
    /// for the start edge.
    pub start_inset_dp: Option<f32>,
    /// Hard end-edge inset in `dp`; wins over the viewport value for
    /// the end edge.
    pub end_inset_dp: Option<f32>,
}

impl Default for Md3SafeAreaPolicy {
    fn default() -> Self {
        Self::new()
    }
}

impl Md3SafeAreaPolicy {
    /// Creates a policy that maintains no edge.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            maintain_top: false,
            maintain_bottom: false,
            maintain_bottom_view_padding: false,
            maintain_start: false,
            maintain_end: false,
            start_on_left: true,
            extend_height: false,
            extend_width: false,
            top_inset_dp: None,
            bottom_inset_dp: None,
            start_inset_dp: None,
            end_inset_dp: None,
        }
    }

    /// Creates the `AppBar(primary: true)` / `DrawerHeader` policy:
    /// maintain the top edge and grow the height by the top inset.
    #[must_use]
    pub const fn top_primary() -> Self {
        Self {
            maintain_top: true,
            extend_height: true,
            ..Self::new()
        }
    }

    /// Creates the bottom-bar policy (`NavigationBar`, docked
    /// `BottomAppBar`): maintain the bottom edge and grow the height
    /// by the bottom inset.
    #[must_use]
    pub const fn bottom_bar() -> Self {
        Self {
            maintain_bottom: true,
            extend_height: true,
            ..Self::new()
        }
    }

    /// Creates the `NavigationRail` policy: maintain the start edge
    /// as padding inside the rail's width.
    #[must_use]
    pub const fn start_edge() -> Self {
        Self {
            maintain_start: true,
            ..Self::new()
        }
    }

    /// Creates the drawer edge-strip policy: maintain the start edge
    /// by widening the strip instead of padding it.
    #[must_use]
    pub const fn start_offset() -> Self {
        Self {
            maintain_start: true,
            extend_width: true,
            ..Self::new()
        }
    }

    /// Sets whether the top edge is maintained.
    #[must_use]
    pub const fn maintain_top(mut self, maintain: bool) -> Self {
        self.maintain_top = maintain;
        self
    }

    /// Sets whether the bottom edge is maintained.
    #[must_use]
    pub const fn maintain_bottom(mut self, maintain: bool) -> Self {
        self.maintain_bottom = maintain;
        self
    }

    /// Sets whether the maintained bottom edge reads the full
    /// `viewPadding` basis instead of the keyboard-shrunk padding
    /// (Flutter's `SafeArea.maintainBottomViewPadding`,
    /// `widgets/safe_area.dart:117-119`).
    ///
    /// The flag only substitutes the bottom source: it takes effect
    /// together with [`Self::maintain_bottom`], and a hard
    /// [`Self::bottom_inset_dp`] override still wins over both.
    #[must_use]
    pub const fn maintain_bottom_view_padding(mut self, maintain: bool) -> Self {
        self.maintain_bottom_view_padding = maintain;
        self
    }

    /// Sets whether the start edge is maintained.
    #[must_use]
    pub const fn maintain_start(mut self, maintain: bool) -> Self {
        self.maintain_start = maintain;
        self
    }

    /// Sets whether the end edge is maintained.
    #[must_use]
    pub const fn maintain_end(mut self, maintain: bool) -> Self {
        self.maintain_end = maintain;
        self
    }

    /// Sets whether the start edge is the node's left edge.
    #[must_use]
    pub const fn start_on_left(mut self, start_on_left: bool) -> Self {
        self.start_on_left = start_on_left;
        self
    }

    /// Sets whether maintained vertical insets also grow a pixel
    /// `height`/`min_height`.
    #[must_use]
    pub const fn extend_height(mut self, extend: bool) -> Self {
        self.extend_height = extend;
        self
    }

    /// Sets whether maintained horizontal insets grow a pixel
    /// `width` instead of the start/end padding.
    #[must_use]
    pub const fn extend_width(mut self, extend: bool) -> Self {
        self.extend_width = extend;
        self
    }

    /// Pins a hard top inset in `dp` and maintains the top edge.
    ///
    /// The value wins over the viewport inset for the top edge; a
    /// negative or non-finite value sanitises to `0.0`.
    #[must_use]
    pub const fn top_inset_dp(mut self, inset_dp: f32) -> Self {
        self.maintain_top = true;
        self.top_inset_dp = Some(sanitize_safe_area_inset(inset_dp));
        self
    }

    /// Pins a hard bottom inset in `dp` and maintains the bottom edge.
    #[must_use]
    pub const fn bottom_inset_dp(mut self, inset_dp: f32) -> Self {
        self.maintain_bottom = true;
        self.bottom_inset_dp = Some(sanitize_safe_area_inset(inset_dp));
        self
    }

    /// Pins a hard start-edge inset in `dp` and maintains the start
    /// edge.
    #[must_use]
    pub const fn start_inset_dp(mut self, inset_dp: f32) -> Self {
        self.maintain_start = true;
        self.start_inset_dp = Some(sanitize_safe_area_inset(inset_dp));
        self
    }

    /// Pins a hard end-edge inset in `dp` and maintains the end edge.
    #[must_use]
    pub const fn end_inset_dp(mut self, inset_dp: f32) -> Self {
        self.maintain_end = true;
        self.end_inset_dp = Some(sanitize_safe_area_inset(inset_dp));
        self
    }

    /// Resolves the effective insets for this policy.
    ///
    /// Unmaintained edges resolve to zero, maintained edges resolve
    /// to the hard builder override when one is set and to the
    /// viewport edge otherwise. `start`/`end` map onto
    /// `left`/`right` through [`Self::start_on_left`]. Passing `None`
    /// (no viewport resource) leaves only the hard overrides.
    ///
    /// This legacy form knows only the derived `padding`: with
    /// [`Self::maintain_bottom_view_padding`] set, the bottom edge
    /// falls back to that same padding bottom. Hosts that carry the
    /// `viewPadding` basis use
    /// [`Self::effective_insets_with_view_padding`] instead (the
    /// safe-area fold does).
    #[must_use]
    pub const fn effective_insets(self, viewport: Option<SafeAreaInsets>) -> SafeAreaInsets {
        self.effective_insets_with_view_padding(viewport, None)
    }

    /// Resolves the effective insets, reading the maintained bottom
    /// edge from `view_padding_basis` when
    /// [`Self::maintain_bottom_view_padding`] is set.
    ///
    /// This mirrors Flutter's `SafeArea.maintainBottomViewPadding`
    /// substitution (`widgets/safe_area.dart:117-119`): under an open
    /// keyboard the derived padding bottom collapses to zero while the full
    /// `viewPadding` bottom (e.g. a 34 dp gesture bar) survives.
    ///
    /// A `None` basis (or flag off) keeps the
    /// [`Self::effective_insets`] behaviour; a hard
    /// [`Self::bottom_inset_dp`] override wins over both sources,
    /// and unmaintained bottom resolves to zero either way.
    #[must_use]
    pub const fn effective_insets_with_view_padding(
        self,
        viewport: Option<SafeAreaInsets>,
        view_padding_basis: Option<SafeAreaInsets>,
    ) -> SafeAreaInsets {
        let viewport = match viewport {
            Some(insets) => insets,
            None => SafeAreaInsets::new(0.0, 0.0, 0.0, 0.0),
        };
        let top = if self.maintain_top {
            match self.top_inset_dp {
                Some(inset) => sanitize_safe_area_inset(inset),
                None => sanitize_safe_area_inset(viewport.top),
            }
        } else {
            0.0
        };
        let bottom_source = if self.maintain_bottom_view_padding {
            match view_padding_basis {
                Some(basis) => basis.bottom,
                None => viewport.bottom,
            }
        } else {
            viewport.bottom
        };
        let bottom = if self.maintain_bottom {
            match self.bottom_inset_dp {
                Some(inset) => sanitize_safe_area_inset(inset),
                None => sanitize_safe_area_inset(bottom_source),
            }
        } else {
            0.0
        };
        let start_viewport = if self.start_on_left {
            viewport.left
        } else {
            viewport.right
        };
        let end_viewport = if self.start_on_left {
            viewport.right
        } else {
            viewport.left
        };
        let start = if self.maintain_start {
            match self.start_inset_dp {
                Some(inset) => sanitize_safe_area_inset(inset),
                None => sanitize_safe_area_inset(start_viewport),
            }
        } else {
            0.0
        };
        let end = if self.maintain_end {
            match self.end_inset_dp {
                Some(inset) => sanitize_safe_area_inset(inset),
                None => sanitize_safe_area_inset(end_viewport),
            }
        } else {
            0.0
        };
        let (left, right) = if self.start_on_left {
            (start, end)
        } else {
            (end, start)
        };
        SafeAreaInsets::new(top, right, bottom, left)
    }

    /// Returns `true` when the policy maintains no edge and carries
    /// no hard override.
    #[must_use]
    pub const fn is_inert(self) -> bool {
        !self.maintain_top
            && !self.maintain_bottom
            && !self.maintain_start
            && !self.maintain_end
            && self.top_inset_dp.is_none()
            && self.bottom_inset_dp.is_none()
            && self.start_inset_dp.is_none()
            && self.end_inset_dp.is_none()
    }
}

/// The inset-free geometry a [`Md3SafeAreaPolicy`] is folded over.
///
/// Captured from the node's `padding`/`width`/`height`/`min_height`
/// the first frame the policy is seen, before any inset is applied;
/// the sync derives every later layout from this snapshot, which is
/// what makes repeated syncs (and inset changes) idempotent instead
/// of accreting padding.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3SafeAreaBase {
    /// Node padding before any safe-area inset.
    padding: UiRect,
    /// Node width before any safe-area inset.
    width: Val,
    /// Node height before any safe-area inset.
    height: Val,
    /// Node minimum height before any safe-area inset.
    min_height: Val,
    /// Last padding the fold wrote (or the captured geometry before the
    /// first fold), used to detect host/backend writes as drift.
    applied_padding: UiRect,
    /// Last width the fold wrote, used to detect host writes.
    applied_width: Val,
    /// Last height the fold wrote, used to detect host writes.
    applied_height: Val,
    /// Last minimum height the fold wrote, used to detect host writes.
    applied_min_height: Val,
}

impl Md3SafeAreaBase {
    /// Captures the inset-free geometry of `node`.
    pub(crate) const fn capture(node: &Node) -> Self {
        Self {
            padding: node.padding,
            width: node.width,
            height: node.height,
            min_height: node.min_height,
            applied_padding: node.padding,
            applied_width: node.width,
            applied_height: node.height,
            applied_min_height: node.min_height,
        }
    }

    /// Returns the captured inset-free width.
    pub(crate) const fn width(self) -> Val {
        self.width
    }

    /// Returns the captured inset-free height.
    pub(crate) const fn height(self) -> Val {
        self.height
    }

    /// Returns the captured inset-free minimum height.
    pub(crate) const fn min_height(self) -> Val {
        self.min_height
    }

    /// Returns the last height the fold wrote (folded geometry).
    pub(crate) const fn applied_height(self) -> Val {
        self.applied_height
    }

    /// Returns the last minimum height the fold wrote.
    pub(crate) const fn applied_min_height(self) -> Val {
        self.applied_min_height
    }

    /// Retunes the captured inset-free height.
    ///
    /// The collapse sync owns the bar's inset-free height (the fold
    /// adds the maintained insets on top), so it retunes only this
    /// field instead of recapturing the whole base from the folded
    /// node, which would import the folded padding into the base.
    pub(crate) const fn set_height(&mut self, height: Val) {
        self.height = height;
    }

    /// Retunes the captured inset-free minimum height (see
    /// [`Self::set_height`]).
    pub(crate) const fn set_min_height(&mut self, min_height: Val) {
        self.min_height = min_height;
    }

    /// Retunes the captured inset-free width.
    ///
    /// The safe-area sync remains the single writer of the node's
    /// width (base + maintained insets); callers such as the scaffold
    /// drawer-edge-drag override only retune the base, so the widened
    /// width lands through the normal fold instead of fighting it.
    pub(crate) const fn set_width(&mut self, width: Val) {
        self.width = width;
    }
}

/// Adds `inset_dp` to a pixel length and preserves every non-pixel
/// base verbatim.
///
/// A zero inset returns the base untouched (percent and `auto`
/// lengths survive identity syncs bit-for-bit). A positive inset on
/// a non-pixel base keeps the base on the owner node.
///
/// The dp term is carried by a synthetic [`PaddingDeltaLayer`] child so
/// both the authored percentage/auto value and the inset apply in layout
/// (ADAPT-12, ADAPT-30, Flutter's `Padding` wrapper composition).
#[cfg(test)]
const fn add_inset(base: Val, inset_dp: f32) -> Val {
    split_padding_addition(base, inset_dp).0
}

/// Adds `inset_dp` to a pixel fixed extent and leaves non-pixel
/// (`Percent`/`Auto`) extents untouched.
///
/// `extend_height`/`extend_width` only grow a fixed pixel extent:
/// writing `Px(inset)` over an `Auto` height/width would collapse the
/// content-sized geometry instead of keeping it (ADAPT-12). Padding
/// folds through `split_padding_addition`.
const fn add_px_extent(base: Val, inset_dp: f32) -> Val {
    match base {
        Val::Px(value) => Val::Px(value + inset_dp),
        _ => base,
    }
}

/// Captures the inset-free base geometry of every
/// [`Md3SafeAreaPolicy`] carrier that does not have one yet.
///
/// Runs in `Md3CorePlugin`'s `Update` chain directly before
/// [`sync_md3_safe_area_system`], so a surface spawned this frame is
/// synced against its spawn geometry in the same frame.
pub fn capture_md3_safe_area_bases_system(
    mut commands: Commands,
    query: Query<(Entity, &Node), (With<Md3SafeAreaPolicy>, Without<Md3SafeAreaBase>)>,
) {
    for (entity, node) in &query {
        commands
            .entity(entity)
            .insert(Md3SafeAreaBase::capture(node));
    }
}

/// Maximum ancestors the nearest-host resolution walks, matching
/// both nearest walks' caps (`MAX_MEDIA_QUERY_DEPTH` /
/// `MAX_VIEWPORT_CONTEXT_DEPTH`, both 64).
const MAX_HOST_DEPTH: usize = 64;

/// The inset pair one host resolves to: the derived `padding`
/// every maintained edge reads, plus the full `view_padding`
/// basis the `maintainBottomViewPadding` bottom substitution
/// reads (WP-25-1/ADAPT-11).
#[derive(Debug, Clone, Copy, PartialEq)]
struct ResolvedViewportInsets {
    padding: SafeAreaInsets,
    view_padding: SafeAreaInsets,
}

/// Resolves the effective viewport insets for one policy carrier:
/// the nearer of the nearest hosted foundation media query and the
/// nearest hosted Md3 viewport context (ties go to the media query,
/// the canonical primitive), else `fallback` (the resource's
/// `safe_area` + `view_padding_basis`).
///
/// Marked auto-derived pane contexts
/// ([`Md3AutoPaneViewportContext`], WP-25-1/ADAPT-23) are *not*
/// inset hosts: the walk skips them for the Md3-context side and
/// keeps ascending, so a surface inside a measured pane folds the
/// window insets, not the pane's classification zeros.
///
/// Foundation media-query hosts are unaffected (the pane sync never
/// publishes one), and unmarked manual pane contexts keep hosting exactly
/// as before.
fn resolved_viewport_insets(
    entity: Entity,
    media_components: &Query<&MediaQueryDataComponent>,
    viewport_contexts: &Query<&Md3ViewportContextComponent>,
    auto_pane_contexts: &Query<&Md3AutoPaneViewportContext>,
    parents: &Query<&ChildOf>,
    fallback: Option<ResolvedViewportInsets>,
) -> Option<ResolvedViewportInsets> {
    let mut media: Option<(usize, ResolvedViewportInsets)> = None;
    let mut context: Option<(usize, ResolvedViewportInsets)> = None;
    // ADAPT-31: a route surface publishes its consumed media query *on*
    // itself for its descendants (Flutter's MediaQuery widget wraps the
    // child). The surface's own safe-area fold must read the ambient
    // media query above it, not its child-facing reduced reduction, so
    // the walk starts at the parent.
    let mut current = parents.get(entity).ok().map(ChildOf::parent);
    for depth in 0..=MAX_HOST_DEPTH {
        let Some(node) = current else { break };
        if media.is_none()
            && let Ok(hosted) = media_components.get(node)
        {
            let hosted = hosted.0.clone().sanitized();
            media = Some((
                depth,
                ResolvedViewportInsets {
                    padding: hosted.padding(),
                    view_padding: hosted.view_padding,
                },
            ));
        }
        if context.is_none()
            && auto_pane_contexts.get(node).is_err()
            && let Ok(hosted) = viewport_contexts.get(node)
        {
            context = Some((
                depth,
                ResolvedViewportInsets {
                    padding: hosted.0.padding(),
                    view_padding: hosted.0.view_padding_basis(),
                },
            ));
        }
        if media.is_some() && context.is_some() {
            break;
        }
        current = parents.get(node).ok().map(ChildOf::parent);
    }
    match (media, context) {
        (Some((media_depth, insets)), Some((context_depth, context_insets))) => {
            Some(if media_depth <= context_depth {
                insets
            } else {
                context_insets
            })
        }
        (Some((_, insets)), None) | (None, Some((_, insets))) => Some(insets),
        (None, None) => fallback,
    }
}

/// Folds the effective viewport insets into the padding and
/// fixed geometry of every [`Md3SafeAreaPolicy`] carrier.
///
/// Runs in `Md3CorePlugin`'s `Update` chain directly after
/// `sync_md3_viewport_context_system`, so it always sees the final
/// mirrored insets of the frame (per carrier, the nearest hosted
/// media query / viewport context shadows the resource — see the
/// module docs). Host systems ordered after the core chain may still
/// overwrite the viewport resource, and the *next* frame's sync picks
/// that up from the captured base.
///
/// Node fields are only written when the derived value differs, so a
/// steady frame does not dirty the layout. The `bevy_ui` backend plugin
/// registers the same system again in `PostUpdate` after its
/// layout-spec apply (which rewrites changed spec paddings from the
/// spec itself), so a spec change and the safe-area fold land in the
/// same frame instead of one frame apart.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive per-surface fold shared by all four edges plus the mixed-pixel padding layer update"
)]
pub fn sync_md3_safe_area_system(
    viewport: Option<Res<Md3ViewportContext>>,
    media_components: Query<&MediaQueryDataComponent>,
    viewport_contexts: Query<&Md3ViewportContextComponent>,
    auto_pane_contexts: Query<&Md3AutoPaneViewportContext>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
    mut query: Query<
        (Entity, &Md3SafeAreaPolicy, &mut Md3SafeAreaBase, &mut Node),
        Without<PaddingDeltaLayer>,
    >,
    children: Query<&Children>,
    mut delta_layers: Query<(Entity, &PaddingDeltaLayer, &mut Node)>,
) {
    let resource_insets = viewport.as_deref().map(|context| ResolvedViewportInsets {
        padding: context.safe_area,
        view_padding: context.view_padding_basis(),
    });
    let mut seen_owners: Vec<Entity> = Vec::new();
    for (entity, policy, mut base, mut node) in &mut query {
        let viewport_insets = resolved_viewport_insets(
            entity,
            &media_components,
            &viewport_contexts,
            &auto_pane_contexts,
            &parents,
            resource_insets,
        );
        let insets = policy.effective_insets_with_view_padding(
            viewport_insets.map(|resolved| resolved.padding),
            viewport_insets.map(|resolved| resolved.view_padding),
        );
        // Drift re-capture (ADAPT-12): when a host or the backend
        // apply wrote a Node field after the last fold, that field
        // becomes the new inset-free base instead of being overwritten
        // by the stale snapshot. Detected per field so untouched folded
        // fields keep their base and never accrete the inset twice.
        if node.padding.left != base.applied_padding.left {
            base.padding.left = node.padding.left;
        }
        if node.padding.right != base.applied_padding.right {
            base.padding.right = node.padding.right;
        }
        if node.padding.top != base.applied_padding.top {
            base.padding.top = node.padding.top;
        }
        if node.padding.bottom != base.applied_padding.bottom {
            base.padding.bottom = node.padding.bottom;
        }
        if policy.extend_width && node.width != base.applied_width {
            base.width = node.width;
        }
        if policy.extend_height && node.height != base.applied_height {
            base.height = node.height;
        }
        if policy.extend_height && node.min_height != base.applied_min_height {
            base.min_height = node.min_height;
        }
        // With `extend_width`, the maintained horizontal insets grow
        // the width (edge-drag strip) instead of the padding; the
        // covered edge keeps its base padding.
        let left_in_width = policy.extend_width
            && if policy.start_on_left {
                policy.maintain_start
            } else {
                policy.maintain_end
            };
        let right_in_width = policy.extend_width
            && if policy.start_on_left {
                policy.maintain_end
            } else {
                policy.maintain_start
            };
        let left_inset = if left_in_width { 0.0 } else { insets.left };
        let right_inset = if right_in_width { 0.0 } else { insets.right };
        let (left, delta_left) = split_padding_addition(base.padding.left, left_inset);
        let (right, delta_right) = split_padding_addition(base.padding.right, right_inset);
        let (top, delta_top) = split_padding_addition(base.padding.top, insets.top);
        let (bottom, delta_bottom) = split_padding_addition(base.padding.bottom, insets.bottom);
        let padding = UiRect {
            left,
            right,
            top,
            bottom,
        };
        if node.padding != padding {
            node.padding = padding;
        }
        if base.applied_padding != padding {
            base.applied_padding = padding;
        }
        let delta_padding = UiRect {
            left: Val::Px(delta_left),
            right: Val::Px(delta_right),
            top: Val::Px(delta_top),
            bottom: Val::Px(delta_bottom),
        };
        sync_padding_delta_layer(
            &mut commands,
            entity,
            &node,
            delta_padding,
            PaddingDeltaSource::Md3SafeArea,
            &mut delta_layers,
            &children,
        );
        seen_owners.push(entity);
        if policy.extend_width {
            let width = add_px_extent(base.width, insets.left + insets.right);
            if node.width != width {
                node.width = width;
            }
            if base.applied_width != width {
                base.applied_width = width;
            }
        }
        if policy.extend_height {
            let vertical = insets.top + insets.bottom;
            let height = add_px_extent(base.height, vertical);
            if node.height != height {
                node.height = height;
            }
            if base.applied_height != height {
                base.applied_height = height;
            }
            let min_height = add_px_extent(base.min_height, vertical);
            if node.min_height != min_height {
                node.min_height = min_height;
            }
            if base.applied_min_height != min_height {
                base.applied_min_height = min_height;
            }
        }
    }
    cleanup_padding_delta_layers(
        &mut commands,
        &mut delta_layers,
        &children,
        |owner, source| source != PaddingDeltaSource::Md3SafeArea || seen_owners.contains(&owner),
    );
}

#[cfg(test)]
mod tests {
    use super::{Md3SafeAreaPolicy, add_inset, sanitize_safe_area_inset};
    use crate::foundations::breakpoints::SafeAreaInsets;
    use bevy::ui::Val;

    #[test]
    fn overrides_win_over_the_viewport_and_sanitise() {
        // Flutter's `primary` AppBar adds `MediaQuery.padding.top`
        // (`material/app_bar.dart:1189-1190`); a builder override is
        // the Bevy host's hard value for apps without platform
        // insets and must win over a differing viewport edge.
        let viewport = SafeAreaInsets::new(24.0, 3.0, 16.0, 12.0);
        let policy = Md3SafeAreaPolicy::top_primary().top_inset_dp(8.0);
        assert_eq!(
            policy.effective_insets(Some(viewport)),
            SafeAreaInsets::new(8.0, 0.0, 0.0, 0.0)
        );
        assert_eq!(
            Md3SafeAreaPolicy::top_primary()
                .effective_insets(Some(viewport))
                .top,
            24.0
        );
        assert_eq!(
            Md3SafeAreaPolicy::top_primary()
                .top_inset_dp(-4.0)
                .effective_insets(Some(viewport))
                .top,
            0.0
        );
        assert_eq!(
            Md3SafeAreaPolicy::top_primary().effective_insets(None).top,
            0.0,
            "no viewport resource: hard overrides only"
        );
        assert_eq!(sanitize_safe_area_inset(f32::NAN), 0.0);
    }

    #[test]
    fn start_and_end_map_onto_left_and_right_by_direction() {
        // Flutter's rail keeps the start side clear
        // (`material/navigation_rail.dart:556-558`): left in LTR,
        // right in RTL.
        let viewport = SafeAreaInsets::new(0.0, 5.0, 0.0, 12.0);
        let ltr = Md3SafeAreaPolicy::start_edge().effective_insets(Some(viewport));
        assert_eq!(ltr, SafeAreaInsets::new(0.0, 0.0, 0.0, 12.0));
        let rtl = Md3SafeAreaPolicy::start_edge()
            .start_on_left(false)
            .effective_insets(Some(viewport));
        assert_eq!(rtl, SafeAreaInsets::new(0.0, 5.0, 0.0, 0.0));
    }

    #[test]
    fn add_inset_keeps_non_pixel_bases_at_zero_inset() {
        assert_eq!(add_inset(Val::Px(12.0), 0.0), Val::Px(12.0));
        assert_eq!(add_inset(Val::Px(12.0), 24.0), Val::Px(36.0));
        assert_eq!(add_inset(Val::Auto, 0.0), Val::Auto);
        assert_eq!(add_inset(Val::Percent(100.0), 0.0), Val::Percent(100.0));
        // ADAPT-12: positive insets also preserve non-pixel bases.
        assert_eq!(add_inset(Val::Auto, 16.0), Val::Auto);
        assert_eq!(add_inset(Val::Percent(100.0), 16.0), Val::Percent(100.0));
        assert_eq!(super::add_px_extent(Val::Auto, 16.0), Val::Auto);
        assert_eq!(
            super::add_px_extent(Val::Percent(50.0), 16.0),
            Val::Percent(50.0)
        );
        assert_eq!(super::add_px_extent(Val::Px(80.0), 16.0), Val::Px(96.0));
    }

    #[test]
    fn nearest_media_query_padding_wins_over_the_viewport_resource() {
        use super::{capture_md3_safe_area_bases_system, sync_md3_safe_area_system};
        use bevy::app::{App, Update};
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::ecs::schedule::IntoScheduleConfigs;
        use bevy::prelude::Node;
        use bevy_ui_foundation::{MediaQueryData, MediaQueryDataComponent};

        // ADAPT-01/02: Flutter's bars read `MediaQuery.paddingOf`
        // (`app_bar.dart:1189-1190`, `navigation_bar.dart:291-292`);
        // a scaffold-body ancestor hosting the surgery value (80dp
        // bottom-widgets height) shadows the viewport resource (34dp)
        // for surfaces inside the body.
        let mut app = App::new();
        app.insert_resource(
            crate::foundations::breakpoints::Md3ViewportContext::new(400.0, 800.0)
                .with_safe_area(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0)),
        )
        .add_systems(
            Update,
            (
                capture_md3_safe_area_bases_system,
                sync_md3_safe_area_system,
            )
                .chain(),
        );
        let body = app
            .world_mut()
            .spawn(MediaQueryDataComponent(
                MediaQueryData::default().with_padding(SafeAreaInsets::new(0.0, 0.0, 80.0, 0.0)),
            ))
            .id();
        let surface = app
            .world_mut()
            .spawn((
                ChildOf(body),
                Md3SafeAreaPolicy::bottom_bar(),
                Node {
                    height: Val::Px(80.0),
                    ..Node::default()
                },
            ))
            .id();
        app.update();
        app.update();
        let node = app
            .world()
            .get::<Node>(surface)
            .map(|node| (node.padding.bottom, node.height));
        assert_eq!(node, Some((Val::Px(80.0), Val::Px(160.0))));
    }

    #[test]
    fn nearer_md3_pane_context_wins_over_a_window_media_query() {
        use super::{capture_md3_safe_area_bases_system, sync_md3_safe_area_system};
        use crate::foundations::breakpoints::{Md3ViewportContext, Md3ViewportContextComponent};
        use bevy::app::{App, Update};
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::ecs::schedule::IntoScheduleConfigs;
        use bevy::prelude::Node;
        use bevy_ui_foundation::{MediaQueryData, MediaQueryDataComponent};

        // Depth decides between the two host kinds: the pane context
        // (10dp, the pane box already deflated by ancestor padding)
        // sits below the window media query (80dp), so the surface
        // folds 10dp — neither the window value nor the resource 34dp.
        let mut app = App::new();
        app.insert_resource(
            Md3ViewportContext::new(400.0, 800.0)
                .with_safe_area(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0)),
        )
        .add_systems(
            Update,
            (
                capture_md3_safe_area_bases_system,
                sync_md3_safe_area_system,
            )
                .chain(),
        );
        let window = app
            .world_mut()
            .spawn(MediaQueryDataComponent(
                MediaQueryData::default().with_padding(SafeAreaInsets::new(0.0, 0.0, 80.0, 0.0)),
            ))
            .id();
        let pane = app
            .world_mut()
            .spawn((
                ChildOf(window),
                Md3ViewportContextComponent(
                    Md3ViewportContext::new(300.0, 600.0)
                        .with_safe_area(SafeAreaInsets::new(0.0, 0.0, 10.0, 0.0)),
                ),
            ))
            .id();
        let surface = app
            .world_mut()
            .spawn((
                ChildOf(pane),
                Md3SafeAreaPolicy::bottom_bar(),
                Node {
                    height: Val::Px(80.0),
                    ..Node::default()
                },
            ))
            .id();
        app.update();
        app.update();
        let node = app
            .world()
            .get::<Node>(surface)
            .map(|node| (node.padding.bottom, node.height));
        assert_eq!(node, Some((Val::Px(10.0), Val::Px(90.0))));
    }

    #[test]
    fn maintain_bottom_view_padding_reads_the_view_padding_basis() {
        // Flutter `SafeArea.maintainBottomViewPadding`
        // (`widgets/safe_area.dart:117-119`): with the keyboard up
        // (300 dp viewInsets over a 34 dp viewPadding) the derived
        // padding bottom is 0, but the flagged policy keeps the
        // full 34 dp basis — the `NavigationBar` case
        // (`material/navigation_bar.dart:121,266-292`).
        let padding = SafeAreaInsets::new(0.0, 0.0, 0.0, 0.0);
        let basis = SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0);
        let flagged = Md3SafeAreaPolicy::bottom_bar().maintain_bottom_view_padding(true);
        assert_eq!(
            flagged
                .effective_insets_with_view_padding(Some(padding), Some(basis))
                .bottom,
            34.0
        );
        assert_eq!(
            Md3SafeAreaPolicy::bottom_bar()
                .effective_insets_with_view_padding(Some(padding), Some(basis))
                .bottom,
            0.0,
            "flag off keeps the keyboard-shrunk padding"
        );
        assert_eq!(
            flagged.effective_insets(Some(padding)).bottom,
            0.0,
            "the legacy form without a basis falls back to padding"
        );
        assert_eq!(
            flagged
                .bottom_inset_dp(7.0)
                .effective_insets_with_view_padding(Some(padding), Some(basis))
                .bottom,
            7.0,
            "a hard bottom override wins over the basis"
        );
        assert_eq!(
            Md3SafeAreaPolicy::new()
                .maintain_bottom_view_padding(true)
                .effective_insets_with_view_padding(Some(padding), Some(basis))
                .bottom,
            0.0,
            "the flag alone does not maintain the edge"
        );
    }

    #[test]
    fn is_inert_ignores_bottom_view_padding_source_without_edge() {
        assert!(Md3SafeAreaPolicy::new().is_inert());
        assert!(
            Md3SafeAreaPolicy::new()
                .maintain_bottom_view_padding(true)
                .is_inert(),
            "view-padding source alone maintains no edge"
        );
        assert!(!Md3SafeAreaPolicy::bottom_bar().is_inert());
    }

    #[test]
    fn maintain_bottom_view_padding_folds_the_basis_through_the_sync() {
        use super::{capture_md3_safe_area_bases_system, sync_md3_safe_area_system};
        use bevy::app::{App, Update};
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::ecs::schedule::IntoScheduleConfigs;
        use bevy::prelude::Node;
        use bevy_ui_foundation::{MediaQueryData, MediaQueryDataComponent};

        // Hosted media query with the keyboard up: padding bottom
        // collapses to 0, viewPadding bottom stays 34. The flagged
        // bar keeps its 34 dp (height 80 + 34), its unflagged twin
        // collapses with the padding.
        let mut app = App::new();
        app.insert_resource(crate::foundations::breakpoints::Md3ViewportContext::new(
            400.0, 800.0,
        ))
        .add_systems(
            Update,
            (
                capture_md3_safe_area_bases_system,
                sync_md3_safe_area_system,
            )
                .chain(),
        );
        let host = app
            .world_mut()
            .spawn(MediaQueryDataComponent(
                MediaQueryData::default()
                    .with_view_padding(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0))
                    .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0)),
            ))
            .id();
        let flagged = app
            .world_mut()
            .spawn((
                ChildOf(host),
                Md3SafeAreaPolicy::bottom_bar().maintain_bottom_view_padding(true),
                Node {
                    height: Val::Px(80.0),
                    ..Node::default()
                },
            ))
            .id();
        let plain = app
            .world_mut()
            .spawn((
                ChildOf(host),
                Md3SafeAreaPolicy::bottom_bar(),
                Node {
                    height: Val::Px(80.0),
                    ..Node::default()
                },
            ))
            .id();
        app.update();
        app.update();
        let geometry = |entity| {
            app.world()
                .get::<Node>(entity)
                .map(|node| (node.padding.bottom, node.height))
        };
        assert_eq!(geometry(flagged), Some((Val::Px(34.0), Val::Px(114.0))));
        assert_eq!(geometry(plain), Some((Val::Px(0.0), Val::Px(80.0))));
    }

    #[test]
    fn auto_pane_context_does_not_shadow_the_window_bottom_inset() {
        use super::{capture_md3_safe_area_bases_system, sync_md3_safe_area_system};
        use crate::adaptive::{ListDetailScaffold, sync_adaptive_pane_contexts_system};
        use crate::foundations::breakpoints::{
            Md3AutoPaneViewportContext, Md3ViewportContext, Md3ViewportContextComponent,
        };
        use bevy::app::{App, Update};
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::ecs::schedule::IntoScheduleConfigs;
        use bevy::math::Vec2;
        use bevy::prelude::{ComputedNode, Node};
        use bevy_ui_foundation::{MediaQueryData, MediaQueryDataComponent};

        // WP-25-1/ADAPT-23 regression: the pane sync derives a
        // zero-inset context (500 dp pane in a 1600 dp window) and
        // marks it transparent, so the bottom-bar surface inside
        // folds the window bottom inset 34 (80 + 34) — before the
        // fix it folded the pane's 0 and lost the safe area.
        let mut app = App::new();
        app.insert_resource(
            Md3ViewportContext::new(1600.0, 900.0)
                .with_safe_area(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0)),
        )
        .add_systems(
            Update,
            (
                sync_adaptive_pane_contexts_system,
                capture_md3_safe_area_bases_system,
                sync_md3_safe_area_system,
            )
                .chain(),
        );
        let window = app
            .world_mut()
            .spawn(MediaQueryDataComponent(
                MediaQueryData::default()
                    .with_view_padding(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0)),
            ))
            .id();
        let pane = app
            .world_mut()
            .spawn((
                ChildOf(window),
                ListDetailScaffold::new(),
                ComputedNode {
                    size: Vec2::new(500.0, 800.0),
                    ..ComputedNode::default()
                },
            ))
            .id();
        let surface = app
            .world_mut()
            .spawn((
                ChildOf(pane),
                Md3SafeAreaPolicy::bottom_bar(),
                Node {
                    height: Val::Px(80.0),
                    ..Node::default()
                },
            ))
            .id();
        app.update();
        app.update();

        let pane_context = app
            .world()
            .get::<Md3ViewportContextComponent>(pane)
            .map_or_default(|context| context.0.clone());
        assert_eq!(
            pane_context.width_dp, 500.0,
            "the pane keeps its classification width"
        );
        assert_eq!(
            pane_context.safe_area.bottom, 0.0,
            "the classification context stays inset-free"
        );
        assert!(
            app.world()
                .get::<Md3AutoPaneViewportContext>(pane)
                .is_some(),
            "and it is marked transparent for insets"
        );
        let node = app
            .world()
            .get::<Node>(surface)
            .map(|node| (node.padding.bottom, node.height));
        assert_eq!(node, Some((Val::Px(34.0), Val::Px(114.0))));
    }

    #[test]
    fn safe_area_drift_recaptures_host_node_edits() {
        use super::{capture_md3_safe_area_bases_system, sync_md3_safe_area_system};
        use bevy::app::{App, Update};
        use bevy::ecs::schedule::IntoScheduleConfigs;
        use bevy::prelude::Node;
        use bevy::ui::UiRect;

        let mut app = App::new();
        app.insert_resource(
            crate::foundations::breakpoints::Md3ViewportContext::new(400.0, 800.0)
                .with_safe_area(SafeAreaInsets::new(0.0, 0.0, 16.0, 0.0)),
        )
        .add_systems(
            Update,
            (
                capture_md3_safe_area_bases_system,
                sync_md3_safe_area_system,
            )
                .chain(),
        );
        let bar = app
            .world_mut()
            .spawn((
                Md3SafeAreaPolicy::bottom_bar(),
                Node {
                    height: Val::Px(80.0),
                    min_height: Val::Px(0.0),
                    padding: UiRect::axes(Val::Px(16.0), Val::Px(12.0)),
                    ..Node::default()
                },
            ))
            .id();
        app.update();
        app.update();
        let node = app.world().get::<Node>(bar).cloned().unwrap_or_default();
        assert_eq!(node.padding.bottom, Val::Px(28.0), "12 base + 16 inset");
        assert_eq!(node.height, Val::Px(96.0));

        // Host drift: a later Node edit becomes the new base instead of
        // the stale snapshot overwriting it on the next sync.
        if let Some(mut node) = app.world_mut().entity_mut(bar).get_mut::<Node>() {
            node.padding.bottom = Val::Px(40.0);
            node.height = Val::Px(100.0);
        }
        app.update();
        let node = app.world().get::<Node>(bar).cloned().unwrap_or_default();
        assert_eq!(
            node.padding.bottom,
            Val::Px(56.0),
            "host 40 becomes the new base (+ 16 inset)"
        );
        assert_eq!(node.height, Val::Px(116.0), "host 100 + 16 inset");
        assert_eq!(
            node.padding.top,
            Val::Px(12.0),
            "untouched edges do not accrete the inset twice"
        );
    }

    #[test]
    fn non_pixel_extents_and_padding_survive_the_safe_area_fold() {
        use super::{capture_md3_safe_area_bases_system, sync_md3_safe_area_system};
        use bevy::app::{App, Update};
        use bevy::ecs::schedule::IntoScheduleConfigs;
        use bevy::prelude::Node;
        use bevy::ui::UiRect;

        let mut app = App::new();
        app.insert_resource(
            crate::foundations::breakpoints::Md3ViewportContext::new(400.0, 800.0)
                .with_safe_area(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0)),
        )
        .add_systems(
            Update,
            (
                capture_md3_safe_area_bases_system,
                sync_md3_safe_area_system,
            )
                .chain(),
        );
        let bar = app
            .world_mut()
            .spawn((
                Md3SafeAreaPolicy::bottom_bar(),
                Node {
                    height: Val::Auto,
                    min_height: Val::Percent(50.0),
                    padding: UiRect::all(Val::Percent(10.0)),
                    ..Node::default()
                },
            ))
            .id();
        app.update();
        let node = app.world().get::<Node>(bar).cloned().unwrap_or_default();
        assert_eq!(node.padding.bottom, Val::Percent(10.0));
        assert_eq!(node.height, Val::Auto);
        assert_eq!(node.min_height, Val::Percent(50.0));
    }
}
