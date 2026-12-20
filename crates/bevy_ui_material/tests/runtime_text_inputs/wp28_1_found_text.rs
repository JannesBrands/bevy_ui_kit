//! Found-text WP-28-1 acceptance tests: multiline and search
//! internal viewports receive the macOS Home/End/Page scroll intents,
//! transpose runs through legacy `fn(&str)` formatters, the undo
//! throttle is anchored at the first edit, and validation
//! announcements are gated by `supports_announce`, limited to the
//! first error of a pass, and delayed by one second on iOS.
//!
//! Flutter references: `editable_text.dart:5651-5687` (scroll
//! actions), `editable_text.dart:5610-5622` (transpose formatter
//! fold), `undo_history.dart:105,502-521` (anchored 500 ms throttle),
//! `form.dart:395-431` (first error / supportsAnnounce / iOS delay).

use super::common::{
    field_state, press_logical_key, settle, spawn_ui, test_app, test_app_with_a11y,
    test_app_with_ui,
};
use super::{find_marked, focus, press_with_modifiers};

use std::time::Duration;

use accesskit::{Action, ActionData, NodeId, TreeId};
use bevy::a11y::ActionRequest;
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::FocusCause;
use bevy::text::TextFont;
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::ui::{Node, ScrollPosition, Val};
use bevy_ui_foundation::{
    AnnounceOverride, AnnouncementPlatform, AutovalidateMode, MediaQueryData, ScrollAxis,
    ScrollViewState, TextEditShortcutProfile,
};
use bevy_ui_material::components::text_inputs::{
    Md3Search, Md3SearchQueryText, Md3SearchState, Md3TextField, Md3TextFieldState,
    Md3TextFieldValueScrollView, Md3TextFieldValueText, Md3TextFormField,
};

const LONG_VALUE: &str = "alpha beta gamma delta epsilon zeta eta theta";

fn attach_font(app: &mut App, entity: Entity) {
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    let mut text_font = app
        .world()
        .get::<TextFont>(entity)
        .expect("font component")
        .clone();
    text_font.font = bevy::text::FontSource::Handle(font);
    app.world_mut().entity_mut(entity).insert(text_font);
}

fn shaped_multiline_field(app: &mut App, value: &str, max_lines: usize) -> Entity {
    let theme = app.world().resource::<bevy_ui_material::Md3Theme>().clone();
    let field = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(200.0),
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
    app.world_mut()
        .entity_mut(field)
        .get_mut::<Node>()
        .expect("field node")
        .width = Val::Px(200.0);
    let value_entity = find_marked::<Md3TextFieldValueText>(app, field).expect("value text entity");
    attach_font(app, value_entity);
    for _ in 0..5 {
        app.update();
    }
    field
}

fn shaped_search(app: &mut App, query: &str) -> Entity {
    let theme = app.world().resource::<bevy_ui_material::Md3Theme>().clone();
    let search = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(400.0),
                ..Node::default()
            })
            .id();
        let mut spawned = Entity::PLACEHOLDER;
        commands.entity(parent).with_children(|child| {
            spawned = Md3Search::new()
                .placeholder("Search")
                .query(query)
                .spawn(child, &theme);
        });
        spawned
    };
    app.world_mut().flush();
    let query_entity =
        find_marked::<Md3SearchQueryText>(app, search).expect("search query text entity");
    attach_font(app, query_entity);
    for _ in 0..5 {
        app.update();
    }
    search
}

fn scroll_state(app: &App, scroll: Entity) -> (ScrollAxis, f32, f32, f32, f32) {
    let state = app
        .world()
        .get::<ScrollViewState>(scroll)
        .expect("scroll state");
    (
        state.axis,
        state.offset.x,
        state.offset.y,
        state.viewport_extent.x,
        state.viewport_extent.y,
    )
}

