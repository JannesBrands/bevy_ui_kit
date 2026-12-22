//! WP-23-5 semantics tests (SEM-01/SEM-02): passthrough nodes on
//! nodeless ancestors of semantic nodes (so an excluded subtree
//! really prunes instead of resurfacing under the window), and the
//! widget-semantics defaults (`Semantics` builder `container: false`,
//! `explicit_child_nodes` merge stops, `exclude_semantics` hidden
//! publication, `block_user_actions` action masking), against the
//! Flutter references (`semantics.dart:2893` node tree assembly,
//! `basic.dart:4290,4308,4383,7878-7879` widget defaults,
//! `basic.dart:8067-8126` Block/Exclude wrappers).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use accesskit::{Action, Role};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, Node, UiGlobalTransform};
use bevy_a11y::AccessibilityNode;
use bevy_ui_foundation::{
    ExcludeSemantics, ExcludeSemanticsNode, MergeSemantics, ParentElement, Semantics,
    SemanticsPassthroughNode, SemanticsProperties,
};

use common::{children_of, spawn_root, test_app};

/// Simulates the `bevy_winit` tree rule (`bevy_a11y` docs): a node's
/// presented parent is its immediate ECS parent when that parent
/// carries an `AccessibilityNode`; otherwise the node lands directly
/// under the window and the chain ends.
fn accessible_chain(app: &bevy::app::App, entity: Entity) -> Vec<Entity> {
    let mut chain = vec![entity];
    let mut current = entity;
    while let Some(child_of) = app.world().get::<ChildOf>(current) {
        let parent = child_of.parent();
        if app.world().get::<AccessibilityNode>(parent).is_none() {
            break;
        }
        chain.push(parent);
        current = parent;
    }
    chain
}

fn chain_has_hidden(app: &bevy::app::App, entity: Entity) -> bool {
    accessible_chain(app, entity).iter().any(|&ancestor| {
        app.world()
            .get::<AccessibilityNode>(ancestor)
            .is_some_and(|node| node.is_hidden())
    })
}

fn spawn_plain(app: &mut bevy::app::App, parent: Entity) -> Entity {
    app.world_mut()
        .spawn((Node::default(), ChildOf(parent)))
        .id()
}

#[test]
fn exclude_through_nodeless_wrapper_prunes_button() {
    // SEM-01 (basic.dart:8105-8126 `ExcludeSemantics`): through a
    // nodeless intermediate entity the Button must not resurface
    // unhidden directly under the window — the wrapper carries a
    // hidden passthrough node, so the button's presented chain runs
    // into the hidden exclude root.
    let mut app = test_app();
    let root = spawn_root(&mut app, ExcludeSemantics::new());
    let wrapper = spawn_plain(&mut app, root);
    let button = app
        .world_mut()
        .spawn((
            Node::default(),
            ChildOf(wrapper),
            SemanticsProperties::new(Role::Button).label("Save"),
        ))
        .id();
    app.update();

    let passthrough = app
        .world()
        .get::<AccessibilityNode>(wrapper)
        .expect("nodeless wrapper gains a passthrough node");
    assert_eq!(passthrough.role(), Role::Unknown);
    assert!(passthrough.is_hidden(), "passthrough under Exclude hides");
    assert!(
        app.world()
            .get::<SemanticsPassthroughNode>(wrapper)
            .is_some()
    );

    let chain = accessible_chain(&app, button);
    assert_eq!(
        chain,
        vec![button, wrapper, root],
        "button nests under wrapper and exclude root, not the window"
    );
    assert!(
        chain_has_hidden(&app, button),
        "chain prunes at the exclude root"
    );

    // Toggling the exclusion off exposes the whole chain again.
    app.world_mut()
        .get_mut::<ExcludeSemanticsNode>(root)
        .unwrap()
        .excluding = false;
    app.update();
    let passthrough = app.world().get::<AccessibilityNode>(wrapper).unwrap();
    assert!(!passthrough.is_hidden(), "passthrough visible again");
    assert!(!chain_has_hidden(&app, button));
}

