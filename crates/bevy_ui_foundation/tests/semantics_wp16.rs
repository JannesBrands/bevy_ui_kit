//! WP-16 semantics sync tests (found-motion WP-16, SEM-04..SEM-07):
//! properties-level merge (incl. nested frame-sync and
//! `container: false` upward annotations), runtime
//! exclude/block toggles with removal cleanup, bounds and RTL text
//! direction publication from layout, the announce TTL override,
//! read-only advertisement gating, and the sequential-focus anchor.
//! The scroll-side WP-16 tests live in `semantics.rs` next to the
//! scroll action harness.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use accesskit::{Action, Live, NodeId, Role, TreeId};
use bevy::a11y::ActionRequest;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, InlineDirection, Node, UiGlobalTransform};
use bevy_a11y::AccessibilityNode;
use bevy_ui_foundation::{
    AnnounceOverride, BlockSemantics, BlockSemanticsNode, ExcludeSemantics, ExcludeSemanticsNode,
    FocusId, FocusScopeState, FormFieldState, MergeSemantics, ParentElement, Semantics,
    SemanticsProperties, announce,
};
use std::cell::RefCell;
use std::sync::Once;

use common::{children_of, spawn_root, test_app, tick};

const fn action_request(entity: Entity, action: Action) -> ActionRequest {
    ActionRequest(accesskit::ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: NodeId(entity.to_bits()),
        data: None,
    })
}

thread_local! {
    /// Warnings logged on the current test thread (tests run in
    /// parallel, so a global sink would mix their records).
    static CAPTURED_WARNINGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Records every `log` record at warn level or below into the current
/// thread's [`CAPTURED_WARNINGS`].
struct WarningCapture;

impl log::Log for WarningCapture {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Warn
    }

    fn log(&self, record: &log::Record) {
        if record.level() <= log::Level::Warn {
            CAPTURED_WARNINGS.with(|warnings| {
                warnings.borrow_mut().push(record.args().to_string());
            });
        }
    }

    fn flush(&self) {}
}

/// Installs the warning logger once, then returns the warnings `run`
/// produced on this thread.
fn captured_warnings(run: impl FnOnce()) -> Vec<String> {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        log::set_logger(&WarningCapture).expect("install the warning capture logger");
        log::set_max_level(log::LevelFilter::Warn);
    });
    CAPTURED_WARNINGS.with(|warnings| warnings.borrow_mut().clear());
    run();
    CAPTURED_WARNINGS.with(|warnings| warnings.borrow().clone())
}

// --- WP-16: merge properties, exclude/block toggles, bounds, announce TTL ---

#[test]
fn merge_carries_child_value_and_actions_onto_the_root() {
    // SEM-04: descendant values/flags/actions merge into the root node
    // (Flutter `getSemanticsData` merge), not just labels.
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        MergeSemantics::new().label("Trip").child(Semantics::new(
            SemanticsProperties::slider("Level", 5.0, 0.0, 10.0).checked(accesskit::Toggled::True),
        )),
    );
    app.update();

    let node = app.world().get::<AccessibilityNode>(root).unwrap();
    assert_eq!(node.label(), Some("Trip\nLevel"));
    assert_eq!(
        node.numeric_value(),
        Some(5.0),
        "child value survives merge"
    );
    assert_eq!(
        node.toggled(),
        Some(accesskit::Toggled::True),
        "child flag survives merge"
    );
    assert!(
        node.supports_action(Action::Increment),
        "child ranged action is advertised on the merged root"
    );
    assert!(node.supports_action(Action::SetValue));
}

