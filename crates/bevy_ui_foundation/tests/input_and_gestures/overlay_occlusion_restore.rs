//! Regression tests for issue #42: components an opaque overlay entry
//! forces on covered entries must be restored exactly — a `Node`
//! inserted while covered keeps its display, and an
//! `AccessibilityNode` created by the occlusion is removed again
//! (not merely unhidden).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::significant_drop_tightening,
    clippy::assert_is_empty
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::picking::Pickable;
use bevy::ui::{Display, Node};
use bevy_a11y::AccessibilityNode;
use bevy_ui_foundation::input::{OverlayEntry, OverlayHost, OverlayOccludedNode};
use bevy_ui_foundation::{FocusExcluded, TickerModeNode};

use super::common::test_app;

fn remove_entry(app: &mut App, host: Entity, entry: Entity) {
    let mut host_entity = app.world_mut().entity_mut(host);
    let mut host_state = host_entity.get_mut::<OverlayHost>().unwrap();
    assert!(host_state.remove_entry(entry));
}

fn hidden_a11y() -> AccessibilityNode {
    let mut node = AccessibilityNode::default();
    node.0.set_hidden();
    node
}

#[test]
fn node_inserted_while_covered_restores_its_display() {
    // Issue #42 part 1: the entry has no `Node` when occlusion starts,
    // so there is no display to capture then; the value must be
    // recorded when the override is actually applied to the later
    // `Node`, or the entry stays `Display::None` forever.
    let mut app = test_app();
    let (host, covered, opaque) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        let covered = commands.spawn((ChildOf(host), OverlayEntry::new())).id();
        let opaque = commands
            .spawn((
                ChildOf(host),
                Node::default(),
                OverlayEntry::new().opaque(true),
            ))
            .id();
        let mut host_state = OverlayHost::new();
        host_state.insert_entry(covered);
        host_state.insert_entry(opaque);
        commands.entity(host).insert(host_state);
        app.world_mut().flush();
        (host, covered, opaque)
    };
    app.update();
    assert!(app.world().entity(covered).get::<Node>().is_none());
    assert!(
        app.world()
            .entity(covered)
            .get::<AccessibilityNode>()
            .is_some_and(|node| node.is_hidden()),
        "covered entry without an accessibility node gets a hidden one"
    );

    app.world_mut().entity_mut(covered).insert(Node::default());
    app.update();
    assert_eq!(
        app.world().entity(covered).get::<Node>().unwrap().display,
        Display::None,
        "the inserted Node is occluded while covered"
    );

    remove_entry(&mut app, host, opaque);
    app.update();
    assert_eq!(
        app.world().entity(covered).get::<Node>().unwrap().display,
        Display::Flex,
        "the Node inserted while covered restores its own display"
    );
    // Everything occlusion added to an entry that had none of these
    // components is gone again, exactly as before occlusion.
    assert!(app.world().entity(covered).get::<Pickable>().is_none());
    assert!(
        app.world()
            .entity(covered)
            .get::<TickerModeNode>()
            .is_none()
    );
    assert!(app.world().entity(covered).get::<FocusExcluded>().is_none());
    assert!(
        app.world()
            .entity(covered)
            .get::<AccessibilityNode>()
            .is_none(),
        "an accessibility node created by occlusion is removed, not just unhidden"
    );
    assert!(
        app.world()
            .entity(covered)
            .get::<OverlayOccludedNode>()
            .is_none()
    );
}

#[test]
fn created_a11y_node_is_removed_on_restore_not_just_unhidden() {
    // Issue #42 part 2, isolated: a covered entry that already has a
    // `Node` but no `AccessibilityNode`.
    let mut app = test_app();
    let (host, covered, opaque) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        let covered = commands
            .spawn((
                ChildOf(host),
                Node {
                    display: Display::Grid,
                    ..Node::default()
                },
                OverlayEntry::new(),
            ))
            .id();
        let opaque = commands
            .spawn((
                ChildOf(host),
                Node::default(),
                OverlayEntry::new().opaque(true),
            ))
            .id();
        let mut host_state = OverlayHost::new();
        host_state.insert_entry(covered);
        host_state.insert_entry(opaque);
        commands.entity(host).insert(host_state);
        app.world_mut().flush();
        (host, covered, opaque)
    };
    app.update();
    assert!(
        app.world()
            .entity(covered)
            .get::<AccessibilityNode>()
            .is_some_and(|node| node.is_hidden())
    );

    remove_entry(&mut app, host, opaque);
    app.update();
    assert_eq!(
        app.world().entity(covered).get::<Node>().unwrap().display,
        Display::Grid
    );
    assert!(
        app.world()
            .entity(covered)
            .get::<AccessibilityNode>()
            .is_none(),
        "the occlusion-created accessibility node must not survive the restore"
    );
}

