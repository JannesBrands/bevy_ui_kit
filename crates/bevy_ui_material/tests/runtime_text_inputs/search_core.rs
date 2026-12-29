use super::common::{
    children_of, component, find_text, hit_data, interaction, pointer, press_key,
    press_logical_key, search_state, settle, spawn_ui, test_app, tick, type_text,
};

use super::{
    EPSILON, blur, click_pointer, descendants, find_marked, focus, observe_text_changed,
    observe_text_submitted, with_search_state,
};

use std::assert_matches;

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, InputFocus};

use bevy::picking::events::PointerClick;

use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;

use bevy::color::Color;
use bevy::ui::{BackgroundColor, BorderRadius, Val};

use bevy::text::{EditableText, LetterSpacing};
use bevy_ui_material::components::text_inputs::{
    Md3Search, Md3SearchItem, Md3SearchPlaceholderText, Md3SearchQueryText, Md3SearchStyle,
    Md3SearchSuggestionButton, Md3SearchViewMotion, Md3SearchViewPanel,
};

use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing, Md3FocusTraversal};

use bevy_ui_material::{
    ElevationLevel, Md3SearchViewThemeData, Md3Theme, SemanticToken, ShapeSpec,
    ThemeBackgroundColor, ThemeElevation, ThemeTextColor,
};

/// A click on the search bar focuses the surface and opens the search view,
/// rendering the filtered suggestions. Blurring closes the view again.
///
/// Sources: `on_text_input_click` now calls `Md3SearchState::set_focused`,
/// which couples focus and expansion, and `sync_search_view_system` builds or
/// removes the view from the state. M3/Flutter: tapping a `SearchBar` opens the
/// SearchView (`search_anchor.dart`, `SearchBar.onTap`).
#[test]
fn search_click_expands_the_view_and_blur_collapses_it() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .placeholder("Search")
            .suggestions([
                Md3SearchItem::new("Documents"),
                Md3SearchItem::new("Downloads"),
            ])
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert_eq!(app.world().resource::<InputFocus>().get(), None);
    assert!(!search_state(&app, search).expanded);
    assert_eq!(
        children_of(&app, search).len(),
        1,
        "only the bar is rendered"
    );
    assert_matches!(find_marked::<Md3SearchViewPanel>(&app, search), None);

    let query_child = find_marked::<Md3SearchQueryText>(&app, search).expect("query text");
    assert_ne!(query_child, search);
    click_pointer(&mut app, query_child);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);

    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(query_child),
        "the click focuses the native query buffer"
    );
    assert!(search_state(&app, search).focused);
    assert!(
        search_state(&app, search).expanded,
        "the click observer couples focus to expansion"
    );
    assert!(interaction(&app, search).focused);
    // The search surface carries no focus ring for pointer or
    // keyboard focus (Flutter draws none on the search bar).
    assert!(
        app.world().get::<Md3FocusRing>(search).is_none(),
        "no focus ring component on the search bar"
    );
    app.world_mut().resource_mut::<Md3FocusTraversal>().order = vec![search];
    press_key(&mut app, KeyCode::Tab);
    assert!(
        app.world().get::<Md3FocusRing>(search).is_none(),
        "keyboard traversal paints no ring on the search bar"
    );
    assert_eq!(
        children_of(&app, search).len(),
        2,
        "the search view panel is created"
    );
    assert_matches!(find_marked::<Md3SearchViewPanel>(&app, search), Some(_));
    assert_matches!(find_text(&app, search, "Documents"), Some(_));
    assert_matches!(find_text(&app, search, "Downloads"), Some(_));

    let a11y = component::<Md3A11yMeta>(&app, search);
    assert_eq!(a11y.role, Md3A11yRole::SearchBox);
    assert_eq!(a11y.label.as_deref(), Some("Search"));
    assert!(!a11y.disabled);
    assert_eq!(a11y.expanded, Some(true));

    // Let the 600 ms push transition finish first: the pop below then runs from
    // a fully open panel, the way a user dismisses a view they have seen.
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(250));
    }
    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("open panel");
    assert!(!component::<Md3SearchViewMotion>(&app, panel).is_closing());

    blur(&mut app);
    assert!(!search_state(&app, search).focused);
    assert!(
        !search_state(&app, search).expanded,
        "blur closes the search view"
    );
    assert!(!interaction(&app, search).focused);
    assert!(app.world().get::<Md3FocusRing>(search).is_none());
    // Flutter pops the `SearchView` route over `_kOpenViewDuration` (600 ms);
    // the panel stays mounted while its close transition runs and is removed
    // once the progress reaches zero.
    assert_eq!(
        children_of(&app, search).len(),
        2,
        "the closing panel stays mounted during the pop transition"
    );
    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("closing panel");
    assert!(component::<Md3SearchViewMotion>(&app, panel).is_closing());
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(250));
    }
    assert_eq!(
        children_of(&app, search).len(),
        1,
        "the panel is removed at the end of the close transition"
    );
    assert_matches!(find_text(&app, search, "Documents"), None);
    assert_eq!(component::<Md3A11yMeta>(&app, search).expanded, Some(false));
}

