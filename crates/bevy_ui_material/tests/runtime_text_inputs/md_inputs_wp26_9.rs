//! md-inputs WP-26-9 search acceptance tests (MAT-20): the panel
//! as a portal overlay, the host `suggestionsBuilder`, and the
//! `SearchController` open/close aliases.

use super::common::{children_of, search_state, settle, spawn_ui, test_app};
use super::find_marked;

use std::sync::{Arc, Mutex};

use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::prelude::Text;
use bevy::ui::{GlobalZIndex, Node, PositionType};
use bevy_ui_foundation::OverlayPortal;

use bevy_ui_material::components::text_inputs::{
    Md3Search, Md3SearchItem, Md3SearchState, Md3SearchSuggestionButton, Md3SearchViewPanel,
};
use bevy_ui_material::core::events::{Md3SearchViewClosed, Md3SearchViewOpened};

/// Host builder: case-insensitive contains, reverse document order
/// (the exact opposite of the nucleo ranking for these inputs).
fn host_reverse(query: &str, items: &[Md3SearchItem]) -> Vec<usize> {
    let needle = query.trim().to_lowercase();
    let mut indices: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.label.to_lowercase().contains(&needle))
        .map(|(index, _)| index)
        .collect();
    indices.reverse();
    indices
}

fn weird_indices(_query: &str, _items: &[Md3SearchItem]) -> Vec<usize> {
    vec![2, 0, 2, 99, 1]
}

/// MAT-20: a statically expanded search spawns its panel as an
/// absolutely positioned `OverlayPortal` anchored to the search
/// root, like the `Md3Menu` panels (Flutter's `SearchView` route
/// overlays instead of pushing content down,
/// `search_anchor.dart:180-181`).
#[test]
fn search_panel_is_a_portal_overlay() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .full_screen(false)
            .expanded(true)
            .suggestions([Md3SearchItem::new("Documents")])
            .spawn(parent, theme)
    });
    settle(&mut app);

    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("panel spawned");
    let node = app.world().get::<Node>(panel).expect("panel node");
    assert_eq!(
        node.position_type,
        PositionType::Absolute,
        "the panel is out of flow (overlay, not inline)"
    );
    let portal = app
        .world()
        .get::<OverlayPortal>(panel)
        .expect("panel portal");
    assert_eq!(portal.anchor, Some(search), "anchored to the search root");
    assert!(portal.open, "portal open while the panel exists");
    assert!(
        portal.anchor_placement.is_some(),
        "below-anchor placement is set"
    );
    assert!(
        app.world().get::<GlobalZIndex>(panel).is_some(),
        "the panel lifts above following siblings"
    );
}

/// MAT-20: runtime opens spawn the portal panel and announce
/// `Md3SearchViewOpened`; closing announces `Md3SearchViewClosed`.
#[test]
fn search_runtime_open_close_announce_and_portal() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .full_screen(false)
            .suggestions([Md3SearchItem::new("Documents")])
            .spawn(parent, theme)
    });
    settle(&mut app);
    assert!(find_marked::<Md3SearchViewPanel>(&app, search).is_none());

    let opened: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let closed: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let opened_sink = Arc::clone(&opened);
    let closed_sink = Arc::clone(&closed);
    app.world_mut()
        .entity_mut(search)
        .observe(move |event: On<Md3SearchViewOpened>| {
            opened_sink.lock().expect("opened log").push(event.entity);
        })
        .observe(move |event: On<Md3SearchViewClosed>| {
            closed_sink.lock().expect("closed log").push(event.entity);
        });

    let opened_now = app
        .world_mut()
        .get_mut::<Md3SearchState>(search)
        .expect("search state")
        .open_view();
    assert!(opened_now);
    app.update();
    app.update();

    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("panel after open");
    let portal = app.world().get::<OverlayPortal>(panel).expect("portal");
    assert_eq!(portal.anchor, Some(search));
    assert_eq!(
        *opened.lock().expect("opened log"),
        vec![search],
        "exactly one Opened per closed→open edge"
    );

    let closed_now = app
        .world_mut()
        .get_mut::<Md3SearchState>(search)
        .expect("search state")
        .close_view();
    assert!(closed_now);
    app.update();
    assert_eq!(
        *closed.lock().expect("closed log"),
        vec![search],
        "exactly one Closed per open→closed edge"
    );
}

