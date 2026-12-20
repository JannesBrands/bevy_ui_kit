//! Found-text WP-7/T13+T22 acceptance tests over a real shaped
//! layout (real `UiPlugin`, Roboto fixture font): visual
//! Up/Down/Page/Home navigation through the foundation metrics,
//! the Ctrl+Shift paragraph chord, logical-key numpad navigation,
//! and Super inertness on the Windows/Linux profile. Flutter
//! references: `default_text_editing_shortcuts.dart:199-291`
//! (adjacent line/page), `:348-357` (Home `continuesAtWrap`),
//! `:260-265` (Ctrl+Shift paragraph), `:386-544` (Linux numpad),
//! `:756-766` (Meta+arrow no-ops).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::text::{ComputedTextBlock, TextFont};
use bevy::ui::{Node, Val};
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoTextField, CupertinoTextFieldScrollBinding, CupertinoTextFieldState,
    CupertinoTextFieldValueText, CupertinoTextInputsPlugin,
};
use bevy_ui_cupertino::foundations::CupertinoTextDirection;
use bevy_ui_foundation::{ScrollViewState, TextAffinity, TextLayoutMetrics};

use super::common::test_app_with_ui;
use super::{keyboard, write_key};

/// Real-layout app plus the text-inputs plugin (the shared harness
/// registers foundations/selection only).
fn ui_app() -> App {
    let mut app = test_app_with_ui();
    app.add_plugins(CupertinoTextInputsPlugin);
    app
}

const LONG_VALUE: &str = "alpha beta gamma delta epsilon zeta eta theta";

/// Queues one keyboard message with an explicit press state (the
/// Cupertino dispatch tracks modifiers from the message stream).
fn write_state(app: &mut App, key_code: KeyCode, logical_key: Key, state: ButtonState) {
    write_key(
        app,
        KeyboardInput {
            key_code,
            logical_key,
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        },
    );
}

/// Queues a Ctrl+Shift+`key` chord in one frame.
fn write_ctrl_shift(app: &mut App, key_code: KeyCode, logical_key: Key) {
    write_state(
        app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Pressed,
    );
    write_state(app, KeyCode::ShiftLeft, Key::Shift, ButtonState::Pressed);
    write_state(app, key_code, logical_key, ButtonState::Pressed);
    write_state(app, KeyCode::ShiftLeft, Key::Shift, ButtonState::Released);
    write_state(
        app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Released,
    );
}

/// Queues a Super+`key` chord in one frame.
fn write_super(app: &mut App, key_code: KeyCode, logical_key: Key) {
    write_state(app, KeyCode::SuperLeft, Key::Meta, ButtonState::Pressed);
    write_state(app, key_code, logical_key, ButtonState::Pressed);
    write_state(app, KeyCode::SuperLeft, Key::Meta, ButtonState::Released);
}

fn press(app: &mut App, key_code: KeyCode, logical_key: Key) {
    write_key(app, keyboard(key_code, logical_key));
    app.update();
}

/// Spawns a long multiline field under a 200px parent with a real
/// font and settles the layout so the value block is shaped.
fn shaped_field(app: &mut App, value: &str) -> Entity {
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    let theme = app
        .world()
        .resource::<bevy_ui_cupertino::foundations::theme::CupertinoThemeData>()
        .clone();
    let field = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(200.0),
                ..Node::default()
            })
            .id();
        CupertinoTextField::new()
            .value(value)
            .max_lines(Some(4))
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let value_entity = {
        let mut query = app
            .world_mut()
            .query_filtered::<Entity, bevy::ecs::query::With<CupertinoTextFieldValueText>>();
        query.iter(app.world()).next().expect("value text entity")
    };
    let mut text_font = app
        .world()
        .get::<TextFont>(value_entity)
        .expect("value font")
        .clone();
    text_font.font = bevy::text::FontSource::Handle(font);
    app.world_mut().entity_mut(value_entity).insert(text_font);
    for _ in 0..4 {
        app.update();
    }
    field
}