/// Clicking a suggestion row commits its value, closes the view, and emits the
/// change and submit events.
#[test]
fn search_suggestion_row_click_commits_the_item() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .expanded(true)
            .suggestions([
                Md3SearchItem::new("Documents").with_value("document-1"),
                Md3SearchItem::new("Downloads"),
            ])
            .spawn(parent, theme)
    });
    settle(&mut app);

    let submitted = observe_text_submitted(&mut app, search);
    let row = descendants(&app, search)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3SearchSuggestionButton>()
                .is_some_and(|button| button.value == "document-1")
        })
        .expect("Documents suggestion row");

    // Trigger only the click: the panel is rebuilt and the row despawned in the
    // following frame, so a separate release event would target a dead entity.
    app.world_mut().trigger(PointerClick {
        entity: row,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::ZERO,
        count: 1,
    });
    tick(&mut app, Duration::ZERO);

    let state = search_state(&app, search);
    assert_eq!(state.query, "document-1", "the row value is committed");
    assert!(!state.expanded, "selecting a suggestion closes the view");
    assert_eq!(state.selected_index, None);
    assert_eq!(
        *submitted.lock().expect("submit log"),
        vec!["document-1"],
        "selecting a suggestion submits it"
    );
    assert_matches!(find_marked::<Md3SearchViewPanel>(&app, search), Some(_));
    assert!(
        component::<Md3SearchViewMotion>(
            &app,
            find_marked::<Md3SearchViewPanel>(&app, search).expect("closing panel")
        )
        .is_closing()
    );
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(250));
    }
    assert_matches!(find_marked::<Md3SearchViewPanel>(&app, search), None);
}

