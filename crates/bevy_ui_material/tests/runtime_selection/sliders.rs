use super::common::{
    a11y_meta, assert_percent, background_token, children_of, current_theme, hit_data, interaction,
    pointer, release_pointer, root, slider_state, test_app, tick,
};

use super::{descendants, press_pointer};

use std::assert_matches;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::picking::events::{PointerCancel, PointerDragStart};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::{Node, Text};

use bevy::ui::{Display, InteractionDisabled, Val};

use bevy_ui_material::components::selection::{
    Md3ShowValueIndicator, Md3Slider, Md3SliderChangeEnd, Md3SliderChangeStart,
    Md3SliderOrientation, Md3SliderState, Md3SliderValueBubble,
};

use bevy_ui_material::core::events::Md3SliderChanged;

use bevy_ui_material::core::states::Md3Disabled;

use bevy_ui_material::foundations::color::SemanticToken;

use bevy_ui_material::{SliderRange, SliderStep, SliderValue, ValueChange};

/// Records `(value, range_end, committed)` tuples for slider events.
type SliderEventLog = Arc<Mutex<Vec<(f32, Option<f32>, bool)>>>;

/// Observes `Md3SliderChanged` and records value, range end, and commit flag.
fn observe_slider(app: &mut App, entity: Entity) -> SliderEventLog {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3SliderChanged>| {
            sink.lock()
                .expect("slider log")
                .push((event.value, event.range_end, event.committed));
        });
    events
}

/// Observes `Md3SliderChangeStart` and records value/range-end pairs.
fn observe_slider_change_start(
    app: &mut App,
    entity: Entity,
) -> Arc<Mutex<Vec<(f32, Option<f32>)>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3SliderChangeStart>| {
            sink.lock()
                .expect("slider start log")
                .push((event.value, event.range_end));
        });
    events
}

/// Observes `Md3SliderChangeEnd` and records value/range-end pairs.
fn observe_slider_change_end(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<(f32, Option<f32>)>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3SliderChangeEnd>| {
            sink.lock()
                .expect("slider end log")
                .push((event.value, event.range_end));
        });
    events
}

