use super::common::{
    children_of, color_close, spawn_ui, spawn_ui_frame, test_app, test_app_containment, tick,
    tick_n,
};
use super::helpers::{control_buttons, observe_controls, observe_step_tapped, scroll_view_of};

use super::{click_pointer, subtree};

use bevy::app::App;
use std::time::Duration;

use bevy::ecs::entity::Entity;

use bevy::prelude::Node;

use bevy::ui::{BackgroundColor, BorderRadius, UiRect, Val};

use bevy::ecs::hierarchy::ChildOf;
use bevy_ui_foundation::{ScrollPhysics, ScrollViewState};
use bevy_ui_material::components::containment::{
    Md3Step, Md3StepContent, Md3StepControlKind, Md3StepHeader, Md3StepState, Md3Stepper,
    Md3StepperAxis, Md3StepperState, Md3StepperTransition, STEPPER_CONNECTOR_LENGTH_DP,
    STEPPER_CONTENT_BOTTOM_DP, STEPPER_CONTENT_END_DP, STEPPER_CONTENT_START_DP,
    STEPPER_CONTROLS_BUTTON_HEIGHT_DP, STEPPER_CONTROLS_RADIUS_DP, STEPPER_HEADER_PADDING_DP,
    STEPPER_HORIZONTAL_HEADER_HEIGHT_DP, STEPPER_HORIZONTAL_HEADER_HEIGHT_WITH_LABEL_DP,
    STEPPER_ICON_VERTICAL_PADDING_DP, STEPPER_LABEL_SLOT_HEIGHT_DP, STEPPER_MARKER_SIZE_DP,
    STEPPER_TITLE_GAP_DP, STEPPER_VERTICAL_HEADER_HEIGHT_DP,
};

use bevy_ui_material::core::states::Md3Disabled;

use bevy_ui_material::{Md3Theme, SemanticToken, ThemeColorAlpha};

#[test]
fn stepper_headers_activate_and_report_the_tapped_step() {
    // Flutter wraps step headers in an `InkWell` that calls
    // `onStepTapped(index)`; the crate exposes the same signal as the
    // `Md3StepTapped` entity event and moves `Md3StepperState` first.
    let mut app = test_app();
    let stepper = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(Md3Step::new("One").content("Content"))
            .step(Md3Step::new("Two"))
            .step(Md3Step::new("Three"))
            .spawn(parent, theme)
    });
    let tapped = observe_step_tapped(&mut app, stepper);

    let list = scroll_view_of(&app, stepper);
    let headers: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|entity| app.world().get::<Md3StepHeader>(*entity).is_some())
        .collect();
    assert_eq!(headers.len(), 3);
    click_pointer(&mut app, headers[1]);

    assert_eq!(
        app.world()
            .get::<Md3StepperState>(stepper)
            .expect("stepper state")
            .current_step,
        1
    );
    assert_eq!(tapped.lock().expect("step tap log").as_slice(), &[1]);

    // Disabled steps are inert, like Flutter's disabled `InkWell`.
    let disabled = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(Md3Step::new("Disabled").state(Md3StepState::Disabled))
            .step(Md3Step::new("Open"))
            .spawn(parent, theme)
    });
    let disabled_taps = observe_step_tapped(&mut app, disabled);
    let disabled_list = scroll_view_of(&app, disabled);
    let disabled_header = children_of(&app, disabled_list)[0];
    assert!(app.world().get::<Md3Disabled>(disabled_header).is_some());
    click_pointer(&mut app, disabled_header);
    assert_eq!(
        app.world()
            .get::<Md3StepperState>(disabled)
            .expect("stepper state")
            .current_step,
        0
    );
    assert!(disabled_taps.lock().expect("step tap log").is_empty());

    // Horizontal headers live inside a header row; the observer still finds
    // the stepper root.
    let horizontal = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .axis(Md3StepperAxis::Horizontal)
            .step(Md3Step::new("One"))
            .step(Md3Step::new("Two"))
            .spawn(parent, theme)
    });
    let horizontal_taps = observe_step_tapped(&mut app, horizontal);
    let header_row = children_of(&app, horizontal)[0];
    let second = children_of(&app, header_row)
        .into_iter()
        .filter(|entity| app.world().get::<Md3StepHeader>(*entity).is_some())
        .nth(1)
        .expect("second horizontal header");
    click_pointer(&mut app, second);
    assert_eq!(
        app.world()
            .get::<Md3StepperState>(horizontal)
            .expect("stepper state")
            .current_step,
        1
    );
    assert_eq!(
        horizontal_taps.lock().expect("step tap log").as_slice(),
        &[1]
    );
}

