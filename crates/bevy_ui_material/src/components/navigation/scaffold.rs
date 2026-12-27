//! Minimal spawnable Material Design 3 `Scaffold` layout.
//!
//! Flutter's `Scaffold` (`material/scaffold.dart:1683-1713`) composes an
//! app bar, a body, a bottom navigation bar, persistent footer buttons, a
//! floating action button, snackbars, and drawers into one layout, with
//! `contentTop`/`contentBottom` geometry (`scaffold.dart:1038-1112`).
//!
//! This module mirrors it as a Bevy flex column plus an absolute overlay
//! host: the app-bar slot spans the top, the body slot grows in the middle,
//! and the footer and bottom-bar slots stack at the bottom. The FAB,
//! snackbar host, and drawer host live in the overlay.
//!
//! WP-9 adds the remaining Flutter slots as hosts in the same tree: the
//! end drawer (a second full-size overlay host, topmost), the persistent
//! bottom sheet (anchored on `contentBottom` inside the overlay, below the
//! drawers), and the material banner (a full-width strip below the app bar
//! that pushes the body content down).
//!
//! It also adds the
//! `persistentFooterAlignment`/`persistentFooterDecoration` attributes and
//! the `drawerEdgeDragWidth` override (see [`super::scaffold_slots`]).
//!
//! Re-audit F08: the root background is the explicit `background_color`
//! builder value or the theme `surface` (`scaffoldBackgroundColor`,
//! `theme_data.dart:453`).
//!
//! App-bar auto-leading (md-nav WP-7, NAV-04): a host that spawns its
//! navigation drawer into `drawer_host_entity` can stamp an
//! `Md3AppBarLeadingContext` carrying that drawer entity on this scaffold
//! root.
//!
//! Any app bar below the scaffold without an explicit leading then implies
//! a drawer button (or a back/close button when the context carries
//! dismissal instead), mirroring Flutter's `automaticallyImplyLeading`
//! (`material/app_bar.dart:197`, `:1008-1015`).
//!
//! The implication is deferred to a frame sync, so the context may be
//! stamped after the scaffold spawned. End-drawer implication into trailing
//! actions is not part of that simplified scope: hosts spawn an end-drawer
//! button manually.
//!
//! Deliberate simplifications against Flutter are documented in
//! `plans/md-surfaces.md` (F01/M01):
//!
//! * The FAB animator is the simplified WP-10 pass: scale-out, jump,
//!   scale-in over `2 × kFloatingActionButtonSegue`, with no entrance
//!   rotation (see [`super::scaffold_fab`]).
//! * The body `MediaQuery` padding rewrite is published as a foundation
//!   `MediaQueryDataComponent` on the body slot by
//!   [`sync_md3_scaffold_system`] (WP-24-3/ADAPT-02), on top of the same
//!   values the geometry layer exposes
//!   ([`Md3ScaffoldGeometry::body_top_padding_dp`] /
//!   [`Md3ScaffoldGeometry::body_bottom_padding_dp`]).
//! * That rewrite mirrors `_BodyBuilder`'s `copyWith(padding:)` surgery
//!   (`scaffold.dart:977-982`), so a `SafeArea` inside the body reads the
//!   app-bar/bottom-widgets-inflated padding once instead of counting the
//!   window insets a second time.
//! * Only the first registered scaffold receives messenger snackbars (see
//!   `scaffold_messenger`).

use bevy::color::Color;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands, Children};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::ui::{
    AlignItems, BackgroundColor, ComputedNode, Display, FlexDirection, JustifyContent, Node,
    PositionType, UiTransform, Val,
};
use bevy_ui_foundation::layout::{SafeAreaNode, TextDirection};
use bevy_ui_foundation::motion::AnimatedTransformState;
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{MediaQueryData, MediaQueryDataComponent};

use super::scaffold_fab::{
    FabAnimatorFrame, Md3FabAnimator, Md3FabAnimatorState, computed_scaffold_size,
    fab_contained_bottom_inset_dp, fab_docked_bottom_inset_dp, fab_top_left_dp, fab_top_offset_dp,
    fab_transform_seed, measured_height, measured_width, translation_dp,
};
// The FAB placement enums live with the animator and offset formulas
// in `scaffold_fab` (WP-10 split for the LOC limit); re-exported here
// so `navigation::scaffold::Md3FabLocation` keeps resolving.
pub use super::scaffold_fab::{Md3FabLocation, Md3FabPhysicalHorizontal, Md3FabVerticalPlacement};
use super::scaffold_slots::{
    Md3ScaffoldFooterAlignment, Md3ScaffoldFooterDecoration, collect_edge_strip_entities,
    md3_viewport_from_media_query, resolve_scaffold_geometry_with_slots, scaffold_base_media_query,
    scaffold_body_media_query, spawn_banner_slot, spawn_bottom_sheet_host, spawn_end_drawer_host,
    spawn_footer_slot,
};
use crate::foundations::breakpoints::Md3ViewportContext;
use crate::foundations::color::SemanticToken;
use crate::foundations::safe_area_sync::{Md3SafeAreaBase, Md3SafeAreaPolicy};
use crate::foundations::theme::{LayoutDirection, Md3Theme, ThemeBackgroundColor};

/// Edge margin of a floating action button inside its scaffold, in `dp`.
///
/// Flutter's `kFloatingActionButtonMargin` is `16.0`
/// (`floating_action_button_location.dart:25`).
pub const SCAFFOLD_FAB_MARGIN_DP: f32 = 16.0;

/// Diameter of the standard FAB in `dp`, used as the fallback FAB height
/// for the static top locations when the spawned FAB reports no measured
/// height yet (Flutter's default FAB size is `56 dp`).
pub const SCAFFOLD_FAB_STANDARD_DIAMETER_DP: f32 = 56.0;

/// Resolved scaffold body geometry for one frame.
///
/// This is the Bevy counterpart of the `contentTop`/`contentBottom`
/// computation in Flutter's `_ScaffoldLayout.performLayout`
/// (`material/scaffold.dart:1034-1112`): distances are measured from the
/// scaffold's top/bottom edges in `dp` after the bottom widgets, safe area,
/// and view insets are combined.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Md3ScaffoldGeometry {
    /// Distance from the scaffold top to the body's top edge: `0.0` when
    /// the body extends behind the app bar, else the app-bar height
    /// (`scaffold.dart:1040`).
    pub content_top_dp: f32,
    /// Distance from the scaffold bottom to the content bottom edge:
    /// `max(min_inset_bottom, bottom_widgets_height)`
    /// (`scaffold.dart:1085-1088`).
    pub content_bottom_inset_dp: f32,
    /// Distance from the scaffold bottom to the body's bottom edge: `0.0`
    /// when `extend_body` lets the body run underneath the bottom widgets,
    /// else [`Self::content_bottom_inset_dp`]
    /// (`scaffold.dart:1093-1101`).
    pub body_bottom_inset_dp: f32,
    /// Bottom inset the layout must respect before bottom widgets are
    /// considered: `MediaQuery.padding` with its bottom *replaced* by
    /// the resize-gated keyboard view inset — `0.0` when resizing is
    /// off or no keyboard is up (`scaffold.dart:3217-3219`, re-audit
    /// F07). This is a replacement, never a maximum with the safe area.
    pub min_inset_bottom_dp: f32,
    /// Bottom `minViewPadding` for interactive elements the scaffold
    /// positions (FAB, snackbars): the full view-padding bottom,
    /// collapsed to `0.0` only while a keyboard inset is up under
    /// resizing (`scaffold.dart:3223-3225`).
    pub min_view_padding_bottom_dp: f32,
    /// Combined height of the footer and bottom-bar slots in `dp`.
    pub bottom_height_dp: f32,
    /// Distance from the scaffold bottom to a float FAB's bottom edge:
    /// the content-bottom inset plus the float safe margin, lifted
    /// over the bottom sheet when one is present (`FabFloatOffsetY`,
    /// `floating_action_button_location.dart:555-580`).
    pub fab_float_bottom_inset_dp: f32,
    /// Distance from the scaffold bottom to a docked FAB's bottom edge
    /// (`FabDockedOffsetY`, `floating_action_button_location.dart:590-629`),
    /// resolved with the standard 56 dp FAB diameter because the pure
    /// resolver has no measured FAB height; the scaffold sync
    /// recomputes the inset from the measured wrapper height before
    /// writing it.
    pub fab_docked_bottom_inset_dp: f32,
    /// Distance from the scaffold bottom to a contained FAB's bottom
    /// edge (`FabContainedOffsetY`,
    /// `floating_action_button_location.dart:638-661`), resolved like
    /// [`Self::fab_docked_bottom_inset_dp`] with the standard diameter.
    pub fab_contained_bottom_inset_dp: f32,
    /// Height of the app-bar slot in `dp`.
    pub app_bar_height_dp: f32,
    /// Measured height of the material-banner slot in `dp` (`0.0` when
    /// the slot is empty). The banner contributes to
    /// [`Self::content_top_dp`], not to the content bottom
    /// (`scaffold.dart:1071-1079`).
    pub material_banner_height_dp: f32,
    /// Measured height of the persistent bottom-sheet slot in `dp`
    /// (`0.0` when the slot is empty).
    pub bottom_sheet_height_dp: f32,
    /// Distance from the scaffold bottom to the bottom sheet's bottom
    /// edge — by construction [`Self::content_bottom_inset_dp`], the
    /// anchor `contentBottom` the sheet stacks on
    /// (`scaffold.dart:1143-1153`).
    pub bottom_sheet_bottom_inset_dp: f32,
    /// Effective `MediaQuery.padding.top` inside the body subtree
    /// (`_BodyBuilder`, `scaffold.dart:966-975`): the app-bar + banner
    /// height when the body extends behind the app bar, else the
    /// viewport padding top. The scaffold sync publishes the same
    /// value as the body slot's `MediaQueryDataComponent` padding
    /// (WP-24-3/ADAPT-02), so subtree `SafeArea`s read it directly.
    pub body_top_padding_dp: f32,
    /// Effective `MediaQuery.padding.bottom` inside the body subtree
    /// (`_BodyBuilder`, `scaffold.dart:966-975`): the bottom-widgets
    /// height when the body extends, else the viewport padding
    /// bottom. Published on the body slot together with
    /// [`Self::body_top_padding_dp`] (see there).
    pub body_bottom_padding_dp: f32,
}

