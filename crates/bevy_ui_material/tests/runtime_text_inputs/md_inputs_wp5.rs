//! md-inputs WP-5 acceptance tests (`plans/md-inputs.md` WP-5).

use super::common::{component, field_state, press_logical_key, settle, spawn_ui, test_app};

use super::{find_marked, focus};

use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::{Node, Visibility};
use bevy::ui::Val;

use bevy::ui::widget::Text;
use bevy_ui_foundation::AutovalidateMode;
use bevy_ui_material::components::text_inputs::{
    Md3KeyboardType, Md3TextField, Md3TextFieldCaret, Md3TextFieldSelectionBlock,
    Md3TextFieldState, Md3TextFieldValueText, Md3TextFormField, Md3TextInputAction,
    digits_only_editing,
};

/// Required-field validator for the form-field test.
fn required(value: &str) -> Option<String> {
    if value.is_empty() {
        Some("Required".to_owned())
    } else {
        None
    }
}

/// WP-5/T8: obscured display masks graphemes, value stays raw, and
/// copy/cut are refused.
#[test]
fn obscure_masks_display_and_refuses_copy() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Password")
            .value("secret")
            .obscure_text(true)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let value_child = find_marked::<Md3TextFieldValueText>(&app, field).expect("value text");
    assert_eq!(
        component::<Text>(&app, value_child).0,
        "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}",
        "one bullet per grapheme"
    );
    assert_eq!(field_state(&app, field).value, "secret", "raw value kept");
    let mut state = field_state(&app, field);
    state.select_all();
    assert!(!state.can_copy(), "obscured copy refused");
    assert!(!state.can_cut(), "obscured cut refused");
    assert!(state.can_paste(), "obscured may still paste");
}

/// WP-5/T8+T10: multiline accepts breaks, preedit splices mid-text.
#[test]
fn multiline_and_preedit_splice() {
    let mut app = test_app();
    let multi = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Bio")
            .max_lines(3)
            .keyboard_type(Md3KeyboardType::Multiline)
            .spawn(parent, theme)
    });
    let single = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").spawn(parent, theme)
    });
    settle(&mut app);

    let changed = app
        .world_mut()
        .get_mut::<Md3TextFieldState>(multi)
        .expect("multi state")
        .insert_str(multi, "a\nb");
    assert!(changed.is_some());
    assert_eq!(field_state(&app, multi).value, "a\nb");

    let _changed = app
        .world_mut()
        .get_mut::<Md3TextFieldState>(single)
        .expect("single state")
        .insert_str(single, "a\nb");
    assert_eq!(
        field_state(&app, single).value,
        "ab",
        "single-line strips breaks"
    );

    let mut state = field_state(&app, multi);
    state.set_cursor(1);
    state.set_ime_preedit("X");
    assert_eq!(
        state.display_text(),
        "aX\nb",
        "preedit splices at the caret"
    );
    state.set_selection(0, 1);
    state.set_ime_preedit("X");
    assert_eq!(
        state.display_text(),
        "X\nb",
        "preedit replaces the selection in display"
    );
}

/// WP-5/T9: selection-aware formatter pipeline runs on user edits.
#[test]
fn editing_value_formatter_pipeline() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code")
            .input_editing_formatter(digits_only_editing)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let changed = app
        .world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("state")
        .insert_str(field, "a1b2");
    assert!(changed.is_some());
    assert_eq!(field_state(&app, field).value, "12");
}