/// MAT-20: the host `suggestionsBuilder` replaces the internal
/// ranking — host order reaches the panel unchanged
/// (`search_anchor.dart:404`).
#[test]
fn search_host_suggestions_builder_drives_panel_order() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .full_screen(false)
            .expanded(true)
            .query("o")
            .suggestions([
                Md3SearchItem::new("Documents"),
                Md3SearchItem::new("Photos"),
                Md3SearchItem::new("Music"),
            ])
            .suggestions_callback(host_reverse)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let state = search_state(&app, search);
    let labels: Vec<&str> = state
        .filter_suggestions()
        .iter()
        .map(|item| item.label.as_str())
        .collect();
    assert_eq!(
        labels,
        vec!["Photos", "Documents"],
        "host order wins over nucleo ranking (Music has no 'o')"
    );

    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("panel");
    // Only suggestion-row texts count (the header row ahead of the
    // rows carries its own glyphs and query text).
    let mut texts: Vec<String> = Vec::new();
    let mut stack: Vec<(Entity, bool)> = children_of(&app, panel)
        .into_iter()
        .map(|entity| (entity, false))
        .collect();
    stack.reverse();
    while let Some((entity, in_row)) = stack.pop() {
        let in_row = in_row
            || app
                .world()
                .get::<Md3SearchSuggestionButton>(entity)
                .is_some();
        if in_row && let Some(text) = app.world().get::<Text>(entity) {
            texts.push(text.0.clone());
        }
        let mut kids: Vec<(Entity, bool)> = children_of(&app, entity)
            .into_iter()
            .map(|kid| (kid, in_row))
            .collect();
        kids.reverse();
        stack.extend(kids);
    }
    assert_eq!(
        texts,
        vec!["Photos".to_owned(), "Documents".to_owned()],
        "panel rows render in host-builder order"
    );
}

/// MAT-20: out-of-range and duplicate builder indices are dropped,
/// keeping the first occurrence (state-level contract).
#[test]
fn search_host_builder_indices_are_sanitised() {
    let state = Md3Search::new()
        .query("x")
        .suggestions([
            Md3SearchItem::new("Alpha"),
            Md3SearchItem::new("Beta"),
            Md3SearchItem::new("Gamma"),
        ])
        .suggestions_callback(weird_indices)
        .build();
    let labels: Vec<&str> = state
        .filter_suggestions()
        .iter()
        .map(|item| item.label.as_str())
        .collect();
    assert_eq!(labels, vec!["Gamma", "Alpha", "Beta"]);
}

/// MAT-20/F05: `SearchController` aliases — `open_view` pins open,
/// `close_view_with_selected_text` adopts the text and closes
/// (`search_anchor.dart:1349-1361`).
#[test]
fn search_open_close_view_controller_aliases() {
    let entity = Entity::PLACEHOLDER;
    let mut state = Md3Search::new().query("Pho").build();
    assert!(!state.expanded);

    assert!(state.open_view());
    assert!(state.expanded && state.expand_pinned, "open pins the view");
    assert!(!state.open_view(), "second open is a no-op");

    let changed = state.close_view_with_selected_text(entity, Some("Photos"));
    assert_eq!(
        changed.map(|event| event.value),
        Some("Photos".to_owned()),
        "adopting the selected text reports the change"
    );
    assert_eq!(state.query, "Photos");
    assert!(!state.expanded, "closeView closes after adopting text");

    assert!(!state.close_view(), "closing a closed view is a no-op");
    assert_eq!(
        state.close_view_with_selected_text(entity, Some("Photos")),
        None,
        "re-adopting the same text reports no change"
    );
}
