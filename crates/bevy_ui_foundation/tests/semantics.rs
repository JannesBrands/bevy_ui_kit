//! Semantics surface tests (WP-11): `SemanticsProperties` syncs onto
//! AccessKit nodes, the action-request dispatch table emits the
//! `Semantics*` events with parsed payloads, `announce` writes
//! label/live, `ExcludeSemantics` hides without layout change, and
//! `MergeSemantics` concatenates descendant labels and hides children.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use accesskit::{Action, ActionData, Live, NodeId, Point, Role, ScrollHint, ScrollUnit, TreeId};
use bevy::a11y::ActionRequest;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, Display, InlineDirection, Node, UiGlobalTransform};
use bevy_a11y::AccessibilityNode;
use bevy_ui_foundation::{
    ExcludeSemantics, FormFieldState, IntoUiElement, MergeSemantics, ParentElement, ScrollView,
    ScrollViewState, Semantics, SemanticsCollapse, SemanticsCustomAction, SemanticsDecrement,
    SemanticsExpand, SemanticsIncrement, SemanticsProperties, SemanticsScrollIntoView,
    SemanticsSetValue, UiText, announce,
};

use common::{children_of, scroll_test_app, spawn_root, test_app, test_app_with_ui, tick};

/// Captured `Semantics*` dispatch events, one vec per event type.
#[derive(Resource, Default)]
struct Captured {
    increments: Vec<(Entity, Option<f64>)>,
    decrements: Vec<(Entity, Option<f64>)>,
    set_values: Vec<(Entity, Option<f64>, Option<String>)>,
    scroll_into_views: Vec<(Entity, Option<ScrollHint>)>,
    expands: Vec<Entity>,
    collapses: Vec<Entity>,
    custom_actions: Vec<(Entity, i32)>,
}

fn capture_app() -> bevy::app::App {
    let mut app = test_app();
    app.init_resource::<Captured>();
    app.add_observer(
        |event: On<SemanticsIncrement>, mut captured: ResMut<Captured>| {
            captured.increments.push((event.entity, event.value));
        },
    );
    app.add_observer(
        |event: On<SemanticsDecrement>, mut captured: ResMut<Captured>| {
            captured.decrements.push((event.entity, event.value));
        },
    );
    app.add_observer(
        |event: On<SemanticsSetValue>, mut captured: ResMut<Captured>| {
            captured
                .set_values
                .push((event.entity, event.numeric_value, event.text_value.clone()));
        },
    );
    app.add_observer(
        |event: On<SemanticsScrollIntoView>, mut captured: ResMut<Captured>| {
            captured.scroll_into_views.push((event.entity, event.hint));
        },
    );
    app.add_observer(
        |event: On<SemanticsExpand>, mut captured: ResMut<Captured>| {
            captured.expands.push(event.entity);
        },
    );
    app.add_observer(
        |event: On<SemanticsCollapse>, mut captured: ResMut<Captured>| {
            captured.collapses.push(event.entity);
        },
    );
    app.add_observer(
        |event: On<SemanticsCustomAction>, mut captured: ResMut<Captured>| {
            captured
                .custom_actions
                .push((event.entity, event.action_id));
        },
    );
    app
}

const fn action_request(entity: Entity, action: Action, data: Option<ActionData>) -> ActionRequest {
    ActionRequest(accesskit::ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: NodeId(entity.to_bits()),
        data,
    })
}

#[test]
fn increment_on_slider_entity_triggers_event_with_payload() {
    let mut app = capture_app();
    let slider = spawn_root(
        &mut app,
        Semantics::new(SemanticsProperties::slider("Volume", 5.0, 0.0, 10.0)),
    );

    app.world_mut().write_message(action_request(
        slider,
        Action::Increment,
        Some(ActionData::NumericValue(7.5)),
    ));
    app.update();

    let increments = &app.world().resource::<Captured>().increments;
    assert_eq!(increments.len(), 1, "exactly one increment must fire");
    assert_eq!(increments[0].0, slider);
    assert!(
        increments[0]
            .1
            .is_some_and(|value| (value - 7.5).abs() < f64::EPSILON),
        "the numeric payload must reach the event"
    );
}