#[test]
fn passthrough_on_plain_ancestors_and_cleanup_on_removal() {
    // SEM-01: every nodeless ancestor of a semantic node gains an
    // `Unknown` passthrough (with layout bounds where present);
    // when the last semantic descendant goes away, the passthrough
    // marker and node are removed again.
    let mut app = test_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let wrapper = app
        .world_mut()
        .spawn((
            Node::default(),
            ComputedNode {
                size: Vec2::new(80.0, 40.0),
                ..ComputedNode::default()
            },
            UiGlobalTransform::from_translation(Vec2::new(200.0, 150.0)),
            ChildOf(root),
        ))
        .id();
    let button = app
        .world_mut()
        .spawn((
            Node::default(),
            ChildOf(wrapper),
            SemanticsProperties::new(Role::Button).label("Save"),
        ))
        .id();
    app.update();

    for ancestor in [root, wrapper] {
        let node = app
            .world()
            .get::<AccessibilityNode>(ancestor)
            .expect("plain ancestor gains a passthrough node");
        assert_eq!(node.role(), Role::Unknown);
        assert!(!node.is_hidden());
        assert!(
            app.world()
                .get::<SemanticsPassthroughNode>(ancestor)
                .is_some()
        );
    }
    let bounds = app
        .world()
        .get::<AccessibilityNode>(wrapper)
        .unwrap()
        .bounds()
        .expect("passthrough publishes layout bounds");
    assert_eq!(
        (bounds.x0, bounds.y0, bounds.x1, bounds.y1),
        (-40.0, -20.0, 40.0, 20.0)
    );
    assert_eq!(accessible_chain(&app, button), vec![button, wrapper, root]);

    app.world_mut()
        .entity_mut(button)
        .remove::<SemanticsProperties>();
    app.update();
    app.update();
    for ancestor in [root, wrapper] {
        assert!(
            app.world()
                .get::<SemanticsPassthroughNode>(ancestor)
                .is_none(),
            "stale passthrough marker removed"
        );
        assert!(
            app.world().get::<AccessibilityNode>(ancestor).is_none(),
            "stale passthrough node removed"
        );
    }
}

#[test]
fn foreign_node_on_passthrough_container_is_kept_and_marker_released() {
    // SEM-01 ownership: the passthrough marker only claims the plain
    // `Unknown` node the sync itself writes. A real node another system
    // (or the host) puts on the container must be kept, and the marker
    // released instead of the node being reset to `Unknown`.
    let mut app = test_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let wrapper = app
        .world_mut()
        .spawn((
            Node::default(),
            ComputedNode {
                size: Vec2::new(80.0, 40.0),
                ..ComputedNode::default()
            },
            UiGlobalTransform::default(),
            ChildOf(root),
        ))
        .id();
    app.world_mut().spawn((
        Node::default(),
        ChildOf(wrapper),
        SemanticsProperties::new(Role::Button).label("Save"),
    ));
    app.update();
    assert!(
        app.world()
            .get::<SemanticsPassthroughNode>(wrapper)
            .is_some(),
        "nodeless container starts as a passthrough"
    );

    // Geometry updates of a genuine passthrough still land.
    app.world_mut()
        .get_mut::<ComputedNode>(wrapper)
        .expect("computed node")
        .size = Vec2::new(120.0, 60.0);
    app.update();
    let bounds = app
        .world()
        .get::<AccessibilityNode>(wrapper)
        .expect("passthrough node")
        .bounds()
        .expect("bounds");
    assert_eq!(
        (bounds.x0, bounds.y0, bounds.x1, bounds.y1),
        (-60.0, -30.0, 60.0, 30.0),
        "live layout changes still update the passthrough bounds"
    );

    // Another writer claims the node: the sync must stand down.
    let mut foreign = accesskit::Node::new(Role::Dialog);
    foreign.set_label("mine");
    app.world_mut()
        .entity_mut(wrapper)
        .insert(AccessibilityNode(foreign));
    app.update();

    assert!(
        app.world()
            .get::<SemanticsPassthroughNode>(wrapper)
            .is_none(),
        "the marker is released when the node is no longer ours"
    );
    let node = app
        .world()
        .get::<AccessibilityNode>(wrapper)
        .expect("foreign node kept");
    assert_eq!(node.role(), Role::Dialog, "foreign role is not overwritten");
    assert_eq!(node.label(), Some("mine"), "foreign label is kept");
}

