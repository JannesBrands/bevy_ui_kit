//! WP-12 overlay entry tests: host entry list Z-order, separate overlay
//! child lifecycle (`maintain_state`), focus-path `Escape` dismissal, and
//! `LayerLink` leader/follower positioning (FOK-08/09/10, FEH-06).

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
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::{Rect, Vec2};
use bevy::picking::Pickable;
use bevy::ui::{ComputedNode, Display, Node, PositionType, UiGlobalTransform, Val};
use bevy::ui_widgets::popover::Popover;
use bevy_a11y::AccessibilityNode;
use bevy_ui_foundation::input::{
    FollowerLink, LeaderLink, OverlayEntry, OverlayHost, OverlayOccludedNode, PopInvoked, PopScope,
    PortalOverlayChild, layer_link_position, layer_link_position_flipped,
};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{FocusExcluded, TickerModeNode};

use super::common::{children_of, gesture_test_app, test_app, test_app_with_ui};
use super::{bump, count, counter, set_computed_size};

#[test]
fn overlay_host_entry_list_orders_children_and_consumes_build_marks() {
    // Flutter `OverlayState.insert/insertAll/rearrange/remove`
    // (`widgets/overlay.dart:771-859`): the entry list is the Z-order and
    // the built tree follows it.
    let mut app = test_app();
    let (host, a, b, c) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        let a = commands.spawn((ChildOf(host), Node::default())).id();
        let b = commands
            .spawn((ChildOf(host), Node::default(), OverlayEntry::new()))
            .id();
        let c = commands.spawn((ChildOf(host), Node::default())).id();
        {
            let mut host_state = OverlayHost::new();
            host_state.insert_entry(a);
            host_state.insert_entry(b);
            host_state.insert_entry(c);
            assert_eq!(host_state.entries(), [a, b, c]);
            assert!(host_state.is_mounted(b));
            assert_eq!(host_state.top_entry(), Some(c));
            // Re-inserting moves to the top instead of duplicating.
            host_state.insert_entry(a);
            assert_eq!(host_state.entries(), [b, c, a]);
            assert!(host_state.bring_to_front(b));
            assert_eq!(host_state.entries(), [c, a, b]);
            assert!(host_state.remove_entry(b));
            assert!(!host_state.remove_entry(b));
            assert_eq!(host_state.entries(), [c, a]);
            host_state.insert_entry_below(b, a);
            host_state.insert_entry_above(b, c);
            assert_eq!(host_state.entries(), [c, b, a]);
            commands.entity(host).insert(host_state);
        }
        app.world_mut().flush();
        (host, a, b, c)
    };
    let _ = (a, b, c);

    app.update();
    assert_eq!(
        children_of(&app, host),
        vec![c, b, a],
        "Children order mirrors the entry list"
    );
    assert_eq!(
        app.world()
            .entity(host)
            .get::<OverlayHost>()
            .unwrap()
            .entries(),
        [c, b, a]
    );

    // bring_to_front on the mounted component reorders the Children too.
    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut host_state = host_entity.get_mut::<OverlayHost>().unwrap();
        assert!(host_state.bring_to_front(b));
    }
    app.update();
    assert_eq!(children_of(&app, host), vec![c, a, b]);

    // `markNeedsBuild` is consumed by the host sync pass.
    {
        let mut entry_entity = app.world_mut().entity_mut(b);
        let mut entry = entry_entity.get_mut::<OverlayEntry>().unwrap();
        entry.mark_needs_build();
        assert!(entry.needs_build);
    }
    app.update();
    assert!(
        !app.world()
            .entity(b)
            .get::<OverlayEntry>()
            .unwrap()
            .needs_build,
        "the sync pass consumes the build mark"
    );
}

