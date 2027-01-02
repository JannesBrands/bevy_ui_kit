//! Stepper repaint/paint tests split from `steppers.rs` (loc limit):
//! marker/connector repaint on step change, horizontal header
//! surface paint, cancel-label tint round-trip, and the plain
//! `InkWell` header paint/picking contract.

use super::common::{
    children_of, color_close, spawn_ui_frame, test_app, test_app_containment, tick_n,
};
use super::helpers::{control_buttons, scroll_view_of};
use super::subtree;

use bevy::app::App;
use std::time::Duration;

use bevy::ecs::entity::Entity;

use bevy::prelude::Node;

use bevy::ui::{BackgroundColor, Val};

use bevy_ui_material::components::containment::{
    Md3Step, Md3StepContent, Md3StepControlKind, Md3StepHeader, Md3Stepper, Md3StepperAxis,
    Md3StepperState, Md3StepperSteps,
};

use bevy_ui_material::{Md3Theme, SemanticToken};

/// A step change repaints the marker circles and connector segments
/// to the new active step (`stepper.dart:472-548`): the entering
/// marker takes the `primary` fill, the exiting one falls back to
/// the 38 % tint with white ink, segments switch between `primary`
/// and grey-400 instantly, and the exiting body settles clipped at
/// zero height so its controls cannot overflow the next header.
#[test]
fn stepper_step_change_repaints_markers_and_connectors() {
    use bevy::color::Color;
    use bevy_ui_material::foundations::state_layer::disabled_color;

    let mut app = test_app_containment(Duration::from_millis(16));
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let stepper = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(Md3Step::new("One").content("First").active(true))
            .step(Md3Step::new("Two").content("Second"))
            .spawn(parent, theme)
    });
    let list = scroll_view_of(&app, stepper);
    let headers: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|entity| app.world().get::<Md3StepHeader>(*entity).is_some())
        .collect();
    assert_eq!(headers.len(), 2);
    let segments_of = |app: &App, header: Entity| children_of(app, children_of(app, header)[0]);
    let first = segments_of(&app, headers[0]);
    let second = segments_of(&app, headers[1]);
    // Spawn state: step 0 active (primary marker and the primary
    // segments below it and above step 1's marker).
    assert!(color_close(
        app.world()
            .get::<BackgroundColor>(first[1])
            .expect("marker")
            .0,
        scheme.color(SemanticToken::Primary)
    ));
    assert!(color_close(
        app.world()
            .get::<BackgroundColor>(first[2])
            .expect("segment")
            .0,
        scheme.color(SemanticToken::Primary)
    ));
    assert!(color_close(
        app.world()
            .get::<BackgroundColor>(second[0])
            .expect("segment")
            .0,
        scheme.color(SemanticToken::Primary)
    ));

    let mut steps = app
        .world_mut()
        .get_mut::<Md3StepperSteps>(stepper)
        .expect("stepper steps");
    steps.0[0].active = false;
    steps.0[1].active = true;
    app.world_mut()
        .get_mut::<Md3StepperState>(stepper)
        .expect("stepper state")
        .current_step = 1;
    tick_n(&mut app, Duration::from_millis(16), 40);

    // Settled: marker 0 falls back to the tint with onPrimary ink,
    // marker 1 takes the primary fill.
    assert!(color_close(
        app.world()
            .get::<BackgroundColor>(first[1])
            .expect("marker")
            .0,
        disabled_color(&scheme, 0.38)
    ));
    assert!(color_close(
        app.world()
            .get::<BackgroundColor>(second[1])
            .expect("marker")
            .0,
        scheme.color(SemanticToken::Primary)
    ));
    let marker_text = children_of(&app, first[1])[0];
    assert!(color_close(
        app.world()
            .get::<bevy::text::TextColor>(marker_text)
            .expect("marker ink")
            .0,
        scheme.color(SemanticToken::OnPrimary)
    ));
    // Segments switched instantly: below marker 0 and above
    // marker 1 are now grey-400 (step 1 is last, step 0 inactive).
    assert!(color_close(
        app.world()
            .get::<BackgroundColor>(first[2])
            .expect("segment")
            .0,
        Color::srgba_u8(189, 189, 189, 255)
    ));
    assert!(color_close(
        app.world()
            .get::<BackgroundColor>(second[0])
            .expect("segment")
            .0,
        Color::srgba_u8(189, 189, 189, 255)
    ));

    // The exiting body settles collapsed and clipped.
    let bodies: Vec<Entity> = subtree(&app, stepper)
        .into_iter()
        .filter(|entity| app.world().get::<Md3StepContent>(*entity).is_some())
        .collect();
    let exiting = bodies
        .iter()
        .find(|entity| {
            app.world()
                .get::<Md3StepContent>(**entity)
                .is_some_and(|content| content.0 == 0)
        })
        .expect("step 0 body");
    let exiting_node = app.world().get::<Node>(*exiting).expect("body node");
    assert_eq!(exiting_node.height, Val::Px(0.0));
    assert_eq!(exiting_node.overflow, bevy::ui::Overflow::clip());
}