#[test]
fn stepper_lays_out_markers_connectors_and_content() {
    // Flutter: 24 dp marker, 16 dp connector segments, 24 dp header padding,
    // 12 dp title gap, and `start: 60, end: 24, bottom: 24` content padding
    // (`stepper.dart:122-132, 778-840`).
    let mut app = test_app();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let stepper = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(
                Md3Step::new("Address")
                    .subtitle("Required field")
                    .content("Main Street 1")
                    .active(true),
            )
            .step(Md3Step::new("Payment").state(Md3StepState::Complete))
            .spawn(parent, theme)
    });

    let state = *app
        .world()
        .get::<Md3StepperState>(stepper)
        .expect("stepper state");
    assert_eq!(state.current_step, 0);
    assert_eq!(state.step_count, 2);

    // Flutter's vertical steps live in one shrink-wrapped `ListView`
    // (`stepper.dart:844-848`); the root's only child is that container.
    let list = scroll_view_of(&app, stepper);
    assert_eq!(children_of(&app, stepper), vec![list]);
    let list_node = app.world().get::<Node>(list).expect("scroll view node");
    assert_eq!(list_node.overflow, bevy::ui::Overflow::scroll_y());
    let children = children_of(&app, list);
    assert_eq!(children.len(), 3, "header, active content, header");
    assert_eq!(
        app.world().get::<Md3StepHeader>(children[0]),
        Some(&Md3StepHeader(0))
    );
    assert_eq!(
        app.world().get::<Md3StepContent>(children[1]),
        Some(&Md3StepContent(0))
    );
    assert_eq!(
        app.world().get::<Md3StepHeader>(children[2]),
        Some(&Md3StepHeader(1))
    );

    let header = children[0];
    let header_node = app.world().get::<Node>(header).expect("step header");
    assert_eq!(
        header_node.padding,
        UiRect::axes(Val::Px(STEPPER_HEADER_PADDING_DP), Val::ZERO)
    );

    let marker_column = children_of(&app, header)[0];
    let marker_children = children_of(&app, marker_column);
    assert_eq!(
        marker_children.len(),
        3,
        "Flutter reserves a zero-width 16 dp line above and below every marker"
    );
    let leading = app
        .world()
        .get::<Node>(marker_children[0])
        .expect("leading connector node");
    assert_eq!(leading.width, Val::Px(0.0));
    assert_eq!(leading.height, Val::Px(STEPPER_CONNECTOR_LENGTH_DP));
    let marker = marker_children[1];
    let marker_node = app.world().get::<Node>(marker).expect("marker node");
    assert_eq!(marker_node.width, Val::Px(STEPPER_MARKER_SIZE_DP));
    assert_eq!(marker_node.height, Val::Px(STEPPER_MARKER_SIZE_DP));
    assert_eq!(
        marker_node.border_radius,
        BorderRadius::all(Val::Px(STEPPER_MARKER_SIZE_DP / 2.0))
    );
    // Flutter pads every icon by 8 dp vertically
    // (`stepper.dart:521-522`), so the header column totals
    // 16 + 8 + 24 + 8 + 16 = 72 dp.
    assert_eq!(
        marker_node.margin,
        UiRect::vertical(Val::Px(STEPPER_ICON_VERTICAL_PADDING_DP))
    );
    assert!((STEPPER_VERTICAL_HEADER_HEIGHT_DP - 72.0).abs() < f32::EPSILON);
    assert!(color_close(
        app.world()
            .get::<BackgroundColor>(marker)
            .expect("active marker")
            .0,
        scheme.color(SemanticToken::Primary)
    ));
    let connector = marker_children[2];
    let connector_node = app.world().get::<Node>(connector).expect("connector");
    assert_eq!(connector_node.width, Val::Px(1.0));
    assert_eq!(connector_node.height, Val::Px(STEPPER_CONNECTOR_LENGTH_DP));

    let content_node = app.world().get::<Node>(children[1]).expect("step content");
    assert_eq!(
        content_node.padding,
        UiRect::new(
            Val::Px(STEPPER_CONTENT_START_DP),
            Val::Px(STEPPER_CONTENT_END_DP),
            Val::ZERO,
            Val::Px(STEPPER_CONTENT_BOTTOM_DP),
        )
    );

    // State machine: next/back/go_to clamp into the step range.
    let mut state = state;
    assert!(state.next());
    assert_eq!(state.current_step, 1);
    assert!(!state.can_continue());
    assert!(!state.next());
    assert!(state.back());
    assert_eq!(state.current_step, 0);
    assert!(!state.back());
    assert!(state.go_to(9));
    assert_eq!(state.current_step, 1);
    assert!(!state.go_to(1));

    // The horizontal layout keeps the same markers in a single header row.
    let horizontal = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .axis(Md3StepperAxis::Horizontal)
            .step(Md3Step::new("One").content("Content").active(true))
            .step(Md3Step::new("Two"))
            .spawn(parent, theme)
    });
    let children = children_of(&app, horizontal);
    assert_eq!(children.len(), 2, "header row plus active content");
    let header_row = app
        .world()
        .get::<Node>(children[0])
        .expect("horizontal header row");
    assert_eq!(
        header_row.height,
        Val::Px(STEPPER_HORIZONTAL_HEADER_HEIGHT_DP),
        "Flutter reserves a 72 dp icon row"
    );
    assert_eq!(header_row.padding.left, Val::Px(STEPPER_HEADER_PADDING_DP));
    let headers = children_of(&app, children[0]);
    assert_eq!(headers.len(), 3, "two headers and one connector");
    let first_step = children_of(&app, headers[0]);
    assert_eq!(first_step.len(), 2, "marker plus inline title");
    assert_eq!(
        app.world()
            .get::<Node>(first_step[1])
            .expect("horizontal title")
            .margin
            .left,
        Val::Px(STEPPER_TITLE_GAP_DP)
    );
    assert_eq!(
        app.world()
            .get::<Node>(headers[1])
            .expect("horizontal connector")
            .height,
        Val::Px(1.0)
    );
}