/// Pressing `Enter` after arrow-key navigation commits the highlighted option
/// instead of the typed query.
#[test]
fn search_enter_commits_the_highlighted_option() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .suggestions([
                Md3SearchItem::new("Documents"),
                Md3SearchItem::new("Downloads").with_value("downloads"),
            ])
            .spawn(parent, theme)
    });
    settle(&mut app);
    let submitted = observe_text_submitted(&mut app, search);
    click_pointer(&mut app, search);

    press_logical_key(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    press_logical_key(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(search_state(&app, search).selected_index, Some(1));
    press_logical_key(&mut app, KeyCode::Enter, Key::Enter);

    let state = search_state(&app, search);
    assert_eq!(state.query, "downloads", "Enter commits the selected value");
    assert!(!state.expanded, "committing closes the view");
    assert_eq!(
        *submitted.lock().expect("submit log"),
        vec!["downloads"],
        "the committed option is submitted"
    );
}

/// Search query typing filters suggestions, arrow keys move the highlight,
/// `Delete`/`Home`/`End` edit the query cursor, `Escape` closes the view, and
/// `Enter` submits.
///
/// Sources: `handle_search_key` routes `ArrowDown`/`ArrowUp` into
/// `select_next`/`select_previous`, `Delete` into `delete_forward`, and
/// `Escape` into `set_expanded(false)`. Flutter parity:
/// `test/autocomplete_test.dart` "keyboard navigation of the options properly
/// highlights the option" and `SearchAnchor`'s view dismissal.
#[test]
fn search_keyboard_navigates_options_edits_and_closes_with_escape() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .suggestions([
                Md3SearchItem::new("Documents").with_group("Files"),
                Md3SearchItem::new("Photos").with_group("Media"),
                Md3SearchItem::new("Downloads").with_group("Files"),
            ])
            .spawn(parent, theme)
    });
    settle(&mut app);

    let changed = observe_text_changed(&mut app, search);
    let submitted = observe_text_submitted(&mut app, search);
    click_pointer(&mut app, search);
    assert!(search_state(&app, search).expanded);

    type_text(&mut app, "do");
    assert_eq!(search_state(&app, search).query, "do");
    assert_eq!(
        *changed.lock().expect("text log"),
        vec!["d", "do"],
        "the search emits one change event per character"
    );
    let state = search_state(&app, search);
    let matches = state.filter_suggestions();
    let labels: Vec<&str> = matches.iter().map(|item| item.label.as_str()).collect();
    assert_eq!(labels, ["Documents", "Downloads"]);
    let groups = state.grouped_suggestions();
    assert_eq!(groups.len(), 1, "both matches share the Files group");
    assert_eq!(groups[0].0, "Files");
    assert_eq!(groups[0].1.len(), 2);

    // `ArrowDown` highlights the first filtered option and wraps around.
    press_logical_key(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(search_state(&app, search).selected_index, Some(0));
    assert_eq!(
        component::<ThemeTextColor>(
            &app,
            find_text(&app, search, "Documents").expect("selected suggestion")
        )
        .0,
        SemanticToken::Primary,
        "the highlighted option is painted with the selected role"
    );
    press_logical_key(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(search_state(&app, search).selected_index, Some(1));
    press_logical_key(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(
        search_state(&app, search).selected_index,
        Some(0),
        "ArrowDown wraps"
    );
    press_logical_key(&mut app, KeyCode::ArrowUp, Key::ArrowUp);
    assert_eq!(
        search_state(&app, search).selected_index,
        Some(1),
        "ArrowUp wraps backwards"
    );

    // `Home` + `Delete` edits the query in the search bar as well.
    press_logical_key(&mut app, KeyCode::Home, Key::Home);
    assert_eq!(search_state(&app, search).cursor, 0);
    press_logical_key(&mut app, KeyCode::Delete, Key::Delete);
    assert_eq!(search_state(&app, search).query, "o");
    assert_eq!(search_state(&app, search).selected_index, None);

    // `Escape` closes the view without losing focus.
    press_logical_key(&mut app, KeyCode::Escape, Key::Escape);
    assert!(!search_state(&app, search).expanded);
    assert!(search_state(&app, search).focused);
    assert_eq!(
        children_of(&app, search).len(),
        2,
        "the panel keeps running its close transition"
    );
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(250));
    }
    assert_eq!(children_of(&app, search).len(), 1);
    assert_matches!(find_marked::<Md3SearchViewPanel>(&app, search), None);

    // Enter submits the current query.
    press_logical_key(&mut app, KeyCode::Enter, Key::Enter);
    assert_eq!(
        *submitted.lock().expect("submit log"),
        vec!["o"],
        "Enter emits Md3TextSubmitted with the query"
    );
    assert_eq!(search_state(&app, search).selected_index, None);

    // Backspace shortens the query and re-filters once the view is reopened.
    press_logical_key(&mut app, KeyCode::End, Key::End);
    press_logical_key(&mut app, KeyCode::Backspace, Key::Backspace);
    assert_eq!(search_state(&app, search).query, "");
    assert!(
        search_state(&app, search)
            .filter_suggestions()
            .iter()
            .any(|item| item.label == "Documents")
    );
}

