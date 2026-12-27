//! Found-text WP-7/T13+T22+T29 acceptance tests over a real shaped
//! layout (real `UiPlugin`, Roboto fixture font): visual
//! Up/Down/Page/Home navigation, the Ctrl+Shift paragraph chord,
//! logical-key numpad navigation, Super inertness on the
//! Windows/Linux profile, and single-line NoWrap + scroll reveal.
//! Flutter references: `default_text_editing_shortcuts.dart:199-291`
//! (adjacent line/page), `:348-357` (Home `continuesAtWrap`),
//! `:256-265` (Ctrl+Shift paragraph), `:386-544` (Linux numpad),
//! `:756-766` (Meta+arrow no-ops); `editable_text.dart:1751-1763`
//! (20px scroll padding reveal).

use super::common::{
    field_state, press_logical_key, settle, spawn_ui, test_app, test_app_with_ui, type_text,
};
use super::{find_marked, focus, press_with_modifiers};

fn marked<M: bevy::ecs::component::Component>(app: &App, field: Entity) -> Entity {
    find_marked::<M>(app, field).expect("marked descendant")
}

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonInput;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::FocusCause;
use bevy::text::{ComputedTextBlock, LineBreak, TextFont};
use bevy::ui::{ComputedNode, Node, ScrollPosition, Val};
use bevy_ui_foundation::{ScrollViewState, TextAffinity, TextLayoutMetrics};

use bevy_ui_material::components::text_inputs::{
    Md3TextField, Md3TextFieldState, Md3TextFieldValueScrollView, Md3TextFieldValueText,
};

const LONG_VALUE: &str = "alpha beta gamma delta epsilon zeta eta theta";

fn press_modifier(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
}

fn release_modifier(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(key);
}

/// Spawns a long multiline field in a `width_px` parent with a real
/// font and settles the layout so the value block is genuinely shaped.
fn shaped_field(app: &mut App, max_lines: usize, value: &str) -> Entity {
    shaped_field_with_width(app, max_lines, value, 200.0)
}

fn shaped_field_with_width(app: &mut App, max_lines: usize, value: &str, width_px: f32) -> Entity {
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    let theme = app.world().resource::<bevy_ui_material::Md3Theme>().clone();
    let field = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(width_px),
                ..Node::default()
            })
            .id();
        let mut spawned = Entity::PLACEHOLDER;
        commands.entity(parent).with_children(|child| {
            spawned = Md3TextField::new("Notes")
                .value(value)
                .max_lines(max_lines)
                .spawn(child, &theme);
        });
        spawned
    };
    app.world_mut().flush();
    // Hosts size the field through their layout (flex/width); the
    // headless root chain would otherwise shrink-wrap it to its
    // content, so pin the field width the parent offers.
    app.world_mut()
        .entity_mut(field)
        .get_mut::<Node>()
        .expect("field node")
        .width = Val::Px(width_px);
    let value_entity = marked::<Md3TextFieldValueText>(app, field);
    let mut text_font = app
        .world()
        .get::<TextFont>(value_entity)
        .expect("value font")
        .clone();
    text_font.font = bevy::text::FontSource::Handle(font);
    app.world_mut().entity_mut(value_entity).insert(text_font);
    settle(app);
    settle(app);
    field
}

fn metrics_of(app: &App, field: Entity) -> (TextLayoutMetrics, usize) {
    let value_entity = marked::<Md3TextFieldValueText>(app, field);
    let world = app.world();
    let block = world
        .entity(value_entity)
        .get::<ComputedTextBlock>()
        .expect("shaped value block");
    let display = field_state(app, field).display_text();
    let metrics =
        TextLayoutMetrics::from_computed_text_block(block, &display).expect("value metrics");
    let line_height = metrics.lines().first().map_or(0.0, |line| line.height);
    let rows = metrics.page_rows(3.0 * line_height);
    (metrics, rows)
}

fn set_cursor_byte(app: &mut App, field: Entity, byte: usize) {
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .set_cursor(byte);
}