#[test]
fn slider_native_value_change_snaps_clamps_and_updates_visuals() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .steps(Some(5))
            .value(10.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Discrete slider: five divisions over 0..100 means a 20-unit step and six
    // stops (`sliders_menus.rs:284-296,572-575`).
    assert_eq!(slider_state(&app, slider).steps, Some(5));
    assert_eq!(slider_state(&app, slider).stops().len(), 6);
    // WP-7/SL3: the native step is zeroed (Md3 owns the keyboard
    // contract; drag payloads are snapped by the reconciler).
    assert_eq!(
        app.world()
            .get::<SliderStep>(slider)
            .expect("native slider step")
            .0,
        0.0
    );
    let range = app
        .world()
        .get::<SliderRange>(slider)
        .expect("slider range");
    assert_eq!((range.start(), range.end()), (0.0, 100.0));

    // A standard slider's handle is the 20 dp-wide child (it carries no
    // native `SliderThumb` marker; see the spawn note in `slider.rs`).
    let thumb = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(20.0))
        })
        .expect("primary thumb");
    // WP-6/SL5: the initial paint discretizes (10 is halfway between
    // stops 0 and 20, rounds to 20) while the stored value stays 10.
    assert_percent(
        app.world().get::<Node>(thumb).expect("thumb node").left,
        20.0,
    );
    let events = observe_slider(&mut app, slider);

    // `ValueChange<f32>` is what `slider_on_drag` / `slider_on_drag_end` emit
    // (`bevy_ui_widgets-0.20.1/src/slider.rs:496-556`); the crate's observer
    // snaps and clamps it, mirrors the snapped value back into the native
    // widget, and raises the dragged state layer (`sliders_menus.rs`).
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 37.0,
        is_final: false,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).value, 40.0);
    assert_eq!(
        app.world()
            .get::<SliderValue>(slider)
            .expect("native slider value")
            .0,
        40.0,
        "the native value is re-synchronised with the snapped Material value"
    );
    assert_eq!(
        a11y_meta(&app, slider).numeric_value,
        Some(40.0),
        "the accessibility value tracks the snapped value"
    );
    // Flutter fires `onChanged` with the snapped stop immediately, but the
    // discrete position controller animates the painted thumb over
    // `75 ms / distance` on `Curves.easeInOut` (`slider.dart:1278-1285`):
    // WP-6/SL5 paints from the snapped 20 % start, so the 0.2-fraction
    // jump takes 375 ms and passes through ~25 % at 125 ms.
    assert_percent(
        app.world().get::<Node>(thumb).expect("thumb node").left,
        20.0,
    );
    tick(&mut app, Duration::from_millis(125));
    let mid = match app.world().get::<Node>(thumb).expect("thumb node").left {
        Val::Percent(percent) => percent,
        other => panic!("expected percent left, got {other:?}"),
    };
    assert!(
        mid > 20.0 && mid < 40.0,
        "thumb is mid-tap-animation, got {mid} %"
    );
    tick(&mut app, Duration::from_millis(250));
    assert_percent(
        app.world().get::<Node>(thumb).expect("thumb node").left,
        40.0,
    );
    assert!(
        interaction(&app, slider).dragged,
        "an intermediate drag payload raises the dragged flag"
    );
    assert!(
        (interaction(&app, slider).state_layer_alpha() - 0.16).abs() < f32::EPSILON,
        "the dragged state layer outranks pressed and hovered"
    );
    assert_eq!(
        *events.lock().expect("slider log"),
        vec![(40.0, None, false)],
        "every changed value emits `Md3SliderChanged`"
    );

    // Clamping at the upper bound commits the interaction.
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 140.0,
        is_final: true,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).value, 100.0);
    assert_eq!(a11y_meta(&app, slider).numeric_value, Some(100.0));
    assert_percent(
        app.world().get::<Node>(thumb).expect("thumb node").left,
        100.0,
    );
    assert!(
        !interaction(&app, slider).dragged,
        "the final payload clears the dragged flag"
    );
    assert_eq!(
        *events.lock().expect("slider log"),
        vec![(40.0, None, false), (100.0, None, true)]
    );

    // Clamping at the lower bound, including a non-finite value which
    // `snap_and_clamp` maps to `min` (`sliders_menus.rs:321-335`).
    for value in [-25.0_f32, f32::NAN] {
        app.world_mut().trigger(ValueChange::<f32> {
            source: slider,
            value,
            is_final: true,
        });
        app.update();
        assert_eq!(slider_state(&app, slider).value, 0.0);
    }

    // A repeated final payload still commits the interaction even when the
    // snapped value did not move.
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 60.0,
        is_final: false,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).value, 60.0);
    assert_eq!(
        app.world()
            .get::<SliderValue>(slider)
            .expect("native slider value")
            .0,
        60.0
    );
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 60.0,
        is_final: true,
    });
    app.update();
    let log = events.lock().expect("slider log").clone();
    assert_eq!(log.len(), 6);
    assert_eq!(&log[4..], &[(60.0, None, false), (60.0, None, true)]);

    // The event constructor stays available for hosts that drive the state
    // themselves.
    let manual = {
        let state = slider_state(&app, slider);
        state.changed_event(slider, true)
    };
    assert_eq!(manual.value, 60.0);
    assert_eq!(manual.range_end, None);
    assert!(manual.committed);
    assert_eq!(manual.entity, slider);
}