#[test]
fn separate_overlay_child_discards_on_hide_rebuilds_on_show_and_maintains_when_asked() {
    // Flutter `OverlayEntry.maintainState` (`overlay.dart:163-176`):
    // default `false` discards the built overlay subtree on hide (the
    // builder runs again on show); `true` keeps it, hidden.
    let mut app = test_app();
    let builds = counter();
    let builder_counter = std::sync::Arc::clone(&builds);
    let portal = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new()
            .maintain_state(false)
            .overlay_child_builder(move |commands, child| {
                bump(&builder_counter);
                commands.spawn((ChildOf(child), Node::default()));
            })
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    assert_eq!(count(&builds), 1, "builder ran at spawn");
    let first_child = children_of(&app, portal).first().copied().unwrap();
    assert!(
        app.world()
            .entity(first_child)
            .get::<PortalOverlayChild>()
            .is_some(),
        "content mounts in the separate overlay child"
    );
    assert_eq!(children_of(&app, first_child).len(), 1);

    // Hide with maintain_state=false: the overlay child (and its built
    // content) is despawned; the portal root itself stays.
    app.world_mut()
        .entity_mut(portal)
        .get_mut::<OverlayPortal>()
        .unwrap()
        .open = false;
    app.update();
    assert!(
        app.world().get_entity(first_child).is_err(),
        "hide despawns the overlay child"
    );
    assert!(app.world().get_entity(portal).is_ok(), "portal root stays");
    assert_eq!(
        app.world().entity(portal).get::<Node>().unwrap().display,
        Display::None
    );

    // Show again: the builder remounts a fresh overlay child.
    app.world_mut()
        .entity_mut(portal)
        .get_mut::<OverlayPortal>()
        .unwrap()
        .open = true;
    app.update();
    assert_eq!(count(&builds), 2, "builder re-runs on show");
    let second_child = children_of(&app, portal).first().copied().unwrap();
    assert_ne!(second_child, first_child);
    assert_eq!(children_of(&app, second_child).len(), 1);

    // maintain_state=true keeps the child, hidden with Display::None.
    let kept = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new()
            .maintain_state(true)
            .separate_overlay_child(true)
            .child(Container::new().w_px(10.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let kept_child = children_of(&app, kept).first().copied().unwrap();
    app.world_mut()
        .entity_mut(kept)
        .get_mut::<OverlayPortal>()
        .unwrap()
        .open = false;
    app.update();
    assert!(
        app.world().get_entity(kept_child).is_ok(),
        "maintain_state=true retains the overlay child on hide"
    );
    assert_eq!(
        app.world()
            .entity(kept_child)
            .get::<Node>()
            .unwrap()
            .display,
        Display::None,
        "retained child is hidden"
    );
    app.world_mut()
        .entity_mut(kept)
        .get_mut::<OverlayPortal>()
        .unwrap()
        .open = true;
    app.update();
    assert_eq!(
        app.world()
            .entity(kept_child)
            .get::<Node>()
            .unwrap()
            .display,
        Display::Flex,
        "retained child shows again on reopen"
    );
}

#[test]
fn escape_closes_only_topmost_portal_in_focus_path() {
    // Flutter routes `DismissIntent` through the focused node
    // (`widgets/app.dart:1281`): only the deepest open portal on the
    // focused entity's ancestor chain decides; outsiders stay open.
    let mut app = test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let (outer, inner, leaf, outsider_portal, outsider_leaf) = {
        let mut commands = app.world_mut().commands();
        let outer = OverlayPortalBuilder::new().spawn_into(&mut commands, None);
        let inner = OverlayPortalBuilder::new().spawn_into(&mut commands, Some(outer));
        let leaf = commands.spawn(ChildOf(inner)).id();
        let outsider_portal = OverlayPortalBuilder::new().spawn_into(&mut commands, None);
        let outsider_leaf = commands.spawn(ChildOf(outsider_portal)).id();
        let _ = leaf;
        app.world_mut().flush();
        (outer, inner, leaf, outsider_portal, outsider_leaf)
    };

    let press_escape = |app: &mut App| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.release(KeyCode::Escape);
        keyboard.clear_just_pressed(KeyCode::Escape);
    };
    let is_open = |app: &App, entity: bevy::ecs::entity::Entity| {
        app.world()
            .entity(entity)
            .get::<OverlayPortal>()
            .unwrap()
            .open
    };

    // Focus inside the outsider portal: the nested portals are not on the
    // focus path and stay open; the outsider (on the path) closes.
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(outsider_leaf, FocusCause::Navigated);
    press_escape(&mut app);
    assert!(is_open(&app, inner), "unfocused-path portal stays open");
    assert!(is_open(&app, outer), "unfocused-path portal stays open");
    assert!(!is_open(&app, outsider_portal), "focus-path portal closes");

    // Focus inside the nested portal: the first Escape closes only the
    // inner (topmost on the path) portal; the second reaches the outer.
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(leaf, FocusCause::Navigated);
    press_escape(&mut app);
    assert!(
        !is_open(&app, inner),
        "topmost focus-path portal closes first"
    );
    assert!(is_open(&app, outer), "portal below it stays open");

    press_escape(&mut app);
    assert!(
        !is_open(&app, outer),
        "second Escape reaches the outer portal"
    );
}

#[test]
fn layer_link_position_aligns_fractional_anchors() {
    // Flutter `CompositedTransformFollower` (`basic.dart:2057-2076`):
    // targetAnchor/followerAnchor are fractions of the leader/follower
    // size brought into coincidence.
    let leader = Rect::new(100.0, 100.0, 300.0, 200.0);
    let size = Vec2::new(40.0, 20.0);
    // (0.25, 0.75) of the 200x100 leader = (+50, +75) from its top-left;
    // (0.5, 1.0) of the 40x20 follower = (20, 20) back from there.
    assert_eq!(
        layer_link_position(
            leader,
            size,
            Vec2::new(0.25, 0.75),
            Vec2::new(0.5, 1.0),
            Vec2::ZERO
        ),
        Vec2::new(100.0 + 50.0 - 20.0, 100.0 + 75.0 - 20.0)
    );
    assert_eq!(
        layer_link_position(
            leader,
            size,
            FollowerLink::BOTTOM_RIGHT,
            FollowerLink::TOP_LEFT,
            Vec2::new(5.0, -5.0)
        ),
        Vec2::new(305.0, 195.0)
    );

    // Flip: near the bottom edge, the plain below-anchor placement
    // overhangs the 10 dp margin viewport and mirrors to the top edge.
    let viewport = Rect::new(0.0, 0.0, 800.0, 600.0);
    let low_leader = Rect::new(700.0, 540.0, 760.0, 580.0);
    assert_eq!(
        layer_link_position_flipped(
            low_leader,
            Vec2::new(60.0, 30.0),
            Vec2::new(0.0, 1.0),
            Vec2::ZERO,
            Vec2::ZERO,
            viewport,
            10.0,
        ),
        Vec2::new(700.0, 510.0),
        "bottom-edge placement flips to the leader's top edge"
    );
}

#[test]
fn layer_link_follower_tracks_leader_resize_and_hides_when_unlinked() {
    // Flutter `LayerLink` leader registration is per-frame
    // (`rendering/layer.dart:2406-2463`): moving/resizing the leader
    // repositions the follower; `showWhenUnlinked: false` hides it
    // (`basic.dart:2049-2052`).
    let mut app = gesture_test_app();
    let (root, leader, follower, hidden, parked) = {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn((Node::default(), UiGlobalTransform::from_xy(400.0, 300.0)))
            .id();
        let leader = commands
            .spawn((
                ChildOf(root),
                Node::default(),
                UiGlobalTransform::from_xy(200.0, 200.0),
                LeaderLink::new(7),
            ))
            .id();
        let follower = commands
            .spawn((
                ChildOf(root),
                Node::default(),
                FollowerLink::new(7)
                    .target_anchor(Vec2::new(0.25, 0.75))
                    .follower_anchor(Vec2::new(0.5, 1.0)),
            ))
            .id();
        let hidden = commands
            .spawn((
                ChildOf(root),
                Node::default(),
                FollowerLink::new(99).show_when_unlinked(false),
            ))
            .id();
        let parked = commands
            .spawn((
                ChildOf(root),
                Node::default(),
                FollowerLink::new(98).unlinked_offset(Vec2::new(10.0, 20.0)),
            ))
            .id();
        app.world_mut().flush();
        (root, leader, follower, hidden, parked)
    };
    set_computed_size(&mut app, root, Vec2::new(800.0, 600.0));
    set_computed_size(&mut app, leader, Vec2::new(100.0, 50.0));
    set_computed_size(&mut app, follower, Vec2::new(40.0, 20.0));

    app.update();
    // Leader rect min = (200-50, 200-25) = (150, 175); follower top-left =
    // min + (25, 37.5) - (20, 20) = (155, 192.5), root min is (0, 0).
    let node = app.world().entity(follower).get::<Node>().unwrap();
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.left, Val::Px(155.0));
    assert_eq!(node.top, Val::Px(192.5));
    assert_eq!(
        app.world().entity(hidden).get::<Node>().unwrap().display,
        Display::None,
        "unlinked follower with show_when_unlinked=false hides"
    );
    let parked_node = app.world().entity(parked).get::<Node>().unwrap();
    assert_eq!(parked_node.display, Display::Flex);
    assert_eq!(parked_node.left, Val::Px(10.0));
    assert_eq!(parked_node.top, Val::Px(20.0));

    // The leader moves: the follower follows on the next frame.
    {
        let mut leader_entity = app.world_mut().entity_mut(leader);
        *leader_entity.get_mut::<UiGlobalTransform>().unwrap() =
            UiGlobalTransform::from_xy(300.0, 200.0);
    }
    app.update();
    let node = app.world().entity(follower).get::<Node>().unwrap();
    assert_eq!(node.left, Val::Px(255.0));
    assert_eq!(node.top, Val::Px(192.5));

    // `ComputedNode` stays referenced so the layout-shaped sizes above
    // remain the contract this test fakes.
    let _ = app.world().entity(leader).get::<ComputedNode>();
}

