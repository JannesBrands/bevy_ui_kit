//! md-nav WP-7 acceptance tests: an app bar without an explicit leading
//! implies a drawer/back/close button from the nearest ancestor
//! `Md3AppBarLeadingContext` (NAV-04). Flutter references inline
//! (`material/app_bar.dart`): `automaticallyImplyLeading` defaults to
//! true (`:197`) and the implied button is a `DrawerButton` when the
//! scaffold has a drawer, else a `CloseButton`/`BackButton` for a
//! dismissible route (`:1008-1015`, close split at `:922`).

use super::common::{children_of, current_theme, observe_dismissed, test_app};
use super::{destinations, subtree};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::Node;
use bevy::ui::Val;

use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3AppBarAutoLeadingButton, Md3AppBarAutoLeadingKind, Md3AppBarLeading,
    Md3AppBarLeadingContext, Md3AppBarSlots, Md3AppBarVariant, Md3NavigationDrawer,
    Md3NavigationState, Md3Scaffold, Md3ScaffoldNoFabSlot, Md3ScaffoldState,
};
use bevy_ui_material::core::events::{Activate, DismissReason};

fn node(app: &App, entity: Entity) -> Node {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("node")
        .clone()
}

/// Spawns a bar under a plain host node (the future context carrier) and
/// returns `(host, bar)`; the customization closure reshapes the builder.
fn spawn_bar_under_host(
    app: &mut App,
    customize: impl FnOnce(Md3AppBar<()>) -> Md3AppBar<()>,
) -> (Entity, Entity) {
    let theme = current_theme(app);
    let host = app.world_mut().spawn(Node::default()).id();
    let mut bar = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        commands.entity(host).with_children(|parent| {
            bar = customize(Md3AppBar::new("Title")).spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    (host, bar)
}

/// A lightweight drawer stand-in: a node carrying navigation state whose
/// `drawer_open` flag the implied drawer button must set.
fn spawn_drawer_state(app: &mut App) -> Entity {
    app.world_mut()
        .spawn((Node::default(), Md3NavigationState::new(0)))
        .id()
}

fn settle_frames(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn auto_buttons(app: &App, bar: Entity) -> Vec<(Entity, Md3AppBarAutoLeadingButton)> {
    subtree(app, bar)
        .into_iter()
        .filter_map(|entity| {
            app.world()
                .entity(entity)
                .get::<Md3AppBarAutoLeadingButton>()
                .map(|button| (entity, *button))
        })
        .collect()
}

fn activate(app: &mut App, button: Entity) {
    app.world_mut().trigger(Activate { entity: button });
    app.update();
}

fn leading(app: &App, bar: Entity) -> Md3AppBarLeading {
    *app.world()
        .entity(bar)
        .get::<Md3AppBarLeading>()
        .expect("leading bookkeeping stamped at spawn")
}

#[test]
fn drawer_context_implies_drawer_button_and_activation_opens_the_drawer() {
    // Flutter `app_bar.dart:1009-1011`: a scaffold with a drawer implies
    // a `DrawerButton` in the 56 dp leading slot (`leadingWidth`).
    let mut app = test_app();
    let drawer = spawn_drawer_state(&mut app);
    let (host, bar) = spawn_bar_under_host(&mut app, |builder| builder);
    settle_frames(&mut app, 2);
    assert!(
        auto_buttons(&app, bar).is_empty(),
        "no context yet: nothing implied"
    );

    // The context arrives after spawn; the deferred sync picks it up.
    app.world_mut()
        .entity_mut(host)
        .insert(Md3AppBarLeadingContext::new().with_drawer(drawer));
    settle_frames(&mut app, 3);

    let buttons = auto_buttons(&app, bar);
    assert_eq!(buttons.len(), 1, "exactly one implied button");
    let (button, marker) = buttons[0];
    assert_eq!(marker.kind, Md3AppBarAutoLeadingKind::Drawer);
    assert_eq!(marker.drawer, Some(drawer));
    assert_eq!(marker.bar, bar);

    let bookkeeping = leading(&app, bar);
    assert!(bookkeeping.leading_taken, "implication recorded");
    let slot = bookkeeping.slot.expect("slot created by the sync");
    assert_eq!(node(&app, slot).width, Val::Px(56.0), "56 dp leading slot");
    assert_eq!(
        app.world()
            .entity(button)
            .get::<ChildOf>()
            .expect("button parent")
            .parent(),
        slot,
        "button lives in the leading slot"
    );
    let row_children = children_of(&app, bookkeeping.row);
    assert_eq!(
        row_children.first(),
        Some(&slot),
        "slot leads the toolbar row"
    );

    activate(&mut app, button);
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open,
        "activation sets drawer_open on the context drawer"
    );
}

#[test]
fn no_context_keeps_the_spawn_tree_unchanged() {
    // Without a host context the bar must look exactly as spawned: no
    // leading slot node is created and the title body is the row's only
    // child (the deferred sync only acts on a stamped context).
    let mut app = test_app();
    let (_host, bar) = spawn_bar_under_host(&mut app, |builder| builder);
    settle_frames(&mut app, 3);

    assert!(auto_buttons(&app, bar).is_empty());
    let bookkeeping = leading(&app, bar);
    assert!(
        bookkeeping.automatically_imply_leading,
        "Flutter default true"
    );
    assert!(!bookkeeping.leading_taken);
    assert_eq!(bookkeeping.slot, None, "no slot without implication");
    assert_eq!(
        children_of(&app, bookkeeping.row).len(),
        1,
        "row holds only the title body, unchanged from spawn"
    );
}

#[test]
fn manual_leading_suppresses_implication() {
    // Flutter `app_bar.dart:1008`: implication only runs when `leading`
    // is null; an explicit leading widget keeps the slot.
    let mut app = test_app();
    let drawer = spawn_drawer_state(&mut app);
    let manual = app.world_mut().spawn(Node::default()).id();
    let (host, bar) = spawn_bar_under_host(&mut app, |builder| builder.leading(manual));
    app.world_mut()
        .entity_mut(host)
        .insert(Md3AppBarLeadingContext::new().with_drawer(drawer));
    settle_frames(&mut app, 3);

    assert!(auto_buttons(&app, bar).is_empty(), "no auto button");
    let bookkeeping = leading(&app, bar);
    assert!(
        bookkeeping.leading_taken,
        "manual leading occupies the slot"
    );
    let slot = bookkeeping.slot.expect("spawn-time slot");
    assert_eq!(node(&app, slot).width, Val::Px(56.0));
    assert_eq!(
        app.world()
            .entity(manual)
            .get::<ChildOf>()
            .expect("manual leading parent")
            .parent(),
        slot,
        "the manual leading still fills the slot"
    );
}

#[test]
fn automatically_imply_leading_false_suppresses_implication() {
    // Flutter `AppBar.automatically_imply_leading = false` leaves the
    // leading space to the title even with a drawer present
    // (`app_bar.dart:294-301`).
    let mut app = test_app();
    let drawer = spawn_drawer_state(&mut app);
    let (host, bar) = spawn_bar_under_host(&mut app, |builder| {
        builder.automatically_imply_leading(false)
    });
    app.world_mut()
        .entity_mut(host)
        .insert(Md3AppBarLeadingContext::new().with_drawer(drawer));
    settle_frames(&mut app, 3);

    assert!(auto_buttons(&app, bar).is_empty());
    let bookkeeping = leading(&app, bar);
    assert!(!bookkeeping.automatically_imply_leading);
    assert!(!bookkeeping.leading_taken);
    assert_eq!(bookkeeping.slot, None);
}

#[test]
fn dismissible_route_without_drawer_implies_a_back_button() {
    // Flutter `app_bar.dart:1012-1013`: no drawer + a route that implies
    // dismissal => `BackButton`, which pops via `Navigator.maybePop`;
    // here that contract is `Md3Dismissed` with `DismissReason::Back`.
    let mut app = test_app();
    let (host, bar) = spawn_bar_under_host(&mut app, |builder| builder);
    let dismissed = observe_dismissed(&mut app, bar);
    app.world_mut()
        .entity_mut(host)
        .insert(Md3AppBarLeadingContext::new().can_dismiss(true));
    settle_frames(&mut app, 3);

    let buttons = auto_buttons(&app, bar);
    assert_eq!(buttons.len(), 1);
    let (button, marker) = buttons[0];
    assert_eq!(marker.kind, Md3AppBarAutoLeadingKind::Back);
    assert_eq!(marker.drawer, None);

    activate(&mut app, button);
    assert_eq!(
        *dismissed.lock().expect("dismissal log"),
        vec![DismissReason::Back],
        "back activation dismisses the bar as Back"
    );
}

#[test]
fn fullscreen_dialog_route_implies_a_close_button() {
    // Flutter `app_bar.dart:922,1013`: a fullscreen-dialog route implies
    // a `CloseButton` instead of a `BackButton`.
    let mut app = test_app();
    let (host, bar) = spawn_bar_under_host(&mut app, |builder| builder);
    let dismissed = observe_dismissed(&mut app, bar);
    app.world_mut().entity_mut(host).insert(
        Md3AppBarLeadingContext::new()
            .can_dismiss(true)
            .fullscreen_dialog(true),
    );
    settle_frames(&mut app, 3);

    let buttons = auto_buttons(&app, bar);
    assert_eq!(buttons.len(), 1);
    let (button, marker) = buttons[0];
    assert_eq!(marker.kind, Md3AppBarAutoLeadingKind::Close);

    activate(&mut app, button);
    assert_eq!(
        *dismissed.lock().expect("dismissal log"),
        vec![DismissReason::Action],
        "close activation dismisses the bar as an action"
    );
}

#[test]
fn drawer_wins_over_dismissal_and_the_button_is_idempotent() {
    // Flutter priority (`app_bar.dart:1009-1014`): drawer before back.
    // The implication is recorded once (`leading_taken`): repeated
    // frames spawn no duplicates, and removing the context afterwards
    // removes nothing (no flicker).
    let mut app = test_app();
    let drawer = spawn_drawer_state(&mut app);
    let (host, bar) = spawn_bar_under_host(&mut app, |builder| builder);
    app.world_mut().entity_mut(host).insert(
        Md3AppBarLeadingContext::new()
            .with_drawer(drawer)
            .can_dismiss(true),
    );
    settle_frames(&mut app, 4);

    let buttons = auto_buttons(&app, bar);
    assert_eq!(buttons.len(), 1, "one button despite many sync frames");
    let (button, marker) = buttons[0];
    assert_eq!(marker.kind, Md3AppBarAutoLeadingKind::Drawer);

    app.world_mut()
        .entity_mut(host)
        .remove::<Md3AppBarLeadingContext>();
    settle_frames(&mut app, 3);
    let after = auto_buttons(&app, bar);
    assert_eq!(after.len(), 1, "context removal removes nothing");
    assert_eq!(after[0].0, button, "the same button entity survives");
}

#[test]
fn leading_width_sizes_the_implied_slot() {
    // Flutter constrains the implied leading to `leadingWidth`
    // (`app_bar.dart:1011` DrawerButton inside the 56 dp default slot;
    // an explicit width wins).
    let mut app = test_app();
    let drawer = spawn_drawer_state(&mut app);
    let (host, bar) = spawn_bar_under_host(&mut app, |builder| builder.leading_width_dp(72.0));
    app.world_mut()
        .entity_mut(host)
        .insert(Md3AppBarLeadingContext::new().with_drawer(drawer));
    settle_frames(&mut app, 3);

    let bookkeeping = leading(&app, bar);
    assert_eq!(auto_buttons(&app, bar).len(), 1);
    let slot = bookkeeping.slot.expect("slot exists");
    assert_eq!(node(&app, slot).width, Val::Px(72.0));
}

#[test]
fn centered_bar_tracks_the_implied_leading_slot() {
    // The WP-5 centre sync measures the leading slot through
    // `Md3AppBarSlots`; the auto-leading sync records the slot it
    // creates there so the estimated centre shift stays honest.
    let mut app = test_app();
    let drawer = spawn_drawer_state(&mut app);
    let (host, bar) = spawn_bar_under_host(&mut app, |builder| {
        builder.variant(Md3AppBarVariant::CenterAligned)
    });
    app.world_mut()
        .entity_mut(host)
        .insert(Md3AppBarLeadingContext::new().with_drawer(drawer));
    settle_frames(&mut app, 3);

    assert_eq!(auto_buttons(&app, bar).len(), 1);
    let bookkeeping = leading(&app, bar);
    let slots = app
        .world()
        .entity(bar)
        .get::<Md3AppBarSlots>()
        .expect("centre slots");
    assert_eq!(slots.leading, bookkeeping.slot);
    assert_eq!(slots.estimated_leading_dp, 56.0);
}

#[test]
fn scaffold_drawer_host_context_implies_a_working_drawer_button() {
    // The Flutter-shaped host story: the scaffold's drawer lives in
    // `drawer_host_entity`, and stamping the context on the scaffold
    // root implies the button in the app-bar slot below it.
    let mut app = test_app();
    let theme = current_theme(&app);
    let parent = app.world_mut().spawn(Node::default()).id();
    let mut scaffold = Entity::PLACEHOLDER;
    let mut bar = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        commands.entity(parent).with_children(|children| {
            scaffold = Md3Scaffold::new().spawn(
                children,
                &theme,
                |app_bar| {
                    bar = Md3AppBar::new("Title").spawn(app_bar, &theme);
                },
                |_| {},
                |_| {},
                None::<Md3ScaffoldNoFabSlot>,
            );
        });
    }
    app.world_mut().flush();
    settle_frames(&mut app, 1);

    let drawer_host = app
        .world()
        .entity(scaffold)
        .get::<Md3ScaffoldState>()
        .expect("scaffold state")
        .drawer_host_entity;
    let mut drawer = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        commands.entity(drawer_host).with_children(|children| {
            drawer = Md3NavigationDrawer::new(destinations(3)).spawn(children, &theme);
        });
    }
    app.world_mut().flush();
    app.world_mut()
        .entity_mut(scaffold)
        .insert(Md3AppBarLeadingContext::new().with_drawer(drawer));
    settle_frames(&mut app, 3);

    let buttons = auto_buttons(&app, bar);
    assert_eq!(buttons.len(), 1, "scaffold context implies the button");
    let (button, marker) = buttons[0];
    assert_eq!(marker.kind, Md3AppBarAutoLeadingKind::Drawer);
    assert_eq!(marker.drawer, Some(drawer));

    activate(&mut app, button);
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer navigation state")
            .drawer_open,
        "activation opens the drawer spawned in the scaffold host"
    );
}