#[test]
fn arrow_down_up_and_page_move_between_visual_lines() {
    let mut app = test_app_with_ui();
    // B25 placeholder fix: at 200px the scroll viewport is now the
    // correct 176px (200 - 24px padding) instead of 172px, which
    // wraps LONG_VALUE into fewer lines. Narrowing the fixture by
    // the same 4px restores the previous 172px viewport and the
    // multi-line wrap this test navigates.
    let field = shaped_field_with_width(&mut app, 4, LONG_VALUE, 196.0);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    let (metrics, page_rows) = metrics_of(&app, field);
    assert!(metrics.line_count() >= 3, "wrapped into several lines");

    // Down from grapheme 2 (line 0) lands on line 1 at the same x.
    set_cursor_byte(&mut app, field, 2);
    press_logical_key(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    let expected = metrics.grapheme_below(2, TextAffinity::Downstream);
    let cursor = field_state(&app, field).cursor;
    assert_eq!(
        metrics.line_at_grapheme(cursor, TextAffinity::Downstream),
        1,
        "ArrowDown lands on the next visual line, cursor {cursor}"
    );
    assert_eq!(cursor, expected.0);

    // Up returns to line 0.
    press_logical_key(&mut app, KeyCode::ArrowUp, Key::ArrowUp);
    assert_eq!(
        metrics.line_at_grapheme(field_state(&app, field).cursor, TextAffinity::Downstream),
        0,
        "ArrowUp returns to the first visual line"
    );

    // PageDown jumps a page of visible lines (clamped to the last).
    set_cursor_byte(&mut app, field, 2);
    press_logical_key(&mut app, KeyCode::PageDown, Key::PageDown);
    let expected_page = metrics.grapheme_page_below(2, TextAffinity::Downstream, page_rows);
    assert_eq!(field_state(&app, field).cursor, expected_page.0);
    assert!(
        metrics.line_at_grapheme(field_state(&app, field).cursor, TextAffinity::Downstream) >= 2,
        "PageDown advances by a page"
    );
}

#[test]
fn home_at_soft_wrap_continues_to_previous_line() {
    // T13 + continuesAtWrap: Home at the start of a soft-wrapped
    // line continues to the previous line's start
    // (`editable_text.dart` wordwrap helpers).
    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, 4, LONG_VALUE);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    let (metrics, _rows) = metrics_of(&app, field);
    let line1_start = metrics.lines()[1].grapheme_start;
    set_cursor_byte(&mut app, field, line1_start);
    press_logical_key(&mut app, KeyCode::Home, Key::Home);
    assert_eq!(
        field_state(&app, field).cursor,
        0,
        "Home at a soft-wrap start continues to line 0"
    );
}