#[test]
fn showing_registered_portal_entry_brings_it_to_front() {
    // Flutter `OverlayState` Z-order follows show order
    // (`widgets/overlay.dart:813-859`): showing a registered entry moves
    // it above the entries shown before it.
    let mut app = test_app();
    let (host, lower, upper) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        let lower = OverlayPortalBuilder::new()
            .open(false)
            .spawn_into(&mut commands, Some(host));
        let upper = OverlayPortalBuilder::new()
            .open(false)
            .spawn_into(&mut commands, Some(host));
        let mut host_state = OverlayHost::new();
        host_state.insert_entry(lower);
        host_state.insert_entry(upper);
        commands.entity(host).insert(host_state);
        app.world_mut().flush();
        (host, lower, upper)
    };
    app.update();
    assert_eq!(
        app.world()
            .entity(host)
            .get::<OverlayHost>()
            .unwrap()
            .entries(),
        [lower, upper],
        "both portals start closed, so the entry order is untouched"
    );

    app.world_mut()
        .entity_mut(lower)
        .get_mut::<OverlayPortal>()
        .unwrap()
        .open = true;
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .entity(host)
            .get::<OverlayHost>()
            .unwrap()
            .entries(),
        [upper, lower],
        "showing the lower entry brings it to the front"
    );
    assert_eq!(children_of(&app, host), vec![upper, lower]);
}