#[test]
fn slider_range_and_vertical_variants() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let range_slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 10.0)
            .value(2.0)
            .range_end(8.0)
            .spawn(&mut commands, parent, &theme)
    };
    let vertical = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 10.0)
            .value(4.0)
            .orientation(Md3SliderOrientation::Vertical)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // A range handle may not pass the other handle
    // (`sliders_menus.rs:240-259`).
    app.world_mut().trigger(ValueChange::<f32> {
        source: range_slider,
        value: 7.0,
        is_final: false,
    });
    app.update();
    assert_eq!(slider_state(&app, range_slider).value, 7.0);
    assert_eq!(slider_state(&app, range_slider).range_end, 8.0);
    assert_eq!(
        slider_state(&app, range_slider)
            .changed_event(range_slider, false)
            .range_end,
        Some(8.0)
    );

    app.world_mut().trigger(ValueChange::<f32> {
        source: range_slider,
        value: 9.0,
        is_final: true,
    });
    app.update();
    // MAT-03: the separation clamps symmetrically — the lower handle
    // stops at `end - separation` (8 - 10 * 8/192 = 7.5833...), not
    // at the upper handle itself.
    let clamped = slider_state(&app, range_slider).value;
    assert!(
        (clamped - (8.0 - 10.0 * 8.0 / 192.0)).abs() < 1e-3,
        "the lower handle clamps at end - separation, got {clamped}"
    );

    let mut state = slider_state(&app, range_slider);
    // The upper clamp is the mirror image: value + separation
    // (7.5833 + 10 * 8/192 = 8).
    assert!((state.set_range_end(0.5) - 8.0).abs() < 1e-3);
    assert_eq!(
        state.set_range_end(9.0),
        9.0,
        "the upper handle may move above the lower handle"
    );

    // Vertical layout: the thumb and the active track are positioned from the
    // bottom (`sliders_menus.rs:377-407,687-696,776-798`).
    assert_eq!(
        slider_state(&app, vertical).orientation,
        Md3SliderOrientation::Vertical
    );
    let children = children_of(&app, vertical);
    assert_eq!(
        children.len(),
        4,
        "a continuous vertical slider spawns inactive track, active track, overlay halo, thumb"
    );
    let active_track = app.world().get::<Node>(children[1]).expect("active track");
    assert_percent(active_track.height, 40.0);
    assert_percent(active_track.bottom, 0.0);
    let thumb = app.world().get::<Node>(children[3]).expect("thumb");
    assert_percent(thumb.bottom, 40.0);
    let node = app.world().get::<Node>(vertical).expect("slider node");
    assert_eq!(node.flex_direction, bevy::ui::FlexDirection::Column);

    app.world_mut().trigger(ValueChange::<f32> {
        source: vertical,
        value: 2.5,
        is_final: true,
    });
    app.update();
    let thumb = app.world().get::<Node>(children[3]).expect("thumb");
    assert_percent(thumb.bottom, 25.0);
    let active_track = app.world().get::<Node>(children[1]).expect("active track");
    assert_percent(active_track.height, 25.0);
}

#[test]
fn slider_disabled_and_dragged_state() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .value(0.5)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert!(
        app.world()
            .entity(disabled)
            .get::<InteractionDisabled>()
            .is_some()
    );
    assert_matches!(app.world().entity(disabled).get::<Md3Disabled>(), Some(_));
    assert!(interaction(&app, disabled).disabled);

    // The disabled gate sits before every write (`sliders_menus.rs:370-372`).
    app.world_mut().trigger(ValueChange::<f32> {
        source: disabled,
        value: 0.9,
        is_final: true,
    });
    app.update();
    assert_eq!(slider_state(&app, disabled).value, 0.5);
    assert_eq!(a11y_meta(&app, disabled).numeric_value, Some(0.5));

    // A full drag is an unbroken `ValueChange` stream with `is_final` only on
    // release (`bevy_ui_widgets-0.20.1/src/slider.rs:551-555`). A disabled
    // slider keeps its state and never raises the dragged layer.
    for value in [0.3_f32, 0.5, 0.7] {
        app.world_mut().trigger(ValueChange::<f32> {
            source: disabled,
            value,
            is_final: false,
        });
        app.update();
    }
    assert_eq!(slider_state(&app, disabled).value, 0.5);
    assert!(!interaction(&app, disabled).dragged);

    let enabled = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .value(0.2)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.world_mut().trigger(ValueChange::<f32> {
        source: enabled,
        value: 0.6,
        is_final: false,
    });
    app.update();
    assert_eq!(slider_state(&app, enabled).value, 0.6);
    assert!(
        interaction(&app, enabled).dragged,
        "an intermediate slider payload raises the 0.16 dragged layer"
    );
    app.world_mut().trigger(ValueChange::<f32> {
        source: enabled,
        value: 0.6,
        is_final: true,
    });
    app.update();
    assert!(
        !interaction(&app, enabled).dragged,
        "the final payload clears the dragged layer"
    );
}