#[test]
fn nested_merge_is_frame_synchronous() {
    // SEM-04: deepest-first processing means ONE update already shows
    // the fully merged outer label (no one-frame lag through the
    // inner root).
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        MergeSemantics::new()
            .label("outer")
            .child(MergeSemantics::new().label("inner").child(Semantics::new(
                SemanticsProperties::new(Role::Label).label("leaf"),
            ))),
    );
    app.update();

    let node = app.world().get::<AccessibilityNode>(root).unwrap();
    assert_eq!(
        node.label(),
        Some("outer\ninner\nleaf"),
        "inner merge must be visible in the same frame"
    );
    let inner = children_of(&app, root)[0];
    let inner_node = app.world().get::<AccessibilityNode>(inner).unwrap();
    assert!(inner_node.is_hidden(), "inner root hides under the outer");
    assert_eq!(inner_node.label(), Some("inner\nleaf"));
}

#[test]
fn removing_merge_marker_unhides_descendants() {
    // SEM-04 cleanup: removing `MergeSemantics` restores the
    // descendants and the root's own label instead of hiding forever.
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        // `container(true)`: with the WP-23-5 builder default
        // (`container: false`) the child would upward-merge into the
        // root again once the merge marker is gone.
        MergeSemantics::new().label("Trip").child(
            Semantics::new(SemanticsProperties::new(Role::Label).label("fast")).container(true),
        ),
    );
    app.update();
    let child = children_of(&app, root)[0];
    assert!(
        app.world()
            .get::<AccessibilityNode>(child)
            .is_some_and(|node| node.is_hidden())
    );

    app.world_mut()
        .entity_mut(root)
        .remove::<bevy_ui_foundation::MergeSemanticsNode>();
    app.update();

    assert!(
        !app.world()
            .get::<AccessibilityNode>(child)
            .is_some_and(|node| node.is_hidden()),
        "descendant unhidden after marker removal"
    );
    let node = app.world().get::<AccessibilityNode>(root).unwrap();
    assert_eq!(node.label(), Some("Trip"), "root label restored to its own");
}

#[test]
fn exclude_toggle_at_runtime_hides_and_restores_subtree() {
    // SEM-04: `excluding` is a live component toggle, not spawn-only.
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        ExcludeSemantics::new().child(Semantics::new(
            SemanticsProperties::new(Role::Button).label("Hidden"),
        )),
    );
    app.update();
    assert!(
        app.world()
            .get::<AccessibilityNode>(root)
            .is_some_and(|node| node.is_hidden())
    );

    app.world_mut()
        .get_mut::<ExcludeSemanticsNode>(root)
        .unwrap()
        .excluding = false;
    app.update();
    assert!(
        !app.world()
            .get::<AccessibilityNode>(root)
            .is_some_and(|node| node.is_hidden()),
        "toggling excluding=false exposes the subtree again"
    );

    app.world_mut()
        .get_mut::<ExcludeSemanticsNode>(root)
        .unwrap()
        .excluding = true;
    app.update();
    assert!(
        app.world()
            .get::<AccessibilityNode>(root)
            .is_some_and(|node| node.is_hidden()),
        "toggling back hides again"
    );
}

#[test]
fn block_semantics_hides_earlier_siblings_only() {
    // SEM-04/BlockSemantics (basic.dart:8067): nodes painted before
    // the blocker under the same parent are hidden; the blocker and
    // later siblings stay exposed; unblocking restores.
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        Semantics::new(SemanticsProperties::new(Role::Group).label("screen"))
            .child(Semantics::new(
                SemanticsProperties::new(Role::Button).label("behind"),
            ))
            .child(BlockSemantics::new())
            .child(Semantics::new(
                SemanticsProperties::new(Role::Button).label("front"),
            )),
    );
    app.update();

    let children = children_of(&app, root);
    assert_eq!(children.len(), 3);
    let (behind, blocker, front) = (children[0], children[1], children[2]);
    assert!(
        app.world()
            .get::<AccessibilityNode>(behind)
            .is_some_and(|node| node.is_hidden()),
        "earlier sibling blocked"
    );
    assert!(
        app.world()
            .get::<AccessibilityNode>(front)
            .is_none_or(|node| !node.is_hidden()),
        "later sibling untouched"
    );

    app.world_mut()
        .get_mut::<BlockSemanticsNode>(blocker)
        .unwrap()
        .blocking = false;
    app.update();
    assert!(
        !app.world()
            .get::<AccessibilityNode>(behind)
            .is_some_and(|node| node.is_hidden()),
        "unblocking restores the earlier sibling"
    );
}