#[test]
fn stepper_height_lerps_between_fallback_heights_headless() {
    // Flutter lerps the step container height (`AnimatedSize`,
    // `stepper.dart:526, 580, 823, 962`) alongside the 200 ms cross-fade.
    // Headless there is no layout measurement, so the deterministic
    // content-spec fallback carries the lerp: one body-medium line
    // (20 dp) plus the 24 dp bottom padding plus the default controls
    // row (16 + 48 dp, `stepper.dart:627-631`) for step 0, three lines
    // plus the same for step 1 (108 dp -> 148 dp).
    let mut app = test_app_containment(Duration::ZERO);
    let stepper = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(Md3Step::new("One").content("First").active(true))
            .step(Md3Step::new("Two").content("Alpha\nBeta\nGamma"))
            .spawn(parent, theme)
    });
    tick(&mut app, Duration::ZERO);

    let body_of = |app: &App, step: usize| {
        subtree(app, stepper).into_iter().find(|entity| {
            app.world()
                .get::<Md3StepContent>(*entity)
                .is_some_and(|content| content.0 == step)
        })
    };
    assert!(body_of(&app, 0).is_some());

    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3StepperState>(stepper)
            .expect("stepper state");
        state.current_step = 1;
    }
    tick(&mut app, Duration::ZERO);
    let transition = app
        .world()
        .get::<Md3StepperTransition>(stepper)
        .expect("stepper transition")
        .clone();
    assert!(transition.is_transitioning());
    assert!(
        (transition.height_dp() - 108.0).abs() < 2.0,
        "transition starts at the outgoing fallback height, got {}",
        transition.height_dp()
    );

    // 100 ms in (`fastOutSlowIn(0.5) ≈ 0.776`): the container height is
    // part-way between 44 dp and 84 dp, and both bodies carry explicit
    // heights from the same effective endpoints.
    tick(&mut app, Duration::from_millis(100));
    let transition = app
        .world()
        .get::<Md3StepperTransition>(stepper)
        .expect("stepper transition")
        .clone();
    assert!(
        (transition.progress() - 0.5).abs() < 1e-3,
        "halfway through the 200 ms cross-fade, got {}",
        transition.progress()
    );
    assert!(
        (transition.height_dp() - 139.0).abs() < 2.0,
        "mid-transition height between the fallback endpoints, got {}",
        transition.height_dp()
    );
    let entering = body_of(&app, 1).expect("entering body");
    let Val::Px(entering_height) = app
        .world()
        .get::<Node>(entering)
        .expect("entering body node")
        .height
    else {
        panic!("entering body carries an explicit px height mid-transition");
    };
    assert!(
        entering_height > 0.0 && entering_height < 148.0,
        "entering body height is mid-lerp, got {entering_height}"
    );
    assert!(
        (app.world()
            .get::<ThemeColorAlpha>(entering)
            .expect("entering body alpha")
            .0
            - transition.incoming_opacity())
        .abs()
            < 0.02,
        "entering body alpha follows the incoming interval"
    );

    tick(&mut app, Duration::from_millis(100));
    let transition = app
        .world()
        .get::<Md3StepperTransition>(stepper)
        .expect("stepper transition")
        .clone();
    assert!(!transition.is_transitioning());
    assert_eq!(transition.displayed_step(), 1);
    // The exiting body stays mounted, collapsed to zero height like
    // Flutter's cross-fade first child (`stepper.dart:823-839`).
    let exited = body_of(&app, 0).expect("exiting body stays mounted");
    let exited_node = app.world().get::<Node>(exited).expect("exiting body node");
    assert_eq!(exited_node.height, Val::Px(0.0), "exiting body collapses");
    assert_eq!(exited_node.padding, UiRect::ZERO);
}