#[test]
fn semantic_ancestor_keeps_own_node_without_passthrough_marker() {
    // SEM-01 ownership: an ancestor carrying its own semantics keeps
    // its real node (no `Unknown` replacement, no marker); only the
    // nodeless ancestor above it gains a passthrough.
    let mut app = test_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let group = app
        .world_mut()
        .spawn((
            Node::default(),
            ChildOf(root),
            SemanticsProperties::new(Role::Group).label("screen"),
        ))
        .id();
    let button = app
        .world_mut()
        .spawn((
            Node::default(),
            ChildOf(group),
            SemanticsProperties::new(Role::Button).label("Save"),
        ))
        .id();
    app.update();

    let group_node = app.world().get::<AccessibilityNode>(group).unwrap();
    assert_eq!(group_node.role(), Role::Group);
    assert_eq!(group_node.label(), Some("screen"));
    assert!(app.world().get::<SemanticsPassthroughNode>(group).is_none());
    assert!(app.world().get::<SemanticsPassthroughNode>(root).is_some());
    assert_eq!(accessible_chain(&app, button), vec![button, group, root]);
}

#[test]
fn exclude_semantics_property_prunes_through_nodeless_wrapper() {
    // SEM-02 (`excludeSemantics`, basic.dart:4308): a properties node
    // with the flag publishes hidden and prunes its subtree through
    // the passthrough chain exactly like the `ExcludeSemantics`
    // wrapper component.
    let mut app = test_app();
    let root = app
        .world_mut()
        .spawn((
            Node::default(),
            SemanticsProperties::new(Role::Group)
                .label("hidden root")
                .exclude_semantics(true),
        ))
        .id();
    let wrapper = spawn_plain(&mut app, root);
    let button = app
        .world_mut()
        .spawn((
            Node::default(),
            ChildOf(wrapper),
            SemanticsProperties::new(Role::Button).label("Save"),
        ))
        .id();
    app.update();

    let root_node = app.world().get::<AccessibilityNode>(root).unwrap();
    assert!(
        root_node.is_hidden(),
        "exclude_semantics node publishes hidden"
    );
    let wrapper_node = app.world().get::<AccessibilityNode>(wrapper).unwrap();
    assert!(wrapper_node.is_hidden(), "passthrough below it hides too");
    assert_eq!(accessible_chain(&app, button), vec![button, wrapper, root]);
    assert!(chain_has_hidden(&app, button));
}

#[test]
fn block_user_actions_keeps_only_focus_and_scroll_into_view() {
    // SEM-02 (`blockUserActions`, basic.dart:4383,
    // semantics.dart:157-159): user actions are masked off, the node
    // stays AT-focusable and scrollable-into-view.
    let mut app = test_app();
    let slider = app
        .world_mut()
        .spawn(
            SemanticsProperties::slider("Volume", 2.5, 0.0, 10.0)
                .block_user_actions(true)
                .long_press_action(),
        )
        .id();
    let button = app
        .world_mut()
        .spawn(
            SemanticsProperties::new(Role::Button)
                .label("Save")
                .block_user_actions(true)
                .expanded(false),
        )
        .id();
    app.update();

    let slider_node = app.world().get::<AccessibilityNode>(slider).unwrap();
    assert!(slider_node.supports_action(Action::Focus));
    assert!(slider_node.supports_action(Action::ScrollIntoView));
    assert!(!slider_node.supports_action(Action::Click));
    assert!(!slider_node.supports_action(Action::Increment));
    assert!(!slider_node.supports_action(Action::Decrement));
    assert!(!slider_node.supports_action(Action::SetValue));
    assert!(!slider_node.supports_action(Action::CustomAction));

    let button_node = app.world().get::<AccessibilityNode>(button).unwrap();
    assert!(button_node.supports_action(Action::Focus));
    assert!(!button_node.supports_action(Action::Click));
    assert!(
        !button_node.supports_action(Action::Expand),
        "blocked expand withheld"
    );
}

