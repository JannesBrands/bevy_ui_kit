//! md-inputs WP-28-1 acceptance tests (`plans/md-inputs.md` §Wave28,
//! re-audit #10 MAT-25/MAT-24-Rest/MAT-12).
//!
//! MAT-25: submitting `Enter` unfocuses by default (Flutter
//! `_finalizeEditing`, `editable_text.dart:3994-4010`), tap-outside
//! unfocuses by default on desktop (`editable_text.dart:6958-6989`),
//! `selectAllOnFocus` selects single-line values on the focus edge
//! (`editable_text.dart:5028-5048`), and a secondary press runs
//! Flutter's secondary-tap selection handling
//! (`text_selection.dart:2910-2955`).
//!
//! MAT-24 (Rest): `decoration_enabled(false)` drops the decoration
//! (`text_field.dart:421-428`), prefix/suffix entity slots mount as
//! `InputDecoration.prefix`/`suffix` widgets
//! (`input_decorator.dart:634-637`), and a counter override replaces
//! the generated counter (`InputDecoration.counterText`).
//!
//! MAT-12: the caret error colour defaults to `scheme.error`
//! (`text_field.dart:674,1199`) and repaints live on error flips.

use super::common::{
    component, field_state, hit_data, pointer, press_logical_key, settle, spawn_ui, test_app,
    type_text,
};

use super::{find_marked, focus, observe_text_submitted, with_field_state};

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::events::{PointerPress, PointerRelease};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;
use bevy::ui::widget::Text;
use bevy::ui::{BackgroundColor, Display, UiRect};

use bevy_ui_material::components::text_inputs::{
    Md3TextField, Md3TextFieldCaret, Md3TextFieldCounterText, Md3TextFieldFooterRow,
    Md3TextFieldLabelText, Md3TextFieldPrefixText, Md3TextFieldSecondaryTap,
    Md3TextFieldSuffixText, Md3TextFieldSupportingText, Md3TextFieldTapOutside,
    Md3TextFieldTapUpOutside, Md3TextFieldTapped, Md3TextFieldValueText,
};
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::foundations::theme::ThemeBackgroundColor;
use bevy_ui_material::{Md3Theme, SemanticToken};

/// MAT-25: a submitting `Enter` unfocuses by default; the opt-out
/// keeps focus and editing (Flutter's `onEditingComplete` hatch).
#[test]
fn submit_unfocuses_by_default_and_opt_out_keeps_editing() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Query").value("Bo").spawn(parent, theme)
    });
    let kept = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Kept")
            .unfocus_on_submit(false)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let submitted = observe_text_submitted(&mut app, field);

    focus(&mut app, field, FocusCause::Pressed);
    press_logical_key(&mut app, KeyCode::Enter, Key::Enter);
    assert_eq!(
        *submitted.lock().expect("submit log"),
        vec!["Bo".to_owned()],
        "Enter still submits the value"
    );
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        None,
        "submit unfocuses by default (editable_text.dart:3994-4010)"
    );
    settle(&mut app);
    assert!(
        !field_state(&app, field).focused,
        "the state mirrors the unfocus"
    );
    type_text(&mut app, "x");
    assert_eq!(
        field_state(&app, field).value,
        "Bo",
        "typing after submit-unfocus edits nothing"
    );

    // Opt-out: focus and editing survive the submit.
    let kept_submitted = observe_text_submitted(&mut app, kept);
    focus(&mut app, kept, FocusCause::Pressed);
    type_text(&mut app, "ab");
    press_logical_key(&mut app, KeyCode::Enter, Key::Enter);
    assert_eq!(
        *kept_submitted.lock().expect("submit log"),
        vec!["ab".to_owned()]
    );
    assert!(
        app.world().resource::<InputFocus>().get().is_some(),
        "unfocus_on_submit(false) keeps focus"
    );
    type_text(&mut app, "x");
    assert_eq!(field_state(&app, kept).value, "abx");
}

