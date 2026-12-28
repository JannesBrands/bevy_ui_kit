use super::common::{assert_close, pump, px, spawn_widget, test_app_with_raised_clamp};

use super::{EPS, click_pointer, observe_activate, observe_dismissed, push};

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::app::App;
use bevy::color::Color;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;

use bevy::prelude::{BackgroundColor, Node, Val, Vec2};

use bevy::ui::{ComputedNode, Overflow, UiRect, UiTransform};

use bevy::ui_widgets::Button as UiWidgetButton;
use bevy_ui_foundation::UiOpacity;

use bevy_ui_material::components::communication::{
    DismissReason, Md3Snackbar, Md3SnackbarActionButton, Md3SnackbarBehavior,
    Md3SnackbarCloseButton, Md3SnackbarEntry, Md3SnackbarQueue, Md3SnackbarShown,
    Md3SnackbarTransition, SNACKBAR_TRANSITION_DURATION_SECS,
};

use bevy_ui_material::{Md3Theme, ThemeBackgroundColor};

/// Returns the single action button below `snackbar`.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the sibling snackbars_messenger module; pub would exceed the test-module ceiling"
)]
pub(super) fn action_button(app: &mut App, snackbar: Entity) -> Entity {
    let _ = snackbar;
    let world = app.world_mut();
    // The button sits in the trailing-controls row inside the clip-content
    // wrapper below the surface.
    let mut query = world.query_filtered::<Entity, With<Md3SnackbarActionButton>>();
    query.iter(world).next().expect("snackbar action button")
}

#[test]
fn snackbar_queue_expires_after_display_duration() {
    let mut app = test_app_with_raised_clamp();
    let listener = app.world_mut().spawn(Node::default()).id();
    let dismissed = observe_dismissed(&mut app, listener);

    // M3 snackbars dismiss automatically after a short display duration;
    // Flutter's default is 4000 ms (`snack_bar.dart:29`), the crate exposes the
    // same default through `DEFAULT_SNACKBAR_DURATION_SECS`.
    let id = push(
        &mut app,
        Md3Snackbar::new("Saved")
            .with_duration(1.0)
            .for_entity(listener),
    );

    pump(&mut app, 0.5);
    {
        let queue = app.world().resource::<Md3SnackbarQueue>();
        assert_eq!(queue.len(), 1);
        let current = queue.current().expect("snackbar is visible");
        assert_eq!(current.id, id);
        assert_close(
            current.remaining_secs().expect("timed"),
            0.5,
            EPS,
            "remaining",
        );
        assert!(dismissed.lock().expect("dismiss log").is_empty());
    }

    // The queue timer is driven by the ECS system in `mod.rs:71-85`.
    pump(&mut app, 0.5);
    assert!(app.world().resource::<Md3SnackbarQueue>().is_empty());
    assert_eq!(
        *dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Programmatic]
    );
}