/// A read-only search bar opens its view and navigates, but rejects query
/// mutations; ESC still closes it.
#[test]
fn read_only_search_navigates_but_blocks_query_mutation() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .query("do")
            .read_only(true)
            .suggestions([
                Md3SearchItem::new("Documents"),
                Md3SearchItem::new("Downloads"),
            ])
            .spawn(parent, theme)
    });
    settle(&mut app);
    assert!(search_state(&app, search).read_only);

    click_pointer(&mut app, search);
    assert!(search_state(&app, search).expanded);

    let changes = observe_text_changed(&mut app, search);
    type_text(&mut app, "xy");
    press_logical_key(&mut app, KeyCode::Backspace, Key::Backspace);
    press_logical_key(&mut app, KeyCode::Delete, Key::Delete);
    assert_eq!(search_state(&app, search).query, "do");
    assert!(changes.lock().expect("text log").is_empty());

    press_logical_key(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(search_state(&app, search).selected_index, Some(0));
    press_logical_key(&mut app, KeyCode::Escape, Key::Escape);
    assert!(!search_state(&app, search).expanded);
}

/// The search view is rebuilt from state: expanding, collapsing, filtering,
/// rendering results, and changing the highlight all update the panel.
///
/// Sources: `sync_search_view_system` reconciles the panel against
/// `Md3SearchState`, replacing the former static spawn-time copy. Flutter
/// builds its `SearchView` from `SearchAnchor` state on every frame
/// (`search_anchor.dart:203, 690`); results render after the suggestions.
#[test]
fn search_view_rebuilds_from_state_and_renders_results() {
    let mut app = test_app();
    let contained = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .query("do")
            .expanded(true)
            .suggestions([
                Md3SearchItem::new("Documents").with_group("Files"),
                Md3SearchItem::new("Photos").with_group("Media"),
                Md3SearchItem::new("Downloads").with_group("Files"),
            ])
            .results([
                Md3SearchItem::new("Documents 1").with_group("Results"),
                Md3SearchItem::new("Photos 12").with_group("Results"),
            ])
            .spawn(parent, theme)
    });
    let divided = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .style(Md3SearchStyle::Divided)
            .expanded(true)
            .suggestions([Md3SearchItem::new("Documents")])
            .spawn(parent, theme)
    });
    settle(&mut app);

    let bar = children_of(&app, contained)[0];
    // WP-9 (N-33): elevation lives on the bar container, not the root.
    assert!(
        app.world()
            .entity(contained)
            .get::<ThemeElevation>()
            .is_none(),
        "column root carries no elevation"
    );
    assert_eq!(
        component::<ThemeElevation>(&app, bar).level,
        ElevationLevel::Level3,
        "the search bar sits on M3 elevation level 3"
    );
    assert_eq!(
        component::<Node>(&app, bar).border_radius,
        BorderRadius::all(Val::Px(28.0))
    );

    let panel = find_marked::<Md3SearchViewPanel>(&app, contained).expect("search panel");
    assert_eq!(
        component::<ThemeBackgroundColor>(&app, panel).0,
        SemanticToken::SurfaceContainerHigh
    );
    // WP-9 (N-34): panel minimum 240 dp, default cap 560 dp.
    assert_eq!(component::<Node>(&app, panel).min_height, Val::Px(240.0));
    assert_eq!(component::<Node>(&app, panel).max_height, Val::Px(560.0));
    let heading = find_text(&app, panel, "Files").expect("group heading");
    assert_eq!(
        component::<ThemeTextColor>(&app, heading).0,
        SemanticToken::OnSurfaceVariant
    );
    assert_matches!(find_text(&app, panel, "Documents"), Some(_));
    assert_matches!(find_text(&app, panel, "Downloads"), Some(_));
    assert!(
        find_text(&app, panel, "Photos").is_none(),
        "the query filters suggestions by label"
    );
    assert!(
        find_text(&app, panel, "Photos 12").is_none(),
        "a non-matching result stays hidden"
    );

    // Matching results are rendered after the suggestions.
    assert_matches!(find_text(&app, panel, "Documents 1"), Some(_));
    assert_eq!(
        component::<ThemeTextColor>(&app, find_text(&app, panel, "Documents 1").expect("result")).0,
        SemanticToken::OnSurface
    );

    // Collapsing keeps the panel mounted for the 600 ms pop transition, then
    // removes it; re-expanding pushes the view again.
    with_search_state(&mut app, contained, |state| {
        let _ = state.set_expanded(false);
    });
    tick(&mut app, Duration::ZERO);
    assert!(
        find_marked::<Md3SearchViewPanel>(&app, contained).is_some(),
        "the closing panel is still mounted"
    );
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(250));
    }
    assert_matches!(find_marked::<Md3SearchViewPanel>(&app, contained), None);
    assert_eq!(children_of(&app, contained).len(), 1);
    with_search_state(&mut app, contained, |state| {
        let _ = state.set_expanded(true);
    });
    tick(&mut app, Duration::ZERO);
    let reopened = find_marked::<Md3SearchViewPanel>(&app, contained).expect("reopened panel");
    assert_eq!(
        component::<Md3SearchViewMotion>(&app, reopened).progress(),
        0.0,
        "a fresh open replays the push transition"
    );
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::from_millis(200));
    let progress = component::<Md3SearchViewMotion>(
        &app,
        find_marked::<Md3SearchViewPanel>(&app, contained).expect("search panel"),
    )
    .progress();
    assert!(
        (progress - 1.0).abs() < EPSILON,
        "the 600 ms push completes, got {progress}"
    );

    // A query change rebuilds the filtered content.
    let field_entity = Entity::PLACEHOLDER;
    with_search_state(&mut app, contained, |state| {
        let _ = state.set_query(field_entity, "photo");
    });
    tick(&mut app, Duration::ZERO);
    let panel = find_marked::<Md3SearchViewPanel>(&app, contained).expect("search panel");
    assert_matches!(find_text(&app, panel, "Photos"), Some(_));
    assert_matches!(find_text(&app, panel, "Photos 12"), Some(_));
    assert_matches!(find_text(&app, panel, "Documents"), None);

    // The divided style keeps its lower container after a rebuild.
    let divided_panel = find_marked::<Md3SearchViewPanel>(&app, divided).expect("divided panel");
    assert_eq!(
        component::<ThemeBackgroundColor>(&app, divided_panel).0,
        SemanticToken::SurfaceContainerLow,
        "the divided view keeps its lower container"
    );
    // An explicit collapse also unpins the view, so the following focus open
    // is transient again (`Md3SearchState::set_expanded`).
    with_search_state(&mut app, divided, |state| {
        let _ = state.set_expanded(false);
    });
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(250));
    }
    assert_matches!(find_marked::<Md3SearchViewPanel>(&app, divided), None);

    // A tap opens and blur closes the view through the state machine.
    click_pointer(&mut app, divided);
    assert!(search_state(&app, divided).expanded);
    tick(&mut app, Duration::ZERO);
    let divided_panel = find_marked::<Md3SearchViewPanel>(&app, divided).expect("divided panel");
    assert_eq!(
        component::<ThemeBackgroundColor>(&app, divided_panel).0,
        SemanticToken::SurfaceContainerLow
    );
    blur(&mut app);
    assert!(!search_state(&app, divided).expanded);
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(250));
    }
    assert_matches!(find_marked::<Md3SearchViewPanel>(&app, divided), None);
}

