use super::common::{
    activate, background_token, children_of, current_theme, has_text, hit_data, interaction,
    pointer_at, root, test_app, tick,
};

use super::{click_pointer, descendants, labeled_descendant};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::picking::events::{PointerClick, PointerDrag, PointerDragEnd};
use std::assert_matches;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::picking::pointer::PointerButton;
use bevy::prelude::{Node, Text, Vec2};
use bevy::text::TextColor;

use bevy::ui::{ComputedNode, InteractionDisabled, UiGlobalTransform, UiTransform, Val};

use bevy_ui_material::components::selection::pickers::Md3TimePickerField;

use bevy_ui_material::components::selection::{
    Md3DatePicker, Md3DatePickerMode, Md3DatePickerState, Md3PickerCancelled, Md3TimePicker,
    Md3TimePickerMode, Md3TimePickerState,
};

use bevy_ui_material::core::a11y::Md3A11yMeta;

use bevy_ui_material::core::events::{Md3Date, Md3TimePicked};

use bevy_ui_material::core::states::Md3Disabled;

use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::state_layer::disabled_color;

use bevy_ui_material::foundations::theme::ThemeTextColor;

/// Observes `Md3TimePicked` and records hour/minute pairs.
fn observe_time_picked(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<(u8, u8)>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3TimePicked>| {
            sink.lock()
                .expect("time log")
                .push((event.hour, event.minute));
        });
    events
}

/// Returns every hour digit of a time-picker dial.
///
/// Digits are recognised by their accessible `"{hour} o'clock"` label
/// (`src/components/selection/pickers.rs:601`).
fn dial_digits(app: &App, picker: Entity) -> Vec<Entity> {
    descendants(app, picker)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<Md3A11yMeta>(*entity)
                .and_then(|meta| meta.label.as_deref())
                .is_some_and(|label| label.ends_with("o'clock"))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Checkbox
// ---------------------------------------------------------------------------

/// Returns the rendered value of the `Hour` or `Minute` field of a picker.
///
/// Dial headers and input bodies both spawn a labelled button containing one
/// `HH`/`MM` text (`pickers.rs` `spawn_dial_time_field`/`spawn_time_field`).
fn picker_field_text(app: &App, picker: Entity, label: &str) -> String {
    let field = labeled_descendant(app, picker, label);
    children_of(app, field)
        .into_iter()
        .find_map(|child| app.world().get::<Text>(child).map(|text| text.0.clone()))
        .unwrap_or_else(|| panic!("{label:?} field renders no text"))
}

/// Delivers a `PointerClick` at `position` to `entity`.
pub(super) fn click_at(app: &mut App, entity: Entity, position: Vec2) {
    app.world_mut().trigger(PointerClick {
        entity,
        pointer: pointer_at(position),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::ZERO,
        count: 1,
    });
    app.update();
}

/// Delivers a complete `PointerDrag` gesture at `position` to `entity`.
fn drag_at(app: &mut App, entity: Entity, position: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: pointer_at(position),
        button: PointerButton::Primary,
        distance: position,
        delta: Vec2::ZERO,
    });
    app.update();
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer: pointer_at(position),
        button: PointerButton::Primary,
        distance: position,
    });
    app.update();
}

/// Fakes the 256 dp dial layout so pointer maths can run headlessly.
///
/// `UiGlobalTransform` maps node-local coordinates to global ones, so the fake
/// transform is centred in a 256x256 dial. A pointer at `(128 + 100, 128)`
/// therefore sits on the 3 o'clock marker.
pub(super) fn install_dial_layout(app: &mut App, picker: Entity) -> Entity {
    let dial = descendants(app, picker)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Node>(*entity)
                .is_some_and(|node| node.width == Val::Px(256.0) && node.height == Val::Px(256.0))
        })
        .expect("time dial surface");
    app.world_mut().entity_mut(dial).insert((
        ComputedNode {
            size: Vec2::splat(256.0),
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_translation(Vec2::splat(128.0)),
    ));
    dial
}

/// Returns the radial hand of a dial (2 dp wide since md-inputs WP-9/TP3).
pub(super) fn dial_hand(app: &App, dial: Entity) -> Entity {
    descendants(app, dial)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Node>(*entity)
                .is_some_and(|node| node.width == Val::Px(2.0) && node.height != Val::Px(0.0))
        })
        .expect("dial hand")
}

/// Returns the five-minute marker labels of the active minute ring.
pub(super) fn minute_digits(app: &App, picker: Entity) -> Vec<Entity> {
    descendants(app, picker)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<Md3A11yMeta>(*entity)
                .and_then(|meta| meta.label.as_deref())
                .is_some_and(|label| label.ends_with("minutes"))
        })
        .collect()
}