#[test]
fn snackbar_queue_is_fifo_and_times_only_the_visible_entry() {
    let mut app = test_app_with_raised_clamp();
    let first_entity = app.world_mut().spawn(Node::default()).id();
    let second_entity = app.world_mut().spawn(Node::default()).id();
    let first_dismissed = observe_dismissed(&mut app, first_entity);
    let second_dismissed = observe_dismissed(&mut app, second_entity);

    // M3 snackbar guidance: one snackbar is visible at a time; additional
    // snackbars wait in a FIFO queue.
    let first_id = push(
        &mut app,
        Md3Snackbar::new("First")
            .with_duration(1.0)
            .for_entity(first_entity),
    );
    let second_id = push(
        &mut app,
        Md3Snackbar::new("Second")
            .with_duration(5.0)
            .for_entity(second_entity),
    );

    pump(&mut app, 0.5);
    {
        let queue = app.world().resource::<Md3SnackbarQueue>();
        assert_eq!(queue.len(), 2);
        assert_eq!(queue.current().expect("front").id, first_id);
        assert!(queue.contains(second_id));
    }

    pump(&mut app, 0.5);
    {
        let queue = app.world().resource::<Md3SnackbarQueue>();
        assert_eq!(queue.len(), 1);
        let current = queue.current().expect("second snackbar advanced");
        assert_eq!(current.id, second_id);
        assert_eq!(current.message, "Second");
        // The queued entry did not consume time while the first was visible.
        assert_close(
            current.remaining_secs().expect("timed"),
            5.0,
            EPS,
            "queued entry keeps its full duration",
        );
    }
    assert_eq!(
        *first_dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Programmatic]
    );
    assert!(second_dismissed.lock().expect("dismiss log").is_empty());

    // The second entry expires on its own schedule.
    pump(&mut app, 2.0);
    assert_close(
        app.world()
            .resource::<Md3SnackbarQueue>()
            .current()
            .expect("still visible")
            .remaining_secs()
            .expect("timed"),
        3.0,
        EPS,
        "remaining after 2 s",
    );
    assert!(second_dismissed.lock().expect("dismiss log").is_empty());

    pump(&mut app, 3.0);
    assert!(app.world().resource::<Md3SnackbarQueue>().is_empty());
    assert_eq!(
        *second_dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Programmatic]
    );
}

#[test]
fn snackbar_action_dismisses_the_queued_entry() {
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .with_action("Undo")
            .spawn(commands, parent, theme)
    });

    // Flutter makes a snackbar with an action persistent by default
    // (`snack_bar.dart:303`: `persist = persist ?? action != null`); the
    // builder resolves the same default in `into_entry`, independently
    // of the retained duration.
    let entry = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarEntry>()
        .expect("snackbar entry")
        .clone();
    assert_eq!(entry.message, "Saved");
    assert_eq!(entry.action(), Some("Undo"));
    assert!(entry.is_persistent());
    assert_eq!(entry.remaining_secs(), None);
    assert!(entry.is_dismissible());

    let button = action_button(&mut app, snackbar);
    let activations = observe_activate(&mut app, button);
    let listener = app.world_mut().spawn(Node::default()).id();
    let dismissed = observe_dismissed(&mut app, listener);
    let id = push(
        &mut app,
        Md3Snackbar::new("Saved")
            .with_action("Undo")
            .for_entity(listener),
    );

    click_pointer(&mut app, button);
    assert_eq!(
        activations.load(Ordering::SeqCst),
        1,
        "the action still uses the stock button activation path"
    );

    // M3 closes the snackbar after its action runs. The observer attached in
    // `Md3Snackbar::spawn` removes the matching queue entry and reports the
    // close with `DismissReason::Action` (`feedback.rs`).
    let queue = app.world().resource::<Md3SnackbarQueue>();
    assert!(!queue.contains(id));
    assert!(queue.is_empty());
    assert_eq!(
        *dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Action]
    );
}

#[test]
fn snackbar_dismiss_removes_entries_from_any_position() {
    let mut app = test_app_with_raised_clamp();
    let first = push(&mut app, Md3Snackbar::new("A").persistent());
    let second = push(&mut app, Md3Snackbar::new("B").persistent());
    let third = push(&mut app, Md3Snackbar::new("C").persistent());

    {
        let queue = app.world().resource::<Md3SnackbarQueue>();
        assert_eq!(queue.len(), 3);
        assert_eq!(queue.current().expect("front").id, first);
        assert_eq!(queue.next_id(), 3);
    }

    // `dismiss` removes by id from anywhere in the queue (`feedback.rs:374-379`).
    let removed = app
        .world_mut()
        .resource_mut::<Md3SnackbarQueue>()
        .dismiss(second)
        .expect("middle entry removed");
    assert_eq!(removed.message, "B");
    {
        let queue = app.world().resource::<Md3SnackbarQueue>();
        assert!(!queue.contains(second));
        assert!(queue.contains(first));
        assert!(queue.contains(third));
        assert_eq!(queue.current().expect("front").id, first);
    }

    // Removing an unknown id is a no-op.
    assert!(
        app.world_mut()
            .resource_mut::<Md3SnackbarQueue>()
            .dismiss(999)
            .is_none()
    );

    let front = app
        .world_mut()
        .resource_mut::<Md3SnackbarQueue>()
        .dismiss_current()
        .expect("front removed");
    assert_eq!(front.id, first);

    app.world_mut().resource_mut::<Md3SnackbarQueue>().clear();
    assert!(app.world().resource::<Md3SnackbarQueue>().is_empty());
    assert!(
        app.world()
            .resource::<Md3SnackbarQueue>()
            .current()
            .is_none()
    );
}

