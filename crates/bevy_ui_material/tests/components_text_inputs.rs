//! Headless integration tests for the Material Design 3 text input
//! components.
//!
//! The suite exercises the complete [`Md3TextFieldState`] and
//! [`Md3SearchState`] state machines without a renderer, window, or asset
//! server: builder variants, strict character limits, error styling, `IME`
//! composition, selection replacement, grouped search suggestions, focus
//! expansion, and the semantic text events.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(clippy::expect_used)]

use std::assert_matches;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;

use bevy_ui_material::components::text_inputs::{
    Md3Search, Md3SearchItem, Md3SearchState, Md3SearchStyle, Md3TextField, Md3TextFieldState,
    Md3TextFieldVariant,
};
use bevy_ui_material::core::events::{Md3TextChanged, Md3TextSubmitted};

/// Events captured by an observer in the event integration test.
#[derive(Resource, Default)]
struct CapturedTextEvents {
    changed: Vec<String>,
    submitted: Vec<String>,
}

#[test]
fn filled_and_outlined_builders_configure_the_field() {
    let filled = Md3TextField::new("Name")
        .placeholder("Your name")
        .supporting_text("Required")
        .build();
    assert_eq!(filled.variant, Md3TextFieldVariant::Filled);
    assert!(filled.variant.is_filled());
    assert_eq!(filled.label, "Name");
    assert_eq!(filled.placeholder, "Your name");
    assert_eq!(filled.supporting_text, "Required");

    let outlined = Md3TextField::new("Name")
        .variant(Md3TextFieldVariant::Outlined)
        .value("Ada")
        .prefix("Dr.")
        .suffix("PhD")
        .build();
    assert_eq!(outlined.variant, Md3TextFieldVariant::Outlined);
    assert!(outlined.variant.is_outlined());
    assert_eq!(outlined.value, "Ada");
    assert_eq!(outlined.cursor, 3);
    assert_eq!(outlined.prefix, "Dr.");
    assert_eq!(outlined.suffix, "PhD");

    let disabled = Md3TextField::new("Locked").disabled(true);
    assert!(disabled.is_disabled());
}

#[test]
fn text_field_enforces_the_character_limit_strictly() {
    let entity = Entity::PLACEHOLDER;
    let mut field = Md3TextField::new("Code").max_chars(5).build();

    assert_matches!(field.insert_str(entity, "abcde"), Some(_));
    assert_eq!(field.value, "abcde");
    assert!(field.is_at_limit());
    assert_eq!(field.remaining_chars(), Some(0));
    assert_eq!(field.counter_text().as_deref(), Some("5/5"));

    // A full field rejects further input instead of silently overflowing.
    assert_matches!(field.insert_char(entity, 'f'), None);
    assert_matches!(field.insert_str(entity, "xyz"), None);
    assert_eq!(field.value, "abcde");

    // Deleting frees capacity again.
    assert_matches!(field.backspace(entity), Some(_));
    assert_eq!(field.value, "abcd");
    assert_matches!(field.insert_char(entity, 'f'), Some(_));
    assert_eq!(field.value, "abcdf");

    // Replacing a selection frees its capacity before inserting, but the
    // insertion is still truncated to the remaining capacity.
    field.set_selection(1, 3);
    assert_matches!(field.insert_str(entity, "XYZ"), Some(_));
    assert_eq!(field.value, "aXYdf");
    assert!(field.is_at_limit());

    // A builder value longer than the limit is truncated on build.
    let truncated = Md3TextField::new("Long")
        .value("abcdefgh")
        .max_chars(4)
        .build();
    assert_eq!(truncated.value, "abcd");
}

#[test]
fn error_text_switches_the_field_into_its_error_state() {
    let mut field = Md3TextField::new("Email")
        .error_text("Invalid email address")
        .build();
    assert!(field.is_error());
    assert_eq!(field.error_text, "Invalid email address");

    field.error_text.clear();
    assert!(!field.is_error());

    let outlined = Md3TextField::new("Email")
        .variant(Md3TextFieldVariant::Outlined)
        .error_text("Required")
        .build();
    assert!(outlined.is_error());
}

