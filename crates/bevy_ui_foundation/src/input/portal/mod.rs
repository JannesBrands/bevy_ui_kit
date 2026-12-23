//! Overlay portals, pop scopes, and dismissal systems.
//!
//! # Portal positioning: Bevy delegation and the foundation fallback
//!
//! [`OverlayPortal`] positioning delegates to Bevy's popover placement
//! (`bevy::ui_widgets::popover`) whenever the portal shape is expressible in
//! Bevy's terms, and keeps the foundation [`anchored_position`] /
//! [`anchored_position_in_viewport`] math otherwise:
//!
//! | Foundation placement | Bevy `PopoverPlacement` |
//! | --- | --- |
//! | `AnchorSide::Below` / `Above` / `Left` / `Right` | `PopoverSide::Bottom` / `Top` / `Left` / `Right` |
//! | `AnchorAlign::Start` / `Center` / `End` | `PopoverAlign::Start` / `Center` / `End` |
//! | main-axis `offset` component (`Below`: `+offset.y`, `Above`: `-offset.y`, `Right`: `+offset.x`, `Left`: `-offset.x`) | `gap` (signed; measured outward from the anchor along the side) |
//! | cross-axis `offset` component | not expressible — foundation positioning |
//!
//! Bevy placement is parent-relative: its system positions a popover against
//! its `ChildOf` parent, so delegation additionally requires the portal root
//! to be spawned under its anchor entity. Explicit
//! [`OverlayOpenPosition`]s (Flutter's `MenuController.open(position: …)`)
//! are likewise not expressible as a `PopoverPlacement`. Portals carrying
//! [`OverlayMenuPlacement`] (Flutter's `_MenuLayoutDelegate` ratio/flip
//! placement) never delegate either.
//!
//! [`UiFoundationPlugin`](crate::UiFoundationPlugin) registers Bevy's
//! `PopoverPlugin` and a presence marker the positioning system reads;
//! without that marker (headless apps registering only the interaction
//! primitives) every portal keeps foundation positioning. This mirrors the
//! plugin-presence guards used for the other delegated Bevy widgets.
//!
//! The one semantic Bevy cannot reproduce is the viewport overhang shift of
//! [`anchored_position_in_viewport`] (Flutter's toolbar layout delegate):
//! Bevy picks the least-occluded candidate placement but never shifts a
//! portal back inside the viewport. When the delegated placement would
//! overhang the root rect, [`position_overlay_portals_system`] therefore
//! removes the `Popover`, resets the `UiTransform` Bevy wrote, and positions
//! the portal with the foundation math (hybrid route) — but only while it
//! overhangs: once the placement fits again (WP-12/FOK-10), the `Popover`
//! is re-attached and Bevy owns the portal again. Interior placements stay
//! Bevy-positioned on the current frame's layout, so the previous-frame
//! anchor-rect lag only remains on the fallback path.

use super::focus::FocusScopeState;
use super::focus_keys::{FocusKeyFrameState, focus_key_chain, focused_key_target_resolved};
use super::focus_navigation::{NativeInputDispatchActive, native_dispatch_owns};
use super::focus_surface::FocusEntityMap;
use super::forms::FormGroupState;
#[allow(
    unused_imports,
    reason = "the anchored_position* helpers are named by this module's doc links"
)]
use super::overlay_anchor::{
    DEFAULT_OVERLAY_FLIP_MARGIN, OverlayAnchorPlacement, OverlayHost, anchored_position,
    anchored_position_flipped, anchored_position_in_viewport,
};
use super::shortcuts::FocusId;
use crate::core::{
    AnyUiElement, IntoUiElement, MAX_ANCESTOR_WALK, ParentElement, Styled, UiStyle, ancestor_chain,
};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::MessageReader;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Changed, With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input::ButtonInput;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::InputFocus;
use bevy::math::Vec2;
use bevy::picking::events::PointerClick;
use bevy::ui::{BoxShadow, Display, Node, PositionType, Val};
use bevy::ui_widgets::popover::Popover;
use bevy::window::PrimaryWindow;
use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

mod entries;
mod positioning;

pub use entries::{
    OverlayChildBuilder, OverlayEntry, OverlayOccludedNode, PortalOverlayChild,
    sync_overlay_host_entries_system,
};
pub use positioning::position_overlay_portals_system;

/// Cached previous positioning outcome per portal entity.
///
/// `#[doc(hidden)] pub` only because the public positioning system
/// signature names the type (in its `Local` cache parameter).
#[derive(Debug, Clone, PartialEq)]
#[doc(hidden)]
pub struct PortalCacheEntry {
    fingerprint: positioning::PortalFingerprint,
    outcome: positioning::PortalOutcome,
}

use entries::spawn_overlay_child;
use positioning::delegated_popover_placement;

/// Controls visibility and top-layer mounting of a portal surface.
///
/// The portal node itself acts as the scrim while it is open. When
/// [`Self::dismiss_on_scrim`] is `true`, clicking the scrim (the portal root,
/// not its children) sets [`Self::open`] to `false`; [`Self::dismiss_on_escape`]
/// closes it on the `Escape` key. Register [`sync_overlay_portals_system`] (and
/// [`handle_overlay_escape_system`]) to apply that state to the node. For an
/// anchored portal whose card must not itself be the whole scrim area, build
/// it with [`OverlayPortalBuilder::fullscreen_scrim`]: the root then covers
/// its parent at 100% x 100% and an inner anchored panel portal carries the
/// card.
///
/// When [`Self::anchor`] and [`Self::anchor_placement`] are both set,
/// [`position_overlay_portals_system`] places the node next to the anchor —
/// through Bevy's popover placement when the portal is spawned under its
/// anchor (see the module docs), and through the foundation math otherwise.
///
/// [`Self::maintain_state`] (Flutter's `OverlayEntry.maintainState`,
/// `widgets/overlay.dart:163-176`, default `false`) only governs portals
/// spawned with a separate overlay child (see
/// [`OverlayPortalBuilder::separate_overlay_child`]): hiding such a portal
/// despawns the child — discarding its state — unless `maintain_state` is
/// `true`, in which case the child is kept and only hidden. Same-entity
/// portals (the portal root carries the content itself, as the design
/// crates' menus/dialogs do) always keep their state on the portal entity;
/// the flag is inert for them.
#[derive(Component, Debug, Clone, PartialEq)]
#[require(Node)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the four flags mirror Flutter's OverlayPortalController/entry booleans as a public field layout"
)]
pub struct OverlayPortal {
    /// Optional entity this portal is anchored to for positioning systems.
    pub anchor: Option<Entity>,
    /// Optional placement relative to [`Self::anchor`]; `None` disables
    /// automatic positioning and leaves authored offsets untouched.
    pub anchor_placement: Option<OverlayAnchorPlacement>,
    /// Whether clicking the scrim closes the portal.
    pub dismiss_on_scrim: bool,
    /// Whether pressing `Escape` closes the portal.
    pub dismiss_on_escape: bool,
    /// Whether the portal is currently visible.
    pub open: bool,
    /// Whether a separate overlay child's built state survives hiding
    /// (Flutter's `maintainState`; default `false` = discard on hide).
    pub maintain_state: bool,
}

impl Default for OverlayPortal {
    fn default() -> Self {
        Self {
            anchor: None,
            anchor_placement: None,
            dismiss_on_scrim: true,
            dismiss_on_escape: true,
            open: true,
            maintain_state: false,
        }
    }
}