#[test]
fn escape_focus_path_pop_scope_veto_keeps_portal_and_below_open() {
    // Flutter `PopScope` (`widgets/navigator.dart`): the focused-path
    // candidate vetoes dismissal of itself and the press does not fall
    // through to the portal below it.
    let mut app = test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());
    let (outer, inner, leaf) = {
        let mut commands = app.world_mut().commands();
        let outer = OverlayPortalBuilder::new().spawn_into(&mut commands, None);
        let inner = OverlayPortalBuilder::new()
            .can_pop(false)
            .spawn_into(&mut commands, Some(outer));
        let leaf = commands.spawn(ChildOf(inner)).id();
        app.world_mut().flush();
        (outer, inner, leaf)
    };
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(leaf, FocusCause::Navigated);

    let press_escape = |app: &mut App| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.release(KeyCode::Escape);
        keyboard.clear_just_pressed(KeyCode::Escape);
    };
    let is_open = |app: &App, entity: bevy::ecs::entity::Entity| {
        app.world()
            .entity(entity)
            .get::<OverlayPortal>()
            .unwrap()
            .open
    };

    press_escape(&mut app);
    assert!(is_open(&app, inner), "vetoed portal stays open");
    assert!(
        is_open(&app, outer),
        "veto does not fall through to the outer portal"
    );

    {
        let mut inner_entity = app.world_mut().entity_mut(inner);
        inner_entity.get_mut::<PopScope>().unwrap().can_pop = true;
    }
    press_escape(&mut app);
    assert!(!is_open(&app, inner), "allowed portal closes");
    assert!(is_open(&app, outer), "portal below it stays open");
}

