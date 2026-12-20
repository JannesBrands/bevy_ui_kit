use super::common::{
    current_theme, observe_dismissed, observe_text_changed, observe_text_submitted, root,
    scrim_for, spawn_ui, test_app, tick,
};

use super::{click_pointer, observe_activate};

use std::sync::atomic::Ordering;
use std::time::Duration;

use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};

use bevy::prelude::Vec2;

use bevy::ui::Pressed;

use bevy_ui_material::components::actions::{Md3ButtonVariant, Md3CommonButton};

use bevy_ui_material::components::containment::{Md3Dialog, Md3DialogState};

use bevy_ui_material::components::text_inputs::{Md3TextField, Md3TextFieldState};
use bevy_ui_material::core::events::{Activate, DismissReason};

use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::core::states::Md3Focused;

use bevy_ui_material::effects::ripple::{Md3RipplePhase, RIPPLE_HELD_PROGRESS};
use bevy_ui_material::{Md3RippleState, Md3Theme, PRESSED_STATE_ALPHA};
#[test]
fn dialog_scrim_click_dismisses_only_dismissible_dialogs() {
    let mut app = test_app();
    let dialog = spawn_ui(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Delete this task?")
            .supporting_text("This cannot be undone.")
            .spawn(parent, theme)
    });
    let locked = spawn_ui(&mut app, |parent, theme| {
        Md3Dialog::new().dismissible(false).spawn(parent, theme)
    });
    app.update();

    let dismissed = observe_dismissed(&mut app, dialog);
    let locked_dismissed = observe_dismissed(&mut app, locked);

    let scrim = scrim_for(&mut app, dialog);
    click_pointer(&mut app, scrim);
    assert!(
        !app.world()
            .entity(dialog)
            .get::<Md3DialogState>()
            .expect("dialog state")
            .open
    );
    assert_eq!(
        *dismissed.lock().expect("dismiss log"),
        vec![DismissReason::OutsideClick]
    );

    let locked_scrim = scrim_for(&mut app, locked);
    click_pointer(&mut app, locked_scrim);
    assert!(
        app.world()
            .entity(locked)
            .get::<Md3DialogState>()
            .expect("dialog state")
            .open
    );
    assert!(locked_dismissed.lock().expect("dismiss log").is_empty());
}

#[test]
fn dialog_action_buttons_dismiss_with_action_reason() {
    let mut app = test_app();
    let dialog = spawn_ui(&mut app, |parent, theme| {
        Md3Dialog::new().spawn(parent, theme)
    });
    let other = spawn_ui(&mut app, |parent, theme| {
        Md3Dialog::new().spawn(parent, theme)
    });
    app.update();

    let theme = current_theme(&app);
    let confirm = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Delete")
            .variant(Md3ButtonVariant::Filled)
            .spawn(&mut commands, dialog, &theme)
    };
    let cancel = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Cancel")
            .variant(Md3ButtonVariant::Text)
            .spawn(&mut commands, other, &theme)
    };
    app.update();

    // Wire the real action flow: activating a button dismisses its dialog.
    app.world_mut().entity_mut(confirm).observe(
        move |_: On<Activate>, mut commands: Commands, mut dialogs: Query<&mut Md3DialogState>| {
            if let Ok(mut state) = dialogs.get_mut(dialog) {
                state.dismiss(&mut commands, dialog, DismissReason::Action);
            }
        },
    );
    app.world_mut().entity_mut(cancel).observe(
        move |_: On<Activate>, mut commands: Commands, mut dialogs: Query<&mut Md3DialogState>| {
            if let Ok(mut state) = dialogs.get_mut(other) {
                state.dismiss(&mut commands, other, DismissReason::Action);
            }
        },
    );
    app.update();

    let confirm_activations = observe_activate(&mut app, confirm);
    let confirm_dismissals = observe_dismissed(&mut app, dialog);
    click_pointer(&mut app, confirm);
    assert_eq!(confirm_activations.load(Ordering::SeqCst), 1);
    assert!(
        !app.world()
            .entity(dialog)
            .get::<Md3DialogState>()
            .expect("dialog state")
            .open
    );
    assert_eq!(
        *confirm_dismissals.lock().expect("dismiss log"),
        vec![DismissReason::Action]
    );

    let cancel_dismissals = observe_dismissed(&mut app, other);
    click_pointer(&mut app, cancel);
    assert!(
        !app.world()
            .entity(other)
            .get::<Md3DialogState>()
            .expect("dialog state")
            .open
    );
    assert_eq!(
        *cancel_dismissals.lock().expect("dismiss log"),
        vec![DismissReason::Action]
    );
}

