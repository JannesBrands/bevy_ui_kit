//! Pointer, keyboard, and long-press handling of the text inputs.

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Has, Or, With};
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::events::{PointerClick, PointerDrag, PointerRelease};
use bevy::picking::hover::PickingInteraction;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Visibility;
use bevy::time::Time;
use bevy::ui::{Display, Node};
use bevy_ui_foundation::PointerSpace;

use crate::core::a11y::Md3TouchThresholds;
use crate::core::events::Activate;
use crate::core::interaction::{Md3InteractionState, Md3LongPress, Md3TouchGestureState};
use crate::core::states::Md3Disabled;
use crate::effects::ripple::advance_md3_touch_long_press;

use super::markers::{
    Md3NativeTextInput, Md3SearchClearButton, Md3SearchViewBarrier, Md3SearchViewPanel,
    Md3TextFieldClearButton,
};
use super::search_state::Md3SearchState;
use super::selection::{Md3SearchTapped, Md3TextFieldTapped};
use super::text_state::Md3TextFieldState;
use super::visual_sync::entity_or_descendant_is_pressed;

/// Clears the owning field or search from the pointer click on its clear action.
pub(super) fn on_clear_action_click(
    click: On<PointerClick>,
    mut focus: Option<ResMut<InputFocus>>,
    field_buttons: Query<&Md3TextFieldClearButton>,
    search_buttons: Query<&Md3SearchClearButton>,
    parents: Query<&ChildOf>,
    natives: Query<(Entity, &Md3NativeTextInput)>,
    mut fields: Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    mut commands: Commands,
) {
    clear_from_action(
        click.original_event_target(),
        focus.as_deref_mut(),
        &field_buttons,
        &search_buttons,
        &parents,
        &natives,
        &mut fields,
        &mut searches,
        &mut commands,
    );
}

/// Clears the owning field or search from a keyboard `Activate`.
pub(super) fn on_clear_action_activate(
    activate: On<Activate>,
    mut focus: Option<ResMut<InputFocus>>,
    field_buttons: Query<&Md3TextFieldClearButton>,
    search_buttons: Query<&Md3SearchClearButton>,
    parents: Query<&ChildOf>,
    natives: Query<(Entity, &Md3NativeTextInput)>,
    mut fields: Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    mut commands: Commands,
) {
    clear_from_action(
        activate.entity,
        focus.as_deref_mut(),
        &field_buttons,
        &search_buttons,
        &parents,
        &natives,
        &mut fields,
        &mut searches,
        &mut commands,
    );
}