#[test]
fn escape_without_focus_closes_only_topmost_opened_portal() {
    // PORT-01 (re-audit-3): with no focused entity, one `Escape` press
    // must not close every open portal. Flutter's `Navigator.pop`
    // removes the single topmost present entry
    // (`_history.lastWhere(isPresent)`, `navigator.dart:5642`) and
    // `OverlayPortalController.show` stamps portals in open order
    // (`overlay.dart:1741-1765`) — so the last-opened portal closes
    // first and the next press reaches the one below.
    let mut app = test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let lower = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let upper = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    let press_escape = |app: &mut App| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.release(KeyCode::Escape);
        keyboard.clear_just_pressed(KeyCode::Escape);
    };
    let is_open = |app: &App, entity: bevy::ecs::entity::Entity| {
        app.world()
            .entity(entity)
            .get::<OverlayPortal>()
            .unwrap()
            .open
    };

    press_escape(&mut app);
    assert!(!is_open(&app, upper), "topmost (last opened) closes first");
    assert!(is_open(&app, lower), "portal below stays open");

    press_escape(&mut app);
    assert!(
        !is_open(&app, lower),
        "second Escape reaches the portal below"
    );
}

#[test]
fn escape_without_focus_reopened_portal_becomes_topmost() {
    // PORT-01: re-showing a portal re-stamps its open order (Flutter's
    // per-`show()` `_zOrderIndex` increment, `overlay.dart:1760-1765`),
    // so a reopened portal is topmost again even though it was
    // spawned (and first opened) before the portal below it.
    let mut app = test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let (first, second) = {
        let mut commands = app.world_mut().commands();
        let first = OverlayPortalBuilder::new().spawn_into(&mut commands, None);
        let second = OverlayPortalBuilder::new().spawn_into(&mut commands, None);
        app.world_mut().flush();
        (first, second)
    };
    app.update();
    app.update();

    let is_open = |app: &App, entity: bevy::ecs::entity::Entity| {
        app.world()
            .entity(entity)
            .get::<OverlayPortal>()
            .unwrap()
            .open
    };
    let set_open = |app: &mut App, entity: bevy::ecs::entity::Entity, open: bool| {
        app.world_mut()
            .entity_mut(entity)
            .get_mut::<OverlayPortal>()
            .unwrap()
            .open = open;
    };

    // Hide + re-show only the first portal: it is now the most
    // recently opened, so the next Escape closes it, not `second`.
    set_open(&mut app, first, false);
    app.update();
    set_open(&mut app, first, true);
    app.update();

    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Escape);
    app.update();
    assert!(!is_open(&app, first), "reopened portal closes first");
    assert!(is_open(&app, second), "portal below stays open");
}

