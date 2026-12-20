//! WP-21-4 (E1/E2) expansion tile/panel tests: `maintainState` default
//! and discard/rebuild, panel widget slots, value identity, colours.
//! Split out of `expansion_tiles` for the 1000-line limit.

use super::click_pointer;
use super::common::{children_of, spawn_ui_frame, test_app_containment};

use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::ui::widget::Text;

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::containment::{
    Md3ExpansionPanel, Md3ExpansionPanelIdentity, Md3ExpansionPanelList, Md3ExpansionPanelWrapper,
    Md3ExpansionTile, Md3ExpansionTileConfig, Md3ExpansionTileParts, Md3ExpansionTileState,
    Md3ExpansionTileStyle,
};

#[test]
fn expansion_tile_maintain_state_defaults_to_false_and_discards_host_children() {
    // WP-21-4/E1: Flutter's `ExpansionTile.maintainState` defaults to
    // `false` (`expansion_tile.dart:132`); a settled collapse discards
    // the *entire* body subtree, including host-attached children, and
    // the next expansion rebuilds only the recipe (rows).
    let mut app = test_app_containment(Duration::from_millis(16));
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("T")
            .child("Row one")
            .child("Row two")
            .spawn(parent, theme)
    });
    let config = app
        .world()
        .get::<Md3ExpansionTileConfig>(tile)
        .expect("tile config");
    assert!(
        !config.maintain_state,
        "maintain_state defaults to false like Flutter (expansion_tile.dart:132)"
    );
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("parts");
    assert_eq!(
        children_of(&app, parts.content).len(),
        0,
        "a collapsed maintain_state=false tile materializes no body yet"
    );

    click_pointer(&mut app, parts.header);
    assert_eq!(
        children_of(&app, parts.content).len(),
        2,
        "expand rebuilds the retained rows"
    );
    for _ in 0..20 {
        app.update();
    }

    // Host-attached content (the documented `Md3ExpansionTileContent`
    // slot) joins the rows while expanded.
    let mut host_child = Entity::PLACEHOLDER;
    app.world_mut()
        .entity_mut(parts.content)
        .with_children(|child| {
            host_child = child.spawn(Node::default()).id();
        });
    app.world_mut().flush();
    assert_eq!(children_of(&app, parts.content).len(), 3);

    click_pointer(&mut app, parts.header);
    for _ in 0..20 {
        app.update();
    }
    assert!(
        !app.world()
            .get::<Md3ExpansionTileState>(tile)
            .expect("state")
            .is_expanded()
    );
    assert_eq!(
        children_of(&app, parts.content).len(),
        0,
        "settled collapse discards the whole body subtree"
    );
    assert!(
        app.world().get::<Node>(host_child).is_none(),
        "host-attached children do not survive a maintain_state=false collapse"
    );

    click_pointer(&mut app, parts.header);
    assert_eq!(
        children_of(&app, parts.content).len(),
        2,
        "re-expand rebuilds the recipe rows, not the host child"
    );
    assert!(app.world().get::<Node>(host_child).is_none());
}

#[test]
fn expansion_tile_maintain_state_true_preserves_host_children() {
    // WP-21-4/E1 counter-case: explicit `maintain_state(true)` keeps the
    // body subtree alive (hidden) across collapse.
    let mut app = test_app_containment(Duration::from_millis(16));
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("T")
            .child("Row")
            .maintain_state(true)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("parts");
    assert_eq!(
        children_of(&app, parts.content).len(),
        1,
        "maintain_state=true materializes the body even while collapsed"
    );

    click_pointer(&mut app, parts.header);
    for _ in 0..20 {
        app.update();
    }
    let mut host_child = Entity::PLACEHOLDER;
    app.world_mut()
        .entity_mut(parts.content)
        .with_children(|child| {
            host_child = child.spawn(Node::default()).id();
        });
    app.world_mut().flush();

    click_pointer(&mut app, parts.header);
    for _ in 0..20 {
        app.update();
    }
    assert!(
        !app.world()
            .get::<Md3ExpansionTileState>(tile)
            .expect("state")
            .is_expanded()
    );
    assert!(
        app.world().get::<Node>(host_child).is_some(),
        "maintain_state=true keeps host-attached body state across collapse"
    );
    assert_eq!(children_of(&app, parts.content).len(), 2);
}

