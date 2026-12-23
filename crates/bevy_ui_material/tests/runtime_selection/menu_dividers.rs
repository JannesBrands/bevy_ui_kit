//! Regression tests for `Md3Menu::dividers()` (issue #28): the builder
//! flag must draw the same 16 dp divider boxes as the per-item
//! `divider_after()` path, between items only, without disturbing row
//! order, focusability, or the panel height estimates.

use super::common::{children_of, current_theme, root, test_app};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::{Node, Text};
use bevy::ui::Val;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_material::MenuItem as UiMenuItem;
use bevy_ui_material::components::selection::{MENU_DIVIDER_HEIGHT_DP, Md3Menu, Md3MenuItem};

/// One classified direct child of the menu panel.
#[derive(Debug, PartialEq, Eq)]
enum ChildKind {
    Row(String),
    Divider,
}

/// Classifies the panel's direct children into rows (with their label)
/// and 16 dp divider boxes, ignoring any other panel children.
fn child_kinds(app: &App, menu: Entity) -> Vec<ChildKind> {
    children_of(app, menu)
        .into_iter()
        .filter_map(|child| {
            if app.world().get::<UiMenuItem>(child).is_some() {
                let label = children_of(app, child)
                    .into_iter()
                    .find_map(|grandchild| {
                        app.world()
                            .get::<Text>(grandchild)
                            .map(|text| text.0.clone())
                    })
                    .unwrap_or_default();
                Some(ChildKind::Row(label))
            } else if matches!(
                app.world().get::<Node>(child).map(|node| node.height),
                Some(Val::Px(height)) if (height - MENU_DIVIDER_HEIGHT_DP).abs() < 1e-3
            ) {
                // Dividers must never be focusable or counted as items:
                // no tab stop, unlike every enabled row.
                assert!(
                    app.world().get::<TabIndex>(child).is_none(),
                    "divider must not carry a TabIndex"
                );
                Some(ChildKind::Divider)
            } else {
                None
            }
        })
        .collect()
}

/// Spawns an opened menu from `builder` under a fresh root; returns the
/// menu entity after flushing spawn commands.
fn spawn_menu(app: &mut App, menu: Md3Menu) -> Entity {
    let parent = root(app);
    let theme = current_theme(app);
    let entity = {
        let mut commands = app.world_mut().commands();
        menu.spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    entity
}

#[test]
fn dividers_draws_a_divider_between_every_pair_of_items() {
    let mut app = test_app();
    let menu = spawn_menu(
        &mut app,
        Md3Menu::new()
            .items([
                Md3MenuItem::new("a", "Alpha"),
                Md3MenuItem::new("b", "Beta"),
                Md3MenuItem::new("c", "Gamma"),
            ])
            .dividers()
            .opened(),
    );

    assert_eq!(
        child_kinds(&app, menu),
        [
            ChildKind::Row("Alpha".to_owned()),
            ChildKind::Divider,
            ChildKind::Row("Beta".to_owned()),
            ChildKind::Divider,
            ChildKind::Row("Gamma".to_owned()),
        ],
        "dividers() draws one divider between items and none after the last"
    );

    // The divider is the usual 16 dp box with a 1 dp hairline inside.
    let divider = children_of(&app, menu)
        .into_iter()
        .find(|child| {
            app.world().get::<UiMenuItem>(*child).is_none()
                && matches!(
                    app.world().get::<Node>(*child).map(|node| node.height),
                    Some(Val::Px(height)) if (height - MENU_DIVIDER_HEIGHT_DP).abs() < 1e-3
                )
        })
        .expect("divider box");
    let hairline = children_of(&app, divider)[0];
    assert_eq!(
        app.world().get::<Node>(hairline).expect("hairline").height,
        Val::Px(1.0)
    );
}

#[test]
fn dividers_does_not_double_an_explicit_divider_after() {
    let mut app = test_app();
    let menu = spawn_menu(
        &mut app,
        Md3Menu::new()
            .items([
                Md3MenuItem::new("a", "Alpha").divider_after(),
                Md3MenuItem::new("b", "Beta"),
            ])
            .dividers()
            .opened(),
    );

    assert_eq!(
        child_kinds(&app, menu),
        [
            ChildKind::Row("Alpha".to_owned()),
            ChildKind::Divider,
            ChildKind::Row("Beta".to_owned()),
        ],
        "an item with divider_after() gets exactly one divider"
    );
}

#[test]
fn dividers_with_one_item_and_without_the_option_draw_nothing() {
    let mut app = test_app();
    let single = spawn_menu(
        &mut app,
        Md3Menu::new()
            .item(Md3MenuItem::new("a", "Alpha"))
            .dividers()
            .opened(),
    );
    assert_eq!(
        child_kinds(&app, single),
        [ChildKind::Row("Alpha".to_owned())],
        "no divider follows the only (last) item"
    );

    let plain = spawn_menu(
        &mut app,
        Md3Menu::new()
            .items([
                Md3MenuItem::new("a", "Alpha"),
                Md3MenuItem::new("b", "Beta"),
            ])
            .opened(),
    );
    assert_eq!(
        child_kinds(&app, plain),
        [
            ChildKind::Row("Alpha".to_owned()),
            ChildKind::Row("Beta".to_owned()),
        ],
        "without dividers() no divider is drawn"
    );
}

#[test]
fn dividers_grow_the_panel_content_height() {
    let mut app = test_app();
    let items = [
        Md3MenuItem::new("a", "Alpha"),
        Md3MenuItem::new("b", "Beta"),
        Md3MenuItem::new("c", "Gamma"),
    ];
    let plain = spawn_menu(&mut app, Md3Menu::new().items(items.clone()).opened());
    let divided = spawn_menu(&mut app, Md3Menu::new().items(items).dividers().opened());

    let plain_height = app
        .world()
        .get::<ScrollViewState>(plain)
        .expect("plain scroll state")
        .content_extent
        .y;
    let divided_height = app
        .world()
        .get::<ScrollViewState>(divided)
        .expect("divided scroll state")
        .content_extent
        .y;
    assert!(
        (divided_height - plain_height - 2.0 * MENU_DIVIDER_HEIGHT_DP).abs() < 1e-3,
        "two dividers add 32 dp of content height: {plain_height} -> {divided_height}"
    );
}