#[test]
fn explicit_child_nodes_stops_the_merge_walk() {
    // SEM-02 (`explicitChildNodes`, basic.dart:4290): a merge walk
    // merges the explicit node's own properties but does not descend
    // into its children — they stay explicit, visible nodes.
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        MergeSemantics::new().label("Trip").child(
            Semantics::new(
                SemanticsProperties::new(Role::Label)
                    .label("Holder")
                    .explicit_child_nodes(true),
            )
            .child(Semantics::new(
                SemanticsProperties::new(Role::Button).label("Save"),
            )),
        ),
    );
    app.update();

    let node = app.world().get::<AccessibilityNode>(root).unwrap();
    assert_eq!(
        node.label(),
        Some("Trip\nHolder"),
        "explicit node itself merges"
    );
    let holder = children_of(&app, root)[0];
    let button = children_of(&app, holder)[0];
    let button_node = app.world().get::<AccessibilityNode>(button).unwrap();
    assert!(
        !button_node.is_hidden(),
        "explicit child stays a visible node"
    );
    assert_eq!(button_node.label(), Some("Save"));
}

#[test]
fn explicit_child_nodes_boundary_blocks_upward_annotation_merge() {
    // SEM-02: a boundary with `explicitChildNodes` cannot absorb
    // `container: false` annotations (Flutter `absorb` asserts
    // `!explicitChildNodes`, semantics.dart:7062) — the annotation
    // keeps its standalone node.
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        Semantics::new(SemanticsProperties::new(Role::Group).label("Boundary"))
            .container(true)
            .explicit_child_nodes(true)
            .child(Semantics::new(
                SemanticsProperties::new(Role::Label)
                    .label("Note")
                    .container(false),
            )),
    );
    app.update();

    let node = app.world().get::<AccessibilityNode>(root).unwrap();
    assert_eq!(
        node.label(),
        Some("Boundary"),
        "annotation did not merge upward"
    );
    let annotation = children_of(&app, root)[0];
    let annotation_node = app.world().get::<AccessibilityNode>(annotation).unwrap();
    assert!(
        !annotation_node.is_hidden(),
        "annotation keeps its own node"
    );
    assert_eq!(annotation_node.label(), Some("Note"));
}

#[test]
fn semantics_builder_defaults_container_false_component_new_stays_true() {
    // SEM-02 (basic.dart:7878-7879): Flutter's `Semantics` widget
    // defaults `container: false`; the properties component
    // constructor keeps `true` for direct component/preset use.
    assert!(SemanticsProperties::new(Role::Button).container);
    assert!(SemanticsProperties::default().container);

    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        Semantics::new(SemanticsProperties::new(Role::Label).label("Note")),
    );
    let properties = app.world().get::<SemanticsProperties>(root).unwrap();
    assert!(!properties.container, "builder forces the widget default");

    let boundary = spawn_root(
        &mut app,
        Semantics::new(SemanticsProperties::new(Role::Button).label("Save")).container(true),
    );
    let properties = app.world().get::<SemanticsProperties>(boundary).unwrap();
    assert!(properties.container, "builder opt-in restores the boundary");
}

#[test]
fn blocked_child_merges_without_user_actions() {
    // SEM-02 merge: a blocked source's user actions must not surface
    // on the merged root (its label/role still merge).
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        MergeSemantics::new().child(Semantics::new(
            SemanticsProperties::slider("Level", 5.0, 0.0, 10.0).block_user_actions(true),
        )),
    );
    app.update();

    let node = app.world().get::<AccessibilityNode>(root).unwrap();
    assert_eq!(node.label(), Some("Level"));
    assert!(node.supports_action(Action::Focus));
    assert!(node.supports_action(Action::ScrollIntoView));
    assert!(!node.supports_action(Action::Click));
    assert!(!node.supports_action(Action::Increment));
    assert!(!node.supports_action(Action::SetValue));
}