#[test]
fn snackbar_reduced_motion_keeps_the_timeout() {
    let mut app = test_app_with_raised_clamp();
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    let listener = app.world_mut().spawn(Node::default()).id();
    let dismissed = observe_dismissed(&mut app, listener);

    push(
        &mut app,
        Md3Snackbar::new("Saved")
            .with_duration(1.0)
            .for_entity(listener),
    );

    // The entrance transition snaps to its end state under reduced motion, but
    // it must not freeze the auto-dismiss timeout: the entry still leaves after
    // its display duration (`advance_snackbar_queue_system`).
    pump(&mut app, 0.5);
    assert_eq!(app.world().resource::<Md3SnackbarQueue>().len(), 1);
    pump(&mut app, 0.5);
    assert!(app.world().resource::<Md3SnackbarQueue>().is_empty());
    assert_eq!(
        *dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Programmatic]
    );
}

// ---------------------------------------------------------------------------
// Tooltip (state machine plus the ECS picking driver)
// ---------------------------------------------------------------------------

/// Returns the first entity that carries `Md3SnackbarCloseButton`.
fn snackbar_close_button(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Md3SnackbarCloseButton)>();
    query
        .iter(world)
        .map(|(entity, _)| entity)
        .next()
        .expect("snackbar close button")
}

/// Shared setup for the fixed-snackbar phase tests below: a spawned fixed
/// snackbar in an app, plus cheap tick sequences that rebuild the exact
/// pre-state each later phase used to inherit from the preceding phase.
struct SnackbarRig {
    app: App,
    snackbar: Entity,
}

impl SnackbarRig {
    fn spawn() -> Self {
        // The rig exercises the M3 *floating* mapping (easeInOutQuart height
        // + fade-in interval); fixed-bar behaviour has its own tests below.
        let mut app = test_app_with_raised_clamp();
        let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
            Md3Snackbar::new("Saved")
                .floating()
                .spawn(commands, parent, theme)
        });
        Self { app, snackbar }
    }

    /// Entrance midpoint (`enter == 0.5`): 20 % then 30 % of the transition.
    fn advance_to_midpoint(&mut self) {
        pump(&mut self.app, SNACKBAR_TRANSITION_DURATION_SECS * 0.2);
        pump(&mut self.app, SNACKBAR_TRANSITION_DURATION_SECS * 0.3);
    }

    /// Midpoint with the fake 48 dp content layout seeded and one
    /// zero-delta frame run, exactly as the midpoint clipping checks did
    /// before the entrance completed.
    fn advance_to_seeded_midpoint(&mut self) {
        self.advance_to_midpoint();
        let content = self
            .app
            .world()
            .entity(self.snackbar)
            .get::<Children>()
            .expect("snackbar children")[0];
        self.app
            .world_mut()
            .entity_mut(content)
            .insert(ComputedNode {
                size: Vec2::new(400.0, 48.0),
                ..ComputedNode::default()
            });
        pump(&mut self.app, 0.0);
    }
}

