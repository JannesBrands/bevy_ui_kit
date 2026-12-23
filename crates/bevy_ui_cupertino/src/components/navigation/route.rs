//! Route types of the Cupertino navigator layer (WP-21-2/CUP-16).
//!
//! Flutter's route classes (`cupertino/route.dart`): [`CupertinoPageRoute`]
//! (500 ms slide, `maintainState` default `true`, `fullscreenDialog`
//! bottom-up variant), [`CupertinoDialogRoute`] (250 ms fade/scale 1.3 ->
//! 1.0, barrier not dismissible by default in `showCupertinoDialog`), and
//! [`CupertinoModalPopupRoute`] (335 ms slide-up from the bottom, barrier
//! dismissible by default, `semanticsDismissible` default `false`).
//!
//! The builders here are the Bevy/ECS spelling of those classes: fluent
//! builders whose `spawn` methods materialise the route root entity and
//! stamp the [`CupertinoRoute`] metadata component (kind, name, title,
//! barrier flags, restoration id, hero tags) that the navigator stack in
//! `navigator.rs` reads. Dialog and modal-popup routes delegate to the
//! existing contained widgets ([`CupertinoAlertDialog`] /
//! [`CupertinoActionSheet`]) so their modal barriers, springs, and
//! `RequestClose` dismissal stay single-sourced on the
//! `bevy_ui_widgets` modal-dialog stack — this module adds route
//! identity on top, never a second presentation engine. Page routes
//! delegate their motion to [`CupertinoPageTransition`], which stays the
//! transition driver underneath.

use super::helpers::spawn_content;
use super::{
    ChildOf, Commands, Component, CupertinoContent, CupertinoPageTransition,
    CupertinoPageTransitionMode, CupertinoThemeData, Entity, Node, PositionType,
    observe_cupertino_page_transition,
};
use crate::components::containment::{CupertinoActionSheet, CupertinoAlertDialog};
use bevy::color::Color;
use bevy::ui::{FlexDirection, UiTransform, Val};
use bevy_ui_foundation::HeroTag;
use std::sync::Arc;

/// Name of the default (initial) route (Flutter's
/// `Navigator.defaultRouteName`, `"/"`).
pub const CUPERTINO_DEFAULT_ROUTE_NAME: &str = "/";

/// Transition duration of a [`CupertinoDialogRoute`] in milliseconds
/// (Flutter eyeballed 250 ms against iOS, `cupertino/route.dart:1479`).
pub const DIALOG_ROUTE_TRANSITION_DURATION_MS: u32 = 250;

/// Transition duration of a [`CupertinoModalPopupRoute`] in milliseconds
/// (`_kModalPopupTransitionDuration`, `cupertino/route.dart:59`).
pub const MODAL_POPUP_ROUTE_TRANSITION_DURATION_MS: u32 = 335;

/// Default barrier accessibility label of dialog/modal routes.
///
/// `"Dismiss"`: `barrierLabel` on [`CupertinoModalPopupRoute`]
/// (`cupertino/route.dart:1157`) and the localized default
/// `modalBarrierDismissLabel` agree on it.
pub const MODAL_BARRIER_DISMISS_LABEL: &str = "Dismiss";

/// Which Flutter route class a spawned route root came from.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoRouteKind {
    /// [`CupertinoPageRoute`]: an opaque page with the Cupertino slide
    /// (or fullscreen-dialog rise) transition.
    #[default]
    Page,
    /// [`CupertinoDialogRoute`]: a centred alert dialog over a modal
    /// barrier.
    Dialog,
    /// [`CupertinoModalPopupRoute`]: a bottom popup (action sheet) over
    /// a modal barrier.
    ModalPopup,
}

impl CupertinoRouteKind {
    /// Every kind in stable declaration order.
    pub const ALL: [Self; 3] = [Self::Page, Self::Dialog, Self::ModalPopup];

    /// Returns `true` for [`Self::Page`].
    #[must_use]
    pub const fn is_page(self) -> bool {
        matches!(self, Self::Page)
    }

    /// Returns `true` for [`Self::Dialog`].
    #[must_use]
    pub const fn is_dialog(self) -> bool {
        matches!(self, Self::Dialog)
    }