#[test]
fn stepper_entering_body_slots_after_its_header_mid_transition() {
    // Vertical steppers interleave header/body children and every body is
    // mounted from spawn in its own slot (Flutter cross-fades each step's
    // content in place, `stepper.dart:791-871`); the entering body is
    // un-collapsed right after its own header, never appended after the
    // final header.
    let mut app = test_app_containment(Duration::ZERO);
    let stepper = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(Md3Step::new("One").content("First").active(true))
            .step(Md3Step::new("Two").content("Second"))
            .step(Md3Step::new("Three").content("Third"))
            .spawn(parent, theme)
    });
    tick(&mut app, Duration::ZERO);

    let slot = |app: &App, entity: Entity| {
        app.world().get::<Md3StepHeader>(entity).map_or_else(
            || {
                app.world().get::<Md3StepContent>(entity).map_or_else(
                    || "other".to_owned(),
                    |content| format!("body({})", content.0),
                )
            },
            |header| format!("header({})", header.0),
        )
    };
    let slots = |app: &App| -> Vec<String> {
        let list = scroll_view_of(app, stepper);
        children_of(app, list)
            .iter()
            .map(|entity| slot(app, *entity))
            .collect()
    };
    assert_eq!(
        slots(&app),
        [
            "header(0)",
            "body(0)",
            "header(1)",
            "body(1)",
            "header(2)",
            "body(2)"
        ]
    );

    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3StepperState>(stepper)
            .expect("stepper state");
        state.current_step = 1;
    }
    tick(&mut app, Duration::ZERO);

    let transition = app
        .world()
        .get::<Md3StepperTransition>(stepper)
        .expect("stepper transition")
        .clone();
    assert!(transition.is_transitioning(), "cross-fade is running");
    assert_eq!(
        slots(&app),
        [
            "header(0)",
            "body(0)",
            "header(1)",
            "body(1)",
            "header(2)",
            "body(2)"
        ],
        "entering body sits in step 1's slot during the cross-fade"
    );

    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        slots(&app),
        [
            "header(0)",
            "body(0)",
            "header(1)",
            "body(1)",
            "header(2)",
            "body(2)"
        ],
        "settled bodies keep their spawn slots after the exit collapses"
    );
}

/// Smoke: `md_stepper` spawns the stepper root state.
#[test]
fn md_stepper_wrapper_spawns_root_state() {
    let mut app = test_app();
    let stepper = spawn_ui_frame(&mut app, |parent, theme| {
        bevy_ui_material::components::containment::md_stepper(parent, theme)
    });
    let state = app
        .world()
        .entity(stepper)
        .get::<Md3StepperState>()
        .expect("md_stepper root state");
    assert_eq!(state.current_step, 0);
}