impl OverlayPortal {
    /// Creates an open portal without an anchor that dismisses on scrim clicks.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` when the portal is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// Alias for [`Self::is_open`], naming Flutter's `OverlayPortalController.isShowing`.
    #[must_use]
    pub const fn is_showing(&self) -> bool {
        self.open
    }

    /// Shows the portal (`OverlayPortalController.show`).
    pub const fn show(&mut self) {
        self.open = true;
    }

    /// Hides the portal (`OverlayPortalController.hide`).
    pub const fn hide(&mut self) {
        self.open = false;
    }

    /// Sets the open state explicitly.
    pub const fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    /// Toggles the open state.
    pub const fn toggle(&mut self) {
        self.open.toggle();
    }

    /// Sets whether a separate overlay child's state survives hiding
    /// (Flutter's `OverlayEntry.maintainState` setter,
    /// `widgets/overlay.dart:165-176`).
    pub const fn set_maintain_state(&mut self, maintain_state: bool) {
        self.maintain_state = maintain_state;
    }
}

/// Keeps an [`OverlayPortal`] within the root of its UI tree instead of
/// within its parent.
///
/// Insert next to a portal that is spawned inside of a widget but has to
/// leave it, for example the selection toolbar above a text field.
/// [`position_overlay_portals_system`] uses the parent as the viewport
/// otherwise, except if the parent is also the anchor. The marker does not
/// change the paint order; add a `GlobalZIndex` if other content is painted
/// over the portal.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OverlayRootViewport;

/// Opt-in flip-to-fit behaviour for an anchored [`OverlayPortal`].
///
/// Insert next to the portal (or use [`OverlayPortalBuilder::flip_to_fit`]):
/// [`position_overlay_portals_system`] then places the portal through
/// [`anchored_position_flipped`] instead of the margin-free clamp of
/// [`anchored_position_in_viewport`] — when the requested side of the anchor
/// does not fit inside the viewport (shrunk by [`Self::margin`] on every
/// edge) the portal flips to the opposite side, mirroring Flutter's
/// `positionDependentBox` (`painting/geometry.dart:42-72`). Without this
/// marker the portal keeps the requested side and is only shifted back
/// inside the viewport. [`Default`] uses Flutter's `10.0` margin
/// (`painting/geometry.dart:48`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct OverlayFlipToFit {
    /// Minimum distance in logical pixels kept from every viewport edge.
    pub margin: f32,
}

impl Default for OverlayFlipToFit {
    fn default() -> Self {
        // Flutter's `positionDependentBox` default margin
        // (`painting/geometry.dart:48`).
        Self {
            margin: DEFAULT_OVERLAY_FLIP_MARGIN,
        }
    }
}

impl OverlayFlipToFit {
    /// Creates a flip-to-fit marker keeping `margin` logical pixels from
    /// every viewport edge; a non-finite or negative margin becomes `0.0`.
    #[must_use]
    pub const fn new(margin: f32) -> Self {
        Self {
            margin: if margin.is_finite() && margin > 0.0 {
                margin
            } else {
                0.0
            },
        }
    }

    /// Sets the viewport margin in logical pixels.
    #[must_use]
    pub const fn margin(mut self, margin: f32) -> Self {
        self.margin = if margin.is_finite() && margin > 0.0 {
            margin
        } else {
            0.0
        };
        self
    }
}

/// Opt-in Flutter Cupertino menu placement for an anchored
/// [`OverlayPortal`].
///
/// Insert next to the portal (or use [`OverlayPortalBuilder::menu_placement`]):
/// [`position_overlay_portals_system`] then places the portal through
/// [`anchored_menu_position`](super::anchored_menu_position) — the ratio
/// side/alignment resolution plus the flip-across-the-anchor-midpoint
/// delegate of Flutter's `_MenuLayoutDelegate`
/// (`cupertino/menu_anchor.dart:940-976,1225-1369`) — instead of the
/// generic [`OverlayFlipToFit`] side flip. The portal root is expected
/// to be an inset-0 scrim under an [`OverlayHost`](super::OverlayHost)
/// (the Flutter overlay), with the positioned panel as its child
/// carrying this marker. A menu placement never delegates to Bevy's
/// popover placement. [`Default`] uses Flutter's `8.0` overlay padding
/// and `8.0` attachment offset
/// ([`DEFAULT_MENU_OVERLAY_PADDING_DP`](super::DEFAULT_MENU_OVERLAY_PADDING_DP),
/// [`DEFAULT_MENU_ATTACHMENT_OFFSET_DP`](super::DEFAULT_MENU_ATTACHMENT_OFFSET_DP)).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct OverlayMenuPlacement {
    /// Padding kept between the panel and every viewport edge, in logical
    /// pixels (Flutter's `overlayPadding`).
    pub overlay_padding: f32,
    /// Gap kept between the panel and its anchor along the attachment
    /// direction, in logical pixels (Flutter's `_kAttachmentOffset`).
    pub attachment_offset: f32,
}

impl Default for OverlayMenuPlacement {
    fn default() -> Self {
        Self {
            overlay_padding: super::DEFAULT_MENU_OVERLAY_PADDING_DP,
            attachment_offset: super::DEFAULT_MENU_ATTACHMENT_OFFSET_DP,
        }
    }
}

impl OverlayMenuPlacement {
    /// Creates a menu-placement marker with `overlay_padding` logical
    /// pixels kept from every viewport edge and an `attachment_offset`
    /// logical-pixel gap to the anchor; non-finite or negative inputs
    /// become `0.0`.
    #[must_use]
    pub const fn new(overlay_padding: f32, attachment_offset: f32) -> Self {
        Self {
            overlay_padding: sanitize_menu_extent(overlay_padding),
            attachment_offset: sanitize_menu_extent(attachment_offset),
        }
    }

    /// Sets the viewport padding in logical pixels.
    #[must_use]
    pub const fn overlay_padding(mut self, overlay_padding: f32) -> Self {
        self.overlay_padding = sanitize_menu_extent(overlay_padding);
        self
    }

    /// Sets the attachment offset in logical pixels.
    #[must_use]
    pub const fn attachment_offset(mut self, attachment_offset: f32) -> Self {
        self.attachment_offset = sanitize_menu_extent(attachment_offset);
        self
    }
}

/// Sanitises a menu padding/offset extent: finite and non-negative
/// values pass through, everything else collapses to `0.0`.
const fn sanitize_menu_extent(value: f32) -> f32 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        0.0
    }
}

/// Explicit top-left position for an open [`OverlayPortal`], overriding
/// [`OverlayPortal::anchor_placement`].
///
/// Mirrors the `position` argument of Flutter's `MenuController.open`. Insert it
/// next to the portal and drive both through [`OverlayPortalController`].
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct OverlayOpenPosition(pub Option<Vec2>);

/// Runtime controller pairing an [`OverlayPortal`] with its
/// [`OverlayOpenPosition`], mirroring Flutter's `OverlayPortalController` /
/// `MenuController`.
///
/// ```ignore
/// let mut query = world.query::<(&mut OverlayPortal, &mut OverlayOpenPosition)>();
/// let (mut portal, mut position) = query.get_mut(world, entity).unwrap();
/// OverlayPortalController::new(&mut portal, &mut position).show_at(point);
/// ```
pub struct OverlayPortalController<'a> {
    /// Portal open state.
    pub portal: &'a mut OverlayPortal,
    /// Explicit position used while open.
    pub position: &'a mut OverlayOpenPosition,
}