#[test]
fn time_picker_state_clamps_wraps_and_reports() {
    // Out-of-range inputs clamp on construction (`pickers.rs:1022-1034`).
    let mut state = Md3TimePickerState::new(99, 99, false);
    assert_eq!(state.hour, 23);
    assert_eq!(state.minute, 59);
    assert!(state.is_pm());
    assert_eq!(state.display_hour(), 11);

    assert_eq!(state.set_hour(24), 23);
    assert_eq!(state.set_hour(13), 13);
    assert_eq!(state.set_minute(60), 59);
    assert_eq!(state.set_minute(5), 5);

    // Hour and minute wrap in both directions (`pickers.rs:1071-1101`).
    assert_eq!(state.increment_hour(), 14);
    assert_eq!(state.decrement_hour(), 13);
    let _ = state.set_hour(23);
    assert_eq!(state.increment_hour(), 0);
    let _ = state.set_hour(0);
    assert_eq!(state.decrement_hour(), 23);
    let _ = state.set_minute(59);
    assert_eq!(state.increment_minute(), 0);
    let _ = state.set_minute(0);
    assert_eq!(state.decrement_minute(), 59);

    // 12-hour presentation maps 0 and 12 to 12, and uses the raw hour in
    // 24-hour mode (`pickers.rs:1103-1119`).
    let _ = state.set_hour(0);
    state.use_24h = false;
    assert_eq!(state.display_hour(), 12);
    assert!(!state.is_pm());
    let _ = state.set_hour(12);
    assert_eq!(state.display_hour(), 12);
    assert!(state.is_pm());
    let _ = state.set_minute(0);
    let event = state.picked_event(Entity::PLACEHOLDER);
    assert_eq!((event.hour, event.minute), (12, 0));

    let three = Md3TimePickerState::new(3, 30, false);
    assert!((three.hour_dial_angle() - 3.0 / 12.0 * core::f32::consts::TAU).abs() < f32::EPSILON);
    assert!((three.minute_dial_angle() - 0.5 * core::f32::consts::TAU).abs() < f32::EPSILON);

    let mut twenty_four = Md3TimePickerState::new(13, 5, true);
    assert_eq!(twenty_four.display_hour(), 13);
    let _ = twenty_four.set_hour(0);
    assert_eq!(twenty_four.display_hour(), 0);
}