#[test]
fn macos_home_end_page_scroll_the_multiline_field_viewport() {
    let mut app = test_app_with_ui();
    app.world_mut()
        .insert_resource(TextEditShortcutProfile::MacOs);
    let value = LONG_VALUE.repeat(8);
    let field = shaped_multiline_field(&mut app, &value, 4);
    let scroll = find_marked::<Md3TextFieldValueScrollView>(&app, field)
        .expect("multiline field carries an internal viewport");
    assert_eq!(
        scroll_state(&app, scroll).0,
        ScrollAxis::Vertical,
        "multiline viewport scrolls vertically"
    );
    let node = app.world().get::<Node>(scroll).expect("scroll node");
    assert!(node.max_height != Val::Auto, "viewport caps to max_lines");

    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    settle(&mut app);
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .set_cursor(30);
    settle(&mut app);
    let state = app
        .world()
        .get::<ScrollViewState>(scroll)
        .expect("scroll state");
    let viewport = state.viewport_extent.y;
    let content = state.content_extent.y;
    let max_offset = content - viewport;
    assert!(
        max_offset > viewport,
        "fixture overflows vertically by more than a page ({content} > {viewport})"
    );

    press_logical_key(&mut app, KeyCode::Home, Key::Home);
    settle(&mut app);
    settle(&mut app);
    let (_, _, offset, _, _) = scroll_state(&app, scroll);
    assert_eq!(field_state(&app, field).cursor, 30, "Home keeps the caret");
    assert!(
        offset.abs() < 0.75,
        "Home jumps vertically to 0, got {offset}"
    );

    press_logical_key(&mut app, KeyCode::End, Key::End);
    settle(&mut app);
    settle(&mut app);
    let (_, _, offset, _, _) = scroll_state(&app, scroll);
    assert_eq!(field_state(&app, field).cursor, 30, "End keeps the caret");
    assert!(
        (offset - max_offset).abs() < 0.75,
        "End jumps to the vertical maximum, got {offset} vs {max_offset}"
    );
    assert!(
        (app.world()
            .get::<ScrollPosition>(scroll)
            .expect("scroll position")
            .0
            .y
            - offset)
            .abs()
            < 0.75,
        "ScrollPosition mirrors the vertical offset"
    );

    press_logical_key(&mut app, KeyCode::PageUp, Key::PageUp);
    settle(&mut app);
    let (_, _, offset, _, _) = scroll_state(&app, scroll);
    assert_eq!(
        field_state(&app, field).cursor,
        30,
        "PageUp keeps the caret"
    );
    assert!(
        (offset - (max_offset - viewport)).abs() < 0.75,
        "PageUp scrolls up one viewport, got {offset}"
    );

    press_logical_key(&mut app, KeyCode::PageDown, Key::PageDown);
    settle(&mut app);
    let (_, _, offset, _, _) = scroll_state(&app, scroll);
    assert!(
        (offset - max_offset).abs() < 0.75,
        "PageDown scrolls forward one page (clamped), got {offset}"
    );
}

#[test]
fn macos_home_end_page_scroll_the_search_viewport() {
    let mut app = test_app_with_ui();
    app.world_mut()
        .insert_resource(TextEditShortcutProfile::MacOs);
    let query = LONG_VALUE.repeat(5);
    let search = shaped_search(&mut app, &query);
    let scroll = find_marked::<Md3TextFieldValueScrollView>(&app, search)
        .expect("search bar carries an internal viewport");
    assert_eq!(
        scroll_state(&app, scroll).0,
        ScrollAxis::Horizontal,
        "search query scrolls horizontally"
    );

    focus(&mut app, search, FocusCause::Navigated);
    settle(&mut app);
    settle(&mut app);
    app.world_mut()
        .get_mut::<Md3SearchState>(search)
        .expect("search state")
        .set_cursor(10);
    settle(&mut app);
    let state = app
        .world()
        .get::<ScrollViewState>(scroll)
        .expect("scroll state");
    let viewport = state.viewport_extent.x;
    let content = state.content_extent.x;
    let max_offset = content - viewport;
    assert!(
        max_offset > viewport,
        "fixture overflows horizontally ({content} > {viewport})"
    );

    press_logical_key(&mut app, KeyCode::Home, Key::Home);
    settle(&mut app);
    settle(&mut app);
    let (_, offset, _, _, _) = scroll_state(&app, scroll);
    assert_eq!(
        app.world()
            .get::<Md3SearchState>(search)
            .expect("search state")
            .cursor,
        10,
        "Home keeps the search caret"
    );
    assert!(
        offset.abs() < 0.75,
        "Home scrolls the query to 0, got {offset}"
    );

    press_logical_key(&mut app, KeyCode::End, Key::End);
    settle(&mut app);
    settle(&mut app);
    let (_, offset, _, _, _) = scroll_state(&app, scroll);
    assert_eq!(
        app.world()
            .get::<Md3SearchState>(search)
            .expect("search state")
            .cursor,
        10,
        "End keeps the search caret"
    );
    assert!(
        (offset - max_offset).abs() < 0.75,
        "End scrolls the query to the maximum, got {offset} vs {max_offset}"
    );

    press_logical_key(&mut app, KeyCode::PageUp, Key::PageUp);
    settle(&mut app);
    let (_, offset, _, _, _) = scroll_state(&app, scroll);
    assert!(
        (offset - (max_offset - viewport)).abs() < 0.75,
        "PageUp scrolls the search query back a page, got {offset}"
    );
}

fn shout(text: &str) -> String {
    text.to_uppercase()
}

#[test]
fn transpose_runs_through_legacy_formatters_end_to_end() {
    let mut app = test_app();
    app.world_mut()
        .insert_resource(TextEditShortcutProfile::MacOs);
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("aB")
            .select_all_on_focus(false)
            .input_formatter(shout)
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);

    press_with_modifiers(
        &mut app,
        KeyCode::KeyT,
        Key::Character("t".into()),
        &[KeyCode::ControlLeft],
    );
    let state = field_state(&app, field);
    assert_eq!(state.value, "BA", "legacy formatter judged the swap");
    assert_eq!(state.cursor, 2, "the caret advances past the pair");

    press_with_modifiers(
        &mut app,
        KeyCode::KeyZ,
        Key::Character("z".into()),
        &[KeyCode::SuperLeft],
    );
    assert_eq!(
        field_state(&app, field).value,
        "aB",
        "one undo step restores the pre-transpose value"
    );
}