/// The horizontal header row paints the surface colour under its
/// elevation shadow (`stepper.dart:947`), never a transparent row
/// the shadow shows through.
#[test]
fn stepper_horizontal_header_paints_surface_under_elevation() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let stepper = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .axis(Md3StepperAxis::Horizontal)
            .step(Md3Step::new("One").content("First"))
            .step(Md3Step::new("Two").content("Second"))
            .spawn(parent, theme)
    });
    let header_row = children_of(&app, stepper)[0];
    let background = app
        .world()
        .get::<BackgroundColor>(header_row)
        .expect("header background")
        .0;
    assert!(color_close(
        background,
        scheme.color(SemanticToken::Surface)
    ));
}

/// After an advance/back round trip the tinted Cancel label in the
/// first body keeps its spawn tint (the cross-fade walk restores it
/// exactly; the typography sync must not repaint it to onSurface).
#[test]
fn stepper_cancel_label_keeps_tint_after_back_transition() {
    use bevy::color::{Alpha, Color};
    use bevy_ui_material::foundations::state_layer::disabled_color_for;
    use bevy_ui_material::foundations::typography::Md3TextColorExplicit;

    let mut app = test_app_containment(Duration::from_millis(16));
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let stepper = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(Md3Step::new("One").content("First"))
            .step(Md3Step::new("Two").content("Second"))
            .spawn(parent, theme)
    });
    let cancels = control_buttons(&app, stepper, Md3StepControlKind::Cancel);
    let label_of = |app: &App, button: Entity| children_of(app, button)[0];
    let label_color = |app: &App, button: Entity| {
        app.world()
            .get::<bevy::text::TextColor>(label_of(app, button))
            .expect("cancel label ink")
            .0
    };
    let expected_enabled = disabled_color_for(&scheme, Color::BLACK, 0.54);
    assert!(
        app.world()
            .get::<Md3TextColorExplicit>(label_of(&app, cancels[0]))
            .is_some()
    );
    assert!(
        color_close(label_color(&app, cancels[0]), expected_enabled),
        "spawn cancel tint {:?} vs {expected_enabled:?}",
        label_color(&app, cancels[0])
    );
    app.world_mut()
        .get_mut::<Md3StepperState>(stepper)
        .expect("stepper state")
        .current_step = 1;
    tick_n(&mut app, Duration::from_millis(16), 40);
    app.world_mut()
        .get_mut::<Md3StepperState>(stepper)
        .expect("stepper state")
        .current_step = 0;
    tick_n(&mut app, Duration::from_millis(16), 40);
    assert!(
        color_close(label_color(&app, cancels[0]), expected_enabled),
        "after back cancel tint {:?} vs {expected_enabled:?}",
        label_color(&app, cancels[0])
    );
    // The second body's Cancel ends faded out with its body: RGB
    // tint preserved, alpha settled to zero.
    let faded = label_color(&app, cancels[1]);
    assert!(
        faded.alpha() < 0.01,
        "inactive body cancel alpha {} should settle faded out",
        faded.alpha()
    );
    assert!(color_close(
        faded.with_alpha(expected_enabled.alpha()),
        expected_enabled
    ));
}

/// Flutter's step header is a plain `InkWell` (no splash/highlight
/// overrides in `stepper.dart`): the header carries the shared
/// plain stacked highlights, and its interior layout containers
/// must not block the header's picking (a blocking container over
/// the tap target keeps the header out of the hover map, so hover
/// and press state never mirror and the flat highlight never
/// paints).
#[test]
fn stepper_header_paints_plain_ink_well_and_passes_picking() {
    use bevy::picking::Pickable;
    use bevy_ui_material::{Md3StackedHighlights, effects::state_layer::Md3StateLayerFade};

    let mut app = test_app();
    let stepper = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(Md3Step::new("Account").content("Enter your name"))
            .step(Md3Step::new("Address").content("Enter your address"))
            .spawn(parent, theme)
    });
    let list = scroll_view_of(&app, stepper);
    let header = children_of(&app, list)
        .into_iter()
        .find(|entity| app.world().get::<Md3StepHeader>(*entity).is_some())
        .expect("first step header");

    let stacked = app
        .world()
        .get::<Md3StackedHighlights>(header)
        .expect("header stacked highlights");
    assert!(
        stacked.plain_ink_well,
        "step header must use the plain InkWell stacked highlights"
    );
    let fade = app
        .world()
        .get::<Md3StateLayerFade>(header)
        .expect("header state layer fade");
    assert!(
        fade.plain_ink_well,
        "step header fade must be plain InkWell"
    );

    // Vertical header children are [marker column, label block];
    // both are layout containers inside the tappable header.
    let containers = children_of(&app, header);
    assert_eq!(containers.len(), 2, "marker column + label block");
    for container in containers {
        assert_eq!(
            app.world().get::<Pickable>(container),
            Some(&Pickable::IGNORE),
            "header layout containers must not block header picking"
        );
    }
}