/// Under Reduced Motion the step cross-fade's `TimedCurve` clock snaps to
/// completion in a single frame — even on a zero-dt tick that would leave
/// the 200 ms animation parked at its start. The entering body lands at
/// full opacity and its height directly, and the exiting body collapses
/// to zero height in the same step.
#[test]
fn stepper_reduced_motion_snaps_cross_fade_on_timed_curve() {
    let mut app = test_app_containment(Duration::ZERO);
    let stepper = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(Md3Step::new("One").content("First").active(true))
            .step(Md3Step::new("Two").content("Alpha\nBeta\nGamma"))
            .spawn(parent, theme)
    });
    tick(&mut app, Duration::ZERO);

    let body_of = |app: &App, step: usize| {
        subtree(app, stepper).into_iter().find(|entity| {
            app.world()
                .get::<Md3StepContent>(*entity)
                .is_some_and(|content| content.0 == step)
        })
    };
    assert!(body_of(&app, 0).is_some());

    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3StepperState>(stepper)
            .expect("stepper state");
        state.current_step = 1;
    }
    // One zero-length frame: the snap, not the clock, finishes the fade.
    tick(&mut app, Duration::ZERO);

    let transition = app
        .world()
        .get::<Md3StepperTransition>(stepper)
        .expect("stepper transition")
        .clone();
    assert!(
        !transition.is_transitioning(),
        "reduced motion settles the cross-fade in one frame"
    );
    assert_eq!(transition.displayed_step(), 1);
    // The exiting body stays mounted, collapsed to zero height.
    let exited = body_of(&app, 0).expect("exiting body stays mounted");
    let exited_node = app.world().get::<Node>(exited).expect("exiting body node");
    assert_eq!(exited_node.height, Val::Px(0.0), "exiting body collapses");
    assert_eq!(exited_node.padding, UiRect::ZERO);
    let entering = body_of(&app, 1).expect("entering body");
    let alpha = app
        .world()
        .get::<ThemeColorAlpha>(entering)
        .expect("entering body alpha")
        .0;
    assert!(
        (alpha - 1.0).abs() < 1e-3,
        "the entering body lands at full opacity, got {alpha}"
    );
}