impl<'a> OverlayPortalController<'a> {
    /// Creates a controller over a portal and its position component.
    pub const fn new(portal: &'a mut OverlayPortal, position: &'a mut OverlayOpenPosition) -> Self {
        Self { portal, position }
    }

    /// Returns `true` while the portal is open.
    #[must_use]
    pub const fn is_showing(&self) -> bool {
        self.portal.open
    }

    /// Shows the portal at its anchor placement.
    pub const fn show(&mut self) {
        self.portal.open = true;
        self.position.0 = None;
    }

    /// Shows the portal at an explicit top-left position
    /// (`MenuController.open(position: ...)`).
    pub const fn show_at(&mut self, position: Vec2) {
        self.portal.open = true;
        self.position.0 = Some(position);
    }

    /// Hides the portal and clears its explicit position.
    pub const fn hide(&mut self) {
        self.portal.open = false;
        self.position.0 = None;
    }

    /// Toggles the open state, clearing the explicit position when closing.
    pub const fn toggle(&mut self) {
        if self.portal.open {
            self.hide();
        } else {
            self.show();
        }
    }
}

/// Fluent builder for an [`OverlayPortal`] node.
///
/// The builder spawns the portal root (scrim), stores an [`OverlayPortal`]
/// component, and registers the scrim-click observer. Content goes into child
/// elements through [`ParentElement::child`] / [`ParentElement::children`].
#[allow(
    clippy::struct_excessive_bools,
    reason = "the builder flags mirror the public OverlayPortal booleans plus the separate-child opt-in"
)]
pub struct OverlayPortalBuilder {
    /// Layout and visual style of the portal root.
    style: UiStyle,
    /// Children rendered inside the portal root.
    children: Vec<AnyUiElement>,
    /// Optional anchor entity.
    anchor: Option<Entity>,
    /// Optional placement relative to the anchor.
    anchor_placement: Option<OverlayAnchorPlacement>,
    /// Whether clicking the scrim closes the portal.
    dismiss_on_scrim: bool,
    /// Whether pressing `Escape` closes the portal.
    dismiss_on_escape: bool,
    /// Initial open state.
    open: bool,
    /// Optional explicit open position.
    open_position: Option<Vec2>,
    /// Optional [`PopScope`] guard inserted next to the portal component.
    pop_scope: Option<PopScope>,
    /// Optional drop shadow inserted on the portal root, mirroring the
    /// elevation shadow Flutter's `Material` paints under a menu panel
    /// (`menu_anchor.dart` › `_MenuPanelState` builds the panel as a
    /// `Material(elevation: …)`; the M3 defaults use elevation 3 dp).
    box_shadow: Option<BoxShadow>,
    /// Optional flip-to-fit marker inserted next to the portal component.
    flip_to_fit: Option<OverlayFlipToFit>,
    /// Optional Flutter menu-placement marker inserted next to the portal
    /// component.
    menu_placement: Option<OverlayMenuPlacement>,
    /// Whether the portal's state survives hiding (Flutter's
    /// `maintainState`); only governs a separate overlay child.
    maintain_state: bool,
    /// Whether content mounts in a separate overlay child entity under the
    /// portal root instead of directly under the root.
    separate_overlay_child: bool,
    /// Whether the portal root is a fullscreen scrim (100% x 100%,
    /// absolute inset-0) and the authored style/anchor describe an inner
    /// anchored panel portal instead of the root itself.
    fullscreen_scrim: bool,
    /// Optional rebuild closure for the separate overlay child, re-run on
    /// every (re)mount by [`sync_overlay_portals_system`].
    overlay_child_builder: Option<Arc<dyn Fn(&mut Commands, Entity) + Send + Sync>>,
}