#[test]
fn alt_arrows_and_line_deletes_use_visual_line_boundaries() {
    // WP-24-1/TXT-03+05: Alt+Left/Right are
    // `ExtendSelectionToLineBreakIntent` over Flutter's layout-based
    // `LineBoundary` (`default_text_editing_shortcuts.dart:228-240`,
    // `editable_text.dart:5574-5575`), not the document boundary;
    // Alt+Backspace/Delete delete to that visual boundary, not the
    // paragraph boundary.
    let mut app = test_app_with_ui();
    // 196px fixture: restores the pre-fix 172px viewport (see
    // arrow_down_up_and_page_move_between_visual_lines) so line 1
    // stays a middle visual line of LONG_VALUE.
    let field = shaped_field_with_width(&mut app, 4, LONG_VALUE, 196.0);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    let (metrics, _rows) = metrics_of(&app, field);
    let line1_start = metrics.lines()[1].grapheme_start;
    let line1_end = metrics.lines()[1].grapheme_end;
    assert!(line1_start > 0 && line1_end < LONG_VALUE.len());

    // Alt+Left from mid-line-1 lands on line 1's start, not the
    // document start.
    set_cursor_byte(&mut app, field, line1_start + 2);
    press_modifier(&mut app, KeyCode::AltLeft);
    press_logical_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(
        field_state(&app, field).cursor,
        line1_start,
        "Alt+Left stops at the visual line start"
    );
    // A second Alt+Left at the downstream wrap start stays put
    // (the `LineBoundary` leading edge includes the caret), unlike
    // Home's continuesAtWrap pinned above.
    press_logical_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(
        field_state(&app, field).cursor,
        line1_start,
        "Alt+Left at the wrap start is a fixed point"
    );
    // Alt+Right lands on line 1's end, not the document end.
    press_logical_key(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    release_modifier(&mut app, KeyCode::AltLeft);
    assert_eq!(
        field_state(&app, field).cursor,
        line1_end,
        "Alt+Right stops at the visual line end"
    );

    // Shift+Alt+Left extends the selection to the line start.
    set_cursor_byte(&mut app, field, line1_end);
    press_modifier(&mut app, KeyCode::ShiftLeft);
    press_modifier(&mut app, KeyCode::AltLeft);
    press_logical_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    release_modifier(&mut app, KeyCode::AltLeft);
    release_modifier(&mut app, KeyCode::ShiftLeft);
    let state = field_state(&app, field);
    assert_eq!(
        state.cursor, line1_start,
        "Shift+Alt+Left extends to the line start"
    );
    assert_eq!(
        state.selected_text(),
        Some(&LONG_VALUE[line1_start..line1_end]),
        "the extension selects exactly the visual line"
    );

    // Alt+Backspace deletes only back to the visual line start;
    // the paragraph delete would have emptied line 0's prefix too.
    set_cursor_byte(&mut app, field, line1_start + 2);
    press_modifier(&mut app, KeyCode::AltLeft);
    press_logical_key(&mut app, KeyCode::Backspace, Key::Backspace);
    release_modifier(&mut app, KeyCode::AltLeft);
    let expected: String = LONG_VALUE[..line1_start].to_owned() + &LONG_VALUE[line1_start + 2..];
    assert_eq!(
        field_state(&app, field).value,
        expected,
        "Alt+Backspace deletes to the visual line start only"
    );

    // Alt+Delete (fresh field, pre-delete metrics) deletes only
    // forward to the visual line end.
    let mut app = test_app_with_ui();
    let field = shaped_field_with_width(&mut app, 4, LONG_VALUE, 196.0);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    let (metrics, _rows) = metrics_of(&app, field);
    let line1_start = metrics.lines()[1].grapheme_start;
    let line1_end = metrics.lines()[1].grapheme_end;
    set_cursor_byte(&mut app, field, line1_start + 1);
    press_modifier(&mut app, KeyCode::AltLeft);
    press_logical_key(&mut app, KeyCode::Delete, Key::Delete);
    release_modifier(&mut app, KeyCode::AltLeft);
    let expected: String = LONG_VALUE[..=line1_start].to_owned() + &LONG_VALUE[line1_end..];
    assert_eq!(
        field_state(&app, field).value,
        expected,
        "Alt+Delete deletes to the visual line end only"
    );
}

#[test]
fn numpad_and_super_and_paragraph_chords_follow_platform_map() {
    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, 4, LONG_VALUE);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    let (metrics, _rows) = metrics_of(&app, field);

    // Numpad2 with an ArrowDown logical key (NumLock off) moves down.
    set_cursor_byte(&mut app, field, 2);
    press_logical_key(&mut app, KeyCode::Numpad2, Key::ArrowDown);
    assert_eq!(
        metrics.line_at_grapheme(field_state(&app, field).cursor, TextAffinity::Downstream),
        1,
        "NumpadDown (logical ArrowDown) moves to line 1"
    );

    // Super+ArrowDown is inert on the Windows/Linux profile (T22).
    set_cursor_byte(&mut app, field, 2);
    press_modifier(&mut app, KeyCode::SuperLeft);
    press_logical_key(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    release_modifier(&mut app, KeyCode::SuperLeft);
    assert_eq!(
        field_state(&app, field).cursor,
        2,
        "Super+ArrowDown must not move the caret on Windows/Linux"
    );
}

#[test]
fn ctrl_shift_down_moves_to_next_paragraph_boundary() {
    // T22: Ctrl+Shift+Down is the paragraph chord (common map,
    // `default_text_editing_shortcuts.dart:260-265`): from the first
    // paragraph it lands at the next paragraph's start.
    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, 4, "alpha beta\ngamma delta\nepsilon");
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    set_cursor_byte(&mut app, field, 2);
    press_modifier(&mut app, KeyCode::ControlLeft);
    press_modifier(&mut app, KeyCode::ShiftLeft);
    press_logical_key(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    release_modifier(&mut app, KeyCode::ShiftLeft);
    release_modifier(&mut app, KeyCode::ControlLeft);
    assert_eq!(
        field_state(&app, field).cursor,
        "alpha beta\n".len(),
        "Ctrl+Shift+Down lands at the next paragraph start"
    );
}

#[test]
fn caret_paint_is_glyph_accurate_across_lines_and_selection_pools() {
    // T15: the caret node follows its shaped line (top + height)
    // and a cross-line selection paints one rect per line from the
    // block pool (Flutter `rendering/editable.dart:1811-1857`).
    use bevy_ui_material::components::text_inputs::{
        Md3TextFieldCaret, Md3TextFieldSelectionBlock,
    };

    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, 4, LONG_VALUE);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    let (metrics, _rows) = metrics_of(&app, field);
    let line1_start = metrics.lines()[1].grapheme_start;
    let line1_top = metrics.lines()[1].top;

    set_cursor_byte(&mut app, field, line1_start);
    settle(&mut app);
    let caret = marked::<Md3TextFieldCaret>(&app, field);
    let caret_node = app.world().get::<Node>(caret).expect("caret node");
    // Flutter's caret height is the style's preferred line height
    // (`bodyLarge` 24 dp at 16 sp), centred on the shaped line
    // (`rendering/editable.dart:1098,1843-1852`) — not the shaped
    // line's natural font height.
    let line1_height = metrics.lines()[1].height;
    let expected_top = (line1_height - 24.0).mul_add(0.5, line1_top);
    assert!(
        matches!(caret_node.top, Val::Px(top) if (top - expected_top).abs() < 0.01),
        "caret centres on its shaped line: top {:?} vs {expected_top}",
        caret_node.top
    );
    assert_eq!(
        caret_node.height,
        Val::Px(24.0),
        "caret height is the bodyLarge preferred line height"
    );

    // Cross-line selection: from mid line 0 into line 1.
    let state = field_state(&app, field);
    let _ = state;
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .set_selection(2, line1_start + 2);
    settle(&mut app);
    let blocks: Vec<Entity> = super::descendants(&app, field)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<Md3TextFieldSelectionBlock>(*entity)
                .is_some()
        })
        .collect();
    assert!(blocks.len() >= 2, "selection pool spawned");
    let visible_tops: Vec<f32> = blocks
        .iter()
        .filter_map(|entity| {
            let node = app.world().get::<Node>(*entity)?;
            let visible = app.world().get::<bevy::prelude::Visibility>(*entity);
            match (node.top, visible) {
                (Val::Px(top), Some(bevy::prelude::Visibility::Inherited)) => Some(top),
                _ => None,
            }
        })
        .collect();
    assert!(
        visible_tops.len() >= 2,
        "cross-line selection paints at least two line rects, tops {visible_tops:?}"
    );
    assert!(
        visible_tops.iter().any(|top| *top > 1.0),
        "one rect sits on the second line, tops {visible_tops:?}"
    );
}