/// Flutter mounts every step's content from the start: the vertical
/// cross-fade's second child is each step's content, collapsed while
/// inactive (`stepper.dart:791-841, 871`), and the horizontal panels are
/// `Visibility(maintainState: true)` children for every step
/// (`stepper.dart:933-942`). The crate mirrors that: all bodies exist at
/// spawn, inactive ones collapsed to zero height with zero padding and
/// transparent ink, and a step change un-collapses the entering body in
/// place instead of spawning it.
#[test]
fn stepper_mounts_every_step_body_collapsed_while_inactive() {
    let mut app = test_app_containment(Duration::ZERO);
    let vertical = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(Md3Step::new("One").content("First"))
            .step(Md3Step::new("Two").content("Second").active(true))
            .step(Md3Step::new("Three").content("Third"))
            .spawn(parent, theme)
    });
    tick(&mut app, Duration::ZERO);

    let body_of = |app: &App, root: Entity, step: usize| {
        subtree(app, root).into_iter().find(|entity| {
            app.world()
                .get::<Md3StepContent>(*entity)
                .is_some_and(|content| content.0 == step)
        })
    };
    let assert_collapsed = |app: &App, root: Entity, step: usize| {
        let body =
            body_of(app, root, step).unwrap_or_else(|| panic!("step {step} body stays mounted"));
        let node = app.world().get::<Node>(body).expect("step body node");
        assert_eq!(node.height, Val::Px(0.0), "step {step} body collapsed");
        assert_eq!(node.padding, UiRect::ZERO, "step {step} body padding");
        let alpha = app
            .world()
            .get::<ThemeColorAlpha>(body)
            .expect("step body alpha")
            .0;
        assert_eq!(alpha, 0.0, "step {step} body transparent");
    };
    let assert_expanded = |app: &App, root: Entity, step: usize| {
        let body =
            body_of(app, root, step).unwrap_or_else(|| panic!("step {step} body stays mounted"));
        let node = app.world().get::<Node>(body).expect("step body node");
        assert_eq!(node.height, Val::Auto, "step {step} body expanded");
        assert_eq!(
            node.padding.bottom,
            Val::Px(STEPPER_CONTENT_BOTTOM_DP),
            "step {step} body bottom padding"
        );
        let alpha = app
            .world()
            .get::<ThemeColorAlpha>(body)
            .expect("step body alpha")
            .0;
        assert_eq!(alpha, 1.0, "step {step} body opaque");
    };

    assert_collapsed(&app, vertical, 0);
    assert_expanded(&app, vertical, 1);
    assert_collapsed(&app, vertical, 2);

    // A settled step change un-collapses the entering body in place and
    // collapses the previously active one; the other body never moves.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3StepperState>(vertical)
            .expect("stepper state");
        state.current_step = 2;
    }
    tick(&mut app, Duration::from_millis(200));
    assert_collapsed(&app, vertical, 0);
    assert_collapsed(&app, vertical, 1);
    assert_expanded(&app, vertical, 2);

    // Horizontal panels mount in step order below the header row, only
    // the active one expanded.
    let horizontal = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .axis(Md3StepperAxis::Horizontal)
            .step(Md3Step::new("One").content("First").active(true))
            .step(Md3Step::new("Two").content("Second"))
            .spawn(parent, theme)
    });
    tick(&mut app, Duration::ZERO);
    let second = body_of(&app, horizontal, 1).expect("second horizontal body mounted");
    let second_text = children_of(&app, second)[0];
    assert_eq!(
        app.world()
            .get::<bevy::ui::widget::Text>(second_text)
            .expect("horizontal body text")
            .0,
        "Second",
        "inactive horizontal panel keeps its content mounted"
    );
    assert_collapsed(&app, horizontal, 1);
    let first = body_of(&app, horizontal, 0).expect("first horizontal body mounted");
    let first_node = app.world().get::<Node>(first).expect("first body node");
    assert_eq!(
        first_node.height,
        Val::Auto,
        "active horizontal body expanded"
    );
    // The horizontal panel carries the top/side `ListView` padding
    // only: Flutter's bottom padding sits below the shared controls
    // row, not inside the panel (`stepper.dart:956-970`).
    assert_eq!(
        first_node.padding,
        UiRect::new(
            Val::Px(STEPPER_HEADER_PADDING_DP),
            Val::Px(STEPPER_HEADER_PADDING_DP),
            Val::Px(STEPPER_HEADER_PADDING_DP),
            Val::ZERO,
        ),
        "active horizontal body keeps its padding"
    );
}

/// The crate's default error marker is the Material Symbols `warning`
/// glyph (`\u{E002}`), which draws Flutter's filled error triangle
/// (`stepper.dart:549-576`). Flutter's gallery instead overrides the
/// marker through `stepIconBuilder` and returns `Text('!')` for the error
/// state (`containment.dart:2032, 2146-2147`; the framework default is
/// also a `Text('!')`, `stepper.dart:501`), so `Md3Step::marker_text("!")`
/// must render that text and drop the glyph, while a step without the
/// override keeps the warning glyph unchanged.
#[test]
fn stepper_error_marker_text_override_replaces_warning_glyph() {
    let mut app = test_app();
    let texts_of = |app: &App, root: Entity| -> Vec<String> {
        subtree(app, root)
            .iter()
            .filter_map(|entity| {
                app.world()
                    .get::<bevy::ui::widget::Text>(*entity)
                    .map(|text| text.0.clone())
            })
            .collect()
    };

    let default = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(
                Md3Step::new("Error")
                    .content("Error step content")
                    .state(Md3StepState::Error),
            )
            .spawn(parent, theme)
    });
    let default_texts = texts_of(&app, default);
    assert!(
        default_texts.iter().any(|text| text == "\u{E002}"),
        "default error marker keeps the warning glyph, got {default_texts:?}"
    );
    assert!(
        !default_texts.iter().any(|text| text == "!"),
        "default error marker has no '!' text, got {default_texts:?}"
    );

    let overridden = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(
                Md3Step::new("Error")
                    .content("Error step content")
                    .state(Md3StepState::Error)
                    .marker_text("!"),
            )
            .spawn(parent, theme)
    });
    let overridden_texts = texts_of(&app, overridden);
    assert!(
        overridden_texts.iter().any(|text| text == "!"),
        "overridden error marker renders '!' text, got {overridden_texts:?}"
    );
    assert!(
        !overridden_texts.iter().any(|text| text == "\u{E002}"),
        "overridden error marker drops the warning glyph, got {overridden_texts:?}"
    );
}