/// Typing in the query recycles the search-view panel in place
/// (`sync_search_view_system` reuses the panel and its rows by slot
/// index when the query changes). When keyboard focus sits on a
/// suggestion row, the recycled row keeps its entity and focus:
/// keys keep editing through `resolve_edit_owner`'s ancestor walk only while
/// focus stays inside the search subtree.
#[test]
fn search_view_rebuild_preserves_row_focus() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .expanded(true)
            .suggestions([
                Md3SearchItem::new("Alpha"),
                Md3SearchItem::new("Alpine"),
                Md3SearchItem::new("Beta"),
            ])
            .spawn(parent, theme)
    });
    settle(&mut app);

    let row_for = |app: &App, value: &str| {
        let panel = find_marked::<Md3SearchViewPanel>(app, search).expect("open panel");
        descendants(app, panel)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Md3SearchSuggestionButton>(*entity)
                    .is_some_and(|button| button.value == value)
            })
            .expect("suggestion row")
    };

    let panel_before = find_marked::<Md3SearchViewPanel>(&app, search).expect("open panel");
    let row_before = row_for(&app, "Alpine");
    focus(&mut app, row_before, FocusCause::Navigated);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(row_before),
        "focus sits on the Alpine row before typing"
    );

    // Type a query that keeps the Alpine row in the rebuilt panel.
    type_text(&mut app, "al");
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);

    let panel_after = find_marked::<Md3SearchViewPanel>(&app, search).expect("rebuilt panel");
    assert_eq!(
        panel_after, panel_before,
        "the query change recycles the same panel in place"
    );
    assert_eq!(
        search_state(&app, search).query,
        "al",
        "typing reached the search state through the row focus"
    );
    let row_after = row_for(&app, "Alpine");
    assert_eq!(
        row_after, row_before,
        "the recycled panel retains the Alpine row entity by slot index"
    );
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(row_after),
        "focus survives the rebuild on the retained Alpine row"
    );
}