/// Resolves the clear action at `target` and clears its owning widget.
///
/// Focus stays on the input: Flutter's `TextEditingController.clear()` keeps
/// the field focused and only resets the text and selection. The clear button
/// is a `TabIndex` target, so a pointer press (or keyboard traversal) may have
/// moved [`InputFocus`] onto the button itself; after a successful clear the
/// focus is handed back to the owning input's native buffer (or the owner
/// when no native mirror exists), because the emptied action hides and would
/// otherwise strand focus on a `Display::None` node.
fn clear_from_action(
    target: Entity,
    focus: Option<&mut InputFocus>,
    field_buttons: &Query<&Md3TextFieldClearButton>,
    search_buttons: &Query<&Md3SearchClearButton>,
    parents: &Query<&ChildOf>,
    natives: &Query<(Entity, &Md3NativeTextInput)>,
    fields: &mut Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    searches: &mut Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    commands: &mut Commands,
) {
    let mut current = Some(target);
    let mut action = None;
    while let Some(entity) = current {
        if let Ok(button) = field_buttons.get(entity) {
            action = Some((button.owner, true));
            break;
        }
        if let Ok(button) = search_buttons.get(entity) {
            action = Some((button.owner, false));
            break;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    let Some((owner, is_field)) = action else {
        return;
    };
    let changed = if is_field {
        if let Ok((mut state, disabled)) = fields.get_mut(owner)
            && disabled.is_none()
            && !state.read_only
        {
            state.clear(owner)
        } else {
            None
        }
    } else if let Ok((mut state, disabled)) = searches.get_mut(owner)
        && disabled.is_none()
        && !state.read_only
    {
        state.clear(owner)
    } else {
        None
    };
    let Some(changed) = changed else {
        return;
    };
    commands.trigger(changed);
    if let Some(focus) = focus {
        let target = natives
            .iter()
            .find_map(|(entity, native)| (native.owner == owner).then_some(entity))
            .unwrap_or(owner);
        focus.set(target, FocusCause::Pressed);
    }
}

/// Shows the clear actions of focused, editable, non-empty text widgets.
///
/// The visibility mirrors the Material `suffixIcon` clear affordance: it is
/// only reachable while the field holds text and can be edited, so an empty,
/// read-only, or disabled field never advertises it.
pub(super) fn sync_clear_actions_system(
    fields: Query<(&Md3TextFieldState, Option<&Md3Disabled>)>,
    searches: Query<(&Md3SearchState, Option<&Md3Disabled>)>,
    mut actions: Query<
        (
            Option<&Md3TextFieldClearButton>,
            Option<&Md3SearchClearButton>,
            &mut Visibility,
            &mut Node,
        ),
        Or<(With<Md3TextFieldClearButton>, With<Md3SearchClearButton>)>,
    >,
) {
    for (field_button, search_button, mut visibility, mut node) in &mut actions {
        let visible = field_button.map_or_else(
            || {
                search_button.is_some_and(|button| {
                    searches.get(button.owner).is_ok_and(|(state, disabled)| {
                        disabled.is_none()
                            && !state.read_only
                            && state.focused
                            && !state.query.is_empty()
                    })
                })
            },
            |button| {
                fields.get(button.owner).is_ok_and(|(state, disabled)| {
                    disabled.is_none()
                        && !state.read_only
                        && state.focused
                        && !state.value.is_empty()
                })
            },
        );
        let next = if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next {
            *visibility = next;
        }
        // `Display::None` removes the action from layout and picking as well, so
        // a hidden clear button cannot be hit through the suffix area.
        let display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
}

/// Focuses a [`Md3NativeTextInput`] when the pointer clicks the widget or any
/// child.
///
/// The owner is resolved by walking [`ChildOf`] from the original click target,
/// so a click on the value text focuses the surrounding [`Md3TextField`] or
/// [`Md3Search`]. The native buffer child owns the keyboard focus so the
/// `bevy::ui_widgets::TextInputPlugin` paints its caret and selection; the
/// Material shell keeps its focus ring through the owner mapping in
/// [`sync_text_field_visuals_system`]. Disabled widgets ignore the click.
pub(super) fn on_text_input_click(
    click: On<PointerClick>,
    mut focus: Option<ResMut<InputFocus>>,
    parents: Query<&ChildOf>,
    natives: Query<(Entity, &Md3NativeTextInput)>,
    panels: Query<(), Or<(With<Md3SearchViewPanel>, With<Md3SearchViewBarrier>)>>,
    mut fields: Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    mut commands: Commands,
) {
    // md-inputs WP-28-1/MAT-25: Flutter's `onTap` never fires for a
    // secondary press (that gesture is the secondary-tap path in
    // `text_field_pointer`); only primary clicks focus + tap here.
    if click.button != PointerButton::Primary {
        return;
    }
    let mut current = Some(click.original_event_target());
    let mut owner = None;
    while let Some(entity) = current {
        // A click inside the open search view belongs to a suggestion row; it
        // must not bubble into the bar's focus/expand observer.
        if panels.contains(entity) {
            return;
        }
        if let Ok((mut state, disabled)) = fields.get_mut(entity) {
            if disabled.is_none() {
                state.focused = true;
                owner = Some(entity);
                // Flutter's `TextField.onTap` fires for a tap anywhere on the
                // field, including its decoration and text children.
                commands.trigger(Md3TextFieldTapped { entity });
            }
            break;
        }
        if let Ok((mut state, disabled)) = searches.get_mut(entity) {
            if disabled.is_none() {
                // Tapping a `SearchBar` opens the search view: Flutter routes
                // the tap through `SearchAnchor.openView`
                // (`search_anchor.dart:1406-1411`); keyboard focus alone
                // never opens it.
                state.focused = true;
                state.apply_expanded(true);
                owner = Some(entity);
                // `SearchBar.onTap` fires before the view opens.
                commands.trigger(Md3SearchTapped { entity });
            }
            break;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    if let (Some(owner), Some(focus)) = (owner, focus.as_mut()) {
        let target = natives
            .iter()
            .find_map(|(entity, native)| (native.owner == owner).then_some(entity))
            .unwrap_or(owner);
        focus.set(target, FocusCause::Pressed);
    }
}

/// Feeds drag positions into the owning input's touch-gesture slop.
///
/// Bevy dispatches [`PointerDrag`] to the entity where the press started
/// even after the pointer leaves the field bounds, where `PointerMove`
/// stops reaching the owner; tracking the drag keeps a press that travels
/// past the tap slop from maturing into a long press. Registered on the
/// owner alongside [`track_md3_pointer_move`] at spawn time.
pub(super) fn on_text_field_pointer_drag(
    drag: On<PointerDrag>,
    mut gestures: Query<&mut Md3TouchGestureState>,
    space: PointerSpace,
) {
    if let Ok(mut gesture) = gestures.get_mut(drag.entity) {
        gesture.update(space.to_dp(drag.pointer.position), 0.0);
    }
}

/// Resets the owning input's touch-gesture latch on release.
///
/// A release before the long-press threshold must not leave a stale active
/// gesture for [`advance_text_field_long_press_system`] to mature after the
/// pointer is up; the next press re-seeds the origin through
/// [`track_md3_pointer_press`].
pub(super) fn on_text_field_pointer_release(
    release: On<PointerRelease>,
    mut gestures: Query<&mut Md3TouchGestureState>,
) {
    if release.button != PointerButton::Primary {
        return;
    }
    if let Ok(mut gesture) = gestures.get_mut(release.entity) {
        gesture.reset();
    }
}

/// Emits [`Md3LongPress`] when a held press on a text field or search bar
/// crosses the long-press threshold.
///
/// Flutter's `TextField` long-press recognizer (`kLongPressTimeout` =
/// 500 ms, `gestures/constants.dart:29`) behaves like a tap for a mouse
/// press and selects the word on touch; the crate surfaces the canonical
/// `onLongPress` event for drivers and hosts. The latch is the
/// exact one the ripple runtime uses
/// (`advance_md3_touch_long_press`): `Time` deltas only, one-shot per
/// press, and a press that leaves the tap slop first is a drag and never
/// emits. Fields without a rippled surface join it here instead of through
/// `Md3RippleState` — the owner carries [`Md3TouchGestureState`] from
/// spawn, and a press counts when the gesture is active, the interaction
/// state is pressed, or picking reports the owner or a descendant pressed
/// (picking usually lands on the value/placeholder text child).
pub fn advance_text_field_long_press_system(
    mut descendant_stack: Local<Vec<Entity>>,
    time: Option<Res<Time>>,
    thresholds: Option<Res<Md3TouchThresholds>>,
    children: Query<&Children>,
    pickings: Query<&PickingInteraction>,
    mut inputs: Query<
        (
            Entity,
            Option<&mut Md3TouchGestureState>,
            Option<&Md3InteractionState>,
            Has<Md3Disabled>,
        ),
        Or<(With<Md3TextFieldState>, With<Md3SearchState>)>,
    >,
    mut commands: Commands,
) {
    let delta_secs = time.map_or(0.0, |time| time.delta_secs());
    let long_press_secs = thresholds
        .as_ref()
        .map_or(Md3TouchGestureState::LONG_PRESS_SECS, |thresholds| {
            thresholds.long_press_secs.max(0.0)
        });
    for (entity, gesture, interaction, disabled) in &mut inputs {
        let Some(mut gesture) = gesture else {
            continue;
        };
        let disabled = disabled || interaction.is_some_and(|state| state.disabled);
        let pressed = gesture.active
            || interaction.is_some_and(|state| state.pressed)
            || entity_or_descendant_is_pressed(entity, &children, &pickings, &mut descendant_stack);
        if ((pressed && !disabled) || gesture.active)
            && advance_md3_touch_long_press(
                &mut gesture,
                pressed,
                disabled,
                delta_secs,
                long_press_secs,
            )
        {
            commands.trigger(Md3LongPress { entity });
        }
    }
}

/// Whether Bevy's native `EditableText` pipeline is installed.
///
/// When a full app bundles `bevy_text::TextPlugin` and
/// [`bevy::ui_widgets::TextInputPlugin`], the native text input is the sole
/// live editor while it has focus (WP-10/A-04): the keyboard dispatch only
/// forwards `Enter` (submit / tab stepping) and search highlight keys, and
/// `sync_native_text_input_system` / `project_native_text_edits_system`
/// push and pull the controller projection around the upstream edit
/// application. Headless hosts (`MinimalPlugins`, tests, tooling) have
/// neither plugin, so the Material state machine keeps handling the
/// keyboard directly even though [`InputFocus`] sits on the native mirror
/// entity.
///
/// The value is (re)evaluated from the plugin set in `build` and again in
/// `finish` through the foundation's single probe
/// ([`bevy_ui_foundation::refresh_native_text_input_active`]), so hosts
/// that add `DefaultPlugins` after the Md3 plugins still end up with
/// `true` once `TextInputPlugin` is present.
///
/// WP-A03/A03: this name is a compatibility alias for the foundation's
/// [`bevy_ui_foundation::NativeTextInputActive`] — one probe, one
/// resource, no Md3-local re-probe. Prefer the foundation name in new
/// code; the alias keeps existing hosts (and their
/// `resource::<Md3NativeTextEditingEnabled>()` reads) working.
pub type Md3NativeTextEditingEnabled = bevy_ui_foundation::NativeTextInputActive;

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "test fixtures assert on spawned entities"
    )]
    use std::sync::{Arc, Mutex};

    use bevy::app::App;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::observer::On;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use bevy::input::{ButtonInput, ButtonState};
    use bevy::input_focus::{FocusCause, InputFocus};
    use bevy::prelude::MinimalPlugins;

    use super::super::Md3TextInputsPlugin;
    use super::super::markers::Md3TextFieldClearButton;
    use super::super::search_state::Md3SearchState;
    use super::super::selection::{Md3TextSelectionAction, Md3TextSelectionActionRequested};
    use super::super::text_state::Md3TextFieldState;
    use crate::core::events::Md3TextChanged;

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(Md3TextInputsPlugin);
        app
    }

    fn key(key_code: KeyCode, logical: &str) -> KeyboardInput {
        KeyboardInput {
            key_code,
            logical_key: Key::Character(logical.into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: bevy::ecs::entity::Entity::PLACEHOLDER,
        }
    }

    fn send(app: &mut App, ctrl: bool, message: KeyboardInput) {
        if ctrl {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::ControlLeft);
        }
        app.world_mut().write_message(message);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
    }

    #[test]
    fn ctrl_letters_do_not_insert_and_ctrl_z_undoes() {
        let mut app = test_app();
        let owner = app
            .world_mut()
            .spawn(Md3TextFieldState::with_value("abc"))
            .id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(owner, FocusCause::Pressed);
        app.world_mut()
            .get_mut::<Md3TextFieldState>(owner)
            .expect("state")
            .set_selection(0, 3);

        let actions: Arc<Mutex<Vec<Md3TextSelectionAction>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&actions);
        app.world_mut().entity_mut(owner).observe(
            move |event: On<Md3TextSelectionActionRequested>| {
                sink.lock().expect("log").push(event.action);
            },
        );

        // Ctrl+C emits the toolbar copy request and inserts nothing.
        send(&mut app, true, key(KeyCode::KeyC, "c"));
        let state = app.world().get::<Md3TextFieldState>(owner).expect("state");
        assert_eq!(state.value, "abc");
        assert_eq!(
            *actions.lock().expect("log"),
            vec![Md3TextSelectionAction::Copy]
        );

        // Plain typing still inserts; Ctrl+Z undoes it; Ctrl+Y redoes.
        app.world_mut()
            .get_mut::<Md3TextFieldState>(owner)
            .expect("state")
            .set_cursor(3);
        send(&mut app, false, key(KeyCode::KeyD, "d"));
        assert_eq!(
            app.world()
                .get::<Md3TextFieldState>(owner)
                .expect("state")
                .value,
            "abcd"
        );
        send(&mut app, true, key(KeyCode::KeyZ, "z"));
        assert_eq!(
            app.world()
                .get::<Md3TextFieldState>(owner)
                .expect("state")
                .value,
            "abc"
        );
        send(&mut app, true, key(KeyCode::KeyY, "y"));
        assert_eq!(
            app.world()
                .get::<Md3TextFieldState>(owner)
                .expect("state")
                .value,
            "abcd"
        );
    }

    #[test]
    fn keys_resolve_owner_from_clear_button_focus() {
        let mut app = test_app();
        let owner = app
            .world_mut()
            .spawn(Md3TextFieldState::with_value("x"))
            .id();
        let clear = app
            .world_mut()
            .spawn((ChildOf(owner), Md3TextFieldClearButton { owner }))
            .id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(clear, FocusCause::Pressed);

        send(&mut app, false, key(KeyCode::KeyY, "y"));
        assert_eq!(
            app.world()
                .get::<Md3TextFieldState>(owner)
                .expect("state")
                .value,
            "xy"
        );
    }

    #[test]
    fn search_typing_uses_one_insert_per_message() {
        let mut app = test_app();
        let owner = app.world_mut().spawn(Md3SearchState::new()).id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(owner, FocusCause::Pressed);

        let changed: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&changed);
        app.world_mut()
            .entity_mut(owner)
            .observe(move |event: On<Md3TextChanged>| {
                sink.lock().expect("log").push(event.value.clone());
            });

        send(&mut app, false, key(KeyCode::KeyA, "ab"));
        assert_eq!(
            app.world()
                .get::<Md3SearchState>(owner)
                .expect("state")
                .query,
            "ab"
        );
        assert_eq!(*changed.lock().expect("log"), vec!["ab".to_owned()]);
    }
}
