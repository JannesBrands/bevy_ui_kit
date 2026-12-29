//! Automatically implied app-bar leading buttons (NAV-04).
//!
//! Flutter's `AppBar` fills an empty leading slot itself when
//! `automaticallyImplyLeading` is true (the default,
//! `material/app_bar.dart:197`).
//!
//! It spawns a `DrawerButton` when the ambient `Scaffold` has a drawer,
//! otherwise a `CloseButton` for a fullscreen-dialog route or a
//! `BackButton` when the route can be dismissed
//! (`material/app_bar.dart:1008-1015`; the close/back split follows
//! `parentRoute.fullscreenDialog` at `:922`).
//!
//! Bevy builders spawn before any scaffold/route context exists, so the
//! implication is deferred to a frame sync instead of spawn-time magic:
//! the host stamps a [`Md3AppBarLeadingContext`] on the scaffold (or any
//! ancestor of the bar) and [`sync_app_bar_auto_leading_system`] walks
//! the bar's `ChildOf` chain, resolves exactly one button kind, and
//! spawns the matching existing button builder ([`Md3DrawerButton`],
//! [`Md3BackButton`], or [`Md3CloseButton`]) into the leading slot.
//!
//! Bars with an explicit `leading()` or with
//! `automatically_imply_leading(false)` never change; bars without a
//! context keep their spawn tree untouched (a leading slot the bar did
//! not spawn is only created when a button is actually implied).
//!
//! End-drawer implication into the trailing actions (Flutter's
//! `automaticallyImplyActions`, `app_bar.dart:1112-1114`) is deliberately
//! out of this simplified scope — hosts spawn an `Md3EndDrawerButton`
//! manually.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::ui::{AlignItems, FlexDirection, Node, Val};

use super::center_title::Md3AppBarSlots;
use super::foreground::queue_foreground_role;
use crate::components::navigation::Md3NavigationState;
use crate::components::navigation::buttons::{Md3BackButton, Md3CloseButton, Md3DrawerButton};
use crate::core::events::{Activate, DismissReason, Md3Dismissed};
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::Md3Theme;

/// Host context from which an app bar implies its leading button.
///
/// Stamp one on the scaffold root (or any ancestor of the bar); the
/// nearest stamped ancestor wins, mirroring Flutter's
/// `Scaffold.of(context)` / `ModalRoute.of(context)` lookups
/// (`material/app_bar.dart:920-922`).
///
/// `drawer` is the navigation-drawer root entity (an entity with
/// [`Md3NavigationState`], typically a drawer spawned into the scaffold's
/// drawer host); `can_dismiss` mirrors `parentRoute.impliesAppBarDismissal`
/// and `fullscreen_dialog` mirrors `parentRoute.fullscreenDialog`, which
/// selects the close glyph over the back glyph.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3AppBarLeadingContext {
    /// Drawer entity opened by the implied drawer button, if the host
    /// scaffold has a drawer.
    pub drawer: Option<Entity>,
    /// Whether the host route can be dismissed (back/close possible).
    pub can_dismiss: bool,
    /// Whether dismissal closes a fullscreen dialog (close glyph)
    /// instead of navigating back (back glyph).
    pub fullscreen_dialog: bool,
}

impl Md3AppBarLeadingContext {
    /// Creates an empty context: no drawer, not dismissible.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            drawer: None,
            can_dismiss: false,
            fullscreen_dialog: false,
        }
    }

    /// Records the drawer entity the implied drawer button opens.
    #[must_use]
    pub const fn with_drawer(mut self, drawer: Entity) -> Self {
        self.drawer = Some(drawer);
        self
    }

    /// Sets whether the host route can be dismissed.
    #[must_use]
    pub const fn can_dismiss(mut self, can_dismiss: bool) -> Self {
        self.can_dismiss = can_dismiss;
        self
    }

    /// Sets whether dismissal is a fullscreen-dialog close.
    #[must_use]
    pub const fn fullscreen_dialog(mut self, fullscreen_dialog: bool) -> Self {
        self.fullscreen_dialog = fullscreen_dialog;
        self
    }

    /// Resolves the button this context implies, following Flutter's
    /// priority (`material/app_bar.dart:1009-1014`): drawer first, then
    /// close/back dismissal, else nothing.
    #[must_use]
    pub const fn resolve_kind(self) -> Option<Md3AppBarAutoLeadingKind> {
        if self.drawer.is_some() {
            Some(Md3AppBarAutoLeadingKind::Drawer)
        } else if self.can_dismiss {
            if self.fullscreen_dialog {
                Some(Md3AppBarAutoLeadingKind::Close)
            } else {
                Some(Md3AppBarAutoLeadingKind::Back)
            }
        } else {
            None
        }
    }
}

/// Which button an app bar implied for its leading slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3AppBarAutoLeadingKind {
    /// Flutter's `DrawerButton` (`Icons.menu`, opens the scaffold drawer).
    Drawer,
    /// Flutter's `BackButton` (`Icons.arrow_back`, pops the route).
    Back,
    /// Flutter's `CloseButton` (`Icons.close`, pops a fullscreen dialog).
    Close,
}

