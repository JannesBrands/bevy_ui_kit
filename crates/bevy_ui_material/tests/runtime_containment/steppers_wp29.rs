//! md-nav WP-29-1 (NAV-05) stepper content/config acceptance tests.
//!
//! Flutter references inline: `Step.content` as a widget
//! (`stepper.dart:148`), `onStepTapped` gate (`:217, 865, 888`),
//! `elevation`/`margin`/`stepIconMargin`/`headerPadding`/`contentPadding`
//! (`:221-231, 442, 522, 768, 792-800, 881, 893-917, 947-949`).

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::unwrap_used
)]

use super::common::{click_pointer, spawn_ui, test_app, test_app_containment};
use super::subtree;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::{Node, Text};
use bevy::ui::{UiRect, Val};
use bevy::ui_widgets::Button;

use bevy_ui_material::components::containment::{
    Md3Step, Md3StepContent, Md3StepHeader, Md3StepTapped, Md3Stepper, Md3StepperAxis,
    Md3StepperScrollView, Md3StepperState, STEPPER_HORIZONTAL_HEADER_HEIGHT_DP,
};
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};

fn scroll_view_of(app: &App, stepper: Entity) -> Entity {
    subtree(app, stepper)
        .into_iter()
        .find(|entity| app.world().get::<Md3StepperScrollView>(*entity).is_some())
        .expect("stepper scroll view")
}

fn child_with_header(app: &App, parent: Entity, index: usize) -> Entity {
    subtree(app, parent)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3StepHeader>(*entity)
                .is_some_and(|header| header.0 == index)
        })
        .expect("step header")
}

fn child_with_body(app: &App, parent: Entity, index: usize) -> Entity {
    subtree(app, parent)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3StepContent>(*entity)
                .is_some_and(|content| content.0 == index)
        })
        .expect("step body")
}

fn node(app: &App, entity: Entity) -> Node {
    app.world().get::<Node>(entity).expect("node").clone()
}

fn observe_step_tapped(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<usize>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3StepTapped>| {
            sink.lock().expect("step tap log").push(event.index);
        });
    events
}

#[test]
fn wp29_stepper_entity_content_slot_mounts_entity_and_keeps_its_node() {
    // Flutter `Step.content` is a Widget (`stepper.dart:148`); the crate's
    // entity slot reparents the host entity under the body slot with its
    // own `Node` untouched (WP-29-1, NAV-05).
    let mut app = test_app_containment(Duration::ZERO);
    let custom = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(120.0),
            height: Val::Px(40.0),
            ..Node::default()
        })
        .id();
    let stepper = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .show_controls(false)
            .step(Md3Step::new("One").content(custom).active(true))
            .step(Md3Step::new("Two").content("Second"))
            .spawn(parent, theme)
    });

    let body = child_with_body(&app, stepper, 0);
    assert_eq!(
        app.world()
            .get::<ChildOf>(custom)
            .expect("custom entity reparented")
            .parent(),
        body,
        "entity content mounts under the step body slot"
    );
    let custom_node = node(&app, custom);
    assert_eq!(custom_node.width, Val::Px(120.0));
    assert_eq!(custom_node.height, Val::Px(40.0));
    let body_node = node(&app, body);
    assert_eq!(body_node.height, Val::Auto);
    assert_eq!(
        subtree(&app, body)
            .into_iter()
            .filter(|entity| app
                .world()
                .get::<Text>(*entity)
                .is_some_and(|text| text.0 == "Second"))
            .count(),
        0,
        "plain second-step text stays out of the first body"
    );
    let second_body = child_with_body(&app, stepper, 1);
    assert!(
        subtree(&app, second_body).into_iter().any(|entity| {
            app.world()
                .get::<Text>(entity)
                .is_some_and(|text| text.0 == "Second")
        }),
        "plain-text steps still render their text body"
    );

    // Horizontal panels use the same entity slot.
    let horizontal_custom = app.world_mut().spawn(Node::default()).id();
    let horizontal = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .axis(Md3StepperAxis::Horizontal)
            .show_controls(false)
            .step(
                Md3Step::new("H")
                    .content_entity(horizontal_custom)
                    .active(true),
            )
            .spawn(parent, theme)
    });
    let horizontal_body = child_with_body(&app, horizontal, 0);
    assert_eq!(
        app.world()
            .get::<ChildOf>(horizontal_custom)
            .expect("horizontal entity reparented")
            .parent(),
        horizontal_body
    );
}