/// MAT-25: an outside press unfocuses a focused field by default
/// (desktop), the tap-up still notifies via the latch, and the
/// opt-out keeps the notification-only behaviour.
#[test]
fn tap_outside_unfocuses_by_default_and_opt_out_keeps_focus() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Query").spawn(parent, theme)
    });
    let kept = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Kept")
            .unfocus_on_tap_outside(false)
            .spawn(parent, theme)
    });
    let outside = app.world_mut().spawn(Node::default()).id();
    settle(&mut app);

    let downs: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let ups: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&downs);
    app.world_mut()
        .add_observer(move |event: On<Md3TextFieldTapOutside>| {
            sink.lock().expect("down log").push(event.entity);
        });
    let sink = Arc::clone(&ups);
    app.world_mut()
        .add_observer(move |event: On<Md3TextFieldTapUpOutside>| {
            sink.lock().expect("up log").push(event.entity);
        });

    let press_outside = |app: &mut App| {
        app.world_mut().trigger(PointerPress {
            entity: outside,
            pointer: pointer(),
            button: PointerButton::Primary,
            hit: hit_data(),
            count: 1,
        });
        app.update();
    };

    focus(&mut app, field, FocusCause::Pressed);
    press_outside(&mut app);
    assert_eq!(
        *downs.lock().expect("down log"),
        vec![field],
        "outside press notifies the focused field"
    );
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        None,
        "tap-outside unfocuses by default (editable_text.dart:6958-6989)"
    );

    // The tap-up still arrives after the default unfocus
    // (`_hadFocusOnTapDown` latch, `editable_text.dart:5732-5745`).
    app.world_mut().trigger(PointerRelease {
        entity: outside,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.update();
    assert_eq!(
        *ups.lock().expect("up log"),
        vec![field],
        "tap-up notification survives the tap-down unfocus"
    );

    // Opt-out: notification fires, focus stays.
    focus(&mut app, kept, FocusCause::Pressed);
    press_outside(&mut app);
    assert_eq!(
        *downs.lock().expect("down log"),
        vec![field, kept],
        "opt-out still notifies"
    );
    assert!(
        app.world().resource::<InputFocus>().get().is_some(),
        "unfocus_on_tap_outside(false) keeps focus"
    );
}

/// MAT-25: `selectAllOnFocus` selects the value on a programmatic /
/// keyboard focus gain (single-line only); opting out leaves the
/// caret where the controller put it.
#[test]
fn select_all_on_focus_selects_single_line_value_on_focus_gain() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello")
            .spawn(parent, theme)
    });
    let opted_out = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Quiet")
            .value("hello")
            .select_all_on_focus(false)
            .spawn(parent, theme)
    });
    let multiline = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Bio")
            .value("hello")
            .max_lines(3)
            .spawn(parent, theme)
    });
    settle(&mut app);

    focus(&mut app, field, FocusCause::Navigated);
    let state = field_state(&app, field);
    assert_eq!(
        state.selection,
        Some((0, 5)),
        "desktop default selects all on focus (editable_text.dart:5028-5048)"
    );
    assert_eq!(state.cursor, 5, "caret rests at the selection end");

    focus(&mut app, opted_out, FocusCause::Navigated);
    let state = field_state(&app, opted_out);
    assert_eq!(state.selection, None, "opt-out leaves the selection alone");
    assert_eq!(state.cursor, 5);

    focus(&mut app, multiline, FocusCause::Navigated);
    assert_eq!(
        field_state(&app, multiline).selection,
        None,
        "multiline fields never select all on focus"
    );
}

/// MAT-25: a secondary press focuses and emits the secondary-tap
/// event without firing the primary `Tapped` event; a disabled
/// field ignores it entirely.
#[test]
fn secondary_press_focuses_and_emits_without_tapping() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello")
            .spawn(parent, theme)
    });
    let disabled = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Off")
            .value("hello")
            .disabled(true)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let secondary: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&secondary);
    app.world_mut()
        .add_observer(move |event: On<Md3TextFieldSecondaryTap>| {
            sink.lock().expect("secondary log").push(event.entity);
        });
    let tapped: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&tapped);
    app.world_mut()
        .add_observer(move |event: On<Md3TextFieldTapped>| {
            sink.lock().expect("tapped log").push(event.entity);
        });

    let secondary_press = |app: &mut App, entity: Entity| {
        app.world_mut().trigger(PointerPress {
            entity,
            pointer: pointer(),
            button: PointerButton::Secondary,
            hit: hit_data(),
            count: 1,
        });
        app.update();
    };

    secondary_press(&mut app, field);
    assert_eq!(
        *secondary.lock().expect("secondary log"),
        vec![field],
        "secondary press emits on the field"
    );
    assert!(
        tapped.lock().expect("tapped log").is_empty(),
        "the primary tap event does not fire for a secondary press"
    );
    assert!(
        app.world().resource::<InputFocus>().get().is_some(),
        "secondary press focuses the field (text_selection.dart:2910-2955)"
    );

    secondary_press(&mut app, disabled);
    assert_eq!(
        *secondary.lock().expect("secondary log"),
        vec![field],
        "a disabled field ignores the secondary press"
    );
}