// ---------------------------------------------------------------------------
// Menu
// ---------------------------------------------------------------------------

#[test]
fn slider_centered_track_fills_from_the_zero_point() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    // A centered slider fills from its zero point, not from the track origin.
    let centered = {
        let mut commands = app.world_mut().commands();
        Md3Slider::centered()
            .bounds(-1.0, 1.0)
            .value(0.35)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let active_track = children_of(&app, centered)
        .into_iter()
        .find(|child| {
            background_token(&app, *child) == Some(SemanticToken::Primary)
                && app
                    .world()
                    .get::<Node>(*child)
                    .is_some_and(|node| matches!(node.width, Val::Percent(_)))
        })
        .expect("centered active track");
    {
        let node = app.world().get::<Node>(active_track).expect("track node");
        assert_percent(node.left, 50.0);
        assert_percent(node.width, 17.5);
    }
    app.world_mut().trigger(ValueChange::<f32> {
        source: centered,
        value: -0.35,
        is_final: false,
    });
    app.update();
    {
        let node = app.world().get::<Node>(active_track).expect("track node");
        assert_percent(node.left, 32.5);
        assert_percent(node.width, 17.5);
        assert!(
            node.left != Val::Percent(0.0),
            "centered sliders never grow from the left edge"
        );
    }
}

#[test]
fn slider_indicator_policy_label_override_and_change_start() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    // `showValueIndicator` covers AlwaysVisible plus a caller label, and the
    // default policy hides the indicator on a continuous slider.
    let labelled = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .steps(Some(5))
            .value(20.0)
            .value_label_text("Volume")
            .show_value_indicator(Md3ShowValueIndicator::AlwaysVisible)
            .spawn(&mut commands, parent, &theme)
    };
    let continuous = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .value_label()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let bubble_of = |app: &App, slider: Entity| {
        descendants(app, slider)
            .into_iter()
            .find(|entity| app.world().get::<Md3SliderValueBubble>(*entity).is_some())
            .expect("value indicator bubble")
    };
    let labelled_bubble = bubble_of(&app, labelled);
    assert_eq!(
        app.world()
            .get::<Node>(labelled_bubble)
            .expect("bubble node")
            .display,
        Display::Flex,
        "alwaysVisible shows the indicator at rest"
    );
    let bubble_text = children_of(&app, labelled_bubble)[0];
    assert_eq!(
        app.world().get::<Text>(bubble_text).expect("bubble text").0,
        "Volume",
        "the caller label replaces the numeric format"
    );

    let continuous_bubble = bubble_of(&app, continuous);
    app.world_mut().trigger(ValueChange::<f32> {
        source: continuous,
        value: 40.0,
        is_final: false,
    });
    tick(&mut app, Duration::from_millis(120));
    assert_eq!(
        app.world()
            .get::<Node>(continuous_bubble)
            .expect("bubble node")
            .display,
        Display::None,
        "onlyForDiscrete (the Flutter default) hides the indicator on a continuous slider"
    );

    let starts = observe_slider_change_start(&mut app, labelled);
    press_pointer(&mut app, labelled);
    assert_eq!(
        *starts.lock().expect("slider start log"),
        vec![(20.0, None)],
        "onChangeStart fires once when the interaction begins"
    );

    // Range sliders report both handles in the same start event.
    let range = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(80.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let range_starts = observe_slider_change_start(&mut app, range);
    press_pointer(&mut app, range);
    assert_eq!(
        *range_starts.lock().expect("range start log"),
        vec![(20.0, Some(80.0))]
    );
}

