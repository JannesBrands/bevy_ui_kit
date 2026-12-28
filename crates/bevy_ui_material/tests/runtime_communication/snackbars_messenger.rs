use super::common::{assert_close, pump, test_app_with_raised_clamp};
use super::snackbars::action_button;
use super::{EPS, click_pointer, observe_dismissed, push};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::Node;

use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::communication::{
    DismissReason, Md3Snackbar, Md3SnackbarEntry, Md3SnackbarQueue,
    SNACKBAR_TRANSITION_DURATION_SECS,
};
use bevy_ui_material::components::navigation::{
    Md3Scaffold, Md3ScaffoldMessenger, Md3ScaffoldNoFabSlot, Md3ScaffoldState,
};

// ---------------------------------------------------------------------------
// Scaffold messenger (WP-2): queue delivery to a registered scaffold host
// ---------------------------------------------------------------------------

/// Spawns a bare scaffold (empty slots) and returns its runtime state.
fn spawn_scaffold(app: &mut App) -> Md3ScaffoldState {
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut root = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        commands.entity(parent).with_children(|parent| {
            root = Md3Scaffold::new().spawn(
                parent,
                &theme,
                |_| {},
                |_| {},
                |_| {},
                None::<Md3ScaffoldNoFabSlot>,
            );
        });
    }
    app.world_mut().flush();
    app.world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone()
}

/// Returns the messenger resource clone.
fn messenger_of(app: &App) -> Md3ScaffoldMessenger {
    app.world().resource::<Md3ScaffoldMessenger>().clone()
}

/// Pumps enough frames for a closing snackbar to begin its exit, finish
/// the 250 ms transition, despawn, and hand over to the next entry.
fn pump_through_exit(app: &mut App) {
    pump(app, 0.0);
    pump(app, SNACKBAR_TRANSITION_DURATION_SECS + 0.05);
    pump(app, 0.0);
}

/// Flutter's `ScaffoldMessengerState.showSnackBar` queues snackbars FIFO
/// and presents one at a time in the scaffold (`scaffold.dart:314-384`);
/// the timer of the visible entry runs (`scaffold.dart:407-411`) while
/// queued entries keep their full duration.
#[test]
fn messenger_delivers_fifo_and_expires_the_visible_entry() {
    let mut app = test_app_with_raised_clamp();
    let state = spawn_scaffold(&mut app);
    let first_listener = app.world_mut().spawn(Node::default()).id();
    let second_listener = app.world_mut().spawn(Node::default()).id();
    let first_dismissed = observe_dismissed(&mut app, first_listener);
    let second_dismissed = observe_dismissed(&mut app, second_listener);

    let first_id = {
        let mut messenger = app.world_mut().resource_mut::<Md3ScaffoldMessenger>();
        messenger.show(
            Md3Snackbar::new("First")
                .with_duration(0.5)
                .for_entity(first_listener),
        )
    };
    let second_id = {
        let mut messenger = app.world_mut().resource_mut::<Md3ScaffoldMessenger>();
        messenger.show(
            Md3Snackbar::new("Second")
                .with_duration(5.0)
                .for_entity(second_listener),
        )
    };
    assert_eq!(messenger_of(&app).queued_len(), 2);

    // The sync spawns the queue front into the scaffold's snackbar host,
    // carrying the messenger-assigned id.
    pump(&mut app, 0.0);
    let first_surface = messenger_of(&app).active_surface().expect("hosted surface");
    assert_eq!(messenger_of(&app).active_id(), Some(first_id));
    // The surface sits in its clip wrapper, which the host slot owns.
    let clip_wrapper = app
        .world()
        .get::<ChildOf>(first_surface)
        .expect("surface parent")
        .parent();
    assert_eq!(
        app.world()
            .get::<ChildOf>(clip_wrapper)
            .map(ChildOf::parent),
        Some(state.snackbar_host_entity),
        "the surface is hosted by the scaffold snackbar slot"
    );
    let entry = app
        .world()
        .entity(first_surface)
        .get::<Md3SnackbarEntry>()
        .expect("surface entry")
        .clone();
    assert_eq!(entry.id, first_id);
    assert_eq!(entry.message, "First");

    // Timer expiry on the visible entry: exit, dismissal event, then the
    // next entry spawns with its full duration untouched. The first
    // 0.5 s pump only completes the 250 ms entrance (Flutter creates the
    // dismissal timer on animation completion, `scaffold.dart:407-412`);
    // the second pump runs the 0.5 s timer itself.
    pump(&mut app, 0.5);
    pump(&mut app, 0.5);
    pump_through_exit(&mut app);
    assert_eq!(
        *first_dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Programmatic]
    );
    assert!(
        app.world().get::<Md3SnackbarEntry>(first_surface).is_none(),
        "the expired surface is despawned"
    );
    assert_eq!(messenger_of(&app).active_id(), Some(second_id));
    let current = messenger_of(&app)
        .queue()
        .current()
        .expect("second entry is the front")
        .clone();
    assert_eq!(current.message, "Second");
    assert_close(
        current.remaining_secs().expect("timed"),
        5.0,
        EPS,
        "the queued entry did not consume time while waiting",
    );
    assert!(second_dismissed.lock().expect("dismiss log").is_empty());
}