#[test]
fn time_picker_dial_selection_repaints_and_confirms() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let dial12 = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(13, 5, false)
            .mode(Md3TimePickerMode::Dial)
            .spawn(&mut commands, parent, &theme)
    };
    let dial24 = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(13, 5, true)
            .mode(Md3TimePickerMode::Dial)
            .spawn(&mut commands, parent, &theme)
    };
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(7, 45, false)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // The 12-hour dial renders one digit per hour 1..=12 and marks the active
    // one; the 24-hour dial renders 00..=23 on two rings (`pickers.rs`).
    let twelve = dial_digits(&app, dial12);
    let twenty_four = dial_digits(&app, dial24);
    assert_eq!(twelve.len(), 12);
    assert_eq!(twenty_four.len(), 24);
    assert_eq!(
        twelve
            .iter()
            .filter(|entity| interaction(&app, **entity).selected)
            .count(),
        1
    );
    assert_eq!(
        twenty_four
            .iter()
            .filter(|entity| interaction(&app, **entity).selected)
            .count(),
        1
    );

    // 13:05 presents hour 1; the "1 o'clock" digit carries the primary pill.
    let one = labeled_descendant(&app, dial12, "1 o'clock");
    let eleven = labeled_descendant(&app, dial12, "11 o'clock");
    assert_eq!(background_token(&app, one), Some(SemanticToken::Primary));
    assert_eq!(background_token(&app, eleven), None);
    assert_eq!(picker_field_text(&app, dial12, "Hour"), "1");
    assert_eq!(picker_field_text(&app, dial12, "Minute"), "05");

    // Selecting "11" on the 12-hour dial keeps the PM half -> 23:05, moves the
    // active pill, and repaints the headline.
    click_pointer(&mut app, eleven);
    let state = app
        .world()
        .get::<Md3TimePickerState>(dial12)
        .expect("time picker state");
    assert_eq!((state.hour, state.minute), (23, 5));
    assert_eq!(background_token(&app, one), None);
    // WP-11/TP4: picking the hour advances to the minute ring, so the
    // hour digits are respawned away and the pill assertion moves to
    // the headline readout.
    assert_eq!(
        state.active_field,
        Md3TimePickerField::Minute,
        "hour pick auto-advances to the minute ring"
    );
    assert_eq!(background_token(&app, eleven), None);
    assert_eq!(picker_field_text(&app, dial12, "Hour"), "11");
    assert_eq!(picker_field_text(&app, dial12, "Minute"), "05");

    // `OK` confirms through `Md3TimePicked`.
    let picked = observe_time_picked(&mut app, dial12);
    let ok = labeled_descendant(&app, dial12, "OK");
    activate(&mut app, ok);
    assert_eq!(*picked.lock().expect("time log"), vec![(23, 5)]);

    // Return to the hour ring (WP-11 auto-advance left it on minute),
    // then programmatic state mutation repaints dial and headline.
    let hour_field = labeled_descendant(&app, dial12, "Hour");
    click_pointer(&mut app, hour_field);
    let _ = app
        .world_mut()
        .get_mut::<Md3TimePickerState>(dial12)
        .expect("time picker state")
        .set_hour(7);
    app.update();
    assert_eq!(picker_field_text(&app, dial12, "Hour"), "7");
    assert_eq!(picker_field_text(&app, dial12, "Minute"), "05");
    let seven = labeled_descendant(&app, dial12, "7 o'clock");
    assert_eq!(background_token(&app, seven), Some(SemanticToken::Primary));
    assert_eq!(background_token(&app, eleven), None);

    // The 24-hour dial sets the hour directly.
    let twenty_three = labeled_descendant(&app, dial24, "23 o'clock");
    activate(&mut app, twenty_three);
    assert_eq!(
        app.world()
            .get::<Md3TimePickerState>(dial24)
            .expect("time picker state")
            .hour,
        23
    );

    // A disabled picker ignores dial activation.
    assert!(
        app.world()
            .entity(disabled)
            .get::<InteractionDisabled>()
            .is_some()
    );
    assert_matches!(app.world().entity(disabled).get::<Md3Disabled>(), Some(_));
    let disabled_eleven = labeled_descendant(&app, disabled, "11 o'clock");
    click_pointer(&mut app, disabled_eleven);
    assert_eq!(
        app.world()
            .get::<Md3TimePickerState>(disabled)
            .expect("time picker state")
            .hour,
        7
    );
}

#[test]
fn time_picker_input_fields_repaint_after_state_changes() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let input = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(7, 45, false)
            .mode(Md3TimePickerMode::Input)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Input and scroll modes render `HH : MM` text fields instead of a dial.
    assert!(dial_digits(&app, input).is_empty());
    let hour_field = labeled_descendant(&app, input, "Hour");
    let hour_text = children_of(&app, hour_field)
        .first()
        .copied()
        .expect("hour value text");
    assert_eq!(
        app.world().get::<Text>(hour_text).expect("hour text").0,
        "7"
    );

    // Mutating the state repaints the input fields and the AM/PM badge.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TimePickerState>(input)
            .expect("time picker state");
        let _ = state.set_minute(30);
        let _ = state.set_hour(21);
    }
    app.update();
    let minute_field = labeled_descendant(&app, input, "Minute");
    let minute_text = children_of(&app, minute_field)
        .first()
        .copied()
        .expect("minute value text");
    assert_eq!(
        app.world().get::<Text>(minute_text).expect("minute text").0,
        "30"
    );
    // 21:30 in a 12-hour picker shows 09 PM, like Flutter's
    // `formatHour(alwaysUse24HourFormat: false)` (`time_picker.dart:2170`).
    assert_eq!(
        app.world().get::<Text>(hour_text).expect("hour text").0,
        "9"
    );
    assert!(has_text(&app, input, "PM"));
}

// ---------------------------------------------------------------------------
// Time picker dial interaction
// ---------------------------------------------------------------------------