impl Md3AppBarAutoLeadingKind {
    /// Dismiss reason reported when a back/close button is activated.
    ///
    /// Drawer buttons open the drawer instead and report no dismissal.
    #[must_use]
    pub const fn dismiss_reason(self) -> Option<DismissReason> {
        match self {
            Self::Drawer => None,
            Self::Back => Some(DismissReason::Back),
            Self::Close => Some(DismissReason::Action),
        }
    }
}

/// Leading-slot bookkeeping stamped on every app-bar root at spawn.
///
/// `slot` is the leading container entity when one was spawned with the
/// bar (explicit leading or `leadingWidth`); it stays `None` for bars
/// that spawned without either, and the auto-leading sync creates it as
/// the toolbar row's first child only when a button is implied.
///
/// `leading_taken` starts true for bars with an explicit `leading()`
/// and flips true once an auto button is implied (or a host populates
/// the slot directly), which makes the implication idempotent — later
/// context changes never respawn or remove the button.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3AppBarLeading {
    /// Leading slot container, when one exists.
    pub slot: Option<Entity>,
    /// Toolbar row the leading slot is (or will be) a child of.
    pub row: Entity,
    /// Leading slot width in dp (`leadingWidth`, default 56).
    pub width_dp: f32,
    /// Whether the bar may imply a leading button (`automaticallyImplyLeading`).
    pub automatically_imply_leading: bool,
    /// Whether the leading slot is already occupied (manual or implied).
    pub leading_taken: bool,
    /// Icon role applied to leading actions (`AppBar.iconTheme`).
    pub icon_theme: Option<SemanticToken>,
}

/// Marker on an automatically implied leading button.
///
/// Carries the activation contract: drawer buttons open `drawer` by
/// setting its [`Md3NavigationState::drawer_open`] flag; back/close
/// buttons emit [`Md3Dismissed`] for `bar` with the kind's
/// [`Md3AppBarAutoLeadingKind::dismiss_reason`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3AppBarAutoLeadingButton {
    /// Which button was implied.
    pub kind: Md3AppBarAutoLeadingKind,
    /// Drawer entity opened by a drawer button.
    pub drawer: Option<Entity>,
    /// App-bar root that implied this button (the dismissal target).
    pub bar: Entity,
}

/// Nearest [`Md3AppBarLeadingContext`] on `bar`'s ancestor chain
/// (including the bar itself), mirroring Flutter's ambient lookups.
fn find_leading_context(
    bar: Entity,
    contexts: &Query<&Md3AppBarLeadingContext>,
    parents: &Query<&ChildOf>,
) -> Option<Md3AppBarLeadingContext> {
    let mut current = bar;
    loop {
        if let Ok(context) = contexts.get(current) {
            return Some(*context);
        }
        let parent = parents.get(current).ok()?.parent();
        if parent == current {
            return None;
        }
        current = parent;
    }
}

/// Opens `drawer` by setting `drawer_open` on its navigation state.
///
/// The context drawer is normally the drawer root itself; a drawer host
/// entity (the scaffold's `drawer_host_entity`, passed before the real
/// drawer was spawned into it) resolves through its first descendant
/// carrying [`Md3NavigationState`].
fn open_drawer(
    drawer: Entity,
    navigations: &mut Query<&mut Md3NavigationState>,
    children: &Query<&Children>,
) {
    if let Ok(mut state) = navigations.get_mut(drawer) {
        state.set_drawer_open(true);
        return;
    }
    let mut stack = vec![drawer];
    while let Some(entity) = stack.pop() {
        if let Ok(mut state) = navigations.get_mut(entity) {
            state.set_drawer_open(true);
            return;
        }
        if let Ok(kids) = children.get(entity) {
            stack.extend(kids.iter().copied());
        }
    }
}

/// Activation contract of an implied leading button: a drawer button
/// sets `drawer_open` on the context drawer; back/close buttons emit
/// [`Md3Dismissed`] for the owning bar (`Back` for back,
/// `Action` for close), which hosts observe to pop their route.
fn on_auto_leading_activate(
    activate: On<Activate>,
    buttons: Query<&Md3AppBarAutoLeadingButton>,
    mut navigations: Query<&mut Md3NavigationState>,
    children: Query<&Children>,
    mut commands: Commands,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    let (kind, drawer, bar) = (button.kind, button.drawer, button.bar);
    match kind.dismiss_reason() {
        Some(reason) => commands.trigger(Md3Dismissed {
            entity: bar,
            reason,
        }),
        None => {
            if let Some(drawer) = drawer {
                open_drawer(drawer, &mut navigations, &children);
            }
        }
    }
}

