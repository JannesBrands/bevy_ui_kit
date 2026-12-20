//! md-nav WP-31 (NAV-02) stepper configuration acceptance tests.
//!
//! Flutter references inline: `StepStyle` (`stepper.dart:1051-1094`),
//! `Stepper.connectorColor` (`:360, 472-478`), `stepIconWidth` /
//! `stepIconHeight` (`:226-227, 373-377` with the `24..=80` asserts at
//! `:234-241`), `clipBehavior` (`:229, 382-389`), and widget-valued
//! `Step.title` / `Step.subtitle` (`:146-147, 156-162`).

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::unwrap_used
)]

use super::common::{children_of, spawn_ui, test_app_containment};
use super::subtree;

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::{Node, Text};
use bevy::text::TextColor;
use bevy::ui::{BackgroundColor, BorderRadius, Overflow, Val};

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::containment::{
    Md3Step, Md3StepContent, Md3StepHeader, Md3StepStyle, Md3Stepper, Md3StepperAxis,
    Md3StepperClipBehavior, Md3StepperConfiguration,
};
use bevy_ui_material::foundations::state_property::Md3StateProperty;
use bevy_ui_material::foundations::theme::Md3Theme;

fn header_of(app: &App, stepper: Entity, index: usize) -> Entity {
    subtree(app, stepper)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3StepHeader>(*entity)
                .is_some_and(|header| header.0 == index)
        })
        .expect("step header")
}

fn body_of(app: &App, stepper: Entity, index: usize) -> Entity {
    subtree(app, stepper)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3StepContent>(*entity)
                .is_some_and(|content| content.0 == index)
        })
        .expect("step body")
}

/// Marker node of vertical step `index`: header -> marker column ->
/// [upper connector, marker, lower connector].
fn vertical_marker(app: &App, stepper: Entity, index: usize) -> (Entity, Entity) {
    let header = header_of(app, stepper, index);
    let column = children_of(app, header)[0];
    let parts = children_of(app, column);
    (column, parts[1])
}

fn text_of(app: &App, root: Entity, text: &str) -> Entity {
    subtree(app, root)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Text>(*entity)
                .is_some_and(|value| value.0 == text)
        })
        .expect("text node")
}

#[test]
fn wp31_stepper_step_style_paints_marker_title_and_carries_on_header() {
    let scheme = Md3Theme::default().color_scheme();
    let mut app = test_app_containment(Duration::ZERO);
    let style = Md3StepStyle::new()
        .color(SemanticToken::Tertiary)
        .index_color(SemanticToken::OnTertiary)
        .title_color(SemanticToken::Error)
        .shape_radius_dp(2.0);
    let stepper = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .show_controls(false)
            .step(
                Md3Step::new("Address")
                    .content("Street")
                    .active(true)
                    .style(style),
            )
            .step(Md3Step::new("Payment").content("Card"))
            .spawn(parent, theme)
    });

    // The resolved per-step style rides on the header and the marker.
    let header = header_of(&app, stepper, 0);
    assert_eq!(
        app.world().get::<Md3StepStyle>(header),
        Some(&style),
        "StepStyle lands on the step header"
    );
    let (_column, marker) = vertical_marker(&app, stepper, 0);
    assert_eq!(app.world().get::<Md3StepStyle>(marker), Some(&style));

    // `StepStyle.color` paints the marker circle; `shape_radius_dp`
    // overrides its corner radius; the index ink follows `index_color`.
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(marker)
            .expect("marker fill")
            .0,
        scheme.color(SemanticToken::Tertiary)
    );
    let marker_node = app.world().get::<Node>(marker).expect("marker node");
    assert_eq!(
        marker_node.border_radius,
        BorderRadius::all(Val::Px(2.0)),
        "StepStyle shape radius lands on the marker node"
    );
    let index_text = text_of(&app, marker, "1");
    assert_eq!(
        app.world()
            .get::<TextColor>(index_text)
            .expect("index ink")
            .0,
        scheme.color(SemanticToken::OnTertiary)
    );

    // `title_color` paints the header title ink.
    let title = text_of(&app, header, "Address");
    assert_eq!(
        app.world().get::<TextColor>(title).expect("title ink").0,
        scheme.color(SemanticToken::Error),
        "StepStyle title colour lands on the title text"
    );
}