/// NAV-04: the default Continue/Cancel controls move the stepper state
/// and report `Md3StepContinue` / `Md3StepCancelled` with the index
/// current at activation (Flutter `_buildVerticalControls`,
/// `stepper.dart:600-678`); the row is `48 dp` high with `2 dp` radius.
#[test]
fn stepper_default_controls_continue_and_cancel_move_and_report() {
    let mut app = test_app();
    let stepper = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(Md3Step::new("One").content("First").active(true))
            .step(Md3Step::new("Two").content("Second"))
            .spawn(parent, theme)
    });
    let (continue_log, cancel_log) = observe_controls(&mut app, stepper);

    let continues = control_buttons(&app, stepper, Md3StepControlKind::Continue);
    assert_eq!(continues.len(), 2, "one default controls row per body");
    let continue_node = app
        .world()
        .get::<Node>(continues[0])
        .expect("continue node");
    assert_eq!(
        continue_node.height,
        Val::Px(STEPPER_CONTROLS_BUTTON_HEIGHT_DP)
    );
    assert_eq!(
        continue_node.border_radius,
        BorderRadius::all(Val::Px(STEPPER_CONTROLS_RADIUS_DP))
    );
    let texts: Vec<String> = subtree(&app, continues[0])
        .iter()
        .filter_map(|entity| {
            app.world()
                .get::<bevy::ui::widget::Text>(*entity)
                .map(|text| text.0.clone())
        })
        .collect();
    assert_eq!(texts, vec!["Continue".to_owned()]);

    // Cancel on the first step is disabled (index 0 at spawn), like a
    // null `onStepCancel` in Flutter.
    let cancels = control_buttons(&app, stepper, Md3StepControlKind::Cancel);
    assert!(app.world().get::<Md3Disabled>(cancels[0]).is_some());
    click_pointer(&mut app, cancels[0]);
    assert_eq!(
        app.world()
            .get::<Md3StepperState>(stepper)
            .expect("state")
            .current_step,
        0
    );

    click_pointer(&mut app, continues[0]);
    assert_eq!(
        app.world()
            .get::<Md3StepperState>(stepper)
            .expect("state")
            .current_step,
        1
    );
    assert_eq!(continue_log.lock().expect("continue log").as_slice(), &[0]);

    // Step 1's Cancel (enabled) moves back and reports index 1.
    click_pointer(&mut app, cancels[1]);
    assert_eq!(
        app.world()
            .get::<Md3StepperState>(stepper)
            .expect("state")
            .current_step,
        0
    );
    assert_eq!(cancel_log.lock().expect("cancel log").as_slice(), &[1]);
}

/// NAV-04: a custom controls entity replaces the default row
/// (`controlsBuilder`, `stepper.dart:600-611`) and lands in the
/// spawn-active vertical body; hiding the controls removes the row.
#[test]
fn stepper_custom_controls_mount_and_hidden_controls_drop_row() {
    let mut app = test_app();
    let custom = app.world_mut().spawn(Node::default()).id();
    let stepper = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .custom_controls(custom)
            .step(Md3Step::new("One").content("First"))
            .step(Md3Step::new("Two").content("Second").active(true))
            .spawn(parent, theme)
    });
    assert!(
        control_buttons(&app, stepper, Md3StepControlKind::Continue).is_empty(),
        "custom controls replace the default row"
    );
    let parent = app
        .world()
        .get::<ChildOf>(custom)
        .expect("custom controls mounted")
        .parent();
    assert_eq!(
        app.world().get::<Md3StepContent>(parent),
        Some(&Md3StepContent(1)),
        "vertical custom controls mount in the spawn-active body"
    );

    let hidden = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .show_controls(false)
            .step(Md3Step::new("One").content("First").active(true))
            .spawn(parent, theme)
    });
    assert!(
        control_buttons(&app, hidden, Md3StepControlKind::Continue).is_empty()
            && control_buttons(&app, hidden, Md3StepControlKind::Cancel).is_empty(),
        "show_controls(false) spawns no default row"
    );
}