#[test]
fn wp29_stepper_config_paddings_margin_icon_margin_and_elevation() {
    let mut app = test_app_containment(Duration::ZERO);
    let vertical = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .show_controls(false)
            .margin_dp(12.0)
            .step_icon_margin_dp(4.0)
            .header_padding_dp(10.0)
            .content_padding_dp(16.0)
            .step(Md3Step::new("One").content("Body").active(true))
            .spawn(parent, theme)
    });

    // `margin` maps onto the root node margin.
    assert_eq!(
        node(&app, vertical).margin,
        UiRect::all(Val::Px(12.0)),
        "Stepper.margin lands on the root node"
    );

    // `headerPadding` pads the vertical header (horizontal default 24 dp
    // replaced by the 10 dp horizontal override).
    let header = child_with_header(&app, vertical, 0);
    let header_node = node(&app, header);
    assert_eq!(
        header_node.padding,
        UiRect::axes(Val::Px(10.0), Val::ZERO),
        "headerPadding override lands on the header node"
    );

    // `stepIconMargin` replaces the default 8 dp vertical marker margin.
    let marker_column = super::common::children_of(&app, header)[0];
    let marker = super::common::children_of(&app, marker_column)[1];
    assert_eq!(
        node(&app, marker).margin,
        UiRect::all(Val::Px(4.0)),
        "stepIconMargin pads the marker wrapper"
    );

    // `contentPadding` keeps its four edges and adds
    // `stepIconMargin.left` to the vertical start edge
    // (`stepper.dart:792-800`).
    let body = child_with_body(&app, vertical, 0);
    assert_eq!(
        node(&app, body).padding,
        UiRect::new(Val::Px(20.0), Val::Px(16.0), Val::Px(16.0), Val::Px(16.0),),
        "contentPadding + stepIconMargin.left"
    );

    // Horizontal header uses Flutter's default 2 dp Material elevation.
    let horizontal = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .axis(Md3StepperAxis::Horizontal)
            .show_controls(false)
            .step(Md3Step::new("One").content("Body").active(true))
            .spawn(parent, theme)
    });
    let header_row = super::common::children_of(&app, horizontal)[0];
    assert_eq!(
        node(&app, header_row).height,
        Val::Px(STEPPER_HORIZONTAL_HEADER_HEIGHT_DP)
    );
    let default_elevation = app
        .world()
        .get::<ThemeElevation>(header_row)
        .expect("horizontal header Material elevation");
    assert_eq!(default_elevation.dp(), 2.0);

    // Explicit elevation/headerPadding/stepIconMargin on the horizontal
    // layout.
    let custom = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .axis(Md3StepperAxis::Horizontal)
            .show_controls(false)
            .elevation(ElevationLevel::Level3)
            .header_padding_dp(8.0)
            .step_icon_margin_dp(4.0)
            .step(Md3Step::new("One").content("Body").active(true))
            .spawn(parent, theme)
    });
    let row = super::common::children_of(&app, custom)[0];
    assert_eq!(
        node(&app, row).padding,
        UiRect::axes(Val::Px(8.0), Val::ZERO)
    );
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(row)
            .expect("explicit elevation")
            .level,
        ElevationLevel::Level3
    );
    let horizontal_header = child_with_header(&app, custom, 0);
    let header_children = super::common::children_of(&app, horizontal_header);
    let icon_column = header_children[0];
    let marker = super::common::children_of(&app, icon_column)[0];
    assert_eq!(node(&app, marker).margin, UiRect::all(Val::Px(4.0)));
    let title = header_children[1];
    assert_eq!(
        node(&app, title).margin,
        UiRect::all(Val::Px(4.0)),
        "horizontal title padding follows stepIconMargin"
    );
}

#[test]
fn wp29_stepper_on_step_tapped_gate_disables_header_interaction() {
    // Flutter wires the header tap only through `onStepTapped`
    // (`stepper.dart:865, 888`); the gate drops the crate's button /
    // focus / event contract from every header.
    let mut app = test_app();
    let gated = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .on_step_tapped(false)
            .show_controls(false)
            .step(Md3Step::new("One").content("Body"))
            .step(Md3Step::new("Two").content("Body 2"))
            .spawn(parent, theme)
    });
    let tapped = observe_step_tapped(&mut app, gated);
    let list = scroll_view_of(&app, gated);
    let header = child_with_header(&app, gated, 1);
    assert!(
        app.world().get::<Button>(header).is_none(),
        "gated header carries no Button"
    );
    assert!(
        app.world().get::<TabIndex>(header).is_none(),
        "gated header is not tab-focusable"
    );
    assert!(
        super::common::children_of(&app, list).contains(&header),
        "header stays mounted in the vertical list"
    );
    click_pointer(&mut app, header);
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3StepperState>(gated)
            .expect("stepper state")
            .current_step,
        0,
        "gated header click does not move the stepper"
    );
    assert!(tapped.lock().expect("step tap log").is_empty());

    // Default keeps the crate's event-based tap contract.
    let open = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .show_controls(false)
            .step(Md3Step::new("One").content("Body"))
            .step(Md3Step::new("Two").content("Body 2"))
            .spawn(parent, theme)
    });
    let open_header = child_with_header(&app, open, 1);
    assert!(app.world().get::<Button>(open_header).is_some());
    let open_taps = observe_step_tapped(&mut app, open);
    click_pointer(&mut app, open_header);
    assert_eq!(
        app.world()
            .get::<Md3StepperState>(open)
            .expect("stepper state")
            .current_step,
        1
    );
    assert_eq!(open_taps.lock().expect("step tap log").as_slice(), &[1]);
}