#[test]
fn caret_blink_resets_on_edit_and_reduced_motion_stays_visible() {
    // T16: after the blink phase rolls into its hidden half, an
    // edit restarts the phase (caret visible again — Flutter
    // `_startCursorBlink` on value change,
    // `editable_text.dart:3780-3782`). Under Reduced Motion the
    // caret stays steadily visible — the documented WP-7
    // accessibility deviation, pinned here.
    use bevy_ui_material::components::text_inputs::Md3TextFieldCaret;
    use std::time::Duration;

    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, 4, LONG_VALUE);
    let caret = marked::<Md3TextFieldCaret>(&app, field);
    let caret_visible = |app: &App| {
        matches!(
            app.world().get::<bevy::prelude::Visibility>(caret),
            Some(bevy::prelude::Visibility::Inherited)
        )
    };
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    assert!(caret_visible(&app), "caret visible right after focus");
    // Roll the blink clock into its hidden half (600ms > 500ms half
    // period of the 1s Flutter blink interval).
    super::common::tick(&mut app, Duration::from_millis(600));
    assert!(
        !caret_visible(&app),
        "caret hidden in the second blink half-period"
    );
    // Typing changes the value: the phase restarts visible.
    press_logical_key(&mut app, KeyCode::KeyX, Key::Character("x".into()));
    assert!(caret_visible(&app), "edit restarts the blink phase (T16)");

    // Reduced Motion: steadily visible (pinned deviation).
    let mut app = test_app_with_ui();
    {
        let mut theme = app.world().resource::<bevy_ui_material::Md3Theme>().clone();
        theme.reduced_motion = true;
        app.world_mut().insert_resource(theme);
    }
    let field = shaped_field(&mut app, 4, LONG_VALUE);
    let caret = marked::<Md3TextFieldCaret>(&app, field);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    super::common::tick(&mut app, Duration::from_millis(600));
    assert!(
        matches!(
            app.world().get::<bevy::prelude::Visibility>(caret),
            Some(bevy::prelude::Visibility::Inherited)
        ),
        "reduced-motion caret stays visible (pinned WP-7 deviation)"
    );
}