/// Pointer clicks and drags on the 256 dp dial map the angle to the active ring
/// and repaint the value, hand, and selection circle live, exactly like
/// Flutter's `_handleTapUp`/`_handlePanUpdate`.
#[test]
fn time_picker_dial_pointer_click_and_drag_update_live() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .mode(Md3TimePickerMode::Dial)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let dial = install_dial_layout(&mut app, picker);
    app.update();

    assert_eq!(picker_field_text(&app, picker, "Hour"), "10");
    assert_eq!(picker_field_text(&app, picker, "Minute"), "30");
    assert!(has_text(&app, picker, "AM"));

    let hand_angle_matches = |app: &App, expected: f32| {
        let hand = dial_hand(app, dial);
        let actual = app
            .world()
            .get::<UiTransform>(hand)
            .expect("dial hand transform")
            .rotation
            .as_radians();
        // `Rot2::as_radians` normalises into (-pi, pi], so compare modulo TAU.
        let tau = core::f32::consts::TAU;
        let delta = (actual - expected).rem_euclid(tau);
        delta.min(tau - delta) < 1e-3
    };
    assert!(
        hand_angle_matches(&app, 10.0 / 12.0 * core::f32::consts::TAU),
        "the spawn hand points at 10 o'clock"
    );

    // A tap at 3 o'clock selects hour 3 in the AM half and, since
    // WP-11/TP4, auto-advances to the minute ring (hour digits are
    // respawned away; the headline keeps the readout).
    click_at(&mut app, dial, Vec2::new(228.0, 128.0));
    let state = *app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("time picker state");
    assert_eq!((state.hour, state.minute), (3, 30));
    assert_eq!(
        state.active_field,
        Md3TimePickerField::Minute,
        "hour tap auto-advances to the minute ring"
    );
    assert!(
        dial_digits(&app, picker).is_empty(),
        "hour digits respawned away"
    );
    assert_eq!(picker_field_text(&app, picker, "Hour"), "3");
    // The tap puts the hand on the picked hour at once
    // (`_updateThetaForPan`); the ring switch then tweens it over 200 ms
    // on `standardEasing`, which is `Curves.fastOutSlowIn` for material:
    // from 3 o'clock (pi/2) to minute 30 (pi), so at the midpoint
    // (`fastOutSlowIn(0.5) = 0.7756`) it sits at ~2.789 rad.
    tick(&mut app, Duration::from_millis(100));
    {
        let hand = dial_hand(&app, dial);
        let actual = app
            .world()
            .get::<UiTransform>(hand)
            .expect("dial hand transform")
            .rotation
            .as_radians();
        let tau = core::f32::consts::TAU;
        let delta = (actual - 2.789).rem_euclid(tau);
        assert!(
            delta.min(tau - delta) < 0.06,
            "the hand is mid-tween at ~2.789 rad, got {actual}"
        );
    }
    tick(&mut app, Duration::from_millis(100));
    assert!(
        hand_angle_matches(&app, 0.5 * core::f32::consts::TAU),
        "the hand follows the tap onto the minute stop"
    );

    // Back to the hour ring via the HH headline field, then dragging
    // to 9 o'clock moves the hour live without touching the minute.
    let hour_field = labeled_descendant(&app, picker, "Hour");
    click_pointer(&mut app, hour_field);
    drag_at(&mut app, dial, Vec2::new(28.0, 128.0));
    let state = *app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("time picker state");
    assert_eq!((state.hour, state.minute), (9, 30));
    // WP-11/TP4: releasing the hour drag advances to the minute ring,
    // so the hour digits are gone and the hand settles on minute 30.
    assert_eq!(state.active_field, Md3TimePickerField::Minute);
    assert!(dial_digits(&app, picker).is_empty());
    tick(&mut app, Duration::from_millis(200));
    assert!(
        hand_angle_matches(&app, 0.5 * core::f32::consts::TAU),
        "the hand follows the drag onto the minute stop"
    );

    // The MM headline field switches the dial to the minute ring.
    let minute_field = labeled_descendant(&app, picker, "Minute");
    click_pointer(&mut app, minute_field);
    assert_eq!(
        app.world()
            .get::<Md3TimePickerState>(picker)
            .expect("time picker state")
            .active_field,
        Md3TimePickerField::Minute
    );
    assert!(dial_digits(&app, picker).is_empty());
    assert_eq!(minute_digits(&app, picker).len(), 12);
    assert_eq!(
        background_token(&app, labeled_descendant(&app, picker, "30 minutes")),
        Some(SemanticToken::Primary),
        "the minute selection circle starts on 30"
    );

    // A drag that starts on a minute label still drives the dial: the handler
    // walks up to the owning 256 dp surface.
    let thirty = labeled_descendant(&app, picker, "30 minutes");
    drag_at(&mut app, thirty, Vec2::new(228.0, 128.0));
    let state = *app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("time picker state");
    assert_eq!((state.hour, state.minute), (9, 15));
    assert_eq!(picker_field_text(&app, picker, "Minute"), "15");
    assert_eq!(
        background_token(&app, labeled_descendant(&app, picker, "15 minutes")),
        Some(SemanticToken::Primary)
    );
    tick(&mut app, Duration::from_millis(200));
    assert!(
        hand_angle_matches(&app, 0.25 * core::f32::consts::TAU),
        "the minute hand follows the drag"
    );

    // A tap on the dial rounds the minute to the nearest five-minute mark.
    click_at(&mut app, dial, Vec2::new(128.0, 228.0));
    let state = *app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("time picker state");
    assert_eq!((state.hour, state.minute), (9, 30));
    assert_eq!(picker_field_text(&app, picker, "Minute"), "30");

    // A drag keeps the exact minute. The trailing `PointerClick` that Bevy
    // emits when the gesture ends must not re-round it; a fresh tap does.
    let off_marker = Vec2::new(
        128.0 + 100.0 * (52.0_f32 / 60.0 * core::f32::consts::TAU).sin(),
        128.0 - 100.0 * (52.0_f32 / 60.0 * core::f32::consts::TAU).cos(),
    );
    app.world_mut().trigger(PointerDrag {
        entity: dial,
        pointer: pointer_at(off_marker),
        button: PointerButton::Primary,
        distance: off_marker,
        delta: Vec2::ZERO,
    });
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3TimePickerState>(picker)
            .expect("time picker state")
            .minute,
        52
    );
    app.world_mut().trigger(PointerClick {
        entity: dial,
        pointer: pointer_at(off_marker),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::from_millis(120),
        count: 1,
    });
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3TimePickerState>(picker)
            .expect("time picker state")
            .minute,
        52,
        "a drag is not re-rounded by its trailing click"
    );
    app.world_mut().trigger(PointerDragEnd {
        entity: dial,
        pointer: pointer_at(off_marker),
        button: PointerButton::Primary,
        distance: off_marker,
    });
    app.update();
    click_at(&mut app, dial, off_marker);
    assert_eq!(
        app.world()
            .get::<Md3TimePickerState>(picker)
            .expect("time picker state")
            .minute,
        50,
        "a fresh tap rounds to the five-minute marker"
    );
}

