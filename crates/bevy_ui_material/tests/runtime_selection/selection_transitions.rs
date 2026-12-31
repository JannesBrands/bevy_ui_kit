use super::common::{
    activate, children_of, chip_state, current_theme, pointer, root, switch_state, test_app, tick,
};

use super::observe_toggled;

use std::assert_matches;

use bevy::app::App;
use std::time::Duration;

use bevy::picking::events::{PointerDrag, PointerDragEnd};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::{Entity, Node, Vec2};

use bevy::time::Time;
use bevy::ui::{Display, Val};

use bevy_ui_material::components::selection::{Md3Checkbox, Md3Chip, Md3ChipKind, Md3Switch};

use bevy_ui_material::foundations::theme::Md3Theme;

#[test]
fn selection_transitions_animate_and_settle() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Filter", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Root children: painted track, outline sibling, then the thumb.
    let thumb = children_of(&app, switch)[2];
    let thumb_node = |app: &App| {
        let node = app.world().get::<Node>(thumb).expect("switch thumb");
        (node.width, node.margin.left)
    };
    let px = |value: Val| match value {
        Val::Px(px) => px,
        other => panic!("expected px, got {other:?}"),
    };
    // Off thumb: 16 dp with a 12 dp left inset from the wrapper edge
    // (4 dp track offset inside the 60 dp root + 8 dp track inset:
    // track radius minus thumb radius, `switch.dart`).
    assert!((px(thumb_node(&app).0) - 16.0).abs() < f32::EPSILON);
    assert!((px(thumb_node(&app).1) - 12.0).abs() < f32::EPSILON);

    let toggles = observe_toggled(&mut app, switch);
    activate(&mut app, switch);
    assert!(switch_state(&app, switch).checked);
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true]);
    // The state flips immediately, the thumb starts at the off geometry: the
    // 300 ms transition needs time (`switch.dart:931`).
    assert!((px(thumb_node(&app).0) - 16.0).abs() < f32::EPSILON);

    tick(&mut app, Duration::from_millis(16));
    let width = px(thumb_node(&app).0);
    let left = px(thumb_node(&app).1);
    // Raw 16/300 = 0.053 sits in the TweenSequence's first segment
    // (inactive -> transitional 34 dp over weights 0..11,
    // `switch.dart:1553-1560`), so the thumb is already wide.
    assert!(
        width > 16.0 && width < 34.0,
        "the thumb is mid-transition, got {width} dp"
    );
    assert!(
        left > 12.0 && left < 28.0,
        "the thumb travels along the track, got {left} dp"
    );

    // At the segment midpoint (150 ms of the 300 ms M3 toggle) the position
    // curve is `Curves.easeOutBack` (`switch.dart:800`):
    // `easeOutBack(0.5) = 1.0676` for `Cubic(0.175, 0.885, 0.32, 1.275)`, so
    // the thumb overshoots past its resting inset. Its size follows the
    // raw-controller TweenSequence (`switch.dart:1550-1591`): raw 0.5 sits
    // in the transitional-to-active segment (weights 11..83) at
    // `Cubic(0.20, 0, 0, 1).ease(0.542) = 0.902`, so the width is
    // `34 - 10 * 0.902 = 24.98` dp.
    tick(&mut app, Duration::from_millis(134));
    let width = px(thumb_node(&app).0);
    let left = px(thumb_node(&app).1);
    assert!(
        width > 24.0 && (width - 24.98).abs() < 0.15,
        "the TweenSequence thumb at t=0.5 is 24.98 dp, got {width} dp"
    );
    // The centre travels the 20 dp inner length unclamped
    // (`_computeThumbPaintOffset`, `switch.dart:1696-1710`): left edge
    // `4 + 16 - 24.98/2 + 1.0676 * 20 = 28.86` dp at the midpoint.
    assert!(
        left > 28.0 && (left - 28.86).abs() < 0.15,
        "easeOutBack overshoots past the 28 dp inset at t=0.5, got {left} dp"
    );

    for _ in 0..20 {
        tick(&mut app, Duration::from_millis(16));
    }
    assert!((px(thumb_node(&app).0) - 24.0).abs() < f32::EPSILON);
    assert!((px(thumb_node(&app).1) - 28.0).abs() < f32::EPSILON);

    // Checkbox: the check flips value immediately and its stroke legs
    // grow over the 200 ms `_kToggleDuration` (`toggleable.dart:22`,
    // `checkbox.dart` `_drawCheck`). The strokes live on the mark
    // plate (root children: indicator, plate, disc).
    activate(&mut app, checkbox);
    let indicator = children_of(&app, checkbox)[0];
    let plate = children_of(&app, checkbox)[1];
    let strokes = children_of(&app, plate);
    let short_stroke = strokes[0];
    let long_stroke = strokes[1];
    let stroke_width = |app: &App, stroke: Entity| match app
        .world()
        .get::<Node>(stroke)
        .expect("check stroke")
        .width
    {
        Val::Px(width) => width,
        other => panic!("expected px stroke width, got {other:?}"),
    };
    assert!(
        stroke_width(&app, short_stroke) < 0.01,
        "the check starts hidden"
    );
    // The toggleable position curve is `Curves.easeIn` forward
    // (`toggleable.dart:161`): `easeIn(0.5) = 0.3154` for
    // `Cubic(0.42, 0, 1, 1)`. Flutter's `_CheckboxPainter` draws only the
    // shrink-morphing box before the midpoint and starts the check mark
    // at t=0.5 (`checkbox.dart:795-818`), so the glyph stays hidden here.
    tick(&mut app, Duration::from_millis(100));
    let size = stroke_width(&app, short_stroke);
    assert!(
        size < 0.01,
        "the check mark stays hidden before the checkbox midpoint, got {size} dp"
    );
    let indicator_width = match app
        .world()
        .get::<Node>(indicator)
        .expect("checkbox indicator")
        .width
    {
        Val::Px(width) => width,
        other => panic!("expected px indicator width, got {other:?}"),
    };
    assert!(
        indicator_width < 18.0 && indicator_width > 16.0,
        "the indicator box shrinks toward 16 dp at the midpoint, got {indicator_width} dp"
    );
    // Past the midpoint the first stroke leg grows over the first half
    // of the second half of the run (`_drawCheck` tShrink).
    tick(&mut app, Duration::from_millis(40));
    let size = stroke_width(&app, short_stroke);
    assert!(
        size > 0.0 && size < 7.36,
        "the short stroke leg grows after the midpoint, got {size} dp"
    );
    tick(&mut app, Duration::from_millis(250));
    // Settled: short leg 4.5*sqrt2 plus the 1 dp joint extension, long
    // leg 8.1*sqrt2 plus the extension (`checkbox.dart:830-844`).
    assert!((stroke_width(&app, short_stroke) - 7.36).abs() < 0.15);
    assert!((stroke_width(&app, long_stroke) - 12.46).abs() < 0.15);
    let indicator_width = match app
        .world()
        .get::<Node>(indicator)
        .expect("checkbox indicator")
        .width
    {
        Val::Px(width) => width,
        other => panic!("expected px indicator width, got {other:?}"),
    };
    assert!((indicator_width - 18.0).abs() < f32::EPSILON);

    // Chip: the check mark is revealed over the 195 ms select controller
    // with the `Interval(1 - 150/195, 1)` `fastOutSlowIn` tail
    // (`chip.dart:42-44,1067-1070`), drawing the stroke path
    // progressively: short leg first, then the long leg
    // (`chip.dart:2194-2205`).
    activate(&mut app, chip);
    let paint = children_of(&app, chip)[0];
    let checkmark = children_of(&app, paint)[0];
    assert_eq!(
        app.world()
            .get::<Node>(checkmark)
            .expect("chip checkmark")
            .display,
        Display::Flex
    );
    let plate = children_of(&app, checkmark)[0];
    let strokes = children_of(&app, plate);
    let stroke_width = |app: &App, entity: Entity| match app
        .world()
        .get::<Node>(entity)
        .expect("chip stroke")
        .width
    {
        Val::Px(width) => width,
        other => panic!("expected px stroke width, got {other:?}"),
    };
    assert_eq!(
        stroke_width(&app, strokes[0]),
        0.0,
        "the check mark starts undrawn"
    );
    assert_eq!(stroke_width(&app, strokes[1]), 0.0);
    // Halfway through the 195 ms select run the interval tail is at
    // `fastOutSlowIn(0.35) = 0.5`: short leg complete, long leg not started.
    tick(&mut app, Duration::from_micros(97_500));
    let full_short = 3.75_f32.hypot(3.75) + 2.0 * 20.0 / 24.0 / 2.0;
    assert!(
        (stroke_width(&app, strokes[0]) - full_short).abs() < 0.15,
        "short leg complete (with joint extension) at t=0.5, got {}",
        stroke_width(&app, strokes[0])
    );
    assert!(
        stroke_width(&app, strokes[1]) < 2.0,
        "long leg barely started at t=0.5, got {}",
        stroke_width(&app, strokes[1])
    );
    tick(&mut app, Duration::from_millis(200));
    let full_long = 6.75_f32.hypot(6.75) - 2.0 * 20.0 / 24.0 / 2.0;
    assert!(
        (stroke_width(&app, strokes[1]) - full_long).abs() < 0.05,
        "long leg complete at settle, got {}",
        stroke_width(&app, strokes[1])
    );

    // A settled control has no follow-up animation and emits no extra event.
    let settled = thumb_node(&app);
    for _ in 0..10 {
        tick(&mut app, Duration::from_millis(16));
    }
    assert!(
        app.world().resource::<Time>().elapsed_secs() >= 0.16,
        "the manual clock really advanced"
    );
    assert_eq!(thumb_node(&app), settled);
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true]);
    assert_eq!(
        app.world()
            .get::<Node>(checkmark)
            .expect("chip checkmark")
            .display,
        Display::Flex
    );
}

