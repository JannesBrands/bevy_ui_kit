//! Wheel input observers (WP-3 split of `picker.rs`).
//!
//! Drags, flings, and mouse-wheel notches are owned by the
//! foundation scroll stack on the wheel root (drag observers +
//! `handle_mouse_wheel_scroll_system` + `FixedExtentSnap` settle in
//! the sync pass) — no local drag/scroll observers remain here.
//! What stays Cupertino-side is the drum-specific input surface:
//! tap-to-item (with C33 haptic suppression), keyboard stepping,
//! and the accessibility Increment/Decrement jumps. All three write
//! the foundation `ScrollViewState` through `FixedExtentSnap`
//! (`jumpToItem`/`animateToItem`); the selection sync reports the
//! crossings they cause.

use super::{Commands, CupertinoWheelState, Entity, Query, WHEEL_TAP_TO_ITEM_DURATION_SECS};
use crate::components::selection::pointer_local;
use bevy::ecs::observer::On;
use bevy::math::Vec2;
use bevy::picking::events::PointerClick;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy_ui_foundation::scroll::{FixedExtentSnap, ScrollViewState};
use bevy_ui_foundation::{EasingCurve, PointerSpace, SemanticsDecrement, SemanticsIncrement};

/// Attaches the tap, keyboard, and semantics observers of one wheel.
/// (Drag/wheel input is the foundation scroll stack's, registered by
/// the `ScrollView` spawn itself.)
pub(super) fn attach_wheel_observers(commands: &mut Commands, wheel: Entity) {
    commands
        .entity(wheel)
        .observe(on_wheel_tap)
        .observe(on_wheel_key_input)
        .observe(on_wheel_semantics_increment)
        .observe(on_wheel_semantics_decrement);
}

/// Pointer tap observer: smoothly scrolls the tapped row to the centre
/// (300 ms `easeInOut`, Flutter's `_handleChildTap`), suppressing
/// Selection haptics for the flight's crossings (C33).
fn on_wheel_tap(
    click: On<PointerClick>,
    mut wheels: Query<(
        &mut CupertinoWheelState,
        &mut ScrollViewState,
        &FixedExtentSnap,
    )>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    space: PointerSpace,
) {
    let Ok((mut wheel, mut state, snap)) = wheels.get_mut(click.entity) else {
        return;
    };
    if !wheel.is_enabled() || wheel.item_count() == 0 {
        return;
    }
    // Headless harnesses without layout fall back to treating the dp
    // pointer position as already local (the `pointer_local` convention)
    // and to the historical linear row mapping; with layout the tap
    // inverts the cylindrical projection so a projected row's visual
    // rect selects that row (`tap_index_for_local_y`, Flutter's row
    // child hit test).
    let position = space.to_dp(click.pointer.position);
    let target = match nodes.get(click.entity) {
        Ok((computed, transform))
            if computed.size().y > 0.0 && computed.inverse_scale_factor.is_finite() =>
        {
            let local_y = pointer_local(
                Vec2::new(0.0, position.y),
                computed,
                transform,
                computed.inverse_scale_factor,
            )
            .y;
            wheel.tap_index_for_local_y(local_y)
        }
        _ => wheel.linear_tap_index_for_local_y(position.y),
    };
    // Selection changes are reported by the selection sync as the
    // timed scroll crosses item midpoints (and instantly under
    // Reduced Motion); the tap sets the haptic-suppression flag.
    super::tap_picker_to_item(&mut wheel, &mut state, snap, target);
}

/// Keyboard observer: arrows step by one row, `PageUp`/`PageDown` by ten,
/// `Home`/`End` jump to the first/last row (wrapping on looping wheels,
/// clamped otherwise). The target scrolls through
/// `FixedExtentSnap::animate_to_item` (300 ms `easeInOut`); selection
/// changes are reported by the selection sync as the scroll crosses
/// item midpoints.
fn on_wheel_key_input(
    mut input: On<bevy::input_focus::FocusedInput<bevy::input::keyboard::KeyboardInput>>,
    mut wheels: Query<(&CupertinoWheelState, &mut ScrollViewState, &FixedExtentSnap)>,
) {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::KeyCode;
    let entity = input.focused_entity;
    let event = &input.event().input;
    if event.state != ButtonState::Pressed || event.repeat {
        return;
    }
    let key_code = event.key_code;
    if !matches!(
        key_code,
        KeyCode::ArrowDown
            | KeyCode::ArrowUp
            | KeyCode::PageDown
            | KeyCode::PageUp
            | KeyCode::Home
            | KeyCode::End
    ) {
        return;
    }
    let Ok((wheel, mut state, snap)) = wheels.get_mut(entity) else {
        return;
    };
    if !wheel.is_enabled() || wheel.item_count() == 0 {
        return;
    }
    let count = i64::try_from(wheel.item_count()).unwrap_or(i64::MAX);
    let current = i64::try_from(wheel.selected_index()).unwrap_or(i64::MAX);
    let stepped = |delta: i64| {
        let next = current + delta;
        if wheel.looping() {
            next.rem_euclid(count)
        } else {
            next.clamp(0, count - 1)
        }
    };
    let target_index = match key_code {
        KeyCode::ArrowDown => stepped(1),
        KeyCode::ArrowUp => stepped(-1),
        KeyCode::PageDown => stepped(10),
        KeyCode::PageUp => stepped(-10),
        KeyCode::Home => 0,
        KeyCode::End => count - 1,
        _ => return,
    };
    input.propagate(false);
    let _ = super::animate_picker_to_item(
        &mut state,
        snap,
        target_index,
        WHEEL_TAP_TO_ITEM_DURATION_SECS,
        EasingCurve::EaseInOut,
    );
}

/// Semantics Increment: jumps one item forward (Flutter
/// `_handleIncrease` = `jumpToItem(current + 1)`, `picker.dart:538-540`,
/// wrapping on looping wheels). The selection sync reports the jump.
fn on_wheel_semantics_increment(
    event: On<SemanticsIncrement>,
    mut wheels: Query<(&CupertinoWheelState, &mut ScrollViewState, &FixedExtentSnap)>,
) {
    step_wheel_semantics(event.entity, 1, &mut wheels);
}

/// Semantics Decrement: jumps one item back (wrapping on loops).
fn on_wheel_semantics_decrement(
    event: On<SemanticsDecrement>,
    mut wheels: Query<(&CupertinoWheelState, &mut ScrollViewState, &FixedExtentSnap)>,
) {
    step_wheel_semantics(event.entity, -1, &mut wheels);
}

/// Moves an enabled wheel by `delta` items for an assistive technology action.
fn step_wheel_semantics(
    entity: Entity,
    delta: i64,
    wheels: &mut Query<(&CupertinoWheelState, &mut ScrollViewState, &FixedExtentSnap)>,
) {
    let Ok((wheel, mut state, snap)) = wheels.get_mut(entity) else {
        return;
    };
    if !wheel.is_enabled() || wheel.item_count() == 0 {
        return;
    }
    let count = i64::try_from(wheel.item_count()).unwrap_or(i64::MAX);
    let current = i64::try_from(wheel.selected_index()).unwrap_or(i64::MAX);
    let next = current + delta;
    let next = if wheel.looping() {
        next.rem_euclid(count)
    } else {
        if next < 0 || next >= count {
            return;
        }
        next
    };
    let _ = super::jump_picker_to_item(&mut state, snap, next);
}