/// The `HH`/`MM` headline fields switch rings, the `AM`/`PM` badge flips the
/// period, and `OK`/`Cancel` commit or roll back the pending value.
#[test]
fn time_picker_fields_period_and_actions_are_interactive() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(13, 5, false)
            .mode(Md3TimePickerMode::Dial)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // 13:05 renders as 01 PM in the 12-hour headline.
    assert_eq!(picker_field_text(&app, picker, "Hour"), "1");
    assert_eq!(picker_field_text(&app, picker, "Minute"), "05");
    assert!(has_text(&app, picker, "PM"));
    assert_eq!(dial_digits(&app, picker).len(), 12);
    assert_eq!(
        background_token(&app, labeled_descendant(&app, picker, "1 o'clock")),
        Some(SemanticToken::Primary)
    );

    // Minute segment -> minute ring.
    let minute_field = labeled_descendant(&app, picker, "Minute");
    click_pointer(&mut app, minute_field);
    assert_eq!(
        app.world()
            .get::<Md3TimePickerState>(picker)
            .expect("time picker state")
            .active_field,
        Md3TimePickerField::Minute
    );
    assert!(dial_digits(&app, picker).is_empty());
    assert_eq!(
        background_token(&app, labeled_descendant(&app, picker, "05 minutes")),
        Some(SemanticToken::Primary)
    );

    // Hour segment -> hour ring again.
    let hour_field = labeled_descendant(&app, picker, "Hour");
    click_pointer(&mut app, hour_field);
    assert_eq!(
        app.world()
            .get::<Md3TimePickerState>(picker)
            .expect("time picker state")
            .active_field,
        Md3TimePickerField::Hour
    );
    assert_eq!(dial_digits(&app, picker).len(), 12);

    // Both period halves are visible; clicking the inactive AM flips
    // 13:05 to 01:05, clicking PM flips it back (a click on the already
    // selected half is a no-op, like Flutter's `_setAm`/`_setPm`).
    assert!(has_text(&app, picker, "AM"));
    assert!(has_text(&app, picker, "PM"));
    let pm_badge = labeled_descendant(&app, picker, "PM");
    click_pointer(&mut app, pm_badge);
    let state = *app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("time picker state");
    assert_eq!(
        (state.hour, state.minute),
        (13, 5),
        "clicking the already selected PM half keeps 13:05"
    );
    let am_badge = labeled_descendant(&app, picker, "AM");
    click_pointer(&mut app, am_badge);
    let state = *app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("time picker state");
    assert_eq!((state.hour, state.minute), (1, 5));
    assert_eq!(picker_field_text(&app, picker, "Hour"), "1");
    let pm_badge = labeled_descendant(&app, picker, "PM");
    click_pointer(&mut app, pm_badge);
    assert_eq!(
        app.world()
            .get::<Md3TimePickerState>(picker)
            .expect("time picker state")
            .hour,
        13
    );

    // `OK` confirms the pending time.
    let picked = observe_time_picked(&mut app, picker);
    let ok = labeled_descendant(&app, picker, "OK");
    click_pointer(&mut app, ok);
    assert_eq!(*picked.lock().expect("time log"), vec![(13, 5)]);

    // A later edit is discarded by `Cancel`, which also reports the event.
    let dial = install_dial_layout(&mut app, picker);
    let cancelled = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&cancelled);
    app.world_mut()
        .entity_mut(picker)
        .observe(move |_: On<Md3PickerCancelled>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    click_at(&mut app, dial, Vec2::new(28.0, 128.0));
    assert_eq!(
        app.world()
            .get::<Md3TimePickerState>(picker)
            .expect("time picker state")
            .hour,
        21
    );
    let cancel = labeled_descendant(&app, picker, "Cancel");
    click_pointer(&mut app, cancel);
    let state = *app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("time picker state");
    assert_eq!((state.hour, state.minute), (13, 5));
    assert_eq!(state.active_field, Md3TimePickerField::Hour);
    assert_eq!(cancelled.load(Ordering::SeqCst), 1);
    assert!(has_text(&app, picker, "PM"));
    assert_eq!(picker_field_text(&app, picker, "Hour"), "1");
    assert_eq!(picker_field_text(&app, picker, "Minute"), "05");
}