/// Returns the panel's `(ThemeBackgroundColor token, BackgroundColor)` pair.
fn panel_background(app: &App, search: Entity) -> (SemanticToken, Color) {
    let panel = find_marked::<Md3SearchViewPanel>(app, search).expect("open panel");
    (
        component::<ThemeBackgroundColor>(app, panel).0,
        component::<BackgroundColor>(app, panel).0,
    )
}

/// A background/elevation/shape set through `Md3Theme::search_view_theme`
/// paints the spawned panel and survives a typed-query content update
/// (issue #34); a runtime edit of the stamped state theme is picked
/// up by the next content update.
#[test]
fn search_view_theme_background_survives_typed_query_update() {
    let mut app = test_app();
    app.world_mut().resource_mut::<Md3Theme>().search_view_theme = Some(Md3SearchViewThemeData {
        background_color: Some(SemanticToken::TertiaryContainer),
        elevation: Some(ElevationLevel::Level1),
        shape: Some(ShapeSpec::symmetrical(12.0)),
    });
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .expanded(true)
            .suggestions([
                Md3SearchItem::new("Alpha"),
                Md3SearchItem::new("Alpine"),
                Md3SearchItem::new("Beta"),
            ])
            .spawn(parent, theme)
    });
    settle(&mut app);

    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("open panel");
    assert_eq!(
        panel_background(&app, search),
        (
            SemanticToken::TertiaryContainer,
            scheme.color(SemanticToken::TertiaryContainer)
        ),
        "spawn paints the themed background"
    );
    assert_eq!(
        component::<ThemeElevation>(&app, panel).level,
        ElevationLevel::Level1
    );
    assert_eq!(
        component::<Node>(&app, panel).border_radius,
        BorderRadius::all(Val::Px(12.0))
    );

    click_pointer(&mut app, search);
    type_text(&mut app, "al");
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        search_state(&app, search).query,
        "al",
        "typing edits the query"
    );

    let panel_after = find_marked::<Md3SearchViewPanel>(&app, search).expect("rebuilt panel");
    assert_eq!(panel_after, panel, "the update recycles the same panel");
    assert_eq!(
        panel_background(&app, search),
        (
            SemanticToken::TertiaryContainer,
            scheme.color(SemanticToken::TertiaryContainer)
        ),
        "the themed background survives the typed-query update"
    );
    assert_eq!(
        component::<ThemeElevation>(&app, panel_after).level,
        ElevationLevel::Level1,
        "the themed elevation survives the update"
    );
    assert_eq!(
        component::<Node>(&app, panel_after).border_radius,
        BorderRadius::all(Val::Px(12.0)),
        "the themed shape survives the update"
    );

    // A runtime edit of the stamped state theme lands on the next
    // content update, like a rebuild. (The spawn-time stamp snapshots
    // the `Md3Theme` value, so the state is the runtime-editable copy.)
    with_search_state(&mut app, search, |state| {
        state.view_theme_data = Some(Md3SearchViewThemeData {
            background_color: Some(SemanticToken::SecondaryContainer),
            elevation: Some(ElevationLevel::Level5),
            shape: Some(ShapeSpec::symmetrical(4.0)),
        });
        let _ = state.set_query(Entity::PLACEHOLDER, "alp");
    });
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        panel_background(&app, search),
        (
            SemanticToken::SecondaryContainer,
            scheme.color(SemanticToken::SecondaryContainer)
        ),
        "the edited state-theme background replaces the spawned one"
    );
    assert_eq!(
        component::<ThemeElevation>(&app, panel_after).level,
        ElevationLevel::Level5,
        "the edited state-theme elevation replaces the spawned one"
    );
    assert_eq!(
        component::<Node>(&app, panel_after).border_radius,
        BorderRadius::all(Val::Px(4.0)),
        "the edited state-theme shape replaces the spawned one"
    );
}

