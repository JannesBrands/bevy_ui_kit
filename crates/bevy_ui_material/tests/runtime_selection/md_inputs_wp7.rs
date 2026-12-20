//! md-inputs WP-7 acceptance tests (`plans/md-inputs.md` WP-7).

use super::common::{
    a11y_meta, children_of, current_theme, keyboard_input, root, slider_state, test_app,
};

use std::sync::{Arc, Mutex};

use bevy::ecs::observer::On;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::prelude::Entity;

use bevy_ui_material::ValueChange;
use bevy_ui_material::components::selection::{
    Md3Slider, Md3SliderChangeEnd, Md3SliderChangeStart,
};
use bevy_ui_material::core::events::Md3SliderChanged;

fn focus(app: &mut bevy::app::App, entity: Entity) {
    if app.world().contains_resource::<InputFocus>() {
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(entity, FocusCause::Navigated);
    }
}

fn press_arrow(app: &mut bevy::app::App, entity: Entity, key_code: KeyCode, logical: Key) {
    app.world_mut().trigger(FocusedInput::new(
        entity,
        keyboard_input(key_code, logical),
        Entity::PLACEHOLDER,
    ));
    app.update();
}

/// Sends one focused key message with explicit repeat/state (T06).
fn send_key(
    app: &mut bevy::app::App,
    entity: Entity,
    key_code: KeyCode,
    logical: Key,
    repeat: bool,
    state: ButtonState,
) {
    let mut input = keyboard_input(key_code, logical);
    input.repeat = repeat;
    input.state = state;
    app.world_mut()
        .trigger(FocusedInput::new(entity, input, Entity::PLACEHOLDER));
    app.update();
}

/// WP-7/SL3: continuous arrows step 5 % and fire the change bracket.
#[test]
fn keyboard_arrows_step_five_percent_with_bracket() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(40.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    focus(&mut app, slider);

    let log: Arc<Mutex<Vec<&'static str>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    app.world_mut()
        .entity_mut(slider)
        .observe(move |_event: On<Md3SliderChangeStart>| {
            sink.lock().expect("bracket log").push("start");
        });
    let sink = Arc::clone(&log);
    app.world_mut()
        .entity_mut(slider)
        .observe(move |event: On<Md3SliderChanged>| {
            let label = if event.committed { "changed" } else { "mid" };
            sink.lock().expect("bracket log").push(label);
        });
    let sink = Arc::clone(&log);
    app.world_mut()
        .entity_mut(slider)
        .observe(move |_event: On<Md3SliderChangeEnd>| {
            sink.lock().expect("bracket log").push("end");
        });

    press_arrow(&mut app, slider, KeyCode::ArrowRight, Key::ArrowRight);
    assert_eq!(
        slider_state(&app, slider).value,
        45.0,
        "ArrowRight is +5 % of range"
    );
    press_arrow(&mut app, slider, KeyCode::ArrowUp, Key::ArrowUp);
    assert_eq!(
        slider_state(&app, slider).value,
        50.0,
        "ArrowUp also increases"
    );
    press_arrow(&mut app, slider, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(
        slider_state(&app, slider).value,
        45.0,
        "ArrowLeft decreases"
    );
    // The zero-step native keyboard handler runs first and emits its
    // final-payload commit for the pre-adjustment value; the Md3
    // bracket (start/changed/end) follows it for the real adjustment.
    assert_eq!(
        *log.lock().expect("bracket log"),
        vec![
            "changed", "start", "changed", "end", "start", "changed", "end", "changed", "start",
            "changed", "end",
        ],
        "each key adjustment fires start/changed/end after the native echo"
    );
}

/// WP-7/SL3: discrete arrows step by 1/divisions (snapped on apply).
#[test]
fn keyboard_discrete_step_uses_divisions() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .steps(Some(4))
            .value(0.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    focus(&mut app, slider);
    press_arrow(&mut app, slider, KeyCode::ArrowRight, Key::ArrowRight);
    assert_eq!(
        slider_state(&app, slider).value,
        25.0,
        "one of four divisions"
    );
}

/// WP-7/RS1: the range upper thumb is a second tab stop whose arrows
/// move only `range_end`.
#[test]
fn range_upper_thumb_keyboard_moves_only_end() {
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

    let upper = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<bevy::input_focus::tab_navigation::TabIndex>(*child)
                .is_some()
        })
        .expect("upper thumb tab stop");
    focus(&mut app, upper);
    press_arrow(&mut app, upper, KeyCode::ArrowLeft, Key::ArrowLeft);
    let state = slider_state(&app, slider);
    assert_eq!(state.value, 20.0, "primary handle unchanged");
    assert_eq!(state.range_end, 75.0, "upper handle stepped -5 %");
}

/// WP-7/SL5: semantic formatter feeds the a11y value text.
#[test]
fn semantic_formatter_sets_a11y_value_text() {
    fn percent(value: f32) -> String {
        format!("{value:.0}%")
    }
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(40.0)
            .semantic_formatter(percent)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 55.0,
        is_final: true,
    });
    app.update();
    assert_eq!(
        a11y_meta(&app, slider).value_text.as_deref(),
        Some("55%"),
        "semantic formatter formats the a11y value"
    );
}

/// T06 (md-inputs WP-2): held-key repeats and key releases never step the
/// primary handle. The guard is unconditional, so this holds in release
/// builds too (previously debug-only); Flutter shortcut actions fire once
/// per press (`slider.dart:647-663`).
#[test]
fn keyboard_repeat_and_release_do_not_step() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(40.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    focus(&mut app, slider);

    send_key(
        &mut app,
        slider,
        KeyCode::ArrowRight,
        Key::ArrowRight,
        true,
        ButtonState::Pressed,
    );
    assert_eq!(
        slider_state(&app, slider).value,
        40.0,
        "a repeat message does not step"
    );
    send_key(
        &mut app,
        slider,
        KeyCode::ArrowRight,
        Key::ArrowRight,
        false,
        ButtonState::Released,
    );
    assert_eq!(
        slider_state(&app, slider).value,
        40.0,
        "a release message does not step"
    );
    send_key(
        &mut app,
        slider,
        KeyCode::ArrowRight,
        Key::ArrowRight,
        false,
        ButtonState::Pressed,
    );
    assert_eq!(
        slider_state(&app, slider).value,
        45.0,
        "a genuine press still steps +5 %"
    );
}

/// T06: the same unconditional guard covers the range upper handle.
#[test]
fn range_upper_thumb_keyboard_repeat_and_release_do_not_step() {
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

    let upper = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<bevy::input_focus::tab_navigation::TabIndex>(*child)
                .is_some()
        })
        .expect("upper thumb tab stop");
    focus(&mut app, upper);

    send_key(
        &mut app,
        upper,
        KeyCode::ArrowLeft,
        Key::ArrowLeft,
        true,
        ButtonState::Pressed,
    );
    assert_eq!(
        slider_state(&app, slider).range_end,
        80.0,
        "a repeat message does not step the upper handle"
    );
    send_key(
        &mut app,
        upper,
        KeyCode::ArrowLeft,
        Key::ArrowLeft,
        false,
        ButtonState::Released,
    );
    assert_eq!(
        slider_state(&app, slider).range_end,
        80.0,
        "a release message does not step the upper handle"
    );
    send_key(
        &mut app,
        upper,
        KeyCode::ArrowLeft,
        Key::ArrowLeft,
        false,
        ButtonState::Pressed,
    );
    let state = slider_state(&app, slider);
    assert_eq!(state.range_end, 75.0, "a genuine press steps -5 %");
    assert_eq!(state.value, 20.0, "primary handle unchanged");
}