#[test]
fn dispatch_table_emits_events_with_parsed_payloads() {
    let mut app = capture_app();
    let entity = app.world_mut().spawn_empty().id();
    for request in [
        action_request(entity, Action::Decrement, None),
        action_request(
            entity,
            Action::SetValue,
            Some(ActionData::NumericValue(3.0)),
        ),
        action_request(
            entity,
            Action::SetValue,
            Some(ActionData::Value("hello".into())),
        ),
        action_request(
            entity,
            Action::ScrollIntoView,
            Some(ActionData::ScrollHint(ScrollHint::BottomEdge)),
        ),
        action_request(entity, Action::Expand, None),
        action_request(entity, Action::Collapse, None),
        action_request(
            entity,
            Action::CustomAction,
            Some(ActionData::CustomAction(4)),
        ),
    ] {
        app.world_mut().write_message(request);
    }
    app.update();

    let captured = app.world().resource::<Captured>();
    assert_eq!(captured.decrements, [(entity, None)]);
    assert_eq!(
        captured.set_values,
        [
            (entity, Some(3.0), None),
            (entity, None, Some("hello".to_owned())),
        ]
    );
    assert_eq!(
        captured.scroll_into_views,
        [(entity, Some(ScrollHint::BottomEdge))]
    );
    assert_eq!(captured.expands, [entity]);
    assert_eq!(captured.collapses, [entity]);
    assert_eq!(captured.custom_actions, [(entity, 4)]);
}

#[test]
fn malformed_payloads_and_unsupported_actions_are_dropped() {
    let mut app = capture_app();
    let entity = app.world_mut().spawn_empty().id();
    for request in [
        // SetValue/CustomAction without their required payloads.
        action_request(entity, Action::SetValue, None),
        action_request(
            entity,
            Action::SetValue,
            Some(ActionData::NumericValue(f64::NAN)),
        ),
        action_request(entity, Action::CustomAction, None),
        // Still unsupported by the foundation dispatch.
        action_request(entity, Action::Blur, None),
        action_request(entity, Action::ShowContextMenu, None),
    ] {
        app.world_mut().write_message(request);
    }
    app.update();

    let captured = app.world().resource::<Captured>();
    assert_eq!(captured.increments.len(), 0);
    assert_eq!(captured.decrements.len(), 0);
    assert_eq!(captured.set_values.len(), 0);
    assert_eq!(captured.scroll_into_views.len(), 0);
    assert_eq!(captured.expands.len(), 0);
    assert_eq!(captured.collapses.len(), 0);
    assert_eq!(captured.custom_actions.len(), 0);
}

#[test]
fn semantics_properties_produce_node_with_label_and_live_and_sync_changes() {
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn(
            SemanticsProperties::new(Role::Status)
                .label("Saved")
                .live(Live::Polite),
        )
        .id();
    app.update();

    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(node.role(), Role::Status);
    assert_eq!(node.label(), Some("Saved"));
    assert_eq!(node.live(), Some(Live::Polite));

    app.world_mut()
        .get_mut::<SemanticsProperties>(entity)
        .unwrap()
        .label = Some("Deleted".to_owned());
    app.update();

    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(node.label(), Some("Deleted"), "property changes re-sync");
}

#[test]
fn semantics_builder_spawns_node_with_properties_and_children() {
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        Semantics::new(SemanticsProperties::new(Role::Button).label("Save")).child(Semantics::new(
            SemanticsProperties::new(Role::Label).label("icon"),
        )),
    );

    // The builder inserts the node at spawn time (before any sync run).
    let node = app.world().get::<AccessibilityNode>(root).unwrap();
    assert_eq!(node.role(), Role::Button);
    assert_eq!(node.label(), Some("Save"));
    assert_eq!(children_of(&app, root).len(), 1);
}