#[test]
fn removing_semantics_properties_removes_the_node() {
    // SEM-04 stale-node cleanup: the `on_remove` hook takes the
    // synced node with the properties.
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn(SemanticsProperties::new(Role::Button).label("Save"))
        .id();
    app.update();
    assert!(app.world().get::<AccessibilityNode>(entity).is_some());

    app.world_mut()
        .entity_mut(entity)
        .remove::<SemanticsProperties>();
    app.update();
    assert!(
        app.world().get::<AccessibilityNode>(entity).is_none(),
        "no stale node after properties removal"
    );
}

#[test]
fn despawning_semantics_properties_queues_no_failing_command() {
    // Despawning runs both the remove and despawn hooks; removing the node
    // from an already-despawned entity logs a warning per command. Only the
    // remove hook (with a silent removal) may remain.
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn(SemanticsProperties::new(Role::Button).label("Save"))
        .id();
    app.update();
    assert!(app.world().get::<AccessibilityNode>(entity).is_some());

    let warnings = captured_warnings(|| {
        app.world_mut().entity_mut(entity).despawn();
        app.update();
    });
    assert!(
        warnings.is_empty(),
        "despawning a semantic entity must not queue failing commands, got {warnings:?}"
    );

    // Removing the properties from a living entity still removes the node.
    let living = app
        .world_mut()
        .spawn(SemanticsProperties::new(Role::Button).label("Keep"))
        .id();
    app.update();
    assert!(app.world().get::<AccessibilityNode>(living).is_some());
    app.world_mut()
        .entity_mut(living)
        .remove::<SemanticsProperties>();
    app.update();
    assert!(
        app.world().get::<AccessibilityNode>(living).is_none(),
        "removing live properties still removes the synced node"
    );
}

#[test]
fn container_false_annotation_merges_upward_into_boundary() {
    // SEM-04: a `container: false` annotation merges its label/value
    // into the nearest boundary ancestor and hides its own node
    // (Flutter `Semantics(container: false)` annotation absorb).
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        Semantics::new(SemanticsProperties::new(Role::Group).label("Boundary"))
            // WP-23-5/SEM-02: the `Semantics` builder defaults to
            // `container: false` (Flutter's widget default); a
            // boundary opts back in explicitly.
            .container(true)
            .child(
            Semantics::new(
                SemanticsProperties::new(Role::Label)
                    .label("Note")
                    .value("extra")
                    .container(false),
            ),
        ),
    );
    app.update();

    let node = app.world().get::<AccessibilityNode>(root).unwrap();
    assert_eq!(node.label(), Some("Boundary\nNote"));
    assert_eq!(
        node.value(),
        Some("extra"),
        "annotation value merged upward"
    );
    let child = children_of(&app, root)[0];
    assert!(
        app.world()
            .get::<AccessibilityNode>(child)
            .is_some_and(|node| node.is_hidden()),
        "annotation node hidden after upward merge"
    );
}

#[test]
fn bounds_publish_from_computed_node_and_global_transform() {
    // SEM-05: the sync writes Bevy-scheme bounds (local centred
    // physical rect) + parent-relative transform from
    // `ComputedNode`/`UiGlobalTransform`; with no accessible parent
    // the accumulated window rect is centre ± half size.
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn((
            SemanticsProperties::new(Role::Button).label("Save"),
            ComputedNode {
                size: Vec2::new(80.0, 40.0),
                ..ComputedNode::default()
            },
            UiGlobalTransform::from_translation(Vec2::new(200.0, 150.0)),
        ))
        .id();
    app.update();

    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    let bounds = node.bounds().expect("bounds published from layout");
    assert_eq!(bounds.x0, -40.0);
    assert_eq!(bounds.y0, -20.0);
    assert_eq!(bounds.x1, 40.0);
    assert_eq!(bounds.y1, 20.0);
    // No accessible parent: the transform carries the global centre,
    // so the tree-accumulated window rect is centre ± half size.
    let transform = node.transform().expect("global transform published");
    let coeffs = transform.as_coeffs();
    assert_eq!((coeffs[4], coeffs[5]), (200.0, 150.0));
    assert_eq!((bounds.x0 + 200.0, bounds.y0 + 150.0), (160.0, 130.0));
    assert_eq!((bounds.x1 + 200.0, bounds.y1 + 150.0), (240.0, 170.0));
}