#[test]
fn snackbar_fixed_defaults_match_flutter() {
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved").spawn(commands, parent, theme)
    });
    // Flutter's `SnackBar` defaults: `SnackBarBehavior.fixed`, no close icon,
    // `24 dp` start/end padding and a `14 dp` vertical inset on the message
    // content (`snack_bar.dart:688-694,771-774`); the bar itself pads 0 dp
    // vertically so a trailing 40 dp control stays inside the 48 dp bar.
    let entry = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarEntry>()
        .expect("snackbar entry")
        .clone();
    assert_eq!(entry.behavior, Md3SnackbarBehavior::Fixed);
    assert!(!entry.is_floating());
    assert!(!entry.has_close_icon());
    assert_eq!(entry.width_dp, None);

    let node = app
        .world()
        .entity(snackbar)
        .get::<Node>()
        .expect("snackbar node")
        .clone();
    // The horizontal padding now lives on the clip-content row inside the
    // surface (the surface itself is the height-clip container).
    let content_node = app
        .world()
        .entity(
            app.world()
                .entity(snackbar)
                .get::<Children>()
                .expect("snackbar children")[0],
        )
        .get::<Node>()
        .expect("snackbar content node")
        .clone();
    assert_close(
        px(content_node.padding.left),
        24.0,
        EPS,
        "fixed start padding",
    );
    assert_close(
        px(content_node.padding.right),
        24.0,
        EPS,
        "fixed end padding",
    );
    assert_close(
        px(content_node.padding.top),
        0.0,
        EPS,
        "bar vertical padding",
    );
    assert_close(
        px(content_node.padding.bottom),
        0.0,
        EPS,
        "bar vertical padding",
    );
    assert_eq!(
        node.margin,
        UiRect::all(Val::Px(0.0)),
        "a fixed snackbar has no inset"
    );
    // F22: fixed bars are square in Flutter (`shape: null`); only floating
    // bars get the M3 4 dp radius (`snack_bar.dart:797-798`).
    assert_eq!(
        node.border_radius.top_left.x,
        Val::Px(0.0),
        "fixed snackbar corner radius is square"
    );
}

#[test]
fn snackbar_entrance_starts_closed_and_stays_transparent_before_fade_in() {
    let SnackbarRig { mut app, snackbar } = SnackbarRig::spawn();
    // `_snackBarTransitionDuration` is 250 ms (`snack_bar.dart:28`). The M3
    // mapping (`snack_bar.dart:31,34-35,585-589`) is height =
    // `easeInOutQuart(enter)` with a `Threshold(0.0)` reverse, fade-in
    // `Interval(0.4, 0.6, easeInCirc)`, and fade-out
    // `Interval(0.72, 1.0, fastOutSlowIn)` — not the old linear opacity ramp.
    let transition = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarTransition>()
        .copied()
        .expect("snackbar transition");
    assert_close(transition.enter, 0.0, EPS, "starts closed");
    assert_close(transition.opacity(), 0.0, EPS, "starts transparent");
    assert_close(
        transition.height_factor(),
        0.0,
        EPS,
        "starts at zero height",
    );
    assert_close(
        app.world()
            .entity(snackbar)
            .get::<UiOpacity>()
            .expect("opacity")
            .0,
        0.0,
        EPS,
        "spawned surface is transparent",
    );

    // Before 40 % of the entrance the fade-in interval has not started, even
    // though the height curve is already growing (easeInOutQuart(0.2) ~ 0.031).
    pump(&mut app, SNACKBAR_TRANSITION_DURATION_SECS * 0.2);
    let transition = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarTransition>()
        .copied()
        .expect("snackbar transition");
    assert_close(transition.enter, 0.2, EPS, "20 % of the 250 ms transition");
    assert_close(
        transition.height_factor(),
        0.0305,
        0.005,
        "easeInOutQuart(0.2) height",
    );
    assert_close(
        transition.opacity(),
        0.0,
        EPS,
        "transparent before the 40 % fade-in",
    );
    assert_close(
        app.world()
            .entity(snackbar)
            .get::<UiOpacity>()
            .expect("opacity")
            .0,
        0.0,
        EPS,
        "painted surface stays transparent before 40 %",
    );
}