#[test]
fn expansion_tile_content_builder_rebuilds_after_discard() {
    // WP-21-4/E1: a content-builder recipe re-runs on every rebuild
    // after a settled `maintain_state: false` collapse discarded the
    // previous subtree (fresh entities, not the discarded ones).
    let mut app = test_app_containment(Duration::from_millis(16));
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("T")
            .content_builder(|child, _theme| {
                child.spawn(Node::default());
            })
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("parts");
    assert_eq!(children_of(&app, parts.content).len(), 0);

    click_pointer(&mut app, parts.header);
    let first = children_of(&app, parts.content);
    assert_eq!(first.len(), 1, "expand runs the content builder");
    for _ in 0..20 {
        app.update();
    }

    click_pointer(&mut app, parts.header);
    for _ in 0..20 {
        app.update();
    }
    assert_eq!(children_of(&app, parts.content).len(), 0);
    assert!(
        app.world().get::<Node>(first[0]).is_none(),
        "the first builder subtree is discarded on settled collapse"
    );

    click_pointer(&mut app, parts.header);
    let second = children_of(&app, parts.content);
    assert_eq!(second.len(), 1, "re-expand re-runs the content builder");
    assert_ne!(second[0], first[0], "the rebuild creates fresh entities");
}

#[test]
fn expansion_panel_widget_slots_header_rebuilds_with_expanded_state() {
    // WP-21-4/E2: per-panel header/body builder closures
    // (`expansion_panel.dart:89-95,395`); the header recipe re-runs with
    // the new `isExpanded` on every toggle and the body recipe replaces
    // the string rows (and rebuilds after discard).
    let mut app = test_app_containment(Duration::from_millis(16));
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .panel(
                Md3ExpansionPanel::new("Panel")
                    .row("ignored row")
                    .header_builder(|expanded, child, _theme| {
                        let label = if expanded {
                            "Open header"
                        } else {
                            "Shut header"
                        };
                        child.spawn((Text::new(label), Node::default()));
                    })
                    .body_builder(|child, _theme| {
                        child.spawn((Text::new("Widget body"), Node::default()));
                    }),
            )
            .spawn(parent, theme)
    });
    let wrapper = children_of(&app, list)[0];
    let tile = children_of(&app, wrapper)[0];
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("panel tile parts");
    assert!(
        parts.title_text.is_none(),
        "a header builder replaces the painted title text"
    );
    let header_text = |app: &bevy::app::App| -> String {
        let label_children = children_of(app, parts.header_label);
        assert_eq!(label_children.len(), 1, "one header widget at a time");
        app.world()
            .get::<Text>(label_children[0])
            .expect("header widget text")
            .0
            .clone()
    };
    assert_eq!(header_text(&app), "Shut header");
    assert_eq!(
        children_of(&app, parts.content).len(),
        0,
        "collapsed panel body is not materialized (maintain_state=false)"
    );

    let icon = parts.icon.expect("panel icon");
    click_pointer(&mut app, icon);
    app.update();
    assert!(
        app.world()
            .get::<Md3ExpansionTileState>(tile)
            .expect("state")
            .is_expanded(),
        "the expand icon toggles the panel (canTapOnHeader=false default)"
    );
    assert_eq!(
        header_text(&app),
        "Open header",
        "header builder re-runs with isExpanded=true"
    );
    let body_children = children_of(&app, parts.content);
    assert_eq!(
        body_children.len(),
        1,
        "body builder replaces the string rows"
    );
    assert_eq!(
        app.world()
            .get::<Text>(body_children[0])
            .expect("body widget text")
            .0,
        "Widget body"
    );

    click_pointer(&mut app, icon);
    for _ in 0..20 {
        app.update();
    }
    assert_eq!(
        header_text(&app),
        "Shut header",
        "header builder re-runs with isExpanded=false on collapse"
    );
    assert_eq!(
        children_of(&app, parts.content).len(),
        0,
        "settled collapse discards the panel body"
    );

    click_pointer(&mut app, icon);
    app.update();
    assert_eq!(header_text(&app), "Open header");
    assert_eq!(
        children_of(&app, parts.content).len(),
        1,
        "re-expand rebuilds the panel body from its recipe"
    );
}