/// WP-5/T7: caret X follows the cursor (measurement fallback) and the
/// selection block spans the selection.
#[test]
fn caret_follows_cursor_and_selection_block_spans() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").value("abcd").spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);

    let caret = find_marked::<Md3TextFieldCaret>(&app, field).expect("caret");
    let left_of = |app: &bevy::app::App, entity: bevy::ecs::entity::Entity| match component::<Node>(
        app, entity,
    )
    .left
    {
        Val::Px(px) => px,
        other => panic!("expected px left, got {other:?}"),
    };
    let end_left = left_of(&app, caret);
    assert!(
        end_left > 0.0,
        "caret past zero at text end, got {end_left}"
    );

    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("state")
        .set_cursor(0);
    settle(&mut app);
    assert_eq!(left_of(&app, caret), 0.0, "caret returns to the start");

    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("state")
        .set_selection(0, 5);
    settle(&mut app);
    // Selection is clamped to the 4-grapheme value inside the core, so
    // the block spans four fallback advances (4 * 8 dp at 16 px font).
    let block = find_marked::<Md3TextFieldSelectionBlock>(&app, field).expect("selection block");
    let width = match component::<Node>(&app, block).width {
        Val::Px(px) => px,
        other => panic!("expected px width, got {other:?}"),
    };
    assert_eq!(
        component::<Visibility>(&app, block),
        Visibility::Inherited,
        "selection block visible with a selection"
    );
    assert!(
        (width - 32.0).abs() < 1.0,
        "block spans the selection, got {width}"
    );
}

/// WP-5/T9: form-field validator + autovalidate modes.
#[test]
fn form_field_validator_autovalidate() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextFormField::new("Email")
            .validator(required)
            .autovalidate(AutovalidateMode::Always)
            .spawn(parent, theme)
    });
    settle(&mut app);
    assert_eq!(
        field_state(&app, field).error_text,
        "Required",
        "Always validates the empty initial value"
    );
    let changed = app
        .world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("state")
        .insert_str(field, "a@b.c");
    assert!(changed.is_some());
    settle(&mut app);
    assert_eq!(
        field_state(&app, field).error_text,
        "",
        "valid value clears the error"
    );
}

/// Found-text WP-3/T22: with synthetic layout glyphs the caret left
/// follows the layout boundary for the cursor grapheme.
#[test]
fn caret_follows_layout_glyph_boundary() {
    use bevy::math::Rect;
    use bevy::math::Vec2;
    use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};

    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").value("abcd").spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);

    let value_child = find_marked::<Md3TextFieldValueText>(&app, field).expect("value text");
    let layout = TextLayoutInfo {
        scale_factor: 1.0,
        glyphs: [5.0_f32, 15.0, 25.0, 35.0]
            .into_iter()
            .map(|x| PositionedGlyph {
                position: Vec2::new(x, 10.0),
                atlas_info: GlyphAtlasInfo {
                    texture: bevy::asset::AssetId::default(),
                    rect: Rect::new(0.0, 0.0, 10.0, 20.0),
                    offset: Vec2::ZERO,
                    is_alpha_mask: false,
                },
                section_index: 0,
                line_index: 0,
            })
            .collect(),
        size: Vec2::new(40.0, 20.0),
        ..TextLayoutInfo::default()
    };
    app.world_mut().entity_mut(value_child).insert(layout);
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("state")
        .set_cursor(2);
    settle(&mut app);

    let caret = find_marked::<Md3TextFieldCaret>(&app, field).expect("caret");
    let left = match component::<Node>(&app, caret).left {
        Val::Px(px) => px,
        other => panic!("expected px left, got {other:?}"),
    };
    // Grapheme 2 of 4 over 4 glyphs: ordinal 2, boundary midpoint of
    // glyph centres 15 and 25 = 20.
    assert!(
        (left - 20.0).abs() < 1.0,
        "caret follows the layout boundary, got {left}"
    );
}

/// WP-5/T10: Enter with Next moves focus to the next tab stop.
#[test]
fn enter_next_moves_focus() {
    let mut app = test_app();
    let first = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("First")
            .tab_index(0)
            .text_input_action(Md3TextInputAction::Next)
            .spawn(parent, theme)
    });
    let second = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Second")
            .tab_index(1)
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, first, FocusCause::Navigated);
    settle(&mut app);
    press_logical_key(&mut app, KeyCode::Enter, Key::Enter);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(second),
        "Enter/Next focuses the next tab stop"
    );
}
