//! WP-28-1/F-18: Material submenu panels are anchored `OverlayPortal`s in
//! the host, not nested children of the parent menu.
//!
//! Flutter's `SubmenuButton` builds a per-button `MenuAnchor` whose overlay
//! panel hangs beside the controlling row (`_MenuDefaultsM3.alignment =
//! AlignmentDirectional.topEnd`, shifted up by the menu top padding so the
//! first entry aligns with the row, `menu_anchor.dart:2118-2125,4231`).
//! The panel must not inherit the parent menu's scroll/clip and its
//! lifecycle follows the portal chain.

use super::common::{children_of, current_theme, hit_data, pointer, root, test_app};

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::math::Vec2;
use bevy::picking::events::PointerOver;
use bevy::prelude::Node;
use bevy::ui::{ComputedNode, GlobalZIndex, PositionType, UiGlobalTransform, Val};
use bevy_ui_foundation::{AnchorAlign, AnchorSide, OverlayPortal};

use bevy_ui_material::MenuItem as UiMenuItem;
use bevy_ui_material::components::selection::{
    Md3Menu, Md3MenuItem, Md3MenuState, Md3SubmenuPanel,
};
use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};

fn submenu_panel(app: &mut bevy::app::App, menu: Entity) -> Option<Entity> {
    let world = app.world_mut();
    let mut query = world.query_filtered::<(Entity, &Md3SubmenuPanel), With<Md3SubmenuPanel>>();
    query
        .iter(world)
        .find(|(_, panel)| panel.parent_menu == menu)
        .map(|(entity, _)| entity)
}