impl OverlayPortalBuilder {
    /// Creates an open portal builder.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle::default(),
            children: Vec::new(),
            anchor: None,
            anchor_placement: None,
            dismiss_on_scrim: true,
            dismiss_on_escape: true,
            open: true,
            open_position: None,
            pop_scope: None,
            box_shadow: None,
            flip_to_fit: None,
            menu_placement: None,
            maintain_state: false,
            separate_overlay_child: false,
            fullscreen_scrim: false,
            overlay_child_builder: None,
        }
    }

    /// Anchors the portal to `anchor` for positioning systems.
    #[must_use]
    pub const fn anchor(mut self, anchor: Entity) -> Self {
        self.anchor = Some(anchor);
        self
    }

    /// Sets or clears the anchor entity.
    #[must_use]
    pub const fn anchor_opt(mut self, anchor: Option<Entity>) -> Self {
        self.anchor = anchor;
        self
    }

    /// Sets the placement relative to the anchor.
    ///
    /// Enables [`position_overlay_portals_system`] for this portal. When the
    /// portal is spawned under its anchor and the placement has no
    /// cross-axis offset, positioning delegates to Bevy's popover placement;
    /// see the module docs for the full routing rules.
    #[must_use]
    pub const fn anchor_placement(mut self, placement: OverlayAnchorPlacement) -> Self {
        self.anchor_placement = Some(placement);
        self
    }

    /// Places the portal directly below the anchor, start-aligned.
    #[must_use]
    pub const fn anchor_below(self) -> Self {
        self.anchor_placement(OverlayAnchorPlacement::below_start())
    }

    /// Enables flip-to-fit positioning with `margin` logical pixels kept
    /// from every viewport edge (Flutter's `positionDependentBox` margin,
    /// `painting/geometry.dart:42-72`).
    ///
    /// When the requested side of the anchor does not fit, the portal flips
    /// to the opposite side instead of only being shifted back inside the
    /// viewport; see [`OverlayFlipToFit`]. A flipping portal never delegates
    /// to Bevy's popover placement, whose candidate list cannot express the
    /// mirrored main-axis offset.
    #[must_use]
    pub const fn flip_to_fit(mut self, margin: f32) -> Self {
        self.flip_to_fit = Some(OverlayFlipToFit::new(margin));
        self
    }

    /// Disables flip-to-fit positioning (the default).
    #[must_use]
    pub const fn no_flip_to_fit(mut self) -> Self {
        self.flip_to_fit = None;
        self
    }

    /// Enables Flutter Cupertino menu placement with `overlay_padding`
    /// logical pixels kept from every viewport edge and an
    /// `attachment_offset` logical-pixel gap to the anchor (Flutter's
    /// `_MenuLayoutDelegate`, `cupertino/menu_anchor.dart:1225-1369`).
    ///
    /// When the marker is set, the portal is placed through
    /// [`anchored_menu_position`](super::anchored_menu_position) and
    /// never delegates to Bevy's popover placement; see
    /// [`OverlayMenuPlacement`]. It wins over [`Self::flip_to_fit`] when
    /// both are set.
    #[must_use]
    pub const fn menu_placement(mut self, overlay_padding: f32, attachment_offset: f32) -> Self {
        self.menu_placement = Some(OverlayMenuPlacement::new(
            overlay_padding,
            attachment_offset,
        ));
        self
    }

    /// Disables menu placement (the default).
    #[must_use]
    pub const fn no_menu_placement(mut self) -> Self {
        self.menu_placement = None;
        self
    }

    /// Sets whether clicking the scrim closes the portal.
    #[must_use]
    pub const fn dismiss_on_scrim(mut self, dismiss: bool) -> Self {
        self.dismiss_on_scrim = dismiss;
        self
    }

    /// Sets whether pressing `Escape` closes the portal.
    #[must_use]
    pub const fn dismiss_on_escape(mut self, dismiss: bool) -> Self {
        self.dismiss_on_escape = dismiss;
        self
    }

    /// Sets the initial open state.
    #[must_use]
    pub const fn open(mut self, open: bool) -> Self {
        self.open = open;
        self.open_position = None;
        self
    }

    /// Opens the portal at an explicit position
    /// (Flutter's `MenuController.open({position})`).
    #[must_use]
    pub const fn open_at(mut self, position: Vec2) -> Self {
        self.open = true;
        self.open_position = Some(position);
        self
    }

    /// Inserts a [`PopScope`] guard so the portal can veto dismissal
    /// (Flutter's unsaved-changes confirmation pattern).
    #[must_use]
    pub const fn pop_scope(mut self, pop_scope: PopScope) -> Self {
        self.pop_scope = Some(pop_scope);
        self
    }

    /// Sets whether the portal may be dismissed by `Escape` / scrim while a
    /// [`PopScope`] guard is installed.
    #[must_use]
    pub const fn can_pop(mut self, can_pop: bool) -> Self {
        self.pop_scope = Some(PopScope { can_pop });
        self
    }

    /// Sets whether a separate overlay child's built state survives hiding
    /// (Flutter's `OverlayEntry.maintainState`, default `false`:
    /// `overlay.dart:163-176`). Inert unless the portal mounts a separate
    /// overlay child (see [`Self::separate_overlay_child`]).
    #[must_use]
    pub const fn maintain_state(mut self, maintain_state: bool) -> Self {
        self.maintain_state = maintain_state;
        self
    }

    /// Mounts the portal's content in a separate overlay child entity
    /// under the portal root instead of directly under the root
    /// (WP-12/FOK-08): the root stays scrim/controller state, while the
    /// child ([`PortalOverlayChild`] + [`OverlayEntry`]) carries the built
    /// content that [`Self::maintain_state`] discards on hide.
    ///
    /// The `false` default keeps the established same-entity shape the
    /// design crates spawn (their panel entity *is* the portal).
    #[must_use]
    pub const fn separate_overlay_child(mut self, separate: bool) -> Self {
        self.separate_overlay_child = separate;
        self
    }

    /// Splits the portal into a fullscreen scrim root plus an inner
    /// anchored panel (Flutter's `ModalBarrier` beside the menu panel,
    /// `cupertino/menu_anchor.dart`): the spawned root is an absolute
    /// inset-0 `100% x 100%` scrim carrying the [`OverlayPortal`]
    /// dismissal state, scrim-click observer, and `PopScope` guard,
    /// while the builder's authored style (card size, padding,
    /// background, border, radius, shadow), anchor, placement,
    /// flip-to-fit/menu-placement markers, and explicit open position
    /// move onto a child panel portal that
    /// [`position_overlay_portals_system`] places next to the anchor
    /// inside the scrim. Builder children mount inside the panel (or
    /// its separate overlay child when also enabled), and a click
    /// anywhere on the scrim outside the panel dismisses through the
    /// usual `resolve_pop` path shared with Escape.
    ///
    /// The `false` default keeps the established same-entity shape
    /// where the portal root itself is the (anchored) panel.
    #[must_use]
    pub const fn fullscreen_scrim(mut self, fullscreen: bool) -> Self {
        self.fullscreen_scrim = fullscreen;
        self
    }

    /// Registers the rebuild closure for the separate overlay child and
    /// enables [`Self::separate_overlay_child`] (Flutter's
    /// `OverlayEntry.builder`, `overlay.dart:127-128`): the closure runs
    /// at spawn and again whenever
    /// [`sync_overlay_portals_system`] remounts the child after a hide
    /// discarded it, receiving the new child entity to build under.
    /// Builder [`ParentElement::child`] content is spawned after the
    /// closure at initial spawn only.
    #[must_use]
    pub fn overlay_child_builder(
        mut self,
        builder: impl Fn(&mut Commands, Entity) + Send + Sync + 'static,
    ) -> Self {
        self.separate_overlay_child = true;
        self.overlay_child_builder = Some(Arc::new(builder));
        self
    }

    /// Sets the drop shadow painted under the portal root.
    ///
    /// Menus and dialogs carry an elevation shadow in Flutter (the M3 menu
    /// panel defaults to 3 dp elevation, `menu_defaults_m3.g.dart` ›
    /// `_MenuDefaultsM3.elevation`); pass the design system's elevation
    /// shadow here. The shadow is inserted as a [`BoxShadow`] component on
    /// the spawned root.
    #[must_use]
    pub fn box_shadow(mut self, box_shadow: BoxShadow) -> Self {
        self.box_shadow = Some(box_shadow);
        self
    }
}

impl Default for OverlayPortalBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for OverlayPortalBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OverlayPortalBuilder")
            .field("style", &self.style)
            .field("anchor", &self.anchor)
            .field("anchor_placement", &self.anchor_placement)
            .field("dismiss_on_scrim", &self.dismiss_on_scrim)
            .field("dismiss_on_escape", &self.dismiss_on_escape)
            .field("open", &self.open)
            .field("pop_scope", &self.pop_scope)
            .field("box_shadow", &self.box_shadow)
            .field("flip_to_fit", &self.flip_to_fit)
            .field("menu_placement", &self.menu_placement)
            .field("maintain_state", &self.maintain_state)
            .field("separate_overlay_child", &self.separate_overlay_child)
            .field("fullscreen_scrim", &self.fullscreen_scrim)
            .finish_non_exhaustive()
    }
}

impl Styled for OverlayPortalBuilder {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for OverlayPortalBuilder {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for OverlayPortalBuilder {
    #[allow(clippy::too_many_lines)]
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            children,
            anchor,
            anchor_placement,
            dismiss_on_scrim,
            dismiss_on_escape,
            open,
            open_position,
            pop_scope,
            box_shadow,
            flip_to_fit,
            menu_placement,
            maintain_state,
            separate_overlay_child,
            fullscreen_scrim,
            overlay_child_builder,
        } = self;

        // Fullscreen-scrim shape (see `fullscreen_scrim`): the authored
        // style describes the inner anchored panel, while the root gets
        // a fresh absolute inset-0 style covering its parent. The
        // default shape keeps the established same-entity portal.
        if !open {
            style.display = Display::None;
        }
        let panel_style = if fullscreen_scrim {
            let panel_style = style;
            let mut scrim_style = UiStyle {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                right: Val::Px(0.0),
                bottom: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..Default::default()
            };
            if !open {
                scrim_style.display = Display::None;
            }
            style = scrim_style;
            Some(panel_style)
        } else {
            None
        };

        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert(OverlayPortal {
            anchor: if fullscreen_scrim { None } else { anchor },
            anchor_placement: if fullscreen_scrim {
                None
            } else {
                anchor_placement
            },
            dismiss_on_scrim,
            dismiss_on_escape,
            open,
            maintain_state,
        });