#[test]
fn snackbar_entrance_midpoint_height_fade_and_clipping() {
    let mut rig = SnackbarRig::spawn();
    rig.advance_to_midpoint();
    let SnackbarRig { mut app, snackbar } = rig;
    let transition = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarTransition>()
        .copied()
        .expect("snackbar transition");
    assert_close(transition.enter, 0.5, EPS, "half of the 250 ms transition");
    assert_close(
        transition.height_factor(),
        0.596,
        0.005,
        "easeInOutQuart(0.5) height at 125 ms",
    );
    assert_close(
        transition.opacity(),
        0.1187,
        0.005,
        "Interval(0.4, 0.6, easeInCirc) at the midpoint",
    );
    let (visual_height, visual_opacity) = transition.visual();
    assert_close(visual_height, 0.596, 0.005, "visual() height");
    assert_close(visual_opacity, 0.1187, 0.005, "visual() opacity");
    assert_close(
        app.world()
            .entity(snackbar)
            .get::<UiOpacity>()
            .expect("opacity")
            .0,
        0.1187,
        0.005,
        "the system mirrors the v2 opacity",
    );
    // The height reveal clips instead of squashing: the surface keeps
    // scale 1.0, carries `Overflow::clip()`, and its explicit height is
    // `natural height × height_factor`. Headless there is no layout
    // measurement, so seed the content row with a fake 48 dp layout (the
    // bar's minimum height) and re-run one zero-delta frame.
    let scale_y = app
        .world()
        .entity(snackbar)
        .get::<UiTransform>()
        .expect("snackbar transform")
        .scale
        .y;
    assert_close(scale_y, 1.0, EPS, "no Y squash while clipping at 125 ms");
    let content = app
        .world()
        .entity(snackbar)
        .get::<Children>()
        .expect("snackbar children")[0];
    app.world_mut().entity_mut(content).insert(ComputedNode {
        size: Vec2::new(400.0, 48.0),
        ..ComputedNode::default()
    });
    pump(&mut app, 0.0);
    let transition = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarTransition>()
        .copied()
        .expect("snackbar transition");
    let node = app
        .world()
        .entity(snackbar)
        .get::<Node>()
        .expect("snackbar node")
        .clone();
    assert_eq!(node.overflow, Overflow::clip(), "surface clips its content");
    assert_close(
        px(node.height),
        48.0 * transition.height_factor(),
        0.01,
        "clipped surface height at 125 ms",
    );
}