#[test]
fn ripple_reacts_to_press_release_reduced_motion_and_disabled() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Ripple").spawn(&mut commands, parent, &theme)
    };
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Off")
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Seed an off-centre press point so centre justification has somewhere
    // to migrate from (the press observer reuses the stored origin).
    app.world_mut()
        .get_mut::<Md3RippleState>(button)
        .expect("ripple state")
        .ripple_origin = Vec2::new(0.25, 0.25);

    app.world_mut().entity_mut(button).insert(Pressed);
    {
        let ripple = app
            .world()
            .entity(button)
            .get::<Md3RippleState>()
            .expect("ripple state");
        assert!((ripple.state_alpha - PRESSED_STATE_ALPHA).abs() < f32::EPSILON);
        assert_eq!(ripple.ripple_progress, 0.0);
        // Fresh press: Flutter's justified centre (`ink_ripple.dart:240-244`)
        // still coincides with the press point (eased progress 0).
        assert_eq!(ripple.justified_ripple_origin(), Vec2::new(0.25, 0.25));
    }

    app.world_mut().entity_mut(button).remove::<Pressed>();
    {
        let ripple = app
            .world()
            .entity(button)
            .get::<Md3RippleState>()
            .expect("ripple state");
        assert_eq!(ripple.state_alpha, 0.0);
        assert_eq!(ripple.phase, Md3RipplePhase::FadingOutConfirmed);
        assert!(ripple.confirmed);
    }

    // Advance the confirmed fade-out directly: at release+300 ms the
    // alpha is half drained through the `Interval(0.6, 1)` window
    // (`ink_ripple.dart:26,193-195`) while the radius rests at the held
    // park (Flutter's tween ends at `target + 5`, `:158` — the old
    // fade sweep read ≈0.83 here) and the centre has justified to the
    // box centre on the remaining-`225 ms` clock (`:199-201,240-244`).
    app.world_mut()
        .get_mut::<Md3RippleState>(button)
        .expect("ripple state")
        .advance(0.3);
    {
        let ripple = app
            .world()
            .entity(button)
            .get::<Md3RippleState>()
            .expect("ripple state");
        assert!((ripple.ripple_progress - RIPPLE_HELD_PROGRESS).abs() < 1.0e-6);
        assert!((ripple.ripple_alpha() - 0.5).abs() < 1.0e-3);
        assert_eq!(ripple.justified_ripple_origin(), Vec2::splat(0.5));
        assert_eq!(ripple.ripple_origin, Vec2::new(0.25, 0.25));
    }

    // Disabled widgets ignore the pressed state entirely.
    let before = *app
        .world()
        .entity(disabled)
        .get::<Md3RippleState>()
        .expect("ripple state");
    app.world_mut().entity_mut(disabled).insert(Pressed);
    let after = *app
        .world()
        .entity(disabled)
        .get::<Md3RippleState>()
        .expect("ripple state");
    assert_eq!(after.state_alpha, 0.0);
    assert_eq!(after.ripple_progress, before.ripple_progress);
    app.world_mut().entity_mut(disabled).remove::<Pressed>();

    // Reduced Motion plays the ripple at 20x time (5% duration,
    // Flutter `Normal`) instead of snapping: a 1 ms tick (20 ms
    // effective) has not finished, a 20 ms tick (400 ms effective)
    // settles it completely.
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    app.world_mut().entity_mut(button).insert(Pressed);
    tick(&mut app, Duration::from_millis(1));
    let ripple = app
        .world()
        .entity(button)
        .get::<Md3RippleState>()
        .expect("ripple state");
    assert!(ripple.ripple_progress < 1.0, "not snapped on a 1 ms tick");
    tick(&mut app, Duration::from_millis(20));
    let ripple = app
        .world()
        .entity(button)
        .get::<Md3RippleState>()
        .expect("ripple state");
    assert_eq!(ripple.ripple_progress, 1.0, "settled after ~5% duration");
}

#[test]
fn text_field_types_edits_limits_and_submits() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").max_chars(3).spawn(parent, theme)
    });
    app.update();

    // Focus is expressed through the marker plus the interaction state.
    app.world_mut().entity_mut(field).insert(Md3Focused);
    {
        let mut interaction = app
            .world_mut()
            .get_mut::<Md3InteractionState>(field)
            .expect("interaction state");
        interaction.focused = true;
        assert!((interaction.state_layer_alpha() - 0.10).abs() < f32::EPSILON);
    }
    assert!(app.world().entity(field).get::<Md3Focused>().is_some());

    let changed = observe_text_changed(&mut app, field);
    let submitted = observe_text_submitted(&mut app, field);

    for character in ['H', 'i'] {
        let event = {
            let mut state = app
                .world_mut()
                .get_mut::<Md3TextFieldState>(field)
                .expect("text field state");
            state
                .insert_char(field, character)
                .expect("character accepted")
        };
        app.world_mut().trigger(event);
    }

    let deleted = {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(field)
            .expect("text field state");
        state.backspace(field).expect("backspace accepted")
    };
    app.world_mut().trigger(deleted);

    // "H" plus "ey" fills the field to the three-character limit.
    let inserted = {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(field)
            .expect("text field state");
        state.insert_str(field, "ey").expect("string accepted")
    };
    app.world_mut().trigger(inserted);

    let (at_limit, rejected) = {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(field)
            .expect("text field state");
        let at_limit = state.is_at_limit();
        let rejected = state.insert_char(field, 'x').is_none();
        (at_limit, rejected)
    };
    assert!(at_limit);
    assert!(rejected);

    let submitted_event = {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(field)
            .expect("text field state");
        state.submit(field)
    };
    app.world_mut().trigger(submitted_event);
    app.update();

    assert_eq!(
        *changed.lock().expect("text log"),
        vec!["H", "Hi", "H", "Hey"]
    );
    assert_eq!(*submitted.lock().expect("submit log"), vec!["Hey"]);

    let state = app
        .world()
        .entity(field)
        .get::<Md3TextFieldState>()
        .expect("text field state");
    assert_eq!(state.value, "Hey");
    assert_eq!(state.cursor, 3);
    assert_eq!(state.char_count(), 3);
    assert_eq!(state.counter_text().as_deref(), Some("3/3"));
}
