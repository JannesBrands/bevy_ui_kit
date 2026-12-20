use super::common::{
    component, field_state, find_text, settle, spawn_ui, test_app, tick, type_text,
};

use super::{focus, observe_text_changed, with_field_state};

use std::assert_matches;

use std::time::Duration;

use bevy::ecs::message::{MessageCursor, Messages};
use bevy::input_focus::FocusCause;
use bevy::window::Ime;
use bevy_ui_foundation::{ComposingRange, TextEditingDelta, TextEditingDeltaApplied};

use bevy_ui_material::components::text_inputs::Md3TextField;

use bevy_ui_material::core::a11y::{Md3ImeEdit, Md3ImeRoute, apply_ime_edit};

use bevy_ui_material::core::interaction::Md3ImeState;

/// An `IME` preedit is rendered without entering the value until it is
/// committed; a host-maintained [`Md3ImeState`] is bridged into the field.
///
/// Sources: `Md3TextFieldState::set_ime_preedit`/`commit_ime`/`display_text`,
/// `sync_text_field_visuals_system` rendering `display_text`, and the
/// `bridge_ime_state_system` that consumes `Md3ImeState` via `apply_ime_edit`.
#[test]
fn ime_preedit_and_commit_from_md3_ime_state_reach_the_field() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Text").value("ab").spawn(parent, theme)
    });
    settle(&mut app);
    let changed = observe_text_changed(&mut app, field);

    // A direct state preedit still renders value + preedit.
    with_field_state(&mut app, field, |state| state.set_ime_preedit("にほ"));
    tick(&mut app, Duration::ZERO);
    {
        let state = field_state(&app, field);
        assert!(state.is_composing());
        assert_eq!(state.value, "ab", "the preedit is not part of the value");
        assert_eq!(state.display_text(), "abにほ");
    }
    assert_matches!(find_text(&app, field, "abにほ"), Some(_));

    // The host attaches the platform IME model; the bridge mirrors it.
    app.world_mut()
        .entity_mut(field)
        .insert(Md3ImeState::default());
    {
        let mut ime = app
            .world_mut()
            .get_mut::<Md3ImeState>(field)
            .expect("ime state");
        assert_eq!(
            apply_ime_edit(&mut ime, &Md3ImeEdit::preedit("かな", Some((0, 6)))),
            Md3ImeRoute::Preedit
        );
    }
    tick(&mut app, Duration::ZERO);
    {
        let state = field_state(&app, field);
        assert_eq!(state.value, "ab");
        assert_eq!(state.ime_preedit.as_deref(), Some("かな"));
        assert_eq!(state.display_text(), "abかな");
    }
    assert_matches!(find_text(&app, field, "abかな"), Some(_));

    // Committing through the platform model updates the value and emits.
    {
        let mut ime = app
            .world_mut()
            .get_mut::<Md3ImeState>(field)
            .expect("ime state");
        assert_eq!(
            apply_ime_edit(&mut ime, &Md3ImeEdit::commit("日本")),
            Md3ImeRoute::Commit
        );
    }
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    {
        let state = field_state(&app, field);
        assert_eq!(state.value, "ab日本");
        assert!(!state.is_composing());
    }
    assert_matches!(find_text(&app, field, "ab日本"), Some(_));
    assert_eq!(*changed.lock().expect("text log"), vec!["ab日本"]);
    let ime = component::<Md3ImeState>(&app, field);
    assert!(
        ime.last_commit.is_empty(),
        "the committed text is consumed once"
    );

    // A platform cancel clears the pending preedit without touching the value.
    {
        let mut ime = app
            .world_mut()
            .get_mut::<Md3ImeState>(field)
            .expect("ime state");
        assert_eq!(
            apply_ime_edit(&mut ime, &Md3ImeEdit::preedit("か", None)),
            Md3ImeRoute::Preedit
        );
    }
    tick(&mut app, Duration::ZERO);
    assert_eq!(field_state(&app, field).ime_preedit.as_deref(), Some("か"));
    {
        let mut ime = app
            .world_mut()
            .get_mut::<Md3ImeState>(field)
            .expect("ime state");
        assert_eq!(
            apply_ime_edit(&mut ime, &Md3ImeEdit::cancel()),
            Md3ImeRoute::Cancel
        );
    }
    tick(&mut app, Duration::ZERO);
    assert!(!field_state(&app, field).is_composing());
    assert_eq!(field_state(&app, field).value, "ab日本");

    // Typing a character still clears a pending composition.
    with_field_state(&mut app, field, |state| state.set_ime_preedit("き"));
    focus(&mut app, field, FocusCause::Pressed);
    type_text(&mut app, "x");
    assert!(!field_state(&app, field).is_composing());
    assert!(field_state(&app, field).value.ends_with('x'));
}