#[test]
fn empty_field_caret_has_preferred_height_and_blinks_from_focus() {
    // The parity case `textfield_*` at 100 ms after Tab: Flutter's
    // caret stands 2 dp wide and 24 dp tall in the empty field
    // (Android: hard 500 ms toggle, starts visible on focus —
    // `editable_text.dart:111,4904-4945`, `text_field.dart:1612`
    // `cursorOpacityAnimates: false` on Android). The kit caret
    // took the empty line's synthetic 0 height, so it never
    // painted in an empty field at any blink phase.
    use bevy_ui_material::components::text_inputs::Md3TextFieldCaret;
    use std::time::Duration;

    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, 1, "");
    let caret = marked::<Md3TextFieldCaret>(&app, field);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);

    let caret_node = app.world().get::<Node>(caret).expect("caret node");
    assert_eq!(
        caret_node.height,
        Val::Px(24.0),
        "empty-field caret takes the bodyLarge preferred line height"
    );
    assert_eq!(
        caret_node.width,
        Val::Px(2.0),
        "caret width is Flutter's default 2 dp"
    );
    let visible = |app: &App| {
        matches!(
            app.world().get::<bevy::prelude::Visibility>(caret),
            Some(bevy::prelude::Visibility::Inherited)
        )
    };
    assert!(visible(&app), "caret visible right after focus gain");
    // Tick in 10 ms frames, exactly like the parity driver: summing
    // fifty 10 ms `f32` deltas lands just below 0.5 s, so the
    // 500 ms boundary pins the phase rounding in the blink pass.
    let frames = |app: &mut App, count: u32| {
        for _ in 0..count {
            super::common::tick(app, Duration::from_millis(10));
        }
    };
    // 100 ms after focus (the parity shot): still visible.
    frames(&mut app, 10);
    assert!(visible(&app), "caret still visible 100 ms after focus");
    // Exactly at the 500 ms half-period boundary Flutter's timer
    // has toggled the caret off (the parity `focus` shot).
    frames(&mut app, 40);
    assert!(!visible(&app), "caret hidden exactly 500 ms after focus");
    // And back on at the full 1 s period.
    frames(&mut app, 50);
    assert!(visible(&app), "caret visible again exactly 1 s after focus");
}

#[test]
fn empty_line_caret_top_matches_with_text_top() {
    // Regression (parity `textfield_*` focus_100ms after the rebase):
    // the caret centres its 24 dp preferred height on the shaped
    // line's natural height (19.2 dp here), so its top sits 2.4 dp
    // above the line top. A line reporting no height (an empty
    // field's synthetic line) skipped the centring and painted
    // 2.5 dp lower than Flutter's — and lower than its own
    // with-text top. The empty-line top must match the with-text
    // top on every path through the caret paint: single-line,
    // multiline (empty trailing line), and search.
    use bevy_ui_material::components::text_inputs::{
        Md3Search, Md3SearchQueryText, Md3SearchState, Md3TextFieldCaret,
    };

    fn caret_top(app: &App, caret: Entity) -> f32 {
        match app.world().get::<Node>(caret).expect("caret node").top {
            Val::Px(top) => top,
            other => panic!("caret top must be px, got {other:?}"),
        }
    }
    fn caret_visible(app: &App, caret: Entity) -> bool {
        matches!(
            app.world().get::<bevy::prelude::Visibility>(caret),
            Some(bevy::prelude::Visibility::Inherited)
        )
    }

    // Single-line field: empty vs one character.
    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, 1, "");
    let caret = marked::<Md3TextFieldCaret>(&app, field);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    assert!(caret_visible(&app, caret), "empty-field caret paints");
    let empty_top = caret_top(&app, caret);
    let _ = app
        .world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .set_value(field, "x");
    settle(&mut app);
    let text_top = caret_top(&app, caret);
    assert!(
        (empty_top - text_top).abs() < 0.01,
        "empty caret top {empty_top} must equal with-text top {text_top}"
    );

    // Multiline: caret on the empty trailing line vs on a filled
    // second line.
    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, 4, "ab\n");
    let caret = marked::<Md3TextFieldCaret>(&app, field);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    assert!(caret_visible(&app, caret), "trailing-line caret paints");
    let empty_top = caret_top(&app, caret);
    let _ = app
        .world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .set_value(field, "ab\ncd");
    set_cursor_byte(&mut app, field, 3);
    settle(&mut app);
    let text_top = caret_top(&app, caret);
    assert!(
        (empty_top - text_top).abs() < 0.01,
        "empty trailing-line caret top {empty_top} must equal filled-line top {text_top}"
    );

    // Search bar: empty query vs one character (same caret paint).
    let mut app = test_app_with_ui();
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new().spawn(parent, theme)
    });
    let query_entity = marked::<Md3SearchQueryText>(&app, search);
    let mut text_font = app
        .world()
        .get::<TextFont>(query_entity)
        .expect("query font")
        .clone();
    text_font.font = bevy::text::FontSource::Handle(font);
    app.world_mut().entity_mut(query_entity).insert(text_font);
    settle(&mut app);
    let caret = marked::<Md3TextFieldCaret>(&app, search);
    focus(&mut app, query_entity, FocusCause::Pressed);
    settle(&mut app);
    assert!(caret_visible(&app, caret), "empty-search caret paints");
    let empty_top = caret_top(&app, caret);
    let _ = app
        .world_mut()
        .get_mut::<Md3SearchState>(search)
        .expect("search state")
        .set_query(search, "x");
    settle(&mut app);
    let text_top = caret_top(&app, caret);
    assert!(
        (empty_top - text_top).abs() < 0.01,
        "empty-search caret top {empty_top} must equal with-text top {text_top}"
    );
}