#[test]
fn preexisting_a11y_nodes_keep_their_hidden_state_on_restore() {
    // A pre-existing visible node is unhidden again; a pre-existing
    // already-hidden node stays present and hidden (occlusion did
    // not hide it, so restore must not unhide or remove it).
    let mut app = test_app();
    let (host, visible, already_hidden, opaque) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        let visible = commands
            .spawn((
                ChildOf(host),
                Node::default(),
                AccessibilityNode::default(),
                OverlayEntry::new(),
            ))
            .id();
        let already_hidden = commands
            .spawn((
                ChildOf(host),
                Node::default(),
                hidden_a11y(),
                OverlayEntry::new(),
            ))
            .id();
        let opaque = commands
            .spawn((
                ChildOf(host),
                Node::default(),
                OverlayEntry::new().opaque(true),
            ))
            .id();
        let mut host_state = OverlayHost::new();
        host_state.insert_entry(visible);
        host_state.insert_entry(already_hidden);
        host_state.insert_entry(opaque);
        commands.entity(host).insert(host_state);
        app.world_mut().flush();
        (host, visible, already_hidden, opaque)
    };
    app.update();
    for entry in [visible, already_hidden] {
        assert!(
            app.world()
                .entity(entry)
                .get::<AccessibilityNode>()
                .is_some_and(|node| node.is_hidden()),
            "both entries are hidden from assistive technology while covered"
        );
    }

    remove_entry(&mut app, host, opaque);
    app.update();
    assert!(
        app.world()
            .entity(visible)
            .get::<AccessibilityNode>()
            .is_some_and(|node| !node.is_hidden()),
        "the pre-existing visible node is present and visible again"
    );
    assert!(
        app.world()
            .entity(already_hidden)
            .get::<AccessibilityNode>()
            .is_some_and(|node| node.is_hidden()),
        "the pre-existing hidden node stays present and hidden"
    );
}

#[test]
fn writes_while_covered_are_adopted_as_restore_values() {
    // Decision recorded here: an app write while covered that differs
    // from the occlusion override value (`Display::None`, hidden
    // accessibility, ...) is adopted as the new restore value, so a
    // component inserted or changed under an opaque entry survives
    // the lift with the app's latest value. A write equal to the
    // override value is indistinguishable from the override itself
    // and keeps the previously captured restore value.
    let mut app = test_app();
    let (host, covered, opaque) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        let covered = commands
            .spawn((
                ChildOf(host),
                Node {
                    display: Display::Grid,
                    ..Node::default()
                },
                OverlayEntry::new(),
            ))
            .id();
        let opaque = commands
            .spawn((
                ChildOf(host),
                Node::default(),
                OverlayEntry::new().opaque(true),
            ))
            .id();
        let mut host_state = OverlayHost::new();
        host_state.insert_entry(covered);
        host_state.insert_entry(opaque);
        commands.entity(host).insert(host_state);
        app.world_mut().flush();
        (host, covered, opaque)
    };
    app.update();

    // The app changes the display and inserts a (visible)
    // accessibility node while the entry is covered.
    app.world_mut()
        .entity_mut(covered)
        .get_mut::<Node>()
        .unwrap()
        .display = Display::Flex;
    app.world_mut()
        .entity_mut(covered)
        .insert(AccessibilityNode::default());
    app.update();
    assert_eq!(
        app.world().entity(covered).get::<Node>().unwrap().display,
        Display::None,
        "still occluded after the app write"
    );
    assert!(
        app.world()
            .entity(covered)
            .get::<AccessibilityNode>()
            .is_some_and(|node| node.is_hidden()),
        "the app-inserted node is hidden while covered"
    );

    remove_entry(&mut app, host, opaque);
    app.update();
    assert_eq!(
        app.world().entity(covered).get::<Node>().unwrap().display,
        Display::Flex,
        "the display written while covered is the restore value"
    );
    assert!(
        app.world()
            .entity(covered)
            .get::<AccessibilityNode>()
            .is_some_and(|node| !node.is_hidden()),
        "the app-inserted accessibility node is kept and visible again"
    );
}

