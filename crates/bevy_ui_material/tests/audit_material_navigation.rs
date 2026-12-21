//! Regression tests for the Batch-22 Material navigation sample audit
//! (B-22-01, B-22-04). These intentionally encode the documented/spec
//! behaviour; the two shared-code defects they pin are tracked as
//! handoffs in the fix report until the shared fixes land.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::expect_used, clippy::panic)]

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
use common::{current_theme, px, settle, spawn_ui, test_app};

use bevy::prelude::{Entity, Node, Text, TextColor};
use bevy_ui_material::components::actions::Md3IconButton;
use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3AppBarVariant, Md3Toolbar, Md3ToolbarStyle, Md3ToolbarVariant,
};
use bevy_ui_material::foundations::theme::ThemeTextColor;
use bevy_ui_material::{Md3IconId, Md3Theme, SemanticToken};

/// B-22-01: the search app bar stacks a 72 dp title/subtitle column over
/// the 56 dp search field, so the spawned bar (and the builder's
/// preferred height) must reserve the documented 128 dp total
/// (`docs/src/material/md3appbar.md`: "the search bar stacks to 128 dp";
/// `APP_BAR_SEARCH_STACKED_HEIGHT_DP`). At 56 dp the search pill is
/// pulled over the subtitle.
#[test]
fn search_app_bar_reserves_the_stacked_128dp_height() {
    let mut app = test_app();

    let builder = Md3AppBar::new("Workspace")
        .variant(Md3AppBarVariant::SearchAppBar)
        .subtitle("Fields, orders, machines")
        .search_hint("Search workspace");
    assert_eq!(
        builder.preferred_height_dp(),
        128.0,
        "preferred height must be the stacked title + search-field total"
    );

    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Workspace")
            .variant(Md3AppBarVariant::SearchAppBar)
            .subtitle("Fields, orders, machines")
            .search_hint("Search workspace")
            .spawn(parent, theme)
    });
    app.update();

    let node = app
        .world()
        .entity(bar)
        .get::<Node>()
        .expect("search app bar node");
    assert_eq!(
        px(node.min_height),
        128.0,
        "spawned search bar must reserve the stacked 128 dp, not the 56 dp field height"
    );
    assert_eq!(px(node.height), 128.0);
}

/// B-22-04: a vibrant toolbar applies its `OnPrimaryContainer`
/// foreground to item icons/labels, but a tooltip bubble keeps its own
/// `InverseSurface`/`InverseOnSurface` pairing (spawned in
/// `icon_button.rs` with `SemanticToken::InverseOnSurface`). The
/// toolbar foreground pass must not rewrite tooltip text.
#[test]
fn vibrant_toolbar_keeps_tooltip_text_on_inverse_on_surface() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    let theme = current_theme(&app);
    let parent = app.world_mut().spawn(Node::default()).id();
    let item = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Share)
            .tooltip("Share")
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();

    let _toolbar = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new()
            .variant(Md3ToolbarVariant::Floating)
            .style(Md3ToolbarStyle::Vibrant)
            .item(item)
            .spawn(parent, theme)
    });
    settle(&mut app);
    settle(&mut app);

    let tooltip_texts: Vec<Entity> = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Text)>();
        query
            .iter(world)
            .filter(|(_, text)| text.0 == "Share")
            .map(|(entity, _)| entity)
            .collect()
    };
    assert_eq!(
        tooltip_texts.len(),
        1,
        "expected exactly the tooltip bubble text"
    );
    let tooltip_text = tooltip_texts[0];

    assert_eq!(
        app.world()
            .entity(tooltip_text)
            .get::<ThemeTextColor>()
            .expect("tooltip text token")
            .0,
        SemanticToken::InverseOnSurface,
        "tooltip text must stay on InverseOnSurface, not the toolbar foreground"
    );
    // The hidden tooltip is faded to alpha 0, so compare the authored RGB
    // against the InverseOnSurface token (the theme token is already pinned
    // above; alpha is driven by the tooltip fade).
    let live = app
        .world()
        .entity(tooltip_text)
        .get::<TextColor>()
        .expect("tooltip text colour")
        .0
        .to_srgba();
    let expected = scheme.color(SemanticToken::InverseOnSurface).to_srgba();
    assert!(
        (live.red - expected.red).abs() < 1e-4
            && (live.green - expected.green).abs() < 1e-4
            && (live.blue - expected.blue).abs() < 1e-4,
        "tooltip text RGB must match InverseOnSurface, got {live:?} expected {expected:?}"
    );
}
