//! WP-11 form-row composition tests (C46/C59), split from
//! `text_fields` for the 1,000-line limit.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::ui::Val;

use bevy_ui_cupertino::components::text_inputs::{
    CupertinoTextFieldState, CupertinoTextFormFieldErrorText, CupertinoTextFormFieldLink,
    CupertinoTextFormFieldRow, CupertinoTextFormFieldRowState, CupertinoTextFormFieldSaved,
    CupertinoValidatorId,
};
use bevy_ui_cupertino::foundation::{AutovalidateMode, FormFieldState};

use super::common::{
    component_of, node as node_of, single, spawn_widget, text_inputs_test_app,
    theme as current_theme,
};
use super::{keyboard, type_text, write_key};

#[test]
fn text_form_field_row_composes_on_form_row_geometry() {
    // WP-11/C46: the row root *is* a `CupertinoFormRow` root — same
    // 20/6/6/6 directional padding, no invented 44 dp head row —
    // and its error line uses the form-row error style (theme text
    // size at w500, `cupertino/form_row.dart:137-148`), not 13 pt.
    use bevy::text::{FontSize, FontWeight, TextFont};
    use bevy_ui_cupertino::components::containment::{
        CupertinoFormRowRoot, FORM_ROW_ERROR_FONT_WEIGHT,
    };

    let mut app = text_inputs_test_app();
    let row = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextFormFieldRow::new("Nickname")
            .placeholder("Nickname")
            .validator(CupertinoValidatorId::Required)
            .spawn(commands, parent, theme)
    });
    app.update();
    assert!(
        app.world().get::<CupertinoFormRowRoot>(row).is_some(),
        "row root carries the form-row marker"
    );
    let node = node_of(&app, row);
    assert_eq!(node.padding.left, Val::Px(20.0));
    assert_eq!(node.padding.right, Val::Px(6.0));
    assert_eq!(node.padding.top, Val::Px(6.0));
    assert_eq!(node.padding.bottom, Val::Px(6.0));
    assert_ne!(
        node.min_height,
        Val::Px(44.0),
        "no invented 44 dp head floor"
    );

    // Drive an error, then check its form-row styling.
    let field = single::<CupertinoTextFormFieldLink>(&mut app);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    write_key(&mut app, keyboard(KeyCode::Enter, Key::Enter));
    app.update();
    app.update();
    let error_text = single::<CupertinoTextFormFieldErrorText>(&mut app);
    let font = app.world().get::<TextFont>(error_text).unwrap();
    assert_eq!(font.weight, FontWeight(FORM_ROW_ERROR_FONT_WEIGHT));
    assert_eq!(
        font.font_size,
        FontSize::Px(current_theme(&app).text_theme.text.font_size),
        "error inherits the (scaled) theme text size"
    );
}

#[test]
fn text_form_field_row_validator_closure_fires_on_every_edit() {
    // WP-11/C59: a capturing validator closure (Flutter's
    // `validator`) runs on every synced edit under
    // `AutovalidateMode::Always` — not once at spawn.
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let mut app = text_inputs_test_app();
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let row = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextFormFieldRow::new("Code")
            .validator_fn(move |value: &str| {
                counter.fetch_add(1, Ordering::SeqCst);
                if value.len() >= 3 {
                    None
                } else {
                    Some("Too short".to_owned())
                }
            })
            .autovalidate_mode(AutovalidateMode::Always)
            .spawn(commands, parent, theme)
    });
    let field = single::<CupertinoTextFormFieldLink>(&mut app);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);

    type_text(&mut app, "ab");
    app.update();
    let after_first = calls.load(Ordering::SeqCst);
    assert!(after_first >= 1, "closure fired on first edit pass");
    assert_eq!(
        component_of::<CupertinoTextFormFieldRowState>(&app, row)
            .error
            .as_deref(),
        Some("Too short")
    );

    type_text(&mut app, "c");
    app.update();
    assert!(
        calls.load(Ordering::SeqCst) > after_first,
        "closure fired again on the second edit"
    );
    assert_eq!(
        component_of::<CupertinoTextFormFieldRowState>(&app, row).error,
        None,
        "three characters satisfy the closure"
    );
}

#[test]
fn text_form_field_row_sync_is_bidirectional_on_reset() {
    // WP-11/C59: a host reset of the row's `FormFieldState` flows
    // back into the field instead of being overwritten by the next
    // sync pass.
    let mut app = text_inputs_test_app();
    let row = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextFormFieldRow::new("Nickname")
            .value("initial")
            .spawn(commands, parent, theme)
    });
    let field = single::<CupertinoTextFormFieldLink>(&mut app);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);

    type_text(&mut app, "-edited");
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, field).value,
        "initial-edited"
    );

    // Host-side reset to the authored initial value.
    app.world_mut()
        .get_mut::<FormFieldState>(row)
        .unwrap()
        .reset_to_initial();
    app.update();
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, field).value,
        "initial",
        "form-side reset pushed into the field state"
    );
    assert_eq!(
        app.world().get::<FormFieldState>(row).unwrap().value,
        "initial"
    );
}

#[test]
fn text_form_field_row_submit_emits_saved_event() {
    // WP-11/C59: submit saves — `CupertinoTextFormFieldSaved`
    // carries the row entity and the value at submit time
    // (Flutter `onSaved`, `text_form_field_row.dart:142`).
    use bevy::ecs::observer::On;
    use std::sync::{Arc, Mutex};

    let mut app = text_inputs_test_app();
    let row = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextFormFieldRow::new("Nickname")
            .value("Ada")
            .spawn(commands, parent, theme)
    });
    let saved: Arc<Mutex<Vec<CupertinoTextFormFieldSaved>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&saved);
    app.world_mut()
        .entity_mut(row)
        .observe(move |event: On<CupertinoTextFormFieldSaved>| {
            sink.lock().unwrap().push((*event).clone());
        });
    let field = single::<CupertinoTextFormFieldLink>(&mut app);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);

    write_key(&mut app, keyboard(KeyCode::Enter, Key::Enter));
    app.update();

    let saved = saved.lock().unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].entity, row);
    assert_eq!(saved[0].value, "Ada");
}