#[test]
fn snackbar_entrance_completes_and_exit_fades_out() {
    let mut rig = SnackbarRig::spawn();
    rig.advance_to_seeded_midpoint();
    let SnackbarRig { mut app, snackbar } = rig;
    pump(&mut app, SNACKBAR_TRANSITION_DURATION_SECS * 0.5);
    let transition = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarTransition>()
        .copied()
        .expect("snackbar transition");
    assert_close(transition.enter, 1.0, EPS, "fully open");
    assert_close(transition.height_factor(), 1.0, EPS, "full height");
    assert_close(transition.opacity(), 1.0, EPS, "fully opaque");

    // The exit fade only runs after `begin_exit`; it must not shorten the
    // entrance while it is not requested.
    pump(&mut app, 1.0);
    let transition = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarTransition>()
        .copied()
        .expect("snackbar transition");
    assert_close(transition.exit, 0.0, EPS, "no exit without a request");
    assert_close(transition.opacity(), 1.0, EPS, "still opaque");

    // Exit: the Threshold(0.0) reverse keeps the height at 1.0 for the whole
    // exit. Opacity is the single-parent fade-in interval reversed: at exit
    // midpoint the parent is back at 0.5, so opacity retraces the entrance
    // value `Interval(0.4, 0.6, easeInCirc)(0.5)` — the legacy M2
    // `Interval(0.72, 1.0, fastOutSlowIn)` leg is not painted in M3
    // (re-audit F02, `snack_bar.dart:578,809-811`).
    app.world_mut()
        .entity_mut(snackbar)
        .get_mut::<Md3SnackbarTransition>()
        .expect("snackbar transition")
        .begin_exit();
    pump(&mut app, SNACKBAR_TRANSITION_DURATION_SECS * 0.5);
    let transition = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarTransition>()
        .copied()
        .expect("snackbar transition");
    assert_close(transition.exit, 0.5, EPS, "half of the exit");
    assert_close(
        transition.height_factor(),
        1.0,
        EPS,
        "Threshold(0.0) reverse keeps full height mid-exit",
    );
    assert_close(
        transition.opacity(),
        0.1187,
        0.005,
        "reversed fade-in interval at parent 0.5 (exit midpoint)",
    );
    pump(&mut app, SNACKBAR_TRANSITION_DURATION_SECS * 0.36);
    let transition = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarTransition>()
        .copied()
        .expect("snackbar transition");
    assert_close(
        transition.opacity(),
        0.0,
        EPS,
        "parent 0.14 is below the fade interval: fully faded at 86 % of the exit",
    );
    pump(
        &mut app,
        SNACKBAR_TRANSITION_DURATION_SECS.mul_add(0.14, 0.01),
    );
    let transition = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarTransition>()
        .copied()
        .expect("snackbar transition");
    assert_close(transition.exit, 1.0, EPS, "exit complete");
    assert_close(
        transition.height_factor(),
        0.0,
        EPS,
        "height collapses at exit end",
    );
    assert_close(transition.opacity(), 0.0, EPS, "transparent at exit end");
}

#[test]
fn floating_snackbar_close_icon_dismisses_the_entry() {
    let mut app = test_app_with_raised_clamp();
    let listener = app.world_mut().spawn(Node::default()).id();
    let dismissed = observe_dismissed(&mut app, listener);

    // `SnackBarBehavior.floating` uses `16 dp` horizontal padding and the
    // `EdgeInsets.fromLTRB(15, 5, 15, 10)` inset (`snack_bar.dart`).
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .floating()
            .with_close_icon()
            .with_width(320.0)
            .for_entity(listener)
            .spawn(commands, parent, theme)
    });

    let entry = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarEntry>()
        .expect("snackbar entry")
        .clone();
    assert_eq!(entry.behavior, Md3SnackbarBehavior::Floating);
    assert!(entry.is_floating());
    assert!(entry.has_close_icon());
    assert_eq!(entry.width_dp, Some(320.0));

    // Width/margin live on the clip wrapper around the surface.
    let node = {
        let wrapper = app
            .world()
            .get::<bevy::ecs::hierarchy::ChildOf>(snackbar)
            .expect("surface parent")
            .parent();
        app.world()
            .entity(wrapper)
            .get::<Node>()
            .expect("snackbar clip wrapper node")
            .clone()
    };
    let content_node = app
        .world()
        .entity(
            app.world()
                .entity(snackbar)
                .get::<Children>()
                .expect("snackbar children")[0],
        )
        .get::<Node>()
        .expect("snackbar content node")
        .clone();
    assert_close(
        px(content_node.padding.left),
        16.0,
        EPS,
        "floating start padding",
    );
    assert_close(
        px(content_node.padding.right),
        0.0,
        EPS,
        "the close icon consumes the end padding",
    );
    // F27: a set width zeroes the floating inset (Flutter asserts
    // width/margin exclusivity, `snack_bar.dart:297`); without a width the
    // `EdgeInsets.fromLTRB(15, 5, 15, 10)` inset applies as the clip
    // wrapper's padding. `node` is that wrapper.
    assert_close(px(node.padding.left), 0.0, EPS, "width zeroes the inset");
    assert_close(px(node.padding.right), 0.0, EPS, "width zeroes the inset");
    assert_close(px(node.padding.top), 0.0, EPS, "width zeroes the inset");
    assert_close(px(node.padding.bottom), 0.0, EPS, "width zeroes the inset");
    assert_close(
        px(node.margin.left),
        0.0,
        EPS,
        "the inset is padding, not margin",
    );
    assert_close(px(node.width), 320.0, EPS, "explicit floating width");

    let id = push(
        &mut app,
        Md3Snackbar::new("Saved")
            .floating()
            .with_close_icon()
            .for_entity(listener),
    );
    assert!(app.world().resource::<Md3SnackbarQueue>().contains(id));

    let close = snackbar_close_button(&mut app);
    click_pointer(&mut app, close);

    // The close icon calls `hideCurrentSnackBar(reason: dismiss)` in Flutter;
    // the crate removes the queued entry and reports `DismissReason::Action`.
    let queue = app.world().resource::<Md3SnackbarQueue>();
    assert!(!queue.contains(id));
    assert!(queue.is_empty());
    assert_eq!(
        *dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Action]
    );
    assert!(
        app.world().entity(close).get::<UiWidgetButton>().is_none(),
        "the close affordance cannot fire twice"
    );
}