#[test]
fn escape_without_focus_vetoed_topmost_stops_the_press() {
    // PORT-01: the no-focus fallback offers the press to the topmost
    // candidate only. Its `PopScope` veto (`canPop: false`,
    // `navigator.dart` PopScope semantics) keeps it open, reports
    // `didPop: false`, and stops — the portal below is not offered
    // the press (no fall-through, no mass dismissal).
    let mut app = test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let lower = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let upper = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new()
            .can_pop(false)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    let upper_vetoes = counter();
    {
        let counter = std::sync::Arc::clone(&upper_vetoes);
        app.world_mut()
            .entity_mut(upper)
            .observe(move |event: On<PopInvoked>| {
                if !event.did_pop {
                    bump(&counter);
                }
            });
    }
    let lower_events = counter();
    {
        let counter = std::sync::Arc::clone(&lower_events);
        app.world_mut()
            .entity_mut(lower)
            .observe(move |_: On<PopInvoked>| bump(&counter));
    }

    let press_escape = |app: &mut App| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.release(KeyCode::Escape);
        keyboard.clear_just_pressed(KeyCode::Escape);
    };
    let is_open = |app: &App, entity: bevy::ecs::entity::Entity| {
        app.world()
            .entity(entity)
            .get::<OverlayPortal>()
            .unwrap()
            .open
    };

    press_escape(&mut app);
    assert!(is_open(&app, upper), "vetoed topmost stays open");
    assert!(is_open(&app, lower), "veto does not fall through below");
    assert_eq!(count(&upper_vetoes), 1, "veto reported did_pop: false");
    assert_eq!(count(&lower_events), 0, "portal below never offered");

    app.world_mut()
        .entity_mut(upper)
        .get_mut::<PopScope>()
        .unwrap()
        .can_pop = true;
    press_escape(&mut app);
    assert!(!is_open(&app, upper), "allowed topmost closes");
    assert!(is_open(&app, lower), "portal below stays open");
}

#[test]
fn escape_without_focus_prefers_host_top_entry_over_open_order() {
    // PORT-01: for host-registered portals the `OverlayHost` entry
    // order is the Z-order (later entries paint above, mirroring
    // Flutter's `OverlayState` list, `overlay.dart:771-859`), so a
    // manual `bring_to_front` makes that portal the topmost Escape
    // candidate even though the other portal opened later.
    let mut app = test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let (host, lower, upper) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        let lower = OverlayPortalBuilder::new()
            .open(false)
            .spawn_into(&mut commands, Some(host));
        let upper = OverlayPortalBuilder::new()
            .open(false)
            .spawn_into(&mut commands, Some(host));
        let mut host_state = OverlayHost::new();
        host_state.insert_entry(lower);
        host_state.insert_entry(upper);
        commands.entity(host).insert(host_state);
        app.world_mut().flush();
        (host, lower, upper)
    };

    let set_open = |app: &mut App, entity: bevy::ecs::entity::Entity, open: bool| {
        app.world_mut()
            .entity_mut(entity)
            .get_mut::<OverlayPortal>()
            .unwrap()
            .open = open;
    };
    let is_open = |app: &App, entity: bevy::ecs::entity::Entity| {
        app.world()
            .entity(entity)
            .get::<OverlayPortal>()
            .unwrap()
            .open
    };

    set_open(&mut app, lower, true);
    app.update();
    set_open(&mut app, upper, true);
    app.update();
    app.update();

    // Manual host reorder: `lower` becomes the top entry.
    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut host_state = host_entity.get_mut::<OverlayHost>().unwrap();
        assert!(host_state.bring_to_front(lower));
        assert_eq!(host_state.top_entry(), Some(lower));
    }
    app.update();

    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Escape);
    app.update();
    assert!(!is_open(&app, lower), "host top entry closes first");
    assert!(is_open(&app, upper), "later-opened portal below stays open");
}

#[test]
fn popover_reattaches_after_overhang_clears() {
    // WP-12/FOK-10: converting a delegated portal for a viewport overhang
    // is not permanent — once the anchor moves back inside, Bevy's
    // popover placement owns the portal again instead of the foundation
    // fallback keeping it for life.
    let mut app = test_app_with_ui();
    let (anchor, portal) = {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                ..Default::default()
            })
            .id();
        let anchor = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(730.0),
                    top: Val::Px(540.0),
                    width: Val::Px(40.0),
                    height: Val::Px(20.0),
                    ..Default::default()
                },
                ChildOf(root),
            ))
            .id();
        let portal = OverlayPortalBuilder::new()
            .anchor(anchor)
            .anchor_placement(OverlayAnchorPlacement::below_start())
            .w_px(120.0)
            .h_px(80.0)
            .spawn_into(&mut commands, Some(anchor));
        app.world_mut().flush();
        (anchor, portal)
    };
    for _ in 0..6 {
        app.update();
    }
    assert!(
        app.world().entity(portal).get::<Popover>().is_none(),
        "overhanging placement converts to foundation positioning"
    );

    // Move the anchor back inside the viewport: the placement fits again.
    {
        let mut anchor_entity = app.world_mut().entity_mut(anchor);
        let mut node = anchor_entity.get_mut::<Node>().unwrap();
        node.left = Val::Px(380.0);
        node.top = Val::Px(290.0);
    }
    for _ in 0..6 {
        app.update();
    }
    assert!(
        app.world().entity(portal).get::<Popover>().is_some(),
        "fitting placement re-attaches Bevy popover delegation"
    );
    let laid_out_min = {
        let entity_ref = app.world().entity(portal);
        let computed = entity_ref.get::<ComputedNode>().unwrap();
        let inverse = computed.inverse_scale_factor;
        let centre = entity_ref.get::<UiGlobalTransform>().unwrap().translation * inverse;
        Rect::from_center_size(centre, computed.size() * inverse).min
    };
    // Below-start of the 40x20 anchor at (380, 290): (380, 310).
    assert!(
        (laid_out_min.x - 380.0).abs() < 1.0 && (laid_out_min.y - 310.0).abs() < 1.0,
        "re-attached portal lays out below the anchor, got {laid_out_min:?}"
    );
}