/// MAT-24: `decoration_enabled(false)` spawns the bare editable —
/// no border, fill, label, hint affixes, footer, or counter — and a
/// runtime flip hides/restores the decoration children and border.
#[test]
fn decoration_disabled_drops_decoration_and_runtime_flip_hides_children() {
    let mut app = test_app();
    let bare = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("Ada")
            .supporting_text("Help")
            .max_chars(10)
            .prefix("Dr.")
            .suffix("PhD")
            .decoration_enabled(false)
            .spawn(parent, theme)
    });
    let dressed = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("Ada")
            .supporting_text("Help")
            .max_chars(10)
            .spawn(parent, theme)
    });
    settle(&mut app);

    for marker_missing in [
        ("label", find_marked::<Md3TextFieldLabelText>(&app, bare)),
        (
            "supporting",
            find_marked::<Md3TextFieldSupportingText>(&app, bare),
        ),
        (
            "counter",
            find_marked::<Md3TextFieldCounterText>(&app, bare),
        ),
        (
            "footer row",
            find_marked::<Md3TextFieldFooterRow>(&app, bare),
        ),
        ("prefix", find_marked::<Md3TextFieldPrefixText>(&app, bare)),
        ("suffix", find_marked::<Md3TextFieldSuffixText>(&app, bare)),
    ] {
        assert_eq!(
            marker_missing.1, None,
            "decoration disabled spawns no {} child",
            marker_missing.0
        );
    }
    let root = app.world().entity(bare);
    assert_eq!(
        root.get::<Node>().expect("node").border,
        UiRect::ZERO,
        "decoration disabled drops the border (text_field.dart:421-428)"
    );
    assert_eq!(
        root.get::<BackgroundColor>().expect("fill").0,
        Color::NONE,
        "decoration disabled paints no fill"
    );
    let value_child = find_marked::<Md3TextFieldValueText>(&app, bare).expect("value text");
    assert_eq!(
        component::<Text>(&app, value_child).0,
        "Ada",
        "the editable value itself stays"
    );

    // Runtime flip on the dressed field hides label/footer/border
    // and restores them on flip-back.
    let label = find_marked::<Md3TextFieldLabelText>(&app, dressed).expect("label");
    let footer = find_marked::<Md3TextFieldFooterRow>(&app, dressed).expect("footer");
    assert_eq!(component::<Node>(&app, label).display, Display::Flex);
    with_field_state(&mut app, dressed, |state| {
        state.decoration_enabled = false;
    });
    settle(&mut app);
    assert_eq!(
        component::<Node>(&app, label).display,
        Display::None,
        "runtime decoration_enabled=false hides the label"
    );
    assert_eq!(
        component::<Node>(&app, footer).display,
        Display::None,
        "runtime decoration_enabled=false hides the footer row"
    );
    assert_eq!(
        app.world()
            .entity(dressed)
            .get::<Node>()
            .expect("node")
            .border,
        UiRect::ZERO,
        "runtime decoration_enabled=false drops the border"
    );
    with_field_state(&mut app, dressed, |state| {
        state.decoration_enabled = true;
    });
    settle(&mut app);
    assert_eq!(
        component::<Node>(&app, label).display,
        Display::Flex,
        "re-enabling the decoration restores the label"
    );
}