#[test]
fn double_cover_restores_only_after_last_opaque_removed() {
    let mut app = test_app();
    let (host, covered, lower_opaque, upper_opaque) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        let covered = commands.spawn((ChildOf(host), OverlayEntry::new())).id();
        let lower_opaque = commands
            .spawn((
                ChildOf(host),
                Node::default(),
                OverlayEntry::new().opaque(true),
            ))
            .id();
        let upper_opaque = commands
            .spawn((
                ChildOf(host),
                Node::default(),
                OverlayEntry::new().opaque(true),
            ))
            .id();
        let mut host_state = OverlayHost::new();
        host_state.insert_entry(covered);
        host_state.insert_entry(lower_opaque);
        host_state.insert_entry(upper_opaque);
        commands.entity(host).insert(host_state);
        app.world_mut().flush();
        (host, covered, lower_opaque, upper_opaque)
    };
    app.update();
    // Insert the Node while doubly covered; its Grid display is the
    // value the eventual restore must reproduce.
    app.world_mut().entity_mut(covered).insert(Node {
        display: Display::Grid,
        ..Node::default()
    });
    app.update();
    assert_eq!(
        app.world().entity(covered).get::<Node>().unwrap().display,
        Display::None
    );

    remove_entry(&mut app, host, upper_opaque);
    app.update();
    assert_eq!(
        app.world().entity(covered).get::<Node>().unwrap().display,
        Display::None,
        "still covered by the lower opaque entry"
    );
    assert!(
        app.world()
            .entity(covered)
            .get::<AccessibilityNode>()
            .is_some_and(|node| node.is_hidden())
    );
    assert!(
        app.world()
            .entity(covered)
            .get::<OverlayOccludedNode>()
            .is_some(),
        "the occlusion marker survives the first lift"
    );

    remove_entry(&mut app, host, lower_opaque);
    app.update();
    assert_eq!(
        app.world().entity(covered).get::<Node>().unwrap().display,
        Display::Grid,
        "restored only once the last opaque entry is gone"
    );
    assert!(
        app.world()
            .entity(covered)
            .get::<AccessibilityNode>()
            .is_none()
    );
    assert!(
        app.world()
            .entity(covered)
            .get::<OverlayOccludedNode>()
            .is_none()
    );
}

#[test]
fn entry_removed_from_host_while_covered_restores_components() {
    let mut app = test_app();
    let (host, covered, _opaque) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        let covered = commands
            .spawn((
                ChildOf(host),
                Node {
                    display: Display::Grid,
                    ..Node::default()
                },
                OverlayEntry::new(),
            ))
            .id();
        let opaque = commands
            .spawn((
                ChildOf(host),
                Node::default(),
                OverlayEntry::new().opaque(true),
            ))
            .id();
        let mut host_state = OverlayHost::new();
        host_state.insert_entry(covered);
        host_state.insert_entry(opaque);
        commands.entity(host).insert(host_state);
        app.world_mut().flush();
        (host, covered, opaque)
    };
    app.update();
    assert_eq!(
        app.world().entity(covered).get::<Node>().unwrap().display,
        Display::None
    );

    remove_entry(&mut app, host, covered);
    app.update();
    assert_eq!(
        app.world().entity(covered).get::<Node>().unwrap().display,
        Display::Grid,
        "leaving the host list while covered restores the entry"
    );
    assert!(
        app.world()
            .entity(covered)
            .get::<AccessibilityNode>()
            .is_none()
    );
    assert!(app.world().entity(covered).get::<Pickable>().is_none());
    assert!(
        app.world()
            .entity(covered)
            .get::<TickerModeNode>()
            .is_none()
    );
    assert!(app.world().entity(covered).get::<FocusExcluded>().is_none());
    assert!(
        app.world()
            .entity(covered)
            .get::<OverlayOccludedNode>()
            .is_none()
    );
}

