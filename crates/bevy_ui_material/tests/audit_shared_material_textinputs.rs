//! Shared-code regression test for B-22-01 (hint position in the
//! search app bar; `material_navigation.md` handoff): the hint of the
//! embedded search field must start at the query x (content start,
//! behind padding/leading slot), not be pushed to the right edge by
//! the growing scroll viewport in front of it.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::expect_used)]
#![allow(clippy::panic)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;

use common::shared::{find_marked, laid_out_rect};
use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::{FlexDirection, Node, Val};
use bevy_ui_material::components::navigation::{Md3AppBar, Md3AppBarVariant};
use bevy_ui_material::components::text_inputs::{Md3SearchPlaceholderText, Md3SearchQueryText};

use common::{current_theme, test_app_with_ui, tick};

/// B-22-01 (hint portion): the search app bar's hint must start at the
/// query x, not at the right edge of the embedded search field.
#[test]
fn b22_01_search_app_bar_hint_starts_at_the_query_x() {
    let mut app = test_app_with_ui();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(360.0),
            height: Val::Px(240.0),
            flex_direction: FlexDirection::Column,
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let mut bar = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        commands.entity(parent).with_children(|children| {
            bar = Md3AppBar::new("Workspace")
                .variant(Md3AppBarVariant::SearchAppBar)
                .subtitle("Fields, orders, machines")
                .search_hint("Search workspace")
                .spawn(children, &theme);
        });
    }
    app.world_mut().flush();
    app.update();
    app.update();

    let placeholder =
        find_marked::<Md3SearchPlaceholderText>(&app, bar).expect("search hint text node");
    let query = find_marked::<Md3SearchQueryText>(&app, bar).expect("search query text node");
    // Focus the embedded field's owner so the hint fade settles like in
    // the standalone search-bar case (B25-08).
    let _ = FocusCause::Navigated;
    tick(&mut app, Duration::from_millis(300));
    app.update();
    app.update();
    let _ = app.world().resource::<InputFocus>();

    let placeholder_rect = laid_out_rect(&app, placeholder);
    let query_rect = laid_out_rect(&app, query);
    assert!(
        placeholder_rect.min.x <= query_rect.min.x + 2.0,
        "B-22-01: search-app-bar hint must start at the query x ({}), got {} \
         (query rect {query_rect:?}, hint rect {placeholder_rect:?})",
        query_rect.min.x,
        placeholder_rect.min.x,
    );
}
