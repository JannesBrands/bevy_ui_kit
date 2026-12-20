//! md-inputs WP-5 (counter enforcement + semantics, T10/T32)
//! acceptance tests (`plans/md-inputs.md` WP-5).

use super::common::{component, field_state, settle, spawn_ui, test_app};
use super::{blur, find_marked, focus};

use bevy::input_focus::FocusCause;
use bevy::ui::widget::Text;
use bevy_ui_foundation::date::Locale;
use bevy_ui_material::components::text_inputs::{
    Md3CounterMode, Md3TextField, Md3TextFieldCounterText, Md3TextFieldState,
};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3LiveRegion};
use bevy_ui_material::{Md3Theme, SemanticToken, ThemeTextColor};

/// md-inputs WP-5/T32: assistive technology hears Flutter's
/// localized remaining text (`text_field.dart:1245-1252`) while the
/// painted counter stays `count/max`, and the live region is polite
/// only while focused with a limit (`input_decorator.dart:2553-2564`).
#[test]
fn a11y_counter_is_localized_remaining_and_live_only_when_focused() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code")
            .value("abc")
            .max_chars(8)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let meta = component::<Md3A11yMeta>(&app, field);
    assert_eq!(
        meta.counter_text.as_deref(),
        Some("5 characters remaining"),
        "the semantics counter is the localized remaining text"
    );
    assert_eq!(meta.live, None, "a blurred field announces nothing");
    let counter_child = find_marked::<Md3TextFieldCounterText>(&app, field).expect("counter text");
    assert_eq!(
        component::<Text>(&app, counter_child).0,
        "3/8",
        "the painted counter stays count/max"
    );

    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    let meta = component::<Md3A11yMeta>(&app, field);
    assert_eq!(
        meta.live,
        Some(Md3LiveRegion::Polite),
        "focused with a limit: the counter is a polite live region"
    );
    assert_eq!(meta.counter_text.as_deref(), Some("5 characters remaining"));

    blur(&mut app);
    settle(&mut app);
    let meta = component::<Md3A11yMeta>(&app, field);
    assert_eq!(meta.live, None, "blurring drops the live region again");
}

/// md-inputs WP-5/T10: an `EnforcementNone` field accepts overlong
/// user edits (Flutter `MaxLengthEnforcement.none`), the painted
/// counter turns error-coloured past the limit, and the semantics
/// counter floors at the zero remaining form.
#[test]
fn enforcement_none_accepts_overlong_and_paints_error_counter() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code")
            .counter_mode(Md3CounterMode::EnforcementNone)
            .max_chars(3)
            .value("ab")
            .spawn(parent, theme)
    });
    settle(&mut app);

    let _ = app
        .world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("state")
        .insert_str(field, "cdef");
    settle(&mut app);

    let state = field_state(&app, field);
    assert_eq!(state.value, "abcdef", "paste past the limit is kept whole");
    assert!(state.is_over_limit());

    let counter_child = find_marked::<Md3TextFieldCounterText>(&app, field).expect("counter text");
    assert_eq!(component::<Text>(&app, counter_child).0, "6/3");
    assert_eq!(
        component::<ThemeTextColor>(&app, counter_child).0,
        SemanticToken::Error,
        "past the limit the counter paints the error role"
    );
    let meta = component::<Md3A11yMeta>(&app, field);
    assert_eq!(
        meta.counter_text.as_deref(),
        Some("No characters remaining")
    );
}

/// md-inputs WP-5/T10 regression: the default enforced mode still
/// truncates user edits at the limit.
#[test]
fn enforced_mode_still_truncates_user_edits() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code")
            .max_chars(3)
            .value("ab")
            .spawn(parent, theme)
    });
    settle(&mut app);

    let _ = app
        .world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("state")
        .insert_str(field, "cdef");
    settle(&mut app);

    assert_eq!(field_state(&app, field).value, "abc");
    let counter_child = find_marked::<Md3TextFieldCounterText>(&app, field).expect("counter text");
    assert_eq!(component::<Text>(&app, counter_child).0, "3/3");
    assert_eq!(
        component::<ThemeTextColor>(&app, counter_child).0,
        SemanticToken::OnSurfaceVariant
    );
}

/// md-inputs WP-5/T32: the semantics counter follows the theme
/// locale like Flutter's `MaterialLocalizations` (`material_de.arb`:
/// “Noch {n} Zeichen” with a non-breaking space).
#[test]
fn a11y_counter_follows_the_theme_locale() {
    let mut app = test_app();
    let mut german = Md3Theme::default();
    german.set_locale(Locale::parse("de-DE").expect("de-DE locale"));
    app.world_mut().insert_resource(german);

    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code")
            .value("abc")
            .max_chars(8)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let meta = component::<Md3A11yMeta>(&app, field);
    assert_eq!(meta.counter_text.as_deref(), Some("Noch 5\u{a0}Zeichen"));
}