#[test]
fn sustained_typing_splits_the_undo_group_at_the_anchored_500ms_window() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Notes").spawn(parent, theme)
    });
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);

    press_logical_key(&mut app, KeyCode::KeyA, Key::Character("a".into()));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        300,
    )));
    press_logical_key(&mut app, KeyCode::KeyB, Key::Character("b".into()));
    press_logical_key(&mut app, KeyCode::KeyC, Key::Character("c".into()));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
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
        "typing past 500 ms from the first edit starts a new group even with 300 ms gaps"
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
        "the anchored first group still covers 0..300 ms"
    );
}

fn required_validator(value: &str) -> Option<String> {
    value.is_empty().then(|| "Required".to_owned())
}

fn replace_text_request(entity: Entity, text: &str) -> ActionRequest {
    ActionRequest(accesskit::ActionRequest {
        action: Action::ReplaceSelectedText,
        target_tree: TreeId::ROOT,
        target_node: NodeId(entity.to_bits()),
        data: Some(ActionData::Value(Box::from(text))),
    })
}

#[test]
fn md3_a11y_replace_uses_host_clock_for_the_anchored_undo_throttle() {
    let mut app = test_app_with_a11y();
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").spawn(parent, theme)
    });
    let write = |app: &mut App, text: &str| {
        app.world_mut()
            .write_message(replace_text_request(field, text))
            .expect("ActionRequest message store");
        app.update();
    };
    write(&mut app, "a");
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        300,
    )));
    write(&mut app, "b");
    write(&mut app, "c");
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    assert_eq!(field_state(&app, field).value, "abc");

    let mut state = app
        .world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state");
    assert!(state.undo(field).is_some());
    assert_eq!(
        state.value, "ab",
        "the 600 ms AT edit formed a new group after the anchored window"
    );
    assert!(state.undo(field).is_some());
    assert_eq!(state.value, "", "the first group covers 0..300 ms");
}

#[test]
fn form_announcements_gate_first_error_and_delay_on_ios() {
    // supports_announce=false suppresses the announcement.
    let mut app = test_app();
    let gated = spawn_ui(&mut app, |parent, theme| {
        Md3TextFormField::new("Email")
            .validator(required_validator)
            .autovalidate(AutovalidateMode::Always)
            .spawn(parent, theme)
    });
    settle(&mut app);
    assert_eq!(field_state(&app, gated).error_text, "Required");
    assert!(
        app.world().get::<AnnounceOverride>(gated).is_none(),
        "supports_announce=false gates form announcements"
    );

    // With the gate open, only the first error of a pass is
    // announced (lowest entity index / spawn order).
    app.insert_resource(MediaQueryData::default().with_supports_announce(true));
    let first = spawn_ui(&mut app, |parent, theme| {
        Md3TextFormField::new("First")
            .validator(required_validator)
            .autovalidate(AutovalidateMode::Always)
            .spawn(parent, theme)
    });
    let second = spawn_ui(&mut app, |parent, theme| {
        Md3TextFormField::new("Second")
            .validator(required_validator)
            .autovalidate(AutovalidateMode::Always)
            .spawn(parent, theme)
    });
    settle(&mut app);
    // WP-29-1/TXT-09 rest: the announcement is the first non-empty
    // error across the whole form in spawn order — the earlier gated
    // field keeps that slot once the gate opens.
    let announced_gated = app.world().get::<AnnounceOverride>(gated).is_some();
    let announced_first = app.world().get::<AnnounceOverride>(first).is_some();
    let announced_second = app.world().get::<AnnounceOverride>(second).is_some();
    assert!(
        announced_gated && !announced_first && !announced_second,
        "only the first form error is announced (gated {announced_gated}, first {announced_first}, second {announced_second})"
    );
    assert_eq!(
        app.world()
            .get::<AnnounceOverride>(gated)
            .expect("announcement")
            .message,
        "Required"
    );

    // iOS delays the announcement by one second.
    let mut ios_app = test_app();
    ios_app.insert_resource(MediaQueryData::default().with_supports_announce(true));
    ios_app.insert_resource(AnnouncementPlatform::Ios);
    ios_app
        .world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    ios_app.update();
    let ios_field = spawn_ui(&mut ios_app, |parent, theme| {
        Md3TextFormField::new("Email")
            .validator(required_validator)
            .autovalidate(AutovalidateMode::Always)
            .spawn(parent, theme)
    });
    settle(&mut ios_app);
    assert!(
        ios_app.world().get::<AnnounceOverride>(ios_field).is_none(),
        "iOS queues the announcement"
    );
    ios_app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        500,
    )));
    ios_app.update();
    assert!(
        ios_app.world().get::<AnnounceOverride>(ios_field).is_none(),
        "500 ms is not enough"
    );
    ios_app.update();
    assert_eq!(
        ios_app
            .world()
            .get::<AnnounceOverride>(ios_field)
            .expect("one-second iOS delay elapsed")
            .message,
        "Required"
    );
}