        // Content parent and portal-state carrier: the root itself in the
        // default shape, the inner anchored panel in the fullscreen
        // shape. The panel carries its own `OverlayPortal` (anchored,
        // never scrim/escape-dismissing on its own) so the positioning
        // system places it inside the scrim; its visibility follows the
        // scrim root, which `sync_overlay_portals_system` collapses to
        // `Display::None` while closed.
        let content_parent = if let Some(panel_style) = panel_style {
            let panel = panel_style.spawn_node_entity(commands, Some(root));
            commands.entity(panel).insert(OverlayPortal {
                anchor,
                anchor_placement,
                dismiss_on_scrim: false,
                dismiss_on_escape: false,
                open,
                maintain_state,
            });
            commands
                .entity(panel)
                .insert(OverlayOpenPosition(open_position));
            if let Some(flip_to_fit) = flip_to_fit {
                commands.entity(panel).insert(flip_to_fit);
            }
            if let Some(menu_placement) = menu_placement {
                commands.entity(panel).insert(menu_placement);
            }
            if let Some(box_shadow) = box_shadow {
                commands.entity(panel).insert(box_shadow);
            }
            panel
        } else {
            // Delegate positioning to Bevy's popover placement when this
            // portal is spawnable in Bevy's parent-relative shape: child
            // of its anchor, anchored placement without a cross-axis
            // offset, and no explicit open position. Every other shape
            // keeps foundation positioning (see the module docs).
            if let Some(placement) = delegated_popover_placement(
                anchor,
                anchor_placement,
                open_position,
                parent,
                flip_to_fit,
                menu_placement,
            ) {
                commands.entity(root).insert(Popover {
                    positions: vec![placement],
                    window_margin: 0.0,
                });
            }
            if let Some(flip_to_fit) = flip_to_fit {
                commands.entity(root).insert(flip_to_fit);
            }
            if let Some(menu_placement) = menu_placement {
                commands.entity(root).insert(menu_placement);
            }
            if let Some(box_shadow) = box_shadow {
                commands.entity(root).insert(box_shadow);
            }
            root
        };
        // The scrim root never carries the explicit open position in the
        // fullscreen shape (the panel above owns it, so the positioning
        // pass cannot offset the 100% root); in the default shape the
        // root is the positioned portal as before.
        commands
            .entity(root)
            .insert(OverlayOpenPosition(if fullscreen_scrim {
                None
            } else {
                open_position
            }));
        if let Some(pop_scope) = pop_scope {
            commands.entity(root).insert(pop_scope);
        }
        commands.entity(root).observe(on_overlay_scrim_click);

        if separate_overlay_child {
            if let Some(builder) = overlay_child_builder.clone() {
                commands
                    .entity(content_parent)
                    .insert(OverlayChildBuilder(builder));
            }
            // The overlay child is built eagerly (hidden while the portal
            // is closed); the first sync pass discards it again when
            // `maintain_state` is `false`, and the registered builder
            // closure remounts it on the next show.
            let overlay_child = spawn_overlay_child(commands, content_parent, maintain_state, open);
            if let Some(builder) = &overlay_child_builder {
                builder(commands, overlay_child);
            }
            for child in children {
                child.spawn_into(commands, Some(overlay_child));
            }
        } else {
            for child in children {
                child.spawn_into(commands, Some(content_parent));
            }
        }

        root
    }
}

/// Veto guard for modal dismissal, mirroring Flutter's `PopScope`.
///
/// Insert next to an [`OverlayPortal`] (or use
/// [`OverlayPortalBuilder::pop_scope`] / [`OverlayPortalBuilder::can_pop`]) to
/// intercept `Escape` and scrim clicks. When [`Self::can_pop`] is `false` the
/// portal stays open and [`PopInvoked`] reports `did_pop: false`; otherwise the
/// portal closes and `did_pop` is `true`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PopScope {
    /// Whether the enclosing route / portal may close.
    pub can_pop: bool,
}

impl Default for PopScope {
    fn default() -> Self {
        Self { can_pop: true }
    }
}

impl PopScope {
    /// Creates a guard that allows the route to pop.
    #[must_use]
    pub const fn new() -> Self {
        Self { can_pop: true }
    }

    /// Sets whether the route may pop.
    #[must_use]
    pub const fn can_pop(mut self, can_pop: bool) -> Self {
        self.can_pop = can_pop;
        self
    }

    /// Returns `true` when the route may pop.
    #[must_use]
    pub const fn allows_pop(&self) -> bool {
        self.can_pop
    }
}

/// Opaque pop result carried from [`PopRequested`] to [`PopInvoked`],
/// mirroring the `T` payload of Flutter's `onPopInvokedWithResult`.
#[derive(Clone)]
pub struct PopResult(Arc<dyn Any + Send + Sync>);

impl PopResult {
    /// Wraps a concrete pop result.
    #[must_use]
    pub fn new<T: Any + Send + Sync>(value: T) -> Self {
        Self(Arc::new(value))
    }

    /// Borrows the result as `T` when it was created from that type.
    #[must_use]
    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
        self.0.downcast_ref::<T>()
    }

    /// Returns `true` when the result holds a `T`.
    #[must_use]
    pub fn is<T: Any>(&self) -> bool {
        self.0.is::<T>()
    }
}

impl fmt::Debug for PopResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PopResult")
            .field("type_id", &self.0.type_id())
            .finish()
    }
}