/// Three-way bridge: an own write made before the `PostUpdate` sync turns a
/// stale native payload (still at the consensus) into a no-op for the state
/// and the event stream; a genuine native move then wins exactly once, and a
/// programmatic own write follows into the native mirror without emitting.
#[test]
fn slider_three_way_own_write_and_stale_native_payload() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(10.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let events = observe_slider(&mut app, slider);

    // Own write lands before any frame sync: the consensus marker and the
    // native mirror still sit at the spawn value 10.
    let _ = app
        .world_mut()
        .get_mut::<Md3SliderState>(slider)
        .expect("slider state")
        .set_value(80.0);
    // A stale payload at the consensus must not revert the own write.
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 10.0,
        is_final: false,
    });
    app.update();
    assert_eq!(
        slider_state(&app, slider).value,
        80.0,
        "the stale native payload does not overwrite the own write"
    );
    assert_eq!(
        app.world()
            .get::<SliderValue>(slider)
            .expect("native slider value")
            .0,
        80.0,
        "the own value is written back into the native mirror"
    );
    assert!(
        events.lock().expect("slider log").is_empty(),
        "a stale payload emits no `Md3SliderChanged`"
    );

    // A genuine native move wins exactly once.
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 30.0,
        is_final: true,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).value, 30.0);
    assert_eq!(
        app.world()
            .get::<SliderValue>(slider)
            .expect("native slider value")
            .0,
        30.0
    );
    assert_eq!(
        *events.lock().expect("slider log"),
        vec![(30.0, None, true)],
        "the native move commits exactly one event"
    );

    // A programmatic own write follows into the native mirror silently.
    let _ = app
        .world_mut()
        .get_mut::<Md3SliderState>(slider)
        .expect("slider state")
        .set_value(55.0);
    app.update();
    assert_eq!(
        app.world()
            .get::<SliderValue>(slider)
            .expect("native slider value")
            .0,
        55.0,
        "the own write reaches the native mirror"
    );
    assert_eq!(
        events.lock().expect("slider log").len(),
        1,
        "programmatic own writes stay event-free"
    );
}

/// T04 (md-inputs WP-2): a pointer press/drag/release brackets exactly one
/// Start/End pair, End carrying the final values after the committed
/// change. Flutter fires `onChangeStart` once at interaction start and
/// `onChangeEnd` once at the end (`slider.dart:1604,1624-1627`).
#[test]
fn slider_pointer_gesture_fires_paired_change_start_and_end() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(80.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let starts = observe_slider_change_start(&mut app, slider);
    let ends = observe_slider_change_end(&mut app, slider);
    let changed = observe_slider(&mut app, slider);

    press_pointer(&mut app, slider);
    assert_eq!(
        *starts.lock().expect("slider start log"),
        vec![(20.0, Some(80.0))],
        "press fires Start with the pre-gesture values"
    );
    assert!(
        ends.lock().expect("slider end log").is_empty(),
        "no End while the gesture is active"
    );

    // A drag start inside the same gesture must not fire a second Start.
    app.world_mut().trigger(PointerDragStart {
        entity: slider,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.update();
    assert_eq!(
        starts.lock().expect("slider start log").len(),
        1,
        "drag start after press does not re-fire Start"
    );

    // The native drag payload moves the lower handle (non-final).
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 40.0,
        is_final: false,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).value, 40.0);

    release_pointer(&mut app, slider);
    assert_eq!(
        *ends.lock().expect("slider end log"),
        vec![(40.0, Some(80.0))],
        "release fires exactly one End with the final values"
    );
    assert_eq!(
        *changed.lock().expect("slider log"),
        vec![(40.0, Some(80.0), false), (40.0, Some(80.0), true)],
        "the committed change precedes the End"
    );

    // A second release without a new press must not double-fire End.
    release_pointer(&mut app, slider);
    assert_eq!(
        ends.lock().expect("slider end log").len(),
        1,
        "no second End without a preceding Start"
    );
}