#[test]
fn single_line_field_never_wraps_and_scrolls_to_caret() {
    // T29: max_lines == 1 spawns NoWrap inside a horizontal scroll
    // view; focusing with the caret at the end scrolls the caret
    // into view with the 20px padding.
    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, 1, LONG_VALUE);
    let value_entity = marked::<Md3TextFieldValueText>(&app, field);
    let layout = app
        .world()
        .get::<bevy::text::TextLayout>(value_entity)
        .expect("value layout");
    assert_eq!(
        layout.linebreak,
        LineBreak::NoWrap,
        "single-line value text never wraps"
    );
    let scroll = marked::<Md3TextFieldValueScrollView>(&app, field);

    focus(&mut app, field, FocusCause::Navigated);
    set_cursor_byte(&mut app, field, LONG_VALUE.len());
    settle(&mut app);
    settle(&mut app);
    let state = app
        .world()
        .get::<ScrollViewState>(scroll)
        .expect("scroll state");
    {}
    assert!(
        state.offset.x > 0.0,
        "caret at the end scrolls the value horizontally, offset {}",
        state.offset.x
    );
    assert!(
        state.content_extent.x > state.viewport_extent.x,
        "content wider than the viewport ({} > {})",
        state.content_extent.x,
        state.viewport_extent.x
    );
    let computed = app
        .world()
        .get::<ComputedNode>(scroll)
        .expect("scroll node");
    assert!(computed.size().x > 0.0, "scroll view has a laid-out size");
}

/// WP-25-6/TXT-04 (shaped): macOS Cmd+Left/Right and Alt+Up/Down
/// ride the visual `LineBoundary` (not the paragraph/document), and
/// Ctrl+N/P are the adjacent-line moves
/// (`default_text_editing_shortcuts.dart:649-666,742-750`).
#[test]
fn macos_profile_chords_ride_visual_line_boundaries() {
    use bevy_ui_foundation::TextEditShortcutProfile;
    let mut app = test_app_with_ui();
    app.world_mut()
        .insert_resource(TextEditShortcutProfile::MacOs);
    let field = shaped_field(&mut app, 4, LONG_VALUE);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    let (metrics, _rows) = metrics_of(&app, field);
    assert!(metrics.line_count() >= 2, "wrapped into several lines");
    let line1_start = metrics.lines()[1].grapheme_start;
    let mid_line1 = metrics.lines()[1].grapheme_start + 2;

    // Cmd+Left from mid line 1 lands on line 1's visual start (the
    // paragraph fallback would land on 0).
    set_cursor_byte(&mut app, field, mid_line1);
    press_modifier(&mut app, KeyCode::SuperLeft);
    press_logical_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(
        field_state(&app, field).cursor,
        line1_start,
        "Cmd+Left lands on the visual line start"
    );
    release_modifier(&mut app, KeyCode::SuperLeft);

    // Alt+Up from mid line 1 lands on line 1's line-break start too
    // (the adjacent-line move would land on line 0).
    set_cursor_byte(&mut app, field, mid_line1);
    press_modifier(&mut app, KeyCode::AltLeft);
    press_logical_key(&mut app, KeyCode::ArrowUp, Key::ArrowUp);
    assert_eq!(
        field_state(&app, field).cursor,
        line1_start,
        "Alt+Up on macOS lands on the current line-break start"
    );
    release_modifier(&mut app, KeyCode::AltLeft);

    // Ctrl+N moves to the adjacent line below, Ctrl+P back up.
    set_cursor_byte(&mut app, field, 2);
    press_modifier(&mut app, KeyCode::ControlLeft);
    press_logical_key(&mut app, KeyCode::KeyN, Key::Character("n".into()));
    let below = metrics.grapheme_below(2, TextAffinity::Downstream);
    assert_eq!(
        field_state(&app, field).cursor,
        below.0,
        "Ctrl+N moves down a line"
    );
    press_logical_key(&mut app, KeyCode::KeyP, Key::Character("p".into()));
    let above = metrics.grapheme_above(below.0, TextAffinity::Downstream);
    assert_eq!(
        field_state(&app, field).cursor,
        above.0,
        "Ctrl+P moves up a line"
    );
    release_modifier(&mut app, KeyCode::ControlLeft);
}