impl PartialEq for PopResult {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Emitted when a pop is requested for an entity (for example `Escape`).
///
/// Observe this event or call [`request_pop`] to funnel every dismissal path
/// through [`PopScope`]. [`request_pop_with_result`] carries a payload that is
/// forwarded to [`PopInvoked`].
#[derive(EntityEvent, Debug, Clone, PartialEq)]
pub struct PopRequested {
    /// The entity a pop was requested for.
    pub entity: Entity,
    /// Optional result forwarded to [`PopInvoked`].
    pub result: Option<PopResult>,
}

/// Emitted after a [`PopRequested`] was resolved, mirroring Flutter's
/// `onPopInvokedWithResult`.
#[derive(EntityEvent, Debug, Clone, PartialEq)]
pub struct PopInvoked {
    /// The entity the pop was requested for.
    pub entity: Entity,
    /// Whether the route actually popped (closed).
    pub did_pop: bool,
    /// Optional result payload supplied by [`request_pop_with_result`].
    pub result: Option<PopResult>,
}

/// Requests a pop for `entity`, respecting any [`PopScope`] guard.
///
/// The request is handled by the observer registered through
/// [`crate::input::AppInteractionUiExt::register_interaction_primitives`] (and by
/// `UiFoundationPlugin`).
pub fn request_pop(commands: &mut Commands, entity: Entity) {
    commands.trigger(PopRequested {
        entity,
        result: None,
    });
}

/// Requests a pop for `entity` with a result payload
/// (Flutter's `Navigator.pop(result)` / `onPopInvokedWithResult`).
pub fn request_pop_with_result(
    commands: &mut Commands,
    entity: Entity,
    result: impl Any + Send + Sync,
) {
    commands.trigger(PopRequested {
        entity,
        result: Some(PopResult::new(result)),
    });
}

/// Whether neither a [`PopScope`] nor a form pop-scope vetoes popping
/// `target` — the shared veto both pop paths (manual [`PopRequested`]
/// resolution and the `Escape` dismissal) consult, with identical
/// `can_pop` semantics.
fn can_pop_entity(
    target: Entity,
    scopes: &Query<&PopScope>,
    forms: &Query<&FormGroupState>,
) -> bool {
    scopes.get(target).map_or(true, |scope| scope.can_pop)
        && forms
            .get(target)
            .map_or(true, |form| form.pop_scope.can_pop)
}

/// Emits [`PopInvoked`] for `target` when a guard is present (a
/// [`PopScope`] or a form pop-scope) — the shared emit path of both
/// pop resolutions, so the `did_pop` reporting conditions stay
/// identical. A vetoed pop only reaches here with a guard present by
/// construction, matching the escape path's unconditional veto emit.
fn emit_pop_invoked(
    target: Entity,
    did_pop: bool,
    result: Option<PopResult>,
    scopes: &Query<&PopScope>,
    forms: &Query<&FormGroupState>,
    commands: &mut Commands,
) {
    if scopes.contains(target) || forms.contains(target) {
        commands.trigger(PopInvoked {
            entity: target,
            did_pop,
            result,
        });
    }
}

/// Applies the [`PopScope`] decision for `target`.
///
/// Closes the target's [`OverlayPortal`] when allowed and emits [`PopInvoked`]
/// when a guard is present.
#[must_use]
fn resolve_pop(
    target: Entity,
    result: Option<PopResult>,
    portals: &mut Query<&mut OverlayPortal>,
    scopes: &Query<&PopScope>,
    forms: &Query<&FormGroupState>,
    commands: &mut Commands,
) -> bool {
    let can_pop = can_pop_entity(target, scopes, forms);
    if can_pop && let Ok(mut portal) = portals.get_mut(target) {
        portal.open = false;
    }
    emit_pop_invoked(target, can_pop, result, scopes, forms, commands);
    can_pop
}

/// Handles [`PopRequested`] for every entity, closing the portal when allowed.
pub(super) fn on_pop_requested(
    requested: On<PopRequested>,
    mut portals: Query<&mut OverlayPortal>,
    scopes: Query<&PopScope>,
    forms: Query<&FormGroupState>,
    mut commands: Commands,
) {
    let _ = resolve_pop(
        requested.entity,
        requested.result.clone(),
        &mut portals,
        &scopes,
        &forms,
        &mut commands,
    );
}

/// Closes a portal when its scrim (the portal root itself) is clicked.
fn on_overlay_scrim_click(
    click: On<PointerClick>,
    mut portals: Query<&mut OverlayPortal>,
    scopes: Query<&PopScope>,
    forms: Query<&FormGroupState>,
    mut commands: Commands,
) {
    if click.original_event_target() != click.entity {
        return;
    }
    let Ok(portal) = portals.get(click.entity) else {
        return;
    };
    if !portal.open || !portal.dismiss_on_scrim {
        return;
    }
    let _ = resolve_pop(
        click.entity,
        None,
        &mut portals,
        &scopes,
        &forms,
        &mut commands,
    );
}

/// Applies [`OverlayPortal::open`] changes to `Node.display` and to the
/// portal's separate overlay child, if any (WP-12/FOK-08).
///
/// The portal root uses [`Display::Flex`] while open and
/// [`Display::None`] while closed, which removes it from layout and
/// picking; the portal entity itself is never despawned by this system,
/// so same-entity portals keep their state on the portal entity.
///
/// A portal with a separate overlay child ([`PortalOverlayChild`], see
/// [`OverlayPortalBuilder::separate_overlay_child`]) additionally:
///
/// * shows the child while open, remounting it through the registered
///   [`OverlayChildBuilder`] closure when a previous hide discarded it
///   (Flutter re-invokes the entry `builder` on show,
///   `overlay.dart:127-128`);
/// * hides the child while closed when
///   [`OverlayPortal::maintain_state`] is `true` (Flutter's
///   `maintainState`, `overlay.dart:163-176`);
/// * despawns the child — discarding its built state — when closed with
///   `maintain_state == false` (the default).
///
/// Without a builder closure, discarded imperative content is not rebuilt
/// on the next show (there is nothing to re-run); hosts keep such content
/// behind `maintain_state == true` or register a builder. Register this
/// system in `Update`.
///
/// Z-order on show (WP-12/FOK-08): a portal whose change shows it and that
/// is registered as an entry of an ancestor [`OverlayHost`] is brought to
/// the front of that host's entry list, so the most recently shown portal
/// paints above earlier ones; [`sync_overlay_host_entries_system`] then
/// mirrors the list into the host's `Children` order.
pub fn sync_overlay_portals_system(
    mut portals: Query<
        (
            Entity,
            &OverlayPortal,
            &mut Node,
            Option<&OverlayChildBuilder>,
        ),
        (Changed<OverlayPortal>, Without<PortalOverlayChild>),
    >,
    mut overlay_children: Query<(Entity, &PortalOverlayChild, &mut Node), Without<OverlayPortal>>,
    mut hosts: Query<&mut OverlayHost>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    // Index overlay children by their portal root first; the mutable pass
    // below then applies each portal's decision without re-walking finds.
    let mut child_by_portal: HashMap<Entity, Entity> = HashMap::new();
    for (child, link, _node) in &overlay_children {
        child_by_portal.entry(link.0).or_insert(child);
    }

    // Decisions are collected before any `Commands` write so the portal
    // pass never mutates the world it is iterating. `Option<bool>` is
    // (open, maintain_state) for the portal's overlay child.
    let mut spawns: Vec<(
        Entity,
        bool,
        Arc<dyn Fn(&mut Commands, Entity) + Send + Sync>,
    )> = Vec::new();
    let mut child_decisions: HashMap<Entity, (bool, bool)> = HashMap::new();
    let mut shown: Vec<Entity> = Vec::new();
    for (entity, portal, mut node, builder) in &mut portals {
        if portal.open {
            shown.push(entity);
        }
        let desired = if portal.open {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != desired {
            node.display = desired;
        }
        match child_by_portal.get(&entity) {
            Some(&child) => {
                child_decisions.insert(child, (portal.open, portal.maintain_state));
            }
            None => {
                if portal.open
                    && let Some(builder) = builder
                {
                    spawns.push((entity, portal.maintain_state, Arc::clone(&builder.0)));
                }
            }
        }
    }

    // Z-order on show: a newly shown portal registered in an ancestor
    // host's entry list moves to the top of that list.
    for shown_entity in &shown {
        let chain = ancestor_chain(&parents, *shown_entity, MAX_ANCESTOR_WALK);
        for ancestor in chain.iter().skip(1) {
            let mounted = hosts
                .get_mut(*ancestor)
                .is_ok_and(|mut host| host.bring_to_front(*shown_entity));
            if mounted {
                break;
            }
        }
    }

    for (child, _link, mut node) in &mut overlay_children {
        let Some(&(open, maintain_state)) = child_decisions.get(&child) else {
            continue;
        };
        if open {
            if node.display != Display::Flex {
                node.display = Display::Flex;
            }
        } else if maintain_state {
            if node.display != Display::None {
                node.display = Display::None;
            }
        } else {
            commands.entity(child).despawn();
        }
    }

    for (portal, maintain_state, builder) in spawns {
        let child = spawn_overlay_child(&mut commands, portal, maintain_state, true);
        builder(&mut commands, child);
    }
}

/// Monotonic open-order stamps for open portals (PORT-01).
///
/// Every portal first observed open receives the next stamp, mirroring
/// Flutter's `_OverlayPortalState._zOrderIndex` increment on each
/// `OverlayPortalController.show` (`widgets/overlay.dart:1741-1765`):
/// the most recently opened portal carries the highest stamp. Closing
/// (or despawning) a portal drops its stamp, so a later re-open stamps
/// it afresh. Sampling is once per
/// [`handle_overlay_escape_system`] run (and at each dispatched
/// `Escape` on the WP-22-5 observer path, which shares this
/// resource): a hide+re-show between two samplings is invisible (the
/// previous-frame sampling lag this module already documents for
/// positioning), and portals first observed open in the same pass
/// stamp in query iteration order.
///
/// A resource (not a system `Local`) since WP-22-5: the polling
/// escape system and the `FocusedInput` escape observer must rank
/// candidates from one shared stamp table. Registered by
/// `register_interaction_primitives`; when absent (escape system
/// used standalone) the no-focus ranking falls back to host rank
/// and entity order alone.
///
/// `#[doc(hidden)] pub` only because the public escape system
/// signature names the type (in its `ResMut` parameter), mirroring
/// [`PortalCacheEntry`].
#[derive(Resource, Debug, Default)]
#[doc(hidden)]
pub struct PortalOpenOrder {
    /// Next stamp to hand out; only ever increases.
    next: u64,
    /// Open stamp per portal entity (absent while closed/despawned).
    stamps: HashMap<Entity, u64>,
    /// Open state seen at the previous observation, per entity.
    was_open: HashMap<Entity, bool>,
}

impl PortalOpenOrder {
    /// Folds one `(entity, open)` observation pass into the stamps.
    pub(super) fn observe(&mut self, portals: impl Iterator<Item = (Entity, bool)>) {
        let mut seen: HashSet<Entity> = HashSet::new();
        for (entity, open) in portals {
            seen.insert(entity);
            let was = self.was_open.insert(entity, open).unwrap_or(false);
            if open && !was {
                self.next = self.next.saturating_add(1);
                self.stamps.insert(entity, self.next);
            } else if !open {
                self.stamps.remove(&entity);
            }
        }
        self.was_open.retain(|entity, _| seen.contains(entity));
        self.stamps.retain(|entity, _| seen.contains(entity));
    }

    /// The open stamp of `entity`, or `0` when it carries none.
    fn stamp(&self, entity: Entity) -> u64 {
        self.stamps.get(&entity).copied().unwrap_or_default()
    }
}

/// Picks the topmost fallback candidate from `(entity, open stamp,
/// host rank)` triples: host rank first (a later [`OverlayHost`]
/// entry paints above earlier ones), then the open stamp, then the
/// entity allocation index/generation as a deterministic final
/// tie-break (never `to_bits`, whose `NonMaxU32` packing inverts the
/// index). Unregistered portals rank `0`, at the bottom of the host
/// scale, and order among themselves (and against a bottom entry) by
/// open stamp.
fn topmost_escape_candidate(
    candidates: impl Iterator<Item = (Entity, u64, usize)>,
) -> Option<Entity> {
    candidates
        .max_by_key(|&(entity, stamp, host_rank)| {
            (
                host_rank,
                stamp,
                entity.index().index(),
                entity.generation().to_bits(),
            )
        })
        .map(|(entity, _, _)| entity)
}

/// Offers one `Escape` press to the escape-dismissal candidate for
/// `target` (WP-22-5/F-03 shared core).
///
/// With a focused `target`, the deepest open, `dismiss_on_escape`
/// portal on its `ChildOf` chain is the only candidate; with none,
/// the single topmost open candidate (host rank, then open stamp —
/// PORT-01) is offered the press. A `PopScope`/form veto on the
/// candidate keeps it open and stops the press (no fall-through).
/// Returns `true` when a candidate was offered the press (dismissed
/// or vetoed) — the observer path propagates that as handled.
/// Shared verbatim by [`handle_overlay_escape_system`] (polling
/// fallback) and the `FocusedInput` window observer.
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive dismissal pass over the portal queries; each mirrors one portal facet"
)]
pub(super) fn dismiss_escape_press(
    target: Option<Entity>,
    portals: &mut Query<(Entity, &mut OverlayPortal)>,
    scopes: &Query<&PopScope>,
    forms: &Query<&FormGroupState>,
    parents: &Query<&ChildOf>,
    hosts: &Query<&OverlayHost>,
    open_order: Option<&PortalOpenOrder>,
    commands: &mut Commands,
) -> bool {
    // `dismiss_one` resolves the PopScope/form veto for one
    // candidate: vetoed candidates report `did_pop: false` and stay
    // open; allowed ones close (reporting `did_pop: true` when a
    // guard is present).
    let dismiss_one = |entity: Entity,
                       portal: &mut OverlayPortal,
                       scopes: &Query<&PopScope>,
                       forms: &Query<&FormGroupState>,
                       commands: &mut Commands| {
        if !can_pop_entity(entity, scopes, forms) {
            emit_pop_invoked(entity, false, None, scopes, forms, commands);
            return;
        }
        portal.open = false;
        emit_pop_invoked(entity, true, None, scopes, forms, commands);
    };

    if let Some(target) = target {
        // The first chain member (deepest) that is an open,
        // escape-dismissable portal is the topmost candidate and the
        // only one this press may close.
        for candidate in focus_key_chain(target, parents) {
            let Ok((_, mut portal)) = portals.get_mut(candidate) else {
                continue;
            };
            if !portal.open || !portal.dismiss_on_escape {
                continue;
            }
            dismiss_one(candidate, &mut portal, scopes, forms, commands);
            return true;
        }
        return false;
    }
    // PORT-01: one press, one portal. Rank the open,
    // escape-dismissable candidates by host entry order, then by
    // open stamp, and offer the press to the topmost only — its
    // PopScope veto (inside `dismiss_one`) stops the press instead
    // of falling through to the portal below.
    let mut host_ranks: HashMap<Entity, usize> = HashMap::new();
    for host in hosts.iter() {
        for (rank, entry) in host.entries().iter().enumerate() {
            let slot = host_ranks.entry(*entry).or_insert(rank);
            *slot = (*slot).max(rank);
        }
    }
    let candidate = topmost_escape_candidate(
        portals
            .iter()
            .filter(|(_, portal)| portal.open && portal.dismiss_on_escape)
            .map(|(entity, _)| {
                (
                    entity,
                    open_order.map_or(0, |order| order.stamp(entity)),
                    host_ranks.get(&entity).copied().unwrap_or_default(),
                )
            }),
    );
    if let Some(candidate) = candidate
        && let Ok((_, mut portal)) = portals.get_mut(candidate)
    {
        dismiss_one(candidate, &mut portal, scopes, forms, commands);
        return true;
    }
    false
}