/// T04: a tap that never changes the value still pairs Start→End once
/// (Flutter `_startInteraction`/`_endInteraction` fire both for a tap at
/// the current value, `slider.dart:1602-1604,1624-1627`).
#[test]
fn slider_tap_without_value_change_fires_one_start_and_one_end() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let starts = observe_slider_change_start(&mut app, slider);
    let ends = observe_slider_change_end(&mut app, slider);

    press_pointer(&mut app, slider);
    release_pointer(&mut app, slider);
    assert_eq!(
        *starts.lock().expect("slider start log"),
        vec![(20.0, None)]
    );
    assert_eq!(
        *ends.lock().expect("slider end log"),
        vec![(20.0, None)],
        "unchanged tap still ends the gesture exactly once"
    );

    release_pointer(&mut app, slider);
    assert_eq!(
        ends.lock().expect("slider end log").len(),
        1,
        "a repeated release emits no double End"
    );
}

/// T04: a drag start without a preceding press begins the gesture, and a
/// pointer cancel ends it with the paired End.
#[test]
fn slider_drag_start_begins_gesture_and_pointer_cancel_ends_it() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let starts = observe_slider_change_start(&mut app, slider);
    let ends = observe_slider_change_end(&mut app, slider);

    for _ in 0..2 {
        app.world_mut().trigger(PointerDragStart {
            entity: slider,
            pointer: pointer(),
            button: PointerButton::Primary,
            hit: hit_data(),
        });
        app.update();
    }
    assert_eq!(
        *starts.lock().expect("slider start log"),
        vec![(20.0, None)],
        "drag start begins the gesture exactly once"
    );

    app.world_mut().trigger(PointerCancel {
        entity: slider,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();
    assert_eq!(
        *ends.lock().expect("slider end log"),
        vec![(20.0, None)],
        "cancel fires the paired End"
    );

    // The cancelled gesture is over: a late release adds no second End,
    // and the next press starts a fresh pair.
    release_pointer(&mut app, slider);
    assert_eq!(ends.lock().expect("slider end log").len(), 1);
    press_pointer(&mut app, slider);
    release_pointer(&mut app, slider);
    assert_eq!(starts.lock().expect("slider start log").len(), 2);
    assert_eq!(ends.lock().expect("slider end log").len(), 2);
}

/// T04: disabled sliders never bracket a gesture, and disabling
/// mid-gesture suppresses the End while clearing the gesture so a later
/// release cannot emit it either.
#[test]
fn slider_disabled_gesture_never_fires_change_end() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let disabled_starts = observe_slider_change_start(&mut app, disabled);
    let disabled_ends = observe_slider_change_end(&mut app, disabled);
    press_pointer(&mut app, disabled);
    release_pointer(&mut app, disabled);
    assert!(
        disabled_starts.lock().expect("slider start log").is_empty(),
        "disabled press fires no Start"
    );
    assert!(
        disabled_ends.lock().expect("slider end log").is_empty(),
        "disabled release fires no End"
    );

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let starts = observe_slider_change_start(&mut app, slider);
    let ends = observe_slider_change_end(&mut app, slider);
    press_pointer(&mut app, slider);
    assert_eq!(starts.lock().expect("slider start log").len(), 1);

    // Disable mid-gesture: the End is suppressed...
    app.world_mut()
        .get_mut::<Md3SliderState>(slider)
        .expect("slider state")
        .disabled = true;
    release_pointer(&mut app, slider);
    assert!(
        ends.lock().expect("slider end log").is_empty(),
        "no End while disabled"
    );

    // ...and the gesture is cleared, so re-enabling cannot resurrect it;
    // the next press/release pair brackets normally again.
    app.world_mut()
        .get_mut::<Md3SliderState>(slider)
        .expect("slider state")
        .disabled = false;
    release_pointer(&mut app, slider);
    assert!(
        ends.lock().expect("slider end log").is_empty(),
        "the suppressed gesture stays cleared"
    );
    press_pointer(&mut app, slider);
    release_pointer(&mut app, slider);
    assert_eq!(starts.lock().expect("slider start log").len(), 2);
    assert_eq!(*ends.lock().expect("slider end log"), vec![(20.0, None)]);
}