#[test]
fn rtl_layout_context_publishes_right_to_left_text_direction() {
    // SEM-05: unset property text direction derives from the nearest
    // `Node.direction` in the layout context.
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn((
            Node {
                direction: InlineDirection::Rtl,
                ..Node::default()
            },
            SemanticsProperties::new(Role::Label).label("مرحبا"),
        ))
        .id();
    app.update();
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(
        node.text_direction(),
        Some(accesskit::TextDirection::RightToLeft)
    );

    // An explicit property wins over the layout context.
    let entity = app
        .world_mut()
        .spawn((
            Node {
                direction: InlineDirection::Rtl,
                ..Node::default()
            },
            SemanticsProperties::new(Role::Label)
                .label("hello")
                .text_direction(accesskit::TextDirection::LeftToRight),
        ))
        .id();
    app.update();
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(
        node.text_direction(),
        Some(accesskit::TextDirection::LeftToRight),
        "explicit property beats layout context"
    );
}

#[test]
fn announce_expires_and_restores_label_after_ttl() {
    // SEM-06: the announcement is a TTL live override; expiry restores
    // the properties label/live, and an empty message never clears.
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<bevy::time::Time<bevy::time::Virtual>>()
        .set_max_delta(std::time::Duration::from_secs(60));
    let entity = app
        .world_mut()
        .spawn(
            SemanticsProperties::new(Role::Status)
                .label("Saved")
                .live(Live::Polite),
        )
        .id();
    app.update();

    {
        let mut commands = app.world_mut().commands();
        announce(&mut commands, entity, "", Live::Assertive);
    }
    app.update();
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(node.label(), Some("Saved"), "empty announcement is a no-op");
    assert_eq!(node.live(), Some(Live::Polite));

    {
        let mut commands = app.world_mut().commands();
        announce(&mut commands, entity, "Created", Live::Assertive);
    }
    app.update();
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(node.label(), Some("Created"));
    assert!(app.world().get::<AnnounceOverride>(entity).is_some());

    tick(&mut app, 3.1);
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(node.label(), Some("Saved"), "TTL expiry restores the label");
    assert_eq!(node.live(), Some(Live::Polite));
    assert!(
        app.world().get::<AnnounceOverride>(entity).is_none(),
        "override removed on expiry"
    );
}

#[test]
fn read_only_field_advertises_no_set_value_on_the_node() {
    // SEM-07 integration: the form bridge mirrors read_only and the
    // node withholds the editing actions (selection review remains).
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn((
            FormFieldState::new("name", "Your name")
                .with_value("Ada")
                .read_only(true),
            SemanticsProperties::text_field("Name"),
        ))
        .id();
    app.update();
    app.update();

    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert!(node.is_read_only());
    assert!(!node.supports_action(Action::SetValue));
    assert!(!node.supports_action(Action::ReplaceSelectedText));
    assert!(node.supports_action(Action::SetTextSelection));
    assert_eq!(
        node.character_lengths(),
        &[1, 1, 1],
        "bridge publishes per-grapheme lengths for the value"
    );
    let selection = node.text_selection().expect("caret selection published");
    assert_eq!(selection.anchor.character_index, 3);
    assert_eq!(selection.focus.character_index, 3);
}