#[test]
fn skipped_to_maintained_transition_removes_created_a11y_node() {
    // Switching a covered entry to `maintain_state` gives back the
    // skipped-form overrides: the display returns, and an
    // accessibility node created by occlusion is removed (a
    // maintained entry keeps only a node it already had).
    let mut app = test_app();
    let (host, covered, opaque) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        let covered = commands
            .spawn((
                ChildOf(host),
                Node {
                    display: Display::Grid,
                    ..Node::default()
                },
                OverlayEntry::new(),
            ))
            .id();
        let opaque = commands
            .spawn((
                ChildOf(host),
                Node::default(),
                OverlayEntry::new().opaque(true),
            ))
            .id();
        let mut host_state = OverlayHost::new();
        host_state.insert_entry(covered);
        host_state.insert_entry(opaque);
        commands.entity(host).insert(host_state);
        app.world_mut().flush();
        (host, covered, opaque)
    };
    app.update();
    assert!(
        app.world()
            .entity(covered)
            .get::<AccessibilityNode>()
            .is_some_and(|node| node.is_hidden())
    );

    app.world_mut()
        .entity_mut(covered)
        .get_mut::<OverlayEntry>()
        .unwrap()
        .maintain_state = true;
    app.update();
    assert_eq!(
        app.world().entity(covered).get::<Node>().unwrap().display,
        Display::Grid,
        "maintained entries keep their display"
    );
    assert!(
        app.world()
            .entity(covered)
            .get::<AccessibilityNode>()
            .is_none(),
        "the occlusion-created node is removed on the transition"
    );
    assert_eq!(
        app.world().entity(covered).get::<Pickable>(),
        Some(&Pickable::IGNORE),
        "maintained entries stay unpickable while covered"
    );

    remove_entry(&mut app, host, opaque);
    app.update();
    assert_eq!(
        app.world().entity(covered).get::<Node>().unwrap().display,
        Display::Grid
    );
    assert!(
        app.world()
            .entity(covered)
            .get::<AccessibilityNode>()
            .is_none()
    );
    assert!(app.world().entity(covered).get::<Pickable>().is_none());
    assert!(
        app.world()
            .entity(covered)
            .get::<OverlayOccludedNode>()
            .is_none()
    );
}

#[test]
fn entry_despawned_while_covered_does_not_break_the_host() {
    let mut app = test_app();
    let (host, covered, opaque) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        let covered = commands
            .spawn((ChildOf(host), Node::default(), OverlayEntry::new()))
            .id();
        let opaque = commands
            .spawn((
                ChildOf(host),
                Node::default(),
                OverlayEntry::new().opaque(true),
            ))
            .id();
        let mut host_state = OverlayHost::new();
        host_state.insert_entry(covered);
        host_state.insert_entry(opaque);
        commands.entity(host).insert(host_state);
        app.world_mut().flush();
        (host, covered, opaque)
    };
    app.update();
    app.world_mut().despawn(covered);
    app.update();
    app.update();
    assert!(app.world().get_entity(covered).is_err());

    remove_entry(&mut app, host, opaque);
    app.update();
    assert_eq!(
        app.world().entity(opaque).get::<Node>().unwrap().display,
        Display::Flex,
        "the host keeps working after a covered entry despawns"
    );
    assert!(
        app.world()
            .entity(opaque)
            .get::<OverlayOccludedNode>()
            .is_none()
    );
}

#[test]
fn idle_covered_frames_do_not_rewrite_components() {
    // Once occlusion has settled, a frame with no app writes and no
    // host changes must not rewrite any occluded component (change
    // ticks stay put), or downstream `Changed<…>` systems would wake
    // every frame for no reason.
    use bevy::ecs::change_detection::ComponentTicks;

    let mut app = test_app();
    let (covered, _opaque) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        let covered = commands
            .spawn((
                ChildOf(host),
                Node {
                    display: Display::Grid,
                    ..Node::default()
                },
                AccessibilityNode::default(),
                OverlayEntry::new(),
            ))
            .id();
        let opaque = commands
            .spawn((
                ChildOf(host),
                Node::default(),
                OverlayEntry::new().opaque(true),
            ))
            .id();
        let mut host_state = OverlayHost::new();
        host_state.insert_entry(covered);
        host_state.insert_entry(opaque);
        commands.entity(host).insert(host_state);
        app.world_mut().flush();
        (covered, opaque)
    };
    app.update();
    app.update();

    let ticks = |app: &App| {
        let entity = app.world().entity(covered);
        [
            entity.get_change_ticks::<Node>(),
            entity.get_change_ticks::<Pickable>(),
            entity.get_change_ticks::<TickerModeNode>(),
            entity.get_change_ticks::<FocusExcluded>(),
            entity.get_change_ticks::<AccessibilityNode>(),
            entity.get_change_ticks::<OverlayOccludedNode>(),
        ]
    };
    let before: Vec<Option<ComponentTicks>> = ticks(&app).to_vec();
    app.update();
    let after = ticks(&app);
    for (label, before, after) in [
        ("Node", before[0], after[0]),
        ("Pickable", before[1], after[1]),
        ("TickerModeNode", before[2], after[2]),
        ("FocusExcluded", before[3], after[3]),
        ("AccessibilityNode", before[4], after[4]),
        ("OverlayOccludedNode", before[5], after[5]),
    ] {
        assert_eq!(
            before.map(|tick| tick.changed.get()),
            after.map(|tick| tick.changed.get()),
            "{label} must not be rewritten on an idle covered frame"
        );
    }
}
