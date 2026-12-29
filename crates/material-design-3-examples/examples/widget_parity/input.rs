//! Real input path: steps become genuine Bevy window/input messages,
//! written on both channels the winit backend writes (the `WindowEvent`
//! batch and the typed message), so picking and the widgets react
//! exactly as in a running app. No component state is set by hand.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput, NativeKeyCode};
use bevy::input::mouse::MouseButtonInput;
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::prelude::*;
use bevy::window::{CursorLeft, CursorMoved, PrimaryWindow, WindowEvent};

use crate::cases::Step;

/// The one synthetic touch id used by every touch step.
const TOUCH_ID: u64 = 1;

/// Where the pointer is parked between cases: far outside every canvas.
const PARKED: Vec2 = Vec2::new(-10_000.0, -10_000.0);

/// All message writers the input path needs, grouped for the driver.
pub(crate) struct InputWriters<'a, 'w> {
    pub(crate) window_events: &'a mut MessageWriter<'w, WindowEvent>,
    pub(crate) cursor_moves: &'a mut MessageWriter<'w, CursorMoved>,
    pub(crate) cursor_leaves: &'a mut MessageWriter<'w, CursorLeft>,
    pub(crate) mouse_buttons: &'a mut MessageWriter<'w, MouseButtonInput>,
    pub(crate) touches: &'a mut MessageWriter<'w, TouchInput>,
    pub(crate) keyboard: &'a mut MessageWriter<'w, KeyboardInput>,
}

/// Maps a case-file key name to its Bevy key pair.
fn key_pair(name: &str) -> Option<(KeyCode, Key)> {
    match name {
        "Tab" => Some((KeyCode::Tab, Key::Tab)),
        "Enter" => Some((KeyCode::Enter, Key::Enter)),
        "Space" => Some((KeyCode::Space, Key::Space)),
        "ArrowLeft" => Some((KeyCode::ArrowLeft, Key::ArrowLeft)),
        "ArrowRight" => Some((KeyCode::ArrowRight, Key::ArrowRight)),
        "ArrowUp" => Some((KeyCode::ArrowUp, Key::ArrowUp)),
        "ArrowDown" => Some((KeyCode::ArrowDown, Key::ArrowDown)),
        _ => None,
    }
}

/// Builds one keyboard message for a named key.
pub(crate) fn named_key_input(
    name: &str,
    state: ButtonState,
    window: Entity,
) -> Option<KeyboardInput> {
    let (key_code, logical_key) = key_pair(name)?;
    Some(KeyboardInput {
        key_code,
        logical_key,
        state,
        // The platform delivers the space bar with its text.
        text: (name == "Space" && state == ButtonState::Pressed).then(|| " ".into()),
        repeat: false,
        window,
    })
}

/// Builds one typed-character keyboard message.
fn character_input(character: char, state: ButtonState, window: Entity) -> KeyboardInput {
    let text = match state {
        ButtonState::Pressed => Some(character.to_string().into()),
        ButtonState::Released => None,
    };
    KeyboardInput {
        key_code: KeyCode::Unidentified(NativeKeyCode::Unidentified),
        logical_key: Key::Character(character.to_string().into()),
        state,
        text,
        repeat: false,
        window,
    }
}

/// The cursor position as window state: synthetic `CursorMoved` messages
/// do not move the OS cursor, and some kit systems read the window's own
/// cursor position, so mirror it like a real move would.
fn set_window_cursor(
    windows: &mut Query<'_, '_, &mut Window, With<PrimaryWindow>>,
    entity: Entity,
    position: Vec2,
) {
    if let Ok(mut window) = windows.get_mut(entity) {
        let scale = window.scale_factor();
        window.set_physical_cursor_position(Some((position * scale).as_dvec2()));
    }
}

/// Writes a cursor move plus the matching window cursor state.
fn emit_move(
    writers: &mut InputWriters<'_, '_>,
    windows: &mut Query<'_, '_, &mut Window, With<PrimaryWindow>>,
    window_entity: Entity,
    position: Vec2,
) {
    let moved = CursorMoved {
        window: window_entity,
        position,
        delta: Some(Vec2::ZERO),
    };
    writers
        .window_events
        .write(WindowEvent::CursorMoved(moved.clone()));
    writers.cursor_moves.write(moved);
    set_window_cursor(windows, window_entity, position);
}

/// Writes one mouse button transition on both channels.
fn emit_mouse_button(
    writers: &mut InputWriters<'_, '_>,
    state: ButtonState,
    window_entity: Entity,
) {
    let input = MouseButtonInput {
        button: MouseButton::Left,
        state,
        window: window_entity,
    };
    writers
        .window_events
        .write(WindowEvent::MouseButtonInput(input));
    writers.mouse_buttons.write(input);
}