/// A per-widget `view_theme_data` background wins over
/// `Md3Theme::search_view_theme` and survives a typed-query update.
#[test]
fn search_view_widget_theme_background_survives_typed_query_update() {
    let mut app = test_app();
    app.world_mut().resource_mut::<Md3Theme>().search_view_theme = Some(Md3SearchViewThemeData {
        background_color: Some(SemanticToken::TertiaryContainer),
        elevation: None,
        shape: None,
    });
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .expanded(true)
            .view_theme_data(Md3SearchViewThemeData {
                background_color: Some(SemanticToken::SecondaryContainer),
                elevation: Some(ElevationLevel::Level2),
                shape: None,
            })
            .suggestions([
                Md3SearchItem::new("Alpha"),
                Md3SearchItem::new("Alpine"),
                Md3SearchItem::new("Beta"),
            ])
            .spawn(parent, theme)
    });
    settle(&mut app);
    assert_eq!(
        panel_background(&app, search),
        (
            SemanticToken::SecondaryContainer,
            scheme.color(SemanticToken::SecondaryContainer)
        ),
        "spawn paints the per-widget background over the theme"
    );

    click_pointer(&mut app, search);
    type_text(&mut app, "al");
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        search_state(&app, search).query,
        "al",
        "typing edits the query"
    );
    assert_eq!(
        panel_background(&app, search),
        (
            SemanticToken::SecondaryContainer,
            scheme.color(SemanticToken::SecondaryContainer)
        ),
        "the per-widget background survives the typed-query update"
    );
    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("rebuilt panel");
    assert_eq!(
        component::<ThemeElevation>(&app, panel).level,
        ElevationLevel::Level2,
        "the per-widget elevation survives the update"
    );
}

/// Without any view theme the contained default (`surfaceContainerHigh`,
/// elevation level 3) is unchanged by a typed-query update.
#[test]
fn search_view_default_background_survives_typed_query_update() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .expanded(true)
            .suggestions([
                Md3SearchItem::new("Alpha"),
                Md3SearchItem::new("Alpine"),
                Md3SearchItem::new("Beta"),
            ])
            .spawn(parent, theme)
    });
    settle(&mut app);
    assert_eq!(
        panel_background(&app, search),
        (
            SemanticToken::SurfaceContainerHigh,
            scheme.color(SemanticToken::SurfaceContainerHigh)
        ),
        "spawn paints the contained default background"
    );

    click_pointer(&mut app, search);
    type_text(&mut app, "al");
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        search_state(&app, search).query,
        "al",
        "typing edits the query"
    );
    assert_eq!(
        panel_background(&app, search),
        (
            SemanticToken::SurfaceContainerHigh,
            scheme.color(SemanticToken::SurfaceContainerHigh)
        ),
        "the default background survives the typed-query update"
    );
    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("rebuilt panel");
    assert_eq!(
        component::<ThemeElevation>(&app, panel).level,
        ElevationLevel::Level3,
        "the default contained elevation is unchanged"
    );
}

/// The typed query in the open view's header paints `onSurface`
/// like the closed bar's query (the header `SearchBar` text style
/// resolves through the same content role), not the placeholder
/// `onSurfaceVariant` it spawned with while empty. The editor
/// subtree lives under the panel while expanded, so the visual
/// sync must paint the panel root as well as the bar root.
#[test]
fn expanded_search_query_text_paints_on_surface() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new().full_screen(true).spawn(parent, theme)
    });
    settle(&mut app);
    click_pointer(&mut app, search);
    settle(&mut app);
    type_text(&mut app, "Ada");
    settle(&mut app);
    // The editor lives in the panel subspace while expanded, so the
    // query text is found globally rather than under the search root.
    let query = {
        let mut query_query = app
            .world_mut()
            .query_filtered::<Entity, bevy::ecs::query::With<Md3SearchQueryText>>();
        query_query.iter(app.world()).next().expect("query text")
    };
    assert_eq!(
        component::<ThemeTextColor>(&app, query).0,
        SemanticToken::OnSurface,
        "expanded query text token is onSurface once typed"
    );
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    assert_eq!(
        component::<bevy::text::TextColor>(&app, query).0,
        scheme.color(SemanticToken::OnSurface),
        "expanded query glyphs paint the onSurface colour"
    );
}