#[test]
fn announce_sets_label_and_live_politeness() {
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn(
            SemanticsProperties::new(Role::Status)
                .label("old")
                .live(Live::Polite),
        )
        .id();
    app.update();

    {
        let mut commands = app.world_mut().commands();
        announce(&mut commands, entity, "Created", Live::Assertive);
    }
    app.update();

    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(node.label(), Some("Created"));
    assert_eq!(node.live(), Some(Live::Assertive));
}

#[test]
fn exclude_wrapper_hides_node_while_layout_stays() {
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        ExcludeSemantics::new().child(Semantics::new(
            SemanticsProperties::new(Role::Button).label("Hidden"),
        )),
    );
    app.update();

    let node = app.world().get::<AccessibilityNode>(root).unwrap();
    assert!(node.is_hidden(), "excluded root must be hidden");
    let layout = app.world().get::<Node>(root).unwrap();
    assert_ne!(
        layout.display,
        Display::None,
        "excluding semantics must not change layout"
    );
    assert_eq!(children_of(&app, root).len(), 1, "child stays spawned");
}

#[test]
fn merge_concatenates_descendant_labels_and_hides_children() {
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        MergeSemantics::new()
            .label("Trip")
            .child(Semantics::new(
                SemanticsProperties::new(Role::Label).label("fast"),
            ))
            .child(Semantics::new(
                SemanticsProperties::new(Role::Label).label("red"),
            )),
    );
    app.update();

    let node = app.world().get::<AccessibilityNode>(root).unwrap();
    assert_eq!(
        node.label(),
        Some("Trip\nfast\nred"),
        "own label precedes concatenated descendant labels"
    );
    assert!(!node.is_hidden(), "the merged root stays exposed");

    let children = children_of(&app, root);
    assert_eq!(children.len(), 2);
    for child in children {
        let child_node = app.world().get::<AccessibilityNode>(child).unwrap();
        assert!(child_node.is_hidden(), "merged children must be hidden");
    }
}

#[test]
fn merge_text_fallback_merges_once_under_labelled_ancestor() {
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        MergeSemantics::new()
            .child(
                Semantics::new(SemanticsProperties::new(Role::Button).label("Save"))
                    .child(UiText::new("Save")),
            )
            .child(UiText::new("later")),
    );
    app.update();

    let node = app.world().get::<AccessibilityNode>(root).unwrap();
    assert_eq!(
        node.label(),
        Some("Save\nlater"),
        "the labelled ancestor's text must not merge twice, plain text merges once"
    );
}

// --- Scroll actions (found-scroll-sliver WP-7 completion) ---

/// Vertical scroll app: root viewport 300×200, content 300×1000
/// (max offset 800), plus a direct child target.
fn vertical_scroll_app() -> (bevy::app::App, Entity, Entity) {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let child = app.world_mut().commands().spawn(ChildOf(root)).id();
    app.world_mut().flush();
    (app, root, child)
}

fn scroll_offset(app: &bevy::app::App, root: Entity) -> Vec2 {
    app.world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .offset
}

fn dispatch_scroll(
    app: &mut bevy::app::App,
    entity: Entity,
    action: Action,
    data: Option<ActionData>,
) {
    app.world_mut()
        .write_message(action_request(entity, action, data));
    app.update();
}

fn finish_scroll_animation(app: &mut bevy::app::App) {
    tick(app, 0.06);
    tick(app, 0.06);
}

#[test]
fn set_scroll_offset_jumps_root_axis_masked_and_clamped() {
    // Flutter `scrollToOffset` (scrollable.dart:1701-1708): absolute
    // jump, axis component only — the vertical view ignores x, and
    // the landing offset clamps to max 1000 - 200 = 800.
    let (mut app, root, _child) = vertical_scroll_app();
    dispatch_scroll(
        &mut app,
        root,
        Action::SetScrollOffset,
        Some(ActionData::SetScrollOffset(Point::new(999.0, 300.0))),
    );
    app.update();
    let offset = scroll_offset(&app, root);
    assert!((offset.x - 0.0).abs() < 1e-3, "x masked on vertical view");
    assert!(
        (offset.y - 300.0).abs() < 1e-3,
        "jump lands at 300, got {offset:?}"
    );

    dispatch_scroll(
        &mut app,
        root,
        Action::SetScrollOffset,
        Some(ActionData::SetScrollOffset(Point::new(0.0, 5_000.0))),
    );
    app.update();
    let offset = scroll_offset(&app, root);
    assert!(
        (offset.y - 800.0).abs() < 1e-3,
        "clamped to max 800, got {offset:?}"
    );
}