/// `(offset_x, ScrollPosition.x, viewport_x, content_x)` of the
/// field's single-line scroll wrapper.
fn scroll_geometry(app: &App, field: Entity) -> (f32, f32, f32, f32) {
    let scroll = marked::<Md3TextFieldValueScrollView>(app, field);
    let world = app.world();
    let state = world.get::<ScrollViewState>(scroll).expect("scroll state");
    let position = world.get::<ScrollPosition>(scroll).expect("scroll pos");
    (
        state.offset.x,
        position.0.x,
        state.viewport_extent.x,
        state.content_extent.x,
    )
}

#[test]
fn macos_home_end_page_scroll_the_field_viewport_and_keep_the_caret() {
    // WP-27-1/TXT-04 rest: macOS Home/End/Page are scroll-only
    // intents (`editable_text.dart:5651-5687`) — the viewport jumps
    // to 0 / max / ±page while the caret stays put, and the caret
    // reveal stands down until the caret next moves (scroll hold).
    use bevy_ui_foundation::TextEditShortcutProfile;
    let mut app = test_app_with_ui();
    app.world_mut()
        .insert_resource(TextEditShortcutProfile::MacOs);
    let long = LONG_VALUE.repeat(3);
    let field = shaped_field(&mut app, 1, &long);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    set_cursor_byte(&mut app, field, 30);
    settle(&mut app);
    let (_, _, viewport, content) = scroll_geometry(&app, field);
    let max_offset = content - viewport;
    assert!(
        max_offset > viewport,
        "fixture overflows by more than a page"
    );

    press_logical_key(&mut app, KeyCode::Home, Key::Home);
    settle(&mut app);
    settle(&mut app);
    let (offset, position, _, _) = scroll_geometry(&app, field);
    assert_eq!(field_state(&app, field).cursor, 30, "Home keeps the caret");
    assert!(offset.abs() < 0.75, "Home scrolls to 0, got {offset}");
    assert!((position - offset).abs() < 0.75, "ScrollPosition mirrors");

    press_logical_key(&mut app, KeyCode::End, Key::End);
    settle(&mut app);
    settle(&mut app);
    let (offset, _, _, _) = scroll_geometry(&app, field);
    assert_eq!(field_state(&app, field).cursor, 30, "End keeps the caret");
    assert!(
        (offset - max_offset).abs() < 0.75,
        "End scrolls to the maximum, got {offset} vs {max_offset}"
    );

    press_logical_key(&mut app, KeyCode::PageUp, Key::PageUp);
    settle(&mut app);
    let (offset, _, _, _) = scroll_geometry(&app, field);
    assert_eq!(
        field_state(&app, field).cursor,
        30,
        "PageUp keeps the caret"
    );
    assert!(
        (offset - (max_offset - viewport)).abs() < 0.75,
        "PageUp scrolls back one page, got {offset}"
    );

    press_logical_key(&mut app, KeyCode::PageDown, Key::PageDown);
    settle(&mut app);
    let (offset, _, _, _) = scroll_geometry(&app, field);
    assert!(
        (offset - max_offset).abs() < 0.75,
        "PageDown scrolls forward one page (clamped), got {offset}"
    );

    // The next caret move retires the hold: the reveal pulls the
    // caret back into view.
    press_logical_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    settle(&mut app);
    settle(&mut app);
    assert_eq!(field_state(&app, field).cursor, 29);
    let (metrics, _) = metrics_of(&app, field);
    let caret_x = metrics
        .caret_position(29, TextAffinity::Downstream)
        .expect("caret position")
        .x;
    let (offset, _, viewport, _) = scroll_geometry(&app, field);
    let screen = caret_x - offset;
    assert!(
        screen >= 18.0 && screen <= viewport - 18.0,
        "caret revealed again after moving (screen {screen}, viewport {viewport})"
    );
}