// ---------------------------------------------------------------------------
// Animation / reduced motion
// ---------------------------------------------------------------------------

#[test]
fn disabled_time_picker_dims_actions_and_fields_and_blocks_confirmation() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(7, 0, true)
            .mode(Md3TimePickerMode::Input)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let solved_alpha = disabled_color(&theme.color_scheme(), 0.38).to_srgba().alpha;

    for label in ["Cancel", "OK"] {
        let action = labeled_descendant(&app, picker, label);
        assert_matches!(app.world().entity(action).get::<Md3Disabled>(), Some(_));
        assert!(
            app.world()
                .entity(action)
                .get::<InteractionDisabled>()
                .is_some()
        );
        let text = children_of(&app, action)[0];
        assert!(
            app.world().entity(text).get::<ThemeTextColor>().is_none(),
            "disabled actions cannot keep the primary theme token"
        );
        let alpha = app
            .world()
            .get::<TextColor>(text)
            .expect("action colour")
            .0
            .to_srgba()
            .alpha;
        assert!(
            (alpha - solved_alpha).abs() < 0.001,
            "{label} dims to the solved 38 % onSurface, got {alpha}"
        );
    }

    let hour = descendants(&app, picker)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Text>(*entity)
                .is_some_and(|text| text.0 == "07")
        })
        .expect("hour field");
    let alpha = app
        .world()
        .get::<TextColor>(hour)
        .expect("hour colour")
        .0
        .to_srgba()
        .alpha;
    assert!(
        (alpha - solved_alpha).abs() < 0.001,
        "disabled HH:MM digits dim to the solved 38 %, got {alpha}"
    );

    let picked = observe_time_picked(&mut app, picker);
    let ok = labeled_descendant(&app, picker, "OK");
    activate(&mut app, ok);
    assert!(
        picked.lock().expect("picked log").is_empty(),
        "a disabled time picker must not emit Md3TimePicked"
    );
}