#[test]
fn set_scroll_offset_on_descendant_jumps_nearest_root() {
    let (mut app, root, child) = vertical_scroll_app();
    dispatch_scroll(
        &mut app,
        child,
        Action::SetScrollOffset,
        Some(ActionData::SetScrollOffset(Point::new(0.0, 120.0))),
    );
    app.update();
    let offset = scroll_offset(&app, root);
    assert!(
        (offset.y - 120.0).abs() < 1e-3,
        "ancestor root jumped, got {offset:?}"
    );
}

#[test]
fn scroll_directions_step_page_then_item() {
    // Page step = 0.8 × viewport 200 = 160 (Flutter kScrollFactor /
    // ScrollAction page); item step = 50 px line.
    let (mut app, root, _child) = vertical_scroll_app();

    dispatch_scroll(&mut app, root, Action::ScrollDown, None);
    finish_scroll_animation(&mut app);
    assert!(
        (scroll_offset(&app, root).y - 160.0).abs() < 1e-3,
        "ScrollDown page +160"
    );

    dispatch_scroll(
        &mut app,
        root,
        Action::ScrollDown,
        Some(ActionData::ScrollUnit(ScrollUnit::Item)),
    );
    finish_scroll_animation(&mut app);
    assert_eq!(scroll_offset(&app, root).y, 210.0, "ScrollDown item +50");

    dispatch_scroll(&mut app, root, Action::ScrollUp, None);
    finish_scroll_animation(&mut app);
    assert!(
        (scroll_offset(&app, root).y - 50.0).abs() < 1e-3,
        "ScrollUp page -160"
    );

    dispatch_scroll(
        &mut app,
        root,
        Action::ScrollUp,
        Some(ActionData::ScrollUnit(ScrollUnit::Item)),
    );
    finish_scroll_animation(&mut app);
    assert!(
        scroll_offset(&app, root).y.abs() < 1e-3,
        "ScrollUp item -50 to start"
    );

    // Horizontal actions are masked out on a vertical-only view.
    dispatch_scroll(
        &mut app,
        root,
        Action::ScrollLeft,
        Some(ActionData::ScrollUnit(ScrollUnit::Page)),
    );
    finish_scroll_animation(&mut app);
    assert_eq!(
        scroll_offset(&app, root),
        Vec2::ZERO,
        "ScrollLeft masked out"
    );
}