/// Dismisses the topmost open [`OverlayPortal`] in the focused entity's
/// ancestor chain on `Escape` (WP-12/FOK-09).
///
/// Flutter routes dismissal through the focused node (`DismissIntent` via
/// the focus chain, `widgets/app.dart:1281` / `actions.dart:1581-1597`):
/// the deepest open, `dismiss_on_escape` portal that is the focused
/// entity or one of its `ChildOf` ancestors is the topmost candidate and
/// the only one this press closes; portals outside the focus path stay
/// open. A [`PopScope`] with `can_pop == false` on that portal keeps it
/// open and emits [`PopInvoked`] with `did_pop: false` (the veto stays
/// with the candidate — the press does not fall through to the next
/// portal below it), mirroring Flutter's `PopScope`.
///
/// WP-10/FOK-03 routing: an `Escape` a focused
/// [`super::FocusKeyHandler`] handled/skipped, or a consuming shortcut
/// invoke already owned this frame (both recorded in
/// [`super::focus_keys::FocusKeyFrameState`] by the systems registered
/// before this one), does **not** also dismiss here — no double
/// handling.
///
/// WP-22-5/F-03 dispatch gate: while the
/// [`NativeInputDispatchActive`] probe is on *and* a primary window
/// exists, the `FocusedInput` window observer
/// (`super::focus_dispatch::on_focused_window_dispatch`) already
/// offered this press via `dismiss_escape_press` during `PreUpdate`
/// dispatch (after handlers/shortcuts on the bubble path had their
/// chance, which is what makes the frame-state guards above exact);
/// this polling system then only learns open stamps and drains its
/// readers. Without dispatch it is the fallback engine, unchanged.
///
/// Headless fallback: when no entity is focused at all (no
/// [`InputFocus`] target and no scope-mapped entity — the shape of
/// windowless test/headless apps), the press still closes exactly one
/// portal (PORT-01): the topmost open, `dismiss_on_escape` candidate,
/// ranked by `topmost_escape_candidate` — `OverlayHost` entry order
/// first, then the `PortalOpenOrder` stamp of when it was opened,
/// mirroring `Navigator.pop` removing the single
/// `_history.lastWhere(isPresent)` entry (`widgets/navigator.dart:5642`)
/// instead of every open route. A [`PopScope`] veto on that candidate
/// keeps it open and stops the press; it does not fall through to the
/// portal below. Run before [`sync_overlay_portals_system`] so the node
/// is collapsed in the same frame. The system is optional-input safe:
/// without a [`ButtonInput<KeyCode>`] resource and without
/// `KeyboardInput` messages it does nothing.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: each Option preserves the optional-input contract of the sibling dispatch systems"
)]
pub fn handle_overlay_escape_system(
    keyboard: Option<Res<ButtonInput<KeyCode>>>,
    mut messages: Option<MessageReader<KeyboardInput>>,
    frame: Option<Res<FocusKeyFrameState>>,
    input_focus: Option<Res<InputFocus>>,
    _scope: Option<Res<FocusScopeState>>,
    _map: Option<Res<FocusEntityMap>>,
    dispatch_probe: Option<Res<NativeInputDispatchActive>>,
    mut portals: Query<(Entity, &mut OverlayPortal)>,
    scopes: Query<&PopScope>,
    forms: Query<&FormGroupState>,
    parents: Query<&ChildOf>,
    _focus_entities: Query<(Entity, &FocusId)>,
    hosts: Query<&OverlayHost>,
    primary_windows: Query<Entity, With<PrimaryWindow>>,
    mut commands: Commands,
    mut open_order: Option<ResMut<PortalOpenOrder>>,
) {
    // Learn open transitions every run, press or not, so the no-focus
    // fallback can rank candidates by when they opened (PORT-01).
    // The stamp table is a shared resource since WP-22-5: the
    // observer path reads the same stamps this pass maintains.
    if let Some(order) = open_order.as_deref_mut() {
        order.observe(portals.iter().map(|(entity, portal)| (entity, portal.open)));
    }

    // A real `Escape` message wins; bare `ButtonInput` press edges are
    // the headless fallback (deduplication is unnecessary for a bool).
    let mut escape_pressed = keyboard.is_some_and(|kb| kb.just_pressed(KeyCode::Escape));
    if let Some(reader) = messages.as_mut() {
        for message in reader.read() {
            if message.key_code == KeyCode::Escape
                && message.state == bevy::input::ButtonState::Pressed
            {
                escape_pressed = true;
            }
        }
    }
    if !escape_pressed {
        return;
    }
    // WP-22-5/F-03: native dispatch (plus a primary window for it
    // to target) already offered this press through the bubble;
    // the stamps/readers above stay current, nothing dismisses here.
    if native_dispatch_owns(dispatch_probe.as_deref(), !primary_windows.is_empty()) {
        return;
    }
    if frame
        .as_deref()
        .is_some_and(|f| f.stops(KeyCode::Escape) || f.shortcut_consumed(KeyCode::Escape))
    {
        return;
    }

    // Focus-path candidates, deepest first (the focused entity itself,
    // then its ancestors). `None` means nothing is focused anywhere: the
    // headless fallback then offers the press to the single topmost
    // open portal only (PORT-01). Both shapes live in the shared
    // `dismiss_escape_press` core (WP-22-5).
    let target = focused_key_target_resolved(input_focus.as_deref());
    let _ = dismiss_escape_press(
        target,
        &mut portals,
        &scopes,
        &forms,
        &parents,
        &hosts,
        open_order.as_deref(),
        &mut commands,
    );
}