#[test]
fn sequential_focus_anchor_action_records_starting_point() {
    // SEM-05: honouring the anchor action records the entity's focus
    // ID on the scope; the next sequential Tab resumes after it.
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<FocusScopeState>()
        .register("before");
    app.world_mut()
        .resource_mut::<FocusScopeState>()
        .register("anchor");
    app.world_mut()
        .resource_mut::<FocusScopeState>()
        .register("after");
    let entity = app
        .world_mut()
        .spawn((
            FocusId("anchor".to_owned()),
            SemanticsProperties::new(Role::Button)
                .label("Anchor")
                .sequential_focus_anchor(true),
        ))
        .id();
    app.update();
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert!(node.supports_action(Action::SetSequentialFocusNavigationStartingPoint));

    app.world_mut().write_message(action_request(
        entity,
        Action::SetSequentialFocusNavigationStartingPoint,
    ));
    app.update();

    let mut scope = app.world().resource::<FocusScopeState>().clone();
    assert_eq!(
        scope.sequential_focus_starting_point.as_deref(),
        Some("anchor")
    );
    assert_eq!(
        scope.focus_next(),
        Some("after"),
        "Tab resumes after anchor"
    );
}

/// Bug 2 regression (blocked semantics re-write every frame): while a
/// blocker stays active, idle frames must not clear and re-hide the
/// blocked sibling's node again. Observed through Bevy change
/// detection (`Changed<AccessibilityNode>`): on the old code the sync
/// drained and re-hid the sibling every frame, bumping its change
/// tick each frame; the diffing sync writes only the difference, so
/// idle frames leave the node untouched. Two simultaneous blockers
/// keep the sibling hidden until both lift.
#[test]
fn block_semantics_idle_frames_do_not_rewrite_and_multi_blocker_holds() {
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        Semantics::new(SemanticsProperties::new(Role::Group).label("screen"))
            .child(Semantics::new(
                SemanticsProperties::new(Role::Button).label("behind"),
            ))
            .child(BlockSemantics::new())
            .child(BlockSemantics::new())
            .child(Semantics::new(
                SemanticsProperties::new(Role::Button).label("front"),
            )),
    );

    // Change-detection probe created before the first sync frame.
    let mut changed = app
        .world_mut()
        .query_filtered::<Entity, bevy::ecs::query::Changed<AccessibilityNode>>();
    let _ = changed.iter(app.world()).count();

    app.update();
    let children = children_of(&app, root);
    assert_eq!(children.len(), 4);
    let (behind, blocker_a, blocker_b, _front) =
        (children[0], children[1], children[2], children[3]);
    assert!(
        app.world()
            .get::<AccessibilityNode>(behind)
            .is_some_and(|node| node.is_hidden()),
        "earlier sibling blocked by both blockers"
    );
    // Drain the creation/hide changes of the first frame.
    let _ = changed.iter(app.world()).count();

    // Idle frames with both blockers still active: no re-write.
    app.update();
    app.update();
    let rewritten = changed
        .iter(app.world())
        .filter(|&entity| entity == behind)
        .count();
    assert_eq!(
        rewritten, 0,
        "blocked sibling node must not be rewritten on idle frames"
    );
    assert!(
        app.world()
            .get::<AccessibilityNode>(behind)
            .is_some_and(|node| node.is_hidden()),
        "sibling stays hidden while both blockers block"
    );

    // Lifting the first blocker alone keeps the sibling hidden (the
    // second blocker still blocks it).
    app.world_mut()
        .get_mut::<BlockSemanticsNode>(blocker_a)
        .unwrap()
        .blocking = false;
    app.update();
    assert!(
        app.world()
            .get::<AccessibilityNode>(behind)
            .is_some_and(|node| node.is_hidden()),
        "second blocker keeps the sibling hidden"
    );

    // Lifting the last blocker exposes it again.
    app.world_mut()
        .get_mut::<BlockSemanticsNode>(blocker_b)
        .unwrap()
        .blocking = false;
    app.update();
    assert!(
        !app.world()
            .get::<AccessibilityNode>(behind)
            .is_some_and(|node| node.is_hidden()),
        "sibling exposed once no blocker remains"
    );
}