    /// Returns `true` for [`Self::ModalPopup`].
    #[must_use]
    pub const fn is_modal_popup(self) -> bool {
        matches!(self, Self::ModalPopup)
    }

    /// Flutter transition duration of this route kind in milliseconds:
    /// 500 (`kTransitionDuration`, page), 250 (dialog), 335 (modal
    /// popup).
    #[must_use]
    pub const fn transition_duration_ms(self) -> u32 {
        match self {
            Self::Page => super::PAGE_TRANSITION_DURATION_MS,
            Self::Dialog => DIALOG_ROUTE_TRANSITION_DURATION_MS,
            Self::ModalPopup => MODAL_POPUP_ROUTE_TRANSITION_DURATION_MS,
        }
    }
}

/// Route settings identifying a route in a navigator stack (Flutter's
/// `RouteSettings`: a `name` plus host arguments; Bevy routes carry the
/// name here and keep typed payloads on their content entities).
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct CupertinoRouteSettings {
    /// Route name used by named pushes and `popUntil`
    /// (`RouteSettings.name`); `None` for anonymous routes.
    pub name: Option<String>,
}

impl CupertinoRouteSettings {
    /// Creates settings for an anonymous route.
    #[must_use]
    pub const fn new() -> Self {
        Self { name: None }
    }

    /// Creates settings with the given route `name`.
    #[must_use]
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: Some(name.into()),
        }
    }

    /// Returns the route name, if any.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

/// Metadata stamped on every route root spawned by this layer.
///
/// The navigator stack ([`super::CupertinoNavigatorState`]) mirrors the
/// fields it needs for pure stack math in
/// [`CupertinoRouteEntry`]; this component is the per-entity record
/// observers and the pop-cleanup system read (kind checks,
/// `popping` lifecycle).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the flags mirror independent Flutter route properties (maintainState, fullscreenDialog, barrier/semantics dismissible, popping lifecycle)"
)]
pub struct CupertinoRoute {
    /// Which route class produced this root.
    pub kind: CupertinoRouteKind,
    /// Settings carried by the route (its name).
    pub settings: CupertinoRouteSettings,
    /// Page title (Flutter's `Route.title` on page routes).
    pub title: Option<String>,
    /// Whether covered state is kept visible underneath the next route
    /// (Flutter's `maintainState`, default `true` on page routes).
    pub maintain_state: bool,
    /// Whether this page route presents as a fullscreen dialog
    /// (bottom-up rise, back-swipe disabled).
    pub fullscreen_dialog: bool,
    /// Whether a barrier tap / Escape may dismiss this route.
    pub barrier_dismissible: bool,
    /// Accessibility label of the modal barrier.
    pub barrier_label: Option<String>,
    /// Whether the barrier is included in semantics
    /// (`semanticsDismissible`, default `false` on modal popups).
    pub semantics_dismissible: bool,
    /// Restoration id of this route inside its navigator's restoration
    /// scope (Flutter's restorability identity).
    pub restoration_id: Option<String>,
    /// Hero tags this route declares participation in; push/pop flights
    /// pair the intersection with the previous route's tags.
    pub hero_tags: Vec<HeroTag>,
    /// `true` while the navigator is dismissing this route: the pop
    /// cleanup system despawns the root once its transition settles.
    pub popping: bool,
}

impl CupertinoRoute {
    /// Creates metadata for a fresh (not popping) route of `kind`.
    #[must_use]
    pub const fn new(kind: CupertinoRouteKind) -> Self {
        Self {
            kind,
            settings: CupertinoRouteSettings::new(),
            title: None,
            maintain_state: true,
            fullscreen_dialog: false,
            barrier_dismissible: false,
            barrier_label: None,
            semantics_dismissible: false,
            restoration_id: None,
            hero_tags: Vec::new(),
            popping: false,
        }
    }

    /// Returns `true` while this route is being popped.
    #[must_use]
    pub const fn is_popping(&self) -> bool {
        self.popping
    }

    /// Returns the route name, if any.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.settings.name()
    }
}