#[cfg(test)]
mod tests {
    use super::{PortalOpenOrder, topmost_escape_candidate};
    use bevy::ecs::entity::Entity;
    use bevy::ecs::world::World;

    fn entities(count: usize) -> Vec<Entity> {
        let mut world = World::new();
        (0..count).map(|_| world.spawn_empty().id()).collect()
    }

    #[test]
    fn open_order_stamps_rise_per_open_restamp_on_reopen_and_prune() {
        // Flutter stamps each `show()` with the next `_now()` value
        // (`overlay.dart:1741-1765`); the first observed open wins the
        // lower stamp, a re-open after a close stamps highest again.
        let mut spawned = entities(2).into_iter();
        let first = spawned.next().unwrap_or(Entity::PLACEHOLDER);
        let second = spawned.next().unwrap_or(Entity::PLACEHOLDER);
        let mut order = PortalOpenOrder::default();

        order.observe([(first, true), (second, true)].into_iter());
        assert_eq!(order.stamp(first), 1);
        assert_eq!(order.stamp(second), 2);

        // Steady state: no re-stamp while both stay open.
        order.observe([(first, true), (second, true)].into_iter());
        assert_eq!(order.stamp(first), 1);
        assert_eq!(order.stamp(second), 2);

        // Closing drops the stamp; re-opening stamps above the other.
        order.observe([(first, false), (second, true)].into_iter());
        assert_eq!(order.stamp(first), 0);
        order.observe([(first, true), (second, true)].into_iter());
        assert_eq!(order.stamp(first), 3);
        assert_eq!(order.stamp(second), 2);

        // An entity absent from a pass (despawned) is pruned.
        order.observe(std::iter::once((second, true)));
        assert_eq!(order.stamp(first), 0);
        assert_eq!(order.stamp(second), 2);
    }

    #[test]
    fn topmost_candidate_prefers_host_rank_then_stamp_then_index() {
        let mut spawned = entities(3).into_iter();
        let a = spawned.next().unwrap_or(Entity::PLACEHOLDER);
        let b = spawned.next().unwrap_or(Entity::PLACEHOLDER);
        let c = spawned.next().unwrap_or(Entity::PLACEHOLDER);
        // Host rank dominates: entries later in the list paint above.
        assert_eq!(
            topmost_escape_candidate([(a, 9, 0), (b, 1, 2), (c, 5, 2)].into_iter()),
            Some(c)
        );
        // Without host ranks, the higher open stamp (opened last) wins.
        assert_eq!(
            topmost_escape_candidate([(a, 9, 0), (c, 5, 0)].into_iter()),
            Some(a)
        );
        // Full tie: the later-allocated entity wins, so the choice is
        // deterministic rather than iteration-dependent.
        assert_eq!(
            topmost_escape_candidate([(a, 4, 1), (b, 4, 1)].into_iter()),
            Some(b)
        );
        assert_eq!(topmost_escape_candidate(std::iter::empty()), None);
    }
}