#[test]
fn date_and_time_picker_cancel_restores_the_last_confirmed_value() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let date_state =
        Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 1, 5));
    let date_picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(date_state).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let _ = app
        .world_mut()
        .get_mut::<Md3DatePickerState>(date_picker)
        .expect("date state")
        .select(Md3Date::new(2026, 1, 20));
    app.update();
    let date_cancelled = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&date_cancelled);
    app.world_mut()
        .entity_mut(date_picker)
        .observe(move |_: On<Md3PickerCancelled>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    let date_cancel = labeled_descendant(&app, date_picker, "Cancel");
    activate(&mut app, date_cancel);
    assert_eq!(
        app.world()
            .get::<Md3DatePickerState>(date_picker)
            .expect("date state")
            .selection
            .start(),
        Md3Date::new(2026, 1, 5),
        "Cancel restores the pending day selection"
    );
    assert_eq!(date_cancelled.load(Ordering::SeqCst), 1);

    // OK commits the pending value; a following Cancel reverts to that commit.
    let _ = app
        .world_mut()
        .get_mut::<Md3DatePickerState>(date_picker)
        .expect("date state")
        .select(Md3Date::new(2026, 1, 20));
    let date_ok = labeled_descendant(&app, date_picker, "OK");
    activate(&mut app, date_ok);
    let _ = app
        .world_mut()
        .get_mut::<Md3DatePickerState>(date_picker)
        .expect("date state")
        .select(Md3Date::new(2026, 1, 25));
    activate(&mut app, date_cancel);
    assert_eq!(
        app.world()
            .get::<Md3DatePickerState>(date_picker)
            .expect("date state")
            .selection
            .start(),
        Md3Date::new(2026, 1, 20),
        "Cancel restores the value confirmed by OK"
    );

    let time_picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let _ = app
        .world_mut()
        .get_mut::<Md3TimePickerState>(time_picker)
        .expect("time state")
        .set_hour(14);
    let time_cancel = labeled_descendant(&app, time_picker, "Cancel");
    activate(&mut app, time_cancel);
    let state = *app
        .world()
        .get::<Md3TimePickerState>(time_picker)
        .expect("time state");
    assert_eq!((state.hour, state.minute), (10, 30));

    let _ = app
        .world_mut()
        .get_mut::<Md3TimePickerState>(time_picker)
        .expect("time state")
        .set_hour(14);
    let time_ok = labeled_descendant(&app, time_picker, "OK");
    activate(&mut app, time_ok);
    let _ = app
        .world_mut()
        .get_mut::<Md3TimePickerState>(time_picker)
        .expect("time state")
        .set_hour(8);
    let time_cancel_again = labeled_descendant(&app, time_picker, "Cancel");
    activate(&mut app, time_cancel_again);
    let state = *app
        .world()
        .get::<Md3TimePickerState>(time_picker)
        .expect("time state");
    assert_eq!((state.hour, state.minute), (14, 30));
}

#[test]
fn time_picker_container_animates_on_mode_switch() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .mode(Md3TimePickerMode::Dial)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Dial (392dp) -> input (256dp): Flutter animates width +
    // maxHeight only (`time_picker.dart:2694`); form swaps instantly.
    let set_mode = |app: &mut App, mode: Md3TimePickerMode| {
        app.world_mut()
            .get_mut::<Md3TimePickerState>(picker)
            .expect("time picker state")
            .mode = mode;
    };
    let node_height = |app: &App| app.world().get::<Node>(picker).expect("picker node").height;
    set_mode(&mut app, Md3TimePickerMode::Input);
    app.update();
    tick(&mut app, Duration::from_millis(100));
    assert!(
        (super::helpers::px(node_height(&app)) - 256.0).abs() < 1e-3,
        "height jumps to input height"
    );
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(node_height(&app), Val::Auto);
    // Input -> dial: height eases up from the 300dp floor.
    set_mode(&mut app, Md3TimePickerMode::Dial);
    app.update();
    tick(&mut app, Duration::from_millis(100));
    assert!(
        (320.0..340.0).contains(&super::helpers::px(node_height(&app))),
        "height eases up ~329dp"
    );
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(node_height(&app), Val::Auto);
}

// ---------------------------------------------------------------------------
// Selection reconciliation (T022)
// ---------------------------------------------------------------------------

#[test]
fn time_picker_action_and_help_text_are_configurable() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .cancel_text("Discard")
            .confirm_text("Save")
            .help_text("Choose time")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert!(has_text(&app, picker, "Choose time"));
    assert!(has_text(&app, picker, "Discard"));
    assert!(has_text(&app, picker, "Save"));
    assert!(!has_text(&app, picker, "Cancel"));
    assert!(!has_text(&app, picker, "OK"));
}

use super::common::{press_logical_key, type_text};
use bevy_ui_material::components::text_inputs::Md3TextFieldState;