/// One record of a navigator stack: the route root plus the metadata the
/// pure stack operations (pop-until, restoration snapshot, hero pairing)
/// need without touching the world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CupertinoRouteEntry {
    /// Route root entity.
    pub route: Entity,
    /// Route class of the entry.
    pub kind: CupertinoRouteKind,
    /// Route name (`RouteSettings.name`), if any.
    pub name: Option<String>,
    /// Page title, if any.
    pub title: Option<String>,
    /// Whether covered state stays visible (page routes).
    pub maintain_state: bool,
    /// Restoration id inside the navigator scope, if any.
    pub restoration_id: Option<String>,
    /// Declared hero tags of this route.
    pub hero_tags: Vec<HeroTag>,
}

impl CupertinoRouteEntry {
    /// Creates an entry for `route` of the given kind with defaults
    /// (`maintainState: true`, anonymous).
    #[must_use]
    pub const fn new(route: Entity, kind: CupertinoRouteKind) -> Self {
        Self {
            route,
            kind,
            name: None,
            title: None,
            maintain_state: true,
            restoration_id: None,
            hero_tags: Vec::new(),
        }
    }

    /// Creates an entry from a spawned route's metadata component.
    #[must_use]
    pub fn from_route(route: Entity, meta: &CupertinoRoute) -> Self {
        Self {
            route,
            kind: meta.kind,
            name: meta.settings.name.clone(),
            title: meta.title.clone(),
            maintain_state: meta.maintain_state,
            restoration_id: meta.restoration_id.clone(),
            hero_tags: meta.hero_tags.clone(),
        }
    }

    /// Returns `true` when this entry carries route `name`.
    #[must_use]
    pub fn is_named(&self, name: &str) -> bool {
        self.name.as_deref() == Some(name)
    }
}

/// Shared builder fields of the three route builders: settings,
/// restoration identity, and declared hero tags.
#[derive(Debug, Clone, Default)]
pub(super) struct RouteIdentity {
    pub(super) settings: CupertinoRouteSettings,
    pub(super) restoration_id: Option<String>,
    pub(super) hero_tags: Vec<HeroTag>,
}

impl RouteIdentity {
    /// Stamps this identity onto a fresh [`CupertinoRoute`] of `kind`.
    pub(super) fn apply(&self, meta: &mut CupertinoRoute) {
        meta.settings.clone_from(&self.settings);
        meta.restoration_id.clone_from(&self.restoration_id);
        meta.hero_tags.clone_from(&self.hero_tags);
    }

    /// Builds the stack entry mirroring this identity for `route`.
    pub(super) fn entry(
        &self,
        route: Entity,
        kind: CupertinoRouteKind,
        title: Option<String>,
        maintain_state: bool,
    ) -> CupertinoRouteEntry {
        #[allow(
            clippy::redundant_clone,
            reason = "the entry owns its hero_tags copy; the builder keeps its own for respawn"
        )]
        let hero_tags = self.hero_tags.clone();
        CupertinoRouteEntry {
            route,
            kind,
            name: self.settings.name.clone(),
            title,
            maintain_state,
            restoration_id: self.restoration_id.clone(),
            hero_tags,
        }
    }
}

/// A builder for one hero tag declaration on a route (shared spelling).
pub(super) fn push_hero_tag(tags: &mut Vec<HeroTag>, tag: impl Into<HeroTag>) {
    let tag = tag.into();
    if !tags.contains(&tag) {
        tags.push(tag);
    }
}

/// Fluent builder for a Cupertino page route (Flutter's
/// `CupertinoPageRoute<T>`, `cupertino/route.dart:299-331`).
///
/// The page root is an absolute, full-size stacking child carrying a
/// [`CupertinoPageTransition`] (slide, or bottom-up rise with
/// [`Self::fullscreen_dialog`]) and the back-swipe observers, over the
/// route content. Spawning it standalone animates the push in; a
/// navigator spawns its initial route settled and wires the outgoing
/// page on later pushes (see `navigator.rs`).
#[derive(Debug, Clone, Default)]
pub struct CupertinoPageRoute {
    pub(super) content: CupertinoContent,
    pub(super) title: Option<String>,
    pub(super) identity: RouteIdentity,
    pub(super) maintain_state: bool,
    pub(super) fullscreen_dialog: bool,
    pub(super) pop_gesture_enabled: Option<bool>,
}