fn metrics_of(app: &mut App, field: Entity) -> TextLayoutMetrics {
    let value_entity = {
        let mut query = app.world_mut().query_filtered::<
            (Entity, &CupertinoTextFieldValueText),
            bevy::ecs::query::With<CupertinoTextFieldValueText>,
        >();
        query
            .iter(app.world())
            .find(|(_, marker)| marker.owner == field)
            .map(|(entity, _)| entity)
            .expect("value text entity")
    };
    let world = app.world();
    let block = world
        .entity(value_entity)
        .get::<ComputedTextBlock>()
        .expect("shaped value block");
    let display = world
        .get::<CupertinoTextFieldState>(field)
        .expect("field state")
        .display_text();
    TextLayoutMetrics::from_computed_text_block(block, &display).expect("value metrics")
}

fn cursor_of(app: &App, field: Entity) -> usize {
    app.world()
        .get::<CupertinoTextFieldState>(field)
        .expect("field state")
        .cursor
}

fn set_cursor(app: &mut App, field: Entity, grapheme: usize) {
    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(field)
        .expect("field state")
        .set_cursor(grapheme);
}

#[test]
fn arrow_down_up_page_and_home_move_visually() {
    let mut app = ui_app();
    let field = shaped_field(&mut app, LONG_VALUE);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    app.update();
    let metrics = metrics_of(&mut app, field);
    assert!(metrics.line_count() >= 2, "wrapped into several lines");

    set_cursor(&mut app, field, 2);
    press(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    let expected = metrics.grapheme_below(2, TextAffinity::Downstream);
    assert_eq!(cursor_of(&app, field), expected.0);
    assert_eq!(
        metrics.line_at_grapheme(cursor_of(&app, field), TextAffinity::Downstream),
        1,
        "ArrowDown lands on the next visual line"
    );

    press(&mut app, KeyCode::ArrowUp, Key::ArrowUp);
    assert_eq!(
        metrics.line_at_grapheme(cursor_of(&app, field), TextAffinity::Downstream),
        0,
        "ArrowUp returns to the first visual line"
    );

    // PageDown advances by the visible page (height 3 lines here).
    let line_height = metrics.lines()[0].height;
    let rows = metrics.page_rows(3.0 * line_height);
    set_cursor(&mut app, field, 2);
    press(&mut app, KeyCode::PageDown, Key::PageDown);
    let expected_page = metrics.grapheme_page_below(2, TextAffinity::Downstream, rows);
    assert_eq!(cursor_of(&app, field), expected_page.0);

    // Home at a soft-wrap start continues to the previous line.
    let line1_start = metrics.lines()[1].grapheme_start;
    set_cursor(&mut app, field, line1_start);
    press(&mut app, KeyCode::Home, Key::Home);
    assert_eq!(
        cursor_of(&app, field),
        0,
        "Home at a soft-wrap start continues to line 0"
    );
}

/// Queues an Alt+`key` chord in one frame.
fn write_alt(app: &mut App, key_code: KeyCode, logical_key: Key) {
    write_state(app, KeyCode::AltLeft, Key::Alt, ButtonState::Pressed);
    write_state(app, key_code, logical_key, ButtonState::Pressed);
    write_state(app, KeyCode::AltLeft, Key::Alt, ButtonState::Released);
}

#[test]
fn alt_arrows_and_line_delete_use_visual_line_boundaries() {
    // WP-24-1/TXT-03+05: on the Windows/Linux profile Alt is the
    // line modifier — Alt+Left/Right move to the visual `LineBoundary`
    // (`default_text_editing_shortcuts.dart:228-240`) and
    // Alt+Backspace deletes to it, not to document/paragraph edges.
    let mut app = ui_app();
    let field = shaped_field(&mut app, LONG_VALUE);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    app.update();
    let metrics = metrics_of(&mut app, field);
    assert!(metrics.line_count() >= 2, "wrapped into several lines");
    let line1_start = metrics.lines()[1].grapheme_start;
    let line1_end = metrics.lines()[1].grapheme_end;

    set_cursor(&mut app, field, line1_start + 2);
    write_alt(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    app.update();
    assert_eq!(
        cursor_of(&app, field),
        line1_start,
        "Alt+Left stops at the visual line start"
    );

    write_alt(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    app.update();
    assert_eq!(
        cursor_of(&app, field),
        line1_end,
        "Alt+Right stops at the visual line end"
    );

    set_cursor(&mut app, field, line1_start + 2);
    write_alt(&mut app, KeyCode::Backspace, Key::Backspace);
    app.update();
    let value = app
        .world()
        .get::<CupertinoTextFieldState>(field)
        .expect("field state")
        .value
        .clone();
    let expected: String = LONG_VALUE[..line1_start].to_owned() + &LONG_VALUE[line1_start + 2..];
    assert_eq!(
        value, expected,
        "Alt+Backspace deletes to the visual line start only"
    );
}

#[test]
fn numpad_super_and_paragraph_chords_follow_platform_map() {
    let mut app = ui_app();
    let field = shaped_field(&mut app, LONG_VALUE);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    app.update();
    let metrics = metrics_of(&mut app, field);

    // Numpad2 with an ArrowDown logical key (NumLock off) moves down.
    set_cursor(&mut app, field, 2);
    press(&mut app, KeyCode::Numpad2, Key::ArrowDown);
    assert_eq!(
        metrics.line_at_grapheme(cursor_of(&app, field), TextAffinity::Downstream),
        1,
        "NumpadDown (logical ArrowDown) moves to line 1"
    );

    // Super+ArrowDown is inert on the Windows/Linux profile (T22).
    set_cursor(&mut app, field, 2);
    write_super(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    app.update();
    assert_eq!(
        cursor_of(&app, field),
        2,
        "Super+ArrowDown must not move the caret on Windows/Linux"
    );
}

#[test]
fn ctrl_shift_down_moves_to_next_paragraph_boundary() {
    // T22: Ctrl+Shift+Down is the paragraph chord (common map,
    // `default_text_editing_shortcuts.dart:260-265`).
    let mut app = ui_app();
    let field = shaped_field(&mut app, "alpha beta\ngamma delta\nepsilon");
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    app.update();
    set_cursor(&mut app, field, 2);
    set_cursor(&mut app, field, 2);
    write_ctrl_shift(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    app.update();
    assert_eq!(
        cursor_of(&app, field),
        "alpha beta\n".len(),
        "Ctrl+Shift+Down lands at the next paragraph start"
    );
}

/// Queues a plain-Ctrl+`key` chord in one frame.
fn write_ctrl(app: &mut App, key_code: KeyCode, logical_key: Key) {
    write_state(
        app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Pressed,
    );
    write_state(app, key_code, logical_key, ButtonState::Pressed);
    write_state(
        app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Released,
    );
}

#[test]
fn macos_profile_chords_ride_visual_line_boundaries() {
    // WP-25-6/TXT-04 (shaped): macOS Cmd+Left/Right ride the visual
    // `LineBoundary`, Alt+Up is the line-break chord, plain
    // Home/PageUp only scroll, and Ctrl+N/P are adjacent-line moves
    // (`default_text_editing_shortcuts.dart:649-666,684-702,742-750`).
    let mut app = ui_app();
    app.world_mut()
        .insert_resource(bevy_ui_foundation::TextEditShortcutProfile::MacOs);
    let field = shaped_field(&mut app, LONG_VALUE);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    app.update();
    let metrics = metrics_of(&mut app, field);
    assert!(metrics.line_count() >= 2, "wrapped into several lines");
    let line1_start = metrics.lines()[1].grapheme_start;
    let mid_line1 = line1_start + 2;

    // Cmd+Left from mid line 1 lands on line 1's visual start (the
    // paragraph fallback would land on 0).
    set_cursor(&mut app, field, mid_line1);
    write_super(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    app.update();
    assert_eq!(
        cursor_of(&app, field),
        line1_start,
        "Cmd+Left lands on the visual line start"
    );

    // Alt+Up from mid line 1 lands on line 1's line-break start too
    // (the adjacent-line move would land on line 0).
    set_cursor(&mut app, field, mid_line1);
    write_alt(&mut app, KeyCode::ArrowUp, Key::ArrowUp);
    app.update();
    assert_eq!(
        cursor_of(&app, field),
        line1_start,
        "Alt+Up on macOS lands on the current line-break start"
    );

    // Plain Home and PageDown only scroll on macOS: caret stays.
    set_cursor(&mut app, field, mid_line1);
    press(&mut app, KeyCode::Home, Key::Home);
    assert_eq!(cursor_of(&app, field), mid_line1, "Home scrolls only");
    press(&mut app, KeyCode::PageDown, Key::PageDown);
    assert_eq!(cursor_of(&app, field), mid_line1, "PageDown scrolls only");

    // Ctrl+N moves to the adjacent line below, Ctrl+P back up.
    set_cursor(&mut app, field, 2);
    write_ctrl(&mut app, KeyCode::KeyN, Key::Character("n".into()));
    app.update();
    let below = metrics.grapheme_below(2, TextAffinity::Downstream);
    assert_eq!(cursor_of(&app, field), below.0, "Ctrl+N moves down a line");
    write_ctrl(&mut app, KeyCode::KeyP, Key::Character("p".into()));
    app.update();
    let above = metrics.grapheme_above(below.0, TextAffinity::Downstream);
    assert_eq!(cursor_of(&app, field), above.0, "Ctrl+P moves up a line");
}

/// Queues a Super+Shift+`key` chord in one frame.
fn write_super_shift(app: &mut App, key_code: KeyCode, logical_key: Key) {
    write_state(app, KeyCode::SuperLeft, Key::Meta, ButtonState::Pressed);
    write_state(app, KeyCode::ShiftLeft, Key::Shift, ButtonState::Pressed);
    write_state(app, key_code, logical_key, ButtonState::Pressed);
    write_state(app, KeyCode::ShiftLeft, Key::Shift, ButtonState::Released);
    write_state(app, KeyCode::SuperLeft, Key::Meta, ButtonState::Released);
}

/// Queues an Alt+Shift+`key` chord in one frame.
fn write_alt_shift(app: &mut App, key_code: KeyCode, logical_key: Key) {
    write_state(app, KeyCode::AltLeft, Key::Alt, ButtonState::Pressed);
    write_state(app, KeyCode::ShiftLeft, Key::Shift, ButtonState::Pressed);
    write_state(app, key_code, logical_key, ButtonState::Pressed);
    write_state(app, KeyCode::ShiftLeft, Key::Shift, ButtonState::Released);
    write_state(app, KeyCode::AltLeft, Key::Alt, ButtonState::Released);
}

/// Spawns a long multiline field under a 200px parent with a real
/// font and a capped vertical viewport, settled so the value block is
/// shaped.
fn shaped_multiline_scroll_field(app: &mut App, value: &str, max_lines: usize) -> Entity {
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    let theme = app
        .world()
        .resource::<bevy_ui_cupertino::foundations::theme::CupertinoThemeData>()
        .clone();
    let field = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(200.0),
                ..Node::default()
            })
            .id();
        CupertinoTextField::new()
            .value(value)
            .max_lines(Some(max_lines))
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let value_entity = {
        let mut query = app
            .world_mut()
            .query_filtered::<Entity, bevy::ecs::query::With<CupertinoTextFieldValueText>>();
        query.iter(app.world()).next().expect("value text entity")
    };
    let mut text_font = app
        .world()
        .get::<TextFont>(value_entity)
        .expect("value font")
        .clone();
    text_font.font = bevy::text::FontSource::Handle(font);
    app.world_mut().entity_mut(value_entity).insert(text_font);
    for _ in 0..5 {
        app.update();
    }
    field
}

/// Spawns a long single-line field under a 200px parent with a real
/// font (the scroll-view counterpart of [`shaped_field`]).
fn shaped_single_line_field(app: &mut App, value: &str) -> Entity {
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    let theme = app
        .world()
        .resource::<bevy_ui_cupertino::foundations::theme::CupertinoThemeData>()
        .clone();
    let field = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(200.0),
                ..Node::default()
            })
            .id();
        CupertinoTextField::new()
            .value(value)
            .max_lines(Some(1))
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let value_entity = {
        let mut query = app
            .world_mut()
            .query_filtered::<Entity, bevy::ecs::query::With<CupertinoTextFieldValueText>>();
        query.iter(app.world()).next().expect("value text entity")
    };
    let mut text_font = app
        .world()
        .get::<TextFont>(value_entity)
        .expect("value font")
        .clone();
    text_font.font = bevy::text::FontSource::Handle(font);
    app.world_mut().entity_mut(value_entity).insert(text_font);
    for _ in 0..4 {
        app.update();
    }
    field
}

/// `(offset_x, viewport_x, content_x)` of the field's bound
/// single-line scroll view.
fn scroll_geometry(app: &App, field: Entity) -> (f32, f32, f32) {
    let binding = app
        .world()
        .get::<CupertinoTextFieldScrollBinding>(field)
        .expect("scroll binding");
    let state = app
        .world()
        .get::<ScrollViewState>(binding.scroll_view)
        .expect("scroll state");
    (
        state.offset.x,
        state.viewport_extent.x,
        state.content_extent.x,
    )
}

/// `(offset_y, viewport_y, content_y)` of the field's bound vertical
/// multiline scroll view.
fn scroll_geometry_y(app: &App, field: Entity) -> (f32, f32, f32) {
    let binding = app
        .world()
        .get::<CupertinoTextFieldScrollBinding>(field)
        .expect("scroll binding");
    let state = app
        .world()
        .get::<ScrollViewState>(binding.scroll_view)
        .expect("scroll state");
    (
        state.offset.y,
        state.viewport_extent.y,
        state.content_extent.y,
    )
}

#[test]
fn macos_home_end_page_scroll_the_field_viewport_and_keep_the_caret() {
    // WP-27-1/TXT-04 rest: macOS Home/End/Page scroll the field
    // viewport (`editable_text.dart:5651-5687`) without moving the
    // caret; the reveal stands down until the caret next moves.
    let mut app = ui_app();
    app.world_mut()
        .insert_resource(bevy_ui_foundation::TextEditShortcutProfile::MacOs);
    let field = shaped_single_line_field(&mut app, LONG_VALUE);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    app.update();
    set_cursor(&mut app, field, 30);
    app.update();
    app.update();
    let (_, viewport, content) = scroll_geometry(&app, field);
    let max_offset = content - viewport;
    assert!(
        max_offset > viewport,
        "fixture overflows by more than a page"
    );

    press(&mut app, KeyCode::Home, Key::Home);
    app.update();
    app.update();
    let (offset, _, _) = scroll_geometry(&app, field);
    assert_eq!(cursor_of(&app, field), 30, "Home keeps the caret");
    assert!(offset.abs() < 0.75, "Home scrolls to 0, got {offset}");

    press(&mut app, KeyCode::End, Key::End);
    app.update();
    app.update();
    let (offset, _, _) = scroll_geometry(&app, field);
    assert_eq!(cursor_of(&app, field), 30, "End keeps the caret");
    assert!(
        (offset - max_offset).abs() < 0.75,
        "End scrolls to the maximum, got {offset} vs {max_offset}"
    );

    press(&mut app, KeyCode::PageUp, Key::PageUp);
    app.update();
    app.update();
    let (offset, _, _) = scroll_geometry(&app, field);
    assert_eq!(cursor_of(&app, field), 30, "PageUp keeps the caret");
    assert!(
        (offset - (max_offset - viewport)).abs() < 0.75,
        "PageUp scrolls back one page, got {offset}"
    );
}

#[test]
fn macos_home_end_page_scroll_the_multiline_field_viewport() {
    // WP-28-1/TXT-04 rest: multiline fields carry a vertical internal
    // viewport capped to `max_lines`; macOS Home/End/Page scroll it
    // without moving the caret (`editable_text.dart:5651-5687`).
    let mut app = ui_app();
    app.world_mut()
        .insert_resource(bevy_ui_foundation::TextEditShortcutProfile::MacOs);
    let value = LONG_VALUE.repeat(6);
    let field = shaped_multiline_scroll_field(&mut app, &value, 4);
    let binding = app
        .world()
        .get::<CupertinoTextFieldScrollBinding>(field)
        .expect("multiline field carries a scroll binding");
    let state = app
        .world()
        .get::<ScrollViewState>(binding.scroll_view)
        .expect("scroll state");
    assert_eq!(state.axis, bevy_ui_foundation::ScrollAxis::Vertical);
    let node = app
        .world()
        .get::<Node>(binding.scroll_view)
        .expect("scroll node");
    assert!(node.max_height != Val::Auto, "viewport caps to max_lines");

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    app.update();
    set_cursor(&mut app, field, 30);
    app.update();
    app.update();
    let (_, viewport, content) = scroll_geometry_y(&app, field);
    let max_offset = content - viewport;
    assert!(
        max_offset > viewport,
        "fixture overflows vertically by more than a page ({content} > {viewport})"
    );

    press(&mut app, KeyCode::Home, Key::Home);
    app.update();
    app.update();
    let (offset, _, _) = scroll_geometry_y(&app, field);
    assert_eq!(cursor_of(&app, field), 30, "Home keeps the caret");
    assert!(offset.abs() < 0.75, "Home scrolls to 0, got {offset}");

    press(&mut app, KeyCode::End, Key::End);
    app.update();
    app.update();
    let (offset, _, _) = scroll_geometry_y(&app, field);
    assert_eq!(cursor_of(&app, field), 30, "End keeps the caret");
    assert!(
        (offset - max_offset).abs() < 0.75,
        "End scrolls to the vertical maximum, got {offset} vs {max_offset}"
    );

    press(&mut app, KeyCode::PageUp, Key::PageUp);
    app.update();
    app.update();
    let (offset, _, _) = scroll_geometry_y(&app, field);
    assert_eq!(cursor_of(&app, field), 30, "PageUp keeps the caret");
    assert!(
        (offset - (max_offset - viewport)).abs() < 0.75,
        "PageUp scrolls back one viewport, got {offset}"
    );

    press(&mut app, KeyCode::PageDown, Key::PageDown);
    app.update();
    app.update();
    let (offset, _, _) = scroll_geometry_y(&app, field);
    assert!(
        (offset - max_offset).abs() < 0.75,
        "PageDown scrolls forward one page (clamped), got {offset}"
    );
}

#[test]
fn macos_shift_cmd_expands_and_shift_alt_collapses_at_reversal() {
    // WP-27-1/TXT-04 rest: Shift+Cmd expands (never shrinks),
    // Shift+Alt collapses at the anchor on reversal.
    let mut app = ui_app();
    app.world_mut()
        .insert_resource(bevy_ui_foundation::TextEditShortcutProfile::MacOs);
    let field = shaped_field(&mut app, LONG_VALUE);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    app.update();
    let metrics = metrics_of(&mut app, field);
    let line1_start = metrics.lines()[1].grapheme_start;
    let line1_end = metrics.lines()[1].grapheme_end;
    assert!(line1_end > line1_start + 6, "line 1 is wide enough");

    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(field)
        .expect("field state")
        .set_selection(line1_start + 3, line1_end - 3);
    write_super_shift(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    app.update();
    assert_eq!(
        app.world()
            .get::<CupertinoTextFieldState>(field)
            .expect("field state")
            .selection_range(),
        Some((line1_start, line1_end - 3)),
        "Cmd+Shift+Left expands to the line start"
    );

    write_super_shift(&mut app, KeyCode::ArrowUp, Key::ArrowUp);
    app.update();
    let state = app
        .world()
        .get::<CupertinoTextFieldState>(field)
        .expect("field state");
    assert_eq!(state.selection_range(), Some((0, line1_end - 3)));
    assert_eq!(
        state.cursor, 0,
        "Shift+Cmd+Up expands to the document start"
    );

    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(field)
        .expect("field state")
        .set_selection(8, 6);
    write_alt_shift(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    app.update();
    let state = app
        .world()
        .get::<CupertinoTextFieldState>(field)
        .expect("field state");
    assert_eq!(state.selection_range(), None, "reversal collapses");
    assert_eq!(state.cursor, 8, "the caret rests on the anchor");
}

#[test]
fn rtl_arrows_are_logical_unless_the_host_opts_into_the_visual_swap() {
    // WP-27-1/TXT-06: ArrowLeft is the logical backward move even
    // in RTL; only the explicit host flag swaps it.
    let mut app = ui_app();
    app.world_mut()
        .resource_mut::<bevy_ui_cupertino::foundations::theme::CupertinoThemeData>()
        .direction = CupertinoTextDirection::Rtl;
    let field = shaped_field(&mut app, LONG_VALUE);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    app.update();

    set_cursor(&mut app, field, 5);
    press(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(
        cursor_of(&app, field),
        4,
        "RTL ArrowLeft moves logically backward"
    );
    press(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    assert_eq!(
        cursor_of(&app, field),
        5,
        "RTL ArrowRight moves logically forward"
    );

    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(field)
        .expect("field state")
        .visual_arrow_swap = true;
    press(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(
        cursor_of(&app, field),
        6,
        "visual swap: RTL ArrowLeft moves logically forward"
    );
}

#[test]
fn keyboard_undo_grouping_splits_after_a_500ms_pause() {
    use std::time::Duration;
    // WP-27-1/TXT-07: the keyboard feeds the timed core with the
    // host clock — a >500 ms pause splits the undo burst.
    let mut app = ui_app();
    let field = shaped_field(&mut app, LONG_VALUE);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    app.update();
    let value_of = |app: &App| {
        app.world()
            .get::<CupertinoTextFieldState>(field)
            .expect("field state")
            .value
            .clone()
    };

    press(&mut app, KeyCode::KeyA, Key::Character("a".into()));
    press(&mut app, KeyCode::KeyB, Key::Character("b".into()));
    assert_eq!(value_of(&app), format!("{LONG_VALUE}ab"));

    app.world_mut()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(700),
        ));
    // Virtual time caps a frame's delta (250 ms), so three
    // advancing frames clear the 500 ms window.
    app.update();
    app.update();
    app.update();
    app.world_mut()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::ZERO,
        ));
    press(&mut app, KeyCode::KeyC, Key::Character("c".into()));
    assert_eq!(value_of(&app), format!("{LONG_VALUE}abc"));

    write_ctrl(&mut app, KeyCode::KeyZ, Key::Character("z".into()));
    app.update();
    assert_eq!(
        value_of(&app),
        format!("{LONG_VALUE}ab"),
        "first undo removes only the post-pause insert"
    );
    write_ctrl(&mut app, KeyCode::KeyZ, Key::Character("z".into()));
    app.update();
    assert_eq!(
        value_of(&app),
        LONG_VALUE,
        "second undo removes the whole in-window burst"
    );
}