#[test]
fn wp31_stepper_connector_property_icon_size_and_clip_behavior() {
    let scheme = Md3Theme::default().color_scheme();
    let mut app = test_app_containment(Duration::ZERO);
    let stepper = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .show_controls(false)
            .connector_color_property(
                Md3StateProperty::new()
                    .with_selected(SemanticToken::Tertiary)
                    .with_disabled(SemanticToken::Error),
            )
            .step_icon_size_dp(32.0)
            .clip_behavior(Md3StepperClipBehavior::HardEdge)
            .step(Md3Step::new("One").content("First").active(true))
            .step(Md3Step::new("Two").content("Second"))
            .spawn(parent, theme)
    });

    // The resolved configuration is inspectable on the root.
    let configuration = app
        .world()
        .get::<Md3StepperConfiguration>(stepper)
        .expect("stepper configuration");
    assert_eq!(
        configuration.connector_token(true),
        Some(SemanticToken::Tertiary),
        "active segments resolve the selected connector entry"
    );
    assert_eq!(
        configuration.connector_token(false),
        Some(SemanticToken::Error),
        "inactive segments resolve the disabled connector entry"
    );
    assert_eq!(configuration.resolved_icon_width_dp(), 32.0);
    assert_eq!(configuration.resolved_icon_height_dp(), 32.0);
    assert_eq!(
        configuration.clip_behavior,
        Md3StepperClipBehavior::HardEdge
    );

    // The icon box constraints size the marker node and its column.
    let (column, marker) = vertical_marker(&app, stepper, 0);
    assert_eq!(
        app.world().get::<Node>(marker).expect("marker node").width,
        Val::Px(32.0)
    );
    assert_eq!(
        app.world().get::<Node>(marker).expect("marker node").height,
        Val::Px(32.0)
    );
    assert_eq!(
        app.world()
            .get::<Node>(column)
            .expect("marker column")
            .width,
        Val::Px(32.0)
    );

    // Connector segments paint the resolved property: below the active
    // marker is selected (tertiary), above it is disabled (error).
    let segments = children_of(&app, column);
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(segments[0])
            .expect("upper connector")
            .0,
        scheme.color(SemanticToken::Error)
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(segments[2])
            .expect("lower connector")
            .0,
        scheme.color(SemanticToken::Tertiary)
    );

    // `clipBehavior: hardEdge` clips the expanded active body; the
    // collapsed inactive body clips regardless.
    assert_eq!(
        app.world()
            .get::<Node>(body_of(&app, stepper, 0))
            .expect("active body")
            .overflow,
        Overflow::clip()
    );
    assert_eq!(
        app.world()
            .get::<Node>(body_of(&app, stepper, 1))
            .expect("inactive body")
            .overflow,
        Overflow::clip()
    );

    // Defaults: Clip.none leaves the expanded body unclipped, and an
    // out-of-range icon size clears back to the 24 dp marker.
    let default = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .show_controls(false)
            .step_icon_size_dp(10.0)
            .step(Md3Step::new("One").content("First").active(true))
            .spawn(parent, theme)
    });
    let default_configuration = app
        .world()
        .get::<Md3StepperConfiguration>(default)
        .expect("default configuration");
    assert_eq!(default_configuration.resolved_icon_width_dp(), 24.0);
    assert_eq!(
        default_configuration.clip_behavior,
        Md3StepperClipBehavior::None
    );
    assert_eq!(
        app.world()
            .get::<Node>(body_of(&app, default, 0))
            .expect("default body")
            .overflow,
        Overflow::visible(),
        "Flutter's Clip.none default does not clip the expanded body"
    );
}

#[test]
fn wp31_stepper_horizontal_style_connector_and_custom_title_entity() {
    let scheme = Md3Theme::default().color_scheme();
    let mut app = test_app_containment(Duration::ZERO);
    let custom_title = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(77.0),
            height: Val::Px(20.0),
            ..Node::default()
        })
        .id();
    let stepper = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .axis(Md3StepperAxis::Horizontal)
            .show_controls(false)
            .step(
                Md3Step::new("First").content("Body").active(true).style(
                    Md3StepStyle::new()
                        .connector_color(SemanticToken::Error)
                        .connector_thickness_dp(5.0),
                ),
            )
            .step(
                Md3Step::new("Second")
                    .content("Body 2")
                    .title_entity(custom_title),
            )
            .spawn(parent, theme)
    });

    // The horizontal connector after step 0 follows its StepStyle.
    let header_row = children_of(&app, stepper)[0];
    let connector = children_of(&app, header_row)[1];
    assert_eq!(
        app.world()
            .get::<Node>(connector)
            .expect("connector node")
            .height,
        Val::Px(5.0)
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(connector)
            .expect("connector fill")
            .0,
        scheme.color(SemanticToken::Error)
    );

    // A custom title entity reparents into the header row in place of
    // the plain-text title (which stays a11y-only), keeping its Node.
    let header = header_of(&app, stepper, 1);
    assert_eq!(
        app.world()
            .get::<ChildOf>(custom_title)
            .expect("custom title mounted")
            .parent(),
        header,
        "custom title mounts in the horizontal step header (after the icon column)"
    );
    assert_eq!(
        app.world()
            .get::<Node>(custom_title)
            .expect("custom title node")
            .width,
        Val::Px(77.0)
    );
    assert!(
        subtree(&app, header).iter().all(|entity| app
            .world()
            .get::<Text>(*entity)
            .is_none_or(|value| value.0 != "Second")),
        "plain title text is replaced by the custom entity"
    );
}