/// Collapses a non-finite or negative extent to `0.0`.
pub(crate) const fn sanitise_extent(extent_dp: f32) -> f32 {
    positive_or(extent_dp, 0.0)
}

/// Resolves scaffold body geometry from the viewport and slot heights.
///
/// `bottom_height_dp` is the combined footer + bottom-bar height and
/// `app_bar_height_dp` the app-bar slot height, as last measured by
/// [`sync_md3_scaffold_system`] (or `0.0` before the first measurement).
///
/// The formulas follow `_ScaffoldLayout` (`scaffold.dart:1034-1112`):
/// `contentBottom` is the bottom edge raised by the greater of the bottom
/// widgets and the minimum bottom inset.
///
/// `extend_body` only extends the body underneath the bottom widgets while
/// the minimum inset fits underneath them too.
///
/// This is the slot-free resolution; the banner- and bottom-sheet-aware
/// variant is
/// [`super::scaffold_slots::resolve_scaffold_geometry_with_slots`], which
/// this function delegates to with zero slot heights.
#[must_use]
#[deprecated = "use resolve_scaffold_geometry_with_slots with zero slot heights"]
pub fn resolve_scaffold_geometry(
    viewport: &Md3ViewportContext,
    bottom_height_dp: f32,
    app_bar_height_dp: f32,
    extend_body: bool,
    extend_body_behind_app_bar: bool,
    resize_to_avoid_bottom_inset: bool,
) -> Md3ScaffoldGeometry {
    resolve_scaffold_geometry_with_slots(
        viewport,
        bottom_height_dp,
        app_bar_height_dp,
        0.0,
        0.0,
        extend_body,
        extend_body_behind_app_bar,
        false,
        resize_to_avoid_bottom_inset,
    )
}

/// Concrete no-FAB closure type for the `fab: None` argument of
/// [`Md3Scaffold::spawn`]. Public so callers can annotate
/// `None::<Md3ScaffoldNoFabSlot>` without spelling out the
/// higher-ranked fn-pointer type.
pub type Md3ScaffoldNoFabSlot = for<'a> fn(&mut ChildSpawnerCommands<'a>);

/// Marker component for an [`Md3Scaffold`] root.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ScaffoldMarker;

/// Runtime state of a spawned [`Md3Scaffold`].
///
/// Installed on the scaffold root at spawn; slot entity handles are stable
/// for the scaffold's lifetime (slots are never respawned — hosts populate
/// the footer/drawer hosts through the handles below). Heights are refreshed
/// every frame by [`sync_md3_scaffold_system`].
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity state; each flag mirrors an independent Scaffold property (extendBody, extendBodyBehindAppBar, extendBodyBehindMaterialBanner, resizeToAvoidBottomInset)"
)]
pub struct Md3ScaffoldState {
    /// Entity of the app-bar slot container.
    pub app_bar_entity: Entity,
    /// Entity of the body slot container (the flex-growing middle slot).
    pub body_entity: Entity,
    /// Entity of the persistent-footer slot (an `OverflowBarNode` row
    /// hosts populate with footer buttons).
    pub footer_entity: Entity,
    /// Entity of the bottom-bar slot container.
    pub bottom_bar_entity: Entity,
    /// Entity of the FAB wrapper in the overlay, when a FAB was spawned.
    pub fab_entity: Option<Entity>,
    /// Entity of the snackbar host in the overlay; messenger snackbars are
    /// spawned as its children.
    pub snackbar_host_entity: Entity,
    /// Entity of the drawer host in the overlay; hosts spawn drawers here.
    pub drawer_host_entity: Entity,
    /// Entity of the end-drawer host in the overlay (topmost); hosts
    /// spawn the end drawer here (WP-9, Flutter's `endDrawer`).
    pub end_drawer_host_entity: Entity,
    /// Entity of the persistent bottom-sheet host in the overlay,
    /// anchored on `contentBottom` by the sync (WP-9).
    pub bottom_sheet_entity: Entity,
    /// Entity of the material-banner slot below the app bar (WP-9);
    /// hosts may also populate it after spawn.
    pub banner_entity: Entity,
    /// Entity of the absolute overlay container holding the FAB wrapper,
    /// snackbar host, bottom-sheet host, and drawer hosts.
    pub overlay_entity: Entity,
    /// Static FAB placement chosen at spawn.
    pub fab_location: Md3FabLocation,
    /// Animator applied when [`Self::fab_location`] changes at runtime
    /// (Flutter's `floatingActionButtonAnimator`, default scaling).
    pub fab_animator: Md3FabAnimator,
    /// Whether the body extends underneath the bottom widgets.
    pub extend_body: bool,
    /// Whether the body extends underneath the app bar.
    pub extend_body_behind_app_bar: bool,
    /// Whether the body extends underneath the material banner
    /// (Flutter derives this from a non-zero banner elevation,
    /// `scaffold.dart:3107-3113`; the builder flag is the scaffold-level
    /// equivalent).
    pub extend_body_behind_material_banner: bool,
    /// Whether a positive `view_insets.bottom` (keyboard) shrinks the body.
    pub resize_to_avoid_bottom_inset: bool,
    /// Explicit `drawerEdgeDragWidth` override in `dp` (`None` keeps
    /// the drawer builder's own width; Flutter's `null` default is
    /// 20 dp plus the alignment-side padding, resolved by
    /// [`super::scaffold_slots::effective_drawer_edge_drag_width_dp`]).
    pub drawer_edge_drag_width_dp: Option<f32>,
    /// Explicit root background colour chosen at spawn (`None` tracks
    /// the theme `surface` token instead).
    pub background_color: Option<Color>,
    /// Persistent-footer alignment chosen at spawn.
    pub persistent_footer_alignment: Md3ScaffoldFooterAlignment,
    /// Persistent-footer decoration chosen at spawn.
    pub persistent_footer_decoration: Md3ScaffoldFooterDecoration,
    /// Combined footer + bottom-bar height measured last frame, in `dp`.
    pub bottom_height_dp: f32,
    /// App-bar slot height measured last frame, in `dp`.
    pub app_bar_height_dp: f32,
    /// Material-banner slot height measured last frame, in `dp`.
    pub banner_height_dp: f32,
    /// Bottom-sheet slot height measured last frame, in `dp`.
    pub bottom_sheet_height_dp: f32,
}

impl Md3ScaffoldState {
    /// Resolves the current body geometry against `viewport`,
    /// including the measured banner and bottom-sheet slot heights.
    #[must_use]
    pub fn geometry(&self, viewport: &Md3ViewportContext) -> Md3ScaffoldGeometry {
        resolve_scaffold_geometry_with_slots(
            viewport,
            self.bottom_height_dp,
            self.app_bar_height_dp,
            self.banner_height_dp,
            self.bottom_sheet_height_dp,
            self.extend_body,
            self.extend_body_behind_app_bar,
            self.extend_body_behind_material_banner,
            self.resize_to_avoid_bottom_inset,
        )
    }

    /// Resolves the effective edge-drag width for a drawer in this
    /// scaffold (Flutter's `drawerEdgeDragWidth ?? 20 + padding`,
    /// `material/drawer.dart:653-661`).
    ///
    /// Hosts that spawn a drawer outside the scaffold's drawer hosts pass
    /// this to `Md3NavigationDrawer::edge_drag_width_dp`; strips spawned
    /// inside the hosts are retuned by [`sync_md3_scaffold_system`].
    #[must_use]
    #[deprecated = "use the free effective_drawer_edge_drag_width_dp in scaffold_slots"]
    pub fn effective_drawer_edge_drag_width_dp(
        &self,
        viewport: &Md3ViewportContext,
        end_drawer: bool,
        direction: LayoutDirection,
    ) -> f32 {
        super::scaffold_slots::effective_drawer_edge_drag_width_dp(
            self.drawer_edge_drag_width_dp,
            viewport,
            end_drawer,
            direction,
        )
    }

    /// Returns the content-bottom inset (distance from the scaffold bottom
    /// to the body's content bottom edge) for `viewport`.
    #[must_use]
    pub fn content_bottom_inset_dp(&self, viewport: &Md3ViewportContext) -> f32 {
        self.geometry(viewport).content_bottom_inset_dp
    }
}

/// Builder for a minimal spawnable Material Design 3 scaffold.
///
/// Configure the geometry flags, the static FAB location, the root
/// background, and the WP-9 slot attributes, then call [`Self::spawn`]
/// with slot closures (or [`Self::spawn_with_slots`] for the full slot
/// set).
///
/// Each closure receives the slot's `ChildSpawnerCommands` and spawns its
/// widget tree into the slot (for example
/// `Md3AppBar::new(..).spawn(slot, theme)`); empty closures leave the slot
/// empty.
///
/// The footer, drawer, end-drawer, bottom-sheet, and banner slots are host
/// containers: populate them after spawn through the [`Md3ScaffoldState`]
/// entity handles.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity builder; each flag mirrors an independent Scaffold property (extendBody, extendBodyBehindAppBar, extendBodyBehindMaterialBanner, resizeToAvoidBottomInset)"
)]
pub struct Md3Scaffold {
    extend_body: bool,
    extend_body_behind_app_bar: bool,
    extend_body_behind_material_banner: bool,
    resize_to_avoid_bottom_inset: bool,
    fab_location: Md3FabLocation,
    fab_animator: Md3FabAnimator,
    background_color: Option<Color>,
    drawer_edge_drag_width_dp: Option<f32>,
    persistent_footer_alignment: Md3ScaffoldFooterAlignment,
    persistent_footer_decoration: Md3ScaffoldFooterDecoration,
}