/// Frame sync implying at most one leading button per app bar (NAV-04).
///
/// For every bar whose leading slot is neither manually taken nor
/// already implied, the sync walks the ancestor chain for the nearest
/// [`Md3AppBarLeadingContext`]; when that context resolves to a button
/// kind it creates the leading slot if the bar spawned without one,
/// spawns the matching button builder into it, stamps
/// [`Md3AppBarAutoLeadingButton`] plus its activation observer, and
/// flips `leading_taken` so later frames (and later context changes,
/// including removal of the context) never respawn or flicker it.
///
/// Registered by `Md3NavigationPlugin`.
#[allow(
    clippy::too_many_arguments,
    reason = "sync carries the queries it reads"
)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "re-exported through `bars` for the navigation plugin registration"
)]
pub(crate) fn sync_app_bar_auto_leading_system(
    bars: Query<(Entity, &Md3AppBarLeading)>,
    contexts: Query<&Md3AppBarLeadingContext>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut nodes: Query<&mut Node>,
    mut slots: Query<&mut Md3AppBarSlots>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let candidates: Vec<(Entity, Md3AppBarLeading)> = bars
        .iter()
        .map(|(entity, leading)| (entity, *leading))
        .collect();
    for (bar, leading) in candidates {
        if !leading.automatically_imply_leading || leading.leading_taken {
            continue;
        }
        // A host that populated the slot directly after spawn wins over
        // implication; record the occupation and stay out of the way.
        if let Some(slot) = leading.slot
            && children.get(slot).is_ok_and(|kids| !kids.is_empty())
        {
            commands.entity(bar).insert(Md3AppBarLeading {
                leading_taken: true,
                ..leading
            });
            continue;
        }
        let Some(context) = find_leading_context(bar, &contexts, &parents) else {
            continue;
        };
        let Some(kind) = context.resolve_kind() else {
            continue;
        };
        let Some(theme) = theme.as_ref() else {
            continue;
        };
        // Deferred slot creation: bars without a context keep their exact
        // spawn tree; insert the slot as the row's first child (before
        // body and trailing slots) only when a button is implied.
        let slot = leading.slot.unwrap_or_else(|| {
            let slot = commands
                .spawn(Node {
                    width: Val::Px(leading.width_dp),
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    ..Default::default()
                })
                .id();
            commands.entity(leading.row).insert_children(0, &[slot]);
            slot
        });
        if let Ok(mut node) = nodes.get_mut(slot) {
            node.width = Val::Px(leading.width_dp);
        }
        // Centre-aligned bars measure the leading slot through
        // `Md3AppBarSlots`; keep its estimate honest for the fallback
        // shift before the first layout measures the grown slot.
        if let Ok(mut bar_slots) = slots.get_mut(bar) {
            bar_slots.leading = Some(slot);
            bar_slots.estimated_leading_dp = leading.width_dp;
        }
        let theme: &Md3Theme = theme;
        let button = match kind {
            Md3AppBarAutoLeadingKind::Drawer => {
                Md3DrawerButton::new().spawn(&mut commands, slot, theme)
            }
            Md3AppBarAutoLeadingKind::Back => {
                Md3BackButton::new().spawn(&mut commands, slot, theme)
            }
            Md3AppBarAutoLeadingKind::Close => {
                Md3CloseButton::new().spawn(&mut commands, slot, theme)
            }
        };
        commands
            .entity(button)
            .insert(Md3AppBarAutoLeadingButton {
                kind,
                drawer: context.drawer,
                bar,
            })
            .observe(on_auto_leading_activate);
        if let Some(token) = leading.icon_theme {
            queue_foreground_role(
                &mut commands,
                &[button],
                token,
                theme.color_scheme().color(token),
                true,
            );
        }
        commands.entity(bar).insert(Md3AppBarLeading {
            slot: Some(slot),
            leading_taken: true,
            ..leading
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{Md3AppBarAutoLeadingKind, Md3AppBarLeadingContext};
    use bevy::ecs::entity::Entity;

    #[test]
    fn resolve_kind_follows_the_flutter_priority() {
        // Flutter `app_bar.dart:1009-1014`: drawer wins over dismissal,
        // close only for a fullscreen-dialog route.
        let drawer = Entity::PLACEHOLDER;
        assert_eq!(
            Md3AppBarLeadingContext::new()
                .with_drawer(drawer)
                .can_dismiss(true)
                .fullscreen_dialog(true)
                .resolve_kind(),
            Some(Md3AppBarAutoLeadingKind::Drawer),
            "drawer button before back/close"
        );
        assert_eq!(
            Md3AppBarLeadingContext::new()
                .can_dismiss(true)
                .fullscreen_dialog(true)
                .resolve_kind(),
            Some(Md3AppBarAutoLeadingKind::Close),
            "fullscreenDialog implies CloseButton"
        );
        assert_eq!(
            Md3AppBarLeadingContext::new()
                .can_dismiss(true)
                .resolve_kind(),
            Some(Md3AppBarAutoLeadingKind::Back),
            "dismissible route implies BackButton"
        );
        assert_eq!(
            Md3AppBarLeadingContext::new().resolve_kind(),
            None,
            "no drawer and no dismissal imply nothing"
        );
        assert_eq!(
            Md3AppBarLeadingContext::new()
                .fullscreen_dialog(true)
                .resolve_kind(),
            None,
            "fullscreenDialog without dismissal implies nothing"
        );
    }
}