// ---------------------------------------------------------------------------
// Rich tooltip action
// ---------------------------------------------------------------------------

#[test]
fn snackbar_background_override_replaces_theme_binding() {
    let mut app = test_app_with_raised_clamp();
    let background = Color::srgb(0.3, 0.5, 0.7);
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .with_background_color(background)
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        app.world()
            .entity(snackbar)
            .get::<BackgroundColor>()
            .map(|color| color.0),
        Some(background)
    );
    assert!(
        app.world()
            .entity(snackbar)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "an explicit snackbar colour detaches the theme binding"
    );
}

#[test]
fn snackbar_shown_event_fires_once_after_entrance() {
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved").spawn(commands, parent, theme)
    });
    let shown = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&shown);
    app.world_mut()
        .entity_mut(snackbar)
        .observe(move |_: On<Md3SnackbarShown>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });

    pump(&mut app, 0.1);
    assert_eq!(shown.load(Ordering::SeqCst), 0, "still animating in");
    pump(&mut app, 0.2);
    assert_eq!(shown.load(Ordering::SeqCst), 1, "onVisible fires once");
    pump(&mut app, 0.2);
    assert_eq!(shown.load(Ordering::SeqCst), 1, "onVisible does not repeat");
}

/// Exiting mid-entrance keeps the snackbar's parent progress and painted
/// opacity continuous (the runtime mirror of the pure transition
/// contract): `begin_exit` seeds `exit = 1 - enter`, so neither the
/// progress nor the `UiOpacity` jumps on the dismissal frame. The painted
/// height follows Flutter's `Threshold(0.0)` reverse curve and therefore
/// snaps to full while any exit remains — pinned here explicitly.
#[test]
fn snackbar_exit_during_entrance_keeps_progress_and_opacity_continuous() {
    // Floating placement: this pins the M3 fade-in/exit continuity mapping
    // (fixed bars paint opacity 1 throughout entry, F23).
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .floating()
            .spawn(commands, parent, theme)
    });

    // Half-way through the 250 ms entrance.
    pump(&mut app, SNACKBAR_TRANSITION_DURATION_SECS * 0.5);
    let transition = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarTransition>()
        .copied()
        .expect("snackbar transition");
    assert_close(transition.enter, 0.5, EPS, "mid-entrance");
    let progress_before = transition.parent_progress();
    let opacity_before = app
        .world()
        .entity(snackbar)
        .get::<UiOpacity>()
        .expect("snackbar opacity")
        .0;
    assert_close(opacity_before, 0.1187, 0.005, "mid-entrance opacity");

    app.world_mut()
        .get_mut::<Md3SnackbarTransition>(snackbar)
        .expect("snackbar transition")
        .begin_exit();
    pump(&mut app, 0.0);

    let transition = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarTransition>()
        .copied()
        .expect("snackbar transition");
    assert_close(
        transition.parent_progress(),
        progress_before,
        EPS,
        "parent progress does not jump when exiting mid-entrance",
    );
    assert_close(
        transition.opacity(),
        opacity_before,
        0.005,
        "opacity is continuous across begin_exit",
    );
    assert_close(
        app.world()
            .entity(snackbar)
            .get::<UiOpacity>()
            .expect("snackbar opacity")
            .0,
        opacity_before,
        0.005,
        "painted opacity does not jump",
    );
    assert_close(
        transition.height_factor(),
        1.0,
        EPS,
        "Threshold(0.0) reverse keeps the height factor full while exiting",
    );

    // The seeded exit (0.5 remaining of the parent) finishes over the
    // second half of the 250 ms transition.
    pump(&mut app, SNACKBAR_TRANSITION_DURATION_SECS * 0.5);
    let transition = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarTransition>()
        .copied()
        .expect("snackbar transition");
    assert_close(
        transition.parent_progress(),
        0.0,
        EPS,
        "the seeded exit runs the parent to zero",
    );
    assert_close(
        transition.height_factor(),
        0.0,
        EPS,
        "height collapses only when the exit completes",
    );
}