/// WP-26-3/TXT-09: a form row's runtime validation publishes
/// `invalid` on the field node (and clears it again), and the new
/// error is announced assertively on the field entity (Flutter
/// `form.dart:405-431,844,874`).
#[test]
fn form_row_validation_publishes_invalid_and_announces() {
    use accesskit::Invalid;
    use bevy_ui_foundation::{AnnounceOverride, MediaQueryData, SemanticsProperties};

    let mut app = text_inputs_test_app();
    app.insert_resource(MediaQueryData::default().with_supports_announce(true));
    let row = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextFormFieldRow::new("Email")
            .placeholder("Email")
            .validator(CupertinoValidatorId::Required)
            .autovalidate_mode(AutovalidateMode::Always)
            .spawn(commands, parent, theme)
    });
    let field = single::<CupertinoTextFormFieldLink>(&mut app);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    app.update();
    app.update();
    app.update();

    assert_eq!(
        component_of::<CupertinoTextFormFieldRowState>(&app, row)
            .error
            .as_deref(),
        Some("Required")
    );
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, field)
            .error
            .as_deref(),
        Some("Required"),
        "the row error is carried by the field state"
    );
    let properties = app
        .world()
        .entity(field)
        .get::<SemanticsProperties>()
        .expect("field semantics properties");
    assert_eq!(
        properties.invalid,
        Some(Invalid::True),
        "runtime validation publishes invalid"
    );
    let announcement = app
        .world()
        .entity(field)
        .get::<AnnounceOverride>()
        .expect("validation error announces");
    assert_eq!(announcement.message, "Required");

    // Fixing the value clears the error and the published invalid.
    type_text(&mut app, "a");
    app.update();
    app.update();
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, field).error,
        None
    );
    let properties = app
        .world()
        .entity(field)
        .get::<SemanticsProperties>()
        .expect("field semantics properties");
    assert_eq!(properties.invalid, None, "cleared error clears invalid");
}

/// WP-28-1/TXT-09: form-row validation announcements are gated by
/// `MediaQueryData.supports_announce` and only the first changed
/// error of a sync pass is announced (Flutter `form.dart:395-431`).
#[test]
fn form_row_announcements_gate_and_keep_only_the_first_error() {
    use bevy_ui_foundation::{AnnounceOverride, MediaQueryData};

    let mut app = text_inputs_test_app();
    let gated_row = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextFormFieldRow::new("Gated")
            .placeholder("Gated")
            .validator(CupertinoValidatorId::Required)
            .autovalidate_mode(AutovalidateMode::Always)
            .spawn(commands, parent, theme)
    });
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        component_of::<CupertinoTextFormFieldRowState>(&app, gated_row)
            .error
            .as_deref(),
        Some("Required")
    );
    let mut query = app
        .world_mut()
        .query::<(Entity, &CupertinoTextFormFieldLink)>();
    let gated_field = query
        .iter(app.world())
        .find(|(_, link)| link.row == gated_row)
        .map(|(entity, _)| entity)
        .expect("gated row field");
    assert!(
        app.world().get::<AnnounceOverride>(gated_field).is_none(),
        "supports_announce=false gates the row announcement"
    );

    app.insert_resource(MediaQueryData::default().with_supports_announce(true));
    let mutate = |label: &'static str| {
        move |commands: &mut bevy::ecs::system::Commands,
              parent: Entity,
              theme: &bevy_ui_cupertino::foundations::theme::CupertinoThemeData| {
            CupertinoTextFormFieldRow::new(label)
                .placeholder(label)
                .validator(CupertinoValidatorId::Required)
                .autovalidate_mode(AutovalidateMode::Always)
                .spawn(commands, parent, theme)
        }
    };
    let first_row = spawn_widget(&mut app, mutate("First"));
    let second_row = spawn_widget(&mut app, mutate("Second"));
    for _ in 0..3 {
        app.update();
    }
    let find_field = |app: &mut App, row: Entity| -> Entity {
        let mut query = app
            .world_mut()
            .query::<(Entity, &CupertinoTextFormFieldLink)>();
        query
            .iter(app.world())
            .find(|(_, link)| link.row == row)
            .map(|(entity, _)| entity)
            .expect("row field")
    };
    let first_field = find_field(&mut app, first_row);
    let second_field = find_field(&mut app, second_row);
    assert_eq!(
        component_of::<CupertinoTextFormFieldRowState>(&app, first_row)
            .error
            .as_deref(),
        Some("Required")
    );
    assert_eq!(
        component_of::<CupertinoTextFormFieldRowState>(&app, second_row)
            .error
            .as_deref(),
        Some("Required")
    );
    // WP-29-1/TXT-09 rest: the first error is selected over every
    // existing error in form/spawn order — the earlier gated row keeps
    // the announcement slot once the gate opens.
    let announced_gated = app.world().get::<AnnounceOverride>(gated_field).is_some();
    let announced_first = app.world().get::<AnnounceOverride>(first_field).is_some();
    let announced_second = app.world().get::<AnnounceOverride>(second_field).is_some();
    assert!(
        announced_gated && !announced_first && !announced_second,
        "only the first form error is announced (gated {announced_gated}, first {announced_first}, second {announced_second})"
    );
    assert_eq!(
        app.world()
            .get::<AnnounceOverride>(gated_field)
            .expect("announcement")
            .message,
        "Required"
    );
}