fn seed_rect(app: &mut bevy::app::App, entity: Entity, center: Vec2, size: Vec2) {
    app.world_mut().entity_mut(entity).insert((
        ComputedNode {
            size,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_translation(center),
    ));
}

/// Spawns an opened menu with one submenu entry and returns
/// `(host, menu, row)`.
fn spawn_submenu_menu(app: &mut bevy::app::App, rtl: bool) -> (Entity, Entity, Entity) {
    if rtl {
        app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    }
    let host = root(app);
    let theme = current_theme(app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .item(
                Md3MenuItem::new("share", "Share")
                    .submenu_items([Md3MenuItem::new("link", "Copy link")]),
            )
            .item(Md3MenuItem::new("open", "Open"))
            .opened()
            .spawn(&mut commands, host, &theme)
    };
    app.world_mut().flush();
    let row = children_of(app, menu)
        .into_iter()
        .find(|child| app.world().get::<UiMenuItem>(*child).is_some())
        .expect("first row");
    (host, menu, row)
}

#[test]
fn submenu_panel_is_an_anchored_portal_beside_the_row() {
    let mut app = test_app();
    let (host, menu, row) = spawn_submenu_menu(&mut app, false);
    seed_rect(
        &mut app,
        host,
        Vec2::new(500.0, 400.0),
        Vec2::new(1000.0, 800.0),
    );
    seed_rect(
        &mut app,
        menu,
        Vec2::new(300.0, 200.0),
        Vec2::new(280.0, 160.0),
    );
    seed_rect(
        &mut app,
        row,
        Vec2::new(300.0, 144.0),
        Vec2::new(280.0, 48.0),
    );

    app.world_mut().trigger(PointerOver {
        entity: row,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();

    let panel = submenu_panel(&mut app, menu).expect("submenu panel spawned on hover");
    let node = app.world().get::<Node>(panel).expect("panel node");
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(
        app.world().get::<GlobalZIndex>(panel),
        Some(&GlobalZIndex(3)),
        "submenu panel stacks above the parent menu"
    );
    let parent = app.world().get::<ChildOf>(panel).expect("panel parent");
    assert_eq!(
        parent.parent(),
        host,
        "submenu panel mounts in the host, not under the parent menu"
    );
    assert_ne!(parent.parent(), menu);
    assert!(
        !children_of(&app, menu).contains(&panel),
        "the parent menu no longer owns the submenu panel as a child"
    );

    let portal = app
        .world()
        .get::<OverlayPortal>(panel)
        .expect("submenu panel carries an OverlayPortal");
    assert_eq!(portal.anchor, Some(row), "anchored to the parent-menu row");
    let placement = portal.anchor_placement.expect("portal placement");
    assert_eq!(
        placement.side,
        AnchorSide::Right,
        "LTR hangs to the row's right"
    );
    assert_eq!(
        placement.align,
        AnchorAlign::Start,
        "top-aligned with the row"
    );
    assert_eq!(
        placement.offset,
        Vec2::new(0.0, -8.0),
        "top padding offset aligns the first entry with the row (menu_anchor.dart:2123-2124)"
    );
    // Row rect: left 160, top 120, right 440; panel 200x48 anchored right/top.
    assert_eq!(node.left, Val::Px(440.0));
    assert_eq!(node.top, Val::Px(112.0));
}

#[test]
fn rtl_submenu_portal_hangs_left_of_the_row() {
    let mut app = test_app();
    let (host, menu, row) = spawn_submenu_menu(&mut app, true);
    seed_rect(
        &mut app,
        host,
        Vec2::new(500.0, 400.0),
        Vec2::new(1000.0, 800.0),
    );
    seed_rect(
        &mut app,
        menu,
        Vec2::new(700.0, 200.0),
        Vec2::new(280.0, 160.0),
    );
    seed_rect(
        &mut app,
        row,
        Vec2::new(700.0, 144.0),
        Vec2::new(280.0, 48.0),
    );
    app.world_mut().trigger(PointerOver {
        entity: row,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();
    let panel = submenu_panel(&mut app, menu).expect("submenu panel");
    seed_rect(&mut app, panel, Vec2::new(0.0, 0.0), Vec2::new(200.0, 48.0));
    app.update();

    let portal = app.world().get::<OverlayPortal>(panel).expect("portal");
    let placement = portal.anchor_placement.expect("placement");
    assert_eq!(
        placement.side,
        AnchorSide::Left,
        "RTL hangs to the row's left"
    );
    assert_eq!(placement.align, AnchorAlign::Start);
    assert_eq!(placement.offset, Vec2::new(0.0, -8.0));
    let node = app.world().get::<Node>(panel).expect("panel node");
    // Row top-left 560,120 on the right side of the 1000-wide host; panel 200 wide.
    assert_eq!(
        node.left,
        Val::Px(360.0),
        "row left 560 minus panel width 200"
    );
    assert_eq!(node.top, Val::Px(112.0));
}

#[test]
fn submenu_portal_lifecycle_follows_parent_menu_closing() {
    let mut app = test_app();
    let (_host, menu, row) = spawn_submenu_menu(&mut app, false);
    app.world_mut().trigger(PointerOver {
        entity: row,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();
    let panel = submenu_panel(&mut app, menu).expect("submenu panel");
    assert!(
        app.world()
            .get::<OverlayPortal>(panel)
            .expect("portal")
            .open,
        "portal is open while the parent menu is open"
    );

    app.world_mut()
        .get_mut::<Md3MenuState>(menu)
        .expect("menu state")
        .close();
    app.update();
    assert!(
        app.world().get::<Md3MenuState>(panel).is_none(),
        "closing the parent menu despawns the submenu portal panel"
    );
    assert!(submenu_panel(&mut app, menu).is_none());
}

#[test]
fn submenu_panel_click_inside_does_not_close_parent_as_outside_tap() {
    let mut app = test_app();
    let (_host, menu, row) = spawn_submenu_menu(&mut app, false);
    app.world_mut().trigger(PointerOver {
        entity: row,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();
    let panel = submenu_panel(&mut app, menu).expect("submenu panel");
    let child_row = children_of(&app, panel)
        .into_iter()
        .find(|child| app.world().get::<UiMenuItem>(*child).is_some())
        .expect("submenu child row");
    app.world_mut()
        .trigger(bevy::picking::events::PointerPress {
            entity: child_row,
            pointer: pointer(),
            button: bevy::picking::pointer::PointerButton::Primary,
            hit: hit_data(),
            count: 1,
        });
    app.update();
    assert!(
        app.world().get::<Md3MenuState>(menu).expect("menu").open,
        "a press inside the portaled submenu stays inside the parent menu scope"
    );
    assert!(
        app.world().get::<Md3MenuState>(panel).is_some(),
        "the submenu panel stays mounted"
    );
}