/// Writes one touch transition on both channels.
fn emit_touch(
    writers: &mut InputWriters<'_, '_>,
    phase: TouchPhase,
    position: Vec2,
    window_entity: Entity,
) {
    let touch = TouchInput {
        phase,
        position,
        window: window_entity,
        force: None,
        id: TOUCH_ID,
    };
    writers.window_events.write(WindowEvent::TouchInput(touch));
    writers.touches.write(touch);
}

/// Writes one keyboard transition on both channels.
fn emit_keyboard(writers: &mut InputWriters<'_, '_>, input: KeyboardInput) {
    writers
        .window_events
        .write(WindowEvent::KeyboardInput(input.clone()));
    writers.keyboard.write(input);
}

/// Emits the window/input messages for one non-wait, non-shot step.
pub(crate) fn emit_step(
    writers: &mut InputWriters<'_, '_>,
    windows: &mut Query<'_, '_, &mut Window, With<PrimaryWindow>>,
    window_entity: Entity,
    step: &Step,
) {
    match step {
        Step::Move(point) => {
            emit_move(
                writers,
                windows,
                window_entity,
                Vec2::new(point[0], point[1]),
            );
        }
        // A real button press carries the pointer position with it, and
        // Flutter's down/up also name their point, so move first.
        Step::Down(point) | Step::Up(point) => {
            let position = Vec2::new(point[0], point[1]);
            emit_move(writers, windows, window_entity, position);
            let state = if matches!(step, Step::Down(_)) {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            };
            emit_mouse_button(writers, state, window_entity);
        }
        Step::TouchDown(point) => {
            emit_touch(
                writers,
                TouchPhase::Started,
                Vec2::new(point[0], point[1]),
                window_entity,
            );
        }
        Step::TouchMove(point) => {
            emit_touch(
                writers,
                TouchPhase::Moved,
                Vec2::new(point[0], point[1]),
                window_entity,
            );
        }
        Step::TouchUp(point) => {
            emit_touch(
                writers,
                TouchPhase::Ended,
                Vec2::new(point[0], point[1]),
                window_entity,
            );
        }
        Step::Key(name) => {
            if let Some(press) = named_key_input(name, ButtonState::Pressed, window_entity) {
                emit_keyboard(writers, press);
            }
            if let Some(release) = named_key_input(name, ButtonState::Released, window_entity) {
                emit_keyboard(writers, release);
            }
        }
        Step::Type(text) => {
            for character in text.chars() {
                let press = character_input(character, ButtonState::Pressed, window_entity);
                emit_keyboard(writers, press);
                let release = character_input(character, ButtonState::Released, window_entity);
                emit_keyboard(writers, release);
            }
        }
        Step::Wait(_) | Step::Shot(_) => {}
    }
}

/// Parks every input device between cases: cursor far outside, buttons
/// released, touch cancelled, OS cursor gone. Still only window events —
/// the next case then starts from an empty pointer, focus and hover.
pub(crate) fn clear_inputs(
    writers: &mut InputWriters<'_, '_>,
    windows: &mut Query<'_, '_, &mut Window, With<PrimaryWindow>>,
    window_entity: Entity,
) {
    emit_mouse_button(writers, ButtonState::Released, window_entity);
    emit_touch(writers, TouchPhase::Canceled, PARKED, window_entity);
    emit_move(writers, windows, window_entity, PARKED);
    let left = CursorLeft {
        window: window_entity,
    };
    writers
        .window_events
        .write(WindowEvent::CursorLeft(left.clone()));
    writers.cursor_leaves.write(left);
    if let Ok(mut window) = windows.get_mut(window_entity) {
        window.set_physical_cursor_position(None);
    }
}

#[cfg(test)]
mod tests {
    use super::{character_input, key_pair, named_key_input};
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode};
    use bevy::prelude::Entity;

    #[test]
    fn named_keys_map_to_bevy_keys() {
        assert_eq!(key_pair("Tab"), Some((KeyCode::Tab, Key::Tab)));
        assert_eq!(key_pair("Enter"), Some((KeyCode::Enter, Key::Enter)));
        assert_eq!(key_pair("F1"), None);
    }

    #[test]
    fn named_key_input_carries_no_text() {
        let input = named_key_input("Tab", ButtonState::Pressed, Entity::PLACEHOLDER)
            .expect("Tab is a known key");
        assert_eq!(input.key_code, KeyCode::Tab);
        assert_eq!(input.state, ButtonState::Pressed);
        assert_eq!(input.text, None);
    }

    #[test]
    fn character_input_types_on_press_only() {
        let window = Entity::PLACEHOLDER;
        let press = character_input('x', ButtonState::Pressed, window);
        assert_eq!(press.text.as_deref(), Some("x"));
        let release = character_input('x', ButtonState::Released, window);
        assert_eq!(release.text, None);
    }
}
