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

use super::{
    Commands, CupertinoTimerColumn, CupertinoWheelState, Entity, Query,
    WHEEL_TAP_TO_ITEM_DURATION_SECS, timer_unit_word,
};
use crate::components::selection::pointer_local;
use crate::foundations::localization::CupertinoLocalizations;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::observer::On;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::picking::events::PointerClick;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy_ui_foundation::scroll::{FixedExtentSnap, ScrollViewState};
use bevy_ui_foundation::{
    EasingCurve, PointerSpace, SemanticsDecrement, SemanticsIncrement, SemanticsProperties,
};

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
    trackers: Query<&bevy_ui_foundation::ScrollDragTracker>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    space: PointerSpace,
) {
    // A press that turned into a scroll drag lost the gesture arena
    // to the wheel's drag recognizer, so the release must not also
    // count as a tap-to-item (Flutter's child tap recognizer loses
    // the same arena, `cupertino/picker.dart` `_handleChildTap`).
    // `PointerClick` dispatches before `PointerDragEnd`, so the
    // tracker still reports the finished drag here.
    if trackers
        .get(click.entity)
        .is_ok_and(bevy_ui_foundation::ScrollDragTracker::is_scrolling)
    {
        return;
    }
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

/// Keeps every wheel's tab stop in sync with its enabled flag: enabled
/// wheels are `TabIndex(0)` keyboard stops, disabled wheels have none
/// (spawn inserts the initial stop; runtime `set_enabled` flips land here).
pub(super) fn sync_wheel_tab_index_system(
    mut wheels: Query<(Entity, &CupertinoWheelState, Option<&TabIndex>)>,
    mut commands: Commands,
) {
    for (entity, wheel, tab_index) in &mut wheels {
        if wheel.is_enabled() {
            if tab_index != Some(&TabIndex(0)) {
                commands.entity(entity).insert(TabIndex(0));
            }
        } else if tab_index.is_some() {
            commands.entity(entity).remove::<TabIndex>();
        }
    }
}

/// Unit word painted beside the centred row of a timer wheel,
/// localized through the effective localizations when present
/// (WP-12/13 + WP-28-1/CUP-F09; Flutter's `timerPickerHourLabel` /
/// `MinuteLabel` / `SecondLabel` methods).
pub(super) fn localized_timer_unit_word(
    localizations: Option<&CupertinoLocalizations>,
    column: CupertinoTimerColumn,
    value: usize,
) -> String {
    let Some(loc) = localizations else {
        return timer_unit_word(column, value).to_owned();
    };
    let hour = u32::try_from(value).unwrap_or_default();
    let label = match column {
        CupertinoTimerColumn::Hour => loc.timer_picker_hour_label(hour),
        CupertinoTimerColumn::Minute => loc.timer_picker_minute_label(hour),
        CupertinoTimerColumn::Second => loc.timer_picker_second_label(hour),
    };
    label.unwrap_or_else(|| timer_unit_word(column, value).to_owned())
}

/// Mirrors the selection into a wheel's accessibility node (adjustable
/// spin-button): numeric index within range + selected label.
///
/// The label is borrowed straight from the central label list; the
/// owned fallback only fires for label-less hand-built wheels.
/// `value` replaces the announced value of the wheel's own labels.
pub(super) fn sync_wheel_accessibility(
    state: &CupertinoWheelState,
    fallback_label: Option<&str>,
    value: Option<&str>,
    properties: &mut Mut<SemanticsProperties>,
) {
    let count = state.item_count();
    let selected = u32::try_from(state.selected_index()).unwrap_or(u32::MAX);
    let expected = f64::from(selected);
    if properties
        .numeric_value
        .is_none_or(|value| value.total_cmp(&expected) != std::cmp::Ordering::Equal)
    {
        properties.numeric_value = Some(expected);
    }
    // Looping wheels have no maximum (Flutter: the loop does not
    // count as max, C33); bounded wheels clamp to the last index.
    if state.looping() {
        if properties.numeric_max.is_some() {
            properties.numeric_max = None;
        }
    } else {
        let max = u32::try_from(count.saturating_sub(1)).unwrap_or(u32::MAX);
        let expected_max = f64::from(max);
        if properties
            .numeric_max
            .is_none_or(|value| value.total_cmp(&expected_max) != std::cmp::Ordering::Equal)
        {
            properties.numeric_max = Some(expected_max);
        }
    }
    let announced = state.selected_label().or(fallback_label);
    if let Some(label) = announced
        && properties.label.as_deref() != Some(label)
    {
        properties.label = Some(label.to_owned());
    }
    // WP-12 C33: textual value = the selected row's screen-reader
    // label; Increment/Decrement track neighbour existence (always
    // on looping wheels) via the properties' `can_increment` /
    // `can_decrement` (WP-5/A-07).
    let semantics_value = value
        .or_else(|| state.selected_semantics_label())
        .or(fallback_label);
    if properties.value.as_deref() != semantics_value {
        properties.value = semantics_value.map(str::to_owned);
    }
    // Flutter `_RenderCupertinoPickerSemantics` carries the adjacent
    // rows' labels as increased/decreased value; AccessKit has no
    // node carrier, so the data-only SemanticsProperties fields track
    // them live from the wheel's central/lazy labels.
    let (decreased, increased) = state.neighbor_semantics_labels();
    if properties.decreased_value != decreased {
        properties.decreased_value = decreased;
    }
    if properties.increased_value != increased {
        properties.increased_value = increased;
    }
    if properties
        .numeric_min
        .is_none_or(|value| value.total_cmp(&0.0) != std::cmp::Ordering::Equal)
    {
        properties.numeric_min = Some(0.0);
    }
    let can_increment = state.looping() || state.selected_index() + 1 < count;
    let can_decrement = state.looping() || state.selected_index() > 0;
    if properties.can_increment != Some(can_increment) {
        properties.can_increment = Some(can_increment);
    }
    if properties.can_decrement != Some(can_decrement) {
        properties.can_decrement = Some(can_decrement);
    }
    let disabled = !state.is_enabled();
    if properties.is_disabled() != disabled {
        properties.disabled = Some(disabled);
    }
}