/// A read-only field ignores platform IME mutations as well.
#[test]
fn read_only_field_ignores_ime_preedit_and_commit() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Locked")
            .value("ab")
            .read_only(true)
            .spawn(parent, theme)
    });
    settle(&mut app);
    app.world_mut()
        .entity_mut(field)
        .insert(Md3ImeState::default());
    {
        let mut ime = app
            .world_mut()
            .get_mut::<Md3ImeState>(field)
            .expect("ime state");
        let _ = apply_ime_edit(&mut ime, &Md3ImeEdit::preedit("か", None));
        let _ = apply_ime_edit(&mut ime, &Md3ImeEdit::commit("漢"));
    }
    tick(&mut app, Duration::ZERO);
    let state = field_state(&app, field);
    assert_eq!(state.value, "ab");
    assert!(!state.is_composing());
}

/// Bevy `Ime` messages drive a headless Md3 field directly
/// (found-text-input WP-5/T17): the drain applies preedits to the
/// core-backed mirror, commits land once with the caret after the
/// committed text (Flutter's end-of-composition layout,
/// `editable_text.dart:329-339`), and `Disabled` discards a pending
/// composition. A synthesised `TextEditingDeltaApplied` describes
/// the commit (M04).
#[test]
fn bevy_ime_messages_drive_headless_md3_field() {
    let mut app = test_app();
    // WP-28-1: the composition below lands at the caret end; the
    // Flutter desktop focus select-all would compose over "ab".
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Text")
            .value("ab")
            .select_all_on_focus(false)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let changed = observe_text_changed(&mut app, field);
    focus(&mut app, field, FocusCause::Pressed);
    let window = bevy::ecs::entity::Entity::PLACEHOLDER;

    let write = |app: &mut bevy::app::App, message: Ime| {
        app.world_mut()
            .write_message(message)
            .expect("Ime messages registered by the Md3 text-input plugin");
    };
    write(
        &mut app,
        Ime::Preedit {
            window,
            value: "にほ".to_owned(),
            cursor: None,
        },
    );
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    {
        let state = field_state(&app, field);
        assert!(state.is_composing(), "the preedit starts a composition");
        assert_eq!(state.value, "ab", "the wrapper value excludes the preedit");
        assert_eq!(state.ime_preedit.as_deref(), Some("にほ"));
        assert_eq!(
            state.composing_range(),
            Some(ComposingRange::new(2, 2)),
            "the core composing range mirrors the composition at the caret"
        );
        assert_eq!(state.display_text(), "abにほ");
    }
    assert_matches!(find_text(&app, field, "abにほ"), Some(_));

    write(
        &mut app,
        Ime::Commit {
            window,
            value: "日本".to_owned(),
        },
    );
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    {
        let state = field_state(&app, field);
        assert_eq!(state.value, "ab日本", "the commit lands exactly once");
        assert!(!state.is_composing());
        assert_eq!(state.ime_preedit, None);
        assert_eq!(
            state.cursor,
            "ab日本".len(),
            "the caret rests after the committed text (Flutter end layout)"
        );
        assert_eq!(state.selection, None);
    }
    assert_eq!(*changed.lock().expect("text log"), vec!["ab日本"]);
    let mut delta_cursor = MessageCursor::<TextEditingDeltaApplied>::default();
    let deltas: Vec<TextEditingDeltaApplied> = delta_cursor
        .read(app.world().resource::<Messages<TextEditingDeltaApplied>>())
        .cloned()
        .collect();
    assert!(
        deltas.iter().any(|applied| {
            applied.entity == field
                && applied.delta
                    == TextEditingDelta::Insert {
                        start: 2,
                        text: "日本".to_owned(),
                    }
        }),
        "the commit emits its synthesised delta, got {deltas:?}"
    );

    // Disabled discards a pending composition; the value is untouched.
    write(
        &mut app,
        Ime::Preedit {
            window,
            value: "か".to_owned(),
            cursor: None,
        },
    );
    tick(&mut app, Duration::ZERO);
    assert!(field_state(&app, field).is_composing());
    write(&mut app, Ime::Disabled { window });
    tick(&mut app, Duration::ZERO);
    {
        let state = field_state(&app, field);
        assert!(!state.is_composing(), "Disabled discards the composition");
        assert_eq!(state.value, "ab日本");
    }
    assert_eq!(
        *changed.lock().expect("text log"),
        vec!["ab日本"],
        "composition/cancel emit no further change"
    );
}

/// A read-only Md3 field refuses Bevy `Ime` preedits and commits
/// (found-text-input WP-5/T17), exactly like the deprecated shim path.
#[test]
fn bevy_ime_messages_are_ignored_by_read_only_md3_field() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Locked")
            .value("ab")
            .read_only(true)
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Pressed);
    let window = bevy::ecs::entity::Entity::PLACEHOLDER;
    for message in [
        Ime::Preedit {
            window,
            value: "か".to_owned(),
            cursor: None,
        },
        Ime::Commit {
            window,
            value: "漢".to_owned(),
        },
    ] {
        app.world_mut()
            .write_message(message)
            .expect("Ime messages registered");
        tick(&mut app, Duration::ZERO);
    }
    let state = field_state(&app, field);
    assert_eq!(state.value, "ab");
    assert!(!state.is_composing());
}