/// While the editor lives in the view header, a plain copy of the
/// query stands in the bar slot (Flutter renders the bar's and the
/// view's text fields simultaneously during the transition), fading
/// with the anchor in both directions and despawning when the
/// editor returns. The copy carries no a11y metadata, so the query
/// is never exposed twice.
#[test]
fn bar_text_copy_mirrors_query_while_editor_is_in_header() {
    use bevy::picking::Pickable;

    use bevy_ui_material::components::text_inputs::Md3SearchBarTextCopy;

    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new().query("Ada").spawn(parent, theme)
    });
    settle(&mut app);
    let copy_root = |app: &mut App| {
        let mut query = app
            .world_mut()
            .query_filtered::<Entity, bevy::ecs::query::With<Md3SearchBarTextCopy>>();
        query.iter(app.world()).next()
    };
    assert!(copy_root(&mut app).is_none(), "no copy while collapsed");

    click_pointer(&mut app, search);
    tick(&mut app, Duration::from_millis(600));
    let copy = copy_root(&mut app).expect("bar text copy while open");
    let text_entity = children_of(&app, copy)[0];
    assert_eq!(
        component::<bevy::ui::widget::Text>(&app, text_entity).0,
        "Ada"
    );
    assert!(
        app.world().get::<Md3A11yMeta>(copy).is_none()
            && app.world().get::<Md3A11yMeta>(text_entity).is_none(),
        "the copy must not reach accessibility twice"
    );
    assert_eq!(
        app.world().get::<Pickable>(text_entity).copied(),
        Some(Pickable::IGNORE),
        "the copy text is not pickable"
    );
    let settled_alpha = component::<bevy_ui_material::ThemeColorAlpha>(&app, text_entity).0;
    assert!(
        settled_alpha.abs() < EPSILON,
        "copy faded out with the anchor while open, got {settled_alpha}"
    );

    with_search_state(&mut app, search, |state| {
        let _ = state.set_expanded(false);
    });
    tick(&mut app, Duration::from_millis(100));
    let closing_alpha = component::<bevy_ui_material::ThemeColorAlpha>(&app, text_entity).0;
    assert!(
        (closing_alpha - 100.0 / 150.0).abs() < 0.05,
        "copy fades in with the anchor while closing, got {closing_alpha}"
    );
    assert_eq!(
        component::<bevy::ui::widget::Text>(&app, text_entity).0,
        "Ada"
    );

    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(250));
    assert!(
        copy_root(&mut app).is_none(),
        "copy despawns when the editor returns to the bar"
    );
}

/// The search query and its hint carry the `bodyLarge` tracking
/// (0.5 sp, `typography.dart:2109`; both styles default to
/// `bodyLarge`, `search_anchor.dart:1903-1908`), on the spans and
/// seeded into the native editor buffer, whose style sync never
/// reads the `LetterSpacing` component (same seam as the text
/// field's value).
#[test]
fn search_query_and_hint_carry_body_large_tracking() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .query("Ada")
            .placeholder("Search")
            .spawn(parent, theme)
    });
    settle(&mut app);

    let query = find_marked::<Md3SearchQueryText>(&app, search).expect("query text");
    assert_eq!(
        app.world().get::<LetterSpacing>(query),
        Some(&LetterSpacing::Px(0.5)),
        "query span tracking"
    );
    let placeholder =
        find_marked::<Md3SearchPlaceholderText>(&app, search).expect("placeholder text");
    assert_eq!(
        app.world().get::<LetterSpacing>(placeholder),
        Some(&LetterSpacing::Px(0.5)),
        "hint span tracking"
    );
    let mut editable = component::<EditableText>(&app, query);
    let styles = format!("{:?}", editable.editor_mut().edit_styles());
    assert!(
        styles.contains("LetterSpacing(0.5)"),
        "editor styles carry the bodyLarge tracking: {styles}"
    );
}
