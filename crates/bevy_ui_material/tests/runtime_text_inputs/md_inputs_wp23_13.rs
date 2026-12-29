//! md-inputs WP-23-13 acceptance tests (MAT-04 `minLines`/`expands`
//! height contract, MAT-05 obscured IME preedit masking +
//! latest-character reveal).
//!
//! Flutter references: `material/text_field.dart:513-521`
//! (`maxLines`/`minLines`/`expands` fields),
//! `widgets/editable_text.dart:950-957` (line-contract asserts),
//! `:111,115` (500 ms cursor tick, 3 reveal ticks), `:6109-6116`
//! (briefly revealed latest character in the obscured span).

use super::common::{component, settle, spawn_ui, test_app, test_app_with_raised_clamp, tick};
use super::{descendants, find_marked, focus};

use std::time::Duration;

use bevy::input_focus::FocusCause;
use bevy::prelude::Node;
use bevy::ui::Val;
use bevy::ui::widget::Text;

use bevy_ui_material::components::text_inputs::{Md3TextField, Md3TextFieldValueText};

fn value_text(app: &bevy::app::App, field: bevy::ecs::entity::Entity) -> String {
    let entity = find_marked::<Md3TextFieldValueText>(app, field).expect("value text");
    app.world()
        .get::<Text>(entity)
        .expect("value text entity")
        .0
        .clone()
}

fn descendant_min_height(
    app: &bevy::app::App,
    field: bevy::ecs::entity::Entity,
    expected: Val,
) -> bool {
    descendants(app, field)
        .into_iter()
        .any(|entity| component::<Node>(app, entity).min_height == expected)
}

/// MAT-04 spawn geometry: `minLines(3)` reserves three 20 dp value
/// lines in the content row, the default reserves one, and
/// `expands(true)` takes the parent height on the shell root
/// (Flutter `minLines` height effect, `editable_text.dart:1306-1352`;
/// `expands` parent-fill, `:1354-1375`).
#[test]
fn spawn_min_lines_reserve_height_and_expands_fills_parent() {
    let mut app = test_app();
    let reserved = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Bio")
            .min_lines(3)
            .max_lines(5)
            .spawn(parent, theme)
    });
    let plain = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").spawn(parent, theme)
    });
    let expanded = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Notes")
            .expands(true)
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert!(
        descendant_min_height(&app, reserved, Val::Px(72.0)),
        "minLines(3) reserves 3 x 24dp (the bodyLarge pitch) in the value row"
    );
    assert!(
        descendant_min_height(&app, plain, Val::Px(24.0)),
        "default reserves one 24dp value line"
    );
    assert_eq!(
        component::<Node>(&app, expanded).height,
        Val::Percent(100.0),
        "expands fills the parent height"
    );
    assert_eq!(component::<Node>(&app, plain).height, Val::Auto);
}

/// MAT-05 reveal through the visual sync: a focused obscured insert
/// echoes the new grapheme in the painted value text, the echo
/// survives two 500 ms cursor ticks, and expires on the third
/// (Flutter `_kObscureShowLatestCharCursorTicks` = 3,
/// `editable_text.dart:115,4932-4940`). The raw value never reaches
/// the painted text beyond the single revealed grapheme, and the
/// native buffer representation stays fully masked.
#[test]
fn obscured_latest_char_reveal_expires_after_three_cursor_ticks() {
    // Raised virtual-clock clamp so each 500 ms tick lands in full.
    let mut app = test_app_with_raised_clamp();
    // WP-28-1: the insert below appends at the caret end so the
    // reveal can arm; the desktop focus select-all would replace.
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Pass")
            .obscure_text(true)
            .value("ab")
            .select_all_on_focus(false)
            .spawn(parent, theme)
    });
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    assert_eq!(value_text(&app, field), "••");

    let changed = app
        .world_mut()
        .get_mut::<bevy_ui_material::components::text_inputs::Md3TextFieldState>(field)
        .expect("state")
        .insert_char(field, 'c');
    assert!(changed.is_some());
    settle(&mut app);
    assert_eq!(
        value_text(&app, field),
        "••c",
        "the just-typed grapheme echoes briefly"
    );

    tick(&mut app, Duration::from_millis(500));
    assert_eq!(value_text(&app, field), "••c", "tick 1 of 3");
    tick(&mut app, Duration::from_millis(500));
    assert_eq!(value_text(&app, field), "••c", "tick 2 of 3");
    tick(&mut app, Duration::from_millis(500));
    assert_eq!(
        value_text(&app, field),
        "•••",
        "tick 3 expires the reveal (editable_text.dart:4937-4939)"
    );
}