#[test]
fn ime_preedit_is_separate_until_it_is_committed() {
    let entity = Entity::PLACEHOLDER;
    let mut field = Md3TextFieldState::with_value("ab");
    assert_eq!(field.cursor, 2);

    field.set_ime_preedit("にほ");
    assert!(field.is_composing());
    assert_eq!(field.value, "ab");
    assert_eq!(field.display_text(), "abにほ");

    assert_matches!(field.commit_ime(entity, "日本"), Some(_));
    assert_eq!(field.value, "ab日本");
    assert_eq!(field.cursor, "ab日本".len());
    assert!(!field.is_composing());

    // An empty preedit clears the composition without touching the value.
    field.set_ime_preedit("");
    assert!(!field.is_composing());

    // Committing replaces the selection and respects the character limit.
    field.max_chars = Some(4);
    field.set_selection(0, 2);
    assert_matches!(field.commit_ime(entity, "カタカナ"), Some(_));
    assert_eq!(field.value, "カタ日本");
    assert_matches!(field.commit_ime(entity, "x"), None);
}

#[test]
fn selection_replacement_backspace_and_submit_use_char_boundaries() {
    let entity = Entity::PLACEHOLDER;
    let mut field = Md3TextFieldState::with_value("aéb");
    field.set_selection(1, 3);
    assert_eq!(field.selected_text(), Some("é"));
    assert_eq!(field.selection_range(), Some((1, 3)));

    assert_matches!(field.insert_char(entity, 'x'), Some(_));
    assert_eq!(field.value, "axb");
    assert_eq!(field.cursor, 2);

    field.select_all();
    assert_matches!(field.backspace(entity), Some(_));
    assert_eq!(field.value, "");
    assert_eq!(field.cursor, 0);

    assert_matches!(field.insert_str(entity, "café"), Some(_));
    assert_eq!(field.cursor, "café".len());
    let submitted = field.submit(entity);
    assert_eq!(submitted.entity, entity);
    assert_eq!(submitted.value, "café");
}

#[test]
fn text_field_events_reach_entity_observers() {
    let mut app = App::new();
    app.init_resource::<CapturedTextEvents>();
    app.add_observer(
        |event: On<Md3TextChanged>, mut captured: ResMut<CapturedTextEvents>| {
            captured.changed.push(event.value.clone());
        },
    );
    app.add_observer(
        |event: On<Md3TextSubmitted>, mut captured: ResMut<CapturedTextEvents>| {
            captured.submitted.push(event.value.clone());
        },
    );

    let entity = app.world_mut().spawn(Md3TextFieldState::new()).id();
    let mut field = Md3TextFieldState::new();
    let changed = field.insert_char(entity, 'h').expect("changed event");
    app.world_mut().trigger(changed);
    let submitted = field.submit(entity);
    app.world_mut().trigger(submitted);

    let captured = app.world().resource::<CapturedTextEvents>();
    assert_eq!(captured.changed, vec!["h".to_owned()]);
    assert_eq!(captured.submitted, vec!["h".to_owned()]);
}

#[test]
fn search_builder_supports_both_styles_and_the_expanded_view() {
    let bar = Md3Search::new()
        .style(Md3SearchStyle::Contained)
        .placeholder("Search fields")
        .build();
    assert_eq!(bar.style, Md3SearchStyle::Contained);
    assert!(!bar.style.is_divided());
    assert!(!bar.expanded);

    let view = Md3Search::new()
        .style(Md3SearchStyle::Divided)
        .query("docu")
        .expanded(true)
        .max_results(5)
        .build();
    assert_eq!(view.style, Md3SearchStyle::Divided);
    assert!(view.style.is_divided());
    assert!(view.expanded);
    assert_eq!(view.query, "docu");
    assert_eq!(view.cursor, 4);
    assert_eq!(view.max_results, Some(5));

    let disabled = Md3Search::new().disabled(true);
    assert!(disabled.is_disabled());
}