/// Input-mode time fields commit typed digits on Enter: a valid hour and
/// minute update the picker state (and confirm through OK), while an
/// out-of-range hour is rejected and latches the field error.
#[test]
fn time_picker_input_mode_types_hour_and_minute() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(7, 45, true)
            .mode(Md3TimePickerMode::Input)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // The two real text fields, identified by their initial values.
    let field_with_value = |app: &App, needle: &str| -> Entity {
        descendants(app, picker)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Md3TextFieldState>(*entity)
                    .is_some_and(|state| state.value == needle)
            })
            .unwrap_or_else(|| panic!("no time field with value {needle:?}"))
    };
    let hour_field = field_with_value(&app, "07");
    let minute_field = field_with_value(&app, "45");
    let picked = observe_time_picked(&mut app, picker);

    // Type an invalid hour (95 in 24-hour mode): Enter rejects it, latches
    // the field error, and leaves the picker state untouched.
    click_pointer(&mut app, hour_field);
    type_text(&mut app, "95");
    press_logical_key(
        &mut app,
        bevy::input::keyboard::KeyCode::Enter,
        bevy::input::keyboard::Key::Enter,
    );
    let state = app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("time picker state");
    assert_eq!(state.hour, 7, "an invalid hour does not move the picker");
    let hour_state = app
        .world()
        .get::<Md3TextFieldState>(hour_field)
        .expect("hour field state");
    assert!(
        !hour_state.error_text.is_empty() || hour_state.error_decoration,
        "the invalid commit latches the field error"
    );

    // Type a valid hour and minute; Enter commits both into the state.
    click_pointer(&mut app, hour_field);
    type_text(&mut app, "21");
    press_logical_key(
        &mut app,
        bevy::input::keyboard::KeyCode::Enter,
        bevy::input::keyboard::Key::Enter,
    );
    click_pointer(&mut app, minute_field);
    type_text(&mut app, "30");
    press_logical_key(
        &mut app,
        bevy::input::keyboard::KeyCode::Enter,
        bevy::input::keyboard::Key::Enter,
    );
    let state = app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("time picker state");
    assert_eq!(
        (state.hour, state.minute),
        (21, 30),
        "typed digits commit into the picker state on Enter"
    );
    let hour_state = app
        .world()
        .get::<Md3TextFieldState>(hour_field)
        .expect("hour field state");
    assert_eq!(hour_state.value, "21", "the field normalizes to two digits");
    assert!(
        hour_state.error_text.is_empty(),
        "a valid commit clears the error"
    );

    // OK confirms the typed time.
    let ok = labeled_descendant(&app, picker, "OK");
    activate(&mut app, ok);
    assert_eq!(*picked.lock().expect("time log"), vec![(21, 30)]);
}

/// Smoke: `md_time_picker` spawns the picker state at the requested time.
#[test]
fn md_time_picker_wrapper_spawns_root_state() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        bevy_ui_material::components::selection::md_time_picker(
            &mut commands,
            parent,
            &theme,
            9,
            30,
            false,
        )
    };
    app.update();
    let state = app
        .world()
        .entity(picker)
        .get::<Md3TimePickerState>()
        .expect("md_time_picker root state");
    assert_eq!((state.hour, state.minute), (9, 30));
    assert!(!state.use_24h);
}

/// Issue #30: disabled picker controls leave the tab order instead of
/// keeping `TabIndex(0)` beside `InteractionDisabled`, and rejoin it when the
/// picker is re-enabled at runtime.
#[test]
fn disabled_time_picker_controls_have_no_tab_stops() {
    use bevy::input_focus::tab_navigation::TabIndex;
    use bevy::ui::InteractionDisabled;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(7, 0, true)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let dead_tab_stops = |app: &App| {
        descendants(app, picker)
            .into_iter()
            .filter(|entity| {
                let entity = app.world().entity(*entity);
                entity.get::<TabIndex>().is_some() && entity.get::<InteractionDisabled>().is_some()
            })
            .count()
    };
    assert_eq!(
        dead_tab_stops(&app),
        0,
        "disabled picker controls must leave the tab order"
    );

    // Re-enabling at runtime restores their tab stops.
    app.world_mut()
        .get_mut::<Md3TimePickerState>(picker)
        .expect("time picker state")
        .disabled = false;
    app.update();
    app.update();
    let live = descendants(&app, picker)
        .into_iter()
        .filter(|entity| app.world().entity(*entity).get::<TabIndex>().is_some())
        .count();
    assert!(live > 0, "re-enabled picker controls rejoin the tab order");
}

/// `MaterialLocalizations.formatHour` pads the hour in 24-hour mode only
/// (issue #143).
#[test]
fn twelve_hour_mode_shows_the_hour_without_a_leading_zero() {
    for (hour, use_24h, expected, readout) in [
        (9, false, "9", "9 : 05"),
        (0, false, "12", "12 : 05"),
        (21, false, "9", "9 : 05"),
        (9, true, "09", "09 : 05"),
        (0, true, "00", "00 : 05"),
    ] {
        let mut app = test_app();
        let parent = root(&mut app);
        let theme = current_theme(&app);
        let mut commands = app.world_mut().commands();
        let dial = Md3TimePicker::new(hour, 5, use_24h)
            .mode(Md3TimePickerMode::Dial)
            .spawn(&mut commands, parent, &theme);
        app.update();
        assert_eq!(picker_field_text(&app, dial, "Hour"), expected);
        assert_eq!(picker_field_text(&app, dial, "Minute"), "05");
        let _ = labeled_descendant(&app, dial, readout);
    }
}