impl CupertinoPageRoute {
    /// Creates an empty page route (`maintainState: true`,
    /// `fullscreenDialog: false`, `barrierDismissible: false`).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            content: CupertinoContent::Empty,
            title: None,
            identity: RouteIdentity {
                settings: CupertinoRouteSettings { name: None },
                restoration_id: None,
                hero_tags: Vec::new(),
            },
            maintain_state: true,
            fullscreen_dialog: false,
            pop_gesture_enabled: None,
        }
    }

    /// Sets a text label as the page content.
    #[must_use]
    pub fn content(mut self, text: impl Into<String>) -> Self {
        self.content = CupertinoContent::Text(text.into());
        self
    }

    /// Sets a pre-spawned entity as the page content.
    #[must_use]
    pub fn child(mut self, entity: Entity) -> Self {
        self.content = CupertinoContent::Entity(entity);
        self
    }

    /// Sets the page title (Flutter's `title` argument, read by the
    /// navigation bar's previous-title logic).
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Names the route (its `RouteSettings.name`).
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.identity.settings = CupertinoRouteSettings::named(name);
        self
    }

    /// Replaces the route settings wholesale.
    #[must_use]
    pub fn settings(mut self, settings: CupertinoRouteSettings) -> Self {
        self.identity.settings = settings;
        self
    }

    /// Sets whether covered state stays visible under the next route
    /// (Flutter's `maintainState`, default `true`).
    #[must_use]
    pub const fn maintain_state(mut self, maintain_state: bool) -> Self {
        self.maintain_state = maintain_state;
        self
    }

    /// Sets whether the page presents as a fullscreen dialog
    /// (bottom-up transition, no back-swipe, no outgoing parallax).
    #[must_use]
    pub const fn fullscreen_dialog(mut self, fullscreen_dialog: bool) -> Self {
        self.fullscreen_dialog = fullscreen_dialog;
        self
    }

    /// Overrides the back-swipe gate (Flutter's `popGestureEnabled`);
    /// the default is `!fullscreenDialog` for a non-first route.
    #[must_use]
    pub const fn pop_gesture_enabled(mut self, enabled: bool) -> Self {
        self.pop_gesture_enabled = Some(enabled);
        self
    }

    /// Returns the effective back-swipe gate for a non-first route:
    /// the explicit override, else `!fullscreenDialog` (Flutter:
    /// `!fullscreenDialog && super.popGestureEnabled`).
    #[must_use]
    pub const fn effective_pop_gesture_enabled(&self) -> bool {
        match self.pop_gesture_enabled {
            Some(enabled) => enabled && !self.fullscreen_dialog,
            None => !self.fullscreen_dialog,
        }
    }

    /// Sets the restoration id of this route inside its navigator's
    /// restoration scope.
    #[must_use]
    pub fn restoration_id(mut self, restoration_id: impl Into<String>) -> Self {
        self.identity.restoration_id = Some(restoration_id.into());
        self
    }

    /// Declares one hero tag this route participates in (flights pair
    /// tags shared with the previous route on push, reversed on pop).
    #[must_use]
    pub fn hero_tag(mut self, tag: impl Into<HeroTag>) -> Self {
        push_hero_tag(&mut self.identity.hero_tags, tag);
        self
    }

    /// Returns whether covered state stays visible (`maintainState`).
    #[must_use]
    pub const fn is_maintain_state(&self) -> bool {
        self.maintain_state
    }

    /// Returns whether the page presents as a fullscreen dialog.
    #[must_use]
    pub const fn is_fullscreen_dialog(&self) -> bool {
        self.fullscreen_dialog
    }

    /// Route kind of this builder ([`CupertinoRouteKind::Page`]).
    #[must_use]
    pub const fn kind(&self) -> CupertinoRouteKind {
        CupertinoRouteKind::Page
    }

    /// Transition duration in milliseconds (500, Flutter's
    /// `kTransitionDuration`).
    #[must_use]
    pub const fn transition_duration_ms(&self) -> u32 {
        CupertinoRouteKind::Page.transition_duration_ms()
    }

    /// Spawns the page route under `parent`, animating the push in
    /// (progress `0`, no outgoing page known yet), and returns the
    /// route root.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        self.spawn_inner(commands, parent, theme, false)
    }

    /// Spawns the page route settled (fully presented, no push
    /// animation) — the initial route of a navigator.
    #[must_use]
    pub fn spawn_settled(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        self.spawn_inner(commands, parent, theme, true)
    }

    /// Spawns the page root and its transition, either settled (initial
    /// route) or animating the push in.
    fn spawn_inner(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
        settled: bool,
    ) -> Entity {
        let mode = if self.fullscreen_dialog {
            CupertinoPageTransitionMode::FullscreenDialog
        } else {
            CupertinoPageTransitionMode::Slide
        };
        let mut meta = CupertinoRoute::new(CupertinoRouteKind::Page);
        self.identity.apply(&mut meta);
        meta.title.clone_from(&self.title);
        meta.maintain_state = self.maintain_state;
        meta.fullscreen_dialog = self.fullscreen_dialog;
        let transition = if settled {
            CupertinoPageTransition::settled(None, mode).pop_gesture_enabled(false)
        } else {
            let fresh = if self.fullscreen_dialog {
                CupertinoPageTransition::fullscreen_dialog(None)
            } else {
                CupertinoPageTransition::new(None)
            };
            fresh.pop_gesture_enabled(self.effective_pop_gesture_enabled())
        };
        let root = commands
            .spawn((
                meta,
                self.identity.settings.clone(),
                transition,
                UiTransform::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    right: Val::Px(0.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id();
        observe_cupertino_page_transition(commands, root);
        spawn_content(commands, root, &self.content, theme);
        root
    }

    /// Stack entry mirroring this builder for a spawned `route` root.
    #[must_use]
    pub(super) fn entry(&self, route: Entity) -> CupertinoRouteEntry {
        self.identity.entry(
            route,
            CupertinoRouteKind::Page,
            self.title.clone(),
            self.maintain_state,
        )
    }
}

/// Fluent builder for a Cupertino dialog route (Flutter's
/// `CupertinoDialogRoute<T>`, `cupertino/route.dart:1470-1496`, pushed
/// by `showCupertinoDialog`).
///
/// The builder wraps a [`CupertinoAlertDialog`]: spawning delegates to
/// it (modal barrier, standard-spring fade/scale 1.3 -> 1.0, exit on
/// `RequestClose` gated by the dialog's barrier flag) and stamps the
/// route metadata on the dialog root. The route's barrier default
/// follows `showCupertinoDialog` (`barrierDismissible: false`), the
/// existing alert-dialog default.
#[derive(Debug, Clone, Default)]
pub struct CupertinoDialogRoute {
    pub(super) dialog: CupertinoAlertDialog,
    pub(super) identity: RouteIdentity,
    pub(super) barrier_label: Option<String>,
}

impl CupertinoDialogRoute {
    /// Creates a dialog route around an empty alert dialog.
    #[must_use]
    pub fn new() -> Self {
        Self {
            dialog: CupertinoAlertDialog::new(),
            identity: RouteIdentity::default(),
            barrier_label: None,
        }
    }

    /// Sets the wrapped alert dialog builder.
    #[must_use]
    pub fn dialog(mut self, dialog: CupertinoAlertDialog) -> Self {
        self.dialog = dialog;
        self
    }

    /// Delegates to the wrapped dialog's title.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.dialog = self.dialog.title(title);
        self
    }

    /// Delegates to the wrapped dialog's message content.
    #[must_use]
    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.dialog = self.dialog.content(content);
        self
    }

    /// Delegates to the wrapped dialog's barrier-dismissible flag
    /// (default `false`, `showCupertinoDialog`).
    #[must_use]
    pub fn barrier_dismissible(mut self, barrier_dismissible: bool) -> Self {
        self.dialog = self.dialog.barrier_dismissible(barrier_dismissible);
        self
    }

    /// Returns the wrapped dialog's barrier-dismissible flag.
    #[must_use]
    pub const fn is_barrier_dismissible(&self) -> bool {
        self.dialog.is_barrier_dismissible()
    }

    /// Overrides the wrapped dialog's barrier colour.
    #[must_use]
    pub fn barrier_color(mut self, barrier_color: Color) -> Self {
        self.dialog = self.dialog.barrier_color(barrier_color);
        self
    }

    /// Sets the barrier accessibility label (default
    /// [`MODAL_BARRIER_DISMISS_LABEL`], Flutter's localized
    /// `modalBarrierDismissLabel` fallback).
    #[must_use]
    pub fn barrier_label(mut self, label: impl Into<String>) -> Self {
        self.barrier_label = Some(label.into());
        self
    }

    /// Effective barrier label: the override, else `"Dismiss"`.
    #[must_use]
    pub fn effective_barrier_label(&self) -> String {
        self.barrier_label
            .clone()
            .unwrap_or_else(|| MODAL_BARRIER_DISMISS_LABEL.to_owned())
    }

    /// Names the route (its `RouteSettings.name`).
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.identity.settings = CupertinoRouteSettings::named(name);
        self
    }

    /// Sets the restoration id of this route inside its navigator's
    /// restoration scope.
    #[must_use]
    pub fn restoration_id(mut self, restoration_id: impl Into<String>) -> Self {
        self.identity.restoration_id = Some(restoration_id.into());
        self
    }

    /// Declares one hero tag this route participates in.
    #[must_use]
    pub fn hero_tag(mut self, tag: impl Into<HeroTag>) -> Self {
        push_hero_tag(&mut self.identity.hero_tags, tag);
        self
    }

    /// Route kind of this builder ([`CupertinoRouteKind::Dialog`]).
    #[must_use]
    pub const fn kind(&self) -> CupertinoRouteKind {
        CupertinoRouteKind::Dialog
    }

    /// Transition duration in milliseconds (250, eyeballed against iOS).
    #[must_use]
    pub const fn transition_duration_ms(&self) -> u32 {
        CupertinoRouteKind::Dialog.transition_duration_ms()
    }

    /// The wrapped alert dialog builder.
    #[must_use]
    pub const fn alert_dialog(&self) -> &CupertinoAlertDialog {
        &self.dialog
    }

    /// Spawns the dialog route under `parent` (delegating to the
    /// wrapped dialog) and returns the entity the dialog spawn
    /// returns (its surface card) with route metadata stamped; the
    /// navigator resolves the overlay above it for dismissal.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let root = self.dialog.spawn(commands, parent, theme);
        let mut meta = CupertinoRoute::new(CupertinoRouteKind::Dialog);
        self.identity.apply(&mut meta);
        meta.barrier_dismissible = self.dialog.is_barrier_dismissible();
        meta.barrier_label = Some(self.effective_barrier_label());
        commands
            .entity(root)
            .insert((meta, self.identity.settings.clone()));
        root
    }

    /// Stack entry mirroring this builder for a spawned `route` root.
    #[must_use]
    pub(super) fn entry(&self, route: Entity) -> CupertinoRouteEntry {
        self.identity
            .entry(route, CupertinoRouteKind::Dialog, None, true)
    }
}