#[test]
fn search_filters_and_groups_suggestions_and_results() {
    let entity = Entity::PLACEHOLDER;
    let mut search = Md3Search::new()
        .query("do")
        .suggestions([
            Md3SearchItem::new("Documents").with_group("Files"),
            Md3SearchItem::new("Photos").with_group("Media"),
            Md3SearchItem::new("Downloads").with_group("Files"),
        ])
        .results([
            Md3SearchItem::new("Documents 1").with_value("r8"),
            Md3SearchItem::new("Documents 2").with_value("r9"),
            Md3SearchItem::new("Photos 12").with_value("f12"),
        ])
        .max_results(2)
        .build();

    let matches = search.filter_suggestions();
    assert_eq!(matches.len(), 2);
    assert_eq!(matches[0].label, "Documents");
    assert_eq!(matches[1].label, "Downloads");
    assert_eq!(matches[0].value, "Documents");

    let groups = search.grouped_suggestions();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].0, "Files");
    assert_eq!(groups[0].1.len(), 2);

    assert_eq!(search.filtered_results().len(), 2);
    assert_eq!(search.grouped_results().len(), 1);
    assert_eq!(search.grouped_results()[0].1.len(), 2);

    // Clearing the query returns every group in first-seen order.
    assert_matches!(search.set_query(entity, ""), Some(_));
    let all = search.grouped_suggestions();
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].0, "Files");
    assert_eq!(all[0].1.len(), 2);
    assert_eq!(all[1].0, "Media");
    assert_eq!(all[1].1.len(), 1);
}

#[test]
fn search_focus_does_not_expand_but_blur_collapses() {
    let mut search = Md3SearchState::new();
    assert!(!search.expanded);

    // Focus alone never opens (Flutter opens on tap/typing only).
    assert!(!search.set_focused(true));
    assert!(!search.expanded);

    assert!(search.apply_expanded(true));
    assert!(search.expanded);
    assert!(!search.set_focused(true));

    assert!(search.set_focused(false));
    assert!(!search.expanded);

    assert!(search.toggle_expanded());
    assert!(search.expanded);
    assert!(search.set_expanded(false));
    assert!(!search.expanded);
}

#[test]
fn search_query_editing_and_submit_report_events() {
    let entity = Entity::PLACEHOLDER;
    let mut search = Md3Search::new().query("car").build();

    let changed = search.insert_char(entity, 'd').expect("changed event");
    assert_eq!(changed.entity, entity);
    assert_eq!(changed.value, "card");
    assert_eq!(search.query, "card");

    assert_matches!(search.backspace(entity), Some(_));
    assert_eq!(search.query, "car");

    let submitted = search.submit(entity);
    assert_eq!(submitted.entity, entity);
    assert_eq!(submitted.value, "car");
    assert_eq!(search.selected_index, None);

    assert_matches!(search.clear(entity), Some(_));
    assert_eq!(search.query, "");
    assert_matches!(search.clear(entity), None);

    // Whitespace-only queries are treated as empty and match everything.
    let whitespace = Md3Search::new()
        .query("   ")
        .suggestions([Md3SearchItem::new("Archive"), Md3SearchItem::new("Photos")])
        .build();
    assert!(whitespace.is_query_empty());
    assert_eq!(whitespace.filter_suggestions().len(), 2);
}