#[test]
fn opaque_entry_occludes_below_entries_and_restores_on_unocclusion() {
    // Flutter `OverlayState.build` (`overlay.dart:901-925`): walking the
    // entries top-down, everything at or above the first opaque entry is
    // onstage; below it, `maintainState` entries are built with
    // `TickerMode(enabled: false)` (`overlay.dart:420-422,914-923`) and
    // the rest are not built at all. ECS translation (WP-23-4/OV-01):
    // skipped entries get `Display::None` + `Pickable::IGNORE` + hidden
    // accessibility + `FocusExcluded`; maintained entries keep their
    // display but are paused, unpickable, and unfocusable. Lifting the
    // occlusion restores the captured pre-occlusion components.
    let mut app = test_app();
    let custom_pickable = Pickable {
        should_block_lower: true,
        is_hoverable: false,
    };
    let (host, maintained, skipped, opaque, top) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        let maintained = commands
            .spawn((
                ChildOf(host),
                Node {
                    display: Display::Grid,
                    ..Node::default()
                },
                OverlayEntry::new().maintain_state(true),
            ))
            .id();
        let skipped = commands
            .spawn((
                ChildOf(host),
                Node {
                    display: Display::Grid,
                    ..Node::default()
                },
                custom_pickable,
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
        let top = commands.spawn((ChildOf(host), Node::default())).id();
        let mut host_state = OverlayHost::new();
        host_state.insert_entry(maintained);
        host_state.insert_entry(skipped);
        host_state.insert_entry(opaque);
        host_state.insert_entry(top);
        commands.entity(host).insert(host_state);
        app.world_mut().flush();
        (host, maintained, skipped, opaque, top)
    };
    let _ = host;
    let display_of = |app: &App, entity: bevy::ecs::entity::Entity| {
        app.world().entity(entity).get::<Node>().unwrap().display
    };
    app.update();

    // Onstage entries (the opaque one and everything above it) are
    // untouched.
    for onstage in [opaque, top] {
        assert_eq!(display_of(&app, onstage), Display::Flex);
        assert!(
            app.world()
                .entity(onstage)
                .get::<OverlayOccludedNode>()
                .is_none(),
            "onstage entry carries no occlusion marker"
        );
        assert!(
            app.world()
                .entity(onstage)
                .get::<TickerModeNode>()
                .is_none(),
            "onstage entry keeps ticking"
        );
    }
    // Maintained below the opaque entry: display kept, ticker paused,
    // unpickable, unfocusable.
    assert_eq!(display_of(&app, maintained), Display::Grid);
    assert_eq!(
        app.world().entity(maintained).get::<Pickable>(),
        Some(&Pickable::IGNORE)
    );
    assert_eq!(
        app.world().entity(maintained).get::<TickerModeNode>(),
        Some(&TickerModeNode { enabled: false })
    );
    assert!(
        app.world()
            .entity(maintained)
            .get::<FocusExcluded>()
            .is_some()
    );
    assert!(
        app.world()
            .entity(maintained)
            .get::<AccessibilityNode>()
            .is_none_or(|node| !node.is_hidden()),
        "maintained entries stay in the accessibility tree (they are built)"
    );
    // Skipped below the opaque entry: not built — hidden from layout,
    // picking, focus, and assistive technology.
    assert_eq!(display_of(&app, skipped), Display::None);
    assert_eq!(
        app.world().entity(skipped).get::<Pickable>(),
        Some(&Pickable::IGNORE)
    );
    assert_eq!(
        app.world().entity(skipped).get::<TickerModeNode>(),
        Some(&TickerModeNode { enabled: false })
    );
    assert!(app.world().entity(skipped).get::<FocusExcluded>().is_some());
    assert!(
        app.world()
            .entity(skipped)
            .get::<AccessibilityNode>()
            .is_some_and(|node| node.is_hidden()),
        "skipped entry is hidden from assistive technology"
    );
    assert!(
        app.world()
            .entity(skipped)
            .get::<OverlayOccludedNode>()
            .is_some()
    );

    // Lifting the opaque claim restores the captured components.
    app.world_mut()
        .entity_mut(opaque)
        .get_mut::<OverlayEntry>()
        .unwrap()
        .opaque = false;
    app.update();
    assert_eq!(display_of(&app, maintained), Display::Grid);
    assert_eq!(display_of(&app, skipped), Display::Grid);
    // The skipped entry's custom pickability was captured, not the
    // IGNORE occlusion wrote; the maintained entry carried none.
    assert_eq!(
        app.world().entity(skipped).get::<Pickable>(),
        Some(&custom_pickable)
    );
    assert!(app.world().entity(maintained).get::<Pickable>().is_none());
    assert!(
        app.world()
            .entity(skipped)
            .get::<TickerModeNode>()
            .is_none()
    );
    assert!(
        app.world()
            .entity(maintained)
            .get::<TickerModeNode>()
            .is_none()
    );
    assert!(app.world().entity(skipped).get::<FocusExcluded>().is_none());
    assert!(
        app.world()
            .entity(maintained)
            .get::<FocusExcluded>()
            .is_none()
    );
    assert!(
        app.world()
            .entity(skipped)
            .get::<AccessibilityNode>()
            .is_none_or(|node| !node.is_hidden()),
        "restored entry is exposed to assistive technology again"
    );
    assert!(
        app.world()
            .entity(skipped)
            .get::<OverlayOccludedNode>()
            .is_none()
    );
    assert!(
        app.world()
            .entity(maintained)
            .get::<OverlayOccludedNode>()
            .is_none()
    );

    // Re-occluding and then removing the opaque entry from the host
    // list restores just the same.
    app.world_mut()
        .entity_mut(opaque)
        .get_mut::<OverlayEntry>()
        .unwrap()
        .opaque = true;
    app.update();
    assert_eq!(display_of(&app, skipped), Display::None);
    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut host_state = host_entity.get_mut::<OverlayHost>().unwrap();
        assert!(host_state.remove_entry(opaque));
    }
    app.update();
    assert_eq!(display_of(&app, skipped), Display::Grid);
    assert_eq!(
        app.world().entity(skipped).get::<Pickable>(),
        Some(&custom_pickable),
        "the captured custom Pickable is restored, not the occlusion IGNORE"
    );
    assert!(
        app.world()
            .entity(skipped)
            .get::<OverlayOccludedNode>()
            .is_none()
    );
}

#[test]
fn separate_overlay_child_entry_uses_flutter_opaque_default() {
    // Flutter's `OverlayEntry` defaults are `opaque: false` and
    // `maintainState: false` (`overlay.dart:119-120`): a portal's
    // separate overlay child must not claim occlusion on its own
    // (WP-23-4/OV-01 removed the hardcoded `opaque: true`).
    let mut app = test_app();
    let portal = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new()
            .maintain_state(true)
            .separate_overlay_child(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let child = children_of(&app, portal)[0];
    let entry = app.world().entity(child).get::<OverlayEntry>().unwrap();
    assert!(
        !entry.opaque,
        "portal overlay child defaults to opaque: false"
    );
    assert!(entry.maintain_state);
}