#[test]
fn reduced_motion_selection_snaps_to_the_instant_end_state() {
    let mut app = test_app();
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    let parent = root(&mut app);
    let theme = current_theme(&app);
    assert!(theme.reduced_motion);

    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true).spawn(&mut commands, parent, &theme)
    };
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Filter", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Root children: painted track, outline sibling, then the thumb.
    let thumb = children_of(&app, switch)[2];
    assert_matches!(
        app.world().get::<Node>(thumb).expect("thumb").width,
        Val::Px(width) if (width - 24.0).abs() < f32::EPSILON
    );

    // Reduced Motion snaps spatial selection transitions to their target
    // (`foundations/motion.rs:283-295`; the state-layer rule for spatial
    // motion is "instant"). The visual end state matches the normal-motion
    // settled state on the very same frame.
    activate(&mut app, switch);
    assert!(!switch_state(&app, switch).checked);
    assert_matches!(
        app.world().get::<Node>(thumb).expect("thumb").width,
        Val::Px(width) if (width - 16.0).abs() < f32::EPSILON
    );
    assert_matches!(
        app.world().get::<Node>(thumb).expect("thumb").margin.left,
        Val::Px(left) if (left - 12.0).abs() < f32::EPSILON
    );

    activate(&mut app, chip);
    assert!(chip_state(&app, chip).selected);
    let paint = children_of(&app, chip)[0];
    let checkmark = children_of(&app, paint)[0];
    assert_eq!(
        app.world()
            .get::<Node>(checkmark)
            .expect("checkmark")
            .display,
        Display::Flex
    );
    // Reduced motion snaps the stroke path to its full drawn widths.
    let chip_plate = children_of(&app, checkmark)[0];
    let chip_long = children_of(&app, chip_plate)[1];
    assert_matches!(
        app.world().get::<Node>(chip_long).expect("long stroke").width,
        Val::Px(width) if (width - 8.71).abs() < 0.05
    );

    activate(&mut app, checkbox);
    let plate = children_of(&app, checkbox)[1];
    let long_stroke = children_of(&app, plate)[1];
    assert_matches!(
        app.world().get::<Node>(long_stroke).expect("check stroke").width,
        Val::Px(width) if (width - 12.46).abs() < 0.15
    );

    let settled = (
        app.world().get::<Node>(thumb).expect("thumb").width,
        app.world().get::<Node>(checkmark).expect("checkmark").width,
    );
    tick(&mut app, Duration::from_millis(250));
    assert_eq!(
        (
            app.world().get::<Node>(thumb).expect("thumb").width,
            app.world().get::<Node>(checkmark).expect("checkmark").width,
        ),
        settled,
        "no follow-up animation starts after the instant transition"
    );
}

// ---------------------------------------------------------------------------
// Wave 4 additions
// ---------------------------------------------------------------------------

#[test]
fn switch_drag_with_ui_scale() {
    let mut app = test_app();
    app.world_mut().insert_resource(bevy::ui::UiScale(2.0));
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let toggled = observe_toggled(&mut app, switch);

    // 16 window px is 8 dp of the 20 dp travel (progress 0.4), below
    // the 0.5 commit threshold.
    app.world_mut().trigger(PointerDrag {
        entity: switch,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(16.0, 0.0),
        delta: Vec2::new(16.0, 0.0),
    });
    app.update();
    app.world_mut().trigger(PointerDragEnd {
        entity: switch,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(16.0, 0.0),
    });
    app.update();
    assert!(
        !switch_state(&app, switch).checked && toggled.lock().expect("toggle log").is_empty(),
        "an 8 dp drag does not commit"
    );
}