#[test]
fn scroll_right_left_step_horizontal_root() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::horizontal()
            .extents(Vec2::new(200.0, 300.0), Vec2::new(1_000.0, 300.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    dispatch_scroll(&mut app, root, Action::ScrollRight, None);
    finish_scroll_animation(&mut app);
    assert!(
        (scroll_offset(&app, root).x - 160.0).abs() < 1e-3,
        "ScrollRight page +160"
    );

    dispatch_scroll(
        &mut app,
        root,
        Action::ScrollLeft,
        Some(ActionData::ScrollUnit(ScrollUnit::Item)),
    );
    finish_scroll_animation(&mut app);
    assert!(
        (scroll_offset(&app, root).x - 110.0).abs() < 1e-3,
        "ScrollLeft item -50"
    );

    dispatch_scroll(&mut app, root, Action::ScrollDown, None);
    finish_scroll_animation(&mut app);
    assert_eq!(
        scroll_offset(&app, root),
        Vec2::new(110.0, 0.0),
        "ScrollDown masked out"
    );
}

#[test]
fn scroll_to_point_animates_content_point_to_viewport_start() {
    // Documented mapping (a11y module docs): the payload point is in
    // root content coordinates; scrolling puts it at the viewport
    // start — 400 lands at offset 400, animated over 100 ms.
    let (mut app, root, child) = vertical_scroll_app();
    dispatch_scroll(
        &mut app,
        child,
        Action::ScrollToPoint,
        Some(ActionData::ScrollToPoint(Point::new(0.0, 400.0))),
    );
    finish_scroll_animation(&mut app);
    assert!(
        (scroll_offset(&app, root).y - 400.0).abs() < 1e-3,
        "point at viewport start"
    );

    dispatch_scroll(
        &mut app,
        root,
        Action::ScrollToPoint,
        Some(ActionData::ScrollToPoint(Point::new(0.0, 9_999.0))),
    );
    finish_scroll_animation(&mut app);
    assert!(
        (scroll_offset(&app, root).y - 800.0).abs() < 1e-3,
        "clamped to max 800"
    );
}

#[test]
fn scroll_actions_without_root_or_with_bad_payloads_are_noops() {
    let (mut app, root, _child) = vertical_scroll_app();
    let orphan = app.world_mut().spawn_empty().id();
    for request in [
        action_request(
            orphan,
            Action::SetScrollOffset,
            Some(ActionData::SetScrollOffset(Point::new(0.0, 300.0))),
        ),
        action_request(orphan, Action::ScrollDown, None),
        action_request(
            orphan,
            Action::ScrollToPoint,
            Some(ActionData::ScrollToPoint(Point::new(0.0, 300.0))),
        ),
        // Bad payloads on a real root drop too.
        action_request(
            root,
            Action::SetScrollOffset,
            Some(ActionData::SetScrollOffset(Point::new(f64::NAN, 300.0))),
        ),
        action_request(root, Action::ScrollToPoint, None),
        action_request(
            root,
            Action::SetScrollOffset,
            Some(ActionData::Value("x".into())),
        ),
    ] {
        app.world_mut().write_message(request);
    }
    app.update();
    finish_scroll_animation(&mut app);
    assert_eq!(
        scroll_offset(&app, root),
        Vec2::ZERO,
        "everything dropped/no-op"
    );
}

#[test]
fn scroll_root_node_advertises_the_mapped_scroll_actions() {
    let (mut app, root, _child) = vertical_scroll_app();
    app.update();
    let node = app.world().entity(root).get::<AccessibilityNode>().unwrap();
    assert!(node.0.supports_action(Action::SetScrollOffset));
    assert!(node.0.supports_action(Action::ScrollToPoint));
    assert!(node.0.supports_action(Action::ScrollDown));
    assert!(node.0.supports_action(Action::ScrollUp));
    assert!(
        !node.0.supports_action(Action::ScrollLeft),
        "cross-axis pair withheld"
    );
}

#[test]
fn scroll_props_and_actions_survive_properties_rewrite_on_scroll_root() {
    // WP-25-9/SEM-04: a scroll root carrying `SemanticsProperties`
    // must keep the scroll sync's properties/actions when the
    // properties sync rewrites its node (the scroll sync runs in
    // `Update`, the properties sync later in `PostUpdate` — the
    // rewrite previously dropped scroll_y/scroll_y_max and the
    // scroll actions for that frame's publication).
    let (mut app, root, _child) = vertical_scroll_app();
    app.update();

    let node_label_and_scroll = |app: &bevy::app::App| {
        let node = app.world().entity(root).get::<AccessibilityNode>().unwrap();
        (
            node.0.label().map(str::to_owned),
            node.0.scroll_y(),
            node.0.scroll_y_max(),
            node.0.supports_action(Action::SetScrollOffset)
                && node.0.supports_action(Action::ScrollToPoint)
                && node.0.supports_action(Action::ScrollDown)
                && node.0.supports_action(Action::ScrollUp),
        )
    };

    app.world_mut()
        .entity_mut(root)
        .insert(SemanticsProperties::new(Role::ScrollView).label("List"));
    app.update();
    assert_eq!(
        node_label_and_scroll(&app),
        (Some("List".to_owned()), Some(0.0), Some(800.0), true),
        "properties rewrite keeps scroll actions and extents (1000 - 200)"
    );

    // Move the view, then rewrite the properties again: the live
    // scroll position must survive alongside the new label.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, 120.0);
    app.update();
    assert_eq!(
        node_label_and_scroll(&app).1,
        Some(120.0),
        "scroll sync publishes the settled offset"
    );

    app.world_mut()
        .entity_mut(root)
        .get_mut::<SemanticsProperties>()
        .unwrap()
        .label = Some("Renamed".to_owned());
    app.update();
    assert_eq!(
        node_label_and_scroll(&app),
        (Some("Renamed".to_owned()), Some(120.0), Some(800.0), true),
        "label rewrite must not drop scroll props/actions"
    );
}

// --- Form-field bridge + sync gating (WP-15, SEM-02/SEM-03) ---

#[test]
fn form_field_bridge_publishes_value_and_state_onto_the_node() {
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
    assert_eq!(node.value(), Some("Ada"));
    assert!(node.is_read_only(), "bridge mirrors read_only (SEM-02)");
    assert_eq!(node.label(), Some("Name"), "host label untouched");

    // A later field change republishes through bridge + properties
    // sync in the same frame (bridge is ordered before the sync).
    app.world_mut()
        .get_mut::<FormFieldState>(entity)
        .unwrap()
        .set_value("Grace");
    app.update();
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(node.value(), Some("Grace"), "field edits reach the node");
}

#[test]
fn form_field_bridge_never_publishes_a_masked_secret() {
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn((
            FormFieldState::new("pass", "")
                .with_value("hunter2")
                .masked(true),
            SemanticsProperties::text_field("Password"),
        ))
        .id();
    app.update();
    app.update();

    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_ne!(
        node.value(),
        Some("hunter2"),
        "obscured values publish their masked display text only"
    );
}

#[test]
fn sync_pauses_in_windowed_apps_until_accessibility_is_requested() {
    // WP-15 gating: with a primary window present and
    // `AccessibilityRequested` still false, the foundation sync must
    // not build nodes; once AT requests accessibility it resumes.
    let mut app = test_app();
    app.world_mut().spawn(bevy::window::PrimaryWindow);
    let entity = app
        .world_mut()
        .spawn(SemanticsProperties::new(Role::Button).label("Save"))
        .id();
    app.update();
    assert!(
        app.world().get::<AccessibilityNode>(entity).is_none(),
        "windowed + not requested: sync is gated"
    );

    app.world_mut()
        .resource_mut::<bevy::a11y::AccessibilityRequested>()
        .set(true);
    app.update();
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(node.label(), Some("Save"), "requested: sync resumes");
}

#[test]
fn disabled_node_keeps_scroll_into_view_without_click() {
    // SEM-03: Flutter `showOnScreen` is not enabled-gated.
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn(
            SemanticsProperties::new(Role::Button)
                .label("Off")
                .disabled(true),
        )
        .id();
    app.update();

    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert!(node.is_disabled());
    assert!(!node.supports_action(Action::Click));
    assert!(
        node.supports_action(Action::ScrollIntoView),
        "disabled nodes still advertise ScrollIntoView"
    );
}

// --- WP-5/A-08: PostLayout re-assert against `button_changed` ---

#[test]
fn switch_properties_keep_role_across_changed_widgets_button() {
    // WP-5 acceptance: a `Button` entity carrying
    // `SemanticsProperties(Role::Switch)` keeps the Switch role after
    // `Changed<Button>`. Upstream's fight is simulated by overwriting
    // the node with a plain Button node, then re-inserting the
    // widgets `Button` (the component every foundation/design surface
    // spawns — its required node is `Role::Button`).
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn((
            bevy::ui_widgets::Button,
            SemanticsProperties::new(Role::Switch)
                .checked(accesskit::Toggled::True)
                .label("Light"),
        ))
        .id();
    app.update();
    app.update();
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(node.role(), Role::Switch);
    assert_eq!(node.toggled(), Some(accesskit::Toggled::True));

    // Simulate the upstream rewrite, then re-insert `Button`.
    app.world_mut()
        .entity_mut(entity)
        .insert(AccessibilityNode(accesskit::Node::new(Role::Button)));
    app.world_mut()
        .entity_mut(entity)
        .insert(bevy::ui_widgets::Button);
    app.update();
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(
        node.role(),
        Role::Switch,
        "properties sync re-asserts after PostLayout"
    );
    assert_eq!(node.toggled(), Some(accesskit::Toggled::True));
    assert_eq!(node.label(), Some("Light"));
}

#[test]
fn switch_properties_win_against_required_button_node_with_ui_plugin() {
    // With the real `UiPlugin` present, spawning the widgets `Button`
    // inserts its required `Role::Button` node; the properties sync
    // (PostUpdate, after PostLayout) must replace it with the Switch
    // node in the same frame. Bevy's legacy `button_changed`
    // projection targets only the deprecated `bevy_ui::Button` type
    // (private to `bevy_ui`), which no surface in this workspace
    // spawns; the ordering still puts this sync last for it on
    // spawn/properties-change frames.
    let mut app = test_app_with_ui();
    let root = app.world_mut().spawn(Node::default()).id();
    let entity = app
        .world_mut()
        .spawn((
            ChildOf(root),
            bevy::ui_widgets::Button,
            SemanticsProperties::new(Role::Switch)
                .checked(accesskit::Toggled::True)
                .label("Light"),
        ))
        .id();
    app.update();
    app.update();
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(
        node.role(),
        Role::Switch,
        "Switch wins over the required Button node"
    );
    assert_eq!(node.toggled(), Some(accesskit::Toggled::True));
    assert_eq!(node.label(), Some("Light"));

    // Simulate an upstream rewrite to a Button node, then re-insert
    // `Button`: the `Changed<Button>` re-assert restores the role.
    app.world_mut()
        .entity_mut(entity)
        .insert(AccessibilityNode(accesskit::Node::new(Role::Button)));
    app.world_mut()
        .entity_mut(entity)
        .insert(bevy::ui_widgets::Button);
    app.update();
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    assert_eq!(node.role(), Role::Switch);
    assert_eq!(node.label(), Some("Light"));
}

#[test]
fn rtl_scroll_root_swaps_left_and_right_actions() {
    // SEM-05: in RTL layout `ScrollRight` steps the offset back
    // (reading-direction right), mirroring Flutter's directionality-
    // aware scroll semantics.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::horizontal()
            .extents(Vec2::new(200.0, 300.0), Vec2::new(1_000.0, 300.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.world_mut().entity_mut(root).insert(Node {
        direction: InlineDirection::Rtl,
        ..Node::default()
    });
    app.world_mut().flush();

    dispatch_scroll(
        &mut app,
        root,
        Action::SetScrollOffset,
        Some(ActionData::SetScrollOffset(Point::new(300.0, 0.0))),
    );
    app.update();
    assert_eq!(scroll_offset(&app, root).x, 300.0);

    // Page step = 0.8 × 200 = 160; RTL ScrollRight goes backwards.
    dispatch_scroll(&mut app, root, Action::ScrollRight, None);
    finish_scroll_animation(&mut app);
    assert_eq!(
        scroll_offset(&app, root).x,
        140.0,
        "RTL ScrollRight decreases the offset"
    );
}

#[test]
fn scroll_to_point_converts_window_point_with_root_geometry() {
    // SEM-05: with root geometry the platform window point converts
    // to content coordinates (window − root origin + offset); the
    // root viewport origin here is (100, 100), so window y=500 lands
    // the content point 400 at the viewport start.
    let (mut app, root, _child) = vertical_scroll_app();
    app.world_mut().entity_mut(root).insert((
        ComputedNode {
            size: Vec2::new(300.0, 200.0),
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_translation(Vec2::new(250.0, 200.0)),
    ));
    app.world_mut().flush();

    dispatch_scroll(
        &mut app,
        root,
        Action::ScrollToPoint,
        Some(ActionData::ScrollToPoint(Point::new(100.0, 500.0))),
    );
    finish_scroll_animation(&mut app);
    assert!(
        (scroll_offset(&app, root).y - 400.0).abs() < 1e-3,
        "window point converted via root origin, got {:?}",
        scroll_offset(&app, root)
    );
}