/// `hideCurrentSnackBar` runs the normal exit (`scaffold.dart:441-459`),
/// `removeCurrentSnackBar` despawns immediately (`scaffold.dart:419-436`),
/// and `clearSnackBars` drops the waiting entries while the current one
/// hides (`scaffold.dart:461-472`).
#[test]
fn messenger_hide_remove_and_clear_follow_flutter() {
    let mut app = test_app_with_raised_clamp();
    let _state = spawn_scaffold(&mut app);
    let listener_a = app.world_mut().spawn(Node::default()).id();
    let listener_b = app.world_mut().spawn(Node::default()).id();
    let listener_c = app.world_mut().spawn(Node::default()).id();
    let listener_d = app.world_mut().spawn(Node::default()).id();
    let dismissed_a = observe_dismissed(&mut app, listener_a);
    let dismissed_b = observe_dismissed(&mut app, listener_b);
    let dismissed_c = observe_dismissed(&mut app, listener_c);
    let dismissed_d = observe_dismissed(&mut app, listener_d);

    let mut messenger = app.world_mut().resource_mut::<Md3ScaffoldMessenger>();
    let id_a = messenger.show(Md3Snackbar::new("A").persistent().for_entity(listener_a));
    let id_b = messenger.show(Md3Snackbar::new("B").persistent().for_entity(listener_b));
    let id_c = messenger.show(Md3Snackbar::new("C").persistent().for_entity(listener_c));
    assert_eq!(messenger.queued_len(), 3);
    pump(&mut app, 0.0);
    assert_eq!(messenger_of(&app).active_id(), Some(id_a));

    // Hide: the exit runs first, then the dismissal lands.
    assert!(
        app.world_mut()
            .resource_mut::<Md3ScaffoldMessenger>()
            .hide_current()
    );
    pump_through_exit(&mut app);
    assert_eq!(
        *dismissed_a.lock().expect("dismiss log"),
        vec![DismissReason::Programmatic]
    );
    assert_eq!(messenger_of(&app).active_id(), Some(id_b));

    // Remove: immediate despawn on the next sync, no exit wait.
    let surface_b = messenger_of(&app).active_surface().expect("hosted B");
    assert!(
        app.world_mut()
            .resource_mut::<Md3ScaffoldMessenger>()
            .remove_current()
    );
    pump(&mut app, 0.0);
    assert!(
        app.world().get::<Md3SnackbarEntry>(surface_b).is_none(),
        "removeCurrentSnackBar despawns without running the exit"
    );
    assert_eq!(
        *dismissed_b.lock().expect("dismiss log"),
        vec![DismissReason::Programmatic]
    );
    assert_eq!(messenger_of(&app).active_id(), Some(id_c));

    // Clear: the waiting D is dropped with a dismissal, C hides normally.
    {
        let mut messenger = app.world_mut().resource_mut::<Md3ScaffoldMessenger>();
        let _id_d = messenger.show(Md3Snackbar::new("D").persistent().for_entity(listener_d));
    }
    app.world_mut()
        .resource_mut::<Md3ScaffoldMessenger>()
        .clear();
    pump(&mut app, 0.0);
    assert_eq!(
        *dismissed_d.lock().expect("dismiss log"),
        vec![DismissReason::Programmatic],
        "cleared waiting entries report their dismissal"
    );
    pump_through_exit(&mut app);
    assert_eq!(
        *dismissed_c.lock().expect("dismiss log"),
        vec![DismissReason::Programmatic]
    );
    assert!(messenger_of(&app).is_empty());
    assert_eq!(messenger_of(&app).active_id(), None);
}

/// A messenger-hosted snackbar's action still closes the bar through the
/// stock button path: the observer removes the messenger queue entry and
/// reports `DismissReason::Action`, and the sync despawns the surface.
#[test]
fn messenger_action_dismisses_the_hosted_snackbar() {
    let mut app = test_app_with_raised_clamp();
    let _state = spawn_scaffold(&mut app);
    let listener = app.world_mut().spawn(Node::default()).id();
    let dismissed = observe_dismissed(&mut app, listener);

    {
        let mut messenger = app.world_mut().resource_mut::<Md3ScaffoldMessenger>();
        let _shown_id = messenger.show(
            Md3Snackbar::new("Saved")
                .with_action("Undo")
                .for_entity(listener),
        );
    }
    pump(&mut app, 0.0);
    let surface = messenger_of(&app).active_surface().expect("hosted surface");
    let button = action_button(&mut app, surface);
    click_pointer(&mut app, button);
    pump(&mut app, 0.0);

    assert!(
        messenger_of(&app).is_empty(),
        "the hosted entry left the queue"
    );
    assert_eq!(
        *dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Action]
    );
    assert!(
        app.world().get::<Md3SnackbarEntry>(surface).is_none(),
        "the hosted surface is despawned after its action"
    );
}

/// Entries pushed directly onto the shared legacy queue resource are also
/// delivered when a scaffold host is registered, and leave the host when
/// they leave the queue.
#[test]
fn messenger_delivers_legacy_queue_entries_to_the_host() {
    let mut app = test_app_with_raised_clamp();
    let state = spawn_scaffold(&mut app);
    let id = push(&mut app, Md3Snackbar::new("Legacy").persistent());

    pump(&mut app, 0.0);
    let surface = messenger_of(&app).active_surface().expect("hosted surface");
    assert_eq!(messenger_of(&app).active_id(), Some(id));
    let clip_wrapper = app
        .world()
        .get::<ChildOf>(surface)
        .expect("surface parent")
        .parent();
    assert_eq!(
        app.world()
            .get::<ChildOf>(clip_wrapper)
            .map(ChildOf::parent),
        Some(state.snackbar_host_entity)
    );

    let removed = app
        .world_mut()
        .resource_mut::<Md3SnackbarQueue>()
        .dismiss_current();
    assert_eq!(removed.expect("legacy entry").id, id);
    pump(&mut app, 0.0);
    assert_eq!(messenger_of(&app).active_id(), None);
    assert!(app.world().get::<Md3SnackbarEntry>(surface).is_none());
}