#[test]
fn macos_shift_cmd_expands_and_shift_alt_collapses_at_reversal() {
    // WP-27-1/TXT-04 rest: Shift+Cmd+arrows are
    // `ExpandSelection…Intent`s (the nearer endpoint moves; the
    // selection never shrinks) and Shift+Alt+arrows are the
    // `…OrCaretLocationIntent`s (collapse at the anchor on
    // reversal), `default_text_editing_shortcuts.dart:649-679`,
    // `editable_text.dart:6746-6770`.
    use bevy_ui_foundation::TextEditShortcutProfile;
    let mut app = test_app_with_ui();
    app.world_mut()
        .insert_resource(TextEditShortcutProfile::MacOs);
    let field = shaped_field(&mut app, 4, LONG_VALUE);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    let (metrics, _rows) = metrics_of(&app, field);
    let line1_start = metrics.lines()[1].grapheme_start;
    let line1_end = metrics.lines()[1].grapheme_end;
    assert!(line1_end > line1_start + 6, "line 1 is wide enough");

    // Shift+Cmd+Left expands the nearer (base) endpoint to the
    // visual line start; a repeat press cannot shrink it back.
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .set_selection(line1_start + 3, line1_end - 3);
    press_with_modifiers(
        &mut app,
        KeyCode::ArrowLeft,
        Key::ArrowLeft,
        &[KeyCode::SuperLeft, KeyCode::ShiftLeft],
    );
    let state = field_state(&app, field);
    assert_eq!(
        state.selection,
        Some((line1_start, line1_end - 3)),
        "Cmd+Shift+Left expands to the line start, got {:?}",
        state.selection
    );
    press_with_modifiers(
        &mut app,
        KeyCode::ArrowLeft,
        Key::ArrowLeft,
        &[KeyCode::SuperLeft, KeyCode::ShiftLeft],
    );
    assert_eq!(
        field_state(&app, field).selection,
        Some((line1_start, line1_end - 3)),
        "expand never shrinks, even at the boundary"
    );

    // Shift+Cmd+Up expands to the document boundary (extent-at-
    // index shape: the far endpoint stays as the anchor).
    press_with_modifiers(
        &mut app,
        KeyCode::ArrowUp,
        Key::ArrowUp,
        &[KeyCode::SuperLeft, KeyCode::ShiftLeft],
    );
    let state = field_state(&app, field);
    assert_eq!(state.selection, Some((0, line1_end - 3)));
    assert_eq!(state.cursor, 0);

    // Shift+Alt+Right collapses at the anchor when the word target
    // jumps over it: anchor mid-"beta" (byte 8), caret at its start
    // (6); the next word boundary (11) crosses the anchor.
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .set_selection(8, 6);
    press_with_modifiers(
        &mut app,
        KeyCode::ArrowRight,
        Key::ArrowRight,
        &[KeyCode::AltLeft, KeyCode::ShiftLeft],
    );
    let state = field_state(&app, field);
    assert_eq!(state.selection, None, "reversal collapses the selection");
    assert_eq!(state.cursor, 8, "the caret rests on the anchor");
}

#[test]
fn rtl_arrows_are_logical_unless_the_host_opts_into_the_visual_swap() {
    // WP-27-1/TXT-06: Flutter intents are logical
    // (`default_text_editing_shortcuts.dart:191-196`) — under RTL,
    // ArrowLeft still moves to the previous logical character.
    let mut app = test_app_with_ui();
    app.world_mut()
        .resource_mut::<bevy_ui_material::Md3Theme>()
        .set_direction(bevy_ui_material::LayoutDirection::Rtl);
    let field = shaped_field(&mut app, 4, LONG_VALUE);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);

    set_cursor_byte(&mut app, field, 5);
    press_logical_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(
        field_state(&app, field).cursor,
        4,
        "RTL ArrowLeft moves logically backward"
    );
    press_logical_key(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    assert_eq!(
        field_state(&app, field).cursor,
        5,
        "RTL ArrowRight moves logically forward"
    );

    // The explicit host flag restores the legacy visual swap.
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .visual_arrow_swap = true;
    press_logical_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(
        field_state(&app, field).cursor,
        6,
        "visual swap: RTL ArrowLeft moves logically forward"
    );
}

#[test]
fn keyboard_undo_grouping_splits_after_a_500ms_pause() {
    use std::time::Duration;
    // WP-27-1/TXT-07: the headless keyboard feeds the timed core
    // (`*_at`) with the host clock — in-window typing bursts into
    // one undo step, a >500 ms pause starts a new one (Flutter
    // `undo_history.dart:105`).
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Notes").spawn(parent, theme)
    });
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);

    type_text(&mut app, "ab");
    assert_eq!(field_state(&app, field).value, "ab");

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
    type_text(&mut app, "c");
    assert_eq!(field_state(&app, field).value, "abc");

    press_with_modifiers(
        &mut app,
        KeyCode::KeyZ,
        Key::Character("z".into()),
        &[KeyCode::ControlLeft],
    );
    assert_eq!(
        field_state(&app, field).value,
        "ab",
        "first undo removes only the post-pause insert"
    );
    press_with_modifiers(
        &mut app,
        KeyCode::KeyZ,
        Key::Character("z".into()),
        &[KeyCode::ControlLeft],
    );
    assert_eq!(
        field_state(&app, field).value,
        "",
        "second undo removes the whole in-window burst"
    );
}