/// MAT-24: pre-spawned prefix/suffix entities mount into the
/// content row (before/after the value) and win over the
/// string/icon affixes.
#[test]
fn prefix_suffix_entity_slots_mount_around_the_value() {
    let mut app = test_app();
    let prefix_slot = app
        .world_mut()
        .spawn((Node::default(), Text::new("★")))
        .id();
    let suffix_slot = app
        .world_mut()
        .spawn((Node::default(), Text::new("!")))
        .id();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("Ada")
            .prefix("Dr.")
            .suffix("PhD")
            .prefix_entity(prefix_slot)
            .suffix_entity(suffix_slot)
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert_eq!(
        find_marked::<Md3TextFieldPrefixText>(&app, field),
        Some(prefix_slot),
        "the prefix slot carries the affix marker"
    );
    assert_eq!(
        find_marked::<Md3TextFieldSuffixText>(&app, field),
        Some(suffix_slot),
        "the suffix slot carries the affix marker"
    );
    let content_row = app
        .world()
        .entity(prefix_slot)
        .get::<ChildOf>()
        .expect("prefix reparented")
        .parent();
    let row_children: Vec<Entity> = app
        .world()
        .entity(content_row)
        .get::<Children>()
        .expect("content row children")
        .iter()
        .copied()
        .collect();
    let index_of = |entity: Entity| {
        row_children
            .iter()
            .position(|child| *child == entity)
            .expect("slot in the content row")
    };
    let value_child = find_marked::<Md3TextFieldValueText>(&app, field).expect("value text");
    let value_row = app
        .world()
        .entity(value_child)
        .get::<ChildOf>()
        .expect("value parented")
        .parent();
    assert!(
        index_of(prefix_slot) < index_of(value_row) && index_of(value_row) < index_of(suffix_slot),
        "slots mount before and after the value in the content row"
    );
    for child in super::descendants(&app, field) {
        if app
            .world()
            .entity(child)
            .get::<Text>()
            .is_some_and(|text| text.0 == "Dr." || text.0 == "PhD")
        {
            panic!("the entity slot wins over the string affix, found a string affix child");
        }
    }
}

/// MAT-24: a counter override replaces the generated counter text
/// (visual and semantics), empty override included.
#[test]
fn counter_override_replaces_generated_counter() {
    let mut app = test_app();
    let custom = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("abc")
            .max_chars(10)
            .counter_text("3 of 10 entered")
            .spawn(parent, theme)
    });
    let empty = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("abc")
            .max_chars(10)
            .counter_text("")
            .spawn(parent, theme)
    });
    settle(&mut app);

    let counter = find_marked::<Md3TextFieldCounterText>(&app, custom).expect("counter");
    assert_eq!(
        component::<Text>(&app, counter).0,
        "3 of 10 entered",
        "the override paints instead of count/max"
    );
    assert_eq!(
        component::<Md3A11yMeta>(&app, custom)
            .counter_text
            .as_deref(),
        Some("3 of 10 entered"),
        "assistive technology hears the override"
    );

    let counter = find_marked::<Md3TextFieldCounterText>(&app, empty).expect("counter");
    assert_eq!(
        component::<Text>(&app, counter).0,
        "",
        "an empty override paints an empty counter (Flutter counterText)"
    );
}

/// MAT-12: without an explicit `cursor_error_color` the caret
/// paints `scheme.error` in the error state (bound to the token)
/// and repaints live in both directions; an explicit colour wins
/// unbound.
#[test]
fn caret_error_color_defaults_to_scheme_error_and_repaints_live() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email").value("a@b").spawn(parent, theme)
    });
    let explicit = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email")
            .value("a@b")
            .error_text("Invalid")
            .cursor_error_color(Color::srgb(0.9, 0.1, 0.1))
            .spawn(parent, theme)
    });
    settle(&mut app);
    let scheme = app.world().get_resource::<Md3Theme>().map_or_else(
        || Md3Theme::default().color_scheme(),
        Md3Theme::color_scheme,
    );

    let caret = find_marked::<Md3TextFieldCaret>(&app, field).expect("caret");
    assert_eq!(
        component::<BackgroundColor>(&app, caret).0,
        scheme.primary,
        "resting caret is the primary role"
    );

    with_field_state(&mut app, field, |state| {
        state.error_text = "Invalid address".to_owned();
    });
    settle(&mut app);
    assert_eq!(
        component::<BackgroundColor>(&app, caret).0,
        scheme.error,
        "error caret defaults to scheme.error (text_field.dart:1199)"
    );
    assert_eq!(
        component::<ThemeBackgroundColor>(&app, caret).0,
        SemanticToken::Error,
        "the error caret binds the error token"
    );

    with_field_state(&mut app, field, |state| {
        state.error_text.clear();
        state.error_decoration = false;
    });
    settle(&mut app);
    assert_eq!(
        component::<BackgroundColor>(&app, caret).0,
        scheme.primary,
        "leaving the error state repaints the primary caret"
    );

    let explicit_caret = find_marked::<Md3TextFieldCaret>(&app, explicit).expect("explicit caret");
    assert_eq!(
        component::<BackgroundColor>(&app, explicit_caret).0,
        Color::srgb(0.9, 0.1, 0.1),
        "an explicit cursorErrorColor wins in the error state"
    );
    assert!(
        app.world()
            .entity(explicit_caret)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "an explicit caret colour stays unbound"
    );
}