/// Bug 3 regression: a standalone (unqueued) snackbar owns its teardown.
/// On the old code nothing listened to the surface's own `Md3Dismissed`,
/// so a standalone bar neither exited nor despawned. The surface
/// observer must start the exit, and the despawn system must remove the
/// surface once the exit completes. Queue timer behaviour is untouched.
#[test]
fn standalone_snackbar_exits_and_despawns_on_own_dismissal() {
    use bevy_ui_material::components::communication::Md3Dismissed;

    let SnackbarRig { mut app, snackbar } = SnackbarRig::spawn();
    // Flutter clips the bar (and its elevation shadow) to the `ClipRect`
    // around it: the surface sits inside a clip wrapper that carries the
    // placement, so no shadow bleeds above a fixed bar's top edge.
    let clip_wrapper = {
        use bevy::ecs::hierarchy::ChildOf;
        use bevy_ui_material::components::communication::feedback::Md3SnackbarClipWrapper;

        let wrapper = app
            .world()
            .get::<ChildOf>(snackbar)
            .expect("surface has a clip wrapper parent")
            .parent();
        assert!(
            app.world().get::<Md3SnackbarClipWrapper>(wrapper).is_some(),
            "the surface's parent is the clip wrapper"
        );
        let wrapper_node = app.world().get::<Node>(wrapper).expect("wrapper node");
        assert_eq!(wrapper_node.overflow, Overflow::clip());
        wrapper
    };
    // Finish the entrance so the exit starts from the settled state.
    pump(&mut app, SNACKBAR_TRANSITION_DURATION_SECS);
    let entered = app
        .world()
        .get::<Md3SnackbarTransition>(snackbar)
        .copied()
        .expect("snackbar transition");
    assert_close(entered.enter, 1.0, EPS, "entrance complete");
    assert!(!entered.exiting, "no exit before dismissal");

    app.world_mut().trigger(Md3Dismissed {
        entity: snackbar,
        reason: DismissReason::Programmatic,
    });
    pump(&mut app, 0.0);
    let exiting = app
        .world()
        .get::<Md3SnackbarTransition>(snackbar)
        .copied()
        .expect("surface still mounted while exiting");
    assert!(
        exiting.exiting,
        "the surface's own Md3Dismissed starts the exit transition"
    );

    // Run past the 250 ms exit: the marked standalone surface despawns.
    pump(&mut app, SNACKBAR_TRANSITION_DURATION_SECS * 1.5);
    pump(&mut app, 0.0);
    assert!(
        app.world().get::<Md3SnackbarTransition>(snackbar).is_none(),
        "standalone snackbar despawns once its exit completes"
    );
    assert!(
        app.world().get::<Node>(clip_wrapper).is_none(),
        "the clip wrapper despawns with the surface instead of lingering"
    );
}