/// Fluent builder for a Cupertino modal popup route (Flutter's
/// `CupertinoModalPopupRoute<T>`, `cupertino/route.dart:1151-1210`,
/// pushed by `showCupertinoModalPopup`).
///
/// The builder wraps a [`CupertinoActionSheet`]: spawning delegates to
/// it (bottom slide-up over the modal barrier, standard spring) and
/// stamps the route metadata. Defaults mirror the route class:
/// barrier dismissible `true`, barrier label `"Dismiss"`,
/// `semanticsDismissible: false`, 335 ms transition.
#[derive(Debug, Clone, Default)]
pub struct CupertinoModalPopupRoute {
    pub(super) sheet: CupertinoActionSheet,
    pub(super) identity: RouteIdentity,
    pub(super) barrier_label: Option<String>,
    pub(super) semantics_dismissible: bool,
}

impl CupertinoModalPopupRoute {
    /// Creates a modal popup route around an empty action sheet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            sheet: CupertinoActionSheet::new(),
            identity: RouteIdentity::default(),
            barrier_label: None,
            semantics_dismissible: false,
        }
    }

    /// Sets the wrapped action sheet builder.
    #[must_use]
    pub fn sheet(mut self, sheet: CupertinoActionSheet) -> Self {
        self.sheet = sheet;
        self
    }

    /// Delegates to the wrapped sheet's barrier-dismissible flag
    /// (default `true`, matching this route class).
    #[must_use]
    pub fn barrier_dismissible(mut self, barrier_dismissible: bool) -> Self {
        self.sheet = self.sheet.barrier_dismissible(barrier_dismissible);
        self
    }

    /// Returns the wrapped sheet's barrier-dismissible flag.
    #[must_use]
    pub const fn is_barrier_dismissible(&self) -> bool {
        self.sheet.is_barrier_dismissible()
    }

    /// Overrides the wrapped sheet's barrier colour.
    #[must_use]
    pub fn barrier_color(mut self, barrier_color: Color) -> Self {
        self.sheet = self.sheet.barrier_color(barrier_color);
        self
    }

    /// Sets the barrier accessibility label (default `"Dismiss"`).
    #[must_use]
    pub fn barrier_label(mut self, label: impl Into<String>) -> Self {
        self.barrier_label = Some(label.into());
        self
    }

    /// Effective barrier label: the override, else `"Dismiss"`.
    #[must_use]
    pub fn effective_barrier_label(&self) -> String {
        self.barrier_label
            .clone()
            .unwrap_or_else(|| MODAL_BARRIER_DISMISS_LABEL.to_owned())
    }

    /// Returns whether the barrier joins the semantics tree
    /// (`semanticsDismissible`).
    #[must_use]
    pub const fn is_semantics_dismissible(&self) -> bool {
        self.semantics_dismissible
    }

    /// Sets whether the barrier joins the semantics tree
    /// (`semanticsDismissible`, default `false`).
    #[must_use]
    pub const fn semantics_dismissible(mut self, semantics_dismissible: bool) -> Self {
        self.semantics_dismissible = semantics_dismissible;
        self
    }

    /// Names the route (its `RouteSettings.name`).
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.identity.settings = CupertinoRouteSettings::named(name);
        self
    }

    /// Sets the restoration id of this route inside its navigator's
    /// restoration scope.
    #[must_use]
    pub fn restoration_id(mut self, restoration_id: impl Into<String>) -> Self {
        self.identity.restoration_id = Some(restoration_id.into());
        self
    }

    /// Declares one hero tag this route participates in.
    #[must_use]
    pub fn hero_tag(mut self, tag: impl Into<HeroTag>) -> Self {
        push_hero_tag(&mut self.identity.hero_tags, tag);
        self
    }

    /// Route kind of this builder ([`CupertinoRouteKind::ModalPopup`]).
    #[must_use]
    pub const fn kind(&self) -> CupertinoRouteKind {
        CupertinoRouteKind::ModalPopup
    }

    /// Transition duration in milliseconds (335,
    /// `_kModalPopupTransitionDuration`).
    #[must_use]
    pub const fn transition_duration_ms(&self) -> u32 {
        CupertinoRouteKind::ModalPopup.transition_duration_ms()
    }

    /// The wrapped action sheet builder.
    #[must_use]
    pub const fn action_sheet(&self) -> &CupertinoActionSheet {
        &self.sheet
    }

    /// Spawns the modal popup route under `parent` (delegating to the
    /// wrapped action sheet) and returns the sheet root with its route
    /// metadata stamped.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let root = self.sheet.spawn(commands, parent, theme);
        let mut meta = CupertinoRoute::new(CupertinoRouteKind::ModalPopup);
        self.identity.apply(&mut meta);
        meta.barrier_dismissible = self.sheet.is_barrier_dismissible();
        meta.barrier_label = Some(self.effective_barrier_label());
        meta.semantics_dismissible = self.semantics_dismissible;
        commands
            .entity(root)
            .insert((meta, self.identity.settings.clone()));
        root
    }

    /// Stack entry mirroring this builder for a spawned `route` root.
    #[must_use]
    pub(super) fn entry(&self, route: Entity) -> CupertinoRouteEntry {
        self.identity
            .entry(route, CupertinoRouteKind::ModalPopup, None, true)
    }
}

/// Route-generator callback type of the navigator routing table
/// (Flutter's `RouteFactory`): given a route name, produce the page
/// route to push, or `None` to fall through to the next stage.
pub type CupertinoRouteFactory = Arc<dyn Fn(&str) -> Option<CupertinoPageRoute> + Send + Sync>;