impl Default for Md3Scaffold {
    fn default() -> Self {
        Self {
            extend_body: false,
            extend_body_behind_app_bar: false,
            extend_body_behind_material_banner: false,
            // Flutter defaults `resizeToAvoidBottomInset` to true when the
            // parameter is null (`scaffold.dart:2776-2778`).
            resize_to_avoid_bottom_inset: true,
            fab_location: Md3FabLocation::EndFloat,
            fab_animator: Md3FabAnimator::Scaling,
            background_color: None,
            drawer_edge_drag_width_dp: None,
            persistent_footer_alignment: Md3ScaffoldFooterAlignment::End,
            persistent_footer_decoration: Md3ScaffoldFooterDecoration::None,
        }
    }
}

impl Md3Scaffold {
    /// Creates a scaffold with Flutter's flag defaults (`extendBody` and
    /// `extendBodyBehindAppBar` off, resize-to-avoid-bottom-inset on,
    /// `endFloat` FAB location).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            extend_body: false,
            extend_body_behind_app_bar: false,
            extend_body_behind_material_banner: false,
            resize_to_avoid_bottom_inset: true,
            fab_location: Md3FabLocation::EndFloat,
            fab_animator: Md3FabAnimator::Scaling,
            background_color: None,
            drawer_edge_drag_width_dp: None,
            persistent_footer_alignment: Md3ScaffoldFooterAlignment::End,
            persistent_footer_decoration: Md3ScaffoldFooterDecoration::None,
        }
    }

    /// Sets whether the body extends underneath the bottom widgets
    /// (Flutter's `extendBody`, `scaffold.dart:1705`).
    #[must_use]
    pub const fn extend_body(mut self, extend: bool) -> Self {
        self.extend_body = extend;
        self
    }

    /// Sets whether the body extends underneath the app bar (Flutter's
    /// `extendBodyBehindAppBar`, `scaffold.dart:1706`).
    #[must_use]
    pub const fn extend_body_behind_app_bar(mut self, extend: bool) -> Self {
        self.extend_body_behind_app_bar = extend;
        self
    }

    /// Sets whether the body extends underneath the material banner
    /// instead of being pushed below it.
    ///
    /// Flutter has no such scaffold parameter: it derives the behaviour
    /// from a non-zero banner elevation
    /// (`extendBodyBehindMaterialBanner`, `scaffold.dart:3107-3113`); this
    /// flag is the scaffold-level equivalent for banners spawned through
    /// the banner slot.
    #[must_use]
    pub const fn extend_body_behind_material_banner(mut self, extend: bool) -> Self {
        self.extend_body_behind_material_banner = extend;
        self
    }

    /// Sets whether a positive keyboard view inset shrinks the body
    /// (Flutter's `resizeToAvoidBottomInset`, default `true`).
    #[must_use]
    pub const fn resize_to_avoid_bottom_inset(mut self, resize: bool) -> Self {
        self.resize_to_avoid_bottom_inset = resize;
        self
    }

    /// Sets the static FAB placement (Flutter's
    /// `floatingActionButtonLocation`, default `endFloat`).
    #[must_use]
    pub const fn fab_location(mut self, location: Md3FabLocation) -> Self {
        self.fab_location = location;
        self
    }

    /// Alias of [`Self::fab_location`] mirroring Flutter's parameter name.
    #[must_use]
    pub const fn floating_action_button_location(self, location: Md3FabLocation) -> Self {
        self.fab_location(location)
    }

    /// Returns whether the body extends underneath the bottom widgets.
    #[must_use]
    pub const fn is_extend_body(self) -> bool {
        self.extend_body
    }

    /// Returns whether the body extends underneath the app bar.
    #[must_use]
    pub const fn is_extend_body_behind_app_bar(self) -> bool {
        self.extend_body_behind_app_bar
    }

    /// Returns whether keyboard view insets shrink the body.
    #[must_use]
    pub const fn is_resize_to_avoid_bottom_inset(self) -> bool {
        self.resize_to_avoid_bottom_inset
    }

    /// Returns the static FAB placement.
    #[must_use]
    pub const fn fab_location_value(self) -> Md3FabLocation {
        self.fab_location
    }

    /// Sets the animator applied when the FAB location changes at
    /// runtime (Flutter's `floatingActionButtonAnimator`, default
    /// [`Md3FabAnimator::Scaling`]). Runtime changes go through
    /// `Md3ScaffoldState::fab_location`; the spawn-time location never
    /// animates.
    #[must_use]
    pub const fn fab_animator(mut self, animator: Md3FabAnimator) -> Self {
        self.fab_animator = animator;
        self
    }

    /// Alias of [`Self::fab_animator`] mirroring Flutter's parameter name.
    #[must_use]
    pub const fn floating_action_button_animator(self, animator: Md3FabAnimator) -> Self {
        self.fab_animator(animator)
    }

    /// Returns the FAB animator.
    #[must_use]
    pub const fn fab_animator_value(self) -> Md3FabAnimator {
        self.fab_animator
    }

    /// Returns whether the body extends underneath the material banner.
    #[must_use]
    pub const fn is_extend_body_behind_material_banner(self) -> bool {
        self.extend_body_behind_material_banner
    }

    /// Sets the scaffold root background colour (Flutter's
    /// `backgroundColor`, `scaffold.dart:1701,1894`). Without an
    /// explicit colour the root tracks the theme `surface` token
    /// (`scaffoldBackgroundColor` defaults to `colorScheme.surface`,
    /// `theme_data.dart:453`). An explicit colour is a spawn-time
    /// snapshot and does not follow later theme changes.
    #[must_use]
    pub const fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Returns the explicit root background colour, if set.
    #[must_use]
    pub const fn background_color_value(self) -> Option<Color> {
        self.background_color
    }

    /// Sets the `drawerEdgeDragWidth` override in `dp` (Flutter,
    /// `scaffold.dart:1710,1973`).
    ///
    /// `Some(width)` wins verbatim for the edge-drag strips of drawers
    /// spawned inside this scaffold's drawer hosts (`0.0` disables a
    /// strip); `None` keeps each drawer builder's width (Flutter default
    /// 20 dp plus alignment-side padding). Negative or non-finite widths
    /// sanitise to `0.0`.
    #[must_use]
    #[allow(
        clippy::missing_const_for_fn,
        reason = "Option::map is not const-stable on this toolchain, so the setter cannot be const"
    )]
    pub fn drawer_edge_drag_width_dp(mut self, width_dp: Option<f32>) -> Self {
        self.drawer_edge_drag_width_dp = width_dp.map(sanitise_extent);
        self
    }

    /// Returns the explicit drawer edge-drag width override, if set.
    #[must_use]
    pub const fn drawer_edge_drag_width_dp_value(self) -> Option<f32> {
        self.drawer_edge_drag_width_dp
    }

    /// Sets the persistent-footer alignment inside its `OverflowBar`
    /// (Flutter's `persistentFooterAlignment`, default `centerEnd`,
    /// `scaffold.dart:1693,1811`).
    #[must_use]
    pub const fn persistent_footer_alignment(
        mut self,
        alignment: Md3ScaffoldFooterAlignment,
    ) -> Self {
        self.persistent_footer_alignment = alignment;
        self
    }

    /// Returns the persistent-footer alignment.
    #[must_use]
    pub const fn persistent_footer_alignment_value(self) -> Md3ScaffoldFooterAlignment {
        self.persistent_footer_alignment
    }

    /// Sets the persistent-footer decoration (Flutter's
    /// `persistentFooterDecoration`, `scaffold.dart:1694,1822`).
    #[must_use]
    pub const fn persistent_footer_decoration(
        mut self,
        decoration: Md3ScaffoldFooterDecoration,
    ) -> Self {
        self.persistent_footer_decoration = decoration;
        self
    }

    /// Returns the persistent-footer decoration.
    #[must_use]
    pub const fn persistent_footer_decoration_value(self) -> Md3ScaffoldFooterDecoration {
        self.persistent_footer_decoration
    }

    /// Spawns the scaffold under `parent` and returns the root entity.
    ///
    /// `app_bar`, `body`, and `bottom_bar` closures spawn their widget
    /// trees into the matching full-width slot; `fab`, when given, spawns
    /// into the absolutely positioned FAB wrapper in the overlay host.
    ///
    /// The root carries [`Md3ScaffoldState`] with every slot entity
    /// handle. The WP-9 slots (end drawer, bottom sheet, banner) stay empty
    /// hosts here; use [`Self::spawn_with_slots`] to spawn into them.
    pub fn spawn<FAppBar, FBody, FBottom, FFab>(
        self,
        parent: &mut ChildSpawnerCommands<'_>,
        theme: &Md3Theme,
        app_bar: FAppBar,
        body: FBody,
        bottom_bar: FBottom,
        fab: Option<FFab>,
    ) -> Entity
    where
        FAppBar: FnOnce(&mut ChildSpawnerCommands<'_>),
        FBody: FnOnce(&mut ChildSpawnerCommands<'_>),
        FBottom: FnOnce(&mut ChildSpawnerCommands<'_>),
        FFab: FnOnce(&mut ChildSpawnerCommands<'_>),
    {
        self.spawn_with_slots(
            parent,
            theme,
            app_bar,
            body,
            bottom_bar,
            fab,
            None::<Md3ScaffoldNoFabSlot>,
            None::<Md3ScaffoldNoFabSlot>,
            None::<Md3ScaffoldNoFabSlot>,
        )
    }

    /// Spawns the scaffold with the full WP-9 slot set and returns the
    /// root entity.
    ///
    /// Behaves exactly like [`Self::spawn`] for the app-bar/body/
    /// bottom-bar/FAB slots, and additionally spawns the given closures
    /// into the new hosts:
    ///
    /// * `banner` into the full-width strip below the app bar,
    /// * `bottom_sheet` into the persistent bottom sheet anchored on
    ///   `contentBottom`,
    /// * `end_drawer` into the topmost end-drawer host (for example an
    ///   end-placement `Md3NavigationDrawer`).
    ///
    /// A `None` slot stays an empty host that hosts can populate later
    /// through the [`Md3ScaffoldState`] handles. Existing [`Self::spawn`]
    /// callers are unaffected.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the slot tree and its hosts"
    )]
    pub fn spawn_with_slots<FAppBar, FBody, FBottom, FFab, FEndDrawer, FBottomSheet, FBanner>(
        self,
        parent: &mut ChildSpawnerCommands<'_>,
        theme: &Md3Theme,
        app_bar: FAppBar,
        body: FBody,
        bottom_bar: FBottom,
        fab: Option<FFab>,
        end_drawer: Option<FEndDrawer>,
        bottom_sheet: Option<FBottomSheet>,
        banner: Option<FBanner>,
    ) -> Entity
    where
        FAppBar: FnOnce(&mut ChildSpawnerCommands<'_>),
        FBody: FnOnce(&mut ChildSpawnerCommands<'_>),
        FBottom: FnOnce(&mut ChildSpawnerCommands<'_>),
        FFab: FnOnce(&mut ChildSpawnerCommands<'_>),
        FEndDrawer: FnOnce(&mut ChildSpawnerCommands<'_>),
        FBottomSheet: FnOnce(&mut ChildSpawnerCommands<'_>),
        FBanner: FnOnce(&mut ChildSpawnerCommands<'_>),
    {
        let extend_body = self.extend_body;
        let extend_behind = self.extend_body_behind_app_bar;
        let fab_location = self.fab_location;
        let fab_animator = self.fab_animator;
        let direction = theme.direction;
        let footer_direction = match direction {
            LayoutDirection::Ltr => TextDirection::Ltr,
            LayoutDirection::Rtl => TextDirection::Rtl,
        };
        let footer_border_color = theme.color_scheme().outline_variant;
        let fab_node = initial_fab_node(fab_location, direction);

        let mut app_bar_entity = Entity::PLACEHOLDER;
        let mut body_entity = Entity::PLACEHOLDER;
        let mut footer_entity = Entity::PLACEHOLDER;
        let mut bottom_bar_entity = Entity::PLACEHOLDER;
        let mut fab_entity: Option<Entity> = None;
        let mut snackbar_host_entity = Entity::PLACEHOLDER;
        let mut drawer_host_entity = Entity::PLACEHOLDER;
        let mut end_drawer_host_entity = Entity::PLACEHOLDER;
        let mut bottom_sheet_entity = Entity::PLACEHOLDER;
        let mut banner_entity = Entity::PLACEHOLDER;
        let mut overlay_entity = Entity::PLACEHOLDER;

        let mut root = parent.spawn((
            Md3ScaffoldMarker,
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..Node::default()
            },
        ));
        let root_entity = root.id();
        // Root background (re-audit F08): Flutter paints
        // `backgroundColor ?? theme.scaffoldBackgroundColor`
        // (`scaffold.dart:3234`, `theme_data.dart:453` defaults the
        // latter to `colorScheme.surface`). An explicit builder colour
        // is a static snapshot; the default tracks the surface token.
        match self.background_color {
            Some(color) => {
                root.insert(BackgroundColor(color));
            }
            None => {
                root.insert((
                    BackgroundColor(theme.color_scheme().color(SemanticToken::Surface)),
                    ThemeBackgroundColor::new(SemanticToken::Surface),
                ));
            }
        }

        root.with_children(|slots| {
            // AppBar slot: full width at the top; absolute when the body
            // extends behind it so the body slot starts at the top edge.
            let mut app_slot = slots.spawn(Node {
                width: Val::Percent(100.0),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                position_type: if extend_behind {
                    PositionType::Absolute
                } else {
                    PositionType::Relative
                },
                top: if extend_behind {
                    Val::Px(0.0)
                } else {
                    Val::Auto
                },
                left: if extend_behind {
                    Val::Px(0.0)
                } else {
                    Val::Auto
                },
                right: if extend_behind {
                    Val::Px(0.0)
                } else {
                    Val::Auto
                },
                ..Node::default()
            });
            app_bar_entity = app_slot.id();
            app_slot.with_children(app_bar);

            // Material-banner slot (WP-9): absolute full-width strip
            // under the app bar; the sync pins its top to the app-bar
            // height and pads the body slot by its height (Flutter's
            // `contentTop` banner share, `scaffold.dart:1071-1079`).
            banner_entity = spawn_banner_slot(slots, banner);

            // Body slot: grows into the remaining column height.
            let mut body_slot = slots.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..Node::default()
            });
            body_entity = body_slot.id();
            body_slot.with_children(body);

            // Persistent-footer slot: Flutter lays the footer buttons in
            // an `OverflowBar(spacing: 8, overflowAlignment: end)` inside
            // 8 dp padding under the configured decoration, aligned
            // center-end by default (`scaffold.dart:3127-3151`). The
            // foundation `OverflowBarNode` flips it to a column on
            // overflow; hosts populate it via the state handle because the
            // buttons are not a spawn-time closure slot.
            footer_entity = spawn_footer_slot(
                slots,
                footer_direction,
                self.persistent_footer_alignment,
                self.persistent_footer_decoration,
                footer_border_color,
                extend_body,
            );

            // Bottom-bar slot: full width at the bottom; absolute when the
            // body extends underneath it. The sync lifts the footer above
            // it by the measured bottom-bar height.
            let mut bottom_slot = slots.spawn(Node {
                width: Val::Percent(100.0),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                position_type: if extend_body {
                    PositionType::Absolute
                } else {
                    PositionType::Relative
                },
                bottom: if extend_body { Val::Px(0.0) } else { Val::Auto },
                left: if extend_body { Val::Px(0.0) } else { Val::Auto },
                right: if extend_body { Val::Px(0.0) } else { Val::Auto },
                ..Node::default()
            });
            bottom_bar_entity = bottom_slot.id();
            bottom_slot.with_children(bottom_bar);

            // Overlay host: absolute, full-size, input-transparent. The
            // FAB wrapper, snackbar host, bottom-sheet host, and drawer
            // hosts are positioned children (in paint order: sheet
            // below the drawers, WP-9); only the spawned widgets
            // themselves pick.
            let mut overlay = slots.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    right: Val::Px(0.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    ..Node::default()
                },
                Pickable::IGNORE,
            ));
            overlay_entity = overlay.id();
            overlay.with_children(|hosts| {
                if let Some(fab_slot) = fab {
                    // The wrapper carries the settled animator transform
                    // pair so a later `fab_location` change tweens its
                    // `UiTransform` through the foundation motion step
                    // (WP-10; Flutter's scaling animator).
                    let (animator_state, animator_transform) = fab_transform_seed();
                    let mut wrapper = hosts.spawn((fab_node, animator_state, animator_transform));
                    fab_entity = Some(wrapper.id());
                    wrapper.with_children(fab_slot);
                }
                let mut snackbar_host = hosts.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        right: Val::Px(0.0),
                        bottom: Val::Px(0.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Stretch,
                        ..Node::default()
                    },
                    Pickable::IGNORE,
                ));
                snackbar_host_entity = snackbar_host.id();
                snackbar_host.with_children(|_| {});

                // Persistent bottom-sheet host (WP-9): anchored on
                // `contentBottom` by the sync, above the snackbar host.
                bottom_sheet_entity = spawn_bottom_sheet_host(hosts, bottom_sheet);

                let mut drawer_host = hosts.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        right: Val::Px(0.0),
                        top: Val::Px(0.0),
                        bottom: Val::Px(0.0),
                        ..Node::default()
                    },
                    Pickable::IGNORE,
                ));
                drawer_host_entity = drawer_host.id();
                drawer_host.with_children(|_| {});

                // End-drawer host (WP-9): topmost overlay container so
                // an end drawer paints above the bottom sheet and the
                // start drawer host (plan Z-order: drawer > sheet >
                // banner; the banner lives outside the overlay).
                end_drawer_host_entity = spawn_end_drawer_host(hosts, end_drawer);
            });
        });

        let state = Md3ScaffoldState {
            app_bar_entity,
            body_entity,
            footer_entity,
            bottom_bar_entity,
            fab_entity,
            snackbar_host_entity,
            drawer_host_entity,
            end_drawer_host_entity,
            bottom_sheet_entity,
            banner_entity,
            overlay_entity,
            fab_location,
            fab_animator,
            extend_body,
            extend_body_behind_app_bar: self.extend_body_behind_app_bar,
            extend_body_behind_material_banner: self.extend_body_behind_material_banner,
            resize_to_avoid_bottom_inset: self.resize_to_avoid_bottom_inset,
            drawer_edge_drag_width_dp: self.drawer_edge_drag_width_dp,
            background_color: self.background_color,
            persistent_footer_alignment: self.persistent_footer_alignment,
            persistent_footer_decoration: self.persistent_footer_decoration,
            bottom_height_dp: 0.0,
            app_bar_height_dp: 0.0,
            banner_height_dp: 0.0,
            bottom_sheet_height_dp: 0.0,
        };
        root.commands()
            .entity(root_entity)
            .insert((state, Md3FabAnimatorState::new(fab_location)));
        root_entity
    }

    /// Spawns the scaffold without a floating action button.
    ///
    /// Convenience wrapper over [`Self::spawn`] with
    /// `fab: None::<Md3ScaffoldNoFabSlot>` pre-filled, so the common
    /// no-FAB call sites do not need a type annotation on the `None`.
    #[deprecated = "pass None::<Md3ScaffoldNoFabSlot> to spawn_with_slots directly"]
    pub fn spawn_without_fab<FAppBar, FBody, FBottom>(
        self,
        parent: &mut ChildSpawnerCommands<'_>,
        theme: &Md3Theme,
        app_bar: FAppBar,
        body: FBody,
        bottom_bar: FBottom,
    ) -> Entity
    where
        FAppBar: FnOnce(&mut ChildSpawnerCommands<'_>),
        FBody: FnOnce(&mut ChildSpawnerCommands<'_>),
        FBottom: FnOnce(&mut ChildSpawnerCommands<'_>),
    {
        self.spawn(
            parent,
            theme,
            app_bar,
            body,
            bottom_bar,
            None::<Md3ScaffoldNoFabSlot>,
        )
    }

    /// Spawns the scaffold with the WP-9 slots and without a floating
    /// action button.
    ///
    /// Convenience wrapper over [`Self::spawn_with_slots`] with
    /// `fab: None::<Md3ScaffoldNoFabSlot>` pre-filled.
    #[deprecated = "pass None::<Md3ScaffoldNoFabSlot> to spawn_with_slots directly"]
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the documented slot closure contract of spawn_with_slots"
    )]
    pub fn spawn_with_slots_without_fab<
        FAppBar,
        FBody,
        FBottom,
        FEndDrawer,
        FBottomSheet,
        FBanner,
    >(
        self,
        parent: &mut ChildSpawnerCommands<'_>,
        theme: &Md3Theme,
        app_bar: FAppBar,
        body: FBody,
        bottom_bar: FBottom,
        end_drawer: Option<FEndDrawer>,
        bottom_sheet: Option<FBottomSheet>,
        banner: Option<FBanner>,
    ) -> Entity
    where
        FAppBar: FnOnce(&mut ChildSpawnerCommands<'_>),
        FBody: FnOnce(&mut ChildSpawnerCommands<'_>),
        FBottom: FnOnce(&mut ChildSpawnerCommands<'_>),
        FEndDrawer: FnOnce(&mut ChildSpawnerCommands<'_>),
        FBottomSheet: FnOnce(&mut ChildSpawnerCommands<'_>),
        FBanner: FnOnce(&mut ChildSpawnerCommands<'_>),
    {
        self.spawn_with_slots(
            parent,
            theme,
            app_bar,
            body,
            bottom_bar,
            None::<Md3ScaffoldNoFabSlot>,
            end_drawer,
            bottom_sheet,
            banner,
        )
    }
}

/// Builds the FAB wrapper node for a static location before the first
/// viewport sync (zero insets, `16 dp` margin; the sync refines offsets
/// from the live viewport and slot heights).
fn initial_fab_node(location: Md3FabLocation, direction: LayoutDirection) -> Node {
    let horizontal = location.physical_horizontal(direction);
    let (left, right) = match horizontal {
        Md3FabPhysicalHorizontal::Left => (Val::Px(SCAFFOLD_FAB_MARGIN_DP), Val::Auto),
        Md3FabPhysicalHorizontal::Center => (Val::Px(0.0), Val::Px(0.0)),
        Md3FabPhysicalHorizontal::Right => (Val::Auto, Val::Px(SCAFFOLD_FAB_MARGIN_DP)),
    };
    let (top, bottom) = match location.vertical_placement() {
        Md3FabVerticalPlacement::Top => (Val::Px(0.0), Val::Auto),
        Md3FabVerticalPlacement::Float => (Val::Auto, Val::Px(SCAFFOLD_FAB_MARGIN_DP)),
        // Docked/contained insets resolve from the measured bottom
        // widgets in the first sync; the zero-geometry formula result
        // (clamped to the scaffold bottom) is the pre-sync placeholder,
        // exactly like the float margin above.
        Md3FabVerticalPlacement::Docked => (
            Val::Auto,
            Val::Px(fab_docked_bottom_inset_dp(
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                SCAFFOLD_FAB_STANDARD_DIAMETER_DP,
            )),
        ),
        Md3FabVerticalPlacement::Contained => (
            Val::Auto,
            Val::Px(fab_contained_bottom_inset_dp(
                0.0,
                0.0,
                SCAFFOLD_FAB_STANDARD_DIAMETER_DP,
            )),
        ),
    };
    Node {
        position_type: PositionType::Absolute,
        left,
        right,
        top,
        bottom,
        flex_direction: FlexDirection::Row,
        justify_content: match horizontal {
            Md3FabPhysicalHorizontal::Left => JustifyContent::FlexStart,
            Md3FabPhysicalHorizontal::Center => JustifyContent::Center,
            Md3FabPhysicalHorizontal::Right => JustifyContent::FlexEnd,
        },
        align_items: AlignItems::Center,
        ..Node::default()
    }
}

/// Keeps every scaffold's slot geometry in step with the viewport.
///
/// Registered by `Md3NavigationPlugin`. Per scaffold the system measures
/// the app-bar, bottom-widget, banner, and bottom-sheet heights, resolves
/// [`Md3ScaffoldGeometry`], then writes back:
///
/// * the root's bottom padding (the residual inset below the in-flow
///   bottom widgets, or the body's own bottom inset when the body extends
///   behind them),
/// * the absolute positioning of the extend slots,
/// * the banner top and the body slot's top padding (the banner's
///   `contentTop` share),
/// * the bottom-sheet host's `contentBottom` anchor,
/// * the FAB wrapper offsets (plus the WP-10 location animator when
///   `fab_location` changed),
/// * the snackbar host's bottom offset,
/// * the drawer edge-drag strip base widths under the drawer hosts.
///
/// It also publishes the body slot's `MediaQueryDataComponent`:
/// `_BodyBuilder`'s padding surgery (`scaffold.dart:977-982`, see
/// `scaffold_body_media_query`) over the nearest hosted media query reduced
/// by `SafeArea` ancestors.
///
/// The component is updated only when the derived value changes, so a
/// `SafeArea` inside the body reads the inflated top/bottom padding exactly
/// once (WP-24-3/ADAPT-02).
///
/// The scaffold's own geometry (`contentBottom`, `minInsets`, FAB margins)
/// resolves against that same nearest media query projected back to a
/// viewport context (WP-25-1/ADAPT-24), like Flutter reading
/// `MediaQuery.of(context)` once for both.
///
/// Without a hosted ancestor the base derives from the viewport resource,
/// so plain hosts are unchanged. Missing viewport/theme resources degrade
/// to zero insets and LTR, mirroring the headless tolerance of the other
/// frame systems.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive per-scaffold geometry write-back for every slot"
)]
#[allow(
    clippy::float_cmp,
    reason = "exact equality is the write guard for layout-measured slot heights: the values are assigned verbatim from measured_height, so an epsilon would either rewrite state on every frame or swallow real height changes"
)]
pub fn sync_md3_scaffold_system(
    mut commands: Commands,
    viewport: Option<Res<Md3ViewportContext>>,
    theme: Option<Res<Md3Theme>>,
    media: Option<Res<MediaQueryData>>,
    parents: Query<&ChildOf>,
    safe_area_nodes: Query<&SafeAreaNode>,
    mut body_media: Query<&mut MediaQueryDataComponent>,
    mut scaffolds: Query<(Entity, &mut Md3ScaffoldState)>,
    mut nodes: Query<&mut Node>,
    computed: Query<&ComputedNode>,
    children: Query<&Children>,
    policies: Query<&Md3SafeAreaPolicy>,
    mut safe_area_bases: Query<&mut Md3SafeAreaBase>,
    mut fab_animators: Query<&mut Md3FabAnimatorState>,
    mut fab_transforms: Query<(&mut AnimatedTransformState, &mut UiTransform)>,
) {
    let viewport = viewport.as_deref().cloned().unwrap_or_default();
    let direction = theme
        .as_deref()
        .map_or(LayoutDirection::Ltr, |theme| theme.direction);

    for (root_entity, mut state) in &mut scaffolds {
        let app_bar_height =
            measured_height(state.app_bar_entity, &mut nodes, &computed, &children, 0);
        let bottom_bar_height =
            measured_height(state.bottom_bar_entity, &mut nodes, &computed, &children, 0);
        // An empty footer host contributes nothing: Flutter adds the
        // slot only for non-null `persistentFooterButtons`
        // (`scaffold.dart:3317,1153-1167`), so the permanent host's
        // 16 dp of padding must not count as `contentBottom` while it
        // carries no children (the slot node is also `Display::None`
        // in that state, see `spawn_footer_slot`).
        let footer_has_children = children
            .get(state.footer_entity)
            .is_ok_and(|kids| !kids.is_empty());
        let footer_height = if footer_has_children {
            measured_height(state.footer_entity, &mut nodes, &computed, &children, 0)
        } else {
            0.0
        };
        let banner_height =
            measured_height(state.banner_entity, &mut nodes, &computed, &children, 0);
        let bottom_sheet_height = measured_height(
            state.bottom_sheet_entity,
            &mut nodes,
            &computed,
            &children,
            0,
        );
        if state.app_bar_height_dp != app_bar_height {
            state.app_bar_height_dp = app_bar_height;
        }
        let bottom_height = bottom_bar_height + footer_height;
        if state.bottom_height_dp != bottom_height {
            state.bottom_height_dp = bottom_height;
        }
        if state.banner_height_dp != banner_height {
            state.banner_height_dp = banner_height;
        }
        if state.bottom_sheet_height_dp != bottom_sheet_height {
            state.bottom_sheet_height_dp = bottom_sheet_height;
        }
        // Geometry source (WP-25-1/ADAPT-24): the nearest hosted
        // media query (reduced by `SafeArea` ancestors), falling
        // back to the foundation resource, then the viewport
        // resource — the same base the body surgery below publishes
        // from, so `contentBottom`/`minInsets`/FAB margins and the
        // body's subtree media query never disagree. Flutter reads
        // `MediaQuery.of(context)` once for both
        // (`scaffold.dart:966-982,3217-3225`).
        let base_media = scaffold_base_media_query(
            root_entity,
            &viewport,
            media.as_deref(),
            &body_media,
            &parents,
            &safe_area_nodes,
        );
        let geometry_viewport = md3_viewport_from_media_query(&base_media);
        let geometry = state.geometry(&geometry_viewport);
        let safe_top = sanitise_extent(geometry_viewport.safe_area.top);
        let safe_left = sanitise_extent(geometry_viewport.safe_area.left);
        let safe_right = sanitise_extent(geometry_viewport.safe_area.right);

        // Root bottom padding: with in-flow bottom widgets the body's
        // bottom edge sits `bottom_height` above the padding edge, so
        // the padding carries only the residual inset; when the body
        // extends behind absolute bottom widgets it carries the body's
        // own bottom inset directly.
        let root_padding_bottom = if state.extend_body {
            geometry.body_bottom_inset_dp
        } else {
            (geometry.body_bottom_inset_dp - geometry.bottom_height_dp).max(0.0)
        };
        if let Ok(mut node) = nodes.get_mut(root_entity)
            && node.padding.bottom != Val::Px(root_padding_bottom)
        {
            node.padding.bottom = Val::Px(root_padding_bottom);
        }

        // App-bar slot: absolute at the top only when extending behind it.
        if let Ok(mut node) = nodes.get_mut(state.app_bar_entity) {
            let (position_type, top, left, right) = if state.extend_body_behind_app_bar {
                (
                    PositionType::Absolute,
                    Val::Px(0.0),
                    Val::Px(0.0),
                    Val::Px(0.0),
                )
            } else {
                (PositionType::Relative, Val::Auto, Val::Auto, Val::Auto)
            };
            if node.position_type != position_type {
                node.position_type = position_type;
            }
            if node.top != top {
                node.top = top;
            }
            if node.left != left {
                node.left = left;
            }
            if node.right != right {
                node.right = right;
            }
        }

        // Material banner (WP-9): pinned under the app bar
        // (`Offset(0, appBarHeight)`, `scaffold.dart:1071-1074`); the
        // body slot carries the banner height as top padding so body
        // content starts below it like Flutter's `contentTop` does —
        // unless the body extends behind the banner.
        if let Ok(mut node) = nodes.get_mut(state.banner_entity)
            && node.top != Val::Px(app_bar_height)
        {
            node.top = Val::Px(app_bar_height);
        }
        let body_padding_top = if state.extend_body_behind_material_banner {
            0.0
        } else {
            banner_height
        };
        if let Ok(mut node) = nodes.get_mut(state.body_entity)
            && node.padding.top != Val::Px(body_padding_top)
        {
            node.padding.top = Val::Px(body_padding_top);
        }

        // Body media query (WP-24-3/ADAPT-02): publish `_BodyBuilder`'s
        // surgery on the body slot so descendant `SafeArea`s read the
        // app-bar/bottom-widgets-inflated padding instead of counting
        // the window insets a second time. The base is the nearest
        // hosted media query computed above for the geometry (or the
        // resource/viewport fallback), already reduced by `SafeArea`
        // ancestors above this scaffold.
        let body_component = MediaQueryDataComponent::new(scaffold_body_media_query(
            base_media,
            state.extend_body,
            state.extend_body_behind_app_bar,
            app_bar_height,
            banner_height,
            bottom_height,
        ));
        match body_media.get_mut(state.body_entity) {
            Ok(mut existing) => {
                if *existing != body_component {
                    *existing = body_component;
                }
            }
            Err(_) => {
                commands.entity(state.body_entity).insert(body_component);
            }
        }

        // Bottom & footer slots: absolute only when extending; the footer
        // stacks above the bottom bar by its measured height.
        if let Ok(mut node) = nodes.get_mut(state.bottom_bar_entity) {
            let (position_type, bottom, left, right) = if state.extend_body {
                (
                    PositionType::Absolute,
                    Val::Px(0.0),
                    Val::Px(0.0),
                    Val::Px(0.0),
                )
            } else {
                (PositionType::Relative, Val::Auto, Val::Auto, Val::Auto)
            };
            if node.position_type != position_type {
                node.position_type = position_type;
            }
            if node.bottom != bottom {
                node.bottom = bottom;
            }
            if node.left != left {
                node.left = left;
            }
            if node.right != right {
                node.right = right;
            }
        }
        if let Ok(mut node) = nodes.get_mut(state.footer_entity) {
            let display = if footer_has_children {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != display {
                node.display = display;
            }
            let (position_type, bottom, left, right) = if state.extend_body {
                (
                    PositionType::Absolute,
                    Val::Px(bottom_bar_height),
                    Val::Px(0.0),
                    Val::Px(0.0),
                )
            } else {
                (PositionType::Relative, Val::Auto, Val::Auto, Val::Auto)
            };
            if node.position_type != position_type {
                node.position_type = position_type;
            }
            if node.bottom != bottom {
                node.bottom = bottom;
            }
            if node.left != left {
                node.left = left;
            }
            if node.right != right {
                node.right = right;
            }
        }

        // Snackbar host bottom: the greater of contentBottom and the
        // min-view-padding bottom. Flutter anchors a fixed bar on
        // contentBottom and lets its internal `SafeArea` add the view
        // padding (`scaffold.dart:1235,1247`); a floating bar's base is
        // `min(contentBottom, height - minViewPadding.bottom)`
        // (`scaffold.dart:1235-1247`). The Bevy host serves both
        // behaviours from one anchor and the snackbar widget adds no
        // safe-area fold of its own, so the host takes the max: the
        // bar clears the bottom widgets, the safe area, and (when
        // resizing) the keyboard in every case. Floating bars add
        // their own inset margin inside `Md3Snackbar::spawn_entry`.
        let snackbar_host_bottom = geometry
            .content_bottom_inset_dp
            .max(geometry.min_view_padding_bottom_dp);
        if let Ok(mut node) = nodes.get_mut(state.snackbar_host_entity)
            && node.bottom != Val::Px(snackbar_host_bottom)
        {
            node.bottom = Val::Px(snackbar_host_bottom);
        }

        // Persistent bottom-sheet host (WP-9): bottom edge exactly on
        // contentBottom (`scaffold.dart:1143-1153`), so the sheet sits
        // on top of the bottom bar but below the drawer hosts.
        if let Ok(mut node) = nodes.get_mut(state.bottom_sheet_entity)
            && node.bottom != Val::Px(geometry.bottom_sheet_bottom_inset_dp)
        {
            node.bottom = Val::Px(geometry.bottom_sheet_bottom_inset_dp);
        }

        // Drawer edge-drag width (WP-9): an explicit scaffold width
        // retunes the captured base width of every edge strip spawned
        // under this scaffold's drawer hosts. The safe-area sync stays
        // the single writer of the strip nodes' widths (base +
        // alignment-side padding), so this only rewrites the base.
        if let Some(width_dp) = state.drawer_edge_drag_width_dp {
            let strips = collect_edge_strip_entities(
                [state.drawer_host_entity, state.end_drawer_host_entity],
                &children,
                &policies,
            );
            for strip in strips {
                if let Ok(mut base) = safe_area_bases.get_mut(strip)
                    && base.width() != Val::Px(width_dp)
                {
                    base.set_width(Val::Px(width_dp));
                }
            }
        }

        // FAB wrapper offsets per location, then the WP-10 animator:
        // the wrapper `Node` insets always resolve to the current
        // location (Flutter lays the FAB out at the animator's output
        // offset, `scaffold.dart:1182-1187`); a place change since the
        // last frame tweens the wrapper `UiTransform` from the previous
        // position to the new one through the foundation motion step.
        if let Some(fab_entity) = state.fab_entity {
            let horizontal = state.fab_location.physical_horizontal(direction);
            let (left, right) = match horizontal {
                Md3FabPhysicalHorizontal::Left => {
                    (Val::Px(SCAFFOLD_FAB_MARGIN_DP + safe_left), Val::Auto)
                }
                Md3FabPhysicalHorizontal::Center => (Val::Px(0.0), Val::Px(0.0)),
                Md3FabPhysicalHorizontal::Right => {
                    (Val::Auto, Val::Px(SCAFFOLD_FAB_MARGIN_DP + safe_right))
                }
            };
            let fab_height = measured_height(fab_entity, &mut nodes, &computed, &children, 0);
            let fab_height = if fab_height > 0.0 {
                fab_height
            } else {
                SCAFFOLD_FAB_STANDARD_DIAMETER_DP
            };
            let fab_width = measured_width(fab_entity, &mut nodes, &computed, &children, 0);
            let fab_width = if fab_width > 0.0 {
                fab_width
            } else {
                SCAFFOLD_FAB_STANDARD_DIAMETER_DP
            };
            let (top, bottom) = match state.fab_location.vertical_placement() {
                Md3FabVerticalPlacement::Top => (
                    Val::Px(fab_top_offset_dp(app_bar_height, fab_height, safe_top)),
                    Val::Auto,
                ),
                Md3FabVerticalPlacement::Float => {
                    (Val::Auto, Val::Px(geometry.fab_float_bottom_inset_dp))
                }
                Md3FabVerticalPlacement::Docked => (
                    Val::Auto,
                    Val::Px(fab_docked_bottom_inset_dp(
                        geometry.content_bottom_inset_dp,
                        geometry.min_inset_bottom_dp,
                        geometry.min_view_padding_bottom_dp,
                        geometry.bottom_sheet_height_dp,
                        0.0,
                        fab_height,
                    )),
                ),
                Md3FabVerticalPlacement::Contained => (
                    Val::Auto,
                    Val::Px(fab_contained_bottom_inset_dp(
                        geometry.content_bottom_inset_dp,
                        geometry.min_view_padding_bottom_dp,
                        fab_height,
                    )),
                ),
            };
            // Previous insets (the animator's begin offsets) must be
            // read before this frame's write below replaces them.
            let previous_insets = nodes
                .get_mut(fab_entity)
                .ok()
                .map(|node| (node.left, node.right, node.top, node.bottom));
            if let Ok(mut node) = nodes.get_mut(fab_entity) {
                if node.left != left {
                    node.left = left;
                }
                if node.right != right {
                    node.right = right;
                }
                if node.top != top {
                    node.top = top;
                }
                if node.bottom != bottom {
                    node.bottom = bottom;
                }
            }
            if let Some((prev_left, prev_right, prev_top, prev_bottom)) = previous_insets
                && let Ok((mut transform_state, mut transform)) = fab_transforms.get_mut(fab_entity)
                && let Ok(mut animator_state) = fab_animators.get_mut(root_entity)
            {
                let scaffold_size_dp = computed_scaffold_size(
                    root_entity,
                    &computed,
                    Vec2::new(geometry_viewport.width_dp, geometry_viewport.height_dp),
                );
                let fab_size_dp = Vec2::new(fab_width, fab_height);
                let previous_position_dp = fab_top_left_dp(
                    prev_left,
                    prev_right,
                    prev_top,
                    prev_bottom,
                    scaffold_size_dp,
                    fab_size_dp,
                );
                let target_position_dp =
                    fab_top_left_dp(left, right, top, bottom, scaffold_size_dp, fab_size_dp);
                let visual_position_dp =
                    target_position_dp + translation_dp(&transform, fab_size_dp);
                let mut next_transform = *transform;
                animator_state.drive(FabAnimatorFrame {
                    transform_state: &mut transform_state,
                    transform: &mut next_transform,
                    location: state.fab_location,
                    animator: state.fab_animator,
                    previous_position_dp,
                    visual_position_dp,
                    target_position_dp,
                    fab_size_dp,
                });
                transform.set_if_neq(next_transform);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::scaffold_slots::resolve_scaffold_geometry_with_slots;
    use super::{Md3FabLocation, Md3FabPhysicalHorizontal, SCAFFOLD_FAB_MARGIN_DP};
    use crate::foundations::breakpoints::{Md3ViewportContext, SafeAreaInsets};
    use crate::foundations::theme::LayoutDirection;

    const fn viewport(safe_bottom: f32, keyboard_bottom: f32) -> Md3ViewportContext {
        Md3ViewportContext::new(400.0, 800.0)
            .with_safe_area(SafeAreaInsets::new(0.0, 0.0, safe_bottom, 0.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, keyboard_bottom, 0.0))
    }

    #[test]
    fn content_bottom_is_the_greater_of_bottom_widgets_and_min_inset() {
        // `_ScaffoldLayout`: `contentBottom = bottom - max(minInsets.bottom,
        // bottomWidgetsHeight)` (`scaffold.dart:1085-1088`), with
        // `minInsets.bottom` *replaced* by the keyboard inset
        // (`scaffold.dart:3217-3219`, re-audit F07): with no keyboard
        // up it is 0 even under a 24 dp safe area, and the safe share
        // lives on in `minViewPadding` (`scaffold.dart:3223-3225`).
        let geometry = resolve_scaffold_geometry_with_slots(
            &viewport(24.0, 0.0),
            80.0,
            64.0,
            0.0,
            0.0,
            false,
            false,
            false,
            true,
        );
        assert_eq!(geometry.min_inset_bottom_dp, 0.0);
        assert_eq!(geometry.min_view_padding_bottom_dp, 24.0);
        assert_eq!(geometry.content_bottom_inset_dp, 80.0);
        assert_eq!(geometry.body_bottom_inset_dp, 80.0);
        assert_eq!(geometry.content_top_dp, 64.0);
        // Float FAB: contentBottom + 16 dp margin above the bottom widgets.
        assert!(
            (geometry.fab_float_bottom_inset_dp - (80.0 + SCAFFOLD_FAB_MARGIN_DP)).abs() < 1e-6
        );

        // No bottom widgets and no keyboard: the body reaches the
        // bottom edge (Flutter's body box does too; its content keeps
        // clear via the media-query padding), while the float FAB
        // margin still clears the safe area through minViewPadding:
        // max(16, 24 - 0 + 16) = 40 (`FabFloatOffsetY`).
        let geometry = resolve_scaffold_geometry_with_slots(
            &viewport(24.0, 0.0),
            0.0,
            64.0,
            0.0,
            0.0,
            false,
            false,
            false,
            true,
        );
        assert_eq!(geometry.content_bottom_inset_dp, 0.0);
        assert!(
            (geometry.fab_float_bottom_inset_dp - (24.0 + SCAFFOLD_FAB_MARGIN_DP)).abs() < 1e-6
        );
    }

    #[test]
    fn extend_body_runs_under_bottom_widgets_until_the_keyboard_wins() {
        // `extendBody` adds the bottom-widget height back to the body only
        // while `minInsets.bottom <= bottomWidgetsHeight`
        // (`scaffold.dart:1095-1099`).
        let geometry = resolve_scaffold_geometry_with_slots(
            &viewport(24.0, 0.0),
            80.0,
            64.0,
            0.0,
            0.0,
            true,
            false,
            false,
            true,
        );
        assert_eq!(geometry.body_bottom_inset_dp, 0.0);

        let geometry = resolve_scaffold_geometry_with_slots(
            &viewport(24.0, 300.0),
            80.0,
            64.0,
            0.0,
            0.0,
            true,
            false,
            false,
            true,
        );
        assert_eq!(geometry.min_inset_bottom_dp, 300.0);
        assert_eq!(geometry.body_bottom_inset_dp, 300.0);
    }

    #[test]
    fn resize_flag_gates_the_keyboard_inset_and_behind_app_bar_zeroes_the_top() {
        // `resizeToAvoidBottomInset: false` replaces the bottom min
        // inset with 0 outright (`scaffold.dart:3217-3219`) — the
        // safe-area share is not kept (F07) — while minViewPadding
        // keeps the full view-padding bottom; extending behind the
        // app bar moves `contentTop` to zero (`scaffold.dart:1040`).
        let geometry = resolve_scaffold_geometry_with_slots(
            &viewport(24.0, 300.0),
            80.0,
            64.0,
            0.0,
            0.0,
            false,
            true,
            false,
            false,
        );
        assert_eq!(geometry.min_inset_bottom_dp, 0.0);
        assert_eq!(geometry.min_view_padding_bottom_dp, 24.0);
        assert_eq!(geometry.content_top_dp, 0.0);
    }

    #[test]
    fn body_media_query_surgery_matches_the_flutter_extend_formulas() {
        use super::scaffold_body_media_query;
        use bevy_ui_foundation::MediaQueryData;

        // Flutter `_BodyBuilder` (`scaffold.dart:966-982`), values
        // mirroring the geometry suite: padding top 10 / bottom 24,
        // app bar 64 + banner 52, bottom widgets 80.
        let base =
            MediaQueryData::default().with_view_padding(SafeAreaInsets::new(10.0, 3.0, 24.0, 12.0));
        // Neither extend flag: Flutter returns the body unwrapped,
        // so the padding is the base padding verbatim.
        let plain = scaffold_body_media_query(base.clone(), false, false, 64.0, 52.0, 80.0);
        assert_eq!(plain.padding(), SafeAreaInsets::new(10.0, 3.0, 24.0, 12.0));
        // Both extends: top grows to appBar + banner, bottom to the
        // bottom-widgets height; left/right untouched.
        let extended = scaffold_body_media_query(base, true, true, 64.0, 52.0, 80.0);
        assert_eq!(
            extended.padding(),
            SafeAreaInsets::new(116.0, 3.0, 80.0, 12.0)
        );
        // Each flag gates only its own edge.
        let base =
            MediaQueryData::default().with_view_padding(SafeAreaInsets::new(10.0, 0.0, 24.0, 0.0));
        let behind_only = scaffold_body_media_query(base.clone(), false, true, 64.0, 52.0, 80.0);
        assert_eq!(
            behind_only.padding(),
            SafeAreaInsets::new(116.0, 0.0, 24.0, 0.0)
        );
        let body_only = scaffold_body_media_query(base, true, false, 64.0, 52.0, 80.0);
        assert_eq!(
            body_only.padding(),
            SafeAreaInsets::new(10.0, 0.0, 80.0, 0.0)
        );
    }

    #[test]
    fn scaffold_sync_publishes_the_body_media_query_surgery() {
        // WP-24-3/ADAPT-02 end to end: with global insets 24 top /
        // 34 bottom, an extending scaffold (app bar 64, bottom bar
        // 80) publishes padding (64, 0, 80, 0) on the body slot and
        // a foundation `SafeArea` inside the body folds exactly
        // that once — no double count of window inset + bar height.
        use super::{Md3Scaffold, Md3ScaffoldNoFabSlot, Md3ScaffoldState};
        use crate::foundations::theme::Md3Theme;
        use bevy::app::App;
        use bevy::ecs::entity::Entity;
        use bevy::prelude::MinimalPlugins;
        use bevy::ui::{Node, Val};
        use bevy_ui_foundation::{MediaQueryDataComponent, SafeAreaNode};

        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            crate::Md3CorePlugin,
            crate::components::navigation::Md3NavigationPlugin,
        ));
        app.world_mut()
            .resource_mut::<bevy_ui_foundation::SafeAreaInsets>()
            .set(24.0, 0.0, 34.0, 0.0);
        let theme = app.world().resource::<Md3Theme>().clone();
        let mut root = Entity::PLACEHOLDER;
        let mut inner_safe_area = Entity::PLACEHOLDER;
        {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            commands.entity(parent).with_children(|parent| {
                root = Md3Scaffold::new()
                    .extend_body(true)
                    .extend_body_behind_app_bar(true)
                    .spawn(
                        parent,
                        &theme,
                        |slot| {
                            slot.spawn(Node {
                                height: Val::Px(64.0),
                                ..Node::default()
                            });
                        },
                        |slot| {
                            inner_safe_area =
                                slot.spawn((SafeAreaNode::new(), Node::default())).id();
                        },
                        |slot| {
                            slot.spawn(Node {
                                height: Val::Px(80.0),
                                ..Node::default()
                            });
                        },
                        None::<Md3ScaffoldNoFabSlot>,
                    );
            });
        }
        app.world_mut().flush();
        app.update();
        app.update();
        app.update();

        let state = app.world().get::<Md3ScaffoldState>(root).cloned();
        assert!(state.is_some(), "scaffold state installed");
        let body_entity = state.map_or(Entity::PLACEHOLDER, |state| state.body_entity);
        let body_padding = app
            .world()
            .get::<MediaQueryDataComponent>(body_entity)
            .map(|component| component.0.padding());
        assert_eq!(
            body_padding,
            Some(SafeAreaInsets::new(64.0, 0.0, 80.0, 0.0)),
            "the body slot carries the published media query"
        );
        let inner_padding = app
            .world()
            .get::<Node>(inner_safe_area)
            .map(|node| (node.padding.top, node.padding.bottom));
        assert_eq!(inner_padding, Some((Val::Px(64.0), Val::Px(80.0))));
    }

    #[test]
    fn scaffold_sync_geometry_uses_the_nearest_media_query_host() {
        // WP-25-1/ADAPT-24: the scaffold's own geometry resolves
        // from the nearest hosted media query (here: padding
        // right 4 / bottom 10 on an ancestor), not from the
        // viewport resource (bottom 34) — Flutter reads
        // `MediaQuery.of(context)` once for geometry and body
        // (`scaffold.dart:966-982,3217-3225`). Before the fix the
        // snackbar host anchored at the resource's 34 and the FAB
        // floated 34 + 16 from the bottom.
        use super::{Md3Scaffold, Md3ScaffoldState};
        use crate::foundations::theme::Md3Theme;
        use bevy::app::App;
        use bevy::ecs::entity::Entity;
        use bevy::ecs::hierarchy::ChildSpawnerCommands;
        use bevy::prelude::MinimalPlugins;
        use bevy::ui::{Node, Val};
        use bevy_ui_foundation::{MediaQueryData, MediaQueryDataComponent};

        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            crate::Md3CorePlugin,
            crate::components::navigation::Md3NavigationPlugin,
        ));
        app.world_mut()
            .resource_mut::<bevy_ui_foundation::SafeAreaInsets>()
            .set(0.0, 0.0, 34.0, 0.0);
        let theme = app.world().resource::<Md3Theme>().clone();
        let mut root = Entity::PLACEHOLDER;
        {
            let mut commands = app.world_mut().commands();
            let host = commands
                .spawn((
                    Node::default(),
                    MediaQueryDataComponent(
                        MediaQueryData::default()
                            .with_view_padding(SafeAreaInsets::new(0.0, 4.0, 10.0, 12.0)),
                    ),
                ))
                .id();
            commands.entity(host).with_children(|parent| {
                root = Md3Scaffold::new()
                    .fab_location(Md3FabLocation::EndFloat)
                    .spawn(
                        parent,
                        &theme,
                        |_| {},
                        |_| {},
                        |_| {},
                        Some(|slot: &mut ChildSpawnerCommands<'_>| {
                            slot.spawn(Node {
                                width: Val::Px(56.0),
                                height: Val::Px(56.0),
                                ..Node::default()
                            });
                        }),
                    );
            });
        }
        app.world_mut().flush();
        app.update();
        app.update();
        app.update();

        let state = app.world().get::<Md3ScaffoldState>(root).cloned();
        assert!(state.is_some(), "scaffold state installed");
        let (snackbar_host, fab_wrapper) = state.map_or((Entity::PLACEHOLDER, None), |state| {
            (state.snackbar_host_entity, state.fab_entity)
        });
        // Snackbar host: max(contentBottom 0, minViewPadding.bottom
        // of the host 10) — the resource's 34 must not leak in.
        let snackbar_bottom = app
            .world()
            .get::<Node>(snackbar_host)
            .map(|node| node.bottom);
        assert_eq!(snackbar_bottom, Some(Val::Px(10.0)));
        // EndFloat FAB: right margin 16 + host padding right 4;
        // float bottom = contentBottom 0 + max(10 - 0 + 16, 16).
        assert!(fab_wrapper.is_some(), "fab wrapper spawned");
        let fab_node = fab_wrapper.and_then(|wrapper| app.world().get::<Node>(wrapper));
        assert_eq!(
            fab_node.as_ref().map(|node| node.right),
            Some(Val::Px(20.0))
        );
        assert_eq!(
            fab_node.as_ref().map(|node| node.bottom),
            Some(Val::Px(26.0))
        );
    }

    #[test]
    fn fab_start_and_end_resolve_directionally() {
        // RTL mirrors start to the physical right (`_rightOffsetX`,
        // `floating_action_button_location.dart:522-528`).
        assert_eq!(
            Md3FabLocation::StartFloat.physical_horizontal(LayoutDirection::Ltr),
            Md3FabPhysicalHorizontal::Left
        );
        assert_eq!(
            Md3FabLocation::StartFloat.physical_horizontal(LayoutDirection::Rtl),
            Md3FabPhysicalHorizontal::Right
        );
        assert_eq!(
            Md3FabLocation::EndTop.physical_horizontal(LayoutDirection::Rtl),
            Md3FabPhysicalHorizontal::Left
        );
        assert_eq!(
            Md3FabLocation::CenterFloat.physical_horizontal(LayoutDirection::Rtl),
            Md3FabPhysicalHorizontal::Center
        );
        assert!(Md3FabLocation::StartTop.is_top());
        assert!(!Md3FabLocation::EndFloat.is_top());
    }

    #[test]
    fn fab_docked_and_contained_locations_resolve_like_flutter() {
        use super::Md3FabVerticalPlacement;

        // WP-10/re-audit SC1: the docked trio plus endContained join
        // the six float/top locations (19 Flutter statics minus the
        // nine `mini*` variants, which stay out of the simplified
        // scope — mini is the `Md3FabSize::Small` anatomy).
        assert_eq!(Md3FabLocation::ALL.len(), 10);
        assert!(Md3FabLocation::ALL.contains(&Md3FabLocation::CenterDocked));
        assert!(Md3FabLocation::ALL.contains(&Md3FabLocation::EndDocked));
        assert!(Md3FabLocation::ALL.contains(&Md3FabLocation::StartDocked));
        assert!(Md3FabLocation::ALL.contains(&Md3FabLocation::EndContained));

        assert_eq!(
            Md3FabLocation::CenterDocked.vertical_placement(),
            Md3FabVerticalPlacement::Docked
        );
        assert_eq!(
            Md3FabLocation::EndDocked.vertical_placement(),
            Md3FabVerticalPlacement::Docked
        );
        assert_eq!(
            Md3FabLocation::EndContained.vertical_placement(),
            Md3FabVerticalPlacement::Contained
        );
        assert!(Md3FabLocation::EndDocked.is_docked());
        assert!(!Md3FabLocation::EndFloat.is_docked());
        assert!(Md3FabLocation::EndContained.is_contained());
        assert!(!Md3FabLocation::EndDocked.is_contained());

        // Directional resolution matches the float/top families
        // (`FabStartOffsetX`/`FabEndOffsetX`,
        // `floating_action_button_location.dart:664-696`).
        assert_eq!(
            Md3FabLocation::StartDocked.physical_horizontal(LayoutDirection::Rtl),
            Md3FabPhysicalHorizontal::Right
        );
        assert_eq!(
            Md3FabLocation::EndDocked.physical_horizontal(LayoutDirection::Rtl),
            Md3FabPhysicalHorizontal::Left
        );
        assert_eq!(
            Md3FabLocation::EndContained.physical_horizontal(LayoutDirection::Rtl),
            Md3FabPhysicalHorizontal::Left
        );
        assert_eq!(
            Md3FabLocation::CenterDocked.physical_horizontal(LayoutDirection::Rtl),
            Md3FabPhysicalHorizontal::Center
        );
    }
}