/// NAV-04: the builder's physics lands on the scroll container's
/// foundation state (`Stepper.physics`, `stepper.dart:848`).
#[test]
fn stepper_physics_lands_on_scroll_view_state() {
    let mut app = test_app();
    let stepper = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .physics(ScrollPhysics::Bouncing)
            .step(Md3Step::new("One").content("First").active(true))
            .spawn(parent, theme)
    });
    let list = scroll_view_of(&app, stepper);
    let state = app
        .world()
        .get::<ScrollViewState>(list)
        .expect("scroll view state");
    assert_eq!(state.physics, ScrollPhysics::Bouncing);
    assert_eq!(state.axis, bevy_ui_foundation::ScrollAxis::Vertical);
}

/// NAV-05: a step label grows the horizontal header row to `104 dp`
/// and renders under the icon in a `24 dp` slot above/below
/// (`stepper.dart:464-466, 894-905`); without labels it stays `72 dp`.
#[test]
fn stepper_horizontal_label_grows_header_to_104() {
    assert!(
        (bevy_ui_material::components::containment::stepper_horizontal_header_height(true)
            - STEPPER_HORIZONTAL_HEADER_HEIGHT_WITH_LABEL_DP)
            .abs()
            < f32::EPSILON
    );
    assert!((STEPPER_HORIZONTAL_HEADER_HEIGHT_WITH_LABEL_DP - 104.0).abs() < f32::EPSILON);
    let mut app = test_app();
    let stepper = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .axis(Md3StepperAxis::Horizontal)
            .step(Md3Step::new("One").label("First").content("A").active(true))
            .step(Md3Step::new("Two").content("B"))
            .spawn(parent, theme)
    });
    let header_row = children_of(&app, stepper)[0];
    assert_eq!(
        app.world()
            .get::<Node>(header_row)
            .expect("header row")
            .height,
        Val::Px(104.0)
    );
    let first_header = children_of(&app, header_row)
        .into_iter()
        .find(|entity| app.world().get::<Md3StepHeader>(*entity).is_some())
        .expect("first header");
    let icon_column = children_of(&app, first_header)[0];
    let column_children = children_of(&app, icon_column);
    assert_eq!(column_children.len(), 3, "spacer, icon, label box");
    assert_eq!(
        app.world()
            .get::<Node>(column_children[0])
            .expect("spacer")
            .height,
        Val::Px(STEPPER_LABEL_SLOT_HEIGHT_DP)
    );
    let label_box = column_children[2];
    assert_eq!(
        app.world()
            .get::<Node>(label_box)
            .expect("label box")
            .height,
        Val::Px(STEPPER_LABEL_SLOT_HEIGHT_DP)
    );
    let label_text = children_of(&app, label_box)[0];
    assert_eq!(
        app.world()
            .get::<bevy::ui::widget::Text>(label_text)
            .expect("label text")
            .0,
        "First"
    );
    // The horizontal controls row exists once, below the panels.
    let continues = control_buttons(&app, stepper, Md3StepControlKind::Continue);
    assert_eq!(continues.len(), 1);
    let (continue_log, _) = observe_controls(&mut app, stepper);
    click_pointer(&mut app, continues[0]);
    assert_eq!(
        app.world()
            .get::<Md3StepperState>(stepper)
            .expect("state")
            .current_step,
        1
    );
    assert_eq!(continue_log.lock().expect("continue log").as_slice(), &[0]);
}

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
            .step(Md3Step::new("One").content("First"))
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
    let expected_disabled =
        disabled_color_for(&scheme, scheme.color(SemanticToken::OnSurface), 0.38);
    let expected_enabled = disabled_color_for(&scheme, Color::BLACK, 0.54);
    assert!(
        app.world()
            .get::<Md3TextColorExplicit>(label_of(&app, cancels[0]))
            .is_some()
    );
    assert!(
        color_close(label_color(&app, cancels[0]), expected_disabled),
        "spawn cancel tint {:?} vs {expected_disabled:?}",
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
        color_close(label_color(&app, cancels[0]), expected_disabled),
        "after back cancel tint {:?} vs {expected_disabled:?}",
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