#[test]
fn search_keyboard_selection_wraps_over_the_filtered_list() {
    let mut search = Md3SearchState::new();
    assert_eq!(search.select_next(3), Some(0));
    assert_eq!(search.select_next(3), Some(1));
    assert_eq!(search.select_previous(3), Some(0));
    assert_eq!(search.select_previous(3), Some(2));

    let entries = [
        Md3SearchItem::new("Documents"),
        Md3SearchItem::new("Downloads"),
        Md3SearchItem::new("Music"),
    ];
    let filtered: Vec<&Md3SearchItem> = entries.iter().collect();
    search.selected_index = Some(1);
    assert_eq!(search.selected_value(&filtered), Some("Downloads"));

    assert_eq!(search.select_next(0), None);
    assert_eq!(search.selected_value(&filtered), None);
}

/// `readOnly` is an independent state: the widget stays enabled and
/// focusable, only user mutations are blocked.
///
/// Flutter separates `TextField.readOnly` from `enabled: false`
/// (`text_field.dart:264, 523-529`).
#[test]
fn read_only_is_independent_from_disabled() {
    let read_only = Md3TextField::new("Locked").read_only(true);
    assert!(!read_only.is_disabled());
    let state = read_only.build();
    assert!(state.read_only);
    assert!(!state.is_error());

    let disabled = Md3TextField::new("Locked").disabled(true).build();
    assert!(!disabled.read_only);

    let search = Md3Search::new().read_only(true);
    assert!(!search.is_disabled());
    assert!(search.build().read_only);

    // Programmatic controller writes still work on a read-only state, exactly
    // like assigning a Flutter `TextEditingController` value.
    let entity = Entity::PLACEHOLDER;
    let mut field = Md3TextField::new("Locked").read_only(true).build();
    assert_matches!(field.insert_str(entity, "abc"), Some(_));
    assert_eq!(field.value, "abc");
}

/// Search cursor movement and forward delete mirror the text-field editing
/// primitives and stay on `UTF-8` boundaries.
#[test]
fn search_cursor_movement_and_forward_delete_use_char_boundaries() {
    let entity = Entity::PLACEHOLDER;
    let mut search = Md3Search::new().query("aéb").build();

    search.move_cursor_home();
    assert_eq!(search.cursor, 0);
    search.move_cursor_right();
    assert_eq!(search.cursor, 1);
    assert_matches!(search.delete_forward(entity), Some(_));
    assert_eq!(search.query, "ab");
    assert_eq!(search.cursor, 1);

    search.move_cursor_end();
    assert_eq!(search.cursor, 2);
    assert_matches!(search.delete_forward(entity), None);
    search.move_cursor_left();
    assert_eq!(search.cursor, 1);

    assert_matches!(search.insert_str(entity, "日x\n"), Some(_));
    assert_eq!(search.query, "a日xb");
    assert_eq!(search.cursor, "a日x".len());

    search.move_cursor_home();
    assert_eq!(search.cursor, 0);
    assert_matches!(search.insert_str(entity, ""), None);
    assert_eq!(search.query, "a日xb");
}

/// An explicit `.expanded(true)` pins the search view open: transient focus
/// changes may open an auto view, but only an explicit call closes a pinned one.
///
/// Flutter's `SearchAnchor` route stays open until it is dismissed; the gallery
/// relies on that when `AutoFocus` moves focus onto the native editor.
#[test]
fn explicit_search_expansion_survives_focus_loss() {
    let mut pinned = Md3Search::new().expanded(true).build();
    assert!(pinned.expanded);
    assert!(pinned.expand_pinned);
    assert!(!pinned.set_focused(true), "already expanded");
    assert!(!pinned.set_focused(false));
    assert!(pinned.expanded, "pinned view stays open after blur");
    assert!(pinned.set_expanded(false));
    assert!(!pinned.expanded);
    assert!(!pinned.expand_pinned);

    let mut auto = Md3Search::new().build();
    assert!(!auto.set_focused(true), "focus alone does not open");
    assert!(!auto.expanded);
    assert!(auto.apply_expanded(true));
    assert!(auto.expanded);
    assert!(auto.set_focused(false));
    assert!(!auto.expanded, "an unpinned view collapses on blur");
    assert!(!auto.expand_pinned);
}