#[test]
fn expansion_panel_value_identity_and_per_panel_colors() {
    // WP-21-4/E2: radio identity by `value` instead of index
    // (`expansion_panel.dart:144-161,255-259,365-372`) and per-panel
    // colours (`backgroundColor`, per-panel icon/divider overrides).
    let mut app = test_app_containment(Duration::ZERO);
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .radio(true)
            .expand_icon_color(SemanticToken::Error)
            .panel(
                Md3ExpansionPanel::new("Shipping")
                    .value("shipping")
                    .row("Main Street 1"),
            )
            .panel(
                Md3ExpansionPanel::new("Payment")
                    .value("payment")
                    .background_color(SemanticToken::SurfaceContainerHigh)
                    .expand_icon_color(SemanticToken::Primary)
                    .divider_color(SemanticToken::Outline)
                    .row("Card"),
            )
            .panel(Md3ExpansionPanel::new("Other").row("Misc"))
            .initial_open_value("payment")
            .spawn(parent, theme)
    });

    let wrappers: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<Md3ExpansionPanelWrapper>(*entity)
                .is_some()
        })
        .collect();
    assert_eq!(wrappers.len(), 3);
    let identities: Vec<Option<String>> = wrappers
        .iter()
        .map(|wrapper| {
            app.world()
                .get::<Md3ExpansionPanelIdentity>(*wrapper)
                .expect("panel identity")
                .value
                .clone()
        })
        .collect();
    assert_eq!(
        identities,
        vec![
            Some("shipping".to_owned()),
            Some("payment".to_owned()),
            None,
        ],
        "each wrapper carries its panel value identity"
    );

    let tiles: Vec<Entity> = wrappers
        .iter()
        .map(|wrapper| children_of(&app, *wrapper)[0])
        .collect();
    let expanded: Vec<bool> = tiles
        .iter()
        .map(|tile| {
            app.world()
                .get::<Md3ExpansionTileState>(*tile)
                .expect("tile state")
                .is_expanded()
        })
        .collect();
    assert_eq!(
        expanded,
        vec![false, true, false],
        "initial_open_value resolves the open panel by identity, not index"
    );

    let plain_style = app
        .world()
        .get::<Md3ExpansionTileStyle>(tiles[0])
        .expect("plain panel style");
    assert_eq!(plain_style.background, None);
    assert_eq!(plain_style.collapsed_background, None);
    assert_eq!(
        plain_style.icon_color,
        SemanticToken::Error,
        "the list-level expand icon colour still applies without an override"
    );
    assert_eq!(
        plain_style.collapsed_icon_color,
        SemanticToken::Error,
        "the list-level colour applies in both states without a per-panel override"
    );

    let payment_style = app
        .world()
        .get::<Md3ExpansionTileStyle>(tiles[1])
        .expect("payment panel style");
    assert_eq!(
        payment_style.background,
        Some(SemanticToken::SurfaceContainerHigh),
        "per-panel backgroundColor reaches the tile in both states"
    );
    assert_eq!(
        payment_style.collapsed_background,
        Some(SemanticToken::SurfaceContainerHigh)
    );
    assert_eq!(payment_style.icon_color, SemanticToken::Primary);
    assert_eq!(
        payment_style.collapsed_icon_color,
        SemanticToken::Primary,
        "per-panel expand icon colour overrides the list level in both states"
    );
    assert_eq!(payment_style.border_color, SemanticToken::Outline);
}
